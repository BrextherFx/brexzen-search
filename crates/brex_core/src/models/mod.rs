use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub mod settings;
pub use settings::{AppSettings, ArcSetupSnapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum AppearanceLook {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum GlassStyle {
    #[default]
    Frosted,
    Liquid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TabsLayout {
    #[default]
    Left,
    Right,
    Top,
    Icons,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SidebarPosition {
    #[default]
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum GlyphKind {
    #[default]
    Icons,
    Letters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum NewTabPlace {
    AfterCurrent,
    Top,
    #[default]
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TabLife {
    #[default]
    Never,
    HalfDay,
    Day,
    Week,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SleepPace {
    Never,
    Later,
    #[default]
    Normal,
    Sooner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PeekClick {
    Off,
    #[default]
    Shift,
    AltShift,
    CtrlAlt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FloatOwn {
    #[default]
    Never,
    Tabs,
    TabsOrApps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FloatStyle {
    #[default]
    Search,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum DownloadsOpening {
    #[default]
    Popover,
    Panel,
    Tab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WebmailProvider {
    #[default]
    None,
    Gmail,
    Outlook,
    Fastmail,
    Proton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SearchEngineKind {
    #[default]
    Google,
    DuckDuckGo,
    Bing,
    Ecosia,
    Startpage,
    Kagi,
    Brave,
    Qwant,
    Custom,
}

impl std::fmt::Display for SearchEngineKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Google => write!(f, "Google"),
            Self::DuckDuckGo => write!(f, "DuckDuckGo"),
            Self::Bing => write!(f, "Bing"),
            Self::Ecosia => write!(f, "Ecosia"),
            Self::Startpage => write!(f, "Startpage"),
            Self::Kagi => write!(f, "Kagi"),
            Self::Brave => write!(f, "Brave"),
            Self::Qwant => write!(f, "Qwant"),
            Self::Custom => write!(f, "Custom"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum AiProviderKind {
    #[default]
    Local,
    Anthropic,
    OpenAi,
    Gemini,
    OpenRouter,
    Ollama,
    LmStudio,
}

impl AiProviderKind {
    pub fn key_name(&self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Anthropic => "Anthropic",
            Self::OpenAi => "OpenAi",
            Self::Gemini => "Gemini",
            Self::OpenRouter => "OpenRouter",
            Self::Ollama => "Ollama",
            Self::LmStudio => "LmStudio",
        }
    }

    pub fn camel_name(&self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Anthropic => "anthropic",
            Self::OpenAi => "openAi",
            Self::Gemini => "gemini",
            Self::OpenRouter => "openRouter",
            Self::Ollama => "ollama",
            Self::LmStudio => "lmStudio",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Local => "Local AI (Loopback)",
            Self::Anthropic => "Anthropic",
            Self::OpenAi => "OpenAI",
            Self::Gemini => "Google Gemini",
            Self::OpenRouter => "OpenRouter",
            Self::Ollama => "Ollama",
            Self::LmStudio => "LM Studio",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum HomeThemeKind {
    #[default]
    Off,
    OrbitalEclipse,
    OrbitalZenith,
    OrbitalTerracotta,
    OrbitalLunar,
    HorizonBlue,
    OpenRoad,
    DesertHighway,
    CoastalCliffs,
    MountainLake,
    RiceTerraces,
    NorthernLights,
    SaturnRise,
    Moonscape,
    CityAtNight,
    MonsoonForest,
    AlpineDawn,
    SakuraBloom,
    DeepOcean,
    CyberpunkGrid,
    VolcanicEmber,
    AuroraMesh,
    GoldenHour,
    PaperEditorial,
    Stickers,
    Solid,
    Gradient,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum StickerPackKind {
    #[default]
    Space,
    RoadTrip,
    Ocean,
    Jungle,
    StreetFood,
    RetroTech,
    Weather,
    Music,
    Wonders,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum GradientPresetKind {
    #[default]
    Dusk,
    Sea,
    Peach,
    Mint,
    Mono,
    Aurora,
    Sunset,
    Cyber,
    Crimson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SpaceStrength {
    #[default]
    Subtle,
    Rich,
    Vivid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SplitAxis {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ProxyMode {
    #[default]
    System,
    Http,
    Socks5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FastPagesMode {
    Never,
    #[default]
    OnPower,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PerformanceProfile {
    #[default]
    Balanced,
    LowMemory,
    MaxSpeed,
}

impl PerformanceProfile {
    pub fn max_live_tabs(self) -> usize {
        match self {
            Self::LowMemory => 5,
            Self::Balanced => 10,
            Self::MaxSpeed => 20,
        }
    }

    pub fn max_warm_hidden_tabs(self) -> usize {
        match self {
            Self::LowMemory => 0,
            Self::Balanced => 2,
            Self::MaxSpeed => 8,
        }
    }

    pub fn deep_sleep_minutes(self, on_battery: bool) -> i64 {
        match (self, on_battery) {
            (Self::LowMemory, _) => 3,
            (Self::Balanced, true) => 5,
            (Self::Balanced, false) => 10,
            (Self::MaxSpeed, true) => 12,
            (Self::MaxSpeed, false) => 20,
        }
    }

    pub fn renderer_process_limit(self) -> usize {
        match self {
            Self::LowMemory => 4,
            Self::Balanced => 8,
            Self::MaxSpeed => 14,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SiteAccessMode {
    #[default]
    All,
    Some,
    Click,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PermissionChoice {
    #[default]
    Ask,
    Allow,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum InternalPageKind {
    #[default]
    None,
    Settings,
    History,
    Downloads,
    Bookmarks,
    Passwords,
    Archive,
    Importing,
    ReleaseNotes,
    Welcome,
    Document,
}

impl InternalPageKind {
    pub fn from_url(url: &str) -> Self {
        let low = url.trim().to_ascii_lowercase();
        if low == "search://settings" || low.starts_with("search://settings/") || low == "search://preferences" {
            return Self::Settings;
        }
        if low == "search://doc" || low.starts_with("search://doc?") || low == "search://documents" {
            return Self::Document;
        }
        match low.as_str() {
            "search://history" => Self::History,
            "search://downloads" => Self::Downloads,
            "search://bookmarks" => Self::Bookmarks,
            "search://passwords" => Self::Passwords,
            "search://archive" => Self::Archive,
            "search://import" | "search://importing" => Self::Importing,
            "search://whatsnew" | "search://releasenotes" => Self::ReleaseNotes,
            "search://welcome" => Self::Welcome,
            _ => Self::None,
        }
    }

    pub fn display_title(&self) -> &'static str {
        match self {
            Self::None => "",
            Self::Settings => "Settings",
            Self::History => "History",
            Self::Downloads => "Downloads",
            Self::Bookmarks => "Bookmarks",
            Self::Passwords => "Passwords",
            Self::Archive => "Archived Tabs",
            Self::Importing => "Bring Things Over",
            Self::ReleaseNotes => "What's New",
            Self::Welcome => "Welcome",
            Self::Document => "Document Reader",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceGradient {
    pub colours: Vec<String>,
    pub angle: f64,
    pub grain: f64,
}

impl Default for SpaceGradient {
    fn default() -> Self {
        Self {
            colours: vec!["#2B5876".to_string(), "#4E4376".to_string()],
            angle: 135.0,
            grain: 0.08,
        }
    }
}

fn default_space_level() -> u8 {
    3
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum LinkMatchMode {
    #[default]
    Contains,
    Equals,
    StartsWith,
    EndsWith,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    pub id: Uuid,
    pub name: String,
    pub colour_hex: String,
    pub icon: String,
    pub shares_sign_ins: bool,
    pub downloads_folder: Option<String>,
    pub profile_id: Uuid,
    pub gradient: Option<SpaceGradient>,
    pub strength: SpaceStrength,
    #[serde(default = "default_space_level")]
    pub contrast_level: u8,
    #[serde(default)]
    pub home_theme: Option<HomeThemeKind>,
}

impl Space {
    pub fn new(profile_id: Uuid, name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            colour_hex: "#3B82F6".to_string(),
            icon: "globe".to_string(),
            shares_sign_ins: true,
            downloads_folder: None,
            profile_id,
            gradient: None,
            strength: SpaceStrength::Subtle,
            contrast_level: 3,
            home_theme: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
    pub home_bookmark_folder: Option<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: Uuid::parse_str("00000000-0000-0000-0000-0000000000A1").unwrap(),
            name: "Personal".to_string(),
            home_bookmark_folder: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabGroup {
    pub id: Uuid,
    pub name: String,
    pub collapsed: bool,
    pub colour_hex: String,
    #[serde(default)]
    pub parent_id: Option<Uuid>,
    #[serde(default)]
    pub space_id: Option<Uuid>,
}

impl TabGroup {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            collapsed: false,
            colour_hex: "#6366F1".to_string(),
            parent_id: None,
            space_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingItem {
    pub id: Uuid,
    pub space_id: Uuid,
    pub title: String,
    pub start_utc: DateTime<Utc>,
    pub call_url: String,
    pub notes_url: String,
    pub agenda: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitPreset {
    pub id: Uuid,
    pub space_id: Uuid,
    pub name: String,
    pub urls: Vec<String>,
    pub sizes: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckSlide {
    pub title: String,
    pub bullets: Vec<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationDeck {
    pub id: Uuid,
    pub space_id: Uuid,
    pub title: String,
    pub subtitle: String,
    pub accent_hex: String,
    pub slides: Vec<DeckSlide>,
    pub created_utc: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabSplit {
    pub id: Uuid,
    pub tab_ids: Vec<Uuid>,
    pub axis: SplitAxis,
    pub sizes: Vec<f64>,
    pub focused_tab_id: Option<Uuid>,
}

impl Default for TabSplit {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            tab_ids: Vec::new(),
            axis: SplitAxis::Horizontal,
            sizes: Vec::new(),
            focused_tab_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabItem {
    pub id: Uuid,
    pub space_id: Uuid,
    pub url: String,
    pub title: String,
    pub custom_name: Option<String>,
    pub is_private: bool,
    pub is_pinned: bool,
    pub is_pin_row: bool,
    pub pin_home_url: Option<String>,
    pub pin_folder_id: Option<Uuid>,
    pub keep_in_every_space: bool,
    pub group_id: Option<Uuid>,
    pub split_id: Option<Uuid>,
    pub is_sleeping: bool,
    pub is_muted: bool,
    pub is_playing_audio: bool,
    pub keep_awake: bool,
    pub read_progress: f64,
    pub unread_count: u32,
    pub last_active_utc: DateTime<Utc>,
    pub created_utc: DateTime<Utc>,
    pub has_unsaved_draft: bool,
    pub is_agent_owned: bool,
    pub is_reader_mode: bool,
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub session_storage_json: Option<String>,
    pub internal_page: InternalPageKind,
    #[serde(default)]
    pub is_loading: bool,
    #[serde(default)]
    pub can_go_back: bool,
    #[serde(default)]
    pub can_go_forward: bool,
    #[serde(default)]
    pub load_error: Option<String>,
}

impl TabItem {
    pub fn display_title_for_url(url: &str, internal: InternalPageKind) -> String {
        if internal == InternalPageKind::Document {
            if let Some(p) = crate::documents::extract_document_path_from_route(url) {
                if let Some(name) = std::path::Path::new(&p).file_name().and_then(|n| n.to_str()) {
                    if !name.trim().is_empty() {
                        return name.to_string();
                    }
                }
            }
            return internal.display_title().to_string();
        }
        if internal != InternalPageKind::None {
            return internal.display_title().to_string();
        }
        if url.trim().to_ascii_lowercase().starts_with("file://") {
            if let Ok(parsed) = url::Url::parse(url.trim()) {
                if let Ok(p) = parsed.to_file_path() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if !name.trim().is_empty() {
                            return name.to_string();
                        }
                    }
                }
            }
        }
        "New Tab".to_string()
    }

    pub fn new(space_id: Uuid, url: impl Into<String>) -> Self {
        let u = url.into();
        let internal = InternalPageKind::from_url(&u);
        let title = Self::display_title_for_url(&u, internal);
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            space_id,
            url: u,
            title,
            custom_name: None,
            is_private: false,
            is_pinned: false,
            is_pin_row: false,
            pin_home_url: None,
            pin_folder_id: None,
            keep_in_every_space: false,
            group_id: None,
            split_id: None,
            is_sleeping: false,
            is_muted: false,
            is_playing_audio: false,
            keep_awake: false,
            read_progress: 0.0,
            unread_count: 0,
            last_active_utc: now,
            created_utc: now,
            has_unsaved_draft: false,
            is_agent_owned: false,
            is_reader_mode: false,
            scroll_x: 0.0,
            scroll_y: 0.0,
            session_storage_json: None,
            internal_page: internal,
            is_loading: false,
            can_go_back: false,
            can_go_forward: false,
            load_error: None,
        }
    }

    pub fn display_title(&self) -> &str {
        if let Some(ref c) = self.custom_name {
            if !c.trim().is_empty() {
                return c;
            }
        }
        if !self.title.trim().is_empty() {
            &self.title
        } else {
            &self.url
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FeedItem {
    pub id: String,
    pub title: String,
    pub link: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinFolder {
    pub id: Uuid,
    pub space_id: Uuid,
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub collapsed: bool,
    pub feed_url: Option<String>,
    pub items: Vec<FeedItem>,
    pub last_feed_refresh_utc: Option<DateTime<Utc>>,
}

impl PinFolder {
    pub fn new(space_id: Uuid, name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            space_id,
            name: name.into(),
            parent_id: None,
            collapsed: false,
            feed_url: None,
            items: Vec::new(),
            last_feed_refresh_utc: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookmarkNode {
    pub id: Uuid,
    pub title: String,
    pub url: Option<String>,
    pub children: Vec<BookmarkNode>,
}

impl BookmarkNode {
    pub fn folder(title: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            url: None,
            children: Vec::new(),
        }
    }

    pub fn link(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            url: Some(url.into()),
            children: Vec::new(),
        }
    }

    pub fn is_folder(&self) -> bool {
        self.url.as_deref().unwrap_or("").is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryVisit {
    pub url: String,
    pub key: String,
    pub title: String,
    pub count: u32,
    pub last_visited_utc: DateTime<Utc>,
    pub page_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchivedTab {
    pub id: Uuid,
    pub url: String,
    pub title: String,
    pub closed_utc: DateTime<Utc>,
    pub space_id: Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum DownloadState {
    #[default]
    Downloading,
    Pausing,
    Paused,
    Resuming,
    Completed,
    Failed,
    Cancelled,
    Stalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadControlAction {
    Cancel,
    Pause,
    Resume,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadEntry {
    pub id: Uuid,
    pub file_name: String,
    pub source_url: String,
    pub destination_path: String,
    pub completed_bytes: u64,
    pub total_bytes: u64,
    pub state: DownloadState,
    pub error_description: Option<String>,
    pub started_utc: DateTime<Utc>,
    pub is_screenshot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSite {
    pub name: String,
    pub host: String,
    pub template: String,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeywordShortcut {
    pub id: Uuid,
    pub keyword: String,
    pub template: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceRoute {
    pub site: String,
    pub space_id: Uuid,
    #[serde(default)]
    pub match_mode: LinkMatchMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VeilRule {
    pub id: Uuid,
    pub host: String,
    pub selector: String,
    pub label: String,
    pub note: Option<String>,
    pub date: DateTime<Utc>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub dx: Option<f64>,
    pub dy: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteStyle {
    pub host: String,
    pub css: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SitePermissionRecord {
    pub origin: String,
    pub camera: PermissionChoice,
    pub microphone: PermissionChoice,
    pub location: PermissionChoice,
    pub notifications: PermissionChoice,
    pub popups: PermissionChoice,
}

impl SitePermissionRecord {
    pub fn new(origin: impl Into<String>) -> Self {
        Self {
            origin: origin.into(),
            camera: PermissionChoice::Ask,
            microphone: PermissionChoice::Ask,
            location: PermissionChoice::Ask,
            notifications: PermissionChoice::Ask,
            popups: PermissionChoice::Ask,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialRecord {
    pub id: Uuid,
    pub host: String,
    pub username: String,
    pub password: String,
    pub created_utc: DateTime<Utc>,
    pub last_used_utc: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserContactCard {
    pub full_name: String,
    pub given_name: String,
    pub family_name: String,
    pub organization: String,
    pub email: String,
    pub phone: String,
    pub street_address: String,
    pub address_line2: String,
    pub city: String,
    pub state: String,
    pub postal_code: String,
    pub country: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionContentScript {
    pub matches: Vec<String>,
    pub exclude_matches: Vec<String>,
    pub js: Vec<String>,
    pub css: Vec<String>,
    pub run_at: String,
    pub all_frames: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    pub pinned: bool,
    pub allow_in_private: bool,
    pub from_store: bool,
    pub install_path: String,
    pub site_access_mode: SiteAccessMode,
    pub allowed_hosts: Vec<String>,
    pub permissions: Vec<String>,
    pub host_permissions: Vec<String>,
    pub default_popup: Option<String>,
    pub new_tab_override: Option<String>,
    pub content_scripts: Vec<ExtensionContentScript>,
    pub dnr_rule_paths: Vec<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RememberedAgent {
    pub client_name: String,
    pub executable_path: String,
    pub signer_name: Option<String>,
    pub thumbprint: Option<String>,
    pub added_utc: DateTime<Utc>,
    pub last_used_utc: DateTime<Utc>,
    pub can_see_open_tabs: bool,
    pub suspended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProxySettingsValue {
    pub mode: ProxyMode,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub bypass_local: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SpacesExportBundle {
    pub version: u32,
    pub exported_utc: DateTime<Utc>,
    pub profiles: Vec<SpacesExportProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpacesExportProfile {
    pub profile: Profile,
    pub spaces: Vec<Space>,
    pub folders: Vec<PinFolder>,
    pub tabs: Vec<TabItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedSyncSettings {
    pub engine: SearchEngineKind,
    pub custom_engine: String,
    pub engine_suggests: bool,
    pub look: AppearanceLook,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppWindowRecord {
    pub id: Uuid,
    pub space_id: Uuid,
    pub profile_id: Uuid,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub is_maximized: bool,
    pub active_tab_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileDataSnapshot {
    pub spaces: Vec<Space>,
    pub tabs: Vec<TabItem>,
    pub pin_folders: Vec<PinFolder>,
    pub tab_groups: Vec<TabGroup>,
    pub splits: Vec<TabSplit>,
    pub bookmarks: BookmarkNode,
    pub history: Vec<HistoryVisit>,
    pub archive: Vec<ArchivedTab>,
    pub downloads: Vec<DownloadEntry>,
    pub veil_rules: Vec<VeilRule>,
    pub site_styles: Vec<SiteStyle>,
    pub site_permissions: Vec<SitePermissionRecord>,
    pub windows: Vec<AppWindowRecord>,
    #[serde(default)]
    pub meetings: Vec<MeetingItem>,
    #[serde(default)]
    pub split_presets: Vec<SplitPreset>,
    #[serde(default)]
    pub decks: Vec<PresentationDeck>,
}

impl Default for ProfileDataSnapshot {
    fn default() -> Self {
        Self {
            spaces: Vec::new(),
            tabs: Vec::new(),
            pin_folders: Vec::new(),
            tab_groups: Vec::new(),
            splits: Vec::new(),
            bookmarks: BookmarkNode::folder("Bookmarks"),
            history: Vec::new(),
            archive: Vec::new(),
            downloads: Vec::new(),
            veil_rules: Vec::new(),
            site_styles: Vec::new(),
            site_permissions: Vec::new(),
            windows: Vec::new(),
            meetings: Vec::new(),
            split_presets: Vec::new(),
            decks: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSyncBundle {
    pub device_id: String,
    pub device_name: String,
    pub written_utc: DateTime<Utc>,
    pub spaces: Vec<Space>,
    pub pin_folders: Vec<PinFolder>,
    pub pins: Vec<TabItem>,
    pub bookmarks: Option<BookmarkNode>,
    pub settings: Option<SharedSyncSettings>,
}

/// Encrypted payload synced end-to-end across Windows, Linux, and Android via AWS S3 + DynamoDB.
/// All fields inside this struct are serialized and AES-256-GCM encrypted client-side before upload.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct CloudSyncPayloadV1 {
    pub schema_version: u32,
    pub device_id: String,
    pub device_name: String,
    pub written_utc: DateTime<Utc>,
    pub profiles: Option<Vec<Profile>>,
    pub active_profile_id: Option<Uuid>,
    pub contact_card: Option<UserContactCard>,
    pub settings: Option<AppSettings>,
    pub spaces: Option<Vec<Space>>,
    pub pin_folders: Option<Vec<PinFolder>>,
    pub tabs: Option<Vec<TabItem>>,
    pub tab_groups: Option<Vec<TabGroup>>,
    pub splits: Option<Vec<TabSplit>>,
    pub split_presets: Option<Vec<SplitPreset>>,
    pub bookmarks: Option<BookmarkNode>,
    pub decks: Option<Vec<PresentationDeck>>,
    pub meetings: Option<Vec<MeetingItem>>,
    pub history: Option<Vec<HistoryVisit>>,
    pub archive: Option<Vec<ArchivedTab>>,
    pub veil_rules: Option<Vec<VeilRule>>,
    pub site_styles: Option<Vec<SiteStyle>>,
    pub site_permissions: Option<Vec<SitePermissionRecord>>,
    pub credentials: Option<Vec<CredentialRecord>>,
    pub ai_api_keys: Option<std::collections::HashMap<String, String>>,
    pub proxy_password: Option<String>,
    #[serde(default)]
    pub tombstones: Vec<SyncTombstone>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncTombstone {
    pub kind: String,
    pub key: String,
    pub deleted_utc: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectedDeviceRecord {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub engine: String,
    pub last_seen_utc: String,
}
