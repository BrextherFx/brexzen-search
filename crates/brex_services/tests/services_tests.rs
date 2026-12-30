use brex_core::models::{
    AiProviderKind, AppSettings, BookmarkNode, PinFolder, ProfileDataSnapshot, SearchEngineKind,
    SleepPace, Space, TabItem, TabLife,
};
use brex_services::ai::AiClient;
use brex_services::extensions::ExtensionService;
use brex_services::lifecycle::{TabLifecyclePolicy, UpdateChecker};
use brex_services::suggestions::SearchSuggester;
use brex_services::sync::FolderSyncService;
use chrono::{Duration, Utc};
use uuid::Uuid;

#[test]
fn ai_client_sse_parsing_and_endpoints() {
    assert_eq!(AiClient::get_default_model(AiProviderKind::Anthropic), "claude-haiku-4-5");
    let ant = r#"{"type":"content_block_delta","delta":{"text":"Hello"}}"#;
    assert_eq!(AiClient::extract_sse_delta(AiProviderKind::Anthropic, ant).as_deref(), Some("Hello"));
    let gem = r#"{"candidates":[{"content":{"parts":[{"text":"World"}]}}]}"#;
    assert_eq!(AiClient::extract_sse_delta(AiProviderKind::Gemini, gem).as_deref(), Some("World"));
    let oai = r#"{"choices":[{"delta":{"content":"!"}}]}"#;
    assert_eq!(AiClient::extract_sse_delta(AiProviderKind::OpenAi, oai).as_deref(), Some("!"));
}

#[test]
fn tab_lifecycle_sleep_and_archive_policy() {
    let mut settings = AppSettings::default();
    settings.sleep_idle_tabs = true;
    settings.sleep_pace = SleepPace::Sooner;
    settings.auto_close_tabs_after = TabLife::HalfDay;
    settings.keep_awake_sites.push("meet.google.com".to_string());

    let sp = Uuid::new_v4();
    let now = Utc::now();

    let mut idle_tab = TabItem::new(sp, "https://example.com");
    idle_tab.last_active_utc = now - Duration::minutes(15);

    let mut pinned = TabItem::new(sp, "https://github.com");
    pinned.is_pinned = true;
    pinned.last_active_utc = now - Duration::days(2);

    let mut draft_tab = TabItem::new(sp, "https://docs.google.com");
    draft_tab.has_unsaved_draft = true;
    draft_tab.last_active_utc = now - Duration::days(2);

    let mut awake_tab = TabItem::new(sp, "https://meet.google.com/abc");
    awake_tab.last_active_utc = now - Duration::days(2);

    let tabs = vec![idle_tab.clone(), pinned, draft_tab, awake_tab];
    let to_sleep = TabLifecyclePolicy::find_tabs_to_sleep(&tabs, None, &settings, false, now);
    assert_eq!(to_sleep, vec![idle_tab.id]);

    let mut old_tab = idle_tab.clone();
    old_tab.last_active_utc = now - Duration::hours(13);
    let to_archive = TabLifecyclePolicy::find_tabs_to_archive(&[old_tab.clone()], None, &settings, now);
    assert_eq!(to_archive, vec![old_tab.id]);
}

#[test]
fn folder_sync_merges_remote_snapshot_and_settings() {
    let tmp = std::env::temp_dir().join(format!("brex_sync_{}", Uuid::new_v4().simple()));
    std::fs::create_dir_all(&tmp).unwrap();

    let mut dev_a = FolderSyncService::new(Some("device_a"));
    let mut dev_b = FolderSyncService::new(Some("device_b"));

    let mut snap_a = ProfileDataSnapshot::default();
    let sp = Space::new(Uuid::new_v4(), "Research");
    let mut pin = TabItem::new(sp.id, "https://rust-lang.org/");
    pin.is_pinned = true;
    pin.pin_home_url = Some("https://rust-lang.org/".to_string());
    snap_a.spaces.push(sp.clone());
    snap_a.tabs.push(pin);
    snap_a.pin_folders.push(PinFolder::new(sp.id, "Reading"));
    let mut bm = BookmarkNode::folder("Bookmarks");
    bm.children.push(BookmarkNode::link("Crates", "https://crates.io/"));
    snap_a.bookmarks = bm;

    let mut set_a = AppSettings::default();
    set_a.search_engine = SearchEngineKind::DuckDuckGo;
    set_a.engine_suggests = true;

    assert!(dev_a.publish_local_snapshot(&tmp, &snap_a, &set_a));

    let mut snap_b = ProfileDataSnapshot::default();
    let mut set_b = AppSettings::default();
    assert!(dev_b.merge_remote_snapshots(&tmp, &mut snap_b, &mut set_b));

    assert_eq!(snap_b.spaces.len(), 1);
    assert_eq!(snap_b.tabs.len(), 1);
    assert_eq!(snap_b.pin_folders.len(), 1);
    assert_eq!(snap_b.bookmarks.children.len(), 1);
    assert_eq!(set_b.search_engine, SearchEngineKind::DuckDuckGo);
    assert!(set_b.engine_suggests);

    let _ = std::fs::remove_dir_all(tmp);
}

#[test]
fn suggester_extensions_and_version_cmp() {
    let sugs = SearchSuggester::parse_opensearch_suggestions(r#"["rust",["rust lang","rustup","rustc"]]"#);
    assert_eq!(sugs, vec!["rust lang", "rustup", "rustc"]);
    assert_eq!(UpdateChecker::compare_versions("1.0.23", "1.0.22"), 1);
    assert_eq!(UpdateChecker::compare_versions("v1.0.35", "1.0.34"), 1);
    assert_eq!(UpdateChecker::compare_versions("1.0.22", "1.0.22"), 0);

    let gh_json: serde_json::Value = serde_json::json!({
        "tag_name": "v1.0.35",
        "html_url": "https://github.com/BrextherFx/brexsearch/releases/tag/v1.0.35",
        "published_at": "2026-12-03T10:00:00Z",
        "body": "Bug fixes and updater",
        "assets": [
            { "name": "CHECKSUMS.txt", "browser_download_url": "https://example.com/CHECKSUMS.txt" },
            { "name": "BrexSearch-1.0.35-win-x64-portable.zip", "browser_download_url": "https://example.com/portable.zip" },
            { "name": "BrexSearchSetup-1.0.35-win-x64.exe", "browser_download_url": "https://example.com/setup.exe" }
        ]
    });
    let rel = UpdateChecker::parse_release_json(&gh_json, "1.0.34")
        .unwrap()
        .expect("should detect v1.0.35");
    assert_eq!(rel.version, "1.0.35");
    assert_eq!(rel.asset_name.as_deref(), Some("BrexSearchSetup-1.0.35-win-x64.exe"));
    assert_eq!(rel.download_url.as_deref(), Some("https://example.com/setup.exe"));
    assert_eq!(rel.checksums_url.as_deref(), Some("https://example.com/CHECKSUMS.txt"));
    assert!(UpdateChecker::parse_release_json(&gh_json, "1.0.35").unwrap().is_none());

    let ck = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  BrexSearchSetup-1.0.35-win-x64.exe\n";
    assert_eq!(
        UpdateChecker::parse_checksums_txt(ck, "BrexSearchSetup-1.0.35-win-x64.exe").as_deref(),
        Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    );

    let ext_dir = std::env::temp_dir().join(format!("brex_ext_{}", Uuid::new_v4().simple()));
    let sample_ext = ext_dir.join("sample");
    std::fs::create_dir_all(&sample_ext).unwrap();
    std::fs::write(
        sample_ext.join("manifest.json"),
        r#"{"name":"TestExt","version":"2.1","content_scripts":[{"matches":["https://*.example.com/*"],"js":["content.js"]}]}"#,
    )
    .unwrap();
    std::fs::write(sample_ext.join("content.js"), "console.log('hi');").unwrap();

    let svc = ExtensionService::new(&ext_dir);
    let info = svc.load_unpacked(&sample_ext, None, false).unwrap();
    let inj = svc.collect_matching_injections(&[info], "https://docs.example.com/intro", false);
    assert_eq!(inj.len(), 1);
    assert!(inj[0].1.contains("console.log"));

    let _ = std::fs::remove_dir_all(ext_dir);
}

#[test]
fn update_checker_edition_selection_and_security_guards() {
    let dual_release = serde_json::json!({
        "tag_name": "v1.0.43",
        "assets": [
            { "name": "CHECKSUMS.txt", "browser_download_url": "https://github.com/BrextherFx/brexzen-search/releases/download/v1.0.43/CHECKSUMS.txt" },
            { "name": "BrexzenSearchLiteSetup-1.0.43-win-x64.exe", "browser_download_url": "https://github.com/BrextherFx/brexzen-search/releases/download/v1.0.43/BrexzenSearchLiteSetup-1.0.43-win-x64.exe" },
            { "name": "BrexzenSearchSetup-1.0.43-win-x64.exe", "browser_download_url": "https://github.com/BrextherFx/brexzen-search/releases/download/v1.0.43/BrexzenSearchSetup-1.0.43-win-x64.exe" }
        ]
    });
    let cef_pick = UpdateChecker::parse_release_json_for_edition(&dual_release, "1.0.42", false)
        .unwrap()
        .expect("cef release");
    assert_eq!(cef_pick.asset_name.as_deref(), Some("BrexzenSearchSetup-1.0.43-win-x64.exe"));

    let lite_pick = UpdateChecker::parse_release_json_for_edition(&dual_release, "1.0.42", true)
        .unwrap()
        .expect("lite release");
    assert_eq!(lite_pick.asset_name.as_deref(), Some("BrexzenSearchLiteSetup-1.0.43-win-x64.exe"));

    assert!(UpdateChecker::is_trusted_release_url("https://github.com/BrextherFx/brexzen-search/releases/latest"));
    assert!(UpdateChecker::is_trusted_release_url("https://objects.githubusercontent.com/pkg.exe"));
    assert!(!UpdateChecker::is_trusted_release_url("http://github.com/BrextherFx/brexzen-search"));
    assert!(!UpdateChecker::is_trusted_release_url("https://evil.example/payload.exe"));

    assert_eq!(
        AiClient::get_endpoint_base(AiProviderKind::Local, Some("file:///etc/passwd")),
        "http://127.0.0.1:8090/v1/"
    );
    assert_eq!(
        AiClient::get_endpoint_base(AiProviderKind::Local, Some("http://127.0.0.1:11434/v1")),
        "http://127.0.0.1:11434/v1"
    );
}

#[test]
fn cloud_sync_end_to_end_zero_knowledge_with_save_code_recovery() {
    use brex_core::crypto::KdfParams;
    use brex_core::models::{CredentialRecord, Profile};
    use brex_services::sync::{CloudSyncClient, LocalSyncContext};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[derive(Default)]
    struct MockAws {
        envelope: Option<serde_json::Value>,
        secqa: Option<serde_json::Value>,
        meta: Option<serde_json::Value>,
        s3_objects: HashMap<String, Vec<u8>>,
        devices: Vec<serde_json::Value>,
        password: String,
        saw_plaintext_secret: bool,
    }

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let state = Arc::new(Mutex::new(MockAws::default()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let base_url = format!("http://{addr}");
        let srv_base = base_url.clone();

        let srv_state = Arc::clone(&state);
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { break; };
                let st = Arc::clone(&srv_state);
                let host_url = srv_base.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 4096];
                    let header_end = loop {
                        let n = sock.read(&mut tmp).await.unwrap_or(0);
                        if n == 0 { return; }
                        buf.extend_from_slice(&tmp[..n]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            break pos + 4;
                        }
                    };
                    let hdr_str = String::from_utf8_lossy(&buf[..header_end]);
                    let mut lines = hdr_str.split("\r\n");
                    let req_line = lines.next().unwrap_or("");
                    let mut parts = req_line.split_whitespace();
                    let method = parts.next().unwrap_or("GET").to_string();
                    let path = parts.next().unwrap_or("/").to_string();
                    let content_len: usize = hdr_str
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse().ok()).flatten()
                        })
                        .unwrap_or(0);
                    while buf.len() < header_end + content_len {
                        let n = sock.read(&mut tmp).await.unwrap_or(0);
                        if n == 0 { break; }
                        buf.extend_from_slice(&tmp[..n]);
                    }
                    let body = &buf[header_end..(header_end + content_len).min(buf.len())];
                    let body_str = String::from_utf8_lossy(body);
                    if body_str.contains("top-secret-password-777")
                        || body_str.contains("Alice Member")
                        || body_str.contains("fluffy")
                        || body_str.contains("Fluffy")
                    {
                        st.lock().unwrap().saw_plaintext_secret = true;
                    }

                    let (status, resp_body) = match (method.as_str(), path.as_str()) {
                        ("POST", "/auth/register") => {
                            let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                            st.lock().unwrap().password = v["password"].as_str().unwrap_or("").to_string();
                            (201, serde_json::json!({"userSub":"sub-u1","confirmed":true}).to_string().into_bytes())
                        }
                        ("POST", "/auth/login") => {
                            let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let pw = v["password"].as_str().unwrap_or("");
                            let cur_pw = st.lock().unwrap().password.clone();
                            if !cur_pw.is_empty() && pw != cur_pw {
                                (401, serde_json::json!({"error":"Incorrect username or password"}).to_string().into_bytes())
                            } else {
                                (200, serde_json::json!({"idToken":"hdr.eyJzdWIiOiJzdWItdTEiLCJleHAiOjk5OTk5OTk5OTl9.sig","accessToken":"acc-1","refreshToken":"ref-1"}).to_string().into_bytes())
                            }
                        }
                        ("POST", "/auth/forgot-password") => (200, serde_json::json!({"sent":true,"destination":"a***@brexzen.app"}).to_string().into_bytes()),
                        ("POST", "/auth/confirm-forgot-password") => {
                            let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                            if v["code"].as_str() != Some("123456") {
                                (400, serde_json::json!({"error":"Invalid OTP"}).to_string().into_bytes())
                            } else {
                                st.lock().unwrap().password = v["newPassword"].as_str().unwrap_or("").to_string();
                                (200, serde_json::json!({"reset":true}).to_string().into_bytes())
                            }
                        }
                        ("GET", "/v1/sync/secqa") => {
                            let g = st.lock().unwrap();
                            if let Some(ref qa) = g.secqa {
                                (200, serde_json::json!({
                                    "configured": true,
                                    "questions": qa["questions"],
                                    "qaSaltB64": qa["qaSaltB64"],
                                    "kdf": qa["kdf"],
                                }).to_string().into_bytes())
                            } else {
                                (404, serde_json::json!({"error":"not configured"}).to_string().into_bytes())
                            }
                        }
                        ("PUT", "/v1/sync/secqa") => {
                            let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                            st.lock().unwrap().secqa = v.get("secqa").cloned();
                            (200, serde_json::json!({"saved":true}).to_string().into_bytes())
                        }
                        ("POST", "/v1/sync/secqa/verify") => {
                            let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let g = st.lock().unwrap();
                            if let Some(ref qa) = g.secqa {
                                if v["qaVerifyHashB64"] == qa["qaVerifyHashB64"] {
                                    (200, serde_json::json!({
                                        "verified": true,
                                        "qaSaltB64": qa["qaSaltB64"],
                                        "qaWrappedDekB64": qa["qaWrappedDekB64"],
                                        "kdf": qa["kdf"],
                                    }).to_string().into_bytes())
                                } else {
                                    (403, serde_json::json!({"error":"Security answers do not match"}).to_string().into_bytes())
                                }
                            } else {
                                (404, serde_json::json!({"error":"not configured"}).to_string().into_bytes())
                            }
                        }
                        ("GET", "/v1/sync/head") => {
                            let g = st.lock().unwrap();
                            if let Some(ref m) = g.meta {
                                (200, serde_json::json!({"hasVault":true,"revision":m["revision"],"keyId":m["keyId"]}).to_string().into_bytes())
                            } else {
                                (200, serde_json::json!({"hasVault":false,"revision":0}).to_string().into_bytes())
                            }
                        }
                        ("GET", "/v1/sync/devices") => {
                            let g = st.lock().unwrap();
                            (200, serde_json::json!({"devices": g.devices}).to_string().into_bytes())
                        }
                        ("POST", "/v1/sync/devices") => {
                            let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let mut g = st.lock().unwrap();
                            g.devices.retain(|d| d["deviceId"] != v["deviceId"]);
                            g.devices.push(serde_json::json!({
                                "deviceId": v["deviceId"],
                                "deviceName": v["deviceName"],
                                "platform": v["platform"],
                                "engine": v["engine"],
                                "lastSeenUtc": "2026-12-30T10:00:00Z",
                            }));
                            (200, serde_json::json!({"recorded":true}).to_string().into_bytes())
                        }
                        ("DELETE", p) if p.starts_with("/v1/sync/devices/") => {
                            let id = p.trim_start_matches("/v1/sync/devices/");
                            st.lock().unwrap().devices.retain(|d| d["deviceId"].as_str() != Some(id));
                            (200, serde_json::json!({"revoked":true}).to_string().into_bytes())
                        }
                        ("GET", "/v1/sync/envelope") => {
                            let g = st.lock().unwrap();
                            if let Some(ref e) = g.envelope {
                                (200, serde_json::json!({"envelope": e}).to_string().into_bytes())
                            } else {
                                (404, serde_json::json!({"error":"not found"}).to_string().into_bytes())
                            }
                        }
                        ("PUT", "/v1/sync/envelope") => {
                            let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                            st.lock().unwrap().envelope = v.get("envelope").cloned();
                            (200, serde_json::json!({"saved":true}).to_string().into_bytes())
                        }
                        ("GET", "/v1/sync/vault") => {
                            let g = st.lock().unwrap();
                            if let Some(ref m) = g.meta {
                                let key = m["s3Key"].as_str().unwrap();
                                (200, serde_json::json!({"hasVault":true,"revision":m["revision"],"keyId":m["keyId"],"downloadUrl":format!("{host_url}/s3/{key}")}).to_string().into_bytes())
                            } else {
                                (200, serde_json::json!({"hasVault":false,"revision":0}).to_string().into_bytes())
                            }
                        }
                        ("POST", "/v1/sync/vault/upload-url") => {
                            let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let next = v["expectedRevision"].as_u64().unwrap() + 1;
                            let obj_key = format!("rev-{next}.brexenc");
                            (200, serde_json::json!({"nextRevision":next,"objectKey":obj_key,"uploadUrl":format!("{host_url}/s3/{obj_key}")}).to_string().into_bytes())
                        }
                        ("PUT", p) if p.starts_with("/s3/") => {
                            let key = p.trim_start_matches("/s3/").to_string();
                            st.lock().unwrap().s3_objects.insert(key, body.to_vec());
                            (200, Vec::new())
                        }
                        ("GET", p) if p.starts_with("/s3/") => {
                            let key = p.trim_start_matches("/s3/");
                            let bytes = st.lock().unwrap().s3_objects.get(key).cloned().unwrap_or_default();
                            (200, bytes)
                        }
                        ("POST", "/v1/sync/vault/commit") => {
                            let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let next = v["expectedRevision"].as_u64().unwrap() + 1;
                            st.lock().unwrap().meta = Some(serde_json::json!({
                                "revision": next,
                                "s3Key": v["objectKey"],
                                "keyId": v["keyId"],
                            }));
                            (200, serde_json::json!({"committed":true,"revision":next}).to_string().into_bytes())
                        }
                        _ => (404, b"{}".to_vec()),
                    };

                    let hdr = format!("HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", resp_body.len());
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    let _ = sock.write_all(&resp_body).await;
                });
            }
        });

        // Device A registers, initializes E2EE + User Save Code, and syncs user data
        let mut dev_a = CloudSyncClient::new();
        assert!(CloudSyncClient::normalize_endpoint("https://evil.example/insecure").is_ok());
        assert!(CloudSyncClient::normalize_endpoint("http://evil.example/insecure").is_err());

        assert!(dev_a.register_account(&base_url, "alice@brexzen.app", "CognitoLogin!123").await.unwrap());
        assert!(!dev_a.sign_in(&base_url, "alice@brexzen.app", "CognitoLogin!123").await.unwrap());
        let save_code = dev_a
            .initialize_vault_with_kdf("MyMasterPassphrase!1", KdfParams::compact_for_test(), true)
            .await
            .unwrap();
        assert!(save_code.starts_with("BREX-"));
        // Save Cloud Security Questions & register Device A
        let questions = vec![
            "What was your first pet's name?".to_string(),
            "In what city were you born?".to_string(),
        ];
        let answers = vec!["Fluffy".to_string(), "New York".to_string()];
        dev_a
            .save_security_questions(&questions, &answers, KdfParams::compact_for_test())
            .await
            .unwrap();
        let devs = dev_a.heartbeat_and_list_devices("cef").await.unwrap();
        assert_eq!(devs.len(), 1);

        let mut local_a = LocalSyncContext::default();
        let prof_a = Profile::default();
        local_a.active_profile_id = prof_a.id;
        local_a.profiles = vec![prof_a];
        local_a.settings.member_first_name = "Alice Member".into();
        local_a.snapshot.spaces.push(Space::new(local_a.active_profile_id, "CloudWork"));
        local_a.snapshot.bookmarks.children.push(BookmarkNode::link("GitHub", "https://github.com/"));
        local_a.credentials.push(CredentialRecord {
            id: Uuid::new_v4(),
            host: "vault.example".into(),
            username: "alice".into(),
            password: "top-secret-password-777".into(),
            created_utc: Utc::now(),
            last_used_utc: Utc::now(),
        });

        let sync_res_a = dev_a.sync_now(local_a.clone()).await.unwrap();
        assert_eq!(sync_res_a.new_revision, 1);

        // Device B checks /v1/sync/head -> recovers forgotten password via OTP + Security Questions!
        let mut dev_b = CloudSyncClient::new();
        assert!(dev_b.send_forgot_password_otp(&base_url, "alice@brexzen.app").await.is_ok());
        assert!(
            dev_b
                .recover_account_with_otp_and_secqa(
                    &base_url,
                    "alice@brexzen.app",
                    "123456",
                    "ResetLoginPass!99",
                    &vec!["fluffy".to_string(), "new york".to_string()],
                )
                .await
                .unwrap()
        );
        assert_eq!(dev_b.check_head_revision().await.unwrap(), Some(1));

        let local_b = LocalSyncContext::default();
        let sync_res_b = dev_b.sync_now(local_b).await.unwrap();
        assert_eq!(sync_res_b.new_revision, 2);
        assert_eq!(
            sync_res_b.changed_settings.as_ref().unwrap().member_first_name,
            "Alice Member"
        );
        assert_eq!(sync_res_b.incoming_credentials[0].password, "top-secret-password-777");
        assert!(
            sync_res_b
                .changed_snapshot
                .as_ref()
                .unwrap()
                .spaces
                .iter()
                .any(|s| s.name == "CloudWork")
        );

        // Tombstone cross-device bookmark deletion test: dev_b removes GitHub bookmark + tombstones it -> dev_a sees it removed
        let mut local_b_del = LocalSyncContext::default();
        local_b_del.snapshot = sync_res_b.changed_snapshot.clone().unwrap();
        local_b_del.snapshot.bookmarks.children.retain(|b| b.url.as_deref() != Some("https://github.com/"));
        local_b_del.tombstones.push(brex_core::models::SyncTombstone {
            kind: "bookmark".into(),
            key: "https://github.com/".into(),
            deleted_utc: Utc::now(),
        });
        assert_eq!(dev_b.sync_now(local_b_del).await.unwrap().new_revision, 3);
        let sync_res_a2 = dev_a.sync_now(local_a.clone()).await.unwrap();
        assert!(sync_res_a2
            .changed_snapshot
            .as_ref()
            .unwrap()
            .bookmarks
            .children
            .iter()
            .all(|b| b.url.as_deref() != Some("https://github.com/")));

        // Verify Device B signing back in with new password auto-unlocks seamlessly without prompts
        let mut dev_b2 = CloudSyncClient::new();
        assert!(dev_b2.sign_in(&base_url, "alice@brexzen.app", "ResetLoginPass!99").await.unwrap());
        assert!(dev_b2.status(&base_url).unlocked);

        // Offline encrypted vault export & Save Code recovery test
        let archive = dev_a.export_offline_archive(&local_a).unwrap();
        let mut dev_c = CloudSyncClient::new();
        let mut local_c = LocalSyncContext::default();
        let rec = dev_c
            .import_offline_archive(&archive, &save_code, true, &mut local_c)
            .unwrap();
        assert_eq!(rec.incoming_credentials[0].password, "top-secret-password-777");

        // Verify mock AWS server NEVER received plaintext password, answers, or Member ID
        assert!(!state.lock().unwrap().saw_plaintext_secret);
    });
}
