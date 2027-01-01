use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, RwLock,
};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use brex_core::models::{DownloadControlAction, DownloadState, PermissionChoice};
use brex_core::security::{ClickTrackerStripper, ShieldRuleEngine, UrlClassifier};
use brex_ipc::{CaptureMode, EngineEvent, WebPermissionKind};
use cef::*;
use tokio::sync::mpsc;
use uuid::Uuid;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, ShowWindow, GWL_STYLE, SW_HIDE, WS_CHILD,
};

pub(crate) fn is_child_hwnd(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe {
        let style = GetWindowLongPtrW(HWND(hwnd as *mut std::ffi::c_void), GWL_STYLE) as u32;
        (style & WS_CHILD.0) != 0
    }
}

use crate::app::{BREX_SHELL_ORIGIN, MSG_PAGE, MSG_SHELL};
use crate::scheme::{MemoryResourceHandler, SharedAssetRegistry};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrowserRole {
    Shell,
    Tab(Uuid),
    Peek,
    SidePanel,
    Popup(isize),
    DevTools(Uuid),
}

#[derive(Debug, Clone)]
pub struct SecurityPolicySnapshot {
    pub shield_enabled: bool,
    pub shield_disabled_hosts: Vec<String>,
    pub strip_tracking_params: bool,
    pub send_gpc: bool,
    pub https_first: bool,
    pub downloads_folder: PathBuf,
    pub ask_where_to_save: bool,
    pub allow_notifications_prompt: bool,
}

impl Default for SecurityPolicySnapshot {
    fn default() -> Self {
        let dl = std::env::var("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir())
            .join("Downloads");
        Self {
            shield_enabled: true,
            shield_disabled_hosts: Vec::new(),
            strip_tracking_params: true,
            send_gpc: true,
            https_first: true,
            downloads_folder: dl,
            ask_where_to_save: false,
            allow_notifications_prompt: true,
        }
    }
}

#[derive(Clone)]
pub struct SharedClientState {
    pub event_tx: mpsc::UnboundedSender<EngineEvent>,
    pub policy: Arc<RwLock<SecurityPolicySnapshot>>,
    pub assets: SharedAssetRegistry,
    pub browser_map: Arc<Mutex<HashMap<BrowserRole, Browser>>>,
    pub role_by_id: Arc<Mutex<HashMap<i32, BrowserRole>>>,
    pub pending_eval: Arc<Mutex<HashMap<(i32, i32), (Uuid, u64)>>>,
    pub pending_capture: Arc<Mutex<HashMap<(i32, i32), Uuid>>>,
    pub pending_screenshot: Arc<Mutex<HashMap<(i32, i32), (Uuid, CaptureMode)>>>,
    pub doc_urls: Arc<Mutex<HashMap<i32, String>>>,
    pub tracked_urls: Arc<Mutex<HashSet<i32>>>,
    pub download_uuids: Arc<Mutex<HashMap<u32, Uuid>>>,
    pub wake_ui: Arc<dyn Fn() + Send + Sync>,
    pub document_scripts: Arc<Vec<String>>,
    pub is_shutting_down: Arc<AtomicBool>,
    pub pending_destroy_hwnds: Arc<Mutex<Vec<isize>>>,
    pub cancelled_roles: Arc<Mutex<HashSet<BrowserRole>>>,
    pub docked_devtools_ids: Arc<Mutex<HashSet<i32>>>,
    pub pending_download_actions: Arc<Mutex<HashMap<Uuid, DownloadControlAction>>>,
}

thread_local! {
    static CEF_DOWNLOAD_CALLBACKS: RefCell<HashMap<Uuid, DownloadItemCallback>> =
        RefCell::new(HashMap::new());
}

pub(crate) fn apply_download_control(
    state: &SharedClientState,
    download_id: Uuid,
    action: DownloadControlAction,
) {
    let cb_opt = CEF_DOWNLOAD_CALLBACKS.with(|cell| match action {
        DownloadControlAction::Cancel => cell.borrow_mut().remove(&download_id),
        DownloadControlAction::Pause | DownloadControlAction::Resume => {
            cell.borrow().get(&download_id).cloned()
        }
    });
    if let Some(cb) = cb_opt {
        match action {
            DownloadControlAction::Cancel => cb.cancel(),
            DownloadControlAction::Pause => cb.pause(),
            DownloadControlAction::Resume => cb.resume(),
        }
    } else {
        state
            .pending_download_actions
            .lock()
            .unwrap()
            .insert(download_id, action);
    }
}

impl SharedClientState {
    pub fn emit(&self, ev: EngineEvent) {
        let _ = self.event_tx.send(ev);
        (self.wake_ui)();
    }

    pub fn lookup_role(&self, browser: &Browser) -> Option<BrowserRole> {
        let id = browser.identifier();
        self.role_by_id.lock().unwrap().get(&id).copied()
    }
}

wrap_life_span_handler! {
    pub struct BrexLifeSpanHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(b) = browser {
                let id = b.identifier();
                self.state.role_by_id.lock().unwrap().insert(id, self.role);
                self.state
                    .browser_map
                    .lock()
                    .unwrap()
                    .insert(self.role, b.clone());
                if self.state.cancelled_roles.lock().unwrap().remove(&self.role) {
                    if let Some(host) = b.host() {
                        let hwnd_raw = host.window_handle().0;
                        if !hwnd_raw.is_null() {
                            unsafe {
                                let _ = ShowWindow(HWND(hwnd_raw as *mut std::ffi::c_void), SW_HIDE);
                            }
                        }
                        host.close_browser(1);
                    }
                    return;
                }
                if let BrowserRole::DevTools(tab_id) = self.role {
                    let hwnd = b
                        .host()
                        .map(|h| h.window_handle().0 as isize)
                        .unwrap_or(0);
                    if hwnd != 0 {
                        if is_child_hwnd(hwnd) {
                            self.state.docked_devtools_ids.lock().unwrap().insert(id);
                            self.state.emit(EngineEvent::WindowResized {
                                width: 0,
                                height: 0,
                                maximized: false,
                            });
                        } else {
                            self.state.emit(EngineEvent::DevToolsPopupCreated { tab_id, hwnd });
                        }
                    }
                    return;
                }
                self.state.emit(EngineEvent::WindowResized {
                    width: 0,
                    height: 0,
                    maximized: false,
                });
            }
        }

        fn do_close(&self, browser: Option<&mut Browser>) -> i32 {
            match self.role {
                BrowserRole::Popup(_) => 0,
                BrowserRole::DevTools(_) => {
                    let hwnd_raw: isize = browser
                        .as_ref()
                        .and_then(|b| b.host())
                        .map(|h| h.window_handle().0 as isize)
                        .unwrap_or(0);
                    if is_child_hwnd(hwnd_raw) {
                        unsafe {
                            let _ = ShowWindow(HWND(hwnd_raw as *mut std::ffi::c_void), SW_HIDE);
                        }
                        if self.state.is_shutting_down.load(Ordering::SeqCst) {
                            self.state.pending_destroy_hwnds.lock().unwrap().push(hwnd_raw);
                        } else {
                            self.state.emit(EngineEvent::DestroyChildWindow { hwnd: hwnd_raw });
                        }
                        1
                    } else {
                        0
                    }
                }
                BrowserRole::Tab(_)
                | BrowserRole::Peek
                | BrowserRole::SidePanel
                | BrowserRole::Shell => {
                    let child_hwnd_raw: isize = browser
                        .as_ref()
                        .and_then(|b| b.host())
                        .map(|h| h.window_handle().0 as isize)
                        .unwrap_or(0);
                    if child_hwnd_raw != 0 {
                        unsafe {
                            let _ = ShowWindow(HWND(child_hwnd_raw as *mut std::ffi::c_void), SW_HIDE);
                        }
                        if self.state.is_shutting_down.load(Ordering::SeqCst) {
                            self.state.pending_destroy_hwnds.lock().unwrap().push(child_hwnd_raw);
                        } else {
                            self.state.emit(EngineEvent::DestroyChildWindow { hwnd: child_hwnd_raw });
                        }
                    }
                    1
                }
            }
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(b) = browser {
                let id = b.identifier();
                self.state.role_by_id.lock().unwrap().remove(&id);
                self.state.doc_urls.lock().unwrap().remove(&id);
                let docked = self.state.docked_devtools_ids.lock().unwrap().remove(&id);
                let mut map = self.state.browser_map.lock().unwrap();
                if map.get(&self.role).map(|cur| cur.identifier()) == Some(id) {
                    map.remove(&self.role);
                }
                drop(map);
                if let BrowserRole::DevTools(tab_id) = self.role {
                    if !self.state.is_shutting_down.load(Ordering::SeqCst) {
                        self.state.emit(EngineEvent::DevToolsClosed { tab_id, docked });
                    }
                }
            }
        }

        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: i32,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            user_gesture: i32,
            popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut cef::BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut i32>,
        ) -> i32 {
            let BrowserRole::Tab(tab_id) = self.role else {
                // Disallow untrusted window.open popups from non-tab views (shell/peek)
                return 1;
            };
            let url = target_url.map(|u| u.to_string()).unwrap_or_default();
            let has_size = popup_features
                .map(|f| f.width_set != 0 || f.height_set != 0)
                .unwrap_or(false);
            if !url.is_empty() {
                self.state.emit(EngineEvent::NewWindowRequested {
                    source_tab_id: tab_id,
                    target_url: url,
                    user_gesture: user_gesture != 0,
                    has_custom_size: has_size,
                });
            }
            // Cancel raw CEF popup creation; let BrexSearch controller route to new Tab or LittleWindow.
            1
        }
    }
}

wrap_display_handler! {
    pub struct BrexDisplayHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl DisplayHandler {
        fn on_address_change(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            if frame.map(|f| f.is_main() != 0).unwrap_or(false) {
                let url_str = url.map(|u| u.to_string()).unwrap_or_default();
                if let Some(b) = browser {
                    let host_only = url::Url::parse(&url_str)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
                        .unwrap_or_default();
                    self.state.doc_urls.lock().unwrap().insert(b.identifier(), host_only);
                }
                if let BrowserRole::Tab(tab_id) = self.role {
                    self.state.emit(EngineEvent::TabAddressChanged {
                        tab_id,
                        url: url_str,
                    });
                }
            }
        }

        fn on_title_change(&self, browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let BrowserRole::Tab(tab_id) = self.role {
                self.state.emit(EngineEvent::TabTitleChanged {
                    tab_id,
                    title: title.map(|t| t.to_string()).unwrap_or_default(),
                });
            } else if matches!(self.role, BrowserRole::DevTools(_)) {
                if let Some(hwnd_raw) = browser
                    .and_then(|b| b.host())
                    .map(|h| h.window_handle().0 as isize)
                    .filter(|&p| p != 0 && !is_child_hwnd(p))
                {
                    let sub = title
                        .map(|s| s.to_string())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "Inspector".to_string());
                    let full = format!("Brexzen Search DevTools — {sub}");
                    let wide: Vec<u16> = full.encode_utf16().chain(std::iter::once(0)).collect();
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(
                            HWND(hwnd_raw as *mut std::ffi::c_void),
                            windows::core::PCWSTR(wide.as_ptr()),
                        );
                    }
                }
            }
        }

        fn on_fullscreen_mode_change(&self, _browser: Option<&mut Browser>, fullscreen: i32) {
            if let BrowserRole::Tab(tab_id) = self.role {
                self.state.emit(EngineEvent::FullscreenChanged {
                    tab_id,
                    fullscreen: fullscreen != 0,
                });
            }
        }

        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            level: cef::LogSeverity,
            message: Option<&CefString>,
            source: Option<&CefString>,
            line: i32,
        ) -> i32 {
            let msg = message.map(|m| m.to_string()).unwrap_or_default();
            let src = source.map(|s| s.to_string()).unwrap_or_default();
            if matches!(self.role, BrowserRole::Shell) {
                eprintln!("[BrexShell CONSOLE {src}:{line}] {msg}");
            }
            0
        }
    }
}

wrap_load_handler! {
    pub struct BrexLoadHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            browser: Option<&mut Browser>,
            is_loading: i32,
            can_go_back: i32,
            can_go_forward: i32,
        ) {
            if let BrowserRole::Tab(tab_id) = self.role {
                self.state.emit(EngineEvent::TabLoadingStateChanged {
                    tab_id,
                    is_loading: is_loading != 0,
                    can_go_back: can_go_back != 0,
                    can_go_forward: can_go_forward != 0,
                });
            }
            let _ = browser;
        }

        fn on_load_start(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: TransitionType,
        ) {
            if let BrowserRole::Tab(tab_id) = self.role {
                if let Some(f) = frame {
                    if f.is_main() != 0 {
                        let url_str = CefString::from(&f.url()).to_string();
                        self.state.emit(EngineEvent::TabNavigationStarting {
                            tab_id,
                            url: url_str,
                            is_user_initiated: true,
                            is_redirect: false,
                        });
                    }
                }
            }
        }

        fn on_load_end(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            http_status_code: i32,
        ) {
            let Some(f) = frame else { return; };
            if f.is_main() == 0 {
                return;
            }
            if matches!(self.role, BrowserRole::Shell) {
                let url_str = CefString::from(&f.url()).to_string();
                if url_str.starts_with(BREX_SHELL_ORIGIN) && http_status_code == 200 {
                    self.state.emit(EngineEvent::ShellReady);
                } else {
                    eprintln!(
                        "[BrexChromium] Shell failed to load expected origin ({BREX_SHELL_ORIGIN}); got url={url_str} status={http_status_code}"
                    );
                }
                return;
            }
            if let BrowserRole::Tab(tab_id) = self.role {
                let url_str = CefString::from(&f.url()).to_string();
                if url_str.starts_with("http://") || url_str.starts_with("https://") {
                    for src in self.state.document_scripts.iter() {
                        f.execute_java_script(
                            Some(&CefString::from(src.as_str())),
                            Some(&CefString::from("brex://scripts/helper.js")),
                            0,
                        );
                    }
                }
                self.state.emit(EngineEvent::TabNavigationCompleted {
                    tab_id,
                    url: url_str,
                    http_status: http_status_code,
                    error_code: None,
                    error_text: None,
                });
            }
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: Errorcode,
            error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            if !frame.map(|f| f.is_main() != 0).unwrap_or(false) {
                return;
            }
            if matches!(self.role, BrowserRole::Shell) {
                let u = failed_url.map(|s| s.to_string()).unwrap_or_default();
                let t = error_text.map(|s| s.to_string()).unwrap_or_default();
                eprintln!("[BrexChromium] Shell load error url={u} code={} text={t}", error_code.get_raw());
                return;
            }
            if let BrowserRole::Tab(tab_id) = self.role {
                self.state.emit(EngineEvent::TabNavigationCompleted {
                    tab_id,
                    url: failed_url.map(|u| u.to_string()).unwrap_or_default(),
                    http_status: 0,
                    error_code: Some(error_code.get_raw()),
                    error_text: error_text.map(|t| t.to_string()),
                });
            }
        }
    }
}

wrap_resource_request_handler! {
    pub struct BrexResourceRequestHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            if matches!(self.role, BrowserRole::Shell) {
                // Shell origin strictly loads brex:// assets and local/https icons
                return ReturnValue::CONTINUE;
            }
            let Some(req) = request else {
                return ReturnValue::CONTINUE;
            };
            let req_url = CefString::from(&req.url()).to_string();

            let doc_host = browser
                .and_then(|b| self.state.doc_urls.lock().unwrap().get(&b.identifier()).cloned())
                .filter(|h| !h.is_empty());

            let (should_block, strip_tracking, https_first, send_gpc) = {
                let policy = self.state.policy.read().unwrap();
                let blocked = ShieldRuleEngine::should_block_request(
                    &req_url,
                    doc_host.as_deref(),
                    policy.shield_enabled,
                    &policy.shield_disabled_hosts,
                );
                (
                    blocked,
                    policy.strip_tracking_params,
                    policy.https_first,
                    policy.send_gpc,
                )
            };

            if should_block {
                if let BrowserRole::Tab(tab_id) = self.role {
                    self.state.emit(EngineEvent::BlockedTracker {
                        tab_id,
                        request_url: req_url,
                    });
                }
                return ReturnValue::CANCEL;
            }

            if strip_tracking {
                let cleaned = ClickTrackerStripper::strip(&req_url);
                if cleaned != req_url {
                    req.set_url(Some(&CefString::from(cleaned.as_str())));
                }
            }

            if https_first && req.resource_type() == cef::ResourceType::MAIN_FRAME {
                let current_u = CefString::from(&req.url()).to_string();
                let upgraded = UrlClassifier::apply_https_first(&current_u, true);
                if upgraded != current_u {
                    req.set_url(Some(&CefString::from(upgraded.as_str())));
                }
            }

            if send_gpc {
                req.set_header_by_name(
                    Some(&CefString::from("Sec-GPC")),
                    Some(&CefString::from("1")),
                    1,
                );
            }

            ReturnValue::CONTINUE
        }

        fn resource_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let url_str = request
                .map(|r| CefString::from(&r.url()).to_string())
                .unwrap_or_default();
            if url_str.starts_with(BREX_SHELL_ORIGIN) {
                let asset = self.state.assets.load(&url_str);
                return Some(MemoryResourceHandler::new(
                    std::sync::Arc::from(asset.bytes.into_boxed_slice()),
                    std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
                    asset.mime_type,
                    asset.status_code,
                ));
            }
            None
        }
    }
}

wrap_request_handler! {
    pub struct BrexRequestHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl RequestHandler {
        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _is_navigation: i32,
            _is_download: i32,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut i32>,
        ) -> Option<ResourceRequestHandler> {
            Some(BrexResourceRequestHandler::new(
                self.role,
                self.state.clone(),
            ))
        }

        fn on_render_process_terminated(
            &self,
            browser: Option<&mut Browser>,
            status: TerminationStatus,
            error_code: i32,
            error_string: Option<&CefString>,
        ) {
            let url = browser
                .and_then(|b| b.main_frame())
                .map(|f| CefString::from(&f.url()).to_string())
                .unwrap_or_default();
            let err_txt = error_string.map(|s| s.to_string()).unwrap_or_default();
            let detail = format!("Renderer terminated ({status:?}, code={error_code}) on {url}: {err_txt}");
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                let log_dir = std::path::PathBuf::from(local).join("BrexSearch");
                let _ = std::fs::create_dir_all(&log_dir);
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let line = format!("[{ts}] {detail}\n");
                let _ = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log_dir.join("crash.log"))
                    .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
            }
            if let BrowserRole::Tab(tab_id) = self.role {
                self.state.emit(EngineEvent::RendererCrashed {
                    tab_id,
                    reason: detail,
                });
            }
        }
    }
}

wrap_download_handler! {
    pub struct BrexDownloadHandler {
        state: SharedClientState,
    }

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> i32 {
            1
        }

        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> i32 {
            let Some(item) = download_item else { return 0; };
            let Some(cb) = callback else { return 0; };
            let name = brex_downloads::sanitize_download_filename(
                &suggested_name
                    .map(|s| s.to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "download.bin".to_string()),
            );
            let (folder, ask_dialog) = {
                let p = self.state.policy.read().unwrap();
                (p.downloads_folder.clone(), p.ask_where_to_save)
            };
            let _ = std::fs::create_dir_all(&folder);
            let dest = brex_downloads::unique_destination_path(&folder, &name);
            let dest_str = dest.to_string_lossy().into_owned();
            let uuid = Uuid::new_v4();
            self.state
                .download_uuids
                .lock()
                .unwrap()
                .insert(item.id(), uuid);

            let url = CefString::from(&item.url()).to_string();
            let total = item.total_bytes();
            self.state.emit(EngineEvent::DownloadStarted {
                download_id: uuid,
                url,
                file_name: dest
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&name)
                    .to_string(),
                destination_path: dest_str.clone(),
                total_bytes: total,
            });
            cb.cont(
                Some(&CefString::from(dest_str.as_str())),
                if ask_dialog { 1 } else { 0 },
            );
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(item) = download_item else { return; };
            let Some(&dl_uuid) = self.state.download_uuids.lock().unwrap().get(&item.id()) else {
                return;
            };
            let mut state = if item.is_complete() != 0 {
                DownloadState::Completed
            } else if item.is_canceled() != 0 {
                DownloadState::Cancelled
            } else if item.is_interrupted() != 0 {
                DownloadState::Failed
            } else if item.is_paused() != 0 {
                DownloadState::Paused
            } else {
                DownloadState::Downloading
            };
            if let Some(cb) = callback {
                let pending = self
                    .state
                    .pending_download_actions
                    .lock()
                    .unwrap()
                    .remove(&dl_uuid);
                match pending {
                    Some(DownloadControlAction::Cancel) => {
                        cb.cancel();
                        state = DownloadState::Cancelled;
                    }
                    Some(DownloadControlAction::Pause) => cb.pause(),
                    Some(DownloadControlAction::Resume) => cb.resume(),
                    None => {}
                }
                if matches!(
                    state,
                    DownloadState::Completed | DownloadState::Cancelled | DownloadState::Failed
                ) {
                    CEF_DOWNLOAD_CALLBACKS.with(|cell| {
                        cell.borrow_mut().remove(&dl_uuid);
                    });
                } else {
                    CEF_DOWNLOAD_CALLBACKS.with(|cell| {
                        cell.borrow_mut().insert(dl_uuid, cb.clone());
                    });
                }
            } else if matches!(
                state,
                DownloadState::Completed | DownloadState::Cancelled | DownloadState::Failed
            ) {
                CEF_DOWNLOAD_CALLBACKS.with(|cell| {
                    cell.borrow_mut().remove(&dl_uuid);
                });
            }
            if matches!(
                state,
                DownloadState::Completed | DownloadState::Cancelled | DownloadState::Failed
            ) {
                self.state
                    .pending_download_actions
                    .lock()
                    .unwrap()
                    .remove(&dl_uuid);
                self.state.download_uuids.lock().unwrap().remove(&item.id());
            }
            self.state.emit(EngineEvent::DownloadUpdated {
                download_id: dl_uuid,
                received_bytes: item.received_bytes(),
                total_bytes: item.total_bytes(),
                speed_bps: item.current_speed(),
                state,
            });
        }
    }
}

wrap_find_handler! {
    pub struct BrexFindHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl FindHandler {
        fn on_find_result(
            &self,
            _browser: Option<&mut Browser>,
            _identifier: i32,
            count: i32,
            _selection_rect: Option<&Rect>,
            active_match_ordinal: i32,
            _final_update: i32,
        ) {
            if let BrowserRole::Tab(tab_id) = self.role {
                self.state.emit(EngineEvent::TabFindResult {
                    tab_id,
                    count,
                    active_ordinal: active_match_ordinal,
                });
            }
        }
    }
}

wrap_keyboard_handler! {
    pub struct BrexKeyboardHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: Option<&mut cef::sys::MSG>,
            is_keyboard_shortcut: Option<&mut i32>,
        ) -> i32 {
            let Some(ev) = event else { return 0; };
            if ev.type_ != KeyEventType::RAWKEYDOWN && ev.type_ != KeyEventType::KEYDOWN {
                return 0;
            }
            const EVENTFLAG_SHIFT: u32 = 1 << 1;
            const EVENTFLAG_CONTROL: u32 = 1 << 2;
            const EVENTFLAG_ALT: u32 = 1 << 3;
            let ctrl = (ev.modifiers & EVENTFLAG_CONTROL) != 0;
            let shift = (ev.modifiers & EVENTFLAG_SHIFT) != 0;
            let alt = (ev.modifiers & EVENTFLAG_ALT) != 0;
            let vk = ev.windows_key_code as u32;

            // Never intercept standard text-editing shortcuts (Ctrl+A, Ctrl+C, Ctrl+V, Ctrl+X, Ctrl+Y, Ctrl+Z)
            if !is_hot_shortcut(ctrl, shift, alt, vk) {
                return 0;
            }
            if let Some(is_sc) = is_keyboard_shortcut {
                *is_sc = 1;
            }
            self.state.emit(EngineEvent::AcceleratorPressed {
                vk_code: vk,
                ctrl,
                shift,
                alt,
                from_shell: matches!(self.role, BrowserRole::Shell),
            });
            1
        }
    }
}

pub fn is_hot_shortcut(ctrl: bool, shift: bool, alt: bool, vk: u32) -> bool {
    if ctrl && !shift && !alt && matches!(vk, 0x41 | 0x43 | 0x56 | 0x58 | 0x59 | 0x5A) {
        return false;
    }
    matches!(
        (ctrl, shift, alt, vk),
        (false, false, false, 0x7A | 0x7B | 0x1B) // F11, F12, Esc
            | (true, false, false, 0x4C | 0x54 | 0x57 | 0x4B | 0x46 | 0x52 | 0x53 | 0x4D | 0x50 | 0x51 | 0xBC | 0x09 | 0x21 | 0x22 | 0x31..=0x38)
            | (true, true, false, 0x54 | 0x4E | 0x52 | 0x45 | 0x44 | 0x41 | 0x50 | 0x49 | 0x4A | 0x58)
            | (true, false, true, 0x53 | 0x4E | 0x52 | 0x25 | 0x27)
            | (false, false, true, 0x25 | 0x27)
    )
}

#[cfg(test)]
mod shortcut_tests {
    use super::is_hot_shortcut;

    #[test]
    fn text_editing_keys_are_never_swallowed_by_cef_pre_key() {
        for vk in [0x41u32, 0x43, 0x56, 0x58, 0x59, 0x5A] {
            assert!(!is_hot_shortcut(true, false, false, vk), "Ctrl+0x{vk:X} must pass through");
        }
        assert!(is_hot_shortcut(true, true, false, 0x58), "Ctrl+Shift+X capture must trigger");
        assert!(is_hot_shortcut(true, true, false, 0x41), "Ctrl+Shift+A AI panel must trigger");
        assert!(is_hot_shortcut(true, false, false, 0x4C), "Ctrl+L location bar must trigger");
    }
}

wrap_permission_handler! {
    pub struct BrexPermissionHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> i32 {
            if let (BrowserRole::Tab(tab_id), Some(cb)) = (self.role, callback) {
                let origin = requesting_origin.map(|o| o.to_string()).unwrap_or_default();
                let kind = if (requested_permissions & 0x2) != 0 {
                    WebPermissionKind::Camera
                } else {
                    WebPermissionKind::Microphone
                };
                self.state.emit(EngineEvent::PermissionDecisionNeeded {
                    tab_id,
                    origin,
                    kind,
                    default_choice: PermissionChoice::Allow,
                });
                cb.cont(requested_permissions);
                return 1;
            }
            0
        }

        fn on_show_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            _prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> i32 {
            if let (BrowserRole::Tab(tab_id), Some(cb)) = (self.role, callback) {
                let origin = requesting_origin.map(|o| o.to_string()).unwrap_or_default();
                let allow_notif = self.state.policy.read().unwrap().allow_notifications_prompt;
                let choice = if !allow_notif && (requested_permissions & (1 << 5)) != 0 {
                    cb.cont(PermissionRequestResult::DENY);
                    PermissionChoice::Block
                } else {
                    cb.cont(PermissionRequestResult::ACCEPT);
                    PermissionChoice::Allow
                };
                self.state.emit(EngineEvent::PermissionDecisionNeeded {
                    tab_id,
                    origin,
                    kind: WebPermissionKind::Notifications,
                    default_choice: choice,
                });
                return 1;
            }
            0
        }
    }
}

wrap_dev_tools_message_observer! {
    pub struct BrexDevToolsObserver {
        state: SharedClientState,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            browser: Option<&mut Browser>,
            message_id: i32,
            success: i32,
            result: Option<&[u8]>,
        ) {
            let Some(b) = browser else { return; };
            let bid = b.identifier();
            if let Some((tab_id, request_id)) =
                self.state.pending_eval.lock().unwrap().remove(&(bid, message_id))
            {
                let res_json = if success != 0 {
                    result.and_then(|bytes| String::from_utf8(bytes.to_vec()).ok())
                } else {
                    None
                };
                self.state.emit(EngineEvent::ScriptResult {
                    tab_id,
                    request_id,
                    result_json: res_json,
                });
                return;
            }
            if let Some((tab_id, mode)) = self
                .state
                .pending_screenshot
                .lock()
                .unwrap()
                .remove(&(bid, message_id))
            {
                if success != 0 {
                    if let Some(raw) = result {
                        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(raw) {
                            if let Some(b64) = v.get("data").and_then(|x| x.as_str()) {
                                if let Ok(png_bytes) = B64.decode(b64.trim()) {
                                    self.state.emit(EngineEvent::ScreenshotCaptured {
                                        tab_id,
                                        mode,
                                        png_bytes,
                                    });
                                }
                            }
                        }
                    }
                }
                return;
            }
            if let Some(tab_id) = self
                .state
                .pending_capture
                .lock()
                .unwrap()
                .remove(&(bid, message_id))
            {
                if success != 0 {
                    if let Some(raw) = result {
                        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(raw) {
                            if let Some(b64) = v.get("data").and_then(|x| x.as_str()) {
                                if !b64.is_empty() {
                                    self.state.emit(EngineEvent::PreviewCaptured {
                                        tab_id,
                                        data_url: format!("data:image/jpeg;base64,{b64}"),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

wrap_focus_handler! {
    pub struct BrexFocusHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl FocusHandler {
        fn on_got_focus(&self, _browser: Option<&mut Browser>) {
            if let BrowserRole::Tab(tab_id) = self.role {
                self.state.emit(EngineEvent::TabFocused { tab_id });
            }
        }
    }
}

const MENU_ID_INSPECT: i32 = 26500;
const MENU_ID_DOWNLOAD_MEDIA: i32 = 26501;
const MENU_ID_CAPTURE_SCREENSHOT: i32 = 26502;

wrap_context_menu_handler! {
    pub struct BrexContextMenuHandler {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl ContextMenuHandler {
        fn on_before_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            let Some(m) = model else { return; };
            if matches!(self.role, BrowserRole::Shell) {
                let is_editable = params.as_ref().map(|p| p.is_editable() != 0).unwrap_or(false);
                let has_sel = params
                    .as_ref()
                    .map(|p| !CefString::from(&p.selection_text()).to_string().is_empty())
                    .unwrap_or(false);
                let flags = params
                    .as_ref()
                    .map(|p| p.edit_state_flags().as_ref().0)
                    .unwrap_or(0);
                let _ = m.clear();
                if !is_editable && !has_sel {
                    return;
                }
                if is_editable {
                    let _ = m.add_item(110, Some(&CefString::from("Undo")));
                    let _ = m.set_enabled(110, if (flags & 1) != 0 { 1 } else { 0 });
                    let _ = m.add_item(111, Some(&CefString::from("Redo")));
                    let _ = m.set_enabled(111, if (flags & 2) != 0 { 1 } else { 0 });
                    let _ = m.add_separator();
                    let _ = m.add_item(112, Some(&CefString::from("Cut")));
                    let _ = m.set_enabled(112, if (flags & 4) != 0 { 1 } else { 0 });
                }
                let _ = m.add_item(113, Some(&CefString::from("Copy")));
                let _ = m.set_enabled(113, if has_sel || (flags & 8) != 0 { 1 } else { 0 });
                if is_editable {
                    let _ = m.add_item(114, Some(&CefString::from("Paste")));
                    let _ = m.set_enabled(114, if (flags & 16) != 0 { 1 } else { 0 });
                    let _ = m.add_item(116, Some(&CefString::from("Delete")));
                    let _ = m.set_enabled(116, if (flags & 32) != 0 { 1 } else { 0 });
                }
                let _ = m.add_separator();
                let _ = m.add_item(117, Some(&CefString::from("Select All")));
                let _ = m.set_enabled(117, if (flags & 64) != 0 || is_editable || has_sel { 1 } else { 0 });
                return;
            }
            if matches!(self.role, BrowserRole::Tab(_)) {
                let media_url = params
                    .as_ref()
                    .map(|p| CefString::from(&p.source_url()).to_string())
                    .unwrap_or_default();
                let media_kind = params
                    .as_ref()
                    .map(|p| *p.media_type().as_ref())
                    .unwrap_or(cef::sys::cef_context_menu_media_type_t::CM_MEDIATYPE_NONE);
                let is_media = matches!(
                    media_kind,
                    cef::sys::cef_context_menu_media_type_t::CM_MEDIATYPE_IMAGE
                        | cef::sys::cef_context_menu_media_type_t::CM_MEDIATYPE_VIDEO
                        | cef::sys::cef_context_menu_media_type_t::CM_MEDIATYPE_AUDIO
                ) && (media_url.starts_with("http://") || media_url.starts_with("https://"));

                if m.count() > 0 {
                    let _ = m.add_separator();
                }
                if is_media {
                    let _ = m.add_item(
                        MENU_ID_DOWNLOAD_MEDIA,
                        Some(&CefString::from("Download Media with Brexzen")),
                    );
                }
                let _ = m.add_item(
                    MENU_ID_CAPTURE_SCREENSHOT,
                    Some(&CefString::from("Take Screenshot…")),
                );
                let _ = m.add_item(MENU_ID_INSPECT, Some(&CefString::from("Inspect")));
            }
        }

        fn on_context_menu_command(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            command_id: i32,
            _event_flags: EventFlags,
        ) -> i32 {
            if matches!(self.role, BrowserRole::Shell) {
                if let Some(f) = frame {
                    match command_id {
                        110 => { f.undo(); return 1; }
                        111 => { f.redo(); return 1; }
                        112 => { f.cut(); return 1; }
                        113 => { f.copy(); return 1; }
                        114 => { f.paste(); return 1; }
                        116 => { f.del(); return 1; }
                        117 => { f.select_all(); return 1; }
                        _ => {}
                    }
                }
                return 0;
            }
            if command_id == MENU_ID_DOWNLOAD_MEDIA {
                if let (BrowserRole::Tab(tab_id), Some(p)) = (self.role, params) {
                    let src_url = CefString::from(&p.source_url()).to_string();
                    if src_url.starts_with("http://") || src_url.starts_with("https://") {
                        self.state.emit(EngineEvent::MediaDownloadRequested {
                            tab_id,
                            url: src_url,
                            suggested_name: String::new(),
                        });
                        return 1;
                    }
                }
                return 0;
            }
            if command_id == MENU_ID_CAPTURE_SCREENSHOT {
                if let BrowserRole::Tab(tab_id) = self.role {
                    self.state.emit(EngineEvent::ScreenshotToolRequested { tab_id });
                    return 1;
                }
                return 0;
            }
            if command_id == MENU_ID_INSPECT {
                if let BrowserRole::Tab(tab_id) = self.role {
                    let (inspect_x, inspect_y) = params
                        .map(|p| (Some(p.xcoord()), Some(p.ycoord())))
                        .unwrap_or((None, None));
                    self.state.emit(EngineEvent::DevToolsRequested {
                        tab_id,
                        inspect_x,
                        inspect_y,
                    });
                    return 1;
                }
            }
            0
        }
    }
}

wrap_client! {
    pub struct BrexCefClient {
        role: BrowserRole,
        state: SharedClientState,
    }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(BrexLifeSpanHandler::new(self.role, self.state.clone()))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(BrexDisplayHandler::new(self.role, self.state.clone()))
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(BrexLoadHandler::new(self.role, self.state.clone()))
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(BrexRequestHandler::new(self.role, self.state.clone()))
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(BrexDownloadHandler::new(self.state.clone()))
        }

        fn find_handler(&self) -> Option<FindHandler> {
            Some(BrexFindHandler::new(self.role, self.state.clone()))
        }

        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(BrexKeyboardHandler::new(self.role, self.state.clone()))
        }

        fn permission_handler(&self) -> Option<PermissionHandler> {
            Some(BrexPermissionHandler::new(self.role, self.state.clone()))
        }

        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(BrexContextMenuHandler::new(self.role, self.state.clone()))
        }

        fn focus_handler(&self) -> Option<FocusHandler> {
            Some(BrexFocusHandler::new(self.role, self.state.clone()))
        }

        fn on_process_message_received(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _source_process: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> i32 {
            let Some(msg) = message else { return 0; };
            let name = CefString::from(&msg.name()).to_string();
            let payload = msg
                .argument_list()
                .map(|l| CefString::from(&l.string(0)).to_string())
                .unwrap_or_default();

            if name == MSG_SHELL && matches!(self.role, BrowserRole::Shell) {
                let is_trusted_origin = frame
                    .map(|f| CefString::from(&f.url()).to_string().starts_with(crate::app::BREX_SHELL_ORIGIN))
                    .unwrap_or(false);
                if is_trusted_origin {
                    self.state.emit(EngineEvent::ShellMessage { raw_json: payload });
                }
                return 1;
            }
            if name == MSG_PAGE {
                if let BrowserRole::Tab(tab_id) = self.role {
                    self.state.emit(EngineEvent::PageMessage {
                        tab_id,
                        raw_json: payload,
                    });
                }
                return 1;
            }
            0
        }
    }
}
