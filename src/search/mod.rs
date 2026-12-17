//! Поисковики и разбор того, что пользователь ввёл в адресную строку.

use url::Url;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    DuckDuckGo,
    Google,
}

impl Engine {
    pub const ALL: [Engine; 2] = [Engine::DuckDuckGo, Engine::Google];

    pub fn name(self) -> &'static str {
        match self {
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Google => "Google",
        }
    }

    pub fn home(self) -> &'static str {
        match self {
            Engine::DuckDuckGo => "https://html.duckduckgo.com/html/",
            Engine::Google => "https://www.google.com/",
        }
    }

    /// URL поиска. DuckDuckGo отдаёт версию без JS — она отлично подходит для нашего движка.
    /// У Google `gbv=1` просит «базовую» HTML-версию (может быть недоступна — тогда Google
    /// покажет страницу с требованием JS).
    pub fn search_url(self, query: &str) -> String {
        let mut u = Url::parse(match self {
            Engine::DuckDuckGo => "https://html.duckduckgo.com/html/",
            Engine::Google => "https://www.google.com/search",
        })
        .unwrap();
        {
            let mut q = u.query_pairs_mut();
            q.append_pair("q", query);
            if self == Engine::Google {
                q.append_pair("gbv", "1");
            }
        }
        u.into()
    }
}

/// Превращает ввод пользователя в URL: адрес или поисковый запрос.
pub fn resolve_input(input: &str, engine: Engine) -> String {
    let s = input.trim();
    if s.is_empty() {
        return engine.home().to_string();
    }
    if s.contains("://") && !s.split_once("://").unwrap().0.contains(char::is_whitespace)
        || ["javascript:", "data:", "file:", "mailto:"]
            .iter()
            .any(|p| s.to_ascii_lowercase().starts_with(p))
    {
        return s.to_string();
    }
    let has_space = s.contains(char::is_whitespace);
    let host = s.split(['/', '?', '#']).next().unwrap_or("");
    let host_no_port = host.split(':').next().unwrap_or("");
    let local = host_no_port.eq_ignore_ascii_case("localhost")
        || host_no_port.parse::<std::net::Ipv4Addr>().is_ok()
        || host
            .strip_prefix('[')
            .and_then(|h| h.split_once(']'))
            .is_some_and(|(v, _)| v.parse::<std::net::Ipv6Addr>().is_ok());
    let looks_like_host = !has_space
        && (local
            || (host_no_port.contains('.')
                && !host_no_port.starts_with('.')
                && !host_no_port.ends_with('.')));
    if looks_like_host {
        // localhost и IP по умолчанию http, остальное https
        let scheme = if local { "http" } else { "https" };
        return format!("{scheme}://{s}");
    }
    engine.search_url(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_and_search() {
        for url in [
            "meow://engine",
            "meow://newtab",
            "file:///private",
            "javascript:alert(1)",
        ] {
            assert_eq!(resolve_input(url, Engine::Google), url)
        }
        for host in ["127.0.0.1:8000", "[::1]:8080/test", "localhost"] {
            assert_eq!(
                resolve_input(host, Engine::Google),
                format!("http://{host}")
            )
        }
        assert_eq!(
            resolve_input("rust-lang.org", Engine::Google),
            "https://rust-lang.org"
        );
        assert_eq!(
            resolve_input("https://a.b/c", Engine::Google),
            "https://a.b/c"
        );
        assert!(
            resolve_input("как дела", Engine::DuckDuckGo)
                .starts_with("https://html.duckduckgo.com/html/?q=")
        );
        assert!(resolve_input("cats", Engine::Google).contains("gbv=1"));
        assert!(resolve_input("hello world.", Engine::Google).contains("google.com/search"));
    }
}
