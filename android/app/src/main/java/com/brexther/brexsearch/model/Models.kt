package com.brexther.brexsearch.model

import kotlinx.serialization.Serializable

@Serializable
enum class HomeTheme(val label: String, val subtitle: String, val isLightPaper: Boolean) {
    ORBITAL_ECLIPSE("Eclipse Noir", "Burnt-vermilion orbital stipple dark", false),
    ORBITAL_ZENITH("Zenith Ivory", "Archival paper orbital studio", true),
    ORBITAL_TERRACOTTA("Terracotta Orbit", "Warm stone & vermilion orbital rings", true),
    ORBITAL_LUNAR("Lunar Slate", "Obsidian pewter & ruby bands", false),
    HORIZON_BLUE("Horizon Blue", "Cosmic cobalt glass gradient", false),
    MIDNIGHT_VIOLET("Midnight Violet", "Deep indigo twilight aura", false),
}

@Serializable
enum class ThemeLook(val label: String) {
    AUTO("Auto"),
    DARK("Dark"),
    LIGHT("Light"),
}

@Serializable
enum class SearchEngine(
    val label: String,
    val template: String,
    val suggestUrl: String?,
) {
    GOOGLE(
        "Google",
        "https://www.google.com/search?q=%s",
        "https://suggestqueries.google.com/complete/search?client=firefox&q=%s",
    ),
    DUCKDUCKGO(
        "DuckDuckGo",
        "https://duckduckgo.com/?q=%s",
        "https://duckduckgo.com/ac/?q=%s&type=list",
    ),
    BRAVE(
        "Brave Search",
        "https://search.brave.com/search?q=%s",
        "https://search.brave.com/api/suggest?q=%s",
    ),
    STARTPAGE(
        "Startpage",
        "https://www.startpage.com/sp/search?query=%s",
        "https://www.startpage.com/osuggestions?q=%s",
    ),
    BING(
        "Bing",
        "https://www.bing.com/search?q=%s",
        "https://www.bing.com/osjson.aspx?query=%s",
    ),
    KAGI(
        "Kagi",
        "https://kagi.com/search?q=%s",
        "https://kagi.com/api/autosuggest?q=%s",
    ),
    ECOSIA(
        "Ecosia",
        "https://www.ecosia.org/search?q=%s",
        "https://ac.ecosia.org/autocomplete?q=%s&type=list",
    ),
    CUSTOM(
        "Custom",
        "https://www.google.com/search?q=%s",
        null,
    ),
}

@Serializable
enum class ShieldLevel(val label: String, val description: String) {
    OFF("Off", "No request or cosmetic blocking"),
    STANDARD("Standard", "Blocks ad networks, trackers, YouTube ads & tracking params"),
    STRICT("Strict", "Aggressive tracker, social pixel, cookie-nag & telemetry blocking"),
}

@Serializable
enum class NavigationLayout(val label: String, val description: String) {
    BOTTOM_ARC("Bottom Arc Pill", "Thumb-friendly floating bar & Space pill at bottom"),
    TOP_CLASSIC("Top Compact Bar", "Traditional desktop-inspired top address strip"),
}

@Serializable
enum class AiProviderKind(
    val label: String,
    val defaultModel: String,
    val requiresKey: Boolean,
) {
    LOCAL_OFFLINE("Built-in Offline", "brex-local-analyzer", false),
    GEMINI("Google Gemini", "gemini-2.5-flash", true),
    OPENAI("OpenAI", "gpt-4o-mini", true),
    ANTHROPIC("Anthropic Claude", "claude-3-5-haiku-latest", true),
    OPENROUTER("OpenRouter", "openai/gpt-4o-mini", true),
    OLLAMA("Ollama (LAN/Local)", "llama3.2", false),
}

@Serializable
data class BrowserSpace(
    val id: String,
    val name: String,
    val emoji: String = "✦",
    val accentHex: String = "#3A88C4",
    val strength: Int = 6,
    val isPrivate: Boolean = false,
    val defaultDarken: Boolean = false,
)

@Serializable
data class BrowserTab(
    val id: String,
    val spaceId: String,
    val title: String = "New Tab",
    val url: String = "brex://home",
    val isPinned: Boolean = false,
    val isSleeping: Boolean = false,
    val isMuted: Boolean = false,
    val isPrivate: Boolean = false,
    val splitSecondaryUrl: String? = null,
    val splitRatio: Float = 0.5f,
    val desktopMode: Boolean = false,
    val blockedCount: Int = 0,
    val canGoBack: Boolean = false,
    val canGoForward: Boolean = false,
    val isLoading: Boolean = false,
    val progress: Int = 0,
    val lastActiveAt: Long = System.currentTimeMillis(),
) {
    val isHome: Boolean get() = url.isBlank() || url.startsWith("brex://home")
    val isSplitActive: Boolean get() = !splitSecondaryUrl.isNullOrBlank()
}

@Serializable
data class ClosedTabSnapshot(
    val title: String,
    val url: String,
    val spaceId: String,
    val closedAt: Long = System.currentTimeMillis(),
)

@Serializable
data class BookmarkItem(
    val id: String,
    val title: String,
    val url: String,
    val folder: String = "Bookmarks",
    val spaceId: String = "personal",
    val isFavorite: Boolean = false,
    val createdAt: Long = System.currentTimeMillis(),
)

@Serializable
data class HistoryEntry(
    val id: String,
    val title: String,
    val url: String,
    val domain: String,
    val spaceId: String = "personal",
    val visitedAt: Long = System.currentTimeMillis(),
    val visitCount: Int = 1,
)

@Serializable
data class DownloadEntry(
    val id: String,
    val fileName: String,
    val url: String,
    val mimeType: String = "application/octet-stream",
    val bytesTotal: Long = 0L,
    val bytesDownloaded: Long = 0L,
    val status: String = "Queued",
    val systemDownloadId: Long = -1L,
    val localUri: String? = null,
    val createdAt: Long = System.currentTimeMillis(),
)

@Serializable
data class PasswordCredential(
    val id: String,
    val domain: String,
    val title: String,
    val username: String,
    val password: String,
    val notes: String = "",
    val updatedAt: Long = System.currentTimeMillis(),
)

@Serializable
data class UserscriptRule(
    val id: String,
    val name: String,
    val description: String,
    val matchPattern: String = "*",
    val jsCode: String = "",
    val cssCode: String = "",
    val enabled: Boolean = true,
    val isBuiltIn: Boolean = false,
)

@Serializable
data class SitePermissionRule(
    val host: String,
    val shieldEnabled: Boolean = true,
    val jsEnabled: Boolean = true,
    val cookiesEnabled: Boolean = true,
    val popupsBlocked: Boolean = true,
    val forceDark: Boolean = false,
    val desktopMode: Boolean = false,
    val allowGeolocation: Boolean = false,
    val allowMediaCapture: Boolean = false,
    val updatedAt: Long = System.currentTimeMillis(),
)

data class BlockedEvent(
    val id: String,
    val host: String,
    val url: String,
    val category: String,
    val tabId: String,
    val timestamp: Long = System.currentTimeMillis(),
)

data class AiMessage(
    val id: String,
    val isUser: Boolean,
    val content: String,
    val providerLabel: String = "Brexzen Search AI",
    val isError: Boolean = false,
    val timestamp: Long = System.currentTimeMillis(),
)

@Serializable
data class MemberIdentity(
    val firstName: String = "",
    val age: String = "",
    val role: String = "Developer",
    val memberIdNumber: String = "020041",
    val cardVariant: String = "editorial",
    val mintedAt: Long = 0L,
) {
    val isMinted: Boolean get() = firstName.isNotBlank() && age.isNotBlank() && role.isNotBlank()
}

@Serializable
data class AppSettings(
    val welcomed: Boolean = false,
    val homeTheme: HomeTheme = HomeTheme.ORBITAL_ECLIPSE,
    val look: ThemeLook = ThemeLook.DARK,
    val navLayout: NavigationLayout = NavigationLayout.BOTTOM_ARC,
    val defaultSearchEngine: SearchEngine = SearchEngine.GOOGLE,
    val customSearchTemplate: String = "https://www.google.com/search?q=%s",
    val shieldLevel: ShieldLevel = ShieldLevel.STANDARD,
    val stripClickTrackers: Boolean = true,
    val httpsFirst: Boolean = true,
    val blockMixedContent: Boolean = true,
    val clipboardAutoClearSecs: Int = 30,
    val cloudSyncEnabled: Boolean = false,
    val cloudSyncEndpoint: String = "",
    val cloudSyncProfile: Boolean = true,
    val cloudSyncPasswords: Boolean = true,
    val cloudSyncSpacesBookmarks: Boolean = true,
    val cloudSyncHistoryRules: Boolean = true,
    val sendGpcHeader: Boolean = true,
    val blockPopups: Boolean = true,
    val darkenLightPages: Boolean = false,
    val autotypeEnabled: Boolean = true,
    val autoSleepMinutes: Int = 30,
    val requireBiometricForPasswords: Boolean = false,
    val aiEnabled: Boolean = true,
    val activeAiProvider: AiProviderKind = AiProviderKind.LOCAL_OFFLINE,
    val activeAiModel: String = AiProviderKind.LOCAL_OFFLINE.defaultModel,
    val ollamaEndpoint: String = "http://127.0.0.1:11434",
    val customBlockedDomains: List<String> = emptyList(),
    val whitelistedHosts: List<String> = emptyList(),
    val totalBlockedLifetime: Long = 0L,
    val estimatedBytesSaved: Long = 0L,
    val autoCheckUpdates: Boolean = true,
    val dismissedUpdateVersion: String = "",
    val mcpServerEnabled: Boolean = false,
    val mcpPort: Int = 9229,
    val mcpRequireAuth: Boolean = true,
    val mcpAuthToken: String = "",
    val remoteDebuggingEnabled: Boolean = false,
    val tabViewMode: TabViewMode = TabViewMode.CARD,
    val identity: MemberIdentity = MemberIdentity(),
)

enum class TabViewMode(val label: String) {
    CARD("Card view"),
    LIST("List view"),
}

@Serializable
data class SyncTombstone(
    val kind: String,
    val key: String,
    val deletedUtc: String,
)

@Serializable
data class ConnectedDeviceRecord(
    val deviceId: String,
    val deviceName: String,
    val platform: String,
    val engine: String,
    val lastSeenUtc: String = "",
)

@Serializable
data class PersistedWorkspace(
    val version: Int = 1,
    val activeSpaceId: String = "personal",
    val activeTabId: String = "tab-home",
    val settings: AppSettings = AppSettings(),
    val spaces: List<BrowserSpace> = emptyList(),
    val tabs: List<BrowserTab> = emptyList(),
    val bookmarks: List<BookmarkItem> = emptyList(),
    val history: List<HistoryEntry> = emptyList(),
    val downloads: List<DownloadEntry> = emptyList(),
    val userscripts: List<UserscriptRule> = emptyList(),
    val sitePermissions: List<SitePermissionRule> = emptyList(),
    val tombstones: List<SyncTombstone> = emptyList(),
)

enum class ManagementSection(val label: String, val subtitle: String) {
    SHIELD("Shield & Ad Blocker", "Blocklists, live blocked log & bypass rules"),
    WORKSPACES("Spaces & Tab Manager", "Sleep policies, split focus & sessions"),
    EXTENSIONS("Software & Scripts", "Content blockers, Dusk & custom JS mods"),
    SITE_DATA("Site Permissions & Cache", "Per-host JS/cookies & storage cleaner"),
    BOOKMARKS("Bookmarks & Read Later", "Folders, Favorites dock & export"),
    HISTORY("History & Activity", "Search timeline & selective clear"),
    DOWNLOADS("Downloads", "System transfers & file controls"),
    PASSWORDS("Password Vault", "AES-256 encrypted credentials"),
    CLOUD_SYNC("Cloud Sync & Save Code", "Zero-knowledge AWS sync & recovery"),
    SETTINGS_AI("Settings, AI & Member ID", "Search, Setup Guide, AI keys & backup"),
}
