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
mod updater;
mod util;

use std::{
    borrow::Cow,
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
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
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

use state::{Bookmark, DownloadRecord, HistoryEntry, Lang, Profile, Theme, now_millis};

/// Начальная позиция WebView страницы, пока интерфейс не передал её точные границы.
const TOOLBAR: f64 = 90.0;
/// Дополнительная высота панели, пока открыто меню.
/// Долгая загрузка считается зависшей только после разумного сетевого таймаута.
const LOAD_TIMEOUT: Duration = Duration::from_secs(35);
/// Если активная страница не отвечает, её WebView заменяется внутренней страницей восстановления.
const PONG_TIMEOUT: Duration = Duration::from_secs(12);
const PONG_INTERVAL: Duration = Duration::from_secs(2);
const MAX_CATENGINE_FRAME: usize = 64 * 1024 * 1024;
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
    CatEngineMessage(String),
    CatEngineStopped(String),
    Quit,
    DlStart(String, PathBuf),
    DlDone(String, Option<PathBuf>, bool),
    UpdateChecked(Result<updater::Check, String>, bool),
    UpdateProgress(u64, u64),
    UpdateDownloaded(Result<PathBuf, String>, bool),
    UpdateNews(String, Result<updater::ReleaseNews, String>),
}

struct CatEngineHost {
    child: Child,
    input: ChildStdin,
}

impl CatEngineHost {
    fn start(proxy: EventLoopProxy<Ev>) -> Result<Self, String> {
        let current = std::env::current_exe().map_err(|e| e.to_string())?;
        let path = current.with_file_name(if cfg!(windows) {
            "MeowEngine.exe"
        } else {
            "MeowEngine"
        });
        let worker = current.with_file_name(if cfg!(windows) {
            "MeowJsWorker.exe"
        } else {
            "MeowJsWorker"
        });
        if !path.is_file() || !worker.is_file() {
            // `cargo run`/`cargo build --bin MeowBrowser` не собирают отдельные программы CatEngine.
            // В отладочной сборке достраиваем их в фоне, чтобы вторая попытка уже работала.
            let building = Self::build_companions_in_background();
            let command = "cargo build --bin MeowBrowser --bin MeowEngine --bin MeowJsWorker";
            return Err(if building {
                format!(
                    "CatEngine ещё не собран: {} — идёт сборка в фоне, повторите запрос через минуту (или выполните `{command}`)",
                    path.display()
                )
            } else {
                format!(
                    "CatEngine companion executable not found: {} — выполните `{command}`",
                    path.display()
                )
            });
        }

        let mut command = Command::new(&path);
        command
            .arg("--meow-engine-host")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }

        let mut child = command.spawn().map_err(|e| {
            format!("Could not start CatEngine at {}: {e}", path.display())
        })?;
        let Some(input) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("CatEngine input pipe could not be opened".into());
        };
        let Some(output) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("CatEngine output pipe could not be opened".into());
        };
        let reader = std::thread::Builder::new()
            .name("catengine-output".into())
            .spawn(move || {
                let mut output = BufReader::new(output);
                loop {
                    let mut line = Vec::new();
                    let size = (&mut output)
                        .take(MAX_CATENGINE_FRAME as u64 + 1)
                        .read_until(b'\n', &mut line);
                    match size {
                        Ok(0) => break,
                        Ok(size) if size <= MAX_CATENGINE_FRAME && line.ends_with(b"\n") => {
                            let message = match String::from_utf8(line) {
                                Ok(message) => message,
                                Err(_) => {
                                    let _ = proxy.send_event(Ev::CatEngineStopped(
                                        "CatEngine returned invalid UTF-8".into(),
                                    ));
                                    break;
                                }
                            };
                            if proxy.send_event(Ev::CatEngineMessage(message)).is_err() {
                                break;
                            }
                        }
                        Ok(_) => {
                            let _ = proxy.send_event(Ev::CatEngineStopped(
                                "CatEngine frame exceeded the 64 MiB limit".into(),
                            ));
                            break;
                        }
                        Err(error) => {
                            let _ = proxy.send_event(Ev::CatEngineStopped(format!(
                                "Could not read CatEngine output: {error}"
                            )));
                            break;
                        }
                    }
                }
                let _ = proxy.send_event(Ev::CatEngineStopped(
                    "CatEngine process stopped".into(),
                ));
            });
        if let Err(error) = reader {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("Could not start CatEngine output reader: {error}"));
        }
        Ok(Self { child, input })
    }

    /// Только для отладочной сборки из репозитория: запускает `cargo build` для MeowEngine и MeowJsWorker.
    /// Возвращает true, если сборка идёт (или только что запущена).
    fn build_companions_in_background() -> bool {
        use std::sync::atomic::{AtomicBool, Ordering};
        static RUNNING: AtomicBool = AtomicBool::new(false);
        if !cfg!(debug_assertions) {
            return false;
        }
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        if !manifest.is_file() {
            return false;
        }
        if RUNNING.swap(true, Ordering::SeqCst) {
            return true;
        }
        let spawned = std::thread::Builder::new()
            .name("catengine-build".into())
            .spawn(move || {
                let mut command = Command::new("cargo");
                command
                    .arg("build")
                    .arg("--manifest-path")
                    .arg(&manifest)
                    .args(["--bin", "MeowEngine", "--bin", "MeowJsWorker"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    command.creation_flags(0x08000000);
                }
                let _ = command.status();
                RUNNING.store(false, Ordering::SeqCst);
            });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::SeqCst);
            return false;
        }
        true
    }

    fn send(&mut self, message: &serde_json::Value) -> std::io::Result<()> {
        serde_json::to_writer(&mut self.input, message)?;
        self.input.write_all(b"\n")?;
        self.input.flush()
    }
}

impl Drop for CatEngineHost {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Tab {
    id: u32,
    ui_id: Option<u64>,
    view: WebView,
    title: String,
    url: String,
    native_url: String,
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
    started_at: u64,
    size: u64,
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

fn is_web_url(value: &str) -> bool {
    url::Url::parse(value)
        .is_ok_and(|parsed| matches!(parsed.scheme(), "http" | "https"))
}

fn is_catengine_url(value: &str) -> bool {
    (is_web_url(value) && matches!(util::navigation(value), Nav::Allow))
        || matches!(
            value.split('#').next(),
            Some("meow://engine" | "meow://js")
        )
}

/// Настройки и словари, доступные каждому WebView до загрузки страницы.
fn prelude(profile: &Profile) -> String {
    let settings = serde_json::json!({
        "theme": profile.settings.theme,
        "lang": profile.settings.lang,
        "engine": profile.settings.engine,
        "version": env!("CARGO_PKG_VERSION"),
    });
    // Только внутренние страницы Meow: на обычных сайтах не должно появляться ни наших глобалов
    // (`M`, `meowSettings`), ни атрибутов data-theme/data-lang на <html>: они ломают CSS сайтов.
    format!(
        "if(location.protocol==='meow:'||location.hostname==='meow.localhost'){{\nwindow.meowSettings={settings};\n{COMMON}\n}}"
    )
}

fn serve(path: &str) -> Response<Cow<'static, [u8]>> {
    let page = path.trim_matches('/');
    let page = page.strip_prefix("app/").unwrap_or(page);
    let (mime, body): (&str, Cow<'static, [u8]>) = match page {
        "toolbar" => (
            "text/html; charset=utf-8",
            include_bytes!("../../frontend/web/index.html").as_slice().into(),
        ),
        "style.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../../frontend/web/style.css").as_slice().into(),
        ),
        "fonts/InterVariable.woff2" => (
            "font/woff2",
            include_bytes!("../../frontend/web/fonts/InterVariable.woff2")
                .as_slice()
                .into(),
        ),
        "app.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../../frontend/web/app.js").as_slice().into(),
        ),
        "surface.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../../frontend/web/surface.js").as_slice().into(),
        ),
        "meow.png" => (
            "image/png",
            include_bytes!("../../frontend/web/meow.png").as_slice().into(),
        ),
        "meow2.png" => (
            "image/png",
            include_bytes!("../../frontend/web/meow2.png").as_slice().into(),
        ),
        "furry.png" | "assets/furry-transparent.png" => (
            "image/png",
            include_bytes!(concat!(env!("OUT_DIR"), "/furry.png")).as_slice().into(),
        ),
        "furry-blue.png" => (
            "image/png",
            include_bytes!(concat!(env!("OUT_DIR"), "/furry-blue.png")).as_slice().into(),
        ),
        "furry-green.png" => (
            "image/png",
            include_bytes!(concat!(env!("OUT_DIR"), "/furry-green.png")).as_slice().into(),
        ),
        "furry-red.png" => (
            "image/png",
            include_bytes!(concat!(env!("OUT_DIR"), "/furry-red.png")).as_slice().into(),
        ),
        "furry-yellow.png" => (
            "image/png",
            include_bytes!(concat!(env!("OUT_DIR"), "/furry-yellow.png")).as_slice().into(),
        ),
        "guide.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../../frontend/web/guide.html").as_slice().into(),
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
            "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' meow: http://meow.localhost https: data:; media-src https: http: blob:; object-src 'none'; base-uri 'none'",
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
        Theme::Dark => wry::Theme::Dark,
        Theme::Light | Theme::Winter | Theme::Summer | Theme::Furry => wry::Theme::Light,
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

/// Сайт перекрывает оболочку только в измеренной области содержимого.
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

/// Keep the independently rendered website visible around chrome popups.
#[cfg(windows)]
fn clip_page_overlays(
    view: &WebView,
    bounds: (f64, f64, f64, f64),
    overlays: &[(f64, f64, f64, f64)],
    shape: &[(f64, f64, f64, f64)],
    scale: f64,
) {
    use windows_sys::Win32::Graphics::Gdi::{
        CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RGN_DIFF, RGN_OR,
        SetWindowRgn,
    };
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

    unsafe {
        let hwnd = view.hwnd().0;
        if overlays.is_empty() && shape.is_empty() {
            let _ = SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            return;
        }

        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return;
        }
        let region = CreateRectRgn(0, 0, rect.right - rect.left, rect.bottom - rect.top);
        if region.is_null() {
            return;
        }

        let (page_x, page_y, _, _) = bounds;
        for &(x, y, width, height) in overlays {
            let left = ((x - page_x) * scale).floor() as i32;
            let top = ((y - page_y) * scale).floor() as i32;
            let right = ((x + width - page_x) * scale).ceil() as i32;
            let bottom = ((y + height - page_y) * scale).ceil() as i32;
            let radius = (14.0 * scale).round() as i32;
            let cutout = CreateRoundRectRgn(left, top, right, bottom, radius, radius);
            if !cutout.is_null() {
                let _ = CombineRgn(region, region, cutout, RGN_DIFF);
                let _ = DeleteObject(cutout as _);
            }
        }
        // Питомец вырезается по контуру (набор прямоугольников без скруглений),
        // поэтому вокруг него остаётся сама страница, а не фон окна.
        if !shape.is_empty() {
            let pet = CreateRectRgn(0, 0, 0, 0);
            if !pet.is_null() {
                for &(x, y, width, height) in shape {
                    let left = ((x - page_x) * scale).floor() as i32;
                    let top = ((y - page_y) * scale).floor() as i32;
                    let right = ((x + width - page_x) * scale).ceil() as i32;
                    let bottom = ((y + height - page_y) * scale).ceil() as i32;
                    let part = CreateRectRgn(left, top, right.max(left + 1), bottom.max(top + 1));
                    if !part.is_null() {
                        let _ = CombineRgn(pet, pet, part, RGN_OR);
                        let _ = DeleteObject(part as _);
                    }
                }
                let _ = CombineRgn(region, region, pet, RGN_DIFF);
                let _ = DeleteObject(pet as _);
            }
        }
        // Windows owns the region after a successful SetWindowRgn.
        if SetWindowRgn(hwnd, region, 1) == 0 {
            let _ = DeleteObject(region as _);
        }
    }
}

#[cfg(not(windows))]
fn clip_page_overlays(
    _view: &WebView,
    _bounds: (f64, f64, f64, f64),
    _overlays: &[(f64, f64, f64, f64)],
    _shape: &[(f64, f64, f64, f64)],
    _scale: f64,
) {}

struct App {
    host: Host,
    ctx: WebContext,
    proxy: EventLoopProxy<Ev>,
    toolbar: WebView,
    tabs: Vec<Tab>,
    active: u32,
    next: u32,
    content_bounds: (f64, f64, f64, f64),
    active_remote: bool,
    active_cat_engine: bool,
    cat_engine_epoch: u64,
    cat_engine: Option<CatEngineHost>,
    /// Последняя обычная страница перед переходом в разделы браузера (например, Закладки).
    last_content_tab: Option<u32>,
    downloads: Vec<Download>,
    next_dl: u32,
    note: Option<String>,
    blocked: String,
    profile: Profile,
    /// Раскрыто меню — панель временно становится выше, чтобы popup не обрезался.
    menu_open: bool,
    overlays: Vec<(f64, f64, f64, f64)>,
    /// Контур питомца поверх сайта: набор прямоугольников в координатах окна.
    pet_shape: Vec<(f64, f64, f64, f64)>,
    /// Масштаб страницы по вкладкам (Ctrl+плюс / Ctrl+минус / Ctrl+0).
    zoom: std::collections::HashMap<u32, f64>,
    update_release: Option<updater::Release>,
    update_checking: bool,
    update_cancel: Option<Arc<AtomicBool>>,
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

    fn relayout(&self) {
        let (w, h) = self.host.size();
        let _ = self.toolbar.set_bounds(rect(0.0, 0.0, w, h));
        let (x, y, width, height) = self.content_bounds;
        for t in &self.tabs {
            let _ = t.view.set_bounds(rect(x, y, width.min(w - x), height.min(h - y)));
        }
        self.raise_layers();
    }

    fn raise_layers(&self) {
        raise_toolbar(&self.toolbar);
        if self.active_remote {
            if let Some(tab) = self.tabs.iter().find(|t| t.id == self.active) {
                clip_page_overlays(&tab.view, self.content_bounds, &self.overlays, &self.pet_shape, self.host.window.scale_factor());
                raise_page(&tab.view);
            }
        }
    }

    fn set_content_bounds(&mut self, x: f64, y: f64, width: f64, height: f64) {
        if ![x, y, width, height]
            .into_iter()
            .all(|value| value.is_finite())
            || width < 1.0
            || height < 1.0
        {
            return;
        }
        let (window_width, window_height) = self.host.size();
        let x = x.clamp(0.0, window_width - 1.0);
        let y = y.clamp(0.0, window_height - 1.0);
        self.content_bounds = (
            x,
            y,
            width.min(window_width - x),
            height.min(window_height - y),
        );
        if self.active_cat_engine {
            let (_, _, width, height) = self.content_bounds;
            self.engine_command(
                serde_json::json!({
                    "type": "viewport",
                    "width": width.round().clamp(1.0, 2560.0) as u32,
                    "height": height.round().clamp(1.0, 1600.0) as u32,
                }),
                false,
            );
        }
        self.relayout();
    }

    fn engine_command(&mut self, message: serde_json::Value, start: bool) {
        if self.cat_engine.is_none() && start {
            match CatEngineHost::start(self.proxy.clone()) {
                Ok(engine) => self.cat_engine = Some(engine),
                Err(error) => {
                    self.note = Some(self.note_text("catEngineUnavailable", &error));
                    self.push_state();
                    return;
                }
            }
        }
        let result = match self.cat_engine.as_mut() {
            Some(engine) => engine.send(&message),
            None => return,
        };
        if let Err(error) = result {
            self.cat_engine = None;
            self.active_cat_engine = false;
            self.note = Some(self.note_text("catEngineStopped", &error.to_string()));
            self.push_state();
        }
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
        let (x, y, width, height) = self.content_bounds;
        let p = self.proxy.clone();
        let (p_title, p_load, p_win, p_nav, p_ipc) =
            (p.clone(), p.clone(), p.clone(), p.clone(), p);
        let script = format!(
            "{}\n{}",
            prelude(&self.profile),
            INJECT.replace("__BLOCKED__", &self.blocked),
        );
        let builder = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_bounds(rect(x, y, width, height))
            .with_visible(false)
            .with_hotkeys_zoom(true)
            // F12 / Ctrl+Shift+I и «Просмотр кода» в меню страницы.
            .with_devtools(true)
            // На Windows wry при включённом clipboard молча разрешает сайтам чтение буфера,
            // поэтому включаем только там, где это лишь разрешает execCommand copy/paste.
            .with_clipboard(cfg!(target_os = "linux"))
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
        #[cfg(windows)]
        let builder = builder
            .with_browser_accelerator_keys(false)
            .with_default_context_menus(false);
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
            ui_id: None,
            view,
            title: String::new(),
            url: url.to_string(),
            native_url: url.to_string(),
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
        self.active_remote = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .is_some_and(|t| is_web_url(&t.url));
        for t in &self.tabs {
            let _ = t.view.set_visible(t.id == id && self.active_remote);
        }
        if self.active_remote && let Some(t) = self.tabs.iter().find(|t| t.id == id) {
            let _ = t.view.focus();
        }
        self.raise_layers();
        self.push_state();
        self.push_bookmarks();
    }

    fn add_ui_tab(&mut self, ui_id: u64) -> bool {
        let id = self.next;
        self.next += 1;
        let Some(view) = self.make_view(id, "about:blank") else {
            self.next = self.next.saturating_sub(1);
            return false;
        };
        self.tabs.push(Tab {
            id,
            ui_id: Some(ui_id),
            view,
            title: String::new(),
            url: "about:blank".into(),
            native_url: "about:blank".into(),
            loading: false,
            started: None,
            bytes: 0,
            duration_ms: 0,
            last_pong: Instant::now(),
            restore_url: None,
        });
        true
    }

    fn sync_ui(&mut self, ui_id: u64, url: &str, live: &[u64], renderer: &str, epoch: u64, history: &str, color_scheme: &str) {
        if live.is_empty() || live.len() > 512 || !live.contains(&ui_id) {
            return;
        }
        let mut unique = live.to_vec();
        unique.sort_unstable();
        unique.dedup();
        if unique.len() != live.len() {
            return;
        }

        self.tabs
            .retain(|tab| tab.ui_id.is_none_or(|id| live.contains(&id)));

        for id in live {
            if self.tabs.iter().any(|tab| tab.ui_id == Some(*id)) {
                continue;
            }
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.ui_id.is_none()) {
                tab.ui_id = Some(*id);
            } else if !self.add_ui_tab(*id) {
                return;
            }
        }

        self.tabs.sort_by_key(|tab| {
            live.iter()
                .position(|id| Some(*id) == tab.ui_id)
                .unwrap_or(usize::MAX)
        });
        let Some(active_id) = self
            .tabs
            .iter()
            .find(|tab| tab.ui_id == Some(ui_id))
            .map(|tab| tab.id)
        else {
            return;
        };
        self.active = active_id;
        // Renderer selection is authoritative: CatEngine-owned navigations never
        // silently switch to the platform WebView, including unsupported pages.
        self.active_cat_engine = renderer == "catengine" && is_catengine_url(url);
        self.cat_engine_epoch = epoch;
        self.active_remote = !self.active_cat_engine
            && !url.is_empty()
            && is_web_url(url)
            && matches!(util::navigation(url), Nav::Allow)
            && renderer != "catengine";

        if self.active_cat_engine {
            if is_web_url(url) {
                self.last_content_tab = Some(active_id);
            }
            if let Some(tab) = self.tab_mut(active_id) {
                tab.url = url.to_owned();
                if !matches!(history, "push_state" | "replace_state") {
                    tab.loading = true;
                    tab.started = Some(Instant::now());
                    tab.bytes = 0;
                    tab.duration_ms = 0;
                }
            }
            self.engine_command(
                serde_json::json!({
                    "type": "show",
                    "id": ui_id,
                    "url": url,
                    "live": live,
                    "epoch": epoch,
                    "history": history,
                    "color_scheme": color_scheme,
                }),
                true,
            );
            let (_, _, width, height) = self.content_bounds;
            self.engine_command(
                serde_json::json!({
                    "type": "viewport",
                    "width": width.round().clamp(1.0, 2560.0) as u32,
                    "height": height.round().clamp(1.0, 1600.0) as u32,
                }),
                false,
            );
        } else if self.active_remote {
            self.last_content_tab = Some(active_id);
            let Some(tab) = self.tab_mut(active_id) else {
                return;
            };
            if tab.native_url != url {
                tab.url = url.to_owned();
                tab.native_url = url.to_owned();
                tab.loading = true;
                tab.started = Some(Instant::now());
                tab.bytes = 0;
                tab.duration_ms = 0;
                tab.last_pong = Instant::now();
                let _ = tab.view.load_url(url);
            } else {
                tab.url = url.to_owned();
            }
        } else if !url.is_empty() && renderer != "catengine" {
            self.note = Some(self.note_text("addressBlocked", ""));
        }

        if !self.active_cat_engine && self.cat_engine.is_some() {
            self.engine_command(
                serde_json::json!({
                    "type": "show",
                    "id": ui_id,
                    "url": "",
                    "live": live,
                    "epoch": epoch,
                }),
                false,
            );
        }

        for tab in &self.tabs {
            let _ = tab
                .view
                .set_visible(tab.id == active_id && self.active_remote);
        }
        if self.active_remote && let Some(tab) = self.tabs.iter().find(|t| t.id == active_id) {
            let _ = tab.view.focus();
        } else {
            let _ = self.toolbar.focus();
        }
        self.relayout();
        self.push_state();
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
            let _ = self.proxy.send_event(Ev::Quit);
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
            t.native_url = t.url.clone();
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
        t.native_url = url.to_string();
        t.title = title;
        t.restore_url = restore_url;
        t.loading = true;
        t.started = Some(Instant::now());
        t.bytes = 0;
        t.duration_ms = 0;
        t.last_pong = Instant::now();
        if active {
            let _ = t.view.set_visible(self.active_remote);
            if self.active_remote {
                let _ = t.view.focus();
            }
        }
        self.raise_layers();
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
            .filter(|t| {
                // Страница, чей JS ещё отвечает (идёт heartbeat), просто грузится долго: не трогаем.
                t.restore_url.is_none()
                    && t.loading
                    && t.started.is_some_and(|s| s.elapsed() > LOAD_TIMEOUT)
                    && t.last_pong.elapsed() > PONG_TIMEOUT
            })
            .map(|t| t.id)
            .collect();
        for id in stalled {
            self.log(format!("load timeout [{id}]"));
            self.enter_recovery(id, "timeout");
        }
        let dead = self.active_remote.then(|| {
            self.tabs
                .iter()
                .find(|t| t.id == self.active && !t.loading && t.url != "about:blank")
                .filter(|t| t.restore_url.is_none() && t.last_pong.elapsed() > PONG_TIMEOUT)
                .map(|t| t.id)
        }).flatten();
        if let Some(id) = dead {
            self.log(format!("page unresponsive [{id}]"));
            self.enter_recovery(id, "unresponsive");
            return;
        }
        self.raise_layers();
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
                    "uiId": t.ui_id,
                    "title": title,
                    "url": util::display(&t.url),
                    "loading": t.loading,
                    "empty": empty,
                    "bookmarked": self.profile.bookmarks.iter().any(|b| b.url == t.url),
                    "pct": pct,
                    "speed": speed,
                })
            })
            .collect();
        let state = serde_json::json!({
            "tabs": tabs,
            "active": self.active,
            "dlActive": self.downloads.iter().any(|d| d.state == 0),
            "dlCount": self.downloads.iter().filter(|d| d.state == 0).count(),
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
            .map(|d| serde_json::json!({"id": d.id, "name": d.name, "url": d.url, "path": d.path.to_string_lossy(), "started_at": d.started_at, "size": d.size, "state": d.state}))
            .collect();
        self.post_internal("downloads", "meowDownloads", serde_json::Value::Array(list.clone()));
        let js = format!(
            "window.meowDownloads&&window.meowDownloads({})",
            serde_json::Value::Array(list)
        );
        let _ = self.toolbar.evaluate_script(&js);
    }

    fn sync_download_profile(&mut self) {
        self.profile.downloads = self
            .downloads
            .iter()
            .map(|d| DownloadRecord {
                id: d.id,
                name: d.name.clone(),
                url: d.url.clone(),
                path: d.path.clone(),
                state: d.state,
                started_at: d.started_at,
                size: d.size,
            })
            .collect();
        self.profile.next_download = self.next_dl;
        self.profile.save();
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

    fn toggle_bookmark(&mut self, tab_id: u32) {
        let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) else {
            return;
        };
        if util::internal_page(&tab.url).is_some() || tab.url == "about:blank" {
            self.note = Some(self.note_text("bookmarkNoPage", ""));
            self.push_state();
            return;
        }
        let url = tab.url.clone();
        if let Some(index) = self.profile.bookmarks.iter().position(|b| b.url == url) {
            self.profile.bookmarks.remove(index);
            self.note = Some(self.note_text("bookmarkRemoved", ""));
        } else {
            let title = if tab.title.trim().is_empty() {
                util::display(&url)
            } else {
                tab.title.clone()
            };
            let id = self.profile.next_bookmark;
            self.profile.next_bookmark = self.profile.next_bookmark.saturating_add(1);
            self.profile.bookmarks.push(Bookmark { id, title, url });
            self.note = Some(self.note_text("bookmarkAdded", ""));
        }
        self.profile.save();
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
            (Lang::En, "catEngineUnavailable") => "CatEngine unavailable: {0}",
            (Lang::En, "catEngineStopped") => "CatEngine stopped: {0}",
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
            (Lang::Ru, "catEngineUnavailable") => "CatEngine недоступен: {0}",
            (Lang::Ru, "catEngineStopped") => "CatEngine остановлен: {0}",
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

    fn ui_command(&self, command: &str) {
        let command = match command {
            "newtab" => "new",
            "closetab" => "close",
            "focusaddr" => "address",
            "nexttab" => "next",
            "prevtab" => "previous",
            other => other,
        };
        let value = serde_json::to_string(command).expect("command string");
        let _ = self.toolbar.evaluate_script(&format!(
            "window.meowBrowserCommand&&window.meowBrowserCommand({value})"
        ));
    }

    fn update_message(&self, message: serde_json::Value) {
        if let Ok(value) = serde_json::to_string(&message) {
            let _ = self.toolbar.evaluate_script(&format!(
                "window.meowUpdateEvent&&window.meowUpdateEvent({value})"
            ));
        }
    }

    fn check_updates(&mut self, silent: bool) {
        if !cfg!(windows) {
            self.update_message(serde_json::json!({
                "type": "error",
                "silent": silent,
                "message": "In-app updates are currently supported on Windows only."
            }));
            return;
        }
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_message(serde_json::json!({ "type": "checking", "silent": silent }));
        let proxy = self.proxy.clone();
        let result = std::thread::Builder::new()
            .name("meow-update-check".into())
            .spawn(move || {
                let result = updater::check_latest();
                let _ = proxy.send_event(Ev::UpdateChecked(result, silent));
            });
        if let Err(error) = result {
            self.update_checking = false;
            self.update_message(serde_json::json!({
                "type": "error",
                "silent": silent,
                "message": format!("Could not start update check: {error}")
            }));
        }
    }

    fn download_update(&mut self) {
        if !cfg!(windows) {
            self.update_message(serde_json::json!({
                "type": "error",
                "message": "In-app updates are currently supported on Windows only."
            }));
            return;
        }
        if self.update_cancel.is_some() {
            return;
        }
        let Some(release) = self.update_release.clone() else {
            self.update_message(serde_json::json!({
                "type": "error",
                "message": "Check for updates before starting a download."
            }));
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.update_cancel = Some(cancel.clone());
        self.update_message(serde_json::json!({
            "type": "downloading",
            "version": release.version,
            "downloaded": 0,
            "total": release.size
        }));
        let proxy = self.proxy.clone();
        let worker_cancel = cancel.clone();
        let result = std::thread::Builder::new()
            .name("meow-update-download".into())
            .spawn(move || {
                let mut last_reported = 0u64;
                let result = updater::download(&release, &worker_cancel, |downloaded, total| {
                    if downloaded.saturating_sub(last_reported) >= 256 * 1024
                        || downloaded == total
                    {
                        last_reported = downloaded;
                        let _ = proxy.send_event(Ev::UpdateProgress(downloaded, total));
                    }
                });
                let canceled = worker_cancel.load(Ordering::Relaxed);
                let _ = proxy.send_event(Ev::UpdateDownloaded(result, canceled));
            });
        if let Err(error) = result {
            self.update_cancel = None;
            self.update_message(serde_json::json!({
                "type": "error",
                "message": format!("Could not start update download: {error}")
            }));
        }
    }

    fn key(&mut self, cmd: &str) {
        match cmd {
            "newtab" | "closetab" | "focusaddr" | "find" | "reload" | "back" | "forward"
            | "nexttab" | "prevtab" | "reopen" | "bookmark" | "home" | "history"
            | "bookmarks" | "settings" | "downloads" | "duplicate" => self.ui_command(cmd),
            // Ctrl+1…9: «tab:1» … «tab:9»; страницы присылают только такие строки.
            c if c.len() == 5
                && c.starts_with("tab:")
                && matches!(c.as_bytes()[4], b'1'..=b'9') =>
            {
                self.ui_command(c)
            }
            // Системные горячие клавиши WebView отключены, поэтому масштаб задаётся здесь.
            "zoomin" | "zoomout" | "zoomreset" => {
                let active = self.active;
                if self.active_remote
                    && let Some(tab) = self.tabs.iter().find(|t| t.id == active)
                {
                    let level = self.zoom.entry(active).or_insert(1.0);
                    *level = match cmd {
                        "zoomin" => (*level + 0.1).min(3.0),
                        "zoomout" => (*level - 0.1).max(0.3),
                        _ => 1.0,
                    };
                    *level = (*level * 10.0).round() / 10.0;
                    let _ = tab.view.zoom(*level);
                }
            }
            "devtools" => {
                if self.active_remote
                    && let Some(t) = self.tabs.iter().find(|t| t.id == self.active)
                {
                    if t.view.is_devtools_open() {
                        t.view.close_devtools();
                    } else {
                        t.view.open_devtools();
                    }
                }
            }
            _ => {}
        }
    }

    fn ipc(&mut self, from: Option<u32>, uri: String, body: String) {
        // Контур питомца приходит только от доверенного интерфейса и может быть крупнее.
        let limit = if from.is_none() { 96 * 1024 } else { 16 * 1024 };
        if body.len() > limit {
            return;
        }
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(&body) else {
            return;
        };
        let cmd = msg["cmd"].as_str().unwrap_or("");
        let trusted = util::internal_page(&uri).is_some();
        // Обычные сайты могут только сообщить о горячих клавишах, смене адреса и прогрессе.
        match cmd {
            "find-page" => {
                if from.is_some() {
                    return;
                }
                let query = msg["query"].as_str().unwrap_or("").chars().take(512).collect::<String>();
                let forward = msg["forward"].as_bool().unwrap_or(true);
                if let Some(t) = self.tabs.iter().find(|t| t.id == self.active) {
                    if self.active_remote {
                        let escaped = serde_json::to_string(&query).unwrap_or_else(|_| "\"\"".into());
                        let script = format!(
                            "(()=>{{const q={escaped};try{{window.find(q,false,false,{forward},false,false,false,false);return true}}catch(e){{return false}}}})()"
                        );
                        let _ = t.view.evaluate_script(&script);
                    }
                }
                return;
            }
            "key" => {
                if let Some(v) = msg["v"].as_str() {
                    self.key(v);
                }
                return;
            }
            "ui-dismiss" => {
                if from == Some(self.active) && !self.overlays.is_empty() {
                    self.overlays.clear();
                    self.raise_layers();
                    self.ui_command("dismiss");
                }
                return;
            }
            "loc" => {
                if let Some(id) = from {
                    if let Some(t) = self.tab_mut(id) {
                        t.url = uri.clone();
                        t.native_url = uri;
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
            "page-context" => {
                if from == Some(self.active) && self.active_remote && msg["selection"].is_string() {
                    let (x, y, _, _) = self.content_bounds;
                    let context = serde_json::json!({
                        "x": msg["x"].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0) + x,
                        "y": msg["y"].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0) + y,
                        "selection": msg["selection"].as_str().unwrap_or("").chars().take(4096).collect::<String>(),
                        "link": msg["link"].as_str().unwrap_or("").chars().take(4096).collect::<String>(),
                        "image": msg["image"].as_str().unwrap_or("").chars().take(4096).collect::<String>(),
                    });
                    if let Ok(context) = serde_json::to_string(&context) {
                        let _ = self.toolbar.evaluate_script(&format!(
                            "window.meowPageContext&&window.meowPageContext({context})"
                        ));
                    }
                }
                return;
            }
            "page-context-select-all" => {
                if from.is_none()
                    && self.active_remote
                    && let Some(tab) = self.tabs.iter().find(|tab| tab.id == self.active)
                {
                    let _ = tab
                        .view
                        .evaluate_script("document.execCommand('selectAll')");
                }
                return;
            }
            _ => {}
        }
        if !trusted {
            return;
        }
        if from.is_none() && cmd == "update-check" {
            self.check_updates(msg["silent"].as_bool().unwrap_or(false));
            return;
        }
        if from.is_none() && cmd == "update-install" {
            self.download_update();
            return;
        }
        if from.is_none() && cmd == "update-cancel" {
            if let Some(cancel) = &self.update_cancel {
                cancel.store(true, Ordering::Relaxed);
            }
            return;
        }
        if from.is_none() && cmd == "update-news" {
            let Some(lang @ ("en" | "ru")) = msg["lang"].as_str() else { return; };
            let lang = lang.to_owned();
            let proxy = self.proxy.clone();
            let worker_lang = lang.clone();
            if let Err(error) = std::thread::Builder::new().name("meow-update-news".into()).spawn(move || {
                let result = updater::release_news(&worker_lang);
                let _ = proxy.send_event(Ev::UpdateNews(worker_lang, result));
            }) {
                self.update_message(serde_json::json!({"type":"news", "lang":lang, "error":error.to_string()}));
            }
            return;
        }
        let id_arg = msg["id"].as_u64().map(|v| v as u32);
        if from.is_none() && cmd == "ui-show" {
            let Some(ui_id) = msg["id"].as_u64() else {
                return;
            };
            let Some(live) = msg["live"].as_array() else {
                return;
            };
            let Some(live) = live.iter().map(serde_json::Value::as_u64).collect::<Option<Vec<_>>>()
            else {
                return;
            };
            if let Some(url) = msg["url"].as_str() {
                self.sync_ui(
                    ui_id,
                    url,
                    &live,
                    msg["renderer"].as_str().unwrap_or("webview"),
                    msg["epoch"].as_u64().unwrap_or(0),
                    msg["history"].as_str().unwrap_or(""),
                    msg["color_scheme"].as_str().unwrap_or("light"),
                );
            }
            return;
        }
        if from.is_none() && cmd == "engine-input" {
            if !self.active_cat_engine {
                return;
            }
            let Some(mut event) = msg["event"].as_object().cloned() else {
                return;
            };
            if event.get("epoch").and_then(serde_json::Value::as_u64)
                != Some(self.cat_engine_epoch)
            {
                return;
            }
            event.insert(
                "type".into(),
                serde_json::Value::String("input".into()),
            );
            self.engine_command(serde_json::Value::Object(event), false);
            return;
        }
        if from.is_none() && cmd == "ui-overlay" {
            self.overlays = msg["rects"]
                .as_array()
                .into_iter()
                .flatten()
                .take(8)
                .filter_map(|rect| {
                    let x = rect["x"].as_f64()?;
                    let y = rect["y"].as_f64()?;
                    let width = rect["width"].as_f64()?;
                    let height = rect["height"].as_f64()?;
                    ([x, y, width, height].into_iter().all(|v| v.is_finite() && v.abs() <= 32768.0)
                        && width > 0.0 && height > 0.0)
                        .then_some((x, y, width, height))
                })
                .collect();
            self.pet_shape = msg["shape"]
                .as_array()
                .into_iter()
                .flatten()
                .take(600)
                .filter_map(|rect| {
                    let rect = rect.as_array()?;
                    let [x, y, width, height] =
                        [0, 1, 2, 3].map(|i| rect.get(i).and_then(|v| v.as_f64()));
                    let (x, y, width, height) = (x?, y?, width?, height?);
                    ([x, y, width, height].into_iter().all(|v| v.is_finite() && v.abs() <= 32768.0)
                        && width > 0.0 && height > 0.0)
                        .then_some((x, y, width, height))
                })
                .collect();
            self.raise_layers();
            return;
        }
        if from.is_none() && cmd == "ui-bounds" {
            if let (Some(x), Some(y), Some(width), Some(height)) = (
                msg["x"].as_f64(),
                msg["y"].as_f64(),
                msg["width"].as_f64(),
                msg["height"].as_f64(),
            ) {
                self.set_content_bounds(x, y, width, height);
            }
            return;
        }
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
            (None, "reload") => {
                if self.active_cat_engine {
                    self.engine_command(serde_json::json!({"type": "reload"}), false);
                } else {
                    self.reload_active();
                }
            }
            (None, "page-context-open") => {
                if let Some(url) = msg["url"].as_str()
                    && matches!(util::navigation(url), Nav::Allow)
                {
                    self.new_tab(url, true);
                }
            }
            (None, "stop") => self.stop_active(),
            (None, "bm-toggle") => self.toggle_bookmark(self.active),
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
                self.sync_download_profile();
                self.push_downloads();
            }
            (Some(_), "dl-clear") => {
                self.downloads.retain(|d| d.state == 0);
                self.sync_download_profile();
                self.push_downloads();
            }
            _ => {}
        }
    }

    fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::Ipc(from, uri, body) => self.ipc(from, uri, body),
            Ev::CatEngineMessage(line) => {
                let Ok(message) = serde_json::from_str::<serde_json::Value>(&line) else {
                    self.note = Some(self.note_text("catEngineStopped", "invalid message"));
                    self.push_state();
                    return;
                };
                let mut changed = false;
                let mut finished_tab = None;
                if message["type"] == "frame" || message["type"] == "address" {
                    if let Some(ui_id) = message["id"].as_u64()
                        && let Some(tab) = self.tabs.iter_mut().find(|t| t.ui_id == Some(ui_id))
                    {
                        if let Some(url) = message["url"].as_str()
                            && tab.url != url
                        {
                            tab.url = url.to_owned();
                            changed = true;
                        }
                        if let Some(title) = message["title"].as_str()
                            && tab.title != title
                        {
                            tab.title = title.to_owned();
                            changed = true;
                        }
                        if let Some(loading) = message["loading"].as_bool()
                            && tab.loading != loading
                        {
                            tab.loading = loading;
                            if !loading {
                                tab.started = None;
                                finished_tab = Some(tab.id);
                            }
                            changed = true;
                        }
                    }
                } else if message["type"] == "loading"
                    && let Some(ui_id) = message["id"].as_u64()
                    && let Some(tab) = self.tabs.iter_mut().find(|t| t.ui_id == Some(ui_id))
                {
                    if !tab.loading {
                        tab.loading = true;
                        tab.started = Some(Instant::now());
                        changed = true;
                    }
                }
                if let Some(id) = finished_tab {
                    self.record_history(id);
                }
                if changed {
                    self.push_state();
                }
                if let Ok(value) = serde_json::to_string(&message) {
                    let _ = self.toolbar.evaluate_script(&format!(
                        "window.meowEngineListener&&window.meowEngineListener({value})"
                    ));
                }
            }
            Ev::CatEngineStopped(error) => {
                if self.cat_engine.take().is_some() && self.active_cat_engine {
                    self.active_cat_engine = false;
                    self.note = Some(self.note_text("catEngineStopped", &error));
                    self.push_state();
                }
            }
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
                        t.native_url = t.url.clone();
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
            Ev::OpenTab(url) => {
                let url = serde_json::to_string(&url).expect("URL string");
                let _ = self.toolbar.evaluate_script(&format!(
                    "window.meowOpenUrl&&window.meowOpenUrl({url})"
                ));
            }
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
                    started_at: now_millis(),
                    size: 0,
                    state: 0,
                });
                self.next_dl += 1;
                self.push_state();
                self.push_downloads();
                self.sync_download_profile();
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
                    d.size = std::fs::metadata(&d.path).ok().map(|m| m.len()).unwrap_or(d.size);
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
                self.sync_download_profile();
            }
            Ev::UpdateChecked(result, silent) => {
                self.update_checking = false;
                match result {
                    Ok(updater::Check::Available(release)) => {
                        self.update_release = Some(release.clone());
                        self.update_message(serde_json::json!({
                            "type": "available",
                            "version": release.version,
                            "notes": release.notes,
                            "size": release.size,
                            "silent": silent
                        }));
                    }
                    Ok(updater::Check::UpToDate) => {
                        self.update_release = None;
                        self.update_message(serde_json::json!({
                            "type": "up-to-date",
                            "silent": silent
                        }));
                    }
                    Err(error) => {
                        self.update_release = None;
                        self.update_message(serde_json::json!({
                            "type": "error",
                            "silent": silent,
                            "message": error
                        }));
                    }
                }
            }
            Ev::UpdateProgress(downloaded, total) => {
                self.update_message(serde_json::json!({
                    "type": "progress",
                    "downloaded": downloaded,
                    "total": total
                }));
            }
            Ev::UpdateNews(lang, result) => {
                let message = match result {
                    Ok(news) => serde_json::json!({"type":"news", "lang":lang, "html":news.html}),
                    Err(error) => serde_json::json!({"type":"news", "lang":lang, "error":error}),
                };
                self.update_message(message);
            }
            Ev::UpdateDownloaded(result, canceled) => {
                self.update_cancel = None;
                if canceled {
                    if let Ok(path) = result {
                        let _ = std::fs::remove_file(path);
                    }
                    self.update_message(serde_json::json!({ "type": "canceled" }));
                    return;
                }
                match result {
                    Err(error) => self.update_message(serde_json::json!({
                        "type": "error",
                        "message": error
                    })),
                    Ok(path) => {
                        #[cfg(windows)]
                        {
                            use std::os::windows::process::CommandExt;
                            let browser_path = match std::env::current_exe() {
                                Ok(path) => path,
                                Err(error) => {
                                    let _ = std::fs::remove_file(path);
                                    self.update_message(serde_json::json!({
                                        "type": "error",
                                        "message": format!("Could not locate the running browser: {error}")
                                    }));
                                    return;
                                }
                            };
                            let mut command = Command::new(&path);
                            command
                                .arg("--meow-update")
                                .arg(std::process::id().to_string())
                                .arg(browser_path)
                                .stdin(Stdio::null())
                                .stdout(Stdio::null())
                                .stderr(Stdio::null())
                                .creation_flags(0x08000000);
                            match command.spawn() {
                                Ok(_) => {
                                    self.update_message(serde_json::json!({ "type": "installing" }));
                                    let _ = self.proxy.send_event(Ev::Quit);
                                }
                                Err(error) => {
                                    let _ = std::fs::remove_file(path);
                                    self.update_message(serde_json::json!({
                                        "type": "error",
                                        "message": format!("Could not start the verified installer: {error}")
                                    }));
                                }
                            }
                        }
                        #[cfg(not(windows))]
                        {
                            let _ = std::fs::remove_file(path);
                            self.update_message(serde_json::json!({
                                "type": "error",
                                "message": "In-app updates are currently supported on Windows only."
                            }));
                        }
                    }
                }
            }
        }
    }
}

fn icon() -> Option<Icon> {
    let source = image::load_from_memory(include_bytes!("../../assets/meow.png"))
        .ok()?
        .into_rgba8();
    let side = source.width().min(source.height());
    let square = image::imageops::crop_imm(&source, 0, 0, side, side).to_image();
    let resized = image::imageops::resize(
        &square,
        256,
        256,
        image::imageops::FilterType::Lanczos3,
    );
    Icon::from_rgba(resized.into_raw(), 256, 256).ok()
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
    let saved_downloads: Vec<Download> = profile
        .downloads
        .iter()
        .map(|d| Download {
            id: d.id,
            name: d.name.clone(),
            url: d.url.clone(),
            path: d.path.clone(),
            started_at: d.started_at,
            size: d.size,
            state: if d.state == 0 { 2 } else { d.state },
        })
        .collect();
    let next_dl = profile.next_download.max(
        saved_downloads
            .iter()
            .map(|d| d.id.saturating_add(1))
            .max()
            .unwrap_or(1),
    );
    let mut ctx = WebContext::new(Some(data));
    let (w, h) = host.size();
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let update_complete = args.iter().any(|arg| arg == "--meow-update-complete");
    let update_failed = args.iter().any(|arg| arg == "--meow-update-failed");
    let start = args
        .iter()
        .find(|arg| !arg.starts_with("--meow-update-"))
        .map(|arg| util::resolve(arg, profile.settings.engine))
        .unwrap_or_else(|| util::internal("newtab"));
    let ui_start = util::internal_page(&start)
        .map(|page| format!("meow://{page}"))
        .unwrap_or_else(|| start.clone());
    let desktop_init = format!(
        r#"
window.meowStartUrl={start};
window.meowDesktop={{
 windowsTitle:{windows_title},
 caption:()=>{{}},
 show:(id,url,live,epoch,renderer,history,color_scheme)=>window.ipc.postMessage(JSON.stringify({{cmd:"ui-show",id,url,live,epoch,renderer,history,color_scheme}})),
 viewport:(x,y,width,height)=>window.ipc.postMessage(JSON.stringify({{cmd:"ui-bounds",x,y,width,height}})),
 input:event=>window.ipc.postMessage(JSON.stringify({{cmd:"engine-input",event}})),
 find:(query,forward)=>window.ipc.postMessage(JSON.stringify({{cmd:"find-page",query,forward}})),
 resetEngine:()=>window.ipc.postMessage(JSON.stringify({{cmd:"reload"}})),
 reload:()=>window.ipc.postMessage(JSON.stringify({{cmd:"reload"}})),
 window:v=>window.ipc.postMessage(JSON.stringify({{cmd:"win",v}})),
 updateSupported:{update_supported},
 version:{version},
 build:16,
 updateComplete:{update_complete},
 updateFailed:{update_failed},
 listen:fn=>{{window.meowEngineListener=fn}}
}};
"#,
        start = serde_json::to_string(&ui_start).expect("start URL"),
        windows_title = cfg!(windows),
        update_supported = cfg!(windows),
        version = serde_json::to_string(env!("CARGO_PKG_VERSION")).expect("version"),
        update_complete = update_complete,
        update_failed = update_failed,
    );

    let toolbar_init = format!(
        "{}\n{}\n{}",
        prelude(&profile),
        INJECT.replace("__BLOCKED__", "[]"),
        desktop_init,
    );
    let p_ipc = proxy.clone();
    let toolbar_builder = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_bounds(rect(0.0, 0.0, w, h))
        .with_transparent(true)
        .with_initialization_script(toolbar_init)
        .with_navigation_handler(|url| util::internal_page(&url).is_some())
        .with_ipc_handler(move |req| {
            let _ = p_ipc.send_event(Ev::Ipc(None, req.uri().to_string(), req.into_body()));
        })
        .with_url(util::internal("toolbar"));
    #[cfg(windows)]
    let toolbar_builder = toolbar_builder.with_browser_accelerator_keys(false);
    let toolbar_builder = shared(toolbar_builder, &proxy, true);
    let toolbar = host.build(toolbar_builder).expect("toolbar");
    set_native_theme(&toolbar, profile.settings.theme);
    raise_toolbar(&toolbar);

    let mut app = App {
        host,
        ctx,
        proxy: proxy.clone(),
        toolbar,
        tabs: Vec::new(),
        active: 0,
        next: 1,
        content_bounds: (0.0, TOOLBAR, w, (h - TOOLBAR).max(1.0)),
        active_remote: false,
        active_cat_engine: false,
        cat_engine_epoch: 0,
        cat_engine: None,
        last_content_tab: None,
        downloads: saved_downloads,
        next_dl,
        note: None,
        blocked: util::blocklist_json(),
        profile,
        menu_open: false,
        overlays: Vec::new(),
        pet_shape: Vec::new(),
        zoom: std::collections::HashMap::new(),
        update_release: None,
        update_checking: false,
        update_cancel: None,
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

#[cfg(test)]
mod tests {
    use super::{Profile, prelude, serve};

    #[test]
    fn serves_all_browser_images() {
        for name in [
            "meow.png",
            "meow2.png",
            "furry.png",
            "furry-blue.png",
            "furry-green.png",
            "furry-red.png",
            "furry-yellow.png",
            "assets/furry-transparent.png",
        ] {
            let response = serve(name);
            assert_eq!(response.status().as_u16(), 200, "{name}");
            assert_eq!(response.headers().get("Content-Type").unwrap(), "image/png");
            assert!(response.body().starts_with(b"\x89PNG"), "{name}");
        }
    }

    #[test]
    fn prelude_is_limited_to_internal_pages() {
        // На сайтах нельзя трогать <html data-theme/data-lang> и добавлять глобалы `M`/`meowSettings`.
        let script = prelude(&Profile::default());
        assert!(script.starts_with("if(location.protocol==='meow:'||location.hostname==='meow.localhost'){"));
        assert!(script.trim_end().ends_with('}'));
        assert!(script.contains("window.meowSettings="));
    }

    #[test]
    fn serves_catengine_surface_script() {
        let response = serve("surface.js");
        assert_eq!(response.status().as_u16(), 200);
        assert_eq!(
            response.headers().get("Content-Type").unwrap(),
            "text/javascript; charset=utf-8"
        );
        assert!(
            std::str::from_utf8(response.body())
                .unwrap()
                .contains("class MeowSurface")
        );
    }
}
