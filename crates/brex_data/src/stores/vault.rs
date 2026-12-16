use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use brex_core::models::{AiProviderKind, CredentialRecord, RememberedAgent};
use brex_core::security::SecretProtector;
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VaultPayload {
    pub credentials: Vec<CredentialRecord>,
    pub ai_api_keys: HashMap<String, String>,
    pub proxy_password: Option<String>,
    pub trusted_agents: Vec<RememberedAgent>,
}

pub struct VaultStore {
    vault_path: PathBuf,
    protector: Arc<dyn SecretProtector>,
    gate: Mutex<VaultPayload>,
}

impl VaultStore {
    pub fn new(vault_path: impl AsRef<Path>, protector: Arc<dyn SecretProtector>) -> Self {
        let vp = vault_path.as_ref().to_path_buf();
        let payload = Self::load_internal(&vp, protector.as_ref());
        Self {
            vault_path: vp,
            protector,
            gate: Mutex::new(payload),
        }
    }

    pub fn get_credentials_for_host(&self, host: &str) -> Vec<CredentialRecord> {
        let h = host.to_ascii_lowercase();
        let guard = self.gate.lock().unwrap();
        let mut matches: Vec<CredentialRecord> = guard
            .credentials
            .iter()
            .filter(|c| {
                c.host.eq_ignore_ascii_case(&h)
                    || h.ends_with(&format!(".{}", c.host.to_ascii_lowercase()))
            })
            .cloned()
            .collect();
        matches.sort_by(|a, b| b.last_used_utc.cmp(&a.last_used_utc));
        matches
    }

    pub fn get_all_credentials(&self) -> Vec<CredentialRecord> {
        self.gate.lock().unwrap().credentials.clone()
    }

    pub fn save_or_update_credential(&self, host: &str, username: &str, password: &str) {
        let h = host.to_ascii_lowercase();
        let mut guard = self.gate.lock().unwrap();
        let now = Utc::now();
        if let Some(existing) = guard
            .credentials
            .iter_mut()
            .find(|c| c.host.eq_ignore_ascii_case(&h) && c.username == username)
        {
            existing.password = password.to_string();
            existing.last_used_utc = now;
        } else {
            guard.credentials.push(CredentialRecord {
                id: Uuid::new_v4(),
                host: h,
                username: username.to_string(),
                password: password.to_string(),
                created_utc: now,
                last_used_utc: now,
            });
        }
        let _ = self.persist_internal(&guard);
    }

    pub fn remove_credential(&self, id: Uuid) -> bool {
        let mut guard = self.gate.lock().unwrap();
        let prev = guard.credentials.len();
        guard.credentials.retain(|c| c.id != id);
        let removed = guard.credentials.len() < prev;
        if removed {
            let _ = self.persist_internal(&guard);
        }
        removed
    }

    pub fn import_credentials(&self, incoming: &[CredentialRecord]) {
        let mut guard = self.gate.lock().unwrap();
        for rec in incoming {
            if rec.host.trim().is_empty() || rec.password.is_empty() {
                continue;
            }
            let exists = guard.credentials.iter().any(|c| {
                c.host.eq_ignore_ascii_case(&rec.host) && c.username == rec.username
            });
            if !exists {
                let mut cloned = rec.clone();
                cloned.host = cloned.host.to_ascii_lowercase();
                guard.credentials.push(cloned);
            }
        }
        let _ = self.persist_internal(&guard);
    }

    pub fn get_ai_key(&self, provider: AiProviderKind) -> Option<String> {
        self.gate
            .lock()
            .unwrap()
            .ai_api_keys
            .get(provider.key_name())
            .cloned()
    }

    pub fn set_ai_key(&self, provider: AiProviderKind, api_key: Option<&str>) -> Result<(), String> {
        let mut guard = self.gate.lock().unwrap();
        let trimmed = api_key
            .map(|s| s.trim().trim_matches(|c| c == '"' || c == '\''))
            .filter(|s| !s.is_empty());
        match trimmed {
            Some(k) => {
                guard
                    .ai_api_keys
                    .insert(provider.key_name().to_string(), k.to_string());
            }
            None => {
                guard.ai_api_keys.remove(provider.key_name());
            }
        }
        self.persist_internal(&guard)
    }

    pub fn forget_all_ai_keys(&self) {
        let mut guard = self.gate.lock().unwrap();
        guard.ai_api_keys.clear();
        let _ = self.persist_internal(&guard);
    }

    pub fn get_proxy_password(&self) -> Option<String> {
        self.gate.lock().unwrap().proxy_password.clone()
    }

    pub fn set_proxy_password(&self, password: Option<&str>) {
        let mut guard = self.gate.lock().unwrap();
        guard.proxy_password = password.filter(|s| !s.is_empty()).map(str::to_string);
        let _ = self.persist_internal(&guard);
    }

    pub fn get_trusted_agents(&self) -> Vec<RememberedAgent> {
        let mut guard = self.gate.lock().unwrap();
        Self::prune_expired_agents(&mut guard.trusted_agents);
        guard.trusted_agents.clone()
    }

    pub fn trust_agent(&self, agent: RememberedAgent) {
        let mut guard = self.gate.lock().unwrap();
        guard
            .trusted_agents
            .retain(|a| !a.executable_path.eq_ignore_ascii_case(&agent.executable_path));
        guard.trusted_agents.push(agent);
        let _ = self.persist_internal(&guard);
    }

    pub fn forget_agent(&self, executable_path: &str) {
        let mut guard = self.gate.lock().unwrap();
        let prev = guard.trusted_agents.len();
        guard
            .trusted_agents
            .retain(|a| !a.executable_path.eq_ignore_ascii_case(executable_path));
        if guard.trusted_agents.len() < prev {
            let _ = self.persist_internal(&guard);
        }
    }

    fn prune_expired_agents(agents: &mut Vec<RememberedAgent>) {
        let now = Utc::now();
        agents.retain(|a| {
            (now - a.added_utc) <= Duration::days(30)
                && (now - a.last_used_utc) <= Duration::days(7)
        });
    }

    fn try_read_payload(path: &Path, protector: &dyn SecretProtector) -> Option<VaultPayload> {
        let bytes = fs::read(path).ok()?;
        if bytes.is_empty() {
            return None;
        }
        let plain = protector.unprotect(&bytes).ok()?;
        serde_json::from_slice::<VaultPayload>(&plain).ok()
    }

    fn load_internal(path: &Path, protector: &dyn SecretProtector) -> VaultPayload {
        if let Some(payload) = Self::try_read_payload(path, protector) {
            return payload;
        }
        let bak_path = path.with_extension("bak");
        Self::try_read_payload(&bak_path, protector).unwrap_or_default()
    }

    fn set_private_permissions(path: &Path) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }
        #[cfg(not(unix))]
        let _ = path;
    }

    fn persist_internal(&self, payload: &VaultPayload) -> Result<(), String> {
        use std::io::Write;
        if let Some(dir) = self.vault_path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("Failed to create vault directory: {e}"))?;
        }
        let plain =
            serde_json::to_vec(payload).map_err(|e| format!("Failed to serialize vault: {e}"))?;
        let protected = self
            .protector
            .protect(&plain)
            .map_err(|e| format!("DPAPI encryption failed: {e}"))?;
        let bak_path = self.vault_path.with_extension("bak");
        if self.vault_path.is_file() {
            let _ = fs::copy(&self.vault_path, &bak_path);
            Self::set_private_permissions(&bak_path);
        }
        let tmp = self
            .vault_path
            .with_extension(format!("tmp.{}", Uuid::new_v4().simple()));
        {
            let mut file = fs::File::create(&tmp)
                .map_err(|e| format!("Failed to create vault file: {e}"))?;
            Self::set_private_permissions(&tmp);
            file.write_all(&protected)
                .map_err(|e| format!("Failed to write vault file: {e}"))?;
            let _ = file.sync_all();
        }
        if let Err(err) = fs::rename(&tmp, &self.vault_path) {
            let _ = fs::remove_file(&self.vault_path);
            fs::rename(&tmp, &self.vault_path).map_err(|e| {
                let _ = fs::remove_file(&tmp);
                format!("Failed to commit vault file ({err}): {e}")
            })?;
        }
        Self::set_private_permissions(&self.vault_path);
        Ok(())
    }
}
