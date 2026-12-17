use std::collections::HashSet;
use std::sync::OnceLock;

static LIST: OnceLock<HashSet<&'static str>> = OnceLock::new();

fn list() -> &'static HashSet<&'static str> {
    LIST.get_or_init(|| {
        include_str!("blocklist.txt")
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect()
    })
}

pub fn is_blocked_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let mut h = host.as_str();
    loop {
        if list().contains(h) {
            return true;
        }
        match h.split_once('.') {
            Some((_, rest)) if rest.contains('.') => h = rest,
            _ => return false,
        }
    }
}

pub fn is_ad_element(id: Option<&str>, class: Option<&str>) -> bool {
    const TOKENS: &[&str] = &[
        "ad",
        "ads",
        "advert",
        "advertisement",
        "adsbygoogle",
        "sponsored",
        "adslot",
        "banner-ad",
    ];
    let check = |s: &str| {
        s.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|t| TOKENS.contains(&t.to_ascii_lowercase().as_str()))
    };
    id.is_some_and(check) || class.is_some_and(check)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts() {
        assert!(is_blocked_host("doubleclick.net"));
        assert!(is_blocked_host("stats.g.doubleclick.net"));
        assert!(!is_blocked_host("example.com"));
    }

    #[test]
    fn elements() {
        assert!(is_ad_element(None, Some("top ad-banner")));
        assert!(!is_ad_element(Some("header"), Some("download loader")));
    }
}
