//! MeowBrowser: оболочка на Rust (tao + wry) поверх системного WebView.
//! Страницы рисует WebView2 (Windows) / WebKitGTK (Linux) / WKWebView (macOS), поэтому
//! HTML, CSS и JavaScript работают так же, как в обычных браузерах. Оболочка отвечает за
//! вкладки, адресную строку, загрузки, историю, закладки и блокировку рекламы.
#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

#[allow(dead_code)]
#[path = "../adblock/mod.rs"]
mod adblock;
mod importer;
mod state;
mod util;

use std::{
    borrow::Cow,
    path::PathBuf,
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, Window, WindowBuilder},
};
use util::Nav;
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize as WSize},
    http::{Request, Response},
};

#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, HWND_TOP, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetWindowLongPtrW, SetWindowPos, WS_THICKFRAME, GetWindowLongPtrW,
};
#[cfg(windows)]
use tao::platform::windows::WindowExtWindows as TaoWindowExt;
#[cfg(windows)]
use wry::WebViewExtWindows;

use state::{Bookmark, HistoryEntry, Lang, Profile, Theme, now_millis};

/// Высота панели вкладок и адресной строки (логические пиксели).
const TOOLBAR: f64 = 84.0;
/// Дополнительная высота панели, пока открыто меню.
const MENU_EXTRA: f64 = 190.0;
/// Долгая загрузка считается зависшей только после разумного сетевого таймаута.
const LOAD_TIMEOUT: Duration = Duration::from_secs(35);
/// Если активная страница не отвечает, её WebView заменяется внутренней страницей восстановления.
const PONG_TIMEOUT: Duration = Duration::from_secs(12);
const PONG_INTERVAL: Duration = Duration::from_secs(2);
const INJECT: &str = include_str!("inject.js");
const COMMON: &str = include_str!("ui/common.js");

enum Ev {
    /// Сообщение от страницы: id вкладки (None — панель), URL отправителя, тело.
    Ipc(Option<u32>, String, String),
    Title(u32, String),
    Url(u32, String),
    Loading(u32, bool),
    /// Навигация отклонена политикой (реклама/внешняя схема).
    NavRejected(u32, &'static str),
    /// Признак жизни от страницы: JS ещё выполняется.
    Pong(u32),
    OpenTab(String),
    Quit,
    DlStart(String, PathBuf),
    DlDone(String, Option<PathBuf>, bool),
}

struct Tab {
    id: u32,
    view: WebView,
    title: String,
    url: String,
    loading: bool,
    started: Option<Instant>,
    bytes: u64,
    duration_ms: u64,
    /// Последний ответ страницы на проверку отзывчивости.
    last_pong: Instant,
    /// URL, который можно повторно открыть со страницы восстановления.
    restore_url: Option<String>,
}

#[derive(Clone)]
struct Download {
    id: u32,
    name: String,
    url: String,
    path: PathBuf,
    /// 0 — идёт, 1 — готово, 2 — ошибка
    state: u8,
}

struct Host {
    window: Window,
    #[cfg(target_os = "linux")]
    fixed: gtk::Fixed,
}

impl Host {
    fn build(&self, builder: WebViewBuilder<'_>) -> wry::Result<WebView> {
        #[cfg(target_os = "linux")]
        {
            use wry::WebViewBuilderExtUnix;
            builder.build_gtk(&self.fixed)
        }
        #[cfg(not(target_os = "linux"))]
        {
            builder.build(&self.window)
        }
    }

    fn size(&self) -> (f64, f64) {
        let s = self
            .window
            .inner_size()
            .to_logical::<f64>(self.window.scale_factor());
        (s.width.max(1.0), s.height.max(1.0))
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: WSize::new(w.max(1.0), h.max(1.0)).into(),
    }
}

/// Настройки и словари, доступные каждому WebView до загрузки страницы.
fn prelude(profile: &Profile) -> String {
    let settings = serde_json::json!({
        "theme": profile.settings.theme,
        "lang": profile.settings.lang,
        "engine": profile.settings.engine,
        "version": env!("CARGO_PKG_VERSION"),
    });
    format!("window.meowSettings={settings};\n{COMMON}")
}

fn serve(path: &str) -> Response<Cow<'static, [u8]>> {
    let page = path.trim_matches('/');
    let page = page.strip_prefix("app/").unwrap_or(page);
    let (mime, body): (&str, Cow<'static, [u8]>) = match page {
        "toolbar" => (
            "text/html; charset=utf-8",
            include_bytes!("ui/toolbar.html").as_slice().into(),
        ),
        "newtab" => (
            "text/html; charset=utf-8",
            include_bytes!("ui/newtab.html").as_slice().into(),
        ),
        "downloads" => (
            "text/html; charset=utf-8",
            include_bytes!("ui/downloads.html").as_slice().into(),
        ),
        "history" => (
            "text/html; charset=utf-8",
            include_bytes!("ui/history.html").as_slice().into(),
        ),
        "bookmarks" => (
            "text/html; charset=utf-8",
            include_bytes!("ui/bookmarks.html").as_slice().into(),
        ),
        "recovery" => (
            "text/html; charset=utf-8",
            include_bytes!("ui/recovery.html").as_slice().into(),
        ),
        "engine" => (
            "text/html; charset=utf-8",
            include_bytes!("ui/engine.html").as_slice().into(),
        ),
        "settings" => (
            "text/html; charset=utf-8",
            include_bytes!("ui/settings.html").as_slice().into(),
        ),
        "logo.png" => (
            "image/png",
            include_bytes!("../../assets/meow.png").as_slice().into(),
        ),
        _ => {
            return Response::builder()
                .status(404)
                .header("Content-Type", "text/plain")
                .body(Cow::Borrowed(&b"not found"[..]))
                .expect("response");
        }
    };
    Response::builder()
        .header("Content-Type", mime)
        .header("Cache-Control", "no-store")
        .header(
            "Content-Security-Policy",
            "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src meow: http://meow.localhost https: data:",
        )
        .body(body)
        .expect("response")
}

/// Общие обработчики. На Linux протокол и загрузки регистрируются в общем контексте один раз
/// (иначе WebKitGTK вызовет их дважды), на остальных системах — для каждого WebView.
fn shared<'a>(
    builder: WebViewBuilder<'a>,
    proxy: &EventLoopProxy<Ev>,
    first: bool,
) -> WebViewBuilder<'a> {
    if !first && cfg!(target_os = "linux") {
        return builder;
    }
    let started = proxy.clone();
    let done = proxy.clone();
    builder
        .with_custom_protocol("meow".into(), |_id, req: Request<Vec<u8>>| {
            serve(req.uri().path())
        })
        .with_download_started_handler(move |url, path| {
            *path = util::download_target(path);
            let _ = started.send_event(Ev::DlStart(url, path.clone()));
            true
        })
        .with_download_completed_handler(move |url, path, ok| {
            let _ = done.send_event(Ev::DlDone(url, path, ok));
        })
}

fn wry_theme(theme: Theme) -> wry::Theme {
    match theme {
        Theme::Light => wry::Theme::Light,
        Theme::Dark => wry::Theme::Dark,
    }
}

#[cfg(windows)]
fn set_native_theme(view: &WebView, theme: Theme) {
    let _ = view.set_theme(wry_theme(theme));
}

#[cfg(not(windows))]
fn set_native_theme(_view: &WebView, _theme: Theme) {}

/// Окно без системного заголовка всё равно должно тянуться за края.
/// tao снимает WS_THICKFRAME вместе с декорациями, возвращаем его вручную.
#[cfg(windows)]
fn resize_border(window: &Window) {
    unsafe {
        let hwnd = window.hwnd() as _;
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style | WS_THICKFRAME as isize);
        _ = SetWindowPos(
            hwnd,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(not(windows))]
fn resize_border(_window: &Window) {}

#[cfg(windows)]
fn round_corners(window: &Window) {
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    };
    unsafe {
        let preference = DWMWCP_ROUND;
        _ = DwmSetWindowAttribute(
            window.hwnd() as _,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &preference as *const _ as *const _,
            std::mem::size_of_val(&preference) as u32,
        );
    }
}

#[cfg(not(windows))]
fn round_corners(_window: &Window) {}

/// Панель должна оставаться поверх WebView вкладок: ShowWindow нового WebView
/// поднимает его контейнер в z-порядке и может перекрыть панель.
#[cfg(windows)]
fn raise_toolbar(toolbar: &WebView) {
    unsafe {
        let hwnd = toolbar.hwnd().0;
        _ = SetWindowPos(
            hwnd,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
fn raise_toolbar(_toolbar: &WebView) {}

/// Активная вкладка поднимается над остальными, но остаётся под панелью.
#[cfg(windows)]
fn raise_page(view: &WebView) {
    unsafe {
        let hwnd = view.hwnd().0;
        _ = SetWindowPos(
            hwnd,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
fn raise_page(_view: &WebView) {}

struct App {
    host: Host,
    ctx: WebContext,
    proxy: EventLoopProxy<Ev>,
    toolbar: WebView,
    tabs: Vec<Tab>,
    active: u32,
    next: u32,
    /// Последняя обычная страница перед переходом в разделы браузера (например, Закладки).
    last_content_tab: Option<u32>,
    downloads: Vec<Download>,
    next_dl: u32,
    note: Option<String>,
    blocked: String,
    profile: Profile,
    /// Раскрыто меню — панель временно становится выше, чтобы popup не обрезался.
    menu_open: bool,
    debug: bool,
}

impl App {
    fn log(&self, msg: impl AsRef<str>) {
        if self.debug {
            eprintln!("[meow] {}", msg.as_ref());
        }
    }

    fn tab_mut(&mut self, id: u32) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn any_loading(&self) -> bool {
        self.tabs.iter().any(|t| t.loading)
    }

    /// Панель становится выше, только пока открыто меню.
    fn toolbar_height(&self) -> f64 {
        TOOLBAR + if self.menu_open { MENU_EXTRA } else { 0.0 }
    }

    fn relayout(&self) {
        let (w, h) = self.host.size();
        let top = self.toolbar_height();
        let _ = self.toolbar.set_bounds(rect(0.0, 0.0, w, top));
        for t in &self.tabs {
            let _ = t.view.set_bounds(rect(0.0, top, w, h - top));
        }
        raise_toolbar(&self.toolbar);
    }

    fn set_menu(&mut self, open: bool) {
        if self.menu_open == open {
            return;
        }
        self.menu_open = open;
        self.relayout();
    }

    /// Создать WebView для вкладки. Один и тот же код используется при открытии
    /// вкладки и при восстановлении зависшей страницы.
    fn make_view(&mut self, id: u32, url: &str) -> Option<WebView> {
        let (w, h) = self.host.size();
        let top = self.toolbar_height();
        let p = self.proxy.clone();
        let (p_title, p_load, p_win, p_nav, p_ipc) =
            (p.clone(), p.clone(), p.clone(), p.clone(), p);
        let script = format!(
            "{}\n{}",
            prelude(&self.profile),
            INJECT.replace("__BLOCKED__", &self.blocked)
        );
        let builder = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_bounds(rect(0.0, top, w, h - top))
            .with_visible(false)
            .with_hotkeys_zoom(true)
            .with_initialization_script(script)
            .with_url(url)
            .with_navigation_handler(move |url| match util::navigation(&url) {
                Nav::Allow => {
                    let _ = p_nav.send_event(Ev::Url(id, url));
                    true
                }
                Nav::External => {
                    util::open(url.as_ref());
                    let _ = p_nav.send_event(Ev::NavRejected(id, "openedExternally"));
                    false
                }
                Nav::Deny => {
                    let _ = p_nav.send_event(Ev::NavRejected(id, "addressBlocked"));
                    false
                }
            })
            .with_new_window_req_handler(move |url, _| {
                if !matches!(util::navigation(&url), Nav::Deny | Nav::External) {
                    let _ = p_win.send_event(Ev::OpenTab(url));
                }
                NewWindowResponse::Deny
            })
            .with_document_title_changed_handler(move |t| {
                let _ = p_title.send_event(Ev::Title(id, t));
            })
            .with_on_page_load_handler(move |ev, url| {
                let _ = p_load.send_event(Ev::Url(id, url));
                let _ = p_load.send_event(Ev::Loading(id, matches!(ev, PageLoadEvent::Started)));
            })
            .with_ipc_handler(move |req| {
                let _ = p_ipc.send_event(Ev::Ipc(Some(id), req.uri().to_string(), req.into_body()));
            });
        let builder = shared(builder, &self.proxy, false);
        match self.host.build(builder) {
            Ok(view) => {
                set_native_theme(&view, self.profile.settings.theme);
                Some(view)
            }
            Err(e) => {
                eprintln!("MeowBrowser: не удалось создать вкладку: {e}");
                None
            }
        }
    }

    fn new_tab(&mut self, url: &str, activate: bool) {
        let id = self.next;
        self.next += 1;
        let Some(view) = self.make_view(id, url) else {
            return;
        };
        self.tabs.push(Tab {
            id,
            view,
            title: String::new(),
            url: url.to_string(),
            loading: true,
            started: Some(Instant::now()),
            bytes: 0,
            duration_ms: 0,
            last_pong: Instant::now(),
            restore_url: None,
        });
        if activate || self.tabs.len() == 1 {
            self.activate(id);
        }
        self.push_state();
    }

    fn activate(&mut self, id: u32) {
        if !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        if self.active != id
            && self.tabs.iter().find(|t| t.id == self.active).is_some_and(|t| {
                util::internal_page(&t.url).is_none() && t.url != "about:blank"
            })
        {
            self.last_content_tab = Some(self.active);
        }
        self.active = id;
        for t in &self.tabs {
            let _ = t.view.set_visible(t.id == id);
        }
        if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
            let _ = t.view.focus();
            raise_page(&t.view);
            let _ = t.view.set_visible(true);
        }
        raise_toolbar(&self.toolbar);
        self.push_state();
        self.push_bookmarks();
    }

    fn close_tab(&mut self, id: u32) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        self.tabs.remove(pos);
        if self.last_content_tab == Some(id) {
            self.last_content_tab = self.tabs.iter().rev()
                .find(|t| util::internal_page(&t.url).is_none() && t.url != "about:blank")
                .map(|t| t.id);
        }
        if self.tabs.is_empty() {
            self.new_tab(&util::internal("newtab"), true);
        } else if self.active == id {
            let next = self.tabs[pos.min(self.tabs.len() - 1)].id;
            self.activate(next);
        }
        self.push_state();
    }

    fn go(&mut self, id: u32, text: &str) {
        let url = util::resolve(text, self.profile.settings.engine);
        if let Some(page) = util::internal_page(&url)
            && matches!(page, "downloads" | "history" | "bookmarks" | "settings" | "engine")
        {
            self.open_page(page);
            return;
        }
        if let Some(t) = self.tab_mut(id) {
            t.url = url;
            t.loading = true;
            t.started = Some(Instant::now());
            t.bytes = 0;
            t.duration_ms = 0;
            t.last_pong = Instant::now();
            let _ = t.view.load_url(&t.url);
            let _ = t.view.focus();
        }
        self.push_state();
    }

    fn open_page(&mut self, page: &str) {
        if !matches!(page, "downloads" | "history" | "bookmarks" | "settings" | "engine") {
            return;
        }
        let url = util::internal(page);
        if let Some(id) = self
            .tabs
            .iter()
            .find(|t| util::internal_page(&t.url) == Some(page))
            .map(|t| t.id)
        {
            self.activate(id);
        } else {
            self.new_tab(&url, true);
        }
    }

    fn eval_active(&self, js: &str) {
        if let Some(t) = self.tabs.iter().find(|t| t.id == self.active) {
            let _ = t.view.evaluate_script(js);
        }
    }

    /// Полная замена WebView. Старый экземпляр уничтожается после успешного создания
    /// нового, поэтому зависший JS-контекст не остаётся висеть в списке вкладок.
    fn replace_tab_view(
        &mut self,
        id: u32,
        url: &str,
        restore_url: Option<String>,
        title: String,
    ) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        // Новый id одновременно служит поколением WebView: запоздавшие IPC- и
        // navigation-события от уничтоженного renderer больше не совпадут с вкладкой.
        let new_id = self.next;
        self.next += 1;
        let Some(view) = self.make_view(new_id, url) else {
            self.next = self.next.saturating_sub(1);
            return;
        };
        let old = std::mem::replace(&mut self.tabs[pos].view, view);
        drop(old);
        let active = self.active == id;
        if active {
            self.active = new_id;
        }
        if self.last_content_tab == Some(id) {
            self.last_content_tab = if util::internal_page(url).is_none() && url != "about:blank" {
                Some(new_id)
            } else {
                self.tabs.iter()
                    .filter(|t| t.id != id && util::internal_page(&t.url).is_none() && t.url != "about:blank")
                    .map(|t| t.id)
                    .last()
            };
        }
        let t = &mut self.tabs[pos];
        t.id = new_id;
        t.url = url.to_string();
        t.title = title;
        t.restore_url = restore_url;
        t.loading = true;
        t.started = Some(Instant::now());
        t.bytes = 0;
        t.duration_ms = 0;
        t.last_pong = Instant::now();
        if active {
            let _ = t.view.set_visible(true);
            let _ = t.view.focus();
            raise_page(&t.view);
        }
        raise_toolbar(&self.toolbar);
        self.push_state();
    }

    /// Заменить неотвечающую страницу экраном восстановления. Исходный URL
    /// сохраняется отдельно и открывается только после явного нажатия «Повторить».
    fn enter_recovery(&mut self, id: u32, reason: &str) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        if self.tabs[pos].restore_url.is_some()
            || util::internal_page(&self.tabs[pos].url) == Some("recovery")
        {
            return;
        }
        let original_url = self.tabs[pos].url.clone();
        let original_title = if self.tabs[pos].title.trim().is_empty() {
            util::display(&original_url)
        } else {
            self.tabs[pos].title.clone()
        };
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query.append_pair("url", &original_url);
        query.append_pair("title", &original_title);
        let query = query.finish();
        let recovery_url = format!("{}?{query}", util::internal("recovery"));
        self.replace_tab_view(
            id,
            &recovery_url,
            Some(original_url),
            "Страница не отвечает".into(),
        );
        self.note = Some(self.note_text(
            if reason == "timeout" { "pageTimeout" } else { "pageUnresponsive" },
            "",
        ));
        self.log(format!("page recovery [{id}] reason={reason}"));
        self.push_state();
    }

    fn retry_recovery(&mut self, id: u32) {
        let Some(url) = self.tabs.iter()
            .find(|t| t.id == id)
            .and_then(|t| t.restore_url.clone())
        else {
            return;
        };
        self.replace_tab_view(id, &url, None, String::new());
        self.note = Some(self.note_text("pageRecovered", ""));
        self.push_state();
    }

    /// Перезагрузка вкладки всегда пересоздаёт WebView, поэтому доступна даже
    /// тогда, когда JavaScript исходной страницы заблокировал её renderer.
    fn reload_active(&mut self) {
        let id = self.active;
        let Some(url) = self.tabs.iter()
            .find(|t| t.id == id)
            .map(|t| t.restore_url.clone().unwrap_or_else(|| t.url.clone()))
        else {
            return;
        };
        self.replace_tab_view(id, &url, None, String::new());
    }

    /// Остановка загрузки через замену WebView работает и для неотвечающего renderer.
    fn stop_active(&mut self) {
        let id = self.active;
        self.replace_tab_view(id, "about:blank", None, String::new());
        // При пересоздании меняется внутренний id WebView, поэтому берём
        // идентификатор, который теперь активен, а не устаревший id.
        let stopped_id = self.active;
        if let Some(t) = self.tab_mut(stopped_id) {
            t.loading = false;
            t.started = None;
            t.bytes = 0;
            t.duration_ms = 0;
            t.last_pong = Instant::now();
        }
        self.push_state();
    }

    /// Следим за загрузкой и heartbeat активной страницы. При пропаже ответа
    /// показываем рабочую внутреннюю страницу вместо повторного открытия зависшего JS.
    fn tick(&mut self) {
        let stalled: Vec<u32> = self
            .tabs
            .iter()
            .filter(|t| t.restore_url.is_none() && t.loading && t.started.is_some_and(|s| s.elapsed() > LOAD_TIMEOUT))
            .map(|t| t.id)
            .collect();
        for id in stalled {
            self.log(format!("load timeout [{id}]"));
            self.enter_recovery(id, "timeout");
        }
        let dead = self
            .tabs
            .iter()
            .find(|t| t.id == self.active && !t.loading && t.url != "about:blank")
            .filter(|t| t.restore_url.is_none() && t.last_pong.elapsed() > PONG_TIMEOUT)
            .map(|t| t.id);
        if let Some(id) = dead {
            self.log(format!("page unresponsive [{id}]"));
            self.enter_recovery(id, "unresponsive");
            return;
        }
        if let Some(t) = self.tabs.iter().find(|t| t.id == self.active) {
            raise_page(&t.view);
        }
        raise_toolbar(&self.toolbar);
    }

    /// Процент и скорость для полосы загрузки активной вкладки.
    fn progress(&self) -> (f64, u64) {
        let Some(t) = self.tabs.iter().find(|t| t.id == self.active) else {
            return (0.0, 0);
        };
        if !t.loading {
            return (100.0, 0);
        }
        let ms = t
            .started
            .map(|s| s.elapsed().as_millis() as u64)
            .unwrap_or(0);
        let known = t.duration_ms.max(ms);
        let pct = if known < 250 {
            4.0 + known as f64 * 0.16
        } else if known < 2500 {
            44.0 + (known - 250) as f64 * 0.017
        } else {
            78.0 + ((known - 2500) / 120).min(17) as f64
        };
        let speed = if t.bytes > 0 && t.duration_ms > 0 {
            t.bytes.saturating_mul(1000) / t.duration_ms / 1024
        } else {
            0
        };
        (pct.clamp(2.0, 95.0), speed)
    }

    fn push_state(&mut self) {
        let (pct, speed) = self.progress();
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .map(|t| {
                let title = if !t.title.is_empty() {
                    t.title.clone()
                } else {
                    match util::internal_page(&t.url) {
                        Some("downloads") => "Downloads".into(),
                        Some("history") => "History".into(),
                        Some("bookmarks") => "Закладки".into(),
                        Some("settings") => "Настройки".into(),
                        Some("engine") => "Проверка движка".into(),
                        Some("recovery") => "Страница не отвечает".into(),
                        Some(_) => "New tab".into(),
                        None => util::display(&t.url),
                    }
                };
                let empty =
                    matches!(util::internal_page(&t.url), Some("newtab")) || t.url == "about:blank";
                serde_json::json!({
                    "id": t.id,
                    "title": title,
                    "url": util::display(&t.url),
                    "loading": t.loading,
                    "empty": empty,
                    "pct": pct,
                    "speed": speed,
                })
            })
            .collect();
        let state = serde_json::json!({
            "tabs": tabs,
            "active": self.active,
            "dlActive": self.downloads.iter().any(|d| d.state == 0),
            "maximized": self.host.window.is_maximized(),
            "note": self.note.take(),
        });
        let _ = self
            .toolbar
            .evaluate_script(&format!("window.meowState({state})"));
    }

    fn post_internal(&self, page: &str, func: &str, value: serde_json::Value) {
        let js = format!("window.{func}&&window.{func}({value})");
        for t in &self.tabs {
            if util::internal_page(&t.url) == Some(page) {
                let _ = t.view.evaluate_script(&js);
            }
        }
    }

    fn push_downloads(&self) {
        let list: Vec<_> = self
            .downloads
            .iter()
            .map(|d| serde_json::json!({"id": d.id, "name": d.name, "url": d.url, "path": d.path.to_string_lossy(), "state": d.state}))
            .collect();
        self.post_internal("downloads", "meowDownloads", serde_json::Value::Array(list));
    }

    fn push_history(&self) {
        let list: Vec<_> = self
            .profile
            .history
            .iter()
            .map(|h| serde_json::json!({"url": h.url, "title": h.title, "at": h.at}))
            .collect();
        self.post_internal("history", "meowHistory", serde_json::Value::Array(list));
    }

    fn push_bookmarks(&self) {
        let list: Vec<_> = self
            .profile
            .bookmarks
            .iter()
            .map(|b| serde_json::json!({"id": b.id, "title": b.title, "url": b.url}))
            .collect();
        let current = self.last_content_tab
            .and_then(|id| self.tabs.iter().find(|t| t.id == id))
            .filter(|t| util::internal_page(&t.url).is_none() && t.url != "about:blank");
        let current_page = current.map(|t| serde_json::json!({
            "title": if t.title.trim().is_empty() { util::display(&t.url) } else { t.title.clone() },
            "url": t.url,
        }));
        let payload = serde_json::json!({"items": list, "currentPage": current_page});
        // Список закладок существует только внутри раздела Меню → Закладки.
        self.post_internal("bookmarks", "meowBookmarks", payload);
    }

    fn add_current_bookmark(&mut self) {
        let current_id = self.last_content_tab.or_else(|| {
            self.tabs.iter().rev()
                .find(|t| util::internal_page(&t.url).is_none() && t.url != "about:blank")
                .map(|t| t.id)
        });
        let Some(t) = current_id.and_then(|id| self.tabs.iter().find(|t| t.id == id)) else {
            self.note = Some(self.note_text("bookmarkNoPage", ""));
            self.push_state();
            return;
        };
        let url = t.url.clone();
        if self.profile.bookmarks.iter().any(|b| b.url == url) {
            self.note = Some(self.note_text("bookmarkExists", ""));
            self.push_state();
            return;
        }
        let title = if t.title.trim().is_empty() { util::display(&url) } else { t.title.clone() };
        let id = self.profile.next_bookmark;
        self.profile.next_bookmark += 1;
        self.profile.bookmarks.push(Bookmark { id, title, url });
        self.profile.save();
        self.note = Some(self.note_text("bookmarkAdded", ""));
        self.push_bookmarks();
        self.push_state();
    }

    fn apply_settings(&mut self) {
        let json = serde_json::to_string(&self.profile.settings).unwrap_or_default();
        let js = format!("window.meowApplySettings&&window.meowApplySettings({json})");
        let _ = self.toolbar.evaluate_script(&js);
        for t in &self.tabs {
            let _ = t.view.evaluate_script(&js);
            set_native_theme(&t.view, self.profile.settings.theme);
        }
        set_native_theme(&self.toolbar, self.profile.settings.theme);
    }

    fn set_settings(&mut self, msg: &serde_json::Value) {
        let mut changed = false;
        if let Some(v) = msg["theme"].as_str().and_then(Theme::parse)
            && v != self.profile.settings.theme
        {
            self.profile.settings.theme = v;
            changed = true;
        }
        if let Some(v) = msg["lang"].as_str().and_then(Lang::parse)
            && v != self.profile.settings.lang
        {
            self.profile.settings.lang = v;
            changed = true;
        }
        if let Some(v) = msg["engine"].as_str().and_then(state::Engine::parse)
            && v != self.profile.settings.engine
        {
            self.profile.settings.engine = v;
            changed = true;
        }
        if changed {
            self.profile.save();
            self.apply_settings();
            self.push_state();
        }
    }

    fn note_text(&self, key: &str, arg: &str) -> String {
        let raw = match (self.profile.settings.lang, key) {
            (Lang::En, "downloadStarted") => "Downloading {0}",
            (Lang::En, "downloaded") => "Downloaded {0}",
            (Lang::En, "downloadFailed") => "Could not download {0}",
            (Lang::En, "bookmarkAdded") => "Bookmark added",
            (Lang::En, "bookmarkRemoved") => "Bookmark removed",
            (Lang::En, "bookmarkExists") => "This page is already bookmarked",
            (Lang::En, "bookmarkNoPage") => "Open a website in another tab first",
            (Lang::En, "historyCleared") => "History cleared",
            (Lang::En, "pageTimeout") => "Page load timed out; recovery page opened",
            (Lang::En, "pageUnresponsive") => "Page stopped responding; recovery page opened",
            (Lang::En, "pageRecovered") => "Page reloaded",
            (Lang::En, "addressBlocked") => "Address blocked",
            (Lang::En, "openedExternally") => "Opened in another app",
            (Lang::En, "imported") => "Imported {0} bookmarks",
            (Lang::En, "importNone") => "No bookmarks found",
            (Lang::En, "importFailed") => "Import failed",
            (Lang::Ru, "downloadStarted") => "Скачивание: {0}",
            (Lang::Ru, "downloaded") => "Скачано: {0}",
            (Lang::Ru, "downloadFailed") => "Не удалось скачать: {0}",
            (Lang::Ru, "bookmarkAdded") => "Закладка добавлена",
            (Lang::Ru, "bookmarkRemoved") => "Закладка удалена",
            (Lang::Ru, "bookmarkExists") => "Эта страница уже в закладках",
            (Lang::Ru, "bookmarkNoPage") => "Сначала откройте сайт в другой вкладке",
            (Lang::Ru, "historyCleared") => "История очищена",
            (Lang::Ru, "pageTimeout") => "Загрузка превысила лимит времени — открыто восстановление",
            (Lang::Ru, "pageUnresponsive") => "Страница перестала отвечать — открыто восстановление",
            (Lang::Ru, "pageRecovered") => "Страница перезагружена",
            (Lang::Ru, "addressBlocked") => "Адрес заблокирован",
            (Lang::Ru, "openedExternally") => "Открыто в другом приложении",
            (Lang::Ru, "imported") => "Импортировано закладок: {0}",
            (Lang::Ru, "importNone") => "Закладки не найдены",
            (Lang::Ru, "importFailed") => "Не удалось импортировать",
            _ => key,
        };
        raw.replace("{0}", arg)
    }

    fn record_history(&mut self, id: u32) {
        let Some(t) = self.tab_mut(id) else {
            return;
        };
        if util::internal_page(&t.url).is_some() || t.url == "about:blank" {
            return;
        }
        let url = t.url.clone();
        let title = if t.title.trim().is_empty() {
            util::display(&url)
        } else {
            t.title.clone()
        };
        let at = now_millis();
        if let Some(last) = self.profile.history.last_mut()
            && last.url == url
            && at.saturating_sub(last.at) < 30_000
        {
            last.at = at;
            self.profile.save();
            return;
        }
        self.profile.history.push(HistoryEntry { url, title, at });
        if self.profile.history.len() > 2000 {
            self.profile
                .history
                .drain(..self.profile.history.len() - 2000);
        }
        self.profile.save();
        self.push_history();
    }

    /// Импорт закладок из Chrome / Brave / Firefox: новые адреса добавляем,
    /// существующие не дублируем.
    fn import_bookmarks(&mut self, from: &str) {
        let Some(source) = importer::Source::parse(from) else {
            return;
        };
        let found = importer::import(source);
        let mut added = 0usize;
        for (title, url) in found {
            if self.profile.bookmarks.iter().any(|b| b.url == url) {
                continue;
            }
            let title = if title.trim().is_empty() {
                util::display(&url)
            } else {
                title
            };
            let id = self.profile.next_bookmark;
            self.profile.next_bookmark += 1;
            self.profile.bookmarks.push(Bookmark { id, title, url });
            added += 1;
        }
        if added > 0 {
            self.profile.save();
            self.push_bookmarks();
            self.push_state();
        }
        self.note = Some(if added > 0 {
            self.note_text("imported", &added.to_string())
        } else {
            self.note_text("importNone", "")
        });
    }

    fn key(&mut self, cmd: &str) {
        match cmd {
            "newtab" => {
                self.set_menu(false);
                self.new_tab(&util::internal("newtab"), true);
                let _ = self.toolbar.focus();
                let _ = self.toolbar.evaluate_script("focusAddr()");
            }
            "closetab" => self.close_tab(self.active),
            "focusaddr" => {
                let _ = self.toolbar.focus();
                let _ = self.toolbar.evaluate_script("focusAddr()");
            }
            "reload" => self.reload_active(),
            "back" => self.eval_active("history.back()"),
            "forward" => self.eval_active("history.forward()"),
            "nexttab" | "prevtab" => {
                if let Some(pos) = self.tabs.iter().position(|t| t.id == self.active) {
                    let n = self.tabs.len();
                    let to = if cmd == "nexttab" {
                        (pos + 1) % n
                    } else {
                        (pos + n - 1) % n
                    };
                    self.activate(self.tabs[to].id);
                }
            }
            _ => {}
        }
    }

    fn ipc(&mut self, from: Option<u32>, uri: String, body: String) {
        if body.len() > 4096 {
            return;
        }
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(&body) else {
            return;
        };
        let cmd = msg["cmd"].as_str().unwrap_or("");
        let trusted = util::internal_page(&uri).is_some();
        // Обычные сайты могут только сообщить о горячих клавишах, смене адреса и прогрессе.
        match cmd {
            "key" => {
                if let Some(v) = msg["v"].as_str() {
                    self.key(v);
                }
                return;
            }
            "loc" => {
                if let Some(id) = from {
                    if let Some(t) = self.tab_mut(id) {
                        t.url = uri;
                    }
                    self.push_state();
                }
                return;
            }
            "perf" => {
                if let Some(id) = from
                    && let (Some(bytes), Some(ms)) = (msg["bytes"].as_u64(), msg["ms"].as_u64())
                    && let Some(t) = self.tab_mut(id)
                {
                    t.bytes = bytes;
                    t.duration_ms = ms;
                }
                return;
            }
            "pong" => {
                if let Some(id) = from {
                    let _ = self.proxy.send_event(Ev::Pong(id));
                }
                return;
            }
            _ => {}
        }
        if !trusted {
            return;
        }
        let id_arg = msg["id"].as_u64().map(|v| v as u32);
        match (from, cmd) {
            (None, "ready") => self.push_state(),
            (None, "win") => match msg["v"].as_str() {
                Some("min") => self.host.window.set_minimized(true),
                Some("max") => {
                    let maximized = self.host.window.is_maximized();
                    self.host.window.set_maximized(!maximized);
                    resize_border(&self.host.window);
                    self.push_state();
                }
                Some("close") => {
                    let _ = self.proxy.send_event(Ev::Quit);
                }
                Some("drag") => {
                    let _ = self.host.window.drag_window();
                }
                _ => {}
            },
            (None, "new") | (Some(_), "new") => self.key("newtab"),
            (None, "close") => {
                if let Some(id) = id_arg {
                    self.close_tab(id)
                }
            }
            (None, "switch") => {
                if let Some(id) = id_arg {
                    self.activate(id)
                }
            }
            (None, "go") => self.go(self.active, msg["text"].as_str().unwrap_or("")),
            (None, "back") => self.key("back"),
            (None, "forward") => self.key("forward"),
            (None, "reload") => self.reload_active(),
            (None, "stop") => self.stop_active(),
            (None, "menu") => {
                if let Some(open) = msg["open"].as_bool() {
                    self.set_menu(open)
                }
            }
            (None, "page") => {
                self.set_menu(false);
                if let Some(page) = msg["page"].as_str() {
                    self.open_page(page)
                }
            }
            (None | Some(_), "settings") => self.set_settings(&msg),
            (None | Some(_), "import") => {
                if let Some(from) = msg["from"].as_str() {
                    self.import_bookmarks(from)
                }
            }
            (None | Some(_), "hist-clear") => {
                self.profile.history.clear();
                self.profile.save();
                self.push_history();
                self.note = Some(self.note_text("historyCleared", ""));
            }
            (Some(_), "hist-list") => self.push_history(),
            (Some(_), "bm-list") => self.push_bookmarks(),
            (Some(_), "bm-add-current") => self.add_current_bookmark(),
            (Some(tab), "recovery-retry") => self.retry_recovery(tab),
            (Some(tab), "recovery-close") => self.close_tab(tab),
            (Some(_), "bm-remove") => {
                if let Some(id) = id_arg {
                    self.profile.bookmarks.retain(|b| b.id != id);
                    self.profile.save();
                    self.push_bookmarks();
                    self.push_state();
                }
            }
            (Some(tab), "go") => self.go(tab, msg["text"].as_str().unwrap_or("")),
            (Some(_), "dl-list") => self.push_downloads(),
            (Some(_), "dl-open") | (Some(_), "dl-show") => {
                if let Some(d) = self
                    .downloads
                    .iter()
                    .find(|d| Some(d.id) == id_arg && d.state == 1)
                {
                    if cmd == "dl-open" {
                        util::open(d.path.as_os_str());
                    } else {
                        util::reveal(&d.path);
                    }
                }
            }
            (Some(_), "dl-remove") => {
                self.downloads
                    .retain(|d| Some(d.id) != id_arg || d.state == 0);
                self.push_downloads();
            }
            (Some(_), "dl-clear") => {
                self.downloads.retain(|d| d.state == 0);
                self.push_downloads();
            }
            _ => {}
        }
    }

    fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::Ipc(from, uri, body) => self.ipc(from, uri, body),
            Ev::Title(id, title) => {
                self.log(format!("title[{id}] = {title}"));
                if let Some(t) = self.tab_mut(id) {
                    t.title = title;
                }
                self.push_state();
            }
            Ev::Url(id, url) => {
                let changed = self.tab_mut(id).is_some_and(|t| {
                    t.url != url && {
                        t.url = url;
                        true
                    }
                });
                if changed {
                    self.push_state();
                }
            }
            Ev::Loading(id, loading) => {
                self.log(format!("loading[{id}] = {loading}"));
                if let Some(t) = self.tab_mut(id) {
                    t.loading = loading;
                    if loading {
                        t.started = Some(Instant::now());
                        t.bytes = 0;
                        t.duration_ms = 0;
                        t.last_pong = Instant::now();
                    } else {
                        t.started = None;
                        t.last_pong = Instant::now();
                    }
                }
                if !loading {
                    self.record_history(id);
                }
                self.push_state();
            }
            Ev::NavRejected(id, reason) => {
                self.log(format!("nav rejected [{id}] = {reason}"));
                if let Some(t) = self.tab_mut(id) {
                    t.loading = false;
                    t.started = None;
                }
                self.note = Some(self.note_text(reason, ""));
                self.push_state();
            }
            Ev::Pong(id) => {
                if let Some(t) = self.tab_mut(id) {
                    t.last_pong = Instant::now();
                }
            }
            Ev::Quit => {}
            Ev::OpenTab(url) => self.new_tab(&url, true),
            Ev::DlStart(url, path) => {
                self.log(format!("download start {url} -> {}", path.display()));
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".into());
                self.note = Some(self.note_text("downloadStarted", &name));
                self.downloads.push(Download {
                    id: self.next_dl,
                    name,
                    url,
                    path,
                    state: 0,
                });
                self.next_dl += 1;
                self.push_state();
                self.push_downloads();
            }
            Ev::DlDone(url, path, ok) => {
                self.log(format!("download done {url} ok={ok} path={path:?}"));
                let pos = self
                    .downloads
                    .iter()
                    .rposition(|d| d.state == 0 && (path.as_ref() == Some(&d.path) || d.url == url))
                    .or_else(|| self.downloads.iter().rposition(|d| d.state == 0));
                let mut finished_name = None;
                if let Some(d) = pos.and_then(|i| self.downloads.get_mut(i)) {
                    d.state = if ok { 1 } else { 2 };
                    if let Some(p) = path {
                        d.path = p;
                    }
                    finished_name = Some(d.name.clone());
                }
                if let Some(name) = finished_name {
                    self.note = Some(if ok {
                        self.note_text("downloaded", &name)
                    } else {
                        self.note_text("downloadFailed", &name)
                    });
                }
                self.push_state();
                self.push_downloads();
            }
        }
    }
}

fn icon() -> Option<Icon> {
    let img = image::load_from_memory(include_bytes!("../../assets/meow.png"))
        .ok()?
        .into_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}

fn main() {
    let debug = std::env::var_os("MEOW_DEBUG").is_some();
    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Meow")
        .with_decorations(false)
        .with_resizable(true)
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(480.0, 360.0))
        .with_window_icon(icon())
        .build(&event_loop)
        .expect("window");
    resize_border(&window);
    round_corners(&window);

    #[cfg(target_os = "linux")]
    let host = {
        use gtk::prelude::*;
        use tao::platform::unix::WindowExtUnix;
        let fixed = gtk::Fixed::new();
        window
            .default_vbox()
            .expect("gtk vbox")
            .pack_start(&fixed, true, true, 0);
        fixed.show_all();
        Host { window, fixed }
    };
    #[cfg(not(target_os = "linux"))]
    let host = Host { window };

    let data = util::data_dir();
    let _ = std::fs::create_dir_all(&data);
    let profile = Profile::load();
    let mut ctx = WebContext::new(Some(data));
    let (w, _) = host.size();

    let toolbar_init = format!(
        "{}\n{}",
        prelude(&profile),
        INJECT.replace("__BLOCKED__", "[]")
    );
    let p_ipc = proxy.clone();
    let toolbar_builder = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_bounds(rect(0.0, 0.0, w, TOOLBAR))
        .with_initialization_script(toolbar_init)
        .with_navigation_handler(|url| util::internal_page(&url).is_some())
        .with_ipc_handler(move |req| {
            let _ = p_ipc.send_event(Ev::Ipc(None, req.uri().to_string(), req.into_body()));
        })
        .with_url(util::internal("toolbar"));
    let toolbar_builder = shared(toolbar_builder, &proxy, true);
    let toolbar = host.build(toolbar_builder).expect("toolbar");
    set_native_theme(&toolbar, profile.settings.theme);
    raise_toolbar(&toolbar);

    let start = std::env::args()
        .nth(1)
        .map(|a| util::resolve(&a, profile.settings.engine))
        .unwrap_or_else(|| util::internal("newtab"));

    let mut app = App {
        host,
        ctx,
        proxy: proxy.clone(),
        toolbar,
        tabs: Vec::new(),
        active: 0,
        next: 1,
        last_content_tab: None,
        downloads: Vec::new(),
        next_dl: 1,
        note: None,
        blocked: util::blocklist_json(),
        profile,
        menu_open: false,
        debug,
    };
    app.relayout();
    app.new_tab(&start, true);

    let mut resize_at: Option<Instant> = None;
    let mut progress_at: Option<Instant> = None;
    let mut watchdog_at: Option<Instant> = None;
    event_loop.run(move |event, _, flow| {
        let now = Instant::now();
        if app.any_loading() {
            if progress_at.is_none() {
                progress_at = Some(now + Duration::from_millis(120));
            }
        } else {
            progress_at = None;
        }
        // Следим за страницей и после загрузки, иначе зависший JS останется навсегда.
        if watchdog_at.is_none() {
            watchdog_at = Some(now + PONG_INTERVAL);
        }
        let next = [resize_at, progress_at, watchdog_at]
            .into_iter()
            .flatten()
            .min();
        *flow = next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                resize_border(&app.host.window);
                app.relayout();
                resize_at = Some(now + Duration::from_millis(60));
            }
            Event::NewEvents(_) => {
                if resize_at.is_some_and(|t| now >= t) {
                    app.relayout();
                    resize_at = None;
                }
                if progress_at.is_some_and(|t| now >= t) {
                    app.push_state();
                    progress_at = Some(now + Duration::from_millis(120));
                }
                if watchdog_at.is_some_and(|t| now >= t) {
                    app.tick();
                    watchdog_at = Some(now + PONG_INTERVAL);
                }
            }
            Event::UserEvent(Ev::Quit) => *flow = ControlFlow::Exit,
            Event::UserEvent(ev) => app.handle(ev),
            _ => {}
        }
    });
}
