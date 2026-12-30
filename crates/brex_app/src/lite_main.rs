//! Brexzen Search Lite executable entrypoint (uses system Microsoft Edge WebView2
//! instead of bundling Chromium/CEF — ~5 MB portable executable).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use BrexzenSearch::bridge::{AppState, HostCommand, WindowCmd};
use BrexzenSearch::webview_lite::WebViewHost;
use BrexzenSearch::win32::{
    apply_dwm_appearance, create_main_window_with_options, drag_move_window, drag_resize_window,
    enable_per_monitor_v2_dpi, get_client_size, get_window_rect_tuple, is_window_zoomed,
    run_message_loop, wake_window, WindowEvent,
};
use brex_core::models::AppWindowRecord;
use brex_win::hotkeys::GlobalHotKeyService;
use brex_win::ipc::{AgentPipeServer, SingleInstancePipe};
use brex_win::system::ProtocolRegistrationService;
use brex_win::watchers::ScreenshotFolderWatcher;
use tokio::sync::mpsc;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

const HOTKEY_LAUNCHER_ID: i32 = 1;

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let log_dir = PathBuf::from(local).join("BrexSearch");
            let _ = std::fs::create_dir_all(&log_dir);
            let msg = format!("[{}] PANIC: {}\n", chrono::Utc::now().to_rfc3339(), info);
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_dir.join("crash-lite.log"))
                .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
        }
        prev(info);
    }));
}

fn main() {
    install_panic_hook();
    enable_per_monitor_v2_dpi();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--mcp-stdio") {
        BrexzenSearch::mcp::run_mcp_stdio_bridge(&args);
        return;
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let _rt_guard = rt.enter();

    let lite_pipe = format!(
        "BrexzenSearchLite_SingleInstance_{}",
        std::env::var("USERNAME").unwrap_or_else(|_| "user".to_string())
    );
    let has_smoke = args.iter().any(|a| a.starts_with("--smoke-timeout-ms="));
    let bypass_single = has_smoke || args.iter().any(|a| a == "--new-instance");
    if !bypass_single && rt.block_on(SingleInstancePipe::try_forward_to_existing(&args, Some(&lite_pipe))) {
        return;
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let smoke_data_dir = args
        .iter()
        .find_map(|a| a.strip_prefix("--smoke-data-dir="))
        .map(PathBuf::from);
    let app = AppState::initialize(smoke_data_dir);
    app.apply_cli_mcp_flags(&args);
    let cli_debug_port = args
        .iter()
        .find_map(|a| {
            a.strip_prefix("--remote-debugging-port=")
                .or_else(|| a.strip_prefix("--smoke-debug-port="))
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
    if !has_smoke {
        if let Ok(exe) = std::env::current_exe() {
            let exe_str = exe.to_string_lossy().into_owned();
            tokio::spawn(async move {
                let _ = ProtocolRegistrationService::ensure_user_capabilities_registered(&exe_str);
            });
        }
    }

    let saved_rect = {
        let g = app.inner.read().unwrap();
        g.snapshot
            .windows
            .first()
            .map(|w| (w.left, w.top, w.width, w.height, w.is_maximized))
    };

    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<HostCommand>();
    let cmd_rx = Rc::new(RefCell::new(cmd_rx));
    let host_slot: Rc<RefCell<Option<Rc<RefCell<WebViewHost>>>>> = Rc::new(RefCell::new(None));
    let pending_resize: Rc<RefCell<Option<(i32, i32, bool)>>> = Rc::new(RefCell::new(None));
    let pending_restore: Rc<RefCell<Option<(i32, i32, bool)>>> = Rc::new(RefCell::new(None));

    let app_ev = Arc::clone(&app);
    let rx_ev = Rc::clone(&cmd_rx);
    let host_ev = Rc::clone(&host_slot);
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

    let hwnd = create_main_window_with_options(
        "Brexzen Search Lite",
        saved_rect,
        false,
        Arc::new(move |ev| match ev {
            WindowEvent::Resized {
                width,
                height,
                maximized,
            } => {
                if let Some(ref h) = *host_ev.borrow() {
                    if let Ok(mut hm) = h.try_borrow_mut() {
                        hm.resize_chrome(width, height, maximized);
                    } else {
                        *pending_resize_res.borrow_mut() = Some((width, height, maximized));
                    }
                }
            }
            WindowEvent::Minimized => {
                if let Some(ref h) = *host_ev.borrow() {
                    if let Ok(mut hm) = h.try_borrow_mut() {
                        hm.on_minimized();
                    }
                }
            }
            WindowEvent::Restored {
                width,
                height,
                maximized,
            } => {
                if let Some(ref h) = *host_ev.borrow() {
                    if let Ok(mut hm) = h.try_borrow_mut() {
                        hm.on_restored(width, height, maximized);
                    } else {
                        *pending_restore_ev.borrow_mut() = Some((width, height, maximized));
                    }
                }
            }
            WindowEvent::Moved => {
                if let Some(ref h) = *host_ev.borrow() {
                    if let Ok(mut hm) = h.try_borrow_mut() {
                        hm.on_moved();
                    }
                }
            }
            WindowEvent::RestoreSettle { phase } => {
                if let Some(ref h) = *host_ev.borrow() {
                    if let Ok(mut hm) = h.try_borrow_mut() {
                        hm.on_restore_settle(phase);
                    }
                }
            }
            WindowEvent::Wake => {
                let mut post_action: Option<(windows::Win32::Foundation::HWND, PostWinAction)> = None;
                if let Some(ref h) = *host_ev.borrow() {
                    if let Ok(mut hm) = h.try_borrow_mut() {
                        let main_hwnd = hm.hwnd_main;
                        let mut deferred_sync = false;
                        let mut deferred_layout: Option<HostCommand> = None;
                        let mut deferred_focus: Vec<HostCommand> = Vec::new();
                        if let Ok(mut rx) = rx_ev.try_borrow_mut() {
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
                                    other => hm.process_command(other),
                                }
                            }
                        }
                        if let Some(layout_cmd) = deferred_layout {
                            hm.process_command(layout_cmd);
                        }
                        for focus_cmd in deferred_focus {
                            hm.process_command(focus_cmd);
                        }
                        if deferred_sync {
                            hm.process_command(HostCommand::SyncChromeUi);
                        }
                        if let Some((w, h_sz, max)) = pending_restore_wake.borrow_mut().take() {
                            hm.on_restored(w, h_sz, max);
                        } else if let Some((w, h_sz, max)) = pending_resize_wake.borrow_mut().take() {
                            hm.resize_chrome(w, h_sz, max);
                        }
                        drop(hm);
                    }
                    if let Some((main_hwnd, act)) = post_action {
                        match act {
                            PostWinAction::DragMove => {
                                drag_move_window(main_hwnd);
                                let (w, h_sz) = get_client_size(main_hwnd);
                                let max = is_window_zoomed(main_hwnd);
                                if let Ok(mut hm) = h.try_borrow_mut() {
                                    hm.resize_chrome(w, h_sz, max);
                                }
                            }
                            PostWinAction::DragResize(ht) => {
                                drag_resize_window(main_hwnd, ht);
                                let (w, h_sz) = get_client_size(main_hwnd);
                                let max = is_window_zoomed(main_hwnd);
                                if let Ok(mut hm) = h.try_borrow_mut() {
                                    hm.resize_chrome(w, h_sz, max);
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
                                if let Ok(mut hm) = h.try_borrow_mut() {
                                    hm.resize_chrome(w, h_sz, max_now);
                                }
                            },
                        }
                    }
                }
            }
            WindowEvent::LifecycleTick => {
                app_ev.run_lifecycle_maintenance();
            }
            WindowEvent::Closing => {
                if let Some(ref h) = *host_ev.borrow() {
                    if let Ok(hr) = h.try_borrow() {
                        let rect = get_window_rect_tuple(hr.hwnd_main);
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
    app.attach_host(
        cmd_tx,
        Arc::new(move || {
            wake_window(windows::Win32::Foundation::HWND(hwnd_isize as *mut _));
        }),
    );

    let host = WebViewHost::new(hwnd, Arc::clone(&app));
    *host_slot.borrow_mut() = Some(host);

    {
        let (w, h) = get_client_size(hwnd);
        let max = is_window_zoomed(hwnd);
        if let Some(ref h_inst) = *host_slot.borrow() {
            if let Ok(mut hm) = h_inst.try_borrow_mut() {
                hm.resize_chrome(w, h, max);
            }
        }
    }

    // Background Windows Integrations
    let _single_pipe = (!bypass_single).then(|| {
        let app_ipc = Arc::clone(&app);
        SingleInstancePipe::start(Some(&lite_pipe), move |incoming| {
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

    for arg in &args {
        if !arg.starts_with("--") && !arg.trim().is_empty() {
            app.open_or_navigate_tab(arg, false, false, false, None);
        }
    }

    let _sync_anchor: Mutex<()> = Mutex::new(());
    if !has_smoke {
        app.start_auto_cloud_sync_loop("webview2-lite");
        let app_upd = Arc::clone(&app);
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(4)).await;
            app_upd.check_updates_async();
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(4 * 3600));
            interval.tick().await;
            loop {
                interval.tick().await;
                app_upd.check_updates_async();
            }
        });
    }

    if let Some(ms) = args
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

    run_message_loop();

    app.stop_mcp_server();
    drop(_single_pipe);
    drop(_agent_pipe);
    if let Some(h_rc) = host_slot.borrow_mut().take() {
        if let Ok(mut hm) = h_rc.try_borrow_mut() {
            hm.close_all();
        }
        drop(h_rc);
    }
    drop(shot_watcher);
    drop(hotkey_svc);
    app.persist_all();
    rt.shutdown_timeout(std::time::Duration::from_millis(400));
    unsafe {
        CoUninitialize();
    }
    std::process::exit(0);
}
