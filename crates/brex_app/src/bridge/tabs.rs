//! Tab creation, selection, closing, pinned-tab unloading, split view, and sleep lifecycle.

use std::collections::VecDeque;

use brex_core::models::{
    ArchivedTab, HistoryVisit, InternalPageKind,
    LinkMatchMode, NewTabPlace, SplitAxis, TabItem, TabSplit,
};
use brex_core::search::OmniboxRanker;
use brex_core::security::{
    ClickTrackerStripper, PromptInjectionDetector, UrlClassifier,
};
use brex_services::lifecycle::TabLifecyclePolicy;
use brex_win::watchers::PowerSessionMonitor;
use chrono::{Duration, Utc};
use serde_json::json;
use uuid::Uuid;

use super::*;

impl AppState {
    pub fn open_or_navigate_tab(
        &self,
        raw_input: &str,
        in_new_tab: bool,
        is_private: bool,
        shift_held: bool,
        space_override: Option<Uuid>,
    ) -> Uuid {
        let mut target_url = String::new();
        let mut open_space_id: Option<Uuid> = space_override;

        {
            let g = self.inner.read().unwrap();
            let trimmed = raw_input.trim();
            if !trimmed.is_empty() {
                if let Some(site) =
                    OmniboxRanker::match_site_prefix(trimmed, &g.search_sites, &g.keywords)
                {
                    let query_part = trimmed
                        .find(' ')
                        .map(|idx| trimmed[idx + 1..].trim())
                        .unwrap_or("");
                    if !query_part.is_empty() {
                        let enc: String =
                            url::form_urlencoded::byte_serialize(query_part.as_bytes()).collect();
                        target_url = site.template.replace("%s", &enc);
                    }
                }

                if target_url.is_empty() {
                    if let Some(u) =
                        UrlClassifier::try_normalize_navigable_url(trimmed, g.settings.try_https_first)
                    {
                        target_url = Self::rewrite_file_url_if_doc(&u).unwrap_or(u);
                    } else {
                        let engine = if shift_held {
                            g.settings
                                .shift_search_engine
                                .unwrap_or(g.settings.search_engine)
                        } else {
                            g.settings.search_engine
                        };
                        let custom = if shift_held && g.settings.shift_search_engine.is_some() {
                            Some(g.settings.shift_custom_search_template.as_str())
                        } else {
                            Some(g.settings.custom_search_template.as_str())
                        };
                        target_url = UrlClassifier::build_search_url(engine, trimmed, custom);
                    }
                }

                if g.settings.remove_click_trackers {
                    target_url = ClickTrackerStripper::strip(&target_url);
                }

                if target_url.to_ascii_lowercase().starts_with("mailto:") {
                    let draft = UrlClassifier::parse_mailto(&target_url);
                    if let Some(webmail) =
                        UrlClassifier::build_webmail_compose_url(g.settings.webmail, &draft)
                    {
                        target_url = webmail;
                    }
                }

                if open_space_id.is_none() && g.settings.send_links_to_space_enabled {
                    if let Ok(parsed) = url::Url::parse(&target_url) {
                        let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
                        for route in &g.settings.space_link_routes {
                            let pat = route.site.trim().to_ascii_lowercase();
                            if pat.is_empty() {
                                continue;
                            }
                            let matched = match route.match_mode {
                                LinkMatchMode::Contains => host.contains(&pat),
                                LinkMatchMode::Equals => host == pat,
                                LinkMatchMode::StartsWith => host.starts_with(&pat),
                                LinkMatchMode::EndsWith => {
                                    host == pat || host.ends_with(&format!(".{pat}"))
                                }
                            };
                            if matched {
                                open_space_id = Some(route.space_id);
                                break;
                            }
                        }
                    }
                }
            }
        }

        let (tab_id, space_id, profile_id, load_url, load_private) = {
            let mut g = self.inner.write().unwrap();
            let space_id = open_space_id.unwrap_or(g.active_space_id);
            g.active_space_id = space_id;
            let profile_id = g
                .snapshot
                .spaces
                .iter()
                .find(|s| s.id == space_id)
                .map(|s| s.profile_id)
                .unwrap_or(g.active_profile_id);
            g.active_profile_id = profile_id;

            let reuse_active = !in_new_tab
                && g.active_tab_id.is_some()
                && g.snapshot.tabs.iter().any(|t| {
                    Some(t.id) == g.active_tab_id
                        && t.space_id == space_id
                        && (!is_private || t.is_private)
                });

            if reuse_active {
                let id = g.active_tab_id.unwrap();
                let priv_flag = if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == id) {
                    if t.url != target_url {
                        t.is_reader_mode = false;
                    }
                    t.url = target_url.clone();
                    t.internal_page = InternalPageKind::from_url(&target_url);
                    if t.internal_page != InternalPageKind::None {
                        t.title = TabItem::display_title_for_url(&target_url, t.internal_page);
                    } else if target_url.is_empty() {
                        t.title = "New Tab".to_string();
                    } else if target_url.to_ascii_lowercase().starts_with("file://") {
                        t.title = TabItem::display_title_for_url(&target_url, t.internal_page);
                    }
                    t.is_sleeping = false;
                    t.load_error = None;
                    t.is_loading = Self::is_live_web_url(&target_url);
                    t.last_active_utc = Utc::now();
                    t.is_private
                } else {
                    false
                };
                Self::touch_recent(&mut g.recent_tab_history, id);
                (id, space_id, profile_id, target_url.clone(), priv_flag)
            } else {
                let mut tab = TabItem::new(space_id, &target_url);
                tab.is_private = is_private;
                let id = tab.id;
                let place = g.settings.new_tab_place;
                match place {
                    NewTabPlace::Top => g.snapshot.tabs.insert(0, tab),
                    NewTabPlace::AfterCurrent => {
                        let pos = g
                            .active_tab_id
                            .and_then(|aid| g.snapshot.tabs.iter().position(|t| t.id == aid))
                            .map(|i| i + 1)
                            .unwrap_or(g.snapshot.tabs.len());
                        g.snapshot.tabs.insert(pos, tab);
                    }
                    NewTabPlace::End => g.snapshot.tabs.push(tab),
                }
                g.active_tab_id = Some(id);
                Self::touch_recent(&mut g.recent_tab_history, id);
                (id, space_id, profile_id, target_url.clone(), is_private)
            }
        };

        self.persist_snapshot();
        if Self::is_live_web_url(&load_url) {
            self.emit(HostCommand::EnsureTabLoaded {
                tab_id,
                space_id,
                profile_id,
                url: load_url,
                is_private: load_private,
                reload_from_origin: false,
            });
        } else {
            self.emit(HostCommand::FocusChrome);
        }
        self.emit_layout_sync();
        self.emit(HostCommand::SyncChromeUi);
        tab_id
    }

    pub fn select_tab(&self, tab_id: Uuid) {
        let (load_info, sibling_loads) = {
            let mut g = self.inner.write().unwrap();
            let Some(pos) = g.snapshot.tabs.iter().position(|t| t.id == tab_id) else {
                return;
            };
            let space_id = g.snapshot.tabs[pos].space_id;
            let url = g.snapshot.tabs[pos].url.clone();
            let is_private = g.snapshot.tabs[pos].is_private;
            let was_sleeping = g.snapshot.tabs[pos].is_sleeping;
            let split_id = g.snapshot.tabs[pos].split_id;
            g.snapshot.tabs[pos].is_sleeping = false;
            if !Self::is_live_web_url(&url) {
                g.snapshot.tabs[pos].is_loading = false;
                g.snapshot.tabs[pos].load_error = None;
            }
            g.snapshot.tabs[pos].unread_count = 0;
            g.snapshot.tabs[pos].last_active_utc = Utc::now();

            if let Some(sid) = split_id {
                if let Some(sp) = g.snapshot.splits.iter_mut().find(|s| s.id == sid) {
                    sp.focused_tab_id = Some(tab_id);
                }
            }

            g.active_tab_id = Some(tab_id);
            g.active_space_id = space_id;
            if let Some(sp) = g.snapshot.spaces.iter().find(|s| s.id == space_id) {
                g.active_profile_id = sp.profile_id;
            }
            if let Some((snap_url, snap_title, snap_text)) = g.last_page_snapshots.get(&tab_id).cloned() {
                g.ai_page_context_url = snap_url;
                g.ai_page_context_title = snap_title;
                g.ai_page_injection_warning =
                    PromptInjectionDetector::contains_injection_attempt(&snap_text);
                g.ai_page_text = snap_text;
            } else {
                let fallback_title = g
                    .snapshot
                    .tabs
                    .get(pos)
                    .map(|t| t.display_title().to_string())
                    .unwrap_or_default();
                g.ai_page_context_url = url.clone();
                g.ai_page_context_title = fallback_title;
                g.ai_page_text.clear();
                g.ai_page_injection_warning = false;
            }
            let profile_id = g.active_profile_id;
            let mut siblings = Vec::new();
            if let Some(sid) = split_id {
                if let Some(sp) = g.snapshot.splits.iter().find(|s| s.id == sid) {
                    for &stid in &sp.tab_ids {
                        if stid == tab_id {
                            continue;
                        }
                        if let Some(st) = g.snapshot.tabs.iter().find(|t| t.id == stid) {
                            if !st.is_sleeping && Self::is_live_web_url(&st.url) {
                                siblings.push((st.id, st.space_id, profile_id, st.url.clone(), st.is_private));
                            }
                        }
                    }
                }
            }
            Self::touch_recent(&mut g.recent_tab_history, tab_id);
            ((space_id, profile_id, url, is_private, was_sleeping), siblings)
        };

        if load_info.4 {
            self.sleeping_since.write().unwrap().remove(&tab_id);
            self.emit(HostCommand::ResumeTab { tab_id });
        }
        if Self::is_live_web_url(&load_info.2) {
            self.emit(HostCommand::EnsureTabLoaded {
                tab_id,
                space_id: load_info.0,
                profile_id: load_info.1,
                url: load_info.2,
                is_private: load_info.3,
                reload_from_origin: false,
            });
            self.emit(HostCommand::RefreshAiPageContext { tab_id });
        } else {
            self.emit(HostCommand::FocusChrome);
        }
        for (stid, ssid, spid, su, spriv) in sibling_loads {
            self.emit(HostCommand::EnsureTabLoaded {
                tab_id: stid,
                space_id: ssid,
                profile_id: spid,
                url: su,
                is_private: spriv,
                reload_from_origin: false,
            });
        }
        self.persist_snapshot();
        self.emit_layout_sync();
        self.emit(HostCommand::SyncChromeUi);
    }

    pub fn close_tab(&self, tab_id: Uuid) {
        let mut newly_created: Option<(Uuid, Uuid, Uuid, String, bool)> = None;
        {
            let mut g = self.inner.write().unwrap();
            let Some(pos) = g.snapshot.tabs.iter().position(|t| t.id == tab_id) else {
                return;
            };
            let removed = g.snapshot.tabs.remove(pos);
            if !removed.is_private {
                self.vault.add_tombstone("tab", &removed.id.to_string());
            }
            if g.media_tab_id == Some(tab_id) {
                g.media_tab_id = None;
                g.media_paused = false;
            }

            // Clean up any split memberships and keep sizes normalized
            let mut splits_to_drop = Vec::new();
            let mut dissolved_tabs = Vec::new();
            let mut surviving_split_sibling: Option<Uuid> = None;
            for sp in &mut g.snapshot.splits {
                if let Some(idx) = sp.tab_ids.iter().position(|id| *id == tab_id) {
                    sp.tab_ids.remove(idx);
                    if idx < sp.sizes.len() {
                        sp.sizes.remove(idx);
                    }
                    let fallback_sib = sp
                        .tab_ids
                        .get(idx)
                        .or_else(|| sp.tab_ids.last())
                        .copied();
                    surviving_split_sibling = fallback_sib;
                    if sp.focused_tab_id == Some(tab_id) {
                        sp.focused_tab_id = fallback_sib;
                    }
                    if sp.tab_ids.len() < 2 {
                        dissolved_tabs.extend(sp.tab_ids.iter().copied());
                        splits_to_drop.push(sp.id);
                    } else if sp.sizes.len() == sp.tab_ids.len() {
                        let sum: f64 = sp.sizes.iter().map(|v| v.max(0.0)).sum();
                        if sum > 0.0 {
                            sp.sizes = sp.sizes.iter().map(|v| v.max(0.0) / sum).collect();
                        } else {
                            let n = sp.tab_ids.len() as f64;
                            sp.sizes = vec![1.0 / n; sp.tab_ids.len()];
                        }
                    } else {
                        let n = sp.tab_ids.len() as f64;
                        sp.sizes = vec![1.0 / n; sp.tab_ids.len()];
                    }
                }
            }
            if !splits_to_drop.is_empty() {
                for t in &mut g.snapshot.tabs {
                    if t.split_id.map(|s| splits_to_drop.contains(&s)).unwrap_or(false) {
                        t.split_id = None;
                    }
                }
                for tid in &dissolved_tabs {
                    g.pane_rects.remove(tid);
                }
                g.snapshot.splits.retain(|s| !splits_to_drop.contains(&s.id));
            }

            if !removed.is_private && Self::is_live_web_url(&removed.url) {
                let arch = ArchivedTab {
                    id: Uuid::new_v4(),
                    url: removed.url.clone(),
                    title: removed.display_title().to_string(),
                    closed_utc: Utc::now(),
                    space_id: removed.space_id,
                };
                g.closed_tab_stack.push(arch.clone());
                if g.closed_tab_stack.len() > 25 {
                    g.closed_tab_stack.remove(0);
                }
                g.snapshot.archive.insert(0, arch);
            }
            g.recent_tab_history.retain(|id| *id != tab_id);
            g.pane_rects.remove(&tab_id);
            g.devtools_tabs.remove(&tab_id);
            if g.devtools_rect.map(|(id, _)| id) == Some(tab_id) {
                g.devtools_rect = None;
            }
            g.last_page_snapshots.remove(&tab_id);

            if g.active_tab_id == Some(tab_id) {
                let mut next_id = surviving_split_sibling.filter(|sid| {
                    g.snapshot
                        .tabs
                        .iter()
                        .any(|t| t.id == *sid && t.space_id == g.active_space_id)
                });
                if next_id.is_none() && g.settings.close_goes_back_to_previous {
                    next_id = g
                        .recent_tab_history
                        .iter()
                        .copied()
                        .find(|id| g.snapshot.tabs.iter().any(|t| t.id == *id && t.space_id == g.active_space_id));
                }
                if next_id.is_none() {
                    let space_tabs: Vec<Uuid> = g
                        .snapshot
                        .tabs
                        .iter()
                        .filter(|t| t.space_id == g.active_space_id)
                        .map(|t| t.id)
                        .collect();
                    next_id = space_tabs.first().copied();
                }
                if next_id.is_none() {
                    if g.settings.leave_new_tab_after_last || !g.settings.keep_window_after_last_tab {
                        let fresh = TabItem::new(g.active_space_id, "");
                        let fid = fresh.id;
                        g.snapshot.tabs.push(fresh);
                        next_id = Some(fid);
                    }
                }
                g.active_tab_id = next_id;
                if let Some(nid) = next_id {
                    Self::touch_recent(&mut g.recent_tab_history, nid);
                    if let Some(nt) = g.snapshot.tabs.iter().find(|t| t.id == nid) {
                        newly_created = Some((
                            nt.id,
                            nt.space_id,
                            g.active_profile_id,
                            nt.url.clone(),
                            nt.is_private,
                        ));
                    }
                }
            }
        }

        self.tab_zoom_levels.write().unwrap().remove(&tab_id);
        self.sleeping_since.write().unwrap().remove(&tab_id);
        self.inner.write().unwrap().tab_detected_media.remove(&tab_id);
        self.emit(HostCommand::CloseTabWebView { tab_id });
        if let Some((tid, sid, pid, u, priv_flag)) = newly_created {
            if Self::is_live_web_url(&u) {
                self.emit(HostCommand::EnsureTabLoaded {
                    tab_id: tid,
                    space_id: sid,
                    profile_id: pid,
                    url: u,
                    is_private: priv_flag,
                    reload_from_origin: false,
                });
            }
        }
        self.persist_snapshot();
        self.emit_layout_sync();
        self.emit(HostCommand::SyncChromeUi);
    }

    /// Unloads an active pinned/Favorite tab's Chromium webview back to sleep and
    /// restores its home URL, keeping the Favorite tile pinned in the space grid.
    pub fn unload_pinned_tab(&self, tab_id: Uuid) {
        let is_pinned = {
            let g = self.inner.read().unwrap();
            match g.snapshot.tabs.iter().find(|t| t.id == tab_id) {
                Some(t) => t.is_pinned,
                None => return,
            }
        };
        if !is_pinned {
            self.close_tab(tab_id);
            return;
        }

        let next_load: Option<(Uuid, Uuid, Uuid, String, bool)> = {
            let mut g = self.inner.write().unwrap();
            g.tab_detected_media.remove(&tab_id);
            if g.media_tab_id == Some(tab_id) {
                g.media_tab_id = None;
                g.media_paused = false;
            }

            let mut splits_to_drop = Vec::new();
            let mut dissolved_tabs = Vec::new();
            let mut surviving_split_sibling: Option<Uuid> = None;
            for sp in &mut g.snapshot.splits {
                if let Some(idx) = sp.tab_ids.iter().position(|id| *id == tab_id) {
                    sp.tab_ids.remove(idx);
                    if idx < sp.sizes.len() {
                        sp.sizes.remove(idx);
                    }
                    let fallback_sib = sp
                        .tab_ids
                        .get(idx)
                        .or_else(|| sp.tab_ids.last())
                        .copied();
                    surviving_split_sibling = fallback_sib;
                    if sp.focused_tab_id == Some(tab_id) {
                        sp.focused_tab_id = fallback_sib;
                    }
                    if sp.tab_ids.len() < 2 {
                        dissolved_tabs.extend(sp.tab_ids.iter().copied());
                        splits_to_drop.push(sp.id);
                    } else if sp.sizes.len() == sp.tab_ids.len() {
                        let sum: f64 = sp.sizes.iter().map(|v| v.max(0.0)).sum();
                        if sum > 0.0 {
                            sp.sizes = sp.sizes.iter().map(|v| v.max(0.0) / sum).collect();
                        } else {
                            let n = sp.tab_ids.len() as f64;
                            sp.sizes = vec![1.0 / n; sp.tab_ids.len()];
                        }
                    } else {
                        let n = sp.tab_ids.len() as f64;
                        sp.sizes = vec![1.0 / n; sp.tab_ids.len()];
                    }
                }
            }
            if !splits_to_drop.is_empty() {
                for t in &mut g.snapshot.tabs {
                    if t.split_id.map(|s| splits_to_drop.contains(&s)).unwrap_or(false) {
                        t.split_id = None;
                    }
                }
                for tid in &dissolved_tabs {
                    g.pane_rects.remove(tid);
                }
                g.snapshot.splits.retain(|s| !splits_to_drop.contains(&s.id));
            }

            let space_id = g
                .snapshot
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .map(|t| t.space_id)
                .unwrap_or(g.active_space_id);

            if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                t.split_id = None;
                t.is_sleeping = true;
                t.is_loading = false;
                t.is_reader_mode = false;
                t.load_error = None;
                t.can_go_back = false;
                t.can_go_forward = false;
                if let Some(home) = t.pin_home_url.clone() {
                    if !home.is_empty() {
                        t.url = home;
                    }
                }
            }

            g.recent_tab_history.retain(|id| *id != tab_id);
            g.pane_rects.remove(&tab_id);
            g.devtools_tabs.remove(&tab_id);
            if g.devtools_rect.map(|(id, _)| id) == Some(tab_id) {
                g.devtools_rect = None;
            }
            g.last_page_snapshots.remove(&tab_id);

            let mut out_next = None;
            if g.active_tab_id == Some(tab_id) {
                let mut next_id = surviving_split_sibling.filter(|sid| {
                    g.snapshot
                        .tabs
                        .iter()
                        .any(|t| t.id == *sid && t.space_id == space_id)
                });
                if next_id.is_none() {
                    next_id = g.recent_tab_history.iter().copied().find(|id| {
                        g.snapshot
                            .tabs
                            .iter()
                            .any(|t| t.id == *id && t.space_id == space_id && (!t.is_pinned || !t.is_sleeping))
                    });
                }
                if next_id.is_none() {
                    next_id = g
                        .snapshot
                        .tabs
                        .iter()
                        .find(|t| t.space_id == space_id && !t.is_pinned)
                        .map(|t| t.id);
                }
                if next_id.is_none() {
                    let fresh = TabItem::new(space_id, "");
                    let fid = fresh.id;
                    g.snapshot.tabs.push(fresh);
                    next_id = Some(fid);
                }
                g.active_tab_id = next_id;
                g.active_space_id = space_id;
                if let Some(nid) = next_id {
                    Self::touch_recent(&mut g.recent_tab_history, nid);
                    let active_pid = g.active_profile_id;
                    if let Some(nt) = g.snapshot.tabs.iter_mut().find(|t| t.id == nid) {
                        nt.is_sleeping = false;
                        out_next = Some((
                            nt.id,
                            nt.space_id,
                            active_pid,
                            nt.url.clone(),
                            nt.is_private,
                        ));
                    }
                }
            }
            out_next
        };

        self.tab_zoom_levels.write().unwrap().remove(&tab_id);
        self.sleeping_since
            .write()
            .unwrap()
            .insert(tab_id, Utc::now());
        self.emit(HostCommand::CloseTabWebView { tab_id });
        if let Some((tid, sid, pid, u, priv_flag)) = next_load {
            if Self::is_live_web_url(&u) {
                self.emit(HostCommand::EnsureTabLoaded {
                    tab_id: tid,
                    space_id: sid,
                    profile_id: pid,
                    url: u,
                    is_private: priv_flag,
                    reload_from_origin: false,
                });
            }
        }
        self.persist_snapshot();
        self.emit_layout_sync();
        self.emit(HostCommand::SyncChromeUi);
    }

    pub fn reopen_closed_tab(&self) {
        let restored = {
            let mut g = self.inner.write().unwrap();
            let Some(arch) = g.closed_tab_stack.pop() else {
                return;
            };
            let mut t = TabItem::new(g.active_space_id, &arch.url);
            t.title = arch.title;
            let tid = t.id;
            let sid = t.space_id;
            let pid = g.active_profile_id;
            let u = t.url.clone();
            g.snapshot.tabs.push(t);
            g.active_tab_id = Some(tid);
            Self::touch_recent(&mut g.recent_tab_history, tid);
            (tid, sid, pid, u)
        };
        if Self::is_live_web_url(&restored.3) {
            self.emit(HostCommand::EnsureTabLoaded {
                tab_id: restored.0,
                space_id: restored.1,
                profile_id: restored.2,
                url: restored.3,
                is_private: false,
                reload_from_origin: false,
            });
        }
        self.persist_snapshot();
        self.emit_layout_sync();
        self.emit(HostCommand::SyncChromeUi);
    }

    pub fn create_split_for_current(&self, second_url: Option<&str>) {
        let (to_load, blank_split_tab): (Vec<(Uuid, Uuid, Uuid, String, bool)>, Option<Uuid>) = {
            let mut g = self.inner.write().unwrap();
            let Some(active_id) = g.active_tab_id else {
                return;
            };
            let space_id = g.active_space_id;
            let profile_id = g.active_profile_id;

            let normalized_second = match second_url.map(str::trim).filter(|s| !s.is_empty()) {
                Some(raw_second) => {
                    UrlClassifier::try_normalize_navigable_url(raw_second, g.settings.try_https_first)
                        .map(|u| Self::rewrite_file_url_if_doc(&u).unwrap_or(u))
                        .unwrap_or_else(|| raw_second.to_string())
                }
                None if g.settings.split_opens_search => String::new(),
                None => "https://www.google.com".to_string(),
            };
            let new_tab = TabItem::new(space_id, normalized_second);
            let new_id = new_tab.id;
            let new_url = new_tab.url.clone();
            g.snapshot.tabs.push(new_tab);

            let existing_split_id = g
                .snapshot
                .tabs
                .iter()
                .find(|t| t.id == active_id)
                .and_then(|t| t.split_id);

            let mut out = Vec::new();
            if let Some(sid) = existing_split_id {
                if let Some(sp) = g.snapshot.splits.iter_mut().find(|s| s.id == sid) {
                    if sp.tab_ids.len() < 4 {
                        sp.tab_ids.push(new_id);
                        let n = sp.tab_ids.len() as f64;
                        sp.sizes = vec![1.0 / n; sp.tab_ids.len()];
                        sp.focused_tab_id = Some(new_id);
                        if let Some(nt) = g.snapshot.tabs.iter_mut().find(|t| t.id == new_id) {
                            nt.split_id = Some(sid);
                        }
                    }
                }
            } else {
                let sid = Uuid::new_v4();
                let split = TabSplit {
                    id: sid,
                    tab_ids: vec![active_id, new_id],
                    axis: SplitAxis::Horizontal,
                    sizes: vec![0.5, 0.5],
                    focused_tab_id: Some(new_id),
                };
                if let Some(at) = g.snapshot.tabs.iter_mut().find(|t| t.id == active_id) {
                    at.split_id = Some(sid);
                    if Self::is_live_web_url(&at.url) {
                        out.push((at.id, at.space_id, profile_id, at.url.clone(), at.is_private));
                    }
                }
                if let Some(nt) = g.snapshot.tabs.iter_mut().find(|t| t.id == new_id) {
                    nt.split_id = Some(sid);
                }
                g.snapshot.splits.push(split);
            }
            g.active_tab_id = Some(new_id);
            Self::touch_recent(&mut g.recent_tab_history, new_id);
            let blank_id = if new_url.is_empty() {
                Some(new_id)
            } else {
                if Self::is_live_web_url(&new_url) {
                    out.push((new_id, space_id, profile_id, new_url, false));
                }
                None
            };
            (out, blank_id)
        };

        for (tid, sid, pid, u, priv_flag) in to_load {
            self.emit(HostCommand::EnsureTabLoaded {
                tab_id: tid,
                space_id: sid,
                profile_id: pid,
                url: u,
                is_private: priv_flag,
                reload_from_origin: false,
            });
        }
        self.persist_snapshot();
        self.emit_layout_sync();
        self.emit(HostCommand::SyncChromeUi);
        if let Some(tid) = blank_split_tab {
            self.emit(HostCommand::PushChromeJson(json!({
                "type": "ui_action",
                "action": "open_split_search",
                "tabId": tid,
            })));
        }
    }

    pub fn record_history_visit(&self, url: &str, title: &str) {
        if !Self::is_live_web_url(url) {
            return;
        }
        let mut g = self.inner.write().unwrap();
        let is_priv = g
            .active_tab_id
            .and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id))
            .map(|t| t.is_private)
            .unwrap_or(false);
        if is_priv {
            return;
        }
        let key = url.trim_end_matches('/').to_ascii_lowercase();
        let now = Utc::now();
        if let Some(pos) = g.snapshot.history.iter().position(|v| v.key == key) {
            let mut h = g.snapshot.history.remove(pos);
            h.count = h.count.saturating_add(1);
            if !title.trim().is_empty() {
                h.title = title.to_string();
            }
            h.last_visited_utc = now;
            g.snapshot.history.insert(0, h);
        } else {
            g.snapshot.history.insert(
                0,
                HistoryVisit {
                    url: url.to_string(),
                    key,
                    title: if title.trim().is_empty() {
                        url.to_string()
                    } else {
                        title.to_string()
                    },
                    count: 1,
                    last_visited_utc: now,
                    page_text: None,
                },
            );
        }
        let retain_days = g.settings.history_retention_days.max(1) as i64;
        let cutoff = now - Duration::days(retain_days);
        g.snapshot.history.retain(|v| v.last_visited_utc >= cutoff);
        if g.snapshot.history.len() > 2500 {
            g.snapshot.history.truncate(2500);
        }
    }

    pub(crate) fn fallback_devtools_rect(stage_rect: RectSpec, devtools_width: f64) -> RectSpec {
        let max_w = (stage_rect.width - 260).max(260);
        let dw = (devtools_width.round() as i32).clamp(280, max_w.max(280));
        RectSpec {
            x: (stage_rect.x + stage_rect.width - dw).max(stage_rect.x),
            y: stage_rect.y,
            width: dw.min(stage_rect.width.max(280)),
            height: stage_rect.height.max(220),
        }
    }

    pub fn open_or_toggle_devtools(&self, tab_id: Uuid, open_console: bool, toggle_if_open: bool) {
        let (is_live, docked, fallback_rect, was_docked_open) = {
            let mut g = self.inner.write().unwrap();
            let Some(tab) = g.snapshot.tabs.iter().find(|t| t.id == tab_id) else {
                return;
            };
            let is_live = Self::is_live_web_url(&tab.url);
            if !is_live {
                return;
            }
            let docked = g.settings.devtools_docked;
            let fallback_rect = Self::fallback_devtools_rect(g.stage_rect, g.settings.devtools_width);
            let was_open = g.devtools_tabs.contains(&tab_id);
            if cfg!(feature = "cef-engine") && docked {
                if toggle_if_open && was_open {
                    g.devtools_tabs.remove(&tab_id);
                    if g.devtools_rect.map(|(id, _)| id) == Some(tab_id) {
                        g.devtools_rect = None;
                    }
                } else {
                    g.devtools_tabs.insert(tab_id);
                }
            }
            (is_live, docked, fallback_rect, was_open)
        };
        if !is_live {
            return;
        }
        if cfg!(feature = "cef-engine") && docked {
            if toggle_if_open && was_docked_open {
                self.emit(HostCommand::CloseDevTools { tab_id });
            } else {
                let measured = self
                    .inner
                    .read()
                    .unwrap()
                    .devtools_rect
                    .and_then(|(id, r)| if id == tab_id { Some(r) } else { None })
                    .unwrap_or(fallback_rect);
                self.emit(HostCommand::OpenDevTools {
                    tab_id,
                    open_console,
                    docked: true,
                    dock_rect: Some(measured),
                });
            }
            self.emit_layout_sync();
            self.emit(HostCommand::SyncChromeUi);
        } else {
            self.emit(HostCommand::OpenDevTools {
                tab_id,
                open_console,
                docked,
                dock_rect: None,
            });
        }
    }

    pub fn emit_layout_sync(&self) {
        let g = self.inner.read().unwrap();
        let modal_hides = g.modal_hides_tabs || g.modal_open.is_some();
        let peek = g.peek_url.as_ref().map(|u| {
            let sr = g.stage_rect;
            let w = ((sr.width as f64) * 0.78).round().clamp(520.0, 960.0) as i32;
            let h = ((sr.height as f64) * 0.80).round().clamp(420.0, 740.0) as i32;
            let x = sr.x + (sr.width - w) / 2;
            let y = sr.y + (sr.height - h) / 2 + 22;
            (u.clone(), RectSpec { x, y, width: w, height: (h - 44).max(200) })
        });
        let side_panel = if g.settings.show_side_panel {
            g.settings.side_panel_current_url.as_ref().filter(|u| !u.trim().is_empty() && !u.starts_with("ai://")).map(|u| {
                let sr = g.stage_rect;
                let w = (g.settings.side_panel_width.round() as i32).clamp(260, 480);
                (
                    u.clone(),
                    RectSpec {
                        x: sr.x + sr.width - w + 8,
                        y: sr.y + 44,
                        width: (w - 16).max(200),
                        height: (sr.height - 56).max(200),
                    },
                )
            })
        } else {
            None
        };

        let mut devtools: Option<(Uuid, RectSpec)> = None;
        let mut panes = Vec::new();
        if let Some(aid) = g.active_tab_id {
            if let Some(atab) = g.snapshot.tabs.iter().find(|t| t.id == aid) {
                let active_live = if let Some(sid) = atab.split_id {
                    if let Some(sp) = g.snapshot.splits.iter().find(|s| s.id == sid) {
                        let active_focus = sp.focused_tab_id.unwrap_or(aid);
                        let mut any_live = false;
                        for &tid in &sp.tab_ids {
                            if let Some(tab) = g.snapshot.tabs.iter().find(|t| t.id == tid) {
                                if Self::is_live_web_url(&tab.url) {
                                    any_live = true;
                                    if let Some(&rect) = g.pane_rects.get(&tid) {
                                        panes.push(PaneBoundsSpec {
                                            tab_id: tid,
                                            rect,
                                            active: tid == active_focus,
                                        });
                                    }
                                }
                            }
                        }
                        any_live
                    } else {
                        false
                    }
                } else if Self::is_live_web_url(&atab.url) {
                    panes.push(PaneBoundsSpec {
                        tab_id: aid,
                        rect: g.stage_rect,
                        active: true,
                    });
                    true
                } else {
                    false
                };
                if cfg!(feature = "cef-engine")
                    && active_live
                    && !atab.is_sleeping
                    && atab.load_error.is_none()
                    && g.devtools_tabs.contains(&aid)
                {
                    let dt_rect = g
                        .devtools_rect
                        .and_then(|(id, r)| if id == aid { Some(r) } else { None })
                        .unwrap_or_else(|| {
                            Self::fallback_devtools_rect(g.stage_rect, g.settings.devtools_width)
                        });
                    devtools = Some((aid, dt_rect));
                }
            }
        }

        let cutouts = g.shell_cutouts.clone();
        drop(g);
        self.emit(HostCommand::UpdateLayout {
            panes,
            peek,
            side_panel,
            devtools,
            modal_hides_tabs: modal_hides,
            cutouts,
        });
    }

    pub fn is_live_web_url(url: &str) -> bool {
        let u = url.trim().to_ascii_lowercase();
        !u.is_empty() && !u.starts_with("search://")
    }

    pub(super) fn touch_recent(q: &mut VecDeque<Uuid>, id: Uuid) {
        q.retain(|x| *x != id);
        q.push_front(id);
        if q.len() > 40 {
            q.pop_back();
        }
    }

    pub(super) fn validate_http_page_url(raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > 4096 {
            return None;
        }
        let parsed = url::Url::parse(trimmed).ok()?;
        if matches!(parsed.scheme(), "http" | "https") {
            Some(parsed.to_string())
        } else {
            None
        }
    }


    pub fn sleep_tab_by_id(&self, tab_id: Uuid) {
        let now = Utc::now();
        let (switch_to, reason) = {
            let mut g = self.inner.write().unwrap();
            let is_active = g.active_tab_id == Some(tab_id);
            let Some(tab) = g.snapshot.tabs.iter().find(|t| t.id == tab_id).cloned() else {
                return;
            };
            if tab.is_sleeping {
                return;
            }
            if tab.url.trim().is_empty() || tab.url.starts_with("search://") {
                return;
            }
            if tab.is_playing_audio {
                (None, Some("Stays awake: playing sound"))
            } else if tab.has_unsaved_draft {
                (None, Some("Stays awake: holding unsaved draft"))
            } else if tab.keep_awake {
                (None, Some("Stays awake: kept awake"))
            } else {
                let next_active = if is_active {
                    let cur_space = g.active_space_id;
                    g.recent_tab_history
                        .iter()
                        .copied()
                        .find(|id| *id != tab_id && g.snapshot.tabs.iter().any(|t| t.id == *id && t.space_id == cur_space))
                        .or_else(|| {
                            g.snapshot
                                .tabs
                                .iter()
                                .find(|t| t.id != tab_id && t.space_id == cur_space)
                                .map(|t| t.id)
                        })
                } else {
                    None
                };
                if is_active && next_active.is_none() {
                    (None, Some("Stays awake: only tab in space"))
                } else {
                    if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tab_id) {
                        t.is_sleeping = true;
                    }
                    if let Some(next_id) = next_active {
                        g.active_tab_id = Some(next_id);
                        Self::touch_recent(&mut g.recent_tab_history, next_id);
                    }
                    (next_active, None)
                }
            }
        };

        if let Some(msg) = reason {
            self.inner.write().unwrap().transient_toast = Some(msg.to_string());
            self.emit(HostCommand::SyncChromeUi);
            return;
        }
        self.sleeping_since.write().unwrap().insert(tab_id, now);
        self.emit(HostCommand::TrySuspendTab { tab_id });
        if let Some(next_id) = switch_to {
            self.select_tab(next_id);
        } else {
            self.emit_layout_sync();
            self.emit(HostCommand::SyncChromeUi);
        }
    }

    pub fn run_lifecycle_maintenance(&self) {
        let now = Utc::now();
        let on_battery = PowerSessionMonitor::is_on_battery();
        let (to_sleep, to_archive, deep_sleep_mins) = {
            let g = self.inner.read().unwrap();
            let s = TabLifecyclePolicy::find_tabs_to_sleep(
                &g.snapshot.tabs,
                g.active_tab_id,
                &g.settings,
                on_battery,
                now,
            );
            let a = TabLifecyclePolicy::find_tabs_to_archive(
                &g.snapshot.tabs,
                g.active_tab_id,
                &g.settings,
                now,
            );
            (s, a, g.settings.performance_profile.deep_sleep_minutes(on_battery))
        };

        let mut any_changed = false;
        if !to_sleep.is_empty() {
            any_changed = true;
            {
                let mut g = self.inner.write().unwrap();
                for t in &mut g.snapshot.tabs {
                    if to_sleep.contains(&t.id) {
                        t.is_sleeping = true;
                    }
                }
            }
            {
                let mut ss = self.sleeping_since.write().unwrap();
                for &id in &to_sleep {
                    ss.entry(id).or_insert(now);
                }
            }
            for id in to_sleep {
                self.emit(HostCommand::TrySuspendTab { tab_id: id });
            }
        }

        // Deep-sleep reclamation: close Chromium renderer process for sleeping tabs beyond PerformanceProfile threshold
        let to_discard: Vec<Uuid> = {
            let ss = self.sleeping_since.read().unwrap();
            ss.iter()
                .filter(|(_, &since)| (now - since).num_minutes() >= deep_sleep_mins)
                .map(|(&id, _)| id)
                .collect()
        };
        if !to_discard.is_empty() {
            any_changed = true;
            let mut ss = self.sleeping_since.write().unwrap();
            for id in to_discard {
                ss.remove(&id);
                self.emit(HostCommand::DiscardTabWebView { tab_id: id });
            }
        }

        if !to_archive.is_empty() {
            any_changed = true;
            for id in to_archive {
                self.close_tab(id);
            }
        }
        if any_changed {
            self.emit(HostCommand::SyncChromeUi);
        }
    }
}
