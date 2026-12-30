#![allow(non_snake_case)]
#![recursion_limit = "512"]

pub mod bridge;
#[cfg(all(windows, feature = "cef-engine"))]
pub mod cef_host;
#[cfg(feature = "linux-gtk")]
pub mod linux_gtk;
pub mod mcp;
pub mod ui;
#[cfg(all(windows, feature = "lite-webview2"))]
pub mod webview_lite;
#[cfg(windows)]
pub mod win32;

#[cfg(all(windows, feature = "cef-engine"))]
mod cef_entry {
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    use brex_chromium::{
        initialize_browser_process, pump_cef_work, shutdown_cef, try_execute_subprocess,
        AppBridgeConfig, BrexCefApp, CefRuntimeConfig, DefaultShellAssets, SharedAssetRegistry,
    };
    use brex_core::models::AppWindowRecord;
    use brex_win::hotkeys::GlobalHotKeyService;
    use brex_win::ipc::{AgentPipeServer, SingleInstancePipe};
    use brex_win::system::ProtocolRegistrationService;
    use brex_win::watchers::ScreenshotFolderWatcher;
    use tokio::sync::mpsc;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

    use crate::bridge::{AppState, HostCommand, WindowCmd};
    use crate::cef_host::{BrexShellAssetProvider, CefBrowserBridge};
    use crate::win32::{
        apply_dwm_appearance, create_main_window, drag_move_window, drag_resize_window,
        enable_per_monitor_v2_dpi, get_client_size, get_window_rect_tuple, is_window_zoomed,
        run_message_loop, wake_window, WindowEvent,
    };

const HOTKEY_LAUNCHER_ID: i32 = 1;

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let log_dir = std::path::PathBuf::from(local).join("BrexSearch");
            let _ = std::fs::create_dir_all(&log_dir);
            let msg = format!(
                "[{}] PANIC: {}\n",
                chrono::Utc::now().to_rfc3339(),
                info
            );
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_dir.join("crash.log"))
                .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
        }
        prev(info);
    }));
}

fn wide_cmdline_args(lp_cmd_line: *mut u16) -> Vec<String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() && !lp_cmd_line.is_null() {
        unsafe {
            let mut len = 0usize;
            while *lp_cmd_line.add(len) != 0 {
                len += 1;
            }
            if len > 0 {
                let raw = String::from_utf16_lossy(std::slice::from_raw_parts(lp_cmd_line, len));
                let trimmed = raw.trim().trim_matches('"');
                if !trimmed.is_empty() {
                    args.push(trimmed.to_string());
                }
            }
        }
    }
    args
}

/// Official CEF Windows bootstrap entry point exported by `BrexSearch.dll` and invoked
/// by Chromium's sandboxed `bootstrap.exe` (`BrexSearch.exe`) for both the browser process
/// and all secondary Chromium processes (`--type=renderer`, `--type=gpu-process`, `--type=utility`).
#[no_mangle]
pub extern "system" fn RunWinMain(
    _h_instance: *mut c_void,
    lp_cmd_line: *mut u16,
    _n_cmd_show: i32,
    sandbox_info: *mut c_void,
    _version_info: *const c_void,
) -> i32 {
    let (ev_tx, ev_rx) = mpsc::unbounded_channel();
    let assets = SharedAssetRegistry::new(Arc::new(DefaultShellAssets));
    let perf_profile = Arc::new(std::sync::RwLock::new(
        brex_core::models::PerformanceProfile::Balanced,
    ));
    let wake_slot: Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>> = Arc::new(Mutex::new(None));
    let wake_proxy = {
        let slot = Arc::clone(&wake_slot);
        Arc::new(move || {
            if let Some(ref f) = *slot.lock().unwrap() {
                f();
            }
        })
    };

    let init_cfg = AppBridgeConfig {
        proxy_mode: brex_core::models::ProxyMode::System,
        proxy_host: String::new(),
        proxy_port: 0,
        hardware_acceleration: true,
        enable_sandbox: !sandbox_info.is_null(),
        performance_profile: Arc::clone(&perf_profile),
        assets: assets.clone(),
        event_tx: ev_tx.clone(),
        wake_ui: Arc::clone(&wake_proxy) as Arc<dyn Fn() + Send + Sync>,
    };
    let mut cef_app = BrexCefApp::new(init_cfg);

    // 1. Secondary CEF processes exit right here inside Chromium's sandbox without touching UI/IPC.
    let sb_opt = if sandbox_info.is_null() {
        None
    } else {
        Some(sandbox_info)
    };
    if let Some(exit_code) = try_execute_subprocess(&mut cef_app, sb_opt) {
        return exit_code;
    }

    // 2. Main Browser Process bootstrap.
    install_panic_hook();
    enable_per_monitor_v2_dpi();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let _rt_guard = rt.enter();

    let cli_args = wide_cmdline_args(lp_cmd_line);
    if cli_args.iter().any(|a| a == "--mcp-stdio") {
        drop(rt);
        crate::mcp::run_mcp_stdio_bridge(&cli_args);
        return 0;
    }
    let has_smoke = cli_args.iter().any(|a| a.starts_with("--smoke-timeout-ms="));
    let bypass_single = has_smoke || cli_args.iter().any(|a| a == "--new-instance");
    if !bypass_single && rt.block_on(SingleInstancePipe::try_forward_to_existing(&cli_args, None)) {
        return 0;
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let smoke_data_dir = cli_args
        .iter()
        .find_map(|a| a.strip_prefix("--smoke-data-dir="))
        .map(std::path::PathBuf::from);
    let app = AppState::initialize(smoke_data_dir);
    app.apply_cli_mcp_flags(&cli_args);
    *perf_profile.write().unwrap() = app.inner.read().unwrap().settings.performance_profile;
    assets.set_provider(Arc::new(BrexShellAssetProvider {
        app: Arc::clone(&app),
    }));

    if !has_smoke {
        if let Ok(exe) = std::env::current_exe() {
            let exe_str = exe.to_string_lossy().into_owned();
            tokio::spawn(async move {
                let _ = ProtocolRegistrationService::ensure_user_capabilities_registered(&exe_str);
            });
        }
    }
    for arg in &cli_args {
        if !arg.starts_with("--") && !arg.trim().is_empty() {
            app.open_or_navigate_tab(arg, true, false, false, None);
        }
    }

    // Startup & 4-hour background release update check + Real-time Cloud Sync daemon
    if !has_smoke {
        app.start_auto_cloud_sync_loop("cef");
        let app_boot_upd = Arc::clone(&app);
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(4)).await;
            app_boot_upd.check_updates_async();
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(4 * 3600));
            interval.tick().await;
            loop {
                interval.tick().await;
                app_boot_upd.check_updates_async();
            }
        });
    }

    let cef_data_dir = app.data_manager.root_path.join("CefData");
    ensure_app_dir_sandbox_acl(&cef_data_dir, &app.data_manager.root_path);

    let cli_debug_port = cli_args
        .iter()
        .find_map(|a| {
            a.strip_prefix("--smoke-debug-port=")
                .or_else(|| a.strip_prefix("--remote-debugging-port="))
        })
        .and_then(|v| v.parse::<u16>().ok())
        .filter(|&p| p >= 1024);

    let active_debug_port = cli_debug_port.or_else(|| {
        let g = app.inner.read().unwrap();
        if g.settings.remote_debugging_enabled {
            Some(g.settings.remote_debugging_port.clamp(1024, 65535))
        } else {
            None
        }
    });
    if let Some(p) = active_debug_port {
        app.inner.write().unwrap().remote_debug_active_port = Some(p);
    }

    // Configure Chromium CEF settings (proxy, cache directory, hardware acceleration, sandbox)
    let cef_rt_cfg = {
        let g = app.inner.read().unwrap();
        CefRuntimeConfig {
            root_cache_path: cef_data_dir,
            log_file: Some(app.data_manager.root_path.join("chromium.log")),
            browser_subprocess_path: None,
            enable_sandbox: !sandbox_info.is_null(),
            proxy_mode: g.settings.proxy.mode,
            proxy_host: g.settings.proxy.host.clone(),
            proxy_port: g.settings.proxy.port,
            hardware_acceleration: true,
            background_color: 0xFF181B23,
            remote_debugging_port: active_debug_port.unwrap_or(0),
        }
    };

    if let Err(err) = initialize_browser_process(&cef_rt_cfg, &mut cef_app, sb_opt) {
        if !bypass_single && rt.block_on(SingleInstancePipe::try_forward_to_existing(&cli_args, None)) {
            unsafe { CoUninitialize(); }
            return 0;
        }
        let log_dir = app.data_manager.root_path.clone();
        let _ = std::fs::create_dir_all(&log_dir);
        let _ = std::fs::write(log_dir.join("cef_init_error.log"), format!("{err}\n"));
        unsafe { CoUninitialize(); }
        return 1;
    }

    let saved_rect = {
        let g = app.inner.read().unwrap();
        g.snapshot
            .windows
            .first()
            .map(|w| (w.left, w.top, w.width, w.height, w.is_maximized))
    };

    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<HostCommand>();
    let rx_cmd_cell = Rc::new(RefCell::new(cmd_rx));
    let rx_ev_cell = Rc::new(RefCell::new(ev_rx));
    let bridge_slot: Rc<RefCell<Option<Rc<RefCell<CefBrowserBridge>>>>> =
        Rc::new(RefCell::new(None));
    let pending_resize: Rc<RefCell<Option<(i32, i32, bool)>>> = Rc::new(RefCell::new(None));
    let pending_restore: Rc<RefCell<Option<(i32, i32, bool)>>> = Rc::new(RefCell::new(None));

    let bridge_ev = Rc::clone(&bridge_slot);
    let rx_cmd_ev = Rc::clone(&rx_cmd_cell);
    let rx_ev_ev = Rc::clone(&rx_ev_cell);
    let app_ev = Arc::clone(&app);
    let pending_resize_wake = Rc::clone(&pending_resize);
    let pending_resize_res = Rc::clone(&pending_resize);
    let pending_restore_wake = Rc::clone(&pending_restore);
    let pending_restore_ev = Rc::clone(&pending_restore);

    enum PostWinAction {
        DragMove,
        DragResize(isize),
        Minimize,
        MaximizeRestore,
    }

    let hwnd = create_main_window(
        "Brexzen Search",
        saved_rect,
        Arc::new(move |ev| match ev {
            WindowEvent::Resized {
                width,
                height,
                maximized,
            } => {
                if let Some(ref b) = *bridge_ev.borrow() {
                    if let Ok(mut bm) = b.try_borrow_mut() {
                        bm.resize_chrome(width, height, maximized);
                    } else {
                        *pending_resize_res.borrow_mut() = Some((width, height, maximized));
                    }
                }
            }
            WindowEvent::Minimized => {
                if let Some(ref b) = *bridge_ev.borrow() {
                    if let Ok(mut bm) = b.try_borrow_mut() {
                        bm.on_minimized();
                    }
                }
            }
            WindowEvent::Restored {
                width,
                height,
                maximized,
            } => {
                if let Some(ref b) = *bridge_ev.borrow() {
                    if let Ok(mut bm) = b.try_borrow_mut() {
                        bm.on_restored(width, height, maximized);
                    } else {
                        *pending_restore_ev.borrow_mut() = Some((width, height, maximized));
                    }
                }
            }
            WindowEvent::Moved => {
                if let Some(ref b) = *bridge_ev.borrow() {
                    if let Ok(bm) = b.try_borrow() {
                        bm.cef_host.notify_moved();
                    }
                }
            }
            WindowEvent::RestoreSettle { phase } => {
                if let Some(ref b) = *bridge_ev.borrow() {
                    if let Ok(mut bm) = b.try_borrow_mut() {
                        bm.on_restore_settle(phase);
                    }
                }
            }
            WindowEvent::CefPumpTick | WindowEvent::Wake => {
                let mut post_action: Option<(windows::Win32::Foundation::HWND, PostWinAction)> = None;
                if let Some(ref b) = *bridge_ev.borrow() {
                    if let Ok(mut bm) = b.try_borrow_mut() {
                        if let Ok(mut erx) = rx_ev_ev.try_borrow_mut() {
                            while let Ok(cev) = erx.try_recv() {
                                bm.handle_engine_event(cev);
                            }
                        }
                        let main_hwnd = bm.hwnd_main;
                        let mut deferred_sync = false;
                        let mut deferred_layout: Option<HostCommand> = None;
                        let mut deferred_focus: Vec<HostCommand> = Vec::new();
                        if let Ok(mut rx) = rx_cmd_ev.try_borrow_mut() {
                            while let Ok(cmd) = rx.try_recv() {
                                match cmd {
                                    HostCommand::SyncChromeUi => deferred_sync = true,
                                    cmd @ HostCommand::UpdateLayout { .. } => {
                                        deferred_layout = Some(cmd);
                                    }
                                    cmd @ HostCommand::FocusTab { .. } => {
                                        deferred_focus.push(cmd);
                                    }
                                    HostCommand::WindowAction(WindowCmd::DragMove) => {
                                        post_action = Some((main_hwnd, PostWinAction::DragMove));
                                    }
                                    HostCommand::WindowAction(WindowCmd::DragResize(ht)) => {
                                        post_action = Some((main_hwnd, PostWinAction::DragResize(ht)));
                                    }
                                    HostCommand::WindowAction(WindowCmd::Minimize) => {
                                        post_action = Some((main_hwnd, PostWinAction::Minimize));
                                    }
                                    HostCommand::WindowAction(WindowCmd::MaximizeRestore) => {
                                        post_action = Some((main_hwnd, PostWinAction::MaximizeRestore));
                                    }
                                    other => bm.process_command(other),
                                }
                            }
                        }
                        if let Some(layout_cmd) = deferred_layout {
                            bm.process_command(layout_cmd);
                        }
                        for focus_cmd in deferred_focus {
                            bm.process_command(focus_cmd);
                        }
                        if deferred_sync {
                            bm.process_command(HostCommand::SyncChromeUi);
                        }
                        if let Some((w, h_sz, max)) = pending_restore_wake.borrow_mut().take() {
                            bm.on_restored(w, h_sz, max);
                        } else if let Some((w, h_sz, max)) = pending_resize_wake.borrow_mut().take() {
                            bm.resize_chrome(w, h_sz, max);
                        }
                        drop(bm);
                    }
                    if let Some((main_hwnd, act)) = post_action {
                        match act {
                            PostWinAction::DragMove => {
                                drag_move_window(main_hwnd);
                                let (w, h_sz) = get_client_size(main_hwnd);
                                let max = is_window_zoomed(main_hwnd);
                                if let Ok(mut bm) = b.try_borrow_mut() {
                                    bm.resize_chrome(w, h_sz, max);
                                }
                            }
                            PostWinAction::DragResize(ht) => {
                                drag_resize_window(main_hwnd, ht);
                                let (w, h_sz) = get_client_size(main_hwnd);
                                let max = is_window_zoomed(main_hwnd);
                                if let Ok(mut bm) = b.try_borrow_mut() {
                                    bm.resize_chrome(w, h_sz, max);
                                }
                            }
                            PostWinAction::Minimize => unsafe {
                                let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                                    main_hwnd,
                                    windows::Win32::UI::WindowsAndMessaging::SW_MINIMIZE,
                                );
                            },
                            PostWinAction::MaximizeRestore => unsafe {
                                let is_max = is_window_zoomed(main_hwnd);
                                let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                                    main_hwnd,
                                    if is_max {
                                        windows::Win32::UI::WindowsAndMessaging::SW_RESTORE
                                    } else {
                                        windows::Win32::UI::WindowsAndMessaging::SW_MAXIMIZE
                                    },
                                );
                                let (w, h_sz) = get_client_size(main_hwnd);
                                let max_now = is_window_zoomed(main_hwnd);
                                if let Ok(mut bm) = b.try_borrow_mut() {
                                    bm.resize_chrome(w, h_sz, max_now);
                                }
                            },
                        }
                    }
                }
                pump_cef_work();
            }
            WindowEvent::LifecycleTick => {
                app_ev.run_lifecycle_maintenance();
            }
            WindowEvent::Closing => {
                if let Some(ref b) = *bridge_ev.borrow() {
                    if let Ok(br) = b.try_borrow() {
                        let rect = get_window_rect_tuple(br.hwnd_main);
                        let mut g = app_ev.inner.write().unwrap();
                        let wid = g.active_window_id;
                        let sid = g.active_space_id;
                        let pid = g.active_profile_id;
                        let aid = g.active_tab_id;
                        g.snapshot.windows = vec![AppWindowRecord {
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
                }
                app_ev.persist_all();
            }
            _ => {}
        }),
    )
    .expect("create main Win32 window");

    {
        let g = app.inner.read().unwrap();
        apply_dwm_appearance(hwnd, g.settings.look, g.settings.glass_enabled, g.settings.glass_style);
    }

    let hwnd_isize = hwnd.0 as isize;
    let wake_fn: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        wake_window(windows::Win32::Foundation::HWND(hwnd_isize as *mut _));
    });
    *wake_slot.lock().unwrap() = Some(Arc::clone(&wake_fn));

    app.attach_host(cmd_tx.clone(), Arc::clone(&wake_fn));

    let bridge = Rc::new(RefCell::new(CefBrowserBridge::new(
        hwnd,
        Arc::clone(&app),
        assets,
        ev_tx,
        wake_fn,
    )));
    *bridge_slot.borrow_mut() = Some(Rc::clone(&bridge));

    {
        let (w, h) = get_client_size(hwnd);
        let max = is_window_zoomed(hwnd);
        if let Ok(mut bm) = bridge.try_borrow_mut() {
            bm.resize_chrome(w, h, max);
        }
    }

    // Background Windows Integrations
    let _single_pipe = (!bypass_single).then(|| {
        let app_ipc = Arc::clone(&app);
        SingleInstancePipe::start(None, move |incoming| {
            let mut opened = false;
            for arg in incoming {
                if arg.starts_with("--") || arg.trim().is_empty() {
                    continue;
                }
                app_ipc.open_or_navigate_tab(&arg, true, false, false, None);
                opened = true;
            }
            if !opened {
                app_ipc.emit(HostCommand::WindowAction(WindowCmd::ActivateMain));
            }
        })
    });

    let app_agent_count = Arc::clone(&app);
    let _agent_pipe = AgentPipeServer::start(
        Arc::clone(&app),
        Arc::clone(&app.vault),
        None,
        Arc::new(move |cnt| {
            app_agent_count.inner.write().unwrap().agent_session_count = cnt;
            app_agent_count.emit(HostCommand::SyncChromeUi);
        }),
    );
    app.sync_mcp_server();

    let app_hotkey = Arc::clone(&app);
    let hotkey_svc = GlobalHotKeyService::new(move |id| {
        if id == HOTKEY_LAUNCHER_ID {
            app_hotkey.emit(HostCommand::ToggleGlobalLauncher);
        }
    });
    {
        let g = app.inner.read().unwrap();
        if g.settings.global_launcher_enabled {
            let _ = hotkey_svc.register(HOTKEY_LAUNCHER_ID, &g.settings.global_launcher_shortcut);
        }
    }

    let app_shots = Arc::clone(&app);
    let mut shot_watcher = ScreenshotFolderWatcher::new();
    {
        let enabled = app.inner.read().unwrap().settings.show_screenshots_in_downloads;
        shot_watcher.configure(enabled, move |path| {
            let fname = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Screenshot.png")
                .to_string();
            let mut g = app_shots.inner.write().unwrap();
            if g.snapshot
                .downloads
                .iter()
                .all(|d| d.destination_path != path.to_string_lossy())
            {
                g.snapshot.downloads.insert(
                    0,
                    brex_core::models::DownloadEntry {
                        id: uuid::Uuid::new_v4(),
                        file_name: fname,
                        source_url: String::new(),
                        destination_path: path.to_string_lossy().into_owned(),
                        completed_bytes: 0,
                        total_bytes: 0,
                        state: brex_core::models::DownloadState::Completed,
                        error_description: None,
                        started_utc: chrono::Utc::now(),
                        is_screenshot: true,
                    },
                );
            }
            drop(g);
            app_shots.emit(HostCommand::SyncChromeUi);
        });
    }

    // Folder Sync watcher
    {
        let app_sync = Arc::clone(&app);
        let (sync_on, sync_path) = {
            let g = app.inner.read().unwrap();
            (
                g.settings.folder_sync_enabled,
                g.settings.folder_sync_path.clone(),
            )
        };
        if let Some(ref p) = sync_path {
            let mut svc = app.sync_service.lock().unwrap();
            svc.configure_watcher(Some(p.as_str()), sync_on, move || {
                app_sync.sync_now();
            });
        }
    }

    // Optional automated smoke screenshot & timeout for CI verification
    if let Some(shot_path) = cli_args
        .iter()
        .find_map(|a| a.strip_prefix("--smoke-shell-shot="))
        .map(str::to_string)
    {
        std::env::set_var("BREX_SMOKE_SHELL_SHOT", &shot_path);
        let app_shot = Arc::clone(&app);
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(2800)).await;
            app_shot.emit(HostCommand::CaptureTabScreenshot { tab_id: uuid::Uuid::nil() });
        });
    }
    if let Some(ms) = cli_args
        .iter()
        .find_map(|a| a.strip_prefix("--smoke-timeout-ms="))
        .and_then(|v| v.parse::<u64>().ok())
    {
        let app_exit = Arc::clone(&app);
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
            app_exit.emit(HostCommand::QuitApplication);
        });
    }

    // Kick initial CEF pump so EngineReady fires immediately
    pump_cef_work();

    // Run Win32 STA Message Loop
    run_message_loop();

    if let Some(b_rc) = bridge_slot.borrow_mut().take() {
        if let Ok(bm) = b_rc.try_borrow() {
            bm.cef_host.close_all();
        }
        drop(b_rc);
    }
    app.stop_mcp_server();
    drop(_single_pipe);
    drop(_agent_pipe);
    drop(bridge);
    drop(shot_watcher);
    drop(hotkey_svc);
    drop(cef_app);
    for _ in 0..15 {
        pump_cef_work();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    shutdown_cef();
    app.persist_all();
    rt.shutdown_timeout(std::time::Duration::from_millis(500));
    unsafe {
        CoUninitialize();
    }
    0
}

fn ensure_app_dir_sandbox_acl(cef_data_dir: &std::path::Path, data_root: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let _ = std::fs::create_dir_all(data_root);
    let _ = std::fs::create_dir_all(cef_data_dir);

    if let Ok(exe) = std::env::current_exe() {
        if let Some(app_dir) = exe.parent() {
            let sig = std::fs::metadata(&exe)
                .ok()
                .map(|m| {
                    let secs = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    format!("{}|{}|{}", exe.display(), m.len(), secs)
                })
                .unwrap_or_else(|| exe.to_string_lossy().into_owned());
            let global_stamp = std::env::temp_dir().join("brexsearch_bin_acl_v1.stamp");
            let bin_stamp_ok = std::fs::read_to_string(&global_stamp)
                .map(|s| s == sig)
                .unwrap_or(false);
            if !bin_stamp_ok {
                if let Ok(acl_out) = std::process::Command::new("icacls")
                    .arg(&exe)
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                {
                    let text = String::from_utf8_lossy(&acl_out.stdout);
                    let has_app_pkg = text.contains("ALL APPLICATION PACKAGES:");
                    let has_lpac = text.contains("ALL RESTRICTED APPLICATION PACKAGES:");
                    if !has_app_pkg || !has_lpac {
                        let _ = std::process::Command::new("icacls")
                            .arg(app_dir)
                            .args([
                                "/grant",
                                "*S-1-15-2-1:(OI)(CI)(RX)",
                                "/grant",
                                "*S-1-15-2-2:(OI)(CI)(RX)",
                                "/grant",
                                "*S-1-5-32-545:(OI)(CI)(RX)",
                                "/T",
                                "/Q",
                            ])
                            .creation_flags(CREATE_NO_WINDOW)
                            .status();
                    }
                    let _ = std::fs::write(&global_stamp, sig);
                }
            }
        }
    }

    // Chromium LPAC network/storage utility processes need read/modify access under CefData
    // when launched under a normal Medium-IL token. Cache sentinel so repeat launches do 0 spawns.
    let cef_marker = cef_data_dir.join(".acl_verified_v1");
    if cef_marker.is_file() {
        return;
    }
    if let Ok(acl_out) = std::process::Command::new("icacls")
        .arg(cef_data_dir)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let text = String::from_utf8_lossy(&acl_out.stdout);
        if !text.contains("ALL RESTRICTED APPLICATION PACKAGES:")
            || !text.contains("ALL APPLICATION PACKAGES:")
        {
            let _ = std::process::Command::new("icacls")
                .arg(cef_data_dir)
                .args([
                    "/grant",
                    "*S-1-15-2-1:(OI)(CI)(M)",
                    "/grant",
                    "*S-1-15-2-2:(OI)(CI)(M)",
                    "/T",
                    "/Q",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
        let _ = std::fs::write(&cef_marker, b"1");
    }
}
}

#[cfg(all(windows, feature = "cef-engine"))]
pub use cef_entry::RunWinMain;
