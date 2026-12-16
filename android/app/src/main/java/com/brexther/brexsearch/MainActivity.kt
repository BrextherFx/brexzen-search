package com.brexther.brexsearch

import android.content.Intent
import android.os.Bundle
import android.view.ViewGroup
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.ArrowForward
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DragHandle
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.MoreHoriz
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.fragment.app.FragmentActivity
import com.brexther.brexsearch.core.DocumentEngine
import com.brexther.brexsearch.core.UrlClassifier
import com.brexther.brexsearch.model.BrowserTab
import com.brexther.brexsearch.model.ManagementSection
import com.brexther.brexsearch.model.NavigationLayout
import com.brexther.brexsearch.model.ShieldLevel
import com.brexther.brexsearch.ui.browser.WebHostCallbacks
import com.brexther.brexsearch.ui.browser.WebViewHostManager
import com.brexther.brexsearch.ui.components.BrexMemberIdCard
import com.brexther.brexsearch.ui.components.MintedIdCelebrationOverlay
import com.brexther.brexsearch.ui.components.SetupGuideOverlay
import com.brexther.brexsearch.ui.components.SpaceColorStudioSheet
import com.brexther.brexsearch.ui.screens.AiAssistantSheet
import com.brexther.brexsearch.ui.screens.AppUpdateSheet
import com.brexther.brexsearch.ui.screens.DocumentReaderOverlay
import com.brexther.brexsearch.ui.screens.HomeScreen
import com.brexther.brexsearch.ui.screens.ManagementHubScreen
import com.brexther.brexsearch.ui.screens.OmniboxOverlay
import com.brexther.brexsearch.ui.screens.PillQuickActionsSheet
import com.brexther.brexsearch.ui.screens.ReaderModeDialog
import com.brexther.brexsearch.ui.screens.ShieldInspectorSheet
import com.brexther.brexsearch.ui.screens.TabsSwitcherSheet
import com.brexther.brexsearch.ui.theme.BrexSearchTheme
import com.brexther.brexsearch.viewmodel.BrowserUiState
import com.brexther.brexsearch.viewmodel.BrowserViewModel

class MainActivity : FragmentActivity() {
    private val vm: BrowserViewModel by viewModels()
    private lateinit var webHost: WebViewHostManager
    private val openDocLauncher = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            runCatching {
                contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            vm.openDocumentUri(this, uri)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        webHost = WebViewHostManager(
            appContext = applicationContext,
            callbacks = WebHostCallbacks(
                getSettings = { vm.uiState.value.workspace.settings },
                getSiteRules = { vm.uiState.value.workspace.sitePermissions },
                getUserscripts = { vm.uiState.value.workspace.userscripts },
                isDesktopMode = { tabId -> vm.uiState.value.workspace.tabs.find { it.id == tabId }?.desktopMode == true },
                isPrivateTab = { tabId -> vm.uiState.value.workspace.tabs.find { it.id == tabId }?.isPrivate == true },
                onPageStarted = { _, tabId, url -> vm.onWebPageStarted(tabId, url) },
                onProgressChanged = { tabId, progress -> vm.onWebPageProgress(tabId, progress) },
                onPageFinished = { _, tabId, url, title, back, fwd ->
                    vm.onWebPageFinished(tabId, url, title, back, fwd)
                },
                onRequestBlocked = { tabId, reqUrl, verdict ->
                    vm.onRequestBlocked(tabId, reqUrl, verdict)
                },
                onDownload = { url, ua, disp, mime, len ->
                    vm.enqueueDownload(this, url, ua, disp, mime, len)
                },
            ),
        )

        webHost.setRemoteDebuggingEnabled(
            BuildConfig.DEBUG || vm.uiState.value.workspace.settings.remoteDebuggingEnabled,
        )
        handleExternalIntent(intent)

        setContent {
            val state by vm.uiState.collectAsState()
            val sysDark = isSystemInDarkTheme()
            val snackbarHostState = remember { SnackbarHostState() }

            LaunchedEffect(state.toastMessage) {
                val msg = state.toastMessage ?: return@LaunchedEffect
                snackbarHostState.showSnackbar(msg)
                vm.clearToast()
            }

            LaunchedEffect(state.workspace.settings.remoteDebuggingEnabled) {
                webHost.setRemoteDebuggingEnabled(
                    BuildConfig.DEBUG || state.workspace.settings.remoteDebuggingEnabled,
                )
            }

            DisposableEffect(Unit) {
                vm.attachWebHost(
                    evaluator = { paneKey, script ->
                        val tabId = paneKey.removeSuffix("_main").removeSuffix("_split")
                        val tab = vm.uiState.value.workspace.tabs.find { it.id == tabId && !it.isPrivate }
                        if (webHost.getWebView(paneKey) == null && tab != null && !tab.isHome) {
                            webHost.ensureLoadedAndReady(tab.id, tab.url)
                        }
                        webHost.evaluateJs(paneKey, script)
                    },
                    reader = { paneKey ->
                        val tabId = paneKey.removeSuffix("_main").removeSuffix("_split")
                        val tab = vm.uiState.value.workspace.tabs.find { it.id == tabId && !it.isPrivate }
                        if (webHost.getWebView(paneKey) == null && tab != null && !tab.isHome) {
                            webHost.ensureLoadedAndReady(tab.id, tab.url)
                        }
                        webHost.extractPageSnapshot(paneKey)
                    },
                    onDestroyTab = { tabId -> webHost.destroyTab(tabId) },
                    onInvalidatePaneUrl = { paneKey -> webHost.invalidateLoadedUrl(paneKey) },
                )
                onDispose {
                    vm.detachWebHost()
                    webHost.detachActivityContexts()
                }
            }

            BrexSearchTheme(
                look = state.workspace.settings.look,
                homeTheme = state.workspace.settings.homeTheme,
                activeSpace = state.activeSpace,
                isSystemDark = sysDark,
            ) { isDarkUi, wash ->
                LaunchedEffect(isDarkUi) {
                    enableEdgeToEdge(
                        statusBarStyle = if (isDarkUi) {
                            SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
                        } else {
                            SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT)
                        },
                        navigationBarStyle = if (isDarkUi) {
                            SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
                        } else {
                            SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT)
                        },
                    )
                }
                BrexRootContainer(
                    state = state,
                    vm = vm,
                    webHost = webHost,
                    isDarkUi = isDarkUi,
                    washTop = Color(wash.topArgb),
                    washBottom = Color(wash.bottomArgb),
                    snackbarHostState = snackbarHostState,
                    onOpenDocumentPicker = { openDocLauncher.launch(DocumentEngine.SUPPORTED_PICKER_MIMES) },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        webHost.setRemoteDebuggingEnabled(
            BuildConfig.DEBUG || vm.uiState.value.workspace.settings.remoteDebuggingEnabled,
        )
        handleExternalIntent(intent)
    }

    private fun handleExternalIntent(intent: Intent?) {
        if (intent?.action == Intent.ACTION_VIEW) {
            val data = intent.data ?: return
            val scheme = data.scheme?.lowercase() ?: ""
            when {
                scheme == "http" || scheme == "https" -> vm.submitInput(data.toString())
                scheme == "content" || scheme == "file" -> vm.openDocumentUri(this, data)
            }
        }
    }

    override fun onDestroy() {
        if (isFinishing) {
            webHost.destroyAll()
        } else {
            webHost.detachActivityContexts()
        }
        super.onDestroy()
    }
}

@Composable
private fun BrexRootContainer(
    state: BrowserUiState,
    vm: BrowserViewModel,
    webHost: WebViewHostManager,
    isDarkUi: Boolean,
    washTop: Color,
    washBottom: Color,
    snackbarHostState: SnackbarHostState,
    onOpenDocumentPicker: () -> Unit,
) {
    val activeTab = state.activeTab
    val activeSpace = state.activeSpace
    val settings = state.workspace.settings
    val mainPaneKey = "${activeTab.id}_main"
    val splitPaneKey = "${activeTab.id}_split"
    val context = LocalContext.current

    val toggleSplitClean = {
        if (activeTab.isSplitActive) {
            webHost.destroyPane(splitPaneKey)
        }
        vm.toggleSplitView()
    }

    val shareActiveUrl = {
        if (!activeTab.isHome && activeTab.url.isNotBlank()) {
            val sendIntent = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_SUBJECT, activeTab.title)
                putExtra(Intent.EXTRA_TEXT, activeTab.url)
            }
            context.startActivity(Intent.createChooser(sendIntent, "Share Link"))
        }
    }

    BackHandler(enabled = true) {
        when {
            state.showAiSheet -> vm.closeAiSheet()
            state.activeDocument != null || state.documentLoading -> vm.closeDocumentReader()
            state.findInPageVisible -> {
                vm.toggleFindInPage(false)
                webHost.findInPage(mainPaneKey, "")
            }
            state.readerDocument != null -> vm.closeReaderMode()
            state.showUpdateSheet -> vm.setShowUpdateSheet(false)
            state.showQuickActionsSheet -> vm.setShowQuickActionsSheet(false)
            state.showManagementHub -> vm.closeManagement()
            state.showShieldInspector -> vm.setShowShieldInspector(false)
            state.showSpaceColorStudio -> vm.setShowSpaceColorStudio(false)
            state.showTabsSheet -> vm.setShowTabsSheet(false)
            state.showIdCardModal -> vm.setShowIdCardModal(false)
            !activeTab.isHome && webHost.goBack(mainPaneKey) -> Unit
            !activeTab.isHome -> vm.goHome()
        }
    }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        containerColor = Color.Transparent,
        contentColor = MaterialTheme.colorScheme.onBackground,
    ) { _ ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Brush.verticalGradient(listOf(washTop, washBottom)))
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            Column(modifier = Modifier.fillMaxSize()) {
                val barSlot: @Composable () -> Unit = {
                    BrowserNavBar(
                        tab = activeTab,
                        isDarkUi = isDarkUi,
                        navLayout = settings.navLayout,
                        spaceTabCount = state.spaceTabs.size,
                        shieldLevel = settings.shieldLevel,
                        onOpenOmnibox = { vm.openOmnibox(if (activeTab.isHome) "" else activeTab.url, false) },
                        onBack = { if (!webHost.goBack(mainPaneKey)) vm.goHome() },
                        onReload = { webHost.reload(mainPaneKey) },
                        onShieldClick = { vm.setShowShieldInspector(true) },
                        onTabsClick = { vm.setShowTabsSheet(true) },
                        onNewTabQuick = { vm.newTab("brex://home") },
                        onWalkTab = { delta -> vm.switchAdjacentTab(delta) },
                        onOpenQuickActions = { vm.setShowQuickActionsSheet(true) },
                    )
                }

                if (settings.navLayout == NavigationLayout.TOP_CLASSIC) {
                    barSlot()
                }

                if (state.findInPageVisible) {
                    Surface(color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxWidth()) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            OutlinedTextField(
                                value = state.findQuery,
                                onValueChange = { q ->
                                    vm.updateFindQuery(q)
                                    webHost.findInPage(mainPaneKey, q)
                                },
                                placeholder = { Text("Find on page…") },
                                singleLine = true,
                                modifier = Modifier.weight(1f),
                            )
                            IconButton(onClick = { webHost.findNext(mainPaneKey, false) }) {
                                Icon(Icons.AutoMirrored.Rounded.ArrowBack, null)
                            }
                            IconButton(onClick = { webHost.findNext(mainPaneKey, true) }) {
                                Icon(Icons.AutoMirrored.Rounded.ArrowForward, null)
                            }
                            IconButton(onClick = { vm.toggleFindInPage(false); webHost.findInPage(mainPaneKey, "") }) {
                                Icon(Icons.Rounded.Close, null)
                            }
                        }
                    }
                }

                if (!activeTab.isHome && activeTab.isLoading) {
                    LinearProgressIndicator(
                        progress = { (activeTab.progress / 100f).coerceIn(0.05f, 1f) },
                        modifier = Modifier.fillMaxWidth().height(2.5.dp),
                    )
                }

                // Main Content Area (+ Optional Mobile Split View)
                Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                    var splitContainerHeightPx by remember { mutableIntStateOf(1200) }
                    val currentRatio by rememberUpdatedState(activeTab.splitRatio)
                    val containerHeight by rememberUpdatedState(splitContainerHeightPx)

                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .onSizeChanged { splitContainerHeightPx = maxOf(400, it.height) },
                    ) {
                        val primaryWeight = if (activeTab.isSplitActive) activeTab.splitRatio else 1f
                        Box(modifier = Modifier.weight(primaryWeight).fillMaxWidth()) {
                            if (activeTab.isHome) {
                                HomeScreen(
                                    homeTheme = settings.homeTheme,
                                    isDarkUi = isDarkUi,
                                    activeSpace = activeSpace,
                                    identity = settings.identity,
                                    shieldLevel = settings.shieldLevel,
                                    totalBlockedLifetime = settings.totalBlockedLifetime,
                                    estimatedBytesSaved = settings.estimatedBytesSaved,
                                    bookmarks = state.workspace.bookmarks,
                                    updateState = state.updateState,
                                    dismissedUpdateVersion = settings.dismissedUpdateVersion,
                                    onOpenOmnibox = { vm.openOmnibox("", false) },
                                    onNavigate = { url -> vm.navigateActiveTab(url, false) },
                                    onOpenSpacesStudio = { vm.setShowSpaceColorStudio(true) },
                                    onOpenShieldInspector = { vm.setShowShieldInspector(true) },
                                    onOpenIdCard = { vm.setShowIdCardModal(true) },
                                    onOpenAi = { vm.openAiSheet() },
                                    onToggleSplit = toggleSplitClean,
                                    onOpenDocumentPicker = onOpenDocumentPicker,
                                    onOpenManage = { sec -> vm.openManagement(sec) },
                                    onOpenSetupGuide = { vm.openSetupWizard(0) },
                                    onOpenUpdateSheet = { vm.setShowUpdateSheet(true) },
                                    onDismissUpdate = { vm.dismissUpdateBanner() },
                                )
                            } else {
                                LiveWebViewport(
                                    webHost = webHost,
                                    paneKey = mainPaneKey,
                                    tabId = activeTab.id,
                                    targetUrl = activeTab.url,
                                    isSecondary = false,
                                )
                            }
                        }

                        val splitUrl = activeTab.splitSecondaryUrl
                        if (!splitUrl.isNullOrBlank()) {
                            // Draggable Split Divider + Secondary Bar
                            Surface(
                                color = MaterialTheme.colorScheme.surfaceVariant,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(34.dp)
                                    .pointerInput(activeTab.id) {
                                        detectVerticalDragGestures { change, dragAmount ->
                                            change.consume()
                                            val delta = dragAmount / containerHeight.toFloat()
                                            vm.updateSplitRatio(currentRatio + delta)
                                        }
                                    },
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxSize().padding(horizontal = 12.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        modifier = Modifier.weight(1f).clickable { vm.openOmnibox(splitUrl, forSplitPane = true) },
                                    ) {
                                        Icon(Icons.Rounded.DragHandle, null, modifier = Modifier.size(16.dp))
                                        Text(
                                            UrlClassifier.extractHost(splitUrl).ifBlank { splitUrl },
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    IconButton(onClick = toggleSplitClean, modifier = Modifier.size(26.dp)) {
                                        Icon(Icons.Rounded.Close, null, modifier = Modifier.size(16.dp))
                                    }
                                }
                            }

                            Box(modifier = Modifier.weight((1f - activeTab.splitRatio).coerceAtLeast(0.22f)).fillMaxWidth()) {
                                LiveWebViewport(
                                    webHost = webHost,
                                    paneKey = splitPaneKey,
                                    tabId = activeTab.id,
                                    targetUrl = splitUrl,
                                    isSecondary = true,
                                )
                            }
                        }
                    }
                }

                if (settings.navLayout == NavigationLayout.BOTTOM_ARC) {
                    barSlot()
                }
            }

            // Overlays & Sheets
            if (state.showOmnibox) {
                OmniboxOverlay(
                    initialText = state.omniboxInitialText,
                    isSplitTarget = state.omniboxTargetSplitPane,
                    buildSuggestions = { q -> vm.buildAutotypeSuggestions(q) },
                    onQueryChange = { q -> vm.fetchAutocomplete(q) },
                    onSubmit = { q -> vm.submitInput(q, state.omniboxTargetSplitPane) },
                    onDismiss = { vm.closeOmnibox() },
                )
            }

            if (state.showTabsSheet) {
                TabsSwitcherSheet(
                    spaces = state.workspace.spaces,
                    activeSpace = activeSpace,
                    tabs = state.spaceTabs,
                    bookmarks = state.workspace.bookmarks,
                    activeTabId = activeTab.id,
                    canReopenClosed = state.closedTabs.isNotEmpty(),
                    onDismiss = { vm.setShowTabsSheet(false) },
                    onSelectSpace = { vm.switchSpace(it) },
                    onSelectTab = { vm.selectTab(it) },
                    onNavigateFavorite = { url ->
                        vm.navigateActiveTab(url, false)
                        vm.setShowTabsSheet(false)
                    },
                    onNewTab = { priv ->
                        if (priv && !activeSpace.isPrivate) {
                            vm.createSpace("Incognito", "P", "#C1575C", isPrivate = true)
                        } else {
                            vm.newTab("brex://home")
                        }
                        vm.setShowTabsSheet(false)
                    },
                    onCloseTab = { tabId ->
                        webHost.destroyTab(tabId)
                        vm.closeTab(tabId)
                    },
                    onPinTab = { vm.togglePinTab(it) },
                    onMuteTab = { vm.toggleMuteTab(it) },
                    onSleepIdleTabs = {
                        val activeId = activeTab.id
                        state.workspace.tabs
                            .filter { it.id != activeId && !it.isPinned && !it.isHome && !it.isSleeping }
                            .forEach { webHost.destroyTab(it.id) }
                        vm.sleepInactiveTabs()
                    },
                    onReopenClosed = { vm.reopenLastClosedTab() },
                    onOpenColorStudio = { vm.setShowTabsSheet(false); vm.setShowSpaceColorStudio(true) },
                )
            }

            if (state.showQuickActionsSheet) {
                PillQuickActionsSheet(
                    tab = activeTab,
                    isBookmarked = state.workspace.bookmarks.any { it.url == activeTab.url },
                    onDismiss = { vm.setShowQuickActionsSheet(false) },
                    onBack = { if (!webHost.goBack(mainPaneKey)) vm.goHome() },
                    onForward = { webHost.goForward(mainPaneKey) },
                    onReload = { webHost.reload(mainPaneKey) },
                    onHome = { vm.goHome() },
                    onShareUrl = shareActiveUrl,
                    onPinTab = { vm.togglePinTab(activeTab.id) },
                    onBookmarkToggle = { vm.toggleBookmarkForCurrentTab() },
                    onReadLater = { vm.saveToReadLater(activeTab.title, activeTab.url) },
                    onReaderMode = {
                        webHost.extractPageContent(mainPaneKey) { title, url, body ->
                            vm.openReaderMode(title, url, body)
                        }
                    },
                    onSplitToggle = toggleSplitClean,
                    onFindInPage = { vm.toggleFindInPage(true) },
                    onDesktopToggle = {
                        vm.toggleDesktopModeForActiveTab()
                        webHost.reload(mainPaneKey)
                    },
                    onDuskToggle = {
                        vm.updateSettings { it.copy(darkenLightPages = !it.darkenLightPages) }
                        webHost.reload(mainPaneKey)
                    },
                    onAiClick = { vm.openAiSheet() },
                    onShieldClick = { vm.setShowShieldInspector(true) },
                    onColorStudio = { vm.setShowSpaceColorStudio(true) },
                    onMemberId = { vm.setShowIdCardModal(true) },
                    onManageClick = { vm.openManagement(ManagementSection.SHIELD) },
                    onOpenDocument = onOpenDocumentPicker,
                    onUpdateCheck = {
                        vm.setShowUpdateSheet(true)
                        vm.checkForUpdates(userInitiated = true)
                    },
                )
            }

            if (state.showUpdateSheet) {
                AppUpdateSheet(
                    currentVersion = BuildConfig.VERSION_NAME.substringBefore("-"),
                    updateState = state.updateState,
                    onDismiss = { vm.setShowUpdateSheet(false) },
                    onCheckUpdates = { vm.checkForUpdates(userInitiated = true) },
                    onStartDownload = { vm.startUpdateDownload() },
                    onInstallApk = { vm.installReadyUpdate(context) },
                )
            }

            if (state.showSpaceColorStudio) {
                SpaceColorStudioSheet(
                    spaces = state.workspace.spaces,
                    activeSpace = activeSpace,
                    currentLook = settings.look,
                    onDismiss = { vm.setShowSpaceColorStudio(false) },
                    onSwitchSpace = { vm.switchSpace(it) },
                    onCreateSpace = { name, emoji, hex, priv -> vm.createSpace(name, emoji, hex, priv) },
                    onUpdateSpaceAppearance = { hex, str -> vm.updateActiveSpaceAppearance(hex, str) },
                    onChangeLook = { vm.setLook(it) },
                )
            }

            if (state.showShieldInspector) {
                ShieldInspectorSheet(
                    activeHost = UrlClassifier.extractHost(activeTab.url),
                    tabBlockedCount = activeTab.blockedCount,
                    settings = settings,
                    recentEvents = state.blockedEvents,
                    onDismiss = { vm.setShowShieldInspector(false) },
                    onChangeLevel = { vm.setShieldLevel(it) },
                    onToggleWhitelistHost = { vm.toggleWhitelistForHost(it) },
                    onOpenFullShieldManager = { vm.openManagement(ManagementSection.SHIELD) },
                )
            }

            if (state.activeDocument != null || state.documentLoading) {
                DocumentReaderOverlay(
                    document = state.activeDocument,
                    loading = state.documentLoading,
                    isDarkUi = isDarkUi,
                    onDismiss = { vm.closeDocumentReader() },
                    onOpenAnother = onOpenDocumentPicker,
                    onAskAi = { vm.openAiSheet() },
                )
            }

            if (state.showAiSheet) {
                AiAssistantSheet(
                    activeTab = activeTab,
                    provider = settings.activeAiProvider,
                    messages = state.aiMessages,
                    busy = state.aiBusy,
                    onDismiss = { vm.closeAiSheet() },
                    onRequestExtractAndAsk = { prompt ->
                        val docBody = state.activeDocument?.rawText
                        if (!docBody.isNullOrBlank()) {
                            vm.askAi(prompt, docBody)
                        } else if (activeTab.isHome) {
                            vm.askAi(prompt, "")
                        } else {
                            webHost.extractPageContent(mainPaneKey) { _, _, body ->
                                vm.updateExtractedBody(body)
                                vm.askAi(prompt, body)
                            }
                        }
                    },
                    onClearChat = { vm.clearAiConversation() },
                    onOpenAiSettings = {
                        vm.closeAiSheet()
                        vm.openManagement(ManagementSection.SETTINGS_AI)
                    },
                )
            }

            if (state.showManagementHub) {
                ManagementHubScreen(
                    state = state,
                    vm = vm,
                    onClose = { vm.closeManagement() },
                )
            }

            state.readerDocument?.let { doc ->
                ReaderModeDialog(doc = doc, onDismiss = { vm.closeReaderMode() })
            }

            if (state.showIdCardModal) {
                Dialog(
                    onDismissRequest = { vm.setShowIdCardModal(false) },
                    properties = DialogProperties(usePlatformDefaultWidth = false),
                ) {
                    Surface(
                        color = Color(0xEA080A10),
                        contentColor = Color.White,
                        modifier = Modifier.fillMaxSize().clickable { vm.setShowIdCardModal(false) },
                    ) {
                        Column(
                            modifier = Modifier.fillMaxSize().padding(20.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            BrexMemberIdCard(
                                identity = settings.identity,
                                spaceName = activeSpace.name,
                                spaceHex = activeSpace.accentHex,
                                shieldEnabled = settings.shieldLevel != ShieldLevel.OFF,
                                aiEnabled = settings.aiEnabled,
                                preview = false,
                                cardWidth = 276.dp,
                                onVariantChange = { vm.toggleIdCardVariant(it) },
                                showControls = true,
                            )
                            Spacer(Modifier.height(14.dp))
                            Text("Tap outside card to close · Drag to tilt in 3D", fontSize = 11.5.sp, color = Color(0xFF94A3B8))
                        }
                    }
                }
            }

            if (state.showSetupWizard) {
                SetupGuideOverlay(
                    initialStep = state.setupInitialStep,
                    settings = settings,
                    activeSpace = activeSpace,
                    onSelectHomeTheme = { vm.setHomeTheme(it) },
                    onSelectLook = { vm.setLook(it) },
                    onSelectNavLayout = { vm.setNavLayout(it) },
                    onSelectSearchEngine = { vm.setSearchEngine(it) },
                    onLoadDemoWorkspace = { vm.loadDemoWorkspace() },
                    onUpdateShieldLevel = { vm.setShieldLevel(it) },
                    onToggleClickStripper = { v -> vm.updateSettings { it.copy(stripClickTrackers = v) } },
                    onToggleHttpsFirst = { v -> vm.updateSettings { it.copy(httpsFirst = v) } },
                    onToggleDusk = { v -> vm.updateSettings { it.copy(darkenLightPages = v) } },
                    onToggleAi = { v -> vm.updateSettings { it.copy(aiEnabled = v) } },
                    onPickSpaceColor = { hex -> vm.updateActiveSpaceAppearance(accentHex = hex) },
                    onSkip = { vm.skipSetupWizard() },
                    onMintAndFinish = { name, age, role -> vm.mintIdentityAndFinishSetup(name, age, role) },
                )
            }

            if (state.showMintedIdCelebration) {
                MintedIdCelebrationOverlay(
                    identity = settings.identity,
                    activeSpace = activeSpace,
                    shieldEnabled = settings.shieldLevel != ShieldLevel.OFF,
                    aiEnabled = settings.aiEnabled,
                    onVariantChange = { vm.toggleIdCardVariant(it) },
                    onDone = { vm.dismissMintedIdCelebration() },
                )
            }
        }
    }
}

@Composable
private fun LiveWebViewport(
    webHost: WebViewHostManager,
    paneKey: String,
    tabId: String,
    targetUrl: String,
    isSecondary: Boolean,
) {
    val context = LocalContext.current
    key(paneKey) {
        AndroidView(
            factory = {
                webHost.obtainWebView(context, paneKey, tabId, targetUrl, isSecondary).also { wv ->
                    (wv.parent as? ViewGroup)?.removeView(wv)
                    wv.layoutParams = ViewGroup.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT,
                    )
                }
            },
            update = { _ ->
                webHost.obtainWebView(context, paneKey, tabId, targetUrl, isSecondary)
            },
            onRelease = { wv ->
                (wv.parent as? ViewGroup)?.removeView(wv)
            },
            modifier = Modifier.fillMaxSize(),
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun BrowserNavBar(
    tab: BrowserTab,
    isDarkUi: Boolean,
    navLayout: NavigationLayout,
    spaceTabCount: Int,
    shieldLevel: ShieldLevel,
    onOpenOmnibox: () -> Unit,
    onBack: () -> Unit,
    onReload: () -> Unit,
    onShieldClick: () -> Unit,
    onTabsClick: () -> Unit,
    onNewTabQuick: () -> Unit,
    onWalkTab: (delta: Int) -> Boolean,
    onOpenQuickActions: () -> Unit,
) {
    val haptics = LocalHapticFeedback.current
    val density = LocalDensity.current
    var dragOffsetX by remember(tab.id) { mutableFloatStateOf(0f) }

    val capsuleBg = if (isDarkUi) Color(0xF0111115) else Color(0xFAFFFFFF)
    val capsuleInk = if (isDarkUi) Color(0xFFFAFAFA) else Color(0xFF09090B)
    val capsuleMuted = if (isDarkUi) Color(0xFFA1A1AA) else Color(0xFF52525B)
    val capsuleBorder = if (isDarkUi) Color(0xFF27272A) else Color(0xFFE4E4E7)
    val shieldGreen = if (isDarkUi) Color(0xFF4ADE80) else Color(0xFF16A34A)
    val shieldBg = if (shieldLevel == ShieldLevel.OFF) Color.Transparent else if (isDarkUi) Color(0x2622C55E) else Color(0x1C16A34A)
    val displayLabel = when {
        tab.isHome -> "Search or enter URL…"
        else -> UrlClassifier.extractHost(tab.url).ifBlank { tab.url }
    }

    CompositionLocalProvider(LocalContentColor provides capsuleInk) {
        Box(
            modifier = Modifier.fillMaxWidth(),
            contentAlignment = Alignment.Center,
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .widthIn(max = 620.dp)
                    .padding(
                        horizontal = 12.dp,
                        vertical = if (navLayout == NavigationLayout.BOTTOM_ARC) 8.dp else 6.dp,
                    ),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                AnimatedVisibility(visible = !tab.isHome && tab.canGoBack) {
                    Surface(
                        color = capsuleBg,
                        contentColor = capsuleInk,
                        shape = RoundedCornerShape(999.dp),
                        border = BorderStroke(1.dp, capsuleBorder),
                        shadowElevation = 8.dp,
                        modifier = Modifier.size(48.dp).clickable(onClick = onBack),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back", tint = capsuleInk, modifier = Modifier.size(18.dp))
                        }
                    }
                }

                // Search-Browser-inspired Gesture Floating Address Pill:
                // Tap -> Omnibox | Swipe L/R -> Walk tabs | Swipe Up -> Vertical Tab Sheet | Long-Press -> Quick Actions
                Surface(
                    color = capsuleBg,
                    contentColor = capsuleInk,
                    shape = RoundedCornerShape(999.dp),
                    border = BorderStroke(1.dp, capsuleBorder),
                    shadowElevation = 10.dp,
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp)
                    .graphicsLayer { translationX = dragOffsetX * 0.28f }
                    .combinedClickable(
                        onClick = onOpenOmnibox,
                        onLongClick = {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            onOpenQuickActions()
                        },
                    )
                    .pointerInput(tab.id, spaceTabCount) {
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            var totalDx = 0f
                            var totalDy = 0f
                            var lockedAxis = 0
                            var triggeredVert = false
                            val slop = viewConfiguration.touchSlop
                            val tabWalkThreshold = with(density) { 46.dp.toPx() }
                            val tabsSheetThreshold = with(density) { 40.dp.toPx() }

                            while (true) {
                                val event = awaitPointerEvent()
                                val change = event.changes.firstOrNull { it.id == down.id } ?: event.changes.firstOrNull()
                                if (change == null || !change.pressed) {
                                    if (lockedAxis == 1 && kotlin.math.abs(totalDx) >= tabWalkThreshold) {
                                        val walked = onWalkTab(if (totalDx < 0f) +1 else -1)
                                        if (walked) {
                                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                        }
                                    }
                                    dragOffsetX = 0f
                                    break
                                }
                                val delta = change.positionChange()
                                totalDx += delta.x
                                totalDy += delta.y
                                if (lockedAxis == 0 && (kotlin.math.abs(totalDx) > slop || kotlin.math.abs(totalDy) > slop)) {
                                    lockedAxis = if (kotlin.math.abs(totalDx) > kotlin.math.abs(totalDy)) 1 else 2
                                }
                                if (lockedAxis == 1 && spaceTabCount > 1) {
                                    change.consume()
                                    dragOffsetX = totalDx.coerceIn(-120f, 120f)
                                } else if (lockedAxis == 2 && totalDy < -tabsSheetThreshold && !triggeredVert) {
                                    change.consume()
                                    triggeredVert = true
                                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                    onTabsClick()
                                }
                            }
                        }
                    },
            ) {
                Box(modifier = Modifier.fillMaxSize()) {
                    // Subtle Aceternity accent top beam
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(1.dp)
                            .align(Alignment.TopCenter)
                            .background(
                                Brush.horizontalGradient(
                                    listOf(
                                        Color.Transparent,
                                        MaterialTheme.colorScheme.primary.copy(alpha = if (isDarkUi) 0.5f else 0.3f),
                                        Color.Transparent,
                                    ),
                                ),
                            ),
                    )

                    Row(
                        modifier = Modifier.fillMaxSize().padding(horizontal = 13.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            imageVector = if (tab.isPrivate) Icons.Rounded.Lock else Icons.Rounded.Search,
                            contentDescription = null,
                            tint = if (dragOffsetX != 0f) MaterialTheme.colorScheme.primary else capsuleMuted,
                            modifier = Modifier.size(16.dp),
                        )

                        Text(
                            text = displayLabel,
                            color = if (tab.isHome) capsuleMuted else capsuleInk,
                            fontSize = 13.5.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )

                        if (tab.isLoading) {
                            IconButton(onClick = onReload, modifier = Modifier.size(26.dp)) {
                                Icon(Icons.Rounded.Refresh, contentDescription = "Reload", tint = capsuleMuted, modifier = Modifier.size(15.dp))
                            }
                        }

                        Surface(
                            color = shieldBg,
                            contentColor = if (shieldLevel == ShieldLevel.OFF) capsuleMuted else shieldGreen,
                            shape = RoundedCornerShape(999.dp),
                            modifier = Modifier.clip(RoundedCornerShape(999.dp)).clickable(onClick = onShieldClick),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 7.dp, vertical = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Icon(
                                    Icons.Rounded.Shield,
                                    contentDescription = "Shield",
                                    tint = if (shieldLevel == ShieldLevel.OFF) capsuleMuted else shieldGreen,
                                    modifier = Modifier.size(14.dp),
                                )
                                if (tab.blockedCount > 0) {
                                    Text(
                                        text = "${tab.blockedCount}",
                                        color = shieldGreen,
                                        fontSize = 11.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                }
                            }
                        }
                    }

                    if (!tab.isHome && tab.isLoading) {
                        LinearProgressIndicator(
                            progress = { (tab.progress / 100f).coerceIn(0.08f, 1f) },
                            modifier = Modifier.fillMaxWidth().height(2.dp).align(Alignment.BottomCenter),
                            color = MaterialTheme.colorScheme.primary,
                            trackColor = Color.Transparent,
                        )
                    }
                }
            }

            // Tab Count Pill (Tap -> Vertical Tab Sheet | Long-press -> New Tab)
            Surface(
                color = capsuleBg,
                contentColor = capsuleInk,
                shape = RoundedCornerShape(999.dp),
                border = BorderStroke(1.dp, capsuleBorder),
                shadowElevation = 8.dp,
                modifier = Modifier
                    .height(48.dp)
                    .combinedClickable(
                        onClick = onTabsClick,
                        onLongClick = {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            onNewTabQuick()
                        },
                    ),
            ) {
                Box(
                    modifier = Modifier.padding(horizontal = 14.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "$spaceTabCount",
                        color = capsuleInk,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }

            // Quick Actions Capsule
            Surface(
                color = capsuleBg,
                contentColor = capsuleInk,
                shape = RoundedCornerShape(999.dp),
                border = BorderStroke(1.dp, capsuleBorder),
                shadowElevation = 8.dp,
                modifier = Modifier.size(48.dp).clickable(onClick = onOpenQuickActions),
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(Icons.Rounded.MoreHoriz, contentDescription = "Actions", tint = capsuleInk, modifier = Modifier.size(19.dp))
                }
            }
        }
        }
    }
}
