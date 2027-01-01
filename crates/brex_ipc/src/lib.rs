//! Typed IPC contracts connecting:
//! - React / TypeScript Chrome UI (`brex://app/`) <-> Rust (`ShellClientMessage` / `HostStateEvent`)
//! - Untrusted Web Pages (`window.brexPage`) <-> Rust (`PageBridgeMessage`)
//! - `brex_browser` Engine Abstraction <-> `brex_chromium` CEF Runtime (`EngineCommand` / `EngineEvent`)

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use brex_core::models::{
    AppearanceLook, DownloadControlAction, DownloadState, GlassStyle, PermissionChoice,
};
use brex_core::search::OmniboxSuggestion;

/// Pixel rectangle relative to the parent browser window client area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RectBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Active web pane rectangle associated with a live tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaneLayoutSpec {
    pub tab_id: Uuid,
    pub rect: RectBounds,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureMode {
    Visible,
    FullPage,
    Area,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotClipRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedMediaItem {
    pub url: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub ext: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub resolution: String,
}

/// Non-privileged messages accepted from content helper scripts injected into web pages.
///
/// Privileged browser operations (settings mutation, credential reveals, AI keys, filesystem
/// actions, profile deletion) are intentionally absent from this type and must NEVER be
/// dispatched from untrusted web page origins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PageBridgeMessage {
    HoverLink {
        #[serde(default)]
        href: String,
    },
    PeekLink {
        #[serde(default)]
        href: String,
        #[serde(default)]
        url: String,
        #[serde(default)]
        title: String,
    },
    SplitLink {
        #[serde(default)]
        href: String,
        #[serde(default)]
        url: String,
    },
    NavBack,
    VeilPick {
        selector: String,
        #[serde(default)]
        label: String,
        width: Option<f64>,
        height: Option<f64>,
        dx: Option<f64>,
        dy: Option<f64>,
    },
    VeilDone,
    MediaState {
        #[serde(default)]
        playing: bool,
    },
    DraftState {
        #[serde(default)]
        dirty: bool,
    },
    ReadProgress {
        #[serde(default)]
        progress: f64,
    },
    CredentialsSubmit {
        host: String,
        username: String,
        password: String,
    },
    ScreenshotRegion {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        #[serde(default = "default_dpr_one")]
        dpr: f64,
        #[serde(default)]
        viewport_width: f64,
        #[serde(default)]
        viewport_height: f64,
    },
    MediaDetected {
        #[serde(default)]
        items: Vec<DetectedMediaItem>,
    },
}

fn default_dpr_one() -> f64 {
    1.0
}

impl PageBridgeMessage {
    /// Strict validation ensuring link actions only carry navigable HTTP/HTTPS URLs.
    pub fn validate_http_url(raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > 4096 {
            return None;
        }
        let parsed = url::Url::parse(trimmed).ok()?;
        if matches!(parsed.scheme(), "http" | "https") {
            Some(parsed.to_string())
        } else {
            None
        }
    }

    pub fn parse_untrusted(raw_json: &str) -> Option<Self> {
        if raw_json.len() > 65_536 {
            return None;
        }
        serde_json::from_str::<Self>(raw_json).ok()
    }
}

/// Permission kind requested by a web origin through Chromium/CEF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WebPermissionKind {
    Camera,
    Microphone,
    Geolocation,
    Notifications,
    Clipboard,
    MediaAutoplay,
    Downloads,
    Midi,
    Other,
}

/// Top-level window chrome actions triggered from the frameless React titlebar/controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowControlAction {
    Minimize,
    MaximizeRestore,
    Close,
    DragMove,
    DragResize(isize),
    ToggleFullscreen,
    ActivateMain,
}

/// Commands pushed from the browser controller down to the Chromium/CEF host layer.
#[derive(Debug, Clone)]
pub enum EngineCommand {
    InitializeShell {
        shell_url: String,
    },
    PushShellState {
        payload_json: String,
    },
    DeliverOmniboxResults {
        request_id: u64,
        results: Vec<OmniboxSuggestion>,
    },
    EnsureTab {
        tab_id: Uuid,
        profile_id: Uuid,
        space_id: Uuid,
        storage_key: String,
        is_private: bool,
        url: String,
        reload_from_origin: bool,
    },
    CloseTab {
        tab_id: Uuid,
    },
    SuspendTab {
        tab_id: Uuid,
    },
    ResumeTab {
        tab_id: Uuid,
    },
    NavigateTab {
        tab_id: Uuid,
        url: String,
        ignore_cache: bool,
    },
    GoBack {
        tab_id: Uuid,
    },
    GoForward {
        tab_id: Uuid,
    },
    Reload {
        tab_id: Uuid,
        ignore_cache: bool,
    },
    Stop {
        tab_id: Uuid,
    },
    SetMuted {
        tab_id: Uuid,
        muted: bool,
    },
    SetZoom {
        tab_id: Uuid,
        zoom: f64,
    },
    FindInPage {
        tab_id: Uuid,
        query: String,
        forward: bool,
        reset: bool,
    },
    ExecuteScript {
        tab_id: Uuid,
        script: String,
    },
    EvaluateScript {
        tab_id: Uuid,
        request_id: u64,
        script: String,
    },
    OpenDevTools {
        tab_id: Uuid,
        inspect_x: Option<i32>,
        inspect_y: Option<i32>,
        docked: bool,
        dock_rect: Option<RectBounds>,
    },
    CloseDevTools {
        tab_id: Uuid,
    },
    PrintTab {
        tab_id: Uuid,
    },
    ExportPdf {
        tab_id: Uuid,
        dest_path: String,
    },
    CaptureTabPreview {
        tab_id: Uuid,
    },
    CapturePageScreenshot {
        tab_id: Uuid,
        mode: CaptureMode,
        clip: Option<ScreenshotClipRect>,
    },
    CaptureFullScreenshot {
        tab_id: Uuid,
        dest_path: String,
    },
    FocusTab {
        tab_id: Uuid,
    },
    FocusShell,
    UpdateLayout {
        panes: Vec<PaneLayoutSpec>,
        peek: Option<(String, RectBounds)>,
        side_panel: Option<(String, RectBounds)>,
        devtools: Option<(Uuid, RectBounds)>,
        modal_hides_tabs: bool,
        cutouts: Vec<RectBounds>,
    },
    ApplyAppearance {
        look: AppearanceLook,
        glass_enabled: bool,
        glass_style: GlassStyle,
    },
    OpenAuxiliaryWindow {
        url: String,
        title: String,
        topmost: bool,
        borderless: bool,
    },
    ControlDownload {
        download_id: Uuid,
        action: DownloadControlAction,
    },
    ToggleGlobalLauncher,
    WindowAction(WindowControlAction),
    QuitApplication,
}

/// Events surfaced from the Chromium/CEF host layer back to the Rust browser coordinator.
#[derive(Debug, Clone)]
pub enum EngineEvent {
    EngineReady,
    EngineError {
        title: String,
        detail: String,
    },
    ShellReady,
    ShellMessage {
        raw_json: String,
    },
    PageMessage {
        tab_id: Uuid,
        raw_json: String,
    },
    TabNavigationStarting {
        tab_id: Uuid,
        url: String,
        is_user_initiated: bool,
        is_redirect: bool,
    },
    TabAddressChanged {
        tab_id: Uuid,
        url: String,
    },
    TabTitleChanged {
        tab_id: Uuid,
        title: String,
    },
    TabLoadingStateChanged {
        tab_id: Uuid,
        is_loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
    },
    TabNavigationCompleted {
        tab_id: Uuid,
        url: String,
        http_status: i32,
        error_code: Option<i32>,
        error_text: Option<String>,
    },
    TabAudioChanged {
        tab_id: Uuid,
        audible: bool,
    },
    TabFaviconUpdated {
        tab_id: Uuid,
        host: String,
        png_bytes: Vec<u8>,
    },
    TabFindResult {
        tab_id: Uuid,
        count: i32,
        active_ordinal: i32,
    },
    NewWindowRequested {
        source_tab_id: Uuid,
        target_url: String,
        user_gesture: bool,
        has_custom_size: bool,
    },
    DownloadStarted {
        download_id: Uuid,
        url: String,
        file_name: String,
        destination_path: String,
        total_bytes: i64,
    },
    DownloadUpdated {
        download_id: Uuid,
        received_bytes: i64,
        total_bytes: i64,
        speed_bps: i64,
        state: DownloadState,
    },
    ScriptResult {
        tab_id: Uuid,
        request_id: u64,
        result_json: Option<String>,
    },
    PreviewCaptured {
        tab_id: Uuid,
        data_url: String,
    },
    ScreenshotCaptured {
        tab_id: Uuid,
        mode: CaptureMode,
        png_bytes: Vec<u8>,
    },
    MediaDownloadRequested {
        tab_id: Uuid,
        url: String,
        suggested_name: String,
    },
    ScreenshotToolRequested {
        tab_id: Uuid,
    },
    RendererCrashed {
        tab_id: Uuid,
        reason: String,
    },
    BlockedTracker {
        tab_id: Uuid,
        request_url: String,
    },
    PermissionDecisionNeeded {
        tab_id: Uuid,
        origin: String,
        kind: WebPermissionKind,
        default_choice: PermissionChoice,
    },
    AcceleratorPressed {
        vk_code: u32,
        ctrl: bool,
        shift: bool,
        alt: bool,
        from_shell: bool,
    },
    FullscreenChanged {
        tab_id: Uuid,
        fullscreen: bool,
    },
    TabFocused {
        tab_id: Uuid,
    },
    DevToolsPopupCreated {
        tab_id: Uuid,
        hwnd: isize,
    },
    DevToolsClosed {
        tab_id: Uuid,
        docked: bool,
    },
    DevToolsRequested {
        tab_id: Uuid,
        inspect_x: Option<i32>,
        inspect_y: Option<i32>,
    },
    DestroyChildWindow {
        hwnd: isize,
    },
    WindowResized {
        width: i32,
        height: i32,
        maximized: bool,
    },
}

/// Envelope for strongly-typed React shell -> Rust messages alongside phased incremental dispatch.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellIpcEnvelope {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(flatten)]
    pub payload: Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_bridge_rejects_oversized_or_invalid_payloads() {
        assert!(PageBridgeMessage::parse_untrusted("not json").is_none());
        let big = format!("{{\"type\":\"hover_link\",\"href\":\"{}\"}}", "a".repeat(70_000));
        assert!(PageBridgeMessage::parse_untrusted(&big).is_none());
    }

    #[test]
    fn page_bridge_parses_known_variants() {
        let msg = PageBridgeMessage::parse_untrusted(
            r#"{"type":"peek_link","href":"https://example.com","title":"Example"}"#,
        )
        .expect("should parse");
        match msg {
            PageBridgeMessage::PeekLink { href, title, .. } => {
                assert_eq!(href, "https://example.com");
                assert_eq!(title, "Example");
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }
}
