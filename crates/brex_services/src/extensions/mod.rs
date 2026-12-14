use std::fs;
use std::path::{Path, PathBuf};
use anyhow::bail;
use brex_core::models::{ExtensionContentScript, ExtensionInfo, SiteAccessMode};
use brex_core::parsing::Crx3Reader;
use regex::Regex;
use serde_json::Value;
use url::Url;
use uuid::Uuid;

pub struct ExtensionService {
    extensions_root: PathBuf,
    http: reqwest::Client,
}

impl ExtensionService {
    pub fn new(extensions_root: impl AsRef<Path>) -> Self {
        let root = extensions_root.as_ref().to_path_buf();
        let _ = fs::create_dir_all(&root);
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            extensions_root: root,
            http,
        }
    }

    pub fn load_unpacked(
        &self,
        folder_path: &Path,
        forced_id: Option<&str>,
        from_store: bool,
    ) -> anyhow::Result<ExtensionInfo> {
        let manifest_path = folder_path.join("manifest.json");
        if !manifest_path.exists() {
            bail!("That folder has no manifest.json.");
        }
        let raw = fs::read_to_string(&manifest_path)?;
        let root: Value = serde_json::from_str(&raw)?;
        if root.get("theme").is_some() {
            bail!("Chrome themes aren't supported in Brexzen Search. Colour a space from its menu instead.");
        }

        let folder_name = folder_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("ext");
        let id = forced_id.map(str::to_string).unwrap_or_else(|| {
            let full = format!("unpacked_{folder_name}_{}", Uuid::new_v4().simple());
            full.chars().take(24).collect()
        });
        let raw_name = root.get("name").and_then(|v| v.as_str()).unwrap_or("Extension");
        let name = if raw_name.starts_with("__MSG_") {
            folder_name.to_string()
        } else {
            raw_name.to_string()
        };
        let version = root
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("1.0")
            .to_string();
        let description = root
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let extract_str_arr = |arr: Option<&Value>| -> Vec<String> {
            arr.and_then(|v| v.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|x| x.as_str())
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };

        let permissions = extract_str_arr(root.get("permissions"));
        let host_permissions = extract_str_arr(root.get("host_permissions"));
        let default_popup = root
            .get("action")
            .and_then(|a| a.get("default_popup"))
            .or_else(|| root.get("browser_action").and_then(|a| a.get("default_popup")))
            .and_then(|p| p.as_str())
            .map(str::to_string);
        let new_tab_override = root
            .get("chrome_url_overrides")
            .and_then(|o| o.get("newtab"))
            .and_then(|n| n.as_str())
            .map(str::to_string);

        let mut content_scripts = Vec::new();
        if let Some(cs_arr) = root.get("content_scripts").and_then(|v| v.as_array()) {
            for item in cs_arr {
                content_scripts.push(ExtensionContentScript {
                    matches: extract_str_arr(item.get("matches")),
                    exclude_matches: extract_str_arr(item.get("exclude_matches")),
                    js: extract_str_arr(item.get("js")),
                    css: extract_str_arr(item.get("css")),
                    run_at: item
                        .get("run_at")
                        .and_then(|v| v.as_str())
                        .unwrap_or("document_idle")
                        .to_string(),
                    all_frames: item
                        .get("all_frames")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                });
            }
        }

        let install_path = fs::canonicalize(folder_path)
            .unwrap_or_else(|_| folder_path.to_path_buf())
            .to_string_lossy()
            .into_owned();

        Ok(ExtensionInfo {
            id,
            name,
            version,
            description,
            enabled: true,
            pinned: false,
            allow_in_private: false,
            from_store,
            install_path,
            site_access_mode: SiteAccessMode::All,
            allowed_hosts: Vec::new(),
            permissions,
            host_permissions,
            default_popup,
            new_tab_override,
            content_scripts,
            dnr_rule_paths: Vec::new(),
            error_message: None,
        })
    }

    pub async fn install_from_chrome_web_store(&self, link_or_id: &str) -> anyhow::Result<ExtensionInfo> {
        let Some(ext_id) = Crx3Reader::extract_extension_id(link_or_id) else {
            bail!("That isn't a Chrome Web Store link or extension id.");
        };
        let crx_url = format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=156.0.0.0&acceptformat=crx3&x=id%3D{ext_id}%26installsource%3Dondemand%26uc"
        );
        let resp = self.http.get(crx_url).send().await?;
        if !resp.status().is_success() {
            bail!("The Chrome Web Store answered {}.", resp.status().as_u16());
        }
        let crx_bytes = resp.bytes().await?;
        let zip_bytes = Crx3Reader::extract_zip_payload(&crx_bytes)?;
        let install_dir = self.extensions_root.join(&ext_id);
        if install_dir.exists() {
            let _ = fs::remove_dir_all(&install_dir);
        }
        Crx3Reader::extract_safely(&zip_bytes, &install_dir)?;
        self.load_unpacked(&install_dir, Some(&ext_id), true)
    }

    pub fn matches_url(ext: &ExtensionInfo, page_url: &str, is_private_tab: bool) -> bool {
        if !ext.enabled || (is_private_tab && !ext.allow_in_private) {
            return false;
        }
        let Ok(uri) = Url::parse(page_url) else {
            return false;
        };
        if uri.scheme() != "http" && uri.scheme() != "https" {
            return false;
        }
        match ext.site_access_mode {
            SiteAccessMode::Click => false,
            SiteAccessMode::Some => {
                let host = uri.host_str().unwrap_or("");
                ext.allowed_hosts.iter().any(|h| {
                    host.eq_ignore_ascii_case(h)
                        || host
                            .to_ascii_lowercase()
                            .ends_with(&format!(".{}", h.to_ascii_lowercase()))
                })
            }
            SiteAccessMode::All => true,
        }
    }

    pub fn pattern_matches_url(pattern: &str, url: &str) -> bool {
        if pattern == "<all_urls>" || pattern == "*://*/*" {
            return url.starts_with("http://") || url.starts_with("https://");
        }
        let regex_pat = format!("(?i)^{}$", regex::escape(pattern).replace("\\*", ".*"));
        Regex::new(&regex_pat)
            .map(|r| r.is_match(url))
            .unwrap_or(false)
    }

    pub fn collect_matching_injections(
        &self,
        extensions: &[ExtensionInfo],
        page_url: &str,
        is_private_tab: bool,
    ) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for ext in extensions {
            if !Self::matches_url(ext, page_url, is_private_tab) {
                continue;
            }
            for cs in &ext.content_scripts {
                if !cs
                    .matches
                    .iter()
                    .any(|m| Self::pattern_matches_url(m, page_url))
                {
                    continue;
                }
                if cs
                    .exclude_matches
                    .iter()
                    .any(|m| Self::pattern_matches_url(m, page_url))
                {
                    continue;
                }
                let css: String = cs
                    .css
                    .iter()
                    .map(|p| Self::safe_read_ext_file(&ext.install_path, p))
                    .collect::<Vec<_>>()
                    .join("\n");
                let js: String = cs
                    .js
                    .iter()
                    .map(|p| Self::safe_read_ext_file(&ext.install_path, p))
                    .collect::<Vec<_>>()
                    .join("\n");
                if !css.trim().is_empty() || !js.trim().is_empty() {
                    out.push((css, js));
                }
            }
        }
        out
    }

    fn safe_read_ext_file(root: &str, rel_path: &str) -> String {
        let Ok(full_root) = fs::canonicalize(root) else {
            return String::new();
        };
        let cleaned = rel_path.trim_start_matches(['/', '\\']);
        let candidate = full_root.join(cleaned);
        let Ok(full_target) = fs::canonicalize(candidate) else {
            return String::new();
        };
        if !full_target.starts_with(&full_root) {
            return String::new();
        }
        fs::read_to_string(full_target).unwrap_or_default()
    }
}
