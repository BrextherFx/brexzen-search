//! Engine-agnostic browser controller & coordinator abstractions for BrexSearch 2.0.
//!
//! Decouples tab navigation, lifecycle, layout geometry, split-view orchestration,
//! and shell IPC from the underlying Chromium/CEF host (`brex_chromium`).

use tokio::sync::mpsc;
use uuid::Uuid;

use brex_core::models::{AppearanceLook, DownloadControlAction, GlassStyle};
use brex_core::search::OmniboxSuggestion;
use brex_ipc::{EngineCommand, PaneLayoutSpec, RectBounds, WindowControlAction};

/// Abstraction over a native browser engine backend (implemented by `ChromiumHost` via `brex_ipc`).
pub trait BrowserEngine: Send + Sync {
    fn send(&self, cmd: EngineCommand);

    fn push_shell_state(&self, payload_json: String) {
        self.send(EngineCommand::PushShellState { payload_json });
    }

    fn deliver_omnibox_results(&self, request_id: u64, results: Vec<OmniboxSuggestion>) {
        self.send(EngineCommand::DeliverOmniboxResults {
            request_id,
            results,
        });
    }

    fn ensure_tab(
        &self,
        tab_id: Uuid,
        profile_id: Uuid,
        space_id: Uuid,
        storage_key: String,
        is_private: bool,
        url: String,
        reload_from_origin: bool,
    ) {
        self.send(EngineCommand::EnsureTab {
            tab_id,
            profile_id,
            space_id,
            storage_key,
            is_private,
            url,
            reload_from_origin,
        });
    }

    fn close_tab(&self, tab_id: Uuid) {
        self.send(EngineCommand::CloseTab { tab_id });
    }

    fn suspend_tab(&self, tab_id: Uuid) {
        self.send(EngineCommand::SuspendTab { tab_id });
    }

    fn go_back(&self, tab_id: Uuid) {
        self.send(EngineCommand::GoBack { tab_id });
    }

    fn go_forward(&self, tab_id: Uuid) {
        self.send(EngineCommand::GoForward { tab_id });
    }

    fn reload(&self, tab_id: Uuid, ignore_cache: bool) {
        self.send(EngineCommand::Reload {
            tab_id,
            ignore_cache,
        });
    }

    fn stop(&self, tab_id: Uuid) {
        self.send(EngineCommand::Stop { tab_id });
    }

    fn set_muted(&self, tab_id: Uuid, muted: bool) {
        self.send(EngineCommand::SetMuted { tab_id, muted });
    }

    fn set_zoom(&self, tab_id: Uuid, zoom: f64) {
        self.send(EngineCommand::SetZoom { tab_id, zoom });
    }

    fn find_in_page(&self, tab_id: Uuid, query: String, forward: bool, reset: bool) {
        self.send(EngineCommand::FindInPage {
            tab_id,
            query,
            forward,
            reset,
        });
    }

    fn execute_script(&self, tab_id: Uuid, script: String) {
        self.send(EngineCommand::ExecuteScript { tab_id, script });
    }

    fn open_devtools(
        &self,
        tab_id: Uuid,
        inspect_x: Option<i32>,
        inspect_y: Option<i32>,
        docked: bool,
        dock_rect: Option<RectBounds>,
    ) {
        self.send(EngineCommand::OpenDevTools {
            tab_id,
            inspect_x,
            inspect_y,
            docked,
            dock_rect,
        });
    }

    fn close_devtools(&self, tab_id: Uuid) {
        self.send(EngineCommand::CloseDevTools { tab_id });
    }

    fn print_tab(&self, tab_id: Uuid) {
        self.send(EngineCommand::PrintTab { tab_id });
    }

    fn export_pdf(&self, tab_id: Uuid, dest_path: String) {
        self.send(EngineCommand::ExportPdf { tab_id, dest_path });
    }

    fn focus_tab(&self, tab_id: Uuid) {
        self.send(EngineCommand::FocusTab { tab_id });
    }

    fn focus_shell(&self) {
        self.send(EngineCommand::FocusShell);
    }

    fn update_layout(
        &self,
        panes: Vec<PaneLayoutSpec>,
        peek: Option<(String, RectBounds)>,
        side_panel: Option<(String, RectBounds)>,
        devtools: Option<(Uuid, RectBounds)>,
        modal_hides_tabs: bool,
        cutouts: Vec<RectBounds>,
    ) {
        self.send(EngineCommand::UpdateLayout {
            panes,
            peek,
            side_panel,
            devtools,
            modal_hides_tabs,
            cutouts,
        });
    }

    fn apply_appearance(&self, look: AppearanceLook, glass_enabled: bool, glass_style: GlassStyle) {
        self.send(EngineCommand::ApplyAppearance {
            look,
            glass_enabled,
            glass_style,
        });
    }

    fn control_download(&self, download_id: Uuid, action: DownloadControlAction) {
        self.send(EngineCommand::ControlDownload { download_id, action });
    }

    fn window_action(&self, action: WindowControlAction) {
        self.send(EngineCommand::WindowAction(action));
    }

    fn quit(&self) {
        self.send(EngineCommand::QuitApplication);
    }
}

/// Thread-safe asynchronous engine handle waking the native UI event loop on enqueue.
#[derive(Clone)]
pub struct ChannelEngineHandle<F>
where
    F: Fn() + Send + Sync + Clone,
{
    tx: mpsc::UnboundedSender<EngineCommand>,
    wake_ui: F,
}

impl<F> ChannelEngineHandle<F>
where
    F: Fn() + Send + Sync + Clone,
{
    pub fn new(tx: mpsc::UnboundedSender<EngineCommand>, wake_ui: F) -> Self {
        Self { tx, wake_ui }
    }
}

impl<F> BrowserEngine for ChannelEngineHandle<F>
where
    F: Fn() + Send + Sync + Clone + 'static,
{
    fn send(&self, cmd: EngineCommand) {
        let _ = self.tx.send(cmd);
        (self.wake_ui)();
    }
}

/// Computes Chromium `CefRequestContext` isolation storage key for a Profile + Space pair.
pub fn compute_storage_key(profile_id: Uuid, space_id: Uuid, shares_sign_ins: bool, is_private: bool) -> String {
    if is_private {
        format!("private_{}_{}", profile_id.simple(), space_id.simple())
    } else if shares_sign_ins {
        format!("profile_{}_shared", profile_id.simple())
    } else {
        format!("profile_{}_space_{}", profile_id.simple(), space_id.simple())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_key_isolates_non_shared_spaces_and_private_tabs() {
        let p = Uuid::new_v4();
        let s1 = Uuid::new_v4();
        let s2 = Uuid::new_v4();

        assert_eq!(
            compute_storage_key(p, s1, true, false),
            compute_storage_key(p, s2, true, false)
        );
        assert_ne!(
            compute_storage_key(p, s1, false, false),
            compute_storage_key(p, s2, false, false)
        );
        assert_ne!(
            compute_storage_key(p, s1, true, true),
            compute_storage_key(p, s1, true, false)
        );
    }

    #[test]
    fn channel_engine_enqueues_and_wakes_ui() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let woke = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let w2 = std::sync::Arc::clone(&woke);
        let engine = ChannelEngineHandle::new(tx, move || {
            w2.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        engine.focus_shell();
        assert!(woke.load(std::sync::atomic::Ordering::SeqCst));
        assert!(matches!(rx.try_recv(), Ok(EngineCommand::FocusShell)));
    }
}
