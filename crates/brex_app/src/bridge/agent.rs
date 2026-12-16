//! Coding-agent browser bridge implementation with Authenticode + interactive consent.


use brex_core::models::TabItem;
use brex_core::security::UrlClassifier;
use brex_win::ipc::{
    AgentBrowserBridge, AgentConsentDecision, AgentConsentPromptResult, AgentPageSnapshot,
    AgentTabSummary,
};
use brex_win::security::AgentClientIdentity;
use tokio::sync::oneshot;
use uuid::Uuid;

use super::*;

impl AppState {
    /// Resolves and normalizes a URL for MCP or IPC agent tabs, rejecting dangerous or non-navigable schemes
    /// and routing local document paths to the built-in Document Studio (`search://doc?path=...`).
    pub(crate) fn normalize_agent_url(raw_url: &str) -> Result<String, String> {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() {
            return Err("Parameter 'url' must not be empty.".to_string());
        }
        let Some(mut normalized) = UrlClassifier::try_normalize_navigable_url(trimmed, true) else {
            return Err(format!("Unsupported or invalid URL scheme: '{trimmed}'"));
        };
        if normalized.to_ascii_lowercase().starts_with("mailto:") {
            return Err(format!("Unsupported or non-browsable URL scheme: '{trimmed}'"));
        }
        if let Some(doc_url) = Self::rewrite_file_url_if_doc(&normalized) {
            normalized = doc_url;
        }
        Ok(normalized)
    }

    /// Polls `HostCommand::AgentWaitFor` synchronously at 120ms intervals up to `timeout_ms` (clamped 100..=30000ms)
    /// so WebView2, CEF, and WebKitGTK share reliable non-blocking wait semantics without JS async-IIFE or UAF bugs.
    pub(crate) async fn poll_wait_for(
        &self,
        tab_id: Uuid,
        selector: Option<String>,
        text: Option<String>,
        timeout_ms: u32,
    ) -> bool {
        let clamped = timeout_ms.clamp(100, 30_000) as u64;
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(clamped);
        loop {
            let (tx, rx) = oneshot::channel();
            self.emit(HostCommand::AgentWaitFor {
                tab_id,
                selector: selector.clone(),
                text: text.clone(),
                timeout_ms: 0,
                reply: tx,
            });
            if matches!(
                tokio::time::timeout(std::time::Duration::from_millis(800), rx).await,
                Ok(Ok(true))
            ) {
                return true;
            }
            let now = tokio::time::Instant::now();
            if now >= deadline {
                return false;
            }
            let step = std::time::Duration::from_millis(120).min(deadline.saturating_duration_since(now));
            tokio::time::sleep(step).await;
        }
    }
}

impl AgentBrowserBridge for AppState {
    fn is_coding_agents_enabled(&self) -> bool {
        self.inner.read().unwrap().settings.coding_agents_enabled
    }

    fn list_non_private_tabs(&self, include_user_tabs: bool) -> Vec<AgentTabSummary> {
        let g = self.inner.read().unwrap();
        g.snapshot
            .tabs
            .iter()
            .filter(|t| !t.is_private && (include_user_tabs || t.is_agent_owned))
            .map(|t| AgentTabSummary {
                id: t.id,
                space_id: t.space_id,
                url: t.url.clone(),
                title: t.display_title().to_string(),
                is_agent_owned: t.is_agent_owned,
            })
            .collect()
    }

    async fn open_agent_tab(&self, url: &str, space_id: Option<Uuid>) -> anyhow::Result<AgentTabSummary> {
        let normalized = Self::normalize_agent_url(url).map_err(anyhow::Error::msg)?;
        let tid = {
            let mut g = self.inner.write().unwrap();
            let sid = space_id.unwrap_or(g.active_space_id);
            let mut tab = TabItem::new(sid, &normalized);
            tab.is_agent_owned = true;
            tab.is_loading = Self::is_live_web_url(&normalized);
            let id = tab.id;
            g.snapshot.tabs.push(tab);
            id
        };
        let (sid, pid) = {
            let g = self.inner.read().unwrap();
            (
                g.snapshot.tabs.iter().find(|t| t.id == tid).map(|t| t.space_id).unwrap_or(g.active_space_id),
                g.active_profile_id,
            )
        };
        if Self::is_live_web_url(&normalized) {
            self.emit(HostCommand::EnsureTabLoaded {
                tab_id: tid,
                space_id: sid,
                profile_id: pid,
                url: normalized.clone(),
                is_private: false,
                reload_from_origin: false,
            });
        }
        self.persist_snapshot();
        self.emit(HostCommand::SyncChromeUi);
        Ok(AgentTabSummary {
            id: tid,
            space_id: sid,
            url: normalized,
            title: "Agent Tab".to_string(),
            is_agent_owned: true,
        })
    }

    async fn read_page(&self, tab_id: Uuid) -> Option<AgentPageSnapshot> {
        let (tx, rx) = oneshot::channel();
        self.emit(HostCommand::AgentReadPage { tab_id, reply: tx });
        rx.await.ok().flatten()
    }

    async fn wait_for(
        &self,
        tab_id: Uuid,
        selector: Option<&str>,
        text: Option<&str>,
        timeout_ms: u32,
    ) -> bool {
        self.poll_wait_for(
            tab_id,
            selector.map(str::to_string),
            text.map(str::to_string),
            timeout_ms,
        )
        .await
    }

    async fn act(
        &self,
        tab_id: Uuid,
        action: &str,
        selector: &str,
        value: Option<&str>,
    ) -> (bool, String) {
        let (tx, rx) = oneshot::channel();
        self.emit(HostCommand::AgentAct {
            tab_id,
            action: action.to_string(),
            selector: selector.to_string(),
            value: value.map(str::to_string),
            reply: tx,
        });
        rx.await.unwrap_or((false, "Browser window unavailable".to_string()))
    }

    async fn close_agent_tab(&self, tab_id: Uuid) -> bool {
        let is_agent = self
            .inner
            .read()
            .unwrap()
            .snapshot
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.is_agent_owned)
            .unwrap_or(false);
        if is_agent {
            self.close_tab(tab_id);
        }
        is_agent
    }

    async fn request_user_consent(&self, identity: AgentClientIdentity) -> AgentConsentPromptResult {
        let req_id = Uuid::new_v4();
        let (tx, rx) = oneshot::channel();
        self.consent_waiters.lock().unwrap().insert(req_id, tx);
        {
            let mut g = self.inner.write().unwrap();
            g.consent_queue.push(PendingConsentModal {
                request_id: req_id,
                client_name: identity.client_name,
                executable_path: identity.executable_path,
                is_signed: identity.is_signed,
                signer_name: identity.signer_name,
                verification_status: identity.verification_status,
            });
            g.modal_open = Some("consent".to_string());
        }
        self.emit_layout_sync();
        self.emit(HostCommand::SyncChromeUi);
        rx.await.unwrap_or(AgentConsentPromptResult {
            decision: AgentConsentDecision::Deny,
            can_see_open_tabs: false,
        })
    }
}

