//! Вспомогательные функции оболочки: адреса, пути, запуск файлов.
use std::path::{Path, PathBuf};
use url::Url;

use crate::state::Engine;

/// Адрес внутренней страницы Meow. На Windows WebView2 отдаёт свои схемы как http://<имя>.localhost.
pub fn internal(page: &str) -> String {
    if cfg!(windows) {
        format!("http://meow.localhost/{page}")
    } else {
        format!("meow://app/{page}")
    }
}

/// Имя внутренней страницы, если это она.
pub fn internal_page(url: &str) -> Option<&str> {
    url.strip_prefix("meow://app/")
        .or_else(|| url.strip_prefix("http://meow.localhost/"))
        .map(|p| {
            p.split(['?', '#'])
                .next()
                .unwrap_or("")
                .trim_end_matches('/')
        })
}

/// Что показывать в адресной строке.
pub fn display(url: &str) -> String {
    match internal_page(url) {
        Some("newtab") | Some("") => String::new(),
        Some(p) => format!("meow://{p}"),
        None if url == "about:blank" => String::new(),
        None => url.to_string(),
    }
}

fn looks_like_host(s: &str) -> bool {
    if s.is_empty() || s.contains(char::is_whitespace) {
        return false;
    }
    let authority = s.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = if host.starts_with('[') {
        return host.contains(']');
    } else {
        host.rsplit_once(':')
            .filter(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()))
            .map_or(host, |(h, _)| h)
    };
    host.eq_ignore_ascii_case("localhost")
        || (host.contains('.')
            && !host.starts_with('.')
            && !host.ends_with('.')
            && host.rsplit('.').next().is_some_and(|tld| {
                tld.len() >= 2 || host.split('.').all(|p| p.parse::<u8>().is_ok())
            }))
}

/// Превращает ввод в адресной строке в URL: адрес или поисковый запрос.
pub fn resolve(input: &str, engine: Engine) -> String {
    let s = input.trim();
    if s.is_empty() {
        return internal("newtab");
    }
    let lower = s.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("meow://") {
        let page = rest.split(['?', '#']).next().unwrap_or("").trim_matches('/');
        return internal(match page {
            "downloads" | "history" | "bookmarks" | "settings" | "engine" | "update" => page,
            _ => "newtab",
        });
    }
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower == "about:blank"
    {
        return s.to_string();
    }
    if looks_like_host(s) {
        let local = lower.starts_with("localhost")
            || lower.starts_with("127.")
            || lower.starts_with("192.168.")
            || lower.starts_with("10.");
        return format!("{}://{s}", if local { "http" } else { "https" });
    }
    let mut u = Url::parse(engine.endpoint()).expect("search url");
    u.query_pairs_mut().append_pair("q", s);
    u.into()
}

/// Можно ли перейти по адресу. Внешние схемы (mailto:, tel:) уходят в систему.
pub enum Nav {
    Allow,
    Deny,
    External,
}

pub fn navigation(url: &str) -> Nav {
    if internal_page(url).is_some() {
        return Nav::Allow;
    }
    let Ok(u) = Url::parse(url) else {
        return Nav::Deny;
    };
    match u.scheme() {
        "http" | "https" => {
            if u.host_str().is_some_and(crate::adblock::is_blocked_host) {
                Nav::Deny
            } else {
                Nav::Allow
            }
        }
        "about" | "blob" | "file" | "view-source" => Nav::Allow,
        "mailto" | "tel" => Nav::External,
        _ => Nav::Deny,
    }
}

pub fn data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("MeowBrowser")
        .join("profile")
}

/// Папка загрузок; создаётся при необходимости.
pub fn download_dir() -> PathBuf {
    let dir = dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| std::env::temp_dir().join("MeowDownloads"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Итоговый путь файла: всегда в папке загрузок, без перезаписи существующих файлов.
pub fn download_target(suggested: &Path) -> PathBuf {
    let raw = suggested
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.trim().is_empty() && n != "." && n != "..")
        .unwrap_or_else(|| "download".into());
    let dir = download_dir();
    let (stem, ext) = match raw.rfind('.') {
        Some(i) if i > 0 => (raw[..i].to_string(), raw[i..].to_string()),
        _ => (raw.clone(), String::new()),
    };
    let mut path = dir.join(&raw);
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    path
}

pub fn blocklist_json() -> String {
    let hosts: Vec<&str> = include_str!("../adblock/blocklist.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    serde_json::to_string(&hosts).unwrap_or_else(|_| "[]".into())
}

fn spawn(cmd: &str, args: &[&std::ffi::OsStr]) {
    let _ = std::process::Command::new(cmd)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Открыть файл или адрес программой по умолчанию.
pub fn open(target: &std::ffi::OsStr) {
    if cfg!(windows) {
        spawn("explorer", &[target]);
    } else if cfg!(target_os = "macos") {
        spawn("open", &[target]);
    } else {
        spawn("xdg-open", &[target]);
    }
}

/// Показать файл в папке.
pub fn reveal(path: &Path) {
    if cfg!(windows) {
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(path);
        spawn("explorer", &[&arg]);
    } else if cfg!(target_os = "macos") {
        spawn("open", &["-R".as_ref(), path.as_os_str()]);
    } else if let Some(dir) = path.parent() {
        spawn("xdg-open", &[dir.as_os_str()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_input() {
        assert_eq!(
            resolve("example.com", Engine::Google),
            "https://example.com"
        );
        assert_eq!(
            resolve("example.com/a?b=1", Engine::Google),
            "https://example.com/a?b=1"
        );
        assert_eq!(
            resolve("localhost:3000", Engine::Google),
            "http://localhost:3000"
        );
        assert_eq!(
            resolve("192.168.0.1:8080/x", Engine::Google),
            "http://192.168.0.1:8080/x"
        );
        assert_eq!(
            resolve("https://a.b/c d", Engine::Google),
            "https://a.b/c d"
        );
        assert!(
            resolve("привет мир", Engine::Google).starts_with("https://www.google.com/search?q=")
        );
        assert!(resolve("hello", Engine::Google).starts_with("https://www.google.com/search?q="));
        assert!(resolve("hello", Engine::DuckDuckGo).starts_with("https://duckduckgo.com/?q="));
        assert!(
            resolve("file.txt", Engine::Google).starts_with("https://www.google.com/search?q=")
                || resolve("file.txt", Engine::Google).starts_with("https://file.txt")
        );
        assert_eq!(
            resolve("meow://downloads", Engine::Google),
            internal("downloads")
        );
        assert_eq!(resolve("meow://bookmarks", Engine::Google), internal("bookmarks"));
        assert_eq!(resolve("meow://engine", Engine::Google), internal("engine"));
        assert_eq!(resolve("meow://unknown", Engine::Google), internal("newtab"));
        assert_eq!(display(&internal("downloads")), "meow://downloads");
        assert_eq!(display(&internal("newtab")), "");
    }
    #[test]
    fn navigation_policy() {
        assert!(matches!(navigation("https://example.com/"), Nav::Allow));
        assert!(matches!(
            navigation("https://stats.doubleclick.net/x"),
            Nav::Deny
        ));
        assert!(matches!(navigation("javascript:alert(1)"), Nav::Deny));
        assert!(matches!(navigation("data:text/html,hi"), Nav::Deny));
        assert!(matches!(navigation("mailto:a@b.c"), Nav::External));
        assert!(matches!(navigation(&internal("newtab")), Nav::Allow));
    }
}
