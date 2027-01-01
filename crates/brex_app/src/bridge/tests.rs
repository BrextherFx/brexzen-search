use brex_core::models::{AiProviderKind, HomeThemeKind};

use super::*;


    fn temp_app() -> (Arc<AppState>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("brex_app_test_{}", Uuid::new_v4().simple()));
        let app = AppState::initialize(Some(dir.clone()));
        (app, dir)
    }

    #[test]
    fn test_navigation_split_pin_and_archive() {
        let (app, dir) = temp_app();
        let t1 = app.open_or_navigate_tab("example.com", false, false, false, None);
        {
            let g = app.inner.read().unwrap();
            let tab = g.snapshot.tabs.iter().find(|t| t.id == t1).unwrap();
            assert_eq!(tab.url, "https://example.com/");
        }

        // Split current tab
        app.create_split_for_current(Some("https://rust-lang.org"));
        {
            let g = app.inner.read().unwrap();
            assert_eq!(g.snapshot.splits.len(), 1);
            assert_eq!(g.snapshot.splits[0].tab_ids.len(), 2);
            assert_eq!(g.snapshot.splits[0].sizes, vec![0.5, 0.5]);
        }

        // Close second split pane dissolves the 1-pane split & archives tab
        let second_id = app.inner.read().unwrap().snapshot.splits[0].tab_ids[1];
        app.close_tab(second_id);
        {
            let g = app.inner.read().unwrap();
            assert!(g.snapshot.splits.is_empty());
            assert_eq!(g.snapshot.archive.len(), 1);
            assert_eq!(g.snapshot.archive[0].url, "https://rust-lang.org/");
        }

        // Reopen closed tab
        app.reopen_closed_tab();
        {
            let g = app.inner.read().unwrap();
            let aid = g.active_tab_id.unwrap();
            assert_eq!(
                g.snapshot.tabs.iter().find(|t| t.id == aid).unwrap().url,
                "https://rust-lang.org/"
            );
        }

        // Omnibox prefix shortcut `gh tokio`
        let tid = app.open_or_navigate_tab("gh tokio", true, false, false, None);
        {
            let g = app.inner.read().unwrap();
            assert_eq!(
                g.snapshot.tabs.iter().find(|t| t.id == tid).unwrap().url,
                "https://github.com/search?q=tokio"
            );
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_space_and_arc_preset_roundtrip() {
        let (app, dir) = temp_app();
        app.handle_webview_message(
            &json!({ "type": "apply_arc_preset" }).to_string(),
            None,
        );
        assert!(app.inner.read().unwrap().settings.pins_as_rows);
        assert!(app.inner.read().unwrap().arc_setup_snapshot.is_some());

        app.handle_webview_message(
            &json!({ "type": "undo_arc_preset" }).to_string(),
            None,
        );
        assert!(!app.inner.read().unwrap().settings.pins_as_rows);
        assert!(app.inner.read().unwrap().arc_setup_snapshot.is_none());

        app.handle_webview_message(
            &json!({ "type": "create_space", "name": "Work", "colourHex": "#CFE8D4", "sharesSignIns": false }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            assert_eq!(g.snapshot.spaces.len(), 2);
            assert_eq!(g.snapshot.spaces[1].name, "Work");
            assert!(!g.snapshot.spaces[1].shares_sign_ins);
        }

        // Update contrast dial level & route github.com -> Work via Link Rules
        let (personal_id, work_id) = {
            let g = app.inner.read().unwrap();
            (g.snapshot.spaces[0].id, g.snapshot.spaces[1].id)
        };
        app.handle_webview_message(
            &json!({ "type": "update_space", "spaceId": work_id.to_string(), "contrastLevel": 8 }).to_string(),
            None,
        );
        app.handle_webview_message(
            &json!({
                "type": "save_link_rules",
                "rules": [{ "site": "github", "matchMode": "contains", "spaceId": work_id.to_string() }]
            }).to_string(),
            None,
        );
        app.handle_webview_message(
            &json!({ "type": "switch_space", "spaceId": personal_id.to_string() }).to_string(),
            None,
        );
        let routed_tab = app.open_or_navigate_tab("https://github.com/driceroland/Search", true, false, false, None);
        {
            let g = app.inner.read().unwrap();
            assert_eq!(g.snapshot.spaces[1].contrast_level, 8);
            assert_eq!(g.snapshot.tabs.iter().find(|t| t.id == routed_tab).unwrap().space_id, work_id);
        }

        // Create color-tinted Tab Group
        app.handle_webview_message(
            &json!({ "type": "create_group", "name": "Road Trip", "colourHex": "#6366F1", "tabIds": [routed_tab.to_string()] }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            assert_eq!(g.snapshot.tab_groups.len(), 1);
            assert_eq!(g.snapshot.tab_groups[0].name, "Road Trip");
            assert_eq!(g.snapshot.tab_groups[0].colour_hex, "#6366F1");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_dia_workspace_nesting_meetings_splits_and_decks() {
        let (app, dir) = temp_app();
        app.handle_webview_message(
            &json!({ "type": "create_space", "name": "Work", "colourHex": "#CFE8D4", "sharesSignIns": false }).to_string(),
            None,
        );
        let work_space_id = app
            .inner
            .read()
            .unwrap()
            .snapshot
            .spaces
            .iter()
            .find(|s| s.name == "Work")
            .expect("Work space")
            .id;

        // 1. Update Work space contrast all the way to 11 + custom per-Profile home theme
        app.handle_webview_message(
            &json!({
                "type": "update_space",
                "spaceId": work_space_id.to_string(),
                "contrastLevel": 15, // clamped to 11
                "homeTheme": "northernLights"
            })
            .to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            let ws = g.snapshot.spaces.iter().find(|s| s.id == work_space_id).unwrap();
            assert_eq!(ws.contrast_level, 11);
            assert_eq!(ws.home_theme, Some(HomeThemeKind::NorthernLights));
        }

        // 2. Nestable Tab Groups + cycle protection
        app.handle_webview_message(
            &json!({ "type": "create_group", "name": "Q2 Planning", "colourHex": "#6366F1" }).to_string(),
            None,
        );
        app.handle_webview_message(
            &json!({ "type": "create_group", "name": "Design Review", "colourHex": "#EC4899" }).to_string(),
            None,
        );
        let (parent_gid, child_gid) = {
            let g = app.inner.read().unwrap();
            (g.snapshot.tab_groups[0].id, g.snapshot.tab_groups[1].id)
        };
        app.handle_webview_message(
            &json!({ "type": "nest_group", "groupId": child_gid.to_string(), "parentId": parent_gid.to_string() }).to_string(),
            None,
        );
        // Attempt cycle (parent into child) -> ignored
        app.handle_webview_message(
            &json!({ "type": "nest_group", "groupId": parent_gid.to_string(), "parentId": child_gid.to_string() }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            assert_eq!(g.snapshot.tab_groups[1].parent_id, Some(parent_gid));
            assert_eq!(g.snapshot.tab_groups[0].parent_id, None);
        }

        // 3. Move tab between Spaces -> smart link rule suggestion -> accept rule
        let tab_id = app.open_or_navigate_tab("https://linear.app/issue/BRX-42", true, false, false, None);
        app.handle_webview_message(
            &json!({ "type": "move_tab_to_space", "tabId": tab_id.to_string(), "spaceId": work_space_id.to_string() }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            let sug = g.suggested_link_rule.as_ref().expect("suggested link rule");
            assert_eq!(sug["site"], "linear.app");
            assert_eq!(sug["spaceId"], work_space_id.to_string());
        }
        app.handle_webview_message(&json!({ "type": "accept_rule_suggestion" }).to_string(), None);
        {
            let g = app.inner.read().unwrap();
            assert!(g.suggested_link_rule.is_none());
            assert!(g.settings.space_link_routes.iter().any(|r| r.site == "linear.app" && r.space_id == work_space_id));
        }

        // 4. Organize Tabs auto-grouping
        app.open_or_navigate_tab("https://github.com/driceroland/Search/pull/10", true, false, false, None);
        app.open_or_navigate_tab("https://github.com/driceroland/Search/issues/12", true, false, false, None);
        app.handle_webview_message(&json!({ "type": "auto_organize_tabs" }).to_string(), None);
        {
            let g = app.inner.read().unwrap();
            assert!(g.snapshot.tab_groups.iter().any(|grp| grp.name.to_lowercase().contains("github") || grp.name.contains("Engineering")));
        }

        // 5. Better Meetings + Split Presets + Decks
        app.handle_webview_message(
            &json!({
                "type": "add_meeting",
                "title": "Design Critique",
                "callUrl": "https://meet.google.com/abc-defg-hij",
                "notesUrl": "https://notion.so/design-notes",
                "minutesFromNow": 8
            })
            .to_string(),
            None,
        );
        let meeting_id = app.inner.read().unwrap().snapshot.meetings[0].id;
        app.handle_webview_message(
            &json!({ "type": "open_meeting_split", "meetingId": meeting_id.to_string() }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            assert!(g.snapshot.splits.len() >= 1);
        }

        app.handle_webview_message(
            &json!({ "type": "save_split_preset", "name": "Weekly 1:1" }).to_string(),
            None,
        );
        app.handle_webview_message(
            &json!({ "type": "generate_deck", "topic": "Q2 Browser Roadmap" }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            assert_eq!(g.snapshot.split_presets.len(), 1);
            assert_eq!(g.snapshot.split_presets[0].name, "Weekly 1:1");
            assert_eq!(g.snapshot.decks.len(), 1);
            assert!(g.snapshot.decks[0].slides.len() >= 3);
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_ai_key_camel_config_and_demo_sidebar_workspace() {
        let (app, dir) = temp_app();

        // 1. Verify API key saving & camelCase aiKeysConfigured sync matching settings.aiProvider
        app.handle_webview_message(
            &json!({ "type": "update_settings", "patch": { "aiProvider": "gemini" } }).to_string(),
            None,
        );
        app.handle_webview_message(
            &json!({ "type": "save_ai_key", "provider": "gemini", "apiKey": "  AIzaTestKey123  " }).to_string(),
            None,
        );
        let state_json = app.compute_state_json();
        assert_eq!(state_json["settings"]["aiProvider"], "gemini");
        assert_eq!(state_json["aiKeysConfigured"]["gemini"], true);
        assert_eq!(app.vault.get_ai_key(AiProviderKind::Gemini).as_deref(), Some("AIzaTestKey123"));

        app.handle_webview_message(
            &json!({ "type": "remove_ai_key", "provider": "gemini" }).to_string(),
            None,
        );
        let state_after = app.compute_state_json();
        assert_eq!(state_after["aiKeysConfigured"]["gemini"], false);

        // 2. Verify Built-in Local AI analyzer synthesizes page content cleanly offline
        let local_reply = AiClient::local_offline_reply(&[brex_services::ai::AiChatMessage {
            role: "user".into(),
            content: "<PAGE_CONTENT>\nBrexSearch Native Windows Browser\nSupports OKLab contrast dials, nestable Tab Groups, and encrypted DPAPI AI keys.\n</PAGE_CONTENT>\nQuestion: What contrast dials does it support?".into(),
        }]);
        assert!(local_reply.contains("OKLab contrast dials"));

        // 3. Verify Demo Sidebar Workspace populates Favorite tiles, Wide Pin row, Pin Folder, and Tab Group
        app.handle_webview_message(&json!({ "type": "load_demo_workspace" }).to_string(), None);
        {
            let g = app.inner.read().unwrap();
            let square_pins = g.snapshot.tabs.iter().filter(|t| t.is_pinned && !t.is_pin_row && t.pin_folder_id.is_none()).count();
            let row_pins = g.snapshot.tabs.iter().filter(|t| t.is_pinned && t.is_pin_row).count();
            assert_eq!(square_pins, 6);
            assert_eq!(row_pins, 1);
            assert_eq!(g.snapshot.pin_folders.len(), 1);
            assert_eq!(g.snapshot.tab_groups.len(), 1);
            assert_eq!(g.snapshot.tab_groups[0].name, "Road Trip");
        }

        // 4. Verify save_to_read_later & set_ai_model & quote-trimmed save_ai_key
        app.handle_webview_message(
            &json!({ "type": "save_ai_key", "provider": "openai", "apiKey": "  \"sk-test-quoted\"  " }).to_string(),
            None,
        );
        assert_eq!(app.vault.get_ai_key(AiProviderKind::OpenAi).as_deref(), Some("sk-test-quoted"));
        app.handle_webview_message(
            &json!({ "type": "set_ai_model", "provider": "openAi", "model": "gpt-4.1-mini" }).to_string(),
            None,
        );
        assert_eq!(
            app.inner.read().unwrap().settings.ai_selected_models.get("openAi").map(String::as_str),
            Some("gpt-4.1-mini")
        );
        app.handle_webview_message(
            &json!({ "type": "save_to_read_later", "url": "https://docs.rs", "title": "Docs.rs" }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            let rl = g.snapshot.pin_folders.iter().find(|f| f.name == "Read Later").unwrap();
            assert!(g.snapshot.tabs.iter().any(|t| t.pin_folder_id == Some(rl.id) && t.url == "https://docs.rs"));
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_page_message_sandbox_blocks_privileged_actions_and_validates_urls() {
        let (app, dir) = temp_app();
        let tab_id = app.open_or_navigate_tab("https://evil.com/article", true, false, false, None);

        // Privileged chrome messages must be ignored when originating from a webpage
        app.handle_page_webview_message(
            &json!({ "type": "save_ai_key", "provider": "openAi", "apiKey": "sk-spoof" }).to_string(),
            tab_id,
        );
        assert!(app.vault.get_ai_key(AiProviderKind::OpenAi).is_none());

        app.handle_page_webview_message(
            &json!({ "type": "update_settings", "patch": { "shieldEnabled": false } }).to_string(),
            tab_id,
        );
        assert!(app.inner.read().unwrap().settings.shield_enabled);

        // Dangerous URI schemes must be rejected for peek_link & split_link
        app.handle_page_webview_message(
            &json!({ "type": "peek_link", "href": "javascript:alert(1)" }).to_string(),
            tab_id,
        );
        app.handle_page_webview_message(
            &json!({ "type": "peek_link", "href": "file:///C:/Windows/win.ini" }).to_string(),
            tab_id,
        );
        assert!(app.inner.read().unwrap().peek_url.is_none());

        // Cross-origin credential poisoning from a webpage must be rejected
        app.handle_page_webview_message(
            &json!({ "type": "credentials_submit", "host": "bank.com", "username": "alice", "password": "secret" }).to_string(),
            tab_id,
        );
        assert!(app.vault.get_all_credentials().into_iter().all(|c| !c.host.eq_ignore_ascii_case("bank.com")));

        // Safe HTTPS peek_link (with link_hover.js `href` field) works cleanly
        app.handle_page_webview_message(
            &json!({ "type": "peek_link", "href": "https://example.com/docs", "title": "Docs" }).to_string(),
            tab_id,
        );
        assert_eq!(
            app.inner.read().unwrap().peek_url.as_deref(),
            Some("https://example.com/docs")
        );

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_split_opens_search_new_tab_omnibox_and_horizon_settings() {
        let (app, dir) = temp_app();
        {
            let g = app.inner.read().unwrap();
            assert!(g.settings.split_opens_search);
            assert!(!g.settings.new_tab_opens_omnibox);
            assert!(!g.settings.sidebar_footer_home_bookmarks);
        }

        app.handle_webview_message(
            &json!({
                "type": "update_settings",
                "patch": {
                    "homeTheme": "horizonBlue",
                    "newTabOpensOmnibox": true,
                    "sidebarFooterHomeBookmarks": true
                }
            })
            .to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            assert_eq!(g.settings.home_theme, HomeThemeKind::HorizonBlue);
            assert!(g.settings.new_tab_opens_omnibox);
            assert!(g.settings.sidebar_footer_home_bookmarks);
        }

        // Opening split creates a blank search pane ready for input, and targetTabId navigates in-place
        let t1 = app.open_or_navigate_tab("https://example.com", true, false, false, None);
        app.create_split_for_current(None);
        let split_pane_id = {
            let g = app.inner.read().unwrap();
            let sp = g.snapshot.splits.last().expect("split created");
            assert_eq!(sp.tab_ids[0], t1);
            let t2_id = sp.tab_ids[1];
            let t2 = g.snapshot.tabs.iter().find(|t| t.id == t2_id).unwrap();
            assert!(t2.url.is_empty());
            t2_id
        };

        app.handle_webview_message(
            &json!({
                "type": "navigate",
                "input": "https://rust-lang.org",
                "targetTabId": split_pane_id
            })
            .to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            let t2 = g.snapshot.tabs.iter().find(|t| t.id == split_pane_id).unwrap();
            assert_eq!(t2.url, "https://rust-lang.org/");
            assert!(t2.split_id.is_some());
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_sidebar_media_player_pill_state_and_controls() {
        let (app, dir) = temp_app();
        let tid = app.open_or_navigate_tab("https://www.youtube.com/watch?v=demo", true, false, false, None);
        {
            let mut g = app.inner.write().unwrap();
            if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tid) {
                t.is_playing_audio = true;
            }
            g.media_tab_id = Some(tid);
        }

        let state_on = app.compute_state_json();
        assert_eq!(state_on["mediaPlayer"]["tabId"], tid.to_string());
        assert_eq!(state_on["mediaPlayer"]["isPlaying"], true);
        assert_eq!(state_on["mediaPlayer"]["isMuted"], false);

        app.handle_webview_message(&json!({ "type": "media_control", "tabId": tid, "action": "mute" }).to_string(), None);
        app.handle_webview_message(&json!({ "type": "media_control", "tabId": tid, "action": "toggle" }).to_string(), None);
        let state_paused = app.compute_state_json();
        assert_eq!(state_paused["mediaPlayer"]["isMuted"], true);
        assert_eq!(state_paused["mediaPlayer"]["isPlaying"], false);

        app.handle_webview_message(&json!({ "type": "media_control", "tabId": tid, "action": "dismiss" }).to_string(), None);
        let state_cleared = app.compute_state_json();
        assert!(state_cleared["mediaPlayer"].is_null());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_profile_create_switch_and_delete() {
        let (app, dir) = temp_app();
        let p1 = app.inner.read().unwrap().active_profile_id;

        app.handle_webview_message(&json!({ "type": "create_profile", "name": "Studio" }).to_string(), None);
        let p2 = app.inner.read().unwrap().active_profile_id;
        assert_ne!(p1, p2);
        assert_eq!(app.inner.read().unwrap().profiles.len(), 2);

        app.handle_webview_message(&json!({ "type": "switch_profile", "profileId": p1.to_string() }).to_string(), None);
        assert_eq!(app.inner.read().unwrap().active_profile_id, p1);

        app.handle_webview_message(&json!({ "type": "delete_profile", "profileId": p2.to_string() }).to_string(), None);
        assert_eq!(app.inner.read().unwrap().profiles.len(), 1);
        assert_eq!(app.inner.read().unwrap().active_profile_id, p1);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_member_id_identity_settings_persist() {
        let (app, dir) = temp_app();
        app.handle_webview_message(
            &json!({
                "type": "update_settings",
                "patch": {
                    "welcomed": true,
                    "memberFirstName": "Kai",
                    "memberAge": "22",
                    "memberRole": "Developer",
                    "memberIdNumber": "020801"
                }
            })
            .to_string(),
            None,
        );
        let state = app.compute_state_json();
        assert_eq!(state["settings"]["welcomed"], true);
        assert_eq!(state["settings"]["memberFirstName"], "Kai");
        assert_eq!(state["settings"]["memberAge"], "22");
        assert_eq!(state["settings"]["memberRole"], "Developer");
        assert_eq!(state["settings"]["memberIdNumber"], "020801");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_split_resize_and_close_pane_dissolves_and_focuses_sibling() {
        let (app, dir) = temp_app();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        app.attach_host(tx, Arc::new(|| {}));

        let left_id = app.open_or_navigate_tab("https://example.com", true, false, false, None);
        app.create_split_for_current(Some("https://www.iana.org/domains/reserved"));
        let (split_id, right_id) = {
            let g = app.inner.read().unwrap();
            let sp = g.snapshot.splits.first().expect("split created");
            assert_eq!(sp.tab_ids.len(), 2);
            (sp.id, sp.tab_ids[1])
        };

        let stage = RectSpec {
            x: 240,
            y: 44,
            width: 1200,
            height: 800,
        };
        {
            let mut g = app.inner.write().unwrap();
            g.stage_rect = stage;
            g.pane_rects.insert(
                left_id,
                RectSpec {
                    x: 240,
                    y: 80,
                    width: 595,
                    height: 760,
                },
            );
            g.pane_rects.insert(
                right_id,
                RectSpec {
                    x: 845,
                    y: 80,
                    width: 595,
                    height: 760,
                },
            );
        }
        while rx.try_recv().is_ok() {}

        app.handle_webview_message(
            &json!({
                "type": "resize_split",
                "splitId": split_id.to_string(),
                "sizes": [64.0, 36.0]
            })
            .to_string(),
            None,
        );

        let mut saw_sync = false;
        while let Ok(cmd) = rx.try_recv() {
            if matches!(cmd, HostCommand::SyncChromeUi) {
                saw_sync = true;
            }
        }
        assert!(saw_sync, "resize_split should emit SyncChromeUi");
        {
            let g = app.inner.read().unwrap();
            let sp = g.snapshot.splits.first().unwrap();
            assert!((sp.sizes[0] - 0.64).abs() < 1e-4);
            assert!((sp.sizes[1] - 0.36).abs() < 1e-4);
        }

        app.handle_webview_message(
            &json!({
                "type": "close_split_pane",
                "tabId": right_id.to_string()
            })
            .to_string(),
            None,
        );

        {
            let g = app.inner.read().unwrap();
            assert!(g.snapshot.splits.is_empty(), "2-pane split should dissolve");
            assert_eq!(g.active_tab_id, Some(left_id), "surviving split sibling must become active");
            let left_tab = g.snapshot.tabs.iter().find(|t| t.id == left_id).unwrap();
            assert!(left_tab.split_id.is_none());
            assert!(
                !g.pane_rects.contains_key(&left_id),
                "stale half-width pane rect must be cleared on dissolve"
            );
        }

        let mut last_panes = None;
        while let Ok(cmd) = rx.try_recv() {
            if let HostCommand::UpdateLayout { panes, .. } = cmd {
                last_panes = Some(panes);
            }
        }
        let panes = last_panes.expect("close_split_pane emits UpdateLayout");
        assert_eq!(panes.len(), 1);
        assert_eq!(panes[0].tab_id, left_id);
        assert_eq!(panes[0].rect.width, stage.width);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_three_pane_split_close_rebalances_sizes() {
        let (app, dir) = temp_app();
        app.open_or_navigate_tab("https://example.com", true, false, false, None);
        app.create_split_for_current(Some("https://rust-lang.org"));
        app.create_split_for_current(Some("https://www.wikipedia.org"));

        let (split_id, mid_id) = {
            let g = app.inner.read().unwrap();
            let sp = g.snapshot.splits.first().unwrap();
            assert_eq!(sp.tab_ids.len(), 3);
            (sp.id, sp.tab_ids[1])
        };

        app.handle_webview_message(
            &json!({
                "type": "resize_split",
                "splitId": split_id.to_string(),
                "sizes": [0.5, 0.25, 0.25]
            })
            .to_string(),
            None,
        );

        app.handle_webview_message(
            &json!({
                "type": "close_split_pane",
                "tabId": mid_id.to_string()
            })
            .to_string(),
            None,
        );

        let g = app.inner.read().unwrap();
        let sp = g.snapshot.splits.first().expect("2 panes remain in split");
        assert_eq!(sp.tab_ids.len(), 2);
        assert_eq!(sp.sizes.len(), 2);
        let sum: f64 = sp.sizes.iter().sum();
        assert!((sum - 1.0).abs() < 1e-6);
        assert!((sp.sizes[0] - (0.5 / 0.75)).abs() < 1e-4);
        assert!((sp.sizes[1] - (0.25 / 0.75)).abs() < 1e-4);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn favorite_tile_add_unload_and_remove() {
        let (app, dir) = temp_app();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        app.attach_host(tx, Arc::new(|| {}));

        app.handle_webview_message(
            &json!({
                "type": "add_favorite_tile",
                "url": "https://github.com",
                "title": "GitHub"
            })
            .to_string(),
            None,
        );

        let fav_id = {
            let g = app.inner.read().unwrap();
            let fav = g
                .snapshot
                .tabs
                .iter()
                .find(|t| t.is_pinned && !t.is_pin_row && t.url.starts_with("https://github.com"))
                .expect("favorite tile created");
            assert!(fav.is_sleeping, "newly added favorite starts unloaded");
            assert!(
                fav.pin_home_url.as_deref().unwrap_or("").starts_with("https://github.com"),
                "pin_home_url recorded"
            );
            fav.id
        };

        // Activate favorite and navigate deeper
        app.select_tab(fav_id);
        {
            let mut g = app.inner.write().unwrap();
            if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == fav_id) {
                t.url = "https://github.com/BrextherFx/brexsearch".to_string();
            }
        }
        while rx.try_recv().is_ok() {}

        // Trigger file.closeTab (Ctrl+W) while browsing the active Favorite tab
        app.handle_webview_message(
            &json!({
                "type": "trigger_command",
                "commandId": "file.closeTab"
            })
            .to_string(),
            None,
        );

        let mut saw_close_webview = false;
        while let Ok(cmd) = rx.try_recv() {
            if matches!(cmd, HostCommand::CloseTabWebView { tab_id } if tab_id == fav_id) {
                saw_close_webview = true;
            }
        }
        assert!(saw_close_webview, "unloading favorite must close its webview");

        {
            let g = app.inner.read().unwrap();
            let fav = g
                .snapshot
                .tabs
                .iter()
                .find(|t| t.id == fav_id)
                .expect("favorite must remain pinned after closing active tab");
            assert!(fav.is_sleeping, "favorite should sleep when unloaded");
            assert!(
                fav.url.starts_with("https://github.com") && !fav.url.contains("BrextherFx"),
                "favorite URL should reset to pin_home_url, got {}",
                fav.url
            );
            assert_ne!(g.active_tab_id, Some(fav_id), "focus should switch off unloaded favorite");
        }

        // Explicitly removing favorite deletes it permanently
        app.handle_webview_message(
            &json!({
                "type": "close_tab",
                "tabId": fav_id.to_string()
            })
            .to_string(),
            None,
        );

        {
            let g = app.inner.read().unwrap();
            assert!(
                !g.snapshot.tabs.iter().any(|t| t.id == fav_id),
                "close_tab must permanently remove favorite tile"
            );
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn bughunter_group_lifecycle_and_utf8_hover_safety() {
        let (app, dir) = temp_app();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        app.attach_host(tx, Arc::new(|| {}));

        // Multi-byte UTF-8 hover link past 2048 bytes must never panic
        let big_emoji_href = "https://example.com/".to_string() + &"🚀".repeat(700);
        app.handle_page_webview_message(
            &json!({ "type": "hover_link", "href": big_emoji_href }).to_string(),
            Uuid::nil(),
        );
        assert!(app.inner.read().unwrap().hovered_link.chars().count() <= 2048);

        // Pin a tab, then group it -> must unpin & assign clean auto-numbered "Group 1"
        let tab_a = app.open_or_navigate_tab("https://example.org", true, false, false, None);
        app.handle_webview_message(&json!({ "type": "pin_tab", "tabId": tab_a.to_string() }).to_string(), None);
        app.handle_webview_message(
            &json!({
                "type": "create_group",
                "name": "New Group",
                "tabIds": [tab_a.to_string()]
            })
            .to_string(),
            None,
        );

        let gid1 = {
            let g = app.inner.read().unwrap();
            let grp = g.snapshot.tab_groups.iter().find(|gr| gr.name == "Group 1").expect("Group 1 created");
            let t = g.snapshot.tabs.iter().find(|t| t.id == tab_a).unwrap();
            assert!(!t.is_pinned && !t.is_pin_row, "grouped tab must unpin cleanly");
            assert_eq!(t.group_id, Some(grp.id));
            grp.id
        };

        // Rename group + nested subgroup + delete parent group recursively
        app.handle_webview_message(
            &json!({ "type": "rename_group", "groupId": gid1.to_string(), "name": "Research" }).to_string(),
            None,
        );
        assert_eq!(app.inner.read().unwrap().snapshot.tab_groups[0].name, "Research");

        let tab_child = app.open_or_navigate_tab("https://rust-lang.org", true, false, false, None);
        app.handle_webview_message(
            &json!({
                "type": "create_group",
                "name": "",
                "parentId": gid1.to_string(),
                "tabIds": [tab_child.to_string()]
            })
            .to_string(),
            None,
        );

        app.handle_webview_message(&json!({ "type": "delete_group", "groupId": gid1.to_string() }).to_string(), None);
        {
            let g = app.inner.read().unwrap();
            assert!(g.snapshot.tab_groups.is_empty(), "parent and child groups removed recursively");
            assert!(g.snapshot.tabs.iter().find(|t| t.id == tab_a).unwrap().group_id.is_none());
            assert!(g.snapshot.tabs.iter().find(|t| t.id == tab_child).unwrap().group_id.is_none());
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn windows_reader_mode_toggles_live_pages_and_syncs_state() {
        let (app, dir) = temp_app();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        app.attach_host(tx, Arc::new(|| {}));

        // On Home (non-web) tab -> triggers helpful toast instead of activating reader mode
        app.execute_command("view.reader");
        {
            let g = app.inner.read().unwrap();
            assert_eq!(
                g.transient_toast.as_deref(),
                Some("Open a web page or article to use Reader Mode.")
            );
            let active = g
                .active_tab_id
                .and_then(|id| g.snapshot.tabs.iter().find(|t| t.id == id));
            assert!(!active.map(|t| t.is_reader_mode).unwrap_or(true));
        }

        // On live web URL -> toggles is_reader_mode on, emits ExecuteTabScript(setReaderMode(true)), and accepts reader_state back
        let tab_id = app.open_or_navigate_tab("https://example.com/article", true, false, false, None);
        while rx.try_recv().is_ok() {}
        app.execute_command("view.reader");
        let mut saw_enable = false;
        while let Ok(cmd) = rx.try_recv() {
            if let HostCommand::ExecuteTabScript { tab_id: tid, script } = cmd {
                if tid == tab_id && script.contains("setReaderMode(true)") {
                    saw_enable = true;
                }
            }
        }
        assert!(saw_enable, "view.reader must execute setReaderMode(true)");
        assert!(
            app.inner
                .read()
                .unwrap()
                .snapshot
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .unwrap()
                .is_reader_mode
        );

        // Exiting reader mode from in-page Escape/Exit posts reader_state(false)
        app.handle_page_webview_message(
            &json!({ "type": "reader_state", "active": false }).to_string(),
            tab_id,
        );
        assert!(
            !app.inner
                .read()
                .unwrap()
                .snapshot
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .unwrap()
                .is_reader_mode
        );

        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn windows_document_routing_parsing_and_pdf_reader_toggle() {
        let (app, dir) = temp_app();
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        app.attach_host(tx, Arc::new(|| {}));

        // 1. Create real .csv and .pdf test files (including spaces in filename)
        let csv_path = dir.join("Q4 Budget Summary.csv");
        std::fs::write(&csv_path, "Department,Spend,Status\nEngineering,12400,Approved\nDesign,6100,Pending\n").unwrap();

        let pdf_path = dir.join("Sample Contract.pdf");
        let pdf_bytes = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n3 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R >> endobj\n4 0 obj << /Length 48 >> stream\nBT /F1 12 Tf 72 720 Td (Agreement Section One) Tj ET\nendstream endobj\nxref\n0 5\n%%EOF\n";
        std::fs::write(&pdf_path, pdf_bytes).unwrap();

        // 2. Navigating raw path with spaces routes .csv -> search://doc?path=... and .pdf -> file:///
        let csv_tab = app.open_or_navigate_tab(&csv_path.to_string_lossy(), true, false, false, None);
        {
            let g = app.inner.read().unwrap();
            let t = g.snapshot.tabs.iter().find(|x| x.id == csv_tab).unwrap();
            assert!(t.url.starts_with("search://doc?path="), "got {}", t.url);
            assert_eq!(t.internal_page, brex_core::models::InternalPageKind::Document);
            assert_eq!(t.title, "Q4 Budget Summary.csv");
        }

        // 3. load_document parses on worker and emits PushChromeJson(document_loaded) + populates AI text
        while rx.try_recv().is_ok() {}
        app.handle_webview_message(
            &json!({ "type": "load_document", "path": csv_path.to_string_lossy(), "tabId": csv_tab.to_string() }).to_string(),
            None,
        );
        let mut saw_doc = false;
        for _ in 0..40 {
            match tokio::time::timeout(std::time::Duration::from_millis(120), rx.recv()).await {
                Ok(Some(HostCommand::PushChromeJson(v))) if v.get("type").and_then(|x| x.as_str()) == Some("document_loaded") => {
                    assert_eq!(v["document"]["category"], "spreadsheet");
                    assert_eq!(v["document"]["sheets"][0]["totalRows"], 3);
                    assert!(v["excelFunctions"].as_array().map(|a| a.len()).unwrap_or(0) >= 75);
                    saw_doc = true;
                    break;
                }
                Ok(Some(_)) => continue,
                _ => break,
            }
        }
        assert!(saw_doc, "load_document must emit PushChromeJson(document_loaded)");
        assert!(app.inner.read().unwrap().ai_page_text.contains("Engineering"));

        // 3b. Interactive eval_excel_formula computes SUM against cached sheets
        while rx.try_recv().is_ok() {}
        app.handle_webview_message(
            &json!({
                "type": "eval_excel_formula",
                "path": csv_path.to_string_lossy(),
                "sheetIndex": 0,
                "row": 0,
                "col": 0,
                "formula": "=SUM(B2:B3)",
                "reqId": "fx-1"
            })
            .to_string(),
            None,
        );
        let mut saw_eval = false;
        while let Ok(cmd) = rx.try_recv() {
            if let HostCommand::PushChromeJson(v) = cmd {
                if v.get("type").and_then(|x| x.as_str()) == Some("excel_eval_result") {
                    assert_eq!(v["ok"], true);
                    assert_eq!(v["value"], "18500");
                    assert_eq!(v["reqId"], "fx-1");
                    saw_eval = true;
                    break;
                }
            }
        }
        assert!(saw_eval, "eval_excel_formula must emit excel_eval_result");

        // 4. Drag-and-drop base64 document staging via open_document_file
        app.handle_webview_message(
            &json!({
                "type": "open_document_file",
                "name": "Notes Drop.md",
                "base64": "IyBIZWxsbyBEb2MKCkhlbGxvIGZyb20gZHJvcC4=",
                "newTab": true
            }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            assert!(g.snapshot.tabs.iter().any(|t| t.title.contains("Notes Drop") && t.url.starts_with("search://doc?path=")));
        }

        // 5. PDF opens natively as file:// and toggles smoothly with view.reader -> search://doc?path=...pdf -> file://
        let pdf_tab = app.open_local_path(&pdf_path, true);
        let first_url = app.inner.read().unwrap().snapshot.tabs.iter().find(|t| t.id == pdf_tab).unwrap().url.clone();
        assert!(first_url.to_ascii_lowercase().starts_with("file://"));
        app.execute_command("view.reader");
        let reader_url = app.inner.read().unwrap().snapshot.tabs.iter().find(|t| t.id == pdf_tab).unwrap().url.clone();
        assert!(reader_url.starts_with("search://doc?path="));
        app.execute_command("view.reader");
        let back_url = app.inner.read().unwrap().snapshot.tabs.iter().find(|t| t.id == pdf_tab).unwrap().url.clone();
        assert!(back_url.to_ascii_lowercase().starts_with("file://"));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn docked_devtools_toggle_layout_popout_and_tab_cleanup() {
        let (app, dir) = temp_app();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        app.attach_host(tx, Arc::new(|| {}));
        let tab_id = app.open_or_navigate_tab("https://example.com", true, false, false, None);
        app.handle_webview_message(
            &json!({
                "type": "set_layout_geometry",
                "stage": { "x": 240, "y": 44, "width": 1200, "height": 800 },
                "panes": {},
                "cutouts": [],
                "modalOpen": false
            })
            .to_string(),
            None,
        );
        while rx.try_recv().is_ok() {}

        // 1. Toggle docked DevTools ON
        app.execute_command("view.inspector");
        let mut saw_open = false;
        let mut saw_layout_dt = false;
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                HostCommand::OpenDevTools {
                    tab_id: tid,
                    docked,
                    dock_rect,
                    ..
                } if tid == tab_id => {
                    assert!(docked);
                    if cfg!(feature = "cef-engine") {
                        assert!(dock_rect.is_some());
                    } else {
                        assert!(dock_rect.is_none());
                    }
                    saw_open = true;
                }
                HostCommand::UpdateLayout {
                    devtools: Some((dt_tid, dt_rect)),
                    ..
                } if dt_tid == tab_id => {
                    assert!(dt_rect.width >= 260 && dt_rect.height >= 200);
                    saw_layout_dt = true;
                }
                _ => {}
            }
        }
        assert!(saw_open);
        if cfg!(feature = "cef-engine") {
            assert!(saw_layout_dt);
            assert!(app.inner.read().unwrap().devtools_tabs.contains(&tab_id));
            let state_json = app.compute_state_json();
            let dt_list = state_json["devtoolsTabs"].as_array().unwrap();
            assert!(dt_list.iter().any(|v| v.as_str() == Some(&tab_id.to_string())));

            // 2. Measured devtools DOM slot updates devtools_rect
            app.handle_webview_message(
                &json!({
                    "type": "set_layout_geometry",
                    "stage": { "x": 240, "y": 44, "width": 740, "height": 800 },
                    "panes": {},
                    "devtools": {
                        "tabId": tab_id.to_string(),
                        "rect": { "x": 988, "y": 72, "width": 452, "height": 772 }
                    },
                    "cutouts": [],
                    "modalOpen": false
                })
                .to_string(),
                None,
            );
            assert_eq!(
                app.inner.read().unwrap().devtools_rect.map(|(id, r)| (id, r.width)),
                Some((tab_id, 452))
            );

            // 3. Pop out updates devtoolsDocked=false, clears devtools_tabs, closes & reopens undocked
            app.handle_webview_message(
                &json!({
                    "type": "set_devtools_docked",
                    "docked": false,
                    "tabId": tab_id.to_string()
                })
                .to_string(),
                None,
            );
            assert!(!app.inner.read().unwrap().settings.devtools_docked);
            assert!(!app.inner.read().unwrap().devtools_tabs.contains(&tab_id));
            let mut saw_close = false;
            let mut saw_reopen_popup = false;
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    HostCommand::CloseDevTools { tab_id: tid } if tid == tab_id => {
                        saw_close = true;
                    }
                    HostCommand::OpenDevTools {
                        tab_id: tid,
                        docked: false,
                        dock_rect: None,
                        ..
                    } if tid == tab_id => {
                        saw_reopen_popup = true;
                    }
                    _ => {}
                }
            }
            assert!(saw_close && saw_reopen_popup);

            // 4. Re-dock and verify close_tab cleans up devtools_tabs
            app.handle_webview_message(
                &json!({
                    "type": "set_devtools_docked",
                    "docked": true,
                    "tabId": tab_id.to_string()
                })
                .to_string(),
                None,
            );
            assert!(app.inner.read().unwrap().devtools_tabs.contains(&tab_id));
            app.close_tab(tab_id);
            assert!(!app.inner.read().unwrap().devtools_tabs.contains(&tab_id));
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn download_cancel_pause_resume_and_remove_emit_host_commands() {
        use brex_core::models::{DownloadControlAction, DownloadEntry, DownloadState};

        let (app, dir) = temp_app();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        app.attach_host(tx, Arc::new(|| {}));
        while rx.try_recv().is_ok() {}

        let dl_active = Uuid::new_v4();
        let dl_paused_other = Uuid::new_v4();
        let dl_done = Uuid::new_v4();
        {
            let mut g = app.inner.write().unwrap();
            g.snapshot.downloads = vec![
                DownloadEntry {
                    id: dl_active,
                    file_name: "large-iso.bin".into(),
                    source_url: "https://example.com/large-iso.bin".into(),
                    destination_path: dir.join("large-iso.bin").to_string_lossy().into_owned(),
                    completed_bytes: 1024,
                    total_bytes: 8192,
                    state: DownloadState::Downloading,
                    error_description: None,
                    started_utc: Utc::now(),
                    is_screenshot: false,
                },
                DownloadEntry {
                    id: dl_paused_other,
                    file_name: "other-paused.zip".into(),
                    source_url: "https://example.com/other-paused.zip".into(),
                    destination_path: dir.join("other-paused.zip").to_string_lossy().into_owned(),
                    completed_bytes: 512,
                    total_bytes: 4096,
                    state: DownloadState::Paused,
                    error_description: None,
                    started_utc: Utc::now(),
                    is_screenshot: false,
                },
                DownloadEntry {
                    id: dl_done,
                    file_name: "finished.pdf".into(),
                    source_url: "https://example.com/finished.pdf".into(),
                    destination_path: dir.join("finished.pdf").to_string_lossy().into_owned(),
                    completed_bytes: 2048,
                    total_bytes: 2048,
                    state: DownloadState::Completed,
                    error_description: None,
                    started_utc: Utc::now(),
                    is_screenshot: false,
                },
            ];
        }

        // 1. Pause active download
        app.handle_webview_message(
            &json!({ "type": "download_pause", "id": dl_active.to_string() }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            let entry = g.snapshot.downloads.iter().find(|d| d.id == dl_active).unwrap();
            assert_eq!(entry.state, DownloadState::Paused);
        }
        let mut saw_pause = false;
        while let Ok(cmd) = rx.try_recv() {
            if matches!(
                cmd,
                HostCommand::ControlDownload {
                    download_id,
                    action: DownloadControlAction::Pause
                } if download_id == dl_active
            ) {
                saw_pause = true;
            }
        }
        assert!(saw_pause, "expected ControlDownload(Pause)");

        // 2. Resume download
        app.handle_webview_message(
            &json!({ "type": "download_resume", "id": dl_active.to_string() }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            let entry = g.snapshot.downloads.iter().find(|d| d.id == dl_active).unwrap();
            assert_eq!(entry.state, DownloadState::Resuming);
        }
        let mut saw_resume = false;
        while let Ok(cmd) = rx.try_recv() {
            if matches!(
                cmd,
                HostCommand::ControlDownload {
                    download_id,
                    action: DownloadControlAction::Resume
                } if download_id == dl_active
            ) {
                saw_resume = true;
            }
        }
        assert!(saw_resume, "expected ControlDownload(Resume)");

        // 3. Cancel active/resuming download
        app.handle_webview_message(
            &json!({ "type": "download_cancel", "id": dl_active.to_string() }).to_string(),
            None,
        );
        {
            let g = app.inner.read().unwrap();
            let entry = g.snapshot.downloads.iter().find(|d| d.id == dl_active).unwrap();
            assert_eq!(entry.state, DownloadState::Cancelled);
        }
        let mut saw_cancel = false;
        while let Ok(cmd) = rx.try_recv() {
            if matches!(
                cmd,
                HostCommand::ControlDownload {
                    download_id,
                    action: DownloadControlAction::Cancel
                } if download_id == dl_active
            ) {
                saw_cancel = true;
            }
        }
        assert!(saw_cancel, "expected ControlDownload(Cancel)");

        // 4. Clear finished removes Completed & Cancelled but keeps Paused/Downloading
        app.handle_webview_message(&json!({ "type": "download_clear" }).to_string(), None);
        {
            let g = app.inner.read().unwrap();
            let ids: Vec<Uuid> = g.snapshot.downloads.iter().map(|d| d.id).collect();
            assert_eq!(ids, vec![dl_paused_other]);
        }

        // 5. Remove deletes the remaining download row
        app.handle_webview_message(
            &json!({ "type": "download_remove", "id": dl_paused_other.to_string() }).to_string(),
            None,
        );
        assert!(app.inner.read().unwrap().snapshot.downloads.is_empty());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn performance_profile_and_media_state_coalescing() {
        use brex_core::models::PerformanceProfile;

        let (app, dir) = temp_app();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        app.attach_host(tx, Arc::new(|| {}));
        while rx.try_recv().is_ok() {}

        app.handle_webview_message(
            &json!({
                "type": "update_settings",
                "patch": { "performanceProfile": "lowMemory" }
            })
            .to_string(),
            None,
        );
        assert_eq!(
            app.inner.read().unwrap().settings.performance_profile,
            PerformanceProfile::LowMemory
        );
        let state = app.compute_state_json();
        assert_eq!(state["settings"]["performanceProfile"], "lowMemory");

        // Opening tab triggers debounced snapshot persistence, flushed cleanly via persist_all()
        let tid = app.open_or_navigate_tab("https://example.org", true, false, false, None);
        app.persist_all();
        while rx.try_recv().is_ok() {}

        // First media_state change -> SyncChromeUi emitted; duplicate unchanged media_state -> 0 SyncChromeUi
        app.handle_page_webview_message(
            &json!({ "type": "media_state", "playing": true }).to_string(),
            tid,
        );
        let mut sync_count_1 = 0;
        while let Ok(cmd) = rx.try_recv() {
            if matches!(cmd, HostCommand::SyncChromeUi) {
                sync_count_1 += 1;
            }
        }
        assert_eq!(sync_count_1, 1);

        app.handle_page_webview_message(
            &json!({ "type": "media_state", "playing": true }).to_string(),
            tid,
        );
        let mut sync_count_2 = 0;
        while let Ok(cmd) = rx.try_recv() {
            if matches!(cmd, HostCommand::SyncChromeUi) {
                sync_count_2 += 1;
            }
        }
        assert_eq!(sync_count_2, 0, "duplicate media_state must not spam SyncChromeUi");

        let reloaded = ProfileDataManager::new(Some(dir.clone()));
        assert_eq!(
            reloaded.load_settings().performance_profile,
            PerformanceProfile::LowMemory
        );
        let prof_id = app.inner.read().unwrap().active_profile_id;
        let reloaded_snap = reloaded.load_profile_snapshot(prof_id);
        assert!(reloaded_snap.tabs.iter().any(|t| t.url == "https://example.org/"));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn password_https_guard_reveal_toggle_and_cloud_sync_bridge() {
        let (app, dir) = temp_app();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        app.attach_host(tx, Arc::new(|| {}));

        // 1. Plain HTTP remote tab must NOT save credentials
        let http_tab = app.open_or_navigate_tab("http://insecure.example/login", true, false, false, None);
        app.inner.write().unwrap().snapshot.tabs.iter_mut().find(|t| t.id == http_tab).unwrap().url =
            "http://insecure.example/login".to_string();
        app.handle_page_webview_message(
            &json!({ "type": "credentials_submit", "host": "insecure.example", "username": "bob", "password": "pw1" }).to_string(),
            http_tab,
        );
        assert!(app.vault.get_all_credentials().is_empty());

        // 2. Private HTTPS tab must NOT save credentials
        let priv_tab = app.open_or_navigate_tab("https://bank.example/login", true, true, false, None);
        app.handle_page_webview_message(
            &json!({ "type": "credentials_submit", "host": "bank.example", "username": "bob", "password": "pw1" }).to_string(),
            priv_tab,
        );
        assert!(app.vault.get_all_credentials().is_empty());

        // 3. Non-private HTTPS tab saves cleanly, and reveal_credential toggles on -> off
        let sec_tab = app.open_or_navigate_tab("https://bank.example/login", true, false, false, None);
        app.handle_page_webview_message(
            &json!({ "type": "credentials_submit", "host": "bank.example", "username": "alice", "password": "strong-pw-99" }).to_string(),
            sec_tab,
        );
        let creds = app.vault.get_all_credentials();
        assert_eq!(creds.len(), 1);
        let cred_id = creds[0].id;

        {
            let mut g = app.inner.write().unwrap();
            g.settings.ask_windows_hello_before_filling = false;
        }
        app.handle_webview_message(
            &json!({ "type": "reveal_credential", "id": cred_id.to_string() }).to_string(),
            None,
        );
        assert_eq!(
            app.inner.read().unwrap().revealed_credentials.get(&cred_id).map(String::as_str),
            Some("strong-pw-99")
        );
        app.handle_webview_message(
            &json!({ "type": "reveal_credential", "id": cred_id.to_string() }).to_string(),
            None,
        );
        assert!(app.inner.read().unwrap().revealed_credentials.is_empty());

        // 4. Local sync context captures Member ID + Credentials + Spaces cleanly
        app.handle_webview_message(
            &json!({
                "type": "update_settings",
                "patch": { "memberFirstName": "Alice", "cloudSyncEndpoint": "https://sync.example.com" }
            })
            .to_string(),
            None,
        );
        let ctx = app.capture_local_sync_context();
        assert_eq!(ctx.settings.member_first_name, "Alice");
        assert_eq!(ctx.credentials.len(), 1);
        let cloud_json = app.compute_state_json()["cloudSync"].clone();
        assert_eq!(cloud_json["configured"], true);
        assert_eq!(cloud_json["hasCustomEndpoint"], true);
        assert_eq!(cloud_json["hasSecurityQuestions"], false);

        // 5. Deleting a credential records a sync tombstone cleanly
        app.handle_webview_message(
            &json!({ "type": "delete_credential", "id": cred_id.to_string() }).to_string(),
            None,
        );
        let ts = app.vault.get_tombstones();
        assert!(ts.iter().any(|t| t.kind == "cred" && t.key == "bank.example|alice"));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn screenshot_clip_and_media_detection_sanitize_inputs() {
        let (app, dir) = temp_app();

        assert!(super::messages::parse_screenshot_region_clip(&json!({
            "x": 10.0,
            "y": 20.0,
            "width": 2.0,
            "height": 40.0
        }))
        .is_none());
        assert!(super::messages::parse_screenshot_region_clip(&json!({
            "x": f64::NAN,
            "y": 0.0,
            "width": 100.0,
            "height": 100.0
        }))
        .is_none());
        let valid_clip = super::messages::parse_screenshot_region_clip(&json!({
            "x": -5.0,
            "y": 15.0,
            "width": 300.0,
            "height": 180.0,
            "dpr": 1.5
        }))
        .expect("valid clip");
        assert_eq!(valid_clip.x, 0.0);
        assert_eq!(valid_clip.width, 300.0);
        assert_eq!(valid_clip.scale, 1.5);

        let tid = app.open_or_navigate_tab("https://media.example/watch", true, false, false, None);
        app.handle_page_webview_message(
            &json!({
                "type": "media_detected",
                "items": [
                    { "url": "javascript:alert(1)", "kind": "video" },
                    { "url": "https://cdn.media.example/clip.mp4", "kind": "video", "ext": "MP4", "title": "Demo Clip", "resolution": "1920x1080" },
                    { "url": "https://cdn.media.example/clip.mp4", "kind": "video", "ext": "MP4" },
                    { "url": "https://cdn.media.example/poster.webp", "kind": "image", "ext": "WEBP" }
                ]
            })
            .to_string(),
            tid,
        );
        let state = app.compute_state_json();
        let media = state["detectedMedia"].as_array().expect("detectedMedia");
        assert_eq!(media.len(), 2);
        assert_eq!(media[0]["url"], "https://cdn.media.example/clip.mp4");
        assert_eq!(
            super::messages::derive_media_filename("https://cdn.media.example/clip.mp4?token=1", Some("My Clip v1.0.52")),
            "clip.mp4"
        );

        app.close_tab(tid);
        assert!(!app.inner.read().unwrap().tab_detected_media.contains_key(&tid));
        let _ = std::fs::remove_dir_all(dir);
    }


