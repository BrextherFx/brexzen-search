//! Zero-knowledge E2EE AWS Cloud Sync client for Brexzen Search.
//!
//! Server protocol matches `aws-backend/` (Cognito + API Gateway HTTP API + DynamoDB + S3):
//! - Authentication tokens live in the local OS-encrypted vault (`VaultStore` DPAPI/AES-256-GCM).
//! - Encryption keys (`DEK`) are never transmitted to AWS; only the wrapped `CloudKeyEnvelope`
//!   and gzip + AES-256-GCM `CloudVaultCipherBlob` cross the network over HTTPS.

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{anyhow, Context};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use brex_core::crypto::{
    build_security_questions_bundle, compute_secqa_verify_hash, initialize_cloud_envelope,
    open_cloud_payload, resolved_default_cloud_endpoint, rotate_envelope_passphrase,
    seal_cloud_payload, unlock_envelope_with_passphrase, unlock_envelope_with_save_code,
    unwrap_dek_with_secqa, CloudKeyEnvelope, CloudVaultCipherBlob, KdfParams,
    DEFAULT_CLOUD_SYNC_URL,
};
use brex_core::models::{
    AppSettings, BookmarkNode, CloudSyncPayloadV1, ConnectedDeviceRecord, CredentialRecord,
    Profile, ProfileDataSnapshot, SyncTombstone, UserContactCard,
};
use brex_core::security::UrlClassifier;
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

use super::FolderSyncService;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct CloudSyncSession {
    pub endpoint: String,
    pub email: String,
    pub user_sub: String,
    pub id_token: String,
    pub access_token: String,
    pub refresh_token: String,
    pub envelope: Option<CloudKeyEnvelope>,
    pub revision: u64,
    pub device_id: String,
    pub device_name: String,
    pub last_synced_utc: Option<DateTime<Utc>>,
    pub last_device_name: Option<String>,
    pub pending_confirmation: bool,
    pub cached_dek_b64: Option<String>,
    #[serde(default)]
    pub security_questions: Vec<String>,
    #[serde(default)]
    pub connected_devices: Vec<ConnectedDeviceRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineVaultArchive {
    pub magic: String,
    pub envelope: CloudKeyEnvelope,
    pub blob: CloudVaultCipherBlob,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSyncPublicStatus {
    pub configured: bool,
    pub signed_in: bool,
    pub pending_confirmation: bool,
    pub envelope_initialized: bool,
    pub unlocked: bool,
    pub syncing: bool,
    pub email: Option<String>,
    pub endpoint: String,
    pub revision: u64,
    pub key_id: Option<String>,
    pub last_synced: Option<String>,
    pub last_error: Option<String>,
    pub last_device: Option<String>,
    pub has_security_questions: bool,
    pub security_questions: Vec<String>,
    pub connected_devices: Vec<ConnectedDeviceRecord>,
    pub effective_endpoint: String,
    pub has_custom_endpoint: bool,
    pub default_endpoint_configured: bool,
    pub device_id: String,
    pub device_name: String,
}

#[derive(Debug, Clone, Default)]
pub struct LocalSyncContext {
    pub profiles: Vec<Profile>,
    pub active_profile_id: Uuid,
    pub contact_card: UserContactCard,
    pub settings: AppSettings,
    pub snapshot: ProfileDataSnapshot,
    pub credentials: Vec<CredentialRecord>,
    pub ai_api_keys: HashMap<String, String>,
    pub proxy_password: Option<String>,
    pub tombstones: Vec<SyncTombstone>,
}

#[derive(Debug, Clone, Default)]
pub struct SyncMergeOutcome {
    pub changed_profiles: Option<(Vec<Profile>, Uuid)>,
    pub changed_contact: Option<UserContactCard>,
    pub changed_settings: Option<AppSettings>,
    pub changed_snapshot: Option<ProfileDataSnapshot>,
    pub incoming_credentials: Vec<CredentialRecord>,
    pub incoming_ai_keys: HashMap<String, String>,
    pub incoming_proxy_password: Option<String>,
    pub merged_tombstones: Vec<SyncTombstone>,
    pub new_revision: u64,
}

pub struct CloudSyncClient {
    http: Client,
    pub device_id: String,
    pub device_name: String,
    pub session: Option<CloudSyncSession>,
    pub unlocked_dek: Option<Zeroizing<[u8; 32]>>,
    pub last_error: Option<String>,
    pub syncing: bool,
}

impl Default for CloudSyncClient {
    fn default() -> Self {
        Self::new()
    }
}

impl CloudSyncClient {
    pub fn new() -> Self {
        let comp = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "BrexzenDevice".to_string());
        let user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "user".to_string());
        let device_id = format!("{comp}_{user}")
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
            .take(64)
            .collect();

        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            http,
            device_id,
            device_name: comp,
            session: None,
            unlocked_dek: None,
            last_error: None,
            syncing: false,
        }
    }

    pub fn load_session_json(&mut self, raw_json: Option<&str>) {
        let Some(raw) = raw_json.filter(|s| !s.trim().is_empty()) else {
            return;
        };
        if let Ok(mut sess) = serde_json::from_str::<CloudSyncSession>(raw) {
            if let Some(ref b64) = sess.cached_dek_b64 {
                if let Ok(bytes) = B64.decode(b64) {
                    if bytes.len() == 32 {
                        let mut key = Zeroizing::new([0u8; 32]);
                        key.copy_from_slice(&bytes);
                        self.unlocked_dek = Some(key);
                    }
                }
            }
            if sess.device_id.is_empty() {
                sess.device_id = self.device_id.clone();
            }
            if sess.device_name.is_empty() {
                sess.device_name = self.device_name.clone();
            }
            self.session = Some(sess);
        }
    }

    pub fn export_session_json(&self) -> Option<String> {
        self.session
            .as_ref()
            .and_then(|s| serde_json::to_string(s).ok())
    }

    pub fn status(&self, configured_endpoint: &str) -> CloudSyncPublicStatus {
        let sess = self.session.as_ref();
        let custom_ep = configured_endpoint.trim().trim_end_matches('/').to_string();
        let effective_ep = sess
            .map(|s| s.endpoint.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if !custom_ep.is_empty() {
                    custom_ep.clone()
                } else {
                    resolved_default_cloud_endpoint().to_string()
                }
            });
        CloudSyncPublicStatus {
            configured: !effective_ep.is_empty(),
            signed_in: sess.map(|s| !s.id_token.is_empty()).unwrap_or(false),
            pending_confirmation: sess.map(|s| s.pending_confirmation).unwrap_or(false),
            envelope_initialized: sess.and_then(|s| s.envelope.as_ref()).is_some(),
            unlocked: self.unlocked_dek.is_some(),
            syncing: self.syncing,
            email: sess.map(|s| s.email.clone()).filter(|s| !s.is_empty()),
            endpoint: effective_ep.clone(),
            revision: sess.map(|s| s.revision).unwrap_or(0),
            key_id: sess
                .and_then(|s| s.envelope.as_ref())
                .map(|e| e.key_id.clone()),
            last_synced: sess
                .and_then(|s| s.last_synced_utc)
                .map(|d| d.to_rfc3339()),
            last_error: self.last_error.clone(),
            last_device: sess.and_then(|s| s.last_device_name.clone()),
            has_security_questions: sess
                .map(|s| !s.security_questions.is_empty())
                .unwrap_or(false),
            security_questions: sess
                .map(|s| s.security_questions.clone())
                .unwrap_or_default(),
            connected_devices: sess
                .map(|s| s.connected_devices.clone())
                .unwrap_or_default(),
            effective_endpoint: effective_ep,
            has_custom_endpoint: !custom_ep.is_empty(),
            default_endpoint_configured: DEFAULT_CLOUD_SYNC_URL.is_some(),
            device_id: self.device_id.clone(),
            device_name: self.device_name.clone(),
        }
    }

    pub fn resolve_endpoint(raw: &str) -> anyhow::Result<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            Self::normalize_endpoint(resolved_default_cloud_endpoint())
        } else {
            Self::normalize_endpoint(trimmed)
        }
    }

    /// Rejects insecure plain `http://` endpoints except loopback addresses used in local testing.
    pub fn normalize_endpoint(raw: &str) -> anyhow::Result<String> {
        let trimmed = raw.trim().trim_end_matches('/');
        let uri = Url::parse(trimmed).context("Enter a valid AWS API Gateway HTTPS URL")?;
        let host = uri.host_str().unwrap_or("");
        match uri.scheme() {
            "https" => {}
            "http" if UrlClassifier::is_local_host(host) => {}
            _ => return Err(anyhow!("Cloud sync endpoint must use HTTPS.")),
        }
        Ok(trimmed.to_string())
    }

    pub fn current_platform() -> &'static str {
        if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "linux") {
            "linux"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "desktop"
        }
    }

    pub async fn register_account(
        &mut self,
        raw_endpoint: &str,
        email: &str,
        account_password: &str,
    ) -> anyhow::Result<bool> {
        let endpoint = Self::resolve_endpoint(raw_endpoint)?;
        let clean_email = email.trim().to_ascii_lowercase();
        let resp = self
            .http
            .post(format!("{endpoint}/auth/register"))
            .json(&json!({ "email": clean_email, "password": account_password }))
            .send()
            .await
            .context("Unable to reach Cloud Sync server")?;
        let val = Self::read_api_json(resp).await?;
        let confirmed = val.get("confirmed").and_then(|v| v.as_bool()).unwrap_or(false);
        let sub = val
            .get("userSub")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        self.session = Some(CloudSyncSession {
            endpoint,
            email: clean_email,
            user_sub: sub,
            device_id: self.device_id.clone(),
            device_name: self.device_name.clone(),
            pending_confirmation: !confirmed,
            ..Default::default()
        });
        self.last_error = None;
        Ok(confirmed)
    }

    pub async fn confirm_registration(
        &mut self,
        raw_endpoint: &str,
        email: &str,
        code: &str,
    ) -> anyhow::Result<()> {
        let endpoint = Self::resolve_endpoint(raw_endpoint)?;
        let clean_email = email.trim().to_ascii_lowercase();
        let resp = self
            .http
            .post(format!("{endpoint}/auth/confirm"))
            .json(&json!({ "email": clean_email, "code": code.trim() }))
            .send()
            .await
            .context("Unable to confirm email code")?;
        let _ = Self::read_api_json(resp).await?;
        if let Some(ref mut sess) = self.session {
            sess.pending_confirmation = false;
        }
        self.last_error = None;
        Ok(())
    }

    pub async fn resend_confirmation(
        &mut self,
        raw_endpoint: &str,
        email: &str,
    ) -> anyhow::Result<()> {
        let endpoint = Self::resolve_endpoint(raw_endpoint)?;
        let clean_email = email.trim().to_ascii_lowercase();
        let resp = self
            .http
            .post(format!("{endpoint}/auth/resend"))
            .json(&json!({ "email": clean_email }))
            .send()
            .await
            .context("Unable to resend verification code")?;
        let _ = Self::read_api_json(resp).await?;
        self.last_error = None;
        Ok(())
    }

    pub async fn send_forgot_password_otp(
        &mut self,
        raw_endpoint: &str,
        email: &str,
    ) -> anyhow::Result<String> {
        let endpoint = Self::resolve_endpoint(raw_endpoint)?;
        let clean_email = email.trim().to_ascii_lowercase();
        let resp = self
            .http
            .post(format!("{endpoint}/auth/forgot-password"))
            .json(&json!({ "email": clean_email }))
            .send()
            .await
            .context("Failed to send reset OTP")?;
        let val = Self::read_api_json(resp).await?;
        self.last_error = None;
        Ok(val
            .get("destination")
            .and_then(|v| v.as_str())
            .unwrap_or(&clean_email)
            .to_string())
    }

    /// Signs in via `/auth/login`, fetches existing key envelope + security questions if present (`true` = exists, `false` = needs init),
    /// and automatically unlocks E2EE vault when the account password also unlocks the wrapped envelope.
    pub async fn sign_in(
        &mut self,
        raw_endpoint: &str,
        email: &str,
        account_password: &str,
    ) -> anyhow::Result<bool> {
        let endpoint = Self::resolve_endpoint(raw_endpoint)?;
        let clean_email = email.trim().to_ascii_lowercase();
        let resp = self
            .http
            .post(format!("{endpoint}/auth/login"))
            .json(&json!({ "email": clean_email, "password": account_password }))
            .send()
            .await
            .context("Sign-in request failed")?;
        let val = Self::read_api_json(resp).await?;
        let id_token = val
            .get("idToken")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow!("Authentication response missing idToken"))?
            .to_string();
        let access_token = val
            .get("accessToken")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let refresh_token = val
            .get("refreshToken")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let user_sub = extract_jwt_sub(&id_token).unwrap_or_else(|| clean_email.clone());

        self.unlocked_dek = None;
        self.session = Some(CloudSyncSession {
            endpoint: endpoint.clone(),
            email: clean_email,
            user_sub,
            id_token: id_token.clone(),
            access_token,
            refresh_token,
            envelope: None,
            revision: 0,
            device_id: self.device_id.clone(),
            device_name: self.device_name.clone(),
            last_synced_utc: None,
            last_device_name: None,
            pending_confirmation: false,
            cached_dek_b64: None,
            security_questions: Vec::new(),
            connected_devices: Vec::new(),
        });

        let env_resp = self
            .http
            .get(format!("{endpoint}/v1/sync/envelope"))
            .bearer_auth(&id_token)
            .send()
            .await
            .context("Failed to fetch cloud key envelope")?;

        if env_resp.status().as_u16() == 404 {
            self.last_error = None;
            return Ok(false);
        }
        let env_json = Self::read_api_json(env_resp).await?;
        let env: CloudKeyEnvelope = serde_json::from_value(
            env_json
                .get("envelope")
                .cloned()
                .ok_or_else(|| anyhow!("Malformed envelope payload from server"))?,
        )?;
        if let Some(ref mut sess) = self.session {
            sess.envelope = Some(env.clone());
        }
        // Zero-friction unlock: if user's account password wraps their cloud DEK, unlock immediately.
        if let Ok(dek) = unlock_envelope_with_passphrase(&env, account_password) {
            if let Some(ref mut sess) = self.session {
                sess.cached_dek_b64 = Some(B64.encode(&*dek));
            }
            self.unlocked_dek = Some(dek);
        }
        let _ = self.fetch_security_questions_for_session().await;
        self.last_error = None;
        Ok(true)
    }

    pub async fn fetch_security_questions_for_session(&mut self) -> anyhow::Result<Vec<String>> {
        let endpoint = self
            .session
            .as_ref()
            .map(|s| s.endpoint.clone())
            .ok_or_else(|| anyhow!("Not signed in"))?;
        let token = self.ensure_valid_id_token().await?;
        let resp = self
            .http
            .get(format!("{endpoint}/v1/sync/secqa"))
            .bearer_auth(&token)
            .send()
            .await
            .context("Failed to fetch security questions")?;
        if resp.status().as_u16() == 404 {
            if let Some(ref mut s) = self.session {
                s.security_questions.clear();
            }
            return Ok(Vec::new());
        }
        let val = Self::read_api_json(resp).await?;
        let questions: Vec<String> = val
            .get("questions")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        if let Some(ref mut s) = self.session {
            s.security_questions = questions.clone();
        }
        Ok(questions)
    }

    pub async fn save_security_questions(
        &mut self,
        questions: &[String],
        answers: &[String],
        kdf: KdfParams,
    ) -> anyhow::Result<Vec<String>> {
        let dek = self
            .unlocked_dek
            .as_ref()
            .ok_or_else(|| anyhow!("Sign in and unlock your Cloud Profile first"))?
            .clone();
        let (endpoint, key_id) = {
            let s = self
                .session
                .as_ref()
                .ok_or_else(|| anyhow!("Not signed in to Cloud Sync"))?;
            let kid = s
                .envelope
                .as_ref()
                .map(|e| e.key_id.clone())
                .unwrap_or_else(|| "v1".to_string());
            (s.endpoint.clone(), kid)
        };
        let bundle = build_security_questions_bundle(&dek, &key_id, questions, answers, kdf)?;
        let saved_questions = bundle.questions.clone();
        let token = self.ensure_valid_id_token().await?;
        let resp = self
            .http
            .put(format!("{endpoint}/v1/sync/secqa"))
            .bearer_auth(&token)
            .json(&json!({ "secqa": &bundle }))
            .send()
            .await
            .context("Failed to save security questions to cloud")?;
        let _ = Self::read_api_json(resp).await?;
        if let Some(ref mut s) = self.session {
            s.security_questions = saved_questions.clone();
        }
        self.last_error = None;
        Ok(saved_questions)
    }

    /// Forgot-Password Recovery: confirms Cognito Email OTP + new password, signs in, verifies cloud Security Questions,
    /// unwraps `qaWrappedDekB64`, and re-wraps the vault DEK under `new_password` so auto-sync restores everything cleanly.
    pub async fn recover_account_with_otp_and_secqa(
        &mut self,
        raw_endpoint: &str,
        email: &str,
        otp_code: &str,
        new_password: &str,
        answers: &[String],
    ) -> anyhow::Result<bool> {
        let endpoint = Self::resolve_endpoint(raw_endpoint)?;
        let clean_email = email.trim().to_ascii_lowercase();
        let reset_resp = self
            .http
            .post(format!("{endpoint}/auth/confirm-forgot-password"))
            .json(&json!({
                "email": clean_email,
                "code": otp_code.trim(),
                "newPassword": new_password,
            }))
            .send()
            .await
            .context("Failed to verify email OTP for password reset")?;
        let _ = Self::read_api_json(reset_resp).await?;

        let has_env = self.sign_in(&endpoint, &clean_email, new_password).await?;
        if !has_env {
            return Ok(false);
        }
        if self.unlocked_dek.is_some() {
            return Ok(true);
        }

        let token = self.ensure_valid_id_token().await?;
        let qa_get = self
            .http
            .get(format!("{endpoint}/v1/sync/secqa"))
            .bearer_auth(&token)
            .send()
            .await
            .context("Failed to fetch security questions metadata")?;
        let qa_meta = Self::read_api_json(qa_get).await?;
        let qa_salt_b64 = qa_meta
            .get("qaSaltB64")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Security question metadata missing salt"))?
            .to_string();
        let qa_kdf: KdfParams = serde_json::from_value(
            qa_meta
                .get("kdf")
                .cloned()
                .ok_or_else(|| anyhow!("Security question metadata missing KDF"))?,
        )?;
        let (_, verify_hash_b64) = compute_secqa_verify_hash(answers, &qa_salt_b64, &qa_kdf)?;

        let verify_resp = self
            .http
            .post(format!("{endpoint}/v1/sync/secqa/verify"))
            .bearer_auth(&token)
            .json(&json!({ "qaVerifyHashB64": verify_hash_b64 }))
            .send()
            .await
            .context("Security question verification failed")?;
        let verify_json = Self::read_api_json(verify_resp).await?;
        let wrapped_dek_b64 = verify_json
            .get("qaWrappedDekB64")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing wrapped key in security question response"))?;
        let dek = unwrap_dek_with_secqa(wrapped_dek_b64, &qa_salt_b64, &qa_kdf, answers)?;

        if let Some(old_env) = self.session.as_ref().and_then(|s| s.envelope.clone()) {
            let rotated = rotate_envelope_passphrase(&old_env, &dek, new_password, old_env.kdf.clone())?;
            let put_resp = self
                .http
                .put(format!("{endpoint}/v1/sync/envelope"))
                .bearer_auth(&token)
                .json(&json!({
                    "expectedKeyId": old_env.key_id,
                    "envelope": &rotated,
                }))
                .send()
                .await
                .context("Failed to rotate envelope to new password")?;
            let _ = Self::read_api_json(put_resp).await?;
            if let Some(ref mut s) = self.session {
                s.envelope = Some(rotated);
            }
        }
        if let Some(ref mut s) = self.session {
            s.cached_dek_b64 = Some(B64.encode(&*dek));
        }
        self.unlocked_dek = Some(dek);
        self.last_error = None;
        Ok(true)
    }

    pub async fn check_head_revision(&mut self) -> anyhow::Result<Option<u64>> {
        let (endpoint, local_rev) = {
            let s = self
                .session
                .as_ref()
                .ok_or_else(|| anyhow!("Not signed in"))?;
            (s.endpoint.clone(), s.revision)
        };
        let token = self.ensure_valid_id_token().await?;
        let resp = self
            .http
            .get(format!("{endpoint}/v1/sync/head"))
            .bearer_auth(&token)
            .send()
            .await
            .context("Failed to check cloud head revision")?;
        let val = Self::read_api_json(resp).await?;
        let remote_rev = val.get("revision").and_then(|v| v.as_u64()).unwrap_or(0);
        if remote_rev > local_rev {
            Ok(Some(remote_rev))
        } else {
            Ok(None)
        }
    }

    pub async fn heartbeat_and_list_devices(
        &mut self,
        engine: &str,
    ) -> anyhow::Result<Vec<ConnectedDeviceRecord>> {
        let endpoint = self
            .session
            .as_ref()
            .map(|s| s.endpoint.clone())
            .ok_or_else(|| anyhow!("Not signed in"))?;
        let token = self.ensure_valid_id_token().await?;
        let _ = self
            .http
            .post(format!("{endpoint}/v1/sync/devices"))
            .bearer_auth(&token)
            .json(&json!({
                "deviceId": &self.device_id,
                "deviceName": &self.device_name,
                "platform": Self::current_platform(),
                "engine": engine,
            }))
            .send()
            .await;

        let list_resp = self
            .http
            .get(format!("{endpoint}/v1/sync/devices"))
            .bearer_auth(&token)
            .send()
            .await
            .context("Failed to list connected devices")?;
        let val = Self::read_api_json(list_resp).await?;
        let mut devices: Vec<ConnectedDeviceRecord> = val
            .get("devices")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        devices.sort_by(|a, b| b.last_seen_utc.cmp(&a.last_seen_utc));
        if let Some(ref mut s) = self.session {
            s.connected_devices = devices.clone();
        }
        Ok(devices)
    }

    pub async fn revoke_device(&mut self, device_id: &str) -> anyhow::Result<Vec<ConnectedDeviceRecord>> {
        let endpoint = self
            .session
            .as_ref()
            .map(|s| s.endpoint.clone())
            .ok_or_else(|| anyhow!("Not signed in"))?;
        let token = self.ensure_valid_id_token().await?;
        let clean_id = device_id.trim();
        let resp = self
            .http
            .delete(format!("{endpoint}/v1/sync/devices/{clean_id}"))
            .bearer_auth(&token)
            .send()
            .await
            .context("Failed to revoke device")?;
        let _ = Self::read_api_json(resp).await?;
        if let Some(ref mut s) = self.session {
            s.connected_devices.retain(|d| d.device_id != clean_id);
            return Ok(s.connected_devices.clone());
        }
        Ok(Vec::new())
    }

    pub async fn initialize_vault_with_kdf(
        &mut self,
        master_passphrase: &str,
        kdf: KdfParams,
        remember_on_device: bool,
    ) -> anyhow::Result<Zeroizing<String>> {
        let sess = self
            .session
            .as_ref()
            .ok_or_else(|| anyhow!("Sign in to your Cloud Sync account first"))?;
        let endpoint = sess.endpoint.clone();
        let token = self.ensure_valid_id_token().await?;

        let (envelope, dek, save_code) = initialize_cloud_envelope(master_passphrase, kdf)?;
        let resp = self
            .http
            .put(format!("{endpoint}/v1/sync/envelope"))
            .bearer_auth(&token)
            .json(&json!({ "envelope": &envelope }))
            .send()
            .await
            .context("Failed to upload key envelope")?;
        let _ = Self::read_api_json(resp).await?;

        if let Some(ref mut sess_mut) = self.session {
            sess_mut.envelope = Some(envelope);
            sess_mut.cached_dek_b64 = if remember_on_device {
                Some(B64.encode(&*dek))
            } else {
                None
            };
        }
        self.unlocked_dek = Some(dek);
        self.last_error = None;
        Ok(save_code)
    }

    pub fn unlock_with_passphrase(
        &mut self,
        master_passphrase: &str,
        remember_on_device: bool,
    ) -> anyhow::Result<()> {
        let env = self
            .session
            .as_ref()
            .and_then(|s| s.envelope.as_ref())
            .ok_or_else(|| anyhow!("No Cloud Sync key envelope loaded yet"))?;
        let dek = unlock_envelope_with_passphrase(env, master_passphrase)?;
        if let Some(ref mut s) = self.session {
            s.cached_dek_b64 = if remember_on_device {
                Some(B64.encode(&*dek))
            } else {
                None
            };
        }
        self.unlocked_dek = Some(dek);
        self.last_error = None;
        Ok(())
    }

    pub async fn unlock_with_save_code(
        &mut self,
        save_code: &str,
        new_master_passphrase: Option<&str>,
        kdf: KdfParams,
        remember_on_device: bool,
    ) -> anyhow::Result<()> {
        let (endpoint, old_env) = {
            let s = self
                .session
                .as_ref()
                .ok_or_else(|| anyhow!("Sign in to your Cloud Sync account first"))?;
            let env = s
                .envelope
                .as_ref()
                .ok_or_else(|| anyhow!("No Cloud Sync key envelope found"))?;
            (s.endpoint.clone(), env.clone())
        };
        let dek = unlock_envelope_with_save_code(&old_env, save_code)?;

        if let Some(new_pw) = new_master_passphrase.filter(|p| !p.trim().is_empty()) {
            let rotated = rotate_envelope_passphrase(&old_env, &dek, new_pw, kdf)?;
            let token = self.ensure_valid_id_token().await?;
            let resp = self
                .http
                .put(format!("{endpoint}/v1/sync/envelope"))
                .bearer_auth(&token)
                .json(&json!({
                    "expectedKeyId": old_env.key_id,
                    "envelope": &rotated,
                }))
                .send()
                .await
                .context("Failed to rotate key envelope on AWS")?;
            let _ = Self::read_api_json(resp).await?;
            if let Some(ref mut s) = self.session {
                s.envelope = Some(rotated);
            }
        }

        if let Some(ref mut s) = self.session {
            s.cached_dek_b64 = if remember_on_device {
                Some(B64.encode(&*dek))
            } else {
                None
            };
        }
        self.unlocked_dek = Some(dek);
        self.last_error = None;
        Ok(())
    }

    pub fn lock_vault(&mut self) {
        self.unlocked_dek = None;
        if let Some(ref mut s) = self.session {
            s.cached_dek_b64 = None;
        }
    }

    pub fn sign_out(&mut self) {
        self.unlocked_dek = None;
        self.session = None;
        self.last_error = None;
        self.syncing = false;
    }

    pub async fn sync_now(&mut self, local: LocalSyncContext) -> anyhow::Result<SyncMergeOutcome> {
        let dek = self
            .unlocked_dek
            .as_ref()
            .ok_or_else(|| anyhow!("Cloud Vault is locked. Unlock with Master Passphrase or User Save Code."))?
            .clone();
        let (endpoint, sub, key_id, local_rev) = {
            let s = self
                .session
                .as_ref()
                .ok_or_else(|| anyhow!("Not signed in to Cloud Sync"))?;
            let key_id = s
                .envelope
                .as_ref()
                .ok_or_else(|| anyhow!("Cloud Key Envelope missing"))?
                .key_id
                .clone();
            (s.endpoint.clone(), s.user_sub.clone(), key_id, s.revision)
        };

        let token = self.ensure_valid_id_token().await?;

        let meta_resp = self
            .http
            .get(format!("{endpoint}/v1/sync/vault"))
            .bearer_auth(&token)
            .send()
            .await
            .context("Failed to fetch remote vault metadata")?;
        let meta = Self::read_api_json(meta_resp).await?;

        let has_vault = meta.get("hasVault").and_then(|v| v.as_bool()).unwrap_or(false);
        let remote_rev = meta.get("revision").and_then(|v| v.as_u64()).unwrap_or(0);
        let mut working = local.clone();
        let mut outcome = SyncMergeOutcome::default();

        if has_vault && remote_rev > local_rev {
            if let Some(dl_url) = meta.get("downloadUrl").and_then(|v| v.as_str()) {
                let safe_dl = Self::normalize_endpoint(dl_url)?;
                let blob_resp = self
                    .http
                    .get(safe_dl)
                    .send()
                    .await
                    .context("Failed to download encrypted vault blob")?;
                let cipher_blob: CloudVaultCipherBlob = blob_resp
                    .json()
                    .await
                    .context("Malformed remote cipher blob")?;
                let remote_payload: CloudSyncPayloadV1 = open_cloud_payload(&dek, &cipher_blob)?;
                outcome = Self::merge_remote_into_local(&mut working, &remote_payload);
            }
        }

        // Build fresh filtered payload according to category toggles and encrypt with DEK
        let payload = Self::build_payload_from_context(&working, &self.device_id, &self.device_name);
        let expected_rev = remote_rev;
        let next_rev = expected_rev + 1;
        let cipher_blob = seal_cloud_payload(
            &dek,
            &sub,
            next_rev,
            &key_id,
            &self.device_id,
            &self.device_name,
            &payload,
        )?;
        let blob_bytes = serde_json::to_vec(&cipher_blob)?;

        let up_req = self
            .http
            .post(format!("{endpoint}/v1/sync/vault/upload-url"))
            .bearer_auth(&token)
            .json(&json!({
                "expectedRevision": expected_rev,
                "ciphertextBytes": blob_bytes.len(),
                "payloadSha256B64": &cipher_blob.payload_sha256_b64,
                "keyId": &key_id,
            }))
            .send()
            .await
            .context("Failed to obtain upload URL")?;
        let up_json = Self::read_api_json(up_req).await?;
        let object_key = up_json
            .get("objectKey")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing objectKey"))?;
        let upload_url = up_json
            .get("uploadUrl")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing uploadUrl"))?;

        let safe_put = Self::normalize_endpoint(upload_url)?;
        let s3_put = self
            .http
            .put(safe_put)
            .header("Content-Type", "application/json")
            .body(blob_bytes)
            .send()
            .await
            .context("Failed to upload encrypted vault to S3")?;
        if !s3_put.status().is_success() {
            return Err(anyhow!("S3 upload rejected with status {}", s3_put.status()));
        }

        let commit_resp = self
            .http
            .post(format!("{endpoint}/v1/sync/vault/commit"))
            .bearer_auth(&token)
            .json(&json!({
                "expectedRevision": expected_rev,
                "objectKey": object_key,
                "keyId": &key_id,
                "payloadSha256B64": &cipher_blob.payload_sha256_b64,
                "deviceId": &self.device_id,
                "deviceName": &self.device_name,
            }))
            .send()
            .await
            .context("Failed to commit cloud revision")?;
        let commit_json = Self::read_api_json(commit_resp).await?;
        let final_rev = commit_json
            .get("revision")
            .and_then(|v| v.as_u64())
            .unwrap_or(next_rev);

        if let Some(ref mut sess) = self.session {
            sess.revision = final_rev;
            sess.last_synced_utc = Some(Utc::now());
            sess.last_device_name = Some(
                meta.get("deviceName")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| self.device_name.clone()),
            );
        }
        outcome.new_revision = final_rev;
        self.last_error = None;
        Ok(outcome)
    }

    pub async fn delete_remote_account(&mut self) -> anyhow::Result<()> {
        let endpoint = self
            .session
            .as_ref()
            .map(|s| s.endpoint.clone())
            .ok_or_else(|| anyhow!("Not signed in"))?;
        let token = self.ensure_valid_id_token().await?;
        let access_tok = self
            .session
            .as_ref()
            .map(|s| s.access_token.clone())
            .unwrap_or(token.clone());
        let resp = self
            .http
            .delete(format!("{endpoint}/v1/sync/account"))
            .bearer_auth(&access_tok)
            .send()
            .await
            .context("Failed to delete remote cloud account")?;
        let _ = Self::read_api_json(resp).await?;
        self.sign_out();
        Ok(())
    }

    /// Exports a portable E2EE `.brexenc` archive protected by the user's current `CloudKeyEnvelope` + `DEK`.
    pub fn export_offline_archive(
        &self,
        local: &LocalSyncContext,
    ) -> anyhow::Result<OfflineVaultArchive> {
        let dek = self
            .unlocked_dek
            .as_ref()
            .ok_or_else(|| anyhow!("Unlock your Cloud Sync vault before exporting an encrypted archive."))?;
        let env = self
            .session
            .as_ref()
            .and_then(|s| s.envelope.as_ref())
            .cloned()
            .ok_or_else(|| anyhow!("Initialize your E2EE Passphrase & User Save Code first."))?;
        let payload = Self::build_payload_from_context(local, &self.device_id, &self.device_name);
        let blob = seal_cloud_payload(
            dek,
            &self
                .session
                .as_ref()
                .map(|s| s.user_sub.clone())
                .unwrap_or_else(|| "offline".to_string()),
            1,
            &env.key_id,
            &self.device_id,
            &self.device_name,
            &payload,
        )?;
        Ok(OfflineVaultArchive {
            magic: "BREX-OFFLINE-VAULT-V1".to_string(),
            envelope: env,
            blob,
        })
    }

    pub fn import_offline_archive(
        &mut self,
        archive: &OfflineVaultArchive,
        save_code_or_passphrase: &str,
        use_save_code: bool,
        local: &mut LocalSyncContext,
    ) -> anyhow::Result<SyncMergeOutcome> {
        let dek = if use_save_code {
            unlock_envelope_with_save_code(&archive.envelope, save_code_or_passphrase)?
        } else {
            unlock_envelope_with_passphrase(&archive.envelope, save_code_or_passphrase)?
        };
        let payload: CloudSyncPayloadV1 = open_cloud_payload(&dek, &archive.blob)?;
        let outcome = Self::merge_remote_into_local(local, &payload);
        self.unlocked_dek = Some(dek);
        if let Some(ref mut s) = self.session {
            if s.envelope.is_none() {
                s.envelope = Some(archive.envelope.clone());
            }
        }
        Ok(outcome)
    }

    pub fn build_payload_from_context(
        local: &LocalSyncContext,
        device_id: &str,
        device_name: &str,
    ) -> CloudSyncPayloadV1 {
        let s = &local.settings;
        let mut payload = CloudSyncPayloadV1 {
            schema_version: 1,
            device_id: device_id.to_string(),
            device_name: device_name.to_string(),
            written_utc: Utc::now(),
            ..Default::default()
        };
        if s.cloud_sync_profile {
            payload.profiles = Some(local.profiles.clone());
            payload.active_profile_id = Some(local.active_profile_id);
            payload.contact_card = Some(local.contact_card.clone());
            let mut safe_settings = s.clone();
            // Do not ship local machine filesystem paths or local MCP token across devices.
            safe_settings.downloads_folder.clear();
            safe_settings.folder_sync_path = None;
            safe_settings.mcp_auth_token.clear();
            payload.settings = Some(safe_settings);
        }
        if s.cloud_sync_passwords {
            payload.credentials = Some(local.credentials.clone());
            payload.ai_api_keys = Some(local.ai_api_keys.clone());
            payload.proxy_password = local.proxy_password.clone();
        }
        if s.cloud_sync_spaces_bookmarks {
            payload.spaces = Some(local.snapshot.spaces.clone());
            payload.pin_folders = Some(local.snapshot.pin_folders.clone());
            payload.tabs = Some(
                local
                    .snapshot
                    .tabs
                    .iter()
                    .filter(|t| !t.is_private)
                    .cloned()
                    .collect(),
            );
            payload.tab_groups = Some(local.snapshot.tab_groups.clone());
            payload.splits = Some(local.snapshot.splits.clone());
            payload.split_presets = Some(local.snapshot.split_presets.clone());
            payload.bookmarks = Some(local.snapshot.bookmarks.clone());
            payload.decks = Some(local.snapshot.decks.clone());
            payload.meetings = Some(local.snapshot.meetings.clone());
        }
        if s.cloud_sync_history_rules {
            let max_hist = local.snapshot.history.len().min(500);
            payload.history = Some(local.snapshot.history[..max_hist].to_vec());
            payload.archive = Some(local.snapshot.archive.clone());
            payload.veil_rules = Some(local.snapshot.veil_rules.clone());
            payload.site_styles = Some(local.snapshot.site_styles.clone());
            payload.site_permissions = Some(local.snapshot.site_permissions.clone());
        }
        payload.tombstones = local.tombstones.clone();
        payload
    }

    pub fn merge_tombstone_lists(
        local_ts: &[SyncTombstone],
        remote_ts: &[SyncTombstone],
    ) -> Vec<SyncTombstone> {
        let now = Utc::now();
        let mut out = local_ts.to_vec();
        for rt in remote_ts {
            if rt.kind.trim().is_empty() || rt.key.trim().is_empty() {
                continue;
            }
            if (now - rt.deleted_utc).num_days() > 30 {
                continue;
            }
            if let Some(existing) = out.iter_mut().find(|t| t.kind == rt.kind && t.key == rt.key) {
                if rt.deleted_utc > existing.deleted_utc {
                    existing.deleted_utc = rt.deleted_utc;
                }
            } else {
                out.push(rt.clone());
            }
        }
        out.retain(|t| (now - t.deleted_utc).num_days() <= 30);
        if out.len() > 2000 {
            out.sort_by(|a, b| b.deleted_utc.cmp(&a.deleted_utc));
            out.truncate(2000);
        }
        out
    }

    fn remove_bookmark_url(node: &mut BookmarkNode, url: &str) -> bool {
        let prev = node.children.len();
        node.children.retain(|c| {
            c.url
                .as_deref()
                .map(|u| !u.eq_ignore_ascii_case(url))
                .unwrap_or(true)
        });
        let mut removed = node.children.len() < prev;
        for child in &mut node.children {
            if Self::remove_bookmark_url(child, url) {
                removed = true;
            }
        }
        removed
    }

    pub fn merge_remote_into_local(
        local: &mut LocalSyncContext,
        remote: &CloudSyncPayloadV1,
    ) -> SyncMergeOutcome {
        let mut out = SyncMergeOutcome::default();
        let merged_tombstones = Self::merge_tombstone_lists(&local.tombstones, &remote.tombstones);
        local.tombstones = merged_tombstones.clone();
        out.merged_tombstones = merged_tombstones.clone();

        let has_tombstone = |kind: &str, key: &str| {
            merged_tombstones
                .iter()
                .any(|t| t.kind == kind && t.key.eq_ignore_ascii_case(key))
        };

        if local.settings.cloud_sync_profile {
            if let Some(ref rem_profiles) = remote.profiles {
                let mut changed = false;
                for rp in rem_profiles {
                    if local.profiles.iter().all(|p| p.id != rp.id) {
                        local.profiles.push(rp.clone());
                        changed = true;
                    }
                }
                if changed {
                    out.changed_profiles = Some((local.profiles.clone(), local.active_profile_id));
                }
            }
            if let Some(ref rem_card) = remote.contact_card {
                let mut merged = local.contact_card.clone();
                if merged.full_name.is_empty() && !rem_card.full_name.is_empty() {
                    merged = rem_card.clone();
                    local.contact_card = merged.clone();
                    out.changed_contact = Some(merged);
                }
            }
            if let Some(ref rs) = remote.settings {
                let mut next = local.settings.clone();
                if next.member_first_name.is_empty() && !rs.member_first_name.is_empty() {
                    next.member_first_name = rs.member_first_name.clone();
                    next.member_age = rs.member_age.clone();
                    next.member_role = rs.member_role.clone();
                    next.member_id_number = rs.member_id_number.clone();
                    next.welcomed = rs.welcomed;
                }
                next.search_engine = rs.search_engine;
                next.custom_search_template = rs.custom_search_template.clone();
                next.look = rs.look;
                next.home_theme = rs.home_theme;
                next.shield_enabled = rs.shield_enabled;
                next.try_https_first = rs.try_https_first;
                next.prevent_cross_site_tracking = rs.prevent_cross_site_tracking;
                next.remove_click_trackers = rs.remove_click_trackers;
                next.send_global_privacy_control = rs.send_global_privacy_control;
                next.block_mixed_content = rs.block_mixed_content;
                next.clipboard_auto_clear_secs = rs.clipboard_auto_clear_secs;
                next.performance_profile = rs.performance_profile;
                for d in &rs.shield_disabled_hosts {
                    if !next.shield_disabled_hosts.iter().any(|x| x.eq_ignore_ascii_case(d)) {
                        next.shield_disabled_hosts.push(d.clone());
                    }
                }
                for d in &rs.never_save_password_sites {
                    if !next.never_save_password_sites.iter().any(|x| x.eq_ignore_ascii_case(d)) {
                        next.never_save_password_sites.push(d.clone());
                    }
                }
                local.settings = next.clone();
                out.changed_settings = Some(next);
            }
        }

        let mut snap_changed = false;
        if local.settings.cloud_sync_spaces_bookmarks {
            if let Some(ref rem_spaces) = remote.spaces {
                for sp in rem_spaces {
                    if local.snapshot.spaces.iter().all(|s| s.id != sp.id) {
                        local.snapshot.spaces.push(sp.clone());
                        snap_changed = true;
                    }
                }
            }
            if let Some(ref rem_folders) = remote.pin_folders {
                for pf in rem_folders {
                    if local.snapshot.pin_folders.iter().all(|f| f.id != pf.id) {
                        local.snapshot.pin_folders.push(pf.clone());
                        snap_changed = true;
                    }
                }
            }
            if let Some(ref rem_tabs) = remote.tabs {
                for rt in rem_tabs {
                    if rt.is_private {
                        continue;
                    }
                    let exists = local.snapshot.tabs.iter().any(|t| {
                        t.id == rt.id
                            || (t.is_pinned
                                && rt.is_pinned
                                && !t.url.is_empty()
                                && t.url.eq_ignore_ascii_case(&rt.url))
                    });
                    if !exists {
                        local.snapshot.tabs.push(rt.clone());
                        snap_changed = true;
                    }
                }
            }
            if let Some(ref rem_groups) = remote.tab_groups {
                for rg in rem_groups {
                    if local.snapshot.tab_groups.iter().all(|g| g.id != rg.id) {
                        local.snapshot.tab_groups.push(rg.clone());
                        snap_changed = true;
                    }
                }
            }
            if let Some(ref rem_bm) = remote.bookmarks {
                if FolderSyncService::merge_bookmark_children(&mut local.snapshot.bookmarks, rem_bm) {
                    snap_changed = true;
                }
            }
            if let Some(ref rem_decks) = remote.decks {
                for dk in rem_decks {
                    if local.snapshot.decks.iter().all(|d| d.id != dk.id) {
                        local.snapshot.decks.push(dk.clone());
                        snap_changed = true;
                    }
                }
            }
            if let Some(ref rem_meetings) = remote.meetings {
                for mt in rem_meetings {
                    if local.snapshot.meetings.iter().all(|m| m.id != mt.id) {
                        local.snapshot.meetings.push(mt.clone());
                        snap_changed = true;
                    }
                }
            }
        }

        if local.settings.cloud_sync_history_rules {
            if let Some(ref rem_hist) = remote.history {
                for rh in rem_hist {
                    if local
                        .snapshot
                        .history
                        .iter()
                        .all(|h| !(h.url == rh.url && h.last_visited_utc == rh.last_visited_utc))
                    {
                        local.snapshot.history.push(rh.clone());
                        snap_changed = true;
                    }
                }
                local
                    .snapshot
                    .history
                    .sort_by(|a, b| b.last_visited_utc.cmp(&a.last_visited_utc));
                local.snapshot.history.truncate(500);
            }
            if let Some(ref rem_veil) = remote.veil_rules {
                for vr in rem_veil {
                    if local.snapshot.veil_rules.iter().all(|r| r.id != vr.id) {
                        local.snapshot.veil_rules.push(vr.clone());
                        snap_changed = true;
                    }
                }
            }
            if let Some(ref rem_styles) = remote.site_styles {
                for st in rem_styles {
                    if local
                        .snapshot
                        .site_styles
                        .iter()
                        .all(|s| !s.host.eq_ignore_ascii_case(&st.host))
                    {
                        local.snapshot.site_styles.push(st.clone());
                        snap_changed = true;
                    }
                }
            }
            if let Some(ref rem_perms) = remote.site_permissions {
                for pm in rem_perms {
                    if local
                        .snapshot
                        .site_permissions
                        .iter()
                        .all(|p| !p.origin.eq_ignore_ascii_case(&pm.origin))
                    {
                        local.snapshot.site_permissions.push(pm.clone());
                        snap_changed = true;
                    }
                }
            }
        }

        if snap_changed {
            out.changed_snapshot = Some(local.snapshot.clone());
        }
        // Apply tombstones cleanly across spaces, pin_folders, tabs, bookmarks, history, and veil rules
        {
            let mut pruned = false;
            if local.settings.cloud_sync_spaces_bookmarks {
                let prev_tabs = local.snapshot.tabs.len();
                local
                    .snapshot
                    .tabs
                    .retain(|t| !has_tombstone("tab", &t.id.to_string()));
                if local.snapshot.tabs.len() != prev_tabs {
                    pruned = true;
                }
                if local.snapshot.spaces.len() > 1 {
                    let prev_sp = local.snapshot.spaces.len();
                    local
                        .snapshot
                        .spaces
                        .retain(|s| !has_tombstone("space", &s.id.to_string()));
                    if local.snapshot.spaces.is_empty() {
                        if let Some(first) = remote.spaces.as_ref().and_then(|v| v.first()) {
                            local.snapshot.spaces.push(first.clone());
                        }
                    }
                    if local.snapshot.spaces.len() != prev_sp {
                        pruned = true;
                    }
                }
                let prev_pf = local.snapshot.pin_folders.len();
                local
                    .snapshot
                    .pin_folders
                    .retain(|f| !has_tombstone("pin_folder", &f.id.to_string()));
                if local.snapshot.pin_folders.len() != prev_pf {
                    pruned = true;
                }
                for tb in merged_tombstones.iter().filter(|t| t.kind == "bookmark") {
                    if Self::remove_bookmark_url(&mut local.snapshot.bookmarks, &tb.key) {
                        pruned = true;
                    }
                }
            }
            if local.settings.cloud_sync_history_rules {
                let prev_h = local.snapshot.history.len();
                local
                    .snapshot
                    .history
                    .retain(|h| !has_tombstone("history", &h.key));
                if local.snapshot.history.len() != prev_h {
                    pruned = true;
                }
                let prev_v = local.snapshot.veil_rules.len();
                local
                    .snapshot
                    .veil_rules
                    .retain(|v| !has_tombstone("veil", &v.id.to_string()));
                if local.snapshot.veil_rules.len() != prev_v {
                    pruned = true;
                }
            }
            if pruned {
                out.changed_snapshot = Some(local.snapshot.clone());
            }
        }
        if local.settings.cloud_sync_passwords {
            if let Some(ref creds) = remote.credentials {
                out.incoming_credentials = creds.clone();
            }
            if let Some(ref keys) = remote.ai_api_keys {
                out.incoming_ai_keys = keys.clone();
            }
            out.incoming_proxy_password = remote.proxy_password.clone();
        }
        out
    }

    async fn ensure_valid_id_token(&mut self) -> anyhow::Result<String> {
        let (endpoint, id_tok, refresh_tok) = {
            let s = self
                .session
                .as_ref()
                .ok_or_else(|| anyhow!("Not signed in"))?;
            (s.endpoint.clone(), s.id_token.clone(), s.refresh_token.clone())
        };
        if !jwt_is_near_expiry(&id_tok) {
            return Ok(id_tok);
        }
        if refresh_tok.is_empty() {
            return Ok(id_tok);
        }
        let resp = self
            .http
            .post(format!("{endpoint}/auth/refresh"))
            .json(&json!({ "refreshToken": refresh_tok }))
            .send()
            .await
            .context("Session refresh failed")?;
        let val = Self::read_api_json(resp).await?;
        let new_id = val
            .get("idToken")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow!("Refresh response missing idToken"))?
            .to_string();
        let new_acc = val
            .get("accessToken")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if let Some(ref mut s) = self.session {
            s.id_token = new_id.clone();
            if !new_acc.is_empty() {
                s.access_token = new_acc;
            }
        }
        Ok(new_id)
    }

    async fn read_api_json(resp: reqwest::Response) -> anyhow::Result<Value> {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        let val: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "error": text }));
        if !status.is_success() {
            let msg = val
                .get("error")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Cloud sync request failed");
            return Err(anyhow!("{msg} (HTTP {})", status.as_u16()));
        }
        Ok(val)
    }
}

fn extract_jwt_sub(token: &str) -> Option<String> {
    let payload_b64 = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload_b64)
        .ok()?;
    let val: Value = serde_json::from_slice(&bytes).ok()?;
    val.get("sub").and_then(|v| v.as_str()).map(str::to_string)
}

fn jwt_is_near_expiry(token: &str) -> bool {
    let Some(payload_b64) = token.split('.').nth(1) else {
        return false;
    };
    let Ok(bytes) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload_b64) else {
        return false;
    };
    let Ok(val) = serde_json::from_slice::<Value>(&bytes) else {
        return false;
    };
    let Some(exp) = val.get("exp").and_then(|v| v.as_i64()) else {
        return false;
    };
    Utc::now().timestamp() + 60 >= exp
}
