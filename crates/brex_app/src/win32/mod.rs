use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};

use brex_core::models::{AppearanceLook, GlassStyle};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_SYSTEMBACKDROP_TYPE,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, FillRect, GetMonitorInfoW, MonitorFromPoint, MonitorFromRect,
    MonitorFromWindow, RedrawWindow, ScreenToClient, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME,
    RDW_INVALIDATE, RDW_UPDATENOW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation, SetProcessWorkingSetSize,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, IsIconic, IsZoomed,
    KillTimer, LoadCursorW, LoadIconW, LoadImageW, PostMessageW, PostQuitMessage, RegisterClassExW,
    SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
    ShowWindow,
    TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT, GWLP_USERDATA, GWL_STYLE, HICON, HTBOTTOM,
    HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT, HWND_NOTOPMOST, HWND_TOP,
    HWND_TOPMOST, HTTOP, HTTOPLEFT, HTTOPRIGHT, ICON_BIG, ICON_SMALL, IDC_ARROW, IMAGE_ICON,
    LR_DEFAULTCOLOR, MINMAXINFO, MSG, NCCALCSIZE_PARAMS, SC_MAXIMIZE, SC_RESTORE, SM_CXFRAME,
    SM_CXICON, SM_CXPADDEDBORDER, SM_CXSMICON, SM_CXVIRTUALSCREEN, SM_CYFRAME, SM_CYICON,
    SM_CYSMICON, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_MAXIMIZE,
    SW_RESTORE, SW_SHOW, WINDOWPLACEMENT, WINDOW_EX_STYLE, WM_ACTIVATE, WM_APP, WM_CLOSE,
    WM_CREATE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_MOVE,
    WM_NCCALCSIZE, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_SETICON, WM_SIZE, WM_SYSCOMMAND, WM_TIMER,
    WNDCLASSEXW, WPF_RESTORETOMAXIMIZED, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_OVERLAPPEDWINDOW, WS_POPUP,
};

pub const WM_APP_WAKE: u32 = WM_APP + 10;
pub const WM_APP_CLOSE_SELF: u32 = WM_APP + 11;
pub const TIMER_LIFECYCLE: usize = 1001;
pub const TIMER_CEF_PUMP: usize = 1002;
pub const TIMER_RESTORE_PHASE1: usize = 1003;
pub const TIMER_RESTORE_PHASE2: usize = 1004;
pub const TIMER_RESTORE_PHASE3: usize = 1005;

static CLASS_REG_MAIN: OnceLock<()> = OnceLock::new();
static CLASS_REG_POPUP: OnceLock<()> = OnceLock::new();
static DWM_DARK_CACHE: OnceLock<Mutex<HashMap<isize, i32>>> = OnceLock::new();

pub fn enable_per_monitor_v2_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub type EventHandler = Arc<dyn Fn(WindowEvent)>;

#[derive(Debug, Clone)]
pub enum WindowEvent {
    Resized { width: i32, height: i32, maximized: bool },
    Moved,
    Minimized,
    Restored { width: i32, height: i32, maximized: bool },
    RestoreSettle { phase: u8 },
    Wake,
    CefPumpTick,
    LifecycleTick,
    Closing,
    PopupResized { hwnd: isize, width: i32, height: i32 },
    PopupClosed { hwnd: isize },
}

pub fn schedule_restore_settle(hwnd: HWND) {
    if !hwnd.0.is_null() {
        unsafe {
            let _ = SetTimer(Some(hwnd), TIMER_RESTORE_PHASE1, 70, None);
            let _ = SetTimer(Some(hwnd), TIMER_RESTORE_PHASE2, 180, None);
            let _ = SetTimer(Some(hwnd), TIMER_RESTORE_PHASE3, 340, None);
        }
    }
}

struct WindowUserData {
    handler: EventHandler,
    is_popup: bool,
    cef_pump: bool,
    borderless_frame: bool,
    is_fullscreen: bool,
    is_minimized: bool,
    needs_activate_settle: bool,
    saved_placement: WINDOWPLACEMENT,
    saved_style: u32,
}

/// Toggles Windows 11 Efficiency Mode (EcoQoS) on the current process and trims
/// idle pageable working set pages when the main browser window minimizes.
pub fn set_process_efficiency_mode(enable: bool) {
    unsafe {
        let proc_handle = GetCurrentProcess();
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if enable {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        let _ = SetProcessInformation(
            proc_handle,
            ProcessPowerThrottling,
            &state as *const PROCESS_POWER_THROTTLING_STATE as *const c_void,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        if enable {
            let _ = SetProcessWorkingSetSize(proc_handle, usize::MAX, usize::MAX);
        }
    }
}

fn load_app_icon(res_mod: HINSTANCE, fallback_mod: HINSTANCE, small: bool) -> HICON {
    let (cx_metric, cy_metric) = if small {
        (SM_CXSMICON, SM_CYSMICON)
    } else {
        (SM_CXICON, SM_CYICON)
    };
    unsafe {
        let cx = GetSystemMetrics(cx_metric).max(if small { 16 } else { 32 });
        let cy = GetSystemMetrics(cy_metric).max(if small { 16 } else { 32 });
        for module in [res_mod, fallback_mod] {
            if let Ok(handle) = LoadImageW(
                Some(module),
                PCWSTR(1 as *const u16),
                IMAGE_ICON,
                cx,
                cy,
                LR_DEFAULTCOLOR,
            ) {
                if !handle.0.is_null() {
                    return HICON(handle.0);
                }
            }
        }
        LoadIconW(Some(res_mod), PCWSTR(1 as *const u16))
            .or_else(|_| LoadIconW(Some(fallback_mod), PCWSTR(1 as *const u16)))
            .unwrap_or_default()
    }
}

fn apply_window_icons(hwnd: HWND, big_icon: HICON, small_icon: HICON) {
    unsafe {
        if !big_icon.0.is_null() {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(big_icon.0 as isize)),
            );
        }
        if !small_icon.0.is_null() {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(small_icon.0 as isize)),
            );
        }
    }
}

pub fn force_redraw_tree(hwnd: HWND) {
    if !hwnd.0.is_null() {
        unsafe {
            let _ = RedrawWindow(
                Some(hwnd),
                None,
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        }
    }
}

pub fn create_main_window(
    title: &str,
    saved_rect: Option<(i32, i32, i32, i32, bool)>,
    handler: EventHandler,
) -> anyhow::Result<HWND> {
    create_main_window_with_options(title, saved_rect, true, handler)
}

pub fn create_main_window_with_options(
    title: &str,
    saved_rect: Option<(i32, i32, i32, i32, bool)>,
    cef_pump: bool,
    handler: EventHandler,
) -> anyhow::Result<HWND> {
    let hinstance = unsafe { GetModuleHandleW(None)? };
    let hinst: HINSTANCE = hinstance.into();
    let res_module: HINSTANCE = unsafe {
        GetModuleHandleW(w!("BrexzenSearch.dll"))
            .map(|m| m.into())
            .unwrap_or(hinst)
    };
    let big_icon = load_app_icon(res_module, hinst, false);
    let small_icon = load_app_icon(res_module, hinst, true);

    CLASS_REG_MAIN.get_or_init(|| unsafe {
        let bg = CreateSolidBrush(COLORREF(0x00171110));
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(main_wnd_proc),
            hInstance: hinst,
            hIcon: big_icon,
            hIconSm: small_icon,
            hCursor: cursor,
            hbrBackground: bg,
            lpszClassName: w!("BrexzenSearch.MainWindow"),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    });

    let (x, y, w, h, start_max) = clamp_window_rect(saved_rect.unwrap_or((CW_USEDEFAULT, CW_USEDEFAULT, 1320, 860, false)));
    let w_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();

    let mut ud = Box::new(WindowUserData {
        handler,
        is_popup: false,
        cef_pump,
        borderless_frame: true,
        is_fullscreen: false,
        is_minimized: false,
        needs_activate_settle: false,
        saved_placement: WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        },
        saved_style: 0,
    });
    let ud_ptr = &mut *ud as *mut WindowUserData as *mut c_void;

    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BrexzenSearch.MainWindow"),
            PCWSTR(w_title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(hinst),
            Some(ud_ptr),
        )?
    };
    std::mem::forget(ud);
    apply_window_icons(hwnd, big_icon, small_icon);

    unsafe {
        let _ = SetTimer(Some(hwnd), TIMER_LIFECYCLE, 60_000, None);
        if cef_pump {
            let _ = SetTimer(Some(hwnd), TIMER_CEF_PUMP, 20, None);
        }
        let _ = ShowWindow(hwnd, if start_max { SW_MAXIMIZE } else { SW_SHOW });
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        );
    }
    Ok(hwnd)
}

pub fn create_popup_window(
    title: &str,
    width: i32,
    height: i32,
    topmost: bool,
    borderless: bool,
    tool_window: bool,
    handler: EventHandler,
) -> anyhow::Result<HWND> {
    let hinstance = unsafe { GetModuleHandleW(None)? };
    let hinst: HINSTANCE = hinstance.into();
    let res_module: HINSTANCE = unsafe {
        GetModuleHandleW(w!("BrexzenSearch.dll"))
            .map(|m| m.into())
            .unwrap_or(hinst)
    };
    let big_icon = load_app_icon(res_module, hinst, false);
    let small_icon = load_app_icon(res_module, hinst, true);

    CLASS_REG_POPUP.get_or_init(|| unsafe {
        let bg = CreateSolidBrush(COLORREF(0x00171110));
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(main_wnd_proc),
            hInstance: hinst,
            hIcon: big_icon,
            hIconSm: small_icon,
            hCursor: cursor,
            hbrBackground: bg,
            lpszClassName: w!("BrexzenSearch.PopupWindow"),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    });

    let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
    let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(1280);
    let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }.max(720);
    let px = vx + (vw - width) / 2;
    let py = vy + (vh - height) / 2;

    let mut ex_style = WINDOW_EX_STYLE(0);
    if topmost {
        ex_style |= WS_EX_TOPMOST;
    }
    if tool_window {
        ex_style |= WS_EX_TOOLWINDOW;
    }
    let style = if borderless {
        WS_POPUP | WS_CLIPCHILDREN
    } else {
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN
    };

    let mut ud = Box::new(WindowUserData {
        handler,
        is_popup: true,
        cef_pump: false,
        borderless_frame: borderless,
        is_fullscreen: false,
        is_minimized: false,
        needs_activate_settle: false,
        saved_placement: WINDOWPLACEMENT::default(),
        saved_style: 0,
    });
    let ud_ptr = &mut *ud as *mut WindowUserData as *mut c_void;
    let w_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            w!("BrexzenSearch.PopupWindow"),
            PCWSTR(w_title.as_ptr()),
            style,
            px,
            py,
            width,
            height,
            None,
            None,
            Some(hinst),
            Some(ud_ptr),
        )?
    };
    std::mem::forget(ud);
    apply_window_icons(hwnd, big_icon, small_icon);

    apply_dwm_appearance(hwnd, AppearanceLook::System, true, GlassStyle::Frosted);
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(hwnd)
}

/// Styles and positions an owned/popup DevTools HWND to match the main Brexzen window theme and icon.
pub fn style_devtools_popup(hwnd: HWND, main_hwnd: HWND, look: AppearanceLook) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let _ = SetWindowTextW(hwnd, w!("Brexzen Search DevTools"));
    }
    let hinstance = unsafe { GetModuleHandleW(None) }.ok();
    if let Some(hinst_mod) = hinstance {
        let hinst: HINSTANCE = hinst_mod.into();
        let res_mod: HINSTANCE = unsafe {
            GetModuleHandleW(w!("BrexzenSearch.dll"))
                .map(|m| m.into())
                .unwrap_or(hinst)
        };
        let big_icon = load_app_icon(res_mod, hinst, false);
        let small_icon = load_app_icon(res_mod, hinst, true);
        apply_window_icons(hwnd, big_icon, small_icon);
    }

    let dark: i32 = i32::from(brex_win::system::is_look_dark(look));
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
        let corner = DWM_WINDOW_CORNER_PREFERENCE(2); // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const DWM_WINDOW_CORNER_PREFERENCE as *const c_void,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );

        let mon = if !main_hwnd.0.is_null() {
            MonitorFromWindow(main_hwnd, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY)
        };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let work = mi.rcWork;
            let work_w = (work.right - work.left).max(640);
            let work_h = (work.bottom - work.top).max(480);
            let mut mr = RECT::default();
            let has_main = !main_hwnd.0.is_null() && GetWindowRect(main_hwnd, &mut mr).is_ok();
            let (base_r, base_t, base_w, base_h) = if has_main {
                (mr.right, mr.top, (mr.right - mr.left).max(960), (mr.bottom - mr.top).max(640))
            } else {
                (work.right, work.top, work_w, work_h)
            };
            let dw = (base_w / 2).clamp(620, (work_w - 48).min(960));
            let dh = (base_h - 80).clamp(520, (work_h - 48).min(960));
            let dx = (base_r - dw - 24).clamp(work.left + 16, (work.right - dw).max(work.left));
            let dy = (base_t + 52).clamp(work.top + 16, (work.bottom - dh).max(work.top));
            let _ = SetWindowPos(
                hwnd,
                None,
                dx,
                dy,
                dw,
                dh,
                SWP_NOZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

pub fn apply_dwm_appearance(
    hwnd: HWND,
    look: AppearanceLook,
    _glass_enabled: bool,
    _glass_style: GlassStyle,
) {
    let dark: i32 = i32::from(brex_win::system::is_look_dark(look));
    let cache = DWM_DARK_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    {
        let mut map = cache.lock().unwrap();
        if map.get(&(hwnd.0 as isize)) == Some(&dark) {
            return;
        }
        map.insert(hwnd.0 as isize, dark);
    }

    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );

        let corner = DWM_WINDOW_CORNER_PREFERENCE(2); // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const DWM_WINDOW_CORNER_PREFERENCE as *const c_void,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );

        // Keep OS backdrop as DWMSBT_NONE so Win11 Acrylic/Mica never punches through Chromium's DComp child visual on restore.
        let backdrop = DWM_SYSTEMBACKDROP_TYPE(1);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const DWM_SYSTEMBACKDROP_TYPE as *const c_void,
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );

        let margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 1,
            cyBottomHeight: 0,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

pub fn toggle_fullscreen(hwnd: HWND) -> bool {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowUserData;
        if ptr.is_null() {
            return false;
        }
        let ud = &mut *ptr;
        if !ud.is_fullscreen {
            ud.saved_style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            ud.saved_placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            let _ = GetWindowPlacement(hwnd, &mut ud.saved_placement);
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                SetWindowLongPtrW(
                    hwnd,
                    GWL_STYLE,
                    (ud.saved_style & !(WS_OVERLAPPEDWINDOW.0)) as isize,
                );
                let r = mi.rcMonitor;
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE,
                );
                ud.is_fullscreen = true;
            }
        } else {
            SetWindowLongPtrW(hwnd, GWL_STYLE, ud.saved_style as isize);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_NOTOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED,
            );
            let _ = ShowWindow(hwnd, SW_RESTORE);
            ud.is_fullscreen = false;
        }
        ud.is_fullscreen
    }
}

pub fn drag_move_window(hwnd: HWND) {
    unsafe {
        let _ = ReleaseCapture();
        let _ = SendMessageW(hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
    }
}

pub fn drag_resize_window(hwnd: HWND, hit_test: isize) {
    unsafe {
        let _ = ReleaseCapture();
        let _ = SendMessageW(hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(hit_test as usize)), Some(LPARAM(0)));
    }
}

pub fn wake_window(hwnd: HWND) {
    if !hwnd.0.is_null() {
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_APP_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn get_client_size(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    ((r.right - r.left).max(1), (r.bottom - r.top).max(1))
}

pub fn is_window_zoomed(hwnd: HWND) -> bool {
    unsafe { IsZoomed(hwnd).as_bool() }
}

fn primary_centered_rect(pref_w: i32, pref_h: i32, max: bool) -> (i32, i32, i32, i32, bool) {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let work = mi.rcWork;
            let work_w = (work.right - work.left).max(640);
            let work_h = (work.bottom - work.top).max(480);
            let w = pref_w.clamp(480, work_w);
            let h = pref_h.clamp(320, work_h);
            let x = work.left + ((work_w - w) / 2).max(0);
            let y = work.top + ((work_h - h) / 2).max(0);
            return (x, y, w, h, max);
        }
    }
    (80, 60, pref_w.clamp(480, 1920), pref_h.clamp(320, 1080), max)
}

pub fn get_window_rect_tuple(hwnd: HWND) -> (i32, i32, i32, i32, bool) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
        let rw = r.right - r.left;
        let rh = r.bottom - r.top;
        // Minimized HWNDs sit at (-32000, -32000) with a 160x28 taskbar proxy rect.
        // Read WINDOWPLACEMENT.rcNormalPosition + WPF_RESTORETOMAXIMIZED instead of saving offscreen coords.
        if IsIconic(hwnd).as_bool() || r.left <= -30000 || r.top <= -30000 || rw < 480 || rh < 320 {
            let mut wp = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            let restore_max = if GetWindowPlacement(hwnd, &mut wp).is_ok() {
                let np = wp.rcNormalPosition;
                let nw = np.right - np.left;
                let nh = np.bottom - np.top;
                let was_max = IsZoomed(hwnd).as_bool() || (wp.flags.0 & WPF_RESTORETOMAXIMIZED.0) != 0;
                if np.left > -30000 && np.top > -30000 && nw >= 480 && nh >= 320 {
                    return clamp_window_rect((np.left, np.top, nw, nh, was_max));
                }
                was_max
            } else {
                IsZoomed(hwnd).as_bool()
            };
            return primary_centered_rect(1320, 860, restore_max);
        }
        let max = IsZoomed(hwnd).as_bool();
        (r.left, r.top, rw.max(480), rh.max(320), max)
    }
}

pub fn run_message_loop() {
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

pub fn clamp_window_rect(rect: (i32, i32, i32, i32, bool)) -> (i32, i32, i32, i32, bool) {
    let (x, y, w, h, max) = rect;
    if x == CW_USEDEFAULT || y == CW_USEDEFAULT {
        let safe_w = if w < 480 { 1320 } else { w.clamp(480, 7680) };
        let safe_h = if h < 320 { 860 } else { h.clamp(320, 4320) };
        return (CW_USEDEFAULT, CW_USEDEFAULT, safe_w, safe_h, max);
    }
    if x <= -30000 || y <= -30000 || w < 480 || h < 320 {
        return primary_centered_rect(1320, 860, max);
    }
    let w = w.clamp(480, 7680);
    let h = h.clamp(320, 4320);
    let target = RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    let on_monitor = unsafe { !MonitorFromRect(&target, MONITOR_DEFAULTTONULL).is_invalid() };
    if !on_monitor {
        return primary_centered_rect(w, h, max);
    }
    let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
    let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(1280);
    let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }.max(720);
    let cx = x.clamp(vx - 16, vx + vw - 160);
    let cy = y.clamp(vy - 16, vy + vh - 120);
    (cx, cy, w, h, max)
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return LRESULT(0);
    }

    let ud_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowUserData;
    if ud_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ud = &mut *ud_ptr;

    match msg {
        WM_NCCALCSIZE => {
            if ud.borderless_frame && wparam.0 != 0 {
                let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                let proposed = params.rgrc[0];
                let pw = proposed.right - proposed.left;
                let ph = proposed.bottom - proposed.top;
                // Never overwrite client rect while iconic or when DefWindowProcW is still
                // transitioning from minimized (-32000, -32000), or MonitorFromWindow/rcWork
                // can shift the client origin onto an adjacent monitor!
                if IsIconic(hwnd).as_bool()
                    || proposed.left <= -30000
                    || proposed.top <= -30000
                    || pw < 180
                    || ph < 80
                {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                }
                if IsZoomed(hwnd).as_bool() {
                    let mon = MonitorFromRect(&proposed, MONITOR_DEFAULTTONEAREST);
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(mon, &mut mi).as_bool() {
                        let work = mi.rcWork;
                        let intersects = work.left < proposed.right
                            && work.right > proposed.left
                            && work.top < proposed.bottom
                            && work.bottom > proposed.top;
                        if intersects {
                            params.rgrc[0] = work;
                        }
                    }
                } else if !ud.is_fullscreen && !ud.is_popup {
                    // Preserve invisible Win11 exterior resize borders (left, right, bottom)
                    // so dragging any edge works even when Chromium child panes fill the client rect.
                    let dpi = GetDpiForWindow(hwnd).max(96);
                    let pad = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let fx = GetSystemMetricsForDpi(SM_CXFRAME, dpi) + pad;
                    let fy = GetSystemMetricsForDpi(SM_CYFRAME, dpi) + pad;
                    params.rgrc[0].left += fx;
                    params.rgrc[0].right -= fx;
                    params.rgrc[0].bottom -= fy;
                }
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCHITTEST => {
            if ud.borderless_frame && !ud.is_fullscreen && !IsZoomed(hwnd).as_bool() {
                let x = (lparam.0 as i32 as i16) as i32;
                let y = ((lparam.0 >> 16) as i32 as i16) as i32;
                let mut pt = POINT { x, y };
                let _ = ScreenToClient(hwnd, &mut pt);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let dpi = GetDpiForWindow(hwnd).max(96) as i32;
                let b = (6 * dpi + 48) / 96;

                let left = pt.x < b;
                let right = pt.x >= rc.right - b;
                let top = pt.y < b;
                let bottom = pt.y >= rc.bottom - b;

                if top && left { return LRESULT(HTTOPLEFT as isize); }
                if top && right { return LRESULT(HTTOPRIGHT as isize); }
                if bottom && left { return LRESULT(HTBOTTOMLEFT as isize); }
                if bottom && right { return LRESULT(HTBOTTOMRIGHT as isize); }
                if left { return LRESULT(HTLEFT as isize); }
                if right { return LRESULT(HTRIGHT as isize); }
                if top { return LRESULT(HTTOP as isize); }
                if bottom { return LRESULT(HTBOTTOM as isize); }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_GETMINMAXINFO => {
            let mm = &mut *(lparam.0 as *mut MINMAXINFO);
            mm.ptMinTrackSize.x = 280;
            mm.ptMinTrackSize.y = 200;
            LRESULT(0)
        }
        WM_ERASEBKGND => {
            let dark = DWM_DARK_CACHE
                .get()
                .and_then(|m| m.lock().ok().and_then(|map| map.get(&(hwnd.0 as isize)).copied()))
                .unwrap_or(1)
                != 0;
            let color = if dark { COLORREF(0x00171110) } else { COLORREF(0x00FBF6F4) };
            let mut rc = RECT::default();
            if GetClientRect(hwnd, &mut rc).is_ok() {
                let hdc = HDC(wparam.0 as *mut c_void);
                let br = CreateSolidBrush(color);
                if !br.0.is_null() {
                    let _ = FillRect(hdc, &rc, br);
                    let _ = DeleteObject(br.into());
                }
            }
            LRESULT(1)
        }
        WM_MOVE => {
            if !ud.is_popup && !IsIconic(hwnd).as_bool() {
                (ud.handler)(WindowEvent::Moved);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SIZE => {
            if wparam.0 == 1 {
                ud.is_minimized = true;
                ud.needs_activate_settle = true;
                if ud.cef_pump {
                    let _ = SetTimer(Some(hwnd), TIMER_CEF_PUMP, 250, None);
                }
                if !ud.is_popup {
                    set_process_efficiency_mode(true);
                    (ud.handler)(WindowEvent::Minimized);
                }
            } else {
                let (w, h) = get_client_size(hwnd);
                if ud.is_popup {
                    ud.is_minimized = false;
                    (ud.handler)(WindowEvent::PopupResized {
                        hwnd: hwnd.0 as isize,
                        width: w,
                        height: h,
                    });
                } else if !IsIconic(hwnd).as_bool() && w >= 180 && h >= 80 {
                    let was_min = std::mem::replace(&mut ud.is_minimized, false);
                    let maximized = IsZoomed(hwnd).as_bool();
                    if was_min {
                        ud.needs_activate_settle = false;
                        if ud.cef_pump {
                            let _ = SetTimer(Some(hwnd), TIMER_CEF_PUMP, 20, None);
                        }
                        set_process_efficiency_mode(false);
                        (ud.handler)(WindowEvent::Restored {
                            width: w,
                            height: h,
                            maximized,
                        });
                        schedule_restore_settle(hwnd);
                    } else {
                        (ud.handler)(WindowEvent::Resized {
                            width: w,
                            height: h,
                            maximized,
                        });
                    }
                }
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if !ud.is_popup {
                if (wparam.0 & 0xFFFF) == 0 {
                    if IsIconic(hwnd).as_bool() {
                        ud.needs_activate_settle = true;
                    }
                } else if !IsIconic(hwnd).as_bool() {
                    let was_min = std::mem::replace(&mut ud.is_minimized, false);
                    let need_settle = std::mem::replace(&mut ud.needs_activate_settle, false);
                    if was_min {
                        if ud.cef_pump {
                            let _ = SetTimer(Some(hwnd), TIMER_CEF_PUMP, 20, None);
                        }
                        set_process_efficiency_mode(false);
                        let (w, h) = get_client_size(hwnd);
                        if w >= 180 && h >= 80 {
                            let maximized = IsZoomed(hwnd).as_bool();
                            (ud.handler)(WindowEvent::Restored {
                                width: w,
                                height: h,
                                maximized,
                            });
                            schedule_restore_settle(hwnd);
                        }
                    } else if need_settle {
                        schedule_restore_settle(hwnd);
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SYSCOMMAND => {
            let sys_cmd = wparam.0 & 0xFFF0;
            if !ud.is_popup
                && (sys_cmd == (SC_RESTORE as usize)
                    || (sys_cmd == (SC_MAXIMIZE as usize) && IsIconic(hwnd).as_bool()))
            {
                let res = DefWindowProcW(hwnd, msg, wparam, lparam);
                if !IsIconic(hwnd).as_bool() {
                    ud.is_minimized = false;
                    ud.needs_activate_settle = false;
                    if ud.cef_pump {
                        let _ = SetTimer(Some(hwnd), TIMER_CEF_PUMP, 20, None);
                    }
                    set_process_efficiency_mode(false);
                    // Recompute WM_NCCALCSIZE against the finalized onscreen window rect and bring to front.
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOP),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                    );
                    let _ = SetForegroundWindow(hwnd);
                    let (w, h) = get_client_size(hwnd);
                    if w >= 180 && h >= 80 {
                        let maximized = IsZoomed(hwnd).as_bool();
                        (ud.handler)(WindowEvent::Restored {
                            width: w,
                            height: h,
                            maximized,
                        });
                    }
                    schedule_restore_settle(hwnd);
                }
                return res;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DPICHANGED => {
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            LRESULT(0)
        }
        WM_APP_WAKE => {
            (ud.handler)(WindowEvent::Wake);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_LIFECYCLE {
                (ud.handler)(WindowEvent::LifecycleTick);
            } else if wparam.0 == TIMER_CEF_PUMP {
                (ud.handler)(WindowEvent::CefPumpTick);
            } else if wparam.0 == TIMER_RESTORE_PHASE1 {
                let _ = KillTimer(Some(hwnd), TIMER_RESTORE_PHASE1);
                if !ud.is_popup {
                    (ud.handler)(WindowEvent::RestoreSettle { phase: 1 });
                }
            } else if wparam.0 == TIMER_RESTORE_PHASE2 {
                let _ = KillTimer(Some(hwnd), TIMER_RESTORE_PHASE2);
                if !ud.is_popup {
                    (ud.handler)(WindowEvent::RestoreSettle { phase: 2 });
                }
            } else if wparam.0 == TIMER_RESTORE_PHASE3 {
                let _ = KillTimer(Some(hwnd), TIMER_RESTORE_PHASE3);
                if !ud.is_popup {
                    (ud.handler)(WindowEvent::RestoreSettle { phase: 3 });
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if !ud.is_popup {
                (ud.handler)(WindowEvent::Closing);
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            if let Some(m) = DWM_DARK_CACHE.get() {
                m.lock().unwrap().remove(&(hwnd.0 as isize));
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let boxed = Box::from_raw(ud_ptr);
            if boxed.is_popup {
                (boxed.handler)(WindowEvent::PopupClosed { hwnd: hwnd.0 as isize });
            } else {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::clamp_window_rect;

    #[test]
    fn clamp_recovers_minimized_and_corrupted_rects() {
        let (x, y, w, h, max) = clamp_window_rect((-32000, -32000, 280, 200, false));
        assert!(x > -30000 && y > -30000, "offscreen coord not recovered: ({x}, {y})");
        assert!(w >= 480 && h >= 320, "tiny proxy rect not recovered: {w}x{h}");
        assert!(!max);

        let (x2, y2, w2, h2, max2) = clamp_window_rect((-1920, 0, 280, 200, true));
        assert!(x2 >= 0 && y2 >= 0, "tiny secondary monitor proxy should recenter to primary");
        assert!(w2 >= 480 && h2 >= 320);
        assert!(max2);
    }

    #[test]
    fn clamp_recovers_completely_detached_monitor_rect() {
        let (x, y, w, h, _) = clamp_window_rect((45000, 45000, 1200, 800, false));
        assert!(x < 10000 && y < 10000);
        assert_eq!((w, h), (1200, 800));
    }
}
