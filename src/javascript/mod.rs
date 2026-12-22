//! Sandboxed page scripts. A session owns one QuickJS runtime in a child process.
//! Scripts have no direct file/socket access; fetch and XHR use a bounded,
//! same-origin request broker in the trusted host process.
mod process;
pub(crate) mod modules;
pub(crate) mod media;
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
const REMOTE_INITIAL_SCRIPT_BUDGET_MS: usize = 10000;
const REMOTE_INITIAL_SNAPSHOT_BUDGET_MS: usize = 3000;
pub(super) const MAX_DOM_ELEMENTS: usize = 30_000;
pub(super) const MAX_DOM_SNAPSHOT: usize = 6 * 1024 * 1024;
fn encode_binary(bytes:rquickjs::TypedArray<'_,u8>)->rquickjs::Result<String>{
    use base64::{Engine as _,engine::general_purpose::STANDARD};
    let bytes=bytes.as_bytes().filter(|bytes|bytes.len()<=6*1024*1024).ok_or_else(||rquickjs::Error::new_from_js("Uint8Array","bounded binary body"))?;
    Ok(STANDARD.encode(bytes))
}
fn decode_binary<'js>(ctx:rquickjs::Ctx<'js>,value:String)->rquickjs::Result<rquickjs::TypedArray<'js,u8>>{
    use base64::{Engine as _,engine::general_purpose::STANDARD};
    if value.len()>8*1024*1024{return Err(rquickjs::Error::new_from_js("Base64","bounded binary body"));}
    let bytes=STANDARD.decode(value).map_err(|_|rquickjs::Error::new_from_js("Base64","binary body"))?;
    rquickjs::TypedArray::new(ctx,bytes)
}
const JS_TIMEOUT_MESSAGE: &str = "JS остановлен по лимиту времени";
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug, Clone, Default)]
pub struct Source {
    pub html: String,
    pub base_url: String,
    pub color_scheme: crate::css::ColorScheme,
    pub styles: std::collections::HashMap<String, String>,
    /// First-seen order of stylesheet URLs, including bounded @import resources.
    pub style_order: Vec<String>,
    pub scripts: std::collections::HashMap<String, String>,
    pub modules: modules::ModuleGraph,
    pub csp: Vec<String>,
}
#[derive(serde::Deserialize, serde::Serialize)]
struct WorkerSource {
    html: String,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    scripts: std::collections::HashMap<String, String>,
    #[serde(default)]
    modules: modules::ModuleGraph,
    #[serde(default)]
    styles: Vec<(String, String)>,
    csp: Vec<String>,
    #[serde(default)]
    cookies: String,
    #[serde(default)]
    http_only_cookies: Vec<String>,
    #[serde(default)]
    local_storage: String,
    #[serde(default)]
    color_scheme: crate::css::ColorScheme,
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
pub(crate) fn policies_for(dom: &Element, headers: &[String]) -> Vec<String> {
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

/// Check the effective CSP before fetching a script. Integrity is checked
/// against the complete response bytes before any code is passed to QuickJS.
pub fn external_script_allowed(html: &str, headers: &[String], base: &str, target: &str, element: &Element) -> bool {
    let (Ok(document), Ok(resource)) = (url::Url::parse(base), url::Url::parse(target)) else { return false; };
    if document.scheme() == "https" && resource.scheme() != "https" { return false; }
    let dom = crate::html::parse(html);
    policies_for(&dom, headers).iter().all(|policy| csp_allows_external(policy, element, &document, &resource))
}

pub(crate) fn integrity_matches(metadata:Option<&str>,bytes:&[u8])->bool{
    use base64::{Engine as _,engine::general_purpose::{STANDARD,STANDARD_NO_PAD}};
    use sha2::{Digest,Sha256,Sha384,Sha512};
    let Some(metadata)=metadata else{return true};
    if metadata.trim().is_empty(){return true}
    let values:Vec<_>=metadata.split_ascii_whitespace().take(32).filter_map(|value|{
        let (algorithm,digest)=value.split_once('-')?;
        let rank=match algorithm{"sha256"=>1,"sha384"=>2,"sha512"=>3,_=>return None};
        let digest=digest.split('?').next()?;
        Some((rank,digest))
    }).collect();
    let Some(rank)=values.iter().map(|(rank,_)|*rank).max()else{return false};
    let expected=match rank{1=>Sha256::digest(bytes).to_vec(),2=>Sha384::digest(bytes).to_vec(),_=>Sha512::digest(bytes).to_vec()};
    values.into_iter().any(|(candidate,digest)|candidate==rank&&STANDARD.decode(digest).or_else(|_|STANDARD_NO_PAD.decode(digest)).is_ok_and(|value|value==expected))
}

fn csp_allows_connect(policy:&str,document:&url::Url,resource:&url::Url)->bool{
    csp_allows_resource(policy,"connect-src",document,resource)
}
pub(crate) fn media_allowed(policies:&[String],document:&str,resource:&str)->bool{
    let (Ok(document),Ok(resource))=(url::Url::parse(document),crate::net::allowed(resource))else{return false};
    if document.scheme()=="https"&&resource.scheme()!="https"{return false}
    policies.iter().all(|policy|csp_allows_resource(policy,"media-src",&document,&resource))
}
pub(crate) fn media_blob_allowed(policies:&[String])->bool{
    policies.iter().all(|policy|{
        let mut media=None;let mut default=None;
        for directive in policy.split(';'){
            let mut words=directive.split_whitespace();
            match words.next().unwrap_or("").to_ascii_lowercase().as_str(){
                "media-src" if media.is_none()=>media=Some(words.collect::<Vec<_>>()),
                "default-src" if default.is_none()=>default=Some(words.collect::<Vec<_>>()),
                _=>{}
            }
        }
        media.or(default).is_none_or(|sources|sources.iter().any(|source|*source=="blob:")&&!sources.contains(&"'none'"))
    })
}
fn csp_allows_resource(policy: &str, directive_name:&str, document: &url::Url, resource: &url::Url) -> bool {
    let mut connect = None;
    let mut default = None;
    for directive in policy.split(';') {
        let mut words = directive.split_whitespace();
        let Some(name) = words.next() else { continue };
        let sources: Vec<_> = words.collect();
        match name.to_ascii_lowercase().as_str() {
            name if name==directive_name&&connect.is_none() => connect = Some(sources),
            "default-src" if default.is_none() => default = Some(sources),
            _ => {}
        }
    }
    let Some(sources) = connect.or(default) else { return true };
    if sources.iter().any(|source| source.eq_ignore_ascii_case("'none'")) {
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
        let (host_pattern, port_pattern) = authority.rsplit_once(':').map_or((authority, None), |(h, p)| (h, Some(p)));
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

/// Resolve a bounded batch of requests on the trusted host. The worker
/// receives filtered response headers and bytes, never sockets or cookies.
fn fetch_requests(
    requests:&[NetworkRequest],document_url:&str,policies:&[String],
    total_requests:&mut usize,total_bytes:&mut usize,
)->Result<Vec<NetworkReply>,String>{
    use base64::{Engine as _,engine::general_purpose::STANDARD};
    if requests.len()>4{return Err("Too many network requests per frame".into())}
    let document=url::Url::parse(document_url).map_err(|_|"Invalid document URL")?;
    let mut replies=Vec::with_capacity(requests.len());
    let mut batch_bytes=0usize;
    for request in requests{
        let mut reply=NetworkReply{id:request.id,..Default::default()};
        let result=(||->Result<(),String>{
            if request.id==0||request.url.len()>8192||!matches!(request.purpose.as_str(),""|"fetch"|"script"){return Err("Invalid network request".into())}
            if *total_requests>=256{return Err("Document request limit exceeded".into())}
            let target=crate::net::resolve_resource(document_url,&request.url).ok_or("Invalid request URL")?;
            let resource=url::Url::parse(&target).map_err(|_|"Invalid request URL")?;
            let script=request.purpose=="script";
            let element=Element{tag:"script".into(),attrs:Default::default(),children:Vec::new()};
            let allowed=|resource:&url::Url|policies.iter().all(|policy|{
                if script{csp_allows_external(policy,&element,&document,resource)}else{csp_allows_connect(policy,&document,resource)}
            });
            if !allowed(&resource){return Err("Blocked by Content Security Policy".into())}
            let limit=(128*1024*1024usize).saturating_sub(*total_bytes)
                .min((4*1024*1024usize).saturating_sub(batch_bytes))
                .min(if script{4*1024*1024}else{2*1024*1024});
            if limit==0{return Err("Document network byte limit exceeded".into())}
            *total_requests+=1;
            if script{
                if !request.method.eq_ignore_ascii_case("GET")||!same_origin(&document,&resource){return Err("Dynamic classic script must be same-origin GET".into())}
                let response=crate::net::fetch(&target,Some(document_url),limit as u64,false)?;
                let final_allowed=url::Url::parse(&response.url).is_ok_and(|url|allowed(&url));
                let mime=response.mime.split(';').next().unwrap_or("").trim();
                if !final_allowed||!matches!(mime,""|"text/javascript"|"application/javascript"|"text/ecmascript"|"application/ecmascript"|"application/x-javascript"|"text/x-javascript"){return Err("Blocked script response".into())}
                *total_bytes+=response.bytes.len();
                batch_bytes+=response.bytes.len();
                reply.status=response.status;
                reply.url=response.url.clone();
                reply.body=response.text();
                reply.content_type=response.mime;
            }else{
                if request.body_base64.len()>350_000{return Err("Request body limit exceeded".into())}
                let body=STANDARD.decode(&request.body_base64).map_err(|_|"Invalid request body")?;
                let options=crate::net::fetch_api::Options{
                    method:request.method.to_ascii_uppercase(),mode:request.mode.clone(),credentials:request.credentials.clone(),
                    headers:request.headers.clone(),body,
                };
                let response=crate::net::fetch_api::fetch(&document,&target,options,limit as u64,allowed)?;
                *total_bytes+=response.bytes.len();
                batch_bytes+=response.bytes.len();
                reply.status=response.status;
                reply.url=response.url;
                reply.content_type=response.mime;
                reply.headers=response.headers;
                reply.body_base64=STANDARD.encode(response.bytes);
                reply.response_type=response.response_type.into();
                reply.redirected=response.redirected;
            }
            reply.ok=(200..300).contains(&reply.status);
            Ok(())
        })();
        if let Err(error)=result{reply.error=error.chars().take(256).collect();}
        replies.push(reply);
    }
    Ok(replies)
}

pub fn inline_script_policy(html: &str, headers: &[String]) -> (bool, bool) {
    let dom = crate::html::parse(html);
    let policies = policies_for(&dom, headers);
    let mut has_inline = false;
    let mut allowed = false;
    dom.visit_active(&mut |element| {
        if classic_inline_script(element)||modules::is_module(element)&&element.attr("src").is_none() {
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
    #[serde(default)]
    document_url: String,
    #[serde(default)]
    requests: Vec<NetworkRequest>,
    #[serde(default)]
    cookie_writes: Vec<String>,
    #[serde(default)]
    storage_writes: Vec<Vec<String>>,
    #[serde(default)]
    navigation: Option<RawNavigation>,
    #[serde(default)]
    media_ops:Vec<media::MediaOp>,
}
#[derive(Debug, serde::Deserialize)]
struct RawNavigation {
    kind: String,
    #[serde(default)]
    url: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationKind {
    Visit,
    Replace,
    Reload,
    PushState,
    ReplaceState,
}
#[derive(Clone, Debug)]
pub struct NavigationCommand {
    pub kind: NavigationKind,
    pub url: String,
}
fn validate_js_navigation(raw: RawNavigation, document_url: &str) -> Result<NavigationCommand, String> {
    let document = url::Url::parse(document_url).map_err(|_| "Некорректный URL документа")?;
    let kind = match raw.kind.as_str() {
        "visit" => NavigationKind::Visit,
        "replace" => NavigationKind::Replace,
        "reload" => NavigationKind::Reload,
        "push_state" => NavigationKind::PushState,
        "replace_state" => NavigationKind::ReplaceState,
        _ => return Err("Неизвестная команда навигации".into()),
    };
    if raw.url.len() > 8192 {
        return Err("URL навигации слишком длинный".into());
    }
    let target = document.join(&raw.url).map_err(|_| "Некорректный URL навигации")?;
    let target = crate::net::allowed(target.as_str())?;
    if kind == NavigationKind::Reload && !same_origin(&document, &target) {
        return Err("Reload должен оставаться в исходном origin".into());
    }
    if matches!(kind, NavigationKind::PushState | NavigationKind::ReplaceState)
        && !same_origin(&document, &target)
    {
        return Err("History API допускает только URL того же origin".into());
    }
    Ok(NavigationCommand { kind, url: target.into() })
}
#[derive(Debug, serde::Deserialize)]
struct NetworkRequest {
    id: u32,
    url: String,
    method: String,
    #[serde(default)]
    purpose: String,
    #[serde(default)]
    mode:String,
    #[serde(default)]
    credentials:String,
    #[serde(default)]
    headers:Vec<(String,String)>,
    #[serde(default)]
    body_base64:String,
}
#[derive(serde::Serialize,Default)]
struct NetworkReply {
    id: u32,
    ok: bool,
    status: u16,
    url: String,
    content_type: String,
    body: String,
    error: String,
    #[serde(skip_serializing_if="String::is_empty")]
    body_base64:String,
    #[serde(skip_serializing_if="Vec::is_empty")]
    headers:Vec<(String,String)>,
    #[serde(skip_serializing_if="String::is_empty")]
    response_type:String,
    redirected:bool,
}
#[derive(Debug)]
enum WorkerAction {
    Click(u32),
    Timer,
    Network(String),
}
pub struct Frame {
    pub completes_action: bool,
    pub page: Page,
    pub logs: Vec<String>,
    pub navigation: Option<NavigationCommand>,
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
    let result = run_with_modules(
        &source.html,
        &source.base_url,
        &source.csp,
        &source.scripts,
        &source.styles,
        &source.cookies,
        &source.http_only_cookies,
        &source.local_storage,
        source.color_scheme,
        &source.modules,
        |json, delay| {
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
        let pkt = match read(&mut input, Some(next), &[CLICK, TICK, NETWORK]) {
            Ok(p) => p,
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        route = next;
        tick = pkt.kind == TICK;
        match pkt.kind {
            TICK => Ok(Some(WorkerAction::Timer)),
            CLICK => {
                let id = u32::from_le_bytes(pkt.body.try_into().map_err(|_| "IPC")?);
                if id == 0 { return Err("IPC".into()); }
                Ok(Some(WorkerAction::Click(id)))
            }
            NETWORK => Ok(Some(WorkerAction::Network(
                String::from_utf8(pkt.body).map_err(|_| "Invalid network response encoding")?,
            ))),
            _ => Err("IPC".into()),
        }
        },
    );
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
    external_styles: &[(String, String)],
    exchange: impl FnMut(&str, u32) -> Result<Option<WorkerAction>, String>,
) -> Result<(), String> {
    let cookies = crate::net::cookies::visible_for(base_url);
    let http_only = crate::net::cookies::http_only_names_for(base_url);
    run_with_cookies(
        src,
        base_url,
        headers,
        external_scripts,
        external_styles,
        &cookies,
        &http_only,
        exchange,
    )
}

fn run_with_cookies(
    src: &str,
    base_url: &str,
    headers: &[String],
    external_scripts: &std::collections::HashMap<String, String>,
    external_styles: &[(String, String)],
    initial_cookies: &str,
    http_only_cookies: &[String],
    exchange: impl FnMut(&str, u32) -> Result<Option<WorkerAction>, String>,
) -> Result<(), String> {
    run_with_color_scheme(
        src,
        base_url,
        headers,
        external_scripts,
        external_styles,
        initial_cookies,
        http_only_cookies,
        crate::css::ColorScheme::Light,
        exchange,
    )
}

fn run_with_color_scheme(
    src: &str,
    base_url: &str,
    headers: &[String],
    external_scripts: &std::collections::HashMap<String, String>,
    external_styles: &[(String, String)],
    initial_cookies: &str,
    http_only_cookies: &[String],
    color_scheme: crate::css::ColorScheme,
    exchange: impl FnMut(&str, u32) -> Result<Option<WorkerAction>, String>,
) -> Result<(), String> {
    run_with_modules(src,base_url,headers,external_scripts,external_styles,initial_cookies,http_only_cookies,"",color_scheme,&modules::ModuleGraph::default(),exchange)
}
fn run_with_modules(
    src: &str,
    base_url: &str,
    headers: &[String],
    external_scripts: &std::collections::HashMap<String, String>,
    external_styles: &[(String, String)],
    initial_cookies: &str,
    http_only_cookies: &[String],
    initial_storage: &str,
    color_scheme: crate::css::ColorScheme,
    module_graph:&modules::ModuleGraph,
    mut exchange: impl FnMut(&str, u32) -> Result<Option<WorkerAction>, String>,
) -> Result<(), String> {
    let dom = crate::html::parse(src);
    let policies = policies_for(&dom, headers);
    let resource_base=crate::html::document_base(&dom,base_url);
    let mut scripts = vec![];
    let mut count = 0;
    let mut script_index = 0usize;
    dom.visit_active(&mut |e| {
        count += 1;
        if e.tag != "script" { return; }
        let index = script_index;
        script_index += 1;
        if scripts.len() >= 32 { return; }
        if modules::is_module(e){
            if e.attr("src").is_some(){
                if let Some(url)=module_graph.roots.get(&index){scripts.push((index,true,String::new(),Some(url.clone())));}
            }else if policies.iter().all(|policy|csp_allows_inline(policy,e)){
                scripts.push((index,true,e.text(),Some(modules::inline_name(&resource_base,index))));
            }
        }else if classic_inline_script(e)
            && policies.iter().all(|policy| csp_allows_inline(policy, e))
        {
            scripts.push((index, false, e.text(),None));
        } else if e.tag == "script" {
            let kind = e.attr("type").unwrap_or("").trim().to_ascii_lowercase();
            if matches!(kind.as_str(), "" | "text/javascript" | "application/javascript")
                && let Some(raw) = e.attr("src")
                && let Some(target) = crate::net::resolve_resource(&resource_base, raw)
                && let Some(code) = external_scripts.get(&target)
                && let (Ok(document), Ok(resource)) = (url::Url::parse(base_url), url::Url::parse(&target))
                && policies.iter().all(|policy| csp_allows_external(policy, e, &document, &resource))
            {
                scripts.push((index, e.attr("defer").is_some() && e.attr("async").is_none(), code.clone(),None));
            }
        }
    });
    if count > MAX_DOM_ELEMENTS { return Err(format!("Лимит {MAX_DOM_ELEMENTS} элементов")); }
    scripts.sort_by_key(|(_, deferred, _,_)| *deferred);
    let json = serde_json::to_string(&dom).map_err(|e| e.to_string())?;
    let rt = Runtime::new().map_err(|e| e.to_string())?;
    rt.set_memory_limit(128 * 1024 * 1024);
    module_graph.install(&rt);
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
    if remote(base_url){
        deadline.store(
            clock.elapsed().as_millis() as usize + REMOTE_INITIAL_SCRIPT_BUDGET_MS,
            Ordering::Relaxed,
        );
    }
    let js = Context::full(&rt).map_err(|e| e.to_string())?;
    js.with(|ctx| {
        let error = |e: rquickjs::Error| {
            if clock.elapsed().as_millis() as usize >= deadline.load(Ordering::Relaxed) {
                return JS_TIMEOUT_MESSAGE.to_owned();
            }
            let value = ctx.catch();
            value
                .as_exception()
                .and_then(|e| e.message().map(|message| {
                    let first=remote(base_url).then(||e.stack()).flatten().and_then(|stack|stack.lines().find(|line|line.contains("at ")).map(str::to_owned));
                    if let Some(first)=first{format!("{message} ({})",first.trim())}else{message}
                }))
                .map(|s| s.chars().take(240).collect())
                .unwrap_or_else(|| e.to_string())
        };
        let init: Function = ctx.eval(include_str!("dom.js")).map_err(&error)?;
        let style_json = serde_json::to_string(external_styles).map_err(|e| e.to_string())?;
        let recover = remote(base_url);
        let parse_fragment = Function::new(ctx.clone(), |html: String, context: String, svg: bool| {
            serde_json::to_string(&crate::html::parse_fragment(&html,&context,svg)).unwrap_or_else(|_|"[]".into())
        }).map_err(&error)?;
        let random_bytes=Function::new(ctx.clone(),|count:u32|->Vec<u8>{
            if count>65_536{return Vec::new()}
            let mut bytes=vec![0;count as usize];
            if getrandom::fill(&mut bytes).is_err(){bytes.clear()}
            bytes
        }).map_err(&error)?;
        let resolve_url=Function::new(ctx.clone(),|input:String,base:String|->Option<String>{
            if input.len()>8192||base.len()>8192{return None}
            let parsed=if base.is_empty(){url::Url::parse(&input)}else{url::Url::parse(&base).and_then(|base|base.join(&input))};
            let parsed=parsed.ok()?;
            if parsed.as_str().len()>8192{return None}
            serde_json::to_string(&serde_json::json!({
                "href":parsed.as_str(),"protocol":format!("{}:",parsed.scheme()),
                "hostname":parsed.host_str().unwrap_or(""),"host":parsed.port().map_or_else(||parsed.host_str().unwrap_or("").to_owned(),|port|format!("{}:{port}",parsed.host_str().unwrap_or(""))),
                "port":parsed.port().map(|p|p.to_string()).unwrap_or_default(),"pathname":parsed.path(),
                "search":parsed.query().map(|q|format!("?{q}")).unwrap_or_default(),
                "hash":parsed.fragment().map(|f|format!("#{f}")).unwrap_or_default(),
                "origin":parsed.origin().ascii_serialization(),"username":parsed.username(),"password":parsed.password().unwrap_or("")
            })).ok()
        }).map_err(&error)?;
        let parse_document=Function::new(ctx.clone(),|html:String|->String{
            if html.len()>512*1024{return "{}".into()}
            serde_json::to_string(&crate::html::parse(&html)).unwrap_or_else(|_|"{}".into())
        }).map_err(&error)?;
        let css_declarations=Function::new(ctx.clone(),|source:String|crate::css::web_declarations(&source)).map_err(&error)?;
        let css_rules=Function::new(ctx.clone(),move |source:String,base:String,width:f32,height:f32|{
            crate::css::web_rules(&source,&base,crate::css::Viewport::new(width,height).with_color_scheme(color_scheme))
        }).map_err(&error)?;
        let css_query=Function::new(ctx.clone(),|tree:String,selector:String|{
            crate::css::web_query(&tree,&selector).and_then(|values|serde_json::to_string(&values).ok())
        }).map_err(&error)?;
        let encode_binary=Function::new(ctx.clone(),encode_binary).map_err(&error)?;
        let decode_binary=Function::new(ctx.clone(),decode_binary).map_err(&error)?;
        let mut args = rquickjs::function::Args::new(ctx.clone(),17);
        args.push_arg(json).map_err(&error)?;
        args.push_arg(base_url).map_err(&error)?;
        args.push_arg(style_json).map_err(&error)?;
        args.push_arg(recover).map_err(&error)?;
        args.push_arg(initial_cookies).map_err(&error)?;
        args.push_arg(http_only_cookies).map_err(&error)?;
        args.push_arg(color_scheme.as_name()).map_err(&error)?;
        args.push_arg(parse_fragment).map_err(&error)?;
        args.push_arg(random_bytes).map_err(&error)?;
        args.push_arg(resolve_url).map_err(&error)?;
        args.push_arg(parse_document).map_err(&error)?;
        args.push_arg(css_declarations).map_err(&error)?;
        args.push_arg(css_rules).map_err(&error)?;
        args.push_arg(css_query).map_err(&error)?;
        args.push_arg(initial_storage).map_err(&error)?;
        args.push_arg(encode_binary).map_err(&error)?;
        args.push_arg(decode_binary).map_err(&error)?;
        let dispatch: Function = init
            .call_arg(args)
            .map_err(|e| {
                let msg = error(e);
                if recover { format!("DOM initialization: {msg}") } else { msg }
            })?;
        let mut interactive = false;
        let mut initial_script_timed_out = false;
        let mut navigation_started=false;
        let mut module_promises=Vec::new();
        for (index, deferred, script,module_name) in scripts {
            if deferred && !interactive {
                dispatch.call::<_, ()>((-7, clock.elapsed().as_secs_f64() * 1000., "")).map_err(&error)?;
                interactive = true;
            }
            dispatch.call::<_, ()>((-6, clock.elapsed().as_secs_f64() * 1000., index.to_string())).map_err(&error)?;
            let result=if let Some(name)=module_name{
                let promise=if module_graph.roots.contains_key(&index){
                    let wrapper=modules::inline_name(&resource_base,index);
                    rquickjs::Module::evaluate(ctx.clone(),wrapper,format!("import {};",serde_json::to_string(&name).unwrap_or_default()))
                }else{
                    rquickjs::Module::declare(ctx.clone(),name,script).and_then(|module|{
                        module.meta()?.set("url",base_url)?;
                        module.eval().map(|(_,promise)|promise)
                    })
                };
                promise.and_then(|promise|{
                    for _ in 0..64{if promise.state()!=rquickjs::promise::PromiseState::Pending||!ctx.execute_pending_job(){break}}
                    match promise.result::<()>(){Some(result)=>result,None=>{module_promises.push(promise);Ok(())}}
                })
            }else{ctx.eval::<(),_>(script)};
            if let Err(failure)=result {
                let message = error(failure);
                let timed_out = clock.elapsed().as_millis() as usize >= deadline.load(Ordering::Relaxed);
                if recover && timed_out && !message.to_ascii_lowercase().contains("out of memory") {
                    deadline.store(
                        clock.elapsed().as_millis() as usize + REMOTE_INITIAL_SNAPSHOT_BUDGET_MS,
                        Ordering::Relaxed,
                    );
                    dispatch.call::<_, ()>((-5, clock.elapsed().as_secs_f64() * 1000., message)).map_err(&error)?;
                    initial_script_timed_out = true;
                    break;
                }
                if !recover || timed_out || message.to_ascii_lowercase().contains("out of memory") {
                    return Err(message);
                }
                // A page's unsupported API or ordinary exception must not discard
                // its DOM, stop later scripts, or prevent first paint.
                dispatch.call::<_, ()>((-5, clock.elapsed().as_secs_f64() * 1000., message)).map_err(&error)?;
            }
            if dispatch.call::<_,bool>((-8,clock.elapsed().as_secs_f64()*1000.,"")).map_err(&error)?{
                navigation_started=true;
                break;
            }
        }
        let mut action = if initial_script_timed_out||navigation_started { -1i64 } else { 0i64 };
        let mut skip_pending_jobs = initial_script_timed_out||navigation_started;
        let mut network_response = String::new();
        let mut interrupted_events=0usize;
        loop {
            if action == -4 || recover && action != -1 {
                let budget=if action == -4 {2200}else{1200};
                deadline.store(clock.elapsed().as_millis() as usize + budget, Ordering::Relaxed);
            }
            if action != -1 && let Err(failure) = dispatch.call::<_, ()>((action, clock.elapsed().as_secs_f64() * 1000., network_response.as_str())) {
                let message = error(failure);
                let timed_out = clock.elapsed().as_millis() as usize >= deadline.load(Ordering::Relaxed);
                if !recover || message.to_ascii_lowercase().contains("out of memory") {
                    return Err(if recover { format!("DOM event: {message}") } else { message });
                }
                if timed_out {interrupted_events+=1;if interrupted_events>=3{return Err(format!("DOM event: {message}"));}}
                deadline.store(
                    clock.elapsed().as_millis() as usize + REMOTE_INITIAL_SNAPSHOT_BUDGET_MS,
                    Ordering::Relaxed,
                );
                if action==-3 {dispatch.call::<_,()>((-9,clock.elapsed().as_secs_f64()*1000.,"")).map_err(&error)?;}
                dispatch.call::<_, ()>((-5, clock.elapsed().as_secs_f64() * 1000., format!("DOM event: {message}"))).map_err(&error)?;
                skip_pending_jobs = true;
            }else{interrupted_events=0;}
            network_response.clear();
            if !skip_pending_jobs {
                for _ in 0..64 {
                    if !ctx.execute_pending_job() {
                        break;
                    }
                }
                if ctx.execute_pending_job() {
                    return Err("Лимит очереди микрозадач".into());
                }
            }
            skip_pending_jobs = false;
            let mut pending=Vec::new();
            for promise in module_promises.drain(..){
                match promise.result::<()>(){Some(Ok(()))=>{},Some(Err(failure))=>{
                    let message=error(failure);
                    dispatch.call::<_,()>((-5,clock.elapsed().as_secs_f64()*1000.,message)).map_err(&error)?;
                },None=>pending.push(promise)}
            }
            module_promises=pending;
            let now = clock.elapsed().as_secs_f64() * 1000.;
            if recover {
                deadline.store(
                    clock.elapsed().as_millis() as usize + REMOTE_INITIAL_SNAPSHOT_BUDGET_MS,
                    Ordering::Relaxed,
                );
            }
            let json: String = dispatch.call((-1, now, "")).map_err(|e|{let msg=error(e);if recover{format!("DOM snapshot: {msg}")}else{msg}})?;
            let delay: u32 = dispatch.call((-2, now, "")).map_err(&error)?;
            if json.len() > MAX_DOM_SNAPSHOT {
                return Err("DOM больше 6 МиБ".into());
            }
            let Some(next) = exchange(&json, delay)? else {
                break;
            };
            match next {
                WorkerAction::Click(id) => action = i64::from(id),
                WorkerAction::Timer => action = -3,
                WorkerAction::Network(body) => { action = -4; network_response = body; }
            }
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
    fn example_com_current_external_script_renders_all_languages_and_svg() {
        // Mirrors the current compact example.com shell and its /s.js payload.
        let html = r#"<!doctype html><html lang=en><head><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>Example Domain</title><style>
            html{color-scheme:light dark;background:light-dark(#eee,#222)}
            body{font:16px/1.6 system-ui,sans-serif;max-width:26em;margin:auto;padding:25vh 2em 2em;text-align:center}
        </style></head><body><p>This domain is for use in documentation examples without needing permission. This is not a service; avoid relying on it for testing and monitoring purposes.</p><a href="https://iana.org/help/example-domains">Learn more</a><script src=/s.js></script></body></html>"#;
        let script = r#"var B = document.body, P, p;
            B.children[0].insertAdjacentHTML("afterend", "<p lang=ar dir=rtl>هذا النطاق مُخصص للاستخدام في أمثلة التوثيق دون الحاجة إلى إذن. هذه ليست خدمة، يُرجى تجنب الاعتماد عليها لأغراض الاختبار والمراقبة.</p><p lang=zh>该域名仅用于文档示例，无需获得许可。这并非一项服务，请勿将其用于测试和监控目的。</p><p lang=fr>L’usage de ce domaine est réservé à des exemples de documentation, sans autorisation préalable. Il ne s’agit pas d’un service ; son utilisation à des fins de test ou de surveillance est à éviter.</p><p lang=ru>Данный домен предназначен для использования в примерах документации без необходимости получения предварительного разрешения. Это не сервис; не рекомендуется его использование для тестирования и мониторинга.</p><p lang=es>Este dominio está destinado al uso en ejemplos de documentación sin necesidad de permiso. Esto no es un servicio; evitar utilizarlo para realizar pruebas y monitoreos.</p><a href=https://iana.org/help/example-domains>Learn more</a>");
            P = [...B.querySelectorAll("p")]; P[0].lang = "en";
            navigator.languages.some(l => p = P.find(p => p.lang == l.split("-")[0])); p = p || P[0]; B.prepend(p);
            B.insertAdjacentHTML("afterbegin", '<style>svg{display:block;margin:-2.75em auto 0;opacity:.55}p+p{font-size:.875em;opacity:.6}</style><svg viewBox=0,0,20,20 width=44 height=44 fill=currentColor aria-hidden=true><path fill=none stroke=currentColor stroke-width=1.3 stroke-linejoin=round d="M6 4H3v12q4 0 7 1.5-1-3.5-4-4.5V2q3.5 1 4 3v12.5q3-1.5 7-1.5V4q-4.5 0-7 1"/><g transform=rotate(-6,13.6,8.3)><path id=q d="M11.5 6.6h1.8v1.8l-1 1.6-.6-.3.8-1.3h-1z"/><use href=#q x=2.4 /></g></svg>');"#;
        let scripts = std::collections::HashMap::from([(
            "https://example.com/s.js".to_owned(), script.to_owned(),
        )]);
        let mut serialized = None;
        run(html, "https://example.com/", &[], &scripts, &[], |json, _| {
            serialized = Some(json.to_owned());
            Ok(None)
        }).unwrap();
        let snapshot: Snapshot = serde_json::from_str(&serialized.expect("initial DOM snapshot")).unwrap();
        let page = layout::from_dom("https://example.com/", &snapshot.root, |_| None);
        assert_eq!(page.canvas_bg, crate::css::color("#eee"), "light-dark canvas background should cover the page viewport");
        for phrase in [
            "documentation examples", "هذا النطاق مُخصص", "该域名仅用于文档示例",
            "L’usage de ce domaine", "Данный домен предназначен", "Este dominio está destinado", "Learn more"
        ] {
            assert!(page.text.contains(phrase), "missing localized content: {phrase}; rendered: {}", page.text);
        }
        fn has_svg_with_stroke(blocks: &[crate::render::Block]) -> bool {
            blocks.iter().any(|block| match &block.kind {
                crate::render::Kind::Svg(svg) => !svg.shapes.is_empty(),
                crate::render::Kind::Group(children) => has_svg_with_stroke(children),
                _ => false,
            })
        }
        assert!(has_svg_with_stroke(&page.blocks), "example.com's inline SVG icon should produce renderable shapes");
    }

    #[test]
    fn fetch_and_xhr_get_responses_return_to_the_isolated_dom() {
        let html = r#"<html><body><script>
            fetch('/api/data').then(response => response.json()).then(data => document.body.append(' fetch:' + data.message));
            const xhr = new XMLHttpRequest(); xhr.open('GET', '/api/xhr');
            xhr.onload = () => document.body.append(' xhr:' + xhr.responseText); xhr.send();
        </script></body></html>"#;
        let mut cycles = 0;
        let mut final_snapshot = None;
        let replies = serde_json::to_string(&[
            NetworkReply { id: 1, ok: true, status: 200, url: "https://example.org/api/data".into(), content_type: "application/json".into(), body: r#"{"message":"json-ok"}"#.into(), error: String::new(),..Default::default() },
            NetworkReply { id: 2, ok: true, status: 200, url: "https://example.org/api/xhr".into(), content_type: "text/plain".into(), body: "xhr-ok".into(), error: String::new(),..Default::default() },
        ]).unwrap();
        run(html, "https://example.org/", &[], &std::collections::HashMap::new(), &[], |json, _| {
            cycles += 1;
            if cycles == 1 {
                let snapshot: Snapshot = serde_json::from_str(json).unwrap();
                assert_eq!(snapshot.requests.len(), 2);
                assert_eq!(snapshot.requests[0].method, "GET");
                Ok(Some(WorkerAction::Network(replies.clone())))
            } else {
                final_snapshot = Some(json.to_owned());
                Ok(None)
            }
        }).unwrap();
        let snapshot: Snapshot = serde_json::from_str(&final_snapshot.expect("final snapshot")).unwrap();
        let page = layout::from_dom("https://example.org/", &snapshot.root, |_| None);
        assert!(page.text.contains("fetch:json-ok"), "{}", page.text);
        assert!(page.text.contains("xhr:xhr-ok"), "{}", page.text);
        assert!(page.text.contains("xhr:xhr-ok"), "{}", page.text);
    }

    #[test]
    fn computed_style_reads_bounded_linked_stylesheets() {
        let html = r#"<html><head><title>before</title><link rel="stylesheet" href="/site.css"></head>
            <body><div class="card"><p>content</p></div><script>
            const style = getComputedStyle(document.querySelector('.card'));
            document.title = style.display + '|' + style.color;
            </script></body></html>"#;
        let styles = vec![(
            "https://example.org/site.css".to_owned(),
            ".card { display: grid; color: #123456; }".to_owned(),
        )];
        let mut serialized = None;
        run(html, "https://example.org/", &[], &std::collections::HashMap::new(), &styles, |json, _| {
            serialized = Some(json.to_owned());
            Ok(None)
        }).unwrap();
        let snapshot: Snapshot = serde_json::from_str(&serialized.expect("DOM snapshot")).unwrap();
        let page = layout::from_dom("https://example.org/", &snapshot.root, |_| None);
        assert_eq!(page.title, "grid|#123456");
    }

    #[test]
    fn document_cookie_hides_http_only_names_and_publishes_writes() {
        let html = r#"<html><head><title>before</title></head><body><script>
            document.title = document.cookie;
            document.cookie = "session=script-value; Path=/";
            document.cookie = "theme=dark; Path=/";
            </script></body></html>"#;
        let mut serialized = None;
        run_with_cookies(
            html,
            "https://cookie-test.example/",
            &[],
            &std::collections::HashMap::new(),
            &[],
            "theme=light",
            &["session".into()],
            |json, _| {
                serialized = Some(json.to_owned());
                Ok(None)
            },
        )
        .unwrap();
        let snapshot: Snapshot =
            serde_json::from_str(&serialized.expect("DOM snapshot")).unwrap();
        let page = layout::from_dom("https://cookie-test.example/", &snapshot.root, |_| None);
        assert_eq!(page.title, "theme=light");
        assert_eq!(snapshot.cookie_writes, ["theme=dark; Path=/"]);
    }

    #[test]
    fn match_media_uses_the_selected_color_scheme() {
        let html=r#"<html><head><title></title></head><body><script>
            document.title = matchMedia("(prefers-color-scheme: dark)").matches + "|" +
                matchMedia("(prefers-color-scheme: light)").matches;
            </script></body></html>"#;
        let mut serialized=None;
        run_with_color_scheme(
            html,
            "https://theme-test.example/",
            &[],
            &std::collections::HashMap::new(),
            &[],
            "",
            &[],
            crate::css::ColorScheme::Dark,
            |json,_|{serialized=Some(json.to_owned());Ok(None)},
        ).unwrap();
        let snapshot:Snapshot=serde_json::from_str(&serialized.expect("DOM snapshot")).unwrap();
        let page=layout::from_dom("https://theme-test.example/",&snapshot.root, |_|None);
        assert_eq!(page.title,"true|false");
    }

    #[test]
    fn modules_custom_elements_and_servo_queries(){
        let html=r#"<title>before</title><x-card></x-card><section><p class="active">one</p><span></span><p class="active">two</p></section>
        <script type="module">
            import {value} from "./dep.js";
            class Card extends HTMLElement {
                connectedCallback(){
                    const shadow=this.attachShadow({mode:"open"});
                    shadow.innerHTML="<style>p {color:red}</style><p>shadow works</p>";
                }
            }
            customElements.define("x-card",Card);
            document.title=value+"|"+document.querySelector("section:has(>span) > p:nth-child(2 of .active)").textContent;
        </script>"#;
        let mut graph=modules::ModuleGraph::default();
        graph.sources.insert("https://example.org/dep.js".into(),"export const value='module works';".into());
        let mut serialized=None;
        run_with_modules(html,"https://example.org/",&[],&Default::default(),&[],"",&[],"",crate::css::ColorScheme::Light,&graph,|json,_|{serialized=Some(json.to_owned());Ok(None)}).unwrap();
        let snapshot:Snapshot=serde_json::from_str(&serialized.unwrap()).unwrap();
        let page=layout::from_dom("https://example.org/",&snapshot.root,|_|None);
        assert_eq!(page.title,"module works|two");
        assert!(page.text.contains("shadow works"));
    }

    #[test]
    fn fetch_and_media_source_have_bounded_binary_operations(){
        let html=r#"<video id="v"></video><script>
            fetch("/api",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({cat:true})});
            const source=new MediaSource();
            source.addEventListener("sourceopen",()=>{
                const buffer=source.addSourceBuffer("video/mp4");
                buffer.appendBuffer(new Uint8Array([1,2,3]).buffer);
            });
            document.getElementById("v").src=URL.createObjectURL(source);
        </script>"#;
        let mut serialized=None;
        run(html,"https://example.org/",&[],&Default::default(),&[],|json,_|{serialized=Some(json.to_owned());Ok(None)}).unwrap();
        let snapshot:Snapshot=serde_json::from_str(&serialized.unwrap()).unwrap();
        assert_eq!(snapshot.requests[0].method,"POST");
        assert!(!snapshot.requests[0].body_base64.is_empty());
        let mut store=media::MediaStore::default();
        store.apply(snapshot.media_ops).unwrap();
        assert_eq!(store.assets[&1].tracks[&1].chunks[0].as_ref(),"AQID");
    }

    #[test]
    fn modern_web_apis_provide_real_values(){
        let src=r#"<script>
            const bytes=new TextEncoder().encode("кот🐱");
            const decoder=new TextDecoder();
            const doc=new DOMParser().parseFromString("<title>Parser</title><p id='x'>yes</p>", "text/html");
            const url=new URL("../next?x=1", "https://example.org/a/b/");
            url.searchParams.set("x","two words");
            const random=crypto.getRandomValues(new Uint8Array(16));
            document.title=[decoder.decode(bytes),atob(btoa("hello")),doc.title,doc.getElementById("x").textContent,url.href,random.length,crypto.randomUUID().length].join("|")
        </script>"#;
        let mut serialized=None;
        run(src,"https://example.org/",&[],&std::collections::HashMap::new(),&[],|json,_|{serialized=Some(json.to_owned());Ok(None)}).unwrap();
        let snapshot:Snapshot=serde_json::from_str(&serialized.unwrap()).unwrap();
        let page=layout::from_dom("https://example.org/",&snapshot.root,|_|None);
        assert_eq!(page.title,"кот🐱|hello|Parser|yes|https://example.org/a/next?x=two+words|16|36");
    }

    #[test]
    fn history_api_publishes_only_same_origin_navigation() {
        let html = r#"<html><body><script>
            history.pushState({page:2}, "", "/next");
            document.title = location.pathname;
            </script></body></html>"#;
        let mut serialized = None;
        run(
            html,
            "https://history-test.example/start",
            &[],
            &std::collections::HashMap::new(),
            &[],
            |json, _| {
                serialized = Some(json.to_owned());
                Ok(None)
            },
        )
        .unwrap();
        let snapshot: Snapshot =
            serde_json::from_str(&serialized.expect("DOM snapshot")).unwrap();
        let navigation = validate_js_navigation(
            snapshot.navigation.expect("history command"),
            "https://history-test.example/start",
        )
        .unwrap();
        assert_eq!(navigation.kind, NavigationKind::PushState);
        assert_eq!(navigation.url, "https://history-test.example/next");
        assert_eq!(snapshot.document_url, "https://history-test.example/next");

        assert!(validate_js_navigation(
            RawNavigation {
                kind: "push_state".into(),
                url: "https://elsewhere.example/".into(),
            },
            "https://history-test.example/start",
        )
        .is_err());

        let mut serialized = None;
        run(
            r#"<script>history.pushState({}, "", "/next"); location.reload()</script>"#,
            "https://history-test.example/start",
            &[],
            &std::collections::HashMap::new(),
            &[],
            |json, _| {
                serialized = Some(json.to_owned());
                Ok(None)
            },
        )
        .unwrap();
        let snapshot: Snapshot =
            serde_json::from_str(&serialized.expect("reload snapshot")).unwrap();
        let reload = validate_js_navigation(
            snapshot.navigation.expect("reload command"),
            "https://history-test.example/start",
        )
        .unwrap();
        assert_eq!(reload.kind, NavigationKind::Reload);
        assert_eq!(reload.url, "https://history-test.example/next");
    }

    #[test]
    fn remote_initial_script_budget_allows_slow_but_bounded_pages() {
        let html = r#"<html><head><title>before</title></head><body><script>
            const start = Date.now();
            while (Date.now() - start < 1000) {}
            document.title = "rendered";
            </script></body></html>"#;
        let mut serialized = None;
        run(
            html,
            "https://slow-page.example/",
            &[],
            &std::collections::HashMap::new(),
            &[],
            |json, _| {
                serialized = Some(json.to_owned());
                Ok(None)
            },
        )
        .unwrap();
        let snapshot: Snapshot =
            serde_json::from_str(&serialized.expect("DOM snapshot")).unwrap();
        let page = layout::from_dom("https://slow-page.example/", &snapshot.root, |_| None);
        assert_eq!(page.title, "rendered");
    }

    #[test]
    fn remote_dom_snapshot_preserves_google_form_alignment() {
        let html = r#"<html><body><form action="/search"><table><tr>
            <td width="25%">&nbsp;</td><td align="center">
            <input name="q" size="57"><input type="submit" value="Search">
            </td></tr></table></form></body></html>"#;
        let mut serialized = None;
        run(
            html,
            "https://www.google.com/",
            &[],
            &std::collections::HashMap::new(),
            &[],
            |json, _| {
                serialized = Some(json.to_owned());
                Ok(None)
            },
        )
        .unwrap();
        let snapshot: Snapshot =
            serde_json::from_str(&serialized.expect("DOM snapshot")).unwrap();
        let page = layout::from_dom("https://www.google.com/", &snapshot.root, |_| None);
        let form = page
            .blocks
            .iter()
            .find(|block| matches!(block.kind, Kind::Form { .. }))
            .unwrap();
        assert_eq!(form.style.align, 1);
    }

    #[test]
    fn remote_dom_event_timeout_still_publishes_static_document() {
        let html = r#"<html><body><p>Static content remains visible</p><script>
            document.addEventListener("DOMContentLoaded",()=>{while(true){}});
            </script></body></html>"#;
        let mut serialized = None;
        run(
            html,
            "https://stalled-page.example/",
            &[],
            &std::collections::HashMap::new(),
            &[],
            |json, _| {
                serialized = Some(json.to_owned());
                Ok(None)
            },
        )
        .unwrap();
        let snapshot: Snapshot =
            serde_json::from_str(&serialized.expect("DOM snapshot")).unwrap();
        let page = layout::from_dom("https://stalled-page.example/", &snapshot.root, |_| None);
        assert!(page.text.contains("Static content remains visible"));
        assert!(snapshot.logs.iter().any(|log| log.contains(JS_TIMEOUT_MESSAGE)));
    }

    #[test]
    fn remote_stalled_interval_does_not_stop_other_timers(){
        let html=r#"<title>initial</title><script>setInterval(()=>{while(true){}},16);setTimeout(()=>document.title='recovered',35)</script>"#;
        let mut frames=Vec::new();
        run(html,"https://stalled-page.example/",&[],&Default::default(),&[],|json,_|{
            frames.push(serde_json::from_str::<Snapshot>(json).unwrap());
            if frames.len()==1{std::thread::sleep(std::time::Duration::from_millis(50));}
            Ok((frames.len()<3).then_some(WorkerAction::Timer))
        }).unwrap();
        assert!(frames[1].logs.iter().any(|s|s.contains(JS_TIMEOUT_MESSAGE)));
        assert_eq!(layout::from_dom("https://stalled-page.example/",&frames[2].root,|_|None).title,"recovered");
    }

    #[test]
    fn mutation_observer_receives_bounded_dom_changes() {
        let html = r#"<html><head><title>before</title></head><body><p id="target">one</p><script>
            const target = document.getElementById('target');
            const seen = [];
            const observer = new MutationObserver(records => {
              for (const record of records) seen.push(record.type);
              document.title = [...new Set(seen)].sort().join(',');
            });
            observer.observe(target, {attributes:true, childList:true, characterData:true, subtree:true});
            target.setAttribute('class','changed');
            target.firstChild.textContent = 'two';
            target.append(document.createElement('span'));
            </script></body></html>"#;
        let mut serialized = None;
        run(html, "https://example.org/", &[], &std::collections::HashMap::new(), &[], |json, _| {
            serialized = Some(json.to_owned());
            Ok(None)
        }).unwrap();
        let snapshot: Snapshot = serde_json::from_str(&serialized.expect("DOM snapshot")).unwrap();
        let page = layout::from_dom("https://example.org/", &snapshot.root, |_| None);
        assert_eq!(page.title, "attributes,characterData,childList");
    }

    #[test]
    fn connect_csp_applies_to_fetch_and_rejects_cross_origin() {
        let document = url::Url::parse("https://example.org/page").unwrap();
        let same = url::Url::parse("https://example.org/api").unwrap();
        let other = url::Url::parse("https://api.example.net/data").unwrap();
        assert!(csp_allows_connect("connect-src 'self'", &document, &same));
        assert!(!csp_allows_connect("connect-src 'self'", &document, &other));
        assert!(!csp_allows_connect("default-src 'none'; connect-src 'none'", &document, &same));
        assert!(csp_allows_connect("img-src 'none'", &document, &same));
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
    fn framework_navigation_timing_character_data_and_message_channel() {
        let mut s=session(r#"<title>waiting</title><div id="root"><span>Cat</span><em>!</em></div><script>
          const root=document.getElementById('root'), node=root.firstChild.firstChild;
          if(!(node instanceof CharacterData)||node.substringData(0,2)!=='Ca')throw Error('CharacterData');
          node.insertData(3,'s'); const tail=node.splitText(3);
          if(tail.data!=='s'||node.wholeText!=='Cats')throw Error('splitText');
          const walker=document.createTreeWalker(root,NodeFilter.SHOW_TEXT); const pieces=[];
          for(let n=walker.nextNode();n;n=walker.nextNode())pieces.push(n.data);
          if(pieces.join('')!=='Cats!')throw Error('TreeWalker');
          if(!(root.compareDocumentPosition(tail)&Node.DOCUMENT_POSITION_CONTAINED_BY))throw Error('position');
          if(performance.getEntriesByType('navigation').length!==1)throw Error('navigation timing');
          performance.mark('start'); performance.measure('elapsed','start');
          if(performance.getEntriesByName('elapsed')[0].duration<0)throw Error('performance');
          const original={value:1}, channel=new MessageChannel();
          channel.port1.onmessage=e=>{document.title=e.data.value===1?'channel OK':'invalid clone';channel.port1.close()};
          channel.port2.postMessage(original); original.value=2;
        </script>"#);
        assert_eq!(frame(&mut s).unwrap().page.title,"waiting");
        assert_eq!(frame(&mut s).unwrap().page.title,"channel OK");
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
        let style = &f.page.blocks[0].text_runs()[0].style;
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
        assert_eq!(frame.logs, ["function undefined undefined undefined"])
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
    fn document_prototypes_fragments_and_script_errors_are_compatible() {
        let html=r##"<title>before</title><main id="app"></main>
          <script>throw new ReferenceError("ordinary failure")</script>
          <script>
            if (!(document instanceof Document) || !(document instanceof HTMLDocument) ||
                document instanceof Element || document.nodeType!==Node.DOCUMENT_NODE) throw Error("document");
            const fragment=document.createDocumentFragment();
            const item=document.createElement("span"); item.id="item"; item.innerHTML='<b title="a > b">A &amp; B</b>';
            fragment.appendChild(item);
            document.getElementById("app").appendChild(fragment);
            if (fragment.childNodes.length || !(item instanceof HTMLSpanElement) ||
                item.firstChild.getAttribute("title")!=="a > b" ||
                item.textContent!=="A & B" || item.ownerDocument!==document ||
                document.querySelectorAll("#item").item(0)!==item) throw Error("nodes");
            const clone=item.cloneNode(true); clone.id="clone"; item.after(clone);
            document.title=document.currentScript instanceof HTMLScriptElement?"ok":"bad";
          </script>"##;
        run(html,"https://example.org/",&[],&Default::default(),&[],|json,_|{
            let snapshot:Snapshot=serde_json::from_str(json).unwrap();
            assert_eq!(crate::html::find_text(&snapshot.root,"title").as_deref(),Some("ok"));
            assert!(snapshot.logs.iter().any(|line|line.contains("ordinary failure")));
            let mut count=0;snapshot.root.visit(&mut |el|if el.attr("id")==Some("clone"){count+=1});
            assert_eq!(count,1);
            Ok(None)
        }).unwrap();
    }

    #[test]
    fn dynamic_script_requests_execute_with_current_script_and_load_event() {
        let html=r#"<title>initial</title><script>
            const script=document.createElement("script");
            script.src="/chunk.js";
            script.onload=()=>document.title+=" loaded";
            document.head.appendChild(script);
        </script>"#;
        let mut frames=0;
        run(html,"https://example.org/",&[],&Default::default(),&[],|json,_|{
            let snapshot:Snapshot=serde_json::from_str(json).unwrap();
            frames+=1;
            if frames==1{
                assert_eq!(snapshot.requests.len(),1);
                assert_eq!(snapshot.requests[0].purpose,"script");
                Ok(Some(WorkerAction::Network(r#"[{"id":1,"ok":true,"status":200,"body":"document.title=document.currentScript instanceof HTMLScriptElement?'chunk':'bad'"}]"#.into())))
            }else{
                assert_eq!(crate::html::find_text(&snapshot.root,"title").as_deref(),Some("chunk loaded"));
                Ok(None)
            }
        }).unwrap();
        assert_eq!(frames,2);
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
    fn start() -> (Session,u32) {
        let mut s=Session::start(LAB.into(),Arc::new(Source{html:"<button id='b'>Run</button><script>document.getElementById('b').onclick=()=>document.title='alive'</script>".into(),..Default::default()}),Default::default()).unwrap();
        let f = s.rx.recv_timeout(Duration::from_secs(6)).unwrap().unwrap();
        assert_eq!(f.page.title, LAB);
        s.busy = false;
        fn button_id(blocks:&[crate::render::Block])->Option<u32>{
            for block in blocks {
                match &block.kind {
                    crate::render::Kind::Button{id,..}=>return Some(*id),
                    crate::render::Kind::Group(children)=>if let Some(id)=button_id(children){return Some(id)},
                    _=>{}
                }
            }
            None
        }
        let id=button_id(&f.page.blocks).expect("button event");
        (s,id)
    }
    #[test]
    fn two_processes_crash_one_and_restart() {
        let (a,_) = start();
        let (mut b,button) = start();
        let pid = a.pid.load(Ordering::Acquire);
        assert_ne!(pid, b.pid.load(Ordering::Acquire));
        assert_ne!(pid, std::process::id());
        a.crash();
        assert!(a.rx.recv_timeout(Duration::from_secs(4)).unwrap().is_err());
        b.click(button);
        assert_eq!(
            b.rx.recv_timeout(Duration::from_secs(4))
                .unwrap()
                .unwrap()
                .page
                .title,
            "alive"
        );
        let (c,_) = start();
        assert_ne!(pid, c.pid.load(Ordering::Acquire));
    }
    #[test]
    fn twenty_shutdown_cycles_reap_children() {
        for _ in 0..20 {
            let (mut s,_) = start();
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
        let (mut s,button) = start();
        let pid = s.pid.load(Ordering::Acquire);
        // This test stops only its own just-spawned worker, outside the JS interrupt mechanism.
        assert!(pid > 1);
        assert_eq!(unsafe { libc::kill(pid as i32, libc::SIGSTOP) }, 0);
        s.click(button);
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
