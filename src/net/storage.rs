//! Origin-scoped persistent storage for CatEngine.
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, sync::{Mutex, OnceLock}};
use url::Url;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Store {
    origins: HashMap<String, HashMap<String, String>>,
}

static STORE: OnceLock<Mutex<Store>> = OnceLock::new();

fn origin(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.origin().ascii_serialization())
}

fn file() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("MeowBrowser").join("profile").join("site-storage.json")
}

fn store() -> &'static Mutex<Store> {
    STORE.get_or_init(|| {
        let mut value = Store::default();
        if !cfg!(test)
            && let Ok(text) = fs::read_to_string(file())
            && let Ok(restored) = serde_json::from_str::<Store>(&text)
        { value = restored; }
        Mutex::new(value)
    })
}

fn persist(store: &Store) {
    if cfg!(test) {
        return;
    }
    if let Ok(text) = serde_json::to_string(store) {
        let path = file();
        if let Some(parent) = path.parent() { let _ = fs::create_dir_all(parent); }
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, text).is_ok() { let _ = fs::remove_file(&path); let _ = fs::rename(&tmp, &path); }
    }
}

pub fn read(url: &str) -> String {
    let Some(origin) = origin(url) else { return "{}".into() };
    let store = store().lock().unwrap();
    serde_json::to_string(store.origins.get(&origin).unwrap_or(&HashMap::new()))
        .unwrap_or_else(|_| "{}".into())
}

pub fn set(url: &str, key: &str, value: &str) {
    let Some(origin) = origin(url) else { return };
    let mut store = store().lock().unwrap();
    let values = store.origins.entry(origin).or_default();
    if values.len() >= 512 && !values.contains_key(key) { return; }
    values.insert(key.chars().take(256).collect(), value.chars().take(16384).collect());
    persist(&store);
}

pub fn remove(url: &str, key: &str) {
    let Some(origin) = origin(url) else { return };
    let mut store = store().lock().unwrap();
    if let Some(values) = store.origins.get_mut(&origin) { values.remove(key); }
    persist(&store);
}

pub fn clear(url: &str) {
    let Some(origin) = origin(url) else { return };
    let mut store = store().lock().unwrap();
    store.origins.remove(&origin);
    persist(&store);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_is_origin_scoped_and_round_trips() {
        clear("https://one.example/");
        clear("https://two.example/");
        set("https://one.example/page", "theme", "dark");
        set("https://two.example/page", "theme", "light");
        assert_eq!(read("https://one.example/other"), r#"{"theme":"dark"}"#);
        assert_eq!(read("https://two.example/other"), r#"{"theme":"light"}"#);
        remove("https://one.example/", "theme");
        assert_eq!(read("https://one.example/"), "{}");
        clear("https://one.example/");
        clear("https://two.example/");
    }
}
