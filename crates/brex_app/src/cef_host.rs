use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, RwLock,
};

use brex_browser::compute_storage_key;
use brex_chromium::{
    pump_cef_work, ChromiumHost, SecurityPolicySnapshot, SharedAssetRegistry, ShellAsset,
    ShellAssetProvider, BREX_SHELL_ORIGIN,
};
use brex_core::security::PromptInjectionDetector;
use brex_ipc::{CaptureMode, EngineCommand, EngineEvent, PaneLayoutSpec, RectBounds};
use brex_win::ipc::AgentPageSnapshot;
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetParent, IsIconic, IsWindow, IsZoomed, SetForegroundWindow, ShowWindow,
    SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
};

use crate::bridge::{AppState, HostCommand, WindowCmd};
use crate::ui::{resolve_frontend_asset, SEARCH_ICON_PNG};
use crate::win32::{
    apply_dwm_appearance, drag_move_window, drag_resize_window, force_redraw_tree, get_client_size,
    get_window_rect_tuple, schedule_restore_settle, style_devtools_popup, toggle_fullscreen,
};

/// Serves embedded browser shell assets (`brex://app/...`) and cached favicons from SQLite.
pub struct BrexShellAssetProvider {
    pub app: Arc<AppState>,
}

impl ShellAssetProvider for BrexShellAssetProvider {
    fn resolve(&self, path: &str, query: &str) -> Option<ShellAsset> {
        let normalized = if path.is_empty() || path == "/" {
            "/index.html"
        } else {
            path
        };
        match normalized {
            "/icon.png" => Some(ShellAsset::ok(SEARCH_ICON_PNG.to_vec(), "image/png")),
            "/favicon" => {
                let host = url::form_urlencoded::parse(query.as_bytes())
                    .find(|(k, _)| k == "host")
                    .map(|(_, v)| v.into_owned())
                    .unwrap_or_default();
                let dark = brex_win::system::is_look_dark(
                    self.app.inner.read().unwrap().settings.look,
                );
                if let Some(bytes) = self.app.favicons.get_icon(&host, dark) {
                    Some(ShellAsset::ok(bytes, "image/png"))
                } else {
                    Some(ShellAsset::ok(
                        fallback_monogram_svg(&host).into_bytes(),
                        "image/svg+xml; charset=utf-8",
                    ))
                }
            }
            other => {
                resolve_frontend_asset(other)
                    .or_else(|| resolve_frontend_asset("/index.html"))
                    .map(|(bytes, mime)| ShellAsset::ok(bytes.to_vec(), mime))
            }
        }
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
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\"><rect width=\"32\" height=\"32\" rx=\"8\" fill=\"hsl({hue},48%,36%)\"/><text x=\"16\" y=\"21\" text-anchor=\"middle\" font-family=\"Segoe UI,sans-serif\" font-size=\"16\" font-weight=\"600\" fill=\"#fff\">{ch}</text></svg>"
    )
}

enum PendingEvalKind {
    AiSnapshot,
    Translate(Uuid, String),
    AgentRead(oneshot::Sender<Option<AgentPageSnapshot>>),
    AgentWait(oneshot::Sender<bool>),
    AgentAct(oneshot::Sender<(bool, String)>),
    AgentEval(oneshot::Sender<Result<String, String>>),
}

fn decode_base64_simple(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// Bridges BrexSearch's `AppState` (`HostCommand`s + Win32 windowing) onto Chromium CEF (`ChromiumHost`).
pub struct CefBrowserBridge {
    pub hwnd_main: HWND,
    pub app: Arc<AppState>,
    pub cef_host: ChromiumHost,
    pub policy: Arc<RwLock<SecurityPolicySnapshot>>,
    pending_evals: HashMap<u64, PendingEvalKind>,
    pending_screenshots: std::collections::HashSet<Uuid>,
    next_eval_id: AtomicU64,
    shell_initialized: bool,
    open_tabs_created: HashMap<Uuid, String>,
    closing_devtools: std::collections::HashSet<Uuid>,
    pending_devtools_reopen: HashMap<Uuid, (Option<i32>, Option<i32>, bool, Option<RectBounds>)>,
}

impl CefBrowserBridge {
    pub fn new(
        hwnd_main: HWND,
        app: Arc<AppState>,
        assets: SharedAssetRegistry,
        event_tx: mpsc::UnboundedSender<EngineEvent>,
        wake_ui: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let root_cache = app.data_manager.root_path.join("CefData");
        let policy = Arc::new(RwLock::new(Self::build_policy(&app)));
        let scripts: Vec<String> = brex_win::scripts::all_document_created_scripts()
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let cef_host = ChromiumHost::new(
            hwnd_main,
            root_cache,
            assets,
            event_tx,
            wake_ui,
            Arc::clone(&policy),
            Arc::new(scripts),
        );
        Self {
            hwnd_main,
            app,
            cef_host,
            policy,
            pending_evals: HashMap::new(),
            pending_screenshots: std::collections::HashSet::new(),
            next_eval_id: AtomicU64::new(1),
            shell_initialized: false,
            open_tabs_created: HashMap::new(),
            closing_devtools: std::collections::HashSet::new(),
            pending_devtools_reopen: HashMap::new(),
        }
    }

    #[inline]
    fn to_ipc_rect(r: crate::bridge::RectSpec) -> RectBounds {
        RectBounds {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }

    fn build_policy(app: &AppState) -> SecurityPolicySnapshot {
        let g = app.inner.read().unwrap();
        SecurityPolicySnapshot {
            shield_enabled: g.settings.shield_enabled,
            shield_disabled_hosts: g.settings.shield_disabled_hosts.clone(),
            strip_tracking_params: g.settings.remove_click_trackers,
            send_gpc: g.settings.send_global_privacy_control,
            https_first: g.settings.try_https_first,
            downloads_folder: std::path::PathBuf::from(&g.settings.downloads_folder),
            ask_where_to_save: g.settings.ask_where_to_save,
            allow_notifications_prompt: g.settings.allow_sites_to_ask_notifications,
        }
    }

    pub fn sync_policy(&self) {
        *self.policy.write().unwrap() = Self::build_policy(&self.app);
    }

    pub fn resize_chrome(&mut self, width: i32, height: i32, maximized: bool) {
        self.cef_host.resize_shell(width, height);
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
        pump_cef_work();
    }

    pub fn on_minimized(&mut self) {
        self.cef_host.set_minimized(true);
    }

    pub fn on_restored(&mut self, width: i32, height: i32, maximized: bool) {
        {
            let mut g = self.app.inner.write().unwrap();
            g.is_maximized = maximized;
        }
        self.cef_host.restore_from_minimize(width, height);
        schedule_restore_settle(self.hwnd_main);
        force_redraw_tree(self.hwnd_main);
        self.app.emit_layout_sync();
        self.app.emit(HostCommand::SyncChromeUi);
        pump_cef_work();
    }

    pub fn on_restore_settle(&mut self, phase: u8) {
        self.cef_host.settle_restore_frame(phase);
        force_redraw_tree(self.hwnd_main);
        if phase >= 2 {
            self.app.emit_layout_sync();
            self.app.emit(HostCommand::SyncChromeUi);
        }
        pump_cef_work();
    }

    pub fn process_command(&mut self, cmd: HostCommand) {
        match cmd {
            HostCommand::SyncChromeUi => {
                self.sync_policy();
                let (look, glass, style) = {
                    let g = self.app.inner.read().unwrap();
                    (g.settings.look, g.settings.glass_enabled, g.settings.glass_style)
                };
                apply_dwm_appearance(self.hwnd_main, look, glass, style);
                let payload = self.app.compute_state_json().to_string();
                self.cef_host
                    .execute_command(EngineCommand::PushShellState { payload_json: payload });
            }
            HostCommand::PushChromeJson(val) => {
                self.cef_host.execute_command(EngineCommand::PushShellState {
                    payload_json: val.to_string(),
                });
            }
            HostCommand::FocusChrome => {
                self.cef_host.execute_command(EngineCommand::FocusShell);
            }
            HostCommand::DeliverOmniboxResults {
                request_id,
                results,
            } => {
                self.cef_host
                    .execute_command(EngineCommand::DeliverOmniboxResults {
                        request_id,
                        results,
                    });
            }
            HostCommand::EnsureTabLoaded {
                tab_id,
                space_id,
                profile_id,
                url,
                is_private,
                reload_from_origin,
            } => {
                let shares_sign_ins = {
                    let g = self.app.inner.read().unwrap();
                    g.snapshot
                        .spaces
                        .iter()
                        .find(|s| s.id == space_id)
                        .map(|s| s.shares_sign_ins)
                        .unwrap_or(true)
                };
                if !self.open_tabs_created.contains_key(&tab_id) {
                    let victim: Option<Uuid> = {
                        let g = self.app.inner.read().unwrap();
                        let max_live = g.settings.performance_profile.max_live_tabs();
                        if self.open_tabs_created.len() >= max_live {
                            let active_split_id = g
                                .active_tab_id
                                .and_then(|aid| g.snapshot.tabs.iter().find(|t| t.id == aid))
                                .and_then(|t| t.split_id);
                            let mut candidates: Vec<(Uuid, chrono::DateTime<chrono::Utc>)> = self
                                .open_tabs_created
                                .keys()
                                .filter(|&&id| id != tab_id && Some(id) != g.active_tab_id)
                                .filter_map(|&id| {
                                    g.snapshot.tabs.iter().find(|t| t.id == id).and_then(|t| {
                                        let in_active_split =
                                            active_split_id.is_some() && t.split_id == active_split_id;
                                        if !t.is_pinned
                                            && !t.is_playing_audio
                                            && !t.has_unsaved_draft
                                            && !t.is_agent_owned
                                            && !t.keep_awake
                                            && !in_active_split
                                        {
                                            Some((id, t.last_active_utc))
                                        } else {
                                            None
                                        }
                                    })
                                })
                                .collect();
                            candidates.sort_by_key(|&(_, ts)| ts);
                            candidates.first().map(|&(id, _)| id)
                        } else {
                            None
                        }
                    };
                    if let Some(vid) = victim {
                        self.open_tabs_created.remove(&vid);
                        self.closing_devtools.remove(&vid);
                        self.pending_devtools_reopen.remove(&vid);
                        self.cef_host
                            .execute_command(EngineCommand::SuspendTab { tab_id: vid });
                        if let Some(t) = self
                            .app
                            .inner
                            .write()
                            .unwrap()
                            .snapshot
                            .tabs
                            .iter_mut()
                            .find(|t| t.id == vid)
                        {
                            t.is_sleeping = true;
                        }
                    }
                }
                let storage_key =
                    compute_storage_key(profile_id, space_id, shares_sign_ins, is_private);
                self.open_tabs_created.insert(tab_id, url.clone());
                self.cef_host.execute_command(EngineCommand::EnsureTab {
                    tab_id,
                    profile_id,
                    space_id,
                    storage_key,
                    is_private,
                    url,
                    reload_from_origin,
                });
            }
            HostCommand::CloseTabWebView { tab_id } => {
                self.open_tabs_created.remove(&tab_id);
                self.closing_devtools.remove(&tab_id);
                self.pending_devtools_reopen.remove(&tab_id);
                self.cef_host.execute_command(EngineCommand::CloseTab { tab_id });
            }
            HostCommand::DiscardTabWebView { tab_id } | HostCommand::TrySuspendTab { tab_id } => {
                self.open_tabs_created.remove(&tab_id);
                self.cef_host.execute_command(EngineCommand::SuspendTab { tab_id });
            }
            HostCommand::ResumeTab { .. } => {}
            HostCommand::CaptureTabPreview { tab_id } => {
                self.cef_host
                    .execute_command(EngineCommand::CaptureTabPreview { tab_id });
            }
            HostCommand::ExecuteTabScript { tab_id, script } => {
                self.cef_host
                    .execute_command(EngineCommand::ExecuteScript { tab_id, script });
            }
            HostCommand::FindInPage {
                tab_id,
                query,
                forward,
                reset,
            } => {
                self.cef_host.execute_command(EngineCommand::FindInPage {
                    tab_id,
                    query,
                    forward,
                    reset,
                });
            }
            HostCommand::TabGoBack { tab_id } => {
                self.cef_host.execute_command(EngineCommand::GoBack { tab_id });
            }
            HostCommand::TabGoForward { tab_id } => {
                self.cef_host.execute_command(EngineCommand::GoForward { tab_id });
            }
            HostCommand::TabReload {
                tab_id,
                ignore_cache,
            } => {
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
                    t.is_loading = true;
                    t.load_error = None;
                }
                self.cef_host.execute_command(EngineCommand::Reload {
                    tab_id,
                    ignore_cache,
                });
                self.app.emit(HostCommand::SyncChromeUi);
            }
            HostCommand::StopTabLoading { tab_id } => {
                self.cef_host.execute_command(EngineCommand::Stop { tab_id });
            }
            HostCommand::SetTabMuted { tab_id, muted } => {
                self.cef_host
                    .execute_command(EngineCommand::SetMuted { tab_id, muted });
            }
            HostCommand::SetTabZoom { tab_id, zoom } => {
                self.cef_host
                    .execute_command(EngineCommand::SetZoom { tab_id, zoom });
            }
            HostCommand::OpenDevTools {
                tab_id,
                open_console: _,
                docked,
                dock_rect,
            } => {
                let ipc_rect = dock_rect.map(Self::to_ipc_rect);
                if self.closing_devtools.contains(&tab_id) {
                    self.pending_devtools_reopen
                        .insert(tab_id, (None, None, docked, ipc_rect));
                } else {
                    self.cef_host.execute_command(EngineCommand::OpenDevTools {
                        tab_id,
                        inspect_x: None,
                        inspect_y: None,
                        docked,
                        dock_rect: ipc_rect,
                    });
                }
            }
            HostCommand::CloseDevTools { tab_id } => {
                self.pending_devtools_reopen.remove(&tab_id);
                self.closing_devtools.insert(tab_id);
                self.cef_host
                    .execute_command(EngineCommand::CloseDevTools { tab_id });
            }
            HostCommand::ExportTabPdf { tab_id, dest_path } => {
                self.cef_host
                    .execute_command(EngineCommand::ExportPdf { tab_id, dest_path });
            }
            HostCommand::PrintTab { tab_id } => {
                self.cef_host.execute_command(EngineCommand::PrintTab { tab_id });
            }
            HostCommand::UpdateLayout {
                panes,
                peek,
                side_panel,
                devtools,
                modal_hides_tabs,
                cutouts,
            } => {
                let ipc_panes = panes
                    .into_iter()
                    .map(|p| PaneLayoutSpec {
                        tab_id: p.tab_id,
                        rect: Self::to_ipc_rect(p.rect),
                        active: p.active,
                    })
                    .collect();
                let ipc_peek = peek.map(|(u, r)| (u, Self::to_ipc_rect(r)));
                let ipc_sp = side_panel.map(|(u, r)| (u, Self::to_ipc_rect(r)));
                let ipc_dt = devtools.map(|(tid, r)| (tid, Self::to_ipc_rect(r)));
                let ipc_cutouts = cutouts.into_iter().map(Self::to_ipc_rect).collect();
                self.cef_host.execute_command(EngineCommand::UpdateLayout {
                    panes: ipc_panes,
                    peek: ipc_peek,
                    side_panel: ipc_sp,
                    devtools: ipc_dt,
                    modal_hides_tabs,
                    cutouts: ipc_cutouts,
                });
            }
            HostCommand::FocusTab { tab_id } => {
                self.cef_host.execute_command(EngineCommand::FocusTab { tab_id });
            }
            HostCommand::OpenLittleWindow { url, .. } | HostCommand::OpenFloatWindow { url, .. } => {
                self.app.open_or_navigate_tab(&url, true, false, false, None);
            }
            HostCommand::ControlDownload {
                download_id,
                action,
            } => {
                self.cef_host
                    .execute_command(EngineCommand::ControlDownload { download_id, action });
            }
            HostCommand::ToggleGlobalLauncher => {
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
                self.cef_host.execute_command(EngineCommand::PushShellState {
                    payload_json: json!({ "type": "ui_action", "action": "open_omnibox", "newTab": true })
                        .to_string(),
                });
                self.cef_host.execute_command(EngineCommand::FocusShell);
            }
            HostCommand::WindowAction(wcmd) => match wcmd {
                WindowCmd::Minimize => unsafe {
                    let _ = ShowWindow(self.hwnd_main, SW_MINIMIZE);
                },
                WindowCmd::MaximizeRestore => unsafe {
                    let is_max = IsZoomed(self.hwnd_main).as_bool();
                    let _ = ShowWindow(
                        self.hwnd_main,
                        if is_max { SW_RESTORE } else { SW_MAXIMIZE },
                    );
                    let (w, h) = get_client_size(self.hwnd_main);
                    let is_max_now = IsZoomed(self.hwnd_main).as_bool();
                    self.resize_chrome(w, h, is_max_now);
                },
                WindowCmd::DragMove => {
                    drag_move_window(self.hwnd_main);
                    let (w, h) = get_client_size(self.hwnd_main);
                    let is_max_now = unsafe { IsZoomed(self.hwnd_main).as_bool() };
                    self.resize_chrome(w, h, is_max_now);
                }
                WindowCmd::DragResize(hit) => {
                    drag_resize_window(self.hwnd_main, hit);
                    let (w, h) = get_client_size(self.hwnd_main);
                    let is_max_now = unsafe { IsZoomed(self.hwnd_main).as_bool() };
                    self.resize_chrome(w, h, is_max_now);
                }
                WindowCmd::ToggleFullscreen => {
                    let fs = toggle_fullscreen(self.hwnd_main);
                    self.app.inner.write().unwrap().is_fullscreen = fs;
                    let (w, h) = get_client_size(self.hwnd_main);
                    let is_max_now = unsafe { IsZoomed(self.hwnd_main).as_bool() };
                    self.resize_chrome(w, h, is_max_now);
                    self.app.emit_layout_sync();
                    self.app.emit(HostCommand::SyncChromeUi);
                }
                WindowCmd::Close => unsafe {
                    let _ = DestroyWindow(self.hwnd_main);
                },
                WindowCmd::ActivateMain => unsafe {
                    let was_iconic = IsIconic(self.hwnd_main).as_bool();
                    if was_iconic {
                        let _ = ShowWindow(self.hwnd_main, SW_RESTORE);
                        schedule_restore_settle(self.hwnd_main);
                    } else {
                        let _ = ShowWindow(self.hwnd_main, SW_SHOW);
                    }
                    let _ = SetForegroundWindow(self.hwnd_main);
                },
            },
            HostCommand::QuitApplication => {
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
                unsafe {
                    let _ = DestroyWindow(self.hwnd_main);
                }
            }
            HostCommand::ShowOpenFileDialog => {
                self.app.pick_and_open_document();
            }
            HostCommand::AgentReadPage { tab_id, reply } => {
                let req_id = self.next_eval_id.fetch_add(1, Ordering::SeqCst);
                self.pending_evals
                    .insert(req_id, PendingEvalKind::AgentRead(reply));
                self.cef_host.execute_command(EngineCommand::EvaluateScript {
                    tab_id,
                    request_id: req_id,
                    script: "({url:location.href,title:document.title,text:((v)=>typeof v==='string'?v:(v?.text??''))(window.__search?.extractPageContent?.(30000)??document.body?.innerText??'')})".to_string(),
                });
            }
            HostCommand::AgentWaitFor {
                tab_id,
                selector,
                text,
                reply,
                ..
            } => {
                let req_id = self.next_eval_id.fetch_add(1, Ordering::SeqCst);
                self.pending_evals
                    .insert(req_id, PendingEvalKind::AgentWait(reply));
                let sel_js = serde_json::to_string(&selector).unwrap_or("null".into());
                let txt_js = serde_json::to_string(&text).unwrap_or("null".into());
                self.cef_host.execute_command(EngineCommand::EvaluateScript {
                    tab_id,
                    request_id: req_id,
                    script: format!(
                        "Boolean(window.__search?.agentQueryMatch?.({sel_js},{txt_js}))"
                    ),
                });
            }
            HostCommand::AgentAct {
                tab_id,
                action,
                selector,
                value,
                reply,
            } => {
                let req_id = self.next_eval_id.fetch_add(1, Ordering::SeqCst);
                self.pending_evals
                    .insert(req_id, PendingEvalKind::AgentAct(reply));
                let act_js = serde_json::to_string(&action).unwrap_or("\"\"".into());
                let sel_js = serde_json::to_string(&selector).unwrap_or("\"\"".into());
                let val_js = serde_json::to_string(&value).unwrap_or("null".into());
                self.cef_host.execute_command(EngineCommand::EvaluateScript {
                    tab_id,
                    request_id: req_id,
                    script: format!(
                        "(window.__search?.agentAct?.({act_js},{sel_js},{val_js})??{{ok:false,message:'Helper not loaded'}})"
                    ),
                });
            }
            HostCommand::AgentEvalJs {
                tab_id,
                script,
                reply,
            } => {
                let req_id = self.next_eval_id.fetch_add(1, Ordering::SeqCst);
                self.pending_evals
                    .insert(req_id, PendingEvalKind::AgentEval(reply));
                let src_json = serde_json::to_string(&script).unwrap_or_else(|_| "\"\"".into());
                let wrapped = format!(
                    "(()=>{{try{{const __r=(0,eval)({src_json});return Promise.resolve(__r).then((v)=>({{__brexEvalOk:true,__brexValue:v===undefined?null:v}}),(e)=>({{__brexEvalOk:false,__brexError:String(e&&(e.stack||e.message)||e)}}));}}catch(e){{return {{__brexEvalOk:false,__brexError:String(e&&(e.stack||e.message)||e)}};}}}})()"
                );
                self.cef_host.execute_command(EngineCommand::EvaluateScript {
                    tab_id,
                    request_id: req_id,
                    script: wrapped,
                });
            }
            HostCommand::ApplyDuskAllTabs => {
                let (dusk_on, disabled_hosts, tab_urls): (bool, Vec<String>, Vec<(Uuid, String)>) = {
                    let g = self.app.inner.read().unwrap();
                    let on = !g.dusk_paused && g.settings.darken_light_pages;
                    let list = g.settings.dusk_disabled_hosts.clone();
                    let pairs = self
                        .open_tabs_created
                        .keys()
                        .filter_map(|id| {
                            g.snapshot
                                .tabs
                                .iter()
                                .find(|t| t.id == *id)
                                .map(|t| (*id, t.url.clone()))
                        })
                        .collect();
                    (on, list, pairs)
                };
                for (id, u) in tab_urls {
                    let host = url::Url::parse(&u)
                        .ok()
                        .and_then(|p| p.host_str().map(str::to_string))
                        .unwrap_or_default();
                    let site_on = dusk_on && !disabled_hosts.iter().any(|h| h.eq_ignore_ascii_case(&host));
                    self.cef_host.execute_command(EngineCommand::ExecuteScript {
                        tab_id: id,
                        script: format!("window.__search?.setDusk?.({site_on});"),
                    });
                }
                let tids: Vec<(Uuid, String)> = self
                    .app
                    .inner
                    .read()
                    .unwrap()
                    .snapshot
                    .tabs
                    .iter()
                    .filter(|t| self.open_tabs_created.contains_key(&t.id))
                    .map(|t| (t.id, t.url.clone()))
                    .collect();
                for (id, u) in tids {
                    let js = self.app.build_navigation_completed_script(id, &u);
                    self.cef_host
                        .execute_command(EngineCommand::ExecuteScript { tab_id: id, script: js });
                }
            }
            HostCommand::CaptureTabScreenshot { tab_id } => {
                if tab_id.is_nil() {
                    self.pending_screenshots.insert(tab_id);
                    self.cef_host
                        .execute_command(EngineCommand::CaptureTabPreview { tab_id });
                } else {
                    self.cef_host.execute_command(EngineCommand::CapturePageScreenshot {
                        tab_id,
                        mode: CaptureMode::Visible,
                        clip: None,
                    });
                }
            }
            HostCommand::CapturePageScreenshot { tab_id, mode, clip } => {
                self.cef_host.execute_command(EngineCommand::CapturePageScreenshot {
                    tab_id,
                    mode,
                    clip,
                });
            }
            HostCommand::TranslateTab { tab_id, target_lang } => {
                let req_id = self.next_eval_id.fetch_add(1, Ordering::SeqCst);
                self.pending_evals
                    .insert(req_id, PendingEvalKind::Translate(tab_id, target_lang));
                self.cef_host.execute_command(EngineCommand::EvaluateScript {
                    tab_id,
                    request_id: req_id,
                    script: "(document.body?.innerText?.slice(0,2400)??'')".to_string(),
                });
            }
            HostCommand::RefreshAiPageContext { tab_id } => {
                let tab_url = self
                    .app
                    .inner
                    .read()
                    .unwrap()
                    .snapshot
                    .tabs
                    .iter()
                    .find(|t| t.id == tab_id)
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                let low = tab_url.to_ascii_lowercase();
                if low.starts_with("file://") && low.ends_with(".pdf") {
                    self.app.sync_pdf_ai_context_if_needed(tab_id, &tab_url);
                    return;
                }
                if self.open_tabs_created.contains_key(&tab_id) {
                    let req_id = self.next_eval_id.fetch_add(1, Ordering::SeqCst);
                    self.pending_evals.insert(req_id, PendingEvalKind::AiSnapshot);
                    self.cef_host.execute_command(EngineCommand::EvaluateScript {
                        tab_id,
                        request_id: req_id,
                        script: "((v)=>typeof v==='string'?v:(v?.text??''))(window.__search?.extractPageContent?.(16000)??document.body?.innerText?.slice(0,16000)??'')".to_string(),
                    });
                }
            }
        }
    }

    pub fn handle_engine_event(&mut self, ev: EngineEvent) {
        match ev {
            EngineEvent::EngineReady => {
                if !self.shell_initialized {
                    self.shell_initialized = true;
                    self.cef_host.initialize_shell(BREX_SHELL_ORIGIN);
                }
            }
            EngineEvent::ShellReady => {
                self.app.emit_layout_sync();
                self.app.emit(HostCommand::SyncChromeUi);
            }
            EngineEvent::ShellMessage { raw_json } => {
                self.app.handle_webview_message(&raw_json, None);
            }
            EngineEvent::PageMessage { tab_id, raw_json } => {
                self.app.handle_page_webview_message(&raw_json, tab_id);
            }
            EngineEvent::TabNavigationStarting { tab_id, url, .. } => {
                self.app.reset_blocked_count(tab_id);
                {
                    let mut g = self.app.inner.write().unwrap();
                    g.tab_detected_media.remove(&tab_id);
                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                        t.is_loading = true;
                        t.load_error = None;
                        if !url.is_empty() {
                            if t.url != url {
                                t.is_reader_mode = false;
                            }
                            t.url = url;
                        }
                    }
                }
                self.app.emit(HostCommand::SyncChromeUi);
            }
            EngineEvent::TabAddressChanged { tab_id, url } => {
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
                    if !url.is_empty() && !url.starts_with("about:") {
                        if t.url != url {
                            t.is_reader_mode = false;
                        }
                        t.url = url;
                    }
                }
                self.app.emit(HostCommand::SyncChromeUi);
            }
            EngineEvent::TabTitleChanged { tab_id, title } => {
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
                    if !title.trim().is_empty() {
                        t.title = title;
                    }
                }
                self.app.emit(HostCommand::SyncChromeUi);
            }
            EngineEvent::TabLoadingStateChanged {
                tab_id,
                is_loading,
                can_go_back,
                can_go_forward,
            } => {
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
                    t.is_loading = is_loading;
                    t.can_go_back = can_go_back;
                    t.can_go_forward = can_go_forward;
                }
                self.app.emit(HostCommand::SyncChromeUi);
            }
            EngineEvent::TabNavigationCompleted {
                tab_id,
                url,
                error_code,
                error_text,
                ..
            } => {
                let mut recorded_title = String::new();
                let mut should_hist = false;
                {
                    let mut g = self.app.inner.write().unwrap();
                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                        t.is_loading = false;
                        if let Some(code) = error_code {
                            if code != -3 {
                                // Ignore ERR_ABORTED (-3) triggered by rapid navigation replacement
                                t.load_error = Some(
                                    error_text.unwrap_or_else(|| {
                                        format!("We ran into trouble opening this page (CEF {code}).")
                                    }),
                                );
                            }
                        } else {
                            t.load_error = None;
                            recorded_title = t.title.clone();
                            should_hist = !t.is_private;
                        }
                    }
                }
                if should_hist && !url.is_empty() {
                    self.app.record_history_visit(&url, &recorded_title);
                }
                if error_code.is_none() && !url.is_empty() {
                    let post_js = self.app.build_navigation_completed_script(tab_id, &url);
                    self.cef_host
                        .execute_command(EngineCommand::ExecuteScript { tab_id, script: post_js });

                    let req_id = self.next_eval_id.fetch_add(1, Ordering::SeqCst);
                    self.pending_evals.insert(req_id, PendingEvalKind::AiSnapshot);
                    self.cef_host.execute_command(EngineCommand::EvaluateScript {
                        tab_id,
                        request_id: req_id,
                        script: "((v)=>typeof v==='string'?v:(v?.text??''))(window.__search?.extractPageContent?.(16000)??document.body?.innerText?.slice(0,16000)??'')".to_string(),
                    });
                }
                self.app.emit_layout_sync();
                self.app.persist_snapshot();
                self.app.emit(HostCommand::SyncChromeUi);
            }
            EngineEvent::TabFindResult {
                count,
                active_ordinal,
                ..
            } => {
                self.cef_host.execute_command(EngineCommand::PushShellState {
                    payload_json: json!({
                        "type": "find_results",
                        "count": count,
                        "activeIndex": active_ordinal,
                    })
                    .to_string(),
                });
            }
            EngineEvent::BlockedTracker { tab_id, .. } => {
                self.app.record_blocked_request(tab_id);
            }
            EngineEvent::NewWindowRequested {
                source_tab_id,
                target_url,
                ..
            } => {
                let is_private = self
                    .app
                    .inner
                    .read()
                    .unwrap()
                    .snapshot
                    .tabs
                    .iter()
                    .find(|t| t.id == source_tab_id)
                    .map(|t| t.is_private)
                    .unwrap_or(false);
                self.app
                    .open_or_navigate_tab(&target_url, true, is_private, false, None);
            }
            EngineEvent::DownloadStarted {
                download_id,
                url,
                file_name,
                destination_path,
                total_bytes,
            } => {
                let mut g = self.app.inner.write().unwrap();
                g.snapshot.downloads.insert(
                    0,
                    brex_core::models::DownloadEntry {
                        id: download_id,
                        file_name,
                        source_url: url,
                        destination_path,
                        completed_bytes: 0,
                        total_bytes: total_bytes.max(0) as u64,
                        state: brex_core::models::DownloadState::Downloading,
                        error_description: None,
                        started_utc: chrono::Utc::now(),
                        is_screenshot: false,
                    },
                );
                g.transient_toast = Some("Download started".into());
                drop(g);
                self.app.emit(HostCommand::SyncChromeUi);
            }
            EngineEvent::DownloadUpdated {
                download_id,
                received_bytes,
                total_bytes,
                state,
                ..
            } => {
                let mut persist = false;
                if let Some(d) = self
                    .app
                    .inner
                    .write()
                    .unwrap()
                    .snapshot
                    .downloads
                    .iter_mut()
                    .find(|d| d.id == download_id)
                {
                    d.completed_bytes = d.completed_bytes.max(received_bytes.max(0) as u64);
                    d.total_bytes = (total_bytes.max(0) as u64).max(d.total_bytes);
                    if d.state != brex_core::models::DownloadState::Cancelled
                        || state == brex_core::models::DownloadState::Cancelled
                    {
                        d.state = state;
                    }
                    persist = matches!(
                        d.state,
                        brex_core::models::DownloadState::Completed
                            | brex_core::models::DownloadState::Cancelled
                            | brex_core::models::DownloadState::Failed
                    );
                }
                if persist {
                    self.app.persist_snapshot();
                }
                self.app.emit(HostCommand::SyncChromeUi);
            }
            EngineEvent::ScriptResult {
                tab_id,
                request_id,
                result_json,
            } => {
                let Some(kind) = self.pending_evals.remove(&request_id) else {
                    return;
                };
                let raw_parsed = result_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<Value>(s).ok());
                let val = raw_parsed
                    .as_ref()
                    .and_then(|v| v.get("result").and_then(|r| r.get("value")).cloned());
                match kind {
                    PendingEvalKind::AiSnapshot => {
                        if let Some(text) = val.as_ref().and_then(|v| v.as_str()).map(str::to_string) {
                            let warn = PromptInjectionDetector::contains_injection_attempt(&text);
                            let mut g = self.app.inner.write().unwrap();
                            let (u, t) = g
                                .snapshot
                                .tabs
                                .iter()
                                .find(|x| x.id == tab_id)
                                .map(|x| (x.url.clone(), x.display_title().to_string()))
                                .unwrap_or_default();
                            if g.last_page_snapshots.len() >= 8 {
                                if let Some(first_k) = g.last_page_snapshots.keys().next().copied() {
                                    g.last_page_snapshots.remove(&first_k);
                                }
                            }
                            g.last_page_snapshots.insert(tab_id, (u.clone(), t.clone(), text.clone()));
                            if g.active_tab_id == Some(tab_id) {
                                g.ai_page_context_title = t;
                                g.ai_page_context_url = u;
                                g.ai_page_text = text;
                                g.ai_page_injection_warning = warn;
                            }
                            drop(g);
                            self.app.emit(HostCommand::SyncChromeUi);
                        }
                    }
                    PendingEvalKind::Translate(tid, target_lang) => {
                        let source_text = val.as_ref().and_then(|v| v.as_str()).unwrap_or("").to_string();
                        if !source_text.trim().is_empty() {
                            let app_tr = Arc::clone(&self.app);
                            tokio::spawn(async move {
                                let svc = brex_services::translate::TranslationService::new();
                                let translated = svc.translate_excerpt(&source_text, &target_lang).await;
                                let label = brex_services::translate::TranslationService::language_display_name(&target_lang);
                                let tr_json = serde_json::to_string(&translated).unwrap_or("\"\"".into());
                                let lbl_json = serde_json::to_string(&label).unwrap_or("\"Translation\"".into());
                                let overlay_js = format!(
                                    "(()=>{{document.getElementById('__brex-tr-panel')?.remove();const d=document.createElement('div');d.id='__brex-tr-panel';d.style.cssText='position:fixed;right:20px;bottom:20px;z-index:2147483640;max-width:460px;max-height:55vh;overflow:auto;padding:16px 18px;border-radius:14px;background:rgba(18,22,32,0.96);color:#f8fafc;border:1px solid rgba(255,255,255,0.18);box-shadow:0 16px 40px rgba(0,0,0,0.45);font:13.5px/1.55 Segoe UI,system-ui,sans-serif;';const h=document.createElement('div');h.style.cssText='display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;font-weight:700;';h.textContent='Translated to '+{lbl_json};const x=document.createElement('button');x.textContent='×';x.style.cssText='background:none;border:none;color:#94a3b8;font-size:18px;cursor:pointer;';x.onclick=()=>d.remove();h.appendChild(x);const b=document.createElement('div');b.style.whiteSpace='pre-wrap';b.textContent={tr_json};d.appendChild(h);d.appendChild(b);document.body.appendChild(d);}})();"
                                );
                                app_tr.emit(HostCommand::ExecuteTabScript {
                                    tab_id: tid,
                                    script: overlay_js,
                                });
                            });
                        }
                    }
                    PendingEvalKind::AgentRead(tx) => {
                        if let Some(v) = val {
                            let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let text = v.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let warn = PromptInjectionDetector::contains_injection_attempt(&text);
                            self.app.inner.write().unwrap().last_page_snapshots.insert(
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
                        } else {
                            let _ = tx.send(None);
                        }
                    }
                    PendingEvalKind::AgentWait(tx) => {
                        let _ = tx.send(val.as_ref().and_then(|v| v.as_bool()).unwrap_or(false));
                    }
                    PendingEvalKind::AgentAct(tx) => {
                        let ok = val.as_ref().and_then(|v| v.get("ok")).and_then(|x| x.as_bool()).unwrap_or(false);
                        let msg = val.as_ref().and_then(|v| v.get("message")).and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let _ = tx.send((ok, msg));
                    }
                    PendingEvalKind::AgentEval(tx) => {
                        if raw_parsed.as_ref().and_then(|v| v.get("__brexMissingBrowser")).and_then(|b| b.as_bool()) == Some(true) {
                            let _ = tx.send(Err("Target tab browser is not loaded yet.".to_string()));
                        } else if let Some(exc) = raw_parsed
                            .as_ref()
                            .and_then(|v| v.get("exceptionDetails"))
                            .and_then(|d| d.get("text"))
                            .and_then(|t| t.as_str())
                        {
                            let _ = tx.send(Err(exc.to_string()));
                        } else if let Some(obj) = val.as_ref().and_then(|v| v.as_object()) {
                            if obj.get("__brexEvalOk").and_then(|b| b.as_bool()) == Some(true) {
                                let inner = obj.get("__brexValue").cloned().unwrap_or(Value::Null);
                                let serialized = serde_json::to_string(&inner).unwrap_or_else(|_| "null".into());
                                let _ = tx.send(Ok(serialized));
                            } else if let Some(err_s) = obj.get("__brexError").and_then(|e| e.as_str()) {
                                let _ = tx.send(Err(err_s.to_string()));
                            } else {
                                let serialized = serde_json::to_string(&val).unwrap_or_else(|_| "null".into());
                                let _ = tx.send(Ok(serialized));
                            }
                        } else {
                            let _ = tx.send(Err("CEF script evaluation failed.".to_string()));
                        }
                    }
                }
            }
            EngineEvent::PreviewCaptured { tab_id, data_url } => {
                if tab_id.is_nil() {
                    self.pending_screenshots.remove(&tab_id);
                    if let (Ok(out_p), Some((_, b64))) = (
                        std::env::var("BREX_SMOKE_SHELL_SHOT"),
                        data_url.split_once("base64,"),
                    ) {
                        if let Some(bytes) = decode_base64_simple(b64) {
                            let _ = std::fs::write(out_p, bytes);
                        }
                    }
                    return;
                }
                if self.pending_screenshots.remove(&tab_id) {
                    if let Some((_, b64)) = data_url.split_once("base64,") {
                        if let Some(bytes) = decode_base64_simple(b64) {
                            let pics_dir = std::env::var("USERPROFILE")
                                .map(std::path::PathBuf::from)
                                .unwrap_or_else(|_| std::env::temp_dir())
                                .join("Pictures")
                                .join("Brexzen Search");
                            let _ = std::fs::create_dir_all(&pics_dir);
                            let fname = format!(
                                "Capture_{}.jpg",
                                chrono::Local::now().format("%Y%m%d_%H%M%S")
                            );
                            let out_path = pics_dir.join(&fname);
                            if std::fs::write(&out_path, &bytes).is_ok() {
                                let mut g = self.app.inner.write().unwrap();
                                g.snapshot.downloads.insert(
                                    0,
                                    brex_core::models::DownloadEntry {
                                        id: uuid::Uuid::new_v4(),
                                        file_name: fname.clone(),
                                        source_url: String::new(),
                                        destination_path: out_path.to_string_lossy().into_owned(),
                                        completed_bytes: bytes.len() as u64,
                                        total_bytes: bytes.len() as u64,
                                        state: brex_core::models::DownloadState::Completed,
                                        error_description: None,
                                        started_utc: chrono::Utc::now(),
                                        is_screenshot: true,
                                    },
                                );
                                g.transient_toast = Some(format!("Captured: {fname}"));
                            }
                        }
                    }
                } else {
                    let mut g = self.app.inner.write().unwrap();
                    if g.modal_hides_tabs {
                        g.live_preview_data_url = Some(data_url);
                    }
                }
                self.app.emit(HostCommand::SyncChromeUi);
                self.app.emit_layout_sync();
            }
            EngineEvent::AcceleratorPressed {
                vk_code,
                ctrl,
                shift,
                alt,
                from_shell,
            } => {
                self.handle_shortcut(vk_code, ctrl, shift, alt, from_shell);
            }
            EngineEvent::TabFocused { tab_id } => {
                let mut changed = false;
                {
                    let mut g = self.app.inner.write().unwrap();
                    if g.active_tab_id != Some(tab_id) {
                        if let Some(split_id) = g
                            .snapshot
                            .tabs
                            .iter()
                            .find(|t| t.id == tab_id)
                            .and_then(|t| t.split_id)
                        {
                            if let Some(sp) =
                                g.snapshot.splits.iter_mut().find(|s| s.id == split_id)
                            {
                                if sp.tab_ids.contains(&tab_id) {
                                    sp.focused_tab_id = Some(tab_id);
                                    g.active_tab_id = Some(tab_id);
                                    changed = true;
                                }
                            }
                        }
                    }
                }
                if changed {
                    self.app.emit(HostCommand::SyncChromeUi);
                }
            }
            EngineEvent::DevToolsPopupCreated { tab_id: _, hwnd } => {
                let target = HWND(hwnd as *mut std::ffi::c_void);
                let look = self.app.inner.read().unwrap().settings.look;
                style_devtools_popup(target, self.hwnd_main, look);
            }
            EngineEvent::DevToolsClosed { tab_id, docked } => {
                self.closing_devtools.remove(&tab_id);
                if let Some((inspect_x, inspect_y, next_docked, next_rect)) =
                    self.pending_devtools_reopen.remove(&tab_id)
                {
                    self.cef_host.execute_command(EngineCommand::OpenDevTools {
                        tab_id,
                        inspect_x,
                        inspect_y,
                        docked: next_docked,
                        dock_rect: next_rect,
                    });
                } else if docked {
                    let changed = {
                        let mut g = self.app.inner.write().unwrap();
                        let removed = g.devtools_tabs.remove(&tab_id);
                        if g.devtools_rect.map(|(id, _)| id) == Some(tab_id) {
                            g.devtools_rect = None;
                        }
                        removed
                    };
                    if changed {
                        self.app.emit_layout_sync();
                        self.app.emit(HostCommand::SyncChromeUi);
                    }
                }
            }
            EngineEvent::DevToolsRequested {
                tab_id,
                inspect_x,
                inspect_y,
            } => {
                let (docked, dock_rect) = {
                    let mut g = self.app.inner.write().unwrap();
                    let docked = g.settings.devtools_docked;
                    let rect = if docked {
                        g.devtools_tabs.insert(tab_id);
                        let r = g
                            .devtools_rect
                            .and_then(|(id, r)| if id == tab_id { Some(r) } else { None })
                            .unwrap_or_else(|| {
                                AppState::fallback_devtools_rect(
                                    g.stage_rect,
                                    g.settings.devtools_width,
                                )
                            });
                        Some(Self::to_ipc_rect(r))
                    } else {
                        None
                    };
                    (docked, rect)
                };
                if docked {
                    self.app.emit_layout_sync();
                    self.app.emit(HostCommand::SyncChromeUi);
                }
                if self.closing_devtools.contains(&tab_id) {
                    self.pending_devtools_reopen
                        .insert(tab_id, (inspect_x, inspect_y, docked, dock_rect));
                } else {
                    self.cef_host.execute_command(EngineCommand::OpenDevTools {
                        tab_id,
                        inspect_x,
                        inspect_y,
                        docked,
                        dock_rect,
                    });
                }
            }
            EngineEvent::DestroyChildWindow { hwnd } => {
                let target = HWND(hwnd as *mut std::ffi::c_void);
                if !target.0.is_null() && target != self.hwnd_main {
                    unsafe {
                        if IsWindow(Some(target)).as_bool()
                            && GetParent(target).ok() == Some(self.hwnd_main)
                        {
                            let _ = DestroyWindow(target);
                        }
                    }
                }
            }
            EngineEvent::WindowResized { .. } => {
                let (w, h) = get_client_size(self.hwnd_main);
                self.cef_host.resize_shell(w, h);
                self.app.emit_layout_sync();
            }
            EngineEvent::ScreenshotCaptured {
                tab_id,
                mode,
                png_bytes,
            } => {
                self.app.store_captured_screenshot(tab_id, mode, &png_bytes);
            }
            EngineEvent::MediaDownloadRequested {
                tab_id,
                url,
                suggested_name,
            } => {
                let name_opt = if suggested_name.trim().is_empty() {
                    None
                } else {
                    Some(suggested_name)
                };
                self.app
                    .start_media_download(url, name_opt, Some(tab_id));
            }
            EngineEvent::ScreenshotToolRequested { .. } => {
                self.app.execute_command("view.capture");
            }
            EngineEvent::RendererCrashed { tab_id, reason } => {
                let tab_url = {
                    let mut g = self.app.inner.write().unwrap();
                    let u = g
                        .snapshot
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == tab_id)
                        .map(|t| {
                            t.is_loading = false;
                            t.load_error = Some(format!(
                                "Page renderer terminated ({reason}). Press Reload to restore."
                            ));
                            t.url.clone()
                        })
                        .unwrap_or_default();
                    g.transient_toast = Some(format!("Tab process recovered ({reason})"));
                    u
                };
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let log_dir = std::path::PathBuf::from(local).join("BrexSearch");
                    let _ = std::fs::create_dir_all(&log_dir);
                    if let Ok(mut f) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(log_dir.join("crash_recovery.log"))
                    {
                        use std::io::Write;
                        let _ = writeln!(
                            f,
                            "[{}] renderer_terminated tab={} url={} reason={}",
                            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                            tab_id,
                            tab_url,
                            reason
                        );
                    }
                }
                self.app.emit(HostCommand::SyncChromeUi);
            }
            _ => {}
        }
    }

    fn handle_shortcut(&mut self, vk: u32, ctrl: bool, shift: bool, alt: bool, from_shell: bool) {
        match (ctrl, shift, alt, vk) {
            (true, false, false, 0x54) => self.app.execute_command("file.newTab"),
            (true, true, false, 0x54) => self.app.execute_command("file.reopen"),
            (true, true, false, 0x4E) => self.app.execute_command("file.newPrivateTab"),
            (true, false, false, 0x57) => self.app.execute_command("file.closeTab"),
            (true, false, false, 0x4C) => {
                self.cef_host.execute_command(EngineCommand::FocusShell);
                self.cef_host.execute_command(EngineCommand::PushShellState {
                    payload_json: json!({ "type": "ui_action", "action": "open_omnibox" }).to_string(),
                });
            }
            (true, false, false, 0x4B) => {
                self.cef_host.execute_command(EngineCommand::FocusShell);
                self.cef_host.execute_command(EngineCommand::PushShellState {
                    payload_json: json!({ "type": "ui_action", "action": "open_switcher" }).to_string(),
                });
            }
            (true, false, false, 0x46) => self.app.execute_command("edit.find"),
            (true, false, false, 0x52) => self.app.execute_command("view.reload"),
            (true, true, false, 0x52) => self.app.execute_command("view.reloadOrigin"),
            (true, false, false, 0x53) => self.app.execute_command("view.sidebar"),
            (true, false, true, 0x53) => self.app.execute_command("view.sitePanel"),
            (true, false, true, 0x4E) => self.app.execute_command("tabs.split"),
            (true, false, false, 0x4D) => {
                if let Some(tid) = self.app.inner.read().unwrap().active_tab_id {
                    self.app.handle_webview_message(&json!({ "type": "mute_tab", "tabId": tid }).to_string(), None);
                }
            }
            (true, false, false, 0xBC) => self.app.execute_command("app.settings"),
            (true, false, false, 0x09) => self.app.execute_command("tabs.recent"),
            (true, false, false, 0x22) => self.app.execute_command("tabs.next"),
            (true, false, false, 0x21) => self.app.execute_command("tabs.previous"),
            (true, true, false, 0x45) => self.app.execute_command("view.reader"),
            (true, false, true, 0x52) => self.app.execute_command("view.reader"),
            (true, true, false, 0x44) => self.app.execute_command("view.dusk"),
            (true, true, false, 0x41) => self.app.execute_command("view.ask"),
            (true, true, false, 0x50) => self.app.execute_command("view.float"),
            (true, false, false, 0x50) => self.app.execute_command("file.print"),
            (true, true, false, 0x58) => self.app.execute_command("view.capture"),
            (true, false, false, 0x51) => self.app.execute_command("app.quit"),
            (false, false, false, 0x7A) => self.app.execute_command("view.fullScreen"),
            (false, false, false, 0x7B) => self.app.execute_command("view.inspector"),
            (true, true, false, 0x49) => self.app.execute_command("view.inspector"),
            (true, true, false, 0x4A) => self.app.execute_command("view.console"),
            (false, false, true, 0x25) => self.app.execute_command("view.back"),
            (false, false, true, 0x27) => self.app.execute_command("view.forward"),
            (true, false, false, k @ 0x31..=0x38) => {
                let idx = (k - 0x31) as usize;
                let cmd_id = {
                    let g = self.app.inner.read().unwrap();
                    if g.settings.command_numbers_switch_spaces && idx < g.snapshot.spaces.len() {
                        Some(("select_space", g.snapshot.spaces[idx].id))
                    } else {
                        None
                    }
                };
                if let Some((t, sid)) = cmd_id {
                    self.app.handle_webview_message(&json!({ "type": t, "spaceId": sid }).to_string(), None);
                }
            }
            (false, false, false, 0x1B) if !from_shell => {
                if self.app.inner.read().unwrap().modal_open.is_some() {
                    self.cef_host.execute_command(EngineCommand::PushShellState {
                        payload_json: json!({ "type": "ui_action", "action": "close_modals" }).to_string(),
                    });
                }
            }
            _ => {}
        }
    }
}
