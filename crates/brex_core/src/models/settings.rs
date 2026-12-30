use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    AiProviderKind, AppearanceLook, DownloadsOpening, FastPagesMode, FloatOwn, FloatStyle,
    GlassStyle, GlyphKind, GradientPresetKind, HomeThemeKind, NewTabPlace, PeekClick,
    PerformanceProfile, ProxySettingsValue, SearchEngineKind, SidebarPosition, SleepPace,
    SpaceRoute, StickerPackKind, TabLife, TabsLayout, WebmailProvider,
};

fn default_downloads_folder() -> String {
    #[cfg(windows)]
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile)
            .join("Downloads")
            .to_string_lossy()
            .into_owned();
    }
    #[cfg(not(windows))]
    {
        if let Ok(xdg) = std::env::var("XDG_DOWNLOAD_DIR") {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Downloads")
                .to_string_lossy()
                .into_owned();
        }
    }
    "Downloads".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    // General & Onboarding
    pub welcomed: bool,
    pub webmail: WebmailProvider,
    pub confirm_before_quitting: bool,
    pub downloads_folder: String,
    pub ask_where_to_save: bool,
    pub always_show_downloads_button: bool,
    pub show_screenshots_in_downloads: bool,
    pub downloads_opening: DownloadsOpening,
    pub folder_sync_enabled: bool,
    pub folder_sync_path: Option<String>,
    pub updates_auto_install: bool,
    pub show_update_ready: bool,
    pub update_hidden_build: Option<String>,

    // Appearance
    pub look: AppearanceLook,
    pub darken_light_pages: bool,
    pub darken_paused: bool,
    pub inspector_chrome_colors: bool,
    pub inspector_dark: bool,
    pub tabs_layout: TabsLayout,
    pub sidebar_position: SidebarPosition,
    pub sidebar_width: f64,
    pub sidebar_hides_until_edge: bool,
    pub slide_column: bool,
    pub fold_to_icons_only: bool,
    pub narrow_sidebar_to_icons: bool,
    pub page_as_card: bool,
    pub keep_card_in_full_screen: bool,
    pub navigation_on_left: bool,
    pub compact_tab_strip: bool,
    pub always_show_address_bar: bool,
    pub address_bar_width_medium: bool,
    pub fade_scrollbars: bool,
    pub glass_enabled: bool,
    pub glass_style: GlassStyle,
    pub glass_clear: f64,
    pub glass_grain: f64,
    pub split_opens_search: bool,
    pub new_tab_opens_omnibox: bool,
    pub sidebar_footer_home_bookmarks: bool,
    pub liquid_glass_tab: bool,
    pub roomy_tabs: bool,
    pub buttons_at_top: bool,
    pub hide_back_button: bool,
    pub hide_forward_button: bool,
    pub hide_reload_button: bool,
    pub hide_fold_button: bool,
    pub hide_extensions_button: bool,
    pub hide_bookmarks_button: bool,
    pub hide_profile_button: bool,
    pub show_sidebar_player: bool,
    pub tab_glyph: GlyphKind,
    pub high_contrast_tab_text: bool,
    pub show_reading_progress: bool,
    pub show_pin_unread_counts: bool,
    pub tabs_give_on_press: bool,
    pub show_bookmarks_bar: bool,
    pub bookmarks_in_sidebar: bool,
    pub bookmarks_icons_only: bool,
    pub bookmarks_new_tab_only: bool,
    pub save_power_in_low_power_mode: bool,
    pub animate_downloads: bool,
    pub reduce_animations: bool,

    // Themes (New Tab)
    pub home_theme: HomeThemeKind,
    pub home_sticker_pack: StickerPackKind,
    pub home_gradient_preset: GradientPresetKind,
    pub home_solid_hex: String,
    pub home_gradient_hex_a: String,
    pub home_gradient_hex_b: String,
    pub home_gradient_angle: f64,
    pub home_intensity: f64,
    pub home_density: f64,
    pub home_scale: f64,
    pub home_daily_shuffle: bool,
    pub home_custom_image_path: Option<String>,

    // Tabs
    pub new_tab_place: NewTabPlace,
    pub front_links_beside_page: bool,
    pub leave_new_tab_after_last: bool,
    pub keep_window_after_last_tab: bool,
    pub close_goes_back_to_previous: bool,
    pub undo_reopens_closed_tab: bool,
    pub switcher_behind_first: bool,
    pub switcher_leaves_out_pins: bool,
    pub load_background_tabs_lazily: bool,
    pub open_sized_popups_in_small_windows: bool,
    pub sleep_idle_tabs: bool,
    pub sleep_pace: SleepPace,
    pub performance_profile: PerformanceProfile,
    pub dim_sleeping_tabs: bool,
    pub auto_close_tabs_after: TabLife,
    pub show_tab_shortcut_numbers: bool,
    pub show_address_on_active_tab: bool,
    pub click_active_tab_address_only: bool,
    pub click_active_tab_keeps_name: bool,
    pub double_click_to_rename: bool,
    pub same_tabs_in_every_window: bool,
    pub show_home_bookmarks_grid: bool,
    pub show_home_site_tiles: bool,
    pub start_with_fresh_window: bool,
    pub keep_awake_sites: Vec<String>,

    // Browsing
    pub search_engine: SearchEngineKind,
    pub custom_search_template: String,
    pub custom_suggest_template: String,
    pub shift_search_engine: Option<SearchEngineKind>,
    pub shift_custom_search_template: String,
    pub engine_suggests: bool,
    pub return_takes_top_suggestion: bool,
    pub search_sites_with_tab: bool,
    pub open_external_links_in_small_window: bool,
    pub go_to_existing_tab_on_external_link: bool,
    pub read_site_markdown: bool,
    pub reader_follows_window_look: bool,
    pub floating_video_style: FloatStyle,
    pub auto_float_video: FloatOwn,
    pub minimize_floating_video: bool,
    pub meet_picture_in_picture: bool,
    pub videos_wait_for_click: bool,
    pub space_and_arrows_control_videos: bool,
    pub press_esc_twice_for_full_screen: bool,
    pub default_page_zoom: f64,
    pub copy_captures_only: bool,
    pub move_and_resize_with_hide_elements: bool,
    pub enable_site_styles: bool,
    pub high_refresh_pages: FastPagesMode,
    pub translate_target_language: String,
    pub always_translate_languages: Vec<String>,

    // Spaces & Pins
    pub spaces_enabled: bool,
    pub command_numbers_switch_spaces: bool,
    pub one_button_per_space: bool,
    pub profiles_in_one_window: bool,
    pub send_links_to_space_enabled: bool,
    pub space_link_routes: Vec<SpaceRoute>,
    pub default_space_for_other_links: Option<Uuid>,
    pub ask_which_space_for_links: bool,
    pub pins_keep_their_site: bool,
    pub pins_as_rows: bool,
    pub preview_pins_on_hover: bool,
    pub folders_in_pinned_rows: bool,
    pub command_click_pin_opens_new_tab: bool,
    pub links_from_pinned_open_new_tab: bool,

    // Passwords & Autofill
    pub offer_to_save_passwords: bool,
    pub fill_sign_ins: bool,
    pub ask_windows_hello_before_filling: bool,
    pub passkeys_enabled: bool,
    pub fill_contact_details: bool,
    pub never_save_password_sites: Vec<String>,

    // Privacy
    pub shield_enabled: bool,
    pub shield_disabled_hosts: Vec<String>,
    pub dusk_disabled_hosts: Vec<String>,
    pub no_float_video_hosts: Vec<String>,
    pub autoplay_allowed_hosts: Vec<String>,
    pub allowed_popup_sites: Vec<String>,
    pub prevent_cross_site_tracking: bool,
    pub remove_click_trackers: bool,
    pub send_global_privacy_control: bool,
    pub try_https_first: bool,
    pub allow_sites_to_ask_notifications: bool,
    pub history_retention_days: u32,
    pub proxy: ProxySettingsValue,

    // AI
    pub ai_enabled: bool,
    pub ai_provider: AiProviderKind,
    pub ai_selected_models: HashMap<String, String>,
    pub local_ai_server_url: String,
    pub local_ai_model_path: Option<String>,

    // Side Panel
    pub show_side_panel: bool,
    pub side_panel_width: f64,
    pub side_panel_current_url: Option<String>,

    // Keyboard & Mouse
    pub floating_new_tab_field: bool,
    pub field_centered_on_window: bool,
    pub field_hides_page: bool,
    pub global_launcher_enabled: bool,
    pub global_launcher_opens_small_window: bool,
    pub global_launcher_shortcut: String,
    pub backspace_goes_back: bool,
    pub middle_click_auto_scroll: bool,
    pub smooth_mouse_wheel: bool,
    pub peek_links: bool,
    pub peek_click_gesture: PeekClick,
    pub peek_stays_with_tab: bool,
    pub alt_click_opens_split: bool,
    pub split_controls_on_hover: bool,
    pub swipe_back_closes_link_tab: bool,
    pub show_hovered_link_bubble: bool,

    // Developer & System MCP / Remote Debugging
    pub developer_mode_local_sites: bool,
    pub developer_mode_hosts: Vec<String>,
    pub cache_disabled_hosts: Vec<String>,
    pub coding_agents_enabled: bool,
    pub test_bench_enabled: bool,
    pub opt_in_email_status: Option<String>,
    pub devtools_docked: bool,
    pub devtools_width: f64,
    pub mcp_server_enabled: bool,
    pub mcp_port: u16,
    pub mcp_require_auth: bool,
    pub mcp_auth_token: String,
    pub remote_debugging_enabled: bool,
    pub remote_debugging_port: u16,

    // Member ID & Onboarding Persona
    pub member_first_name: String,
    pub member_age: String,
    pub member_role: String,
    pub member_id_number: String,

    // Security Hardening & E2EE Cloud Sync
    pub clipboard_auto_clear_secs: u32,
    pub block_mixed_content: bool,
    pub cloud_sync_enabled: bool,
    pub cloud_sync_endpoint: String,
    pub cloud_sync_auto: bool,
    pub cloud_sync_profile: bool,
    pub cloud_sync_passwords: bool,
    pub cloud_sync_spaces_bookmarks: bool,
    pub cloud_sync_history_rules: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            welcomed: false,
            webmail: WebmailProvider::None,
            confirm_before_quitting: true,
            downloads_folder: default_downloads_folder(),
            ask_where_to_save: false,
            always_show_downloads_button: false,
            show_screenshots_in_downloads: false,
            downloads_opening: DownloadsOpening::Popover,
            folder_sync_enabled: false,
            folder_sync_path: None,
            updates_auto_install: true,
            show_update_ready: true,
            update_hidden_build: None,

            look: AppearanceLook::System,
            darken_light_pages: false,
            darken_paused: false,
            inspector_chrome_colors: false,
            inspector_dark: false,
            tabs_layout: TabsLayout::Left,
            sidebar_position: SidebarPosition::Left,
            sidebar_width: 232.0,
            sidebar_hides_until_edge: false,
            slide_column: true,
            fold_to_icons_only: false,
            narrow_sidebar_to_icons: true,
            page_as_card: true,
            keep_card_in_full_screen: false,
            navigation_on_left: true,
            compact_tab_strip: false,
            always_show_address_bar: false,
            address_bar_width_medium: true,
            fade_scrollbars: true,
            glass_enabled: true,
            glass_style: GlassStyle::Frosted,
            glass_clear: 0.22,
            glass_grain: 0.06,
            liquid_glass_tab: true,
            roomy_tabs: false,
            buttons_at_top: false,
            hide_back_button: false,
            hide_forward_button: false,
            hide_reload_button: false,
            hide_fold_button: false,
            hide_extensions_button: false,
            hide_bookmarks_button: false,
            hide_profile_button: false,
            show_sidebar_player: true,
            tab_glyph: GlyphKind::Icons,
            high_contrast_tab_text: false,
            show_reading_progress: false,
            show_pin_unread_counts: true,
            tabs_give_on_press: true,
            show_bookmarks_bar: false,
            bookmarks_in_sidebar: false,
            bookmarks_icons_only: false,
            bookmarks_new_tab_only: false,
            save_power_in_low_power_mode: true,
            animate_downloads: false,
            reduce_animations: false,

            home_theme: HomeThemeKind::OrbitalEclipse,
            home_sticker_pack: StickerPackKind::Space,
            home_gradient_preset: GradientPresetKind::Dusk,
            home_solid_hex: "#1E293B".to_string(),
            home_gradient_hex_a: "#0F172A".to_string(),
            home_gradient_hex_b: "#334155".to_string(),
            home_gradient_angle: 135.0,
            home_intensity: 0.65,
            home_density: 0.5,
            home_scale: 1.0,
            home_daily_shuffle: false,
            home_custom_image_path: None,

            new_tab_place: NewTabPlace::End,
            front_links_beside_page: true,
            leave_new_tab_after_last: true,
            keep_window_after_last_tab: false,
            close_goes_back_to_previous: true,
            undo_reopens_closed_tab: true,
            switcher_behind_first: false,
            switcher_leaves_out_pins: false,
            load_background_tabs_lazily: true,
            open_sized_popups_in_small_windows: true,
            sleep_idle_tabs: true,
            sleep_pace: SleepPace::Normal,
            performance_profile: PerformanceProfile::Balanced,
            dim_sleeping_tabs: true,
            auto_close_tabs_after: TabLife::Never,
            show_tab_shortcut_numbers: true,
            show_address_on_active_tab: false,
            click_active_tab_address_only: false,
            click_active_tab_keeps_name: false,
            double_click_to_rename: false,
            same_tabs_in_every_window: false,
            show_home_bookmarks_grid: false,
            show_home_site_tiles: true,
            start_with_fresh_window: false,
            keep_awake_sites: Vec::new(),

            search_engine: SearchEngineKind::Google,
            custom_search_template: String::new(),
            custom_suggest_template: String::new(),
            shift_search_engine: None,
            shift_custom_search_template: String::new(),
            engine_suggests: false,
            return_takes_top_suggestion: false,
            search_sites_with_tab: true,
            open_external_links_in_small_window: true,
            go_to_existing_tab_on_external_link: true,
            read_site_markdown: true,
            reader_follows_window_look: true,
            floating_video_style: FloatStyle::Search,
            auto_float_video: FloatOwn::Never,
            minimize_floating_video: true,
            meet_picture_in_picture: true,
            videos_wait_for_click: false,
            space_and_arrows_control_videos: true,
            press_esc_twice_for_full_screen: false,
            default_page_zoom: 1.0,
            copy_captures_only: false,
            move_and_resize_with_hide_elements: false,
            enable_site_styles: true,
            high_refresh_pages: FastPagesMode::OnPower,
            translate_target_language: "en".to_string(),
            always_translate_languages: Vec::new(),

            spaces_enabled: false,
            command_numbers_switch_spaces: false,
            one_button_per_space: false,
            profiles_in_one_window: false,
            send_links_to_space_enabled: false,
            space_link_routes: Vec::new(),
            default_space_for_other_links: None,
            ask_which_space_for_links: false,
            pins_keep_their_site: true,
            pins_as_rows: false,
            preview_pins_on_hover: true,
            folders_in_pinned_rows: false,
            command_click_pin_opens_new_tab: false,
            links_from_pinned_open_new_tab: false,

            offer_to_save_passwords: true,
            fill_sign_ins: true,
            ask_windows_hello_before_filling: false,
            passkeys_enabled: true,
            fill_contact_details: false,
            never_save_password_sites: Vec::new(),

            shield_enabled: true,
            shield_disabled_hosts: Vec::new(),
            dusk_disabled_hosts: Vec::new(),
            no_float_video_hosts: Vec::new(),
            autoplay_allowed_hosts: Vec::new(),
            allowed_popup_sites: Vec::new(),
            prevent_cross_site_tracking: true,
            remove_click_trackers: true,
            send_global_privacy_control: true,
            try_https_first: true,
            allow_sites_to_ask_notifications: true,
            history_retention_days: 365,
            proxy: ProxySettingsValue::default(),

            ai_enabled: true,
            ai_provider: AiProviderKind::Local,
            ai_selected_models: HashMap::new(),
            local_ai_server_url: "http://127.0.0.1:8090/v1/".to_string(),
            local_ai_model_path: None,

            show_side_panel: false,
            side_panel_width: 360.0,
            side_panel_current_url: None,

            floating_new_tab_field: true,
            field_centered_on_window: false,
            field_hides_page: false,
            global_launcher_enabled: false,
            global_launcher_opens_small_window: false,
            global_launcher_shortcut: "Ctrl+Shift+Space".to_string(),
            backspace_goes_back: false,
            middle_click_auto_scroll: true,
            smooth_mouse_wheel: true,
            peek_links: true,
            peek_click_gesture: PeekClick::Shift,
            peek_stays_with_tab: true,
            alt_click_opens_split: true,
            split_controls_on_hover: true,
            swipe_back_closes_link_tab: true,
            show_hovered_link_bubble: true,

            developer_mode_local_sites: false,
            developer_mode_hosts: Vec::new(),
            cache_disabled_hosts: Vec::new(),
            coding_agents_enabled: false,
            test_bench_enabled: false,
            opt_in_email_status: None,
            devtools_docked: true,
            devtools_width: 460.0,
            mcp_server_enabled: false,
            mcp_port: 9229,
            mcp_require_auth: true,
            mcp_auth_token: String::new(),
            remote_debugging_enabled: false,
            remote_debugging_port: 9222,
            member_first_name: String::new(),
            member_age: String::new(),
            member_role: String::new(),
            member_id_number: "020037".to_string(),
            clipboard_auto_clear_secs: 30,
            block_mixed_content: true,
            cloud_sync_enabled: false,
            cloud_sync_endpoint: String::new(),
            cloud_sync_auto: true,
            cloud_sync_profile: true,
            cloud_sync_passwords: true,
            cloud_sync_spaces_bookmarks: true,
            cloud_sync_history_rules: true,
            split_opens_search: true,
            new_tab_opens_omnibox: false,
            sidebar_footer_home_bookmarks: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArcSetupSnapshot {
    pub tabs_layout: TabsLayout,
    pub sidebar_position: SidebarPosition,
    pub spaces_enabled: bool,
    pub pins_as_rows: bool,
    pub folders_in_pinned_rows: bool,
    pub pins_keep_their_site: bool,
    pub floating_new_tab_field: bool,
    pub auto_float_video: FloatOwn,
    pub auto_close_tabs_after: TabLife,
    pub swipe_back_closes_link_tab: bool,
    pub peek_links: bool,
    pub keep_window_after_last_tab: bool,
    pub command_numbers_switch_spaces: bool,
    pub command_click_pin_opens_new_tab: bool,
    pub field_centered_on_window: bool,
}

impl AppSettings {
    pub fn apply_arc_setup_preset(&mut self) -> ArcSetupSnapshot {
        let snap = ArcSetupSnapshot {
            tabs_layout: self.tabs_layout,
            sidebar_position: self.sidebar_position,
            spaces_enabled: self.spaces_enabled,
            pins_as_rows: self.pins_as_rows,
            folders_in_pinned_rows: self.folders_in_pinned_rows,
            pins_keep_their_site: self.pins_keep_their_site,
            floating_new_tab_field: self.floating_new_tab_field,
            auto_float_video: self.auto_float_video,
            auto_close_tabs_after: self.auto_close_tabs_after,
            swipe_back_closes_link_tab: self.swipe_back_closes_link_tab,
            peek_links: self.peek_links,
            keep_window_after_last_tab: self.keep_window_after_last_tab,
            command_numbers_switch_spaces: self.command_numbers_switch_spaces,
            command_click_pin_opens_new_tab: self.command_click_pin_opens_new_tab,
            field_centered_on_window: self.field_centered_on_window,
        };

        self.tabs_layout = TabsLayout::Left;
        self.sidebar_position = SidebarPosition::Left;
        self.spaces_enabled = true;
        self.pins_as_rows = true;
        self.folders_in_pinned_rows = true;
        self.pins_keep_their_site = true;
        self.floating_new_tab_field = true;
        self.auto_float_video = FloatOwn::TabsOrApps;
        self.auto_close_tabs_after = TabLife::HalfDay;
        self.swipe_back_closes_link_tab = true;
        self.peek_links = true;
        self.keep_window_after_last_tab = true;
        self.command_numbers_switch_spaces = true;
        self.command_click_pin_opens_new_tab = true;
        self.field_centered_on_window = true;
        snap
    }

    pub fn restore_arc_setup_snapshot(&mut self, snap: &ArcSetupSnapshot) {
        self.tabs_layout = snap.tabs_layout;
        self.sidebar_position = snap.sidebar_position;
        self.spaces_enabled = snap.spaces_enabled;
        self.pins_as_rows = snap.pins_as_rows;
        self.folders_in_pinned_rows = snap.folders_in_pinned_rows;
        self.pins_keep_their_site = snap.pins_keep_their_site;
        self.floating_new_tab_field = snap.floating_new_tab_field;
        self.auto_float_video = snap.auto_float_video;
        self.auto_close_tabs_after = snap.auto_close_tabs_after;
        self.swipe_back_closes_link_tab = snap.swipe_back_closes_link_tab;
        self.peek_links = snap.peek_links;
        self.keep_window_after_last_tab = snap.keep_window_after_last_tab;
        self.command_numbers_switch_spaces = snap.command_numbers_switch_spaces;
        self.command_click_pin_opens_new_tab = snap.command_click_pin_opens_new_tab;
        self.field_centered_on_window = snap.field_centered_on_window;
    }
}
