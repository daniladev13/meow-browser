//! Профиль браузера: настройки, история и закладки.
//! Хранится одним JSON-файлом рядом с профилем WebView.
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::util;

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
    Winter,
    Summer,
    Furry,
}

impl Theme {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "winter" => Some(Self::Winter),
            "summer" => Some(Self::Summer),
            "furry" => Some(Self::Furry),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Ru,
}

impl Lang {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "en" => Some(Self::En),
            "ru" => Some(Self::Ru),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    #[default]
    Google,
    DuckDuckGo,
}

impl Engine {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "google" => Some(Self::Google),
            "duckduckgo" => Some(Self::DuckDuckGo),
            _ => None,
        }
    }

    pub fn endpoint(self) -> &'static str {
        match self {
            Self::Google => "https://www.google.com/search?q=",
            Self::DuckDuckGo => "https://duckduckgo.com/?q=",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub lang: Lang,
    pub engine: Engine,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Light,
            lang: Lang::En,
            engine: Engine::Google,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: u32,
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: u32,
    pub name: String,
    pub url: String,
    pub path: PathBuf,
    pub state: u8,
    pub started_at: u64,
    pub size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub settings: Settings,
    pub history: Vec<HistoryEntry>,
    pub bookmarks: Vec<Bookmark>,
    pub next_bookmark: u32,
    pub downloads: Vec<DownloadRecord>,
    pub next_download: u32,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            history: Vec::new(),
            bookmarks: Vec::new(),
            next_bookmark: 1,
            downloads: Vec::new(),
            next_download: 1,
        }
    }
}

impl Profile {
    pub fn load() -> Self {
        let path = util::data_dir().join("profile.json");
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = util::data_dir().join("profile.json");
        let tmp = path.with_extension("json.tmp");
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        if fs::write(&tmp, text).is_err() {
            return;
        }
        let _ = fs::remove_file(&path);
        let _ = fs::rename(&tmp, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_appearance_themes_and_legacy_defaults() {
        assert_eq!(Theme::parse("light"), Some(Theme::Light));
        assert_eq!(Theme::parse("dark"), Some(Theme::Dark));
        assert_eq!(Theme::parse("winter"), Some(Theme::Winter));
        assert_eq!(Theme::parse("summer"), Some(Theme::Summer));
        assert_eq!(Theme::parse("furry"), Some(Theme::Furry));
        assert_eq!(Theme::parse("system"), None);
    }

    #[test]
    fn profile_round_trips_download_history() {
        let mut profile = Profile::default();
        profile.downloads.push(DownloadRecord {
            id: 7,
            name: "meow.zip".into(),
            url: "https://example.org/meow.zip".into(),
            path: std::path::PathBuf::from("C:\\Downloads\\meow.zip"),
            state: 1,
            started_at: 1234,
            size: 8192,
        });
        profile.next_download = 8;
        let encoded = serde_json::to_string(&profile).unwrap();
        let restored: Profile = serde_json::from_str(&encoded).unwrap();
        assert_eq!(restored.next_download, 8);
        assert_eq!(restored.downloads.len(), 1);
        assert_eq!(restored.downloads[0].name, "meow.zip");
        assert_eq!(restored.downloads[0].size, 8192);
    }
}
