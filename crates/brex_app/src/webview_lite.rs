//! Lightweight WebView2 host for BrexSearchLite (uses Windows system WebView2 runtime).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;

use base64::Engine as _;
use brex_core::models::{
    AppearanceLook, DownloadControlAction, DownloadEntry, DownloadState, PerformanceProfile,
    PermissionChoice, ProxyMode,
};
use brex_core::parsing::MarkdownRenderer;
use brex_core::security::{ClickTrackerStripper, PromptInjectionDetector, UrlClassifier};
use brex_win::ipc::AgentPageSnapshot;
use brex_win::scripts::all_document_created_scripts;
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2Controller,
    ICoreWebView2Controller2, ICoreWebView2DownloadOperation, ICoreWebView2Environment,
    ICoreWebView2Environment10, ICoreWebView2EnvironmentOptions, ICoreWebView2Settings4,
    ICoreWebView2_15, ICoreWebView2_16, ICoreWebView2_19, ICoreWebView2_3, ICoreWebView2_4,
    ICoreWebView2_7, ICoreWebView2_8, COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
    COREWEBVIEW2_COLOR, COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED,
    COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED,
    COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
    COREWEBVIEW2_PERMISSION_KIND_CAMERA,
    COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
    COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
    COREWEBVIEW2_PERMISSION_STATE_DEFAULT, COREWEBVIEW2_PERMISSION_STATE_DENY,
    COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER, COREWEBVIEW2_WEB_ERROR_STATUS,
    COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED,
    COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
    COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
    COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
};
use webview2_com::{
    pwstr_from_str, string_from_pcwstr, take_pwstr, AcceleratorKeyPressedEventHandler,
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, BytesReceivedChangedEventHandler,
    CallDevToolsProtocolMethodCompletedHandler, CapturePreviewCompletedHandler,
    CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DocumentTitleChangedEventHandler, DownloadStartingEventHandler, ExecuteScriptCompletedHandler,
    FaviconChangedEventHandler, GetFaviconCompletedHandler,
    IsDocumentPlayingAudioChangedEventHandler, IsMutedChangedEventHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, PrintToPdfCompletedHandler,
    SourceChangedEventHandler, StateChangedEventHandler, TrySuspendCompletedHandler,
    WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
};
use windows::core::{w, BOOL, HRESULT, HSTRING, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
use windows::Win32::System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetWindow, IsIconic, IsWindowVisible, MessageBoxW, SetForegroundWindow,
    SetWindowPos, ShowWindow, GW_CHILD, GW_HWNDNEXT, HWND_BOTTOM, HWND_TOP, MB_ICONERROR, MB_OK,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE,
    SW_SHOW,
};

use crate::bridge::{AppState, HostCommand, PaneBoundsSpec, RectSpec, WindowCmd};
use crate::ui::{resolve_frontend_asset, SEARCH_ICON_PNG};
use crate::win32::{
    apply_dwm_appearance, create_popup_window, drag_move_window, drag_resize_window,
    force_redraw_tree, get_client_size, get_window_rect_tuple, schedule_restore_settle,
    toggle_fullscreen, WindowEvent,
};

struct TabWebView {
    ctrl: ICoreWebView2Controller,
    wv: ICoreWebView2,
    hwnd: Option<HWND>,
    loaded_url: String,
    loaded_host: String,
    low_mem: bool,
    suspended: bool,
    hidden_since: Option<std::time::Instant>,
    last_rgn: Option<(i32, i32, i32)>,
}

struct AuxiliaryWebView {
    ctrl: Option<ICoreWebView2Controller>,
    wv: Option<ICoreWebView2>,
    hwnd: Option<HWND>,
    target_url: String,
    visible: bool,
    creating: bool,
    last_rgn: Option<(i32, i32, i32)>,
}

thread_local! {
    static LITE_DOWNLOADS: RefCell<HashMap<Uuid, ICoreWebView2DownloadOperation>> =
        RefCell::new(HashMap::new());
}

pub struct PopupHostWindow {
    pub hwnd: HWND,
    pub ctrl: Option<ICoreWebView2Controller>,
    pub wv: Option<ICoreWebView2>,
    pub is_launcher: bool,
}

pub struct WebViewHost {
    pub hwnd_main: HWND,
    pub app: Arc<AppState>,
    pub env: Option<ICoreWebView2Environment>,
    pub chrome_ctrl: Option<ICoreWebView2Controller>,
    pub chrome_wv: Option<ICoreWebView2>,
    pub chrome_hwnd: Option<HWND>,
    tabs: HashMap<Uuid, TabWebView>,
    creating_tabs: HashMap<Uuid, bool>,
    peek_aux: AuxiliaryWebView,
    side_panel_aux: AuxiliaryWebView,
    last_panes: Vec<PaneBoundsSpec>,
    last_modal_hides: bool,
    last_look: Option<AppearanceLook>,
    last_visible_live_tab: Option<Uuid>,
    last_preview_capture: HashMap<Uuid, std::time::Instant>,
    last_redirect_guard: HashMap<Uuid, String>,
    dns_retries: HashMap<Uuid, (String, u8)>,
    pub popups: HashMap<isize, PopupHostWindow>,
    pub launcher_hwnd: Option<HWND>,
    self_rc: Option<Rc<RefCell<WebViewHost>>>,
}

impl WebViewHost {
    pub fn new(hwnd_main: HWND, app: Arc<AppState>) -> Rc<RefCell<Self>> {
        let host = Rc::new(RefCell::new(Self {
            hwnd_main,
            app,
            env: None,
            chrome_ctrl: None,
            chrome_wv: None,
            chrome_hwnd: None,
            tabs: HashMap::new(),
            creating_tabs: HashMap::new(),
            peek_aux: AuxiliaryWebView {
                ctrl: None,
                wv: None,
                hwnd: None,
                target_url: String::new(),
                visible: false,
                creating: false,
                last_rgn: None,
            },
            side_panel_aux: AuxiliaryWebView {
                ctrl: None,
                wv: None,
                hwnd: None,
                target_url: String::new(),
                visible: false,
                creating: false,
                last_rgn: None,
            },
            last_panes: Vec::new(),
            last_modal_hides: false,
            last_look: None,
            last_visible_live_tab: None,
            last_preview_capture: HashMap::new(),
            last_redirect_guard: HashMap::new(),
            dns_retries: HashMap::new(),
            popups: HashMap::new(),
            launcher_hwnd: None,
            self_rc: None,
        }));
        host.borrow_mut().self_rc = Some(Rc::clone(&host));
        Self::init_environment(&host);
        host
    }

    fn init_environment(host_rc: &Rc<RefCell<Self>>) {
        let (udf, extra_args) = {
            let h = host_rc.borrow();
            let udf = h
                .app
                .data_manager
                .root_path
                .join("WebView2RuntimeData")
                .to_string_lossy()
                .into_owned();
            let g = h.app.inner.read().unwrap();
            let perf = g.settings.performance_profile;
            let cache_bytes = match perf {
                PerformanceProfile::LowMemory => 33_554_432,
                PerformanceProfile::Balanced => 67_108_864,
                PerformanceProfile::MaxSpeed => 134_217_728,
            };
            let mut args = vec![
                "--disable-features=msWebOOUI,msPdfOOUI,CalculateNativeWinOcclusion,DirectCompositionUseNV12DecodeSwapChain".to_string(),
                "--disable-direct-composition-video-overlays".to_string(),
                "--enable-features=QuickIntensiveWakeUpThrottlingAfterLoading,BackForwardCache".to_string(),
                "--process-per-site".to_string(),
                "--no-pings".to_string(),
                "--disable-domain-reliability".to_string(),
                "--autoplay-policy=document-user-activation-required".to_string(),
                format!("--disk-cache-size={cache_bytes}"),
                format!("--renderer-process-limit={}", perf.renderer_process_limit()),
            ];
            if let Some(debug_port) = g.remote_debug_active_port {
                args.push(format!("--remote-debugging-port={debug_port}"));
                args.push("--remote-allow-origins=*".to_string());
            }
            match g.settings.proxy.mode {
                ProxyMode::Http if !g.settings.proxy.host.trim().is_empty() && g.settings.proxy.port > 0 => {
                    args.push(format!("--proxy-server={}:{}", g.settings.proxy.host.trim(), g.settings.proxy.port));
                }
                ProxyMode::Socks5 if !g.settings.proxy.host.trim().is_empty() && g.settings.proxy.port > 0 => {
                    args.push(format!("--proxy-server=socks5://{}:{}", g.settings.proxy.host.trim(), g.settings.proxy.port));
                }
                _ => {}
            }
            (udf, args.join(" "))
        };

        Self::create_webview2_env(host_rc, &udf, &extra_args, true);
    }

    fn create_webview2_env(
        host_rc: &Rc<RefCell<Self>>,
        udf: &str,
        extra_args: &str,
        allow_fallback: bool,
    ) {
        let opts = CoreWebView2EnvironmentOptions::default();
        if !extra_args.is_empty() {
            unsafe {
                opts.set_additional_browser_arguments(extra_args.to_string());
            }
        }
        let opts_iface: ICoreWebView2EnvironmentOptions = opts.into();
        let w_udf = HSTRING::from(udf);
        let hwnd_main = host_rc.borrow().hwnd_main;
        let host_clone = Rc::clone(host_rc);
        let fallback_udf = host_rc
            .borrow()
            .app
            .data_manager
            .root_path
            .join("WebView2RuntimeData_Secondary")
            .to_string_lossy()
            .into_owned();
        let extra_owned = extra_args.to_string();

        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |res, env| {
                if let Err(err) = res {
                    if allow_fallback {
                        Self::create_webview2_env(&host_clone, &fallback_udf, &extra_owned, false);
                        return Ok(());
                    }
                    Self::show_webview2_missing_dialog(
                        hwnd_main,
                        &format!("WebView2 initialization failed ({:?}).", err),
                    );
                    return Ok(());
                }
                if let Some(environment) = env {
                    if let Ok(mut host) = host_clone.try_borrow_mut() {
                        host.env = Some(environment.clone());
                    }
                    Self::create_chrome_controller(&host_clone, &environment);
                } else {
                    Self::show_webview2_missing_dialog(
                        hwnd_main,
                        "WebView2 runtime environment could not be created.",
                    );
                }
                Ok(())
            },
        ));

        unsafe {
            if let Err(err) = CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(w_udf.as_ptr()),
                &opts_iface,
                &handler,
            ) {
                Self::show_webview2_missing_dialog(
                    hwnd_main,
                    &format!("Microsoft Edge WebView2 Runtime is required ({:?}).", err),
                );
            }
        }
    }

    fn show_webview2_missing_dialog(hwnd: HWND, detail: &str) {
        let body = format!(
            "Brexzen Search requires the Microsoft Edge WebView2 Evergreen Runtime to display web pages.\n\n{detail}\n\nInstall it from:\nhttps://developer.microsoft.com/en-us/microsoft-edge/webview2/"
        );
        let w_body = HSTRING::from(&body);
        unsafe {
            let _ = MessageBoxW(
                Some(hwnd),
                PCWSTR(w_body.as_ptr()),
                w!("Brexzen Search — WebView2 Runtime Required"),
                MB_OK | MB_ICONERROR,
            );
        }
    }

    fn create_chrome_controller(host_rc: &Rc<RefCell<Self>>, env: &ICoreWebView2Environment) {
        let hwnd = host_rc.borrow().hwnd_main;
        let host_clone = Rc::clone(host_rc);
        let env_clone = env.clone();

        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |res, ctrl_opt| {
                if res.is_ok() {
                    if let Some(ctrl) = ctrl_opt {
                        Self::setup_chrome_webview(&host_clone, &env_clone, ctrl);
                    }
                }
                Ok(())
            },
        ));

        unsafe {
            let _ = env.CreateCoreWebView2Controller(hwnd, &handler);
        }
    }

    fn setup_chrome_webview(
        host_rc: &Rc<RefCell<Self>>,
        env: &ICoreWebView2Environment,
        ctrl: ICoreWebView2Controller,
    ) {
        let hwnd = host_rc.borrow().hwnd_main;
        let (w, h) = get_client_size(hwnd);
        let is_max = unsafe { windows::Win32::UI::WindowsAndMessaging::IsZoomed(hwnd).as_bool() };
        let look = {
            let app = Arc::clone(&host_rc.borrow().app);
            let mut g = app.inner.write().unwrap();
            g.is_maximized = is_max;
            g.settings.look
        };
        Self::apply_controller_background(&ctrl, look);
        unsafe {
            let _ = ctrl.SetBounds(RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            });
            let _ = ctrl.SetIsVisible(true);
            let Ok(wv) = ctrl.CoreWebView2() else {
                return;
            };
            if let Ok(settings) = wv.Settings() {
                let _ = settings.SetAreDefaultContextMenusEnabled(true);
                let _ = settings.SetIsStatusBarEnabled(false);
                let _ = settings.SetIsZoomControlEnabled(false);
                let _ = settings.SetAreDevToolsEnabled(true);
            }

            let filter = w!("https://brex.internal/*");
            let _ = wv.AddWebResourceRequestedFilter(filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);

            let env_req = env.clone();
            let app_req = Arc::clone(&host_rc.borrow().app);
            let mut tok = 0i64;
            let _ = wv.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args_opt| {
                    let Some(args) = args_opt else { return Ok(()); };
                    let Ok(req) = args.Request() else { return Ok(()); };
                    let mut uri_raw = PWSTR::null();
                    if req.Uri(&mut uri_raw).is_ok() {
                        let uri = take_pwstr(uri_raw);
                        if let Some(resp) = Self::serve_internal_asset(&env_req, &app_req, &uri) {
                            let _ = args.SetResponse(&resp);
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            let app_msg = Arc::clone(&host_rc.borrow().app);
            let _ = wv.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args_opt| {
                    let Some(args) = args_opt else { return Ok(()); };
                    let mut src_raw = PWSTR::null();
                    let src_ok = args
                        .Source(&mut src_raw)
                        .ok()
                        .map(|_| take_pwstr(src_raw))
                        .map(|u| u.starts_with("https://brex.internal/"))
                        .unwrap_or(false);
                    if !src_ok {
                        return Ok(());
                    }
                    let mut msg_raw = PWSTR::null();
                    if args.TryGetWebMessageAsString(&mut msg_raw).is_ok() {
                        let text = take_pwstr(msg_raw);
                        app_msg.handle_webview_message(&text, None);
                    }
                    Ok(())
                })),
                &mut tok,
            );

            let app_acc = Arc::clone(&host_rc.borrow().app);
            let host_acc = Rc::clone(host_rc);
            let _ = ctrl.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args_opt| {
                    Self::handle_accelerator(&app_acc, &host_acc, args_opt, true);
                    Ok(())
                })),
                &mut tok,
            );

            {
                let child_hwnd = GetWindow(hwnd, GW_CHILD).ok();
                if let Some(ch) = child_hwnd {
                    let _ = SetWindowPos(
                        ch,
                        Some(HWND_BOTTOM),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                let mut h_mut = host_rc.borrow_mut();
                h_mut.chrome_ctrl = Some(ctrl);
                h_mut.chrome_wv = Some(wv.clone());
                h_mut.chrome_hwnd = child_hwnd;
            }

            let url_h = HSTRING::from("https://brex.internal/index.html");
            let _ = wv.Navigate(PCWSTR(url_h.as_ptr()));
        }
    }

    fn serve_internal_asset(
        env: &ICoreWebView2Environment,
        app: &Arc<AppState>,
        uri: &str,
    ) -> Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2WebResourceResponse>
    {
        let parsed = url::Url::parse(uri).ok()?;
        let path = parsed.path();
        let (bytes, mime): (Vec<u8>, &str) = match path {
            "/icon.png" => (SEARCH_ICON_PNG.to_vec(), "image/png"),
            "/favicon" => {
                let host = parsed
                    .query_pairs()
                    .find(|(k, _)| k == "host")
                    .map(|(_, v)| v.into_owned())
                    .unwrap_or_default();
                let dark = brex_win::system::is_look_dark(
                    app.inner.read().unwrap().settings.look,
                );
                if let Some(icon_bytes) = app.favicons.get_icon(&host, dark) {
                    (icon_bytes, "image/png")
                } else {
                    (Self::fallback_monogram_svg(&host).into_bytes(), "image/svg+xml; charset=utf-8")
                }
            }
            other => {
                let target = if other == "/" { "/index.html" } else { other };
                let (b, m) = resolve_frontend_asset(target)
                    .or_else(|| resolve_frontend_asset("/index.html"))?;
                (b.to_vec(), m)
            }
        };

        let stream = unsafe { SHCreateMemStream(Some(&bytes))? };
        let headers = HSTRING::from(format!(
            "Content-Type: {mime}\r\n\
             Cache-Control: no-cache\r\n\
             Access-Control-Allow-Origin: https://brex.internal\r\n\
             Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'none'; frame-ancestors 'none'\r\n\
             X-Content-Type-Options: nosniff\r\n\
             X-Frame-Options: DENY\r\n\
             Referrer-Policy: no-referrer"
        ));
        unsafe {
            env.CreateWebResourceResponse(&stream, 200, w!("OK"), PCWSTR(headers.as_ptr()))
                .ok()
        }
    }

    fn fallback_monogram_svg(host: &str) -> String {
        let clean = host.trim_start_matches("www.");
        let ch = clean
            .chars()
            .next()
            .filter(|c| c.is_ascii_alphanumeric())
            .unwrap_or('S')
            .to_ascii_uppercase();
        let hue: u32 = clean.bytes().fold(210u32, |acc, b| (acc.wrapping_mul(31) + b as u32) % 360);
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\"><rect width=\"32\" height=\"32\" rx=\"8\" fill=\"hsl({hue},48%,36%)\"/><text x=\"16\" y=\"21\" text-anchor=\"middle\" font-family=\"Segoe UI,sans-serif\" font-size=\"16\" font-weight=\"600\" fill=\"#fff\">{ch}</text></svg>"
        )
    }

    pub fn resize_chrome(&mut self, width: i32, height: i32, maximized: bool) {
        if unsafe { IsIconic(self.hwnd_main).as_bool() } || width < 180 || height < 80 {
            return;
        }
        if let Some(ref ctrl) = self.chrome_ctrl {
            unsafe {
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: width.max(1),
                    bottom: height.max(1),
                });
            }
        }
        let max_changed = {
            let mut g = self.app.inner.write().unwrap();
            let changed = g.is_maximized != maximized;
            if changed {
                g.is_maximized = maximized;
            }
            changed
        };
        if max_changed {
            self.app.emit(HostCommand::SyncChromeUi);
        }
    }

    pub fn on_moved(&mut self) {
        if unsafe { IsIconic(self.hwnd_main).as_bool() } {
            return;
        }
        if let Some(ref ctrl) = self.chrome_ctrl {
            unsafe {
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
        }
        for tw in self.tabs.values() {
            unsafe {
                let _ = tw.ctrl.NotifyParentWindowPositionChanged();
            }
        }
    }

    pub fn on_minimized(&mut self) {
        if let Some(ref ctrl) = self.chrome_ctrl {
            unsafe {
                let _ = ctrl.SetIsVisible(false);
            }
        }
        for tw in self.tabs.values() {
            unsafe {
                let _ = tw.ctrl.SetIsVisible(false);
            }
        }
        if let Some(ref ctrl) = self.peek_aux.ctrl {
            unsafe {
                let _ = ctrl.SetIsVisible(false);
            }
        }
        if let Some(ref ctrl) = self.side_panel_aux.ctrl {
            unsafe {
                let _ = ctrl.SetIsVisible(false);
            }
        }
    }

    pub fn on_restored(&mut self, width: i32, height: i32, maximized: bool) {
        if unsafe { IsIconic(self.hwnd_main).as_bool() } || width < 180 || height < 80 {
            return;
        }
        {
            let mut g = self.app.inner.write().unwrap();
            g.is_maximized = maximized;
        }
        if let Some(ref ctrl) = self.chrome_ctrl {
            unsafe {
                let _ = ctrl.SetIsVisible(true);
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: width.max(1),
                    bottom: height.max(1),
                });
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
        }
        if let Some(ch) = self.chrome_hwnd {
            unsafe {
                let _ = SetWindowPos(
                    ch,
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        if !self.last_modal_hides {
            for spec in &self.last_panes {
                if let Some(tw) = self.tabs.get(&spec.tab_id) {
                    unsafe {
                        let _ = tw.ctrl.SetIsVisible(true);
                        let _ = tw.ctrl.SetBounds(RECT {
                            left: spec.rect.x,
                            top: spec.rect.y,
                            right: spec.rect.x + spec.rect.width.max(1),
                            bottom: spec.rect.y + spec.rect.height.max(1),
                        });
                        let _ = tw.ctrl.NotifyParentWindowPositionChanged();
                    }
                }
            }
        }
        if let Some(ref wv) = self.chrome_wv {
            unsafe {
                let js = w!("window.dispatchEvent(new Event('resize'));");
                let _ = wv.ExecuteScript(js, None);
            }
        }
        schedule_restore_settle(self.hwnd_main);
        for aux in [&self.peek_aux, &self.side_panel_aux] {
            if let (Some(ref ctrl), Some(rgn)) = (&aux.ctrl, aux.last_rgn) {
                unsafe {
                    let _ = ctrl.SetIsVisible(true);
                    let _ = ctrl.NotifyParentWindowPositionChanged();
                    if let Some(hwnd) = aux.hwnd {
                        Self::apply_card_corner_rgn(hwnd, rgn.0, rgn.1, rgn.2);
                    }
                }
            }
        }
        force_redraw_tree(self.hwnd_main);
        self.app.emit_layout_sync();
        self.app.emit(HostCommand::SyncChromeUi);
    }

    pub fn on_restore_settle(&mut self, phase: u8) {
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
        let (w, h) = get_client_size(self.hwnd_main);
        if w < 180 || h < 80 {
            return;
        }
        let target_h = if phase == 1 { (h - 1).max(1) } else { h.max(1) };
        if let Some(ref ctrl) = self.chrome_ctrl {
            unsafe {
                let _ = ctrl.SetIsVisible(true);
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: w.max(1),
                    bottom: target_h,
                });
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
        }
        if let Some(ch) = self.chrome_hwnd {
            unsafe {
                let _ = SetWindowPos(
                    ch,
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        if !self.last_modal_hides {
            for spec in &self.last_panes {
                if let Some(tw) = self.tabs.get(&spec.tab_id) {
                    let th = if phase == 1 {
                        (spec.rect.height - 1).max(1)
                    } else {
                        spec.rect.height.max(1)
                    };
                    unsafe {
                        let _ = tw.ctrl.SetIsVisible(true);
                        let _ = tw.ctrl.SetBounds(RECT {
                            left: spec.rect.x,
                            top: spec.rect.y,
                            right: spec.rect.x + spec.rect.width.max(1),
                            bottom: spec.rect.y + th,
                        });
                        let _ = tw.ctrl.NotifyParentWindowPositionChanged();
                    }
                }
            }
        }
        force_redraw_tree(self.hwnd_main);
        if phase >= 2 {
            if let Some(ref wv) = self.chrome_wv {
                unsafe {
                    let js = w!("requestAnimationFrame(() => window.dispatchEvent(new Event('resize')));");
                    let _ = wv.ExecuteScript(js, None);
                }
            }
            self.app.emit_layout_sync();
            self.app.emit(HostCommand::SyncChromeUi);
        }
    }

    pub fn push_chrome_state(&self) {
        let payload = self.app.compute_state_json();
        let json_str = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
        let h_msg = HSTRING::from(&json_str);
        if let Some(ref wv) = self.chrome_wv {
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(h_msg.as_ptr()));
            }
        }
        for p in self.popups.values() {
            if p.is_launcher {
                if let Some(ref wv) = p.wv {
                    unsafe {
                        let _ = wv.PostWebMessageAsJson(PCWSTR(h_msg.as_ptr()));
                    }
                }
            }
        }
    }

    pub fn push_chrome_custom_json(&self, val: &Value) {
        if let Ok(s) = serde_json::to_string(val) {
            let h = HSTRING::from(&s);
            if let Some(ref wv) = self.chrome_wv {
                unsafe {
                    let _ = wv.PostWebMessageAsJson(PCWSTR(h.as_ptr()));
                }
            }
            for p in self.popups.values() {
                if p.is_launcher {
                    if let Some(ref wv) = p.wv {
                        unsafe {
                            let _ = wv.PostWebMessageAsJson(PCWSTR(h.as_ptr()));
                        }
                    }
                }
            }
        }
    }

    fn apply_controller_background(ctrl: &ICoreWebView2Controller, look: AppearanceLook) {
        let color = if brex_win::system::is_look_dark(look) {
            COREWEBVIEW2_COLOR {
                A: 255,
                R: 24,
                G: 27,
                B: 35,
            }
        } else {
            COREWEBVIEW2_COLOR {
                A: 255,
                R: 255,
                G: 255,
                B: 255,
            }
        };
        if let Ok(c2) = ctrl.cast::<ICoreWebView2Controller2>() {
            unsafe {
                let _ = c2.SetDefaultBackgroundColor(color);
            }
        }
    }

    fn set_webview_memory_target(wv: &ICoreWebView2, low: bool) {
        if let Ok(wv19) = wv.cast::<ICoreWebView2_19>() {
            unsafe {
                let _ = wv19.SetMemoryUsageTargetLevel(if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                });
            }
        }
    }

    fn find_untracked_child_hwnd(&self) -> Option<HWND> {
        unsafe {
            let mut cur = GetWindow(self.hwnd_main, GW_CHILD).ok()?;
            loop {
                let is_known = self.chrome_hwnd == Some(cur)
                    || self.tabs.values().any(|t| t.hwnd == Some(cur))
                    || self.peek_aux.hwnd == Some(cur)
                    || self.side_panel_aux.hwnd == Some(cur);
                if !is_known {
                    return Some(cur);
                }
                match GetWindow(cur, GW_HWNDNEXT) {
                    Ok(next) if !next.0.is_null() => cur = next,
                    _ => break,
                }
            }
        }
        None
    }

    unsafe fn apply_card_corner_rgn(hwnd: HWND, width: i32, height: i32, radius_px: i32) {
        if radius_px > 0 && width > 20 && height > 20 {
            let d = radius_px * 2;
            let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, d, d);
            if !rgn.0.is_null() {
                if SetWindowRgn(hwnd, Some(rgn), true) == 0 {
                    let _ = DeleteObject(rgn.into());
                }
            }
        } else {
            let _ = SetWindowRgn(hwnd, None, true);
        }
    }

    pub fn focus_chrome(&self) {
        if let Some(ref ctrl) = self.chrome_ctrl {
            unsafe {
                let _ = ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
    }

    pub fn process_command(&mut self, cmd: HostCommand) {
        match cmd {
            HostCommand::SyncChromeUi => {
                let (look, glass, style) = {
                    let g = self.app.inner.read().unwrap();
                    (g.settings.look, g.settings.glass_enabled, g.settings.glass_style)
                };
                apply_dwm_appearance(self.hwnd_main, look, glass, style);
                if self.last_look != Some(look) {
                    self.last_look = Some(look);
                    if let Some(ref ctrl) = self.chrome_ctrl {
                        Self::apply_controller_background(ctrl, look);
                    }
                    for tw in self.tabs.values() {
                        Self::apply_controller_background(&tw.ctrl, look);
                    }
                }
                self.push_chrome_state();
            }
            HostCommand::PushChromeJson(val) => {
                self.push_chrome_custom_json(&val);
            }
            HostCommand::FocusChrome => {
                self.focus_chrome();
            }
            HostCommand::DeliverOmniboxResults {
                request_id,
                results,
            } => {
                self.push_chrome_custom_json(&json!({
                    "type": "omnibox_results",
                    "requestId": request_id,
                    "results": results,
                }));
            }
            HostCommand::EnsureTabLoaded {
                tab_id,
                space_id,
                profile_id,
                url,
                is_private,
                reload_from_origin,
            } => {
                self.ensure_tab_webview(
                    tab_id,
                    space_id,
                    profile_id,
                    &url,
                    is_private,
                    reload_from_origin,
                );
            }
            HostCommand::CloseTabWebView { tab_id } | HostCommand::DiscardTabWebView { tab_id } => {
                if let Some(tw) = self.tabs.remove(&tab_id) {
                    unsafe {
                        let _ = tw.ctrl.Close();
                    }
                }
                self.creating_tabs.remove(&tab_id);
                self.last_redirect_guard.remove(&tab_id);
                self.last_preview_capture.remove(&tab_id);
                self.dns_retries.remove(&tab_id);
            }
            HostCommand::CaptureTabPreview { tab_id } => {
                self.capture_tab_preview(tab_id);
            }
            HostCommand::ExecuteTabScript { tab_id, script } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        let h = HSTRING::from(&script);
                        let _ = tw.wv.ExecuteScript(PCWSTR(h.as_ptr()), None);
                    }
                }
            }
            HostCommand::FindInPage {
                tab_id,
                query,
                forward,
                reset,
            } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    let js = if query.is_empty() {
                        "JSON.stringify(window.__search?.findClear?.()||{count:0,activeIndex:0});"
                            .to_string()
                    } else {
                        let delta = if reset { 0 } else if forward { 1 } else { -1 };
                        format!(
                            "JSON.stringify(window.__search?.find?.({}, {})||{{count:0,activeIndex:0}});",
                            serde_json::to_string(&query).unwrap_or_default(),
                            delta
                        )
                    };
                    let host_clone = self.self_rc.clone();
                    unsafe {
                        let h = HSTRING::from(&js);
                        let _ = tw.wv.ExecuteScript(
                            PCWSTR(h.as_ptr()),
                            &ExecuteScriptCompletedHandler::create(Box::new(move |res, json_out| {
                                if res.is_ok() {
                                    if let Ok(inner_str) = serde_json::from_str::<String>(&json_out) {
                                        if let Ok(v) = serde_json::from_str::<Value>(&inner_str) {
                                            if let Some(ref hr) = host_clone {
                                                hr.borrow().push_chrome_custom_json(&json!({
                                                    "type": "find_results",
                                                    "count": v.get("count").and_then(|x| x.as_i64()).unwrap_or(0),
                                                    "activeIndex": v.get("activeIndex").and_then(|x| x.as_i64()).unwrap_or(0),
                                                }));
                                            }
                                        }
                                    }
                                }
                                Ok(())
                            })),
                        );
                    }
                }
            }
            HostCommand::TabGoBack { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        let mut can = BOOL(0);
                        if tw.wv.CanGoBack(&mut can).is_ok() && can.as_bool() {
                            let _ = tw.wv.GoBack();
                        }
                    }
                }
            }
            HostCommand::TabGoForward { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        let mut can = BOOL(0);
                        if tw.wv.CanGoForward(&mut can).is_ok() && can.as_bool() {
                            let _ = tw.wv.GoForward();
                        }
                    }
                }
            }
            HostCommand::TabReload {
                tab_id,
                ignore_cache,
            } => {
                let mut is_live = false;
                if let Some(t) = self.app.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                    is_live = AppState::is_live_web_url(&t.url);
                    t.is_loading = is_live;
                    t.load_error = None;
                }
                self.app.emit_layout_sync();
                self.app.emit(HostCommand::SyncChromeUi);
                if is_live {
                    if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        if ignore_cache {
                            let _ = tw.wv.CallDevToolsProtocolMethod(
                                w!("Page.reload"),
                                w!("{\"ignoreCache\":true}"),
                                None,
                            );
                        } else {
                            let _ = tw.wv.Reload();
                        }
                    }
                }
                }
            }
            HostCommand::StopTabLoading { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        let _ = tw.wv.Stop();
                    }
                }
            }
            HostCommand::SetTabMuted { tab_id, muted } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    if let Ok(wv8) = tw.wv.cast::<ICoreWebView2_8>() {
                        unsafe {
                            let _ = wv8.SetIsMuted(muted);
                        }
                    }
                }
            }
            HostCommand::SetTabZoom { tab_id, zoom } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        let _ = tw.ctrl.SetZoomFactor(zoom);
                    }
                }
            }
            HostCommand::OpenDevTools { tab_id, .. } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        let _ = tw.wv.OpenDevToolsWindow();
                    }
                }
            }
            HostCommand::CloseDevTools { .. } => {}
            HostCommand::ExportTabPdf { tab_id, dest_path } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    if let Ok(wv7) = tw.wv.cast::<ICoreWebView2_7>() {
                        let h = HSTRING::from(&dest_path);
                        let app_pdf = Arc::clone(&self.app);
                        unsafe {
                            let _ = wv7.PrintToPdf(
                                PCWSTR(h.as_ptr()),
                                None,
                                &PrintToPdfCompletedHandler::create(Box::new(move |res, ok| {
                                    app_pdf.inner.write().unwrap().transient_toast = Some(
                                        if res.is_ok() && ok {
                                            "Exported PDF successfully.".to_string()
                                        } else {
                                            "PDF export failed.".to_string()
                                        },
                                    );
                                    app_pdf.emit(HostCommand::SyncChromeUi);
                                    Ok(())
                                })),
                            );
                        }
                    }
                }
            }
            HostCommand::PrintTab { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    if let Ok(wv16) = tw.wv.cast::<ICoreWebView2_16>() {
                        unsafe {
                            let _ = wv16.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER);
                        }
                    }
                }
            }
            HostCommand::TrySuspendTab { tab_id } => {
                if let Some(tw) = self.tabs.get_mut(&tab_id) {
                    if !tw.low_mem {
                        Self::set_webview_memory_target(&tw.wv, true);
                        tw.low_mem = true;
                    }
                    if !tw.suspended {
                        tw.suspended = true;
                        if let Ok(wv3) = tw.wv.cast::<ICoreWebView2_3>() {
                            unsafe {
                                let _ = wv3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(
                                    |_, _| Ok(()),
                                )));
                            }
                        }
                    }
                }
            }
            HostCommand::ResumeTab { tab_id } => {
                if let Some(tw) = self.tabs.get_mut(&tab_id) {
                    if tw.low_mem {
                        Self::set_webview_memory_target(&tw.wv, false);
                        tw.low_mem = false;
                    }
                    if tw.suspended {
                        tw.suspended = false;
                        if let Ok(wv3) = tw.wv.cast::<ICoreWebView2_3>() {
                            unsafe {
                                let _ = wv3.Resume();
                            }
                        }
                    }
                }
            }
            HostCommand::UpdateLayout {
                panes,
                peek,
                side_panel,
                devtools: _,
                modal_hides_tabs,
                cutouts: _,
            } => {
                self.apply_layout(panes, peek, side_panel, modal_hides_tabs);
            }
            HostCommand::FocusTab { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        let _ = tw.ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    }
                }
            }
            HostCommand::OpenLittleWindow { url, title } => {
                self.open_auxiliary_window(url, title, false, false);
            }
            HostCommand::OpenFloatWindow { url, title } => {
                self.open_auxiliary_window(url, title, true, false);
            }
            HostCommand::ControlDownload {
                download_id,
                action,
            } => {
                let op_opt = LITE_DOWNLOADS.with(|cell| match action {
                    DownloadControlAction::Cancel => cell.borrow_mut().remove(&download_id),
                    DownloadControlAction::Pause | DownloadControlAction::Resume => {
                        cell.borrow().get(&download_id).cloned()
                    }
                });
                if let Some(op) = op_opt {
                    unsafe {
                        let _ = match action {
                            DownloadControlAction::Cancel => op.Cancel(),
                            DownloadControlAction::Pause => op.Pause(),
                            DownloadControlAction::Resume => op.Resume(),
                        };
                    }
                }
            }
            HostCommand::ToggleGlobalLauncher => {
                self.toggle_launcher();
            }
            HostCommand::WindowAction(wcmd) => match wcmd {
                WindowCmd::Minimize => unsafe {
                    let _ = ShowWindow(self.hwnd_main, windows::Win32::UI::WindowsAndMessaging::SW_MINIMIZE);
                },
                WindowCmd::MaximizeRestore => unsafe {
                    let is_max = windows::Win32::UI::WindowsAndMessaging::IsZoomed(self.hwnd_main).as_bool();
                    let _ = ShowWindow(
                        self.hwnd_main,
                        if is_max {
                            windows::Win32::UI::WindowsAndMessaging::SW_RESTORE
                        } else {
                            windows::Win32::UI::WindowsAndMessaging::SW_MAXIMIZE
                        },
                    );
                    let (w, h) = get_client_size(self.hwnd_main);
                    let is_max_now = windows::Win32::UI::WindowsAndMessaging::IsZoomed(self.hwnd_main).as_bool();
                    self.resize_chrome(w, h, is_max_now);
                },
                WindowCmd::DragMove => {
                    drag_move_window(self.hwnd_main);
                    let (w, h) = get_client_size(self.hwnd_main);
                    let is_max_now = unsafe { windows::Win32::UI::WindowsAndMessaging::IsZoomed(self.hwnd_main).as_bool() };
                    self.resize_chrome(w, h, is_max_now);
                }
                WindowCmd::DragResize(hit) => {
                    drag_resize_window(self.hwnd_main, hit);
                    let (w, h) = get_client_size(self.hwnd_main);
                    let is_max_now = unsafe { windows::Win32::UI::WindowsAndMessaging::IsZoomed(self.hwnd_main).as_bool() };
                    self.resize_chrome(w, h, is_max_now);
                }
                WindowCmd::ToggleFullscreen => {
                    let fs = toggle_fullscreen(self.hwnd_main);
                    self.app.inner.write().unwrap().is_fullscreen = fs;
                    let (w, h) = get_client_size(self.hwnd_main);
                    let is_max_now = unsafe { windows::Win32::UI::WindowsAndMessaging::IsZoomed(self.hwnd_main).as_bool() };
                    self.resize_chrome(w, h, is_max_now);
                }
                WindowCmd::Close | WindowCmd::ActivateMain => {
                    if matches!(wcmd, WindowCmd::Close) {
                        unsafe {
                            let _ = DestroyWindow(self.hwnd_main);
                        }
                    } else {
                        unsafe {
                            let was_iconic = IsIconic(self.hwnd_main).as_bool();
                            if was_iconic {
                                let _ = ShowWindow(self.hwnd_main, SW_RESTORE);
                                schedule_restore_settle(self.hwnd_main);
                            } else {
                                let _ = ShowWindow(self.hwnd_main, SW_SHOW);
                            }
                            let _ = SetForegroundWindow(self.hwnd_main);
                        }
                    }
                }
            },
            HostCommand::QuitApplication => unsafe {
                let rect = get_window_rect_tuple(self.hwnd_main);
                {
                    let mut g = self.app.inner.write().unwrap();
                    let sid = g.active_space_id;
                    let pid = g.active_profile_id;
                    let aid = g.active_tab_id;
                    let wid = g.active_window_id;
                    g.snapshot.windows = vec![brex_core::models::AppWindowRecord {
                        id: wid,
                        space_id: sid,
                        profile_id: pid,
                        left: rect.0,
                        top: rect.1,
                        width: rect.2,
                        height: rect.3,
                        is_maximized: rect.4,
                        active_tab_id: aid,
                    }];
                }
                self.app.persist_all();
                let _ = DestroyWindow(self.hwnd_main);
            },
            HostCommand::ShowOpenFileDialog => {
                self.app.pick_and_open_document();
            }
            HostCommand::AgentReadPage { tab_id, reply } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    let js = "JSON.stringify({url:location.href,title:document.title,text:((v)=>typeof v==='string'?v:(v?.text??''))(window.__search?.extractPageContent?.(30000)??document.body?.innerText??'')});";
                    let mut reply_opt = Some(reply);
                    let app_clone = Arc::clone(&self.app);
                    unsafe {
                        let h = HSTRING::from(js);
                        let _ = tw.wv.ExecuteScript(
                            PCWSTR(h.as_ptr()),
                            &ExecuteScriptCompletedHandler::create(Box::new(move |res, out| {
                                let Some(tx) = reply_opt.take() else {
                                    return Ok(());
                                };
                                if res.is_ok() {
                                    if let Ok(inner) = serde_json::from_str::<String>(&out) {
                                        if let Ok(v) = serde_json::from_str::<Value>(&inner) {
                                            let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                            let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                            let text = v.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                            let warn = PromptInjectionDetector::contains_injection_attempt(&text);
                                            app_clone.inner.write().unwrap().last_page_snapshots.insert(
                                                tab_id,
                                                (url.clone(), title.clone(), text.clone()),
                                            );
                                            let _ = tx.send(Some(AgentPageSnapshot {
                                                url,
                                                title,
                                                text,
                                                has_injection_warning: warn,
                                                injection_notice: if warn {
                                                    Some("Potential prompt injection patterns detected on this page.".into())
                                                } else {
                                                    None
                                                },
                                            }));
                                            return Ok(());
                                        }
                                    }
                                }
                                let _ = tx.send(None);
                                Ok(())
                            })),
                        );
                    }
                } else {
                    let _ = reply.send(None);
                }
            }
            HostCommand::AgentWaitFor {
                tab_id,
                selector,
                text,
                reply,
                ..
            } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    let s_json = serde_json::to_string(&selector).unwrap_or_else(|_| "null".into());
                    let t_json = serde_json::to_string(&text).unwrap_or_else(|_| "null".into());
                    let js = format!("Boolean(window.__search?.agentQueryMatch?.({s_json},{t_json}));");
                    let mut reply_opt = Some(reply);
                    unsafe {
                        let h = HSTRING::from(&js);
                        let _ = tw.wv.ExecuteScript(
                            PCWSTR(h.as_ptr()),
                            &ExecuteScriptCompletedHandler::create(Box::new(move |res, out| {
                                let ok = res.is_ok() && out.trim() == "true";
                                if let Some(tx) = reply_opt.take() {
                                    let _ = tx.send(ok);
                                }
                                Ok(())
                            })),
                        );
                    }
                } else {
                    let _ = reply.send(false);
                }
            }
            HostCommand::AgentAct {
                tab_id,
                action,
                selector,
                value,
                reply,
            } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    let js = format!(
                        "JSON.stringify(window.__search?.agentAct?.({},{},{})||{{ok:false,message:'Script unavailable'}});",
                        serde_json::to_string(&action).unwrap_or_default(),
                        serde_json::to_string(&selector).unwrap_or_default(),
                        serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
                    );
                    let mut reply_opt = Some(reply);
                    unsafe {
                        let h = HSTRING::from(&js);
                        let _ = tw.wv.ExecuteScript(
                            PCWSTR(h.as_ptr()),
                            &ExecuteScriptCompletedHandler::create(Box::new(move |res, out| {
                                let Some(tx) = reply_opt.take() else {
                                    return Ok(());
                                };
                                if res.is_ok() {
                                    if let Ok(inner) = serde_json::from_str::<String>(&out) {
                                        if let Ok(v) = serde_json::from_str::<Value>(&inner) {
                                            let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
                                            let msg = v.get("message").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                            let _ = tx.send((ok, msg));
                                            return Ok(());
                                        }
                                    }
                                }
                                let _ = tx.send((false, "Action execution failed".into()));
                                Ok(())
                            })),
                        );
                    }
                } else {
                    let _ = reply.send((false, "Tab is not loaded".into()));
                }
            }
            HostCommand::AgentEvalJs {
                tab_id,
                script,
                reply,
            } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    let mut reply_opt = Some(reply);
                    let src_json = serde_json::to_string(&script).unwrap_or_else(|_| "\"\"".into());
                    let expr = format!(
                        "(async()=>{{try{{const __r=(0,eval)({src_json});const __v=await __r;let __j;try{{__j=__v===undefined?'null':JSON.stringify(__v);}}catch(_){{return JSON.stringify({{__brexEvalOk:false,__brexError:'Result is not JSON-serializable'}});}}return __j===undefined?'{{\"__brexEvalOk\":true,\"__brexValue\":null}}':JSON.stringify({{__brexEvalOk:true,__brexValue:JSON.parse(__j)}});}}catch(e){{return JSON.stringify({{__brexEvalOk:false,__brexError:String(e&&(e.stack||e.message)||e)}});}}}})()"
                    );
                    let cdp_params = serde_json::json!({
                        "expression": expr,
                        "awaitPromise": true,
                        "returnByValue": true
                    })
                    .to_string();
                    unsafe {
                        let params_h = HSTRING::from(&cdp_params);
                        let _ = tw.wv.CallDevToolsProtocolMethod(
                            w!("Runtime.evaluate"),
                            PCWSTR(params_h.as_ptr()),
                            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |res, out| {
                                if let Some(tx) = reply_opt.take() {
                                    if res.is_ok() {
                                        if let Ok(cdp) = serde_json::from_str::<Value>(&out) {
                                            if let Some(exc) = cdp.get("exceptionDetails") {
                                                let msg = exc
                                                    .get("exception")
                                                    .and_then(|e| e.get("description").or_else(|| e.get("value")))
                                                    .and_then(|s| s.as_str())
                                                    .or_else(|| exc.get("text").and_then(|t| t.as_str()))
                                                    .unwrap_or("WebView2 runtime exception");
                                                let _ = tx.send(Err(msg.to_string()));
                                                return Ok(());
                                            }
                                            if let Some(inner) = cdp
                                                .get("result")
                                                .and_then(|r| r.get("value"))
                                                .and_then(|v| v.as_str())
                                            {
                                                if let Ok(v) = serde_json::from_str::<Value>(inner) {
                                                    if v.get("__brexEvalOk").and_then(|b| b.as_bool()) == Some(true) {
                                                        let val = v.get("__brexValue").cloned().unwrap_or(Value::Null);
                                                        let _ = tx.send(Ok(serde_json::to_string(&val).unwrap_or_else(|_| "null".into())));
                                                        return Ok(());
                                                    }
                                                    let err = v.get("__brexError").and_then(|e| e.as_str()).unwrap_or("Script evaluation error");
                                                    let _ = tx.send(Err(err.to_string()));
                                                    return Ok(());
                                                }
                                            }
                                        }
                                        let _ = tx.send(Err("Invalid WebView2 eval result.".into()));
                                    } else {
                                        let _ = tx.send(Err("WebView2 script execution failed.".into()));
                                    }
                                }
                                Ok(())
                            })),
                        );
                    }
                } else {
                    let _ = reply.send(Err("Tab is not loaded.".into()));
                }
            }
            HostCommand::ApplyDuskAllTabs => {
                let fallback_urls: std::collections::HashMap<Uuid, String> = {
                    let g = self.app.inner.read().unwrap();
                    g.snapshot
                        .tabs
                        .iter()
                        .map(|t| (t.id, t.url.clone()))
                        .collect()
                };
                let ids: Vec<(Uuid, String)> = self
                    .tabs
                    .iter()
                    .map(|(&id, tw)| {
                        let u = if !tw.loaded_url.is_empty() {
                            tw.loaded_url.clone()
                        } else {
                            fallback_urls.get(&id).cloned().unwrap_or_default()
                        };
                        (id, u)
                    })
                    .collect();
                for (id, u) in ids {
                    let js = self.app.build_navigation_completed_script(id, &u);
                    if let Some(tw) = self.tabs.get(&id) {
                        unsafe {
                            let h = HSTRING::from(&js);
                            let _ = tw.wv.ExecuteScript(PCWSTR(h.as_ptr()), None);
                        }
                    }
                }
            }
            HostCommand::CaptureTabScreenshot { tab_id } => {
                if tab_id.is_nil() {
                    self.capture_tab_preview(tab_id);
                } else {
                    self.capture_page_screenshot_lite(
                        tab_id,
                        brex_ipc::CaptureMode::Visible,
                        None,
                    );
                }
            }
            HostCommand::CapturePageScreenshot { tab_id, mode, clip } => {
                self.capture_page_screenshot_lite(tab_id, mode, clip);
            }
            HostCommand::TranslateTab { tab_id, target_lang } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    let app_t = Arc::clone(&self.app);
                    let wv = tw.wv.clone();
                    let script = "(document.body?.innerText?.slice(0,2400)??'')";
                    let h = HSTRING::from(script);
                    unsafe {
                        let _ = wv.ExecuteScript(
                            PCWSTR(h.as_ptr()),
                            &ExecuteScriptCompletedHandler::create(Box::new(move |res, json_opt| {
                                if res.is_ok() {
                                    let text = serde_json::from_str::<String>(&json_opt).unwrap_or(json_opt);
                                    if !text.trim().is_empty() {
                                        let lang = target_lang.clone();
                                        let app_done = Arc::clone(&app_t);
                                        tokio::spawn(async move {
                                            let svc = brex_services::translate::TranslationService::new();
                                            let translated = svc.translate_excerpt(&text, &lang).await;
                                            let label = brex_services::translate::TranslationService::language_display_name(&lang);
                                            let tr_json = serde_json::to_string(&translated).unwrap_or_else(|_| "\"\"".into());
                                            let lbl_json = serde_json::to_string(&label).unwrap_or_else(|_| "\"Translation\"".into());
                                            let overlay_js = format!(
                                                "(()=>{{document.getElementById('__brex-tr-panel')?.remove();const d=document.createElement('div');d.id='__brex-tr-panel';d.style.cssText='position:fixed;right:20px;bottom:20px;z-index:2147483640;max-width:460px;max-height:55vh;overflow:auto;padding:16px 18px;border-radius:14px;background:rgba(18,22,32,0.96);color:#f8fafc;border:1px solid rgba(255,255,255,0.18);box-shadow:0 16px 40px rgba(0,0,0,0.45);font:13.5px/1.55 Segoe UI,system-ui,sans-serif;';const h=document.createElement('div');h.style.cssText='display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;font-weight:700;';h.textContent='Translated to '+{lbl_json};const x=document.createElement('button');x.textContent='×';x.style.cssText='background:none;border:none;color:#94a3b8;font-size:18px;cursor:pointer;';x.onclick=()=>d.remove();h.appendChild(x);const b=document.createElement('div');b.style.whiteSpace='pre-wrap';b.textContent={tr_json};d.appendChild(h);d.appendChild(b);document.body.appendChild(d);}})();"
                                            );
                                            app_done.emit(HostCommand::ExecuteTabScript {
                                                tab_id,
                                                script: overlay_js,
                                            });
                                        });
                                    }
                                }
                                Ok(())
                            })),
                        );
                    }
                }
            }
            HostCommand::RefreshAiPageContext { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    let loaded_u = tw.loaded_url.clone();
                    let low = loaded_u.to_ascii_lowercase();
                    if low.starts_with("file://") && low.ends_with(".pdf") {
                        self.app.sync_pdf_ai_context_if_needed(tab_id, &loaded_u);
                        return;
                    }
                    let app_ai = Arc::clone(&self.app);
                    let script = "((v)=>typeof v==='string'?v:(v?.text??''))(window.__search?.extractPageContent?.(16000)??document.body?.innerText?.slice(0,16000)??'')";
                    let h = HSTRING::from(script);
                    unsafe {
                        let _ = tw.wv.ExecuteScript(
                            PCWSTR(h.as_ptr()),
                            &ExecuteScriptCompletedHandler::create(Box::new(move |res, json_opt| {
                                if res.is_ok() {
                                    let text = serde_json::from_str::<String>(&json_opt).unwrap_or(json_opt);
                                    let mut g = app_ai.inner.write().unwrap();
                                    let title = g
                                        .snapshot
                                        .tabs
                                        .iter()
                                        .find(|t| t.id == tab_id)
                                        .map(|t| t.display_title().to_string())
                                        .unwrap_or_default();
                                    g.last_page_snapshots.insert(tab_id, (loaded_u.clone(), title.clone(), text.clone()));
                                    if g.active_tab_id == Some(tab_id) {
                                        g.ai_page_context_url = loaded_u;
                                        g.ai_page_context_title = title;
                                        g.ai_page_injection_warning = PromptInjectionDetector::contains_injection_attempt(&text);
                                        g.ai_page_text = text;
                                    }
                                }
                                Ok(())
                            })),
                        );
                    }
                }
            }
        }
    }

    fn ensure_tab_webview(
        &mut self,
        tab_id: Uuid,
        space_id: Uuid,
        _profile_id: Uuid,
        url: &str,
        is_private: bool,
        reload_from_origin: bool,
    ) {
        if let Some(tw) = self.tabs.get_mut(&tab_id) {
            if tw.suspended {
                tw.suspended = false;
                if let Ok(wv3) = tw.wv.cast::<ICoreWebView2_3>() {
                    unsafe {
                        let _ = wv3.Resume();
                    }
                }
            }
            if reload_from_origin || (!url.is_empty() && tw.loaded_url != url) {
                tw.loaded_url = url.to_string();
                tw.loaded_host = url::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
                    .unwrap_or_default();
                let h = HSTRING::from(url);
                unsafe {
                    let _ = tw.wv.Navigate(PCWSTR(h.as_ptr()));
                }
            }
            return;
        }
        if self.creating_tabs.get(&tab_id).copied().unwrap_or(false) {
            return;
        }
        let Some(ref env) = self.env.clone() else {
            return;
        };
        let Some(host_rc) = self.self_rc.clone() else {
            return;
        };
        self.creating_tabs.insert(tab_id, true);

        // Cap live WebView2 controllers according to PerformanceProfile to bound renderer RAM growth
        let max_live = self
            .app
            .inner
            .read()
            .unwrap()
            .settings
            .performance_profile
            .max_live_tabs();
        if self.tabs.len() >= max_live {
            let victim = {
                let g = self.app.inner.read().unwrap();
                let mut candidates: Vec<(Uuid, chrono::DateTime<Utc>)> = self
                    .tabs
                    .keys()
                    .filter(|&&id| Some(id) != g.active_tab_id)
                    .filter_map(|&id| {
                        g.snapshot.tabs.iter().find(|t| t.id == id).and_then(|t| {
                            if !t.is_pinned && !t.is_playing_audio && !t.has_unsaved_draft {
                                Some((id, t.last_active_utc))
                            } else {
                                None
                            }
                        })
                    })
                    .collect();
                candidates.sort_by_key(|&(_, ts)| ts);
                candidates.first().map(|&(id, _)| id)
            };
            if let Some(vid) = victim {
                if let Some(old_tw) = self.tabs.remove(&vid) {
                    unsafe {
                        let _ = old_tw.ctrl.Close();
                    }
                }
                if let Some(t) = self.app.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == vid) {
                    t.is_sleeping = true;
                }
            }
        }

        let shares = self
            .app
            .inner
            .read()
            .unwrap()
            .snapshot
            .spaces
            .iter()
            .find(|s| s.id == space_id)
            .map(|s| s.shares_sign_ins)
            .unwrap_or(true);
        let profile_name = if shares {
            "DefaultShared".to_string()
        } else {
            format!("Space_{}", space_id.simple())
        };

        let url_owned = url.to_string();
        let hwnd = self.hwnd_main;
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |res, ctrl_opt| {
                host_rc.borrow_mut().creating_tabs.remove(&tab_id);
                if res.is_ok() {
                    if let Some(ctrl) = ctrl_opt {
                        Self::setup_tab_webview(&host_rc, tab_id, space_id, is_private, &url_owned, ctrl);
                    }
                }
                Ok(())
            },
        ));

        unsafe {
            if let Ok(env10) = env.cast::<ICoreWebView2Environment10>() {
                if let Ok(opts) = env10.CreateCoreWebView2ControllerOptions() {
                    let h_prof = HSTRING::from(&profile_name);
                    let _ = opts.SetProfileName(PCWSTR(h_prof.as_ptr()));
                    let _ = opts.SetIsInPrivateModeEnabled(is_private);
                    let _ = env10.CreateCoreWebView2ControllerWithOptions(hwnd, &opts, &handler);
                    return;
                }
            }
            let _ = env.CreateCoreWebView2Controller(hwnd, &handler);
        }
    }

    fn setup_tab_webview(
        host_rc: &Rc<RefCell<Self>>,
        tab_id: Uuid,
        _space_id: Uuid,
        is_private: bool,
        initial_url: &str,
        ctrl: ICoreWebView2Controller,
    ) {
        let env_opt = host_rc.borrow().env.clone();
        let app = Arc::clone(&host_rc.borrow().app);
        let look = app.inner.read().unwrap().settings.look;
        Self::apply_controller_background(&ctrl, look);
        unsafe {
            let Ok(wv) = ctrl.CoreWebView2() else {
                return;
            };
            let _ = ctrl.SetIsVisible(false);

            if let Ok(settings) = wv.Settings() {
                let _ = settings.SetAreDevToolsEnabled(true);
                let _ = settings.SetIsStatusBarEnabled(false);
                if let Ok(settings4) = settings.cast::<ICoreWebView2Settings4>() {
                    let _ = settings4.SetIsPasswordAutosaveEnabled(false);
                    let _ = settings4.SetIsGeneralAutofillEnabled(false);
                }
            }

            // Inject all 15 document-created helper scripts
            for src in all_document_created_scripts() {
                let h = HSTRING::from(*src);
                let _ = wv.AddScriptToExecuteOnDocumentCreated(
                    PCWSTR(h.as_ptr()),
                    &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
                );
            }

            // Intercept WebResourceRequested (Shield blocker + GPC header)
            let _ = wv.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
            let mut tok = 0i64;
            if let Some(env_req) = env_opt {
                let app_net = Arc::clone(&app);
                let host_net = Rc::clone(host_rc);
                let _ = wv.add_WebResourceRequested(
                    &WebResourceRequestedEventHandler::create(Box::new(move |_, args_opt| {
                        let Some(args) = args_opt else { return Ok(()); };
                        let Ok(req) = args.Request() else { return Ok(()); };
                        let mut uri_raw = PWSTR::null();
                        if req.Uri(&mut uri_raw).is_ok() {
                            let req_url = take_pwstr(uri_raw);
                            let doc_host = host_net
                                .try_borrow()
                                .ok()
                                .and_then(|h| {
                                    h.tabs
                                        .get(&tab_id)
                                        .map(|t| t.loaded_host.clone())
                                        .filter(|s| !s.is_empty())
                                });
                            let (should_block, send_gpc) =
                                app_net.should_block_request(&req_url, doc_host.as_deref());
                            if should_block {
                                app_net.record_blocked_request(tab_id);
                                if let Ok(resp) = env_req.CreateWebResourceResponse(
                                    None,
                                    403,
                                    w!("Blocked by Shield"),
                                    w!(""),
                                ) {
                                    let _ = args.SetResponse(&resp);
                                }
                                return Ok(());
                            }
                            if send_gpc {
                                if let Ok(hdrs) = req.Headers() {
                                    let _ = hdrs.SetHeader(w!("Sec-GPC"), w!("1"));
                                }
                            }
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }

            // NavigationStarting: click tracker stripping + HTTPS-First upgrade
            let app_nav = Arc::clone(&app);
            let host_nav = Rc::clone(host_rc);
            let _ = wv.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |wv_opt, args_opt| {
                    let Some(args) = args_opt else { return Ok(()); };
                    let mut uri_raw = PWSTR::null();
                    if args.Uri(&mut uri_raw).is_ok() {
                        let raw_u = take_pwstr(uri_raw);
                        let (strip_trackers, https_first) = {
                            let g = app_nav.inner.read().unwrap();
                            (g.settings.remove_click_trackers, g.settings.try_https_first)
                        };
                        let mut clean_u = if strip_trackers {
                            ClickTrackerStripper::strip(&raw_u)
                        } else {
                            raw_u.clone()
                        };
                        if https_first {
                            clean_u = UrlClassifier::apply_https_first(&clean_u, true);
                        }
                        if clean_u != raw_u {
                            let already = host_nav
                                .try_borrow()
                                .ok()
                                .and_then(|h| {
                                    h.last_redirect_guard
                                        .get(&tab_id)
                                        .map(|prev| prev == &clean_u)
                                })
                                .unwrap_or(false);
                            if !already {
                                if let Ok(mut hn) = host_nav.try_borrow_mut() {
                                    hn.last_redirect_guard.insert(tab_id, clean_u.clone());
                                }
                                let _ = args.SetCancel(true);
                                if let Some(wv_inner) = wv_opt {
                                    let h = HSTRING::from(&clean_u);
                                    let _ = wv_inner.Navigate(PCWSTR(h.as_ptr()));
                                }
                            } else {
                                app_nav.reset_blocked_count(tab_id);
                                {
                                    let mut g = app_nav.inner.write().unwrap();
                                    g.tab_detected_media.remove(&tab_id);
                                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                                        t.is_loading = true;
                                        t.load_error = None;
                                    }
                                }
                                let app_wd = Arc::clone(&app_nav);
                                tokio::spawn(async move {
                                    tokio::time::sleep(std::time::Duration::from_secs(12)).await;
                                    let mut changed = false;
                                    if let Some(t) = app_wd.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                                        if t.is_loading {
                                            t.is_loading = false;
                                            changed = true;
                                        }
                                    }
                                    if changed {
                                        app_wd.emit(HostCommand::SyncChromeUi);
                                    }
                                });
                                app_nav.emit(HostCommand::SyncChromeUi);
                            }
                        } else {
                            app_nav.reset_blocked_count(tab_id);
                            {
                                let mut g = app_nav.inner.write().unwrap();
                                g.tab_detected_media.remove(&tab_id);
                                if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                                    t.is_loading = true;
                                    t.load_error = None;
                                }
                            }
                            let app_wd = Arc::clone(&app_nav);
                            tokio::spawn(async move {
                                tokio::time::sleep(std::time::Duration::from_secs(12)).await;
                                let mut changed = false;
                                if let Some(t) = app_wd.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                                    if t.is_loading {
                                        t.is_loading = false;
                                        changed = true;
                                    }
                                }
                                if changed {
                                    app_wd.emit(HostCommand::SyncChromeUi);
                                }
                            });
                            app_nav.emit(HostCommand::SyncChromeUi);
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            // SourceChanged & DocumentTitleChanged
            let app_src = Arc::clone(&app);
            let host_src = Rc::clone(host_rc);
            let _ = wv.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |wv_opt, _| {
                    if let Some(wv_inner) = wv_opt {
                        let mut u_raw = PWSTR::null();
                        if wv_inner.Source(&mut u_raw).is_ok() {
                            let u = take_pwstr(u_raw);
                            if let Ok(mut hs) = host_src.try_borrow_mut() {
                                if let Some(tw) = hs.tabs.get_mut(&tab_id) {
                                    tw.loaded_url = u.clone();
                                    tw.loaded_host = url::Url::parse(&u)
                                        .ok()
                                        .and_then(|p| p.host_str().map(str::to_ascii_lowercase))
                                        .unwrap_or_default();
                                }
                            }
                            if let Some(t) = app_src.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                                if t.url != u {
                                    t.is_reader_mode = false;
                                }
                                t.url = u;
                            }
                            app_src.emit(HostCommand::SyncChromeUi);
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            let app_tit = Arc::clone(&app);
            let _ = wv.add_DocumentTitleChanged(
                &DocumentTitleChangedEventHandler::create(Box::new(move |wv_opt, _| {
                    if let Some(wv_inner) = wv_opt {
                        let mut t_raw = PWSTR::null();
                        if wv_inner.DocumentTitle(&mut t_raw).is_ok() {
                            let title = take_pwstr(t_raw);
                            if !title.is_empty() {
                                if let Some(t) = app_tit.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                                    t.title = title;
                                }
                                app_tit.emit(HostCommand::SyncChromeUi);
                            }
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            // NavigationCompleted: loading state, friendly error surfacing, history, styles, dusk, markdown, extensions, page text, preview
            let app_done = Arc::clone(&app);
            let host_done = Rc::clone(host_rc);
            let _ = wv.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |wv_opt, args_opt| {
                    let Some(wv_inner) = wv_opt else { return Ok(()); };
                    let mut load_err: Option<String> = None;
                    let mut err_status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    if let Some(args) = args_opt {
                        let mut is_ok = BOOL(1);
                        if args.IsSuccess(&mut is_ok).is_ok() && !is_ok.as_bool() {
                            let _ = args.WebErrorStatus(&mut err_status);
                            if err_status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                                load_err = Some(friendly_web_error_message(err_status));
                            }
                        }
                    }

                    let mut u_raw = PWSTR::null();
                    let u = if wv_inner.Source(&mut u_raw).is_ok() {
                        take_pwstr(u_raw)
                    } else {
                        String::new()
                    };
                    let mut t_raw = PWSTR::null();
                    let title = if wv_inner.DocumentTitle(&mut t_raw).is_ok() {
                        take_pwstr(t_raw)
                    } else {
                        String::new()
                    };

                    // DNS / transient connection auto-retry (1s, 3s, 8s — modeled after Search's DNSRetry)
                    let is_retryable = load_err.is_some()
                        && (err_status == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED
                            || err_status == COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED
                            || err_status == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT
                            || err_status == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT)
                        && (u.starts_with("https://") || u.starts_with("http://"));

                    if is_retryable {
                        if let Ok(mut hd) = host_done.try_borrow_mut() {
                            let attempt = match hd.dns_retries.get(&tab_id) {
                                Some((prev_u, n)) if prev_u == &u => *n + 1,
                                _ => 1,
                            };
                            if attempt <= 3 {
                                hd.dns_retries.insert(tab_id, (u.clone(), attempt));
                                let delay_secs = match attempt {
                                    1 => 1,
                                    2 => 3,
                                    _ => 8,
                                };
                                load_err = Some(format!(
                                    "Couldn't reach this site. Trying again automatically in {delay_secs}s… (Attempt {attempt}/3)"
                                ));
                                let app_retry = Arc::clone(&app_done);
                                let expected_url = u.clone();
                                tokio::spawn(async move {
                                    tokio::time::sleep(std::time::Duration::from_secs(delay_secs)).await;
                                    let should_reload = {
                                        let g = app_retry.inner.read().unwrap();
                                        g.active_tab_id == Some(tab_id)
                                            && g.snapshot
                                                .tabs
                                                .iter()
                                                .find(|t| t.id == tab_id)
                                                .map(|t| t.load_error.is_some() && t.url == expected_url)
                                                .unwrap_or(false)
                                    };
                                    if should_reload {
                                        app_retry.emit(HostCommand::TabReload {
                                            tab_id,
                                            ignore_cache: false,
                                        });
                                    }
                                });
                            } else {
                                hd.dns_retries.remove(&tab_id);
                            }
                        }
                    } else if load_err.is_none() {
                        if let Ok(mut hd) = host_done.try_borrow_mut() {
                            hd.dns_retries.remove(&tab_id);
                        }
                    }

                    if let Some(t) = app_done.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                        t.is_loading = false;
                        t.load_error = load_err.clone();
                    }
                    app_done.emit_layout_sync();
                    app_done.emit(HostCommand::SyncChromeUi);

                    if load_err.is_none() {
                        app_done.record_history_visit(&u, &title);
                    }

                    // Inject runtime styles / dusk / veil / extensions
                    let post_js = app_done.build_navigation_completed_script(tab_id, &u);
                    if !post_js.is_empty() {
                        let h_js = HSTRING::from(&post_js);
                        let _ = wv_inner.ExecuteScript(PCWSTR(h_js.as_ptr()), None);
                    }

                    // Markdown auto-reader check for .md / .markdown
                    let (read_md, ai_active) = {
                        let g = app_done.inner.read().unwrap();
                        (
                            g.settings.read_site_markdown,
                            g.settings.ai_enabled && g.settings.show_side_panel,
                        )
                    };
                    if read_md && (u.to_ascii_lowercase().ends_with(".md") || u.to_ascii_lowercase().ends_with(".markdown")) {
                        let u_md = u.clone();
                        let t_md = title.clone();
                        let look = app_done.inner.read().unwrap().settings.look;
                        let look_str = if brex_win::system::is_look_dark(look) {
                            Some("dark")
                        } else {
                            Some("light")
                        };
                        let wv_md = wv_inner.clone();
                        let h_get = HSTRING::from("document.body?.innerText || ''");
                        let _ = wv_inner.ExecuteScript(
                            PCWSTR(h_get.as_ptr()),
                            &ExecuteScriptCompletedHandler::create(Box::new(move |res, json_txt| {
                                if res.is_ok() {
                                    if let Ok(raw_md) = serde_json::from_str::<String>(&json_txt) {
                                        let html = MarkdownRenderer::render_document(&raw_md, &t_md, &u_md, look_str);
                                        let h_html = HSTRING::from(&html);
                                        let _ = wv_md.NavigateToString(PCWSTR(h_html.as_ptr()));
                                    }
                                }
                                Ok(())
                            })),
                        );
                    }

                    // Extract page text only when AI side panel is open (saves CPU & RAM otherwise)
                    if ai_active && load_err.is_none() {
                        let app_ai = Arc::clone(&app_done);
                        let u_ai = u.clone();
                        let t_ai = title.clone();
                        let h_ext = HSTRING::from("((v)=>typeof v==='string'?v:(v?.text??''))(window.__search?.extractPageContent?.(30000) ?? document.body?.innerText ?? '')");
                        let _ = wv_inner.ExecuteScript(
                            PCWSTR(h_ext.as_ptr()),
                            &ExecuteScriptCompletedHandler::create(Box::new(move |res, json_txt| {
                                if res.is_ok() {
                                    if let Ok(text) = serde_json::from_str::<String>(&json_txt) {
                                        let warn = PromptInjectionDetector::contains_injection_attempt(&text);
                                        let mut g = app_ai.inner.write().unwrap();
                                        if g.last_page_snapshots.len() >= 8 {
                                            if let Some(first_k) = g.last_page_snapshots.keys().next().copied() {
                                                g.last_page_snapshots.remove(&first_k);
                                            }
                                        }
                                        g.last_page_snapshots.insert(tab_id, (u_ai.clone(), t_ai.clone(), text.clone()));
                                        if g.active_tab_id == Some(tab_id) {
                                            g.ai_page_context_title = t_ai;
                                            g.ai_page_context_url = u_ai;
                                            g.ai_page_text = text;
                                            g.ai_page_injection_warning = warn;
                                        }
                                        drop(g);
                                        app_ai.emit(HostCommand::SyncChromeUi);
                                    }
                                }
                                Ok(())
                            })),
                        );
                    }

                    if let Ok(mut hd) = host_done.try_borrow_mut() {
                        hd.last_redirect_guard.remove(&tab_id);
                    }
                    app_done.persist_snapshot();
                    app_done.emit(HostCommand::SyncChromeUi);
                    Ok(())
                })),
                &mut tok,
            );

            // WebMessageReceived from injected helpers ONLY: validate frame source origin matches top-level page host
            let app_wmsg = Arc::clone(&app);
            let _ = wv.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |sender_opt, args_opt| {
                    let Some(args) = args_opt else { return Ok(()); };
                    let mut frame_raw = PWSTR::null();
                    let frame_src = args
                        .Source(&mut frame_raw)
                        .ok()
                        .map(|_| take_pwstr(frame_raw))
                        .unwrap_or_default();
                    let top_src = sender_opt
                        .as_ref()
                        .and_then(|s| {
                            let mut tr = PWSTR::null();
                            s.Source(&mut tr).ok().map(|_| take_pwstr(tr))
                        })
                        .unwrap_or_default();
                    let frame_host = url::Url::parse(&frame_src)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string));
                    let top_host = url::Url::parse(&top_src)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string));
                    let origin_ok = match (&frame_host, &top_host) {
                        (Some(fh), Some(th)) => fh.eq_ignore_ascii_case(th),
                        _ => !frame_src.trim().is_empty() && frame_src.eq_ignore_ascii_case(&top_src),
                    };
                    if !origin_ok {
                        return Ok(());
                    }
                    let mut raw = PWSTR::null();
                    if args.TryGetWebMessageAsString(&mut raw).is_ok() {
                        let s = take_pwstr(raw);
                        app_wmsg.handle_page_webview_message(&s, tab_id);
                    }
                    Ok(())
                })),
                &mut tok,
            );

            // NewWindowRequested -> popups in LittleWindow or new Tab (HTTP/HTTPS/about:blank only)
            let app_nw = Arc::clone(&app);
            let _ = wv.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, args_opt| {
                    let Some(args) = args_opt else { return Ok(()); };
                    let _ = args.SetHandled(true);
                    let mut u_raw = PWSTR::null();
                    if args.Uri(&mut u_raw).is_ok() {
                        let uri = take_pwstr(u_raw);
                        let scheme_ok = uri.eq_ignore_ascii_case("about:blank")
                            || url::Url::parse(&uri)
                                .map(|u| matches!(u.scheme(), "http" | "https"))
                                .unwrap_or(false);
                        if !scheme_ok {
                            return Ok(());
                        }
                        let mut sized = false;
                        if let Ok(feats) = args.WindowFeatures() {
                            let mut has_size = BOOL(0);
                            if feats.HasSize(&mut has_size).is_ok() && has_size.as_bool() {
                                sized = true;
                            }
                        }
                        if sized && app_nw.inner.read().unwrap().settings.open_sized_popups_in_small_windows {
                            app_nw.emit(HostCommand::OpenLittleWindow {
                                url: uri,
                                title: "Popup".to_string(),
                            });
                        } else {
                            app_nw.open_or_navigate_tab(&uri, true, is_private, false, None);
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            // PermissionRequested -> enforce SitePermissionRecord
            let app_perm = Arc::clone(&app);
            let _ = wv.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, args_opt| {
                    let Some(args) = args_opt else { return Ok(()); };
                    let mut u_raw = PWSTR::null();
                    let uri = if args.Uri(&mut u_raw).is_ok() {
                        take_pwstr(u_raw)
                    } else {
                        String::new()
                    };
                    let origin = url::Url::parse(&uri)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string))
                        .unwrap_or(uri);
                    let mut kind = Default::default();
                    let _ = args.PermissionKind(&mut kind);
                    let g = app_perm.inner.read().unwrap();
                    let rec = g
                        .snapshot
                        .site_permissions
                        .iter()
                        .find(|r| r.origin.eq_ignore_ascii_case(&origin));
                    let choice = match kind {
                        k if k == COREWEBVIEW2_PERMISSION_KIND_CAMERA => rec.map(|r| r.camera),
                        k if k == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => rec.map(|r| r.microphone),
                        k if k == COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => rec.map(|r| r.location),
                        k if k == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => {
                            if !g.settings.allow_sites_to_ask_notifications {
                                Some(PermissionChoice::Block)
                            } else {
                                rec.map(|r| r.notifications)
                            }
                        }
                        _ => None,
                    };
                    if let Some(c) = choice {
                        let st = match c {
                            PermissionChoice::Allow => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                            PermissionChoice::Block => COREWEBVIEW2_PERMISSION_STATE_DENY,
                            PermissionChoice::Ask => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
                        };
                        let _ = args.SetState(st);
                    }
                    Ok(())
                })),
                &mut tok,
            );

            // DownloadStarting -> Brexzen Search Download Popover & Folder Routing
            if let Ok(wv4) = wv.cast::<ICoreWebView2_4>() {
                let app_dl = Arc::clone(&app);
                let _ = wv4.add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(move |_, args_opt| {
                        let Some(args) = args_opt else { return Ok(()); };
                        let Ok(op) = args.DownloadOperation() else { return Ok(()); };
                        let mut uri_raw = PWSTR::null();
                        let src = if op.Uri(&mut uri_raw).is_ok() {
                            take_pwstr(uri_raw)
                        } else {
                            String::new()
                        };
                        let mut path_raw = PWSTR::null();
                        let default_path = if args.ResultFilePath(&mut path_raw).is_ok() {
                            take_pwstr(path_raw)
                        } else {
                            "download.bin".to_string()
                        };
                        let file_name = std::path::Path::new(&default_path)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("download")
                            .to_string();

                        let (folder, ask_where) = {
                            let g = app_dl.inner.read().unwrap();
                            (g.settings.downloads_folder.clone(), g.settings.ask_where_to_save)
                        };
                        let dest_path = if ask_where {
                            rfd::FileDialog::new()
                                .set_file_name(&file_name)
                                .save_file()
                                .map(|p| p.to_string_lossy().into_owned())
                                .unwrap_or_else(|| {
                                    std::path::PathBuf::from(&folder)
                                        .join(&file_name)
                                        .to_string_lossy()
                                        .into_owned()
                                })
                        } else {
                            let _ = std::fs::create_dir_all(&folder);
                            std::path::PathBuf::from(&folder)
                                .join(&file_name)
                                .to_string_lossy()
                                .into_owned()
                        };
                        let h_dest = HSTRING::from(&dest_path);
                        let _ = args.SetResultFilePath(PCWSTR(h_dest.as_ptr()));
                        let _ = args.SetHandled(true);

                        let mut total = 0i64;
                        let _ = op.TotalBytesToReceive(&mut total);
                        let dl_id = Uuid::new_v4();
                        {
                            let mut g = app_dl.inner.write().unwrap();
                            g.snapshot.downloads.insert(
                                0,
                                DownloadEntry {
                                    id: dl_id,
                                    file_name,
                                    source_url: src,
                                    destination_path: dest_path,
                                    completed_bytes: 0,
                                    total_bytes: total.max(0) as u64,
                                    state: DownloadState::Downloading,
                                    error_description: None,
                                    started_utc: Utc::now(),
                                    is_screenshot: false,
                                },
                            );
                        }
                        app_dl.emit(HostCommand::SyncChromeUi);
                        LITE_DOWNLOADS.with(|cell| {
                            cell.borrow_mut().insert(dl_id, op.clone());
                        });

                        let mut t_dl = 0i64;
                        let app_prog = Arc::clone(&app_dl);
                        let _ = op.add_BytesReceivedChanged(
                            &BytesReceivedChangedEventHandler::create(Box::new(move |op_opt, _| {
                                if let Some(d) = op_opt {
                                    let mut rec = 0i64;
                                    let mut tot = 0i64;
                                    let _ = d.BytesReceived(&mut rec);
                                    let _ = d.TotalBytesToReceive(&mut tot);
                                    if let Some(entry) = app_prog.inner.write().unwrap().snapshot.downloads.iter_mut().find(|e| e.id == dl_id) {
                                        entry.completed_bytes = entry.completed_bytes.max(rec.max(0) as u64);
                                        if tot > 0 {
                                            entry.total_bytes = tot as u64;
                                        }
                                    }
                                    app_prog.emit(HostCommand::SyncChromeUi);
                                }
                                Ok(())
                            })),
                            &mut t_dl,
                        );

                        let app_st = Arc::clone(&app_dl);
                        let _ = op.add_StateChanged(
                            &StateChangedEventHandler::create(Box::new(move |op_opt, _| {
                                if let Some(d) = op_opt {
                                    let mut st = Default::default();
                                    let _ = d.State(&mut st);
                                    let mut reason = Default::default();
                                    if st == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                                        let _ = d.InterruptReason(&mut reason);
                                    }
                                    if st == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED
                                        || (st == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED
                                            && reason != COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED)
                                    {
                                        LITE_DOWNLOADS.with(|cell| {
                                            cell.borrow_mut().remove(&dl_id);
                                        });
                                    }
                                    if let Some(entry) = app_st.inner.write().unwrap().snapshot.downloads.iter_mut().find(|e| e.id == dl_id) {
                                        entry.state = match st {
                                            x if x == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => {
                                                entry.completed_bytes = entry.total_bytes.max(entry.completed_bytes);
                                                DownloadState::Completed
                                            }
                                            x if x == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED => {
                                                if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED
                                                    || entry.state == DownloadState::Cancelled
                                                {
                                                    DownloadState::Cancelled
                                                } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED {
                                                    DownloadState::Paused
                                                } else {
                                                    DownloadState::Failed
                                                }
                                            }
                                            _ => {
                                                if entry.state == DownloadState::Cancelled {
                                                    DownloadState::Cancelled
                                                } else {
                                                    DownloadState::Downloading
                                                }
                                            }
                                        };
                                    }
                                    app_st.persist_snapshot();
                                    app_st.emit(HostCommand::SyncChromeUi);
                                }
                                Ok(())
                            })),
                            &mut t_dl,
                        );
                        Ok(())
                    })),
                    &mut tok,
                );
            }

            // Audio Playing / Muted + Favicon Caching
            if let Ok(wv8) = wv.cast::<ICoreWebView2_8>() {
                let app_aud = Arc::clone(&app);
                let _ = wv8.add_IsDocumentPlayingAudioChanged(
                    &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |w_opt, _| {
                        if let Some(w_inner) = w_opt {
                            if let Ok(w8) = w_inner.cast::<ICoreWebView2_8>() {
                                let mut playing = BOOL(0);
                                let _ = w8.IsDocumentPlayingAudio(&mut playing);
                                let is_play = playing.as_bool();
                                {
                                    let mut g = app_aud.inner.write().unwrap();
                                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                                        t.is_playing_audio = is_play;
                                    }
                                    if is_play {
                                        g.media_tab_id = Some(tab_id);
                                        g.media_paused = false;
                                    } else if g.media_tab_id == Some(tab_id) {
                                        g.media_paused = true;
                                    }
                                }
                                app_aud.emit(HostCommand::SyncChromeUi);
                                if !is_play {
                                    let app_chk = Arc::clone(&app_aud);
                                    let h_chk = HSTRING::from("window.__searchHasActiveMedia?.() ?? false");
                                    let _ = w_inner.ExecuteScript(
                                        PCWSTR(h_chk.as_ptr()),
                                        &ExecuteScriptCompletedHandler::create(Box::new(move |res, json_val| {
                                            if res.is_ok() {
                                                let has_media = serde_json::from_str::<bool>(&json_val).unwrap_or(false);
                                                if !has_media {
                                                    let mut g = app_chk.inner.write().unwrap();
                                                    let still_not_playing = g.snapshot.tabs.iter().any(|t| t.id == tab_id && !t.is_playing_audio);
                                                    if g.media_tab_id == Some(tab_id) && still_not_playing {
                                                        g.media_tab_id = None;
                                                        g.media_paused = false;
                                                        drop(g);
                                                        app_chk.emit(HostCommand::SyncChromeUi);
                                                    }
                                                }
                                            }
                                            Ok(())
                                        })),
                                    );
                                }
                            }
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
                let app_mut = Arc::clone(&app);
                let _ = wv8.add_IsMutedChanged(
                    &IsMutedChangedEventHandler::create(Box::new(move |w_opt, _| {
                        if let Some(w_inner) = w_opt {
                            if let Ok(w8) = w_inner.cast::<ICoreWebView2_8>() {
                                let mut muted = BOOL(0);
                                let _ = w8.IsMuted(&mut muted);
                                if let Some(t) = app_mut.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                                    t.is_muted = muted.as_bool();
                                }
                                app_mut.emit(HostCommand::SyncChromeUi);
                            }
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }

            if let Ok(wv15) = wv.cast::<ICoreWebView2_15>() {
                let app_fav = Arc::clone(&app);
                let _ = wv15.add_FaviconChanged(
                    &FaviconChangedEventHandler::create(Box::new(move |w_opt, _| {
                        let Some(w_inner) = w_opt else { return Ok(()); };
                        let mut u_raw = PWSTR::null();
                        let u = if w_inner.Source(&mut u_raw).is_ok() {
                            take_pwstr(u_raw)
                        } else {
                            String::new()
                        };
                        let host = url::Url::parse(&u)
                            .ok()
                            .and_then(|x| x.host_str().map(str::to_string))
                            .unwrap_or_default();
                        if host.is_empty() {
                            return Ok(());
                        }
                        if let Ok(w15) = w_inner.cast::<ICoreWebView2_15>() {
                            let app_save = Arc::clone(&app_fav);
                            let _ = w15.GetFavicon(
                                COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                                &GetFaviconCompletedHandler::create(Box::new(move |res, stream_opt| {
                                    if res.is_ok() {
                                        if let Some(stream) = stream_opt {
                                            if let Some(bytes) = Self::read_istream_bytes(&stream) {
                                                let dark = brex_win::system::is_look_dark(
                                                    app_save.inner.read().unwrap().settings.look,
                                                );
                                                app_save.favicons.save_icon(&host, dark, &bytes);
                                                app_save.emit(HostCommand::SyncChromeUi);
                                            }
                                        }
                                    }
                                    Ok(())
                                })),
                            );
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }

            // Accelerator keys even when web tab has focus
            let app_acc = Arc::clone(&app);
            let host_acc = Rc::clone(host_rc);
            let _ = ctrl.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args_opt| {
                    Self::handle_accelerator(&app_acc, &host_acc, args_opt, false);
                    Ok(())
                })),
                &mut tok,
            );

            let initial_host = url::Url::parse(initial_url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
                .unwrap_or_default();
            let child_hwnd = host_rc.borrow().find_untracked_child_hwnd();
            let tw = TabWebView {
                ctrl,
                wv: wv.clone(),
                hwnd: child_hwnd,
                loaded_url: initial_url.to_string(),
                loaded_host: initial_host,
                low_mem: false,
                suspended: false,
                hidden_since: None,
                last_rgn: None,
            };
            host_rc.borrow_mut().tabs.insert(tab_id, tw);
            if !initial_url.is_empty() {
                let h_u = HSTRING::from(initial_url);
                let _ = wv.Navigate(PCWSTR(h_u.as_ptr()));
            }
            host_rc.borrow().app.emit_layout_sync();
        }
    }

    fn apply_layout(
        &mut self,
        panes: Vec<PaneBoundsSpec>,
        peek: Option<(String, RectSpec)>,
        side_panel: Option<(String, RectSpec)>,
        modal_hides_tabs: bool,
    ) {
        if unsafe { IsIconic(self.hwnd_main).as_bool() } {
            return;
        }
        let was_modal_hides = self.last_modal_hides;
        let prev_live_tab = self.last_visible_live_tab;
        self.last_panes = panes.clone();
        self.last_modal_hides = modal_hides_tabs;

        let active_set: HashMap<Uuid, RectSpec> =
            panes.iter().map(|p| (p.tab_id, p.rect)).collect();
        let (errored_tabs, card_rounded, active_tid, has_preview): (
            std::collections::HashSet<Uuid>,
            bool,
            Option<Uuid>,
            bool,
        ) = {
            let g = self.app.inner.read().unwrap();
            let errs = g
                .snapshot
                .tabs
                .iter()
                .filter(|t| t.load_error.is_some())
                .map(|t| t.id)
                .collect();
            let card = g.settings.page_as_card
                && (!g.is_fullscreen || g.settings.keep_card_in_full_screen);
            (errs, card, g.active_tab_id, g.live_preview_data_url.is_some())
        };

        // Keep live tab visible while async CapturePreview snaps the crisp 1:1 background
        // so opening New Tab / Omnibox never flashes dark behind the popup.
        let defer_hide = modal_hides_tabs && !has_preview && !panes.is_empty();
        if defer_hide {
            let cap_tid = active_tid
                .filter(|id| active_set.contains_key(id))
                .or_else(|| panes.first().map(|p| p.tab_id));
            if let Some(tid) = cap_tid {
                self.capture_tab_preview(tid);
            }
        }
        let hide_tabs_now = modal_hides_tabs && !defer_hide;
        let dpi_scale = unsafe {
            let dpi = GetDpiForWindow(self.hwnd_main);
            if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
        };
        let card_radius_px = if card_rounded {
            (10.0 * dpi_scale).round() as i32
        } else {
            0
        };

        let (w, h) = get_client_size(self.hwnd_main);
        if w < 180 || h < 80 {
            return;
        }
        if let Some(ref ctrl) = self.chrome_ctrl {
            unsafe {
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: w.max(1),
                    bottom: h.max(1),
                });
            }
        }

        // Keep the shell Chrome WebView2 permanently below active pane/peek/panel WebViews
        if let Some(ch) = self.chrome_hwnd {
            unsafe {
                let _ = SetWindowPos(
                    ch,
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }

        let (max_warm_hidden, protected_ids): (usize, std::collections::HashSet<Uuid>) = {
            let g = self.app.inner.read().unwrap();
            let mut prot = std::collections::HashSet::new();
            if let Some(aid) = active_tid {
                prot.insert(aid);
                if let Some(sid) = g.snapshot.tabs.iter().find(|t| t.id == aid).and_then(|t| t.split_id) {
                    if let Some(sp) = g.snapshot.splits.iter().find(|s| s.id == sid) {
                        prot.extend(sp.tab_ids.iter().copied());
                    }
                }
            }
            for t in &g.snapshot.tabs {
                if t.is_playing_audio || t.has_unsaved_draft || t.is_agent_owned || t.keep_awake {
                    prot.insert(t.id);
                }
            }
            (g.settings.performance_profile.max_warm_hidden_tabs(), prot)
        };

        let mut warm_hidden_candidates: Vec<(Uuid, std::time::Instant)> = Vec::new();
        let now_inst = std::time::Instant::now();
        for (&tid, tw) in &mut self.tabs {
            unsafe {
                if !hide_tabs_now && !errored_tabs.contains(&tid) {
                    if let Some(rect) = active_set.get(&tid) {
                        let w_px = rect.width.max(1);
                        let h_px = rect.height.max(1);
                        let _ = tw.ctrl.SetBounds(RECT {
                            left: rect.x,
                            top: rect.y,
                            right: rect.x + w_px,
                            bottom: rect.y + h_px,
                        });
                        if let Some(ch_hwnd) = tw.hwnd {
                            if tw.last_rgn != Some((w_px, h_px, card_radius_px)) {
                                Self::apply_card_corner_rgn(ch_hwnd, w_px, h_px, card_radius_px);
                                tw.last_rgn = Some((w_px, h_px, card_radius_px));
                            }
                        }
                        if tw.low_mem {
                            Self::set_webview_memory_target(&tw.wv, false);
                            tw.low_mem = false;
                        }
                        if tw.suspended {
                            tw.suspended = false;
                            if let Ok(wv3) = tw.wv.cast::<ICoreWebView2_3>() {
                                let _ = wv3.Resume();
                            }
                        }
                        tw.hidden_since = None;
                        let _ = tw.ctrl.SetIsVisible(true);
                        continue;
                    }
                }
                let _ = tw.ctrl.SetIsVisible(false);
                if !tw.low_mem {
                    Self::set_webview_memory_target(&tw.wv, true);
                    tw.low_mem = true;
                }
                let hs = *tw.hidden_since.get_or_insert(now_inst);
                if !tw.suspended && !protected_ids.contains(&tid) {
                    warm_hidden_candidates.push((tid, hs));
                }
            }
        }
        if warm_hidden_candidates.len() > max_warm_hidden {
            warm_hidden_candidates.sort_by_key(|&(_, ts)| ts);
            let excess = warm_hidden_candidates.len() - max_warm_hidden;
            for (vid, _) in warm_hidden_candidates.into_iter().take(excess) {
                if let Some(tw) = self.tabs.get_mut(&vid) {
                    tw.suspended = true;
                    if let Ok(wv3) = tw.wv.cast::<ICoreWebView2_3>() {
                        unsafe {
                            let _ = wv3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(
                                |_, _| Ok(()),
                            )));
                        }
                    }
                }
            }
        }

        let next_live_tab = if hide_tabs_now || panes.is_empty() {
            None
        } else {
            active_tid
                .filter(|id| active_set.contains_key(id))
                .or_else(|| panes.first().map(|p| p.tab_id))
        };
        self.last_visible_live_tab = next_live_tab;

        if !hide_tabs_now && ((was_modal_hides && !hide_tabs_now) || (prev_live_tab.is_none() && next_live_tab.is_some())) {
            if let Some(ftid) = next_live_tab {
                if let Some(tw) = self.tabs.get(&ftid) {
                    unsafe {
                        let _ = tw.ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    }
                }
            }
        }

        // Peek auxiliary WebView
        if let Some((peek_url, peek_rect)) = peek {
            self.ensure_auxiliary_webview(true, &peek_url, peek_rect);
        } else if let Some(ref ctrl) = self.peek_aux.ctrl {
            unsafe {
                let _ = ctrl.SetIsVisible(false);
            }
            self.peek_aux.visible = false;
        }

        // Side panel auxiliary WebView (non-AI URL)
        if let Some((sp_url, sp_rect)) = side_panel {
            self.ensure_auxiliary_webview(false, &sp_url, sp_rect);
        } else if let Some(ref ctrl) = self.side_panel_aux.ctrl {
            unsafe {
                let _ = ctrl.SetIsVisible(false);
            }
            self.side_panel_aux.visible = false;
        }
    }

    fn ensure_auxiliary_webview(&mut self, is_peek: bool, target_url: &str, rect: RectSpec) {
        let dpi_scale = unsafe {
            let dpi = GetDpiForWindow(self.hwnd_main);
            if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
        };
        let aux_radius = if is_peek {
            (12.0 * dpi_scale).round() as i32
        } else {
            let g = self.app.inner.read().unwrap();
            if g.settings.page_as_card && (!g.is_fullscreen || g.settings.keep_card_in_full_screen)
            {
                (10.0 * dpi_scale).round() as i32
            } else {
                0
            }
        };
        let aux = if is_peek {
            &mut self.peek_aux
        } else {
            &mut self.side_panel_aux
        };
        if let (Some(ctrl), Some(wv)) = (&aux.ctrl, &aux.wv) {
            unsafe {
                let w_px = rect.width.max(1);
                let h_px = rect.height.max(1);
                let _ = ctrl.SetBounds(RECT {
                    left: rect.x,
                    top: rect.y,
                    right: rect.x + w_px,
                    bottom: rect.y + h_px,
                });
                if let Some(ch_hwnd) = aux.hwnd {
                    if aux.last_rgn != Some((w_px, h_px, aux_radius)) {
                        Self::apply_card_corner_rgn(ch_hwnd, w_px, h_px, aux_radius);
                        aux.last_rgn = Some((w_px, h_px, aux_radius));
                    }
                }
                let _ = ctrl.SetIsVisible(true);
                if aux.target_url != target_url {
                    aux.target_url = target_url.to_string();
                    let h = HSTRING::from(target_url);
                    let _ = wv.Navigate(PCWSTR(h.as_ptr()));
                }
            }
            aux.visible = true;
            return;
        }
        if aux.creating {
            return;
        }
        let Some(ref env) = self.env.clone() else {
            return;
        };
        let Some(host_rc) = self.self_rc.clone() else {
            return;
        };
        aux.creating = true;
        aux.target_url = target_url.to_string();
        let u_owned = target_url.to_string();
        let hwnd = self.hwnd_main;

        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |res, ctrl_opt| {
                let mut h = host_rc.borrow_mut();
                let a = if is_peek { &mut h.peek_aux } else { &mut h.side_panel_aux };
                a.creating = false;
                if res.is_ok() {
                    if let Some(ctrl) = ctrl_opt {
                        unsafe {
                            let w_px = rect.width.max(1);
                            let h_px = rect.height.max(1);
                            let _ = ctrl.SetBounds(RECT {
                                left: rect.x,
                                top: rect.y,
                                right: rect.x + w_px,
                                bottom: rect.y + h_px,
                            });
                            let child_hwnd = h.find_untracked_child_hwnd();
                            let a = if is_peek { &mut h.peek_aux } else { &mut h.side_panel_aux };
                            if let Some(ch_hwnd) = child_hwnd {
                                Self::apply_card_corner_rgn(ch_hwnd, w_px, h_px, aux_radius);
                                a.hwnd = Some(ch_hwnd);
                                a.last_rgn = Some((w_px, h_px, aux_radius));
                            }
                            let _ = ctrl.SetIsVisible(true);
                            if let Ok(wv) = ctrl.CoreWebView2() {
                                let hu = HSTRING::from(&u_owned);
                                let _ = wv.Navigate(PCWSTR(hu.as_ptr()));
                                a.wv = Some(wv);
                            }
                            a.ctrl = Some(ctrl);
                            a.visible = true;
                        }
                    }
                }
                Ok(())
            },
        ));
        unsafe {
            let _ = env.CreateCoreWebView2Controller(hwnd, &handler);
        }
    }

    fn capture_tab_preview(&mut self, tab_id: Uuid) {
        let already_cached = self.app.inner.read().unwrap().live_preview_data_url.is_some();
        if already_cached {
            if let Some(last) = self.last_preview_capture.get(&tab_id) {
                if last.elapsed().as_millis() < 400 {
                    return;
                }
            }
        }
        let Some(tw) = self.tabs.get(&tab_id) else {
            return;
        };
        let Some(stream) = (unsafe { SHCreateMemStream(None) }) else {
            return;
        };
        self.last_preview_capture
            .insert(tab_id, std::time::Instant::now());
        let app_clone = Arc::clone(&self.app);
        let stream_clone = stream.clone();

        let handler = CapturePreviewCompletedHandler::create(Box::new(move |res| {
            let bytes = if res.is_ok() {
                Self::read_istream_bytes(&stream_clone)
            } else {
                None
            };
            let data_url = bytes
                .filter(|b| !b.is_empty())
                .map(|jpg| format!("data:image/jpeg;base64,{}", encode_base64_standard(&jpg)))
                .unwrap_or_default();
            {
                let mut g = app_clone.inner.write().unwrap();
                if g.modal_hides_tabs {
                    g.live_preview_data_url = Some(data_url);
                }
            }
            app_clone.emit(HostCommand::SyncChromeUi);
            app_clone.emit_layout_sync();
            Ok(())
        }));

        unsafe {
            let _ = tw
                .wv
                .CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &stream, &handler);
        }
    }

    fn capture_page_screenshot_lite(
        &mut self,
        tab_id: Uuid,
        mode: brex_ipc::CaptureMode,
        clip: Option<brex_ipc::ScreenshotClipRect>,
    ) {
        let Some(tw) = self.tabs.get(&tab_id) else {
            self.app.inner.write().unwrap().transient_toast =
                Some("Active webpage could not be found for capture.".into());
            self.app.emit(HostCommand::SyncChromeUi);
            return;
        };

        if matches!(mode, brex_ipc::CaptureMode::FullPage) {
            let app_cdp = Arc::clone(&self.app);
            let wv_fallback = tw.wv.clone();
            let cdp_params = HSTRING::from(r#"{"format":"png","fromSurface":true,"captureBeyondViewport":true}"#);
            let ok = unsafe {
                tw.wv.CallDevToolsProtocolMethod(
                    w!("Page.captureScreenshot"),
                    PCWSTR(cdp_params.as_ptr()),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |res, out| {
                        let png_bytes = if res.is_ok() {
                            serde_json::from_str::<Value>(&out)
                                .ok()
                                .and_then(|v| v.get("data").and_then(|d| d.as_str()).map(str::to_string))
                                .and_then(|b64| base64::engine::general_purpose::STANDARD.decode(b64).ok())
                        } else {
                            None
                        };
                        if let Some(bytes) = png_bytes.filter(|b| !b.is_empty()) {
                            app_cdp.store_captured_screenshot(
                                tab_id,
                                brex_ipc::CaptureMode::FullPage,
                                &bytes,
                            );
                        } else {
                            Self::capture_png_preview_to_store(
                                &wv_fallback,
                                Arc::clone(&app_cdp),
                                tab_id,
                                brex_ipc::CaptureMode::Visible,
                                None,
                            );
                        }
                        Ok(())
                    })),
                )
            };
            if ok.is_ok() {
                return;
            }
        }

        Self::capture_png_preview_to_store(&tw.wv, Arc::clone(&self.app), tab_id, mode, clip);
    }

    fn capture_png_preview_to_store(
        wv: &ICoreWebView2,
        app_clone: Arc<AppState>,
        tab_id: Uuid,
        mode: brex_ipc::CaptureMode,
        clip: Option<brex_ipc::ScreenshotClipRect>,
    ) {
        let Some(stream) = (unsafe { SHCreateMemStream(None) }) else {
            return;
        };
        let stream_clone = stream.clone();
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |res| {
            let Some(mut png) = (if res.is_ok() {
                Self::read_istream_bytes(&stream_clone)
            } else {
                None
            }) else {
                return Ok(());
            };
            if let Some(ref c) = clip {
                let scale = c.scale.clamp(0.5, 4.0);
                let x = (c.x * scale).round().max(0.0) as u32;
                let y = (c.y * scale).round().max(0.0) as u32;
                let w = (c.width * scale).round().max(1.0) as u32;
                let h = (c.height * scale).round().max(1.0) as u32;
                if let Ok(cropped) = brex_win::system::crop_png_bytes(&png, x, y, w, h) {
                    png = cropped;
                }
            }
            app_clone.store_captured_screenshot(tab_id, mode, &png);
            Ok(())
        }));
        unsafe {
            let _ = wv.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &handler);
        }
    }

    fn open_auxiliary_window(&mut self, url: String, title: String, is_float: bool, is_launcher: bool) {
        let Some(host_rc) = self.self_rc.clone() else {
            return;
        };
        let (w, h, topmost, borderless) = if is_launcher {
            (660, 420, true, true)
        } else if is_float {
            (420, 252, true, false)
        } else {
            (860, 680, false, false)
        };

        let host_ev = Rc::clone(&host_rc);
        let Ok(hwnd) = create_popup_window(
            &title,
            w,
            h,
            topmost,
            borderless,
            is_launcher,
            Arc::new(move |ev| {
                if let Some(mut hm) = host_ev.try_borrow_mut().ok() {
                    match ev {
                        WindowEvent::PopupResized { hwnd, width, height } => {
                            if let Some(p) = hm.popups.get(&hwnd) {
                                if let Some(ref c) = p.ctrl {
                                    unsafe {
                                        let _ = c.SetBounds(RECT {
                                            left: 0,
                                            top: 0,
                                            right: width.max(1),
                                            bottom: height.max(1),
                                        });
                                    }
                                }
                            }
                        }
                        WindowEvent::PopupClosed { hwnd } => {
                            if let Some(p) = hm.popups.remove(&hwnd) {
                                if p.is_launcher {
                                    hm.launcher_hwnd = None;
                                }
                                if let Some(c) = p.ctrl {
                                    unsafe {
                                        let _ = c.Close();
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }),
        ) else {
            return;
        };

        let key = hwnd.0 as isize;
        self.popups.insert(
            key,
            PopupHostWindow {
                hwnd,
                ctrl: None,
                wv: None,
                is_launcher,
            },
        );
        if is_launcher {
            self.launcher_hwnd = Some(hwnd);
        }

        let Some(ref env) = self.env.clone() else {
            return;
        };
        let env_cl = env.clone();
        let u_cl = url.clone();
        let host_cb = Rc::clone(&host_rc);
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |res, ctrl_opt| {
                if res.is_ok() {
                    if let Some(ctrl) = ctrl_opt {
                        let (cw, ch) = get_client_size(hwnd);
                        unsafe {
                            let _ = ctrl.SetBounds(RECT {
                                left: 0,
                                top: 0,
                                right: cw,
                                bottom: ch,
                            });
                            let _ = ctrl.SetIsVisible(true);
                            if let Ok(wv) = ctrl.CoreWebView2() {
                                if is_launcher {
                                    let _ = wv.AddWebResourceRequestedFilter(
                                        w!("https://brex.internal/*"),
                                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                                    );
                                    let app_l = Arc::clone(&host_cb.borrow().app);
                                    let e_l = env_cl.clone();
                                    let mut tok = 0i64;
                                    let _ = wv.add_WebResourceRequested(
                                        &WebResourceRequestedEventHandler::create(Box::new(move |_, args_opt| {
                                            if let Some(args) = args_opt {
                                                if let Ok(req) = args.Request() {
                                                    let mut raw = PWSTR::null();
                                                    if req.Uri(&mut raw).is_ok() {
                                                        let u = take_pwstr(raw);
                                                        if let Some(r) = Self::serve_internal_asset(&e_l, &app_l, &u) {
                                                            let _ = args.SetResponse(&r);
                                                        }
                                                    }
                                                }
                                            }
                                            Ok(())
                                        })),
                                        &mut tok,
                                    );
                                    let app_msg = Arc::clone(&host_cb.borrow().app);
                                    let _ = wv.add_WebMessageReceived(
                                        &WebMessageReceivedEventHandler::create(Box::new(move |_, args_opt| {
                                            if let Some(args) = args_opt {
                                                let mut raw = PWSTR::null();
                                                if args.TryGetWebMessageAsString(&mut raw).is_ok() {
                                                    let s = take_pwstr(raw);
                                                    app_msg.handle_webview_message(&s, None);
                                                    if s.contains("\"navigate\"") {
                                                        let _ = ShowWindow(hwnd, SW_HIDE);
                                                        app_msg.emit(HostCommand::WindowAction(WindowCmd::ActivateMain));
                                                    }
                                                }
                                            }
                                            Ok(())
                                        })),
                                        &mut tok,
                                    );
                                }
                                let hu = HSTRING::from(&u_cl);
                                let _ = wv.Navigate(PCWSTR(hu.as_ptr()));
                                if let Some(p) = host_cb.borrow_mut().popups.get_mut(&key) {
                                    p.wv = Some(wv);
                                    p.ctrl = Some(ctrl);
                                }
                            }
                        }
                    }
                }
                Ok(())
            },
        ));
        unsafe {
            let _ = env.CreateCoreWebView2Controller(hwnd, &handler);
        }
    }

    fn toggle_launcher(&mut self) {
        if let Some(hwnd) = self.launcher_hwnd {
            unsafe {
                if IsWindowVisible(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            return;
        }
        self.open_auxiliary_window(
            "https://brex.internal/index.html?mode=launcher".to_string(),
            "Brexzen Search Launcher".to_string(),
            true,
            true,
        );
    }

    fn handle_accelerator(
        app: &Arc<AppState>,
        host_rc: &Rc<RefCell<Self>>,
        args_opt: Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2AcceleratorKeyPressedEventArgs>,
        is_chrome: bool,
    ) {
        let Some(args) = args_opt else { return; };
        let mut kind = Default::default();
        let mut vk = 0u32;
        unsafe {
            let _ = args.KeyEventKind(&mut kind);
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
            {
                return;
            }
            let _ = args.VirtualKey(&mut vk);
        }
        let ctrl = unsafe { (GetKeyState(VK_CONTROL.0 as i32) & -0x8000i16) != 0 };
        let shift = unsafe { (GetKeyState(VK_SHIFT.0 as i32) & -0x8000i16) != 0 };
        let alt = unsafe { (GetKeyState(VK_MENU.0 as i32) & -0x8000i16) != 0 };

        let handled = match (ctrl, shift, alt, vk) {
            (true, false, false, 0x54) => { app.execute_command("file.newTab"); true } // Ctrl+T
            (true, true, false, 0x54) => { app.execute_command("file.reopen"); true }  // Ctrl+Shift+T
            (true, true, false, 0x4E) => { app.execute_command("file.newPrivateTab"); true } // Ctrl+Shift+N
            (true, false, false, 0x57) => { app.execute_command("file.closeTab"); true } // Ctrl+W
            (true, false, false, 0x4C) => {
                let hr = host_rc.borrow();
                hr.focus_chrome();
                hr.push_chrome_custom_json(&json!({ "type": "ui_action", "action": "open_omnibox" }));
                true
            } // Ctrl+L
            (true, false, false, 0x4B) => {
                let hr = host_rc.borrow();
                hr.focus_chrome();
                hr.push_chrome_custom_json(&json!({ "type": "ui_action", "action": "open_switcher" }));
                true
            } // Ctrl+K
            (true, false, false, 0x46) => { app.execute_command("edit.find"); true } // Ctrl+F
            (true, false, false, 0x52) => { app.execute_command("view.reload"); true } // Ctrl+R
            (true, true, false, 0x52) => { app.execute_command("view.reloadOrigin"); true } // Ctrl+Shift+R
            (true, false, false, 0x53) => { app.execute_command("view.sidebar"); true } // Ctrl+S
            (true, false, true, 0x53) => { app.execute_command("view.sitePanel"); true } // Ctrl+Alt+S
            (true, false, true, 0x4E) => { app.execute_command("tabs.split"); true } // Ctrl+Alt+N
            (true, false, false, 0x4D) => {
                if let Some(tid) = app.inner.read().unwrap().active_tab_id {
                    app.handle_webview_message(&json!({ "type": "mute_tab", "tabId": tid }).to_string(), None);
                }
                true
            } // Ctrl+M
            (true, false, false, 0xBC) => { app.execute_command("app.settings"); true } // Ctrl+,
            (true, false, false, 0x09) => { app.execute_command("tabs.recent"); true } // Ctrl+Tab
            (true, false, false, 0x22) => { app.execute_command("tabs.next"); true } // Ctrl+PgDn
            (true, false, false, 0x21) => { app.execute_command("tabs.previous"); true } // Ctrl+PgUp
            (true, true, false, 0x45) => { app.execute_command("view.reader"); true } // Ctrl+Shift+E
            (true, false, true, 0x52) => { app.execute_command("view.reader"); true } // Ctrl+Alt+R
            (true, true, false, 0x44) => { app.execute_command("view.dusk"); true } // Ctrl+Shift+D
            (true, true, false, 0x41) => { app.execute_command("view.ask"); true } // Ctrl+Shift+A
            (true, true, false, 0x50) => { app.execute_command("view.float"); true } // Ctrl+Shift+P
            (true, false, false, 0x50) => { app.execute_command("file.print"); true } // Ctrl+P
            (true, true, false, 0x58) => { app.execute_command("view.capture"); true } // Ctrl+Shift+X
            (true, false, false, 0x51) => { app.execute_command("app.quit"); true } // Ctrl+Q
            (false, false, false, 0x7A) => { app.execute_command("view.fullScreen"); true } // F11
            (false, false, false, 0x7B) => { app.execute_command("view.inspector"); true } // F12
            (true, true, false, 0x49) => { app.execute_command("view.inspector"); true } // Ctrl+Shift+I
            (true, true, false, 0x4A) => { app.execute_command("view.console"); true } // Ctrl+Shift+J
            (false, false, true, 0x25) => { app.execute_command("view.back"); true } // Alt+Left
            (false, false, true, 0x27) => { app.execute_command("view.forward"); true } // Alt+Right
            (true, false, false, k @ 0x31..=0x38) => {
                let idx = (k - 0x31) as usize;
                let cmd_id = {
                    let g = app.inner.read().unwrap();
                    if g.settings.command_numbers_switch_spaces && idx < g.snapshot.spaces.len() {
                        Some(("select_space", g.snapshot.spaces[idx].id))
                    } else {
                        None
                    }
                };
                if let Some((t, sid)) = cmd_id {
                    app.handle_webview_message(&json!({ "type": t, "spaceId": sid }).to_string(), None);
                }
                true
            }
            (false, false, false, 0x1B) if !is_chrome => {
                if app.inner.read().unwrap().modal_open.is_some() {
                    host_rc.borrow().push_chrome_custom_json(&json!({ "type": "ui_action", "action": "close_modals" }));
                    true
                } else {
                    false
                }
            }
            _ => false,
        };

        if handled {
            unsafe {
                let _ = args.SetHandled(true);
            }
        }
    }

    pub fn close_all(&mut self) {
        for (_, tw) in self.tabs.drain() {
            unsafe {
                let _ = tw.ctrl.Close();
            }
        }
        if let Some(ctrl) = self.peek_aux.ctrl.take() {
            unsafe {
                let _ = ctrl.Close();
            }
        }
        self.peek_aux.wv = None;
        if let Some(ctrl) = self.side_panel_aux.ctrl.take() {
            unsafe {
                let _ = ctrl.Close();
            }
        }
        self.side_panel_aux.wv = None;
        for (_, p) in self.popups.drain() {
            if let Some(ctrl) = p.ctrl {
                unsafe {
                    let _ = ctrl.Close();
                }
            }
        }
        if let Some(ctrl) = self.chrome_ctrl.take() {
            unsafe {
                let _ = ctrl.Close();
            }
        }
        self.chrome_wv = None;
        self.env = None;
        self.self_rc = None;
    }

    fn read_istream_bytes(stream: &IStream) -> Option<Vec<u8>> {
        let mut stat = STATSTG::default();
        unsafe {
            stream.Stat(&mut stat, STATFLAG_NONAME).ok()?;
            let size = stat.cbSize as usize;
            if size == 0 || size > 32 * 1024 * 1024 {
                return None;
            }
            stream.Seek(0, STREAM_SEEK_SET, None).ok()?;
            let mut buf = vec![0u8; size];
            let mut total = 0usize;
            while total < size {
                let mut read = 0u32;
                let hr = stream.Read(
                    buf[total..].as_mut_ptr() as *mut c_void,
                    (size - total) as u32,
                    Some(&mut read),
                );
                if hr.is_err() || read == 0 {
                    break;
                }
                total += read as usize;
            }
            buf.truncate(total);
            Some(buf)
        }
    }
}

fn friendly_web_error_message(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> String {
    match status {
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED
            || s == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED
            || s == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT =>
        {
            "Uh-oh! We can't reach that site right now. Check your internet connection or try again."
                .to_string()
        }
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => {
            "Hmm... this page took too long to respond. Want to try again?".to_string()
        }
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
            || s == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
            || s == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
            || s == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED =>
        {
            "Oops! This site's security certificate doesn't look valid or may have expired."
                .to_string()
        }
        s => format!("We ran into trouble opening this page (status {}).", s.0),
    }
}

pub fn unused_symbol_anchor() {
    let _ = pwstr_from_str("");
    let _ = string_from_pcwstr(&PCWSTR::null());
    let _ = HRESULT(0);
}

/// Minimal zero-dependency RFC 4648 base64 encoder for JPEG tab previews.
fn encode_base64_standard(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = *chunk.get(1).unwrap_or(&0) as usize;
        let b2 = *chunk.get(2).unwrap_or(&0) as usize;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) & 63] as char);
        out.push(TABLE[(n >> 12) & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n & 63] as char } else { '=' });
    }
    out
}
