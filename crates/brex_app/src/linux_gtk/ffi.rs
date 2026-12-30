//! Dynamic `dlopen` bindings for GTK3, GDK3, GdkPixbuf, GLib/GObject/GIO, WebKit2GTK, and JavaScriptCore.
//!
//! Loading libraries dynamically lets a single Linux binary support both WebKit2GTK 4.1
//! (Debian 12+, Ubuntu 24.04+, Fedora, Arch) and WebKit2GTK 4.0 (Ubuntu 20.04/22.04 LTS)
//! without compile-time `-dev` headers.

#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_int, c_uchar, c_uint, c_ulong, c_void, CStr, CString};
use std::ptr;

use anyhow::anyhow;

pub type gboolean = c_int;
pub type gpointer = *mut c_void;
pub type GType = usize;

pub const GFALSE: gboolean = 0;
pub const GTRUE: gboolean = 1;
pub const G_SOURCE_REMOVE: gboolean = 0;
pub const G_SOURCE_CONTINUE: gboolean = 1;

pub const GTK_WINDOW_TOPLEVEL: c_int = 0;
pub const WEBKIT_USER_CONTENT_INJECT_TOP_FRAME: c_int = 1;
pub const WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START: c_int = 0;
pub const WEBKIT_COOKIE_PERSISTENT_STORAGE_SQLITE: c_int = 1;

pub const WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION: c_int = 0;
pub const WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION: c_int = 1;
pub const WEBKIT_POLICY_DECISION_TYPE_RESPONSE: c_int = 2;

pub const WEBKIT_LOAD_STARTED: c_int = 0;
pub const WEBKIT_LOAD_REDIRECTED: c_int = 1;
pub const WEBKIT_LOAD_COMMITTED: c_int = 2;
pub const WEBKIT_LOAD_FINISHED: c_int = 3;

pub const GDK_SHIFT_MASK: u32 = 1 << 0;
pub const GDK_CONTROL_MASK: u32 = 1 << 2;
pub const GDK_MOD1_MASK: u32 = 1 << 3;
pub const GDK_KEY_PRESS_MASK: c_int = 1 << 10;

pub const GDK_KEY_TAB: u32 = 0xFF09;
pub const GDK_KEY_ESCAPE: u32 = 0xFF1B;
pub const GDK_KEY_LEFT: u32 = 0xFF51;
pub const GDK_KEY_RIGHT: u32 = 0xFF53;
pub const GDK_KEY_PAGE_UP: u32 = 0xFF55;
pub const GDK_KEY_PAGE_DOWN: u32 = 0xFF56;
pub const GDK_KEY_F11: u32 = 0xFFC8;
pub const GDK_KEY_F12: u32 = 0xFFC9;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GdkRGBA {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

#[repr(C)]
pub struct GError {
    pub domain: u32,
    pub code: c_int,
    pub message: *mut c_char,
}

#[repr(C)]
pub struct GdkEventKey {
    pub event_type: c_int,
    pub window: *mut c_void,
    pub send_event: i8,
    pub time: u32,
    pub state: u32,
    pub keyval: u32,
}

#[repr(C)]
pub struct GdkEventConfigure {
    pub event_type: c_int,
    pub window: *mut c_void,
    pub send_event: i8,
    pub x: c_int,
    pub y: c_int,
    pub width: c_int,
    pub height: c_int,
}

#[repr(C)]
pub struct GdkEventWindowState {
    pub event_type: c_int,
    pub window: *mut c_void,
    pub send_event: i8,
    pub changed_mask: c_uint,
    pub new_window_state: c_uint,
}

pub const GDK_WINDOW_STATE_MAXIMIZED: c_uint = 1 << 2;
pub const GDK_WINDOW_STATE_FULLSCREEN: c_uint = 1 << 4;

pub type GSourceFunc = unsafe extern "C" fn(gpointer) -> gboolean;
pub type GAsyncReadyCallback = unsafe extern "C" fn(gpointer, gpointer, gpointer);
pub type WebKitURISchemeRequestCallback = unsafe extern "C" fn(gpointer, gpointer);
pub type GDestroyNotify = unsafe extern "C" fn(gpointer);

unsafe fn load_lib(candidates: &[&str]) -> anyhow::Result<*mut c_void> {
    for name in candidates {
        let Ok(cstr) = CString::new(*name) else {
            continue;
        };
        let handle = libc::dlopen(cstr.as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL);
        if !handle.is_null() {
            return Ok(handle);
        }
    }
    Err(anyhow!("Could not load any of: {}", candidates.join(", ")))
}

unsafe fn sym<T: Copy>(lib: *mut c_void, name: &str) -> anyhow::Result<T> {
    let cstr = CString::new(name)?;
    let ptr = libc::dlsym(lib, cstr.as_ptr());
    if ptr.is_null() {
        return Err(anyhow!("Missing required symbol: {name}"));
    }
    Ok(std::mem::transmute_copy(&ptr))
}

unsafe fn opt_sym<T: Copy>(lib: *mut c_void, name: &str) -> Option<T> {
    let cstr = CString::new(name).ok()?;
    let ptr = libc::dlsym(lib, cstr.as_ptr());
    if ptr.is_null() {
        None
    } else {
        Some(std::mem::transmute_copy(&ptr))
    }
}

pub unsafe fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    }
}

pub struct GtkWebKitApi {
    // GLib / GObject / GIO
    pub g_idle_add: unsafe extern "C" fn(GSourceFunc, gpointer) -> c_uint,
    pub g_timeout_add: unsafe extern "C" fn(c_uint, GSourceFunc, gpointer) -> c_uint,
    pub g_signal_connect_data: unsafe extern "C" fn(
        gpointer,
        *const c_char,
        *const c_void,
        gpointer,
        Option<GDestroyNotify>,
        c_uint,
    ) -> c_ulong,
    pub g_object_ref: unsafe extern "C" fn(gpointer) -> gpointer,
    pub g_object_unref: unsafe extern "C" fn(gpointer),
    pub g_free: unsafe extern "C" fn(gpointer),
    pub g_error_free: unsafe extern "C" fn(*mut GError),
    pub g_bytes_new: unsafe extern "C" fn(*const c_void, usize) -> gpointer,
    pub g_bytes_unref: unsafe extern "C" fn(gpointer),
    pub g_memory_input_stream_new_from_bytes: unsafe extern "C" fn(gpointer) -> gpointer,

    // GdkPixbuf
    pub gdk_pixbuf_loader_new: unsafe extern "C" fn() -> gpointer,
    pub gdk_pixbuf_loader_write:
        unsafe extern "C" fn(gpointer, *const c_uchar, usize, *mut *mut GError) -> gboolean,
    pub gdk_pixbuf_loader_close: unsafe extern "C" fn(gpointer, *mut *mut GError) -> gboolean,
    pub gdk_pixbuf_loader_get_pixbuf: unsafe extern "C" fn(gpointer) -> gpointer,

    // GDK3
    pub gdk_display_get_default: unsafe extern "C" fn() -> gpointer,
    pub gdk_display_get_default_seat: Option<unsafe extern "C" fn(gpointer) -> gpointer>,
    pub gdk_seat_get_pointer: Option<unsafe extern "C" fn(gpointer) -> gpointer>,
    pub gdk_device_get_position:
        Option<unsafe extern "C" fn(gpointer, *mut gpointer, *mut c_int, *mut c_int)>,
    pub gdk_window_raise: Option<unsafe extern "C" fn(gpointer)>,
    pub gtk_widget_get_window: Option<unsafe extern "C" fn(gpointer) -> gpointer>,

    // GTK3
    pub gtk_init_check: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char) -> gboolean,
    pub gtk_main: unsafe extern "C" fn(),
    pub gtk_main_quit: unsafe extern "C" fn(),
    pub gtk_window_new: unsafe extern "C" fn(c_int) -> gpointer,
    pub gtk_window_set_title: unsafe extern "C" fn(gpointer, *const c_char),
    pub gtk_window_set_wmclass: Option<unsafe extern "C" fn(gpointer, *const c_char, *const c_char)>,
    pub gtk_window_set_default_size: unsafe extern "C" fn(gpointer, c_int, c_int),
    pub gtk_window_move: unsafe extern "C" fn(gpointer, c_int, c_int),
    pub gtk_window_resize: unsafe extern "C" fn(gpointer, c_int, c_int),
    pub gtk_window_get_position: unsafe extern "C" fn(gpointer, *mut c_int, *mut c_int),
    pub gtk_window_get_size: unsafe extern "C" fn(gpointer, *mut c_int, *mut c_int),
    pub gtk_window_is_maximized: unsafe extern "C" fn(gpointer) -> gboolean,
    pub gtk_window_maximize: unsafe extern "C" fn(gpointer),
    pub gtk_window_unmaximize: unsafe extern "C" fn(gpointer),
    pub gtk_window_iconify: unsafe extern "C" fn(gpointer),
    pub gtk_window_deiconify: unsafe extern "C" fn(gpointer),
    pub gtk_window_fullscreen: unsafe extern "C" fn(gpointer),
    pub gtk_window_unfullscreen: unsafe extern "C" fn(gpointer),
    pub gtk_window_present: unsafe extern "C" fn(gpointer),
    pub gtk_window_set_decorated: unsafe extern "C" fn(gpointer, gboolean),
    pub gtk_window_set_icon: unsafe extern "C" fn(gpointer, gpointer),
    pub gtk_window_begin_move_drag:
        unsafe extern "C" fn(gpointer, c_int, c_int, c_int, u32),
    pub gtk_window_begin_resize_drag:
        unsafe extern "C" fn(gpointer, c_int, c_int, c_int, c_int, u32),
    pub gtk_fixed_new: unsafe extern "C" fn() -> gpointer,
    pub gtk_fixed_put: unsafe extern "C" fn(gpointer, gpointer, c_int, c_int),
    pub gtk_fixed_move: unsafe extern "C" fn(gpointer, gpointer, c_int, c_int),
    pub gtk_container_add: unsafe extern "C" fn(gpointer, gpointer),
    pub gtk_container_remove: unsafe extern "C" fn(gpointer, gpointer),
    pub gtk_widget_show: unsafe extern "C" fn(gpointer),
    pub gtk_widget_show_all: unsafe extern "C" fn(gpointer),
    pub gtk_widget_hide: unsafe extern "C" fn(gpointer),
    pub gtk_widget_destroy: unsafe extern "C" fn(gpointer),
    pub gtk_widget_set_size_request: unsafe extern "C" fn(gpointer, c_int, c_int),
    pub gtk_widget_get_allocated_width: unsafe extern "C" fn(gpointer) -> c_int,
    pub gtk_widget_get_allocated_height: unsafe extern "C" fn(gpointer) -> c_int,
    pub gtk_widget_grab_focus: unsafe extern "C" fn(gpointer),
    pub gtk_widget_add_events: unsafe extern "C" fn(gpointer, c_int),

    // WebKit2GTK + JSC
    pub webkit_web_context_new: unsafe extern "C" fn() -> gpointer,
    pub webkit_web_context_new_ephemeral: unsafe extern "C" fn() -> gpointer,
    pub webkit_web_context_get_cookie_manager: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_web_context_get_security_manager: Option<unsafe extern "C" fn(gpointer) -> gpointer>,
    pub webkit_security_manager_register_uri_scheme_as_secure:
        Option<unsafe extern "C" fn(gpointer, *const c_char)>,
    pub webkit_security_manager_register_uri_scheme_as_cors_enabled:
        Option<unsafe extern "C" fn(gpointer, *const c_char)>,
    pub webkit_cookie_manager_set_persistent_storage:
        unsafe extern "C" fn(gpointer, *const c_char, c_int),
    pub webkit_web_context_register_uri_scheme: unsafe extern "C" fn(
        gpointer,
        *const c_char,
        WebKitURISchemeRequestCallback,
        gpointer,
        Option<GDestroyNotify>,
    ),
    pub webkit_uri_scheme_request_get_uri: unsafe extern "C" fn(gpointer) -> *const c_char,
    pub webkit_uri_scheme_request_finish:
        unsafe extern "C" fn(gpointer, gpointer, isize, *const c_char),
    pub webkit_web_view_new_with_context: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_web_view_get_user_content_manager: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_web_view_get_settings: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_user_content_manager_register_script_message_handler:
        unsafe extern "C" fn(gpointer, *const c_char) -> gboolean,
    pub webkit_user_content_manager_add_script: unsafe extern "C" fn(gpointer, gpointer),
    pub webkit_user_script_new:
        unsafe extern "C" fn(*const c_char, c_int, c_int, *const *const c_char, *const *const c_char) -> gpointer,
    pub webkit_user_script_unref: unsafe extern "C" fn(gpointer),

    pub webkit_settings_set_enable_javascript: unsafe extern "C" fn(gpointer, gboolean),
    pub webkit_settings_set_enable_developer_extras: unsafe extern "C" fn(gpointer, gboolean),
    pub webkit_settings_set_enable_smooth_scrolling: unsafe extern "C" fn(gpointer, gboolean),
    pub webkit_settings_set_enable_webgl: unsafe extern "C" fn(gpointer, gboolean),

    pub webkit_web_view_load_uri: unsafe extern "C" fn(gpointer, *const c_char),
    pub webkit_web_view_load_html: unsafe extern "C" fn(gpointer, *const c_char, *const c_char),
    pub webkit_web_view_reload: unsafe extern "C" fn(gpointer),
    pub webkit_web_view_reload_bypass_cache: unsafe extern "C" fn(gpointer),
    pub webkit_web_view_stop_loading: unsafe extern "C" fn(gpointer),
    pub webkit_web_view_go_back: unsafe extern "C" fn(gpointer),
    pub webkit_web_view_can_go_back: unsafe extern "C" fn(gpointer) -> gboolean,
    pub webkit_web_view_go_forward: unsafe extern "C" fn(gpointer),
    pub webkit_web_view_can_go_forward: unsafe extern "C" fn(gpointer) -> gboolean,
    pub webkit_web_view_get_uri: unsafe extern "C" fn(gpointer) -> *const c_char,
    pub webkit_web_view_get_title: unsafe extern "C" fn(gpointer) -> *const c_char,
    pub webkit_web_view_set_zoom_level: unsafe extern "C" fn(gpointer, f64),
    pub webkit_web_view_set_is_muted: Option<unsafe extern "C" fn(gpointer, gboolean)>,
    pub webkit_web_view_set_background_color: unsafe extern "C" fn(gpointer, *const GdkRGBA),
    pub webkit_web_view_get_inspector: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_web_inspector_show: unsafe extern "C" fn(gpointer),
    pub webkit_web_inspector_attach: Option<unsafe extern "C" fn(gpointer)>,
    pub webkit_web_inspector_detach: Option<unsafe extern "C" fn(gpointer)>,
    pub webkit_web_inspector_close: Option<unsafe extern "C" fn(gpointer)>,
    pub webkit_web_view_get_find_controller: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_find_controller_search: unsafe extern "C" fn(gpointer, *const c_char, u32, u32),
    pub webkit_find_controller_search_next: unsafe extern "C" fn(gpointer),
    pub webkit_find_controller_search_previous: unsafe extern "C" fn(gpointer),
    pub webkit_find_controller_search_finish: unsafe extern "C" fn(gpointer),

    pub webkit_web_view_evaluate_javascript: Option<
        unsafe extern "C" fn(
            gpointer,
            *const c_char,
            isize,
            *const c_char,
            *const c_char,
            gpointer,
            Option<GAsyncReadyCallback>,
            gpointer,
        ),
    >,
    pub webkit_web_view_evaluate_javascript_finish:
        Option<unsafe extern "C" fn(gpointer, gpointer, *mut *mut GError) -> gpointer>,
    pub webkit_web_view_run_javascript: Option<
        unsafe extern "C" fn(
            gpointer,
            *const c_char,
            gpointer,
            Option<GAsyncReadyCallback>,
            gpointer,
        ),
    >,
    pub webkit_web_view_run_javascript_finish:
        Option<unsafe extern "C" fn(gpointer, gpointer, *mut *mut GError) -> gpointer>,

    pub webkit_navigation_policy_decision_get_navigation_action:
        unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_navigation_action_get_request: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_uri_request_get_uri: unsafe extern "C" fn(gpointer) -> *const c_char,
    pub webkit_policy_decision_ignore: unsafe extern "C" fn(gpointer),
    pub webkit_permission_request_allow: unsafe extern "C" fn(gpointer),
    pub webkit_permission_request_deny: unsafe extern "C" fn(gpointer),

    pub webkit_download_get_request: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_download_set_destination: unsafe extern "C" fn(gpointer, *const c_char),
    pub webkit_download_cancel: Option<unsafe extern "C" fn(gpointer)>,
    pub webkit_download_get_destination: unsafe extern "C" fn(gpointer) -> *const c_char,
    pub webkit_download_get_received_data_length: unsafe extern "C" fn(gpointer) -> u64,
    pub webkit_download_get_response: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_uri_response_get_content_length: unsafe extern "C" fn(gpointer) -> u64,
    pub webkit_uri_response_get_suggested_filename: unsafe extern "C" fn(gpointer) -> *const c_char,

    pub webkit_javascript_result_get_js_value: unsafe extern "C" fn(gpointer) -> gpointer,
    pub webkit_javascript_result_unref: unsafe extern "C" fn(gpointer),
    pub jsc_value_to_string: unsafe extern "C" fn(gpointer) -> *mut c_char,
    pub jsc_value_is_null: Option<unsafe extern "C" fn(gpointer) -> gboolean>,
    pub jsc_value_is_undefined: Option<unsafe extern "C" fn(gpointer) -> gboolean>,
    pub jsc_value_is_string: Option<unsafe extern "C" fn(gpointer) -> gboolean>,
    pub jsc_value_to_json: Option<unsafe extern "C" fn(gpointer, c_uint) -> *mut c_char>,
}

impl GtkWebKitApi {
    pub fn load() -> anyhow::Result<Self> {
        unsafe {
            let glib = load_lib(&["libglib-2.0.so.0"])
                .map_err(|_| anyhow!("Missing GLib runtime (libglib-2.0.so.0). Install libglib2.0-0."))?;
            let gobject = load_lib(&["libgobject-2.0.so.0"])
                .map_err(|_| anyhow!("Missing GObject runtime (libgobject-2.0.so.0)."))?;
            let gio = load_lib(&["libgio-2.0.so.0"])
                .map_err(|_| anyhow!("Missing GIO runtime (libgio-2.0.so.0)."))?;
            let pixbuf = load_lib(&["libgdk_pixbuf-2.0.so.0"])
                .map_err(|_| anyhow!("Missing GdkPixbuf runtime (libgdk_pixbuf-2.0.so.0)."))?;
            let gdk = load_lib(&["libgdk-3.so.0"])
                .map_err(|_| anyhow!("Missing GDK 3 runtime (libgdk-3.so.0). Install libgtk-3-0."))?;
            let gtk = load_lib(&["libgtk-3.so.0"])
                .map_err(|_| anyhow!("Missing GTK 3 runtime (libgtk-3.so.0). Install libgtk-3-0."))?;

            let (webkit, jsc) = if let Ok(wk41) = load_lib(&["libwebkit2gtk-4.1.so.0"]) {
                let jsc41 = load_lib(&["libjavascriptcoregtk-4.1.so.0"]).unwrap_or(wk41);
                (wk41, jsc41)
            } else {
                let wk40 = load_lib(&["libwebkit2gtk-4.0.so.37"]).map_err(|_| {
                    anyhow!(
                        "Missing WebKitGTK runtime (libwebkit2gtk-4.1.so.0 or libwebkit2gtk-4.0.so.37).\n\
                         Debian/Ubuntu: sudo apt install libgtk-3-0 libwebkit2gtk-4.1-0\n\
                         Fedora: sudo dnf install gtk3 webkit2gtk4.1\n\
                         Arch: sudo pacman -S gtk3 webkit2gtk-4.1"
                    )
                })?;
                let jsc40 = load_lib(&["libjavascriptcoregtk-4.0.so.18"]).unwrap_or(wk40);
                (wk40, jsc40)
            };

            Ok(Self {
                g_idle_add: sym(glib, "g_idle_add")?,
                g_timeout_add: sym(glib, "g_timeout_add")?,
                g_signal_connect_data: sym(gobject, "g_signal_connect_data")?,
                g_object_ref: sym(gobject, "g_object_ref")?,
                g_object_unref: sym(gobject, "g_object_unref")?,
                g_free: sym(glib, "g_free")?,
                g_error_free: sym(glib, "g_error_free")?,
                g_bytes_new: sym(glib, "g_bytes_new")?,
                g_bytes_unref: sym(glib, "g_bytes_unref")?,
                g_memory_input_stream_new_from_bytes: sym(
                    gio,
                    "g_memory_input_stream_new_from_bytes",
                )?,

                gdk_pixbuf_loader_new: sym(pixbuf, "gdk_pixbuf_loader_new")?,
                gdk_pixbuf_loader_write: sym(pixbuf, "gdk_pixbuf_loader_write")?,
                gdk_pixbuf_loader_close: sym(pixbuf, "gdk_pixbuf_loader_close")?,
                gdk_pixbuf_loader_get_pixbuf: sym(pixbuf, "gdk_pixbuf_loader_get_pixbuf")?,

                gdk_display_get_default: sym(gdk, "gdk_display_get_default")?,
                gdk_display_get_default_seat: opt_sym(gdk, "gdk_display_get_default_seat"),
                gdk_seat_get_pointer: opt_sym(gdk, "gdk_seat_get_pointer"),
                gdk_device_get_position: opt_sym(gdk, "gdk_device_get_position"),
                gdk_window_raise: opt_sym(gdk, "gdk_window_raise"),
                gtk_widget_get_window: opt_sym(gtk, "gtk_widget_get_window"),

                gtk_init_check: sym(gtk, "gtk_init_check")?,
                gtk_main: sym(gtk, "gtk_main")?,
                gtk_main_quit: sym(gtk, "gtk_main_quit")?,
                gtk_window_new: sym(gtk, "gtk_window_new")?,
                gtk_window_set_title: sym(gtk, "gtk_window_set_title")?,
                gtk_window_set_wmclass: opt_sym(gtk, "gtk_window_set_wmclass"),
                gtk_window_set_default_size: sym(gtk, "gtk_window_set_default_size")?,
                gtk_window_move: sym(gtk, "gtk_window_move")?,
                gtk_window_resize: sym(gtk, "gtk_window_resize")?,
                gtk_window_get_position: sym(gtk, "gtk_window_get_position")?,
                gtk_window_get_size: sym(gtk, "gtk_window_get_size")?,
                gtk_window_is_maximized: sym(gtk, "gtk_window_is_maximized")?,
                gtk_window_maximize: sym(gtk, "gtk_window_maximize")?,
                gtk_window_unmaximize: sym(gtk, "gtk_window_unmaximize")?,
                gtk_window_iconify: sym(gtk, "gtk_window_iconify")?,
                gtk_window_deiconify: sym(gtk, "gtk_window_deiconify")?,
                gtk_window_fullscreen: sym(gtk, "gtk_window_fullscreen")?,
                gtk_window_unfullscreen: sym(gtk, "gtk_window_unfullscreen")?,
                gtk_window_present: sym(gtk, "gtk_window_present")?,
                gtk_window_set_decorated: sym(gtk, "gtk_window_set_decorated")?,
                gtk_window_set_icon: sym(gtk, "gtk_window_set_icon")?,
                gtk_window_begin_move_drag: sym(gtk, "gtk_window_begin_move_drag")?,
                gtk_window_begin_resize_drag: sym(gtk, "gtk_window_begin_resize_drag")?,
                gtk_fixed_new: sym(gtk, "gtk_fixed_new")?,
                gtk_fixed_put: sym(gtk, "gtk_fixed_put")?,
                gtk_fixed_move: sym(gtk, "gtk_fixed_move")?,
                gtk_container_add: sym(gtk, "gtk_container_add")?,
                gtk_container_remove: sym(gtk, "gtk_container_remove")?,
                gtk_widget_show: sym(gtk, "gtk_widget_show")?,
                gtk_widget_show_all: sym(gtk, "gtk_widget_show_all")?,
                gtk_widget_hide: sym(gtk, "gtk_widget_hide")?,
                gtk_widget_destroy: sym(gtk, "gtk_widget_destroy")?,
                gtk_widget_set_size_request: sym(gtk, "gtk_widget_set_size_request")?,
                gtk_widget_get_allocated_width: sym(gtk, "gtk_widget_get_allocated_width")?,
                gtk_widget_get_allocated_height: sym(gtk, "gtk_widget_get_allocated_height")?,
                gtk_widget_grab_focus: sym(gtk, "gtk_widget_grab_focus")?,
                gtk_widget_add_events: sym(gtk, "gtk_widget_add_events")?,

                webkit_web_context_new: sym(webkit, "webkit_web_context_new")?,
                webkit_web_context_new_ephemeral: sym(webkit, "webkit_web_context_new_ephemeral")?,
                webkit_web_context_get_cookie_manager: sym(
                    webkit,
                    "webkit_web_context_get_cookie_manager",
                )?,
                webkit_web_context_get_security_manager: opt_sym(
                    webkit,
                    "webkit_web_context_get_security_manager",
                ),
                webkit_security_manager_register_uri_scheme_as_secure: opt_sym(
                    webkit,
                    "webkit_security_manager_register_uri_scheme_as_secure",
                ),
                webkit_security_manager_register_uri_scheme_as_cors_enabled: opt_sym(
                    webkit,
                    "webkit_security_manager_register_uri_scheme_as_cors_enabled",
                ),
                webkit_cookie_manager_set_persistent_storage: sym(
                    webkit,
                    "webkit_cookie_manager_set_persistent_storage",
                )?,
                webkit_web_context_register_uri_scheme: sym(
                    webkit,
                    "webkit_web_context_register_uri_scheme",
                )?,
                webkit_uri_scheme_request_get_uri: sym(
                    webkit,
                    "webkit_uri_scheme_request_get_uri",
                )?,
                webkit_uri_scheme_request_finish: sym(
                    webkit,
                    "webkit_uri_scheme_request_finish",
                )?,
                webkit_web_view_new_with_context: sym(
                    webkit,
                    "webkit_web_view_new_with_context",
                )?,
                webkit_web_view_get_user_content_manager: sym(
                    webkit,
                    "webkit_web_view_get_user_content_manager",
                )?,
                webkit_web_view_get_settings: sym(webkit, "webkit_web_view_get_settings")?,
                webkit_user_content_manager_register_script_message_handler: sym(
                    webkit,
                    "webkit_user_content_manager_register_script_message_handler",
                )?,
                webkit_user_content_manager_add_script: sym(
                    webkit,
                    "webkit_user_content_manager_add_script",
                )?,
                webkit_user_script_new: sym(webkit, "webkit_user_script_new")?,
                webkit_user_script_unref: sym(webkit, "webkit_user_script_unref")?,

                webkit_settings_set_enable_javascript: sym(
                    webkit,
                    "webkit_settings_set_enable_javascript",
                )?,
                webkit_settings_set_enable_developer_extras: sym(
                    webkit,
                    "webkit_settings_set_enable_developer_extras",
                )?,
                webkit_settings_set_enable_smooth_scrolling: sym(
                    webkit,
                    "webkit_settings_set_enable_smooth_scrolling",
                )?,
                webkit_settings_set_enable_webgl: sym(webkit, "webkit_settings_set_enable_webgl")?,

                webkit_web_view_load_uri: sym(webkit, "webkit_web_view_load_uri")?,
                webkit_web_view_load_html: sym(webkit, "webkit_web_view_load_html")?,
                webkit_web_view_reload: sym(webkit, "webkit_web_view_reload")?,
                webkit_web_view_reload_bypass_cache: sym(
                    webkit,
                    "webkit_web_view_reload_bypass_cache",
                )?,
                webkit_web_view_stop_loading: sym(webkit, "webkit_web_view_stop_loading")?,
                webkit_web_view_go_back: sym(webkit, "webkit_web_view_go_back")?,
                webkit_web_view_can_go_back: sym(webkit, "webkit_web_view_can_go_back")?,
                webkit_web_view_go_forward: sym(webkit, "webkit_web_view_go_forward")?,
                webkit_web_view_can_go_forward: sym(webkit, "webkit_web_view_can_go_forward")?,
                webkit_web_view_get_uri: sym(webkit, "webkit_web_view_get_uri")?,
                webkit_web_view_get_title: sym(webkit, "webkit_web_view_get_title")?,
                webkit_web_view_set_zoom_level: sym(webkit, "webkit_web_view_set_zoom_level")?,
                webkit_web_view_set_is_muted: opt_sym(webkit, "webkit_web_view_set_is_muted"),
                webkit_web_view_set_background_color: sym(
                    webkit,
                    "webkit_web_view_set_background_color",
                )?,
                webkit_web_view_get_inspector: sym(webkit, "webkit_web_view_get_inspector")?,
                webkit_web_inspector_show: sym(webkit, "webkit_web_inspector_show")?,
                webkit_web_inspector_attach: opt_sym(webkit, "webkit_web_inspector_attach"),
                webkit_web_inspector_detach: opt_sym(webkit, "webkit_web_inspector_detach"),
                webkit_web_inspector_close: opt_sym(webkit, "webkit_web_inspector_close"),
                webkit_web_view_get_find_controller: sym(
                    webkit,
                    "webkit_web_view_get_find_controller",
                )?,
                webkit_find_controller_search: sym(webkit, "webkit_find_controller_search")?,
                webkit_find_controller_search_next: sym(
                    webkit,
                    "webkit_find_controller_search_next",
                )?,
                webkit_find_controller_search_previous: sym(
                    webkit,
                    "webkit_find_controller_search_previous",
                )?,
                webkit_find_controller_search_finish: sym(
                    webkit,
                    "webkit_find_controller_search_finish",
                )?,

                webkit_web_view_evaluate_javascript: opt_sym(
                    webkit,
                    "webkit_web_view_evaluate_javascript",
                ),
                webkit_web_view_evaluate_javascript_finish: opt_sym(
                    webkit,
                    "webkit_web_view_evaluate_javascript_finish",
                ),
                webkit_web_view_run_javascript: opt_sym(webkit, "webkit_web_view_run_javascript"),
                webkit_web_view_run_javascript_finish: opt_sym(
                    webkit,
                    "webkit_web_view_run_javascript_finish",
                ),

                webkit_navigation_policy_decision_get_navigation_action: sym(
                    webkit,
                    "webkit_navigation_policy_decision_get_navigation_action",
                )?,
                webkit_navigation_action_get_request: sym(
                    webkit,
                    "webkit_navigation_action_get_request",
                )?,
                webkit_uri_request_get_uri: sym(webkit, "webkit_uri_request_get_uri")?,
                webkit_policy_decision_ignore: sym(webkit, "webkit_policy_decision_ignore")?,
                webkit_permission_request_allow: sym(webkit, "webkit_permission_request_allow")?,
                webkit_permission_request_deny: sym(webkit, "webkit_permission_request_deny")?,

                webkit_download_get_request: sym(webkit, "webkit_download_get_request")?,
                webkit_download_set_destination: sym(webkit, "webkit_download_set_destination")?,
                webkit_download_cancel: opt_sym(webkit, "webkit_download_cancel"),
                webkit_download_get_destination: sym(webkit, "webkit_download_get_destination")?,
                webkit_download_get_received_data_length: sym(
                    webkit,
                    "webkit_download_get_received_data_length",
                )?,
                webkit_download_get_response: sym(webkit, "webkit_download_get_response")?,
                webkit_uri_response_get_content_length: sym(
                    webkit,
                    "webkit_uri_response_get_content_length",
                )?,
                webkit_uri_response_get_suggested_filename: sym(
                    webkit,
                    "webkit_uri_response_get_suggested_filename",
                )?,

                webkit_javascript_result_get_js_value: sym(
                    webkit,
                    "webkit_javascript_result_get_js_value",
                )?,
                webkit_javascript_result_unref: sym(webkit, "webkit_javascript_result_unref")?,
                jsc_value_to_string: sym(jsc, "jsc_value_to_string")?,
                jsc_value_is_null: opt_sym(jsc, "jsc_value_is_null"),
                jsc_value_is_undefined: opt_sym(jsc, "jsc_value_is_undefined"),
                jsc_value_is_string: opt_sym(jsc, "jsc_value_is_string"),
                jsc_value_to_json: opt_sym(jsc, "jsc_value_to_json"),
            })
        }
    }

    pub unsafe fn connect_signal(
        &self,
        instance: gpointer,
        signal: &str,
        handler: *const c_void,
        user_data: gpointer,
    ) {
        if let Ok(sig) = CString::new(signal) {
            (self.g_signal_connect_data)(instance, sig.as_ptr(), handler, user_data, None, 0);
        }
    }

    pub unsafe fn connect_signal_owned<T>(
        &self,
        instance: gpointer,
        signal: &str,
        handler: *const c_void,
        data: Box<T>,
    ) {
        unsafe extern "C" fn drop_boxed<T>(ptr: gpointer) {
            if !ptr.is_null() {
                drop(Box::from_raw(ptr as *mut T));
            }
        }
        if let Ok(sig) = CString::new(signal) {
            let raw = Box::into_raw(data) as gpointer;
            (self.g_signal_connect_data)(
                instance,
                sig.as_ptr(),
                handler,
                raw,
                Some(drop_boxed::<T>),
                0,
            );
        }
    }

    pub unsafe fn eval_js(
        &self,
        webview: gpointer,
        script: &str,
        callback: Option<Box<dyn FnOnce(Option<String>)>>,
    ) {
        if webview.is_null() {
            if let Some(cb) = callback {
                cb(None);
            }
            return;
        }
        let Ok(c_script) = CString::new(script) else {
            if let Some(cb) = callback {
                cb(None);
            }
            return;
        };

        struct EvalCtx {
            api: *const GtkWebKitApi,
            cb: Option<Box<dyn FnOnce(Option<String>)>>,
            use_evaluate: bool,
        }

        unsafe extern "C" fn on_eval_done(source: gpointer, res: gpointer, user_data: gpointer) {
            let mut ctx = Box::from_raw(user_data as *mut EvalCtx);
            let api = &*ctx.api;
            let mut value_out = None;
            let mut err: *mut GError = ptr::null_mut();

            if ctx.use_evaluate {
                if let Some(finish) = api.webkit_web_view_evaluate_javascript_finish {
                    let jsc_val = finish(source, res, &mut err);
                    if !jsc_val.is_null() {
                        value_out = jsc_value_to_option_string(api, jsc_val);
                        (api.g_object_unref)(jsc_val);
                    }
                }
            } else if let Some(finish) = api.webkit_web_view_run_javascript_finish {
                let js_res = finish(source, res, &mut err);
                if !js_res.is_null() {
                    let jsc_val = (api.webkit_javascript_result_get_js_value)(js_res);
                    if !jsc_val.is_null() {
                        value_out = jsc_value_to_option_string(api, jsc_val);
                    }
                    (api.webkit_javascript_result_unref)(js_res);
                }
            }

            if !err.is_null() {
                (api.g_error_free)(err);
            }
            if let Some(cb) = ctx.cb.take() {
                cb(value_out);
            }
        }

        if let (Some(eval_fn), Some(_)) = (
            self.webkit_web_view_evaluate_javascript,
            self.webkit_web_view_evaluate_javascript_finish,
        ) {
            let user_data = if callback.is_some() {
                Box::into_raw(Box::new(EvalCtx {
                    api: self as *const GtkWebKitApi,
                    cb: callback,
                    use_evaluate: true,
                })) as gpointer
            } else {
                ptr::null_mut()
            };
            eval_fn(
                webview,
                c_script.as_ptr(),
                -1,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                if user_data.is_null() {
                    None
                } else {
                    Some(on_eval_done)
                },
                user_data,
            );
            return;
        }

        if let (Some(run_fn), Some(_)) = (
            self.webkit_web_view_run_javascript,
            self.webkit_web_view_run_javascript_finish,
        ) {
            let user_data = if callback.is_some() {
                Box::into_raw(Box::new(EvalCtx {
                    api: self as *const GtkWebKitApi,
                    cb: callback,
                    use_evaluate: false,
                })) as gpointer
            } else {
                ptr::null_mut()
            };
            run_fn(
                webview,
                c_script.as_ptr(),
                ptr::null_mut(),
                if user_data.is_null() {
                    None
                } else {
                    Some(on_eval_done)
                },
                user_data,
            );
            return;
        }

        if let Some(cb) = callback {
            cb(None);
        }
    }
}

pub unsafe fn jsc_value_to_option_string(api: &GtkWebKitApi, jsc_val: gpointer) -> Option<String> {
    if jsc_val.is_null() {
        return None;
    }
    if api.jsc_value_is_null.map(|f| f(jsc_val) != GFALSE).unwrap_or(false)
        || api
            .jsc_value_is_undefined
            .map(|f| f(jsc_val) != GFALSE)
            .unwrap_or(false)
    {
        return None;
    }
    let is_str = api
        .jsc_value_is_string
        .map(|f| f(jsc_val) != GFALSE)
        .unwrap_or(true);
    let s_ptr = if !is_str {
        if let Some(to_json) = api.jsc_value_to_json {
            to_json(jsc_val, 0)
        } else {
            (api.jsc_value_to_string)(jsc_val)
        }
    } else {
        (api.jsc_value_to_string)(jsc_val)
    };
    if s_ptr.is_null() {
        return None;
    }
    let out = cstr_to_string(s_ptr);
    (api.g_free)(s_ptr as gpointer);
    Some(out)
}
