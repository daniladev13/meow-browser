use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use sha2::{Digest, Sha256};
use url::Url;

const RELEASE_API: &str = "https://api.github.com/repos/daniladev13/meow-browser/releases/latest";
const DOWNLOAD_LIMIT: u64 = 128 * 1024 * 1024;
const RELEASE_BODY_LIMIT: u64 = 256 * 1024;
const NEWS_LIMIT: u64 = 128 * 1024;

#[derive(serde::Serialize)]
pub struct ReleaseNews {
    pub html: String,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub download_url: String,
    pub digest: String,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub enum Check {
    Available(Release),
    UpToDate,
}

#[derive(serde::Deserialize)]
struct ApiRelease {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<ApiAsset>,
}

#[derive(serde::Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
    size: u64,
}

fn agent(timeout: u64) -> ureq::Agent {
    #[allow(deprecated)] // Configure rustls explicitly for portable Windows builds.
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout)))
        .timeout_per_read(Some(Duration::from_secs(20)))
        .max_redirects(5)
        .build()
        .into()
}

fn version(value: &str) -> Option<(u64, u64, u64)> {
    let value = value.strip_prefix('v').unwrap_or(value);
    if value.contains('-') || value.contains('+') {
        return None;
    }
    let mut parts = value.split('.');
    let major = version_part(parts.next()?)?;
    let minor = version_part(parts.next()?)?;
    let patch = version_part(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn version_part(value: &str) -> Option<u64> {
    if value.is_empty() || (value.len() > 1 && value.starts_with('0')) {
        return None;
    }
    value.parse().ok()
}

fn digest_hex(digest: &[u8]) -> String {
    digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
}

fn digest_matches(digest: &[u8], expected: &str) -> bool {
    expected
        .strip_prefix("sha256:")
        .is_some_and(|expected| digest_hex(digest).eq_ignore_ascii_case(expected))
}

fn parse_release(body: &[u8], current: &str) -> Result<Check, String> {
    let release: ApiRelease = serde_json::from_slice(body)
        .map_err(|error| format!("GitHub returned invalid release data: {error}"))?;
    if release.draft || release.prerelease {
        return Err("GitHub's latest release is not a stable release".into());
    }
    let current_version = version(current)
        .ok_or_else(|| format!("Installed version is not a stable MAJOR.MINOR.PATCH: {current}"))?;
    let release_version = version(&release.tag_name).ok_or_else(|| {
        format!(
            "Release tag is not a stable MAJOR.MINOR.PATCH: {}",
            release.tag_name
        )
    })?;
    if release_version <= current_version {
        return Ok(Check::UpToDate);
    }

    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == "setup.exe")
        .ok_or_else(|| "The new release does not include setup.exe".to_string())?;
    if asset.size == 0 || asset.size > DOWNLOAD_LIMIT {
        return Err(format!(
            "The setup.exe size is outside the allowed limit: {} bytes",
            asset.size
        ));
    }
    let digest = asset
        .digest
        .filter(|value| {
            value.strip_prefix("sha256:").is_some_and(|hex| {
                hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
        })
        .ok_or_else(|| "GitHub did not provide a valid SHA-256 digest for setup.exe".to_string())?;
    let download_url = Url::parse(&asset.browser_download_url)
        .map_err(|error| format!("Invalid setup download URL: {error}"))?;
    let asset_prefix = format!(
        "/daniladev13/meow-browser/releases/download/{}/",
        release.tag_name
    );
    if download_url.scheme() != "https"
        || download_url.host_str() != Some("github.com")
        || !download_url.path().starts_with(&asset_prefix)
        || !download_url.path().ends_with("/setup.exe")
    {
        return Err("The setup download URL is not an official Meow Browser release asset".into());
    }

    let notes = release.body.unwrap_or_default();
    Ok(Check::Available(Release {
        version: release.tag_name.trim_start_matches('v').to_owned(),
        notes: notes.chars().take(12_000).collect(),
        download_url: download_url.to_string(),
        digest,
        size: asset.size,
    }))
}

pub fn check_latest() -> Result<Check, String> {
    let response = agent(20)
        .get(RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header(
            "User-Agent",
            concat!("MeowBrowser/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|error| format!("Could not check GitHub Releases: {error}"))?;
    let body = response
        .into_body()
        .with_config()
        .limit(RELEASE_BODY_LIMIT)
        .read_to_vec()
        .map_err(|error| format!("Could not read the GitHub release response: {error}"))?;
    parse_release(&body, env!("CARGO_PKG_VERSION"))
}

/// Fetch only the installed version's localized, verified release asset.
pub fn release_news(lang: &str) -> Result<ReleaseNews, String> {
    match download_release_news(lang) {
        Ok(news) => Ok(news),
        Err(error) => {
            let html = match lang {
                "ru" => include_str!("../../release-notes/whats-new.ru.html"),
                "en" => include_str!("../../release-notes/whats-new.en.html"),
                _ => return Err(error),
            };
            let marker = format!("data-version=\"{}\"", env!("CARGO_PKG_VERSION"));
            if html.contains(&marker) { Ok(ReleaseNews { html: html.to_owned() }) } else { Err(error) }
        }
    }
}

fn download_release_news(lang: &str) -> Result<ReleaseNews, String> {
    let name = match lang {
        "ru" => "whats-new.ru.html",
        "en" => "whats-new.en.html",
        _ => return Err("Unsupported release notes language".into()),
    };
    let tag = concat!("v", env!("CARGO_PKG_VERSION"));
    let api = format!("https://api.github.com/repos/daniladev13/meow-browser/releases/tags/{tag}");
    let response = agent(20).get(&api)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", concat!("MeowBrowser/", env!("CARGO_PKG_VERSION")))
        .call().map_err(|e| format!("Could not read release: {e}"))?;
    let body = response.into_body().with_config().limit(RELEASE_BODY_LIMIT).read_to_vec()
        .map_err(|e| e.to_string())?;
    let release: ApiRelease = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    if release.draft || release.prerelease || release.tag_name != tag {
        return Err("Unexpected release".into());
    }
    let asset = release.assets.into_iter().find(|asset| asset.name == name)
        .ok_or_else(|| "Localized release highlights are unavailable".to_string())?;
    let expected = format!("https://github.com/daniladev13/meow-browser/releases/download/{tag}/{name}");
    if asset.browser_download_url != expected || asset.size == 0 || asset.size > NEWS_LIMIT {
        return Err("Invalid release highlights asset".into());
    }
    let digest = asset.digest.ok_or("Release highlights have no SHA-256 digest")?;
    let response = agent(30).get(&expected)
        .header("User-Agent", concat!("MeowBrowser/", env!("CARGO_PKG_VERSION")))
        .call().map_err(|e| e.to_string())?;
    let bytes = response.into_body().with_config().limit(NEWS_LIMIT).read_to_vec()
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 != asset.size || !digest_matches(&Sha256::digest(&bytes), &digest) {
        return Err("Release highlights failed integrity verification".into());
    }
    let html = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    Ok(ReleaseNews { html })
}

pub fn download(
    release: &Release,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    let mut response = agent(900)
        .get(&release.download_url)
        .header(
            "User-Agent",
            concat!("MeowBrowser/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|error| format!("Could not download setup.exe: {error}"))?;
    if let Some(length) = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        && length != release.size
    {
        return Err(format!(
            "The setup download size did not match GitHub's metadata ({length} vs {})",
            release.size
        ));
    }

    let temp_dir = std::env::temp_dir().join("MeowBrowserUpdates");
    fs::create_dir_all(&temp_dir)
        .map_err(|error| format!("Could not create update directory: {error}"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let stem = format!("meow-update-{}-{stamp}", std::process::id());
    let partial = temp_dir.join(format!("{stem}.part"));
    let complete = temp_dir.join(format!("{stem}.exe"));
    let result = download_to_file(&mut response, release, cancel, &partial, &mut progress);
    if let Err(error) = result {
        let _ = fs::remove_file(&partial);
        let _ = fs::remove_file(&complete);
        return Err(error);
    }
    if let Err(error) = fs::rename(&partial, &complete) {
        let _ = fs::remove_file(&partial);
        return Err(format!(
            "Could not finalize the verified setup download: {error}"
        ));
    }
    Ok(complete)
}

fn download_to_file(
    response: &mut ureq::http::Response<ureq::Body>,
    release: &Release,
    cancel: &AtomicBool,
    path: &Path,
    progress: &mut impl FnMut(u64, u64),
) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("Could not create temporary setup file: {error}"))?;
    let mut reader = response.body_mut().as_reader();
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_reported = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Update download canceled".into());
        }
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("Could not read setup download: {error}"))?;
        if read == 0 {
            break;
        }
        downloaded = downloaded.saturating_add(read as u64);
        if downloaded > release.size || downloaded > DOWNLOAD_LIMIT {
            return Err("The setup download exceeded its verified size limit".into());
        }
        let chunk = &buffer[..read];
        hasher.update(chunk);
        file.write_all(chunk)
            .map_err(|error| format!("Could not save setup download: {error}"))?;
        if downloaded.saturating_sub(last_reported) >= 256 * 1024 {
            progress(downloaded, release.size);
            last_reported = downloaded;
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Update download canceled".into());
    }
    if downloaded != release.size {
        return Err(format!(
            "The setup download was incomplete: received {downloaded} of {} bytes",
            release.size
        ));
    }
    let digest = hasher.finalize();
    if !digest_matches(&digest, &release.digest) {
        return Err("The setup SHA-256 digest did not match GitHub's release metadata".into());
    }
    file.flush()
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("Could not flush verified setup download: {error}"))?;
    progress(downloaded, release.size);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Check, digest_hex, digest_matches, parse_release, version};
    use sha2::{Digest, Sha256};

    fn response(tag: &str, digest: &str, url: &str, size: u64) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "tag_name": tag,
            "body": "Release notes",
            "draft": false,
            "prerelease": false,
            "assets": [{
                "name": "setup.exe",
                "browser_download_url": url,
                "digest": digest,
                "size": size
            }]
        }))
        .unwrap()
    }

    #[test]
    fn accepts_only_new_stable_versions() {
        assert_eq!(version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(version("1.2.3-rc.1"), None);
        assert_eq!(version("01.2.3"), None);
        assert!(matches!(
            parse_release(
                &response(
                    "v0.14.0",
                    &format!("sha256:{}", "a".repeat(64)),
                    "https://github.com/daniladev13/meow-browser/releases/download/v0.14.0/setup.exe",
                    1024
                ),
                "0.13.1"
            ),
            Ok(Check::Available(_))
        ));
        assert!(matches!(
            parse_release(
                &response("v0.12.0", "sha256:any", "https://github.com/nope", 1024),
                "0.12.0"
            ),
            Ok(Check::UpToDate)
        ));
    }

    #[test]
    fn refuses_unverifiable_or_untrusted_assets() {
        let no_digest = response(
            "v0.14.0",
            "",
            "https://github.com/daniladev13/meow-browser/releases/download/v0.14.0/setup.exe",
            1024,
        );
        assert!(parse_release(&no_digest, "0.13.1").is_err());
        let untrusted_url = response(
            "v0.14.0",
            &format!("sha256:{}", "a".repeat(64)),
            "https://example.com/setup.exe",
            1024,
        );
        assert!(parse_release(&untrusted_url, "0.13.1").is_err());
    }

    #[test]
    fn computes_the_expected_sha256_digest() {
        let digest = Sha256::digest(b"abc");
        assert_eq!(
            digest_hex(&digest),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(digest_matches(
            &digest,
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        ));
        assert!(!digest_matches(&digest, "sha256:deadbeef"));
    }
}
