//! One connection pool. Redirects are followed explicitly so every hop is checked.
pub mod cache;
pub mod cookies;
pub mod fetch_api;
pub mod storage;
use crate::adblock;
use encoding_rs::{Encoding, UTF_8};
use std::sync::Arc;
use std::{io::Cursor, sync::OnceLock, time::Duration};
use url::Url;
pub struct Response {
    pub url: String,
    pub bytes: Arc<[u8]>,
    pub cached: bool,
    pub csp: Vec<String>,
    pub mime: String,
    pub status: u16,
}
pub fn allowed(s: &str) -> Result<Url, String> {
    let url = Url::parse(s).map_err(|e| e.to_string())?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Нужен HTTP(S) адрес без логина и пароля".into());
    }
    let host = url.host_str().ok_or("Нет имени сайта")?;
    if adblock::is_blocked_host(host) {
        return Err(format!("Домен заблокирован: {host}"));
    }
    Ok(url)
}
pub fn resolve(base: &str, link: &str) -> Option<String> {
    let url = Url::parse(base).ok()?.join(link.trim()).ok()?;
    if url.as_str().len() > 8192 {
        return None;
    }
    allowed(url.as_str()).ok().map(Into::into)
}

/// Resolve a passive document resource. Unlike a hyperlink, a resource on an
/// HTTPS page must not silently downgrade to HTTP. Cross-origin HTTPS assets
/// (CDN stylesheets and images) are otherwise valid browser resources.
pub fn resolve_resource(base: &str, link: &str) -> Option<String> {
    let base = allowed(base).ok()?;
    let resource = base.join(link.trim()).ok()?;
    if resource.as_str().len() > 8192
        || (base.scheme() == "https" && resource.scheme() != "https")
    {
        return None;
    }
    allowed(resource.as_str()).ok().map(Into::into)
}
/// Decode bounded inline raster images without exposing data URLs to navigation or JS fetch.
pub fn inline_image(url: &str) -> Option<Vec<u8>> {
    let (metadata, encoded)=url.strip_prefix("data:")?.split_once(',')?;
    if encoded.len()>256*1024{return None}
    let metadata=metadata.to_ascii_lowercase();
    let mut parts=metadata.split(';');let mime=parts.next()?;
    if !matches!(mime,"image/png"|"image/jpeg"|"image/jpg"|"image/gif"|"image/webp"|"image/svg+xml"){return None}
    if !parts.any(|part|part=="base64"){
        if mime!="image/svg+xml"{return None}
        let mut output=Vec::with_capacity(encoded.len());let mut bytes=encoded.bytes();
        while let Some(byte)=bytes.next(){
            if byte==b'%'{
                let high=(bytes.next()? as char).to_digit(16)?;
                let low=(bytes.next()? as char).to_digit(16)?;
                output.push((high*16+low) as u8);
            }else{output.push(byte);}
        }
        return Some(output)
    }
    let mut output=Vec::with_capacity(encoded.len()*3/4);
    let mut bits=0u32;let mut count=0u8;let mut padding=false;
    for byte in encoded.bytes(){
        if byte.is_ascii_whitespace(){continue}
        if byte==b'=' {padding=true;continue}
        if padding{return None}
        let value=match byte {
            b'A'..=b'Z'=>byte-b'A',b'a'..=b'z'=>byte-b'a'+26,b'0'..=b'9'=>byte-b'0'+52,
            b'+'=>62,b'/'=>63,_=>return None,
        };
        bits=(bits<<6)|u32::from(value);count+=6;
        if count>=8 {count-=8;output.push((bits>>count) as u8);}
    }
    (count!=6&&!output.is_empty()).then_some(output)
}
pub fn resolve_image(base:&str,raw:&str)->Option<String>{
    let raw=raw.trim();
    if raw.starts_with("data:") {return inline_image(raw).map(|_|raw.to_owned())}
    resolve_resource(base,raw)
}
fn pool(local: bool) -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    static LOCAL: OnceLock<ureq::Agent> = OnceLock::new();
    (if local { &LOCAL } else { &AGENT }).get_or_init(|| {
        #[allow(deprecated)] // Explicit ring backend for portable Windows GNU builds.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let config = ureq::Agent::config_builder();
        let config = if local { config.proxy(None) } else { config };
        #[cfg(test)]
        let config = if let Some(path) = std::env::var_os("MEOW_TEST_CA_PEM") {
            use ureq::tls::{PemItem, RootCerts, TlsConfig, parse_pem};
            let bytes = std::fs::read(path).expect("test CA file");
            let roots: Vec<_> = parse_pem(&bytes)
                .filter_map(|item| match item.unwrap() {
                    PemItem::Certificate(c) => Some(c),
                    _ => None,
                })
                .collect();
            assert!(!roots.is_empty());
            config.tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::Specific(roots.into()))
                    .build(),
            )
        } else {
            config
        };
        config
            // Browser fetch/XHR must receive HTTP error responses as responses,
            // not confuse a 404/500 with a network-level failure.
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(14)))
            .user_agent(concat!("MeowBrowser/", env!("CARGO_PKG_VERSION")))
            // Параллельная подгрузка ресурсов одного CDN не должна каждый раз заново открывать TLS-соединения.
            .max_idle_connections(32)
            .max_idle_connections_per_host(8)
            .build()
            .into()
    })
}
#[cfg(test)]
pub fn get(s: &str, origin: Option<&str>, limit: u64) -> Result<Response, String> {
    fetch(s, origin, limit, false)
}
pub fn fetch(s: &str, origin: Option<&str>, limit: u64, refresh: bool) -> Result<Response, String> {
    fetch_inner(s, origin, None, limit, refresh)
}

/// Fetch a passive page resource, allowing a different origin while keeping
/// normal URL, redirect, size, mixed-content and ad-block checks in place.
pub fn fetch_resource(
    s: &str,
    document: &str,
    limit: u64,
    refresh: bool,
) -> Result<Response, String> {
    let document = allowed(document)?;
    let resource = allowed(s)?;
    if document.scheme() == "https" && resource.scheme() != "https" {
        return Err("Небезопасный HTTP-ресурс на HTTPS-странице".into());
    }
    fetch_inner(s, None, Some(document.as_str()), limit, refresh)
}

fn fetch_inner(
    s: &str,
    origin: Option<&str>,
    referrer: Option<&str>,
    limit: u64,
    refresh: bool,
) -> Result<Response, String> {
    let mut url = allowed(s)?;
    let site = origin.map(allowed).transpose()?;
    let mut referer = referrer.map(allowed).transpose()?;
    if let Some(value) = &mut referer {
        value.set_fragment(None);
    }
    let navigation = site.is_none() && referer.is_none();
    for _ in 0..=6 {
        if site.as_ref().is_some_and(|o| o.origin() != url.origin()) {
            return Err("Внешний источник ресурса".into());
        }
        let mut request = url.clone();
        request.set_fragment(None);
        let document = site.as_ref().or(referer.as_ref());
        let same_origin = document.is_none_or(|doc| doc.origin() == request.origin());
        let cookie = if navigation {
            cookies::header_for_url(&request)
        } else {
            document.and_then(|doc| cookies::header_for_subresource(&request, doc))
        };
        let store_cookies = navigation || same_origin;
        if cookie.is_none()
            && let Some((bytes, mime)) = cache::lookup(request.as_str(), refresh)
        {
            if bytes.len() as u64 > limit {
                return Err("Ресурс превышает лимит".into());
            }
            return Ok(Response {
                url: url.into(),
                bytes,
                mime,
                cached: true,
                csp: Vec::new(),
                status: 200,
            });
        }
        let start = std::time::Instant::now();
        let local = matches!(request.host(), Some(url::Host::Domain("localhost")))
            | matches!(request.host(), Some(url::Host::Ipv4(a)) if a.is_loopback())
            | matches!(request.host(), Some(url::Host::Ipv6(a)) if a.is_loopback());
        let mut req = pool(local)
            .get(request.as_str())
            .header(
                "Accept",
                if navigation {
                    "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"
                } else {
                    "*/*"
                },
            )
            .header("Accept-Language", "en-US,en;q=0.9,uk;q=0.8,ru;q=0.7");
        if let Some(value) = &referer {
            req = req.header("Referer", value.as_str());
        }
        if let Some(value) = &cookie {
            req = req.header("Cookie", value.as_str());
        }
        let req = if refresh {
            req.header("Cache-Control", "no-cache")
        } else {
            req
        };
        let mut r = req.call().map_err(|e| format!("Сеть: {e}"))?;
        if r.status().is_redirection() {
            if store_cookies {
                cookies::store_from_headers(&url, r.headers());
            }
            let location = r
                .headers()
                .get("location")
                .and_then(|s| s.to_str().ok())
                .ok_or("Нет Location")?;
            let mut next = allowed(url.join(location).map_err(|e| e.to_string())?.as_str())?;
            if next.fragment().is_none() {
                next.set_fragment(url.fragment())
            }
            if url.scheme() == "https" && next.scheme() != "https" {
                return Err("Переход с HTTPS на HTTP отклонён".into());
            }
            url = next;
            continue;
        }
        let status = r.status().as_u16();
        let mime = r
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        let csp = r
            .headers()
            .get_all("content-security-policy")
            .iter()
            .map(|value| {
                value
                    .to_str()
                    .map(str::to_owned)
                    .map_err(|error| format!("Invalid Content-Security-Policy header: {error}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let has_set_cookie = r.headers().contains_key("set-cookie");
        if store_cookies {
            cookies::store_from_headers(&url, r.headers());
        }
        let bytes = r
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|e| format!("Ответ: {e}"))?;
        let bytes: Arc<[u8]> = bytes.into();
        if r.status() == 200 && cookie.is_none() && !has_set_cookie {
            cache::store(request.as_str(), &bytes, &mime, r.headers(), start)
        }
        return Ok(Response {
            cached: false,
            csp,
            url: url.into(),
            bytes,
            mime,
            status,
        });
    }
    Err("Слишком много перенаправлений".into())
}
fn charset(text: &str) -> Option<&'static Encoding> {
    let lower = text.to_ascii_lowercase();
    let tail = lower
        .split_once("charset")?
        .1
        .trim_start()
        .strip_prefix('=')?
        .trim_start()
        .trim_start_matches(['"', '\'']);
    Encoding::for_label(
        tail.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
            .next()?
            .as_bytes(),
    )
}
impl Response {
    pub fn text(&self) -> String {
        let head =
            String::from_utf8_lossy(&self.bytes[..self.bytes.len().min(4096)]).to_ascii_lowercase();
        let encoding = Encoding::for_bom(&self.bytes)
            .map(|p| p.0)
            .or_else(|| charset(&self.mime))
            .or_else(|| {
                head.split("<meta")
                    .skip(1)
                    .find_map(|s| charset(s.split('>').next()?))
            })
            .unwrap_or(UTF_8);
        encoding.decode(&self.bytes).0.into_owned()
    }
}
/// Rasterize passive SVG only; no external file or network resources are resolved.
pub fn svg_picture(bytes:&[u8],max_dimension:u32)->Result<egui::ColorImage,String>{
    use resvg::{usvg,tiny_skia};
    if bytes.len()>512*1024 || bytes.windows(9).any(|v|v.eq_ignore_ascii_case(b"<!DOCTYPE")){
        return Err("SVG resource limit".into())
    }
    let options=usvg::Options{max_depth:48,..Default::default()};
    let resolvers=usvg::Resolvers{image_href:usvg::ImageHrefResolver{
        resolve_data:Box::new(|_,_,_,_|None),resolve_string:Box::new(|_,_,_|None)
    },..Default::default()};
    let tree=usvg::Tree::from_data(bytes,&options,&resolvers).map_err(|e|e.to_string())?;
    let size=tree.size();
    let scale=(max_dimension as f32/size.width().max(size.height())).min(1.);
    let width=(size.width()*scale).ceil().max(1.) as u32;
    let height=(size.height()*scale).ceil().max(1.) as u32;
    let mut pixmap=tiny_skia::Pixmap::new(width,height).ok_or("SVG pixel allocation failed")?;
    resvg::render(&tree,tiny_skia::Transform::from_scale(scale,scale),&mut pixmap.as_mut());
    Ok(egui::ColorImage::from_rgba_premultiplied([width as usize,height as usize],pixmap.data()))
}
pub fn picture_resource(bytes:&[u8],mime:&str)->Result<egui::ColorImage,String>{
    if mime.split(';').next().is_some_and(|v|v.trim().eq_ignore_ascii_case("image/svg+xml")){
        return svg_picture(bytes,1024);
    }
    if let Ok(text)=std::str::from_utf8(bytes){
        let text=text.trim_start_matches('\u{feff}').trim_start();
        if text.starts_with("<svg")||text.starts_with("<?xml")&&text.contains("<svg"){
            return svg_picture(bytes,1024);
        }
    }
    picture(bytes)
}
pub fn picture(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(48 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().map_err(|e| e.to_string())?;
    let bmp = if decoded.width() > 1280 || decoded.height() > 1280 {
        decoded.thumbnail(1280, 1280)
    } else {
        decoded
    }
    .into_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [bmp.width() as usize, bmp.height() as usize],
        bmp.as_raw(),
    ))
}
#[cfg(test)]
pub(crate) fn cookies_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|error| error.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{BufRead, BufReader, Write}, net::TcpListener};
    #[test]
    fn blocked_host_rejected() {
        assert!(allowed("https://doubleclick.net./").is_err())
    }
    #[test]
    fn encodings() {
        let (v, _, _) = encoding_rs::WINDOWS_1251.encode("Привіт");
        let r = Response {
            bytes: v.into_owned().into(),
            cached: false,
            csp: Vec::new(),
            mime: "text/html; charset=windows-1251".into(),
            url: String::new(),
            status: 200,
        };
        assert_eq!(r.text(), "Привіт")
    }
    #[test]
    fn fetch_preserves_http_error_status_and_body() {
        let srv = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = format!("http://{}/missing", srv.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let (mut conn, _) = srv.accept().unwrap();
            let _ = BufReader::new(&conn)
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .count();
            write!(conn, "HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Type: text/plain\r\nContent-Length: 9\r\n\r\nnot found").unwrap();
        });
        let response = get(&url, None, 64).unwrap();
        assert_eq!(response.status, 404);
        assert_eq!(response.text(), "not found");
        worker.join().unwrap();
    }

    #[test]
    fn passive_resources_allow_cdn_but_reject_mixed_content() {
        assert_eq!(
            resolve_resource("https://example.org/page", "https://cdn.example.net/site.css"),
            Some("https://cdn.example.net/site.css".into())
        );
        assert_eq!(
            resolve_resource("https://example.org/page", "/assets/site.css"),
            Some("https://example.org/assets/site.css".into())
        );
        assert_eq!(resolve_resource("https://example.org/", "http://cdn.example.net/a.png"), None);
        assert_eq!(resolve_resource("https://example.org/", "data:image/png;base64,AA=="), None);
    }
    #[test]
    fn schemes() {
        for s in [
            "javascript:alert()",
            "data:,text",
            "file:///etc/hosts",
            "https://a:b@host/",
        ] {
            assert_eq!(resolve("https://example.org/", s), None)
        }
    }
    #[test]
    #[ignore]
    fn fetches_page_and_renders() {
        let r = get("https://example.org/", None, 5000000).unwrap();
        assert!(
            !crate::render::layout::build_page(&r.url, &r.text())
                .blocks
                .is_empty()
        )
    }
}
#[cfg(test)]
mod cache_integration {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    #[test]
    fn fresh_hit_bypasses_network_and_reload_replaces_entry() {
        let srv = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = format!("http://{}/doc", srv.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            for body in ["first", "newer"] {
                let (mut conn, _) = srv.accept().unwrap();
                let headers = BufReader::new(&conn)
                    .lines()
                    .map(Result::unwrap)
                    .take_while(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_lowercase();
                assert_eq!(headers.contains("cache-control: no-cache"), body == "newer");
                write!(conn,"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 5\r\nCache-Control: public,max-age=90\r\n\r\n{body}").unwrap();
            }
        });
        assert_eq!(get(&url, None, 16).unwrap().text(), "first");
        assert!(get(&url, None, 3).is_err());
        assert!(get(&url, Some("https://example.org"), 16).is_err());
        let hit = get(&format!("{url}#here"), None, 16).unwrap();
        assert!(hit.cached);
        assert!(hit.url.ends_with("#here"));
        assert_eq!(fetch(&url, None, 16, true).unwrap().text(), "newer");
        worker.join().unwrap();
        assert_eq!(get(&url, None, 16).unwrap().text(), "newer");
    }
}
