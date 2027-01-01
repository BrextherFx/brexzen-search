//! Core bridge DTOs, window/host command enums, and mutable BrowserState schema.

use std::collections::{HashMap, HashSet, VecDeque};

use brex_core::models::{
    AppSettings, ArchivedTab, ArcSetupSnapshot, ExtensionInfo, KeywordShortcut, Profile,
    ProfileDataSnapshot, SearchSite, TabsLayout, UserContactCard,
};
use brex_core::search::OmniboxSuggestion;
use brex_data::importers::{DetectedBrowserSource, ImportPreview};
use brex_services::ai::AiChatMessage;
use brex_services::lifecycle::AppReleaseInfo;
use brex_services::sync::CloudSyncPublicStatus;
use brex_win::ipc::AgentPageSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::oneshot;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectSpec {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaneBoundsSpec {
    pub tab_id: Uuid,
    pub rect: RectSpec,
    pub active: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum WindowCmd {
    Minimize,
    MaximizeRestore,
    Close,
    DragMove,
    DragResize(isize),
    ToggleFullscreen,
    ActivateMain,
}

pub enum HostCommand {
    SyncChromeUi,
    FocusChrome,
    DeliverOmniboxResults {
        request_id: u64,
        results: Vec<OmniboxSuggestion>,
    },
    EnsureTabLoaded {
        tab_id: Uuid,
        space_id: Uuid,
        profile_id: Uuid,
        url: String,
        is_private: bool,
        reload_from_origin: bool,
    },
    CloseTabWebView {
        tab_id: Uuid,
    },
    CaptureTabPreview {
        tab_id: Uuid,
    },
    ExecuteTabScript {
        tab_id: Uuid,
        script: String,
    },
    FindInPage {
        tab_id: Uuid,
        query: String,
        forward: bool,
        reset: bool,
    },
    TabGoBack {
        tab_id: Uuid,
    },
    TabGoForward {
        tab_id: Uuid,
    },
    TabReload {
        tab_id: Uuid,
        ignore_cache: bool,
    },
    StopTabLoading {
        tab_id: Uuid,
    },
    SetTabMuted {
        tab_id: Uuid,
        muted: bool,
    },
    SetTabZoom {
        tab_id: Uuid,
        zoom: f64,
    },
    OpenDevTools {
        tab_id: Uuid,
        open_console: bool,
        docked: bool,
        dock_rect: Option<RectSpec>,
    },
    CloseDevTools {
        tab_id: Uuid,
    },
    ExportTabPdf {
        tab_id: Uuid,
        dest_path: String,
    },
    PrintTab {
        tab_id: Uuid,
    },
    TrySuspendTab {
        tab_id: Uuid,
    },
    DiscardTabWebView {
        tab_id: Uuid,
    },
    ResumeTab {
        tab_id: Uuid,
    },
    PushChromeJson(Value),
    UpdateLayout {
        panes: Vec<PaneBoundsSpec>,
        peek: Option<(String, RectSpec)>,
        side_panel: Option<(String, RectSpec)>,
        devtools: Option<(Uuid, RectSpec)>,
        modal_hides_tabs: bool,
        cutouts: Vec<RectSpec>,
    },
    FocusTab {
        tab_id: Uuid,
    },
    OpenLittleWindow {
        url: String,
        title: String,
    },
    OpenFloatWindow {
        url: String,
        title: String,
    },
    ControlDownload {
        download_id: Uuid,
        action: brex_core::models::DownloadControlAction,
    },
    ToggleGlobalLauncher,
    WindowAction(WindowCmd),
    QuitApplication,
    ShowOpenFileDialog,
    AgentReadPage {
        tab_id: Uuid,
        reply: oneshot::Sender<Option<AgentPageSnapshot>>,
    },
    AgentWaitFor {
        tab_id: Uuid,
        selector: Option<String>,
        text: Option<String>,
        timeout_ms: u32,
        reply: oneshot::Sender<bool>,
    },
    AgentAct {
        tab_id: Uuid,
        action: String,
        selector: String,
        value: Option<String>,
        reply: oneshot::Sender<(bool, String)>,
    },
    AgentEvalJs {
        tab_id: Uuid,
        script: String,
        reply: oneshot::Sender<Result<String, String>>,
    },
    ApplyDuskAllTabs,
    CaptureTabScreenshot {
        tab_id: Uuid,
    },
    CapturePageScreenshot {
        tab_id: Uuid,
        mode: brex_ipc::CaptureMode,
        clip: Option<brex_ipc::ScreenshotClipRect>,
    },
    TranslateTab {
        tab_id: Uuid,
        target_lang: String,
    },
    RefreshAiPageContext {
        tab_id: Uuid,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialSummary {
    pub id: Uuid,
    pub host: String,
    pub username: String,
    pub created_utc: String,
    pub last_used_utc: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingConsentModal {
    pub request_id: Uuid,
    pub client_name: String,
    pub executable_path: String,
    pub is_signed: bool,
    pub signer_name: Option<String>,
    pub verification_status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSpaceWash {
    pub start_hex: String,
    pub end_hex: String,
    pub opacity: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandDto {
    pub id: &'static str,
    pub title: &'static str,
    pub section: String,
    pub default_shortcut: &'static str,
    pub effective_shortcut: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseDto {
    pub version: String,
    pub build: String,
    pub download_url: Option<String>,
    pub html_url: Option<String>,
    pub asset_name: Option<String>,
    pub notes: Option<String>,
}

pub struct BrowserState {
    pub settings: AppSettings,
    pub profiles: Vec<Profile>,
    pub active_profile_id: Uuid,
    pub snapshot: ProfileDataSnapshot,
    pub active_space_id: Uuid,
    pub active_tab_id: Option<Uuid>,
    pub active_window_id: Uuid,
    pub recent_tab_history: VecDeque<Uuid>,
    pub closed_tab_stack: Vec<ArchivedTab>,
    pub search_sites: Vec<SearchSite>,
    pub keywords: Vec<KeywordShortcut>,
    pub extensions: Vec<ExtensionInfo>,
    pub contact_card: UserContactCard,
    pub shortcut_overrides: HashMap<String, String>,
    pub arc_setup_snapshot: Option<ArcSetupSnapshot>,
    pub detected_browsers: Vec<DetectedBrowserSource>,
    pub sidebar_folded: bool,
    pub sidebar_revealed: bool,
    pub pre_fold_layout: Option<TabsLayout>,
    pub dusk_paused: bool,
    pub curtain_active: bool,
    pub media_tab_id: Option<Uuid>,
    pub media_paused: bool,
    pub agent_session_count: usize,
    pub live_preview_data_url: Option<String>,
    pub peek_url: Option<String>,
    pub peek_title: String,
    pub ai_messages: Vec<AiChatMessage>,
    pub space_ai_messages: HashMap<Uuid, Vec<AiChatMessage>>,
    pub ai_streaming: bool,
    pub ai_stream_buffer: String,
    pub ai_page_context_title: String,
    pub ai_page_context_url: String,
    pub ai_page_text: String,
    pub ai_page_injection_warning: bool,
    pub suggested_link_rule: Option<Value>,
    pub latest_release: Option<AppReleaseInfo>,
    pub update_status: String,
    pub update_error: Option<String>,
    pub update_last_checked: Option<String>,
    pub update_ready_path: Option<String>,
    pub modal_open: Option<String>,
    pub find_bar_open: bool,
    pub find_query: String,
    pub dev_bar_open: bool,
    pub style_editor_open: bool,
    pub hovered_link: String,
    pub transient_toast: Option<String>,
    pub is_fullscreen: bool,
    pub is_maximized: bool,
    pub stage_rect: RectSpec,
    pub pane_rects: HashMap<Uuid, RectSpec>,
    pub devtools_tabs: HashSet<Uuid>,
    pub devtools_rect: Option<(Uuid, RectSpec)>,
    pub shell_cutouts: Vec<RectSpec>,
    pub modal_hides_tabs: bool,
    pub last_page_snapshots: HashMap<Uuid, (String, String, String)>,
    pub tab_blocked_counts: HashMap<Uuid, u32>,
    pub sync_last_synced: Option<String>,
    pub sync_last_error: Option<String>,
    pub sync_other_devices: Vec<String>,
    pub cloud_sync_status: CloudSyncPublicStatus,
    pub cloud_save_code_reveal: Option<String>,
    pub consent_queue: Vec<PendingConsentModal>,
    pub import_preview_cache: Option<ImportPreview>,
    pub revealed_credentials: HashMap<Uuid, String>,
    pub mcp_listening_port: Option<u16>,
    pub cli_mcp_port: Option<u16>,
    pub mcp_generation: u64,
    pub mcp_error: Option<String>,
    pub mcp_request_count: u64,
    pub remote_debug_active_port: Option<u16>,
    pub remote_debug_engine: String,
    pub current_exe_path: String,
    pub tab_detected_media: HashMap<Uuid, Vec<brex_ipc::DetectedMediaItem>>,
    pub active_screenshot_capture: Option<ActiveScreenshotCapture>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveScreenshotCapture {
    pub id: Uuid,
    pub mode: String,
    pub data_url: String,
    pub file_name: String,
    pub saved_path: String,
    pub captured_utc: String,
    pub tab_title: String,
}

impl BrowserState {
    /// Clears transient per-session/per-profile state before switching or creating a profile.
    pub fn clear_ephemeral_profile_state(&mut self) {
        self.recent_tab_history.clear();
        self.closed_tab_stack.clear();
        self.peek_url = None;
        self.ai_messages.clear();
        self.space_ai_messages.clear();
        self.ai_page_context_title.clear();
        self.ai_page_context_url.clear();
        self.ai_page_text.clear();
        self.ai_page_injection_warning = false;
        self.suggested_link_rule = None;
        self.last_page_snapshots.clear();
        self.tab_blocked_counts.clear();
        self.tab_detected_media.clear();
        self.active_screenshot_capture = None;
        self.consent_queue.clear();
        self.import_preview_cache = None;
        self.revealed_credentials.clear();
        self.cloud_save_code_reveal = None;
    }
}
