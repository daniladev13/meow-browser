//! Native browser, one navigation generation per tab. UI never waits for HTTP.
pub mod bridge;
use crate::{
    javascript::{self, LAB},
    loader::{Job, Message, Output, Pool},
    render::{Page, layout, paint},
    search::{self, Engine},
};
use egui::{self, Color32, Context, Key, Modifiers};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
const HOME: &str = "meow://newtab";
const GUIDE: &str = "meow://engine";
const DEMO: &str = include_str!("../../fixtures/showcase.html");
#[derive(Clone, Copy, PartialEq)]
enum Navigation {
    Visit,
    Replace,
    Reload,
    Traverse(usize),
    PushState,
    ReplaceState,
}
#[derive(Default)]
struct Tab {
    id: u64,
    epoch: u64,
    js: Option<javascript::Session>,
    logs: Vec<String>,
    js_error: Option<String>,
    editor: Option<String>,
    editing: bool,
    console: bool,
    address: String,
    history: Vec<String>,
    offsets: Vec<Option<f32>>,
    restore: Option<f32>,
    scroll_drag_offset: Option<f32>,
    cached: usize,
    pos: usize,
    page: Page,
    job: u64,
    cancel: Arc<AtomicBool>,
    loading: bool,
    error: Option<String>,
    textures: HashMap<String, egui::TextureHandle>,
    elapsed: u128,
    skipped: usize,
    fragment: Option<String>,
    find: String,
    finding: bool,
    selected: usize,
    hits: usize,
    seek: bool,
}
impl Drop for Tab {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
}
impl Tab {
    fn start_js(&mut self, ctx: &Context) {
        self.js = None;
        self.js_error = None;
        self.logs.clear();
        let mut src = if let Some(code) = &self.editor {
            javascript::Source {
                html: code.clone(),
                ..Default::default()
            }
        } else if let Some(source) = &self.page.source {
            (**source).clone()
        } else {
            return;
        };
        src.color_scheme=self.page.viewport.color_scheme;
        match javascript::Session::start_for(
            self.id,
            self.job,
            self.page.url.clone(),
            Arc::new(src),
            ctx.clone(),
        ) {
            Ok(session) => self.js = Some(session),
            Err(e) => self.js_error = Some(e),
        }
    }
    fn start_remote_js_if_needed(&mut self, ctx: &Context) {
        if self.js.is_none()
            && self.js_error.is_none()
            && javascript::remote(&self.page.url)
            && self.page.source.is_some()
        {
            self.start_js(ctx);
        }
    }
    fn poll_js(&mut self) -> (bool, Option<javascript::NavigationCommand>) {
        match self.js.as_mut().and_then(|s| s.poll()) {
            Some(Ok(mut frame)) => {
                let navigation=frame.navigation.take();
                let failed=frame.logs.iter().any(|message|message.starts_with("JavaScript:"));
                if !(failed&&frame.page.blocks.is_empty()&&!self.page.blocks.is_empty()) {
                    frame.page.viewport.color_scheme=self.page.viewport.color_scheme;
                    frame.page.source = self.page.source.take();
                    frame.page.url = self.page.url.clone();
                    frame.page.media_csp=std::mem::take(&mut self.page.media_csp);
                    crate::render::layout::preserve_form_values(&mut self.page,&mut frame.page,true);
                    self.page = frame.page;
                }
                self.logs = frame.logs;
                self.selected = 0;
                (true,navigation)
            }
            Some(Err(error)) => {
                self.js = None;
                self.js_error = Some(error);
                (true,None)
            }
            None => (false,None)
        }
    }
    fn script_panel(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        if self.page.scripts_blocked {
            egui::Panel::top("scripts").show(ui, |ui| {
                ui.label("JavaScript отключён: Content-Security-Policy");
            });
            return;
        }
        if javascript::remote(&self.page.url) {
            if let Some(error) = &self.js_error {
                egui::Panel::top("scripts").show(ui, |ui| {
                    ui.label(format!("JavaScript: {error}"));
                });
            }
            return;
        }
        if self.editor.is_none() && self.page.source.is_none() {
            return;
        }
        egui::Panel::top("scripts").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("JavaScript");
                ui.weak(javascript::sandbox::label());
                if let Some(pid) = self
                    .js
                    .as_ref()
                    .map(|js| js.process_id())
                    .filter(|pid| *pid != 0)
                {
                    ui.weak(format!("PID {pid}"))
                        .on_hover_text("Отдельный процесс QuickJS");
                }
                if let Some(js) = &self.js {
                    let (ticks, skipped) = js.timer_stats();
                    ui.weak(format!("Таймеры: {ticks}"))
                        .on_hover_text(format!("Ответов без перестроения DOM: {skipped}"));
                }
                if self.editor.is_some() {
                    ui.toggle_value(&mut self.editing, "Код");
                }
                if ui
                    .button(
                        if (self.js.is_some() || self.js_error.is_some()) && !self.editing {
                            "Перезапустить"
                        } else {
                            "Запустить"
                        },
                    )
                    .clicked()
                {
                    self.start_js(ctx);
                    self.editing = false
                }
                if self.js.is_some() && ui.button("Остановить").clicked() {
                    self.js = None
                }
                ui.toggle_value(&mut self.console, "Консоль");
                if self.js.as_ref().is_some_and(|s| s.busy) {
                    ui.spinner();
                }
                if self.editor.is_none() {
                    ui.weak("Запускайте только доверенный локальный код.");
                }
            });
            if self.editing
                && let Some(code) = &mut self.editor
            {
                egui::ScrollArea::both()
                    .id_salt("source")
                    .max_height(240.)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(code)
                                .id_salt(("script", self.job))
                                .font(egui::TextStyle::Monospace)
                                .code_editor()
                                .desired_rows(10)
                                .desired_width(f32::INFINITY)
                                .char_limit(131072),
                        );
                    });
            }
            if let Some(e) = &self.js_error {
                ui.colored_label(Color32::from_rgb(165, 42, 30), e);
            }
            if self.console {
                egui::ScrollArea::vertical()
                    .id_salt("logs")
                    .max_height(100.)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.logs {
                            ui.monospace(line);
                        }
                    });
            }
        });
    }

    fn stop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.loading = false
    }
    fn push(&mut self, url: String) {
        if self.history.get(self.pos) == Some(&url) {
            return;
        }
        self.history.truncate(self.pos + 1);
        self.offsets.truncate(self.pos + 1);
        self.offsets.push(None);
        self.history.push(url);
        if self.history.len() > 256 {
            self.history.remove(0);
            self.offsets.remove(0);
        }
        self.pos = self.history.len() - 1
    }
    fn receive(&mut self, id: u64, msg: Output, ctx: &Context, active: bool, color_scheme: crate::css::ColorScheme) {
        if self.job != id || self.cancel.load(Ordering::Relaxed) {
            return;
        }
        match msg {
            Output::Failed(err) => {
                self.error = Some(err);
                self.loading = false;
            }
            Output::Ready(mut page, elapsed)|Output::Preview(mut page, elapsed) => {
                page.viewport.color_scheme=color_scheme;
                if self.address == self.history[self.pos] {
                    self.address = page.url.clone()
                }
                if self.restore.is_none() {
                    self.fragment = fragment(&page.url);
                }
                self.history[self.pos] = page.url.clone();
                self.page = page;
                self.elapsed = elapsed;
                if active {
                    self.start_remote_js_if_needed(ctx);
                }
            }
            Output::Image(src, img) => {
                let tex = ctx.load_texture(
                    format!("page-{id}-{}", self.textures.len()),
                    img,
                    egui::TextureOptions::LINEAR,
                );
                self.textures.insert(src, tex);
            }
            Output::Done(skipped, cached) => {
                self.cached = cached;
                self.loading = false;
                self.skipped = skipped;
            }
        }
    }
}
fn fragment(url: &str) -> Option<String> {
    let raw = url.split_once('#')?.1;
    let mut bytes = Vec::new();
    let mut rest = raw.as_bytes();
    while let Some((&ch, tail)) = rest.split_first() {
        if ch == b'%'
            && tail.len() >= 2
            && let Ok(hex) = std::str::from_utf8(&tail[..2])
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            bytes.push(byte);
            rest = &tail[2..];
            continue;
        }
        bytes.push(ch);
        rest = tail;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}
pub struct App {
    tabs: Vec<Tab>,
    active: usize,
    serial: u64,
    pool: Pool,
    engine: Engine,
    focus: bool,
    focus_find: bool,
    closed: Vec<String>,
    logo: egui::TextureHandle,
}
impl App {
    #[cfg(feature = "native-ui")]
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::start(&cc.egui_ctx)
    }
    fn start(ctx: &Context) -> Self {
        setup_fonts(ctx);
        ctx.set_visuals(egui::Visuals::light());
        let logo = ctx.load_texture(
            "meow",
            crate::net::picture(include_bytes!("../../assets/meow.png")).unwrap(),
            Default::default(),
        );
        let mut app = Self {
            tabs: vec![],
            active: 0,
            serial: 0,
            pool: Pool::new(),
            engine: Engine::DuckDuckGo,
            focus: true,
            focus_find: false,
            closed: vec![],
            logo,
        };
        app.open(HOME.into(), ctx);
        app
    }
    fn open(&mut self, url: String, ctx: &Context) {
        self.active = self.tabs.len();
        self.tabs.push(Tab::default());
        self.tabs[self.active].id = self.serial + 1;
        self.navigate(url, Navigation::Visit, ctx);
        self.sync_js_visibility();
    }
    fn close(&mut self, i: usize, ctx: &Context) {
        if i >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(i);
        if let Some(url) = tab.history.get(tab.pos) {
            self.closed.push(url.clone());
            if self.closed.len() > 12 {
                self.closed.remove(0);
            }
        }
        if self.tabs.is_empty() {
            self.open(HOME.into(), ctx)
        } else if i < self.active || self.active == self.tabs.len() {
            self.active -= 1
        }
        self.sync_js_visibility();
    }
    fn navigate(&mut self, url: String, mode: Navigation, ctx: &Context) {
        self.navigate_tab(self.active,url,mode,ctx)
    }
    fn navigate_tab(&mut self,index:usize,url:String,mode:Navigation,ctx:&Context) {
        let tab = &mut self.tabs[index];
        let refresh = mode == Navigation::Reload;
        match mode {
            Navigation::Visit => tab.push(url.clone()),
            Navigation::Replace => {
                tab.history[tab.pos]=url.clone();
                tab.offsets[tab.pos]=None;
            }
            Navigation::Traverse(i) => tab.pos = i,
            Navigation::Reload | Navigation::PushState | Navigation::ReplaceState => {}
        }
        tab.address = url.clone();
        if matches!(mode,Navigation::PushState|Navigation::ReplaceState) {
            if mode==Navigation::PushState { tab.push(url.clone()); }
            else { tab.history[tab.pos]=url.clone(); }
            tab.page.url=url;
            return;
        }
        tab.scroll_drag_offset=None;
        tab.restore = if mode == Navigation::Visit {
            None
        } else {
            tab.offsets[tab.pos]
        };
        tab.fragment = if tab.restore.is_none() {
            fragment(&url)
        } else {
            None
        };
        if !refresh
            && tab.page.url.split('#').next() == url.split('#').next()
            && tab.error.is_none()
            && (url.contains('#') || matches!(mode, Navigation::Traverse(_)))
        {
            if tab.fragment.as_deref().is_none_or(str::is_empty) && tab.restore.is_none() {
                tab.restore = Some(0.)
            }
            tab.page.url = url;
            return;
        }
        tab.cached = 0;
        tab.stop();
        self.serial += 1;
        tab.job = self.serial;
        tab.error = None;
        tab.cancel = Arc::new(AtomicBool::new(false));
        tab.js = None;
        let previous = tab.editor.take().filter(|_| refresh);
        tab.logs.clear();
        tab.js_error = None;
        tab.console = false;
        tab.editing = false;
        tab.textures.clear();
        tab.page = Page::default();
        tab.elapsed = 0;
        tab.skipped = 0;
        tab.finding = false;
        tab.selected = 0;
        tab.hits = 0;
        tab.seek = false;
        self.focus = url == HOME;
        if url.split('#').next() == Some(LAB) {
            tab.page = Page {
                title: "JavaScript".into(),
                url,
                ..Default::default()
            };
            tab.editor = Some(previous.unwrap_or_else(|| javascript::SAMPLE.into()));
            tab.start_js(ctx);
            return;
        }
        if url.starts_with("meow://") {
            tab.page = match url.split('#').next().unwrap() {
                HOME => Page {
                    url,
                    title: "Новая вкладка".into(),
                    ..Default::default()
                },
                GUIDE => layout::build_page(&url, DEMO),
                _ => layout::build_page(&url, "<h1>Страница не найдена</h1>"),
            };
            return;
        }
        tab.loading = true;
        if self
            .pool
            .tx
            .try_send(Job {
                refresh,
                id: tab.job,
                url,
                cancel: tab.cancel.clone(),
                ctx: ctx.clone(),
            })
            .is_err()
        {
            tab.loading = false;
            tab.error = Some("Очередь заполнена. Повторите позже.".into())
        }
    }
    fn sync_js_visibility(&mut self) {
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            if let Some(js) = &mut tab.js {
                js.set_visible(i == self.active)
            }
        }
    }
    fn poll(&mut self, ctx: &Context) {
        self.sync_js_visibility();
        let mut navigations=Vec::new();
        for (index,tab) in self.tabs.iter_mut().enumerate() {
            let (_,navigation)=tab.poll_js();
            if let Some(navigation)=navigation { navigations.push((index,navigation)); }
        }
        for (index,navigation) in navigations {
            let mode=match navigation.kind {
                javascript::NavigationKind::Visit=>Navigation::Visit,
                javascript::NavigationKind::Replace=>Navigation::Replace,
                javascript::NavigationKind::Reload=>Navigation::Reload,
                javascript::NavigationKind::PushState=>Navigation::PushState,
                javascript::NavigationKind::ReplaceState=>Navigation::ReplaceState,
            };
            self.navigate_tab(index,navigation.url,mode,ctx);
        }
        while let Ok(Message(id, msg)) = self.pool.rx.try_recv() {
            let active = self.tabs[self.active].job == id;
            if let Some(t) = self.tabs.iter_mut().find(|t| t.job == id) {
                t.receive(id, msg, ctx, active, crate::css::ColorScheme::Light)
            }
        }
    }
    fn display(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let key = |k| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));

        if key(Key::W) {
            self.close(self.active, &ctx)
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::T))
            && let Some(url) = self.closed.pop()
        {
            self.open(url, &ctx)
        }
        if key(Key::T) {
            self.open(HOME.into(), &ctx)
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Tab)) {
            self.active = (self.active + self.tabs.len() - 1) % self.tabs.len()
        } else if key(Key::Tab) {
            self.active = (self.active + 1) % self.tabs.len()
        }
        if key(Key::L) {
            self.focus = true
        }
        let mut next = None;
        let mut new_tab = false;
        let mut close = None;
        let mut delta = 0;
        let mut reload = key(Key::R) || ctx.input(|i| i.key_pressed(Key::F5));
        let mut follow = None;
        if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft)) {
            delta = -1
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowRight)) {
            delta = 1
        }
        if key(Key::F) {
            self.tabs[self.active].finding = true;
            self.focus_find = true;
        }
        egui::Panel::top("tabs")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(228, 237, 248))
                    .inner_margin(6.),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let w = ((ui.available_width() - 55.) / self.tabs.len() as f32 - 8.)
                        .clamp(60., 206.);
                    if ui
                        .button("+")
                        .on_hover_text("Новая вкладка · Ctrl+T")
                        .clicked()
                    {
                        new_tab = true
                    }
                    egui::ScrollArea::horizontal()
                        .id_salt("tabs-row")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (i, t) in self.tabs.iter().enumerate() {
                                    let title = if t.page.title.is_empty() {
                                        &t.address
                                    } else {
                                        &t.page.title
                                    };
                                    let active = i == self.active;
                                    let f = egui::Frame::new()
                                        .fill(if active {
                                            Color32::WHITE
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .corner_radius(7.)
                                        .inner_margin(3.);
                                    f.show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.x = 2.;
                                        let r = ui
                                            .add_sized(
                                                [w - 30., 24.],
                                                egui::Button::new(title).truncate().frame(false),
                                            )
                                            .on_hover_text(&t.address);
                                        if r.clicked() {
                                            self.active = i
                                        }
                                        if r.middle_clicked() || ui.small_button("×").clicked() {
                                            close = Some(i)
                                        }
                                    });
                                }
                            });
                        });
                });
            });
        if let Some(i) = close {
            self.close(i, &ctx)
        }
        if new_tab {
            self.open(HOME.into(), &ctx)
        }
        let tab = &mut self.tabs[self.active];
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if tab.finding {
                tab.finding = false
            } else if tab.loading {
                if tab.page.url.is_empty() {
                    tab.error = Some("Загрузка остановлена".into())
                }
                tab.stop()
            } else {
                tab.address = tab.history[tab.pos].clone()
            }
        }
        egui::Panel::top("nav").show(ui, |ui| {
            ui.add_space(5.);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(tab.pos > 0, egui::Button::new("←"))
                    .clicked()
                {
                    delta = -1
                }
                if ui
                    .add_enabled(tab.pos + 1 < tab.history.len(), egui::Button::new("→"))
                    .clicked()
                {
                    delta = 1
                }
                if ui.button(if tab.loading { "×" } else { "⟳" }).clicked() {
                    if tab.loading {
                        if tab.page.url.is_empty() {
                            tab.error = Some("Загрузка остановлена".into())
                        }
                        tab.stop()
                    } else {
                        reload = true
                    }
                }
                if ui.button("⌂").on_hover_text("На главную").clicked() {
                    next = Some(HOME.into())
                }
                let response = ui.add(
                    egui::TextEdit::singleline(&mut tab.address)
                        .desired_width((ui.available_width() - 160.).max(50.))
                        .hint_text("Адрес или поиск")
                        .char_limit(8192),
                );
                if self.focus {
                    response.request_focus();
                    self.focus = false;
                    if let Some(mut state) = egui::TextEdit::load_state(&ctx, response.id) {
                        use egui::text::{CCursor, CCursorRange};
                        state.cursor.set_char_range(Some(CCursorRange::two(
                            CCursor::new(0),
                            CCursor::new(tab.address.chars().count()),
                        )));
                        state.store(&ctx, response.id)
                    }
                }
                if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    next = Some(search::resolve_input(&tab.address, self.engine))
                }
                egui::ComboBox::from_id_salt("engine")
                    .selected_text(self.engine.name())
                    .show_ui(ui, |ui| {
                        for e in Engine::ALL {
                            ui.selectable_value(&mut self.engine, e, e.name());
                        }
                    });
                if ui.button("⌕").on_hover_text("Поиск · Ctrl+F").clicked() {
                    tab.finding = !tab.finding;
                    self.focus_find = true
                }
            });
            if tab.finding {
                ui.horizontal(|ui| {
                    let r = ui.text_edit_singleline(&mut tab.find);
                    if self.focus_find {
                        r.request_focus();
                        self.focus_find = false
                    }
                    if r.changed() {
                        tab.selected = 0;
                        tab.seek = true
                    }
                    ui.label(format!(
                        "{} / {}",
                        if tab.hits == 0 { 0 } else { tab.selected + 1 },
                        tab.hits
                    ));
                    if ui.button("↑").clicked() {
                        tab.selected =
                            (tab.selected + tab.hits.saturating_sub(1)) % tab.hits.max(1);
                        tab.seek = true
                    }
                    if ui.button("↓").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        tab.selected = (tab.selected + 1) % tab.hits.max(1);
                        tab.seek = true;
                        r.request_focus()
                    }
                    if ui.button("×").clicked() {
                        tab.finding = false
                    }
                });
            }
            ui.add_space(5.);
        });
        tab.script_panel(ui, &ctx);
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if tab.loading {
                    ui.spinner();
                }
                ui.weak(format!(
                    "{} мс   ·   {} CSS   ·   {} / {} изображений   ·   {} пропущено",
                    tab.elapsed,
                    tab.page.rules,
                    tab.textures.len(),
                    tab.page.images.len(),
                    tab.skipped
                ));
                if ui.small_button("Копировать текст").clicked() {
                    ctx.copy_text(tab.page.text.clone())
                }
                if ui
                    .small_button(format!("Кэш · {}", tab.cached))
                    .on_hover_text("Ресурсов из памяти при загрузке. Нажмите, чтобы очистить кэш.")
                    .clicked()
                {
                    crate::net::cache::clear();
                    tab.cached = 0
                }
                if ui.small_button("О движке").clicked() {
                    next = Some(GUIDE.into())
                }
            });
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(12.))
            .show(ui, |ui| {
                ui.visuals_mut().override_text_color = Some(Color32::from_rgb(28, 30, 34));
                let mut area = egui::ScrollArea::vertical()
                    .id_salt(tab.job)
                    .auto_shrink([false, false]);
                let ready = !tab.page.url.is_empty();
                if ready && let Some(y) = tab.restore {
                    area = area.vertical_scroll_offset(y);
                    if !tab.loading || ctx.input(|i| i.smooth_scroll_delta.y != 0.) {
                        tab.restore = None
                    }
                }
                let output = area.show(ui, |ui| {
                    if let Some(e) = &tab.error {
                        ui.heading("Не удалось открыть страницу");
                        ui.label(e);
                        if ui.button("Повторить").clicked() {
                            reload = true
                        }
                    } else if tab.page.url == HOME {
                        ui.add_space((ui.available_height() * 0.19).min(150.));
                        ui.vertical_centered(|ui| {
                            ui.image((self.logo.id(), egui::vec2(82., 103.)));
                            ui.add_space(14.);
                            ui.heading("Meow");
                            ui.label("Введите адрес или запрос в строке сверху");
                            ui.add_space(15.);
                            if ui.link("Лаборатория JavaScript").clicked() {
                                next = Some(LAB.into())
                            }
                            if ui.link("Посмотреть возможности движка").clicked()
                            {
                                next = Some(GUIDE.into())
                            }
                        });
                    } else {
                        let query = if tab.finding {
                            tab.find.to_lowercase()
                        } else {
                            String::new()
                        };
                        let mut v = paint::View {
                            event: None,
                            interactive: tab.js.as_ref().is_some_and(|s| !s.busy),
                            textures: &tab.textures,
                            query: &query,
                            target: if ready { tab.fragment.take() } else { None },
                            clicked: None,
                            media: None,
                            matches: 0,
                            selected: tab.selected,
                            seek: tab.seek,
                        };
                        v.show(ui, &mut tab.page);
                        tab.hits = v.matches;
                        tab.seek = v.seek;
                        follow = v.clicked;
                        if let (Some(event), Some(js)) = (v.event, &mut tab.js) {
                            js.click(event)
                        }
                    }
                });
                if ready && tab.restore.is_none() {
                    tab.offsets[tab.pos] = Some(output.state.clamped_offset().y)
                }
            });
        if let Some(link) = follow {
            if ctx.input(|i| i.modifiers.command) {
                self.open(link, &ctx);
                return;
            } else {
                next = Some(link)
            }
        }
        if let Some(u) = next {
            self.navigate(u, Navigation::Visit, &ctx)
        } else if reload {
            let u = tab.history[tab.pos].clone();
            self.navigate(u, Navigation::Reload, &ctx)
        } else if let Some(index) = tab.pos.checked_add_signed(delta)
            && delta != 0
            && index < tab.history.len()
        {
            let u = tab.history[index].clone();
            self.navigate(u, Navigation::Traverse(index), &ctx)
        }
        self.sync_js_visibility();
    }
}
#[cfg(feature = "native-ui")]
impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx)
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.display(ui)
    }
}
fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        ("arial", r"C:\Windows\Fonts\arial.ttf"),
        ("segoeui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("yahei", r"C:\Windows\Fonts\msyh.ttc"),
        ("malgun", r"C:\Windows\Fonts\malgun.ttf"),
        ("symbols", r"C:\Windows\Fonts\seguisym.ttf"),
    ];
    for (name, path) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                name.into(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                let family=fonts.families.entry(fam.clone()).or_default();
                if name=="arial"&&fam==egui::FontFamily::Proportional{family.insert(0,name.into());}
                else{family.push(name.into());}
            }
        }
    }
    ctx.set_fonts(fonts);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo_renders_and_tab_state_survives() {
        let ctx = Context::default();
        let mut app = App::start(&ctx);
        app.open(GUIDE.into(), &ctx);
        assert_eq!(app.tabs[0].page.url, HOME);
        let tab = &mut app.tabs[1];
        assert!(tab.page.text.contains("Рушій"));
        assert!(!tab.page.text.contains("hidden"));
        tab.find = "движок".into();
        tab.finding = true;
        for width in [1100., 540.] {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 750.),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(raw, |ui| app.display(ui));
            output.textures_delta.clear();
            assert!(output.shapes.len() > 12);
            assert!(app.tabs[1].hits > 0);
        }
        app.close(1, &ctx);
        assert_eq!(app.active, 0);
        assert_eq!(app.closed.pop().as_deref(), Some(GUIDE));
    }
    #[test]
    fn old_and_cancelled_results_do_not_commit() {
        let ctx = Context::default();
        let mut tab = Tab::default();
        tab.job = 5;
        tab.receive(4, Output::Failed("old".into()), &ctx, true, crate::css::ColorScheme::Light);
        assert!(tab.error.is_none());
        tab.stop();
        tab.receive(5, Output::Failed("cancel".into()), &ctx, true, crate::css::ColorScheme::Light);
        assert!(tab.error.is_none());
        for url in ["a", "b", "c"] {
            tab.push(url.into())
        }
        tab.pos = 1;
        tab.push("d".into());
        assert_eq!(tab.history, ["a", "b", "d"]);
    }
    #[test]
    fn remote_pages_start_javascript_when_activated() {
        let ctx = Context::default();
        let mut tab = Tab::default();
        let url = "https://example.org/".to_string();
        tab.job = 1;
        tab.address = url.clone();
        tab.history.push(url.clone());
        tab.receive(
            1,
            Output::Ready(
                Page {
                    url,
                    source: Some(Arc::new(javascript::Source {
                        html: "<script>document.title='ready'</script>".into(),
                        ..Default::default()
                    })),
                    ..Default::default()
                },
                0,
            ),
            &ctx,
            false,
            crate::css::ColorScheme::Light,
        );
        assert!(tab.js.is_none());
        tab.start_remote_js_if_needed(&ctx);
        assert!(tab.js.is_some());
    }
}
#[cfg(test)]
mod navigation_tests {
    use super::*;
    #[test]
    fn anchor_back_forward_and_reload() {
        let ctx = Context::default();
        let mut app = App::start(&ctx);
        app.navigate(GUIDE.into(), Navigation::Visit, &ctx);
        let id = app.serial;
        app.tabs[0].offsets[1] = Some(155.);
        let dest = format!("{GUIDE}#%D0%9A%D0%B8%D1%97%D0%B2+");
        app.navigate(dest.clone(), Navigation::Visit, &ctx);
        assert_eq!(app.tabs[0].fragment.as_deref(), Some("Київ+"));
        app.tabs[0].offsets[2] = Some(310.);
        app.navigate(GUIDE.into(), Navigation::Traverse(1), &ctx);
        assert_eq!(app.tabs[0].restore, Some(155.));
        app.navigate(dest, Navigation::Traverse(2), &ctx);
        assert_eq!(app.tabs[0].restore, Some(310.));
        assert_eq!(app.serial, id);
        app.navigate(GUIDE.into(), Navigation::Traverse(1), &ctx);
        app.navigate(GUIDE.into(), Navigation::Reload, &ctx);
        assert_ne!(app.serial, id);
    }
    #[test]
    fn history_api_changes_url_without_reloading_document() {
        let ctx = Context::default();
        let mut app = App::start(&ctx);
        app.navigate(GUIDE.into(), Navigation::Visit, &ctx);
        let job = app.serial;
        let history_len=app.tabs[0].history.len();
        app.navigate(
            "meow://engine?page=two".into(),
            Navigation::PushState,
            &ctx,
        );
        assert_eq!(app.serial, job);
        assert_eq!(app.tabs[0].history.len(), history_len+1);
        assert_eq!(app.tabs[0].address, "meow://engine?page=two");
        assert_eq!(app.tabs[0].page.url, "meow://engine?page=two");

        app.navigate(
            "meow://engine?page=three".into(),
            Navigation::ReplaceState,
            &ctx,
        );
        assert_eq!(app.serial, job);
        assert_eq!(app.tabs[0].history.len(), history_len+1);
        assert_eq!(app.tabs[0].history[2], "meow://engine?page=three");
    }
    #[test]
    fn rendered_scroll_restores_on_back() {
        let ctx = Context::default();
        let mut app = App::start(&ctx);
        app.navigate(GUIDE.into(), Navigation::Visit, &ctx);
        app.tabs[0].restore = Some(100.);
        let draw = |app: &mut App| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(680., 340.),
                    )),
                    ..Default::default()
                },
                |ui| app.display(ui),
            );
            output.textures_delta.clear();
        };
        draw(&mut app);
        let y = app.tabs[0].offsets[1].unwrap();
        assert!(y > 50.);
        app.navigate(HOME.into(), Navigation::Visit, &ctx);
        draw(&mut app);
        app.navigate(GUIDE.into(), Navigation::Traverse(1), &ctx);
        draw(&mut app);
        assert!((app.tabs[0].offsets[1].unwrap() - y).abs() < 1.);
    }
    #[test]
    fn history_pruning_keeps_offsets_aligned() {
        let mut tab = Tab::default();
        for n in 0..300 {
            tab.push(n.to_string());
            tab.offsets[tab.pos] = Some(n as f32)
        }
        assert_eq!(tab.offsets.len(), 256);
        assert_eq!(tab.offsets[0], Some(44.));
        tab.pos = 3;
        tab.push("replacement".into());
        assert_eq!(tab.offsets.len(), 5);
        assert_eq!(tab.offsets[4], None);
    }
}
#[cfg(test)]
mod lab_tests {
    use super::*;
    fn paint_frame(app: &mut App, ctx: &Context, events: Vec<egui::Event>) -> Option<egui::Pos2> {
        let mut frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100., 800.),
                )),
                events,
                ..Default::default()
            },
            |ui| app.display(ui),
        );
        frame.textures_delta.clear();
        frame.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Прибавить 1" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
    }
    fn wait(app: &mut App, ctx: &Context) {
        let start = std::time::Instant::now();
        while app.tabs[app.active].js.as_ref().unwrap().busy {
            assert!(start.elapsed().as_secs() < 4);
            std::thread::sleep(std::time::Duration::from_millis(3));
            app.poll(ctx);
        }
    }
    #[test]
    fn timer_suspends_when_switching_tabs() {
        let ctx = Context::default();
        let mut app = App::start(&ctx);
        app.navigate(LAB.into(), Navigation::Visit, &ctx);
        wait(&mut app, &ctx);
        app.tabs[0].editor = Some("<script>setInterval(()=>{},40)</script>".into());
        app.tabs[0].start_js(&ctx);
        wait(&mut app, &ctx);
        let start = std::time::Instant::now();
        while app.tabs[0].js.as_ref().unwrap().timer_stats().1 < 2 {
            assert!(start.elapsed().as_secs() < 4);
            std::thread::sleep(std::time::Duration::from_millis(10));
            app.poll(&ctx);
        }
        app.open(HOME.into(), &ctx);
        std::thread::sleep(std::time::Duration::from_millis(120));
        app.poll(&ctx);
        let before = app.tabs[0].js.as_ref().unwrap().timer_stats();
        std::thread::sleep(std::time::Duration::from_millis(250));
        app.poll(&ctx);
        assert_eq!(app.tabs[0].js.as_ref().unwrap().timer_stats(), before);
        app.active = 0;
        app.poll(&ctx);
        let start = std::time::Instant::now();
        while app.tabs[0].js.as_ref().unwrap().timer_stats().0 == before.0 {
            assert!(start.elapsed().as_secs() < 4);
            std::thread::sleep(std::time::Duration::from_millis(10));
            app.poll(&ctx);
        }
    }
    #[test]
    fn crash_keeps_last_frame_and_restart_is_manual() {
        let ctx = Context::default();
        let mut app = App::start(&ctx);
        app.navigate(LAB.into(), Navigation::Visit, &ctx);
        wait(&mut app, &ctx);
        let title = app.tabs[0].page.title.clone();
        app.tabs[0].js.as_ref().unwrap().crash();
        let start = std::time::Instant::now();
        while app.tabs[0].js.is_some() {
            assert!(start.elapsed().as_secs() < 4);
            std::thread::sleep(std::time::Duration::from_millis(10));
            app.poll(&ctx);
        }
        assert_eq!(app.tabs[0].page.title, title);
        assert!(app.tabs[0].js_error.is_some());
        paint_frame(&mut app, &ctx, vec![]);
        assert!(app.tabs[0].js.is_none());
        app.tabs[0].start_js(&ctx);
        wait(&mut app, &ctx);
        assert!(app.tabs[0].js_error.is_none());
        assert_eq!(app.tabs[0].page.title, title);
    }
    #[test]
    fn click_counter_through_egui() {
        let ctx = Context::default();
        let mut app = App::start(&ctx);
        app.navigate(LAB.into(), Navigation::Visit, &ctx);
        wait(&mut app, &ctx);
        paint_frame(&mut app, &ctx, vec![]);
        let pos = paint_frame(&mut app, &ctx, vec![]).expect("counter button");
        for pressed in [true, false] {
            paint_frame(
                &mut app,
                &ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        wait(&mut app, &ctx);
        assert_eq!(app.tabs[0].page.title, "Счётчик · 1");
        app.tabs[0].editing = true;
        app.tabs[0].console = true;
        paint_frame(&mut app, &ctx, vec![]);
        app.tabs[0].editor =
            Some("<title>Local draft</title><script>document.title += ' 2'</script>".into());
        app.navigate(LAB.into(), Navigation::Reload, &ctx);
        wait(&mut app, &ctx);
        assert_eq!(app.tabs[0].page.title, "Local draft 2");
        app.navigate(HOME.into(), Navigation::Visit, &ctx);
        assert!(app.tabs[0].js.is_none());
    }
}
