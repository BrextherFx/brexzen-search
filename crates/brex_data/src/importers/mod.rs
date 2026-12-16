use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use brex_core::models::{BookmarkNode, HistoryVisit, PinFolder, Space, SpacesExportBundle, TabItem};
use brex_core::parsing::{MozLz4Codec, NetscapeBookmarksCodec, PasswordCsvCodec};
use brex_core::security::SecretProtector;
use chrono::{DateTime, Duration, TimeZone, Utc};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::stores::AtomicJsonStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowserFamily {
    Chromium,
    Mozilla,
    Arc,
    Zen,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedBrowserProfile {
    pub id: String,
    pub name: String,
    pub folder_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedBrowserSource {
    pub name: String,
    pub family: BrowserFamily,
    pub user_data_path: PathBuf,
    pub profiles: Vec<DetectedBrowserProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub bookmarks: usize,
    pub history: usize,
    pub passwords: usize,
    pub spaces: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported_bookmarks: Option<BookmarkNode>,
    pub imported_history: Vec<HistoryVisit>,
    pub imported_credentials: Vec<brex_core::models::CredentialRecord>,
    pub imported_spaces: Vec<Space>,
    pub imported_tabs: Vec<TabItem>,
    pub imported_pin_folders: Vec<PinFolder>,
    pub warnings: Vec<String>,
}

pub struct BrowserImportService;

impl BrowserImportService {
    pub fn new(_dpapi: Arc<dyn SecretProtector>) -> Self {
        Self
    }

    pub fn detect_installed_browsers(&self) -> Vec<DetectedBrowserSource> {
        let mut results = Vec::new();

        #[cfg(windows)]
        let (chromium_roots, mozilla_roots) = {
            let local = std::env::var("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_default();
            let roaming = std::env::var("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_default();
            let chromium_candidates: &[(&str, BrowserFamily, &str, bool)] = &[
                ("Google Chrome", BrowserFamily::Chromium, r"Google\Chrome\User Data", false),
                ("Google Chrome Beta", BrowserFamily::Chromium, r"Google\Chrome Beta\User Data", false),
                ("Google Chrome Dev", BrowserFamily::Chromium, r"Google\Chrome Dev\User Data", false),
                ("Google Chrome Canary", BrowserFamily::Chromium, r"Google\Chrome SxS\User Data", false),
                ("Microsoft Edge", BrowserFamily::Chromium, r"Microsoft\Edge\User Data", false),
                ("Brave Browser", BrowserFamily::Chromium, r"BraveSoftware\Brave-Browser\User Data", false),
                ("Vivaldi", BrowserFamily::Chromium, r"Vivaldi\User Data", false),
                ("Opera", BrowserFamily::Chromium, r"Opera Software\Opera Stable", true),
                ("Opera GX", BrowserFamily::Chromium, r"Opera Software\Opera GX Stable", true),
                ("Arc", BrowserFamily::Arc, r"Packages\TheBrowserCompany.Arc_ttt1ap7aakyb4\LocalCache\Local\Arc\User Data", false),
                ("Arc (Standalone)", BrowserFamily::Arc, r"Arc\User Data", false),
            ];
            let cr: Vec<(&str, BrowserFamily, PathBuf)> = chromium_candidates
                .iter()
                .map(|&(name, family, rel, is_roaming)| {
                    (name, family, if is_roaming { &roaming } else { &local }.join(rel))
                })
                .collect();
            let mozilla_candidates: &[(&str, BrowserFamily, &str)] = &[
                ("Mozilla Firefox", BrowserFamily::Mozilla, r"Mozilla\Firefox\Profiles"),
                ("Zen Browser", BrowserFamily::Zen, r"zen\Profiles"),
                ("LibreWolf", BrowserFamily::Mozilla, r"librewolf\Profiles"),
                ("Waterfox", BrowserFamily::Mozilla, r"Waterfox\Profiles"),
            ];
            let mr: Vec<(&str, BrowserFamily, PathBuf)> = mozilla_candidates
                .iter()
                .map(|&(name, family, rel)| (name, family, roaming.join(rel)))
                .collect();
            (cr, mr)
        };

        #[cfg(not(windows))]
        let (chromium_roots, mozilla_roots) = {
            let home = std::env::var("HOME")
                .map(PathBuf::from)
                .unwrap_or_default();
            let config = std::env::var("XDG_CONFIG_HOME")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));
            let cr: Vec<(&str, BrowserFamily, PathBuf)> = vec![
                ("Google Chrome", BrowserFamily::Chromium, config.join("google-chrome")),
                ("Google Chrome Beta", BrowserFamily::Chromium, config.join("google-chrome-beta")),
                ("Chromium", BrowserFamily::Chromium, config.join("chromium")),
                ("Brave Browser", BrowserFamily::Chromium, config.join("BraveSoftware/Brave-Browser")),
                ("Microsoft Edge", BrowserFamily::Chromium, config.join("microsoft-edge")),
                ("Vivaldi", BrowserFamily::Chromium, config.join("vivaldi")),
                ("Opera", BrowserFamily::Chromium, config.join("opera")),
            ];
            let mr: Vec<(&str, BrowserFamily, PathBuf)> = vec![
                ("Mozilla Firefox", BrowserFamily::Mozilla, home.join(".mozilla/firefox")),
                ("Zen Browser", BrowserFamily::Zen, home.join(".zen")),
                ("LibreWolf", BrowserFamily::Mozilla, home.join(".librewolf")),
                ("Waterfox", BrowserFamily::Mozilla, home.join(".waterfox")),
            ];
            (cr, mr)
        };

        for (name, family, path) in chromium_roots {
            if !path.is_dir() {
                continue;
            }
            let profiles = Self::discover_chromium_profiles(&path);
            if !profiles.is_empty() {
                results.push(DetectedBrowserSource {
                    name: name.to_string(),
                    family,
                    user_data_path: path,
                    profiles,
                });
            }
        }

        for (name, family, path) in mozilla_roots {
            if !path.is_dir() {
                continue;
            }
            let Ok(entries) = fs::read_dir(&path) else {
                continue;
            };
            let profiles: Vec<DetectedBrowserProfile> = entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|d| d.is_dir() && d.join("places.sqlite").exists())
                .map(|d| {
                    let pname = d
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("profile")
                        .to_string();
                    DetectedBrowserProfile {
                        id: pname.clone(),
                        name: pname,
                        folder_path: d,
                    }
                })
                .collect();
            if !profiles.is_empty() {
                results.push(DetectedBrowserSource {
                    name: name.to_string(),
                    family,
                    user_data_path: path,
                    profiles,
                });
            }
        }

        results
    }

    fn discover_chromium_profiles(user_data_path: &Path) -> Vec<DetectedBrowserProfile> {
        let mut profiles = Vec::new();
        if user_data_path.join("Bookmarks").exists() || user_data_path.join("History").exists() {
            profiles.push(DetectedBrowserProfile {
                id: "Default".to_string(),
                name: "Default".to_string(),
                folder_path: user_data_path.to_path_buf(),
            });
            return profiles;
        }
        if let Ok(entries) = fs::read_dir(user_data_path) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if !dir.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if name == "Default" || name.to_ascii_lowercase().starts_with("profile ") {
                    if dir.join("Bookmarks").exists() || dir.join("History").exists() {
                        profiles.push(DetectedBrowserProfile {
                            id: name.clone(),
                            name,
                            folder_path: dir,
                        });
                    }
                }
            }
        }
        profiles
    }

    pub fn preview_profile(
        &self,
        source: &DetectedBrowserSource,
        profile: &DetectedBrowserProfile,
    ) -> ImportPreview {
        let mut p = ImportPreview::default();
        match source.family {
            BrowserFamily::Chromium | BrowserFamily::Arc => {
                if let Ok(bm_json) = fs::read_to_string(profile.folder_path.join("Bookmarks")) {
                    p.bookmarks = Self::count_bookmarks(&Self::parse_chromium_bookmarks(&bm_json));
                }
                let hist_path = profile.folder_path.join("History");
                if hist_path.exists() {
                    p.history = Self::query_sqlite_count(
                        &hist_path,
                        "SELECT COUNT(*) FROM urls WHERE hidden = 0 AND visit_count > 0",
                    );
                }
                if source.family == BrowserFamily::Arc {
                    if let Some(parent) = source.user_data_path.parent() {
                        let sb = parent.join("StorableSidebar.json");
                        if let Ok(raw) = fs::read_to_string(sb) {
                            p.spaces = Self::parse_arc_sidebar(&raw, Uuid::nil()).0.len();
                        }
                    }
                }
            }
            BrowserFamily::Mozilla | BrowserFamily::Zen => {
                let places = profile.folder_path.join("places.sqlite");
                if places.exists() {
                    p.bookmarks = Self::query_sqlite_count(
                        &places,
                        "SELECT COUNT(*) FROM moz_bookmarks WHERE type = 1",
                    );
                    p.history = Self::query_sqlite_count(
                        &places,
                        "SELECT COUNT(*) FROM moz_places WHERE hidden = 0 AND visit_count > 0",
                    );
                    if source.family == BrowserFamily::Zen {
                        p.spaces = Self::query_sqlite_count(&places, "SELECT COUNT(*) FROM zen_workspaces");
                    }
                }
            }
        }
        p
    }

    pub fn import_from_browser(
        &self,
        source: &DetectedBrowserSource,
        profile: &DetectedBrowserProfile,
        target_profile_id: Uuid,
        want_bookmarks: bool,
        want_history: bool,
        want_passwords: bool,
        want_spaces: bool,
    ) -> ImportResult {
        let mut res = ImportResult::default();
        match source.family {
            BrowserFamily::Chromium | BrowserFamily::Arc => {
                if want_bookmarks {
                    if let Ok(raw) = fs::read_to_string(profile.folder_path.join("Bookmarks")) {
                        res.imported_bookmarks = Some(Self::parse_chromium_bookmarks(&raw));
                    }
                }
                if want_history {
                    let hp = profile.folder_path.join("History");
                    if hp.exists() {
                        res.imported_history = Self::read_chromium_history(&hp);
                    }
                }
                if want_passwords {
                    res.warnings.push(format!(
                        "{} stores encrypted logins per OS user; export passwords as CSV from {} and import via Bring Things Over > File.",
                        source.name, source.name
                    ));
                }
                if want_spaces && source.family == BrowserFamily::Arc {
                    if let Some(parent) = source.user_data_path.parent() {
                        let sb = parent.join("StorableSidebar.json");
                        if let Ok(raw) = fs::read_to_string(sb) {
                            let (sp, tb, fd) = Self::parse_arc_sidebar(&raw, target_profile_id);
                            res.imported_spaces.extend(sp);
                            res.imported_tabs.extend(tb);
                            res.imported_pin_folders.extend(fd);
                        }
                    }
                }
            }
            BrowserFamily::Mozilla | BrowserFamily::Zen => {
                let places = profile.folder_path.join("places.sqlite");
                if places.exists() {
                    if want_bookmarks {
                        res.imported_bookmarks = Some(Self::read_firefox_bookmarks(&places));
                    }
                    if want_history {
                        res.imported_history = Self::read_firefox_history(&places);
                    }
                    if want_spaces && source.family == BrowserFamily::Zen {
                        let (sp, tb) = Self::read_zen_spaces(&places, target_profile_id);
                        res.imported_spaces.extend(sp);
                        res.imported_tabs.extend(tb);
                    }
                }
                if want_passwords {
                    res.warnings.push(format!(
                        "{} keeps NSS encrypted logins; export passwords as CSV and import via Bring Things Over > File.",
                        source.name
                    ));
                }
            }
        }
        res
    }

    pub fn import_from_file(&self, file_path: &Path, target_profile_id: Uuid) -> ImportResult {
        let mut res = ImportResult::default();
        let ext = file_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        match ext.as_str() {
            "html" | "htm" => {
                if let Ok(txt) = fs::read_to_string(file_path) {
                    res.imported_bookmarks = Some(NetscapeBookmarksCodec::parse(&txt));
                }
            }
            "csv" => {
                if let Ok(txt) = fs::read_to_string(file_path) {
                    res.imported_credentials = PasswordCsvCodec::parse(&txt);
                }
            }
            "json" => {
                let bundle: Option<SpacesExportBundle> =
                    AtomicJsonStore::load_or_default(file_path, || None);
                if let Some(b) = bundle {
                    if !b.profiles.is_empty() {
                        for p in b.profiles {
                            for mut s in p.spaces {
                                s.profile_id = target_profile_id;
                                res.imported_spaces.push(s);
                            }
                            res.imported_tabs.extend(p.tabs);
                            res.imported_pin_folders.extend(p.folders);
                        }
                    } else {
                        res.warnings
                            .push("Not a recognized Search spaces JSON bundle.".to_string());
                    }
                } else {
                    res.warnings
                        .push("Not a recognized Search spaces JSON bundle.".to_string());
                }
            }
            "zip" => {
                if let Ok(file) = fs::File::open(file_path) {
                    if let Ok(mut archive) = zip::ZipArchive::new(file) {
                        for i in 0..archive.len() {
                            if let Ok(mut entry) = archive.by_index(i) {
                                let name = entry.name().to_ascii_lowercase();
                                let mut s = String::new();
                                if entry.read_to_string(&mut s).is_ok() {
                                    if name.ends_with(".html") {
                                        res.imported_bookmarks = Some(NetscapeBookmarksCodec::parse(&s));
                                    } else if name.ends_with(".csv") {
                                        res.imported_credentials
                                            .extend(PasswordCsvCodec::parse(&s));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            "jsonlz4" => {
                if let Ok(raw_bytes) = fs::read(file_path) {
                    if let Ok(decompressed) = MozLz4Codec::decompress(&raw_bytes) {
                        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&decompressed) {
                            let fallback_sp = Uuid::new_v4();
                            if let Some(wins) = v.get("windows").and_then(|w| w.as_array()) {
                                for w in wins {
                                    if let Some(tabs) = w.get("tabs").and_then(|t| t.as_array()) {
                                        for t in tabs {
                                            if let Some(entries) =
                                                t.get("entries").and_then(|e| e.as_array())
                                            {
                                                if let Some(last) = entries.last() {
                                                    if let Some(url) =
                                                        last.get("url").and_then(|u| u.as_str())
                                                    {
                                                        if url.to_ascii_lowercase().starts_with("http") {
                                                            let title = last
                                                                .get("title")
                                                                .and_then(|tt| tt.as_str())
                                                                .unwrap_or(url);
                                                            let mut tab = TabItem::new(fallback_sp, url);
                                                            tab.title = title.to_string();
                                                            tab.is_sleeping = true;
                                                            res.imported_tabs.push(tab);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        res
    }

    pub fn parse_chromium_bookmarks(json: &str) -> BookmarkNode {
        let mut root_node = BookmarkNode::folder("Bookmarks");
        let Ok(val) = serde_json::from_str::<serde_json::Value>(json) else {
            return root_node;
        };
        let Some(roots) = val.get("roots").and_then(|r| r.as_object()) else {
            return root_node;
        };
        for (_, child) in roots {
            if child.is_object() {
                let folder = Self::convert_chromium_node(child);
                if !folder.children.is_empty() {
                    root_node.children.push(folder);
                }
            }
        }
        root_node
    }

    fn convert_chromium_node(el: &serde_json::Value) -> BookmarkNode {
        let title = el.get("name").and_then(|n| n.as_str()).unwrap_or("");
        let ty = el.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if ty == "url" {
            if let Some(u) = el.get("url").and_then(|u| u.as_str()) {
                return BookmarkNode::link(title, u);
            }
        }
        let mut folder = BookmarkNode::folder(if title.trim().is_empty() {
            "Folder"
        } else {
            title
        });
        if let Some(children) = el.get("children").and_then(|c| c.as_array()) {
            for ch in children {
                folder.children.push(Self::convert_chromium_node(ch));
            }
        }
        folder
    }

    fn read_chromium_history(db_path: &Path) -> Vec<HistoryVisit> {
        let mut out = Vec::new();
        Self::with_copied_sqlite(db_path, |conn| {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 AND visit_count > 0 ORDER BY last_visit_time DESC LIMIT 5000",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, u32>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                }) {
                    for row in rows.flatten() {
                        if !row.0.to_ascii_lowercase().starts_with("http") {
                            continue;
                        }
                        let title = row.1.unwrap_or_else(|| row.0.clone());
                        out.push(HistoryVisit {
                            key: row.0.clone(),
                            url: row.0,
                            title,
                            count: row.2,
                            last_visited_utc: Self::from_webkit_micros(row.3),
                            page_text: None,
                        });
                    }
                }
            }
        });
        out
    }

    fn read_firefox_bookmarks(places_path: &Path) -> BookmarkNode {
        let mut root = BookmarkNode::folder("Bookmarks");
        Self::with_copied_sqlite(places_path, |conn| {
            let mut nodes: HashMap<i64, (i64, BookmarkNode)> = HashMap::new();
            let mut order: Vec<i64> = Vec::new();
            if let Ok(mut stmt) = conn.prepare(
                "SELECT b.id, b.type, b.parent, b.title, p.url FROM moz_bookmarks b LEFT JOIN moz_places p ON b.fk = p.id WHERE b.type IN (1, 2) ORDER BY b.position ASC",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i32>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                    ))
                }) {
                    for (id, ty, parent, title, url) in rows.flatten() {
                        if ty == 1
                            && !url
                                .as_deref()
                                .unwrap_or("")
                                .to_ascii_lowercase()
                                .starts_with("http")
                        {
                            continue;
                        }
                        let t = title
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| url.clone().unwrap_or_else(|| "Folder".to_string()));
                        let node = if ty == 1 {
                            BookmarkNode::link(t, url.unwrap_or_default())
                        } else {
                            BookmarkNode::folder(t)
                        };
                        nodes.insert(id, (parent, node));
                        order.push(id);
                    }
                }
            }

            // Build bottom-up children map cleanly
            let mut children_map: HashMap<i64, Vec<BookmarkNode>> = HashMap::new();
            for &id in order.iter().rev() {
                let Some((parent, mut node)) = nodes.remove(&id) else {
                    continue;
                };
                if let Some(ch) = children_map.remove(&id) {
                    node.children = ch;
                }
                if parent <= 1 || !nodes.contains_key(&parent) {
                    root.children.push(node);
                } else {
                    children_map.entry(parent).or_default().push(node);
                }
            }
            root.children.reverse();
        });
        root
    }

    fn read_firefox_history(places_path: &Path) -> Vec<HistoryVisit> {
        let mut out = Vec::new();
        Self::with_copied_sqlite(places_path, |conn| {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT url, title, visit_count, last_visit_date FROM moz_places WHERE hidden = 0 AND visit_count > 0 AND last_visit_date IS NOT NULL ORDER BY last_visit_date DESC LIMIT 5000",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, u32>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                }) {
                    for (url, title, count, unix_micros) in rows.flatten() {
                        if !url.to_ascii_lowercase().starts_with("http") {
                            continue;
                        }
                        let visited = DateTime::from_timestamp_micros(unix_micros)
                            .unwrap_or_else(Utc::now);
                        out.push(HistoryVisit {
                            key: url.clone(),
                            title: title.unwrap_or_else(|| url.clone()),
                            url,
                            count,
                            last_visited_utc: visited,
                            page_text: None,
                        });
                    }
                }
            }
        });
        out
    }

    fn read_zen_spaces(places_path: &Path, profile_id: Uuid) -> (Vec<Space>, Vec<TabItem>) {
        let mut spaces = Vec::new();
        let mut tabs = Vec::new();
        Self::with_copied_sqlite(places_path, |conn| {
            let mut uuid_to_space: HashMap<String, Uuid> = HashMap::new();
            if let Ok(mut stmt) = conn.prepare("SELECT uuid, name FROM zen_workspaces ORDER BY position ASC, created_at ASC") {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
                }) {
                    for (u, name) in rows.flatten() {
                        let sp = Space::new(profile_id, name.unwrap_or_else(|| "Space".to_string()));
                        uuid_to_space.insert(u, sp.id);
                        spaces.push(sp);
                    }
                }
            }
            if let Ok(mut stmt) = conn.prepare("SELECT title, url, workspace_uuid FROM zen_pins ORDER BY position ASC") {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                    ))
                }) {
                    for (title, url_opt, ws_opt) in rows.flatten() {
                        let url = url_opt.unwrap_or_default();
                        if url.trim().is_empty() {
                            continue;
                        }
                        let sp_id = ws_opt
                            .and_then(|w| uuid_to_space.get(&w).copied())
                            .or_else(|| spaces.first().map(|s| s.id))
                            .unwrap_or_else(Uuid::new_v4);
                        let mut t = TabItem::new(sp_id, url.clone());
                        t.title = title.unwrap_or_else(|| "Pin".to_string());
                        t.pin_home_url = Some(url);
                        t.is_pinned = true;
                        t.is_pin_row = true;
                        tabs.push(t);
                    }
                }
            }
        });
        (spaces, tabs)
    }

    pub fn parse_arc_sidebar(json: &str, profile_id: Uuid) -> (Vec<Space>, Vec<TabItem>, Vec<PinFolder>) {
        let mut spaces = Vec::new();
        let mut tabs = Vec::new();
        let mut folders = Vec::new();
        let Ok(doc) = serde_json::from_str::<serde_json::Value>(json) else {
            return (spaces, tabs, folders);
        };
        let Some(containers) = doc
            .get("sidebar")
            .and_then(|s| s.get("containers"))
            .and_then(|c| c.as_array())
        else {
            return (spaces, tabs, folders);
        };
        let mut space_map: std::collections::HashMap<String, Uuid> = std::collections::HashMap::new();
        for container in containers {
            if let Some(sp_arr) = container.get("spaces").and_then(|s| s.as_array()) {
                let mut i = 0;
                while i + 1 < sp_arr.len() {
                    let sp_id_raw = sp_arr[i].as_str().unwrap_or("").to_string();
                    let sp_el = &sp_arr[i + 1];
                    if sp_el.is_object() {
                        let name = sp_el
                            .get("title")
                            .and_then(|t| t.as_str())
                            .unwrap_or("Arc Space");
                        let mut sp = Space::new(profile_id, name);
                        sp.icon = "sparkles".to_string();
                        if !sp_id_raw.is_empty() {
                            space_map.insert(sp_id_raw, sp.id);
                        }
                        spaces.push(sp);
                    }
                    i += 2;
                }
            }
            // Import pinned tabs & folders preserving custom names from Arc `items`
            if let Some(items_arr) = container.get("items").and_then(|v| v.as_array()) {
                let default_sid = spaces.first().map(|s| s.id).unwrap_or_else(Uuid::new_v4);
                let mut j = 0;
                while j + 1 < items_arr.len() {
                    let el = &items_arr[j + 1];
                    if el.is_object() {
                        let title = el.get("title").and_then(|v| v.as_str()).unwrap_or("");
                        if let Some(data) = el.get("data").and_then(|d| d.get("tab")) {
                            let url = data.get("savedURL").and_then(|u| u.as_str()).unwrap_or("");
                            if !url.is_empty() {
                                let saved_title = data.get("savedTitle").and_then(|v| v.as_str()).unwrap_or(title);
                                let mut tab = TabItem::new(default_sid, url);
                                tab.is_pinned = true;
                                if !title.is_empty() {
                                    tab.custom_name = Some(title.to_string());
                                    tab.title = title.to_string();
                                } else if !saved_title.is_empty() {
                                    tab.title = saved_title.to_string();
                                }
                                tabs.push(tab);
                            }
                        } else if el.get("data").and_then(|d| d.get("list")).is_some() && !title.is_empty() {
                            folders.push(PinFolder {
                                id: Uuid::new_v4(),
                                space_id: default_sid,
                                name: title.to_string(),
                                parent_id: None,
                                feed_url: None,
                                last_feed_refresh_utc: None,
                                items: Vec::new(),
                                collapsed: false,
                            });
                        }
                    }
                    j += 2;
                }
            }
        }
        (spaces, tabs, folders)
    }

    fn from_webkit_micros(micros: i64) -> DateTime<Utc> {
        if micros <= 0 {
            return Utc::now();
        }
        let epoch = Utc.with_ymd_and_hms(1601, 1, 1, 0, 0, 0).unwrap();
        epoch + Duration::microseconds(micros)
    }

    fn query_sqlite_count(db_path: &Path, sql: &str) -> usize {
        let mut count = 0usize;
        Self::with_copied_sqlite(db_path, |conn| {
            if let Ok(c) = conn.query_row(sql, [], |r| r.get::<_, i64>(0)) {
                count = c.max(0) as usize;
            }
        });
        count
    }

    fn with_copied_sqlite<F: FnOnce(&Connection)>(source_path: &Path, action: F) {
        let tmp = std::env::temp_dir().join(format!("brex_imp_{}.db", Uuid::new_v4().simple()));
        let tmp_wal = tmp.with_file_name(format!(
            "{}-wal",
            tmp.file_name().and_then(|s| s.to_str()).unwrap_or("tmp.db")
        ));
        let tmp_shm = tmp.with_file_name(format!(
            "{}-shm",
            tmp.file_name().and_then(|s| s.to_str()).unwrap_or("tmp.db")
        ));
        if fs::copy(source_path, &tmp).is_ok() {
            let src_wal = source_path.with_file_name(format!(
                "{}-wal",
                source_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
            ));
            let src_shm = source_path.with_file_name(format!(
                "{}-shm",
                source_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
            ));
            if src_wal.is_file() {
                let _ = fs::copy(&src_wal, &tmp_wal);
            }
            if src_shm.is_file() {
                let _ = fs::copy(&src_shm, &tmp_shm);
            }
            if let Ok(conn) = Connection::open_with_flags(&tmp, OpenFlags::SQLITE_OPEN_READ_ONLY) {
                action(&conn);
            }
        }
        let _ = fs::remove_file(&tmp);
        let _ = fs::remove_file(&tmp_wal);
        let _ = fs::remove_file(&tmp_shm);
    }

    fn count_bookmarks(node: &BookmarkNode) -> usize {
        let mut total = if node.is_folder() { 0 } else { 1 };
        for c in &node.children {
            total += Self::count_bookmarks(c);
        }
        total
    }
}
