//! Импорт закладок из установленных браузеров. Парсим только их собственные
//! файлы (Chrome/Brave — Bookmarks JSON, Firefox — JSON-бэкап закладок),
//! без обращения к сети и без чтения паролей.
use std::{fs, path::PathBuf};

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Chrome,
    Brave,
    Firefox,
}

impl Source {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "chrome" => Some(Self::Chrome),
            "brave" => Some(Self::Brave),
            "firefox" => Some(Self::Firefox),
            _ => None,
        }
    }
}

/// Корневые каталоги, в которых ищем профили браузера.
fn roots(source: Source) -> Vec<PathBuf> {
    let local = dirs::data_local_dir();
    let config = dirs::config_dir();
    let home = dirs::home_dir();
    let mut out = Vec::new();
    match source {
        Source::Chrome => {
            if let Some(p) = local {
                out.push(p.join("Google/Chrome/User Data"));
            }
            if let Some(p) = config {
                out.push(p.join("google-chrome"));
            }
            if let Some(p) = home {
                out.push(p.join("Library/Application Support/Google/Chrome"));
            }
        }
        Source::Brave => {
            if let Some(p) = local {
                out.push(p.join("BraveSoftware/Brave-Browser/User Data"));
            }
            if let Some(p) = config {
                out.push(p.join("BraveSoftware/Brave-Browser"));
            }
            if let Some(p) = home {
                out.push(p.join("Library/Application Support/BraveSoftware/Brave-Browser"));
            }
        }
        Source::Firefox => {
            if let Some(p) = config {
                out.push(p.join("Mozilla/Firefox/Profiles"));
            }
            if let Some(p) = home {
                out.push(p.join(".mozilla/firefox"));
                out.push(p.join("Library/Application Support/Firefox/Profiles"));
            }
        }
    }
    out
}

fn clean_url(raw: &str) -> Option<String> {
    let u = url::Url::parse(raw).ok()?;
    matches!(u.scheme(), "http" | "https").then(|| u.into())
}

/// Рекурсивный обход дерева закладок. `key_url` — имя поля с адресом
/// (`url` у Chromium, `uri` у Firefox), `key_children` — имя поля с детьми.
fn walk(node: &Value, key_url: &str, depth: u8, out: &mut Vec<(String, String)>) {
    if depth > 32 || out.len() >= 20_000 {
        return;
    }
    if let Some(url) = node
        .get(key_url)
        .and_then(Value::as_str)
        .and_then(clean_url)
    {
        let title = node
            .get("name")
            .or_else(|| node.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        out.push((title, url));
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            walk(child, key_url, depth + 1, out);
        }
    }
}

fn parse_chromium(text: &str, out: &mut Vec<(String, String)>) {
    let Ok(root) = serde_json::from_str::<Value>(text) else {
        return;
    };
    let Some(roots) = root.get("roots") else {
        return;
    };
    for tree in roots.as_object().map(|o| o.values()).into_iter().flatten() {
        walk(tree, "url", 0, out);
    }
}

fn parse_firefox(text: &str, out: &mut Vec<(String, String)>) {
    let Ok(root) = serde_json::from_str::<Value>(text) else {
        return;
    };
    walk(&root, "uri", 0, out);
}

/// Импортировать закладки. Возвращает пары «заголовок, адрес» без ID.
pub fn import(source: Source) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut backup: Option<(std::time::SystemTime, PathBuf)> = None;
    for root in roots(source) {
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            match source {
                Source::Chrome | Source::Brave => {
                    let file = dir.join("Bookmarks");
                    if let Ok(text) = fs::read_to_string(&file) {
                        parse_chromium(&text, &mut found);
                    }
                }
                Source::Firefox => {
                    let back = dir.join("bookmarkbackups");
                    let Ok(files) = fs::read_dir(&back) else {
                        continue;
                    };
                    for f in files.flatten() {
                        let path = f.path();
                        if path.extension().and_then(|e| e.to_str()) != Some("json") {
                            continue;
                        }
                        let modified = f
                            .metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(std::time::UNIX_EPOCH);
                        if backup.as_ref().is_none_or(|(t, _)| modified > *t) {
                            backup = Some((modified, path));
                        }
                    }
                }
            }
        }
    }
    if let Some((_, path)) = backup
        && let Ok(text) = fs::read_to_string(path)
    {
        parse_firefox(&text, &mut found);
    }

    found.sort_by(|a, b| a.1.cmp(&b.1));
    found.dedup_by(|a, b| a.1 == b.1);
    found.truncate(5000);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chromium_tree() {
        let json = r#"{"roots":{"bookmark_bar":{"children":[
            {"type":"url","name":"Example","url":"https://example.com/"},
            {"type":"folder","name":"Folder","children":[
                {"type":"url","name":"Nested","url":"http://nested.test/x"}
            ]}
        ]},"other":{"children":[]},"synced":{"children":[]}}}"#;
        let mut out = Vec::new();
        parse_chromium(json, &mut out);
        assert_eq!(out.len(), 2);
        assert!(
            out.iter()
                .any(|(t, u)| t == "Example" && u == "https://example.com/")
        );
        assert!(out.iter().any(|(t, _)| t == "Nested"));
    }

    #[test]
    fn parses_firefox_backup() {
        let json = r#"{"guid":"root","title":"menu","children":[
            {"guid":"1","title":"Toolbar","children":[
                {"guid":"2","title":"Wiki","uri":"https://ru.wikipedia.org/","typeCode":1,"children":[]}
            ]}
        ]}"#;
        let mut out = Vec::new();
        parse_firefox(json, &mut out);
        assert_eq!(
            out,
            vec![("Wiki".into(), "https://ru.wikipedia.org/".into())]
        );
    }

    #[test]
    fn ignores_non_http_urls() {
        assert!(clean_url("javascript:alert(1)").is_none());
        assert!(clean_url("file:///C:/x").is_none());
        assert!(clean_url("https://a.b/").is_some());
    }
}
