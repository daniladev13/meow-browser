//! Shared private GET cache. Hold the lock only for bookkeeping.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};
use ureq::http::HeaderMap;
// Скрипты и стили крупных сайтов (например, YouTube) занимают десятки мегабайт, а живут неделями:
// большой кэш и час жизни ускоряют повторные открытия и переходы внутри сайта.
const MAX_BYTES: usize = 40 * 1024 * 1024;
const MAX_ITEMS: usize = 256;
struct Entry {
    key: String,
    bytes: Arc<[u8]>,
    mime: String,
    expires: Instant,
}
#[derive(Default)]
struct Cache {
    entries: VecDeque<Entry>,
    used: usize,
    invalidated: Option<Instant>,
}
static CACHE: Mutex<Cache> = Mutex::new(Cache {
    entries: VecDeque::new(),
    used: 0,
    invalidated: None,
});
impl Cache {
    fn remove(&mut self, key: &str) -> Option<Entry> {
        let i = self.entries.iter().position(|item| item.key == key)?;
        let item = self.entries.remove(i)?;
        self.used -= item.bytes.len();
        Some(item)
    }
    fn take_fresh(&mut self, key: &str, now: Instant) -> Option<(Arc<[u8]>, String)> {
        let item = self.remove(key)?;
        if now >= item.expires {
            return None;
        }
        let body = (item.bytes.clone(), item.mime.clone());
        self.used += item.bytes.len();
        self.entries.push_back(item);
        Some(body)
    }
    fn insert(&mut self, item: Entry) {
        self.remove(&item.key);
        if item.bytes.len() > MAX_BYTES || item.key.len() > 8192 || item.mime.len() > 512 {
            return;
        }
        self.used += item.bytes.len();
        self.entries.push_back(item);
        while self.used > MAX_BYTES || self.entries.len() > MAX_ITEMS {
            self.used -= self.entries.pop_front().unwrap().bytes.len();
        }
    }
}
pub fn clear() {
    let mut cache = CACHE.lock().unwrap();
    *cache = Cache {
        invalidated: Some(Instant::now()),
        ..Default::default()
    }
}
pub fn lookup(key: &str, refresh: bool) -> Option<(Arc<[u8]>, String)> {
    let mut c = CACHE.lock().unwrap();
    if refresh {
        c.remove(key);
        c.invalidated = Some(Instant::now());
        return None;
    }
    c.take_fresh(key, Instant::now())
}
fn lifetime(h: &HeaderMap) -> Option<Duration> {
    if [
        "vary",
        "set-cookie",
        "content-range",
        "content-security-policy",
    ]
    .iter()
    .any(|k| h.contains_key(*k))
    {
        return None;
    }
    let mut ttl = None;
    for raw in h.get_all("cache-control").iter() {
        for part in raw.to_str().ok()?.split(',') {
            let mut pair = part.splitn(2, '=');
            match pair.next()?.trim().to_ascii_lowercase().as_str() {
                "no-cache" | "no-store" | "private" => return None,
                "max-age" if ttl.is_none() => {
                    ttl = Some(pair.next()?.trim().trim_matches('"').parse::<u64>().ok()?)
                }
                "max-age" => return None,
                _ => {}
            }
        }
    }
    let age = if let Some(raw) = h.get("age") {
        raw.to_str().ok()?.parse::<u64>().ok()?
    } else {
        0
    };
    let elapsed = if let Some(raw) = h.get("date") {
        let date = httpdate::parse_http_date(raw.to_str().ok()?).ok()?;
        SystemTime::now()
            .duration_since(date)
            .unwrap_or_default()
            .as_secs()
    } else {
        0
    };
    let secs = ttl?.saturating_sub(age.max(elapsed)).min(3600);
    (secs > 0).then(|| Duration::from_secs(secs))
}
pub fn store(key: &str, bytes: &Arc<[u8]>, mime: &str, h: &HeaderMap, start: Instant) {
    if let Some(ttl) = lifetime(h) {
        let mut cache = CACHE.lock().unwrap();
        // A late response must not repopulate cleared or refreshed content.
        if cache.invalidated.is_some_and(|t| start < t) {
            return;
        }
        cache.insert(Entry {
            key: key.into(),
            bytes: bytes.clone(),
            mime: mime.into(),
            expires: start + ttl,
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_directives() {
        let mut h = HeaderMap::new();
        assert!(lifetime(&h).is_none());
        for v in [
            "no-cache, max-age=9",
            "max-age=10, private",
            "max-age=50,no-store",
            "max-age=0",
            "max-age=3,max-age=5",
        ] {
            h.insert("cache-control", v.parse().unwrap());
            assert!(lifetime(&h).is_none())
        }
        h.insert("cache-control", "public, max-age=120".parse().unwrap());
        h.insert("age", "20".parse().unwrap());
        assert_eq!(lifetime(&h), Some(Duration::from_secs(100)));
        h.insert("vary", "Accept".parse().unwrap());
        assert!(lifetime(&h).is_none())
    }
    #[test]
    fn eviction_and_expiry() {
        let now = Instant::now();
        let mut c = Cache::default();
        for n in 0..=MAX_ITEMS {
            c.insert(Entry {
                key: n.to_string(),
                bytes: Arc::from([1u8]),
                mime: String::new(),
                expires: now + Duration::from_secs(1),
            })
        }
        assert_eq!(c.used, MAX_ITEMS);
        assert!(c.take_fresh("0", now).is_none());
        assert!(c.take_fresh("1", now).is_some());
        assert!(c.take_fresh("1", now + Duration::from_secs(1)).is_none());
        assert_eq!(c.used, MAX_ITEMS - 1)
    }
}
