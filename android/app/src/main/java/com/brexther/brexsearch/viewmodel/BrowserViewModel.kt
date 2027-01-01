package com.brexther.brexsearch.viewmodel

import android.app.Application
import android.app.DownloadManager
import android.content.Context
import android.net.Uri
import android.os.BatteryManager
import android.os.Build
import android.os.Environment
import android.os.Process
import android.os.StatFs
import android.webkit.CookieManager
import android.webkit.WebStorage
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.brexther.brexsearch.BrexSearchApp
import com.brexther.brexsearch.BuildConfig
import com.brexther.brexsearch.core.AiAssistantEngine
import com.brexther.brexsearch.core.AppUpdateManager
import com.brexther.brexsearch.core.AutotypeEngine
import com.brexther.brexsearch.core.BlockVerdict
import com.brexther.brexsearch.core.ClickTrackerStripper
import com.brexther.brexsearch.core.CloudSyncEngine
import com.brexther.brexsearch.core.CloudSyncSession
import com.brexther.brexsearch.core.CloudSyncStatus
import com.brexther.brexsearch.core.DocumentEngine
import com.brexther.brexsearch.core.KdfParams
import com.brexther.brexsearch.core.McpBrowserBridge
import android.content.ClipData
import android.content.ClipboardManager
import android.os.PersistableBundle
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import com.brexther.brexsearch.core.McpHttpServer
import com.brexther.brexsearch.core.ParsedLocalDocument
import com.brexther.brexsearch.core.ReleaseUpdateInfo
import com.brexther.brexsearch.core.UpdateState
import com.brexther.brexsearch.core.UrlClassifier
import com.brexther.brexsearch.model.AiMessage
import com.brexther.brexsearch.model.AiProviderKind
import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.BlockedEvent
import com.brexther.brexsearch.model.BookmarkItem
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.BrowserTab
import com.brexther.brexsearch.model.ClosedTabSnapshot
import com.brexther.brexsearch.model.DownloadEntry
import com.brexther.brexsearch.model.HistoryEntry
import com.brexther.brexsearch.model.HomeTheme
import com.brexther.brexsearch.model.ManagementSection
import com.brexther.brexsearch.model.MemberIdentity
import com.brexther.brexsearch.model.NavigationLayout
import com.brexther.brexsearch.model.PasswordCredential
import com.brexther.brexsearch.model.PersistedWorkspace
import com.brexther.brexsearch.model.SearchEngine
import com.brexther.brexsearch.model.ShieldLevel
import com.brexther.brexsearch.model.SitePermissionRule
import com.brexther.brexsearch.model.ThemeLook
import com.brexther.brexsearch.model.UserscriptRule
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.util.UUID

data class ReaderDocument(
    val title: String,
    val url: String,
    val body: String,
)

data class BrowserUiState(
    val workspace: PersistedWorkspace,
    val blockedEvents: List<BlockedEvent> = emptyList(),
    val passwords: List<PasswordCredential> = emptyList(),
    val passwordsUnlocked: Boolean = false,
    val closedTabs: List<ClosedTabSnapshot> = emptyList(),
    val showSetupWizard: Boolean = false,
    val setupInitialStep: Int = 0,
    val showMintedIdCelebration: Boolean = false,
    val showIdCardModal: Boolean = false,
    val showSpaceColorStudio: Boolean = false,
    val showTabsSheet: Boolean = false,
    val showShieldInspector: Boolean = false,
    val showQuickActionsSheet: Boolean = false,
    val showUpdateSheet: Boolean = false,
    val showManagementHub: Boolean = false,
    val managementSection: ManagementSection = ManagementSection.SHIELD,
    val showAiSheet: Boolean = false,
    val showOmnibox: Boolean = false,
    val omniboxTargetSplitPane: Boolean = false,
    val omniboxInitialText: String = "",
    val remoteSuggestions: List<String> = emptyList(),
    val aiMessages: List<AiMessage> = emptyList(),
    val aiBusy: Boolean = false,
    val lastExtractedBody: String = "",
    val readerDocument: ReaderDocument? = null,
    val activeDocument: ParsedLocalDocument? = null,
    val documentLoading: Boolean = false,
    val findInPageVisible: Boolean = false,
    val findQuery: String = "",
    val cacheBytes: Long = 0L,
    val keySaveStatus: Map<AiProviderKind, Boolean> = emptyMap(),
    val keyTestOutput: String = "",
    val updateState: UpdateState = UpdateState.Idle,
    val mcpListeningPort: Int? = null,
    val mcpError: String? = null,
    val mcpRequestCount: Long = 0L,
    val mcpTestOutput: String = "",
    val cloudSyncStatus: CloudSyncStatus = CloudSyncStatus(),
    val cloudSaveCodeReveal: String? = null,
    val toastMessage: String? = null,
) {
    val activeSpace: BrowserSpace
        get() = workspace.spaces.find { it.id == workspace.activeSpaceId } ?: workspace.spaces.first()

    val activeTab: BrowserTab
        get() = workspace.tabs.find { it.id == workspace.activeTabId }
            ?: workspace.tabs.firstOrNull { it.spaceId == workspace.activeSpaceId }
            ?: workspace.tabs.first()

    val spaceTabs: List<BrowserTab>
        get() = workspace.tabs.filter { it.spaceId == activeSpace.id }
}

class BrowserViewModel(application: Application) : AndroidViewModel(application) {
    private val app = application as BrexSearchApp
    private val repository = app.repository
    private val vault = app.vault

    private val _uiState = MutableStateFlow(createInitialState())
    val uiState: StateFlow<BrowserUiState> = _uiState.asStateFlow()

    private val currentAppVersion: String = BuildConfig.VERSION_NAME.substringBefore("-")
    private val cloudJson = Json { ignoreUnknownKeys = true; encodeDefaults = true }
    private var cloudSession: CloudSyncSession? = null
    private var unlockedCloudDek: ByteArray? = null
    @Volatile
    private var dirtySeq: Long = 0L
    private var suggestJob: Job? = null
    private var updateJob: Job? = null
    private var autoSyncJob: Job? = null

    init {
        startAutoCloudSyncLoop()
    }

    @OptIn(ExperimentalCoroutinesApi::class)
    private val persistScope = CoroutineScope(SupervisorJob() + Dispatchers.IO.limitedParallelism(1))

    @Volatile
    private var webJsEvaluator: (suspend (paneKey: String, script: String) -> Result<String>)? = null

    @Volatile
    private var webPageReader: (suspend (paneKey: String) -> Triple<String, String, String>?)? = null

    @Volatile
    private var webTabDestroyer: ((tabId: String) -> Unit)? = null

    @Volatile
    private var webUrlInvalidator: ((paneKey: String) -> Unit)? = null

    private val mcpBridge = object : McpBrowserBridge {
        override fun appVersion(): String = currentAppVersion
        override fun processId(): Int = Process.myPid()
        override fun getSettings(): AppSettings = _uiState.value.workspace.settings
        override fun getSpaces(): List<BrowserSpace> = _uiState.value.workspace.spaces
        override fun getTabs(): List<BrowserTab> = _uiState.value.workspace.tabs
        override fun activeSpaceId(): String = _uiState.value.activeSpace.id
        override fun activeTabId(): String? = _uiState.value.activeTab.id

        override fun openTab(url: String, spaceId: String?, activate: Boolean): BrowserTab {
            val s = getSettings()
            val normalized = UrlClassifier.resolveNavigationTarget(
                rawInput = url,
                engine = s.defaultSearchEngine,
                customTemplate = s.customSearchTemplate,
                httpsFirst = s.httpsFirst,
                stripTrackers = s.stripClickTrackers,
            )
            val targetSpace = _uiState.value.workspace.spaces.find { it.id == spaceId } ?: _uiState.value.activeSpace
            val tab = BrowserTab(
                id = "tab-${UUID.randomUUID().toString().take(8)}",
                spaceId = targetSpace.id,
                title = UrlClassifier.extractHost(normalized).ifBlank { "Agent Tab" },
                url = normalized,
                isPrivate = targetSpace.isPrivate,
                isLoading = !normalized.startsWith("brex://"),
                progress = if (normalized.startsWith("brex://")) 100 else 15,
            )
            updateWorkspace { ws ->
                ws.copy(
                    tabs = ws.tabs + tab,
                    activeSpaceId = if (activate) targetSpace.id else ws.activeSpaceId,
                    activeTabId = if (activate) tab.id else ws.activeTabId,
                )
            }
            return tab
        }

        override fun navigateTab(tabId: String?, url: String): Result<BrowserTab> {
            val s = getSettings()
            val normalized = UrlClassifier.resolveNavigationTarget(
                rawInput = url,
                engine = s.defaultSearchEngine,
                customTemplate = s.customSearchTemplate,
                httpsFirst = s.httpsFirst,
                stripTrackers = s.stripClickTrackers,
            )
            val tid = tabId ?: activeTabId() ?: return Result.failure(IllegalStateException("No active tab"))
            val found = _uiState.value.workspace.tabs.find { it.id == tid && !it.isPrivate }
                ?: return Result.failure(IllegalStateException("Non-private tab not found"))
            val updated = found.copy(
                url = normalized,
                title = UrlClassifier.extractHost(normalized).ifBlank { "Loading…" },
                isSleeping = false,
                blockedCount = 0,
                isLoading = !normalized.startsWith("brex://"),
                progress = if (normalized.startsWith("brex://")) 100 else 15,
                lastActiveAt = System.currentTimeMillis(),
            )
            updateWorkspace { ws ->
                ws.copy(tabs = ws.tabs.map { if (it.id == tid) updated else it })
            }
            return Result.success(updated)
        }

        override fun closeTab(tabId: String): Boolean {
            val exists = _uiState.value.workspace.tabs.any { it.id == tabId && !it.isPrivate }
            if (!exists) return false
            this@BrowserViewModel.closeTab(tabId)
            return true
        }

        override suspend fun readPage(tabId: String?): Result<JsonObject> {
            val tid = tabId ?: activeTabId() ?: return Result.failure(IllegalStateException("No active tab"))
            val tab = _uiState.value.workspace.tabs.find { it.id == tid && !it.isPrivate }
                ?: return Result.failure(IllegalStateException("Non-private tab not found"))
            if (tab.isHome || tab.url.startsWith("brex://", ignoreCase = true)) {
                return Result.failure(IllegalStateException("Tab '$tid' is on ${tab.url} and has no web DOM."))
            }
            val reader = webPageReader
                ?: return Result.failure(IllegalStateException("Active WebView host not attached (open foreground tab UI first)."))
            val snap = reader("${tid}_main")
                ?: return Result.failure(IllegalStateException("Unable to capture live snapshot for tab '$tid'."))
            return Result.success(buildJsonObject {
                put("tabId", tid)
                put("title", snap.first.ifBlank { tab.title })
                put("url", snap.second.ifBlank { tab.url })
                put("text", snap.third.take(30_000))
            })
        }

        override suspend fun executeJs(tabId: String?, script: String): Result<String> {
            val tid = tabId ?: activeTabId() ?: return Result.failure(IllegalStateException("No active tab"))
            val exists = _uiState.value.workspace.tabs.any { it.id == tid && !it.isPrivate }
            if (!exists) return Result.failure(IllegalStateException("Non-private tab not found"))
            val evaluator = webJsEvaluator
                ?: return Result.failure(IllegalStateException("Active WebView host not attached (open foreground tab UI first)."))
            return evaluator("${tid}_main", script)
        }

        override fun systemEnvironment(): JsonObject {
            val batteryPct = runCatching {
                val bm = app.getSystemService(Context.BATTERY_SERVICE) as? BatteryManager
                bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY) ?: -1
            }.getOrDefault(-1)
            val stat = runCatching { StatFs(app.filesDir.absolutePath) }.getOrNull()
            return buildJsonObject {
                put("platform", "android")
                put("sdkInt", Build.VERSION.SDK_INT)
                put("release", Build.VERSION.RELEASE ?: "")
                put("manufacturer", Build.MANUFACTURER ?: "")
                put("model", Build.MODEL ?: "")
                put("supportedAbis", buildJsonArray { Build.SUPPORTED_ABIS.forEach { add(it) } })
                put("cpuCores", Runtime.getRuntime().availableProcessors())
                put("batteryPercent", batteryPct)
                put("availableStorageBytes", stat?.availableBytes ?: 0L)
                put("packageName", app.packageName)
                put("pid", Process.myPid())
                put("version", currentAppVersion)
            }
        }
    }

    private val mcpServer = McpHttpServer(mcpBridge) { port, err, reqDelta ->
        _uiState.update { st ->
            st.copy(
                mcpListeningPort = port,
                mcpError = err,
                mcpRequestCount = st.mcpRequestCount + reqDelta,
            )
        }
    }

    init {
        viewModelScope.launch(Dispatchers.IO) {
            refreshCacheStats()
        }
        if (_uiState.value.workspace.settings.autoCheckUpdates) {
            checkForUpdates(userInitiated = false)
        }
        syncMcpServer()
    }

    override fun onCleared() {
        mcpServer.stop()
        persistScope.cancel()
        super.onCleared()
    }

    fun attachWebHost(
        evaluator: suspend (paneKey: String, script: String) -> Result<String>,
        reader: suspend (paneKey: String) -> Triple<String, String, String>?,
        onDestroyTab: ((tabId: String) -> Unit)? = null,
        onInvalidatePaneUrl: ((paneKey: String) -> Unit)? = null,
    ) {
        webJsEvaluator = evaluator
        webPageReader = reader
        webTabDestroyer = onDestroyTab
        webUrlInvalidator = onInvalidatePaneUrl
    }

    fun detachWebHost() {
        webJsEvaluator = null
        webPageReader = null
        webTabDestroyer = null
        webUrlInvalidator = null
    }

    fun syncMcpServer() {
        val s = _uiState.value.workspace.settings
        if (s.mcpServerEnabled) {
            if (s.mcpAuthToken.isBlank()) {
                val tok = McpHttpServer.generateToken()
                updateWorkspace { ws ->
                    ws.copy(settings = ws.settings.copy(mcpAuthToken = tok))
                }
            }
            mcpServer.start(viewModelScope, s.mcpPort)
        } else {
            mcpServer.stop()
        }
    }

    fun setMcpServerEnabled(enabled: Boolean) {
        updateSettings { it.copy(mcpServerEnabled = enabled) }
        syncMcpServer()
    }

    fun updateMcpPort(port: Int) {
        val clamped = port.coerceIn(1024, 65535)
        updateSettings { it.copy(mcpPort = clamped) }
        if (_uiState.value.workspace.settings.mcpServerEnabled) {
            syncMcpServer()
        }
    }

    fun regenerateMcpToken() {
        val tok = McpHttpServer.generateToken()
        updateSettings { it.copy(mcpAuthToken = tok) }
        showToast("Generated new MCP Bearer token")
    }

    fun testMcpServer() {
        val port = _uiState.value.mcpListeningPort
        if (port == null) {
            _uiState.update { it.copy(mcpTestOutput = "MCP server is stopped. Enable it first.") }
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            val res = runCatching {
                val conn = java.net.URL("http://127.0.0.1:$port/health").openConnection() as java.net.HttpURLConnection
                conn.connectTimeout = 2500
                conn.readTimeout = 2500
                val code = conn.responseCode
                val body = conn.inputStream.bufferedReader().readText()
                conn.disconnect()
                "HTTP $code healthy on 127.0.0.1:$port (${body.length} bytes)"
            }.getOrElse { "Health check failed: ${it.message}" }
            _uiState.update { it.copy(mcpTestOutput = res) }
        }
    }

    private fun createInitialState(): BrowserUiState {
        val loaded = repository.loadWorkspace()
        val keyStatus = AiProviderKind.entries.associateWith { vault.hasAiKey(it) }
        val loadedSession = vault.getCloudSessionJson()?.let { raw ->
            runCatching { cloudJson.decodeFromString<CloudSyncSession>(raw) }.getOrNull()
        }
        cloudSession = loadedSession
        loadedSession?.cachedDekB64?.let { b64 ->
            runCatching { java.util.Base64.getDecoder().decode(b64) }.getOrNull()?.takeIf { it.size == 32 }?.let {
                unlockedCloudDek = it
            }
        }
        return BrowserUiState(
            workspace = loaded,
            passwords = vault.loadPasswords(),
            passwordsUnlocked = !loaded.settings.requireBiometricForPasswords,
            showSetupWizard = !loaded.settings.welcomed,
            keySaveStatus = keyStatus,
            cloudSyncStatus = buildCloudStatus(loaded.settings.cloudSyncEndpoint, syncing = false, err = null),
            cacheBytes = 0L,
        )
    }

    private fun updateWorkspace(transform: (PersistedWorkspace) -> PersistedWorkspace) {
        var toPersist: PersistedWorkspace? = null
        _uiState.update { state ->
            val updated = transform(state.workspace)
            toPersist = updated
            state.copy(workspace = updated)
        }
        dirtySeq += 1L
        val snap = toPersist
        if (snap != null) {
            persistScope.launch {
                repository.saveWorkspace(snap)
            }
        }
    }

    private fun withTombstone(ws: PersistedWorkspace, kind: String, key: String): List<com.brexther.brexsearch.model.SyncTombstone> {
        val cleanKey = key.trim()
        if (cleanKey.isEmpty()) return ws.tombstones
        val nowIso = java.time.Instant.now().toString()
        val cutoff = java.time.Instant.now().minusSeconds(30L * 86400L)
        val kept = ws.tombstones.filter { t ->
            runCatching { java.time.Instant.parse(t.deletedUtc).isAfter(cutoff) }.getOrDefault(false) &&
                !(t.kind == kind && t.key.equals(cleanKey, ignoreCase = true))
        }
        return (kept + com.brexther.brexsearch.model.SyncTombstone(kind = kind, key = cleanKey, deletedUtc = nowIso)).takeLast(2000)
    }

    fun setTabViewMode(mode: com.brexther.brexsearch.model.TabViewMode) {
        updateSettings { it.copy(tabViewMode = mode) }
    }

    fun showToast(msg: String) {
        _uiState.update { it.copy(toastMessage = msg) }
    }

    fun clearToast() {
        _uiState.update { it.copy(toastMessage = null) }
    }

    // ---- Setup Wizard & Minted ID Card Flow ----

    fun openSetupWizard(step: Int = 0) {
        _uiState.update {
            it.copy(
                showSetupWizard = true,
                setupInitialStep = step.coerceIn(0, 3),
                showManagementHub = false,
            )
        }
    }

    fun skipSetupWizard() {
        val currentId = _uiState.value.workspace.settings.identity
        val generatedNum = currentId.memberIdNumber.ifBlank { randomMemberNumber() }
        updateWorkspace { ws ->
            ws.copy(
                settings = ws.settings.copy(
                    welcomed = true,
                    identity = currentId.copy(
                        firstName = currentId.firstName.ifBlank { "Explorer" },
                        age = currentId.age.ifBlank { "22" },
                        role = currentId.role.ifBlank { "Creator" },
                        memberIdNumber = generatedNum,
                        mintedAt = System.currentTimeMillis(),
                    ),
                )
            )
        }
        _uiState.update { it.copy(showSetupWizard = false) }
    }

    fun mintIdentityAndFinishSetup(firstName: String, age: String, role: String) {
        val cleanName = firstName.trim()
        val cleanAge = age.trim()
        val cleanRole = role.trim()
        if (cleanName.isEmpty() || cleanAge.isEmpty() || cleanRole.isEmpty()) {
            showToast("Enter your First Name, Age, and Role to mint your ID Card")
            return
        }
        val currentId = _uiState.value.workspace.settings.identity
        val number = currentId.memberIdNumber.ifBlank { randomMemberNumber() }
        updateWorkspace { ws ->
            ws.copy(
                settings = ws.settings.copy(
                    welcomed = true,
                    identity = currentId.copy(
                        firstName = cleanName,
                        age = cleanAge,
                        role = cleanRole,
                        memberIdNumber = number,
                        mintedAt = System.currentTimeMillis(),
                    ),
                )
            )
        }
        _uiState.update {
            it.copy(
                showSetupWizard = false,
                showMintedIdCelebration = true,
            )
        }
    }

    fun dismissMintedIdCelebration() {
        _uiState.update { it.copy(showMintedIdCelebration = false) }
    }

    fun setShowIdCardModal(show: Boolean) {
        _uiState.update { it.copy(showIdCardModal = show) }
    }

    fun toggleIdCardVariant(variant: String) {
        updateWorkspace { ws ->
            ws.copy(
                settings = ws.settings.copy(
                    identity = ws.settings.identity.copy(cardVariant = variant)
                )
            )
        }
    }

    private fun randomMemberNumber(): String = (20037 + (Math.random() * 79000).toInt()).toString().padStart(6, '0')

    // ---- Appearance, Settings & Space Studio ----

    fun updateSettings(transform: (AppSettings) -> AppSettings) {
        updateWorkspace { ws -> ws.copy(settings = transform(ws.settings)) }
    }

    fun setHomeTheme(theme: HomeTheme) {
        val suggestedLook = if (theme.isLightPaper) ThemeLook.LIGHT else ThemeLook.DARK
        updateSettings { it.copy(homeTheme = theme, look = suggestedLook) }
    }

    fun setLook(look: ThemeLook) = updateSettings { it.copy(look = look) }

    fun setNavLayout(layout: NavigationLayout) = updateSettings { it.copy(navLayout = layout) }

    fun setSearchEngine(engine: SearchEngine) = updateSettings { it.copy(defaultSearchEngine = engine) }

    fun setShowSpaceColorStudio(show: Boolean) {
        _uiState.update { it.copy(showSpaceColorStudio = show) }
    }

    fun updateActiveSpaceAppearance(accentHex: String? = null, strength: Int? = null, name: String? = null, emoji: String? = null) {
        val activeId = _uiState.value.workspace.activeSpaceId
        updateWorkspace { ws ->
            ws.copy(
                spaces = ws.spaces.map { sp ->
                    if (sp.id != activeId) sp
                    else sp.copy(
                        accentHex = accentHex ?: sp.accentHex,
                        strength = strength?.coerceIn(0, 11) ?: sp.strength,
                        name = name?.takeIf { it.isNotBlank() } ?: sp.name,
                        emoji = emoji?.takeIf { it.isNotBlank() } ?: sp.emoji,
                    )
                }
            )
        }
    }

    fun createSpace(name: String, emoji: String, accentHex: String, isPrivate: Boolean = false) {
        val newSpace = BrowserSpace(
            id = "space-${UUID.randomUUID().toString().take(8)}",
            name = name.trim().ifBlank { "Workspace" },
            emoji = emoji.ifBlank { if (isPrivate) "P" else "S" },
            accentHex = accentHex,
            strength = 6,
            isPrivate = isPrivate,
        )
        val newTab = BrowserTab(
            id = "tab-${UUID.randomUUID().toString().take(8)}",
            spaceId = newSpace.id,
            title = if (isPrivate) "Private Home" else "Home",
            url = "brex://home",
            isPrivate = isPrivate,
        )
        updateWorkspace { ws ->
            ws.copy(
                spaces = ws.spaces + newSpace,
                tabs = ws.tabs + newTab,
                activeSpaceId = newSpace.id,
                activeTabId = newTab.id,
            )
        }
        showToast("Created space ${newSpace.name}")
    }

    fun switchSpace(spaceId: String) {
        val ws = _uiState.value.workspace
        val targetSpace = ws.spaces.find { it.id == spaceId } ?: return
        val existingTab = ws.tabs.firstOrNull { it.spaceId == spaceId }
        if (existingTab != null) {
            updateWorkspace { it.copy(activeSpaceId = spaceId, activeTabId = existingTab.id) }
        } else {
            val fresh = BrowserTab(
                id = "tab-${UUID.randomUUID().toString().take(8)}",
                spaceId = spaceId,
                title = "Home",
                url = "brex://home",
                isPrivate = targetSpace.isPrivate,
            )
            updateWorkspace {
                it.copy(
                    tabs = it.tabs + fresh,
                    activeSpaceId = spaceId,
                    activeTabId = fresh.id,
                )
            }
        }
    }

    fun deleteSpace(spaceId: String) {
        val ws = _uiState.value.workspace
        if (ws.spaces.size <= 1) {
            showToast("At least one Space is required")
            return
        }
        val removedTabs = ws.tabs.filter { it.spaceId == spaceId }.map { it.id }
        val remainingSpaces = ws.spaces.filterNot { it.id == spaceId }
        val nextSpace = remainingSpaces.first()
        var remainingTabs = ws.tabs.filterNot { it.spaceId == spaceId }
        if (remainingTabs.none { it.spaceId == nextSpace.id }) {
            remainingTabs = remainingTabs + BrowserTab(
                id = "tab-${UUID.randomUUID().toString().take(8)}",
                spaceId = nextSpace.id,
                title = "Home",
                url = "brex://home",
                isPrivate = nextSpace.isPrivate,
            )
        }
        val nextTab = remainingTabs.first { it.spaceId == nextSpace.id }
        removedTabs.forEach { webTabDestroyer?.invoke(it) }
        updateWorkspace {
            it.copy(
                spaces = remainingSpaces,
                tabs = remainingTabs,
                activeSpaceId = nextSpace.id,
                activeTabId = nextTab.id,
            )
        }
    }

    fun loadDemoWorkspace() {
        val spaceId = _uiState.value.activeSpace.id
        val demo = repository.demoWorkspaceBookmarks(spaceId)
        updateWorkspace { ws ->
            val existingUrls = ws.bookmarks.map { it.url }.toSet()
            val merged = ws.bookmarks + demo.filter { it.url !in existingUrls }
            ws.copy(bookmarks = merged)
        }
        showToast("Demo Workspace loaded with Favorites, Read Later & Road Trip!")
    }

    // ---- Omnibox, Navigation & Slash Commands ----

    fun openOmnibox(initialText: String = "", forSplitPane: Boolean = false) {
        _uiState.update {
            it.copy(
                showOmnibox = true,
                omniboxInitialText = initialText,
                omniboxTargetSplitPane = forSplitPane,
                remoteSuggestions = emptyList(),
            )
        }
    }

    fun closeOmnibox() {
        _uiState.update { it.copy(showOmnibox = false, remoteSuggestions = emptyList()) }
    }

    fun fetchAutocomplete(query: String) {
        suggestJob?.cancel()
        val s = _uiState.value.workspace.settings
        if (!s.autotypeEnabled || query.trim().length < 2 || query.trim().startsWith("/")) {
            _uiState.update { it.copy(remoteSuggestions = emptyList()) }
            return
        }
        suggestJob = viewModelScope.launch {
            delay(180)
            val list = AutotypeEngine.fetchRemoteSuggestions(query, s.defaultSearchEngine)
            _uiState.update { it.copy(remoteSuggestions = list) }
        }
    }

    fun submitInput(rawInput: String, targetSplitPane: Boolean = false) {
        val trimmed = rawInput.trim()
        closeOmnibox()
        if (trimmed.isEmpty()) return

        if (trimmed.startsWith("/")) {
            handleSlashCommand(trimmed.lowercase())
            return
        }

        val settings = _uiState.value.workspace.settings
        val resolved = UrlClassifier.resolveNavigationTarget(
            rawInput = trimmed,
            engine = settings.defaultSearchEngine,
            customTemplate = settings.customSearchTemplate,
            httpsFirst = settings.httpsFirst,
            stripTrackers = settings.stripClickTrackers,
        )
        navigateActiveTab(resolved, targetSplitPane)
    }

    private fun handleSlashCommand(cmd: String) {
        when {
            cmd.startsWith("/shield") -> _uiState.update { it.copy(showShieldInspector = true) }
            cmd.startsWith("/manage") -> openManagement(ManagementSection.SHIELD)
            cmd.startsWith("/settings") -> openManagement(ManagementSection.SETTINGS_AI)
            cmd.startsWith("/id") -> setShowIdCardModal(true)
            cmd.startsWith("/setup") -> openSetupWizard(0)
            cmd.startsWith("/ai") -> openAiSheet()
            cmd.startsWith("/spaces") -> setShowSpaceColorStudio(true)
            cmd.startsWith("/tabs") -> setShowTabsSheet(true)
            cmd.startsWith("/split") -> toggleSplitView()
            cmd.startsWith("/update") -> {
                setShowUpdateSheet(true)
                checkForUpdates(userInitiated = true)
            }
            cmd.startsWith("/bookmarks") -> openManagement(ManagementSection.BOOKMARKS)
            cmd.startsWith("/history") -> openManagement(ManagementSection.HISTORY)
            cmd.startsWith("/downloads") -> openManagement(ManagementSection.DOWNLOADS)
            cmd.startsWith("/passwords") -> openManagement(ManagementSection.PASSWORDS)
            cmd.startsWith("/scripts") -> openManagement(ManagementSection.EXTENSIONS)
            cmd.startsWith("/demo") -> loadDemoWorkspace()
            cmd.startsWith("/private") -> {
                val priv = _uiState.value.workspace.spaces.firstOrNull { it.isPrivate }
                if (priv != null) {
                    switchSpace(priv.id)
                    newTab("brex://home")
                } else {
                    createSpace("Incognito", "P", "#C1575C", isPrivate = true)
                }
            }
            cmd.startsWith("/new-tab") -> newTab("brex://home")
            else -> showToast("Unknown command: $cmd")
        }
    }

    fun navigateActiveTab(url: String, inSplitPane: Boolean = false) {
        val cleanUrl = if (_uiState.value.workspace.settings.stripClickTrackers) {
            ClickTrackerStripper.strip(url)
        } else url
        val activeTabId = _uiState.value.activeTab.id
        if (!cleanUrl.startsWith("brex://", ignoreCase = true)) {
            val paneKey = if (inSplitPane) "${activeTabId}_split" else "${activeTabId}_main"
            webUrlInvalidator?.invoke(paneKey)
        }
        updateWorkspace { ws ->
            ws.copy(
                tabs = ws.tabs.map { t ->
                    if (t.id != activeTabId) t
                    else if (inSplitPane) {
                        t.copy(splitSecondaryUrl = cleanUrl, isSleeping = false, lastActiveAt = System.currentTimeMillis())
                    } else {
                        t.copy(
                            url = cleanUrl,
                            title = UrlClassifier.extractHost(cleanUrl).ifBlank { "Loading…" },
                            isSleeping = false,
                            blockedCount = 0,
                            isLoading = !cleanUrl.startsWith("brex://"),
                            progress = if (cleanUrl.startsWith("brex://")) 100 else 15,
                            lastActiveAt = System.currentTimeMillis(),
                        )
                    }
                }
            )
        }
    }

    fun goHome() {
        val activeTabId = _uiState.value.activeTab.id
        webTabDestroyer?.invoke(activeTabId)
        updateWorkspace { ws ->
            ws.copy(
                tabs = ws.tabs.map { t ->
                    if (t.id != activeTabId) t
                    else t.copy(url = "brex://home", title = "Home", isLoading = false, progress = 0, blockedCount = 0)
                }
            )
        }
    }

    // ---- Tab Management, Sleep, Pin, Split View ----

    fun setShowTabsSheet(show: Boolean) {
        _uiState.update { it.copy(showTabsSheet = show) }
    }

    fun setShowQuickActionsSheet(show: Boolean) {
        _uiState.update { it.copy(showQuickActionsSheet = show) }
    }

    fun switchAdjacentTab(delta: Int): Boolean {
        val state = _uiState.value
        val tabs = state.spaceTabs
        if (tabs.size <= 1 || delta == 0) return false
        val currentIdx = tabs.indexOfFirst { it.id == state.activeTab.id }
        if (currentIdx < 0) return false
        val targetIdx = (currentIdx + delta).coerceIn(0, tabs.lastIndex)
        if (targetIdx == currentIdx) return false
        selectTab(tabs[targetIdx].id)
        return true
    }

    fun newTab(url: String = "brex://home") {
        val space = _uiState.value.activeSpace
        val tab = BrowserTab(
            id = "tab-${UUID.randomUUID().toString().take(8)}",
            spaceId = space.id,
            title = if (url == "brex://home") "Home" else UrlClassifier.extractHost(url).ifBlank { "New Tab" },
            url = url,
            isPrivate = space.isPrivate,
        )
        updateWorkspace { ws ->
            ws.copy(tabs = ws.tabs + tab, activeTabId = tab.id)
        }
    }

    fun selectTab(tabId: String) {
        val target = _uiState.value.workspace.tabs.find { it.id == tabId } ?: return
        updateWorkspace { ws ->
            ws.copy(
                activeSpaceId = target.spaceId,
                activeTabId = tabId,
                tabs = ws.tabs.map {
                    if (it.id == tabId) it.copy(isSleeping = false, lastActiveAt = System.currentTimeMillis())
                    else it
                },
            )
        }
        _uiState.update { it.copy(showTabsSheet = false) }
    }

    fun closeTab(tabId: String) {
        val ws = _uiState.value.workspace
        val closing = ws.tabs.find { it.id == tabId } ?: return
        if (!closing.isHome && !closing.isPrivate) {
            _uiState.update {
                it.copy(
                    closedTabs = (listOf(ClosedTabSnapshot(closing.title, closing.url, closing.spaceId)) + it.closedTabs).take(15)
                )
            }
        }
        var remaining = ws.tabs.filterNot { it.id == tabId }
        val activeSpace = ws.activeSpaceId
        if (remaining.none { it.spaceId == activeSpace }) {
            val priv = ws.spaces.find { it.id == activeSpace }?.isPrivate == true
            remaining = remaining + BrowserTab(
                id = "tab-${UUID.randomUUID().toString().take(8)}",
                spaceId = activeSpace,
                title = "Home",
                url = "brex://home",
                isPrivate = priv,
            )
        }
        val nextActive = if (ws.activeTabId == tabId) {
            remaining.last { it.spaceId == activeSpace }.id
        } else ws.activeTabId
        webTabDestroyer?.invoke(tabId)
        updateWorkspace {
            val nextTs = if (!closing.isHome && !closing.isPrivate) withTombstone(it, "tab", closing.id) else it.tombstones
            it.copy(tabs = remaining, activeTabId = nextActive, tombstones = nextTs)
        }

        if (closing.isPrivate && remaining.none { it.isPrivate }) {
            CookieManager.getInstance().removeSessionCookies(null)
        }
    }

    fun reopenLastClosedTab() {
        val snap = _uiState.value.closedTabs.firstOrNull() ?: return
        _uiState.update { it.copy(closedTabs = it.closedTabs.drop(1)) }
        val restored = BrowserTab(
            id = "tab-${UUID.randomUUID().toString().take(8)}",
            spaceId = snap.spaceId,
            title = snap.title,
            url = snap.url,
        )
        updateWorkspace { ws ->
            ws.copy(tabs = ws.tabs + restored, activeSpaceId = snap.spaceId, activeTabId = restored.id)
        }
    }

    fun togglePinTab(tabId: String) {
        updateWorkspace { ws ->
            ws.copy(tabs = ws.tabs.map { if (it.id == tabId) it.copy(isPinned = !it.isPinned) else it })
        }
    }

    fun toggleMuteTab(tabId: String) {
        updateWorkspace { ws ->
            ws.copy(tabs = ws.tabs.map { if (it.id == tabId) it.copy(isMuted = !it.isMuted) else it })
        }
    }

    fun toggleDesktopModeForActiveTab() {
        val activeId = _uiState.value.activeTab.id
        updateWorkspace { ws ->
            ws.copy(tabs = ws.tabs.map { if (it.id == activeId) it.copy(desktopMode = !it.desktopMode) else it })
        }
    }

    fun sleepInactiveTabs() {
        val activeId = _uiState.value.activeTab.id
        val sleptIds = mutableListOf<String>()
        updateWorkspace { ws ->
            ws.copy(
                tabs = ws.tabs.map { t ->
                    if (t.id != activeId && !t.isPinned && !t.isHome && !t.isSleeping) {
                        sleptIds += t.id
                        t.copy(isSleeping = true, isLoading = false)
                    } else t
                }
            )
        }
        sleptIds.forEach { webTabDestroyer?.invoke(it) }
        showToast(if (sleptIds.isNotEmpty()) "Put ${sleptIds.size} idle tab(s) to sleep to save RAM" else "No eligible active web tabs to sleep")
    }

    fun toggleSplitView() {
        val t = _uiState.value.activeTab
        if (t.isSplitActive) {
            updateWorkspace { ws ->
                ws.copy(tabs = ws.tabs.map { if (it.id == t.id) it.copy(splitSecondaryUrl = null) else it })
            }
            showToast("Split View closed")
        } else {
            val defaultSplit = if (t.isHome) "https://en.wikipedia.org" else "https://duckduckgo.com"
            updateWorkspace { ws ->
                ws.copy(tabs = ws.tabs.map { if (it.id == t.id) it.copy(splitSecondaryUrl = defaultSplit, splitRatio = 0.5f) else it })
            }
            showToast("Split View active — tap second bar to navigate")
        }
    }

    fun updateSplitRatio(ratio: Float) {
        val activeId = _uiState.value.activeTab.id
        updateWorkspace { ws ->
            ws.copy(tabs = ws.tabs.map { if (it.id == activeId) it.copy(splitRatio = ratio.coerceIn(0.25f, 0.75f)) else it })
        }
    }

    fun onWebPageStarted(tabId: String, url: String) {
        updateWorkspace { ws ->
            ws.copy(
                tabs = ws.tabs.map {
                    if (it.id == tabId) it.copy(url = url, isLoading = true, progress = 12, blockedCount = 0)
                    else it
                }
            )
        }
    }

    fun onWebPageProgress(tabId: String, progress: Int) {
        _uiState.update { state ->
            state.copy(
                workspace = state.workspace.copy(
                    tabs = state.workspace.tabs.map {
                        if (it.id == tabId) it.copy(progress = progress, isLoading = progress < 100)
                        else it
                    }
                )
            )
        }
    }

    fun onWebPageFinished(tabId: String, url: String, title: String, canBack: Boolean, canForward: Boolean) {
        val cleanTitle = title.trim().ifBlank { UrlClassifier.extractHost(url).ifBlank { url } }
        val activeSpace = _uiState.value.activeSpace
        updateWorkspace { ws ->
            val updatedTabs = ws.tabs.map {
                if (it.id == tabId) {
                    it.copy(
                        url = url,
                        title = cleanTitle,
                        canGoBack = canBack,
                        canGoForward = canForward,
                        isLoading = false,
                        progress = 100,
                        lastActiveAt = System.currentTimeMillis(),
                    )
                } else it
            }
            val updatedHistory = if (!activeSpace.isPrivate && !url.startsWith("brex://") && url.startsWith("http")) {
                val host = UrlClassifier.extractHost(url)
                val existing = ws.history.firstOrNull { it.url == url }
                val entry = existing?.copy(
                    title = cleanTitle,
                    visitedAt = System.currentTimeMillis(),
                    visitCount = existing.visitCount + 1,
                ) ?: HistoryEntry(
                    id = "hist-${UUID.randomUUID().toString().take(8)}",
                    title = cleanTitle,
                    url = url,
                    domain = host,
                    spaceId = activeSpace.id,
                )
                listOf(entry) + ws.history.filterNot { it.url == url }.take(399)
            } else ws.history

            ws.copy(tabs = updatedTabs, history = updatedHistory)
        }
    }

    // ---- Shield & Ad Blocker + Management ----

    fun onRequestBlocked(tabId: String, requestUrl: String, verdict: BlockVerdict) {
        val evt = BlockedEvent(
            id = UUID.randomUUID().toString().take(8),
            host = verdict.host,
            url = requestUrl,
            category = verdict.category,
            tabId = tabId,
        )
        _uiState.update { state ->
            val ws = state.workspace
            val updatedWs = ws.copy(
                settings = ws.settings.copy(
                    totalBlockedLifetime = ws.settings.totalBlockedLifetime + 1,
                    estimatedBytesSaved = ws.settings.estimatedBytesSaved + 28_672L,
                ),
                tabs = ws.tabs.map { t ->
                    if (t.id == tabId) t.copy(blockedCount = t.blockedCount + 1) else t
                },
            )
            state.copy(
                workspace = updatedWs,
                blockedEvents = (listOf(evt) + state.blockedEvents).take(160),
            )
        }
    }

    fun setShowShieldInspector(show: Boolean) {
        _uiState.update { it.copy(showShieldInspector = show) }
    }

    fun setShieldLevel(level: ShieldLevel) = updateSettings { it.copy(shieldLevel = level) }

    fun toggleWhitelistForHost(host: String) {
        val clean = host.trim().lowercase().removePrefix("www.")
        if (clean.isEmpty()) return
        updateSettings { s ->
            val exists = s.whitelistedHosts.any { it.equals(clean, ignoreCase = true) }
            val next = if (exists) s.whitelistedHosts.filterNot { it.equals(clean, ignoreCase = true) }
            else s.whitelistedHosts + clean
            s.copy(whitelistedHosts = next)
        }
    }

    fun addCustomBlockedDomain(domain: String) {
        val clean = domain.trim().lowercase().removePrefix("https://").removePrefix("http://").substringBefore("/")
        if (clean.isEmpty()) return
        updateSettings { s ->
            if (clean in s.customBlockedDomains) s
            else s.copy(customBlockedDomains = s.customBlockedDomains + clean)
        }
        showToast("Added $clean to custom blocklist")
    }

    fun removeCustomBlockedDomain(domain: String) {
        updateSettings { s -> s.copy(customBlockedDomains = s.customBlockedDomains - domain) }
    }

    // ---- Bookmarks, History, Downloads ----

    fun toggleBookmarkForCurrentTab() {
        val t = _uiState.value.activeTab
        if (t.isHome) return
        val existing = _uiState.value.workspace.bookmarks.find { it.url == t.url }
        if (existing != null) {
            updateWorkspace { ws -> ws.copy(bookmarks = ws.bookmarks.filterNot { it.id == existing.id }) }
            showToast("Removed from Bookmarks")
        } else {
            val item = BookmarkItem(
                id = "bm-${UUID.randomUUID().toString().take(8)}",
                title = t.title.ifBlank { t.url },
                url = t.url,
                folder = "Bookmarks",
                spaceId = t.spaceId,
            )
            updateWorkspace { ws -> ws.copy(bookmarks = listOf(item) + ws.bookmarks) }
            showToast("Saved bookmark")
        }
    }

    fun saveToReadLater(title: String, url: String) {
        if (url.startsWith("brex://")) return
        val item = BookmarkItem(
            id = "rl-${UUID.randomUUID().toString().take(8)}",
            title = title.ifBlank { url },
            url = url,
            folder = "Read Later",
            spaceId = _uiState.value.activeSpace.id,
        )
        updateWorkspace { ws ->
            ws.copy(bookmarks = listOf(item) + ws.bookmarks.filterNot { it.url == url && it.folder == "Read Later" })
        }
        showToast("Saved to Read Later")
    }

    fun toggleBookmarkFavorite(id: String) {
        updateWorkspace { ws ->
            ws.copy(bookmarks = ws.bookmarks.map { if (it.id == id) it.copy(isFavorite = !it.isFavorite) else it })
        }
    }

    fun deleteBookmark(id: String) {
        updateWorkspace { ws ->
            val victim = ws.bookmarks.find { it.id == id }
            val nextTs = victim?.let { withTombstone(ws, "bookmark", it.url) } ?: ws.tombstones
            ws.copy(bookmarks = ws.bookmarks.filterNot { it.id == id }, tombstones = nextTs)
        }
    }

    fun addBookmarkManual(title: String, url: String, folder: String, isFav: Boolean) {
        val cleanUrl = UrlClassifier.tryNormalizeNavigableUrl(url, true) ?: return
        val item = BookmarkItem(
            id = "bm-${UUID.randomUUID().toString().take(8)}",
            title = title.trim().ifBlank { UrlClassifier.extractHost(cleanUrl) },
            url = cleanUrl,
            folder = folder.trim().ifBlank { "Bookmarks" },
            spaceId = _uiState.value.activeSpace.id,
            isFavorite = isFav,
        )
        updateWorkspace { ws -> ws.copy(bookmarks = listOf(item) + ws.bookmarks) }
    }

    fun clearHistory(olderThanMs: Long? = null) {
        if (olderThanMs == null) {
            updateWorkspace { it.copy(history = emptyList()) }
            showToast("History cleared")
        } else {
            val cutoff = System.currentTimeMillis() - olderThanMs
            updateWorkspace { it.copy(history = it.history.filter { h -> h.visitedAt < cutoff }) }
            showToast("Recent history cleared")
        }
    }

    fun deleteHistoryEntry(id: String) {
        updateWorkspace { ws ->
            val victim = ws.history.find { it.id == id }
            val nextTs = victim?.let { withTombstone(ws, "history", it.url) } ?: ws.tombstones
            ws.copy(history = ws.history.filterNot { it.id == id }, tombstones = nextTs)
        }
    }

    fun enqueueDownload(context: Context, url: String, userAgent: String, contentDisposition: String, mimeType: String, contentLength: Long) {
        val trimmedUrl = url.trim()
        val low = trimmedUrl.lowercase()
        if (low.startsWith("blob:") || low.startsWith("data:") || (!low.startsWith("http://") && !low.startsWith("https://"))) {
            showToast("In-page blob/data downloads must be exported directly from the page.")
            return
        }
        val guessedName = android.webkit.URLUtil.guessFileName(trimmedUrl, contentDisposition, mimeType).ifBlank { "download.bin" }
        var sysId = -1L
        runCatching {
            val dm = context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
            val req = DownloadManager.Request(Uri.parse(trimmedUrl))
                .setMimeType(mimeType)
                .addRequestHeader("User-Agent", userAgent)
                .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, guessedName)
            sysId = dm.enqueue(req)
        }
        val entry = DownloadEntry(
            id = "dl-${UUID.randomUUID().toString().take(8)}",
            fileName = guessedName,
            url = trimmedUrl,
            mimeType = mimeType,
            bytesTotal = contentLength,
            status = if (sysId >= 0) "Downloading" else "Failed",
            systemDownloadId = sysId,
        )
        updateWorkspace { ws -> ws.copy(downloads = listOf(entry) + ws.downloads) }
        showToast(if (sysId >= 0) "Downloading $guessedName" else "Download could not be queued for $guessedName")
    }

    fun cancelDownload(context: Context, dl: DownloadEntry) {
        if (dl.systemDownloadId >= 0L) {
            runCatching {
                val dm = context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
                dm.remove(dl.systemDownloadId)
            }
        }
        updateWorkspace { ws ->
            ws.copy(
                downloads = ws.downloads.map {
                    if (it.id == dl.id) it.copy(status = "Cancelled") else it
                },
            )
        }
        showToast("Download cancelled")
    }

    fun removeDownloadRecord(context: Context, dl: DownloadEntry) {
        if (dl.status.equals("Downloading", ignoreCase = true) && dl.systemDownloadId >= 0L) {
            runCatching {
                val dm = context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
                dm.remove(dl.systemDownloadId)
            }
        }
        updateWorkspace { ws -> ws.copy(downloads = ws.downloads.filterNot { it.id == dl.id }) }
    }

    fun openDocumentUri(context: Context, uri: Uri) {
        _uiState.update { it.copy(documentLoading = true) }
        viewModelScope.launch {
            val res = DocumentEngine.openUri(context, uri)
            res.onSuccess { doc ->
                _uiState.update {
                    it.copy(
                        documentLoading = false,
                        activeDocument = doc,
                        lastExtractedBody = doc.rawText,
                    )
                }
            }.onFailure { err ->
                _uiState.update {
                    it.copy(
                        documentLoading = false,
                        toastMessage = err.message ?: "Unable to open document",
                    )
                }
            }
        }
    }

    fun closeDocumentReader() {
        _uiState.update { it.copy(activeDocument = null, documentLoading = false) }
    }

    fun openDownloadEntry(context: Context, dl: DownloadEntry) {
        val dm = context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
        val dmUri = if (dl.systemDownloadId >= 0L) runCatching { dm.getUriForDownloadedFile(dl.systemDownloadId) }.getOrNull() else null
        val fallbackFile = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), dl.fileName)
        val targetUri = dmUri ?: if (fallbackFile.exists()) {
            runCatching {
                androidx.core.content.FileProvider.getUriForFile(
                    context,
                    "${context.packageName}.fileprovider",
                    fallbackFile,
                )
            }.getOrNull()
        } else null
        if (targetUri == null) {
            showToast("Downloaded file not ready yet in Downloads.")
            return
        }
        if (DocumentEngine.isSupportedDocumentNameOrMime(dl.fileName, dl.mimeType)) {
            closeManagement()
            openDocumentUri(context, targetUri)
        } else {
            runCatching {
                val viewIntent = android.content.Intent(android.content.Intent.ACTION_VIEW).apply {
                    setDataAndType(targetUri, dl.mimeType.ifBlank { "*/*" })
                    addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
                context.startActivity(viewIntent)
            }.onFailure { showToast("No app found to open ${dl.fileName}") }
        }
    }

    // ---- Userscripts / Extensions, Site Permissions & Cache Cleaner ----

    fun toggleUserscript(id: String) {
        updateWorkspace { ws ->
            ws.copy(userscripts = ws.userscripts.map { if (it.id == id) it.copy(enabled = !it.enabled) else it })
        }
    }

    fun addCustomUserscript(name: String, description: String, matchPattern: String, jsCode: String, cssCode: String) {
        if (name.isBlank()) return
        val rule = UserscriptRule(
            id = "usr-${UUID.randomUUID().toString().take(8)}",
            name = name.trim(),
            description = description.trim().ifBlank { "Custom user extension" },
            matchPattern = matchPattern.trim().ifBlank { "*" },
            jsCode = jsCode.trim(),
            cssCode = cssCode.trim(),
            enabled = true,
            isBuiltIn = false,
        )
        updateWorkspace { ws -> ws.copy(userscripts = listOf(rule) + ws.userscripts) }
        showToast("Installed ${rule.name}")
    }

    fun deleteUserscript(id: String) {
        updateWorkspace { ws -> ws.copy(userscripts = ws.userscripts.filterNot { it.id == id && !it.isBuiltIn }) }
    }

    fun upsertSitePermission(rule: SitePermissionRule) {
        val normHost = UrlClassifier.extractHost(rule.host)
            .ifBlank { rule.host.trim().lowercase().removePrefix("www.") }
        if (normHost.isEmpty()) return
        val cleanRule = rule.copy(host = normHost)
        updateWorkspace { ws ->
            val rest = ws.sitePermissions.filterNot { it.host.equals(normHost, ignoreCase = true) }
            ws.copy(sitePermissions = listOf(cleanRule) + rest)
        }
    }

    fun deleteSitePermission(host: String) {
        updateWorkspace { ws -> ws.copy(sitePermissions = ws.sitePermissions.filterNot { it.host.equals(host, ignoreCase = true) }) }
    }

    fun refreshCacheStats() {
        _uiState.update { it.copy(cacheBytes = measureAppCacheBytes()) }
    }

    private fun measureAppCacheBytes(): Long {
        fun dirBytes(dir: File?): Long {
            if (dir == null || !dir.exists()) return 0L
            return dir.walkTopDown().filter { it.isFile }.sumOf { it.length() }
        }
        return dirBytes(app.cacheDir) + dirBytes(File(app.dataDir, "app_webview"))
    }

    fun clearWebCacheAndCookies(clearCookies: Boolean, clearSiteStorage: Boolean) {
        runCatching { app.cacheDir.deleteRecursively() }
        if (clearCookies) {
            CookieManager.getInstance().removeAllCookies(null)
            CookieManager.getInstance().flush()
        }
        if (clearSiteStorage) {
            WebStorage.getInstance().deleteAllData()
        }
        refreshCacheStats()
        showToast(if (clearCookies) "Cache, cookies & site storage cleared" else "Cache cleared")
    }

    // ---- Passwords Vault (Android Keystore Encrypted) ----

    fun setPasswordsUnlocked(unlocked: Boolean) {
        _uiState.update { it.copy(passwordsUnlocked = unlocked) }
    }

    fun addOrUpdatePassword(domain: String, title: String, username: String, password: String, notes: String = "") {
        val cleanDomain = domain.trim().lowercase().removePrefix("https://").removePrefix("http://").substringBefore("/")
        if (cleanDomain.isEmpty() || username.isBlank() || password.isEmpty()) return
        val item = PasswordCredential(
            id = "pw-${UUID.randomUUID().toString().take(8)}",
            domain = cleanDomain,
            title = title.trim().ifBlank { cleanDomain },
            username = username.trim(),
            password = password,
            notes = notes.trim(),
        )
        val next = listOf(item) + _uiState.value.passwords
        vault.savePasswords(next)
        _uiState.update { it.copy(passwords = next) }
        showToast("Saved login to AES-256 Vault")
    }

    fun deletePassword(id: String) {
        val victim = _uiState.value.passwords.find { it.id == id }
        val next = _uiState.value.passwords.filterNot { it.id == id }
        vault.savePasswords(next)
        _uiState.update { it.copy(passwords = next) }
        if (victim != null) {
            updateWorkspace { ws ->
                ws.copy(tombstones = withTombstone(ws, "cred", "${victim.domain.lowercase()}|${victim.username}"))
            }
        }
    }

    fun copyPasswordWithAutoClear(context: Context, password: String) {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        val clip = ClipData.newPlainText("Brexzen Password", password).apply {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                description.extras = PersistableBundle().apply {
                    putBoolean("android.content.extra.IS_SENSITIVE", true)
                }
            }
        }
        cm.setPrimaryClip(clip)
        val clearSecs = _uiState.value.workspace.settings.clipboardAutoClearSecs
        if (clearSecs > 0) {
            showToast("Copied password — clipboard auto-clears in ${clearSecs}s")
            viewModelScope.launch {
                delay(clearSecs * 1000L)
                val current = runCatching {
                    cm.primaryClip?.getItemAt(0)?.text?.toString()
                }.getOrNull()
                if (current == password) {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                        cm.clearPrimaryClip()
                    } else {
                        cm.setPrimaryClip(ClipData.newPlainText("", ""))
                    }
                }
            }
        } else {
            showToast("Copied password")
        }
    }

    // ---- Zero-Knowledge AWS Cloud Sync ----

    private fun buildCloudStatus(endpointFallback: String, syncing: Boolean, err: String?): CloudSyncStatus {
        val sess = cloudSession
        val customEp = endpointFallback.trim().trimEnd('/')
        val effectiveEp = sess?.endpoint?.ifBlank { null }
            ?: customEp.ifBlank { BuildConfig.CLOUD_SYNC_URL.ifBlank { "https://sync.brexzen.site" } }
        return CloudSyncStatus(
            configured = effectiveEp.isNotBlank(),
            signedIn = !sess?.idToken.isNullOrBlank(),
            pendingConfirmation = sess?.pendingConfirmation == true,
            envelopeInitialized = sess?.envelope != null,
            unlocked = unlockedCloudDek != null,
            syncing = syncing,
            email = sess?.email.orEmpty(),
            endpoint = effectiveEp,
            revision = sess?.revision ?: 0L,
            lastSynced = sess?.lastSyncedUtc,
            lastError = err,
            hasSecurityQuestions = sess?.securityQuestions?.isNotEmpty() == true,
            securityQuestions = sess?.securityQuestions ?: emptyList(),
            connectedDevices = sess?.connectedDevices ?: emptyList(),
            effectiveEndpoint = effectiveEp,
            hasCustomEndpoint = customEp.isNotEmpty(),
            deviceId = sess?.deviceId.orEmpty(),
            deviceName = sess?.deviceName.orEmpty(),
        )
    }

    private fun persistCloudSession(syncing: Boolean = false, err: String? = null) {
        val serialized = cloudSession?.let { cloudJson.encodeToString(it) }
        vault.saveCloudSessionJson(serialized)
        val ep = _uiState.value.workspace.settings.cloudSyncEndpoint
        _uiState.update { it.copy(cloudSyncStatus = buildCloudStatus(ep, syncing, err)) }
    }

    fun cloudRegister(endpoint: String, email: String, password: String) {
        val ep = endpoint.trim().trimEnd('/').ifBlank { _uiState.value.workspace.settings.cloudSyncEndpoint }
        if (endpoint.isNotBlank()) updateSettings { it.copy(cloudSyncEndpoint = ep) }
        _uiState.update { it.copy(cloudSyncStatus = buildCloudStatus(ep, syncing = true, err = null)) }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { CloudSyncEngine.registerAccount(ep, email, password) }.fold(
                onSuccess = { sess ->
                    cloudSession = sess
                    persistCloudSession()
                    if (!sess.pendingConfirmation) {
                        cloudSignIn(ep, email, password)
                    } else {
                        showToast("Verification code sent to ${sess.email}")
                    }
                },
                onFailure = { e -> persistCloudSession(err = e.message) },
            )
        }
    }

    fun cloudConfirm(endpoint: String, email: String, code: String, password: String) {
        val ep = endpoint.trim().trimEnd('/').ifBlank { _uiState.value.workspace.settings.cloudSyncEndpoint }
        _uiState.update { it.copy(cloudSyncStatus = buildCloudStatus(ep, syncing = true, err = null)) }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { CloudSyncEngine.confirmEmail(ep, email, code) }.fold(
                onSuccess = {
                    if (password.isNotBlank()) {
                        cloudSignIn(ep, email, password)
                    } else {
                        cloudSession = cloudSession?.copy(pendingConfirmation = false)
                        persistCloudSession()
                        showToast("Email verified — sign in to continue")
                    }
                },
                onFailure = { e -> persistCloudSession(err = e.message) },
            )
        }
    }

    fun cloudSignIn(endpoint: String, email: String, password: String) {
        val ep = endpoint.trim().trimEnd('/').ifBlank { _uiState.value.workspace.settings.cloudSyncEndpoint }
        if (endpoint.isNotBlank()) updateSettings { it.copy(cloudSyncEndpoint = ep) }
        _uiState.update { it.copy(cloudSyncStatus = buildCloudStatus(ep, syncing = true, err = null)) }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { CloudSyncEngine.signIn(ep, email, password) }.fold(
                onSuccess = { (sess, autoDek) ->
                    unlockedCloudDek?.fill(0)
                    unlockedCloudDek = autoDek
                    val finalSess = if (autoDek != null) {
                        runCatching { CloudSyncEngine.heartbeatAndListDevices(sess).first }.getOrDefault(sess)
                    } else sess
                    cloudSession = finalSess
                    persistCloudSession()
                    if (autoDek != null) {
                        updateSettings { it.copy(cloudSyncEnabled = true) }
                        cloudSyncNow()
                        showToast("Signed in — syncing History, Tabs, Passwords & Member ID…")
                    } else {
                        showToast(if (finalSess.envelope != null) "Signed in — unlock with Passphrase or Security Questions" else "Signed in — set up Security Questions & Cloud Vault")
                    }
                },
                onFailure = { e -> persistCloudSession(err = e.message) },
            )
        }
    }

    fun cloudSetupVault(
        masterPassphrase: String,
        rememberOnDevice: Boolean = true,
        questions: List<String> = emptyList(),
        answers: List<String> = emptyList(),
    ) {
        val sess = cloudSession ?: return
        _uiState.update { it.copy(cloudSyncStatus = buildCloudStatus(sess.endpoint, syncing = true, err = null)) }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                val (env, dek, code) = CloudSyncEngine.initializeEnvelope(masterPassphrase, KdfParams())
                CloudSyncEngine.uploadEnvelope(sess, env)
                val b64Dek = if (rememberOnDevice) java.util.Base64.getEncoder().encodeToString(dek) else null
                var nextSess = sess.copy(envelope = env, cachedDekB64 = b64Dek)
                if (questions.size >= 2 && answers.size == questions.size) {
                    nextSess = CloudSyncEngine.saveSecurityQuestions(nextSess, dek, questions, answers)
                }
                nextSess = runCatching { CloudSyncEngine.heartbeatAndListDevices(nextSess).first }.getOrDefault(nextSess)
                Triple(nextSess, dek, code)
            }.fold(
                onSuccess = { (nextSess, dek, code) ->
                    cloudSession = nextSess
                    unlockedCloudDek?.fill(0)
                    unlockedCloudDek = dek
                    _uiState.update { it.copy(cloudSaveCodeReveal = code) }
                    updateSettings { it.copy(cloudSyncEnabled = true) }
                    persistCloudSession()
                    cloudSyncNow()
                },
                onFailure = { e -> persistCloudSession(err = e.message) },
            )
        }
    }

    fun cloudResendCode(endpoint: String = "", email: String) {
        val ep = endpoint.trim().ifBlank { _uiState.value.workspace.settings.cloudSyncEndpoint }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { CloudSyncEngine.resendCode(ep, email) }.fold(
                onSuccess = { showToast("New 6-digit verification code sent to email") },
                onFailure = { e -> showToast("Resend failed: ${e.message}") },
            )
        }
    }

    fun cloudForgotPassword(endpoint: String = "", email: String) {
        val ep = endpoint.trim().ifBlank { _uiState.value.workspace.settings.cloudSyncEndpoint }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { CloudSyncEngine.sendForgotPasswordOtp(ep, email) }.fold(
                onSuccess = { dest -> showToast("Password reset OTP sent to $dest") },
                onFailure = { e -> persistCloudSession(err = e.message) },
            )
        }
    }

    fun cloudRecoverWithOtpAndSecQa(
        endpoint: String = "",
        email: String,
        otpCode: String,
        newPassword: String,
        answers: List<String>,
    ) {
        val ep = endpoint.trim().ifBlank { _uiState.value.workspace.settings.cloudSyncEndpoint }
        persistCloudSession(syncing = true, err = null)
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                CloudSyncEngine.recoverWithOtpAndSecQa(ep, email, otpCode, newPassword, answers)
            }.fold(
                onSuccess = { (sess, dek, unlocked) ->
                    unlockedCloudDek?.fill(0)
                    unlockedCloudDek = dek
                    val withDev = if (unlocked && dek != null) {
                        runCatching { CloudSyncEngine.heartbeatAndListDevices(sess).first }.getOrDefault(sess)
                    } else sess
                    cloudSession = withDev
                    if (unlocked && dek != null) {
                        updateSettings { it.copy(cloudSyncEnabled = true) }
                        persistCloudSession()
                        cloudSyncNow()
                        showToast("Account & Vault recovered! Syncing all data…")
                    } else {
                        persistCloudSession()
                        showToast("Password reset! Initialize cloud vault.")
                    }
                },
                onFailure = { e -> persistCloudSession(err = e.message) },
            )
        }
    }

    fun cloudSaveSecurityQuestions(questions: List<String>, answers: List<String>) {
        val sess = cloudSession ?: return
        val dek = unlockedCloudDek ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                CloudSyncEngine.saveSecurityQuestions(sess, dek, questions, answers)
            }.fold(
                onSuccess = { updated ->
                    cloudSession = updated
                    persistCloudSession()
                    showToast("Cloud Security Questions encrypted & saved")
                },
                onFailure = { e -> persistCloudSession(err = e.message) },
            )
        }
    }

    fun cloudRefreshDevices() {
        val sess = cloudSession ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { CloudSyncEngine.heartbeatAndListDevices(sess) }.onSuccess { (updated, _) ->
                cloudSession = updated
                persistCloudSession()
            }
        }
    }

    fun cloudRevokeDevice(deviceId: String) {
        val sess = cloudSession ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { CloudSyncEngine.revokeDevice(sess, deviceId) }.fold(
                onSuccess = { updated ->
                    cloudSession = updated
                    persistCloudSession()
                    showToast("Device removed from live sync")
                },
                onFailure = { e -> showToast("Revoke failed: ${e.message}") },
            )
        }
    }

    private fun startAutoCloudSyncLoop() {
        autoSyncJob?.cancel()
        autoSyncJob = viewModelScope.launch(Dispatchers.IO) {
            var lastPushedSeq = dirtySeq
            var dirtySinceMs: Long? = null
            var lastHeadMs = 0L
            var lastHeartbeatMs = 0L
            kotlinx.coroutines.delay(3000L)
            while (true) {
                kotlinx.coroutines.delay(1000L)
                val sess = cloudSession
                val dek = unlockedCloudDek
                val enabled = _uiState.value.workspace.settings.cloudSyncEnabled
                if (!enabled || sess == null || dek == null) {
                    dirtySinceMs = null
                    lastPushedSeq = dirtySeq
                    continue
                }
                val curSeq = dirtySeq
                if (curSeq != lastPushedSeq && dirtySinceMs == null) {
                    dirtySinceMs = System.currentTimeMillis()
                }
                var shouldSync = false
                val dSince = dirtySinceMs
                if (dSince != null && System.currentTimeMillis() - dSince >= 2000L) {
                    shouldSync = true
                    dirtySinceMs = null
                }
                val nowMs = System.currentTimeMillis()
                if (nowMs - lastHeartbeatMs >= 300_000L) {
                    lastHeartbeatMs = nowMs
                    runCatching { CloudSyncEngine.heartbeatAndListDevices(sess) }.onSuccess { (updated, _) ->
                        cloudSession = updated
                        persistCloudSession()
                    }
                }
                if (!shouldSync && nowMs - lastHeadMs >= 15_000L) {
                    lastHeadMs = nowMs
                    val remoteAhead = runCatching { CloudSyncEngine.checkHeadRevision(sess) }.getOrNull()
                    if (remoteAhead != null) {
                        shouldSync = true
                    }
                }
                if (shouldSync && !_uiState.value.cloudSyncStatus.syncing) {
                    performSyncPass(sess, dek)
                    lastPushedSeq = dirtySeq
                }
            }
        }
    }

    fun cloudUnlock(secret: String, useSaveCode: Boolean, rememberOnDevice: Boolean) {
        val sess = cloudSession ?: return
        val env = sess.envelope ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                val dek = if (useSaveCode) {
                    CloudSyncEngine.unlockWithSaveCode(env, secret)
                } else {
                    CloudSyncEngine.unlockWithPassphrase(env, secret)
                }
                val b64Dek = if (rememberOnDevice) java.util.Base64.getEncoder().encodeToString(dek) else null
                cloudSession = sess.copy(cachedDekB64 = b64Dek)
                unlockedCloudDek = dek
            }.fold(
                onSuccess = {
                    persistCloudSession()
                    cloudSyncNow()
                },
                onFailure = { e -> persistCloudSession(err = "Unlock failed: ${e.message}") },
            )
        }
    }

    fun ackCloudSaveCode() {
        _uiState.update { it.copy(cloudSaveCodeReveal = null) }
    }

    fun cloudSyncNow() {
        val sess = cloudSession ?: return
        val dek = unlockedCloudDek ?: return
        viewModelScope.launch(Dispatchers.IO) {
            performSyncPass(sess, dek, notifyUser = true)
        }
    }

    private fun performSyncPass(sess: CloudSyncSession, dek: ByteArray, notifyUser: Boolean = false) {
        _uiState.update { it.copy(cloudSyncStatus = buildCloudStatus(sess.endpoint, syncing = true, err = null)) }
        val st = _uiState.value
        val aiKeysMap = AiProviderKind.entries
            .mapNotNull { k -> vault.getAiKey(k).takeIf { it.isNotBlank() }?.let { k.name to it } }
            .toMap()
        runCatching {
            val hbSess = runCatching { CloudSyncEngine.heartbeatAndListDevices(sess).first }.getOrDefault(sess)
            CloudSyncEngine.syncWorkspace(hbSess, dek, st.workspace, st.passwords, aiKeysMap)
        }.fold(
            onSuccess = { (nextSess, remotePayload) ->
                cloudSession = nextSess
                if (remotePayload != null) {
                    applyCloudRemotePayload(remotePayload)
                }
                persistCloudSession()
                if (notifyUser) showToast("Cloud Sync up to date (rev #${nextSess.revision})")
            },
            onFailure = { e -> persistCloudSession(err = e.message) },
        )
    }

    private fun applyCloudRemotePayload(remote: com.brexther.brexsearch.core.MobileCloudPayload) {
        val mergedTombstones = (_uiState.value.workspace.tombstones + remote.tombstones)
            .distinctBy { "${it.kind}:${it.key.lowercase()}" }
            .takeLast(2000)
        val deadTabs = mergedTombstones.filter { it.kind == "tab" }.map { it.key }.toSet()
        val deadBms = mergedTombstones.filter { it.kind == "bookmark" }.map { it.key.lowercase() }.toSet()
        val deadHist = mergedTombstones.filter { it.kind == "history" }.map { it.key.lowercase() }.toSet()
        val deadCreds = mergedTombstones.filter { it.kind == "cred" }.map { it.key.lowercase() }.toSet()
        val deadAiKeys = mergedTombstones.filter { it.kind == "ai_key" }.map { it.key }.toSet()

        val s = _uiState.value.workspace.settings
        if (s.cloudSyncSpacesBookmarks || s.cloudSyncProfile || s.cloudSyncHistoryRules || remote.tombstones.isNotEmpty()) {
            updateWorkspace { ws ->
                var nextSettings = ws.settings
                if (s.cloudSyncProfile) {
                    remote.identity?.let { remId ->
                        if (ws.settings.identity.firstName.isBlank() && remId.firstName.isNotBlank()) {
                            nextSettings = nextSettings.copy(identity = remId, welcomed = true)
                        }
                    }
                }
                val mergedSpaces = if (s.cloudSyncSpacesBookmarks && !remote.spaces.isNullOrEmpty()) {
                    (ws.spaces + remote.spaces.filter { r -> ws.spaces.none { it.id == r.id } })
                } else ws.spaces
                val mergedBookmarks = (if (s.cloudSyncSpacesBookmarks && !remote.bookmarks.isNullOrEmpty()) {
                    ws.bookmarks + remote.bookmarks.filter { r -> ws.bookmarks.none { it.url == r.url } }
                } else ws.bookmarks).filterNot { it.url.lowercase() in deadBms }
                val mergedTabs = (if (s.cloudSyncSpacesBookmarks && !remote.tabs.isNullOrEmpty()) {
                    ws.tabs + remote.tabs.filterNot { it.isPrivate }.filter { rt -> ws.tabs.none { it.id == rt.id } }
                } else ws.tabs).filterNot { it.id in deadTabs }
                val mergedHistory = (if (s.cloudSyncHistoryRules && !remote.history.isNullOrEmpty()) {
                    (ws.history + remote.history.filter { r -> ws.history.none { it.url == r.url && it.visitedAt == r.visitedAt } })
                } else ws.history).filterNot { it.url.lowercase() in deadHist }.sortedByDescending { it.visitedAt }.take(500)
                ws.copy(
                    settings = nextSettings,
                    spaces = mergedSpaces,
                    bookmarks = mergedBookmarks,
                    tabs = mergedTabs,
                    history = mergedHistory,
                    tombstones = mergedTombstones,
                )
            }
        }
        if (s.cloudSyncPasswords) {
            val filteredLocal = _uiState.value.passwords.filterNot {
                "${it.domain.lowercase()}|${it.username.lowercase()}" in deadCreds
            }
            val addedRemote = remote.credentials.orEmpty().filter { rc ->
                val k = "${rc.domain.lowercase()}|${rc.username.lowercase()}"
                k !in deadCreds && filteredLocal.none { it.domain.equals(rc.domain, true) && it.username == rc.username }
            }
            val nextCreds = filteredLocal + addedRemote
            if (nextCreds.size != _uiState.value.passwords.size || addedRemote.isNotEmpty()) {
                vault.savePasswords(nextCreds)
                _uiState.update { it.copy(passwords = nextCreds) }
            }
            deadAiKeys.forEach { k ->
                runCatching { AiProviderKind.valueOf(k) }.getOrNull()?.let { vault.clearAiKey(it) }
            }
            remote.aiKeys?.forEach { (k, v) ->
                if (k !in deadAiKeys) {
                    val kind = runCatching { AiProviderKind.valueOf(k) }.getOrNull()
                    if (kind != null && !vault.hasAiKey(kind) && v.isNotBlank()) {
                        vault.setAiKey(kind, v)
                    }
                }
            }
        }
    }

    fun cloudLockVault() {
        unlockedCloudDek?.fill(0)
        unlockedCloudDek = null
        cloudSession = cloudSession?.copy(cachedDekB64 = null)
        _uiState.update { it.copy(passwordsUnlocked = false, cloudSaveCodeReveal = null) }
        persistCloudSession()
        showToast("Vault locked")
    }

    fun cloudSignOut() {
        unlockedCloudDek?.fill(0)
        unlockedCloudDek = null
        cloudSession = null
        _uiState.update { it.copy(cloudSaveCodeReveal = null) }
        persistCloudSession()
        showToast("Signed out of Cloud Sync")
    }

    // ---- AI Assistant & Vault Keys ----

    fun openAiSheet() {
        _uiState.update { it.copy(showAiSheet = true) }
    }

    fun closeAiSheet() {
        _uiState.update { it.copy(showAiSheet = false) }
    }

    fun updateExtractedBody(text: String) {
        _uiState.update { it.copy(lastExtractedBody = text) }
    }

    fun openReaderMode(title: String, url: String, body: String) {
        _uiState.update {
            it.copy(
                lastExtractedBody = body,
                readerDocument = ReaderDocument(title, url, body),
            )
        }
    }

    fun closeReaderMode() {
        _uiState.update { it.copy(readerDocument = null) }
    }

    fun saveAiApiKey(provider: AiProviderKind, rawKey: String) {
        vault.setAiKey(provider, rawKey)
        dirtySeq += 1L
        val has = vault.hasAiKey(provider)
        _uiState.update {
            it.copy(
                keySaveStatus = it.keySaveStatus + (provider to has),
                keyTestOutput = if (has) "${provider.label} key encrypted & saved in Android Keystore" else "${provider.label} key cleared",
            )
        }
    }

    fun clearAiApiKey(provider: AiProviderKind) {
        vault.clearAiKey(provider)
        updateWorkspace { ws ->
            ws.copy(tombstones = withTombstone(ws, "ai_key", provider.name))
        }
        _uiState.update {
            it.copy(
                keySaveStatus = it.keySaveStatus + (provider to false),
                keyTestOutput = "${provider.label} key cleared from vault",
            )
        }
    }

    fun maskedAiKey(provider: AiProviderKind): String = vault.maskedKey(provider)

    fun testAiConnection() {
        val s = _uiState.value.workspace.settings
        val provider = s.activeAiProvider
        val key = vault.getAiKey(provider)
        _uiState.update { it.copy(keyTestOutput = "Testing ${provider.label}…") }
        viewModelScope.launch {
            val res = AiAssistantEngine.ask(
                provider = provider,
                model = s.activeAiModel,
                apiKey = key,
                ollamaEndpoint = s.ollamaEndpoint,
                prompt = "Reply with only: Brexzen OK",
                pageTitle = "Diagnostics",
                pageUrl = "brex://diagnostics",
                pageText = "Connectivity check for Brexzen Search Android AI Vault.",
            )
            _uiState.update {
                it.copy(
                    keyTestOutput = if (res.isError) res.content else "Connected: ${res.providerLabel} responded cleanly."
                )
            }
        }
    }

    fun askAi(prompt: String, overrideBody: String? = null) {
        val clean = prompt.trim()
        if (clean.isEmpty()) return
        val tab = _uiState.value.activeTab
        val activeDoc = _uiState.value.activeDocument
        val s = _uiState.value.workspace.settings
        val provider = s.activeAiProvider
        val key = vault.getAiKey(provider)
        val bodyText = overrideBody ?: activeDoc?.rawText?.ifBlank { null } ?: _uiState.value.lastExtractedBody

        val userMsg = AiMessage(
            id = "u-${UUID.randomUUID().toString().take(8)}",
            isUser = true,
            content = clean,
        )
        _uiState.update {
            it.copy(
                aiMessages = it.aiMessages + userMsg,
                aiBusy = true,
            )
        }

        viewModelScope.launch {
            val res = AiAssistantEngine.ask(
                provider = provider,
                model = s.activeAiModel,
                apiKey = key,
                ollamaEndpoint = s.ollamaEndpoint,
                prompt = clean,
                pageTitle = activeDoc?.title ?: tab.title,
                pageUrl = activeDoc?.uri ?: tab.url,
                pageText = bodyText,
            )
            val botMsg = AiMessage(
                id = "a-${UUID.randomUUID().toString().take(8)}",
                isUser = false,
                content = res.content,
                providerLabel = res.providerLabel,
                isError = res.isError,
            )
            _uiState.update {
                it.copy(
                    aiMessages = it.aiMessages + botMsg,
                    aiBusy = false,
                )
            }
        }
    }

    fun clearAiConversation() {
        _uiState.update { it.copy(aiMessages = emptyList()) }
    }

    // ---- Management Hub, Find & Backup ----

    fun openManagement(section: ManagementSection = ManagementSection.SHIELD) {
        refreshCacheStats()
        _uiState.update {
            it.copy(
                showManagementHub = true,
                managementSection = section,
                showTabsSheet = false,
                showShieldInspector = false,
            )
        }
    }

    fun closeManagement() {
        _uiState.update { it.copy(showManagementHub = false) }
    }

    fun toggleFindInPage(show: Boolean? = null) {
        _uiState.update {
            val next = show ?: !it.findInPageVisible
            it.copy(findInPageVisible = next, findQuery = if (next) it.findQuery else "")
        }
    }

    fun updateFindQuery(q: String) {
        _uiState.update { it.copy(findQuery = q) }
    }

    fun exportWorkspaceJson(): String = repository.exportBackupJson(_uiState.value.workspace)

    fun importWorkspaceJson(raw: String): Boolean {
        if (raw.isBlank()) return false
        val imported = repository.importBackupJson(raw) ?: return false
        if (imported.spaces.isEmpty()) return false
        _uiState.value.workspace.tabs.forEach { webTabDestroyer?.invoke(it.id) }
        updateWorkspace { imported }
        showToast("Workspace backup imported cleanly")
        return true
    }

    fun buildAutotypeSuggestions(query: String) =
        AutotypeEngine.buildLocalSuggestions(
            rawQuery = query,
            bookmarks = _uiState.value.workspace.bookmarks,
            history = _uiState.value.workspace.history,
            engine = _uiState.value.workspace.settings.defaultSearchEngine,
            remoteSuggestions = _uiState.value.remoteSuggestions,
        )

    // ---- In-App GitHub Release Software Updater ----

    fun setShowUpdateSheet(show: Boolean) {
        _uiState.update { it.copy(showUpdateSheet = show) }
    }

    fun dismissUpdateBanner() {
        val avail = _uiState.value.updateState as? UpdateState.Available ?: return
        updateSettings { it.copy(dismissedUpdateVersion = avail.info.versionName) }
    }

    fun checkForUpdates(userInitiated: Boolean) {
        if (_uiState.value.updateState is UpdateState.Downloading) {
            if (userInitiated) setShowUpdateSheet(true)
            return
        }
        updateJob?.cancel()
        if (userInitiated) {
            _uiState.update { it.copy(updateState = UpdateState.Checking) }
        }
        updateJob = viewModelScope.launch {
            val result = AppUpdateManager.checkLatestRelease(
                currentVersion = currentAppVersion,
                preferDebug = BuildConfig.DEBUG,
            )
            result.fold(
                onSuccess = { info ->
                    if (info == null) {
                        if (userInitiated) {
                            _uiState.update { it.copy(updateState = UpdateState.UpToDate(currentAppVersion)) }
                        } else if (_uiState.value.updateState is UpdateState.Checking) {
                            _uiState.update { it.copy(updateState = UpdateState.Idle) }
                        }
                    } else {
                        _uiState.update { it.copy(updateState = UpdateState.Available(info)) }
                    }
                },
                onFailure = { err ->
                    if (userInitiated) {
                        _uiState.update {
                            it.copy(updateState = UpdateState.Error(err.message ?: "Unable to check GitHub Releases"))
                        }
                    }
                },
            )
        }
    }

    fun startUpdateDownload(infoOverride: ReleaseUpdateInfo? = null) {
        val info = infoOverride ?: when (val st = _uiState.value.updateState) {
            is UpdateState.Available -> st.info
            is UpdateState.ReadyToInstall -> st.info
            else -> return
        }
        if (_uiState.value.updateState is UpdateState.Downloading) return
        updateJob?.cancel()
        _uiState.update {
            it.copy(updateState = UpdateState.Downloading(info, progress = 0f, bytesDownloaded = 0L, totalBytes = info.apkSizeBytes))
        }
        updateJob = viewModelScope.launch {
            val res = AppUpdateManager.downloadUpdateApk(
                context = app,
                info = info,
                currentVersion = currentAppVersion,
            ) { progress, downloaded, total ->
                _uiState.update {
                    it.copy(
                        updateState = UpdateState.Downloading(
                            info = info,
                            progress = progress,
                            bytesDownloaded = downloaded,
                            totalBytes = total,
                        )
                    )
                }
            }
            res.fold(
                onSuccess = { file ->
                    _uiState.update { it.copy(updateState = UpdateState.ReadyToInstall(info, file.absolutePath)) }
                    showToast("Update v${info.versionName} downloaded — ready to install")
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(updateState = UpdateState.Error(err.message ?: "APK download failed", info.htmlUrl))
                    }
                },
            )
        }
    }

    fun installReadyUpdate(context: Context) {
        val ready = _uiState.value.updateState as? UpdateState.ReadyToInstall ?: return
        val started = AppUpdateManager.launchApkInstaller(context, File(ready.apkFilePath))
        if (!started) {
            showToast("Allow 'Install unknown apps' for Brexzen Search, then tap Install Update")
        }
    }
}
