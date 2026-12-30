//! Brexzen Search Linux native desktop binary entrypoint (GTK3 + WebKit2GTK).

use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void};
use std::path::PathBuf;
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;

use BrexzenSearch::bridge::{AppState, HostCommand, WindowCmd};
use BrexzenSearch::linux_gtk::ffi::{
    gboolean, gpointer, GtkWebKitApi, GFALSE, G_SOURCE_CONTINUE, G_SOURCE_REMOVE,
};
use BrexzenSearch::linux_gtk::host::{clear_wake_dispatcher, register_wake_dispatcher};
use BrexzenSearch::linux_gtk::{wake_gtk_loop, LinuxGtkHost};
use brex_win::hotkeys::GlobalHotKeyService;
use brex_win::ipc::{AgentPipeServer, SingleInstancePipe};
use brex_win::system::ProtocolRegistrationService;
use brex_win::watchers::ScreenshotFolderWatcher;
use tokio::sync::mpsc;

const HOTKEY_LAUNCHER_ID: i32 = 1;

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let base = std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
                PathBuf::from(home).join(".local").join("share")
            });
        let log_dir = base.join("BrexSearch");
        let _ = std::fs::create_dir_all(&log_dir);
        let msg = format!("[{}] PANIC: {}\n", chrono::Utc::now().to_rfc3339(), info);
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_dir.join("crash-linux.log"))
            .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
        prev(info);
    }));
}

fn init_gtk_display(api: &GtkWebKitApi) -> Result<(), String> {
    let mut argc: c_int = 0;
    let mut argv: *mut *mut c_char = ptr::null_mut();
    let ok = unsafe { (api.gtk_init_check)(&mut argc, &mut argv) };
    if ok == GFALSE {
        return Err(
            "Unable to open X11 or Wayland display. Ensure DISPLAY or WAYLAND_DISPLAY is set."
                .to_string(),
        );
    }
    Ok(())
}

fn main() {
    install_panic_hook();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("Brexzen Search Linux v{}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--mcp-stdio") {
        BrexzenSearch::mcp::run_mcp_stdio_bridge(&args);
        return;
    }

    let api = match GtkWebKitApi::load() {
        Ok(loaded) => Arc::new(loaded),
        Err(err) => {
            eprintln!("Brexzen Search failed to start GTK3/WebKitGTK runtime:\n{err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = init_gtk_display(&api) {
        eprintln!("Brexzen Search startup error: {err}");
        std::process::exit(1);
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let _rt_guard = rt.enter();

    let pipe_name = format!(
        "BrexzenSearchLinux_SingleInstance_{}",
        std::env::var("USER").unwrap_or_else(|_| "user".to_string())
    );
    let has_smoke = args.iter().any(|a| a.starts_with("--smoke-timeout-ms="));
    let bypass_single = has_smoke || args.iter().any(|a| a == "--new-instance");

    if !bypass_single
        && rt.block_on(SingleInstancePipe::try_forward_to_existing(&args, Some(&pipe_name)))
    {
        return;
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
    if let Some(port) = active_debug_port {
        let http_endpoint = format!("127.0.0.1:{port}");
        let inspector_port = if port < 65535 { port + 1 } else { port - 1 };
        let inspector_endpoint = format!("127.0.0.1:{inspector_port}");
        // Must be set before WebKitWebContext initializes so WebKitGTK opens Remote Inspector server.
        std::env::set_var("WEBKIT_INSPECTOR_HTTP_SERVER", &http_endpoint);
        std::env::set_var("WEBKIT_INSPECTOR_SERVER", &inspector_endpoint);
        app.inner.write().unwrap().remote_debug_active_port = Some(port);
    }

    if !has_smoke {
        if let Ok(exe) = std::env::current_exe() {
            let _ = ProtocolRegistrationService::ensure_user_capabilities_registered(
                &exe.to_string_lossy(),
            );
        }
    }

    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<HostCommand>();
    let cmd_rx = Rc::new(RefCell::new(cmd_rx));

    let host = LinuxGtkHost::new(Arc::clone(&api), Arc::clone(&app));
    register_wake_dispatcher(Arc::clone(&api), Rc::clone(&host), Rc::clone(&cmd_rx));
    app.attach_host(cmd_tx, Arc::new(wake_gtk_loop));

    // Lifecycle maintenance timer (every 60s on GTK main thread)
    unsafe extern "C" fn on_lifecycle_tick(user_data: gpointer) -> gboolean {
        if !user_data.is_null() {
            let app_ref = &*(user_data as *const AppState);
            app_ref.run_lifecycle_maintenance();
        }
        G_SOURCE_CONTINUE
    }
    let lifecycle_ptr = Arc::into_raw(Arc::clone(&app)) as gpointer;
    unsafe {
        (api.g_timeout_add)(60_000, on_lifecycle_tick, lifecycle_ptr);
    }

    // Background Linux Integrations
    let app_ipc = Arc::clone(&app);
    let _single_pipe = if !bypass_single && smoke_data_dir.is_none() {
        Some(SingleInstancePipe::start(Some(&pipe_name), move |incoming| {
            let incoming_private = incoming.iter().any(|a| a == "--private");
            let mut opened = false;
            for arg in incoming {
                if arg.starts_with("--") || arg.trim().is_empty() {
                    continue;
                }
                app_ipc.open_or_navigate_tab(&arg, true, incoming_private, false, None);
                opened = true;
            }
            if incoming_private && !opened {
                app_ipc.open_or_navigate_tab("about:blank", true, true, false, None);
            } else if !opened {
                app_ipc.emit(HostCommand::WindowAction(WindowCmd::ActivateMain));
            }
        }))
    } else {
        None
    };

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

    let start_private = args.iter().any(|a| a == "--private");
    let mut opened_initial = false;
    for arg in &args {
        if !arg.starts_with("--") && !arg.trim().is_empty() {
            app.open_or_navigate_tab(arg, opened_initial, start_private, false, None);
            opened_initial = true;
        }
    }
    if start_private && !opened_initial {
        app.open_or_navigate_tab("about:blank", true, true, false, None);
    }

    if !has_smoke {
        app.start_auto_cloud_sync_loop("linux-webkitgtk");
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

    // Run GTK3 main loop until Destroy / QuitApplication calls gtk_main_quit.
    unsafe {
        (api.gtk_main)();
    }

    // Shutdown cleanly
    app.stop_mcp_server();
    clear_wake_dispatcher();
    drop(_single_pipe);
    drop(_agent_pipe);
    drop(shot_watcher);
    drop(hotkey_svc);
    if let Ok(mut hm) = host.try_borrow_mut() {
        hm.close_all();
    }
    drop(host);
    app.persist_all();
    rt.shutdown_timeout(std::time::Duration::from_millis(400));
    unsafe {
        drop(Arc::from_raw(lifecycle_ptr as *const AppState));
    }
    let _ = ptr::null::<c_void>();
}
