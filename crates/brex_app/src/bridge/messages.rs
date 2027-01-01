//! IPC message dispatchers for sandboxed web pages (rexPage) and shell chrome (rexChrome).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use base64::Engine as _;

use brex_core::models::{
    AiProviderKind, AppSettings, BookmarkNode, DeckSlide, DownloadControlAction, DownloadEntry,
    DownloadState, HomeThemeKind, KeywordShortcut,
    LinkMatchMode, MeetingItem, PermissionChoice, PinFolder, PresentationDeck,
    Profile, SiteAccessMode, SitePermissionRecord, SiteStyle,
    Space, SpaceRoute, SpaceStrength, SpacesExportBundle, SpacesExportProfile,
    SplitPreset, TabGroup, TabItem, UserContactCard, VeilRule,
};
use brex_core::parsing::{NetscapeBookmarksCodec, PasswordCsvCodec};
use brex_core::security::UrlClassifier;
use brex_services::ai::AiClient;
use brex_win::hello::WindowsHelloService;
use brex_win::ipc::{
    AgentConsentDecision, AgentConsentPromptResult,
};
use brex_win::system::ProtocolRegistrationService;
use chrono::{Duration, Utc};
use serde_json::{json, Value};
use uuid::Uuid;

use super::*;

impl AppState {
    /// Strictly isolated entry point for `window.brexPage.postMessage` from untrusted
    /// webpage content. Privileged shell actions (AI keys, settings mutations,
    /// file dialogs, downloads, credential reveal) are intentionally unreachable here.
    pub fn handle_page_webview_message(self: &Arc<Self>, raw: &str, source_tab_id: Uuid) {
        let Ok(msg) = serde_json::from_str::<Value>(raw) else {
            return;
        };
        let msg_type = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match msg_type {
            "hover_link" => {
                let href: String = msg
                    .get("href")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(2048)
                    .collect();
                let changed = {
                    let mut g = self.inner.write().unwrap();
                    if g.hovered_link != href {
                        g.hovered_link = href.clone();
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit(HostCommand::PushChromeJson(json!({
                        "type": "hover_link",
                        "href": href,
                    })));
                }
            }
            "peek_link" => {
                let raw_u = msg
                    .get("href")
                    .or_else(|| msg.get("url"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if let Some(url) = Self::validate_http_page_url(raw_u) {
                    let title = msg
                        .get("title")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| s.chars().take(240).collect::<String>())
                        .unwrap_or_else(|| url.clone());
                    let mut g = self.inner.write().unwrap();
                    g.peek_url = Some(url);
                    g.peek_title = title;
                    g.modal_open = Some("peek".to_string());
                    drop(g);
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "split_link" => {
                let raw_u = msg
                    .get("href")
                    .or_else(|| msg.get("url"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if let Some(url) = Self::validate_http_page_url(raw_u) {
                    self.create_split_for_current(Some(&url));
                }
            }
            "nav_back" => {
                if self.inner.read().unwrap().settings.backspace_goes_back {
                    self.emit(HostCommand::TabGoBack {
                        tab_id: source_tab_id,
                    });
                }
            }
            "veil_pick" => {
                let curtain_active = self.inner.read().unwrap().curtain_active;
                if !curtain_active {
                    return;
                }
                if let (Some(sel), Some(label)) = (
                    msg.get("selector").and_then(|v| v.as_str()),
                    msg.get("label").and_then(|v| v.as_str()),
                ) {
                    let tab_host = {
                        let g = self.inner.read().unwrap();
                        g.snapshot
                            .tabs
                            .iter()
                            .find(|t| t.id == source_tab_id)
                            .and_then(|t| url::Url::parse(&t.url).ok())
                            .and_then(|u| u.host_str().map(str::to_string))
                            .unwrap_or_default()
                    };
                    if !tab_host.is_empty() && !sel.trim().is_empty() && sel.len() <= 512 {
                        let rule = VeilRule {
                            id: Uuid::new_v4(),
                            host: tab_host,
                            selector: sel.to_string(),
                            label: label.chars().take(120).collect(),
                            note: None,
                            date: Utc::now(),
                            width: msg.get("width").and_then(|v| v.as_f64()),
                            height: msg.get("height").and_then(|v| v.as_f64()),
                            dx: msg.get("dx").and_then(|v| v.as_f64()),
                            dy: msg.get("dy").and_then(|v| v.as_f64()),
                        };
                        self.inner.write().unwrap().snapshot.veil_rules.push(rule);
                        self.persist_snapshot();
                        self.emit(HostCommand::SyncChromeUi);
                    }
                }
            }
            "veil_done" => {
                let mut g = self.inner.write().unwrap();
                if g.curtain_active {
                    g.curtain_active = false;
                    drop(g);
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "media_state" => {
                let playing = msg.get("playing").and_then(|v| v.as_bool()).unwrap_or(false);
                let mut changed = false;
                {
                    let mut g = self.inner.write().unwrap();
                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == source_tab_id) {
                        if t.is_playing_audio != playing {
                            t.is_playing_audio = playing;
                            changed = true;
                        }
                    }
                }
                if changed {
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "reader_state" => {
                let active = msg.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
                let mut g = self.inner.write().unwrap();
                if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == source_tab_id) {
                    t.is_reader_mode = active;
                }
                drop(g);
                self.emit(HostCommand::SyncChromeUi);
            }
            "draft_state" => {
                let dirty = msg.get("dirty").and_then(|v| v.as_bool()).unwrap_or(false);
                if let Some(t) = self
                    .inner
                    .write()
                    .unwrap()
                    .snapshot
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == source_tab_id)
                {
                    t.has_unsaved_draft = dirty;
                }
            }
            "read_progress" => {
                let prog = msg.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0);
                if prog.is_finite() {
                    if let Some(t) = self
                        .inner
                        .write()
                        .unwrap()
                        .snapshot
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == source_tab_id)
                    {
                        t.read_progress = prog.clamp(0.0, 1.0);
                    }
                }
            }
            "credentials_submit" => {
                let (save_allowed, tab_host, is_secure_tab) = {
                    let g = self.inner.read().unwrap();
                    let tab = g.snapshot.tabs.iter().find(|t| t.id == source_tab_id);
                    let is_priv = tab.map(|t| t.is_private).unwrap_or(true);
                    let parsed = tab.and_then(|t| url::Url::parse(&t.url).ok());
                    let host = parsed
                        .as_ref()
                        .and_then(|u| u.host_str().map(str::to_string))
                        .unwrap_or_default();
                    let scheme_ok = parsed
                        .as_ref()
                        .map(|u| {
                            u.scheme().eq_ignore_ascii_case("https")
                                || (u.scheme().eq_ignore_ascii_case("http")
                                    && brex_core::security::UrlClassifier::is_local_host(&host))
                        })
                        .unwrap_or(false);
                    (g.settings.offer_to_save_passwords, host, !is_priv && scheme_ok)
                };
                if save_allowed && is_secure_tab && !tab_host.is_empty() {
                    if let (Some(host), Some(user), Some(pass)) = (
                        msg.get("host").and_then(|v| v.as_str()),
                        msg.get("username").and_then(|v| v.as_str()),
                        msg.get("password").and_then(|v| v.as_str()),
                    ) {
                        // Bind credential host strictly to active HTTPS/local page host to stop cross-origin overwrite
                        let host_matches = host.eq_ignore_ascii_case(&tab_host);
                        let never = self
                            .inner
                            .read()
                            .unwrap()
                            .settings
                            .never_save_password_sites
                            .iter()
                            .any(|h| h.eq_ignore_ascii_case(&tab_host));
                        if host_matches && !never && !pass.is_empty() {
                            self.vault.save_or_update_credential(&tab_host, user, pass);
                            self.inner.write().unwrap().transient_toast =
                                Some(format!("Saved password for {tab_host}"));
                            self.emit(HostCommand::SyncChromeUi);
                        }
                    }
                }
            }
            "screenshot_region" => {
                let is_active = {
                    let g = self.inner.read().unwrap();
                    g.active_tab_id == Some(source_tab_id)
                        && g.snapshot
                            .tabs
                            .iter()
                            .any(|t| t.id == source_tab_id && Self::is_live_web_url(&t.url))
                };
                if !is_active {
                    return;
                }
                let Some(clip) = parse_screenshot_region_clip(&msg) else {
                    return;
                };
                let this = Arc::clone(self);
                if let Ok(handle) = tokio::runtime::Handle::try_current() {
                    handle.spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
                        this.emit(HostCommand::CapturePageScreenshot {
                            tab_id: source_tab_id,
                            mode: brex_ipc::CaptureMode::Area,
                            clip: Some(clip),
                        });
                    });
                } else {
                    self.emit(HostCommand::CapturePageScreenshot {
                        tab_id: source_tab_id,
                        mode: brex_ipc::CaptureMode::Area,
                        clip: Some(clip),
                    });
                }
            }
            "media_detected" => {
                let items = msg
                    .get("items")
                    .and_then(|v| v.as_array())
                    .map(|arr| parse_detected_media_items(arr))
                    .unwrap_or_default();
                let should_sync = {
                    let mut g = self.inner.write().unwrap();
                    let changed = g.tab_detected_media.get(&source_tab_id) != Some(&items);
                    if changed {
                        if items.is_empty() {
                            g.tab_detected_media.remove(&source_tab_id);
                        } else {
                            g.tab_detected_media.insert(source_tab_id, items);
                        }
                    }
                    changed && g.active_tab_id == Some(source_tab_id)
                };
                if should_sync {
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            _ => {}
        }
    }

    fn apply_download_action(&self, msg: &Value, action: DownloadControlAction) {
        let Some(id) = msg
            .get("id")
            .and_then(|v| v.as_str())
            .and_then(|s| Uuid::parse_str(s).ok())
        else {
            return;
        };
        let mut updated = false;
        {
            let mut g = self.inner.write().unwrap();
            if let Some(d) = g.snapshot.downloads.iter_mut().find(|d| d.id == id) {
                match action {
                    DownloadControlAction::Cancel => {
                        if matches!(
                            d.state,
                            DownloadState::Downloading
                                | DownloadState::Pausing
                                | DownloadState::Paused
                                | DownloadState::Resuming
                                | DownloadState::Stalled
                        ) {
                            d.state = DownloadState::Cancelled;
                            g.transient_toast = Some("Download cancelled.".into());
                            if let Some(flag) = self.media_cancel_flags.lock().unwrap().get(&id) {
                                flag.store(true, Ordering::SeqCst);
                            }
                            updated = true;
                        }
                    }
                    DownloadControlAction::Pause => {
                        if matches!(d.state, DownloadState::Downloading | DownloadState::Resuming) {
                            d.state = DownloadState::Paused;
                            updated = true;
                        }
                    }
                    DownloadControlAction::Resume => {
                        if matches!(d.state, DownloadState::Paused | DownloadState::Pausing) {
                            d.state = DownloadState::Resuming;
                            updated = true;
                        }
                    }
                }
            }
        }
        if updated {
            self.emit(HostCommand::ControlDownload {
                download_id: id,
                action,
            });
            self.persist_snapshot();
            self.emit(HostCommand::SyncChromeUi);
        }
    }

    pub fn handle_webview_message(self: &Arc<Self>, raw: &str, source_tab_id: Option<Uuid>) {
        let Ok(msg) = serde_json::from_str::<Value>(raw) else {
            return;
        };
        let msg_type = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match msg_type {
            // Messages from Chrome Shell UI:
            "ui_ready" => {
                let startup_tabs: Vec<(Uuid, Uuid, Uuid, String, bool)> = {
                    let mut g = self.inner.write().unwrap();
                    let pid = g.active_profile_id;
                    let active_id = g.active_tab_id.or_else(|| {
                        let sid = g.active_space_id;
                        g.snapshot
                            .tabs
                            .iter()
                            .find(|t| t.space_id == sid)
                            .map(|t| t.id)
                    });
                    let split_id = active_id.and_then(|aid| {
                        g.snapshot
                            .tabs
                            .iter()
                            .find(|t| t.id == aid)
                            .and_then(|t| t.split_id)
                    });
                    let mut loads = Vec::new();
                    for t in &mut g.snapshot.tabs {
                        let is_target = Some(t.id) == active_id
                            || (split_id.is_some() && t.split_id == split_id);
                        let trimmed = t.url.trim();
                        if is_target && !trimmed.is_empty() && !trimmed.starts_with("brex://newtab")
                        {
                            t.is_sleeping = false;
                            loads.push((t.id, t.space_id, pid, t.url.clone(), t.is_private));
                        }
                    }
                    loads
                };
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
                for (tab_id, space_id, profile_id, url, is_private) in startup_tabs {
                    self.emit(HostCommand::EnsureTabLoaded {
                        tab_id,
                        space_id,
                        profile_id,
                        url,
                        is_private,
                        reload_from_origin: false,
                    });
                }
            }
            "set_layout_geometry" => {
                let mut g = self.inner.write().unwrap();
                if let Some(sr) = msg.get("stage").and_then(|v| serde_json::from_value::<RectSpec>(v.clone()).ok()) {
                    g.stage_rect = sr;
                }
                if let Some(obj) = msg.get("panes").and_then(|v| v.as_object()) {
                    g.pane_rects.clear();
                    for (k, v) in obj {
                        if let (Ok(id), Ok(r)) = (Uuid::parse_str(k), serde_json::from_value::<RectSpec>(v.clone())) {
                            g.pane_rects.insert(id, r);
                        }
                    }
                }
                if let Some(dt_obj) = msg.get("devtools") {
                    if dt_obj.is_null() {
                        g.devtools_rect = None;
                    } else if let (Some(tid), Some(rect)) = (
                        dt_obj
                            .get("tabId")
                            .and_then(|v| v.as_str())
                            .and_then(|s| Uuid::parse_str(s).ok()),
                        dt_obj
                            .get("rect")
                            .and_then(|v| serde_json::from_value::<RectSpec>(v.clone()).ok()),
                    ) {
                        g.devtools_rect = Some((tid, rect));
                    }
                }
                if let Some(arr) = msg.get("cutouts").and_then(|v| v.as_array()) {
                    g.shell_cutouts = arr
                        .iter()
                        .filter_map(|v| serde_json::from_value::<RectSpec>(v.clone()).ok())
                        .collect();
                } else {
                    g.shell_cutouts.clear();
                }
                g.modal_hides_tabs = msg.get("modalOpen").and_then(|v| v.as_bool()).unwrap_or(false);
                if g.modal_hides_tabs && g.modal_open.is_none() {
                    g.modal_open = Some("ui".to_string());
                } else if !g.modal_hides_tabs && g.peek_url.is_none() {
                    g.modal_open = None;
                    g.live_preview_data_url = None;
                }
                drop(g);
                self.emit_layout_sync();
            }
            "navigate" => {
                {
                    let mut g = self.inner.write().unwrap();
                    g.modal_hides_tabs = false;
                    g.modal_open = None;
                    g.peek_url = None;
                    g.peek_title.clear();
                }
                let q = msg.get("input").and_then(|v| v.as_str()).unwrap_or("");
                let mut new_tab = msg.get("newTab").and_then(|v| v.as_bool()).unwrap_or(false);
                let priv_flag = msg.get("private").and_then(|v| v.as_bool()).unwrap_or(false);
                let shift = msg.get("shift").and_then(|v| v.as_bool()).unwrap_or(false);
                let mut space_id = msg
                    .get("spaceId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                if let Some(target_tid) = msg
                    .get("targetTabId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                {
                    let mut g = self.inner.write().unwrap();
                    if let Some(tab_sp) = g.snapshot.tabs.iter().find(|t| t.id == target_tid).map(|t| t.space_id) {
                        g.active_tab_id = Some(target_tid);
                        if space_id.is_none() {
                            space_id = Some(tab_sp);
                        }
                        if let Some(split_id) = g.snapshot.tabs.iter().find(|t| t.id == target_tid).and_then(|t| t.split_id) {
                            if let Some(sp) = g.snapshot.splits.iter_mut().find(|s| s.id == split_id) {
                                sp.focused_tab_id = Some(target_tid);
                            }
                        }
                        new_tab = false;
                    }
                }
                let tid = self.open_or_navigate_tab(q, new_tab, priv_flag, shift, space_id);
                let navigated_url = self
                    .inner
                    .read()
                    .unwrap()
                    .snapshot
                    .tabs
                    .iter()
                    .find(|t| t.id == tid)
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                self.sync_pdf_ai_context_if_needed(tid, &navigated_url);
            }
            "omnibox_query" => {
                let q = msg.get("query").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let req_id = msg.get("requestId").and_then(|v| v.as_u64()).unwrap_or(0);
                // Immediately deliver instant local suggestions (tabs, pins, bookmarks, history, commands)
                let instant = self.resolve_omnibox(&q, None);
                self.emit(HostCommand::DeliverOmniboxResults {
                    request_id: req_id,
                    results: instant,
                });

                let this = Arc::clone(self);
                let (engine_suggest, engine, custom) = {
                    let g = self.inner.read().unwrap();
                    (
                        g.settings.engine_suggests,
                        g.settings.search_engine,
                        g.settings.custom_suggest_template.clone(),
                    )
                };
                if engine_suggest && !q.trim().is_empty() {
                    tokio::spawn(async move {
                        let net_sug = this.suggester.suggest(engine, &q, Some(&custom)).await;
                        if !net_sug.is_empty() {
                            let list = this.resolve_omnibox(&q, Some(net_sug));
                            this.emit(HostCommand::DeliverOmniboxResults {
                                request_id: req_id,
                                results: list,
                            });
                        }
                    });
                }
            }
            "download_open" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let path = self
                        .inner
                        .read()
                        .unwrap()
                        .snapshot
                        .downloads
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| d.destination_path.clone());
                    if let Some(p) = path {
                        let pb = std::path::Path::new(&p);
                        if pb.exists() {
                            if Self::can_open_in_browser(pb) {
                                self.open_local_path(pb, true);
                            } else {
                                super::scripts::open_in_file_manager(pb, false);
                            }
                        }
                    }
                }
            }
            "download_open_external" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let path = self
                        .inner
                        .read()
                        .unwrap()
                        .snapshot
                        .downloads
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| d.destination_path.clone());
                    if let Some(p) = path {
                        let pb = std::path::Path::new(&p);
                        if pb.exists() {
                            super::scripts::open_in_file_manager(pb, false);
                        }
                    }
                }
            }
            "download_reveal" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let path = self
                        .inner
                        .read()
                        .unwrap()
                        .snapshot
                        .downloads
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| d.destination_path.clone());
                    if let Some(p) = path {
                        super::scripts::open_in_file_manager(std::path::Path::new(&p), true);
                    }
                }
            }
            "download_clear" => {
                self.inner.write().unwrap().snapshot.downloads.retain(|d| {
                    matches!(
                        d.state,
                        DownloadState::Downloading
                            | DownloadState::Pausing
                            | DownloadState::Paused
                            | DownloadState::Resuming
                    )
                });
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "download_cancel" => self.apply_download_action(&msg, DownloadControlAction::Cancel),
            "download_pause" => self.apply_download_action(&msg, DownloadControlAction::Pause),
            "download_resume" => self.apply_download_action(&msg, DownloadControlAction::Resume),
            "download_remove" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let was_active = {
                        let mut g = self.inner.write().unwrap();
                        let active = g
                            .snapshot
                            .downloads
                            .iter()
                            .find(|d| d.id == id)
                            .map(|d| {
                                matches!(
                                    d.state,
                                    DownloadState::Downloading
                                        | DownloadState::Pausing
                                        | DownloadState::Paused
                                        | DownloadState::Resuming
                                )
                            })
                            .unwrap_or(false);
                        g.snapshot.downloads.retain(|d| d.id != id);
                        active
                    };
                    if was_active {
                        self.emit(HostCommand::ControlDownload {
                            download_id: id,
                            action: DownloadControlAction::Cancel,
                        });
                    }
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "select_tab" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.select_tab(id);
                    if msg.get("focusContent").and_then(|v| v.as_bool()).unwrap_or(false) {
                        let is_live = self
                            .inner
                            .read()
                            .unwrap()
                            .snapshot
                            .tabs
                            .iter()
                            .find(|t| t.id == id)
                            .map(|t| Self::is_live_web_url(&t.url))
                            .unwrap_or(false);
                        if is_live {
                            self.emit(HostCommand::FocusTab { tab_id: id });
                        }
                    }
                }
            }
            "space_play_pause" => {
                let (live_tid, is_active) = {
                    let g = self.inner.read().unwrap();
                    let active_live = g.active_tab_id.filter(|aid| {
                        g.snapshot
                            .tabs
                            .iter()
                            .find(|t| t.id == *aid)
                            .map(|t| Self::is_live_web_url(&t.url))
                            .unwrap_or(false)
                    });
                    if let Some(aid) = active_live {
                        (Some(aid), true)
                    } else {
                        let media_live = g.media_tab_id.filter(|mid| {
                            g.snapshot
                                .tabs
                                .iter()
                                .find(|t| t.id == *mid)
                                .map(|t| Self::is_live_web_url(&t.url))
                                .unwrap_or(false)
                        });
                        (media_live, false)
                    }
                };
                if let Some(tid) = live_tid {
                    {
                        let mut g = self.inner.write().unwrap();
                        if g.snapshot.tabs.iter().any(|t| t.id == tid && t.is_playing_audio) || g.media_tab_id == Some(tid) {
                            g.media_tab_id = Some(tid);
                        }
                    }
                    self.emit(HostCommand::ExecuteTabScript {
                        tab_id: tid,
                        script: "try{if(!window.__searchTogglePrimaryVideo?.()){const v=document.querySelector('video,audio');if(v){v.paused?v.play().catch(()=>{}):v.pause();}}}catch{}".to_string(),
                    });
                    if is_active {
                        self.emit(HostCommand::FocusTab { tab_id: tid });
                    }
                }
            }
            "media_control" => {
                let action = msg.get("action").and_then(|v| v.as_str()).unwrap_or("");
                let tid = msg
                    .get("tabId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .or_else(|| self.inner.read().unwrap().media_tab_id);
                if let Some(id) = tid {
                    match action {
                        "focus" => {
                            let target_space = self
                                .inner
                                .read()
                                .unwrap()
                                .snapshot
                                .tabs
                                .iter()
                                .find(|t| t.id == id)
                                .map(|t| t.space_id);
                            if let Some(sid) = target_space {
                                self.inner.write().unwrap().active_space_id = sid;
                            }
                            self.select_tab(id);
                            self.emit(HostCommand::FocusTab { tab_id: id });
                        }
                        "mute" => {
                            let muted = {
                                let mut g = self.inner.write().unwrap();
                                if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == id) {
                                    t.is_muted = !t.is_muted;
                                    t.is_muted
                                } else {
                                    false
                                }
                            };
                            self.emit(HostCommand::SetTabMuted { tab_id: id, muted });
                            self.emit(HostCommand::SyncChromeUi);
                        }
                        "toggle" => {
                            {
                                let mut g = self.inner.write().unwrap();
                                g.media_tab_id = Some(id);
                                if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == id) {
                                    t.is_playing_audio = !t.is_playing_audio;
                                    g.media_paused = !t.is_playing_audio;
                                }
                            }
                            self.emit(HostCommand::ExecuteTabScript {
                                tab_id: id,
                                script: "window.__searchMediaControl?.('toggle')".to_string(),
                            });
                            self.emit(HostCommand::SyncChromeUi);
                        }
                        "prev" => {
                            self.emit(HostCommand::ExecuteTabScript {
                                tab_id: id,
                                script: "window.__searchMediaControl?.('prev')".to_string(),
                            });
                        }
                        "next" => {
                            self.emit(HostCommand::ExecuteTabScript {
                                tab_id: id,
                                script: "window.__searchMediaControl?.('next')".to_string(),
                            });
                        }
                        "dismiss" => {
                            let mut g = self.inner.write().unwrap();
                            if g.media_tab_id == Some(id) {
                                g.media_tab_id = None;
                                g.media_paused = false;
                            }
                            drop(g);
                            self.emit(HostCommand::SyncChromeUi);
                        }
                        _ => {}
                    }
                }
            }
            "pane_nav" => {
                if let (Some(id), Some(action)) = (
                    msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()),
                    msg.get("action").and_then(|v| v.as_str()),
                ) {
                    self.select_tab(id);
                    match action {
                        "back" => self.emit(HostCommand::TabGoBack { tab_id: id }),
                        "forward" => self.emit(HostCommand::TabGoForward { tab_id: id }),
                        "reload" => self.emit(HostCommand::TabReload {
                            tab_id: id,
                            ignore_cache: false,
                        }),
                        "stop" => self.emit(HostCommand::StopTabLoading { tab_id: id }),
                        _ => {}
                    }
                }
            }
            "new_tab" => {
                let priv_flag = msg.get("private").and_then(|v| v.as_bool()).unwrap_or(false);
                let u = msg.get("url").and_then(|v| v.as_str()).unwrap_or("");
                if u.is_empty() && !priv_flag && self.inner.read().unwrap().settings.new_tab_opens_omnibox {
                    self.emit(HostCommand::PushChromeJson(json!({
                        "type": "ui_action",
                        "action": "open_omnibox",
                        "newTab": true,
                    })));
                } else {
                    self.open_or_navigate_tab(u, true, priv_flag, false, None);
                }
            }
            "close_tab" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.close_tab(id);
                }
            }
            "unload_pinned_tab" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.unload_pinned_tab(id);
                }
            }
            "pin_tab" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let is_row = msg.get("asRow").and_then(|v| v.as_bool());
                    let mut g = self.inner.write().unwrap();
                    let pins_as_rows = g.settings.pins_as_rows;
                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == id) {
                        t.is_pinned = !t.is_pinned;
                        if t.is_pinned {
                            if t.pin_home_url.is_none() && !t.url.is_empty() {
                                t.pin_home_url = Some(t.url.clone());
                            }
                            if let Some(r) = is_row {
                                t.is_pin_row = r;
                            } else {
                                t.is_pin_row = pins_as_rows;
                            }
                        } else {
                            t.pin_folder_id = None;
                        }
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "toggle_pin_row" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == id) {
                        if t.is_pinned {
                            t.is_pin_row = !t.is_pin_row;
                        } else {
                            t.is_pinned = true;
                            t.is_pin_row = true;
                        }
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "add_favorite_tile" => {
                let raw_u = msg.get("url").and_then(|v| v.as_str()).unwrap_or("").trim();
                if let Some(u) = UrlClassifier::try_normalize_navigable_url(raw_u, true) {
                    let title = msg
                        .get("title")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| {
                            url::Url::parse(&u)
                                .ok()
                                .and_then(|p| p.host_str().map(|h| h.trim_start_matches("www.").to_string()))
                                .unwrap_or_else(|| u.clone())
                        });
                    let mut g = self.inner.write().unwrap();
                    let sid = g.active_space_id;
                    let mut t = TabItem::new(sid, u);
                    t.title = title.clone();
                    t.custom_name = Some(title);
                    t.pin_home_url = Some(t.url.clone());
                    t.is_pinned = true;
                    t.is_pin_row = false;
                    t.is_sleeping = true;
                    g.snapshot.tabs.push(t);
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "load_demo_workspace" => {
                let mut g = self.inner.write().unwrap();
                let sid = g.active_space_id;
                let favs = [
                    ("Gmail", "https://mail.google.com"),
                    ("Calendar", "https://calendar.google.com"),
                    ("Notion", "https://www.notion.so"),
                    ("Figma", "https://www.figma.com"),
                    ("Reddit", "https://www.reddit.com"),
                    ("NYTimes", "https://www.nytimes.com"),
                ];
                for (name, url) in favs {
                    if !g.snapshot.tabs.iter().any(|t| t.space_id == sid && t.url == url) {
                        let mut t = TabItem::new(sid, url);
                        t.title = name.to_string();
                        t.custom_name = Some(name.to_string());
                        t.pin_home_url = Some(t.url.clone());
                        t.is_pinned = true;
                        t.is_pin_row = false;
                        t.is_sleeping = true;
                        g.snapshot.tabs.push(t);
                    }
                }
                if !g.snapshot.tabs.iter().any(|t| t.space_id == sid && t.url == "https://open.spotify.com") {
                    let mut sp_row = TabItem::new(sid, "https://open.spotify.com");
                    sp_row.title = "Spotify".to_string();
                    sp_row.custom_name = Some("Spotify".to_string());
                    sp_row.is_pinned = true;
                    sp_row.is_pin_row = true;
                    g.snapshot.tabs.push(sp_row);
                }
                if !g.snapshot.pin_folders.iter().any(|f| f.space_id == sid && f.name == "Read Later") {
                    let mut pf = PinFolder::new(sid, "Read Later");
                    pf.collapsed = false;
                    let fid = pf.id;
                    g.snapshot.pin_folders.push(pf);
                    for (t_title, t_url) in [
                        ("Hacker News", "https://news.ycombinator.com"),
                        ("Rust Programming Language", "https://www.rust-lang.org"),
                    ] {
                        let mut saved = TabItem::new(sid, t_url);
                        saved.title = t_title.to_string();
                        saved.is_pinned = true;
                        saved.pin_folder_id = Some(fid);
                        g.snapshot.tabs.push(saved);
                    }
                }
                // Prune any empty duplicate groups (e.g. legacy empty "Road Trip 0" entries)
                let occupied_groups: std::collections::HashSet<Uuid> =
                    g.snapshot.tabs.iter().filter_map(|t| t.group_id).collect();
                let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
                g.snapshot.tab_groups.retain(|gr| {
                    let key = format!("{}:{}", gr.space_id.map(|s| s.to_string()).unwrap_or_default(), gr.name.to_ascii_lowercase());
                    if occupied_groups.contains(&gr.id) {
                        seen_names.insert(key);
                        true
                    } else {
                        seen_names.insert(key)
                    }
                });
                if !g.snapshot.tab_groups.iter().any(|gr| gr.name == "Road Trip" && (gr.space_id == Some(sid) || gr.space_id.is_none())) {
                    let mut grp = TabGroup::new("Road Trip");
                    grp.colour_hex = "#6366F1".to_string();
                    grp.space_id = Some(sid);
                    let gid = grp.id;
                    g.snapshot.tab_groups.push(grp);
                    for (title, url) in [
                        ("Adventure Journal #36", "https://www.adventure-journal.com"),
                        ("Airbnb San Diego, CA", "https://www.airbnb.com"),
                        ("Midcentury Home with Pool", "https://www.airbnb.com/rooms/demo"),
                    ] {
                        let mut t = TabItem::new(sid, url);
                        t.title = title.to_string();
                        t.group_id = Some(gid);
                        g.snapshot.tabs.push(t);
                    }
                }
                g.transient_toast = Some("Demo workspace items loaded into sidebar".to_string());
                drop(g);
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "mute_tab" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let muted = {
                        let mut g = self.inner.write().unwrap();
                        if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == id) {
                            t.is_muted = !t.is_muted;
                            t.is_muted
                        } else {
                            false
                        }
                    };
                    self.emit(HostCommand::SetTabMuted { tab_id: id, muted });
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "rename_tab" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let mut g = self.inner.write().unwrap();
                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == id) {
                        t.custom_name = if name.is_empty() { None } else { Some(name) };
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "duplicate_tab" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let u = self
                        .inner
                        .read()
                        .unwrap()
                        .snapshot
                        .tabs
                        .iter()
                        .find(|t| t.id == id)
                        .map(|t| (t.url.clone(), t.is_private, t.space_id));
                    if let Some((url, p, s)) = u {
                        self.open_or_navigate_tab(&url, true, p, false, Some(s));
                    }
                }
            }
            "sleep_tab" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.sleep_tab_by_id(id);
                }
            }
            "wake_tab" => {
                if let Some(id) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.select_tab(id);
                }
            }
            "select_space" | "switch_space" => {
                if let Some(id) = msg.get("spaceId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut g = self.inner.write().unwrap();
                    if g.snapshot.spaces.iter().any(|s| s.id == id) {
                        let prev = g.active_space_id;
                        if prev != id {
                            let cur_ai = std::mem::take(&mut g.ai_messages);
                            g.space_ai_messages.insert(prev, cur_ai);
                            g.ai_messages = g.space_ai_messages.get(&id).cloned().unwrap_or_default();
                        }
                        g.active_space_id = id;
                        if let Some(sp) = g.snapshot.spaces.iter().find(|s| s.id == id) {
                            g.active_profile_id = sp.profile_id;
                        }
                        let cur_in_space = g
                            .active_tab_id
                            .and_then(|aid| g.snapshot.tabs.iter().find(|t| t.id == aid && t.space_id == id))
                            .map(|t| t.id);
                        if cur_in_space.is_none() {
                            let recent_in_space = g
                                .recent_tab_history
                                .iter()
                                .copied()
                                .find(|tid| g.snapshot.tabs.iter().any(|t| t.id == *tid && t.space_id == id));
                            let existing = recent_in_space
                                .or_else(|| g.snapshot.tabs.iter().find(|t| t.space_id == id).map(|t| t.id));
                            g.active_tab_id = existing.or_else(|| {
                                let fresh = TabItem::new(id, "");
                                let fid = fresh.id;
                                g.snapshot.tabs.push(fresh);
                                Some(fid)
                            });
                        }
                        let aid = g.active_tab_id;
                        drop(g);
                        if let Some(tid) = aid {
                            self.select_tab(tid);
                        } else {
                            self.emit_layout_sync();
                            self.emit(HostCommand::SyncChromeUi);
                        }
                    }
                }
            }
            "swipe_space" => {
                let dir = msg.get("direction").and_then(|v| v.as_i64()).unwrap_or(1);
                let target = {
                    let g = self.inner.read().unwrap();
                    if g.snapshot.spaces.len() < 2 {
                        None
                    } else {
                        let idx = g.snapshot.spaces.iter().position(|s| s.id == g.active_space_id).unwrap_or(0) as isize;
                        let len = g.snapshot.spaces.len() as isize;
                        let next_idx = (idx + if dir < 0 { -1 } else { 1 }).rem_euclid(len) as usize;
                        Some(g.snapshot.spaces[next_idx].id)
                    }
                };
                if let Some(id) = target {
                    self.handle_webview_message(&json!({ "type": "select_space", "spaceId": id.to_string() }).to_string(), None);
                }
            }
            "create_space" => {
                let name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("Space");
                let colour = msg.get("colourHex").and_then(|v| v.as_str()).unwrap_or("#DCE8F5");
                let shares = msg.get("sharesSignIns").and_then(|v| v.as_bool()).unwrap_or(true);
                let mut g = self.inner.write().unwrap();
                let mut sp = Space::new(g.active_profile_id, name);
                sp.colour_hex = colour.to_string();
                sp.shares_sign_ins = shares;
                let sid = sp.id;
                g.snapshot.spaces.push(sp);
                let tab = TabItem::new(sid, "");
                let tid = tab.id;
                g.snapshot.tabs.push(tab);
                g.active_space_id = sid;
                g.active_tab_id = Some(tid);
                drop(g);
                self.persist_snapshot();
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
            }
            "update_space" => {
                if let Some(sid) = msg.get("spaceId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(sp) = g.snapshot.spaces.iter_mut().find(|s| s.id == sid) {
                        if let Some(n) = msg.get("name").and_then(|v| v.as_str()) {
                            sp.name = n.to_string();
                        }
                        if let Some(c) = msg.get("colourHex").and_then(|v| v.as_str()) {
                            sp.colour_hex = c.to_string();
                        }
                        if let Some(st) = msg.get("strength").and_then(|v| serde_json::from_value::<SpaceStrength>(v.clone()).ok()) {
                            sp.strength = st;
                        }
                        if let Some(lvl) = msg.get("contrastLevel").and_then(|v| v.as_u64()) {
                            let clamped = (lvl as u8).min(11);
                            sp.contrast_level = clamped;
                            sp.strength = if clamped <= 3 {
                                SpaceStrength::Subtle
                            } else if clamped <= 7 {
                                SpaceStrength::Rich
                            } else {
                                SpaceStrength::Vivid
                            };
                        }
                        if let Some(ht_val) = msg.get("homeTheme") {
                            if ht_val.is_null() || ht_val.as_str() == Some("") {
                                sp.home_theme = None;
                            } else if let Ok(ht) = serde_json::from_value::<HomeThemeKind>(ht_val.clone()) {
                                sp.home_theme = Some(ht);
                            }
                        }
                        if let Some(sh) = msg.get("sharesSignIns").and_then(|v| v.as_bool()) {
                            sp.shares_sign_ins = sh;
                        }
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "create_profile" => {
                let name = msg
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("New Profile")
                    .trim();
                if !name.is_empty() {
                    self.persist_all();
                    let new_prof = Profile {
                        id: Uuid::new_v4(),
                        name: name.to_string(),
                        home_bookmark_folder: None,
                    };
                    let mut seed_snap = self.data_manager.load_profile_snapshot(new_prof.id);
                    if seed_snap.spaces.is_empty() {
                        seed_snap.spaces.push(Space::new(new_prof.id, "Personal"));
                    }
                    let seed_space_id = seed_snap.spaces[0].id;
                    self.data_manager.save_profile_snapshot(new_prof.id, &seed_snap);

                    let old_tabs: Vec<Uuid>;
                    {
                        let mut g = self.inner.write().unwrap();
                        old_tabs = g.snapshot.tabs.iter().map(|t| t.id).collect();
                        g.profiles.push(new_prof.clone());
                        g.active_profile_id = new_prof.id;
                        g.snapshot = seed_snap;
                        g.active_space_id = seed_space_id;
                        g.active_tab_id = None;
                        g.clear_ephemeral_profile_state();
                        g.transient_toast = Some(format!("Switched to profile '{}'", new_prof.name));
                    }
                    for tid in old_tabs {
                        self.emit(HostCommand::CloseTabWebView { tab_id: tid });
                    }
                    self.persist_all();
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "switch_profile" => {
                if let Some(pid) = msg
                    .get("profileId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                {
                    let already = self.inner.read().unwrap().active_profile_id == pid;
                    let exists = self.inner.read().unwrap().profiles.iter().any(|p| p.id == pid);
                    if exists && !already {
                        self.persist_all();
                        let next_snap = self.data_manager.load_profile_snapshot(pid);
                        let next_space = next_snap
                            .spaces
                            .first()
                            .map(|s| s.id)
                            .unwrap_or_else(Uuid::new_v4);
                        let next_active_tab = next_snap
                            .tabs
                            .iter()
                            .find(|t| t.space_id == next_space)
                            .or_else(|| next_snap.tabs.first())
                            .map(|t| t.id);
                        let next_tab_load = next_active_tab.and_then(|aid| {
                            next_snap.tabs.iter().find(|t| t.id == aid).cloned()
                        });

                        let old_tabs: Vec<Uuid>;
                        {
                            let mut g = self.inner.write().unwrap();
                            old_tabs = g.snapshot.tabs.iter().map(|t| t.id).collect();
                            g.active_profile_id = pid;
                            g.snapshot = next_snap;
                            g.active_space_id = next_space;
                            g.active_tab_id = next_active_tab;
                            g.clear_ephemeral_profile_state();
                            let pname = g
                                .profiles
                                .iter()
                                .find(|p| p.id == pid)
                                .map(|p| p.name.clone())
                                .unwrap_or_else(|| "Profile".into());
                            g.transient_toast = Some(format!("Profile: {pname}"));
                        }
                        for tid in old_tabs {
                            self.emit(HostCommand::CloseTabWebView { tab_id: tid });
                        }
                        if let Some(t) = next_tab_load {
                            if Self::is_live_web_url(&t.url) && !t.is_sleeping {
                                self.emit(HostCommand::EnsureTabLoaded {
                                    tab_id: t.id,
                                    space_id: t.space_id,
                                    profile_id: pid,
                                    url: t.url,
                                    is_private: t.is_private,
                                    reload_from_origin: false,
                                });
                            }
                        }
                        self.emit_layout_sync();
                        self.emit(HostCommand::SyncChromeUi);
                    }
                }
            }
            "delete_profile" => {
                if let Some(pid) = msg
                    .get("profileId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                {
                    let (can_del, was_active, fallback_pid) = {
                        let g = self.inner.read().unwrap();
                        let len = g.profiles.len();
                        let was_act = g.active_profile_id == pid;
                        let fb = g.profiles.iter().find(|p| p.id != pid).map(|p| p.id);
                        (len > 1 && g.profiles.iter().any(|p| p.id == pid), was_act, fb)
                    };
                    if can_del {
                        if was_active {
                            if let Some(fb) = fallback_pid {
                                self.handle_webview_message(
                                    &json!({ "type": "switch_profile", "profileId": fb.to_string() }).to_string(),
                                    None,
                                );
                            }
                        }
                        self.inner.write().unwrap().profiles.retain(|p| p.id != pid);
                        self.data_manager.delete_profile_data(pid);
                        self.persist_all();
                        self.emit(HostCommand::SyncChromeUi);
                    }
                }
            }
            "delete_space" => {
                if let Some(sid) = msg.get("spaceId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut closed = Vec::new();
                    {
                        let mut g = self.inner.write().unwrap();
                        if g.snapshot.spaces.len() <= 1 {
                            return;
                        }
                        g.snapshot.spaces.retain(|s| s.id != sid);
                        for t in g.snapshot.tabs.iter().filter(|t| t.space_id == sid) {
                            closed.push(t.id);
                        }
                        g.snapshot.tabs.retain(|t| t.space_id != sid);
                        g.snapshot.pin_folders.retain(|f| f.space_id != sid);
                        let fallback_space = g.snapshot.spaces[0].id;
                        g.active_space_id = fallback_space;
                        g.active_tab_id = g
                            .snapshot
                            .tabs
                            .iter()
                            .find(|t| t.space_id == fallback_space)
                            .map(|t| t.id);
                    }
                    for id in closed {
                        self.vault.add_tombstone("tab", &id.to_string());
                        self.emit(HostCommand::CloseTabWebView { tab_id: id });
                    }
                    self.vault.add_tombstone("space", &sid.to_string());
                    self.persist_snapshot();
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "create_group" => {
                let raw_name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
                let colour = msg.get("colourHex").and_then(|v| v.as_str()).unwrap_or("#6366F1");
                let parent_id = msg.get("parentId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok());
                let tab_ids: Vec<Uuid> = msg
                    .get("tabIds")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().and_then(|s| Uuid::parse_str(s).ok()))
                            .collect()
                    })
                    .unwrap_or_default();
                let mut g = self.inner.write().unwrap();
                let resolved_name = if raw_name.is_empty() || raw_name.eq_ignore_ascii_case("New Group") {
                    let mut n = 1usize;
                    loop {
                        let cand = format!("Group {n}");
                        if !g.snapshot.tab_groups.iter().any(|gr| {
                            gr.space_id == Some(g.active_space_id)
                                && gr.name.eq_ignore_ascii_case(&cand)
                        }) {
                            break cand;
                        }
                        n += 1;
                    }
                } else {
                    raw_name.to_string()
                };
                let mut grp = TabGroup::new(&resolved_name);
                grp.colour_hex = colour.to_string();
                grp.parent_id = parent_id;
                grp.space_id = Some(g.active_space_id);
                let gid = grp.id;
                g.snapshot.tab_groups.push(grp);
                for t in &mut g.snapshot.tabs {
                    if tab_ids.contains(&t.id) {
                        t.group_id = Some(gid);
                        t.is_pinned = false;
                        t.is_pin_row = false;
                        t.pin_folder_id = None;
                    }
                }
                drop(g);
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "rename_group" => {
                if let Some(gid) = msg.get("groupId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let next_name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
                    if !next_name.is_empty() {
                        let mut g = self.inner.write().unwrap();
                        if let Some(grp) = g.snapshot.tab_groups.iter_mut().find(|gr| gr.id == gid) {
                            grp.name = next_name.chars().take(64).collect();
                        }
                        drop(g);
                        self.persist_snapshot();
                        self.emit(HostCommand::SyncChromeUi);
                    }
                }
            }
            "new_tab_in_group" => {
                if let Some(gid) = msg.get("groupId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let url = msg
                        .get("url")
                        .and_then(|v| v.as_str())
                        .and_then(Self::validate_http_page_url)
                        .unwrap_or_default();
                    let (new_id, sid, pid) = {
                        let mut g = self.inner.write().unwrap();
                        let pid = g.active_profile_id;
                        let sid = g
                            .snapshot
                            .tab_groups
                            .iter()
                            .find(|gr| gr.id == gid)
                            .and_then(|gr| gr.space_id)
                            .unwrap_or(g.active_space_id);
                        if let Some(grp) = g.snapshot.tab_groups.iter_mut().find(|gr| gr.id == gid) {
                            grp.collapsed = false;
                        }
                        let mut tab = TabItem::new(sid, &url);
                        tab.group_id = Some(gid);
                        let id = tab.id;
                        g.snapshot.tabs.push(tab);
                        g.active_tab_id = Some(id);
                        g.active_space_id = sid;
                        g.modal_open = None;
                        Self::touch_recent(&mut g.recent_tab_history, id);
                        (id, sid, pid)
                    };
                    if Self::is_live_web_url(&url) {
                        self.emit(HostCommand::EnsureTabLoaded {
                            tab_id: new_id,
                            space_id: sid,
                            profile_id: pid,
                            url,
                            is_private: false,
                            reload_from_origin: false,
                        });
                    }
                    self.persist_snapshot();
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "nest_group" => {
                if let Some(gid) = msg.get("groupId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let parent_id = msg.get("parentId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok());
                    let mut g = self.inner.write().unwrap();
                    // Guard against cycle: ensure target parent is not `gid` or descendant of `gid`
                    let mut valid = parent_id != Some(gid);
                    let mut cur = parent_id;
                    let mut hops = 0;
                    while let Some(cid) = cur {
                        if !valid || hops > 32 {
                            valid = false;
                            break;
                        }
                        if cid == gid {
                            valid = false;
                            break;
                        }
                        cur = g.snapshot.tab_groups.iter().find(|gr| gr.id == cid).and_then(|gr| gr.parent_id);
                        hops += 1;
                    }
                    if valid {
                        if let Some(grp) = g.snapshot.tab_groups.iter_mut().find(|gr| gr.id == gid) {
                            grp.parent_id = parent_id;
                        }
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "delete_group" => {
                if let Some(gid) = msg.get("groupId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut g = self.inner.write().unwrap();
                    let mut to_remove = vec![gid];
                    let mut idx = 0;
                    while idx < to_remove.len() {
                        let parent = to_remove[idx];
                        idx += 1;
                        for gr in &g.snapshot.tab_groups {
                            if gr.parent_id == Some(parent) && !to_remove.contains(&gr.id) {
                                to_remove.push(gr.id);
                            }
                        }
                    }
                    for t in &mut g.snapshot.tabs {
                        if let Some(tgid) = t.group_id {
                            if to_remove.contains(&tgid) {
                                t.group_id = None;
                            }
                        }
                    }
                    g.snapshot.tab_groups.retain(|gr| !to_remove.contains(&gr.id));
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "move_tab_to_group" => {
                if let Some(tid) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let gid = msg.get("groupId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok());
                    let mut g = self.inner.write().unwrap();
                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tid) {
                        t.group_id = gid;
                        t.is_pinned = false;
                        t.is_pin_row = false;
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "reorder_tab" => {
                if let Some(tid) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let target_id = msg.get("targetTabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok());
                    let after = msg.get("position").and_then(|v| v.as_str()) == Some("after");
                    let target_section = msg.get("targetSection").and_then(|v| v.as_str());
                    let mut g = self.inner.write().unwrap();
                    if let Some(src_idx) = g.snapshot.tabs.iter().position(|t| t.id == tid) {
                        let mut item = g.snapshot.tabs.remove(src_idx);
                        match target_section {
                            Some("fav") => {
                                item.is_pinned = true;
                                item.is_pin_row = false;
                                item.pin_folder_id = None;
                                item.group_id = None;
                            }
                            Some("pin") => {
                                item.is_pinned = true;
                                item.is_pin_row = true;
                                item.pin_folder_id = None;
                                item.group_id = None;
                            }
                            Some("open") => {
                                item.is_pinned = false;
                                item.is_pin_row = false;
                                item.pin_folder_id = None;
                                item.group_id = None;
                            }
                            _ => {}
                        }
                        if let Some(tgt_id) = target_id {
                            if let Some(tgt_idx) = g.snapshot.tabs.iter().position(|t| t.id == tgt_id) {
                                let tgt = &g.snapshot.tabs[tgt_idx];
                                if target_section.is_none() {
                                    item.is_pinned = tgt.is_pinned;
                                    item.is_pin_row = tgt.is_pin_row;
                                    item.group_id = tgt.group_id;
                                    item.pin_folder_id = tgt.pin_folder_id;
                                }
                                let insert_at = if after { (tgt_idx + 1).min(g.snapshot.tabs.len()) } else { tgt_idx };
                                g.snapshot.tabs.insert(insert_at, item);
                            } else {
                                g.snapshot.tabs.push(item);
                            }
                        } else {
                            g.snapshot.tabs.push(item);
                        }
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "stop_loading" => {
                let tid = msg
                    .get("tabId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .or_else(|| self.inner.read().unwrap().active_tab_id);
                if let Some(tab_id) = tid {
                    if let Some(t) = self.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                        t.is_loading = false;
                    }
                    self.emit(HostCommand::StopTabLoading { tab_id });
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "move_tab_to_space" => {
                if let (Some(tid), Some(sid)) = (
                    msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()),
                    msg.get("spaceId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()),
                ) {
                    let mut g = self.inner.write().unwrap();
                    let sp_info = g.snapshot.spaces.iter().find(|s| s.id == sid).map(|s| (s.name.clone(), s.colour_hex.clone()));
                    let mut host_moved = String::new();
                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tid) {
                        t.space_id = sid;
                        t.group_id = None;
                        t.is_pinned = false;
                        if let Ok(parsed) = url::Url::parse(&t.url) {
                            if let Some(h) = parsed.host_str() {
                                host_moved = h.trim_start_matches("www.").to_string();
                            }
                        }
                    }
                    if !host_moved.is_empty() {
                        let already = g.settings.space_link_routes.iter().any(|r| r.site.eq_ignore_ascii_case(&host_moved) && r.space_id == sid);
                        if !already {
                            if let Some((sp_name, sp_col)) = sp_info {
                                g.suggested_link_rule = Some(json!({
                                    "site": host_moved,
                                    "spaceId": sid,
                                    "spaceName": sp_name,
                                    "colourHex": sp_col,
                                }));
                            }
                        }
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "accept_rule_suggestion" => {
                let mut g = self.inner.write().unwrap();
                if let Some(sugg) = g.suggested_link_rule.take() {
                    if let (Some(site), Some(sid)) = (
                        sugg.get("site").and_then(|v| v.as_str()),
                        sugg.get("spaceId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()),
                    ) {
                        g.settings.space_link_routes.push(SpaceRoute {
                            site: site.to_string(),
                            space_id: sid,
                            match_mode: LinkMatchMode::Contains,
                        });
                        g.settings.send_links_to_space_enabled = true;
                        g.transient_toast = Some(format!("Link rule saved for {site}"));
                    }
                }
                drop(g);
                self.persist_settings();
                self.emit(HostCommand::SyncChromeUi);
            }
            "dismiss_rule_suggestion" => {
                self.inner.write().unwrap().suggested_link_rule = None;
                self.emit(HostCommand::SyncChromeUi);
            }
            "auto_organize_tabs" => {
                let palette = ["#6366F1", "#3B82F6", "#37B288", "#EC4899", "#EA580C"];
                let mut g = self.inner.write().unwrap();
                let sid = g.active_space_id;
                let mut buckets: std::collections::BTreeMap<String, Vec<Uuid>> = std::collections::BTreeMap::new();
                for t in &g.snapshot.tabs {
                    if t.space_id != sid || t.is_pinned || t.group_id.is_some() || t.url.is_empty() {
                        continue;
                    }
                    let label = url::Url::parse(&t.url)
                        .ok()
                        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
                        .map(|h| {
                            let lower = h.to_ascii_lowercase();
                            if lower.contains("github") { "Engineering · GitHub".to_string() }
                            else if lower.contains("figma") { "Design Review".to_string() }
                            else if lower.contains("notion") || lower.contains("docs.google") { "Specs & Docs".to_string() }
                            else if lower.contains("youtube") { "Watch & Media".to_string() }
                            else { h.split('.').next().unwrap_or("Tabs").to_uppercase() }
                        })
                        .unwrap_or_else(|| "Workspace".to_string());
                    buckets.entry(label).or_default().push(t.id);
                }
                let mut idx = 0usize;
                for (name, tids) in buckets {
                    if tids.len() >= 1 {
                        let existing_gid = g.snapshot.tab_groups.iter().find(|gr| gr.name == name && gr.space_id == Some(sid)).map(|gr| gr.id);
                        let gid = existing_gid.unwrap_or_else(|| {
                            let mut ng = TabGroup::new(&name);
                            ng.colour_hex = palette[idx % palette.len()].to_string();
                            ng.space_id = Some(sid);
                            let id = ng.id;
                            g.snapshot.tab_groups.push(ng);
                            idx += 1;
                            id
                        });
                        for t in &mut g.snapshot.tabs {
                            if tids.contains(&t.id) {
                                t.group_id = Some(gid);
                            }
                        }
                    }
                }
                g.transient_toast = Some("Organized tabs into topic groups".to_string());
                drop(g);
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "add_meeting" => {
                let title = msg.get("title").and_then(|v| v.as_str()).unwrap_or("1:1 Sync").trim();
                let mins = msg.get("minutesFromNow").and_then(|v| v.as_i64()).unwrap_or(15).max(1);
                let call_url = msg.get("callUrl").and_then(|v| v.as_str()).unwrap_or("https://meet.google.com/").trim();
                let notes_url = msg.get("notesUrl").and_then(|v| v.as_str()).unwrap_or("https://docs.google.com/").trim();
                let agenda = msg.get("agenda").and_then(|v| v.as_str()).unwrap_or("").trim();
                let mut g = self.inner.write().unwrap();
                let m = MeetingItem {
                    id: Uuid::new_v4(),
                    space_id: g.active_space_id,
                    title: if title.is_empty() { "Team Sync".to_string() } else { title.to_string() },
                    start_utc: Utc::now() + Duration::minutes(mins),
                    call_url: call_url.to_string(),
                    notes_url: notes_url.to_string(),
                    agenda: agenda.to_string(),
                };
                g.snapshot.meetings.push(m);
                drop(g);
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "remove_meeting" => {
                if let Some(id) = msg.get("meetingId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.inner.write().unwrap().snapshot.meetings.retain(|m| m.id != id);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "open_meeting_split" => {
                if let Some(id) = msg.get("meetingId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let found = self.inner.read().unwrap().snapshot.meetings.iter().find(|m| m.id == id).map(|m| (m.call_url.clone(), m.notes_url.clone(), m.space_id));
                    if let Some((call_u, notes_u, sid)) = found {
                        if !call_u.is_empty() {
                            self.open_or_navigate_tab(&call_u, true, false, false, Some(sid));
                            if !notes_u.is_empty() {
                                self.create_split_for_current(Some(&notes_u));
                            }
                        }
                    }
                }
            }
            "save_split_preset" => {
                let name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("Focus Split").trim();
                let mut g = self.inner.write().unwrap();
                let sid = g.active_space_id;
                let active_split = g.active_tab_id
                    .and_then(|aid| g.snapshot.tabs.iter().find(|t| t.id == aid))
                    .and_then(|t| t.split_id)
                    .and_then(|spid| g.snapshot.splits.iter().find(|sp| sp.id == spid).cloned());
                let (urls, sizes) = if let Some(sp) = active_split {
                    let us: Vec<String> = sp.tab_ids.iter()
                        .filter_map(|tid| g.snapshot.tabs.iter().find(|t| t.id == *tid).map(|t| t.url.clone()))
                        .filter(|u| !u.is_empty())
                        .collect();
                    (us, sp.sizes)
                } else {
                    let us: Vec<String> = g.snapshot.tabs.iter().filter(|t| t.space_id == sid && !t.url.is_empty()).take(2).map(|t| t.url.clone()).collect();
                    (us, vec![0.5, 0.5])
                };
                if !urls.is_empty() {
                    g.snapshot.split_presets.push(SplitPreset {
                        id: Uuid::new_v4(),
                        space_id: sid,
                        name: if name.is_empty() { "Split Setup".to_string() } else { name.to_string() },
                        urls,
                        sizes,
                    });
                    g.transient_toast = Some("Saved Split Preset".to_string());
                }
                drop(g);
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "open_split_preset" => {
                if let Some(pid) = msg.get("presetId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let found = self.inner.read().unwrap().snapshot.split_presets.iter().find(|p| p.id == pid).cloned();
                    if let Some(preset) = found {
                        if let Some(first) = preset.urls.first() {
                            self.open_or_navigate_tab(first, true, false, false, Some(preset.space_id));
                            for next_u in preset.urls.iter().skip(1) {
                                self.create_split_for_current(Some(next_u));
                            }
                        }
                    }
                }
            }
            "remove_split_preset" => {
                if let Some(pid) = msg.get("presetId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.inner.write().unwrap().snapshot.split_presets.retain(|p| p.id != pid);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "generate_deck" => {
                let topic = msg.get("topic").and_then(|v| v.as_str()).unwrap_or("").trim();
                let mut g = self.inner.write().unwrap();
                let sid = g.active_space_id;
                let sp = g.snapshot.spaces.iter().find(|s| s.id == sid).cloned();
                let sp_name = sp.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| "Workspace".to_string());
                let accent = sp.as_ref().map(|s| s.colour_hex.clone()).unwrap_or_else(|| "#6366F1".to_string());
                let tab_bullets: Vec<String> = g.snapshot.tabs.iter()
                    .filter(|t| t.space_id == sid && !t.url.is_empty())
                    .take(5)
                    .map(|t| format!("{} — {}", t.display_title(), t.url))
                    .collect();
                let deck_title = if topic.is_empty() { format!("{sp_name} Context Brief") } else { topic.to_string() };
                let slides = vec![
                    DeckSlide {
                        title: deck_title.clone(),
                        bullets: vec![
                            format!("Generated from {} workspace context", sp_name),
                            format!("{} active sources & tabs synthesized", tab_bullets.len().max(1)),
                        ],
                        note: "Title slide ready to present".to_string(),
                    },
                    DeckSlide {
                        title: "Context & Sources".to_string(),
                        bullets: if tab_bullets.is_empty() {
                            vec!["Core workspace goals & active references".to_string(), "Open additional tabs to enrich live context".to_string()]
                        } else {
                            tab_bullets.clone()
                        },
                        note: "Pulled directly from open workspace tabs".to_string(),
                    },
                    DeckSlide {
                        title: "Key Insights & Focus".to_string(),
                        bullets: vec![
                            format!("Align stakeholders on {} milestones", deck_title),
                            "Consolidate scattered specs, PRs, and notes into one flow".to_string(),
                            "Keep decisions actionable with side-by-side Split review".to_string(),
                        ],
                        note: "Executive narrative".to_string(),
                    },
                    DeckSlide {
                        title: "Execution & Timeline".to_string(),
                        bullets: vec![
                            "Phase 1 — Review source docs & resolve open blockers".to_string(),
                            "Phase 2 — Align in upcoming 1:1 / team sync".to_string(),
                            "Phase 3 — Ship verified deliverable".to_string(),
                        ],
                        note: "Structured action plan".to_string(),
                    },
                    DeckSlide {
                        title: "Next Steps".to_string(),
                        bullets: vec![
                            "Assign owners for follow-up actions".to_string(),
                            "Save recurring split layout for next check-in".to_string(),
                        ],
                        note: "Closing takeaway".to_string(),
                    },
                ];
                let deck = PresentationDeck {
                    id: Uuid::new_v4(),
                    space_id: sid,
                    title: deck_title,
                    subtitle: format!("{sp_name} · Brexzen Search Deck"),
                    accent_hex: accent,
                    slides,
                    created_utc: Utc::now(),
                };
                g.snapshot.decks.insert(0, deck);
                drop(g);
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "delete_deck" => {
                if let Some(did) = msg.get("deckId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.inner.write().unwrap().snapshot.decks.retain(|d| d.id != did);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "update_deck" => {
                if let Some(did) = msg.get("deckId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(dk) = g.snapshot.decks.iter_mut().find(|d| d.id == did) {
                        if let Some(hex) = msg.get("accentHex").and_then(|v| v.as_str()) {
                            dk.accent_hex = hex.to_string();
                        }
                        if let Some(add_slide) = msg.get("addSlide").and_then(|v| v.as_bool()) {
                            if add_slide {
                                let num = dk.slides.len() + 1;
                                dk.slides.push(DeckSlide {
                                    title: format!("Slide {num} — Key Point"),
                                    bullets: vec![
                                        "Add key insight or decision".to_string(),
                                        "Attach supporting workspace link".to_string(),
                                    ],
                                    note: "Speaker note".to_string(),
                                });
                            }
                        }
                        if let Some(idx) = msg.get("slideIndex").and_then(|v| v.as_u64()).map(|n| n as usize) {
                            if let Some(sl) = dk.slides.get_mut(idx) {
                                if let Some(t) = msg.get("title").and_then(|v| v.as_str()) {
                                    sl.title = t.to_string();
                                }
                                if let Some(note) = msg.get("note").and_then(|v| v.as_str()) {
                                    sl.note = note.to_string();
                                }
                                if let Some(arr) = msg.get("bullets").and_then(|v| v.as_array()) {
                                    let clean: Vec<String> = arr
                                        .iter()
                                        .filter_map(|x| x.as_str())
                                        .map(|s| s.trim().to_string())
                                        .filter(|s| !s.is_empty())
                                        .collect();
                                    if !clean.is_empty() {
                                        sl.bullets = clean;
                                    }
                                }
                            }
                        }
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "update_group" => {
                if let Some(gid) = msg.get("groupId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(grp) = g.snapshot.tab_groups.iter_mut().find(|gr| gr.id == gid) {
                        if let Some(n) = msg.get("name").and_then(|v| v.as_str()) {
                            grp.name = n.to_string();
                        }
                        if let Some(c) = msg.get("colourHex").and_then(|v| v.as_str()) {
                            grp.colour_hex = c.to_string();
                        }
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "toggle_group" => {
                if let Some(gid) = msg.get("groupId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(grp) = g.snapshot.tab_groups.iter_mut().find(|gr| gr.id == gid) {
                        grp.collapsed = !grp.collapsed;
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "create_split" => {
                let u = msg.get("url").and_then(|v| v.as_str());
                self.create_split_for_current(u);
            }
            "resize_split" => {
                if let (Some(sid), Some(sizes)) = (
                    msg.get("splitId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()),
                    msg.get("sizes").and_then(|v| v.as_array()),
                ) {
                    let parsed: Vec<f64> = sizes
                        .iter()
                        .filter_map(|x| x.as_f64())
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .collect();
                    let mut updated = false;
                    {
                        let mut g = self.inner.write().unwrap();
                        if let Some(sp) = g.snapshot.splits.iter_mut().find(|s| s.id == sid) {
                            if parsed.len() == sp.tab_ids.len() {
                                let raw_sum: f64 = parsed.iter().sum();
                                if raw_sum > 0.0 {
                                    let clamped: Vec<f64> = parsed
                                        .iter()
                                        .map(|v| (v / raw_sum).max(0.10))
                                        .collect();
                                    let norm_sum: f64 = clamped.iter().sum();
                                    sp.sizes = clamped.into_iter().map(|v| v / norm_sum).collect();
                                    updated = true;
                                }
                            }
                        }
                    }
                    if updated {
                        self.persist_snapshot();
                        self.emit(HostCommand::SyncChromeUi);
                        self.emit_layout_sync();
                    }
                }
            }
            "close_split_pane" => {
                if let Some(tid) = msg.get("tabId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let is_pinned = {
                        let g = self.inner.read().unwrap();
                        g.snapshot.tabs.iter().find(|t| t.id == tid).map(|t| t.is_pinned).unwrap_or(false)
                    };
                    if is_pinned {
                        self.unload_pinned_tab(tid);
                    } else {
                        self.close_tab(tid);
                    }
                }
            }
            "create_pin_folder" | "add_live_folder" => {
                let name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("Folder");
                let feed_url = msg.get("feedUrl").and_then(|v| v.as_str()).map(str::to_string);
                let folder_id = {
                    let mut g = self.inner.write().unwrap();
                    let mut pf = PinFolder::new(g.active_space_id, name);
                    pf.feed_url = feed_url.clone();
                    let id = pf.id;
                    g.snapshot.pin_folders.push(pf);
                    id
                };
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
                if feed_url.is_some() {
                    self.refresh_live_folder_async(folder_id);
                }
            }
            "toggle_pin_folder" => {
                if let Some(fid) = msg.get("folderId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(pf) = g.snapshot.pin_folders.iter_mut().find(|f| f.id == fid) {
                        pf.collapsed = !pf.collapsed;
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "refresh_live_folder" => {
                if let Some(fid) = msg.get("folderId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.refresh_live_folder_async(fid);
                }
            }
            "delete_pin_folder" => {
                if let Some(fid) = msg.get("folderId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let mut g = self.inner.write().unwrap();
                    for t in g.snapshot.tabs.iter().filter(|t| t.pin_folder_id == Some(fid)) {
                        if !t.is_private {
                            self.vault.add_tombstone("tab", &t.id.to_string());
                        }
                    }
                    g.snapshot.tabs.retain(|t| t.pin_folder_id != Some(fid));
                    g.snapshot.pin_folders.retain(|f| f.id != fid);
                    drop(g);
                    self.vault.add_tombstone("pin_folder", &fid.to_string());
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "save_to_read_later" => {
                let mut g = self.inner.write().unwrap();
                let sid = g.active_space_id;
                let active_copy = g
                    .active_tab_id
                    .and_then(|aid| g.snapshot.tabs.iter().find(|t| t.id == aid))
                    .map(|t| (t.url.clone(), t.display_title().to_string()));
                let url = msg
                    .get("url")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .or_else(|| active_copy.as_ref().map(|x| x.0.clone()))
                    .unwrap_or_default();
                let title = msg
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .or_else(|| active_copy.as_ref().map(|x| x.1.clone()))
                    .unwrap_or_else(|| "Saved Link".to_string());

                if !url.trim().is_empty() {
                    let fid = if let Some(existing) = g
                        .snapshot
                        .pin_folders
                        .iter_mut()
                        .find(|f| f.space_id == sid && f.name == "Read Later")
                    {
                        existing.collapsed = false;
                        existing.id
                    } else {
                        let mut pf = PinFolder::new(sid, "Read Later");
                        pf.collapsed = false;
                        let id = pf.id;
                        g.snapshot.pin_folders.push(pf);
                        id
                    };
                    if !g
                        .snapshot
                        .tabs
                        .iter()
                        .any(|t| t.pin_folder_id == Some(fid) && t.url == url)
                    {
                        let mut item = TabItem::new(sid, &url);
                        item.title = title;
                        item.is_pinned = true;
                        item.pin_folder_id = Some(fid);
                        g.snapshot.tabs.push(item);
                    }
                    g.transient_toast = Some("Saved to Read Later folder".to_string());
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "bookmark_toggle" => {
                let (url, title) = {
                    let g = self.inner.read().unwrap();
                    let active = g
                        .active_tab_id
                        .and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id));
                    (
                        msg.get("url")
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                            .unwrap_or_else(|| active.map(|t| t.url.clone()).unwrap_or_default()),
                        msg.get("title")
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                            .unwrap_or_else(|| active.map(|t| t.display_title().to_string()).unwrap_or_default()),
                    )
                };
                if Self::is_live_web_url(&url) {
                    let mut g = self.inner.write().unwrap();
                    if Self::remove_bookmark_by_url(&mut g.snapshot.bookmarks, &url) {
                        self.vault.add_tombstone("bookmark", &url);
                    } else {
                        g.snapshot.bookmarks.children.push(BookmarkNode::link(
                            if title.is_empty() { url.clone() } else { title },
                            url,
                        ));
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "bookmark_add_folder" => {
                let title = msg.get("title").and_then(|v| v.as_str()).unwrap_or("New Folder");
                self.inner.write().unwrap().snapshot.bookmarks.children.push(BookmarkNode::folder(title));
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "bookmark_delete" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let removed_url = {
                        let mut g = self.inner.write().unwrap();
                        fn find_url(node: &BookmarkNode, target: Uuid) -> Option<String> {
                            if node.id == target {
                                return node.url.clone();
                            }
                            for c in &node.children {
                                if let Some(u) = find_url(c, target) {
                                    return Some(u);
                                }
                            }
                            None
                        }
                        let url = find_url(&g.snapshot.bookmarks, id);
                        Self::remove_bookmark_by_id(&mut g.snapshot.bookmarks, id);
                        url
                    };
                    if let Some(u) = removed_url {
                        self.vault.add_tombstone("bookmark", &u);
                    }
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "history_delete" => {
                if let Some(key) = msg.get("key").and_then(|v| v.as_str()) {
                    self.inner.write().unwrap().snapshot.history.retain(|h| h.key != key);
                    self.vault.add_tombstone("history", key);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "history_clear" => {
                {
                    let mut g = self.inner.write().unwrap();
                    for h in &g.snapshot.history {
                        self.vault.add_tombstone("history", &h.key);
                    }
                    g.snapshot.history.clear();
                }
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "restore_archive_tab" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let found = {
                        let mut g = self.inner.write().unwrap();
                        let pos = g.snapshot.archive.iter().position(|a| a.id == id);
                        pos.map(|i| g.snapshot.archive.remove(i))
                    };
                    if let Some(a) = found {
                        self.open_or_navigate_tab(&a.url, true, false, false, Some(a.space_id));
                    }
                }
            }
            "update_settings" => {
                if let Some(patch) = msg.get("patch").and_then(|v| v.as_object()) {
                    let mut g = self.inner.write().unwrap();
                    let prev_hide_edge = g.settings.sidebar_hides_until_edge;
                    if let Ok(mut cur_val) = serde_json::to_value(&g.settings) {
                        if let Some(cur_obj) = cur_val.as_object_mut() {
                            for (k, v) in patch {
                                if k == "proxy" {
                                    if let Some(mode_str) = v.as_str() {
                                        if let Some(proxy_obj) = cur_obj
                                            .get_mut("proxy")
                                            .and_then(|pv| pv.as_object_mut())
                                        {
                                            proxy_obj.insert("mode".to_string(), json!(mode_str));
                                            continue;
                                        }
                                    }
                                }
                                cur_obj.insert(k.clone(), v.clone());
                            }
                            if let Ok(updated) = serde_json::from_value::<AppSettings>(cur_val) {
                                g.settings = updated;
                            }
                        }
                    }
                    if patch.contains_key("mcpPort") {
                        g.cli_mcp_port = None;
                    }
                    if patch.contains_key("cloudSyncEndpoint") {
                        let ep = g.settings.cloud_sync_endpoint.trim().trim_end_matches('/').to_string();
                        let effective = if ep.is_empty() {
                            brex_core::crypto::resolved_default_cloud_endpoint().to_string()
                        } else {
                            ep
                        };
                        g.cloud_sync_status.has_custom_endpoint = !g.settings.cloud_sync_endpoint.trim().is_empty();
                        g.cloud_sync_status.effective_endpoint = effective.clone();
                        g.cloud_sync_status.endpoint = effective.clone();
                        g.cloud_sync_status.configured = !effective.is_empty();
                    }
                    if g.settings.sidebar_hides_until_edge != prev_hide_edge {
                        g.sidebar_folded = g.settings.sidebar_hides_until_edge;
                        g.sidebar_revealed = false;
                    }
                    if patch
                        .get("darkenLightPages")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        g.dusk_paused = false;
                    }
                    drop(g);
                    self.persist_settings();
                    if patch.contains_key("mcpServerEnabled")
                        || patch.contains_key("mcpPort")
                        || patch.contains_key("mcpRequireAuth")
                        || patch.contains_key("mcpAuthToken")
                    {
                        self.sync_mcp_server();
                    }
                    self.emit_layout_sync();
                    self.emit(HostCommand::ApplyDuskAllTabs);
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "apply_arc_preset" => {
                let mut g = self.inner.write().unwrap();
                let snap = g.settings.apply_arc_setup_preset();
                g.arc_setup_snapshot = Some(snap);
                drop(g);
                self.persist_settings();
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
            }
            "undo_arc_preset" => {
                let mut g = self.inner.write().unwrap();
                if let Some(snap) = g.arc_setup_snapshot.take() {
                    g.settings.restore_arc_setup_snapshot(&snap);
                }
                drop(g);
                self.persist_settings();
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
            }
            "set_shortcut" => {
                if let (Some(id), Some(combo)) = (
                    msg.get("commandId").and_then(|v| v.as_str()),
                    msg.get("shortcut").and_then(|v| v.as_str()),
                ) {
                    let mut g = self.inner.write().unwrap();
                    if combo.trim().is_empty() {
                        g.shortcut_overrides.remove(id);
                    } else {
                        g.shortcut_overrides.insert(id.to_string(), combo.to_string());
                    }
                    drop(g);
                    self.persist_all();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "add_keyword" => {
                if let (Some(kw), Some(tpl)) = (
                    msg.get("keyword").and_then(|v| v.as_str()),
                    msg.get("template").and_then(|v| v.as_str()),
                ) {
                    self.inner.write().unwrap().keywords.push(KeywordShortcut {
                        id: Uuid::new_v4(),
                        keyword: kw.trim().to_string(),
                        template: tpl.trim().to_string(),
                    });
                    self.persist_all();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "remove_keyword" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.inner.write().unwrap().keywords.retain(|k| k.id != id);
                    self.persist_all();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "add_space_route" => {
                if let (Some(site), Some(sid)) = (
                    msg.get("site").and_then(|v| v.as_str()),
                    msg.get("spaceId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()),
                ) {
                    let mode = msg
                        .get("matchMode")
                        .and_then(|v| serde_json::from_value::<LinkMatchMode>(v.clone()).ok())
                        .unwrap_or_default();
                    self.inner.write().unwrap().settings.space_link_routes.push(SpaceRoute {
                        site: site.trim().to_string(),
                        space_id: sid,
                        match_mode: mode,
                    });
                    self.persist_settings();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "save_link_rules" => {
                if let Some(arr) = msg.get("rules").and_then(|v| v.as_array()) {
                    let mut next = Vec::new();
                    for item in arr {
                        let site = item.get("site").and_then(|v| v.as_str()).unwrap_or("").trim();
                        if site.is_empty() {
                            continue;
                        }
                        if let Some(sid) = item.get("spaceId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                            let mode = item
                                .get("matchMode")
                                .and_then(|v| serde_json::from_value::<LinkMatchMode>(v.clone()).ok())
                                .unwrap_or_default();
                            next.push(SpaceRoute {
                                site: site.to_string(),
                                space_id: sid,
                                match_mode: mode,
                            });
                        }
                    }
                    let mut g = self.inner.write().unwrap();
                    g.settings.space_link_routes = next;
                    g.settings.send_links_to_space_enabled = true;
                    drop(g);
                    self.persist_settings();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "remove_space_route" => {
                let mut g = self.inner.write().unwrap();
                let mut removed = false;
                if let Some(idx) = msg.get("index").and_then(|v| v.as_u64()).map(|n| n as usize) {
                    if idx < g.settings.space_link_routes.len() {
                        let matches_site = msg
                            .get("site")
                            .and_then(|v| v.as_str())
                            .map(|s| g.settings.space_link_routes[idx].site.eq_ignore_ascii_case(s))
                            .unwrap_or(true);
                        if matches_site {
                            g.settings.space_link_routes.remove(idx);
                            removed = true;
                        }
                    }
                }
                if !removed {
                    if let Some(site) = msg.get("site").and_then(|v| v.as_str()) {
                        let before = g.settings.space_link_routes.len();
                        g.settings
                            .space_link_routes
                            .retain(|r| !r.site.eq_ignore_ascii_case(site));
                        removed = g.settings.space_link_routes.len() != before;
                    }
                }
                drop(g);
                if removed {
                    self.persist_settings();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "toggle_shield_host" => {
                if let Some(host) = msg.get("host").and_then(|v| v.as_str()) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(pos) = g
                        .settings
                        .shield_disabled_hosts
                        .iter()
                        .position(|h| h.eq_ignore_ascii_case(host))
                    {
                        g.settings.shield_disabled_hosts.remove(pos);
                    } else {
                        g.settings.shield_disabled_hosts.push(host.to_string());
                    }
                    drop(g);
                    self.persist_settings();
                    if let Some(tid) = self.inner.read().unwrap().active_tab_id {
                        self.emit(HostCommand::TabReload {
                            tab_id: tid,
                            ignore_cache: false,
                        });
                    }
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "toggle_dusk_host" => {
                if let Some(host) = msg.get("host").and_then(|v| v.as_str()) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(pos) = g
                        .settings
                        .dusk_disabled_hosts
                        .iter()
                        .position(|h| h.eq_ignore_ascii_case(host))
                    {
                        g.settings.dusk_disabled_hosts.remove(pos);
                    } else {
                        g.settings.dusk_disabled_hosts.push(host.to_string());
                    }
                    drop(g);
                    self.persist_settings();
                    self.emit(HostCommand::ApplyDuskAllTabs);
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "save_site_style" => {
                if let (Some(host), Some(css)) = (
                    msg.get("host").and_then(|v| v.as_str()),
                    msg.get("css").and_then(|v| v.as_str()),
                ) {
                    let enabled = msg.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                    let mut g = self.inner.write().unwrap();
                    if let Some(st) = g.snapshot.site_styles.iter_mut().find(|s| s.host.eq_ignore_ascii_case(host)) {
                        st.css = css.to_string();
                        st.enabled = enabled;
                    } else {
                        g.snapshot.site_styles.push(SiteStyle {
                            host: host.to_string(),
                            css: css.to_string(),
                            enabled,
                        });
                    }
                    let tid = g.active_tab_id;
                    drop(g);
                    self.persist_snapshot();
                    if let Some(id) = tid {
                        let js = format!(
                            "(()=>{{let el=document.getElementById('__search-user-style')||(()=>{{\nlet s=document.createElement('style');s.id='__search-user-style';(document.head||document.documentElement).appendChild(s);return s;}})();el.textContent={};}})();",
                            serde_json::to_string(if enabled { css } else { "" }).unwrap_or_default()
                        );
                        self.emit(HostCommand::ExecuteTabScript { tab_id: id, script: js });
                    }
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "remove_veil_rule" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.inner.write().unwrap().snapshot.veil_rules.retain(|r| r.id != id);
                    self.vault.add_tombstone("veil", &id.to_string());
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "update_permission" => {
                if let Some(origin) = msg.get("origin").and_then(|v| v.as_str()) {
                    let kind = msg
                        .get("kind")
                        .or_else(|| msg.get("permission"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let choice: PermissionChoice = msg
                        .get("choice")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or(PermissionChoice::Ask);
                    let mut g = self.inner.write().unwrap();
                    let rec = if let Some(existing) = g
                        .snapshot
                        .site_permissions
                        .iter_mut()
                        .find(|p| p.origin.eq_ignore_ascii_case(origin))
                    {
                        existing
                    } else {
                        g.snapshot.site_permissions.push(SitePermissionRecord::new(origin));
                        g.snapshot.site_permissions.last_mut().unwrap()
                    };
                    match kind {
                        "camera" => rec.camera = choice,
                        "microphone" => rec.microphone = choice,
                        "location" => rec.location = choice,
                        "notifications" => rec.notifications = choice,
                        "popups" => rec.popups = choice,
                        _ => {}
                    }
                    drop(g);
                    self.persist_snapshot();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "save_credential" => {
                if let (Some(h), Some(u), Some(p)) = (
                    msg.get("host").and_then(|v| v.as_str()),
                    msg.get("username").and_then(|v| v.as_str()),
                    msg.get("password").and_then(|v| v.as_str()),
                ) {
                    self.vault.save_or_update_credential(h, u, p);
                    self.mark_cloud_dirty();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "delete_credential" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    self.vault.remove_credential(id);
                    self.inner.write().unwrap().revealed_credentials.remove(&id);
                    self.mark_cloud_dirty();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "reveal_credential" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    if self.inner.write().unwrap().revealed_credentials.remove(&id).is_some() {
                        self.emit(HostCommand::SyncChromeUi);
                        return;
                    }
                    let require_hello = self.inner.read().unwrap().settings.ask_windows_hello_before_filling;
                    let allow = if require_hello && WindowsHelloService::is_available() {
                        WindowsHelloService::request_verification("Brexzen Search wants to view a saved password.").verified
                    } else {
                        true
                    };
                    if allow {
                        if let Some(rec) = self.vault.get_all_credentials().into_iter().find(|c| c.id == id) {
                            self.inner.write().unwrap().revealed_credentials.insert(id, rec.password);
                            let this = Arc::clone(self);
                            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                                handle.spawn(async move {
                                    tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                                    if this.inner.write().unwrap().revealed_credentials.remove(&id).is_some() {
                                        this.emit(HostCommand::SyncChromeUi);
                                    }
                                });
                            }
                        }
                    } else {
                        self.inner.write().unwrap().transient_toast = Some("Windows Hello verification canceled.".into());
                    }
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "copy_credential_password" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let (require_hello, clear_secs) = {
                        let g = self.inner.read().unwrap();
                        (
                            g.settings.ask_windows_hello_before_filling,
                            g.settings.clipboard_auto_clear_secs,
                        )
                    };
                    let allow = if require_hello && WindowsHelloService::is_available() {
                        WindowsHelloService::request_verification("Brexzen Search wants to copy a saved password.").verified
                    } else {
                        true
                    };
                    if allow {
                        if let Some(rec) = self.vault.get_all_credentials().into_iter().find(|c| c.id == id) {
                            let pw = zeroize::Zeroizing::new(rec.password);
                            let ok = brex_win::system::copy_text_to_clipboard(&pw);
                            self.inner.write().unwrap().transient_toast = Some(if ok {
                                if clear_secs > 0 {
                                    format!("Password copied — clipboard auto-clears in {clear_secs}s")
                                } else {
                                    "Password copied to clipboard".into()
                                }
                            } else {
                                "Unable to access clipboard".into()
                            });
                            if ok && clear_secs > 0 {
                                if let Ok(handle) = tokio::runtime::Handle::try_current() {
                                    handle.spawn(async move {
                                        tokio::time::sleep(std::time::Duration::from_secs(clear_secs as u64)).await;
                                        brex_win::system::clear_clipboard_if_matches(&pw);
                                    });
                                }
                            }
                        }
                    } else {
                        self.inner.write().unwrap().transient_toast = Some("Windows Hello verification canceled.".into());
                    }
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "save_contact_card" => {
                if let Some(card_v) = msg.get("card") {
                    if let Ok(card) = serde_json::from_value::<UserContactCard>(card_v.clone()) {
                        self.inner.write().unwrap().contact_card = card;
                        self.persist_all();
                        self.emit(HostCommand::SyncChromeUi);
                    }
                }
            }
            "save_ai_key" => {
                let raw_prov = msg.get("provider").and_then(|v| v.as_str()).unwrap_or("");
                let parsed_prov = msg
                    .get("provider")
                    .and_then(|v| serde_json::from_value::<AiProviderKind>(v.clone()).ok())
                    .or_else(|| match raw_prov.trim().to_ascii_lowercase().as_str() {
                        "local" => Some(AiProviderKind::Local),
                        "anthropic" | "claude" => Some(AiProviderKind::Anthropic),
                        "openai" => Some(AiProviderKind::OpenAi),
                        "gemini" | "google" => Some(AiProviderKind::Gemini),
                        "openrouter" => Some(AiProviderKind::OpenRouter),
                        "ollama" => Some(AiProviderKind::Ollama),
                        "lmstudio" | "lm_studio" => Some(AiProviderKind::LmStudio),
                        _ => None,
                    });
                let key_opt = msg.get("apiKey").or_else(|| msg.get("key")).and_then(|v| v.as_str());
                if let (Some(provider), Some(key)) = (parsed_prov, key_opt) {
                    let trimmed = key.trim().trim_matches(|c| c == '"' || c == '\'');
                    match self.vault.set_ai_key(
                        provider,
                        if trimmed.is_empty() { None } else { Some(trimmed) },
                    ) {
                        Ok(()) => {
                            self.mark_cloud_dirty();
                            self.inner.write().unwrap().transient_toast = Some(if trimmed.is_empty() {
                                format!("Cleared API key for {}", provider.display_name())
                            } else {
                                format!("{} API key saved encrypted in DPAPI vault", provider.display_name())
                            });
                        }
                        Err(e) => {
                            self.inner.write().unwrap().transient_toast = Some(format!(
                                "Failed to save {} key: {e}",
                                provider.display_name()
                            ));
                        }
                    }
                    self.emit(HostCommand::SyncChromeUi);
                } else {
                    self.inner.write().unwrap().transient_toast =
                        Some("Could not save API key: invalid AI provider selected.".to_string());
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "remove_ai_key" => {
                if let Some(provider_v) = msg.get("provider") {
                    if let Ok(provider) = serde_json::from_value::<AiProviderKind>(provider_v.clone()) {
                        match self.vault.set_ai_key(provider, None) {
                            Ok(()) => {
                                self.mark_cloud_dirty();
                                self.inner.write().unwrap().transient_toast =
                                    Some(format!("Cleared API key for {}", provider.display_name()));
                            }
                            Err(e) => {
                                self.inner.write().unwrap().transient_toast =
                                    Some(format!("Failed to clear {} key: {e}", provider.display_name()));
                            }
                        }
                        self.emit(HostCommand::SyncChromeUi);
                    }
                }
            }
            "set_ai_model" => {
                let prov = msg
                    .get("provider")
                    .and_then(|v| serde_json::from_value::<AiProviderKind>(v.clone()).ok())
                    .unwrap_or_else(|| self.inner.read().unwrap().settings.ai_provider);
                let model = msg
                    .get("model")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("");
                {
                    let mut g = self.inner.write().unwrap();
                    if model.is_empty() {
                        g.settings.ai_selected_models.remove(prov.camel_name());
                        g.settings.ai_selected_models.remove(prov.key_name());
                    } else {
                        g.settings
                            .ai_selected_models
                            .insert(prov.camel_name().to_string(), model.to_string());
                    }
                }
                self.persist_settings();
                self.emit(HostCommand::SyncChromeUi);
            }
            "test_ai_connection" => {
                let (prov, model, local_ep) = {
                    let g = self.inner.read().unwrap();
                    let p = msg
                        .get("provider")
                        .and_then(|v| serde_json::from_value::<AiProviderKind>(v.clone()).ok())
                        .unwrap_or(g.settings.ai_provider);
                    let m = g
                        .settings
                        .ai_selected_models
                        .get(p.camel_name())
                        .or_else(|| g.settings.ai_selected_models.get(p.key_name()))
                        .filter(|s| !s.trim().is_empty())
                        .cloned()
                        .unwrap_or_else(|| AiClient::get_default_model(p).to_string());
                    (p, m, g.settings.local_ai_server_url.clone())
                };
                let api_key = self.vault.get_ai_key(prov);
                {
                    let mut g = self.inner.write().unwrap();
                    g.transient_toast = Some(format!("Testing {} connection...", prov.display_name()));
                }
                self.emit(HostCommand::SyncChromeUi);
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let res = this
                        .ai_client
                        .test_connection(prov, api_key.as_deref(), &model, Some(&local_ep))
                        .await;
                    let msg_txt = match res {
                        Ok(ok) => ok,
                        Err(e) => format!("AI check failed: {e}"),
                    };
                    this.inner.write().unwrap().transient_toast = Some(msg_txt);
                    this.emit(HostCommand::SyncChromeUi);
                });
            }
            "ai_send" | "ai_summarize" => {
                let summarize = msg_type == "ai_summarize";
                let q = msg.get("prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();
                self.start_ai_turn(q, summarize);
            }
            "ai_clear" => {
                let mut g = self.inner.write().unwrap();
                g.ai_messages.clear();
                let sid = g.active_space_id;
                g.space_ai_messages.remove(&sid);
                g.ai_stream_buffer.clear();
                g.ai_streaming = false;
                drop(g);
                self.emit(HostCommand::SyncChromeUi);
            }
            "open_peek" => {
                if let Some(u) = msg.get("url").and_then(|v| v.as_str()) {
                    let mut g = self.inner.write().unwrap();
                    g.peek_url = Some(u.to_string());
                    g.peek_title = u.to_string();
                    g.modal_open = Some("peek".to_string());
                    drop(g);
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "close_peek" => {
                let mut g = self.inner.write().unwrap();
                g.peek_url = None;
                g.peek_title.clear();
                if g.modal_open.as_deref() == Some("peek") {
                    g.modal_open = None;
                }
                drop(g);
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
            }
            "promote_peek" => {
                let u = {
                    let mut g = self.inner.write().unwrap();
                    let u = g.peek_url.take();
                    g.peek_title.clear();
                    if g.modal_open.as_deref() == Some("peek") {
                        g.modal_open = None;
                    }
                    u
                };
                if let Some(url) = u {
                    self.open_or_navigate_tab(&url, true, false, false, None);
                }
            }
            "open_side_panel" => {
                let target = msg.get("url").and_then(|v| v.as_str()).unwrap_or("ai://assistant");
                let live_tab = {
                    let mut g = self.inner.write().unwrap();
                    g.settings.show_side_panel = true;
                    g.settings.ai_enabled = true;
                    g.settings.side_panel_current_url = Some(target.to_string());
                    g.active_tab_id.filter(|aid| {
                        g.snapshot
                            .tabs
                            .iter()
                            .find(|t| t.id == *aid)
                            .map(|t| Self::is_live_web_url(&t.url))
                            .unwrap_or(false)
                    })
                };
                if let Some(tid) = live_tab {
                    self.emit(HostCommand::RefreshAiPageContext { tab_id: tid });
                }
                self.persist_settings();
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
            }
            "close_side_panel" => {
                self.inner.write().unwrap().settings.show_side_panel = false;
                self.persist_settings();
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
            }
            "close_devtools" => {
                let target_tid = msg
                    .get("tabId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .or_else(|| self.inner.read().unwrap().active_tab_id);
                if let Some(tid) = target_tid {
                    {
                        let mut g = self.inner.write().unwrap();
                        g.devtools_tabs.remove(&tid);
                        if g.devtools_rect.map(|(id, _)| id) == Some(tid) {
                            g.devtools_rect = None;
                        }
                    }
                    self.emit(HostCommand::CloseDevTools { tab_id: tid });
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "set_devtools_docked" => {
                let docked = msg.get("docked").and_then(|v| v.as_bool()).unwrap_or(true);
                let target_tid = msg
                    .get("tabId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .or_else(|| self.inner.read().unwrap().active_tab_id);
                let reopen_rect = {
                    let mut g = self.inner.write().unwrap();
                    g.settings.devtools_docked = docked;
                    if let Some(tid) = target_tid {
                        if docked {
                            g.devtools_tabs.insert(tid);
                            let r = Self::fallback_devtools_rect(
                                g.stage_rect,
                                g.settings.devtools_width,
                            );
                            Some((tid, true, Some(r)))
                        } else {
                            let was_open = g.devtools_tabs.remove(&tid);
                            if g.devtools_rect.map(|(id, _)| id) == Some(tid) {
                                g.devtools_rect = None;
                            }
                            if was_open {
                                Some((tid, false, None))
                            } else {
                                None
                            }
                        }
                    } else {
                        None
                    }
                };
                self.persist_settings();
                if let Some((tid, next_docked, next_rect)) = reopen_rect {
                    self.emit(HostCommand::CloseDevTools { tab_id: tid });
                    self.emit(HostCommand::OpenDevTools {
                        tab_id: tid,
                        open_console: false,
                        docked: next_docked,
                        dock_rect: next_rect,
                    });
                }
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
            }
            "open_little_window" => {
                let u = msg.get("url").and_then(|v| v.as_str()).unwrap_or("https://www.google.com");
                self.emit(HostCommand::OpenLittleWindow {
                    url: u.to_string(),
                    title: "Brexzen Search Little Window".to_string(),
                });
            }
            "open_float_video" => {
                let (u, t) = {
                    let g = self.inner.read().unwrap();
                    let tab = g.active_tab_id.and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id));
                    (
                        tab.map(|x| x.url.clone()).unwrap_or_default(),
                        tab.map(|x| x.display_title().to_string()).unwrap_or_else(|| "Floating Video".to_string()),
                    )
                };
                if Self::is_live_web_url(&u) {
                    self.emit(HostCommand::OpenFloatWindow { url: u, title: t });
                }
            }
            "import_preview" => {
                if let (Some(b_name), Some(p_id)) = (
                    msg.get("browserName").and_then(|v| v.as_str()),
                    msg.get("profileId").and_then(|v| v.as_str()),
                ) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(src) = g.detected_browsers.iter().find(|b| b.name == b_name).cloned() {
                        if let Some(prof) = src.profiles.iter().find(|p| p.id == p_id).cloned() {
                            g.import_preview_cache = Some(self.importer.preview_profile(&src, &prof));
                        }
                    }
                    drop(g);
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "import_execute" => {
                if let (Some(b_name), Some(p_id)) = (
                    msg.get("browserName").and_then(|v| v.as_str()),
                    msg.get("profileId").and_then(|v| v.as_str()),
                ) {
                    let want_b = msg.get("bookmarks").and_then(|v| v.as_bool()).unwrap_or(true);
                    let want_h = msg.get("history").and_then(|v| v.as_bool()).unwrap_or(true);
                    let want_p = msg.get("passwords").and_then(|v| v.as_bool()).unwrap_or(false);
                    let want_s = msg.get("spaces").and_then(|v| v.as_bool()).unwrap_or(false);
                    let pair = {
                        let g = self.inner.read().unwrap();
                        let src = g.detected_browsers.iter().find(|b| b.name == b_name).cloned();
                        let prof = src.as_ref().and_then(|s| s.profiles.iter().find(|p| p.id == p_id).cloned());
                        (src, prof, g.active_profile_id)
                    };
                    if let (Some(src), Some(prof), pid) = pair {
                        let res = self.importer.import_from_browser(&src, &prof, pid, want_b, want_h, want_p, want_s);
                        self.apply_import_result(res);
                    }
                }
            }
            "import_file" => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Browser Exports", &["html", "htm", "csv", "json", "zip", "jsonlz4"])
                    .pick_file()
                {
                    let pid = self.inner.read().unwrap().active_profile_id;
                    let res = self.importer.import_from_file(&path, pid);
                    self.apply_import_result(res);
                }
            }
            "export_bookmarks" => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("bookmarks.html")
                    .add_filter("Netscape Bookmarks HTML", &["html"])
                    .save_file()
                {
                    let html = {
                        let g = self.inner.read().unwrap();
                        NetscapeBookmarksCodec::export_bookmarks_html(&g.snapshot.bookmarks)
                    };
                    let _ = std::fs::write(path, html);
                }
            }
            "export_passwords" => {
                let require_hello = self.inner.read().unwrap().settings.ask_windows_hello_before_filling;
                let allow = if require_hello && WindowsHelloService::is_available() {
                    WindowsHelloService::request_verification("Brexzen Search wants to export your saved passwords.").verified
                } else {
                    true
                };
                if !allow {
                    self.inner.write().unwrap().transient_toast =
                        Some("Password export canceled (Windows Hello verification required).".into());
                    self.emit(HostCommand::SyncChromeUi);
                    return;
                }
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("passwords.csv")
                    .add_filter("CSV", &["csv"])
                    .save_file()
                {
                    let creds = self.vault.get_all_credentials();
                    let csv = PasswordCsvCodec::export(&creds);
                    let _ = std::fs::write(path, csv);
                }
            }
            "export_spaces" => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("brexzen-search-spaces.json")
                    .add_filter("JSON", &["json"])
                    .save_file()
                {
                    let bundle = {
                        let g = self.inner.read().unwrap();
                        let profile = g.profiles.iter().find(|p| p.id == g.active_profile_id).cloned().unwrap_or_default();
                        SpacesExportBundle {
                            version: 1,
                            exported_utc: Utc::now(),
                            profiles: vec![SpacesExportProfile {
                                profile,
                                spaces: g.snapshot.spaces.clone(),
                                folders: g.snapshot.pin_folders.clone(),
                                tabs: g.snapshot.tabs.iter().filter(|t| t.is_pinned).cloned().collect(),
                            }],
                        }
                    };
                    if let Ok(json) = serde_json::to_string_pretty(&bundle) {
                        let _ = std::fs::write(path, json);
                    }
                }
            }
            "install_extension_store" => {
                if let Some(link) = msg.get("urlOrId").and_then(|v| v.as_str()) {
                    let link = link.to_string();
                    let this = Arc::clone(self);
                    tokio::spawn(async move {
                        match this.extensions_svc.install_from_chrome_web_store(&link).await {
                            Ok(ext) => {
                                let name = ext.name.clone();
                                let mut g = this.inner.write().unwrap();
                                g.extensions.retain(|e| e.id != ext.id);
                                g.extensions.push(ext);
                                g.transient_toast = Some(format!("Installed {name}"));
                                drop(g);
                                this.persist_all();
                                this.emit(HostCommand::SyncChromeUi);
                            }
                            Err(e) => {
                                this.inner.write().unwrap().transient_toast = Some(format!("{e}"));
                                this.emit(HostCommand::SyncChromeUi);
                            }
                        }
                    });
                }
            }
            "load_unpacked_extension" => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    match self.extensions_svc.load_unpacked(&folder, None, false) {
                        Ok(ext) => {
                            let name = ext.name.clone();
                            let mut g = self.inner.write().unwrap();
                            g.extensions.push(ext);
                            g.transient_toast = Some(format!("Loaded {name}"));
                            drop(g);
                            self.persist_all();
                        }
                        Err(e) => {
                            self.inner.write().unwrap().transient_toast = Some(format!("{e}"));
                        }
                    }
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "toggle_extension" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()) {
                    let mut g = self.inner.write().unwrap();
                    if let Some(e) = g.extensions.iter_mut().find(|x| x.id == id) {
                        e.enabled = !e.enabled;
                    }
                    drop(g);
                    self.persist_all();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "set_extension_access" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()) {
                    let mode: SiteAccessMode = msg
                        .get("mode")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or(SiteAccessMode::All);
                    let mut g = self.inner.write().unwrap();
                    if let Some(e) = g.extensions.iter_mut().find(|x| x.id == id) {
                        e.site_access_mode = mode;
                    }
                    drop(g);
                    self.persist_all();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "remove_extension" => {
                if let Some(id) = msg.get("id").and_then(|v| v.as_str()) {
                    self.inner.write().unwrap().extensions.retain(|e| e.id != id);
                    self.persist_all();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "respond_agent_consent" => {
                if let Some(req_id) = msg.get("requestId").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()) {
                    let decision = match msg.get("decision").and_then(|v| v.as_str()).unwrap_or("deny") {
                        "always" => AgentConsentDecision::AlwaysAllow,
                        "once" => AgentConsentDecision::AllowOnce,
                        _ => AgentConsentDecision::Deny,
                    };
                    let can_see = msg.get("canSeeOpenTabs").and_then(|v| v.as_bool()).unwrap_or(false);
                    self.inner.write().unwrap().consent_queue.retain(|c| c.request_id != req_id);
                    if let Some(tx) = self.consent_waiters.lock().unwrap().remove(&req_id) {
                        let _ = tx.send(AgentConsentPromptResult {
                            decision,
                            can_see_open_tabs: can_see,
                        });
                    }
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "revoke_agent" => {
                if let Some(path) = msg.get("executablePath").and_then(|v| v.as_str()) {
                    self.vault.forget_agent(path);
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "choose_downloads_folder" => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.inner.write().unwrap().settings.downloads_folder =
                        folder.to_string_lossy().into_owned();
                    self.persist_settings();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "choose_sync_folder" => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    {
                        let mut g = self.inner.write().unwrap();
                        g.settings.folder_sync_path = Some(folder.to_string_lossy().into_owned());
                        g.settings.folder_sync_enabled = true;
                    }
                    self.persist_settings();
                    self.sync_now();
                }
            }
            "sync_now" => self.sync_now(),
            "check_updates" => self.check_updates_async_with_feedback(true),
            "install_update" => self.install_update_async(),
            "dismiss_update_banner" => {
                let mut g = self.inner.write().unwrap();
                if let Some(rel) = g.latest_release.as_ref() {
                    g.settings.update_hidden_build = Some(rel.version.clone());
                }
                drop(g);
                self.persist_settings();
                self.emit(HostCommand::SyncChromeUi);
            }
            "set_default_browser" => {
                let exe = std::env::current_exe()
                    .ok()
                    .map(|p| p.to_string_lossy().into_owned());
                ProtocolRegistrationService::open_default_apps_settings(exe.as_deref());
                *self.default_browser_cache.write().unwrap() = (
                    ProtocolRegistrationService::is_default_http_browser(),
                    std::time::Instant::now(),
                );
                self.emit(HostCommand::SyncChromeUi);
            }
            "trigger_command" => {
                if let Some(id) = msg.get("commandId").and_then(|v| v.as_str()) {
                    self.execute_command(id);
                }
            }
            "find_in_page" => {
                let q = msg.get("query").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let forward = msg.get("forward").and_then(|v| v.as_bool()).unwrap_or(true);
                let reset = msg.get("reset").and_then(|v| v.as_bool()).unwrap_or(false);
                let tid = {
                    let mut g = self.inner.write().unwrap();
                    g.find_query = q.clone();
                    g.active_tab_id
                };
                if let Some(tab_id) = tid {
                    self.emit(HostCommand::FindInPage {
                        tab_id,
                        query: q,
                        forward,
                        reset,
                    });
                }
            }
            "close_find_bar" => {
                let mut g = self.inner.write().unwrap();
                g.find_bar_open = false;
                g.find_query.clear();
                let tid = g.active_tab_id;
                drop(g);
                if let Some(tab_id) = tid {
                    self.emit(HostCommand::FindInPage {
                        tab_id,
                        query: String::new(),
                        forward: true,
                        reset: true,
                    });
                }
                self.emit(HostCommand::SyncChromeUi);
            }
            "toggle_sidebar_fold" => {
                self.toggle_sidebar_action();
            }
            "set_sidebar_revealed" => {
                let revealed = msg.get("revealed").and_then(|v| v.as_bool()).unwrap_or(false);
                let mut g = self.inner.write().unwrap();
                if g.sidebar_revealed != revealed {
                    g.sidebar_revealed = revealed;
                    drop(g);
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "toggle_curtain" => {
                let (active, tid) = {
                    let mut g = self.inner.write().unwrap();
                    g.curtain_active = !g.curtain_active;
                    (g.curtain_active, g.active_tab_id)
                };
                if let Some(tab_id) = tid {
                    let js = if active {
                        "window.__search?.startCurtain?.(false);"
                    } else {
                        "window.__search?.stopCurtain?.();"
                    };
                    self.emit(HostCommand::ExecuteTabScript {
                        tab_id,
                        script: js.to_string(),
                    });
                }
                self.emit(HostCommand::SyncChromeUi);
            }
            "capture_screenshot" => {
                if let Some(tid) = self.inner.read().unwrap().active_tab_id {
                    self.emit(HostCommand::CapturePageScreenshot {
                        tab_id: tid,
                        mode: brex_ipc::CaptureMode::Visible,
                        clip: None,
                    });
                }
            }
            "start_screenshot_capture" => {
                let raw_mode = msg.get("mode").and_then(|v| v.as_str()).unwrap_or("visible");
                let mode = match raw_mode {
                    "area" => brex_ipc::CaptureMode::Area,
                    "full" | "fullpage" => brex_ipc::CaptureMode::FullPage,
                    _ => brex_ipc::CaptureMode::Visible,
                };
                let active_live = {
                    let g = self.inner.read().unwrap();
                    g.active_tab_id.and_then(|aid| {
                        g.snapshot
                            .tabs
                            .iter()
                            .find(|t| t.id == aid && Self::is_live_web_url(&t.url))
                            .map(|t| t.id)
                    })
                };
                let Some(tab_id) = active_live else {
                    self.inner.write().unwrap().transient_toast = Some(
                        "Open any website first to capture Visible, Area, or Full Page screenshots.".into(),
                    );
                    self.emit(HostCommand::SyncChromeUi);
                    return;
                };
                {
                    let mut g = self.inner.write().unwrap();
                    g.modal_hides_tabs = false;
                    g.modal_open = None;
                    g.live_preview_data_url = None;
                }
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
                if matches!(mode, brex_ipc::CaptureMode::Area) {
                    self.emit(HostCommand::ExecuteTabScript {
                        tab_id,
                        script: "window.__search?.startAreaCapture?.();".to_string(),
                    });
                } else {
                    let this = Arc::clone(self);
                    if let Ok(handle) = tokio::runtime::Handle::try_current() {
                        handle.spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_millis(90)).await;
                            this.emit(HostCommand::CapturePageScreenshot {
                                tab_id,
                                mode,
                                clip: None,
                            });
                        });
                    } else {
                        self.emit(HostCommand::CapturePageScreenshot {
                            tab_id,
                            mode,
                            clip: None,
                        });
                    }
                }
            }
            "copy_screenshot_clipboard" => {
                let data_url = msg.get("dataUrl").and_then(|v| v.as_str());
                let ok = if let Some((bytes, _)) = self.resolve_screenshot_png_bytes(data_url) {
                    brex_win::system::copy_png_to_clipboard(&bytes)
                } else {
                    false
                };
                self.inner.write().unwrap().transient_toast = Some(if ok {
                    "Screenshot copied to clipboard.".into()
                } else {
                    "Could not copy screenshot image to clipboard.".into()
                });
                self.emit(HostCommand::SyncChromeUi);
            }
            "save_screenshot_as" => {
                let data_url = msg.get("dataUrl").and_then(|v| v.as_str());
                if let Some((bytes, default_name)) = self.resolve_screenshot_png_bytes(data_url) {
                    if let Some(dest) = rfd::FileDialog::new()
                        .set_title("Save Screenshot As PNG")
                        .add_filter("PNG Image", &["png"])
                        .set_file_name(&default_name)
                        .save_file()
                    {
                        if std::fs::write(&dest, &bytes).is_ok() {
                            let fname = dest
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(&default_name)
                                .to_string();
                            let dest_str = dest.to_string_lossy().into_owned();
                            {
                                let mut g = self.inner.write().unwrap();
                                if let Some(cap) = g.active_screenshot_capture.as_mut() {
                                    cap.file_name = fname.clone();
                                    cap.saved_path = dest_str.clone();
                                    cap.data_url = format!(
                                        "data:image/png;base64,{}",
                                        base64::engine::general_purpose::STANDARD.encode(&bytes)
                                    );
                                }
                                g.snapshot.downloads.insert(
                                    0,
                                    DownloadEntry {
                                        id: Uuid::new_v4(),
                                        file_name: fname.clone(),
                                        source_url: String::new(),
                                        destination_path: dest_str,
                                        completed_bytes: bytes.len() as u64,
                                        total_bytes: bytes.len() as u64,
                                        state: DownloadState::Completed,
                                        error_description: None,
                                        started_utc: Utc::now(),
                                        is_screenshot: true,
                                    },
                                );
                                g.transient_toast = Some(format!("Saved screenshot: {fname}"));
                            }
                            self.persist_snapshot();
                            self.emit(HostCommand::SyncChromeUi);
                        }
                    }
                }
            }
            "clear_screenshot" => {
                self.inner.write().unwrap().active_screenshot_capture = None;
                self.emit(HostCommand::SyncChromeUi);
            }
            "scan_page_media" => {
                let active_live = {
                    let g = self.inner.read().unwrap();
                    g.active_tab_id.and_then(|aid| {
                        g.snapshot
                            .tabs
                            .iter()
                            .find(|t| t.id == aid && Self::is_live_web_url(&t.url))
                            .map(|t| t.id)
                    })
                };
                if let Some(tid) = active_live {
                    self.emit(HostCommand::ExecuteTabScript {
                        tab_id: tid,
                        script: "window.__searchMediaSniffer?.scan?.();".to_string(),
                    });
                } else {
                    self.inner.write().unwrap().transient_toast =
                        Some("Open a webpage with video, audio, or images to scan media.".into());
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "download_media_url" => {
                let raw_u = msg.get("url").and_then(|v| v.as_str()).unwrap_or("").trim();
                let title = msg
                    .get("title")
                    .or_else(|| msg.get("filename"))
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                let active_tab = self.inner.read().unwrap().active_tab_id;
                if let Some(valid_url) = brex_ipc::PageBridgeMessage::validate_http_url(raw_u) {
                    self.start_media_download(valid_url, title, active_tab);
                } else {
                    self.inner.write().unwrap().transient_toast =
                        Some("Only direct http:// or https:// media links can be downloaded.".into());
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "copy_address_text" => {
                let clean = msg.get("clean").and_then(|v| v.as_bool()).unwrap_or(false);
                let raw = msg
                    .get("text")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        let g = self.inner.read().unwrap();
                        g.active_tab_id
                            .and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id))
                            .map(|t| t.url.clone())
                            .unwrap_or_default()
                    });
                if !raw.trim().is_empty() {
                    let final_text = if clean {
                        brex_core::security::ClickTrackerStripper::strip(raw.trim())
                    } else {
                        raw.trim().to_string()
                    };
                    let ok = brex_win::system::copy_text_to_clipboard(&final_text);
                    self.inner.write().unwrap().transient_toast = Some(if ok {
                        if clean {
                            "Copied clean link to clipboard".into()
                        } else {
                            "Copied address to clipboard".into()
                        }
                    } else {
                        "Unable to copy to clipboard".into()
                    });
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "paste_and_go" => {
                let clip_text = msg
                    .get("text")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .or_else(brex_win::system::read_text_from_clipboard)
                    .unwrap_or_default();
                let trimmed = clip_text.trim().to_string();
                if trimmed.is_empty() {
                    self.inner.write().unwrap().transient_toast =
                        Some("Clipboard has no URL or search text.".into());
                    self.emit(HostCommand::SyncChromeUi);
                } else {
                    self.open_or_navigate_tab(&trimmed, false, false, false, None);
                }
            }
            "translate_page" => {
                let (tid, lang) = {
                    let g = self.inner.read().unwrap();
                    let req_lang = msg
                        .get("targetLang")
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                        .unwrap_or_else(|| g.settings.translate_target_language.clone());
                    (g.active_tab_id, req_lang)
                };
                if let Some(tab_id) = tid {
                    self.emit(HostCommand::TranslateTab {
                        tab_id,
                        target_lang: lang,
                    });
                }
            }
            "clear_toast" => {
                self.inner.write().unwrap().transient_toast = None;
                self.emit(HostCommand::SyncChromeUi);
            }
            "dismiss_tab_error" => {
                let target = msg
                    .get("tabId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .or(source_tab_id)
                    .or_else(|| self.inner.read().unwrap().active_tab_id);
                if let Some(tid) = target {
                    if let Some(t) = self.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == tid) {
                        t.load_error = None;
                    }
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "window_cmd" => {
                let act = msg.get("action").and_then(|v| v.as_str()).unwrap_or("");
                let cmd = match act {
                    "minimize" => WindowCmd::Minimize,
                    "maximize" => WindowCmd::MaximizeRestore,
                    "close" => WindowCmd::Close,
                    "drag" => WindowCmd::DragMove,
                    "fullscreen" => WindowCmd::ToggleFullscreen,
                    _ => return,
                };
                self.emit(HostCommand::WindowAction(cmd));
            }
            "window_resize" => {
                let edge = msg.get("edge").and_then(|v| v.as_str()).unwrap_or("");
                let ht: isize = match edge {
                    "left" => 10,        // HTLEFT
                    "right" => 11,       // HTRIGHT
                    "top" => 12,         // HTTOP
                    "topLeft" => 13,     // HTTOPLEFT
                    "topRight" => 14,    // HTTOPRIGHT
                    "bottom" => 15,      // HTBOTTOM
                    "bottomLeft" => 16,  // HTBOTTOMLEFT
                    "bottomRight" => 17, // HTBOTTOMRIGHT
                    _ => return,
                };
                self.emit(HostCommand::WindowAction(WindowCmd::DragResize(ht)));
            }
            "load_document" => {
                let path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("");
                let tid = msg
                    .get("tabId")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                self.load_and_push_document(path, tid);
            }
            "eval_excel_formula" => {
                let path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("");
                let sheet_idx = msg.get("sheetIndex").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let row = msg.get("row").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let col = msg.get("col").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let formula = msg.get("formula").and_then(|v| v.as_str()).unwrap_or("");
                let req_id = msg.get("reqId").and_then(|v| v.as_str());
                self.eval_excel_formula(path, sheet_idx, row, col, formula, req_id);
            }
            "open_document_dialog" => {
                self.emit(HostCommand::ShowOpenFileDialog);
            }
            "open_document_file" => {
                let in_new_tab = msg.get("newTab").and_then(|v| v.as_bool()).unwrap_or(true);
                if let Some(disk_path) = msg
                    .get("path")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                {
                    let p = std::path::Path::new(disk_path);
                    if p.exists() {
                        self.open_local_path(p, in_new_tab);
                    }
                } else if let (Some(name), Some(b64)) = (
                    msg.get("name").and_then(|v| v.as_str()),
                    msg.get("base64").and_then(|v| v.as_str()),
                ) {
                    self.save_and_open_dropped_document(name, b64, in_new_tab);
                }
            }
            "regenerate_mcp_token" => {
                let tok = crate::mcp::generate_mcp_token();
                {
                    let mut g = self.inner.write().unwrap();
                    g.settings.mcp_auth_token = tok;
                    g.transient_toast = Some("Regenerated local MCP Bearer token.".into());
                }
                self.persist_settings();
                self.sync_mcp_server();
                self.emit(HostCommand::SyncChromeUi);
            }
            "test_mcp_server" => {
                let (enabled, port, active_port) = {
                    let g = self.inner.read().unwrap();
                    (
                        g.settings.mcp_server_enabled,
                        g.settings.mcp_port,
                        g.mcp_listening_port,
                    )
                };
                if !enabled {
                    self.inner.write().unwrap().transient_toast =
                        Some("Enable System MCP Server first to test the endpoint.".into());
                    self.emit(HostCommand::SyncChromeUi);
                } else if active_port.is_none() {
                    self.sync_mcp_server();
                    self.inner.write().unwrap().transient_toast =
                        Some(format!("Starting System MCP Server on 127.0.0.1:{port}..."));
                    self.emit(HostCommand::SyncChromeUi);
                } else {
                    let p = active_port.unwrap_or(port);
                    let this = Arc::clone(self);
                    tokio::spawn(async move {
                        let url = format!("http://127.0.0.1:{p}/health");
                        let msg = match reqwest::get(&url).await {
                            Ok(r) if r.status().is_success() => {
                                format!("MCP HTTP Server healthy at http://127.0.0.1:{p}/mcp")
                            }
                            Ok(r) => format!("MCP Server responded HTTP {}", r.status().as_u16()),
                            Err(e) => format!("MCP Server probe failed: {e}"),
                        };
                        this.inner.write().unwrap().transient_toast = Some(msg);
                        this.emit(HostCommand::SyncChromeUi);
                    });
                }
            }
            "quit_confirmed" => {
                self.persist_all();
                self.emit(HostCommand::QuitApplication);
            }
            other => {
                self.handle_cloud_message(other, &msg);
            }
        }
    }

    /// Saves a captured PNG screenshot to Pictures\Brexzen Search, logs it in Downloads,
    /// stores the preview in BrowserState, and opens Screenshot Studio in Chrome UI.
    pub fn store_captured_screenshot(
        &self,
        tab_id: Uuid,
        mode: brex_ipc::CaptureMode,
        png_bytes: &[u8],
    ) {
        if png_bytes.is_empty() {
            self.inner.write().unwrap().transient_toast =
                Some("Screenshot capture returned empty image.".into());
            self.emit(HostCommand::SyncChromeUi);
            return;
        }
        let pics_dir = pictures_screenshots_dir();
        let _ = std::fs::create_dir_all(&pics_dir);
        let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let mode_label = match mode {
            brex_ipc::CaptureMode::Area => "area",
            brex_ipc::CaptureMode::FullPage => "full",
            brex_ipc::CaptureMode::Visible => "visible",
        };
        let fname = format!("BrexzenShot_{ts}_{mode_label}.png");
        let out_path = super::docs::unique_temp_doc_path(&pics_dir, &fname);
        let final_name = out_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&fname)
            .to_string();
        let write_ok = std::fs::write(&out_path, png_bytes).is_ok();
        let b64 = base64::engine::general_purpose::STANDARD.encode(png_bytes);
        let data_url = format!("data:image/png;base64,{b64}");
        let shot_id = Uuid::new_v4();
        let now_utc = Utc::now().to_rfc3339();

        {
            let mut g = self.inner.write().unwrap();
            let tab_title = g
                .snapshot
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .map(|t| t.display_title().to_string())
                .unwrap_or_else(|| "Captured Page".to_string());
            let saved_path = if write_ok {
                out_path.to_string_lossy().into_owned()
            } else {
                String::new()
            };
            if write_ok {
                g.snapshot.downloads.insert(
                    0,
                    DownloadEntry {
                        id: shot_id,
                        file_name: final_name.clone(),
                        source_url: String::new(),
                        destination_path: saved_path.clone(),
                        completed_bytes: png_bytes.len() as u64,
                        total_bytes: png_bytes.len() as u64,
                        state: DownloadState::Completed,
                        error_description: None,
                        started_utc: Utc::now(),
                        is_screenshot: true,
                    },
                );
            }
            g.active_screenshot_capture = Some(ActiveScreenshotCapture {
                id: shot_id,
                mode: mode_label.to_string(),
                data_url,
                file_name: final_name.clone(),
                saved_path,
                captured_utc: now_utc,
                tab_title,
            });
            g.transient_toast = Some(format!("Captured: {final_name}"));
        }
        self.persist_snapshot();
        self.emit(HostCommand::SyncChromeUi);
        self.emit(HostCommand::FocusChrome);
        self.emit(HostCommand::PushChromeJson(json!({
            "type": "ui_action",
            "action": "open_capture",
        })));
    }

    /// Streams a direct http/https media resource to the Downloads folder with live
    /// progress reporting and immediate cancellation support.
    pub fn start_media_download(
        self: &Arc<Self>,
        url: String,
        suggested_name: Option<String>,
        source_tab_id: Option<Uuid>,
    ) {
        let Some(clean_url) = brex_ipc::PageBridgeMessage::validate_http_url(&url) else {
            self.inner.write().unwrap().transient_toast =
                Some("Invalid media download URL.".into());
            self.emit(HostCommand::SyncChromeUi);
            return;
        };

        let raw_name = derive_media_filename(&clean_url, suggested_name.as_deref());
        let safe_name = super::docs::sanitize_file_name(&raw_name);
        let (downloads_dir, referer_url) = {
            let g = self.inner.read().unwrap();
            let dir = std::path::PathBuf::from(&g.settings.downloads_folder);
            let ref_url = source_tab_id
                .or(g.active_tab_id)
                .and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id))
                .map(|t| t.url.clone())
                .filter(|u| Self::is_live_web_url(u));
            (dir, ref_url)
        };
        let _ = std::fs::create_dir_all(&downloads_dir);
        let dest_path = super::docs::unique_temp_doc_path(&downloads_dir, &safe_name);
        let final_name = dest_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&safe_name)
            .to_string();
        let dest_str = dest_path.to_string_lossy().into_owned();
        let dl_id = Uuid::new_v4();

        {
            let mut g = self.inner.write().unwrap();
            g.snapshot.downloads.insert(
                0,
                DownloadEntry {
                    id: dl_id,
                    file_name: final_name.clone(),
                    source_url: clean_url.clone(),
                    destination_path: dest_str,
                    completed_bytes: 0,
                    total_bytes: 0,
                    state: DownloadState::Downloading,
                    error_description: None,
                    started_utc: Utc::now(),
                    is_screenshot: false,
                },
            );
            g.transient_toast = Some(format!("Downloading {final_name}…"));
        }

        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.media_cancel_flags
            .lock()
            .unwrap()
            .insert(dl_id, Arc::clone(&cancel_flag));
        self.emit(HostCommand::SyncChromeUi);

        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let this = Arc::clone(self);
        handle.spawn(async move {
            use tokio::io::AsyncWriteExt;

            let cleanup_flag = || {
                this.media_cancel_flags.lock().unwrap().remove(&dl_id);
            };
            let client = match reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::limited(8))
                .connect_timeout(std::time::Duration::from_secs(20))
                .timeout(std::time::Duration::from_secs(900))
                .build()
            {
                Ok(c) => c,
                Err(e) => {
                    cleanup_flag();
                    this.finish_media_download_err(dl_id, format!("HTTP client error: {e}"));
                    return;
                }
            };

            let mut req = client.get(&clean_url).header(
                reqwest::header::USER_AGENT,
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) BrexzenSearch/1.0 Chrome/134.0.0.0 Safari/537.36",
            );
            if let Some(ref ref_u) = referer_url {
                req = req.header(reqwest::header::REFERER, ref_u);
            }
            let mut resp = match req.send().await {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    let code = r.status().as_u16();
                    cleanup_flag();
                    this.finish_media_download_err(dl_id, format!("Server returned HTTP {code}"));
                    return;
                }
                Err(e) => {
                    cleanup_flag();
                    this.finish_media_download_err(dl_id, format!("Download request failed: {e}"));
                    return;
                }
            };

            let total_len = resp.content_length().unwrap_or(0);
            if total_len > 0 {
                let mut g = this.inner.write().unwrap();
                if let Some(d) = g.snapshot.downloads.iter_mut().find(|d| d.id == dl_id) {
                    d.total_bytes = total_len;
                }
            }

            let mut file = match tokio::fs::File::create(&dest_path).await {
                Ok(f) => f,
                Err(e) => {
                    cleanup_flag();
                    this.finish_media_download_err(dl_id, format!("Cannot create file: {e}"));
                    return;
                }
            };

            let mut received: u64 = 0;
            let mut last_tick = std::time::Instant::now();
            loop {
                if cancel_flag.load(Ordering::SeqCst) {
                    drop(file);
                    let _ = tokio::fs::remove_file(&dest_path).await;
                    cleanup_flag();
                    this.persist_snapshot();
                    this.emit(HostCommand::SyncChromeUi);
                    return;
                }
                match resp.chunk().await {
                    Ok(Some(chunk)) => {
                        if let Err(e) = file.write_all(&chunk).await {
                            drop(file);
                            let _ = tokio::fs::remove_file(&dest_path).await;
                            cleanup_flag();
                            this.finish_media_download_err(dl_id, format!("Disk write error: {e}"));
                            return;
                        }
                        received += chunk.len() as u64;
                        if last_tick.elapsed().as_millis() >= 150 {
                            last_tick = std::time::Instant::now();
                            {
                                let mut g = this.inner.write().unwrap();
                                if let Some(d) =
                                    g.snapshot.downloads.iter_mut().find(|d| d.id == dl_id)
                                {
                                    d.completed_bytes = received;
                                    if d.total_bytes < received {
                                        d.total_bytes = received;
                                    }
                                }
                            }
                            this.emit(HostCommand::SyncChromeUi);
                        }
                    }
                    Ok(None) => {
                        let _ = file.flush().await;
                        drop(file);
                        cleanup_flag();
                        {
                            let mut g = this.inner.write().unwrap();
                            if let Some(d) = g.snapshot.downloads.iter_mut().find(|d| d.id == dl_id) {
                                d.completed_bytes = received;
                                if d.total_bytes == 0 || d.total_bytes < received {
                                    d.total_bytes = received;
                                }
                                d.state = DownloadState::Completed;
                            }
                            g.transient_toast = Some(format!("Downloaded {final_name}"));
                        }
                        this.persist_snapshot();
                        this.emit(HostCommand::SyncChromeUi);
                        return;
                    }
                    Err(e) => {
                        drop(file);
                        let _ = tokio::fs::remove_file(&dest_path).await;
                        cleanup_flag();
                        this.finish_media_download_err(dl_id, format!("Stream interrupted: {e}"));
                        return;
                    }
                }
            }
        });
    }

    fn finish_media_download_err(&self, dl_id: Uuid, err: String) {
        {
            let mut g = self.inner.write().unwrap();
            if let Some(d) = g.snapshot.downloads.iter_mut().find(|d| d.id == dl_id) {
                if !matches!(d.state, DownloadState::Cancelled) {
                    d.state = DownloadState::Failed;
                    d.error_description = Some(err.clone());
                }
            }
            g.transient_toast = Some(err);
        }
        self.persist_snapshot();
        self.emit(HostCommand::SyncChromeUi);
    }

    fn resolve_screenshot_png_bytes(&self, optional_data_url: Option<&str>) -> Option<(Vec<u8>, String)> {
        let default_name = self
            .inner
            .read()
            .unwrap()
            .active_screenshot_capture
            .as_ref()
            .map(|c| c.file_name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| {
                format!(
                    "BrexzenShot_{}.png",
                    chrono::Local::now().format("%Y%m%d_%H%M%S")
                )
            });

        if let Some(raw_du) = optional_data_url {
            if let Some(b64) = raw_du.strip_prefix("data:image/png;base64,") {
                if b64.len() <= 45_000_000 {
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64.trim()) {
                        if !bytes.is_empty() {
                            return Some((bytes, default_name));
                        }
                    }
                }
            }
        }

        let path = self
            .inner
            .read()
            .unwrap()
            .active_screenshot_capture
            .as_ref()
            .map(|c| c.saved_path.clone())?;
        if path.is_empty() {
            return None;
        }
        std::fs::read(&path).ok().map(|b| (b, default_name))
    }
}

pub(crate) fn pictures_screenshots_dir() -> std::path::PathBuf {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("Pictures")
        .join("Brexzen Search")
}

pub(crate) fn parse_screenshot_region_clip(msg: &Value) -> Option<brex_ipc::ScreenshotClipRect> {
    let x = msg.get("x").and_then(|v| v.as_f64())?;
    let y = msg.get("y").and_then(|v| v.as_f64())?;
    let width = msg.get("width").and_then(|v| v.as_f64())?;
    let height = msg.get("height").and_then(|v| v.as_f64())?;
    let dpr = msg.get("dpr").and_then(|v| v.as_f64()).unwrap_or(1.0);
    if !(x.is_finite()
        && y.is_finite()
        && width.is_finite()
        && height.is_finite()
        && dpr.is_finite())
        || width < 4.0
        || height < 4.0
    {
        return None;
    }
    Some(brex_ipc::ScreenshotClipRect {
        x: x.clamp(0.0, 32768.0),
        y: y.clamp(0.0, 32768.0),
        width: width.clamp(4.0, 16384.0),
        height: height.clamp(4.0, 16384.0),
        scale: dpr.clamp(0.5, 4.0),
    })
}

pub(crate) fn parse_detected_media_items(arr: &[Value]) -> Vec<brex_ipc::DetectedMediaItem> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for entry in arr {
        if out.len() >= 32 {
            break;
        }
        let Some(raw_u) = entry.get("url").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(valid_url) = brex_ipc::PageBridgeMessage::validate_http_url(raw_u) else {
            continue;
        };
        let key = valid_url.to_ascii_lowercase();
        if !seen.insert(key) {
            continue;
        }
        let kind: String = entry
            .get("kind")
            .and_then(|v| v.as_str())
            .unwrap_or("video")
            .chars()
            .take(24)
            .collect();
        let ext: String = entry
            .get("ext")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .take(12)
            .collect();
        let title: String = entry
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .take(140)
            .collect();
        let resolution: String = entry
            .get("resolution")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .take(32)
            .collect();
        out.push(brex_ipc::DetectedMediaItem {
            url: valid_url,
            kind,
            ext,
            title,
            resolution,
        });
    }
    out
}

pub(crate) fn derive_media_filename(url_str: &str, suggested: Option<&str>) -> String {
    const KNOWN_EXTS: &[&str] = &[
        "mp4", "webm", "m4v", "mov", "m3u8", "mpd", "mp3", "m4a", "aac", "ogg", "opus", "wav",
        "flac", "png", "jpg", "jpeg", "webp", "gif", "avif",
    ];
    let has_media_ext = |name: &str| -> Option<String> {
        let (_, ext) = name.rsplit_once('.')?;
        let low = ext.to_ascii_lowercase();
        KNOWN_EXTS.contains(&low.as_str()).then_some(low)
    };

    if let Some(hint) = suggested.map(str::trim).filter(|s| !s.is_empty()) {
        if has_media_ext(hint).is_some() {
            return hint.to_string();
        }
    }
    let url_seg_and_ext = url::Url::parse(url_str).ok().and_then(|u| {
        u.path_segments()
            .and_then(|segs| segs.filter(|s| !s.is_empty()).next_back())
            .map(str::to_string)
    });
    let url_ext = url_seg_and_ext
        .as_deref()
        .and_then(has_media_ext)
        .unwrap_or_else(|| "mp4".to_string());

    if let Some(seg) = url_seg_and_ext.as_deref() {
        if has_media_ext(seg).is_some() && seg.len() <= 96 {
            return seg.to_string();
        }
    }
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    if let Some(hint) = suggested.map(str::trim).filter(|s| !s.is_empty()) {
        format!("{hint}_{stamp}.{url_ext}")
    } else {
        format!("media_{stamp}.{url_ext}")
    }
}
