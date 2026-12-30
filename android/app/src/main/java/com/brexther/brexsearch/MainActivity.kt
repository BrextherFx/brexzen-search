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
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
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
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.ArrowForward
import androidx.compose.material.icons.rounded.Add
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
import androidx.compose.ui.text.font.FontFamily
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
                                    cloudSyncStatus = state.cloudSyncStatus,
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
                    tabViewMode = settings.tabViewMode,
                    onChangeTabViewMode = { vm.setTabViewMode(it) },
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
                    cloudSyncStatus = state.cloudSyncStatus,
                    onCloudRegister = { e, p -> vm.cloudRegister("", e, p) },
                    onCloudConfirm = { e, c, p -> vm.cloudConfirm("", e, c, p) },
                    onCloudResend = { e -> vm.cloudResendCode("", e) },
                    onCloudSignIn = { e, p -> vm.cloudSignIn("", e, p) },
                    onCloudForgot = { e -> vm.cloudForgotPassword("", e) },
                    onCloudRecoverSecQa = { e, o, p, a -> vm.cloudRecoverWithOtpAndSecQa("", e, o, p, a) },
                    onCloudSetupVaultWithQuestions = { p, q, a -> vm.cloudSetupVault(p, true, q, a) },
                    onCloudSaveQuestions = { q, a -> vm.cloudSaveSecurityQuestions(q, a) },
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

    val capsuleBg = if (isDarkUi) Color(0xFF19191B) else Color(0xFFFFFFFF)
    val dockBg = if (isDarkUi) Color(0xFF0F0F10) else Color(0xFFFAFAFA)
    val capsuleInk = if (isDarkUi) Color(0xFFEDEDED) else Color(0xFF171717)
    val capsuleMuted = if (isDarkUi) Color(0xFF85858B) else Color(0xFF737373)
    val capsuleBorder = if (isDarkUi) Color(0x14EDEDED) else Color(0x14171717)
    val greenTint = if (isDarkUi) Color(0xFF4CC38A) else Color(0xFF16A34A)
    val displayLabel = when {
        tab.isHome -> "Search or enter URL"
        else -> UrlClassifier.extractHost(tab.url).ifBlank { tab.url }
    }
    val addressPillContent: @Composable () -> Unit = {
        Surface(
            color = capsuleBg,
            contentColor = capsuleInk,
            shape = RoundedCornerShape(14.dp),
            border = BorderStroke(1.dp, capsuleBorder),
            shadowElevation = if (isDarkUi) 0.dp else 2.dp,
            modifier = Modifier
                .fillMaxWidth()
                .height(44.dp)
                .draggable(
                    orientation = Orientation.Horizontal,
                    state = rememberDraggableState { delta -> dragOffsetX += delta },
                    onDragStopped = {
                        val threshPx = with(density) { 46.dp.toPx() }
                        if (dragOffsetX < -threshPx && onWalkTab(1)) {
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        } else if (dragOffsetX > threshPx && onWalkTab(-1)) {
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                        dragOffsetX = 0f
                    },
                )
                .clickable(onClick = onOpenOmnibox),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (tab.url.startsWith("https://")) {
                    Icon(
                        Icons.Rounded.Lock,
                        contentDescription = "HTTPS",
                        tint = greenTint,
                        modifier = Modifier.size(15.dp),
                    )
                } else {
                    Icon(
                        Icons.Rounded.Search,
                        contentDescription = "Search",
                        tint = capsuleMuted,
                        modifier = Modifier.size(16.dp),
                    )
                }
                Text(
                    text = displayLabel,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Normal,
                    color = if (tab.isHome) capsuleMuted else capsuleInk,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                if (!tab.isHome) {
                    Icon(
                        Icons.Rounded.Refresh,
                        contentDescription = "Reload",
                        tint = capsuleMuted,
                        modifier = Modifier
                            .size(18.dp)
                            .clickable(onClick = onReload),
                    )
                }
            }
        }
    }

    val bottomDockContent: @Composable () -> Unit = {
        Surface(
            color = dockBg,
            contentColor = capsuleInk,
            border = BorderStroke(0.8.dp, capsuleBorder),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp)
                    .padding(horizontal = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceEvenly,
            ) {
                IconButton(onClick = onBack, enabled = tab.canGoBack || !tab.isHome) {
                    Icon(
                        Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = "Back",
                        tint = if (tab.canGoBack || !tab.isHome) capsuleInk else capsuleMuted.copy(alpha = 0.45f),
                        modifier = Modifier.size(20.dp),
                    )
                }
                IconButton(onClick = onShieldClick) {
                    Box(contentAlignment = Alignment.TopEnd) {
                        Icon(
                            Icons.Rounded.Shield,
                            contentDescription = "Shield",
                            tint = if (shieldLevel == ShieldLevel.OFF) capsuleMuted else greenTint,
                            modifier = Modifier.size(20.dp),
                        )
                        if (tab.blockedCount > 0) {
                            Surface(
                                color = capsuleInk,
                                contentColor = dockBg,
                                shape = RoundedCornerShape(6.dp),
                                modifier = Modifier.offset(x = 6.dp, y = (-4).dp),
                            ) {
                                Text(
                                    text = tab.blockedCount.coerceAtMost(99).toString(),
                                    fontSize = 9.sp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Medium,
                                    modifier = Modifier.padding(horizontal = 3.dp),
                                )
                            }
                        }
                    }
                }
                IconButton(onClick = onNewTabQuick) {
                    Icon(
                        Icons.Rounded.Add,
                        contentDescription = "New Tab",
                        tint = capsuleInk,
                        modifier = Modifier.size(22.dp),
                    )
                }
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .size(44.dp)
                        .clickable(onClick = onTabsClick),
                ) {
                    Surface(
                        color = Color.Transparent,
                        contentColor = capsuleInk,
                        shape = RoundedCornerShape(6.dp),
                        border = BorderStroke(1.5.dp, capsuleInk),
                        modifier = Modifier.size(21.dp),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Text(
                                text = spaceTabCount.coerceAtMost(99).toString(),
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }
                IconButton(onClick = onOpenQuickActions) {
                    Icon(
                        Icons.Rounded.MoreHoriz,
                        contentDescription = "Menu",
                        tint = capsuleInk,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }
    }

    CompositionLocalProvider(LocalContentColor provides capsuleInk) {
        if (navLayout == NavigationLayout.TOP_CLASSIC) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(dockBg)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                addressPillContent()
                bottomDockContent()
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color.Transparent),
            ) {
                if (!tab.isHome) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 6.dp),
                    ) {
                        addressPillContent()
                    }
                }
                bottomDockContent()
            }
        }
    }
}
