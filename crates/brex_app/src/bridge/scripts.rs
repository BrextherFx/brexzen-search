//! Async feeds/AI/updates workers, Shield checks, and document script builders.

use std::path::PathBuf;
use std::sync::Arc;

use brex_core::models::{
    AiProviderKind, BookmarkNode,
};
use brex_core::security::{
    PromptInjectionDetector, ShieldRuleEngine,
};
use brex_services::ai::{AiChatMessage, AiClient};
use brex_services::lifecycle::{
    AppReleaseInfo, UpdateCheckOutcome,
};
use uuid::Uuid;

use super::*;

impl AppState {
    pub(super) fn refresh_live_folder_async(self: &Arc<Self>, folder_id: Uuid) {
        let folder = {
            let g = self.inner.read().unwrap();
            g.snapshot.pin_folders.iter().find(|f| f.id == folder_id).cloned()
        };
        let Some(mut folder) = folder else {
            return;
        };
        let this = Arc::clone(self);
        tokio::spawn(async move {
            if this.feed_poller.refresh_folder(&mut folder).await {
                {
                    let mut g = this.inner.write().unwrap();
                    if let Some(target) = g.snapshot.pin_folders.iter_mut().find(|f| f.id == folder_id) {
                        *target = folder;
                    }
                }
                this.persist_snapshot();
                this.emit(HostCommand::SyncChromeUi);
            }
        });
    }

    pub(super) fn apply_import_result(&self, res: brex_data::importers::ImportResult) {
        let mut g = self.inner.write().unwrap();
        if let Some(bm) = res.imported_bookmarks {
            for child in bm.children {
                g.snapshot.bookmarks.children.push(child);
            }
        }
        for hv in res.imported_history {
            if g.snapshot.history.iter().all(|e| e.key != hv.key) {
                g.snapshot.history.push(hv);
            }
        }
        for sp in res.imported_spaces {
            if g.snapshot.spaces.iter().all(|s| s.id != sp.id) {
                g.snapshot.spaces.push(sp);
            }
        }
        for pf in res.imported_pin_folders {
            if g.snapshot.pin_folders.iter().all(|f| f.id != pf.id) {
                g.snapshot.pin_folders.push(pf);
            }
        }
        for t in res.imported_tabs {
            g.snapshot.tabs.push(t);
        }
        if !res.imported_credentials.is_empty() {
            self.vault.import_credentials(&res.imported_credentials);
        }
        g.transient_toast = Some(if res.warnings.is_empty() {
            "Import complete!".to_string()
        } else {
            res.warnings.join(" ")
        });
        drop(g);
        self.persist_all();
        self.emit(HostCommand::SyncChromeUi);
    }

    pub(super) fn start_ai_turn(self: &Arc<Self>, prompt: String, summarize: bool) {
        let (provider, mut model, has_custom_model, local_ep, active_live_tab, mut page_text, mut history) = {
            let mut g = self.inner.write().unwrap();
            if g.ai_streaming {
                return;
            }
            if !summarize && prompt.trim().is_empty() {
                return;
            }
            let prov = g.settings.ai_provider;
            let custom_m = g
                .settings
                .ai_selected_models
                .get(prov.camel_name())
                .or_else(|| g.settings.ai_selected_models.get(prov.key_name()))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let has_custom = custom_m.is_some();
            let model = custom_m.unwrap_or_else(|| AiClient::get_default_model(prov).to_string());
            let local_ep = g.settings.local_ai_server_url.clone();

            let active_live = g.active_tab_id.filter(|aid| {
                g.snapshot
                    .tabs
                    .iter()
                    .find(|t| t.id == *aid)
                    .map(|t| Self::is_live_web_url(&t.url))
                    .unwrap_or(false)
            });

            let page_text = g
                .active_tab_id
                .and_then(|id| g.last_page_snapshots.get(&id))
                .map(|(_, _, text)| text.clone())
                .unwrap_or_else(|| g.ai_page_text.clone());

            g.ai_page_injection_warning =
                PromptInjectionDetector::contains_injection_attempt(&page_text);
            let display_q = if summarize {
                "Summarize this page".to_string()
            } else {
                prompt.clone()
            };
            g.ai_messages.push(AiChatMessage {
                role: "user".to_string(),
                content: display_q,
            });
            g.ai_streaming = true;
            g.ai_stream_buffer.clear();
            (
                prov,
                model,
                has_custom,
                local_ep,
                active_live,
                page_text,
                g.ai_messages.clone(),
            )
        };

        self.emit(HostCommand::SyncChromeUi);
        if let Some(tid) = active_live_tab {
            self.emit(HostCommand::RefreshAiPageContext { tab_id: tid });
        }
        let api_key = self.vault.get_ai_key(provider);

        let this = Arc::clone(self);
        tokio::spawn(async move {
            // Give CEF a brief window to deliver fresh DOM text on live tabs or SPAs.
            if let Some(tid) = active_live_tab {
                if page_text.trim().is_empty() {
                    for _ in 0..7 {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        if let Some((_, _, fresh)) = this
                            .inner
                            .read()
                            .unwrap()
                            .last_page_snapshots
                            .get(&tid)
                            .cloned()
                        {
                            if !fresh.trim().is_empty() {
                                page_text = fresh;
                                break;
                            }
                        }
                    }
                }
            }

            if !has_custom_model
                && matches!(provider, AiProviderKind::Ollama | AiProviderKind::LmStudio)
            {
                let discovered = this
                    .ai_client
                    .discover_local_models(provider, Some(&local_ep))
                    .await;
                if let Some(first_m) = discovered.first() {
                    model = first_m.clone();
                }
            }

            let (sys_prompt, user_msg) =
                PromptInjectionDetector::build_page_prompts(&page_text, &prompt, summarize);
            if let Some(last) = history.last_mut() {
                last.content = user_msg;
            }

            let res = this
                .ai_client
                .stream_chat(
                    provider,
                    api_key.as_deref(),
                    &model,
                    &sys_prompt,
                    &history,
                    Some(&local_ep),
                    |delta| {
                        this.inner.write().unwrap().ai_stream_buffer.push_str(delta);
                        this.emit(HostCommand::SyncChromeUi);
                    },
                )
                .await;

            let mut g = this.inner.write().unwrap();
            g.ai_streaming = false;
            match res {
                Ok(full) => {
                    let answer = if full.is_empty() {
                        g.ai_stream_buffer.clone()
                    } else {
                        full
                    };
                    if answer.trim().is_empty() {
                        g.ai_messages.push(AiChatMessage {
                            role: "assistant".to_string(),
                            content: format!(
                                "No text was returned by {} ({}). Check your API key, model name, or local server status.",
                                provider.display_name(),
                                model
                            ),
                        });
                    } else {
                        g.ai_messages.push(AiChatMessage {
                            role: "assistant".to_string(),
                            content: answer,
                        });
                    }
                }
                Err(e) => {
                    g.ai_messages.push(AiChatMessage {
                        role: "assistant".to_string(),
                        content: format!("Error: {e}"),
                    });
                }
            }
            g.ai_stream_buffer.clear();
            let sid = g.active_space_id;
            let msgs = g.ai_messages.clone();
            g.space_ai_messages.insert(sid, msgs);
            drop(g);
            this.emit(HostCommand::SyncChromeUi);
        });
    }

    pub fn sync_now(&self) {
        let mut g = self.inner.write().unwrap();
        let Some(ref path_str) = g.settings.folder_sync_path.clone() else {
            return;
        };
        let path = PathBuf::from(path_str);
        let mut svc = self.sync_service.lock().unwrap();
        let mut snap = g.snapshot.clone();
        let mut sets = g.settings.clone();
        if svc.merge_remote_snapshots(&path, &mut snap, &mut sets) {
            g.snapshot = snap;
            g.settings = sets;
        }
        svc.publish_local_snapshot(&path, &g.snapshot, &g.settings);
        g.sync_last_synced = svc.last_synced_utc.map(|d| d.to_rfc3339());
        g.sync_last_error = svc.last_error.clone();
        g.sync_other_devices = svc.other_devices.clone();
        drop(g);
        self.persist_all();
        self.emit(HostCommand::SyncChromeUi);
    }

    pub fn check_updates_async(self: &Arc<Self>) {
        self.check_updates_async_with_feedback(false);
    }

    pub fn check_updates_async_with_feedback(self: &Arc<Self>, manual: bool) {
        {
            let mut g = self.inner.write().unwrap();
            if g.update_status == "checking" || g.update_status == "downloading" {
                return;
            }
            g.update_status = "checking".to_string();
            g.update_error = None;
        }
        self.emit(HostCommand::SyncChromeUi);

        let this = Arc::clone(self);
        let prefer_lite = cfg!(all(feature = "lite-webview2", not(feature = "cef-engine")));
        tokio::spawn(async move {
            let outcome = this
                .update_checker
                .check_with_outcome_for_edition(APP_VERSION, None, prefer_lite)
                .await;
            let now_label = chrono::Local::now().format("%H:%M").to_string();
            let auto_download_rel: Option<AppReleaseInfo> = {
                let mut g = this.inner.write().unwrap();
                g.update_last_checked = Some(now_label);
                match outcome {
                    UpdateCheckOutcome::UpToDate => {
                        g.latest_release = None;
                        g.update_ready_path = None;
                        g.update_error = None;
                        g.update_status = "up_to_date".to_string();
                        if manual {
                            g.transient_toast =
                                Some(format!("Brexzen Search {APP_VERSION} is up to date."));
                        }
                        None
                    }
                    UpdateCheckOutcome::Available(rel) => {
                        let new_ver = rel.version.clone();
                        let same_cached = g
                            .latest_release
                            .as_ref()
                            .map(|prev| prev.version == new_ver)
                            .unwrap_or(false)
                            && g.update_ready_path
                                .as_deref()
                                .map(|p| std::path::Path::new(p).exists())
                                .unwrap_or(false);
                        if !same_cached {
                            g.update_ready_path = None;
                        }
                        if g.settings.update_hidden_build.as_deref() != Some(&new_ver) {
                            g.settings.update_hidden_build = None;
                        }
                        let should_pre_dl = g.settings.updates_auto_install
                            && !same_cached
                            && rel.download_url.is_some()
                            && rel
                                .asset_name
                                .as_deref()
                                .map(|n| n.to_ascii_lowercase().ends_with(".exe"))
                                .unwrap_or(false);
                        g.latest_release = Some(rel.clone());
                        g.update_error = None;
                        if same_cached {
                            g.update_status = "ready".to_string();
                        } else if should_pre_dl {
                            g.update_status = "downloading".to_string();
                        } else {
                            g.update_status = "available".to_string();
                            if manual {
                                g.transient_toast =
                                    Some(format!("Update available: Brexzen Search v{new_ver}"));
                            }
                        }
                        if should_pre_dl { Some(rel) } else { None }
                    }
                    UpdateCheckOutcome::Error(err) => {
                        g.update_status = "error".to_string();
                        g.update_error = Some(err);
                        if manual {
                            g.transient_toast =
                                Some("Could not check GitHub Releases right now.".into());
                        }
                        None
                    }
                }
            };
            this.emit(HostCommand::SyncChromeUi);

            if let Some(rel) = auto_download_rel {
                match this.update_checker.download_and_verify(&rel).await {
                    Ok(path) => {
                        let mut g = this.inner.write().unwrap();
                        g.update_ready_path = Some(path.to_string_lossy().into_owned());
                        g.update_status = "ready".to_string();
                        g.update_error = None;
                        g.transient_toast = Some(format!(
                            "Brexzen Search v{} downloaded and ready to install.",
                            rel.version
                        ));
                    }
                    Err(e) => {
                        let mut g = this.inner.write().unwrap();
                        g.update_status = "available".to_string();
                        g.update_error = Some(e);
                    }
                }
                this.emit(HostCommand::SyncChromeUi);
            }
        });
    }

    pub fn install_update_async(self: &Arc<Self>) {
        let (rel_opt, ready_opt) = {
            let mut g = self.inner.write().unwrap();
            if g.update_status == "downloading" {
                return;
            }
            let r = g.latest_release.clone();
            let p = g.update_ready_path.clone();
            if r.is_some() && p.as_deref().map(|s| !std::path::Path::new(s).exists()).unwrap_or(true) {
                g.update_status = "downloading".to_string();
                g.update_error = None;
            }
            (r, p)
        };
        let Some(rel) = rel_opt else {
            self.check_updates_async_with_feedback(true);
            return;
        };
        self.emit(HostCommand::SyncChromeUi);

        let this = Arc::clone(self);
        tokio::spawn(async move {
            let pkg_path = if let Some(cached) = ready_opt.filter(|p| std::path::Path::new(p).exists())
            {
                Ok(std::path::PathBuf::from(cached))
            } else if rel.download_url.is_some() {
                this.update_checker.download_and_verify(&rel).await
            } else if let Some(html_url) = rel.html_url.clone() {
                this.open_or_navigate_tab(&html_url, true, false, false, None);
                return;
            } else {
                Err("No installer package available for this release".to_string())
            };

            match pkg_path {
                Ok(path) => {
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let is_exe = ext == "exe";
                    let is_appimage = ext == "appimage";
                    if is_exe {
                        {
                            let mut g = this.inner.write().unwrap();
                            g.update_ready_path = Some(path.to_string_lossy().into_owned());
                            g.update_status = "installing".to_string();
                            g.update_error = None;
                        }
                        this.persist_all();
                        let spawn_res = std::process::Command::new(&path)
                            .args(["/SP-", "/SILENT", "/CLOSEAPPLICATIONS", "/RELAUNCH=1"])
                            .spawn();
                        if let Err(e) = spawn_res {
                            let mut g = this.inner.write().unwrap();
                            g.update_status = "error".to_string();
                            g.update_error = Some(format!("Failed to launch installer: {e}"));
                            g.transient_toast =
                                Some("Failed to launch Brexzen Search installer.".into());
                            drop(g);
                            this.emit(HostCommand::SyncChromeUi);
                        } else {
                            this.emit(HostCommand::QuitApplication);
                        }
                    } else if is_appimage && cfg!(target_os = "linux") {
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::PermissionsExt;
                            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
                        }
                        {
                            let mut g = this.inner.write().unwrap();
                            g.update_ready_path = Some(path.to_string_lossy().into_owned());
                            g.update_status = "installing".to_string();
                            g.update_error = None;
                        }
                        this.persist_all();
                        let spawn_res = std::process::Command::new(&path).spawn();
                        if let Err(e) = spawn_res {
                            let mut g = this.inner.write().unwrap();
                            g.update_status = "error".to_string();
                            g.update_error = Some(format!("Failed to launch AppImage: {e}"));
                            g.transient_toast =
                                Some("Failed to launch Brexzen Search AppImage.".into());
                            drop(g);
                            this.emit(HostCommand::SyncChromeUi);
                        } else {
                            this.emit(HostCommand::QuitApplication);
                        }
                    } else {
                        open_in_file_manager(&path, true);
                        let mut g = this.inner.write().unwrap();
                        g.update_ready_path = Some(path.to_string_lossy().into_owned());
                        g.update_status = "ready".to_string();
                        g.transient_toast = Some("Downloaded update package.".into());
                        drop(g);
                        this.emit(HostCommand::SyncChromeUi);
                    }
                }
                Err(e) => {
                    let mut g = this.inner.write().unwrap();
                    g.update_status = "error".to_string();
                    g.update_error = Some(e);
                    g.transient_toast = Some("Update download failed.".into());
                    drop(g);
                    this.emit(HostCommand::SyncChromeUi);
                }
            }
        });
    }

    pub(super) fn remove_bookmark_by_url(node: &mut BookmarkNode, url: &str) -> bool {
        let before = node.children.len();
        node.children
            .retain(|c| !c.url.as_deref().unwrap_or("").eq_ignore_ascii_case(url));
        if node.children.len() < before {
            return true;
        }
        for child in &mut node.children {
            if Self::remove_bookmark_by_url(child, url) {
                return true;
            }
        }
        false
    }

    pub(super) fn remove_bookmark_by_id(node: &mut BookmarkNode, id: Uuid) -> bool {
        let before = node.children.len();
        node.children.retain(|c| c.id != id);
        if node.children.len() < before {
            return true;
        }
        for child in &mut node.children {
            if Self::remove_bookmark_by_id(child, id) {
                return true;
            }
        }
        false
    }

    pub fn should_block_request(&self, req_url: &str, doc_host: Option<&str>) -> (bool, bool) {
        let g = self.inner.read().unwrap();
        let block = ShieldRuleEngine::should_block_request(
            req_url,
            doc_host,
            g.settings.shield_enabled,
            &g.settings.shield_disabled_hosts,
        );
        (block, g.settings.send_global_privacy_control)
    }

    pub fn record_blocked_request(&self, tab_id: Uuid) {
        let mut g = self.inner.write().unwrap();
        let count = g.tab_blocked_counts.entry(tab_id).or_insert(0);
        *count = count.saturating_add(1);
        let c = *count;
        drop(g);
        if c == 1 || c % 5 == 0 {
            self.emit(HostCommand::SyncChromeUi);
        }
    }

    pub fn reset_blocked_count(&self, tab_id: Uuid) {
        self.inner.write().unwrap().tab_blocked_counts.remove(&tab_id);
    }

    pub fn build_navigation_completed_script(&self, tab_id: Uuid, page_url: &str) -> String {
        let g = self.inner.read().unwrap();
        let host = url::Url::parse(page_url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        let is_private = g
            .snapshot
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.is_private)
            .unwrap_or(false);

        let mut script = String::new();
        // Shield cosmetic hide (idempotent style element)
        if g.settings.shield_enabled
            && !g
                .settings
                .shield_disabled_hosts
                .iter()
                .any(|h| h.eq_ignore_ascii_case(&host))
        {
            let css = ShieldRuleEngine::build_cosmetic_hide_css(&host);
            script.push_str(&format!(
                "(()=>{{let el=document.getElementById('__search_shield_style')||(()=>{{let s=document.createElement('style');s.id='__search_shield_style';(document.head||document.documentElement).appendChild(s);return s;}})();el.textContent={};}})();\n",
                serde_json::to_string(&css).unwrap_or_default()
            ));
        } else {
            script.push_str("document.getElementById('__search_shield_style')?.remove();\n");
        }

        // Dusk Darkening
        let dusk_on = !g.dusk_paused
            && g.settings.darken_light_pages
            && !g
                .settings
                .dusk_disabled_hosts
                .iter()
                .any(|h| h.eq_ignore_ascii_case(&host));
        script.push_str(&format!(
            "window.__search?.setDusk?.({});\n",
            if dusk_on { "true" } else { "false" }
        ));

        // Link Hover Bubble & Gestures
        script.push_str(&format!(
            "if(window.__searchLinkHover){{window.__searchLinkHover.hoverBubble={};window.__searchLinkHover.backspaceBack={};window.__searchLinkHover.altSplit={};}}\n",
            g.settings.show_hovered_link_bubble,
            g.settings.backspace_goes_back,
            g.settings.alt_click_opens_split
        ));

        // Site Veil Hidden Elements
        let rules: Vec<serde_json::Value> = g
            .snapshot
            .veil_rules
            .iter()
            .filter(|r| r.host.eq_ignore_ascii_case(&host))
            .map(|r| serde_json::json!({ "selector": r.selector, "width": r.width, "height": r.height, "dx": r.dx, "dy": r.dy }))
            .collect();
        if !rules.is_empty() {
            script.push_str(&format!(
                "window.__search?.applyVeilRules?.({});\n",
                serde_json::to_string(&rules).unwrap_or_else(|_| "[]".into())
            ));
        }

        // User Site Styles
        if g.settings.enable_site_styles {
            for st in &g.snapshot.site_styles {
                if st.enabled && st.host.eq_ignore_ascii_case(&host) {
                    script.push_str(&format!(
                        "(()=>{{let el=document.getElementById('__search-user-style')||(()=>{{let s=document.createElement('style');s.id='__search-user-style';(document.head||document.documentElement).appendChild(s);return s;}})();el.textContent={};}})();\n",
                        serde_json::to_string(&st.css).unwrap_or_default()
                    ));
                }
            }
        }

        let shield_active = g.settings.shield_enabled
            && !g
                .settings
                .shield_disabled_hosts
                .iter()
                .any(|h| h.eq_ignore_ascii_case(&host));
        // Video Keys & AutoScroll & YouTube Ads & Media Sniffer
        script.push_str(&format!(
            "if(window.__searchVideoKeys){{window.__searchVideoKeys.enabled={};window.__searchVideoKeys.waitForClick={};window.__searchVideoKeys.doubleEsc={};}}\nif(window.__searchAutoScroll){{window.__searchAutoScroll.middleClickEnabled={};window.__searchAutoScroll.smoothWheel={};}}\nif(window.__searchYoutubeAds){{window.__searchYoutubeAds.enabled={};window.__searchYoutubeAds.sweep?.();}}\nif(window.__searchMediaSniffer){{setTimeout(()=>window.__searchMediaSniffer.scan?.(),350);}}\n",
            g.settings.space_and_arrows_control_videos,
            g.settings.videos_wait_for_click,
            g.settings.press_esc_twice_for_full_screen,
            g.settings.middle_click_auto_scroll,
            g.settings.smooth_mouse_wheel,
            shield_active
        ));

        // Extensions content scripts
        for (ext_css, ext_js) in
            self.extensions_svc
                .collect_matching_injections(&g.extensions, page_url, is_private)
        {
            if !ext_css.is_empty() {
                script.push_str(&format!(
                    "(()=>{{let s=document.createElement('style');s.textContent={};(document.head||document.documentElement).appendChild(s);}})();\n",
                    serde_json::to_string(&ext_css).unwrap_or_default()
                ));
            }
            if !ext_js.is_empty() {
                script.push_str(&ext_js);
                script.push('\n');
            }
        }

        // Form autofill suggestion payload if fill_sign_ins enabled (never in Private tabs or over plaintext HTTP)
        let is_https = page_url.to_ascii_lowercase().starts_with("https://");
        if g.settings.fill_sign_ins && !is_private && is_https && !host.is_empty() {
            let creds = self.vault.get_credentials_for_host(&host);
            if let Some(first) = creds.first() {
                script.push_str(&format!(
                    "window.__search?.fillLogin?.({},{});\n",
                    serde_json::to_string(&first.username).unwrap_or_default(),
                    serde_json::to_string(&first.password).unwrap_or_default(),
                ));
            }
        }

        script
    }
}

pub(crate) fn open_in_file_manager(path: &std::path::Path, reveal: bool) {
    #[cfg(windows)]
    {
        if reveal {
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", path.display()))
                .spawn();
        } else {
            let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
        }
    }
    #[cfg(not(windows))]
    {
        let target = if reveal {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}
