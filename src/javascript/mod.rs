//! Sandboxed page scripts. A session owns one QuickJS runtime in a child process.
//! No file, network, module loader, or native callbacks are exposed to scripts.
mod process;
pub mod sandbox;
mod wire;
use crate::{
    html::Element,
    render::{Page, layout},
};
use rquickjs::{Context, Function, Runtime};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
    time::Instant,
};
pub const LAB: &str = "meow://js";
pub const SAMPLE: &str = include_str!("../../fixtures/js.html");
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug, Clone, Default)]
pub struct Source {
    pub html: String,
    pub base_url: String,
    pub styles: std::collections::HashMap<String, String>,
    pub scripts: std::collections::HashMap<String, String>,
    pub csp: Vec<String>,
}
#[derive(serde::Deserialize, serde::Serialize)]
struct WorkerSource {
    html: String,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    scripts: std::collections::HashMap<String, String>,
    csp: Vec<String>,
}
#[derive(Debug, PartialEq, Eq)]
enum Trust {
    Lab,
    Local,
    Web,
    Unsupported,
}

fn trust(address: &str) -> Trust {
    let Ok(url) = url::Url::parse(address) else {
        return Trust::Unsupported;
    };
    if !url.username().is_empty() || url.password().is_some() {
        return Trust::Unsupported;
    }
    if address.split('#').next() == Some(LAB) {
        return Trust::Lab;
    }
    if !matches!(url.scheme(), "http" | "https") {
        return Trust::Unsupported;
    }
    match url.host() {
        Some(url::Host::Domain("localhost")) => Trust::Local,
        Some(url::Host::Ipv4(ip)) if ip.is_loopback() => Trust::Local,
        Some(url::Host::Ipv6(ip)) if ip.is_loopback() => Trust::Local,
        Some(_) => Trust::Web,
        None => Trust::Unsupported,
    }
}
pub fn local(url: &str) -> bool {
    trust(url) == Trust::Local
}
pub fn enabled(url: &str) -> bool {
    local(url) || remote(url)
}
pub fn remote(url: &str) -> bool {
    trust(url) == Trust::Web
}
fn classic_inline_script(element: &Element) -> bool {
    element.tag == "script"
        && element.attr("src").is_none()
        && matches!(
            element
                .attr("type")
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "" | "text/javascript" | "application/javascript"
        )
}
fn script_sources(policy: &str) -> Option<Vec<&str>> {
    let mut elem = None;
    let mut script = None;
    let mut default = None;
    for directive in policy.split(';') {
        let mut words = directive.split_whitespace();
        let Some(name) = words.next() else {
            continue;
        };
        let sources: Vec<_> = words.collect();
        match name.to_ascii_lowercase().as_str() {
            "script-src-elem" if elem.is_none() => elem = Some(sources),
            "script-src" if script.is_none() => script = Some(sources),
            "default-src" if default.is_none() => default = Some(sources),
            _ => {}
        }
    }
    elem.or(script).or(default)
}
fn csp_allows_inline(policy: &str, script: &Element) -> bool {
    if policy.split(';').any(|directive| {
        let mut words = directive.split_whitespace();
        words
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case("sandbox"))
            && !words.any(|token| token.eq_ignore_ascii_case("allow-scripts"))
    }) {
        return false;
    }
    let Some(sources) = script_sources(policy) else {
        return true;
    };
    if let Some(nonce) = script.attr("nonce") {
        let expected = format!("'nonce-{nonce}'");
        if sources.iter().any(|source| *source == expected) {
            return true;
        }
    }
    let has_nonce_or_hash = sources.iter().any(|source| {
        let source = source.to_ascii_lowercase();
        source.starts_with("'nonce-")
            || source.starts_with("'sha256-")
            || source.starts_with("'sha384-")
            || source.starts_with("'sha512-")
    });
    !has_nonce_or_hash
        && sources
            .iter()
            .any(|source| source.eq_ignore_ascii_case("'unsafe-inline'"))
}
fn policies_for(dom: &Element, headers: &[String]) -> Vec<String> {
    let mut policies = headers.to_vec();
    dom.visit_active(&mut |element| {
        if element.tag == "meta"
            && element
                .attr("http-equiv")
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("content-security-policy"))
            && let Some(content) = element.attr("content")
        {
            policies.push(content.to_owned());
        }
    });
    policies
}
fn same_origin(a: &url::Url, b: &url::Url) -> bool {
    a.scheme() == b.scheme()
        && a.host_str() == b.host_str()
        && a.port_or_known_default() == b.port_or_known_default()
}

fn csp_allows_external(policy: &str, element: &Element, document: &url::Url, resource: &url::Url) -> bool {
    if policy.split(';').any(|directive| {
        let mut words = directive.split_whitespace();
        words.next().is_some_and(|name| name.eq_ignore_ascii_case("sandbox"))
            && !words.any(|token| token.eq_ignore_ascii_case("allow-scripts"))
    }) {
        return false;
    }
    let Some(sources) = script_sources(policy) else { return true; };
    if sources.iter().any(|source| source.eq_ignore_ascii_case("'none'")) {
        return false;
    }
    if let Some(nonce) = element.attr("nonce") {
        let expected = format!("'nonce-{nonce}'");
        if sources.iter().any(|source| *source == expected) { return true; }
    }
    // strict-dynamic ignores host allowlists unless a nonce/hash-bearing root script is present.
    if sources.iter().any(|source| source.eq_ignore_ascii_case("'strict-dynamic'")) {
        return false;
    }
    sources.iter().any(|source| {
        let token = source.trim();
        if token.eq_ignore_ascii_case("'self'") { return same_origin(document, resource); }
        if token == "*" { return true; }
        if token.eq_ignore_ascii_case("https:") { return resource.scheme() == "https"; }
        if token.eq_ignore_ascii_case("http:") { return resource.scheme() == "http"; }
        if token.starts_with('\'') { return false; }
        let (scheme, rest) = if let Some((scheme, rest)) = token.split_once("://") {
            (Some(scheme.to_ascii_lowercase()), rest)
        } else { (None, token) };
        if scheme.as_deref().is_some_and(|scheme| scheme != resource.scheme()) { return false; }
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let authority = authority.trim_end_matches(':');
        let (host_pattern, port_pattern) = authority.rsplit_once(':').map_or((authority, None), |(h,p)| (h, Some(p)));
        let host = resource.host_str().unwrap_or("").to_ascii_lowercase();
        let pattern = host_pattern.to_ascii_lowercase();
        let host_ok = if let Some(domain) = pattern.strip_prefix("*.") {
            host != domain && host.ends_with(&format!(".{domain}"))
        } else { host == pattern };
        if !host_ok { return false; }
        if let Some(port) = port_pattern {
            if port != "*" && resource.port().map(|v| v.to_string()).as_deref() != Some(port) { return false; }
        }
        path.is_empty() || resource.path().starts_with(&format!("/{path}"))
    })
}

/// Whether every enforcing CSP policy permits loading this classic script.
/// SRI is deliberately not bypassed: scripts with integrity metadata are skipped
/// until CatEngine has a digest verifier.
pub fn external_script_allowed(html: &str, headers: &[String], base: &str, target: &str, element: &Element) -> bool {
    if element.attr("integrity").is_some() { return false; }
    let (Ok(document), Ok(resource)) = (url::Url::parse(base), url::Url::parse(target)) else { return false; };
    if document.scheme() == "https" && resource.scheme() != "https" { return false; }
    let dom = crate::html::parse(html);
    policies_for(&dom, headers).iter().all(|policy| csp_allows_external(policy, element, &document, &resource))
}

pub fn inline_script_policy(html: &str, headers: &[String]) -> (bool, bool) {
    let dom = crate::html::parse(html);
    let policies = policies_for(&dom, headers);
    let mut has_inline = false;
    let mut allowed = false;
    dom.visit_active(&mut |element| {
        if classic_inline_script(element) {
            has_inline = true;
            if policies
                .iter()
                .all(|policy| csp_allows_inline(policy, element))
            {
                allowed = true;
            }
        }
    });
    (has_inline, allowed)
}
#[derive(serde::Deserialize)]
struct Snapshot {
    root: Element,
    logs: Vec<String>,
}
pub struct Frame {
    pub completes_action: bool,
    pub page: Page,
    pub logs: Vec<String>,
}
pub struct Session {
    #[cfg(test)]
    thread: Option<std::thread::JoinHandle<()>>,
    tx: mpsc::Sender<process::Event>,
    pid: Arc<std::sync::atomic::AtomicU32>,
    rx: Receiver<Result<Frame, String>>,
    pub busy: bool,
    visible: bool,
    ticks: Arc<AtomicUsize>,
    unchanged: Arc<AtomicUsize>,
}
struct Permit;
impl Drop for Permit {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::Relaxed);
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.tx.send(process::Event::Stop);
    }
}
impl Session {
    #[cfg(test)]
    pub fn start(
        url: String,
        source: Arc<Source>,
        ctx: egui::Context,
    ) -> Result<Self, String> {
        Self::start_for(1, 1, url, source, ctx)
    }

    pub fn start_for(
        tab: u64,
        navigation: u64,
        url: String,
        source: Arc<Source>,
        ctx: egui::Context,
    ) -> Result<Self, String> {
        if !matches!(trust(&url), Trust::Lab | Trust::Local | Trust::Web) {
            return Err("JS разрешён только для HTTP(S) и локального документа".into());
        }
        #[cfg(test)]
        {
            let start = Instant::now();
            while ACTIVE.load(Ordering::Relaxed) >= 6 && start.elapsed().as_secs() < 5 {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
        }
        ACTIVE
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < 6).then_some(n + 1)
            })
            .map_err(|_| "Открыто 6 JS-вкладок")?;
        let permit = Permit;
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let (tx, input) = mpsc::channel();
        let pid = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let ticks = Arc::new(AtomicUsize::new(0));
        let unchanged = Arc::new(AtomicUsize::new(0));
        let job = process::Job {
            ticks: ticks.clone(),
            unchanged: unchanged.clone(),
            url,
            source,
            route: wire::Route {
                session: NEXT.fetch_add(1, Ordering::Relaxed),
                tab,
                navigation,
                seq: 0,
            },
            input,
            tx: tx.clone(),
            pid: pid.clone(),
        };
        let (events, rx) = mpsc::sync_channel(1);
        let _thread = std::thread::Builder::new()
            .name("meow-js".into())
            .stack_size(2 * 1024 * 1024)
            .spawn(move || {
                let _permit = permit;
                let publish = |msg| {
                    let sent = events.send(msg).is_ok();
                    ctx.request_repaint();
                    sent
                };
                if let Err(e) = job.supervise(&publish) {
                    publish(Err(e));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            #[cfg(test)]
            thread: Some(_thread),
            tx,
            rx,
            busy: true,
            visible: true,
            ticks,
            unchanged,
            pid,
        })
    }
    pub fn set_visible(&mut self, visible: bool) {
        if self.visible != visible {
            self.visible = visible;
            let _ = self.tx.send(process::Event::Visibility(visible));
        }
    }
    pub fn timer_stats(&self) -> (usize, usize) {
        (
            self.ticks.load(Ordering::Relaxed),
            self.unchanged.load(Ordering::Relaxed),
        )
    }
    pub fn process_id(&self) -> u32 {
        self.pid.load(Ordering::Acquire)
    }
    #[cfg(test)]
    pub fn crash(&self) {
        self.tx.send(process::Event::Crash).unwrap();
    }
    pub fn click(&mut self, id: u32) {
        if !self.busy && id > 0 {
            self.busy = self.tx.send(process::Event::Click(id)).is_ok()
        }
    }
    pub fn poll(&mut self) -> Option<Result<Frame, String>> {
        match self.rx.try_recv() {
            Ok(v) => {
                if v.as_ref().map_or(true, |f| f.completes_action) {
                    self.busy = false;
                }
                Some(v)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Err("JS завершён".into())),
        }
    }
}
pub fn worker() -> Result<(), String> {
    use wire::*;
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let first = read(&mut input, None, &[START]).map_err(|e| e.to_string())?;
    let mut route = first.route;
    if let Err(e) = sandbox::enter() {
        let _ = send(&mut output, route, FAILURE, e.as_bytes());
        return Err(e);
    }
    let source: WorkerSource = serde_json::from_slice(&first.body).map_err(|error| {
        let message = format!("Invalid JavaScript source: {error}");
        let _ = send(&mut output, route, FAILURE, message.as_bytes());
        message
    })?;
    let mut previous = String::new();
    let mut tick = false;
    let result = run(&source.html, &source.base_url, &source.csp, &source.scripts, |json, delay| {
        if tick && previous == json {
            send(&mut output, route, UNCHANGED, &delay.to_le_bytes()).map_err(|e| e.to_string())?;
        } else {
            let mut body = Vec::with_capacity(4 + json.len());
            body.extend_from_slice(&delay.to_le_bytes());
            body.extend_from_slice(json.as_bytes());
            send(&mut output, route, FRAME, &body).map_err(|e| e.to_string())?;
            previous = String::from(json);
        }
        let mut next = route;
        next.seq = next.seq.checked_add(1).ok_or("IPC")?;
        let pkt = match read(&mut input, Some(next), &[CLICK, TICK]) {
            Ok(p) => p,
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        route = next;
        tick = pkt.kind == TICK;
        if tick {
            return Ok(Some(-3));
        }
        let id = u32::from_le_bytes(pkt.body.try_into().unwrap());
        if id == 0 {
            return Err("IPC".into());
        }
        Ok(Some(i64::from(id)))
    });
    if let Err(e) = &result {
        let _ = send(&mut output, route, FAILURE, e.as_bytes());
    }
    result
}
fn run(
    src: &str,
    base_url: &str,
    headers: &[String],
    external_scripts: &std::collections::HashMap<String, String>,
    mut exchange: impl FnMut(&str, u32) -> Result<Option<i64>, String>,
) -> Result<(), String> {
    let dom = crate::html::parse(src);
    let policies = policies_for(&dom, headers);
    let mut scripts = vec![];
    let mut count = 0;
    dom.visit_active(&mut |e| {
        count += 1;
        if classic_inline_script(e)
            && policies.iter().all(|policy| csp_allows_inline(policy, e))
        {
            scripts.push(e.text());
        } else if e.tag == "script" {
            let kind = e.attr("type").unwrap_or("").trim().to_ascii_lowercase();
            if matches!(kind.as_str(), "" | "text/javascript" | "application/javascript")
                && let Some(raw) = e.attr("src")
                && let Some(target) = crate::net::resolve_resource(base_url, raw)
                && let Some(code) = external_scripts.get(&target)
                && let (Ok(document), Ok(resource)) = (url::Url::parse(base_url), url::Url::parse(&target))
                && policies.iter().all(|policy| csp_allows_external(policy, e, &document, &resource))
            {
                scripts.push(code.clone());
            }
        }
    });
    if scripts.len() > 32 || count > 5000 {
        return Err("Лимит 32 скрипта и 5000 элементов".into());
    }
    let json = serde_json::to_string(&dom).map_err(|e| e.to_string())?;
    let rt = Runtime::new().map_err(|e| e.to_string())?;
    rt.set_memory_limit(24 * 1024 * 1024);
    rt.set_max_stack_size(512 * 1024);
    let clock = Instant::now();
    let deadline = Arc::new(AtomicUsize::new(0));
    let d = deadline.clone();
    rt.set_interrupt_handler(Some(Box::new(move || {
        clock.elapsed().as_millis() as usize >= d.load(Ordering::Relaxed)
    })));
    let reset = || {
        deadline.store(
            clock.elapsed().as_millis() as usize + 300,
            Ordering::Relaxed,
        )
    };
    reset();
    let js = Context::full(&rt).map_err(|e| e.to_string())?;
    js.with(|ctx| {
        let error = |e: rquickjs::Error| {
            if clock.elapsed().as_millis() as usize >= deadline.load(Ordering::Relaxed) {
                return "JS остановлен по лимиту времени".to_string();
            }
            let value = ctx.catch();
            value
                .as_exception()
                .and_then(|e| e.message())
                .map(|s| s.chars().take(200).collect())
                .unwrap_or_else(|| e.to_string())
        };
        let init: Function = ctx.eval(include_str!("dom.js")).map_err(&error)?;
        let dispatch: Function = init.call((json, base_url)).map_err(&error)?;
        for script in scripts {
            ctx.eval::<(), _>(script).map_err(&error)?
        }
        let mut action = 0;
        loop {
            dispatch
                .call::<_, ()>((action, clock.elapsed().as_secs_f64() * 1000.))
                .map_err(&error)?;
            for _ in 0..64 {
                if !ctx.execute_pending_job() {
                    break;
                }
            }
            // Bound microtask bursts. A page that never yields cannot starve
            // other tabs or keep sending new timer IPC messages indefinitely.
            if ctx.execute_pending_job() {
                return Err("Лимит очереди микрозадач".into());
            }
            let now = clock.elapsed().as_secs_f64() * 1000.;
            let json: String = dispatch.call((-1, now)).map_err(&error)?;
            let delay: u32 = dispatch.call((-2, now)).map_err(&error)?;
            if json.len() > 1024 * 1024 {
                return Err("DOM больше 1 МиБ".into());
            }
            let Some(id) = exchange(&json, delay)? else {
                break;
            };
            action = id;
            reset();
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{Block, Kind};
    fn session(html: &str) -> Session {
        Session::start(
            LAB.into(),
            Arc::new(Source {
                html: html.into(),
                ..Default::default()
            }),
            Default::default(),
        )
        .unwrap()
    }
    fn frame(s: &mut Session) -> Result<Frame, String> {
        let f =
            s.rx.recv_timeout(std::time::Duration::from_secs(4))
                .expect("worker response");
        s.busy = false;
        f
    }
    fn buttons(b: &[Block], out: &mut Vec<(u32, bool)>) {
        for block in b {
            match &block.kind {
                Kind::Button { id, disabled, .. } => out.push((*id, *disabled)),
                Kind::Group(children) => buttons(children, out),
                _ => {}
            }
        }
    }
    #[test]
    fn click_queued_during_timer_is_not_lost() {
        let mut s = session(
            r#"<title>ready</title><button id="button">Click</button><script>
        document.getElementById("button").onclick=()=>{document.title="clicked"};
        setTimeout(()=>{const until=Date.now()+80;while(Date.now()<until){};document.title="timer"},30);
        </script>"#,
        );
        let initial = frame(&mut s).unwrap();
        let mut ids = vec![];
        buttons(&initial.page.blocks, &mut ids);
        let start = Instant::now();
        while s.timer_stats().0 == 0 {
            assert!(start.elapsed().as_secs() < 3);
            std::thread::sleep(std::time::Duration::from_millis(2))
        }
        s.click(ids[0].0);
        let start = Instant::now();
        let mut clicked = false;
        while !clicked {
            assert!(start.elapsed().as_secs() < 4);
            if let Some(result) = s.poll() {
                let f = result.unwrap();
                if f.page.title == "clicked" {
                    assert!(!s.busy);
                    clicked = true
                } else {
                    assert!(s.busy);
                }
            } else {
                std::thread::sleep(std::time::Duration::from_millis(3))
            }
        }
    }
    #[test]
    fn timer_callbacks_and_microtasks() {
        let mut s = session(
            r#"<title>ready</title><div id="out"></div><script>
        const out=document.getElementById("out");
        clearTimeout(setTimeout(()=>{out.textContent="bad"},16));
        cancelAnimationFrame(requestAnimationFrame(()=>{out.textContent="bad"}));
        let n=0;
        const id=setInterval(()=>{n++;out.textContent="tick "+n;if(n===2){clearInterval(id);queueMicrotask(()=>{document.title="done";out.append(" micro")})}},30);
        </script>"#,
        );
        assert_eq!(frame(&mut s).unwrap().page.title, "ready");
        assert_eq!(frame(&mut s).unwrap().page.text.trim(), "tick 1");
        let f = frame(&mut s).unwrap();
        assert_eq!(f.page.title, "done");
        assert_eq!(f.page.text.trim(), "tick 2 micro");
        let initial = s.timer_stats().0;
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(s.timer_stats().0, initial);
    }
    #[test]
    fn background_timers_pause_and_unchanged_frames_are_skipped() {
        let mut s = session(
            r#"<title>idle</title><script>
        setInterval(()=>{},40);
        </script>"#,
        );
        frame(&mut s).unwrap();
        let start = Instant::now();
        while s.timer_stats().1 < 2 {
            assert!(start.elapsed().as_secs() < 3);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(s.rx.try_recv().is_err());
        s.set_visible(false);
        std::thread::sleep(std::time::Duration::from_millis(100));
        let before = s.timer_stats();
        std::thread::sleep(std::time::Duration::from_millis(250));
        assert_eq!(s.timer_stats(), before);
        eprintln!(
            "Timer worker: foreground ticks={}, unchanged={}; background ticks=0 during 250 ms",
            before.0, before.1
        );
        s.set_visible(true);
        let start = Instant::now();
        while s.timer_stats().0 == before.0 {
            assert!(start.elapsed().as_secs() < 3);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        #[cfg(target_os = "linux")]
        {
            if let Ok(status) = std::fs::read_to_string(format!("/proc/{}/status", s.process_id()))
            {
                let rss = status
                    .lines()
                    .find(|l| l.starts_with("VmRSS:"))
                    .unwrap_or("RSS unavailable");
                eprintln!("Timer worker memory (debug build): {rss}");
            }
        }
    }
    #[test]
    fn animation_frame_and_timeout_arguments() {
        let mut s = session(
            r#"<title>waiting</title><p id="out">0</p><script>
        setTimeout((x)=>{document.getElementById("out").textContent=x},20,"timeout");
        requestAnimationFrame(t=>{if(t>=0)document.title="animation"});
        </script>"#,
        );
        assert_eq!(frame(&mut s).unwrap().page.title, "waiting");
        let mut title_done = false;
        let mut text_done = false;
        for _ in 0..3 {
            let f = frame(&mut s).unwrap();
            title_done |= f.page.title == "animation";
            text_done |= f.page.text.trim() == "timeout";
            if title_done && text_done {
                break;
            }
        }
        assert!(title_done && text_done);
    }
    #[test]
    fn timer_quota_and_microtask_quota() {
        let mut s = session("<script>for(let i=0;i<65;i++)setInterval(()=>{},20)</script>");
        assert_eq!(frame(&mut s).err().unwrap(), "Timer limit (64)");
        drop(s);
        let mut s = session("<script>function again(){queueMicrotask(again)};again()</script>");
        assert_eq!(frame(&mut s).err().unwrap(), "Лимит очереди микрозадач");
    }
    #[test]
    fn persistent_counter() {
        let mut s = session(SAMPLE);
        let first = frame(&mut s).unwrap();
        assert_eq!(first.page.title, "Счётчик · 0");
        let mut ids = vec![];
        buttons(&first.page.blocks, &mut ids);
        assert_eq!(ids.len(), 3);
        assert!(ids[1].1);
        for n in [1, 2, 3] {
            s.click(ids[0].0);
            let f = frame(&mut s).unwrap();
            assert_eq!(f.page.title, format!("Счётчик · {n}"));
            assert!(f.page.text.contains(&n.to_string()));
            assert_eq!(f.logs.len(), n + 1);
        }
        s.click(ids[1].0);
        assert_eq!(frame(&mut s).unwrap().page.title, "Счётчик · 0")
    }
    #[test]
    fn dynamic_dom_and_styles() {
        let mut s = session(
            r#"<style>.hot{color:red}</style><body><p>Old</p><script>
 document.querySelector("p").remove();
 const item=document.createElement("p");item.classList.add("hot");item.style.fontSize="26px";item.append("A",document.createTextNode("B"));document.body.appendChild(item);
 document.title=String(document.querySelectorAll("body p.hot").length);
 Promise.resolve().then(()=>item.append("C"));
 </script></body>"#,
        );
        let f = frame(&mut s).unwrap();
        assert_eq!(f.page.title, "1");
        assert_eq!(f.page.text.trim(), "ABC");
        let style = &f.page.blocks[0].runs[0].style;
        assert_eq!(style.fg, crate::css::color("red"));
        assert_eq!(style.size, Some(26.));
    }
    #[test]
    fn infinite_loop_interrupted() {
        let mut s = session("<script>while(true){}</script>");
        assert!(frame(&mut s).err().unwrap().contains("времени"));
    }
    #[test]
    fn remote_inline_scripts_run_without_host_bindings() {
        let mut s = Session::start(
            "https://example.org/".into(),
            Arc::new(Source {
                html: "<title>remote page</title><script>console.log('blocked')</script><script nonce='allowed'>document.title='remote script ran';console.log(typeof fetch,typeof require,typeof process,typeof std)</script><script src='/ignored.js'>throw Error('external')</script>".into(),
                csp: vec!["script-src 'nonce-allowed'".into()],
                ..Default::default()
            }),
            Default::default(),
        )
        .unwrap();
        let frame = frame(&mut s).unwrap();
        assert_eq!(frame.page.title, "remote script ran");
        assert_eq!(frame.logs, ["undefined undefined undefined undefined"])
    }
    #[test]
    fn csp_unsafe_inline_is_ignored_when_nonce_or_hash_is_present() {
        let html = "<script>document.title='run'</script>";
        assert_eq!(
            inline_script_policy(html, &["script-src 'unsafe-inline'".into()]),
            (true, true)
        );
        assert_eq!(
            inline_script_policy(
                html,
                &["script-src 'unsafe-inline' 'nonce-required'".into()]
            ),
            (true, false)
        );
        assert_eq!(
            inline_script_policy(
                "<script nonce='wrong'>document.title='run'</script>",
                &["script-src 'nonce-allowed'".into()]
            ),
            (true, false)
        );
        assert_eq!(
            inline_script_policy(html, &["script-src 'sha256-abc'".into()]),
            (true, false)
        );
        assert_eq!(
            inline_script_policy(html, &["sandbox allow-forms".into()]),
            (true, false)
        );
    }
    #[test]
    fn external_script_csp_respects_self_hosts_and_sandbox() {
        let dom = crate::html::parse("<script src='/app.js'></script>");
        let mut found = None;
        dom.visit_active(&mut |e| if e.tag == "script" { found = Some(e.clone()); });
        let element = found.unwrap();
        assert!(external_script_allowed("<script src='/app.js'></script>", &[], "https://example.org/", "https://example.org/app.js", &element));
        assert!(!external_script_allowed("<script src='/app.js'></script>", &["script-src 'none'".into()], "https://example.org/", "https://example.org/app.js", &element));
        assert!(!external_script_allowed("<script src='/app.js'></script>", &["sandbox allow-forms".into()], "https://example.org/", "https://example.org/app.js", &element));
        assert!(external_script_allowed("<script src='https://cdn.example.net/app.js'></script>", &["script-src https://cdn.example.net".into()], "https://example.org/", "https://cdn.example.net/app.js", &crate::html::parse("<script src='https://cdn.example.net/app.js'></script>").children.first().and_then(|node|match node{crate::html::Node::Element(e)=>Some(e),_=>None}).unwrap()));
    }

    #[test]
    fn enforcing_meta_csp_keeps_scripts_disabled() {
        let mut s = session(
            "<title>safe</title><meta http-equiv='Content-Security-Policy' content=\"script-src 'none'\"><script>document.title='must not execute'</script>",
        );
        assert_eq!(frame(&mut s).unwrap().page.title, "safe");
    }
    #[test]
    fn exceptions_reported() {
        let mut s = session("<script>throw new Error('test exception')</script>");
        assert_eq!(frame(&mut s).err().unwrap(), "test exception");
    }
}

#[cfg(test)]
mod isolation {
    use super::*;
    use std::time::Duration;
    fn start() -> Session {
        let mut s=Session::start(LAB.into(),Arc::new(Source{html:"<button id='b'>Run</button><script>document.getElementById('b').onclick=()=>document.title='alive'</script>".into(),..Default::default()}),Default::default()).unwrap();
        let f = s.rx.recv_timeout(Duration::from_secs(6)).unwrap().unwrap();
        assert_eq!(f.page.title, LAB);
        s.busy = false;
        s
    }
    #[test]
    fn two_processes_crash_one_and_restart() {
        let a = start();
        let mut b = start();
        let pid = a.pid.load(Ordering::Acquire);
        assert_ne!(pid, b.pid.load(Ordering::Acquire));
        assert_ne!(pid, std::process::id());
        a.crash();
        assert!(a.rx.recv_timeout(Duration::from_secs(4)).unwrap().is_err());
        b.click(2);
        assert_eq!(
            b.rx.recv_timeout(Duration::from_secs(4))
                .unwrap()
                .unwrap()
                .page
                .title,
            "alive"
        );
        let c = start();
        assert_ne!(pid, c.pid.load(Ordering::Acquire));
    }
    #[test]
    fn twenty_shutdown_cycles_reap_children() {
        for _ in 0..20 {
            let mut s = start();
            let pid = s.pid.load(Ordering::Acquire);
            assert!(pid > 0);
            let thread = s.thread.take().unwrap();
            drop(s);
            thread.join().unwrap();
            #[cfg(target_os = "linux")]
            assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
        }
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn watchdog_reaps_unresponsive_child() {
        let mut s = start();
        let pid = s.pid.load(Ordering::Acquire);
        // This test stops only its own just-spawned worker, outside the JS interrupt mechanism.
        assert!(pid > 1);
        assert_eq!(unsafe { libc::kill(pid as i32, libc::SIGSTOP) }, 0);
        s.click(2);
        let result = s.rx.recv_timeout(Duration::from_secs(6)).unwrap();
        assert!(result.err().unwrap().contains("3 секунды"));
        assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    }
}

#[cfg(test)]
mod policy_tests {
    use super::*;
    #[test]
    fn classify_trusted_documents() {
        for url in [
            "http://localhost:80/",
            "https://127.0.0.1/",
            "http://[::1]:3000/",
        ] {
            assert_eq!(trust(url), Trust::Local);
        }
        for url in [
            "https://localhost.example.org/",
            "https://example.org/",
            "http://169.254.169.254/",
            "http://192.168.0.1/",
        ] {
            assert_eq!(trust(url), Trust::Web);
        }
        for url in [
            "file://localhost/x",
            "ftp://localhost/",
            "http://name@localhost/",
            "meow://settings",
            "javascript:alert(1)",
            "meow://js/",
            "not a url",
        ] {
            assert_eq!(trust(url), Trust::Unsupported);
        }
        assert_eq!(trust("meow://js#counter"), Trust::Lab);
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn linux_real_syscall_restrictions() {
        use std::os::unix::{io::AsRawFd, process::CommandExt};
        let inherited = std::fs::File::open("/dev/null").unwrap();
        let fd = inherited.as_raw_fd();
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_MeowBrowser"));
        // SAFETY: duplicate only our own file into a known child FD.
        unsafe {
            cmd.pre_exec(move || {
                if libc::dup2(fd, 42) < 0 || libc::fcntl(42, libc::F_SETFD, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let status = cmd
            .arg("--meow-sandbox-probe")
            .env_clear()
            .status()
            .unwrap();
        assert!(status.success());
    }
}
