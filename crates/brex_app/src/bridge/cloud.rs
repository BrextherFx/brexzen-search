//! E2EE AWS Cloud Sync & Vault security handlers for `AppState`.

use std::sync::Arc;

use brex_core::crypto::KdfParams;
use brex_services::sync::{
    CloudSyncClient, LocalSyncContext, OfflineVaultArchive, SyncMergeOutcome,
};
use serde_json::Value;

use super::{AppState, HostCommand};

impl AppState {
    pub fn capture_local_sync_context(&self) -> LocalSyncContext {
        let g = self.inner.read().unwrap();
        let (credentials, ai_api_keys, proxy_password) = self.vault.export_cloud_secrets();
        LocalSyncContext {
            profiles: g.profiles.clone(),
            active_profile_id: g.active_profile_id,
            contact_card: g.contact_card.clone(),
            settings: g.settings.clone(),
            snapshot: g.snapshot.clone(),
            credentials,
            ai_api_keys,
            proxy_password,
            tombstones: self.vault.get_tombstones(),
        }
    }

    pub fn apply_cloud_sync_outcome(&self, outcome: SyncMergeOutcome) {
        let mut persist_needed = false;
        let mut settings_changed = false;

        if outcome.changed_profiles.is_some()
            || outcome.changed_contact.is_some()
            || outcome.changed_settings.is_some()
            || outcome.changed_snapshot.is_some()
        {
            let mut g = self.inner.write().unwrap();
            if let Some((profs, _active_id)) = outcome.changed_profiles {
                g.profiles = profs;
                persist_needed = true;
            }
            if let Some(card) = outcome.changed_contact {
                g.contact_card = card;
                persist_needed = true;
            }
            if let Some(sets) = outcome.changed_settings {
                g.settings = sets;
                settings_changed = true;
                persist_needed = true;
            }
            if let Some(snap) = outcome.changed_snapshot {
                g.snapshot = snap;
                persist_needed = true;
            }
        }

        let merged_tombstones = if outcome.merged_tombstones.is_empty() {
            self.vault.get_tombstones()
        } else {
            self.vault.merge_tombstones(&outcome.merged_tombstones)
        };

        if !outcome.incoming_credentials.is_empty()
            || !outcome.incoming_ai_keys.is_empty()
            || outcome.incoming_proxy_password.is_some()
            || !merged_tombstones.is_empty()
        {
            self.vault.merge_cloud_secrets(
                &outcome.incoming_credentials,
                &outcome.incoming_ai_keys,
                &outcome.incoming_proxy_password,
                &merged_tombstones,
            );
        }

        if persist_needed {
            self.persist_all();
        }
        if settings_changed {
            self.emit_layout_sync();
        }
    }

    pub fn refresh_cloud_status_from_client(&self, client: &CloudSyncClient) {
        let session_json = client.export_session_json();
        let _ = self.vault.set_cloud_sync_session(session_json.as_deref());
        let mut g = self.inner.write().unwrap();
        g.cloud_sync_status = client.status(&g.settings.cloud_sync_endpoint);
    }

    pub fn handle_cloud_message(self: &Arc<Self>, msg_type: &str, msg: &Value) -> bool {
        match msg_type {
            "cloud_register" => {
                let endpoint = Self::str_field(msg, "endpoint", &self.current_cloud_endpoint());
                let email = Self::str_field(msg, "email", "");
                let password = Self::str_field(msg, "password", "");
                if email.is_empty() || password.len() < 12 {
                    self.set_cloud_error("Enter your email and a 12+ character account password.");
                    return true;
                }
                if !endpoint.is_empty() {
                    self.set_cloud_endpoint_if_nonempty(&endpoint);
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let res = {
                        let mut c = this.cloud_sync.lock().await;
                        c.syncing = true;
                        this.refresh_cloud_status_from_client(&c);
                        drop(c);
                        this.emit(HostCommand::SyncChromeUi);
                        let mut c = this.cloud_sync.lock().await;
                        let out = c.register_account(&endpoint, &email, &password).await;
                        c.syncing = false;
                        if let Err(ref e) = out {
                            c.last_error = Some(e.to_string());
                        }
                        this.refresh_cloud_status_from_client(&c);
                        out
                    };
                    match res {
                        Ok(true) => {
                            let mut c = this.cloud_sync.lock().await;
                            let login_res = c.sign_in(&endpoint, &email, &password).await;
                            this.refresh_cloud_status_from_client(&c);
                            drop(c);
                            match login_res {
                                Ok(_) => this.set_toast("Account created & signed in! Setting up encrypted vault…"),
                                Err(e) => this.set_toast(&format!("Registered, sign-in failed: {e}")),
                            }
                        }
                        Ok(false) => this.set_toast("6-digit verification OTP sent to your email."),
                        Err(e) => this.set_toast(&format!("Cloud registration failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_confirm" => {
                let endpoint = Self::str_field(msg, "endpoint", &self.current_cloud_endpoint());
                let email = Self::str_field(msg, "email", "");
                let code = Self::str_field(msg, "code", "");
                let password = Self::str_field(msg, "password", "");
                if email.is_empty() || code.is_empty() {
                    self.set_cloud_error("Enter your email and 6-digit OTP code.");
                    return true;
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let mut c = this.cloud_sync.lock().await;
                    let res = c.confirm_registration(&endpoint, &email, &code).await;
                    if let Err(ref e) = res {
                        c.last_error = Some(e.to_string());
                    } else if !password.is_empty() {
                        if let Ok(has_env) = c.sign_in(&endpoint, &email, &password).await {
                            if has_env && c.unlocked_dek.is_some() {
                                let _ = c
                                    .heartbeat_and_list_devices(Self::current_sync_engine_tag())
                                    .await;
                                this.inner.write().unwrap().settings.cloud_sync_enabled = true;
                                this.persist_settings();
                            }
                        }
                    }
                    let auto_sync = c.unlocked_dek.is_some();
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);
                    if auto_sync {
                        this.run_cloud_sync_background();
                    }
                    match res {
                        Ok(()) => this.set_toast("Email verified! Account active."),
                        Err(e) => this.set_toast(&format!("Email verification failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_resend_code" => {
                let endpoint = Self::str_field(msg, "endpoint", &self.current_cloud_endpoint());
                let email = Self::str_field(msg, "email", "");
                if email.is_empty() {
                    self.set_cloud_error("Enter your email address first.");
                    return true;
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let mut c = this.cloud_sync.lock().await;
                    let res = c.resend_confirmation(&endpoint, &email).await;
                    if let Err(ref e) = res {
                        c.last_error = Some(e.to_string());
                    }
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);
                    match res {
                        Ok(()) => this.set_toast("New 6-digit OTP code sent to your email."),
                        Err(e) => this.set_toast(&format!("Resend failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_sign_in" => {
                let endpoint = Self::str_field(msg, "endpoint", &self.current_cloud_endpoint());
                let email = Self::str_field(msg, "email", "");
                let password = Self::str_field(msg, "password", "");
                if email.is_empty() || password.is_empty() {
                    self.set_cloud_error("Enter your email and password.");
                    return true;
                }
                if !endpoint.is_empty() {
                    self.set_cloud_endpoint_if_nonempty(&endpoint);
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let (res, auto_unlocked) = {
                        let mut c = this.cloud_sync.lock().await;
                        c.syncing = true;
                        this.refresh_cloud_status_from_client(&c);
                        let r = c.sign_in(&endpoint, &email, &password).await;
                        let unlocked = c.unlocked_dek.is_some();
                        if unlocked {
                            let _ = c
                                .heartbeat_and_list_devices(Self::current_sync_engine_tag())
                                .await;
                        }
                        c.syncing = false;
                        if let Err(ref e) = r {
                            c.last_error = Some(e.to_string());
                        }
                        this.refresh_cloud_status_from_client(&c);
                        (r, unlocked)
                    };
                    match res {
                        Ok(true) if auto_unlocked => {
                            this.inner.write().unwrap().settings.cloud_sync_enabled = true;
                            this.persist_settings();
                            this.run_cloud_sync_background();
                            this.set_toast("Signed in — syncing your profile, history, passwords & Member ID…");
                        }
                        Ok(true) => this.set_toast("Signed in! Unlock with Master Passphrase or Security Questions."),
                        Ok(false) => this.set_toast("Signed in! Complete your vault & Security Questions setup."),
                        Err(e) => this.set_toast(&format!("Cloud sign-in failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_setup_vault" => {
                let master_pass = Self::str_field(msg, "masterPassphrase", "");
                let remember = msg.get("rememberOnDevice").and_then(|v| v.as_bool()).unwrap_or(true);
                let questions: Vec<String> = msg
                    .get("questions")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                let answers: Vec<String> = msg
                    .get("answers")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                if master_pass.len() < 8 {
                    self.set_cloud_error("Passphrase must be at least 8 characters.");
                    return true;
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let init_res = {
                        let mut c = this.cloud_sync.lock().await;
                        c.syncing = true;
                        this.refresh_cloud_status_from_client(&c);
                        let r = c
                            .initialize_vault_with_kdf(&master_pass, KdfParams::default(), remember)
                            .await;
                        if r.is_ok() && questions.len() >= 2 && answers.len() == questions.len() {
                            if let Err(e) = c
                                .save_security_questions(&questions, &answers, KdfParams::default())
                                .await
                            {
                                c.last_error = Some(e.to_string());
                            }
                        }
                        if r.is_ok() {
                            let _ = c
                                .heartbeat_and_list_devices(Self::current_sync_engine_tag())
                                .await;
                        }
                        if let Err(ref e) = r {
                            c.syncing = false;
                            c.last_error = Some(e.to_string());
                            this.refresh_cloud_status_from_client(&c);
                        }
                        r
                    };
                    match init_res {
                        Ok(save_code) => {
                            {
                                let mut g = this.inner.write().unwrap();
                                g.cloud_save_code_reveal = Some(save_code.to_string());
                                g.settings.cloud_sync_enabled = true;
                            }
                            this.persist_settings();
                            let local = this.capture_local_sync_context();
                            let mut c = this.cloud_sync.lock().await;
                            let sync_res = c.sync_now(local).await;
                            c.syncing = false;
                            if let Err(ref e) = sync_res {
                                c.last_error = Some(e.to_string());
                            }
                            this.refresh_cloud_status_from_client(&c);
                            drop(c);
                            match sync_res {
                                Ok(out) => {
                                    this.apply_cloud_sync_outcome(out);
                                    this.set_toast("Encrypted E2EE Cloud Vault created! Save your User Save Code safely.");
                                }
                                Err(e) => this.set_toast(&format!("Key envelope saved, initial upload failed: {e}")),
                            }
                        }
                        Err(e) => this.set_toast(&format!("Vault setup failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_unlock_passphrase" => {
                let master_pass = Self::str_field(msg, "masterPassphrase", "");
                let remember = msg.get("rememberOnDevice").and_then(|v| v.as_bool()).unwrap_or(true);
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let unlock_res = {
                        let mut c = this.cloud_sync.lock().await;
                        let r = c.unlock_with_passphrase(&master_pass, remember);
                        if let Err(ref e) = r {
                            c.last_error = Some(e.to_string());
                        }
                        this.refresh_cloud_status_from_client(&c);
                        r
                    };
                    match unlock_res {
                        Ok(()) => {
                            this.inner.write().unwrap().settings.cloud_sync_enabled = true;
                            this.persist_settings();
                            this.run_cloud_sync_background();
                            this.set_toast("Cloud Vault unlocked — syncing encrypted data…");
                        }
                        Err(e) => {
                            this.set_toast(&format!("Unlock failed: {e}"));
                            this.emit(HostCommand::SyncChromeUi);
                        }
                    }
                });
                true
            }
            "cloud_unlock_save_code" => {
                let save_code = Self::str_field(msg, "saveCode", "");
                let new_pass = Self::str_field(msg, "newMasterPassphrase", "");
                let remember = msg.get("rememberOnDevice").and_then(|v| v.as_bool()).unwrap_or(true);
                let new_pass_opt = if new_pass.is_empty() { None } else { Some(new_pass) };
                if let Some(ref np) = new_pass_opt {
                    if np.len() < 8 {
                        self.set_cloud_error("New Master Passphrase must be at least 8 characters.");
                        return true;
                    }
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let unlock_res = {
                        let mut c = this.cloud_sync.lock().await;
                        c.syncing = true;
                        this.refresh_cloud_status_from_client(&c);
                        let r = c
                            .unlock_with_save_code(
                                &save_code,
                                new_pass_opt.as_deref(),
                                KdfParams::default(),
                                remember,
                            )
                            .await;
                        c.syncing = false;
                        if let Err(ref e) = r {
                            c.last_error = Some(e.to_string());
                        }
                        this.refresh_cloud_status_from_client(&c);
                        r
                    };
                    match unlock_res {
                        Ok(()) => {
                            this.inner.write().unwrap().settings.cloud_sync_enabled = true;
                            this.persist_settings();
                            this.run_cloud_sync_background();
                            this.set_toast("Unlocked via User Save Code! Syncing across your devices…");
                        }
                        Err(e) => {
                            this.set_toast(&format!("User Save Code recovery failed: {e}"));
                            this.emit(HostCommand::SyncChromeUi);
                        }
                    }
                });
                true
            }
            "cloud_ack_save_code" => {
                self.inner.write().unwrap().cloud_save_code_reveal = None;
                self.emit(HostCommand::SyncChromeUi);
                true
            }
            "cloud_sync_now" => {
                self.run_cloud_sync_background();
                true
            }
            "cloud_lock_vault" => {
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    {
                        let mut g = this.inner.write().unwrap();
                        g.revealed_credentials.clear();
                    }
                    let mut c = this.cloud_sync.lock().await;
                    c.lock_vault();
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);
                    this.set_toast("Vault locked cleanly.");
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_sign_out" => {
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let mut c = this.cloud_sync.lock().await;
                    c.sign_out();
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);
                    {
                        let mut g = this.inner.write().unwrap();
                        g.settings.cloud_sync_enabled = false;
                        g.cloud_save_code_reveal = None;
                    }
                    this.persist_settings();
                    this.set_toast("Signed out of Cloud Sync.");
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_delete_account" => {
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let mut c = this.cloud_sync.lock().await;
                    let res = c.delete_remote_account().await;
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);
                    match res {
                        Ok(()) => {
                            {
                                let mut g = this.inner.write().unwrap();
                                g.settings.cloud_sync_enabled = false;
                                g.cloud_save_code_reveal = None;
                            }
                            this.persist_settings();
                            this.set_toast("Deleted remote AWS sync account and encrypted vault blobs.");
                        }
                        Err(e) => this.set_toast(&format!("Account deletion failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_export_backup" => {
                let master_pass = Self::str_field(msg, "masterPassphrase", "");
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let local = this.capture_local_sync_context();
                    let mut generated_code: Option<String> = None;
                    let archive_res = {
                        let mut c = this.cloud_sync.lock().await;
                        if c.unlocked_dek.is_none() && master_pass.len() >= 8 {
                            // Allow offline-only users to create an encrypted vault archive directly
                            match brex_core::crypto::initialize_cloud_envelope(
                                &master_pass,
                                KdfParams::default(),
                            ) {
                                Ok((env, dek, code)) => {
                                    let mut sess = c.session.clone().unwrap_or_default();
                                    sess.envelope = Some(env);
                                    c.session = Some(sess);
                                    c.unlocked_dek = Some(dek);
                                    generated_code = Some(code.to_string());
                                }
                                Err(e) => {
                                    this.set_toast(&format!("Vault init failed: {e}"));
                                    this.emit(HostCommand::SyncChromeUi);
                                    return;
                                }
                            }
                        }
                        this.refresh_cloud_status_from_client(&c);
                        c.export_offline_archive(&local)
                    };
                    match archive_res {
                        Ok(archive) => {
                            if let Some(handle) = rfd::AsyncFileDialog::new()
                                .set_file_name("brexzen-vault-backup.brexenc")
                                .add_filter("Brexzen Encrypted Vault", &["brexenc"])
                                .save_file()
                                .await
                            {
                                if let Ok(bytes) = serde_json::to_vec_pretty(&archive) {
                                    let _ = tokio::fs::write(handle.path(), bytes).await;
                                    if let Some(code) = generated_code {
                                        this.inner.write().unwrap().cloud_save_code_reveal = Some(code);
                                    }
                                    this.set_toast("Saved AES-256-GCM encrypted vault backup.");
                                }
                            }
                        }
                        Err(e) => this.set_toast(&format!("Backup failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_import_backup" => {
                let secret = Self::str_field(msg, "secret", "");
                let use_save_code = msg.get("useSaveCode").and_then(|v| v.as_bool()).unwrap_or(false);
                if secret.trim().is_empty() {
                    self.set_cloud_error("Enter your Master Passphrase or User Save Code to decrypt the backup.");
                    return true;
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let Some(handle) = rfd::AsyncFileDialog::new()
                        .add_filter("Brexzen Encrypted Vault", &["brexenc"])
                        .pick_file()
                        .await
                    else {
                        return;
                    };
                    let Ok(bytes) = tokio::fs::read(handle.path()).await else {
                        this.set_toast("Could not read encrypted backup file.");
                        this.emit(HostCommand::SyncChromeUi);
                        return;
                    };
                    let Ok(archive) = serde_json::from_slice::<OfflineVaultArchive>(&bytes) else {
                        this.set_toast("Selected file is not a valid Brexzen encrypted backup.");
                        this.emit(HostCommand::SyncChromeUi);
                        return;
                    };
                    let mut local = this.capture_local_sync_context();
                    let res = {
                        let mut c = this.cloud_sync.lock().await;
                        let out = c.import_offline_archive(&archive, &secret, use_save_code, &mut local);
                        this.refresh_cloud_status_from_client(&c);
                        out
                    };
                    match res {
                        Ok(out) => {
                            this.apply_cloud_sync_outcome(out);
                            this.set_toast("Encrypted vault restored cleanly!");
                        }
                        Err(e) => this.set_toast(&format!("Restore failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_forgot_password" => {
                let endpoint = Self::str_field(msg, "endpoint", &self.current_cloud_endpoint());
                let email = Self::str_field(msg, "email", "");
                if email.is_empty() {
                    self.set_cloud_error("Enter your account email to receive a reset OTP.");
                    return true;
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let mut c = this.cloud_sync.lock().await;
                    let res = c.send_forgot_password_otp(&endpoint, &email).await;
                    if let Err(ref e) = res {
                        c.last_error = Some(e.to_string());
                    }
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);
                    match res {
                        Ok(dest) => this.set_toast(&format!("Password reset OTP sent to {dest}.")),
                        Err(e) => this.set_toast(&format!("Reset OTP failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_recover_secqa" => {
                let endpoint = Self::str_field(msg, "endpoint", &self.current_cloud_endpoint());
                let email = Self::str_field(msg, "email", "");
                let otp_code = Self::str_field(msg, "otpCode", "");
                let new_password = Self::str_field(msg, "newPassword", "");
                let answers: Vec<String> = msg
                    .get("answers")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                if email.is_empty() || otp_code.is_empty() || new_password.len() < 12 || answers.len() < 2 {
                    self.set_cloud_error("Enter email, 6-digit OTP, 12+ char new password, and 2 security answers.");
                    return true;
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let res = {
                        let mut c = this.cloud_sync.lock().await;
                        c.syncing = true;
                        this.refresh_cloud_status_from_client(&c);
                        let r = c
                            .recover_account_with_otp_and_secqa(
                                &endpoint,
                                &email,
                                &otp_code,
                                &new_password,
                                &answers,
                            )
                            .await;
                        if let Ok(true) = r {
                            let _ = c
                                .heartbeat_and_list_devices(Self::current_sync_engine_tag())
                                .await;
                        }
                        c.syncing = false;
                        if let Err(ref e) = r {
                            c.last_error = Some(e.to_string());
                        }
                        this.refresh_cloud_status_from_client(&c);
                        r
                    };
                    match res {
                        Ok(true) => {
                            this.inner.write().unwrap().settings.cloud_sync_enabled = true;
                            this.persist_settings();
                            this.run_cloud_sync_background();
                            this.set_toast("Account & Vault recovered! Syncing all profile data…");
                        }
                        Ok(false) => this.set_toast("Password reset! Initialize a new cloud vault envelope."),
                        Err(e) => this.set_toast(&format!("Recovery failed: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_save_secqa" => {
                let questions: Vec<String> = msg
                    .get("questions")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                let answers: Vec<String> = msg
                    .get("answers")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                if questions.len() < 2 || questions.len() != answers.len() {
                    self.set_cloud_error("Choose at least 2 security questions and enter answers.");
                    return true;
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let mut c = this.cloud_sync.lock().await;
                    let res = c
                        .save_security_questions(&questions, &answers, KdfParams::default())
                        .await;
                    if let Err(ref e) = res {
                        c.last_error = Some(e.to_string());
                    }
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);
                    match res {
                        Ok(_) => this.set_toast("Cloud Security Questions encrypted & saved!"),
                        Err(e) => this.set_toast(&format!("Failed to save security questions: {e}")),
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_refresh_devices" => {
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let mut c = this.cloud_sync.lock().await;
                    let _ = c
                        .heartbeat_and_list_devices(Self::current_sync_engine_tag())
                        .await;
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            "cloud_revoke_device" => {
                let device_id = Self::str_field(msg, "deviceId", "");
                if device_id.is_empty() {
                    return true;
                }
                let this = Arc::clone(self);
                tokio::spawn(async move {
                    let mut c = this.cloud_sync.lock().await;
                    let res = c.revoke_device(&device_id).await;
                    if let Err(ref e) = res {
                        c.last_error = Some(e.to_string());
                    }
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);
                    if res.is_ok() {
                        this.set_toast("Device removed from active Cloud Sync.");
                    }
                    this.emit(HostCommand::SyncChromeUi);
                });
                true
            }
            _ => false,
        }
    }

    pub fn run_cloud_sync_background(self: &Arc<Self>) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            let local = this.capture_local_sync_context();
            let res = {
                let mut c = this.cloud_sync.lock().await;
                if c.syncing || c.unlocked_dek.is_none() || c.session.is_none() {
                    return;
                }
                c.syncing = true;
                this.refresh_cloud_status_from_client(&c);
                drop(c);
                this.emit(HostCommand::SyncChromeUi);

                let mut c = this.cloud_sync.lock().await;
                let r = c.sync_now(local).await;
                c.syncing = false;
                if let Err(ref e) = r {
                    c.last_error = Some(e.to_string());
                }
                this.refresh_cloud_status_from_client(&c);
                r
            };
            match res {
                Ok(out) => {
                    this.apply_cloud_sync_outcome(out);
                }
                Err(e) => {
                    this.set_toast(&format!("Cloud Sync error: {e}"));
                }
            }
            this.emit(HostCommand::SyncChromeUi);
        });
    }

    pub fn mark_cloud_dirty(&self) {
        if let Ok(mut st) = self.persist_gate.0.lock() {
            st.dirty_gen = st.dirty_gen.saturating_add(1);
        }
    }

    pub fn current_sync_engine_tag() -> &'static str {
        if cfg!(feature = "cef-engine") {
            "cef"
        } else if cfg!(feature = "lite-webview2") {
            "webview2-lite"
        } else {
            "linux-webkitgtk"
        }
    }

    /// Background coordinator providing chrome/arc-style real-time sync across Windows, Linux, and Android:
    /// - Immediately heartbeats device & pulls if remote revision is ahead on launch.
    /// - Debounces local mutations (`2s`) and silently pushes encrypted delta.
    /// - Polls lightweight `/v1/sync/head` (~200 B) every `15s` when active (or `45s` when idle).
    pub fn start_auto_cloud_sync_loop(self: &Arc<Self>, engine: &'static str) {
        let this = Arc::clone(self);
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        handle.spawn(async move {
            let mut last_pushed_gen = this
                .persist_gate
                .0
                .lock()
                .map(|s| s.dirty_gen)
                .unwrap_or(0);
            let mut dirty_since: Option<std::time::Instant> = None;
            let mut last_head_check = std::time::Instant::now() - std::time::Duration::from_secs(12);
            let mut last_heartbeat = std::time::Instant::now() - std::time::Duration::from_secs(290);

            // Brief delay to allow initial window render before initial head check
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;

            loop {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                let (sync_on, signed_in, unlocked) = {
                    let g = this.inner.read().unwrap();
                    (
                        g.settings.cloud_sync_enabled,
                        g.cloud_sync_status.signed_in,
                        g.cloud_sync_status.unlocked,
                    )
                };
                if !sync_on || !signed_in || !unlocked {
                    dirty_since = None;
                    last_pushed_gen = this
                        .persist_gate
                        .0
                        .lock()
                        .map(|s| s.dirty_gen)
                        .unwrap_or(last_pushed_gen);
                    continue;
                }

                let cur_gen = this
                    .persist_gate
                    .0
                    .lock()
                    .map(|s| s.dirty_gen)
                    .unwrap_or(last_pushed_gen);
                if cur_gen != last_pushed_gen && dirty_since.is_none() {
                    dirty_since = Some(std::time::Instant::now());
                }

                let mut should_sync = false;
                if let Some(since) = dirty_since {
                    if since.elapsed() >= std::time::Duration::from_secs(2) {
                        should_sync = true;
                        dirty_since = None;
                    }
                }

                if last_heartbeat.elapsed() >= std::time::Duration::from_secs(300) {
                    last_heartbeat = std::time::Instant::now();
                    let mut c = this.cloud_sync.lock().await;
                    if c.heartbeat_and_list_devices(engine).await.is_ok() {
                        this.refresh_cloud_status_from_client(&c);
                        this.emit(HostCommand::SyncChromeUi);
                    }
                }

                if !should_sync && last_head_check.elapsed() >= std::time::Duration::from_secs(15) {
                    last_head_check = std::time::Instant::now();
                    let mut c = this.cloud_sync.lock().await;
                    if let Ok(Some(_remote_rev)) = c.check_head_revision().await {
                        should_sync = true;
                    }
                }

                if should_sync {
                    let local = this.capture_local_sync_context();
                    let mut c = this.cloud_sync.lock().await;
                    c.syncing = true;
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);

                    let mut c = this.cloud_sync.lock().await;
                    let res = c.sync_now(local).await;
                    c.syncing = false;
                    if let Err(ref e) = res {
                        c.last_error = Some(e.to_string());
                    }
                    let _ = c.heartbeat_and_list_devices(engine).await;
                    this.refresh_cloud_status_from_client(&c);
                    drop(c);

                    if let Ok(out) = res {
                        this.apply_cloud_sync_outcome(out);
                    }
                    last_pushed_gen = this
                        .persist_gate
                        .0
                        .lock()
                        .map(|s| s.dirty_gen)
                        .unwrap_or(cur_gen);
                    this.emit(HostCommand::SyncChromeUi);
                }
            }
        });
    }

    fn current_cloud_endpoint(&self) -> String {
        self.inner.read().unwrap().settings.cloud_sync_endpoint.clone()
    }

    fn set_cloud_endpoint_if_nonempty(&self, endpoint: &str) {
        let clean = endpoint.trim().trim_end_matches('/').to_string();
        if !clean.is_empty() {
            let mut g = self.inner.write().unwrap();
            if g.settings.cloud_sync_endpoint != clean {
                g.settings.cloud_sync_endpoint = clean;
                drop(g);
                self.persist_settings();
            }
        }
    }

    fn set_cloud_error(&self, err_msg: &str) {
        let mut g = self.inner.write().unwrap();
        g.cloud_sync_status.last_error = Some(err_msg.to_string());
        g.transient_toast = Some(err_msg.to_string());
        drop(g);
        self.emit(HostCommand::SyncChromeUi);
    }

    fn set_toast(&self, msg: &str) {
        self.inner.write().unwrap().transient_toast = Some(msg.to_string());
    }

    fn str_field(msg: &Value, key: &str, fallback: &str) -> String {
        msg.get(key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback)
            .to_string()
    }
}
