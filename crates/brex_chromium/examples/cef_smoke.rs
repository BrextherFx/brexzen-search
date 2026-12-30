//! Standalone Phase 2 Chromium/CEF smoke verification executable.
//! Opens a Win32 window hosting real Chromium `brex://app/` and navigates a tab view.
//! Supports `--smoke-timeout-ms=<ms>` for headless/automated CI smoke verification.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, RwLock};

use brex_chromium::{
    initialize_browser_process, pump_cef_work, shutdown_cef, try_execute_subprocess,
    AppBridgeConfig, BrexCefApp, CefRuntimeConfig, ChromiumHost, DefaultShellAssets,
    SecurityPolicySnapshot, SharedAssetRegistry, BREX_SHELL_ORIGIN,
};
use brex_ipc::{EngineCommand, EngineEvent, PaneLayoutSpec, RectBounds};
use tokio::sync::mpsc;
use uuid::Uuid;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, LoadCursorW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SetTimer, ShowWindow, TranslateMessage, CW_USEDEFAULT,
    IDC_ARROW, MSG, SW_SHOW, WM_APP, WM_CLOSE, WM_DESTROY, WM_SIZE, WM_TIMER, WNDCLASSEXW,
    WINDOW_EX_STYLE, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW,
};

const WM_WAKE_CEF: u32 = WM_APP + 50;
const TIMER_PUMP: usize = 1;
const TIMER_AUTO_EXIT: usize = 2;

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == TIMER_PUMP => {
            pump_cef_work();
            LRESULT(0)
        }
        WM_WAKE_CEF => {
            pump_cef_work();
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_AUTO_EXIT => {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_SIZE => {
            pump_cef_work();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let timeout_ms: Option<u32> = args
        .iter()
        .find_map(|a| a.strip_prefix("--smoke-timeout-ms="))
        .and_then(|v| v.parse().ok());
    let target_url = args
        .iter()
        .find_map(|a| a.strip_prefix("--url="))
        .unwrap_or("https://example.com")
        .to_string();

    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel();
    let assets = SharedAssetRegistry::new(Arc::new(DefaultShellAssets));
    let hwnd_holder = Arc::new(std::sync::atomic::AtomicIsize::new(0));
    let hwnd_wake = Arc::clone(&hwnd_holder);
    let wake_fn: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let h = hwnd_wake.load(std::sync::atomic::Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut c_void)), WM_WAKE_CEF, WPARAM(0), LPARAM(0));
            }
        }
    });

    let cfg = AppBridgeConfig {
        proxy_mode: brex_core::models::ProxyMode::System,
        proxy_host: String::new(),
        proxy_port: 0,
        hardware_acceleration: true,
        enable_sandbox: false,
        performance_profile: Default::default(),
        assets: assets.clone(),
        event_tx: ev_tx.clone(),
        wake_ui: Arc::clone(&wake_fn),
    };
    let mut app = BrexCefApp::new(cfg);

    if let Some(exit_code) = try_execute_subprocess(&mut app, None) {
        std::process::exit(exit_code);
    }

    let rt_cfg = CefRuntimeConfig {
        root_cache_path: std::env::temp_dir().join("BrexSearchCefSmoke"),
        enable_sandbox: false,
        ..Default::default()
    };
    if let Err(err) = initialize_browser_process(&rt_cfg, &mut app, None) {
        eprintln!("CEF init failed: {err}");
        std::process::exit(2);
    }

    let hinstance = unsafe { GetModuleHandleW(None).unwrap() };
    unsafe {
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hCursor: cursor,
            lpszClassName: w!("BrexCefSmokeWnd"),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BrexCefSmokeWnd"),
            w!("BrexSearch 2.0 Chromium Smoke"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1100,
            720,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .expect("CreateWindowExW failed")
    };
    hwnd_holder.store(hwnd.0 as isize, std::sync::atomic::Ordering::SeqCst);
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetTimer(Some(hwnd), TIMER_PUMP, 15, None);
        if let Some(ms) = timeout_ms {
            let _ = SetTimer(Some(hwnd), TIMER_AUTO_EXIT, ms, None);
        }
    }

    let mut host = ChromiumHost::new(
        hwnd,
        rt_cfg.root_cache_path.clone(),
        assets,
        ev_tx,
        wake_fn,
        Arc::new(RwLock::new(SecurityPolicySnapshot::default())),
        Arc::new(Vec::new()),
    );
    let tab_id = Uuid::new_v4();
    let mut ready = false;
    let mut shell_loaded = false;
    let mut tab_nav_done = false;

    unsafe {
        let mut msg = MSG::default();
        loop {
            while let Ok(ev) = ev_rx.try_recv() {
                match ev {
                    EngineEvent::EngineReady if !ready => {
                        ready = true;
                        host.initialize_shell(BREX_SHELL_ORIGIN);
                        host.execute_command(EngineCommand::EnsureTab {
                            tab_id,
                            profile_id: Uuid::nil(),
                            space_id: Uuid::nil(),
                            storage_key: "smoke_profile".into(),
                            is_private: false,
                            url: target_url.clone(),
                            reload_from_origin: false,
                        });
                    }
                    EngineEvent::ShellReady => {
                        shell_loaded = true;
                        let mut rc = RECT::default();
                        let _ = GetClientRect(hwnd, &mut rc);
                        let w = (rc.right - rc.left).max(400);
                        let h = (rc.bottom - rc.top).max(300);
                        host.execute_command(EngineCommand::UpdateLayout {
                            panes: vec![PaneLayoutSpec {
                                tab_id,
                                rect: RectBounds {
                                    x: 220,
                                    y: 44,
                                    width: w - 220,
                                    height: h - 44,
                                },
                                active: true,
                            }],
                            peek: None,
                            side_panel: None,
                            devtools: None,
                            modal_hides_tabs: false,
                            cutouts: vec![],
                        });
                    }
                    EngineEvent::TabNavigationCompleted { url, http_status, .. } => {
                        tab_nav_done = true;
                        println!("SMOKE_NAV_DONE url={url} status={http_status}");
                    }
                    _ => {}
                }
            }
            if !windows::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, None, 0, 0).as_bool() {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            pump_cef_work();
        }
    }

    println!("SMOKE_SUMMARY ready={ready} shell={shell_loaded} nav={tab_nav_done}");
    host.close_all();
    drop(host);
    drop(app);
    for _ in 0..20 {
        pump_cef_work();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    shutdown_cef();
    let _ = HashMap::<String, String>::new();
}
