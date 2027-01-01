//! Keyboard and palette command dispatcher (execute_command).

use std::sync::Arc;

use brex_core::security::ClickTrackerStripper;
use serde_json::json;
use uuid::Uuid;

use super::*;

impl AppState {
    pub fn execute_command(self: &Arc<Self>, command_id: &str) {
        let active_tab = self.inner.read().unwrap().active_tab_id;
        match command_id {
            "app.settings" => {
                self.open_or_navigate_tab("search://settings", true, false, false, None);
            }
            "app.passwords" => {
                self.open_or_navigate_tab("search://passwords", true, false, false, None);
            }
            "about.notes" => {
                self.open_or_navigate_tab("search://whatsnew", true, false, false, None);
            }
            "app.quit" => {
                let confirm = self.inner.read().unwrap().settings.confirm_before_quitting;
                if confirm {
                    self.inner.write().unwrap().modal_open = Some("quit".to_string());
                    self.emit_layout_sync();
                    self.emit(HostCommand::SyncChromeUi);
                } else {
                    self.persist_all();
                    self.emit(HostCommand::QuitApplication);
                }
            }
            "file.newTab" => {
                if self.inner.read().unwrap().settings.new_tab_opens_omnibox {
                    self.emit(HostCommand::FocusChrome);
                    self.emit(HostCommand::PushChromeJson(json!({
                        "type": "ui_action",
                        "action": "open_omnibox",
                        "newTab": true,
                    })));
                } else {
                    self.open_or_navigate_tab("", true, false, false, None);
                }
            }
            "file.newPrivateTab" => {
                self.open_or_navigate_tab("", true, true, false, None);
            }
            "file.openFile" => self.emit(HostCommand::ShowOpenFileDialog),
            "file.closeTab" => {
                if let Some(tid) = active_tab {
                    let is_pinned = {
                        let g = self.inner.read().unwrap();
                        g.snapshot.tabs.iter().find(|t| t.id == tid).map(|t| t.is_pinned).unwrap_or(false)
                    };
                    if is_pinned {
                        self.unload_pinned_tab(tid);
                    } else {
                        self.close_tab(tid);
                    }
                }
            }
            "file.reopen" => self.reopen_closed_tab(),
            "file.exportPDF" => {
                if let Some(tid) = active_tab {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("page.pdf")
                        .add_filter("PDF", &["pdf"])
                        .save_file()
                    {
                        self.emit(HostCommand::ExportTabPdf {
                            tab_id: tid,
                            dest_path: path.to_string_lossy().into_owned(),
                        });
                    }
                }
            }
            "file.print" => {
                if let Some(tid) = active_tab {
                    self.emit(HostCommand::PrintTab { tab_id: tid });
                }
            }
            "file.import" => {
                self.open_or_navigate_tab("search://importing", true, false, false, None);
            }
            "edit.copyCleanLink" | "tabs.copyAddress" => {
                let clean = {
                    let g = self.inner.read().unwrap();
                    active_tab
                        .and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id))
                        .map(|t| ClickTrackerStripper::strip(&t.url))
                        .unwrap_or_default()
                };
                if !clean.is_empty() {
                    let copied = brex_win::system::copy_text_to_clipboard(&clean);
                    let mut g = self.inner.write().unwrap();
                    g.transient_toast = Some(if copied {
                        format!("Copied: {clean}")
                    } else {
                        format!("Copy failed: {clean}")
                    });
                }
                self.emit(HostCommand::SyncChromeUi);
            }
            "edit.find" => {
                self.inner.write().unwrap().find_bar_open = true;
                self.emit_layout_sync();
                self.emit(HostCommand::FocusChrome);
                self.emit(HostCommand::SyncChromeUi);
            }
            "edit.findNext" => {
                if let Some(tid) = active_tab {
                    let q = self.inner.read().unwrap().find_query.clone();
                    self.emit(HostCommand::FindInPage {
                        tab_id: tid,
                        query: q,
                        forward: true,
                        reset: false,
                    });
                }
            }
            "edit.findPrevious" => {
                if let Some(tid) = active_tab {
                    let q = self.inner.read().unwrap().find_query.clone();
                    self.emit(HostCommand::FindInPage {
                        tab_id: tid,
                        query: q,
                        forward: false,
                        reset: false,
                    });
                }
            }
            "view.reload" => {
                if let Some(tid) = active_tab {
                    self.emit(HostCommand::TabReload {
                        tab_id: tid,
                        ignore_cache: false,
                    });
                }
            }
            "view.reloadOrigin" => {
                if let Some(tid) = active_tab {
                    self.emit(HostCommand::TabReload {
                        tab_id: tid,
                        ignore_cache: true,
                    });
                }
            }
            "view.back" => {
                if let Some(tid) = active_tab {
                    self.emit(HostCommand::TabGoBack { tab_id: tid });
                }
            }
            "view.forward" => {
                if let Some(tid) = active_tab {
                    self.emit(HostCommand::TabGoForward { tab_id: tid });
                }
            }
            "view.zoomIn" => {
                if let Some(tid) = active_tab {
                    let z = {
                        let mut zm = self.tab_zoom_levels.write().unwrap();
                        let next = (*zm.get(&tid).unwrap_or(&1.0) + 0.1).min(3.0);
                        zm.insert(tid, next);
                        next
                    };
                    self.emit(HostCommand::SetTabZoom { tab_id: tid, zoom: z });
                }
            }
            "view.zoomOut" => {
                if let Some(tid) = active_tab {
                    let z = {
                        let mut zm = self.tab_zoom_levels.write().unwrap();
                        let next = (*zm.get(&tid).unwrap_or(&1.0) - 0.1).max(0.3);
                        zm.insert(tid, next);
                        next
                    };
                    self.emit(HostCommand::SetTabZoom { tab_id: tid, zoom: z });
                }
            }
            "view.actualSize" => {
                if let Some(tid) = active_tab {
                    self.tab_zoom_levels.write().unwrap().insert(tid, 1.0);
                    self.emit(HostCommand::SetTabZoom { tab_id: tid, zoom: 1.0 });
                }
            }
            "view.sidebar" => {
                self.toggle_sidebar_action();
            }
            "view.sitePanel" => {
                let mut g = self.inner.write().unwrap();
                g.settings.show_side_panel = !g.settings.show_side_panel;
                if g.settings.show_side_panel && g.settings.side_panel_current_url.is_none() {
                    g.settings.side_panel_current_url = Some("ai://assistant".to_string());
                }
                drop(g);
                self.persist_settings();
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
            }
            "view.reader" => {
                if let Some(tid) = active_tab {
                    let active_url = {
                        let g = self.inner.read().unwrap();
                        g.snapshot
                            .tabs
                            .iter()
                            .find(|t| t.id == tid)
                            .map(|t| t.url.clone())
                            .unwrap_or_default()
                    };
                    if let Some(pdf_toggle_url) = Self::try_toggle_pdf_reader_url(&active_url) {
                        self.open_or_navigate_tab(&pdf_toggle_url, false, false, false, None);
                        return;
                    }
                    let live_url = Self::is_live_web_url(&active_url);
                    if !live_url {
                        self.inner.write().unwrap().transient_toast =
                            Some("Open a web page or article to use Reader Mode.".to_string());
                        self.emit(HostCommand::SyncChromeUi);
                        return;
                    }
                    let on = {
                        let mut g = self.inner.write().unwrap();
                        if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tid) {
                            t.is_reader_mode = !t.is_reader_mode;
                            t.is_reader_mode
                        } else {
                            false
                        }
                    };
                    let js = if on {
                        "(()=>{if(window.__search?.setReaderMode){window.__search.setReaderMode(true);return;}const c=document.querySelector('article,main,[role=main]')||document.body;const w=document.createElement('div');w.id='__brexzen-reader-wrap';w.style.cssText='position:fixed;inset:0;z-index:2147483600;overflow:auto;background:#f6efe2;color:#231f1a;padding:56px 24px 96px;font:19px/1.75 Georgia,serif;';const a=document.createElement('article');a.style.cssText='max-width:700px;margin:0 auto;';const h=document.createElement('h1');h.textContent=document.querySelector('h1')?.innerText?.trim()||document.title;a.appendChild(h);for(const line of (c?.innerText||'').split(/\\n+/)){if(!line.trim())continue;const p=document.createElement('p');p.textContent=line;a.appendChild(p);}w.appendChild(a);document.body.appendChild(w);})();"
                    } else {
                        "(()=>{if(window.__search?.setReaderMode){window.__search.setReaderMode(false);}else{document.getElementById('__brexzen-reader-wrap')?.remove();}})();"
                    };
                    self.emit(HostCommand::ExecuteTabScript {
                        tab_id: tid,
                        script: js.to_string(),
                    });
                    self.emit(HostCommand::SyncChromeUi);
                }
            }
            "view.summarize" => {
                {
                    let mut g = self.inner.write().unwrap();
                    g.settings.show_side_panel = true;
                    g.settings.side_panel_current_url = Some("ai://assistant".to_string());
                }
                self.emit_layout_sync();
                self.start_ai_turn(String::new(), true);
            }
            "view.ask" => {
                {
                    let mut g = self.inner.write().unwrap();
                    g.settings.show_side_panel = true;
                    g.settings.side_panel_current_url = Some("ai://assistant".to_string());
                }
                self.emit_layout_sync();
                self.emit(HostCommand::SyncChromeUi);
            }
            "view.float" => {
                let u = {
                    let g = self.inner.read().unwrap();
                    active_tab
                        .and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id))
                        .map(|t| (t.url.clone(), t.display_title().to_string()))
                };
                if let Some((url, title)) = u {
                    if Self::is_live_web_url(&url) {
                        self.emit(HostCommand::OpenFloatWindow { url, title });
                    }
                }
            }
            "view.capture" => {
                self.emit(HostCommand::FocusChrome);
                self.emit(HostCommand::PushChromeJson(json!({
                    "type": "ui_action",
                    "action": "open_capture",
                })));
            }
            "view.dusk" => {
                let host = {
                    let g = self.inner.read().unwrap();
                    active_tab
                        .and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id))
                        .and_then(|t| url::Url::parse(&t.url).ok())
                        .and_then(|u| u.host_str().map(str::to_string))
                };
                let mut g = self.inner.write().unwrap();
                if !g.settings.darken_light_pages || g.dusk_paused {
                    g.settings.darken_light_pages = true;
                    g.dusk_paused = false;
                    if let Some(h) = host {
                        g.settings
                            .dusk_disabled_hosts
                            .retain(|x| !x.eq_ignore_ascii_case(&h));
                    }
                } else if let Some(h) = host {
                    if let Some(pos) = g
                        .settings
                        .dusk_disabled_hosts
                        .iter()
                        .position(|x| x.eq_ignore_ascii_case(&h))
                    {
                        g.settings.dusk_disabled_hosts.remove(pos);
                    } else {
                        g.settings.dusk_disabled_hosts.push(h);
                    }
                } else {
                    g.settings.darken_light_pages = false;
                }
                drop(g);
                self.persist_settings();
                self.emit(HostCommand::ApplyDuskAllTabs);
                self.emit(HostCommand::SyncChromeUi);
            }
            "view.duskPause" => {
                self.inner.write().unwrap().dusk_paused = !self.inner.read().unwrap().dusk_paused;
                self.emit(HostCommand::ApplyDuskAllTabs);
                self.emit(HostCommand::SyncChromeUi);
            }
            "view.inspector" => {
                if let Some(tid) = active_tab {
                    self.open_or_toggle_devtools(tid, false, true);
                }
            }
            "view.console" => {
                if let Some(tid) = active_tab {
                    self.open_or_toggle_devtools(tid, true, true);
                }
            }
            "view.foldGroups" => {
                for grp in &mut self.inner.write().unwrap().snapshot.tab_groups {
                    grp.collapsed = true;
                }
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "view.unfoldGroups" => {
                for grp in &mut self.inner.write().unwrap().snapshot.tab_groups {
                    grp.collapsed = false;
                }
                self.persist_snapshot();
                self.emit(HostCommand::SyncChromeUi);
            }
            "view.fullScreen" => {
                self.emit(HostCommand::WindowAction(WindowCmd::ToggleFullscreen));
            }
            "tabs.next" | "tabs.previous" => {
                let forward = command_id == "tabs.next";
                let next_id = {
                    let g = self.inner.read().unwrap();
                    let list: Vec<Uuid> = g
                        .snapshot
                        .tabs
                        .iter()
                        .filter(|t| t.space_id == g.active_space_id)
                        .map(|t| t.id)
                        .collect();
                    if list.len() < 2 {
                        None
                    } else {
                        let cur = g
                            .active_tab_id
                            .and_then(|aid| list.iter().position(|id| *id == aid))
                            .unwrap_or(0);
                        let idx = if forward {
                            (cur + 1) % list.len()
                        } else {
                            (cur + list.len() - 1) % list.len()
                        };
                        Some(list[idx])
                    }
                };
                if let Some(id) = next_id {
                    self.select_tab(id);
                }
            }
            "tabs.recent" => {
                let recent = {
                    let g = self.inner.read().unwrap();
                    g.recent_tab_history.get(1).copied()
                };
                if let Some(id) = recent {
                    self.select_tab(id);
                }
            }
            "tabs.split" => self.create_split_for_current(None),
            "tabs.sleep" => {
                if let Some(tid) = active_tab {
                    self.sleep_tab_by_id(tid);
                }
            }
            "tabs.focusLeftPane" | "tabs.focusRightPane" | "tabs.focusOtherPane" => {
                let forward = command_id != "tabs.focusLeftPane";
                let next = {
                    let g = self.inner.read().unwrap();
                    g.active_tab_id
                        .and_then(|aid| g.snapshot.tabs.iter().find(|t| t.id == aid))
                        .and_then(|t| t.split_id)
                        .and_then(|sid| g.snapshot.splits.iter().find(|s| s.id == sid))
                        .and_then(|sp| {
                            if sp.tab_ids.len() < 2 {
                                return None;
                            }
                            let cur = sp
                                .focused_tab_id
                                .and_then(|fid| sp.tab_ids.iter().position(|x| *x == fid))
                                .unwrap_or(0);
                            let idx = if forward {
                                (cur + 1) % sp.tab_ids.len()
                            } else {
                                (cur + sp.tab_ids.len() - 1) % sp.tab_ids.len()
                            };
                            Some(sp.tab_ids[idx])
                        })
                };
                if let Some(tid) = next {
                    self.select_tab(tid);
                }
            }
            _ => {}
        }
    }
}
