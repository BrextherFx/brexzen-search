//! Native GTK3 + WebKit2GTK browser host for Brexzen Search on Linux.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::{c_int, c_void, CString};
use std::path::PathBuf;
use std::ptr;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use brex_core::models::{
    AppearanceLook, AppWindowRecord, DownloadControlAction, DownloadEntry, DownloadState,
    PermissionChoice,
};
use brex_core::parsing::MarkdownRenderer;
use brex_core::security::{ClickTrackerStripper, PromptInjectionDetector, UrlClassifier};
use brex_win::ipc::AgentPageSnapshot;
use brex_win::scripts::all_document_created_scripts;
use chrono::Utc;
use serde_json::{json, Value};
use tokio::sync::mpsc::UnboundedReceiver;
use uuid::Uuid;

use crate::bridge::{AppState, HostCommand, PaneBoundsSpec, RectSpec, WindowCmd};
use crate::ui::{resolve_frontend_asset, SEARCH_ICON_PNG};

use super::ffi::{
    cstr_to_string, gboolean, gpointer, jsc_value_to_option_string, GError, GdkEventConfigure,
    GdkEventKey, GdkEventWindowState, GdkRGBA, GtkWebKitApi, GDK_CONTROL_MASK, GDK_KEY_ESCAPE,
    GDK_KEY_F11, GDK_KEY_F12, GDK_KEY_LEFT, GDK_KEY_PAGE_DOWN, GDK_KEY_PAGE_UP, GDK_KEY_PRESS_MASK,
    GDK_KEY_RIGHT, GDK_KEY_TAB, GDK_MOD1_MASK, GDK_SHIFT_MASK, GDK_WINDOW_STATE_FULLSCREEN,
    GDK_WINDOW_STATE_MAXIMIZED, GFALSE, GTK_WINDOW_TOPLEVEL, GTRUE, G_SOURCE_REMOVE,
    WEBKIT_COOKIE_PERSISTENT_STORAGE_SQLITE, WEBKIT_LOAD_COMMITTED, WEBKIT_LOAD_FINISHED,
    WEBKIT_LOAD_STARTED, WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION,
    WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
    WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START,
};

fn sanitize_download_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    let mut cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    cleaned = cleaned.trim_start_matches('.').trim().to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return "download.bin".to_string();
    }
    if cleaned.chars().count() > 180 {
        cleaned = cleaned.chars().take(180).collect();
    }
    cleaned
}

fn is_tab_wv_alive(host_weak: &Weak<RefCell<LinuxGtkHost>>, tab_id: Uuid, wv: gpointer) -> bool {
    host_weak
        .upgrade()
        .and_then(|h| {
            h.try_borrow()
                .ok()
                .map(|b| b.tabs.get(&tab_id).map(|t| t.wv == wv).unwrap_or(false))
        })
        .unwrap_or(false)
}

struct TabWebView {
    wv: gpointer,
    loaded_url: String,
    is_private: bool,
    find_query: String,
}

struct AuxiliaryWebView {
    wv: gpointer,
    target_url: String,
    visible: bool,
}

thread_local! {
    static GTK_DOWNLOADS: RefCell<HashMap<Uuid, gpointer>> = RefCell::new(HashMap::new());
    static GTK_CANCELLED_DOWNLOADS: RefCell<HashSet<Uuid>> = RefCell::new(HashSet::new());
}

pub struct LinuxGtkHost {
    api: Arc<GtkWebKitApi>,
    pub app: Arc<AppState>,
    pub window: gpointer,
    fixed: gpointer,
    normal_ctx: gpointer,
    private_ctx: gpointer,
    chrome_ctx: gpointer,
    chrome_wv: gpointer,
    tabs: HashMap<Uuid, TabWebView>,
    peek_view: Option<AuxiliaryWebView>,
    side_panel_view: Option<AuxiliaryWebView>,
    last_panes: Vec<PaneBoundsSpec>,
    last_modal_hides: bool,
    last_redirect_guard: HashMap<Uuid, String>,
    is_maximized: bool,
    is_fullscreen: bool,
    quit_called: bool,
    width: i32,
    height: i32,
    self_rc: Option<Rc<RefCell<LinuxGtkHost>>>,
}

static PENDING_WAKE: AtomicBool = AtomicBool::new(false);

struct WakePacket {
    api: Arc<GtkWebKitApi>,
    host: Rc<RefCell<LinuxGtkHost>>,
    rx: Rc<RefCell<UnboundedReceiver<HostCommand>>>,
}

static WAKE_DISPATCH: std::sync::Mutex<Option<(Arc<GtkWebKitApi>, usize)>> =
    std::sync::Mutex::new(None);

pub fn register_wake_dispatcher(
    api: Arc<GtkWebKitApi>,
    host: Rc<RefCell<LinuxGtkHost>>,
    rx: Rc<RefCell<UnboundedReceiver<HostCommand>>>,
) {
    let pkt = Box::new(WakePacket {
        api: Arc::clone(&api),
        host,
        rx,
    });
    let raw = Box::into_raw(pkt) as usize;
    if let Ok(mut guard) = WAKE_DISPATCH.lock() {
        *guard = Some((api, raw));
    }
}

pub fn clear_wake_dispatcher() {
    if let Ok(mut guard) = WAKE_DISPATCH.lock() {
        if let Some((_, raw)) = guard.take() {
            if raw != 0 {
                unsafe {
                    drop(Box::from_raw(raw as *mut WakePacket));
                }
            }
        }
    }
}

pub fn wake_gtk_loop() {
    if PENDING_WAKE
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    unsafe extern "C" fn on_idle(user_data: gpointer) -> gboolean {
        PENDING_WAKE.store(false, Ordering::SeqCst);
        if user_data.is_null() {
            return G_SOURCE_REMOVE;
        }
        let pkt = &*(user_data as *const WakePacket);
        let cmds: Vec<HostCommand> = {
            let mut collected = Vec::new();
            if let Ok(mut rx) = pkt.rx.try_borrow_mut() {
                while let Ok(cmd) = rx.try_recv() {
                    collected.push(cmd);
                }
            }
            collected
        };

        if !cmds.is_empty() {
            let mut deferred_sync = false;
            let mut deferred_layout: Option<HostCommand> = None;
            let mut quit_after = false;

            if let Ok(mut hm) = pkt.host.try_borrow_mut() {
                for cmd in cmds {
                    match cmd {
                        HostCommand::SyncChromeUi => deferred_sync = true,
                        c @ HostCommand::UpdateLayout { .. } => deferred_layout = Some(c),
                        HostCommand::QuitApplication => {
                            hm.handle_quit(true);
                            quit_after = true;
                            break;
                        }
                        other => hm.process_command(other),
                    }
                }
                if !quit_after {
                    if let Some(layout_cmd) = deferred_layout {
                        hm.process_command(layout_cmd);
                    }
                    if deferred_sync {
                        hm.process_command(HostCommand::SyncChromeUi);
                    }
                }
            } else {
                // Host is temporarily mutably borrowed (nested callback); re-arm idle wake cleanly.
                PENDING_WAKE.store(true, Ordering::SeqCst);
                (pkt.api.g_idle_add)(on_idle, user_data);
                return G_SOURCE_REMOVE;
            }
        }
        G_SOURCE_REMOVE
    }

    if let Ok(guard) = WAKE_DISPATCH.lock() {
        if let Some((ref api, raw)) = *guard {
            if raw != 0 {
                unsafe {
                    (api.g_idle_add)(on_idle, raw as gpointer);
                }
                return;
            }
        }
    }
    PENDING_WAKE.store(false, Ordering::SeqCst);
}

struct SchemeHandlerCtx {
    api: Arc<GtkWebKitApi>,
    app: Arc<AppState>,
}

struct ChromeBridgeCtx {
    app: Arc<AppState>,
    api: Arc<GtkWebKitApi>,
    host: Rc<RefCell<LinuxGtkHost>>,
}

struct TabCallbackCtx {
    tab_id: Uuid,
    is_private: bool,
    app: Arc<AppState>,
    api: Arc<GtkWebKitApi>,
    host: Rc<RefCell<LinuxGtkHost>>,
}

struct DownloadCallbackCtx {
    id: Uuid,
    app: Arc<AppState>,
    api: Arc<GtkWebKitApi>,
}

struct DownloadContextCtx {
    app: Arc<AppState>,
    api: Arc<GtkWebKitApi>,
}

impl LinuxGtkHost {
    pub fn new(api: Arc<GtkWebKitApi>, app: Arc<AppState>) -> Rc<RefCell<Self>> {
        let saved = {
            let g = app.inner.read().unwrap();
            g.snapshot.windows.first().cloned()
        };
        let init_w = saved.as_ref().map(|w| w.width.max(760)).unwrap_or(1280);
        let init_h = saved.as_ref().map(|w| w.height.max(520)).unwrap_or(820);
        let init_max = saved.as_ref().map(|w| w.is_maximized).unwrap_or(false);

        let window = unsafe { (api.gtk_window_new)(GTK_WINDOW_TOPLEVEL) };
        unsafe {
            let title = CString::new("Brexzen Search").unwrap();
            (api.gtk_window_set_title)(window, title.as_ptr());
            if let Some(set_wm) = api.gtk_window_set_wmclass {
                if let Ok(wm) = CString::new("BrexzenSearchLinux") {
                    set_wm(window, wm.as_ptr(), wm.as_ptr());
                }
            }
            (api.gtk_window_set_default_size)(window, init_w, init_h);
            // Frameless Chrome shell (matching custom TopBar/Sidebar controls) with drag-move/resize support.
            (api.gtk_window_set_decorated)(window, GFALSE);
            if let Some(ref w) = saved {
                if !w.is_maximized && w.left >= 0 && w.top >= 0 {
                    (api.gtk_window_move)(window, w.left, w.top);
                }
            }
            if init_max {
                (api.gtk_window_maximize)(window);
            }
            (api.gtk_widget_add_events)(window, GDK_KEY_PRESS_MASK);
            Self::apply_window_icon(&api, window);
        }

        let fixed = unsafe { (api.gtk_fixed_new)() };
        unsafe {
            (api.gtk_container_add)(window, fixed);
        }

        // Contexts: persistent for normal browsing, ephemeral for Private Space, isolated for Chrome UI.
        let normal_ctx = unsafe { (api.webkit_web_context_new)() };
        let private_ctx = unsafe { (api.webkit_web_context_new_ephemeral)() };
        let chrome_ctx = unsafe { (api.webkit_web_context_new)() };

        unsafe {
            let cookie_db = app.data_manager.root_path.join("webkit_cookies.sqlite");
            if let Some(parent) = cookie_db.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let cm = (api.webkit_web_context_get_cookie_manager)(normal_ctx);
            if !cm.is_null() {
                if let Ok(c_path) = CString::new(cookie_db.to_string_lossy().as_bytes()) {
                    (api.webkit_cookie_manager_set_persistent_storage)(
                        cm,
                        c_path.as_ptr(),
                        WEBKIT_COOKIE_PERSISTENT_STORAGE_SQLITE,
                    );
                }
            }
        }

        // Register `brex://app` scheme securely on Chrome UI context only (never on web tabs).
        Self::register_brex_scheme(&api, &app, chrome_ctx);

        let chrome_wv = unsafe { (api.webkit_web_view_new_with_context)(chrome_ctx) };
        unsafe {
            let settings = (api.webkit_web_view_get_settings)(chrome_wv);
            if !settings.is_null() {
                (api.webkit_settings_set_enable_javascript)(settings, GTRUE);
                (api.webkit_settings_set_enable_webgl)(settings, GTRUE);
                (api.webkit_settings_set_enable_smooth_scrolling)(settings, GTRUE);
                (api.webkit_settings_set_enable_developer_extras)(settings, GFALSE);
            }
            Self::apply_webview_background(&api, chrome_wv, app.inner.read().unwrap().settings.look);
            (api.gtk_widget_set_size_request)(chrome_wv, init_w, init_h);
            (api.gtk_fixed_put)(fixed, chrome_wv, 0, 0);
        }

        let host = Rc::new(RefCell::new(Self {
            api: Arc::clone(&api),
            app: Arc::clone(&app),
            window,
            fixed,
            normal_ctx,
            private_ctx,
            chrome_ctx,
            chrome_wv,
            tabs: HashMap::new(),
            peek_view: None,
            side_panel_view: None,
            last_panes: Vec::new(),
            last_modal_hides: false,
            last_redirect_guard: HashMap::new(),
            is_maximized: init_max,
            is_fullscreen: false,
            quit_called: false,
            width: init_w,
            height: init_h,
            self_rc: None,
        }));
        host.borrow_mut().self_rc = Some(Rc::clone(&host));

        // Connect Chrome UI `brexChrome` user message bridge & load embedded React bundle.
        Self::setup_chrome_bridge(&api, &app, &host, chrome_wv);
        Self::setup_download_handler(&api, &app, normal_ctx);
        Self::setup_download_handler(&api, &app, private_ctx);
        Self::setup_window_signals(&api, &app, &host, window, chrome_wv);

        unsafe {
            let uri = CString::new("brex://app/index.html").unwrap();
            (api.webkit_web_view_load_uri)(chrome_wv, uri.as_ptr());
            (api.gtk_widget_show_all)(window);
        }

        // Pre-warm initial active tab if present so first frame renders seamlessly.
        let initial_tab = {
            let g = app.inner.read().unwrap();
            g.active_tab_id.and_then(|aid| {
                let fallback_prof = g.active_profile_id;
                g.snapshot.tabs.iter().find(|t| t.id == aid).cloned().map(|t| {
                    let pid = g
                        .snapshot
                        .spaces
                        .iter()
                        .find(|s| s.id == t.space_id)
                        .map(|s| s.profile_id)
                        .unwrap_or(fallback_prof);
                    (t.id, t.space_id, pid, t.url, t.is_private)
                })
            })
        };
        if let Some((tid, sid, pid, url, is_priv)) = initial_tab {
            if AppState::is_live_web_url(&url) {
                host.borrow_mut()
                    .ensure_tab_webview(tid, sid, pid, &url, is_priv, false);
            }
        }

        host
    }

    unsafe fn apply_window_icon(api: &GtkWebKitApi, window: gpointer) {
        let loader = (api.gdk_pixbuf_loader_new)();
        if loader.is_null() {
            return;
        }
        let mut err: *mut GError = ptr::null_mut();
        let ok = (api.gdk_pixbuf_loader_write)(
            loader,
            SEARCH_ICON_PNG.as_ptr(),
            SEARCH_ICON_PNG.len(),
            &mut err,
        );
        if !err.is_null() {
            (api.g_error_free)(err);
            err = ptr::null_mut();
        }
        if ok != GFALSE {
            (api.gdk_pixbuf_loader_close)(loader, &mut err);
            if !err.is_null() {
                (api.g_error_free)(err);
            }
            let pixbuf = (api.gdk_pixbuf_loader_get_pixbuf)(loader);
            if !pixbuf.is_null() {
                (api.gtk_window_set_icon)(window, pixbuf);
            }
        }
        (api.g_object_unref)(loader);
    }

    fn register_brex_scheme(api: &Arc<GtkWebKitApi>, app: &Arc<AppState>, ctx: gpointer) {
        unsafe extern "C" fn on_scheme_request(req: gpointer, user_data: gpointer) {
            let ctx_ref = &*(user_data as *const SchemeHandlerCtx);
            let uri_ptr = (ctx_ref.api.webkit_uri_scheme_request_get_uri)(req);
            let uri = cstr_to_string(uri_ptr);

            let (bytes, mime): (Vec<u8>, String) =
                if let Some((b, m)) = resolve_brex_scheme_asset(&ctx_ref.app, &uri) {
                    (b, m)
                } else {
                    (b"Not Found".to_vec(), "text/plain".to_string())
                };

            let gbytes = (ctx_ref.api.g_bytes_new)(bytes.as_ptr() as *const c_void, bytes.len());
            let stream = (ctx_ref.api.g_memory_input_stream_new_from_bytes)(gbytes);
            if let Ok(c_mime) = CString::new(mime) {
                (ctx_ref.api.webkit_uri_scheme_request_finish)(
                    req,
                    stream,
                    bytes.len() as isize,
                    c_mime.as_ptr(),
                );
            }
            (ctx_ref.api.g_object_unref)(stream);
            (ctx_ref.api.g_bytes_unref)(gbytes);
        }

        unsafe extern "C" fn free_scheme_ctx(ptr: gpointer) {
            if !ptr.is_null() {
                drop(Box::from_raw(ptr as *mut SchemeHandlerCtx));
            }
        }

        unsafe {
            if let Some(get_sm) = api.webkit_web_context_get_security_manager {
                let sm = get_sm(ctx);
                if !sm.is_null() {
                    let scheme = CString::new("brex").unwrap();
                    if let Some(reg_sec) = api.webkit_security_manager_register_uri_scheme_as_secure
                    {
                        reg_sec(sm, scheme.as_ptr());
                    }
                    if let Some(reg_cors) =
                        api.webkit_security_manager_register_uri_scheme_as_cors_enabled
                    {
                        reg_cors(sm, scheme.as_ptr());
                    }
                }
            }

            let data = Box::into_raw(Box::new(SchemeHandlerCtx {
                api: Arc::clone(api),
                app: Arc::clone(app),
            })) as gpointer;
            let scheme = CString::new("brex").unwrap();
            (api.webkit_web_context_register_uri_scheme)(
                ctx,
                scheme.as_ptr(),
                on_scheme_request,
                data,
                Some(free_scheme_ctx),
            );
        }
    }

    fn setup_chrome_bridge(
        api: &Arc<GtkWebKitApi>,
        app: &Arc<AppState>,
        host: &Rc<RefCell<LinuxGtkHost>>,
        chrome_wv: gpointer,
    ) {
        unsafe extern "C" fn on_chrome_message(
            _ucm: gpointer,
            js_res: gpointer,
            user_data: gpointer,
        ) {
            let ctx = &*(user_data as *const ChromeBridgeCtx);
            let jsc_val = (ctx.api.webkit_javascript_result_get_js_value)(js_res);
            if let Some(raw) = jsc_value_to_option_string(&ctx.api, jsc_val) {
                ctx.app.handle_webview_message(&raw, None);
            }
        }

        unsafe extern "C" fn on_chrome_load_changed(
            wv: gpointer,
            load_event: c_int,
            user_data: gpointer,
        ) {
            if load_event != WEBKIT_LOAD_FINISHED {
                return;
            }
            let ctx = &*(user_data as *const ChromeBridgeCtx);
            if let Ok(hm) = ctx.host.try_borrow() {
                hm.push_chrome_state_to(wv);
            }
        }

        unsafe {
            let ucm = (api.webkit_web_view_get_user_content_manager)(chrome_wv);
            if !ucm.is_null() {
                let name = CString::new("brexChrome").unwrap();
                (api.webkit_user_content_manager_register_script_message_handler)(
                    ucm,
                    name.as_ptr(),
                );
                api.connect_signal_owned(
                    ucm,
                    "script-message-received::brexChrome",
                    on_chrome_message as *const c_void,
                    Box::new(ChromeBridgeCtx {
                        app: Arc::clone(app),
                        api: Arc::clone(api),
                        host: Rc::clone(host),
                    }),
                );
            }
            api.connect_signal_owned(
                chrome_wv,
                "load-changed",
                on_chrome_load_changed as *const c_void,
                Box::new(ChromeBridgeCtx {
                    app: Arc::clone(app),
                    api: Arc::clone(api),
                    host: Rc::clone(host),
                }),
            );
        }
    }

    fn setup_download_handler(api: &Arc<GtkWebKitApi>, app: &Arc<AppState>, ctx: gpointer) {
        unsafe extern "C" fn on_decide_destination(
            dl: gpointer,
            suggested_filename: *const std::ffi::c_char,
            user_data: gpointer,
        ) -> gboolean {
            let ctx = &*(user_data as *const DownloadCallbackCtx);
            let mut raw_fname = cstr_to_string(suggested_filename);
            if raw_fname.trim().is_empty() {
                let resp = (ctx.api.webkit_download_get_response)(dl);
                if !resp.is_null() {
                    raw_fname =
                        cstr_to_string((ctx.api.webkit_uri_response_get_suggested_filename)(resp));
                }
            }
            let fname = sanitize_download_filename(&raw_fname);

            let (folder, ask_save) = {
                let g = ctx.app.inner.read().unwrap();
                (g.settings.downloads_folder.clone(), g.settings.ask_where_to_save)
            };
            let dir = PathBuf::from(&folder);
            let _ = std::fs::create_dir_all(&dir);
            let mut dest = if ask_save {
                match rfd::FileDialog::new()
                    .set_title("Save Download As")
                    .set_directory(&dir)
                    .set_file_name(&fname)
                    .save_file()
                {
                    Some(chosen) => chosen,
                    None => {
                        GTK_DOWNLOADS.with(|cell| {
                            if let Some(ptr_dl) = cell.borrow_mut().remove(&ctx.id) {
                                (ctx.api.g_object_unref)(ptr_dl);
                            }
                        });
                        GTK_CANCELLED_DOWNLOADS.with(|cell| {
                            cell.borrow_mut().insert(ctx.id);
                        });
                        if let Some(cancel) = ctx.api.webkit_download_cancel {
                            cancel(dl);
                        }
                        return GTRUE;
                    }
                }
            } else {
                dir.join(&fname)
            };
            if !ask_save && dest.exists() {
                let stem = dest
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("download")
                    .to_string();
                let ext = dest
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|e| format!(".{e}"))
                    .unwrap_or_default();
                for n in 1..1000 {
                    let candidate = dir.join(format!("{stem} ({n}){ext}"));
                    if !candidate.exists() {
                        dest = candidate;
                        break;
                    }
                }
            }

            if let Ok(url) = url::Url::from_file_path(&dest) {
                if let Ok(c_uri) = CString::new(url.as_str()) {
                    (ctx.api.webkit_download_set_destination)(dl, c_uri.as_ptr());
                }
            } else if let Ok(c_path) = CString::new(dest.to_string_lossy().as_bytes()) {
                (ctx.api.webkit_download_set_destination)(dl, c_path.as_ptr());
            }

            let req = (ctx.api.webkit_download_get_request)(dl);
            let src_url = if req.is_null() {
                String::new()
            } else {
                cstr_to_string((ctx.api.webkit_uri_request_get_uri)(req))
            };
            let resp = (ctx.api.webkit_download_get_response)(dl);
            let total = if resp.is_null() {
                0
            } else {
                (ctx.api.webkit_uri_response_get_content_length)(resp)
            };

            let mut g = ctx.app.inner.write().unwrap();
            g.snapshot.downloads.insert(
                0,
                DownloadEntry {
                    id: ctx.id,
                    file_name: dest
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&fname)
                        .to_string(),
                    source_url: src_url,
                    destination_path: dest.to_string_lossy().into_owned(),
                    completed_bytes: 0,
                    total_bytes: total,
                    state: DownloadState::Downloading,
                    error_description: None,
                    started_utc: Utc::now(),
                    is_screenshot: false,
                },
            );
            drop(g);
            ctx.app.persist_snapshot();
            ctx.app.emit(HostCommand::SyncChromeUi);
            GTRUE
        }

        unsafe extern "C" fn on_received_data(
            dl: gpointer,
            _data_len: u64,
            user_data: gpointer,
        ) {
            let ctx = &*(user_data as *const DownloadCallbackCtx);
            let rec = (ctx.api.webkit_download_get_received_data_length)(dl);
            let resp = (ctx.api.webkit_download_get_response)(dl);
            let total = if resp.is_null() {
                0
            } else {
                (ctx.api.webkit_uri_response_get_content_length)(resp)
            };
            if let Some(d) = ctx
                .app
                .inner
                .write()
                .unwrap()
                .snapshot
                .downloads
                .iter_mut()
                .find(|d| d.id == ctx.id)
            {
                d.completed_bytes = rec;
                if total > 0 {
                    d.total_bytes = total;
                }
            }
            ctx.app.emit(HostCommand::SyncChromeUi);
        }

        unsafe extern "C" fn on_dl_finished(_dl: gpointer, user_data: gpointer) {
            let ctx = &*(user_data as *const DownloadCallbackCtx);
            GTK_DOWNLOADS.with(|cell| {
                if let Some(ptr_dl) = cell.borrow_mut().remove(&ctx.id) {
                    (ctx.api.g_object_unref)(ptr_dl);
                }
            });
            let was_cancelled = GTK_CANCELLED_DOWNLOADS.with(|cell| cell.borrow_mut().remove(&ctx.id));
            {
                let mut g = ctx.app.inner.write().unwrap();
                if let Some(d) = g.snapshot.downloads.iter_mut().find(|d| d.id == ctx.id) {
                    if was_cancelled || d.state == DownloadState::Cancelled {
                        d.state = DownloadState::Cancelled;
                    } else if d.state == DownloadState::Downloading {
                        d.state = DownloadState::Completed;
                    }
                    if d.completed_bytes > 0 && d.total_bytes == 0 {
                        d.total_bytes = d.completed_bytes;
                    }
                }
                if !was_cancelled {
                    g.transient_toast = Some("Download completed.".to_string());
                }
            }
            ctx.app.persist_snapshot();
            ctx.app.emit(HostCommand::SyncChromeUi);
        }

        unsafe extern "C" fn on_dl_failed(
            _dl: gpointer,
            err: *mut GError,
            user_data: gpointer,
        ) {
            let ctx = &*(user_data as *const DownloadCallbackCtx);
            GTK_DOWNLOADS.with(|cell| {
                if let Some(ptr_dl) = cell.borrow_mut().remove(&ctx.id) {
                    (ctx.api.g_object_unref)(ptr_dl);
                }
            });
            let was_cancelled = GTK_CANCELLED_DOWNLOADS.with(|cell| cell.borrow_mut().remove(&ctx.id));
            let msg = if err.is_null() {
                "Download failed.".to_string()
            } else {
                cstr_to_string((*err).message)
            };
            {
                let mut g = ctx.app.inner.write().unwrap();
                if let Some(d) = g.snapshot.downloads.iter_mut().find(|d| d.id == ctx.id) {
                    if was_cancelled || d.state == DownloadState::Cancelled {
                        d.state = DownloadState::Cancelled;
                    } else {
                        d.state = DownloadState::Failed;
                        d.error_description = Some(msg);
                    }
                }
            }
            ctx.app.persist_snapshot();
            ctx.app.emit(HostCommand::SyncChromeUi);
        }

        unsafe extern "C" fn on_download_started(
            _ctx_ptr: gpointer,
            dl: gpointer,
            user_data: gpointer,
        ) {
            let parent = &*(user_data as *const DownloadContextCtx);
            let dl_id = Uuid::new_v4();
            let dl_ref = (parent.api.g_object_ref)(dl);
            GTK_DOWNLOADS.with(|cell| {
                cell.borrow_mut().insert(dl_id, dl_ref);
            });
            let make_ctx = || {
                Box::new(DownloadCallbackCtx {
                    id: dl_id,
                    app: Arc::clone(&parent.app),
                    api: Arc::clone(&parent.api),
                })
            };
            parent.api.connect_signal_owned(
                dl,
                "decide-destination",
                on_decide_destination as *const c_void,
                make_ctx(),
            );
            parent.api.connect_signal_owned(
                dl,
                "received-data",
                on_received_data as *const c_void,
                make_ctx(),
            );
            parent.api.connect_signal_owned(
                dl,
                "finished",
                on_dl_finished as *const c_void,
                make_ctx(),
            );
            parent.api.connect_signal_owned(
                dl,
                "failed",
                on_dl_failed as *const c_void,
                make_ctx(),
            );
        }

        unsafe {
            api.connect_signal_owned(
                ctx,
                "download-started",
                on_download_started as *const c_void,
                Box::new(DownloadContextCtx {
                    app: Arc::clone(app),
                    api: Arc::clone(api),
                }),
            );
        }
    }

    fn setup_window_signals(
        api: &Arc<GtkWebKitApi>,
        app: &Arc<AppState>,
        host: &Rc<RefCell<LinuxGtkHost>>,
        window: gpointer,
        chrome_wv: gpointer,
    ) {
        unsafe extern "C" fn on_configure(
            win: gpointer,
            ev: *const GdkEventConfigure,
            user_data: gpointer,
        ) -> gboolean {
            let ctx = &*(user_data as *const ChromeBridgeCtx);
            let (mut w, mut h) = if !ev.is_null() {
                ((*ev).width, (*ev).height)
            } else {
                (0, 0)
            };
            if w <= 0 || h <= 0 {
                (ctx.api.gtk_window_get_size)(win, &mut w, &mut h);
            }
            if w >= 180 && h >= 80 {
                if let Ok(mut hm) = ctx.host.try_borrow_mut() {
                    let is_max = (ctx.api.gtk_window_is_maximized)(win) != GFALSE;
                    hm.resize_chrome(w, h, is_max);
                }
            }
            GFALSE
        }

        unsafe extern "C" fn on_window_state(
            _win: gpointer,
            ev: *const GdkEventWindowState,
            user_data: gpointer,
        ) -> gboolean {
            if ev.is_null() {
                return GFALSE;
            }
            let ctx = &*(user_data as *const ChromeBridgeCtx);
            let state = (*ev).new_window_state;
            let is_max = (state & GDK_WINDOW_STATE_MAXIMIZED) != 0;
            let is_fs = (state & GDK_WINDOW_STATE_FULLSCREEN) != 0;
            if let Ok(mut hm) = ctx.host.try_borrow_mut() {
                let changed = hm.is_maximized != is_max || hm.is_fullscreen != is_fs;
                hm.is_maximized = is_max;
                hm.is_fullscreen = is_fs;
                {
                    let mut g = ctx.app.inner.write().unwrap();
                    g.is_maximized = is_max;
                    g.is_fullscreen = is_fs;
                }
                if changed {
                    ctx.app.emit(HostCommand::SyncChromeUi);
                }
            }
            GFALSE
        }

        unsafe extern "C" fn on_delete(
            _win: gpointer,
            _ev: gpointer,
            user_data: gpointer,
        ) -> gboolean {
            let ctx = &*(user_data as *const ChromeBridgeCtx);
            if let Ok(mut hm) = ctx.host.try_borrow_mut() {
                hm.handle_quit(false);
            } else {
                (ctx.api.gtk_main_quit)();
            }
            GFALSE
        }

        unsafe extern "C" fn on_key_press(
            _win: gpointer,
            ev: *const GdkEventKey,
            user_data: gpointer,
        ) -> gboolean {
            if ev.is_null() {
                return GFALSE;
            }
            let ctx = &*(user_data as *const ChromeBridgeCtx);
            if handle_gdk_shortcut(&*ev, &ctx.app, &ctx.host, false) {
                GTRUE
            } else {
                GFALSE
            }
        }

        let make_ctx = || {
            Box::new(ChromeBridgeCtx {
                app: Arc::clone(app),
                api: Arc::clone(api),
                host: Rc::clone(host),
            })
        };

        unsafe {
            api.connect_signal_owned(
                window,
                "configure-event",
                on_configure as *const c_void,
                make_ctx(),
            );
            api.connect_signal_owned(
                window,
                "window-state-event",
                on_window_state as *const c_void,
                make_ctx(),
            );
            api.connect_signal_owned(
                window,
                "delete-event",
                on_delete as *const c_void,
                make_ctx(),
            );
            api.connect_signal_owned(
                window,
                "key-press-event",
                on_key_press as *const c_void,
                make_ctx(),
            );
            api.connect_signal_owned(
                chrome_wv,
                "key-press-event",
                on_key_press as *const c_void,
                make_ctx(),
            );
        }
    }

    fn apply_webview_background(api: &GtkWebKitApi, wv: gpointer, look: AppearanceLook) {
        let rgba = match look {
            AppearanceLook::Light => GdkRGBA {
                red: 1.0,
                green: 1.0,
                blue: 1.0,
                alpha: 1.0,
            },
            AppearanceLook::Dark | AppearanceLook::System => GdkRGBA {
                red: 24.0 / 255.0,
                green: 27.0 / 255.0,
                blue: 35.0 / 255.0,
                alpha: 1.0,
            },
        };
        unsafe {
            (api.webkit_web_view_set_background_color)(wv, &rgba);
        }
    }

    pub fn resize_chrome(&mut self, width: i32, height: i32, maximized: bool) {
        if width < 180 || height < 80 {
            return;
        }
        let changed_dim = self.width != width || self.height != height;
        let max_changed = self.is_maximized != maximized;
        self.width = width;
        self.height = height;
        self.is_maximized = maximized;

        if changed_dim {
            unsafe {
                (self.api.gtk_fixed_move)(self.fixed, self.chrome_wv, 0, 0);
                (self.api.gtk_widget_set_size_request)(self.chrome_wv, width, height);
            }
            self.app.emit_layout_sync();
        }
        if max_changed {
            {
                let mut g = self.app.inner.write().unwrap();
                g.is_maximized = maximized;
            }
            self.app.emit(HostCommand::SyncChromeUi);
        }
    }

    pub fn push_chrome_state(&self) {
        self.push_chrome_state_to(self.chrome_wv);
    }

    fn push_chrome_state_to(&self, wv: gpointer) {
        let payload = self.app.compute_state_json();
        self.push_chrome_value_to(wv, &payload);
    }

    pub fn push_chrome_custom_json(&self, val: &Value) {
        self.push_chrome_value_to(self.chrome_wv, val);
    }

    fn push_chrome_value_to(&self, wv: gpointer, val: &Value) {
        if wv.is_null() {
            return;
        }
        let Ok(json_str) = serde_json::to_string(val) else {
            return;
        };
        let js = format!("window.__brexOnHostMessage?.({json_str});");
        unsafe {
            self.api.eval_js(wv, &js, None);
        }
    }

    pub fn focus_chrome(&self) {
        unsafe {
            (self.api.gtk_widget_grab_focus)(self.chrome_wv);
        }
    }

    pub fn process_command(&mut self, cmd: HostCommand) {
        match cmd {
            HostCommand::SyncChromeUi => {
                let look = self.app.inner.read().unwrap().settings.look;
                Self::apply_webview_background(&self.api, self.chrome_wv, look);
                for tw in self.tabs.values() {
                    Self::apply_webview_background(&self.api, tw.wv, look);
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
                        (self.api.gtk_widget_hide)(tw.wv);
                        (self.api.gtk_container_remove)(self.fixed, tw.wv);
                        (self.api.gtk_widget_destroy)(tw.wv);
                    }
                }
                self.last_redirect_guard.remove(&tab_id);
            }
            HostCommand::CaptureTabPreview { .. }
            | HostCommand::CaptureTabScreenshot { .. }
            | HostCommand::CapturePageScreenshot { .. } => {}
            HostCommand::ExecuteTabScript { tab_id, script } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        self.api.eval_js(tw.wv, &script, None);
                    }
                }
            }
            HostCommand::FindInPage {
                tab_id,
                query,
                forward,
                reset,
            } => {
                if let Some(tw) = self.tabs.get_mut(&tab_id) {
                    unsafe {
                        let fc = (self.api.webkit_web_view_get_find_controller)(tw.wv);
                        if !fc.is_null() {
                            if query.is_empty() {
                                tw.find_query.clear();
                                (self.api.webkit_find_controller_search_finish)(fc);
                            } else if reset || tw.find_query != query {
                                tw.find_query = query.clone();
                                if let Ok(cq) = CString::new(query) {
                                    // WEBKIT_FIND_OPTIONS_CASE_INSENSITIVE (1) | WEBKIT_FIND_OPTIONS_WRAP_AROUND (16)
                                    (self.api.webkit_find_controller_search)(fc, cq.as_ptr(), 1 | 16, 512);
                                }
                            } else if forward {
                                (self.api.webkit_find_controller_search_next)(fc);
                            } else {
                                (self.api.webkit_find_controller_search_previous)(fc);
                            }
                        }
                    }
                }
            }
            HostCommand::TabGoBack { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        if (self.api.webkit_web_view_can_go_back)(tw.wv) != GFALSE {
                            (self.api.webkit_web_view_go_back)(tw.wv);
                        }
                    }
                }
            }
            HostCommand::TabGoForward { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        if (self.api.webkit_web_view_can_go_forward)(tw.wv) != GFALSE {
                            (self.api.webkit_web_view_go_forward)(tw.wv);
                        }
                    }
                }
            }
            HostCommand::TabReload {
                tab_id,
                ignore_cache,
            } => {
                let mut is_live = false;
                if let Some(t) = self
                    .app
                    .inner
                    .write()
                    .unwrap()
                    .snapshot
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == tab_id)
                {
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
                                (self.api.webkit_web_view_reload_bypass_cache)(tw.wv);
                            } else {
                                (self.api.webkit_web_view_reload)(tw.wv);
                            }
                        }
                    }
                }
            }
            HostCommand::StopTabLoading { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        (self.api.webkit_web_view_stop_loading)(tw.wv);
                    }
                }
            }
            HostCommand::SetTabMuted { tab_id, muted } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    if let Some(set_muted) = self.api.webkit_web_view_set_is_muted {
                        unsafe {
                            set_muted(tw.wv, if muted { GTRUE } else { GFALSE });
                        }
                    }
                }
            }
            HostCommand::SetTabZoom { tab_id, zoom } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        (self.api.webkit_web_view_set_zoom_level)(tw.wv, zoom.clamp(0.25, 4.0));
                    }
                }
            }
            HostCommand::OpenDevTools {
                tab_id,
                open_console: _,
                docked,
                dock_rect: _,
            } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        let inspector = (self.api.webkit_web_view_get_inspector)(tw.wv);
                        if !inspector.is_null() {
                            if docked {
                                if let Some(attach) = self.api.webkit_web_inspector_attach {
                                    attach(inspector);
                                }
                            } else if let Some(detach) = self.api.webkit_web_inspector_detach {
                                detach(inspector);
                            }
                            (self.api.webkit_web_inspector_show)(inspector);
                        }
                    }
                }
            }
            HostCommand::CloseDevTools { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        let inspector = (self.api.webkit_web_view_get_inspector)(tw.wv);
                        if !inspector.is_null() {
                            if let Some(close_fn) = self.api.webkit_web_inspector_close {
                                close_fn(inspector);
                            }
                        }
                    }
                }
            }
            HostCommand::ExportTabPdf { tab_id, dest_path } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        self.api.eval_js(tw.wv, "window.print?.();", None);
                    }
                    self.app.inner.write().unwrap().transient_toast = Some(format!(
                        "Print dialog opened to save PDF ({}).",
                        dest_path
                    ));
                    self.app.emit(HostCommand::SyncChromeUi);
                }
            }
            HostCommand::PrintTab { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        self.api.eval_js(tw.wv, "window.print?.();", None);
                    }
                }
            }
            HostCommand::TrySuspendTab { tab_id } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    unsafe {
                        (self.api.gtk_widget_hide)(tw.wv);
                    }
                }
            }
            HostCommand::ResumeTab { tab_id: _ } => {}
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
                        (self.api.gtk_widget_grab_focus)(tw.wv);
                    }
                }
            }
            HostCommand::OpenLittleWindow { url, .. }
            | HostCommand::OpenFloatWindow { url, .. } => {
                self.app.open_or_navigate_tab(&url, true, false, false, None);
            }
            HostCommand::ControlDownload {
                download_id,
                action,
            } => {
                if action == DownloadControlAction::Cancel {
                    GTK_CANCELLED_DOWNLOADS.with(|cell| {
                        cell.borrow_mut().insert(download_id);
                    });
                    let dl_opt = GTK_DOWNLOADS.with(|cell| cell.borrow_mut().remove(&download_id));
                    if let Some(dl) = dl_opt {
                        unsafe {
                            if let Some(cancel) = self.api.webkit_download_cancel {
                                cancel(dl);
                            }
                            (self.api.g_object_unref)(dl);
                        }
                    }
                }
            }
            HostCommand::ToggleGlobalLauncher => {
                self.focus_chrome();
                self.push_chrome_custom_json(&json!({ "type": "ui_action", "action": "open_switcher" }));
            }
            HostCommand::WindowAction(wcmd) => match wcmd {
                WindowCmd::Minimize => unsafe {
                    (self.api.gtk_window_iconify)(self.window);
                },
                WindowCmd::MaximizeRestore => unsafe {
                    if self.is_maximized {
                        (self.api.gtk_window_unmaximize)(self.window);
                    } else {
                        (self.api.gtk_window_maximize)(self.window);
                    }
                },
                WindowCmd::DragMove => self.begin_pointer_drag(None),
                WindowCmd::DragResize(edge) => self.begin_pointer_drag(Some(edge as c_int)),
                WindowCmd::ToggleFullscreen => unsafe {
                    if self.is_fullscreen {
                        (self.api.gtk_window_unfullscreen)(self.window);
                    } else {
                        (self.api.gtk_window_fullscreen)(self.window);
                    }
                },
                WindowCmd::Close => {
                    self.handle_quit(true);
                }
                WindowCmd::ActivateMain => unsafe {
                    (self.api.gtk_window_deiconify)(self.window);
                    (self.api.gtk_window_present)(self.window);
                },
            },
            HostCommand::QuitApplication => {
                self.handle_quit(true);
            }
            HostCommand::ShowOpenFileDialog => {
                self.app.pick_and_open_document();
            }
            HostCommand::AgentReadPage { tab_id, reply } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    let js = "JSON.stringify({url:location.href,title:document.title,text:(window.__search?.extractPageContent?.(30000)??document.body?.innerText??'')});";
                    let mut reply_opt = Some(reply);
                    let app_clone = Arc::clone(&self.app);
                    unsafe {
                        self.api.eval_js(
                            tw.wv,
                            js,
                            Some(Box::new(move |out| {
                                let Some(tx) = reply_opt.take() else {
                                    return;
                                };
                                if let Some(raw) = out {
                                    if let Ok(v) = serde_json::from_str::<Value>(&raw) {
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
                                        return;
                                    }
                                }
                                let _ = tx.send(None);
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
                timeout_ms,
                reply,
            } => {
                if let (Some(tw), Some(host_rc)) = (self.tabs.get(&tab_id), self.self_rc.as_ref()) {
                    let js = format!(
                        "Boolean(window.__search?.agentQueryMatch?.({}, {}))",
                        serde_json::to_string(&selector).unwrap_or_else(|_| "null".into()),
                        serde_json::to_string(&text).unwrap_or_else(|_| "null".into()),
                    );
                    let wv = tw.wv;
                    let api = Arc::clone(&self.api);
                    let single_shot = timeout_ms <= 100;
                    let deadline = std::time::Instant::now()
                        + std::time::Duration::from_millis(timeout_ms.clamp(100, 15000) as u64);

                    struct WaitLoopCtx {
                        api: Arc<GtkWebKitApi>,
                        host_weak: Weak<RefCell<LinuxGtkHost>>,
                        tab_id: Uuid,
                        wv: gpointer,
                        js: String,
                        single_shot: bool,
                        deadline: std::time::Instant,
                        reply: Option<tokio::sync::oneshot::Sender<bool>>,
                    }

                    fn poll_once(mut ctx: Box<WaitLoopCtx>) {
                        if !is_tab_wv_alive(&ctx.host_weak, ctx.tab_id, ctx.wv) {
                            if let Some(tx) = ctx.reply.take() {
                                let _ = tx.send(false);
                            }
                            return;
                        }
                        let api_eval = Arc::clone(&ctx.api);
                        let wv_ptr = ctx.wv;
                        let js_str = ctx.js.clone();
                        unsafe {
                            (api_eval.g_object_ref)(wv_ptr);
                            api_eval.eval_js(
                                wv_ptr,
                                &js_str,
                                Some(Box::new(move |out| {
                                    let mut ctx = ctx;
                                    (ctx.api.g_object_unref)(ctx.wv);
                                    let ok = out.as_deref().map(str::trim) == Some("true");
                                    if ok
                                        || ctx.single_shot
                                        || !is_tab_wv_alive(&ctx.host_weak, ctx.tab_id, ctx.wv)
                                        || std::time::Instant::now() >= ctx.deadline
                                    {
                                        if let Some(tx) = ctx.reply.take() {
                                            let _ = tx.send(ok);
                                        }
                                        return;
                                    }
                                    unsafe extern "C" fn on_retry(raw: gpointer) -> gboolean {
                                        if !raw.is_null() {
                                            let next = Box::from_raw(raw as *mut WaitLoopCtx);
                                            poll_once(next);
                                        }
                                        G_SOURCE_REMOVE
                                    }
                                    let timer_fn = ctx.api.g_timeout_add;
                                    let raw = Box::into_raw(ctx) as gpointer;
                                    timer_fn(120, on_retry, raw);
                                })),
                            );
                        }
                    }

                    poll_once(Box::new(WaitLoopCtx {
                        api,
                        host_weak: Rc::downgrade(host_rc),
                        tab_id,
                        wv,
                        js,
                        single_shot,
                        deadline,
                        reply: Some(reply),
                    }));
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
                        self.api.eval_js(
                            tw.wv,
                            &js,
                            Some(Box::new(move |out| {
                                let Some(tx) = reply_opt.take() else {
                                    return;
                                };
                                if let Some(raw) = out {
                                    if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                                        let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
                                        let msg = v.get("message").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                        let _ = tx.send((ok, msg));
                                        return;
                                    }
                                }
                                let _ = tx.send((false, "Action execution failed".into()));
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
                    let wrapped = format!(
                        "JSON.stringify((()=>{{try{{const __r=(0,eval)({});return {{__brexEvalOk:true,__brexValue:__r===undefined?null:__r}};}}catch(e){{return {{__brexEvalOk:false,__brexError:String(e&&(e.stack||e.message)||e)}};}}}})());",
                        serde_json::to_string(&script).unwrap_or_else(|_| "\"\"".into())
                    );
                    let mut reply_opt = Some(reply);
                    let wv = tw.wv;
                    let api_eval = Arc::clone(&self.api);
                    unsafe {
                        (api_eval.g_object_ref)(wv);
                        self.api.eval_js(
                            wv,
                            &wrapped,
                            Some(Box::new(move |out| {
                                (api_eval.g_object_unref)(wv);
                                let Some(tx) = reply_opt.take() else {
                                    return;
                                };
                                match out {
                                    Some(raw) => {
                                        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                                            if v.get("__brexEvalOk").and_then(|b| b.as_bool()) == Some(true) {
                                                let _ = tx.send(Ok(
                                                    serde_json::to_string(&v["__brexValue"])
                                                        .unwrap_or_else(|_| "null".into()),
                                                ));
                                                return;
                                            }
                                            if let Some(err) = v.get("__brexError").and_then(|x| x.as_str()) {
                                                let _ = tx.send(Err(err.to_string()));
                                                return;
                                            }
                                        }
                                        let _ = tx.send(Ok(raw));
                                    }
                                    None => {
                                        let _ = tx.send(Err("WebKitGTK evaluation failed.".into()));
                                    }
                                }
                            })),
                        );
                    }
                } else {
                    let _ = reply.send(Err("Tab is not loaded.".into()));
                }
            }
            HostCommand::ApplyDuskAllTabs => {
                let ids: Vec<(Uuid, String)> = self
                    .tabs
                    .iter()
                    .map(|(&id, tw)| (id, tw.loaded_url.clone()))
                    .collect();
                for (id, u) in ids {
                    let js = self.app.build_navigation_completed_script(id, &u);
                    if let Some(tw) = self.tabs.get(&id) {
                        unsafe {
                            self.api.eval_js(tw.wv, &js, None);
                        }
                    }
                }
            }
            HostCommand::TranslateTab { tab_id, target_lang } => {
                if let Some(tw) = self.tabs.get(&tab_id) {
                    let app_t = Arc::clone(&self.app);
                    let script = "(document.body?.innerText?.slice(0,2400)??'')";
                    unsafe {
                        self.api.eval_js(
                            tw.wv,
                            script,
                            Some(Box::new(move |out| {
                                if let Some(text) = out {
                                    if !text.trim().is_empty() {
                                        let lang = target_lang.clone();
                                        tokio::spawn(async move {
                                            let svc = brex_services::translate::TranslationService::new();
                                            let translated = svc.translate_excerpt(&text, &lang).await;
                                            let label = brex_services::translate::TranslationService::language_display_name(&lang);
                                            let tr_json = serde_json::to_string(&translated).unwrap_or_else(|_| "\"\"".into());
                                            let lbl_json = serde_json::to_string(&label).unwrap_or_else(|_| "\"Translation\"".into());
                                            let overlay_js = format!(
                                                "(()=>{{document.getElementById('__brex-tr-panel')?.remove();const d=document.createElement('div');d.id='__brex-tr-panel';d.style.cssText='position:fixed;right:20px;bottom:20px;z-index:2147483640;max-width:460px;max-height:55vh;overflow:auto;padding:16px 18px;border-radius:14px;background:rgba(18,22,32,0.96);color:#f8fafc;border:1px solid rgba(255,255,255,0.18);box-shadow:0 16px 40px rgba(0,0,0,0.45);font:13.5px/1.55 system-ui,sans-serif;';const h=document.createElement('div');h.style.cssText='display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;font-weight:700;';h.textContent='Translated to '+{lbl_json};const x=document.createElement('button');x.textContent='×';x.style.cssText='background:none;border:none;color:#94a3b8;font-size:18px;cursor:pointer;';x.onclick=()=>d.remove();h.appendChild(x);const b=document.createElement('div');b.style.whiteSpace='pre-wrap';b.textContent={tr_json};d.appendChild(h);d.appendChild(b);document.body.appendChild(d);}})();"
                                            );
                                            app_t.emit(HostCommand::ExecuteTabScript {
                                                tab_id,
                                                script: overlay_js,
                                            });
                                        });
                                    }
                                }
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
                    let script = "(window.__search?.extractPageContent?.(16000)??document.body?.innerText?.slice(0,16000)??'')";
                    unsafe {
                        self.api.eval_js(
                            tw.wv,
                            script,
                            Some(Box::new(move |out| {
                                if let Some(text) = out {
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
                            })),
                        );
                    }
                }
            }
        }
    }

    fn begin_pointer_drag(&self, resize_edge: Option<c_int>) {
        unsafe {
            let mut rx = 0i32;
            let mut ry = 0i32;
            let display = (self.api.gdk_display_get_default)();
            if !display.is_null() {
                if let (Some(get_seat), Some(get_ptr), Some(get_pos)) = (
                    self.api.gdk_display_get_default_seat,
                    self.api.gdk_seat_get_pointer,
                    self.api.gdk_device_get_position,
                ) {
                    let seat = get_seat(display);
                    if !seat.is_null() {
                        let ptr_dev = get_ptr(seat);
                        if !ptr_dev.is_null() {
                            get_pos(ptr_dev, ptr::null_mut(), &mut rx, &mut ry);
                        }
                    }
                }
            }
            if let Some(edge) = resize_edge {
                // Map Windows HT* hit codes sent by React shell to GdkWindowEdge if needed.
                let gdk_edge = match edge {
                    10 => 3, // HTLEFT -> GDK_WINDOW_EDGE_WEST
                    11 => 4, // HTRIGHT -> GDK_WINDOW_EDGE_EAST
                    12 => 1, // HTTOP -> GDK_WINDOW_EDGE_NORTH
                    13 => 0, // HTTOPLEFT -> GDK_WINDOW_EDGE_NORTH_WEST
                    14 => 2, // HTTOPRIGHT -> GDK_WINDOW_EDGE_NORTH_EAST
                    15 => 6, // HTBOTTOM -> GDK_WINDOW_EDGE_SOUTH
                    16 => 5, // HTBOTTOMLEFT -> GDK_WINDOW_EDGE_SOUTH_WEST
                    _ => 7,  // HTBOTTOMRIGHT -> GDK_WINDOW_EDGE_SOUTH_EAST
                };
                (self.api.gtk_window_begin_resize_drag)(self.window, gdk_edge, 1, rx, ry, 0);
            } else {
                (self.api.gtk_window_begin_move_drag)(self.window, 1, rx, ry, 0);
            }
        }
    }

    fn apply_layout(
        &mut self,
        panes: Vec<PaneBoundsSpec>,
        peek: Option<(String, RectSpec)>,
        side_panel: Option<(String, RectSpec)>,
        modal_hides_tabs: bool,
    ) {
        self.last_panes = panes.clone();
        self.last_modal_hides = modal_hides_tabs;

        let visible_ids: Vec<Uuid> = if modal_hides_tabs {
            Vec::new()
        } else {
            panes.iter().map(|p| p.tab_id).collect()
        };

        for (&tid, tw) in &self.tabs {
            if !visible_ids.contains(&tid) {
                unsafe {
                    (self.api.gtk_widget_hide)(tw.wv);
                }
            }
        }

        if !modal_hides_tabs {
            for spec in &panes {
                if let Some(tw) = self.tabs.get(&spec.tab_id) {
                    if spec.rect.width > 12 && spec.rect.height > 12 {
                        unsafe {
                            (self.api.gtk_fixed_move)(
                                self.fixed,
                                tw.wv,
                                spec.rect.x.max(0),
                                spec.rect.y.max(0),
                            );
                            (self.api.gtk_widget_set_size_request)(
                                tw.wv,
                                spec.rect.width.max(1),
                                spec.rect.height.max(1),
                            );
                            (self.api.gtk_widget_show)(tw.wv);
                        }
                    } else {
                        unsafe {
                            (self.api.gtk_widget_hide)(tw.wv);
                        }
                    }
                }
            }
        }

        self.sync_aux_view(true, peek);
        self.sync_aux_view(false, if modal_hides_tabs { None } else { side_panel });
    }

    fn sync_aux_view(&mut self, is_peek: bool, target: Option<(String, RectSpec)>) {
        let slot = if is_peek {
            &mut self.peek_view
        } else {
            &mut self.side_panel_view
        };

        let Some((url, rect)) = target else {
            if let Some(ref mut v) = slot {
                v.visible = false;
                unsafe {
                    (self.api.gtk_widget_hide)(v.wv);
                }
            }
            return;
        };

        if rect.width < 20 || rect.height < 20 {
            if let Some(ref mut v) = slot {
                v.visible = false;
                unsafe {
                    (self.api.gtk_widget_hide)(v.wv);
                }
            }
            return;
        }

        if slot.is_none() {
            let wv = unsafe { (self.api.webkit_web_view_new_with_context)(self.normal_ctx) };
            unsafe {
                let settings = (self.api.webkit_web_view_get_settings)(wv);
                if !settings.is_null() {
                    (self.api.webkit_settings_set_enable_javascript)(settings, GTRUE);
                    (self.api.webkit_settings_set_enable_smooth_scrolling)(settings, GTRUE);
                }
                (self.api.gtk_fixed_put)(self.fixed, wv, rect.x.max(0), rect.y.max(0));
            }
            *slot = Some(AuxiliaryWebView {
                wv,
                target_url: String::new(),
                visible: true,
            });
        }

        if let Some(ref mut v) = slot {
            v.visible = true;
            unsafe {
                (self.api.gtk_fixed_move)(self.fixed, v.wv, rect.x.max(0), rect.y.max(0));
                (self.api.gtk_widget_set_size_request)(
                    v.wv,
                    rect.width.max(1),
                    rect.height.max(1),
                );
                if v.target_url != url {
                    v.target_url = url.clone();
                    if let Ok(c_uri) = CString::new(url) {
                        (self.api.webkit_web_view_load_uri)(v.wv, c_uri.as_ptr());
                    }
                }
                (self.api.gtk_widget_show)(v.wv);
                if is_peek {
                    if let (Some(get_win), Some(raise_win)) =
                        (self.api.gtk_widget_get_window, self.api.gdk_window_raise)
                    {
                        let gdk_w = get_win(v.wv);
                        if !gdk_w.is_null() {
                            raise_win(gdk_w);
                        }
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
            if reload_from_origin || (!url.is_empty() && tw.loaded_url != url) {
                tw.loaded_url = url.to_string();
                unsafe {
                    if let Ok(c_uri) = CString::new(url) {
                        (self.api.webkit_web_view_load_uri)(tw.wv, c_uri.as_ptr());
                    }
                }
            }
            return;
        }

        let ctx = if is_private {
            self.private_ctx
        } else {
            self.normal_ctx
        };
        let wv = unsafe { (self.api.webkit_web_view_new_with_context)(ctx) };
        let look = self.app.inner.read().unwrap().settings.look;

        unsafe {
            let settings = (self.api.webkit_web_view_get_settings)(wv);
            if !settings.is_null() {
                (self.api.webkit_settings_set_enable_javascript)(settings, GTRUE);
                (self.api.webkit_settings_set_enable_webgl)(settings, GTRUE);
                (self.api.webkit_settings_set_enable_smooth_scrolling)(settings, GTRUE);
                (self.api.webkit_settings_set_enable_developer_extras)(settings, GTRUE);
            }
            Self::apply_webview_background(&self.api, wv, look);

            // Inject ad-shield, click-tracker cleaner, YouTube skip helpers, dusk & document scripts.
            let ucm = (self.api.webkit_web_view_get_user_content_manager)(wv);
            if !ucm.is_null() {
                for src in all_document_created_scripts() {
                    if let Ok(c_src) = CString::new(*src) {
                        let us = (self.api.webkit_user_script_new)(
                            c_src.as_ptr(),
                            WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
                            WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START,
                            ptr::null(),
                            ptr::null(),
                        );
                        if !us.is_null() {
                            (self.api.webkit_user_content_manager_add_script)(ucm, us);
                            (self.api.webkit_user_script_unref)(us);
                        }
                    }
                }
            }

            (self.api.gtk_widget_add_events)(wv, GDK_KEY_PRESS_MASK);
            (self.api.gtk_fixed_put)(self.fixed, wv, 0, 0);
            (self.api.gtk_widget_hide)(wv);
        }

        self.connect_tab_signals(tab_id, space_id, is_private, wv);

        self.tabs.insert(
            tab_id,
            TabWebView {
                wv,
                loaded_url: url.to_string(),
                is_private,
                find_query: String::new(),
            },
        );

        if AppState::is_live_web_url(url) {
            unsafe {
                if let Ok(c_uri) = CString::new(url) {
                    (self.api.webkit_web_view_load_uri)(wv, c_uri.as_ptr());
                }
            }
        }
    }

    fn connect_tab_signals(&self, tab_id: Uuid, _space_id: Uuid, is_private: bool, wv: gpointer) {
        let Some(ref host_rc) = self.self_rc else {
            return;
        };

        unsafe extern "C" fn on_page_message(
            _ucm: gpointer,
            js_res: gpointer,
            user_data: gpointer,
        ) {
            let ctx = &*(user_data as *const TabCallbackCtx);
            let jsc_val = (ctx.api.webkit_javascript_result_get_js_value)(js_res);
            if let Some(raw) = jsc_value_to_option_string(&ctx.api, jsc_val) {
                ctx.app.handle_page_webview_message(&raw, ctx.tab_id);
            }
        }

        unsafe extern "C" fn on_decide_policy(
            wv_ptr: gpointer,
            decision: gpointer,
            decision_type: c_int,
            user_data: gpointer,
        ) -> gboolean {
            if decision_type != WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION
                && decision_type != WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION
            {
                return GFALSE;
            }
            let ctx = &*(user_data as *const TabCallbackCtx);
            let nav_action = (ctx.api.webkit_navigation_policy_decision_get_navigation_action)(decision);
            if nav_action.is_null() {
                return GFALSE;
            }
            let req = (ctx.api.webkit_navigation_action_get_request)(nav_action);
            if req.is_null() {
                return GFALSE;
            }
            let raw_u = cstr_to_string((ctx.api.webkit_uri_request_get_uri)(req));
            if raw_u.is_empty() {
                return GFALSE;
            }

            if decision_type == WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION {
                (ctx.api.webkit_policy_decision_ignore)(decision);
                ctx.app
                    .open_or_navigate_tab(&raw_u, true, ctx.is_private, false, None);
                return GTRUE;
            }

            if decision_type == WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION {
                let doc_url = ctx
                    .host
                    .try_borrow()
                    .ok()
                    .and_then(|h| h.tabs.get(&ctx.tab_id).map(|t| t.loaded_url.clone()))
                    .unwrap_or_default();
                let doc_host = url::Url::parse(&doc_url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_string));

                let (should_block, _) = ctx.app.should_block_request(&raw_u, doc_host.as_deref());
                if should_block {
                    ctx.app.record_blocked_request(ctx.tab_id);
                    (ctx.api.webkit_policy_decision_ignore)(decision);
                    return GTRUE;
                }

                let (strip_trackers, https_first) = {
                    let g = ctx.app.inner.read().unwrap();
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
                    let already = ctx
                        .host
                        .try_borrow()
                        .ok()
                        .and_then(|h| {
                            h.last_redirect_guard
                                .get(&ctx.tab_id)
                                .map(|prev| prev == &clean_u)
                        })
                        .unwrap_or(false);
                    if !already {
                        if let Ok(mut hm) = ctx.host.try_borrow_mut() {
                            hm.last_redirect_guard.insert(ctx.tab_id, clean_u.clone());
                        }
                        (ctx.api.webkit_policy_decision_ignore)(decision);
                        if let Ok(c_clean) = CString::new(clean_u) {
                            (ctx.api.webkit_web_view_load_uri)(wv_ptr, c_clean.as_ptr());
                        }
                        return GTRUE;
                    }
                }
            }
            GFALSE
        }

        unsafe extern "C" fn on_create_popup(
            _wv_ptr: gpointer,
            nav_action: gpointer,
            user_data: gpointer,
        ) -> gpointer {
            let ctx = &*(user_data as *const TabCallbackCtx);
            if !nav_action.is_null() {
                let req = (ctx.api.webkit_navigation_action_get_request)(nav_action);
                if !req.is_null() {
                    let u = cstr_to_string((ctx.api.webkit_uri_request_get_uri)(req));
                    if !u.is_empty() {
                        ctx.app
                            .open_or_navigate_tab(&u, true, ctx.is_private, false, None);
                    }
                }
            }
            ptr::null_mut()
        }

        unsafe extern "C" fn on_load_changed(
            wv_ptr: gpointer,
            load_event: c_int,
            user_data: gpointer,
        ) {
            let ctx = &*(user_data as *const TabCallbackCtx);
            let uri = cstr_to_string((ctx.api.webkit_web_view_get_uri)(wv_ptr));
            let title = cstr_to_string((ctx.api.webkit_web_view_get_title)(wv_ptr));

            match load_event {
                WEBKIT_LOAD_STARTED => {
                    ctx.app.reset_blocked_count(ctx.tab_id);
                    if let Some(t) = ctx
                        .app
                        .inner
                        .write()
                        .unwrap()
                        .snapshot
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == ctx.tab_id)
                    {
                        t.is_loading = true;
                        t.load_error = None;
                    }
                    ctx.app.emit(HostCommand::SyncChromeUi);
                }
                WEBKIT_LOAD_COMMITTED => {
                    if let Ok(mut hm) = ctx.host.try_borrow_mut() {
                        if let Some(tw) = hm.tabs.get_mut(&ctx.tab_id) {
                            tw.loaded_url = uri.clone();
                        }
                    }
                    if let Some(t) = ctx
                        .app
                        .inner
                        .write()
                        .unwrap()
                        .snapshot
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == ctx.tab_id)
                    {
                        if !uri.is_empty() {
                            if t.url != uri {
                                t.is_reader_mode = false;
                            }
                            t.url = uri.clone();
                        }
                        if !title.is_empty() {
                            t.title = title;
                        }
                    }
                    ctx.app.emit(HostCommand::SyncChromeUi);
                }
                WEBKIT_LOAD_FINISHED => {
                    if let Ok(mut hm) = ctx.host.try_borrow_mut() {
                        hm.last_redirect_guard.remove(&ctx.tab_id);
                        if let Some(tw) = hm.tabs.get_mut(&ctx.tab_id) {
                            tw.loaded_url = uri.clone();
                        }
                    }
                    if let Some(t) = ctx
                        .app
                        .inner
                        .write()
                        .unwrap()
                        .snapshot
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == ctx.tab_id)
                    {
                        t.is_loading = false;
                        if !uri.is_empty() {
                            t.url = uri.clone();
                        }
                        if !title.is_empty() {
                            t.title = title.clone();
                        }
                    }
                    ctx.app.emit_layout_sync();
                    ctx.app.emit(HostCommand::SyncChromeUi);
                    if !ctx.is_private && !uri.is_empty() {
                        ctx.app.record_history_visit(&uri, &title);
                    }

                    let post_js = ctx.app.build_navigation_completed_script(ctx.tab_id, &uri);
                    if !post_js.is_empty() {
                        ctx.api.eval_js(wv_ptr, &post_js, None);
                    }

                    // Populate favicon cache from `<link rel="icon">` / `/favicon.ico` if absent (never persist private tabs)
                    if !ctx.is_private {
                        if let Ok(parsed) = url::Url::parse(&uri) {
                            if let Some(host_str) = parsed.host_str().map(str::to_string) {
                                let dark_mode = brex_win::system::is_look_dark(
                                    ctx.app.inner.read().unwrap().settings.look,
                                );
                                if ctx.app.favicons.get_icon(&host_str, dark_mode).is_none() {
                                    let app_fav = Arc::clone(&ctx.app);
                                    ctx.api.eval_js(
                                        wv_ptr,
                                        "document.querySelector(\"link[rel~='icon'],link[rel='shortcut icon']\")?.href || (location.origin + '/favicon.ico')",
                                        Some(Box::new(move |icon_url_opt| {
                                            let Some(icon_url) = icon_url_opt.filter(|u| u.starts_with("http")) else {
                                                return;
                                            };
                                            tokio::spawn(async move {
                                                if let Ok(resp) = reqwest::get(&icon_url).await {
                                                    if resp.status().is_success() {
                                                        if let Ok(bytes) = resp.bytes().await {
                                                            if !bytes.is_empty() && bytes.len() <= 262_144 {
                                                                app_fav.favicons.save_icon(&host_str, dark_mode, &bytes);
                                                                app_fav.emit(HostCommand::SyncChromeUi);
                                                            }
                                                        }
                                                    }
                                                }
                                            });
                                        })),
                                    );
                                }
                            }
                        }
                    }

                    // Markdown reader check for `.md` / `.markdown`
                    let (read_md, look) = {
                        let g = ctx.app.inner.read().unwrap();
                        (g.settings.read_site_markdown, g.settings.look)
                    };
                    if read_md
                        && (uri.to_ascii_lowercase().ends_with(".md")
                            || uri.to_ascii_lowercase().ends_with(".markdown"))
                    {
                        let u_md = uri.clone();
                        let t_md = title.clone();
                        let look_str = if brex_win::system::is_look_dark(look) {
                            Some("dark")
                        } else {
                            Some("light")
                        };
                        let api_md = Arc::clone(&ctx.api);
                        let host_weak_md = Rc::downgrade(&ctx.host);
                        let md_tab_id = ctx.tab_id;
                        (api_md.g_object_ref)(wv_ptr);
                        ctx.api.eval_js(
                            wv_ptr,
                            "document.body?.innerText || ''",
                            Some(Box::new(move |txt| {
                                if is_tab_wv_alive(&host_weak_md, md_tab_id, wv_ptr) {
                                    if let Some(raw_md) = txt {
                                        let html = MarkdownRenderer::render_document(
                                            &raw_md, &t_md, &u_md, look_str,
                                        );
                                        if let (Ok(ch), Ok(cu)) =
                                            (CString::new(html), CString::new(u_md))
                                        {
                                            (api_md.webkit_web_view_load_html)(
                                                wv_ptr,
                                                ch.as_ptr(),
                                                cu.as_ptr(),
                                            );
                                        }
                                    }
                                }
                                (api_md.g_object_unref)(wv_ptr);
                            })),
                        );
                    }
                }
                _ => {}
            }
        }

        unsafe extern "C" fn on_load_failed(
            _wv_ptr: gpointer,
            _load_event: c_int,
            failing_uri: *const std::ffi::c_char,
            err: *mut GError,
            user_data: gpointer,
        ) -> gboolean {
            let ctx = &*(user_data as *const TabCallbackCtx);
            let uri = cstr_to_string(failing_uri);
            let msg = if err.is_null() {
                "Page failed to load.".to_string()
            } else {
                cstr_to_string((*err).message)
            };
            if let Some(t) = ctx
                .app
                .inner
                .write()
                .unwrap()
                .snapshot
                .tabs
                .iter_mut()
                .find(|t| t.id == ctx.tab_id)
            {
                t.is_loading = false;
                if !uri.is_empty() {
                    t.url = uri;
                }
                t.load_error = Some(msg);
            }
            ctx.app.emit_layout_sync();
            ctx.app.emit(HostCommand::SyncChromeUi);
            GFALSE
        }

        unsafe extern "C" fn on_notify_title(
            wv_ptr: gpointer,
            _pspec: gpointer,
            user_data: gpointer,
        ) {
            let ctx = &*(user_data as *const TabCallbackCtx);
            let title = cstr_to_string((ctx.api.webkit_web_view_get_title)(wv_ptr));
            if !title.is_empty() {
                if let Some(t) = ctx
                    .app
                    .inner
                    .write()
                    .unwrap()
                    .snapshot
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == ctx.tab_id)
                {
                    t.title = title;
                }
                ctx.app.emit(HostCommand::SyncChromeUi);
            }
        }

        unsafe extern "C" fn on_permission_request(
            wv_ptr: gpointer,
            perm_req: gpointer,
            user_data: gpointer,
        ) -> gboolean {
            let ctx = &*(user_data as *const TabCallbackCtx);
            let uri = cstr_to_string((ctx.api.webkit_web_view_get_uri)(wv_ptr));
            let host = url::Url::parse(&uri)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_default();
            let choice = ctx
                .app
                .inner
                .read()
                .unwrap()
                .snapshot
                .site_permissions
                .iter()
                .find(|p| p.origin.eq_ignore_ascii_case(&host))
                .and_then(|p| {
                    if p.camera != PermissionChoice::Ask {
                        Some(p.camera)
                    } else if p.microphone != PermissionChoice::Ask {
                        Some(p.microphone)
                    } else {
                        None
                    }
                })
                .unwrap_or(PermissionChoice::Ask);
            match choice {
                PermissionChoice::Allow => {
                    (ctx.api.webkit_permission_request_allow)(perm_req);
                    GTRUE
                }
                PermissionChoice::Block => {
                    (ctx.api.webkit_permission_request_deny)(perm_req);
                    GTRUE
                }
                PermissionChoice::Ask => GFALSE,
            }
        }

        unsafe extern "C" fn on_tab_key_press(
            _win: gpointer,
            ev: *const GdkEventKey,
            user_data: gpointer,
        ) -> gboolean {
            if ev.is_null() {
                return GFALSE;
            }
            let ctx = &*(user_data as *const TabCallbackCtx);
            if handle_gdk_shortcut(&*ev, &ctx.app, &ctx.host, true) {
                GTRUE
            } else {
                GFALSE
            }
        }

        let make_ctx = || {
            Box::new(TabCallbackCtx {
                tab_id,
                is_private,
                app: Arc::clone(&self.app),
                api: Arc::clone(&self.api),
                host: Rc::clone(host_rc),
            })
        };

        unsafe {
            let ucm = (self.api.webkit_web_view_get_user_content_manager)(wv);
            if !ucm.is_null() {
                let page_name = CString::new("brexPage").unwrap();
                (self.api.webkit_user_content_manager_register_script_message_handler)(
                    ucm,
                    page_name.as_ptr(),
                );
                self.api.connect_signal_owned(
                    ucm,
                    "script-message-received::brexPage",
                    on_page_message as *const c_void,
                    make_ctx(),
                );
            }
            self.api.connect_signal_owned(
                wv,
                "decide-policy",
                on_decide_policy as *const c_void,
                make_ctx(),
            );
            self.api.connect_signal_owned(
                wv,
                "create",
                on_create_popup as *const c_void,
                make_ctx(),
            );
            self.api.connect_signal_owned(
                wv,
                "load-changed",
                on_load_changed as *const c_void,
                make_ctx(),
            );
            self.api.connect_signal_owned(
                wv,
                "load-failed",
                on_load_failed as *const c_void,
                make_ctx(),
            );
            self.api.connect_signal_owned(
                wv,
                "notify::title",
                on_notify_title as *const c_void,
                make_ctx(),
            );
            self.api.connect_signal_owned(
                wv,
                "permission-request",
                on_permission_request as *const c_void,
                make_ctx(),
            );
            self.api.connect_signal_owned(
                wv,
                "key-press-event",
                on_tab_key_press as *const c_void,
                make_ctx(),
            );
        }
    }

    pub fn close_all(&mut self) {
        for (_, tw) in self.tabs.drain() {
            unsafe {
                (self.api.gtk_widget_destroy)(tw.wv);
            }
        }
        if let Some(v) = self.peek_view.take() {
            unsafe {
                (self.api.gtk_widget_destroy)(v.wv);
            }
        }
        if let Some(v) = self.side_panel_view.take() {
            unsafe {
                (self.api.gtk_widget_destroy)(v.wv);
            }
        }
    }

    fn handle_quit(&mut self, destroy_window: bool) {
        if self.quit_called {
            return;
        }
        self.quit_called = true;
        let mut x = 0i32;
        let mut y = 0i32;
        let mut w = self.width;
        let mut h = self.height;
        unsafe {
            (self.api.gtk_window_get_position)(self.window, &mut x, &mut y);
            (self.api.gtk_window_get_size)(self.window, &mut w, &mut h);
        }
        {
            let mut g = self.app.inner.write().unwrap();
            let sid = g.active_space_id;
            let pid = g.active_profile_id;
            let aid = g.active_tab_id;
            let wid = g.active_window_id;
            g.snapshot.windows = vec![AppWindowRecord {
                id: wid,
                space_id: sid,
                profile_id: pid,
                left: x,
                top: y,
                width: w.max(760),
                height: h.max(520),
                is_maximized: self.is_maximized,
                active_tab_id: aid,
            }];
        }
        self.app.persist_all();
        self.close_all();
        unsafe {
            if destroy_window && !self.window.is_null() {
                (self.api.gtk_widget_destroy)(self.window);
                self.window = ptr::null_mut();
            }
            (self.api.gtk_main_quit)();
        }
    }
}

fn handle_gdk_shortcut(
    ev: &GdkEventKey,
    app: &Arc<AppState>,
    host_rc: &Rc<RefCell<LinuxGtkHost>>,
    from_tab: bool,
) -> bool {
    let ctrl = (ev.state & GDK_CONTROL_MASK) != 0;
    let shift = (ev.state & GDK_SHIFT_MASK) != 0;
    let alt = (ev.state & GDK_MOD1_MASK) != 0;
    let key = match ev.keyval {
        0x0041..=0x005A => ev.keyval + 32,
        other => other,
    };

    match (ctrl, shift, alt, key) {
        (true, false, false, 0x74) => {
            app.execute_command("file.newTab");
            true
        } // Ctrl+T
        (true, true, false, 0x74) => {
            app.execute_command("file.reopen");
            true
        } // Ctrl+Shift+T
        (true, true, false, 0x6E) => {
            app.execute_command("file.newPrivateTab");
            true
        } // Ctrl+Shift+N
        (true, false, false, 0x77) => {
            app.execute_command("file.closeTab");
            true
        } // Ctrl+W
        (true, false, false, 0x6C) => {
            if let Ok(hr) = host_rc.try_borrow() {
                hr.focus_chrome();
                hr.push_chrome_custom_json(&json!({ "type": "ui_action", "action": "open_omnibox" }));
            }
            true
        } // Ctrl+L
        (true, false, false, 0x6B) => {
            if let Ok(hr) = host_rc.try_borrow() {
                hr.focus_chrome();
                hr.push_chrome_custom_json(&json!({ "type": "ui_action", "action": "open_switcher" }));
            }
            true
        } // Ctrl+K
        (true, false, false, 0x66) => {
            app.execute_command("edit.find");
            true
        } // Ctrl+F
        (true, false, false, 0x72) => {
            app.execute_command("view.reload");
            true
        } // Ctrl+R
        (true, true, false, 0x72) => {
            app.execute_command("view.reloadOrigin");
            true
        } // Ctrl+Shift+R
        (true, false, false, 0x73) => {
            app.execute_command("view.sidebar");
            true
        } // Ctrl+S
        (true, false, true, 0x73) => {
            app.execute_command("view.sitePanel");
            true
        } // Ctrl+Alt+S
        (true, false, true, 0x6E) => {
            app.execute_command("tabs.split");
            true
        } // Ctrl+Alt+N
        (true, false, false, 0x6D) => {
            if let Some(tid) = app.inner.read().unwrap().active_tab_id {
                app.handle_webview_message(&json!({ "type": "mute_tab", "tabId": tid }).to_string(), None);
            }
            true
        } // Ctrl+M
        (true, false, false, 0x2C) => {
            app.execute_command("app.settings");
            true
        } // Ctrl+,
        (true, false, false, GDK_KEY_TAB) => {
            app.execute_command("tabs.recent");
            true
        } // Ctrl+Tab
        (true, false, false, GDK_KEY_PAGE_DOWN) => {
            app.execute_command("tabs.next");
            true
        } // Ctrl+PgDn
        (true, false, false, GDK_KEY_PAGE_UP) => {
            app.execute_command("tabs.previous");
            true
        } // Ctrl+PgUp
        (true, true, false, 0x65) | (true, false, true, 0x72) => {
            app.execute_command("view.reader");
            true
        } // Ctrl+Shift+E / Ctrl+Alt+R
        (true, true, false, 0x64) => {
            app.execute_command("view.dusk");
            true
        } // Ctrl+Shift+D
        (true, true, false, 0x61) => {
            app.execute_command("view.ask");
            true
        } // Ctrl+Shift+A
        (true, true, false, 0x70) => {
            app.execute_command("view.float");
            true
        } // Ctrl+Shift+P
        (true, false, false, 0x71) => {
            app.execute_command("app.quit");
            true
        } // Ctrl+Q
        (false, false, false, GDK_KEY_F11) => {
            app.execute_command("view.fullScreen");
            true
        }
        (false, false, false, GDK_KEY_F12) => {
            app.execute_command("view.inspector");
            true
        }
        (false, false, true, GDK_KEY_LEFT) => {
            app.execute_command("view.back");
            true
        }
        (false, false, true, GDK_KEY_RIGHT) => {
            app.execute_command("view.forward");
            true
        }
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
        (false, false, false, GDK_KEY_ESCAPE) if from_tab => {
            if app.inner.read().unwrap().modal_open.is_some() {
                if let Ok(hr) = host_rc.try_borrow() {
                    hr.push_chrome_custom_json(&json!({ "type": "ui_action", "action": "close_modals" }));
                }
                true
            } else {
                false
            }
        }
        _ => false,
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
    let hue: u32 = clean
        .bytes()
        .fold(210u32, |acc, b| (acc.wrapping_mul(31) + b as u32) % 360);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\"><rect width=\"32\" height=\"32\" rx=\"8\" fill=\"hsl({hue},48%,36%)\"/><text x=\"16\" y=\"21\" text-anchor=\"middle\" font-family=\"system-ui,sans-serif\" font-size=\"16\" font-weight=\"600\" fill=\"#fff\">{ch}</text></svg>"
    )
}

pub(crate) fn resolve_brex_scheme_asset(
    app: &AppState,
    uri: &str,
) -> Option<(Vec<u8>, String)> {
    let parsed = url::Url::parse(uri).ok()?;
    let path = parsed.path();
    match path {
        "/icon.png" => Some((SEARCH_ICON_PNG.to_vec(), "image/png".to_string())),
        "/favicon" => {
            let host = parsed
                .query_pairs()
                .find(|(k, _)| k == "host")
                .map(|(_, v)| v.into_owned())
                .unwrap_or_default();
            let dark = matches!(
                app.inner.read().unwrap().settings.look,
                AppearanceLook::Dark | AppearanceLook::System
            );
            if let Some(icon_bytes) = app.favicons.get_icon(&host, dark) {
                Some((icon_bytes, "image/png".to_string()))
            } else {
                Some((
                    fallback_monogram_svg(&host).into_bytes(),
                    "image/svg+xml; charset=utf-8".to_string(),
                ))
            }
        }
        other => {
            let target = if other == "/" || other.is_empty() {
                "/index.html"
            } else {
                other
            };
            let (b, m) = resolve_frontend_asset(target)
                .or_else(|| resolve_frontend_asset("/index.html"))?;
            Some((b.to_vec(), m.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fallback_monogram_svg;

    #[test]
    fn generates_valid_monogram_svg_for_linux_chrome() {
        let svg = fallback_monogram_svg("www.kernel.org");
        assert!(svg.contains("<svg"));
        assert!(svg.contains(">K</text>"));
    }
}
