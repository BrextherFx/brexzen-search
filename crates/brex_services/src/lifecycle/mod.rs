use brex_core::models::{AppSettings, SleepPace, TabItem, TabLife};
use chrono::{DateTime, Duration, Utc};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use url::Url;
use uuid::Uuid;

pub struct TabLifecyclePolicy;

impl TabLifecyclePolicy {
    pub fn get_sleep_threshold(pace: SleepPace, is_on_battery: bool) -> Option<Duration> {
        match pace {
            SleepPace::Never => None,
            SleepPace::Later => Some(Duration::hours(2)),
            SleepPace::Normal => Some(if is_on_battery {
                Duration::minutes(15)
            } else {
                Duration::minutes(30)
            }),
            SleepPace::Sooner => Some(Duration::minutes(10)),
        }
    }

    pub fn get_archive_threshold(life: TabLife) -> Option<Duration> {
        match life {
            TabLife::Never => None,
            TabLife::HalfDay => Some(Duration::hours(12)),
            TabLife::Day => Some(Duration::hours(24)),
            TabLife::Week => Some(Duration::days(7)),
            TabLife::Month => Some(Duration::days(30)),
        }
    }

    pub fn can_sleep(tab: &TabItem, active_tab_id: Option<Uuid>, settings: &AppSettings) -> bool {
        if !settings.sleep_idle_tabs {
            return false;
        }
        if Some(tab.id) == active_tab_id
            || tab.is_sleeping
            || tab.is_pinned
            || tab.is_playing_audio
            || tab.keep_awake
            || tab.has_unsaved_draft
            || tab.is_agent_owned
        {
            return false;
        }
        if tab.url.to_ascii_lowercase().starts_with("search://") {
            return false;
        }
        if let Ok(u) = Url::parse(&tab.url) {
            if let Some(h) = u.host_str() {
                if settings
                    .keep_awake_sites
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case(h))
                {
                    return false;
                }
            }
        }
        true
    }

    pub fn can_auto_archive(
        tab: &TabItem,
        active_tab_id: Option<Uuid>,
        settings: &AppSettings,
    ) -> bool {
        if Some(tab.id) == active_tab_id
            || tab.is_pinned
            || tab.group_id.is_some()
            || tab
                .custom_name
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
            || tab.is_private
            || tab.is_playing_audio
            || tab.keep_awake
            || tab.has_unsaved_draft
            || tab.is_agent_owned
        {
            return false;
        }
        if tab.url.to_ascii_lowercase().starts_with("search://") {
            return false;
        }
        if let Ok(u) = Url::parse(&tab.url) {
            if let Some(h) = u.host_str() {
                if settings
                    .keep_awake_sites
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case(h))
                {
                    return false;
                }
            }
        }
        true
    }

    pub fn find_tabs_to_sleep(
        tabs: &[TabItem],
        active_tab_id: Option<Uuid>,
        settings: &AppSettings,
        is_on_battery: bool,
        now_utc: DateTime<Utc>,
    ) -> Vec<Uuid> {
        let Some(thresh) = Self::get_sleep_threshold(settings.sleep_pace, is_on_battery) else {
            return Vec::new();
        };
        tabs.iter()
            .filter(|t| Self::can_sleep(t, active_tab_id, settings) && (now_utc - t.last_active_utc) >= thresh)
            .map(|t| t.id)
            .collect()
    }

    pub fn find_tabs_to_archive(
        tabs: &[TabItem],
        active_tab_id: Option<Uuid>,
        settings: &AppSettings,
        now_utc: DateTime<Utc>,
    ) -> Vec<Uuid> {
        let Some(thresh) = Self::get_archive_threshold(settings.auto_close_tabs_after) else {
            return Vec::new();
        };
        tabs.iter()
            .filter(|t| {
                Self::can_auto_archive(t, active_tab_id, settings)
                    && (now_utc - t.last_active_utc) >= thresh
            })
            .map(|t| t.id)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppReleaseInfo {
    pub version: String,
    pub build: String,
    pub download_url: Option<String>,
    pub html_url: Option<String>,
    pub asset_name: Option<String>,
    pub sha256: Option<String>,
    pub checksums_url: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    UpToDate,
    Available(AppReleaseInfo),
    Error(String),
}

pub struct UpdateChecker {
    http: reqwest::Client,
    dl_http: reqwest::Client,
}

impl Default for UpdateChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateChecker {
    pub const DEFAULT_APPCAST_URL: &'static str =
        "https://api.github.com/repos/BrextherFx/brexzen-search/releases/latest";

    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent("BrexzenSearch-Updater/1.0")
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let dl_http = reqwest::Client::builder()
            .user_agent("BrexzenSearch-Updater/1.0")
            .timeout(std::time::Duration::from_secs(180))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http, dl_http }
    }

    pub fn is_trusted_release_url(raw_url: &str) -> bool {
        let Ok(parsed) = Url::parse(raw_url.trim()) else {
            return false;
        };
        if !parsed.scheme().eq_ignore_ascii_case("https") {
            return false;
        }
        let Some(host) = parsed.host_str().map(str::to_ascii_lowercase) else {
            return false;
        };
        host == "github.com"
            || host.ends_with(".github.com")
            || host == "githubusercontent.com"
            || host.ends_with(".githubusercontent.com")
    }

    pub fn sha256_hex(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    pub fn parse_checksums_txt(text: &str, asset_name: &str) -> Option<String> {
        let target = asset_name.trim().to_ascii_lowercase();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            let Some(hash) = parts.next() else {
                continue;
            };
            let Some(file) = parts.next() else {
                continue;
            };
            let clean_file = file
                .trim_start_matches('*')
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(file)
                .to_ascii_lowercase();
            if clean_file == target && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(hash.to_ascii_lowercase());
            }
        }
        None
    }

    /// Parses either GitHub Releases API JSON or an appcast JSON document (defaults to Standalone CEF edition).
    pub fn parse_release_json(
        doc: &Value,
        current_version: &str,
    ) -> Result<Option<AppReleaseInfo>, String> {
        Self::parse_release_json_for_edition(doc, current_version, false)
    }

    /// Parses GitHub Releases API JSON with edition-aware asset selection (`prefer_lite` for WebView2 Lite vs CEF).
    pub fn parse_release_json_for_edition(
        doc: &Value,
        current_version: &str,
        prefer_lite: bool,
    ) -> Result<Option<AppReleaseInfo>, String> {
        let raw_ver = doc
            .get("version")
            .or_else(|| doc.get("tag_name"))
            .and_then(|v| v.as_str())
            .map(str::trim);
        let Some(raw_ver) = raw_ver.filter(|s| !s.is_empty()) else {
            let api_msg = doc
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("Release feed returned no version");
            return Err(api_msg.to_string());
        };

        let ver = raw_ver.trim_start_matches(['v', 'V']).trim().to_string();
        if Self::compare_versions(&ver, current_version) <= 0 {
            return Ok(None);
        }

        let mut download_url = doc
            .get("archive")
            .and_then(|a| a.as_str())
            .map(str::to_string);
        let mut asset_name: Option<String> = download_url
            .as_deref()
            .and_then(|u| u.rsplit('/').next())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let mut sha256 = doc
            .get("sha256")
            .and_then(|s| s.as_str())
            .map(|s| s.trim_start_matches("sha256:").to_ascii_lowercase());
        let mut checksums_url: Option<String> = None;

        if let Some(assets) = doc.get("assets").and_then(|a| a.as_array()) {
            let mut best_priority = 0u8;
            for asset in assets {
                let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or("");
                let dl = asset
                    .get("browser_download_url")
                    .and_then(|u| u.as_str())
                    .unwrap_or("");
                if name.is_empty() || dl.is_empty() {
                    continue;
                }
                let low = name.to_ascii_lowercase();
                if low == "checksums.txt" || low.ends_with(".sha256") {
                    checksums_url = Some(dl.to_string());
                    continue;
                }
                let prio = Self::score_asset_for_os(
                    &low,
                    if cfg!(target_os = "linux") { "linux" } else { "windows" },
                    prefer_lite,
                );
                if prio > best_priority {
                    best_priority = prio;
                    download_url = Some(dl.to_string());
                    asset_name = Some(name.to_string());
                    if let Some(digest) = asset.get("digest").and_then(|d| d.as_str()) {
                        if let Some(hex) = digest.strip_prefix("sha256:") {
                            sha256 = Some(hex.to_ascii_lowercase());
                        }
                    }
                }
            }
        }

        let build = doc
            .get("build")
            .or_else(|| doc.get("published_at"))
            .and_then(|b| b.as_str())
            .unwrap_or("")
            .chars()
            .take(10)
            .collect();
        let html_url = doc
            .get("html_url")
            .and_then(|u| u.as_str())
            .map(str::to_string);
        let notes = doc
            .get("notes")
            .or_else(|| doc.get("body"))
            .and_then(|n| n.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Some(AppReleaseInfo {
            version: ver,
            build,
            download_url,
            html_url,
            asset_name,
            sha256,
            checksums_url,
            notes,
        }))
    }

    pub async fn check_with_outcome(
        &self,
        current_version: &str,
        appcast_url: Option<&str>,
    ) -> UpdateCheckOutcome {
        self.check_with_outcome_for_edition(current_version, appcast_url, false)
            .await
    }

    pub async fn check_with_outcome_for_edition(
        &self,
        current_version: &str,
        appcast_url: Option<&str>,
        prefer_lite: bool,
    ) -> UpdateCheckOutcome {
        let url = appcast_url.unwrap_or(Self::DEFAULT_APPCAST_URL);
        let resp = match self
            .http
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => return UpdateCheckOutcome::Error(format!("Network error: {e}")),
        };
        let status = resp.status();
        let doc = match resp.json::<Value>().await {
            Ok(v) => v,
            Err(e) => return UpdateCheckOutcome::Error(format!("Invalid response ({status}): {e}")),
        };
        if !status.is_success() {
            let msg = doc
                .get("message")
                .and_then(|m| m.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| format!("HTTP {status}"));
            return UpdateCheckOutcome::Error(msg);
        }
        match Self::parse_release_json_for_edition(&doc, current_version, prefer_lite) {
            Ok(Some(info)) => UpdateCheckOutcome::Available(info),
            Ok(None) => UpdateCheckOutcome::UpToDate,
            Err(e) => UpdateCheckOutcome::Error(e),
        }
    }

    pub async fn check_for_update(
        &self,
        current_version: &str,
        appcast_url: Option<&str>,
    ) -> Option<AppReleaseInfo> {
        match self.check_with_outcome(current_version, appcast_url).await {
            UpdateCheckOutcome::Available(info) => Some(info),
            _ => None,
        }
    }

    pub async fn download_and_verify(&self, release: &AppReleaseInfo) -> Result<PathBuf, String> {
        let url = release
            .download_url
            .as_deref()
            .ok_or_else(|| "No installer download URL found for this release".to_string())?;
        if !Self::is_trusted_release_url(url) {
            return Err(format!("Blocked untrusted update download URL: {url}"));
        }
        let default_name = format!("BrexzenSearchSetup-{}-win-x64.exe", release.version);
        let raw_name = release.asset_name.as_deref().unwrap_or(&default_name);
        let safe_name: String = raw_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let safe_name = if safe_name.trim_matches('.').is_empty() {
            default_name
        } else {
            safe_name
        };

        let resp = self
            .dl_http
            .get(url)
            .header("Accept", "application/octet-stream")
            .send()
            .await
            .map_err(|e| format!("Download failed: {e}"))?;
        let resp = resp
            .error_for_status()
            .map_err(|e| format!("Download HTTP error: {e}"))?;
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Failed reading installer bytes: {e}"))?;
        if bytes.is_empty() {
            return Err("Downloaded update package is empty".into());
        }

        let mut expected_sha = release.sha256.clone();
        if expected_sha.is_none() {
            if let Some(ck_url) = release
                .checksums_url
                .as_deref()
                .filter(|u| Self::is_trusted_release_url(u))
            {
                if let Ok(ck_resp) = self.http.get(ck_url).send().await {
                    if ck_resp.status().is_success() {
                        if let Ok(txt) = ck_resp.text().await {
                            expected_sha = Self::parse_checksums_txt(&txt, &safe_name);
                        }
                    }
                }
            }
        }
        if let Some(expected) = expected_sha {
            let actual = Self::sha256_hex(&bytes);
            if !actual.eq_ignore_ascii_case(&expected) {
                return Err(format!(
                    "SHA-256 verification failed for {safe_name} (expected {expected}, got {actual})"
                ));
            }
        }

        let dir = std::env::temp_dir().join("BrexzenSearchUpdate");
        std::fs::create_dir_all(&dir).map_err(|e| format!("Temp dir error: {e}"))?;
        let out_path = dir.join(&safe_name);
        std::fs::write(&out_path, &bytes).map_err(|e| format!("Write update error: {e}"))?;
        Ok(out_path)
    }

    pub fn score_asset_for_os(low: &str, target_os: &str, prefer_lite: bool) -> u8 {
        if target_os == "linux" {
            if low.ends_with(".appimage") {
                6
            } else if low.ends_with(".deb") && low.contains("amd64") {
                5
            } else if low.ends_with(".deb") {
                4
            } else if low.ends_with(".tar.gz") && low.contains("linux") {
                3
            } else {
                0
            }
        } else {
            let is_lite = low.contains("lite");
            if prefer_lite {
                if low.ends_with(".exe") && low.contains("setup") && is_lite {
                    6
                } else if low.ends_with(".zip") && is_lite && low.contains("win") {
                    5
                } else if low.ends_with(".exe") && is_lite {
                    4
                } else if low.ends_with(".exe") && low.contains("setup") {
                    3
                } else if low.ends_with(".zip") && low.contains("win") {
                    2
                } else {
                    0
                }
            } else if low.ends_with(".exe") && low.contains("setup") && !is_lite {
                6
            } else if low.ends_with(".exe") && !is_lite {
                5
            } else if low.ends_with(".zip") && low.contains("win") && !is_lite {
                4
            } else if low.ends_with(".exe") && low.contains("setup") {
                3
            } else if low.ends_with(".zip") && low.contains("win") {
                2
            } else if low.ends_with(".zip") {
                1
            } else {
                0
            }
        }
    }

    pub fn compare_versions(a: &str, b: &str) -> i32 {
        let parse = |s: &str| -> Vec<u32> {
            s.trim()
                .trim_start_matches(['v', 'V'])
                .split('.')
                .map(|p| {
                    p.split(['-', '+'])
                        .next()
                        .unwrap_or("")
                        .parse::<u32>()
                        .unwrap_or(0)
                })
                .collect()
        };
        let va = parse(a);
        let vb = parse(b);
        let len = va.len().max(vb.len());
        for i in 0..len {
            let x = *va.get(i).unwrap_or(&0);
            let y = *vb.get(i).unwrap_or(&0);
            if x > y {
                return 1;
            }
            if x < y {
                return -1;
            }
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::UpdateChecker;

    #[test]
    fn linux_release_asset_scoring_prefers_appimage_then_deb_then_tarball() {
        let appimg = UpdateChecker::score_asset_for_os("brexzensearch-1.0.48-x86_64.appimage", "linux", false);
        let deb_amd64 = UpdateChecker::score_asset_for_os("brexzensearch-1.0.48-amd64.deb", "linux", false);
        let tar = UpdateChecker::score_asset_for_os("brexzensearch-1.0.48-linux-x64.tar.gz", "linux", false);
        let win_exe = UpdateChecker::score_asset_for_os("brexzensearchsetup-1.0.48-win-x64.exe", "linux", false);
        assert!(appimg > deb_amd64 && deb_amd64 > tar);
        assert_eq!(win_exe, 0);
    }
}
