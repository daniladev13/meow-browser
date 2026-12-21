//! Bounded first-version session cookies owned by the trusted host.
//!
//! Cookies are keyed by exact document origin, never forwarded to third-party
//! resources, and only a bounded in-memory session store is kept. This is not
//! a complete public-suffix/SameSite cookie implementation.
use std::{
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use url::Url;

const MAX_COOKIES: usize = 128;
const MAX_PER_ORIGIN: usize = 32;
const MAX_NAME: usize = 128;
const MAX_VALUE: usize = 3072;
const MAX_PATH: usize = 256;
const MAX_AGE_CAP: u64 = 365 * 24 * 60 * 60;

#[derive(Clone, Debug)]
struct CookieEntry {
    origin: String,
    name: String,
    value: String,
    path: String,
    secure: bool,
    http_only: bool,
    expires: Option<SystemTime>,
}

impl CookieEntry {
    fn expired(&self, now: SystemTime) -> bool {
        self.expires.is_some_and(|at| at <= now)
    }
}

static JAR: Mutex<Vec<CookieEntry>> = Mutex::new(Vec::new());
static RESTORED: std::sync::OnceLock<()> = std::sync::OnceLock::new();

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredCookie {
    origin: String,
    name: String,
    value: String,
    path: String,
    secure: bool,
    http_only: bool,
    expires_unix: Option<i64>,
}

fn cookie_file() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("MeowBrowser")
        .join("profile")
        .join("cookies.json")
}

fn restore_once() {
    RESTORED.get_or_init(|| {
        // Тесты не должны читать и портить настоящий профиль.
        if cfg!(test) {
            return;
        }
        let Ok(text) = std::fs::read_to_string(cookie_file()) else { return };
        let Ok(stored) = serde_json::from_str::<Vec<StoredCookie>>(&text) else { return };
        let now = SystemTime::now();
        let mut jar = JAR.lock().unwrap();
        jar.clear();
        for item in stored.into_iter().take(MAX_COOKIES) {
            if item.origin.len() > 4096 || item.name.len() > MAX_NAME || item.value.len() > MAX_VALUE || item.path.len() > MAX_PATH {
                continue;
            }
            let expires = item.expires_unix.and_then(|seconds| {
                if seconds <= 0 { None } else { UNIX_EPOCH.checked_add(Duration::from_secs(seconds as u64)) }
            });
            jar.push(CookieEntry {
                origin: item.origin,
                name: item.name,
                value: item.value,
                path: item.path,
                secure: item.secure,
                http_only: item.http_only,
                expires,
            });
        }
        remove_expired(&mut jar, now);
    });
}

/// Записывает куки на диск. Запись сериализована: страницы загружают ресурсы параллельно.
fn persist() {
    if cfg!(test) {
        return;
    }
    static WRITING: Mutex<()> = Mutex::new(());
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let jar = JAR.lock().unwrap();
    let stored: Vec<_> = jar.iter().filter(|entry| !entry.expired(SystemTime::now())).map(|entry| StoredCookie {
        origin: entry.origin.clone(),
        name: entry.name.clone(),
        value: entry.value.clone(),
        path: entry.path.clone(),
        secure: entry.secure,
        http_only: entry.http_only,
        expires_unix: entry.expires.and_then(|time| match time.duration_since(UNIX_EPOCH) { Ok(duration) => Some(duration.as_secs().min(i64::MAX as u64) as i64), Err(_) => None }),
    }).collect();
    if let Ok(text) = serde_json::to_string(&stored) {
        let path = cookie_file();
        if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() { let _ = std::fs::remove_file(&path); let _ = std::fs::rename(&tmp, &path); }
    }
}

fn origin_of(url: &Url) -> String {
    url.origin().ascii_serialization()
}

fn default_path(url: &Url) -> String {
    let path = url.path();
    if !path.starts_with('/') || path == "/" {
        return "/".into();
    }
    match path.rfind('/') {
        Some(0) | None => "/".into(),
        Some(index) => path[..index].to_owned(),
    }
}

fn path_matches(cookie_path: &str, request_path: &str) -> bool {
    if request_path == cookie_path {
        return true;
    }
    if !request_path.starts_with(cookie_path) {
        return false;
    }
    cookie_path.ends_with('/') || request_path.as_bytes().get(cookie_path.len()) == Some(&b'/')
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.bytes().any(|b| {
            b <= 0x20 || b >= 0x7f || matches!(b, b';' | b',' | b'=' | b'\\' | b'"')
        })
}

fn valid_value(value: &str) -> bool {
    value.len() <= MAX_VALUE
        && !value
            .bytes()
            .any(|b| b < 0x20 && b != b'\t' || b == 0x7f || b == b';')
}

fn unix_seconds(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs().min(i64::MAX as u64) as i64,
        Err(error) => -(error.duration().as_secs().min(i64::MAX as u64) as i64),
    }
}

fn remove_expired(jar: &mut Vec<CookieEntry>, now: SystemTime) {
    jar.retain(|entry| !entry.expired(now));
}

fn insert_bounded(jar: &mut Vec<CookieEntry>, entry: CookieEntry) {
    if jar
        .iter()
        .any(|old| old.origin == entry.origin && old.name == entry.name && old.path == entry.path)
    {
        jar.retain(|old| {
            !(old.origin == entry.origin && old.name == entry.name && old.path == entry.path)
        });
    }
    let per_origin = jar.iter().filter(|old| old.origin == entry.origin).count();
    if per_origin >= MAX_PER_ORIGIN
        && let Some(index) = jar.iter().position(|old| old.origin == entry.origin)
    {
        jar.remove(index);
    }
    if jar.len() >= MAX_COOKIES {
        jar.remove(0);
    }
    jar.push(entry);
}

fn delete_cookie(jar: &mut Vec<CookieEntry>, origin: &str, name: &str, path: &str) {
    jar.retain(|entry| !(entry.origin == origin && entry.name == name && entry.path == path));
}

/// Parse and store all `Set-Cookie` headers from a trusted HTTP response.
/// Returns the number of accepted cookie writes (used by tests/diagnostics).
pub fn store_from_headers(url: &Url, headers: &ureq::http::HeaderMap) -> usize {
    restore_once();
    let origin_key = origin_of(url);
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    let now = SystemTime::now();
    let mut accepted = 0usize;
    let mut jar = JAR.lock().unwrap();
    remove_expired(&mut jar, now);
    for raw in headers.get_all("set-cookie").iter() {
        let Ok(text) = raw.to_str() else { continue };
        if text.is_empty() || text.len() > 8192 {
            continue;
        }
        let Ok(parsed) = cookie::Cookie::parse(text) else {
            continue;
        };
        let name = parsed.name();
        let value = parsed.value();
        if !valid_name(name) || !valid_value(value) {
            continue;
        }
        if let Some(domain) = parsed.domain() {
            let domain = domain.trim_start_matches('.').to_ascii_lowercase();
            // First cookie version is strictly host/origin scoped. Never widen
            // a cookie to a parent domain or a foreign domain.
            if domain != host {
                continue;
            }
        }
        let secure = parsed.secure() == Some(true);
        if secure && url.scheme() != "https" {
            continue;
        }
        let http_only = parsed.http_only() == Some(true);
        let path = parsed
            .path()
            .filter(|path| path.starts_with('/') && path.len() <= MAX_PATH)
            .map(str::to_owned)
            .unwrap_or_else(|| default_path(url));
        let mut expires = None;
        let mut remove = false;
        if let Some(max_age) = parsed.max_age() {
            let seconds = max_age.whole_seconds();
            if seconds <= 0 {
                remove = true;
            } else {
                expires = Some(now + Duration::from_secs((seconds as u64).min(MAX_AGE_CAP)));
            }
        } else if let Some(datetime) = parsed.expires_datetime() {
            let seconds = datetime.unix_timestamp();
            let now_seconds = unix_seconds(now);
            if seconds <= now_seconds {
                remove = true;
            } else {
                let delta = (seconds - now_seconds) as u64;
                expires = Some(now + Duration::from_secs(delta.min(MAX_AGE_CAP)));
            }
        }
        if remove {
            delete_cookie(&mut jar, &origin_key, name, &path);
            accepted += 1;
            continue;
        }
        insert_bounded(
            &mut jar,
            CookieEntry {
                origin: origin_key.clone(),
                name: name.to_owned(),
                value: value.to_owned(),
                path,
                secure,
                http_only,
                expires,
            },
        );
        accepted += 1;
    }
    drop(jar);
    if accepted > 0 {
        persist();
    }
    accepted
}

/// Apply a `document.cookie = value` write. JS may never create/overwrite or
/// delete an HttpOnly cookie; attributes in the JS string are not trusted.
pub fn set_js(document_url: &str, raw: &str) -> Result<(), String> {
    restore_once();
    if raw.len() > 4096 {
        return Err("Cookie value is too long".into());
    }
    let url = Url::parse(document_url).map_err(|_| "Invalid document URL")?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("Cookies are limited to HTTP(S) documents".into());
    }
    let pair = raw.split(';').next().unwrap_or("").trim();
    let (name, value) = pair.split_once('=').ok_or("Invalid cookie pair")?;
    let name = name.trim();
    let value = value.trim();
    if !valid_name(name) || !valid_value(value) {
        return Err("Invalid cookie name or value".into());
    }
    let origin = origin_of(&url);
    let path = default_path(&url);
    let mut jar = JAR.lock().unwrap();
    let now = SystemTime::now();
    remove_expired(&mut jar, now);
    if jar.iter().any(|entry| {
        entry.origin == origin && entry.name == name && entry.path == path && entry.http_only
    }) {
        return Err("HttpOnly cookies cannot be changed by JavaScript".into());
    }
    insert_bounded(
        &mut jar,
        CookieEntry {
            origin,
            name: name.to_owned(),
            value: value.to_owned(),
            path,
            secure: false,
            http_only: false,
            expires: None,
        },
    );
    drop(jar);
    persist();
    Ok(())
}

fn matching<'a>(
    jar: &'a [CookieEntry],
    url: &Url,
    now: SystemTime,
    include_http_only: bool,
) -> Vec<&'a CookieEntry> {
    let origin = origin_of(url);
    let path = if url.path().is_empty() { "/" } else { url.path() };
    let https = url.scheme() == "https";
    let mut found: Vec<_> = jar
        .iter()
        .filter(|entry| {
            entry.origin == origin
                && !entry.expired(now)
                && (include_http_only || !entry.http_only)
                && (!entry.secure || https)
                && path_matches(&entry.path, path)
        })
        .collect();
    found.sort_by(|a, b| b.path.len().cmp(&a.path.len()).then(a.name.cmp(&b.name)));
    found
}

/// Cookies visible through `document.cookie` for the document URL.
pub fn visible_for(document_url: &str) -> String {
    restore_once();
    let Ok(url) = Url::parse(document_url) else {
        return String::new();
    };
    let now = SystemTime::now();
    let mut jar = JAR.lock().unwrap();
    remove_expired(&mut jar, now);
    matching(&jar, &url, now, false)
        .into_iter()
        .take(MAX_PER_ORIGIN)
        .map(|entry| format!("{}={}", entry.name, entry.value))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Names of HttpOnly cookies matching this document, for suppressing
/// optimistic `document.cookie` writes without exposing their values.
pub fn http_only_names_for(document_url: &str) -> Vec<String> {
    restore_once();
    let Ok(url) = Url::parse(document_url) else {
        return Vec::new();
    };
    let now = SystemTime::now();
    let mut jar = JAR.lock().unwrap();
    remove_expired(&mut jar, now);
    matching(&jar, &url, now, true)
        .into_iter()
        .filter(|entry| entry.http_only)
        .take(MAX_PER_ORIGIN)
        .map(|entry| entry.name.clone())
        .collect()
}

/// Build a Cookie request header for a subresource or fetch request. Cookies
/// are attached only when the request origin equals the document origin.
pub fn header_for_subresource(url: &Url, document: &Url) -> Option<String> {
    restore_once();
    if origin_of(url) != origin_of(document) {
        return None;
    }
    header_for_url(url)
}

/// Build a Cookie request header for a top-level navigation hop.
pub fn header_for_url(url: &Url) -> Option<String> {
    restore_once();
    let now = SystemTime::now();
    let mut jar = JAR.lock().unwrap();
    remove_expired(&mut jar, now);
    let entries = matching(&jar, url, now, true);
    if entries.is_empty() {
        return None;
    }
    let mut header = String::new();
    for entry in entries {
        let part = format!("{}={}", entry.name, entry.value);
        if header.len() + part.len() + 2 > 8 * 1024 {
            break;
        }
        if !header.is_empty() {
            header.push_str("; ");
        }
        header.push_str(&part);
    }
    (!header.is_empty()).then_some(header)
}

pub fn clear() {
    let mut jar = JAR.lock().unwrap();
    jar.clear();
    drop(jar);
    persist();
}

/// Evict expired entries and return remaining count (also used for testing).
pub fn prune_and_count() -> usize {
    let mut jar = JAR.lock().unwrap();
    remove_expired(&mut jar, SystemTime::now());
    jar.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(values: &[&str]) -> ureq::http::HeaderMap {
        let mut headers = ureq::http::HeaderMap::new();
        for value in values {
            headers.append("set-cookie", value.parse().unwrap());
        }
        headers
    }

    fn url(value: &str) -> Url {
        Url::parse(value).unwrap()
    }

    #[test]
    fn set_cookie_parses_attributes_and_scopes_origin_and_path() {
        let _guard = crate::net::cookies_test_lock();
        clear();
        let origin = url("https://example.test/app/page");
        let count = store_from_headers(
            &origin,
            &headers(&[
                "session=abc; Path=/app; HttpOnly; Secure",
                "theme=dark; Path=/; Max-Age=3600",
                "foreign=no; Domain=other.test",
                "expired=gone; Max-Age=0",
            ]),
        );
        assert_eq!(count, 3);
        let visible = visible_for("https://example.test/app/page");
        assert_eq!(visible, "theme=dark");
        let header = header_for_url(&url("https://example.test/app/other")).unwrap();
        assert!(header.contains("session=abc"));
        assert!(header.contains("theme=dark"));
        assert!(header_for_url(&url("https://example.test/outside")).as_deref() == Some("theme=dark"));
        assert!(!header.contains("foreign"));
        // Secure cookies must not be sent over plain HTTP.
        assert_eq!(
            header_for_url(&url("http://example.test/app/page")).as_deref(),
            None
        );
        // Third-party subresources never receive document cookies.
        assert!(
            header_for_subresource(
                &url("https://cdn.other.test/session"),
                &url("https://example.test/app/page")
            )
            .is_none()
        );
        assert!(
            header_for_subresource(
                &url("https://example.test/app/style.css"),
                &url("https://example.test/app/page")
            )
            .is_some()
        );
        clear();
    }

    #[test]
    fn js_cookie_cannot_replace_http_only_and_is_bounded() {
        let _guard = crate::net::cookies_test_lock();
        clear();
        let doc = "https://example.test/app/page";
        store_from_headers(
            &url(doc),
            &headers(&["auth=secret; Path=/app; HttpOnly"]),
        );
        assert!(set_js(doc, "auth=attacker").is_err());
        assert!(set_js(doc, "auth=attacker; HttpOnly").is_err());
        assert_eq!(header_for_url(&url(doc)).unwrap(), "auth=secret");
        assert_eq!(visible_for(doc), "");
        set_js(doc, "prefs=1").unwrap();
        assert_eq!(visible_for(doc), "prefs=1");
        assert_eq!(visible_for("https://other.test/app/page"), "");
        for index in 0..(MAX_COOKIES * 2) {
            let value = format!("c{index}=v");
            let _ = set_js(doc, &value);
        }
        // Even after many writes the jar stays bounded and per-origin bounded.
        let mut jar = JAR.lock().unwrap();
        remove_expired(&mut jar, SystemTime::now());
        assert!(jar.len() <= MAX_COOKIES);
        assert!(jar.iter().filter(|entry| entry.origin == origin_of(&url(doc))).count() <= MAX_PER_ORIGIN);
        drop(jar);
        clear();
    }
}
