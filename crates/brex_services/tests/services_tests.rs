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
