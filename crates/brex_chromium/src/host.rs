use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, AtomicI32, Ordering},
    Arc, Mutex, RwLock,
};

use brex_ipc::{CaptureMode, EngineCommand, EngineEvent, PaneLayoutSpec, RectBounds};
use cef::{
    browser_host_create_browser, request_context_create_context, Browser, BrowserSettings,
    CefString, ImplBrowser, ImplBrowserHost, ImplFrame, ImplRequestContext, Rect, Registration,
    RequestContext, RequestContextSettings, RuntimeStyle, WindowInfo,
};
use tokio::sync::mpsc;
use uuid::Uuid;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RedrawWindow,
    SetWindowRgn, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW, RGN_DIFF,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetClientRect, GetWindowRect, IsIconic, IsWindow, SetWindowPos, ShowWindow,
    HWND_BOTTOM, HWND_TOP, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNA,
};

use crate::app::{BREX_SCHEME, BREX_SHELL_HOST};
use crate::client::{BrowserRole, BrexCefClient, BrexDevToolsObserver, SecurityPolicySnapshot, SharedClientState};
use crate::scheme::{BrexSchemeFactory, SharedAssetRegistry};

/// Manages live Chromium `Browser` instances parented as child Win32 HWNDs inside `hwnd_main`.
pub struct ChromiumHost {
    pub hwnd_main: HWND,
    pub root_data_dir: PathBuf,
    pub client_state: SharedClientState,
    assets: SharedAssetRegistry,
    request_contexts: HashMap<String, RequestContext>,
    created_roles: HashSet<BrowserRole>,
    last_rgn: HashMap<BrowserRole, (i32, i32, i32, Vec<[i32; 4]>)>,
    last_pane_rect: HashMap<BrowserRole, RectBounds>,
    hidden_roles: HashSet<BrowserRole>,
    visible_roles: HashSet<BrowserRole>,
    last_active_panes: Vec<(BrowserRole, RectBounds)>,
    last_shell_size: Option<(i32, i32)>,
    next_cdp_id: AtomicI32,
    devtools_attached: HashSet<i32>,
    devtools_regs: Vec<Registration>,
}

impl ChromiumHost {
    pub fn new(
        hwnd_main: HWND,
        root_data_dir: PathBuf,
        assets: SharedAssetRegistry,
        event_tx: mpsc::UnboundedSender<EngineEvent>,
        wake_ui: Arc<dyn Fn() + Send + Sync>,
        policy: Arc<RwLock<SecurityPolicySnapshot>>,
        document_scripts: Arc<Vec<String>>,
    ) -> Self {
        let client_state = SharedClientState {
            event_tx,
            policy,
            assets: assets.clone(),
            browser_map: Arc::new(Mutex::new(HashMap::new())),
            role_by_id: Arc::new(Mutex::new(HashMap::new())),
            pending_eval: Arc::new(Mutex::new(HashMap::new())),
            pending_capture: Arc::new(Mutex::new(HashMap::new())),
            pending_screenshot: Arc::new(Mutex::new(HashMap::new())),
            doc_urls: Arc::new(Mutex::new(HashMap::new())),
            tracked_urls: Arc::new(Mutex::new(HashSet::new())),
            download_uuids: Arc::new(Mutex::new(HashMap::new())),
            wake_ui,
            document_scripts,
            is_shutting_down: Arc::new(AtomicBool::new(false)),
            pending_destroy_hwnds: Arc::new(Mutex::new(Vec::new())),
            cancelled_roles: Arc::new(Mutex::new(HashSet::new())),
            docked_devtools_ids: Arc::new(Mutex::new(HashSet::new())),
            pending_download_actions: Arc::new(Mutex::new(HashMap::new())),
        };
        let _ = std::fs::create_dir_all(&root_data_dir);
        let clean_root = root_data_dir
            .canonicalize()
            .ok()
            .map(|p| {
                let s = p.to_string_lossy().into_owned();
                PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s))
            })
            .unwrap_or(root_data_dir);
        Self {
            hwnd_main,
            root_data_dir: clean_root,
            client_state,
            assets,
            request_contexts: HashMap::new(),
            created_roles: HashSet::new(),
            last_rgn: HashMap::new(),
            last_pane_rect: HashMap::new(),
            hidden_roles: HashSet::new(),
            visible_roles: HashSet::new(),
            last_active_panes: Vec::new(),
            last_shell_size: None,
            next_cdp_id: AtomicI32::new(100),
            devtools_attached: HashSet::new(),
            devtools_regs: Vec::new(),
        }
    }

    fn client_rect(&self) -> (i32, i32) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd_main, &mut r);
        }
        ((r.right - r.left).max(1), (r.bottom - r.top).max(1))
    }

    fn get_or_create_request_context(&mut self, storage_key: &str, is_private: bool) -> Option<RequestContext> {
        let cache_key = if is_private {
            format!("incognito::{storage_key}")
        } else {
            storage_key.to_string()
        };
        if let Some(ctx) = self.request_contexts.get(&cache_key) {
            return Some(ctx.clone());
        }
        let mut settings = RequestContextSettings {
            size: std::mem::size_of::<cef::sys::_cef_request_context_settings_t>(),
            ..Default::default()
        };
        if !is_private {
            let safe_dir: String = storage_key
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                .collect();
            // Chrome's ProfileManager requires profile cache_path to be a direct child of root_cache_path
            let dir = self.root_data_dir.join(safe_dir);
            let _ = std::fs::create_dir_all(&dir);
            let clean_dir = dir
                .canonicalize()
                .ok()
                .map(|p| {
                    let s = p.to_string_lossy().into_owned();
                    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
                })
                .unwrap_or_else(|| dir.to_string_lossy().into_owned());
            settings.cache_path = CefString::from(clean_dir.as_str());
            settings.persist_session_cookies = 1;
        }
        let ctx = request_context_create_context(Some(&settings), None)?;
        let mut factory = BrexSchemeFactory::new(self.assets.clone());
        let _ = ctx.register_scheme_handler_factory(
            Some(&CefString::from(BREX_SCHEME)),
            Some(&CefString::from(BREX_SHELL_HOST)),
            Some(&mut factory),
        );
        self.request_contexts.insert(cache_key, ctx.clone());
        Some(ctx)
    }

    fn spawn_child_browser(
        &mut self,
        role: BrowserRole,
        url: &str,
        bounds: RectBounds,
        storage_key: Option<&str>,
        is_private: bool,
    ) {
        if self.created_roles.contains(&role) {
            return;
        }
        self.created_roles.insert(role);
        self.client_state.cancelled_roles.lock().unwrap().remove(&role);

        let parent_handle: cef::sys::cef_window_handle_t =
            unsafe { std::mem::transmute(self.hwnd_main.0) };
        let cef_rect = Rect {
            x: bounds.x,
            y: bounds.y,
            width: bounds.width.max(1),
            height: bounds.height.max(1),
        };
        let mut win_info = WindowInfo::default().set_as_child(parent_handle, &cef_rect);
        win_info.runtime_style = RuntimeStyle::ALLOY;

        let mut browser_settings = BrowserSettings {
            size: std::mem::size_of::<cef::sys::_cef_browser_settings_t>(),
            ..Default::default()
        };
        let mut client = BrexCefClient::new(role, self.client_state.clone());
        let mut ctx_opt = storage_key
            .and_then(|k| self.get_or_create_request_context(k, is_private));

        browser_host_create_browser(
            Some(&win_info),
            Some(&mut client),
            Some(&CefString::from(url)),
            Some(&mut browser_settings),
            None,
            ctx_opt.as_mut(),
        );
    }

    fn send_cdp_command(
        &mut self,
        browser: &Browser,
        method: &str,
        params: serde_json::Value,
    ) -> Option<(i32, i32)> {
        let bid = browser.identifier();
        let host = browser.host()?;
        if !self.devtools_attached.contains(&bid) {
            let mut obs = BrexDevToolsObserver::new(self.client_state.clone());
            if let Some(reg) = host.add_dev_tools_message_observer(Some(&mut obs)) {
                self.devtools_regs.push(reg);
            }
            self.devtools_attached.insert(bid);
        }
        let msg_id = self.next_cdp_id.fetch_add(1, Ordering::SeqCst);
        let payload = serde_json::json!({
            "id": msg_id,
            "method": method,
            "params": params,
        })
        .to_string();
        let _ = host.send_dev_tools_message(Some(payload.as_bytes()));
        Some((bid, msg_id))
    }

    fn browser_for(&self, role: BrowserRole) -> Option<Browser> {
        self.client_state.browser_map.lock().unwrap().get(&role).cloned()
    }

    fn child_hwnd(browser: &Browser) -> Option<HWND> {
        let host = browser.host()?;
        let raw = host.window_handle();
        let ptr = raw.0;
        if ptr.is_null() {
            None
        } else {
            Some(HWND(ptr as *mut c_void))
        }
    }

    unsafe fn apply_card_rgn(
        hwnd: HWND,
        width: i32,
        height: i32,
        radius_px: i32,
        holes: &[[i32; 4]],
    ) {
        if (radius_px > 0 || !holes.is_empty()) && width > 20 && height > 20 {
            let rgn = if radius_px > 0 {
                let d = radius_px * 2;
                CreateRoundRectRgn(0, 0, width + 1, height + 1, d, d)
            } else {
                CreateRectRgn(0, 0, width, height)
            };
            if rgn.0.is_null() {
                return;
            }
            for &[l, t, r, b] in holes {
                let hole = CreateRoundRectRgn(l, t, r + 1, b + 1, 24, 24);
                if !hole.0.is_null() {
                    let _ = CombineRgn(Some(rgn), Some(rgn), Some(hole), RGN_DIFF);
                    let _ = DeleteObject(hole.into());
                }
            }
            if SetWindowRgn(hwnd, Some(rgn), true) == 0 {
                let _ = DeleteObject(rgn.into());
            }
        } else {
            let _ = SetWindowRgn(hwnd, None, true);
        }
    }

    pub fn initialize_shell(&mut self, shell_url: &str) {
        let (w, h) = self.client_rect();
        self.spawn_child_browser(
            BrowserRole::Shell,
            shell_url,
            RectBounds {
                x: 0,
                y: 0,
                width: w,
                height: h,
            },
            None,
            false,
        );
    }

    pub fn resize_shell(&mut self, width: i32, height: i32) {
        if unsafe { IsIconic(self.hwnd_main).as_bool() } || width < 180 || height < 80 {
            return;
        }
        let w = width.max(1);
        let h = height.max(1);
        if let Some(shell) = self.browser_for(BrowserRole::Shell) {
            if let Some(hwnd) = Self::child_hwnd(&shell) {
                let mut child_rect = RECT::default();
                let mut client_tl = POINT { x: 0, y: 0 };
                let aligned = unsafe {
                    GetWindowRect(hwnd, &mut child_rect).is_ok()
                        && ClientToScreen(self.hwnd_main, &mut client_tl).as_bool()
                        && child_rect.left == client_tl.x
                        && child_rect.top == client_tl.y
                        && (child_rect.right - child_rect.left) == w
                        && (child_rect.bottom - child_rect.top) == h
                };
                if aligned && self.last_shell_size == Some((w, h)) {
                    return;
                }
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_BOTTOM),
                        0,
                        0,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
                self.last_shell_size = Some((w, h));
            }
            if let Some(h_host) = shell.host() {
                h_host.was_resized();
            }
        }
    }

    pub fn set_minimized(&mut self, minimized: bool) {
        if minimized {
            // Do not call was_hidden(1) on Shell or child panes during minimize:
            // leaving Chromium's Alloy compositor awake prevents Windows 11 DComp surface loss.
            self.last_shell_size = None;
        }
    }

    pub fn restore_from_minimize(&mut self, width: i32, height: i32) {
        if unsafe { IsIconic(self.hwnd_main).as_bool() } || width < 180 || height < 80 {
            return;
        }
        let w = width.max(1);
        let h = height.max(1);
        self.last_shell_size = None;
        self.last_pane_rect.clear();
        self.visible_roles.clear();
        self.hidden_roles.clear();

        if let Some(shell) = self.browser_for(BrowserRole::Shell) {
            if let Some(hwnd) = Self::child_hwnd(&shell) {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOWNA);
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_BOTTOM),
                        0,
                        0,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                    );
                    let _ = RedrawWindow(
                        Some(hwnd),
                        None,
                        None,
                        RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW,
                    );
                }
                self.last_shell_size = Some((w, h));
            }
            if let Some(h_host) = shell.host() {
                h_host.was_hidden(0);
                h_host.was_resized();
            }
        }
    }

    pub fn notify_moved(&self) {
        if let Some(shell) = self.browser_for(BrowserRole::Shell) {
            if let Some(h) = shell.host() {
                h.notify_move_or_resize_started();
            }
        }
        for (role, _) in &self.last_active_panes {
            if let Some(b) = self.browser_for(*role) {
                if let Some(h) = b.host() {
                    h.notify_move_or_resize_started();
                }
            }
        }
    }

    pub fn settle_restore_frame(&mut self, phase: u8) {
        if unsafe { IsIconic(self.hwnd_main).as_bool() } {
            return;
        }
        unsafe {
            let _ = SetWindowPos(
                self.hwnd_main,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
        let (w, h) = self.client_rect();
        if w < 180 || h < 80 {
            return;
        }
        let panes = self.last_active_panes.clone();

        if phase == 1 {
            if let Some(shell) = self.browser_for(BrowserRole::Shell) {
                if let Some(hwnd) = Self::child_hwnd(&shell) {
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            Some(HWND_BOTTOM),
                            0,
                            0,
                            w,
                            (h - 1).max(1),
                            SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                        );
                    }
                    self.last_shell_size = Some((w, (h - 1).max(1)));
                }
                if let Some(h_host) = shell.host() {
                    h_host.was_hidden(0);
                    h_host.was_resized();
                }
            }
            for (role, rect) in panes {
                if let Some(b) = self.browser_for(role) {
                    if let Some(hwnd) = Self::child_hwnd(&b) {
                        unsafe {
                            let _ = SetWindowPos(
                                hwnd,
                                Some(HWND_TOP),
                                rect.x,
                                rect.y,
                                rect.width.max(1),
                                (rect.height - 1).max(1),
                                SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                            );
                        }
                    }
                    if let Some(h_host) = b.host() {
                        h_host.was_hidden(0);
                        h_host.was_resized();
                    }
                }
            }
            return;
        }

        // Phase 2 (~180ms) & Phase 3 (~340ms post-DWM animation): restore exact bounds & kick compositor
        self.last_shell_size = None;
        self.last_pane_rect.clear();
        self.visible_roles.clear();
        self.hidden_roles.clear();

        if let Some(shell) = self.browser_for(BrowserRole::Shell) {
            if let Some(hwnd) = Self::child_hwnd(&shell) {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOWNA);
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_BOTTOM),
                        0,
                        0,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                    );
                    let _ = RedrawWindow(
                        Some(hwnd),
                        None,
                        None,
                        RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW,
                    );
                }
                self.last_shell_size = Some((w, h));
            }
            if let Some(h_host) = shell.host() {
                h_host.was_hidden(0);
                h_host.notify_move_or_resize_started();
                h_host.was_resized();
            }
            if let Some(frame) = shell.main_frame() {
                frame.execute_java_script(
                    Some(&CefString::from(
                        "requestAnimationFrame(() => window.dispatchEvent(new Event('resize')));",
                    )),
                    Some(&CefString::from("brex://app/ipc")),
                    0,
                );
            }
        }
        for (role, rect) in panes {
            if let Some(b) = self.browser_for(role) {
                if let Some(hwnd) = Self::child_hwnd(&b) {
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_SHOWNA);
                        let _ = SetWindowPos(
                            hwnd,
                            Some(HWND_TOP),
                            rect.x,
                            rect.y,
                            rect.width.max(1),
                            rect.height.max(1),
                            SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                        );
                        let _ = RedrawWindow(
                            Some(hwnd),
                            None,
                            None,
                            RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW,
                        );
                    }
                    self.last_pane_rect.insert(role, rect);
                    self.visible_roles.insert(role);
                }
                if let Some(h_host) = b.host() {
                    h_host.was_hidden(0);
                    h_host.notify_move_or_resize_started();
                    h_host.was_resized();
                }
            }
        }
    }

    pub fn execute_command(&mut self, cmd: EngineCommand) {
        match cmd {
            EngineCommand::InitializeShell { shell_url } => {
                self.initialize_shell(&shell_url);
            }
            EngineCommand::PushShellState { payload_json } => {
                if let Some(shell) = self.browser_for(BrowserRole::Shell) {
                    if let Some(frame) = shell.main_frame() {
                        let js = format!("window.__brexOnHostMessage?.({payload_json});");
                        frame.execute_java_script(
                            Some(&CefString::from(js.as_str())),
                            Some(&CefString::from("brex://app/ipc")),
                            0,
                        );
                    }
                }
            }
            EngineCommand::DeliverOmniboxResults { request_id, results } => {
                let json = serde_json::json!({
                    "type": "omnibox_results",
                    "requestId": request_id,
                    "results": results,
                })
                .to_string();
                self.execute_command(EngineCommand::PushShellState { payload_json: json });
            }
            EngineCommand::EnsureTab {
                tab_id,
                profile_id,
                space_id,
                storage_key,
                is_private,
                url,
                reload_from_origin,
            } => {
                let role = BrowserRole::Tab(tab_id);
                if let Some(b) = self.browser_for(role) {
                    if let Some(frame) = b.main_frame() {
                        let cur = CefString::from(&frame.url()).to_string();
                        if cur != url {
                            frame.load_url(Some(&CefString::from(url.as_str())));
                        } else if reload_from_origin {
                            b.reload_ignore_cache();
                        }
                    }
                } else {
                    let _ = (profile_id, space_id);
                    let (w, h) = self.client_rect();
                    self.spawn_child_browser(
                        role,
                        &url,
                        RectBounds {
                            x: 240,
                            y: 44,
                            width: (w - 240).max(200),
                            height: (h - 44).max(200),
                        },
                        Some(&storage_key),
                        is_private,
                    );
                }
            }
            EngineCommand::CloseTab { tab_id } | EngineCommand::SuspendTab { tab_id } => {
                let role = BrowserRole::Tab(tab_id);
                let dt_role = BrowserRole::DevTools(tab_id);
                self.created_roles.remove(&role);
                self.last_rgn.remove(&role);
                self.last_pane_rect.remove(&role);
                self.visible_roles.remove(&role);
                self.hidden_roles.remove(&role);
                self.last_rgn.remove(&dt_role);
                self.last_pane_rect.remove(&dt_role);
                self.visible_roles.remove(&dt_role);
                self.hidden_roles.remove(&dt_role);
                if let Some(b) = self.browser_for(role) {
                    if let Some(hwnd) = Self::child_hwnd(&b) {
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                    }
                    if let Some(h) = b.host() {
                        if h.has_dev_tools() != 0 {
                            h.close_dev_tools();
                        }
                        h.close_browser(1);
                    }
                } else {
                    self.client_state.cancelled_roles.lock().unwrap().insert(role);
                }
            }
            EngineCommand::ResumeTab { .. } => {}
            EngineCommand::NavigateTab {
                tab_id,
                url,
                ignore_cache,
            } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(f) = b.main_frame() {
                        f.load_url(Some(&CefString::from(url.as_str())));
                    } else if ignore_cache {
                        b.reload_ignore_cache();
                    }
                }
            }
            EngineCommand::GoBack { tab_id } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if b.can_go_back() != 0 {
                        b.go_back();
                    }
                }
            }
            EngineCommand::GoForward { tab_id } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if b.can_go_forward() != 0 {
                        b.go_forward();
                    }
                }
            }
            EngineCommand::Reload {
                tab_id,
                ignore_cache,
            } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if ignore_cache {
                        b.reload_ignore_cache();
                    } else {
                        b.reload();
                    }
                }
            }
            EngineCommand::Stop { tab_id } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    b.stop_load();
                }
            }
            EngineCommand::SetMuted { tab_id, muted } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(h) = b.host() {
                        h.set_audio_muted(if muted { 1 } else { 0 });
                    }
                }
            }
            EngineCommand::SetZoom { tab_id, zoom } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(h) = b.host() {
                        // CEF zoom_level uses log(zoom) / log(1.2), so zoom=1.0 -> 0.0
                        let level = if zoom > 0.05 { zoom.ln() / 1.2f64.ln() } else { 0.0 };
                        h.set_zoom_level(level);
                    }
                }
            }
            EngineCommand::FindInPage {
                tab_id,
                query,
                forward,
                reset,
            } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(h) = b.host() {
                        if query.is_empty() {
                            h.stop_finding(1);
                        } else {
                            h.find(
                                Some(&CefString::from(query.as_str())),
                                if forward { 1 } else { 0 },
                                0,
                                if reset { 0 } else { 1 },
                            );
                        }
                    }
                }
            }
            EngineCommand::ExecuteScript { tab_id, script } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(f) = b.main_frame() {
                        f.execute_java_script(
                            Some(&CefString::from(script.as_str())),
                            Some(&CefString::from("brex://scripts/eval.js")),
                            0,
                        );
                    }
                }
            }
            EngineCommand::EvaluateScript {
                tab_id,
                request_id,
                script,
            } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    let params = serde_json::json!({
                        "expression": script,
                        "returnByValue": true,
                        "awaitPromise": true
                    });
                    if let Some((bid, msg_id)) = self.send_cdp_command(&b, "Runtime.evaluate", params) {
                        self.client_state
                            .pending_eval
                            .lock()
                            .unwrap()
                            .insert((bid, msg_id), (tab_id, request_id));
                        return;
                    }
                }
                self.client_state.emit(EngineEvent::ScriptResult {
                    tab_id,
                    request_id,
                    result_json: Some("{\"__brexMissingBrowser\":true}".to_string()),
                });
            }
            EngineCommand::OpenDevTools {
                tab_id,
                inspect_x,
                inspect_y,
                docked,
                dock_rect,
            } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(h) = b.host() {
                        let dt_role = BrowserRole::DevTools(tab_id);
                        if h.has_dev_tools() != 0 && inspect_x.is_none() && inspect_y.is_none() {
                            if let Some(dt_browser) = self.browser_for(dt_role) {
                                if let Some(dt_hwnd) = Self::child_hwnd(&dt_browser) {
                                    let already_docked = crate::client::is_child_hwnd(dt_hwnd.0 as isize);
                                    if !already_docked && !docked {
                                        unsafe {
                                            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                                                dt_hwnd,
                                                windows::Win32::UI::WindowsAndMessaging::SW_RESTORE,
                                            );
                                            let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(dt_hwnd);
                                        }
                                        return;
                                    } else if already_docked && docked {
                                        if let Some(r) = dock_rect {
                                            let dpi = unsafe { GetDpiForWindow(self.hwnd_main) };
                                            let dpi_scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
                                            let card_r = (10.0 * dpi_scale).round() as i32;
                                            self.sync_child_pane(
                                                dt_role,
                                                &dt_browser,
                                                dt_hwnd,
                                                Some(r),
                                                card_r,
                                                &[],
                                            );
                                        }
                                        return;
                                    }
                                }
                            }
                        }
                        self.last_rgn.remove(&dt_role);
                        self.last_pane_rect.remove(&dt_role);
                        self.visible_roles.remove(&dt_role);
                        self.hidden_roles.remove(&dt_role);
                        let mut wi = if docked {
                            let (cw, ch) = self.client_rect();
                            let fallback_w = (cw / 3).clamp(320, 620);
                            let r = dock_rect.unwrap_or(RectBounds {
                                x: (cw - fallback_w).max(240),
                                y: 44,
                                width: fallback_w,
                                height: (ch - 44).max(240),
                            });
                            let parent_handle: cef::sys::cef_window_handle_t =
                                unsafe { std::mem::transmute(self.hwnd_main.0) };
                            let cef_rect = Rect {
                                x: r.x,
                                y: r.y,
                                width: r.width.max(120),
                                height: r.height.max(120),
                            };
                            WindowInfo::default().set_as_child(parent_handle, &cef_rect)
                        } else {
                            let mut mr = RECT::default();
                            unsafe {
                                let _ = GetWindowRect(self.hwnd_main, &mut mr);
                            }
                            let main_w = (mr.right - mr.left).max(960);
                            let main_h = (mr.bottom - mr.top).max(640);
                            let dw = (main_w / 2).clamp(560, 920);
                            let dh = (main_h - 86).clamp(480, 920);
                            let dx = (mr.right - dw - 24).max(mr.left + 80);
                            let dy = mr.top + 52;
                            let no_parent: cef::sys::cef_window_handle_t = unsafe { std::mem::zeroed() };
                            let mut popup_wi = WindowInfo::default()
                                .set_as_popup(no_parent, "Brexzen Search DevTools");
                            popup_wi.bounds = Rect {
                                x: dx,
                                y: dy,
                                width: dw,
                                height: dh,
                            };
                            popup_wi
                        };
                        // Must match Alloy runtime style; DEFAULT triggers Chrome Views child parenting at (0,0).
                        wi.runtime_style = RuntimeStyle::ALLOY;
                        let mut bs = BrowserSettings {
                            size: std::mem::size_of::<cef::sys::_cef_browser_settings_t>(),
                            ..Default::default()
                        };
                        let mut client = BrexCefClient::new(
                            dt_role,
                            self.client_state.clone(),
                        );
                        let pt = cef::Point {
                            x: inspect_x.unwrap_or(0),
                            y: inspect_y.unwrap_or(0),
                        };
                        h.show_dev_tools(Some(&wi), Some(&mut client), Some(&mut bs), Some(&pt));
                    }
                }
            }
            EngineCommand::CloseDevTools { tab_id } => {
                let dt_role = BrowserRole::DevTools(tab_id);
                self.last_rgn.remove(&dt_role);
                self.last_pane_rect.remove(&dt_role);
                self.visible_roles.remove(&dt_role);
                self.hidden_roles.remove(&dt_role);
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(h) = b.host() {
                        if h.has_dev_tools() != 0 {
                            h.close_dev_tools();
                        }
                    }
                } else if let Some(dt_b) = self.browser_for(dt_role) {
                    if let Some(dt_h) = dt_b.host() {
                        dt_h.close_browser(1);
                    }
                }
            }
            EngineCommand::PrintTab { tab_id } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(h) = b.host() {
                        h.print();
                    }
                }
            }
            EngineCommand::ExportPdf { tab_id, dest_path } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(h) = b.host() {
                        let pdf_settings = cef::PdfPrintSettings {
                            size: std::mem::size_of::<cef::sys::_cef_pdf_print_settings_t>(),
                            print_background: 1,
                            ..Default::default()
                        };
                        h.print_to_pdf(
                            Some(&CefString::from(dest_path.as_str())),
                            Some(&pdf_settings),
                            None,
                        );
                    }
                }
            }
            EngineCommand::FocusTab { tab_id } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    if let Some(h) = b.host() {
                        h.set_focus(1);
                    }
                }
            }
            EngineCommand::FocusShell => {
                if let Some(shell) = self.browser_for(BrowserRole::Shell) {
                    if let Some(h) = shell.host() {
                        h.set_focus(1);
                    }
                }
            }
            EngineCommand::UpdateLayout {
                panes,
                peek,
                side_panel,
                devtools,
                modal_hides_tabs,
                cutouts,
            } => {
                self.apply_layout(panes, peek, side_panel, devtools, modal_hides_tabs, &cutouts);
            }
            EngineCommand::CaptureTabPreview { tab_id } => {
                let role = if tab_id.is_nil() {
                    BrowserRole::Shell
                } else {
                    BrowserRole::Tab(tab_id)
                };
                if let Some(b) = self.browser_for(role) {
                    if let Some((bid, msg_id)) = self.send_cdp_command(
                        &b,
                        "Page.captureScreenshot",
                        serde_json::json!({ "format": "jpeg", "quality": 70 }),
                    ) {
                        self.client_state
                            .pending_capture
                            .lock()
                            .unwrap()
                            .insert((bid, msg_id), tab_id);
                    }
                }
            }
            EngineCommand::CapturePageScreenshot { tab_id, mode, clip } => {
                if let Some(b) = self.browser_for(BrowserRole::Tab(tab_id)) {
                    let mut params = serde_json::json!({
                        "format": "png",
                        "fromSurface": true,
                        "captureBeyondViewport": matches!(mode, CaptureMode::FullPage),
                    });
                    if let Some(c) = clip {
                        params["clip"] = serde_json::json!({
                            "x": c.x.max(0.0),
                            "y": c.y.max(0.0),
                            "width": c.width.max(4.0),
                            "height": c.height.max(4.0),
                            "scale": c.scale.max(0.5),
                        });
                    }
                    if let Some((bid, msg_id)) =
                        self.send_cdp_command(&b, "Page.captureScreenshot", params)
                    {
                        self.client_state
                            .pending_screenshot
                            .lock()
                            .unwrap()
                            .insert((bid, msg_id), (tab_id, mode));
                    }
                }
            }
            EngineCommand::ControlDownload {
                download_id,
                action,
            } => {
                crate::client::apply_download_control(&self.client_state, download_id, action);
            }
            EngineCommand::CaptureFullScreenshot { .. }
            | EngineCommand::ApplyAppearance { .. }
            | EngineCommand::OpenAuxiliaryWindow { .. }
            | EngineCommand::ToggleGlobalLauncher
            | EngineCommand::WindowAction(_)
            | EngineCommand::QuitApplication => {}
        }
    }

    fn apply_layout(
        &mut self,
        panes: Vec<PaneLayoutSpec>,
        peek: Option<(String, RectBounds)>,
        side_panel: Option<(String, RectBounds)>,
        devtools: Option<(Uuid, RectBounds)>,
        modal_hides_tabs: bool,
        cutouts: &[RectBounds],
    ) {
        if unsafe { IsIconic(self.hwnd_main).as_bool() } {
            return;
        }
        let (w, h) = self.client_rect();
        if w < 180 || h < 80 {
            return;
        }
        self.resize_shell(w, h);

        let dpi_scale = unsafe {
            let dpi = GetDpiForWindow(self.hwnd_main);
            if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
        };
        let card_r = (10.0 * dpi_scale).round() as i32;
        let pane_map: HashMap<Uuid, RectBounds> = panes.into_iter().map(|p| (p.tab_id, p.rect)).collect();
        if modal_hides_tabs {
            self.last_active_panes.clear();
        } else {
            self.last_active_panes = pane_map
                .iter()
                .map(|(&tid, &r)| (BrowserRole::Tab(tid), r))
                .collect();
            if let Some((dt_tid, dt_rect)) = devtools {
                self.last_active_panes.push((BrowserRole::DevTools(dt_tid), dt_rect));
            }
        }

        let roles_and_browsers: Vec<(BrowserRole, Browser)> = self
            .client_state
            .browser_map
            .lock()
            .unwrap()
            .iter()
            .map(|(&r, b)| (r, b.clone()))
            .collect();

        for (role, browser) in roles_and_browsers {
            let Some(hwnd) = Self::child_hwnd(&browser) else { continue; };
            match role {
                BrowserRole::Tab(tid) => {
                    let target = if modal_hides_tabs {
                        None
                    } else {
                        pane_map.get(&tid).copied()
                    };
                    self.sync_child_pane(role, &browser, hwnd, target, card_r, cutouts);
                }
                BrowserRole::DevTools(tid) => {
                    // Never hide or resize undocked standalone DevTools popups during shell layout passes.
                    if !crate::client::is_child_hwnd(hwnd.0 as isize) {
                        continue;
                    }
                    let target = if modal_hides_tabs {
                        None
                    } else {
                        devtools.and_then(|(dt_id, r)| if dt_id == tid { Some(r) } else { None })
                    };
                    self.sync_child_pane(role, &browser, hwnd, target, card_r, cutouts);
                }
                _ => continue,
            }
        }

        self.sync_aux_browser(BrowserRole::Peek, peek, (12.0 * dpi_scale).round() as i32);
        self.sync_aux_browser(BrowserRole::SidePanel, side_panel, card_r);
    }

    fn sync_child_pane(
        &mut self,
        role: BrowserRole,
        browser: &Browser,
        hwnd: HWND,
        target: Option<RectBounds>,
        card_r: i32,
        cutouts: &[RectBounds],
    ) {
        if let Some(rect) = target {
            let wp = rect.width.max(1);
            let hp = rect.height.max(1);
            let norm_rect = RectBounds {
                x: rect.x,
                y: rect.y,
                width: wp,
                height: hp,
            };
            let was_visible = self.visible_roles.contains(&role);
            let rect_changed = self.last_pane_rect.get(&role) != Some(&norm_rect);
            let holes: Vec<[i32; 4]> = cutouts
                .iter()
                .filter_map(|c| {
                    let l = (c.x - rect.x).max(0);
                    let t = (c.y - rect.y).max(0);
                    let r = (c.x + c.width - rect.x).min(wp);
                    let b = (c.y + c.height - rect.y).min(hp);
                    if r > l && b > t {
                        Some([l, t, r, b])
                    } else {
                        None
                    }
                })
                .collect();
            unsafe {
                if rect_changed || !was_visible {
                    let (z_after, flags) = if was_visible {
                        (None, SWP_NOACTIVATE | SWP_NOZORDER)
                    } else {
                        (Some(HWND_TOP), SWP_NOACTIVATE)
                    };
                    let _ = SetWindowPos(
                        hwnd,
                        z_after,
                        rect.x,
                        rect.y,
                        wp,
                        hp,
                        flags,
                    );
                    self.last_pane_rect.insert(role, norm_rect);
                }
                let key = (wp, hp, card_r, holes.clone());
                if self.last_rgn.get(&role) != Some(&key) {
                    Self::apply_card_rgn(hwnd, wp, hp, card_r, &holes);
                    self.last_rgn.insert(role, key);
                }
                if !was_visible {
                    let _ = ShowWindow(hwnd, SW_SHOWNA);
                    self.visible_roles.insert(role);
                    self.hidden_roles.remove(&role);
                }
            }
            if let Some(host) = browser.host() {
                if !was_visible {
                    host.was_hidden(0);
                }
                if rect_changed || !was_visible {
                    host.was_resized();
                }
            }
            return;
        }
        self.visible_roles.remove(&role);
        if self.hidden_roles.insert(role) {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            if let Some(host) = browser.host() {
                host.was_hidden(1);
            }
        }
    }

    fn sync_aux_browser(
        &mut self,
        role: BrowserRole,
        target: Option<(String, RectBounds)>,
        radius: i32,
    ) {
        if let Some((url, rect)) = target {
            if !self.created_roles.contains(&role) {
                self.spawn_child_browser(role, &url, rect, Some("DefaultShared"), false);
                return;
            }
            if let Some(b) = self.browser_for(role) {
                if let Some(f) = b.main_frame() {
                    let cur = CefString::from(&f.url()).to_string();
                    if cur != url && !url.is_empty() {
                        f.load_url(Some(&CefString::from(url.as_str())));
                    }
                }
                if let Some(hwnd) = Self::child_hwnd(&b) {
                    let wp = rect.width.max(1);
                    let hp = rect.height.max(1);
                    unsafe {
                        let _ = SetWindowPos(hwnd, Some(HWND_TOP), rect.x, rect.y, wp, hp, SWP_NOACTIVATE);
                        let _ = ShowWindow(hwnd, SW_SHOWNA);
                        Self::apply_card_rgn(hwnd, wp, hp, radius, &[]);
                    }
                }
                if let Some(h) = b.host() {
                    h.was_hidden(0);
                    h.was_resized();
                }
            }
        } else if let Some(b) = self.browser_for(role) {
            if let Some(hwnd) = Self::child_hwnd(&b) {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            if let Some(h) = b.host() {
                h.was_hidden(1);
            }
        }
    }

    /// Cleanly closes all active CEF browser views and pumps until `on_before_close` drains.
    pub fn close_all(&self) {
        self.client_state.is_shutting_down.store(true, Ordering::SeqCst);
        let browsers: Vec<Browser> = self
            .client_state
            .browser_map
            .lock()
            .unwrap()
            .values()
            .cloned()
            .collect();
        for b in browsers {
            if let Some(h) = b.host() {
                h.close_browser(1);
            }
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(800);
        while !self.client_state.browser_map.lock().unwrap().is_empty()
            && std::time::Instant::now() < deadline
        {
            crate::runtime::pump_cef_work();
            let to_destroy: Vec<isize> = {
                let mut q = self.client_state.pending_destroy_hwnds.lock().unwrap();
                std::mem::take(&mut *q)
            };
            for raw in to_destroy {
                let target = HWND(raw as *mut c_void);
                if !target.0.is_null() && target != self.hwnd_main {
                    unsafe {
                        if IsWindow(Some(target)).as_bool() {
                            let _ = DestroyWindow(target);
                        }
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
