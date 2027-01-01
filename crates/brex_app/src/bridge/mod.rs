//! Core application state & IPC bridge connecting the native window/engine host
//! to the React/TypeScript browser shell.

mod agent;
mod cloud;
mod commands;
mod docs;
mod messages;
mod scripts;
mod tabs;
pub mod types;

#[cfg(test)]
mod tests;

pub use types::*;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};

use brex_core::color::{OkLabColor, OFFICIAL_SPACE_SWATCH_PAIRS};
use brex_core::commands::{BrowserCommand, CommandRegistry};
use brex_core::models::{
    HistoryVisit, Space, TabItem, TabsLayout,
};
use brex_core::search::{OmniboxRanker, OmniboxSuggestion};
use brex_core::security::SecretProtector;
use brex_data::importers::BrowserImportService;
use brex_data::sqlite::FaviconDbStore;
use brex_data::stores::{ProfileDataManager, VaultStore};
use brex_services::ai::AiClient;
use brex_services::extensions::ExtensionService;
use brex_services::feeds::LiveFolderPoller;
use brex_services::lifecycle::UpdateChecker;
use brex_services::suggestions::SearchSuggester;
use brex_services::sync::{CloudSyncClient, FolderSyncService};
use brex_win::dpapi::DpapiSecretProtector;
use brex_win::hello::WindowsHelloService;
use brex_win::ipc::AgentConsentPromptResult;
use brex_win::system::ProtocolRegistrationService;
use chrono::Utc;
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
struct PersistCoordinator {
    dirty_gen: u64,
    flushed_gen: u64,
    shutdown: bool,
}

pub struct AppState {
    pub data_manager: ProfileDataManager,
    pub vault: Arc<VaultStore>,
    pub favicons: FaviconDbStore,
    pub importer: BrowserImportService,
    pub extensions_svc: ExtensionService,
    pub ai_client: AiClient,
    pub suggester: SearchSuggester,
    pub feed_poller: LiveFolderPoller,
    pub update_checker: UpdateChecker,
    pub sync_service: Mutex<FolderSyncService>,
    pub cloud_sync: Arc<tokio::sync::Mutex<CloudSyncClient>>,
    pub inner: RwLock<BrowserState>,
    pub(super) host_tx: RwLock<Option<mpsc::UnboundedSender<HostCommand>>>,
    pub(super) win_wake: RwLock<Option<Arc<dyn Fn() + Send + Sync>>>,
    pub(super) consent_waiters: Mutex<HashMap<Uuid, oneshot::Sender<AgentConsentPromptResult>>>,
    pub tab_zoom_levels: RwLock<HashMap<Uuid, f64>>,
    pub(super) default_browser_cache: RwLock<(bool, std::time::Instant)>,
    pub(super) hello_available_cache: RwLock<Option<bool>>,
    pub sleeping_since: RwLock<HashMap<Uuid, chrono::DateTime<Utc>>>,
    pub doc_sheets_cache: Mutex<HashMap<String, Vec<brex_core::documents::DocumentSheet>>>,
    pub(super) mcp_shutdown: Mutex<Option<tokio::sync::watch::Sender<bool>>>,
    pub mcp_sse_clients: Mutex<HashMap<String, mpsc::UnboundedSender<String>>>,
    persist_gate: Arc<(Mutex<PersistCoordinator>, Condvar)>,
    commands_cache: Mutex<Option<(HashMap<String, String>, Value)>>,
    pub media_cancel_flags: Mutex<HashMap<Uuid, Arc<std::sync::atomic::AtomicBool>>>,
}

impl Drop for AppState {
    fn drop(&mut self) {
        let (lock, cv) = &*self.persist_gate;
        if let Ok(mut st) = lock.lock() {
            st.shutdown = true;
            cv.notify_all();
        }
    }
}

impl AppState {
    pub fn initialize(custom_root: Option<PathBuf>) -> Arc<Self> {
        let data_manager = ProfileDataManager::new(custom_root);
        let protector: Arc<dyn SecretProtector> = Arc::new(DpapiSecretProtector);
        let vault = Arc::new(VaultStore::new(data_manager.vault_path(), protector.clone()));
        let favicons = FaviconDbStore::new(data_manager.favicons_db_path())
            .expect("initialize favicons sqlite db");
        let importer = BrowserImportService::new(protector);
        let extensions_svc = ExtensionService::new(data_manager.extensions_dir());

        let settings = data_manager.load_settings();
        let profiles = data_manager.load_profiles();
        let active_profile_id = profiles[0].id;
        let mut snapshot = data_manager.load_profile_snapshot(active_profile_id);
        let mut repaired_window_rect = false;
        for w in &mut snapshot.windows {
            if w.left <= -30000 || w.top <= -30000 || w.width < 480 || w.height < 320 {
                w.left = 80;
                w.top = 60;
                w.width = 1320;
                w.height = 860;
                repaired_window_rect = true;
            }
        }
        if repaired_window_rect {
            data_manager.save_profile_snapshot(active_profile_id, &snapshot);
        }
        let search_sites = data_manager.load_search_sites();
        let keywords = data_manager.load_keywords();
        let extensions = data_manager.load_extensions();
        let contact_card = data_manager.load_contact_card();
        let shortcut_overrides = data_manager.load_shortcut_overrides();
        let detected_browsers = Vec::new();

        if snapshot.spaces.is_empty() {
            snapshot.spaces.push(Space::new(active_profile_id, "Personal"));
        }
        let active_space_id = snapshot.spaces[0].id;

        if settings.start_with_fresh_window {
            snapshot.tabs.retain(|t| t.is_pinned);
            snapshot.splits.clear();
        }

        // Ensure at least one active tab in current space if needed
        let mut active_tab_id = snapshot
            .windows
            .first()
            .and_then(|w| w.active_tab_id)
            .filter(|id| snapshot.tabs.iter().any(|t| t.id == *id));

        if active_tab_id.is_none() {
            if let Some(existing) = snapshot.tabs.iter().find(|t| t.space_id == active_space_id) {
                active_tab_id = Some(existing.id);
            } else {
                let fresh = TabItem::new(active_space_id, "");
                let id = fresh.id;
                snapshot.tabs.push(fresh);
                active_tab_id = Some(id);
            }
        }

        let active_window_id = snapshot
            .windows
            .first()
            .map(|w| w.id)
            .unwrap_or_else(Uuid::new_v4);

        let sync_svc = FolderSyncService::new(None);
        let mut cloud_client = CloudSyncClient::new();
        let saved_cloud_sess = vault.get_cloud_sync_session();
        cloud_client.load_session_json(saved_cloud_sess.as_deref());
        let initial_cloud_status = cloud_client.status(&settings.cloud_sync_endpoint);
        let sidebar_hides_until_edge = settings.sidebar_hides_until_edge;
        let state = BrowserState {
            settings,
            profiles,
            active_profile_id,
            snapshot,
            active_space_id,
            active_tab_id,
            active_window_id,
            recent_tab_history: VecDeque::from(active_tab_id.into_iter().collect::<Vec<_>>()),
            closed_tab_stack: Vec::new(),
            search_sites,
            keywords,
            extensions,
            contact_card,
            shortcut_overrides,
            arc_setup_snapshot: None,
            detected_browsers,
            sidebar_folded: sidebar_hides_until_edge,
            sidebar_revealed: false,
            pre_fold_layout: None,
            dusk_paused: false,
            curtain_active: false,
            media_tab_id: None,
            media_paused: false,
            agent_session_count: 0,
            live_preview_data_url: None,
            peek_url: None,
            peek_title: String::new(),
            ai_messages: Vec::new(),
            space_ai_messages: HashMap::new(),
            ai_streaming: false,
            ai_stream_buffer: String::new(),
            ai_page_context_title: String::new(),
            ai_page_context_url: String::new(),
            ai_page_text: String::new(),
            ai_page_injection_warning: false,
            suggested_link_rule: None,
            latest_release: None,
            update_status: "idle".to_string(),
            update_error: None,
            update_last_checked: None,
            update_ready_path: None,
            modal_open: None,
            find_bar_open: false,
            find_query: String::new(),
            dev_bar_open: false,
            style_editor_open: false,
            hovered_link: String::new(),
            transient_toast: None,
            is_fullscreen: false,
            is_maximized: false,
            stage_rect: RectSpec {
                x: 248,
                y: 8,
                width: 1000,
                height: 760,
            },
            pane_rects: HashMap::new(),
            devtools_tabs: std::collections::HashSet::new(),
            devtools_rect: None,
            shell_cutouts: Vec::new(),
            modal_hides_tabs: false,
            last_page_snapshots: HashMap::new(),
            tab_blocked_counts: HashMap::new(),
            tab_detected_media: HashMap::new(),
            active_screenshot_capture: None,
            sync_last_synced: None,
            sync_last_error: None,
            sync_other_devices: Vec::new(),
            cloud_sync_status: initial_cloud_status,
            cloud_save_code_reveal: None,
            consent_queue: Vec::new(),
            import_preview_cache: None,
            revealed_credentials: HashMap::new(),
            mcp_listening_port: None,
            cli_mcp_port: None,
            mcp_generation: 0,
            mcp_error: None,
            mcp_request_count: 0,
            remote_debug_active_port: None,
            remote_debug_engine: if cfg!(target_os = "linux") {
                "webkitgtk".to_string()
            } else if cfg!(feature = "lite-webview2") {
                "webview2".to_string()
            } else {
                "chromium-cef".to_string()
            },
            current_exe_path: std::env::current_exe()
                .ok()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };

        let is_default = ProtocolRegistrationService::is_default_http_browser();
        let persist_gate = Arc::new((Mutex::new(PersistCoordinator::default()), Condvar::new()));

        let app = Arc::new(Self {
            data_manager,
            vault,
            favicons,
            importer,
            extensions_svc,
            ai_client: AiClient::new(),
            suggester: SearchSuggester::new(),
            feed_poller: LiveFolderPoller::new(),
            update_checker: UpdateChecker::new(),
            sync_service: Mutex::new(sync_svc),
            cloud_sync: Arc::new(tokio::sync::Mutex::new(cloud_client)),
            inner: RwLock::new(state),
            host_tx: RwLock::new(None),
            win_wake: RwLock::new(None),
            consent_waiters: Mutex::new(HashMap::new()),
            tab_zoom_levels: RwLock::new(HashMap::new()),
            default_browser_cache: RwLock::new((is_default, std::time::Instant::now())),
            hello_available_cache: RwLock::new(None),
            sleeping_since: RwLock::new(HashMap::new()),
            doc_sheets_cache: Mutex::new(HashMap::new()),
            mcp_shutdown: Mutex::new(None),
            mcp_sse_clients: Mutex::new(HashMap::new()),
            persist_gate: Arc::clone(&persist_gate),
            commands_cache: Mutex::new(None),
            media_cancel_flags: Mutex::new(HashMap::new()),
        });

        // Probe slower OS/WinRT checks (Windows Hello & installed browsers) off the cold-start critical path.
        {
            let weak_app = Arc::downgrade(&app);
            let _ = std::thread::Builder::new()
                .name("brex-boot-probe".into())
                .spawn(move || {
                    let hello = WindowsHelloService::is_available();
                    let Some(strong) = weak_app.upgrade() else { return; };
                    *strong.hello_available_cache.write().unwrap() = Some(hello);
                    let browsers = strong.importer.detect_installed_browsers();
                    strong.inner.write().unwrap().detected_browsers = browsers;
                });
        }

        // Background coalesced snapshot persistence worker (~350ms debounce so UI & tab switching stay lock-free).
        {
            let weak_app = Arc::downgrade(&app);
            let gate = Arc::clone(&persist_gate);
            let _ = std::thread::Builder::new()
                .name("brex-persist".into())
                .spawn(move || {
                    let (lock, cv) = &*gate;
                    loop {
                        let target_gen = {
                            let mut st = lock.lock().unwrap();
                            while st.dirty_gen <= st.flushed_gen && !st.shutdown {
                                st = cv.wait(st).unwrap();
                            }
                            if st.shutdown {
                                return;
                            }
                            let (after, _) = cv
                                .wait_timeout_while(st, std::time::Duration::from_millis(350), |s| !s.shutdown)
                                .unwrap();
                            if after.shutdown {
                                return;
                            }
                            after.dirty_gen
                        };

                        let Some(strong) = weak_app.upgrade() else { return; };
                        let (pid, snap) = {
                            let g = strong.inner.read().unwrap();
                            (g.active_profile_id, g.snapshot.clone())
                        };
                        strong.data_manager.save_profile_snapshot(pid, &snap);
                        let mut st = lock.lock().unwrap();
                        if target_gen > st.flushed_gen {
                            st.flushed_gen = target_gen;
                        }
                    }
                });
        }

        app
    }

    /// Parses `--mcp-port=<N>` and `--enable-mcp` CLI flags so GUI binaries respect explicit test/runtime overrides.
    pub fn apply_cli_mcp_flags(&self, args: &[String]) {
        let cli_port = args
            .iter()
            .find_map(|a| a.strip_prefix("--mcp-port="))
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|&p| p >= 1024);
        let cli_enable = args.iter().any(|a| a == "--enable-mcp");
        if cli_port.is_none() && !cli_enable {
            return;
        }
        let mut g = self.inner.write().unwrap();
        if let Some(p) = cli_port {
            g.cli_mcp_port = Some(p);
        }
        if cli_enable {
            g.settings.mcp_server_enabled = true;
        }
    }

    pub fn attach_host(
        &self,
        tx: mpsc::UnboundedSender<HostCommand>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) {
        *self.host_tx.write().unwrap() = Some(tx);
        *self.win_wake.write().unwrap() = Some(wake);
    }

    pub fn emit(&self, cmd: HostCommand) {
        if let Some(ref tx) = *self.host_tx.read().unwrap() {
            let _ = tx.send(cmd);
        }
        if let Some(ref wake) = *self.win_wake.read().unwrap() {
            wake();
        }
    }

    pub fn persist_all(&self) {
        let (pid, snap, settings, profiles, sites, keywords, exts, card, shortcuts) = {
            let g = self.inner.read().unwrap();
            (
                g.active_profile_id,
                g.snapshot.clone(),
                g.settings.clone(),
                g.profiles.clone(),
                g.search_sites.clone(),
                g.keywords.clone(),
                g.extensions.clone(),
                g.contact_card.clone(),
                g.shortcut_overrides.clone(),
            )
        };
        let (lock, _) = &*self.persist_gate;
        let gen = {
            let mut st = lock.lock().unwrap();
            st.dirty_gen = st.dirty_gen.saturating_add(1);
            st.dirty_gen
        };
        self.data_manager.save_settings(&settings);
        self.data_manager.save_profiles(&profiles);
        self.data_manager.save_profile_snapshot(pid, &snap);
        self.data_manager.save_search_sites(&sites);
        self.data_manager.save_keywords(&keywords);
        self.data_manager.save_extensions(&exts);
        self.data_manager.save_contact_card(&card);
        self.data_manager.save_shortcut_overrides(&shortcuts);
        if let Ok(mut st) = lock.lock() {
            if gen > st.flushed_gen {
                st.flushed_gen = gen;
            }
        }
    }

    pub fn persist_snapshot(&self) {
        let (lock, cv) = &*self.persist_gate;
        if let Ok(mut st) = lock.lock() {
            st.dirty_gen = st.dirty_gen.saturating_add(1);
            cv.notify_one();
        }
    }

    pub fn persist_settings(&self) {
        let settings = self.inner.read().unwrap().settings.clone();
        self.data_manager.save_settings(&settings);
    }

    fn swatches_json() -> &'static Value {
        static SWATCHES: OnceLock<Value> = OnceLock::new();
        SWATCHES.get_or_init(|| {
            Value::Array(
                OFFICIAL_SPACE_SWATCH_PAIRS
                    .iter()
                    .map(|(theme, n, hex, sec)| {
                        json!({ "theme": theme, "name": n, "hex": hex, "secondary": sec })
                    })
                    .collect(),
            )
        })
    }

    fn commands_value_for(&self, overrides: &HashMap<String, String>) -> Value {
        let mut cache = self.commands_cache.lock().unwrap();
        if let Some((ref cached_ovr, ref cached_val)) = *cache {
            if cached_ovr == overrides {
                return cached_val.clone();
            }
        }
        let effective = CommandRegistry::build_effective_shortcuts(Some(overrides));
        let dtos: Vec<CommandDto> = CommandRegistry::all()
            .iter()
            .map(|c| CommandDto {
                id: c.id,
                title: c.title,
                section: c.section.to_string(),
                default_shortcut: c.default_shortcut,
                effective_shortcut: effective
                    .get(c.id)
                    .cloned()
                    .unwrap_or_else(|| c.default_shortcut.to_string()),
            })
            .collect();
        let val = serde_json::to_value(dtos).unwrap_or_else(|_| Value::Array(Vec::new()));
        *cache = Some((overrides.clone(), val.clone()));
        val
    }

    pub fn compute_state_json(&self) -> Value {
        let g = self.inner.read().unwrap();
        let active_space = g
            .snapshot
            .spaces
            .iter()
            .find(|s| s.id == g.active_space_id)
            .cloned()
            .unwrap_or_else(|| g.snapshot.spaces[0].clone());

        let is_dark = brex_win::system::is_look_dark(g.settings.look);
        let (wash_start, wash_end, wash_opacity) = OkLabColor::resolve_adaptive_wash_level(
            &active_space.colour_hex,
            active_space.contrast_level,
            is_dark,
        );

        let commands_val = self.commands_value_for(&g.shortcut_overrides);
        let (raw_creds, ai_keys_configured, trusted_agents) = self.vault.snapshot_summary();
        let creds_summary: Vec<CredentialSummary> = raw_creds
            .into_iter()
            .map(|(id, host, username, created_utc, last_used_utc)| CredentialSummary {
                id,
                host,
                username,
                created_utc: created_utc.to_rfc3339(),
                last_used_utc: last_used_utc.to_rfc3339(),
            })
            .collect();
        let swatches = Self::swatches_json();

        let is_default_browser = {
            let mut cache = self.default_browser_cache.write().unwrap();
            if cache.1.elapsed().as_secs() >= 30 {
                cache.0 = ProtocolRegistrationService::is_default_http_browser();
                cache.1 = std::time::Instant::now();
            }
            cache.0
        };
        let hello_avail = self.hello_available_cache.read().unwrap().unwrap_or(false);

        let media_tab = g
            .snapshot
            .tabs
            .iter()
            .find(|t| t.is_playing_audio)
            .or_else(|| {
                g.media_tab_id.and_then(|mid| {
                    g.snapshot
                        .tabs
                        .iter()
                        .find(|t| t.id == mid && Self::is_live_web_url(&t.url))
                })
            });

        let history_slice: &[HistoryVisit] = if g.snapshot.history.len() > 250 {
            &g.snapshot.history[..250]
        } else {
            &g.snapshot.history
        };

        json!({
            "version": APP_VERSION,
            "settings": g.settings,
            "profiles": g.profiles,
            "activeProfileId": g.active_profile_id,
            "spaces": g.snapshot.spaces,
            "activeSpaceId": g.active_space_id,
            "resolvedWash": ResolvedSpaceWash {
                start_hex: wash_start,
                end_hex: wash_end,
                opacity: wash_opacity,
            },
            "officialSwatches": swatches,
            "tabs": g.snapshot.tabs,
            "activeTabId": g.active_tab_id,
            "pinFolders": g.snapshot.pin_folders,
            "tabGroups": g.snapshot.tab_groups,
            "splits": g.snapshot.splits,
            "meetings": g.snapshot.meetings,
            "splitPresets": g.snapshot.split_presets,
            "decks": g.snapshot.decks,
            "suggestedLinkRule": g.suggested_link_rule,
            "bookmarks": g.snapshot.bookmarks,
            "history": history_slice,
            "archive": g.snapshot.archive,
            "downloads": g.snapshot.downloads,
            "veilRules": g.snapshot.veil_rules,
            "siteStyles": g.snapshot.site_styles,
            "sitePermissions": g.snapshot.site_permissions,
            "searchSites": g.search_sites,
            "keywords": g.keywords,
            "extensions": g.extensions,
            "contactCard": g.contact_card,
            "shortcutOverrides": g.shortcut_overrides,
            "commands": commands_val,
            "detectedBrowsers": g.detected_browsers,
            "importPreview": g.import_preview_cache,
            "credentialsSummary": creds_summary,
            "revealedCredentials": g.revealed_credentials,
            "trustedAgents": trusted_agents,
            "aiKeysConfigured": ai_keys_configured,
            "blockedCounts": g.tab_blocked_counts,
            "aiMessages": g.ai_messages,
            "aiStreaming": g.ai_streaming,
            "aiStreamBuffer": g.ai_stream_buffer,
            "aiPageContext": {
                "title": g.ai_page_context_title,
                "url": g.ai_page_context_url,
                "injectionWarning": g.ai_page_injection_warning,
            },
            "sidebarFolded": g.sidebar_folded,
            "sidebarRevealed": g.sidebar_revealed,
            "duskPaused": g.dusk_paused,
            "curtainActive": g.curtain_active,
            "mediaPlayer": media_tab.map(|t| json!({
                "tabId": t.id,
                "title": t.display_title(),
                "url": t.url,
                "isPlaying": t.is_playing_audio,
                "isMuted": t.is_muted,
            })),
            "agentSessionCount": g.agent_session_count,
            "livePreviewDataUrl": if g.modal_open.is_some() { &g.live_preview_data_url } else { &None },
            "peekUrl": g.peek_url,
            "peekTitle": g.peek_title,
            "devtoolsTabs": if cfg!(feature = "cef-engine") {
                g.devtools_tabs.iter().copied().collect::<Vec<_>>()
            } else {
                Vec::new()
            },
            "modalOpen": g.modal_open,
            "findBarOpen": g.find_bar_open,
            "findQuery": g.find_query,
            "devBarOpen": g.dev_bar_open,
            "styleEditorOpen": g.style_editor_open,
            "hoveredLink": g.hovered_link,
            "transientToast": g.transient_toast,
            "consentQueue": g.consent_queue,
            "detectedMedia": g
                .active_tab_id
                .and_then(|id| g.tab_detected_media.get(&id))
                .cloned()
                .unwrap_or_default(),
            "capturedScreenshot": g.active_screenshot_capture,
            "latestRelease": g.latest_release.as_ref().map(|r| ReleaseDto {
                version: r.version.clone(),
                build: r.build.clone(),
                download_url: r.download_url.clone(),
                html_url: r.html_url.clone(),
                asset_name: r.asset_name.clone(),
                notes: r.notes.clone(),
            }),
            "updateStatus": g.update_status,
            "updateError": g.update_error,
            "updateLastChecked": g.update_last_checked,
            "updateReadyToInstall": g.update_ready_path.is_some(),
            "isDefaultBrowser": is_default_browser,
            "isWindowsHelloAvailable": hello_avail,
            "arcPresetActive": g.arc_setup_snapshot.is_some(),
            "isFullscreen": g.is_fullscreen,
            "isMaximized": g.is_maximized,
            "syncStatus": {
                "lastSynced": g.sync_last_synced,
                "lastError": g.sync_last_error,
                "otherDevices": g.sync_other_devices,
            },
            "cloudSync": g.cloud_sync_status,
            "cloudSaveCodeReveal": g.cloud_save_code_reveal,
            "recentTabOrder": g.recent_tab_history.iter().copied().collect::<Vec<_>>(),
            "mcpRuntime": {
                "listeningPort": g.mcp_listening_port,
                "error": g.mcp_error,
                "requestCount": g.mcp_request_count,
                "remoteDebugActivePort": g.remote_debug_active_port,
                "remoteDebugEngine": g.remote_debug_engine,
                "executablePath": g.current_exe_path,
                "os": std::env::consts::OS,
            },
        })
    }

    /// Toggles sidebar visibility or collapses to Icons-only mode when enabled.
    pub(super) fn toggle_sidebar_action(&self) {
        let mut persist = false;
        {
            let mut g = self.inner.write().unwrap();
            if g.settings.fold_to_icons_only && !g.settings.sidebar_hides_until_edge {
                if g.settings.tabs_layout == TabsLayout::Icons {
                    g.settings.tabs_layout = g.pre_fold_layout.take().unwrap_or(TabsLayout::Left);
                } else {
                    g.pre_fold_layout = Some(g.settings.tabs_layout);
                    g.settings.tabs_layout = TabsLayout::Icons;
                }
                g.sidebar_folded = false;
                g.sidebar_revealed = false;
                persist = true;
            } else {
                g.sidebar_folded = !g.sidebar_folded;
                if !g.sidebar_folded {
                    g.sidebar_revealed = false;
                }
            }
        }
        if persist {
            self.persist_settings();
        }
        self.emit_layout_sync();
        self.emit(HostCommand::SyncChromeUi);
    }

    pub fn resolve_omnibox(&self, query: &str, suggestions_from_engine: Option<Vec<String>>) -> Vec<OmniboxSuggestion> {
        let g = self.inner.read().unwrap();
        let active_private = g
            .active_tab_id
            .and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id))
            .map(|t| t.is_private)
            .unwrap_or(false);
        let cmds: Vec<BrowserCommand> = CommandRegistry::all().to_vec();
        let mut ranked = OmniboxRanker::rank(
            query,
            &g.snapshot.tabs,
            &g.snapshot.bookmarks,
            &g.snapshot.history,
            &cmds,
            &g.settings,
            active_private,
            suggestions_from_engine.as_deref(),
        );
        if let Some(site) = OmniboxRanker::match_site_prefix(query, &g.search_sites, &g.keywords) {
            if let Some(sp) = query.trim().find(' ') {
                let term = query.trim()[sp + 1..].trim();
                if !term.is_empty() {
                    let enc: String = url::form_urlencoded::byte_serialize(term.as_bytes()).collect();
                    let target = site.template.replace("%s", &enc);
                    if ranked.first().map(|r| r.target != target).unwrap_or(true) {
                        ranked.insert(
                            0,
                            OmniboxSuggestion {
                                kind: brex_core::search::SuggestionKind::SiteSearch,
                                title: format!("Search {} for \"{term}\"", site.name),
                                subtitle: target.clone(),
                                target,
                                score: 500.0,
                                tab_id: None,
                                command_id: None,
                            },
                        );
                    }
                }
            }
        }
        ranked
    }

}
