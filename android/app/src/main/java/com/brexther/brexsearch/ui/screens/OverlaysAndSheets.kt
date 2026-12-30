package com.brexther.brexsearch.ui.screens

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.ArrowForward
import androidx.compose.material.icons.automirrored.rounded.MenuBook
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.automirrored.rounded.Undo
import androidx.compose.material.icons.automirrored.rounded.VolumeOff
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Badge
import androidx.compose.material.icons.rounded.Bedtime
import androidx.compose.material.icons.rounded.Bookmark
import androidx.compose.material.icons.rounded.BookmarkBorder
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.DesktopWindows
import androidx.compose.material.icons.rounded.GridView
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material.icons.rounded.Terminal
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.ViewAgenda
import androidx.compose.material.icons.rounded.ViewColumn
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.core.OmniboxSuggestion
import com.brexther.brexsearch.core.SuggestionKind
import com.brexther.brexsearch.core.UpdateState
import com.brexther.brexsearch.core.UrlClassifier
import com.brexther.brexsearch.model.AiMessage
import com.brexther.brexsearch.model.AiProviderKind
import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.BlockedEvent
import com.brexther.brexsearch.model.BookmarkItem
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.BrowserTab
import com.brexther.brexsearch.model.ShieldLevel
import com.brexther.brexsearch.model.TabViewMode
import com.brexther.brexsearch.viewmodel.ReaderDocument

@Composable
fun OmniboxOverlay(
    initialText: String,
    isSplitTarget: Boolean,
    buildSuggestions: (String) -> List<OmniboxSuggestion>,
    onQueryChange: (String) -> Unit,
    onSubmit: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var text by remember(initialText) { mutableStateOf(initialText) }
    val focusRequester = remember { FocusRequester() }
    val suggestions = remember(text, buildSuggestions) { buildSuggestions(text) }
    val autotypeHit = suggestions.firstOrNull { it.kind == SuggestionKind.AUTOTYPE_SITE }

    LaunchedEffect(Unit) {
        runCatching { focusRequester.requestFocus() }
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        Surface(
            modifier = Modifier.fillMaxSize(),
            color = MaterialTheme.colorScheme.background.copy(alpha = 0.96f),
            contentColor = MaterialTheme.colorScheme.onBackground,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .imePadding()
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = text,
                        onValueChange = {
                            text = it
                            onQueryChange(it)
                        },
                        placeholder = {
                            Text(if (isSplitTarget) "Search or URL for Split Pane…" else "Search web, type URL or /command…")
                        },
                        leadingIcon = { Icon(Icons.Rounded.Search, null) },
                        trailingIcon = {
                            if (text.isNotEmpty()) {
                                IconButton(onClick = { text = ""; onQueryChange("") }) {
                                    Icon(Icons.Rounded.Close, null)
                                }
                            }
                        },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                        keyboardActions = KeyboardActions(onGo = { onSubmit(text) }),
                        shape = RoundedCornerShape(18.dp),
                        modifier = Modifier.weight(1f).focusRequester(focusRequester),
                    )
                    TextButton(onClick = onDismiss) { Text("Cancel") }
                }

                if (autotypeHit != null) {
                    Surface(
                        color = MaterialTheme.colorScheme.primary.copy(alpha = 0.16f),
                        contentColor = MaterialTheme.colorScheme.primary,
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth().clickable {
                            text = autotypeHit.title
                            onQueryChange(autotypeHit.title)
                        },
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 9.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("Autotype → ${autotypeHit.title}", fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
                            Text("Tap to fill", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                }

                // Quick slash command pills (scrollable on narrow phones)
                LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    items(listOf("/shield", "/manage", "/ai", "/id", "/split", "/tabs", "/update")) { cmd ->
                        FilterChip(
                            selected = text.startsWith(cmd),
                            onClick = { onSubmit(cmd) },
                            label = { Text(cmd, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace) },
                        )
                    }
                }

                LazyColumn(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    items(suggestions, key = { it.id }) { sug ->
                        val icon = when (sug.kind) {
                            SuggestionKind.COMMAND -> Icons.Rounded.Terminal
                            SuggestionKind.BOOKMARK -> Icons.Rounded.Bookmark
                            SuggestionKind.HISTORY -> Icons.Rounded.History
                            else -> Icons.Rounded.Search
                        }
                        Surface(
                            color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.55f),
                            contentColor = MaterialTheme.colorScheme.onSurface,
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSubmit(sug.actionTarget) },
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 11.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Icon(icon, null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(18.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(sug.title, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text(sug.subtitle, fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TabsSwitcherSheet(
    spaces: List<BrowserSpace>,
    activeSpace: BrowserSpace,
    tabs: List<BrowserTab>,
    bookmarks: List<BookmarkItem>,
    activeTabId: String,
    canReopenClosed: Boolean,
    onDismiss: () -> Unit,
    onSelectSpace: (String) -> Unit,
    onSelectTab: (String) -> Unit,
    onNavigateFavorite: (String) -> Unit,
    onNewTab: (Boolean) -> Unit,
    onCloseTab: (String) -> Unit,
    onPinTab: (String) -> Unit,
    onMuteTab: (String) -> Unit,
    onSleepIdleTabs: () -> Unit,
    onReopenClosed: () -> Unit,
    onOpenColorStudio: () -> Unit,
    tabViewMode: TabViewMode = TabViewMode.CARD,
    onChangeTabViewMode: (TabViewMode) -> Unit = {},
    onManageSpaces: () -> Unit = {},
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val accentColor = Color(OkLabColor.parseArgb(activeSpace.accentHex))
    var query by remember { mutableStateOf("") }
    val pinnedTabs = tabs.filter { it.isPinned }
    val favBookmarks = bookmarks.filter {
        (it.isFavorite || it.folder.equals("Favorites", ignoreCase = true)) &&
            pinnedTabs.none { pt -> pt.url.equals(it.url, ignoreCase = true) }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surface,
        contentColor = MaterialTheme.colorScheme.onSurface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text("${tabs.size} Tabs · ${activeSpace.name}", fontWeight = FontWeight.Medium, fontSize = 16.sp)
                    Text("Search, switch views, or swipe tabs left to close", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = {
                        onChangeTabViewMode(if (tabViewMode == TabViewMode.CARD) TabViewMode.LIST else TabViewMode.CARD)
                    }) {
                        Icon(
                            if (tabViewMode == TabViewMode.CARD) Icons.Rounded.ViewAgenda else Icons.Rounded.GridView,
                            contentDescription = "Switch View",
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    if (canReopenClosed) {
                        IconButton(onClick = onReopenClosed) {
                            Icon(Icons.AutoMirrored.Rounded.Undo, contentDescription = "Reopen closed tab", modifier = Modifier.size(18.dp))
                        }
                    }
                    IconButton(onClick = onSleepIdleTabs) {
                        Icon(Icons.Rounded.Bedtime, contentDescription = "Sleep idle tabs", modifier = Modifier.size(18.dp))
                    }
                    IconButton(onClick = onManageSpaces) {
                        Icon(Icons.Rounded.Tune, contentDescription = "Manage spaces", modifier = Modifier.size(18.dp))
                    }
                }
            }

            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text("Search tabs") },
                leadingIcon = { Icon(Icons.Rounded.Search, null, modifier = Modifier.size(17.dp)) },
                trailingIcon = if (query.isNotBlank()) {
                    { IconButton(onClick = { query = "" }) { Icon(Icons.Rounded.Close, null, modifier = Modifier.size(16.dp)) } }
                } else null,
                singleLine = true,
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier.fillMaxWidth(),
            )

            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                items(spaces, key = { it.id }) { sp ->
                    val selected = sp.id == activeSpace.id
                    val dot = Color(OkLabColor.parseArgb(sp.accentHex))
                    FilterChip(
                        selected = selected,
                        onClick = { onSelectSpace(sp.id) },
                        leadingIcon = {
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(dot),
                            )
                        },
                        label = { Text(sp.name, fontSize = 12.sp) },
                    )
                }
            }

            // Search Browser–inspired Pinned Favorites letter strip
            if (pinnedTabs.isNotEmpty() || favBookmarks.isNotEmpty()) {
                LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    items(pinnedTabs, key = { "pin_${it.id}" }) { pt ->
                        val active = pt.id == activeTabId
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            modifier = Modifier.width(50.dp).clickable { onSelectTab(pt.id) },
                        ) {
                            Surface(
                                color = if (active) accentColor.copy(alpha = 0.22f) else MaterialTheme.colorScheme.surfaceVariant,
                                contentColor = accentColor,
                                border = BorderStroke(1.2.dp, if (active) accentColor else MaterialTheme.colorScheme.outline),
                                shape = RoundedCornerShape(14.dp),
                                modifier = Modifier.size(44.dp),
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Text(
                                        text = if (pt.isHome) "B" else pt.title.take(1).uppercase(),
                                        fontWeight = FontWeight.ExtraBold,
                                        fontSize = 16.sp,
                                    )
                                }
                            }
                            Spacer(Modifier.height(3.dp))
                            Text(pt.title, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                    items(favBookmarks.take(8), key = { "fav_${it.id}" }) { bm ->
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            modifier = Modifier.width(50.dp).clickable { onNavigateFavorite(bm.url) },
                        ) {
                            Surface(
                                color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.72f),
                                contentColor = accentColor,
                                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                                shape = RoundedCornerShape(14.dp),
                                modifier = Modifier.size(44.dp),
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Text(
                                        text = bm.title.take(1).uppercase(),
                                        fontWeight = FontWeight.ExtraBold,
                                        fontSize = 16.sp,
                                    )
                                }
                            }
                            Spacer(Modifier.height(3.dp))
                            Text(bm.title, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }

            val filteredTabs = tabs.filter { t ->
                query.isBlank() ||
                    t.title.contains(query.trim(), ignoreCase = true) ||
                    t.url.contains(query.trim(), ignoreCase = true)
            }

            if (tabViewMode == TabViewMode.CARD) {
                LazyColumn(
                    modifier = Modifier.fillMaxWidth().heightIn(min = 140.dp, max = 380.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(filteredTabs.chunked(2), key = { row -> row.joinToString(",") { it.id } }) { pair ->
                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            pair.forEach { tab ->
                                val isCurrent = tab.id == activeTabId
                                Surface(
                                    color = MaterialTheme.colorScheme.surfaceVariant,
                                    contentColor = MaterialTheme.colorScheme.onSurface,
                                    border = BorderStroke(
                                        1.dp,
                                        if (isCurrent) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
                                    ),
                                    shape = RoundedCornerShape(14.dp),
                                    modifier = Modifier
                                        .weight(1f)
                                        .height(126.dp)
                                        .clickable { onSelectTab(tab.id) },
                                ) {
                                    Column(
                                        modifier = Modifier.fillMaxSize().padding(10.dp),
                                        verticalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Row(
                                                modifier = Modifier.weight(1f),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                            ) {
                                                Text(
                                                    text = if (tab.isHome) "B" else tab.title.take(1).uppercase(),
                                                    fontSize = 11.sp,
                                                    fontFamily = FontFamily.Monospace,
                                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                )
                                                Text(
                                                    text = tab.title.ifBlank { "New Tab" },
                                                    fontSize = 12.5.sp,
                                                    fontWeight = FontWeight.Medium,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                            }
                                            IconButton(onClick = { onCloseTab(tab.id) }, modifier = Modifier.size(22.dp)) {
                                                Icon(Icons.Rounded.Close, contentDescription = "Close", modifier = Modifier.size(14.dp))
                                            }
                                        }
                                        Surface(
                                            color = MaterialTheme.colorScheme.surface,
                                            shape = RoundedCornerShape(8.dp),
                                            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                                            modifier = Modifier.fillMaxWidth().weight(1f).padding(vertical = 6.dp),
                                        ) {
                                            Column(
                                                modifier = Modifier.fillMaxSize().padding(8.dp),
                                                verticalArrangement = Arrangement.Center,
                                            ) {
                                                Text(
                                                    text = if (tab.isHome) "Start Page" else UrlClassifier.extractHost(tab.url).ifBlank { tab.url },
                                                    fontSize = 11.sp,
                                                    fontFamily = FontFamily.Monospace,
                                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                    maxLines = 2,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                            }
                                        }
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                                if (tab.isPrivate) Icon(Icons.Rounded.Lock, null, modifier = Modifier.size(12.dp))
                                                if (tab.isSleeping) Icon(Icons.Rounded.Bedtime, null, modifier = Modifier.size(12.dp))
                                                if (tab.isSplitActive) Icon(Icons.Rounded.ViewColumn, null, modifier = Modifier.size(12.dp))
                                            }
                                            Icon(
                                                Icons.Rounded.PushPin,
                                                contentDescription = "Pin",
                                                tint = if (tab.isPinned) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                                                modifier = Modifier.size(14.dp).clickable { onPinTab(tab.id) },
                                            )
                                        }
                                    }
                                }
                            }
                            if (pair.size == 1) Spacer(Modifier.weight(1f))
                        }
                    }
                }
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxWidth().heightIn(min = 140.dp, max = 380.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(filteredTabs, key = { it.id }) { tab ->
                        key(tab.id) {
                            val isCurrent = tab.id == activeTabId
                            val dismissState = rememberSwipeToDismissBoxState(
                                confirmValueChange = { v ->
                                    if (v == SwipeToDismissBoxValue.EndToStart) {
                                        onCloseTab(tab.id)
                                        true
                                    } else false
                                },
                            )

                            SwipeToDismissBox(
                                state = dismissState,
                                enableDismissFromStartToEnd = false,
                                enableDismissFromEndToStart = true,
                                backgroundContent = {
                                    Box(
                                        modifier = Modifier
                                            .fillMaxSize()
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(Color(0xFFE5484D).copy(alpha = 0.85f))
                                            .padding(horizontal = 18.dp),
                                        contentAlignment = Alignment.CenterEnd,
                                    ) {
                                        Icon(Icons.Rounded.Delete, contentDescription = "Close tab", tint = Color.White)
                                    }
                                },
                            ) {
                                Surface(
                                    color = MaterialTheme.colorScheme.surfaceVariant,
                                    contentColor = MaterialTheme.colorScheme.onSurface,
                                    border = BorderStroke(
                                        1.dp,
                                        if (isCurrent) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
                                    ),
                                    shape = RoundedCornerShape(12.dp),
                                    modifier = Modifier.fillMaxWidth().clickable { onSelectTab(tab.id) },
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(32.dp)
                                                .clip(RoundedCornerShape(8.dp))
                                                .background(MaterialTheme.colorScheme.surface),
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Text(
                                                text = if (tab.isHome) "B" else tab.title.take(1).uppercase(),
                                                fontWeight = FontWeight.Medium,
                                            )
                                        }
                                        Column(modifier = Modifier.weight(1f)) {
                                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                                Text(tab.title, fontWeight = FontWeight.Medium, fontSize = 13.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                                if (tab.isSleeping) Icon(Icons.Rounded.Bedtime, null, modifier = Modifier.size(12.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                                                if (tab.isPrivate) Icon(Icons.Rounded.Lock, null, modifier = Modifier.size(12.dp))
                                                if (tab.isSplitActive) Icon(Icons.Rounded.ViewColumn, null, modifier = Modifier.size(13.dp))
                                            }
                                            Text(
                                                text = if (tab.isHome) "Start Page" else UrlClassifier.extractHost(tab.url).ifBlank { tab.url },
                                                fontSize = 11.5.sp,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        IconButton(onClick = { onMuteTab(tab.id) }, modifier = Modifier.size(30.dp)) {
                                            Icon(
                                                if (tab.isMuted) Icons.AutoMirrored.Rounded.VolumeOff else Icons.AutoMirrored.Rounded.VolumeUp,
                                                null,
                                                modifier = Modifier.size(16.dp),
                                            )
                                        }
                                        IconButton(onClick = { onPinTab(tab.id) }, modifier = Modifier.size(30.dp)) {
                                            Icon(
                                                Icons.Rounded.PushPin,
                                                null,
                                                tint = if (tab.isPinned) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                                                modifier = Modifier.size(16.dp),
                                            )
                                        }
                                        IconButton(onClick = { onCloseTab(tab.id) }, modifier = Modifier.size(30.dp)) {
                                            Icon(Icons.Rounded.Close, null, modifier = Modifier.size(16.dp))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Bottom action pill bar matching reference (Private | + New Tab | Done)
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth(),
            ) {
                OutlinedButton(onClick = { onNewTab(true) }) {
                    Icon(Icons.Rounded.Lock, null, modifier = Modifier.size(15.dp))
                    Spacer(Modifier.width(5.dp))
                    Text("Private")
                }
                Button(onClick = { onNewTab(false) }, modifier = Modifier.weight(1f)) {
                    Icon(Icons.Rounded.Add, null, modifier = Modifier.size(17.dp))
                    Spacer(Modifier.width(5.dp))
                    Text("New Tab")
                }
                TextButton(onClick = onDismiss) {
                    Text("Done", fontWeight = FontWeight.Medium)
                }
            }
            Spacer(Modifier.height(6.dp))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PillQuickActionsSheet(
    tab: BrowserTab,
    isBookmarked: Boolean,
    onDismiss: () -> Unit,
    onBack: () -> Unit,
    onForward: () -> Unit,
    onReload: () -> Unit,
    onHome: () -> Unit,
    onShareUrl: () -> Unit,
    onPinTab: () -> Unit,
    onBookmarkToggle: () -> Unit,
    onReadLater: () -> Unit,
    onReaderMode: () -> Unit,
    onSplitToggle: () -> Unit,
    onFindInPage: () -> Unit,
    onDesktopToggle: () -> Unit,
    onDuskToggle: () -> Unit,
    onAiClick: () -> Unit,
    onShieldClick: () -> Unit,
    onColorStudio: () -> Unit,
    onMemberId: () -> Unit,
    onManageClick: () -> Unit,
    onOpenDocument: () -> Unit = {},
    onUpdateCheck: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surface,
        contentColor = MaterialTheme.colorScheme.onSurface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = if (tab.isHome) "Menu" else tab.title.ifBlank { UrlClassifier.extractHost(tab.url) },
                        fontWeight = FontWeight.Medium,
                        fontSize = 15.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = if (tab.isHome) "Brexzen Search" else UrlClassifier.extractHost(tab.url).ifBlank { tab.url },
                        fontSize = 11.5.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            // Transport bar: Back / Forward / Reload / Home / Share
            Surface(
                color = MaterialTheme.colorScheme.surfaceVariant,
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconButton(onClick = { onDismiss(); onBack() }, enabled = tab.canGoBack || !tab.isHome) {
                        Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back")
                    }
                    IconButton(onClick = { onDismiss(); onForward() }, enabled = tab.canGoForward) {
                        Icon(Icons.AutoMirrored.Rounded.ArrowForward, contentDescription = "Forward")
                    }
                    IconButton(onClick = { onDismiss(); onReload() }) {
                        Icon(Icons.Rounded.Refresh, contentDescription = "Reload")
                    }
                    IconButton(onClick = { onDismiss(); onHome() }) {
                        Icon(Icons.Rounded.Home, contentDescription = "Home")
                    }
                    IconButton(onClick = { onDismiss(); onShareUrl() }, enabled = !tab.isHome) {
                        Icon(Icons.Rounded.Share, contentDescription = "Share URL")
                    }
                }
            }

            val itemsList = listOf(
                Triple(Icons.Rounded.AutoAwesome, "Ask AI") { onDismiss(); onAiClick() },
                Triple(Icons.Rounded.Shield, "Shield") { onDismiss(); onShieldClick() },
                Triple(Icons.Rounded.ViewColumn, if (tab.isSplitActive) "Exit Split" else "Split View") { onDismiss(); onSplitToggle() },
                Triple(Icons.Rounded.PushPin, if (tab.isPinned) "Unpin" else "Pin Tab") { onDismiss(); onPinTab() },
                Triple(if (isBookmarked) Icons.Rounded.Bookmark else Icons.Rounded.BookmarkBorder, if (isBookmarked) "Saved" else "Bookmark") { onDismiss(); onBookmarkToggle() },
                Triple(Icons.AutoMirrored.Rounded.MenuBook, "Reader") { onDismiss(); onReaderMode() },
                Triple(Icons.Rounded.Description, "Documents") { onDismiss(); onOpenDocument() },
                Triple(Icons.Rounded.Search, "Find") { onDismiss(); onFindInPage() },
                Triple(Icons.Rounded.DesktopWindows, if (tab.desktopMode) "Mobile" else "Desktop") { onDismiss(); onDesktopToggle() },
                Triple(Icons.Rounded.Palette, "Theme") { onDismiss(); onColorStudio() },
                Triple(Icons.Rounded.Badge, "Member ID") { onDismiss(); onMemberId() },
                Triple(Icons.Rounded.Tune, "Settings") { onDismiss(); onManageClick() },
            )

            // Clean unbordered 4-column Action Grid matching Samsung/iOS browser kit reference
            itemsList.chunked(4).forEach { row ->
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    row.forEach { (icon, label, action) ->
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(12.dp))
                                .clickable(onClick = action)
                                .padding(vertical = 10.dp, horizontal = 4.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Surface(
                                color = MaterialTheme.colorScheme.surfaceVariant,
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.size(44.dp),
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Icon(icon, null, tint = MaterialTheme.colorScheme.onSurface, modifier = Modifier.size(19.dp))
                                }
                            }
                            Text(label, fontSize = 11.sp, fontWeight = FontWeight.Normal, textAlign = TextAlign.Center, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                    repeat(4 - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                OutlinedButton(onClick = { onDismiss(); onReadLater() }, modifier = Modifier.weight(1f), enabled = !tab.isHome) {
                    Text("Read Later", fontSize = 12.sp)
                }
                OutlinedButton(onClick = { onDismiss(); onDuskToggle() }, modifier = Modifier.weight(1f)) {
                    Text("Dark Pages", fontSize = 12.sp)
                }
                OutlinedButton(onClick = { onDismiss(); onUpdateCheck() }, modifier = Modifier.weight(1f)) {
                    Text("Updates", fontSize = 12.sp)
                }
            }
            Spacer(Modifier.height(6.dp))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AppUpdateSheet(
    currentVersion: String,
    updateState: UpdateState,
    onDismiss: () -> Unit,
    onCheckUpdates: () -> Unit,
    onStartDownload: () -> Unit,
    onInstallApk: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val context = LocalContext.current

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surface,
        contentColor = MaterialTheme.colorScheme.onSurface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 18.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Icon(Icons.Rounded.SystemUpdate, null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(26.dp))
                Column {
                    Text("Software Updates", fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
                    Text("Installed: v$currentVersion · GitHub Releases", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }

            when (updateState) {
                is UpdateState.Idle -> {
                    Text("Check GitHub Releases (BrextherFx/brexzen-search) for the latest verified Android build.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Button(onClick = onCheckUpdates, modifier = Modifier.fillMaxWidth()) {
                        Text("Check for Updates")
                    }
                }
                is UpdateState.Checking -> {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.4.dp)
                        Text("Checking latest GitHub release…", fontSize = 13.5.sp)
                    }
                }
                is UpdateState.UpToDate -> {
                    Surface(
                        color = Color(0x1E22C55E),
                        contentColor = Color(0xFF22C55E),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(modifier = Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Icon(Icons.Rounded.CheckCircle, null, tint = Color(0xFF22C55E))
                            Text("Brexzen Search v${updateState.currentVersion} is up to date.", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                        }
                    }
                    OutlinedButton(onClick = onCheckUpdates, modifier = Modifier.fillMaxWidth()) {
                        Text("Check Again")
                    }
                }
                is UpdateState.Available -> {
                    val info = updateState.info
                    Text("v$currentVersion → v${info.versionName} (${info.apkAssetName})", fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
                    Surface(
                        color = MaterialTheme.colorScheme.surfaceVariant,
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth().heightIn(max = 200.dp),
                    ) {
                        Text(
                            text = info.releaseNotes,
                            fontSize = 12.5.sp,
                            modifier = Modifier.verticalScroll(rememberScrollState()).padding(12.dp),
                        )
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        Button(onClick = onStartDownload, modifier = Modifier.weight(1f)) {
                            Text("Download APK (${"%.1f MB".format(info.apkSizeBytes / (1024.0 * 1024.0))})")
                        }
                        OutlinedButton(onClick = {
                            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(info.htmlUrl)))
                        }) {
                            Text("GitHub")
                        }
                    }
                }
                is UpdateState.Downloading -> {
                    Text("Downloading v${updateState.info.versionName}… ${(updateState.progress * 100).toInt()}%", fontWeight = FontWeight.SemiBold)
                    LinearProgressIndicator(
                        progress = { updateState.progress.coerceIn(0.02f, 1f) },
                        modifier = Modifier.fillMaxWidth().height(5.dp),
                    )
                    Text(
                        "${"%.1f".format(updateState.bytesDownloaded / (1024.0 * 1024.0))} MB / ${"%.1f".format(updateState.totalBytes / (1024.0 * 1024.0))} MB",
                        fontSize = 11.5.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                is UpdateState.ReadyToInstall -> {
                    Text("v${updateState.info.versionName} downloaded and verified cleanly.", fontWeight = FontWeight.Bold, color = Color(0xFF22C55E))
                    Button(onClick = onInstallApk, modifier = Modifier.fillMaxWidth()) {
                        Text("Install Update Now")
                    }
                }
                is UpdateState.Error -> {
                    Text(updateState.message, color = MaterialTheme.colorScheme.error, fontSize = 13.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        Button(onClick = onCheckUpdates, modifier = Modifier.weight(1f)) {
                            Text("Retry")
                        }
                        OutlinedButton(onClick = {
                            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(updateState.fallbackUrl)))
                        }) {
                            Text("Open Releases")
                        }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ShieldInspectorSheet(
    activeHost: String,
    tabBlockedCount: Int,
    settings: AppSettings,
    recentEvents: List<BlockedEvent>,
    onDismiss: () -> Unit,
    onChangeLevel: (ShieldLevel) -> Unit,
    onToggleWhitelistHost: (String) -> Unit,
    onOpenFullShieldManager: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val isWhitelisted = activeHost.isNotEmpty() && settings.whitelistedHosts.any { it.equals(activeHost, ignoreCase = true) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surface,
        contentColor = MaterialTheme.colorScheme.onSurface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 18.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Icon(Icons.Rounded.Shield, null, tint = Color(0xFF4CC38A), modifier = Modifier.size(20.dp))
                    Column {
                        Text("Brexzen Shield", fontWeight = FontWeight.Medium, fontSize = 16.sp)
                        Text(
                            if (activeHost.isBlank()) "Active across all tabs" else activeHost,
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                TextButton(onClick = onOpenFullShieldManager) { Text("Rules") }
            }

            // Compact reference card matching '27 Ads blocked on this site' + toggle
            Surface(
                color = MaterialTheme.colorScheme.surfaceVariant,
                shape = RoundedCornerShape(14.dp),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier.padding(14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Surface(
                        color = if (!isWhitelisted && settings.shieldLevel != ShieldLevel.OFF) Color(0x224CC38A) else MaterialTheme.colorScheme.surface,
                        shape = CircleShape,
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                        modifier = Modifier
                            .size(44.dp)
                            .clickable {
                                if (activeHost.isNotEmpty()) {
                                    onToggleWhitelistHost(activeHost)
                                } else {
                                    onChangeLevel(if (settings.shieldLevel == ShieldLevel.OFF) ShieldLevel.STANDARD else ShieldLevel.OFF)
                                }
                            },
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                Icons.Rounded.Shield,
                                contentDescription = "Toggle Shield",
                                tint = if (!isWhitelisted && settings.shieldLevel != ShieldLevel.OFF) Color(0xFF4CC38A) else MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Row(
                            verticalAlignment = Alignment.Bottom,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                text = tabBlockedCount.toString(),
                                fontSize = 26.sp,
                                fontWeight = FontWeight.Medium,
                                fontFamily = FontFamily.Monospace,
                            )
                            Text(
                                text = "Ads & trackers blocked on this site",
                                fontSize = 13.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.padding(bottom = 3.dp),
                            )
                        }
                        if (isWhitelisted || settings.shieldLevel == ShieldLevel.OFF) {
                            Text(
                                text = "Shield paused here — tap shield button to resume",
                                fontSize = 11.5.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                StatPillCard("This Page", "$tabBlockedCount", Modifier.weight(1f))
                StatPillCard("Lifetime", "${settings.totalBlockedLifetime}", Modifier.weight(1f))
                val savedMb = "%.1f MB".format(settings.estimatedBytesSaved / (1024.0 * 1024.0))
                StatPillCard("Saved", savedMb, Modifier.weight(1f))
            }

            if (activeHost.isNotEmpty()) {
                Surface(
                    color = MaterialTheme.colorScheme.surfaceVariant,
                    shape = RoundedCornerShape(12.dp),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                            Text("Protect $activeHost", fontWeight = FontWeight.Medium, fontSize = 13.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(if (isWhitelisted) "Site paused" else "Blocking ads & telemetry", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        Switch(
                            checked = !isWhitelisted && settings.shieldLevel != ShieldLevel.OFF,
                            onCheckedChange = { onToggleWhitelistHost(activeHost) },
                        )
                    }
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ShieldLevel.entries.forEach { lvl ->
                    FilterChip(
                        selected = settings.shieldLevel == lvl,
                        onClick = { onChangeLevel(lvl) },
                        label = { Text(lvl.label) },
                    )
                }
            }

            Text("Recent Blocked Requests", fontWeight = FontWeight.Medium, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            LazyColumn(
                modifier = Modifier.height(170.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (recentEvents.isEmpty()) {
                    item {
                        Text(
                            "No blocked requests on this page yet.",
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else {
                    items(recentEvents.take(25), key = { it.id }) { evt ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.6f))
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(evt.host, fontSize = 12.sp, fontFamily = FontFamily.Monospace, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(evt.category, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
        }
    }
}

@Composable
private fun StatPillCard(label: String, value: String, modifier: Modifier) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceVariant,
        shape = RoundedCornerShape(12.dp),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
        modifier = modifier,
    ) {
        Column(modifier = Modifier.padding(10.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(value, fontWeight = FontWeight.Medium, fontSize = 16.sp, fontFamily = FontFamily.Monospace, color = MaterialTheme.colorScheme.onSurface)
            Text(label, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun AiAssistantSheet(
    activeTab: BrowserTab,
    provider: AiProviderKind,
    messages: List<AiMessage>,
    busy: Boolean,
    onDismiss: () -> Unit,
    onRequestExtractAndAsk: (String) -> Unit,
    onClearChat: () -> Unit,
    onOpenAiSettings: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var input by remember { mutableStateOf("") }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surface,
        contentColor = MaterialTheme.colorScheme.onSurface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 8.dp)
                .imePadding(),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Icon(Icons.Rounded.AutoAwesome, null, tint = MaterialTheme.colorScheme.primary)
                    Column {
                        Text("Brexzen Search AI Assistant", fontWeight = FontWeight.SemiBold, fontSize = 17.sp)
                        Text("Engine: ${provider.label}", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
                Row {
                    TextButton(onClick = onClearChat) { Text("Clear") }
                    TextButton(onClick = onOpenAiSettings) { Text("Keys") }
                }
            }

            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("Summarize this page", "Key takeaways", "Explain simply", "Fact-check highlights").forEach { quick ->
                    FilterChip(
                        selected = false,
                        onClick = { onRequestExtractAndAsk(quick) },
                        label = { Text(quick, fontSize = 11.5.sp) },
                    )
                }
            }

            LazyColumn(
                modifier = Modifier.height(260.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (messages.isEmpty()) {
                    item {
                        Surface(
                            color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.6f),
                            contentColor = MaterialTheme.colorScheme.onSurface,
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                text = "Ask about \"${activeTab.title}\" — Local Offline Analyzer runs zero-config right now, or connect Gemini / OpenAI / Claude / Ollama in Keys.",
                                fontSize = 12.5.sp,
                                modifier = Modifier.padding(12.dp),
                            )
                        }
                    }
                } else {
                    items(messages, key = { it.id }) { m ->
                        Surface(
                            color = when {
                                m.isError -> Color(0x28EF4444)
                                m.isUser -> MaterialTheme.colorScheme.primary.copy(alpha = 0.2f)
                                else -> MaterialTheme.colorScheme.surfaceVariant
                            },
                            contentColor = MaterialTheme.colorScheme.onSurface,
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                                if (!m.isUser) {
                                    Text(m.providerLabel, fontSize = 10.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
                                }
                                Text(m.content, fontSize = 13.sp)
                            }
                        }
                    }
                }
                if (busy) {
                    item {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                            Text("Analyzing page context…", fontSize = 12.sp)
                        }
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = input,
                    onValueChange = { input = it },
                    placeholder = { Text("Ask anything about this page…") },
                    singleLine = true,
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier.weight(1f),
                )
                IconButton(
                    enabled = input.isNotBlank() && !busy,
                    onClick = {
                        val q = input
                        input = ""
                        onRequestExtractAndAsk(q)
                    },
                ) {
                    Icon(Icons.AutoMirrored.Rounded.Send, contentDescription = "Send")
                }
            }
            Spacer(Modifier.height(8.dp))
        }
    }
}

@Composable
fun ReaderModeDialog(
    doc: ReaderDocument,
    onDismiss: () -> Unit,
) {
    var fontScale by remember { mutableIntStateOf(16) }
    var sepia by remember { mutableStateOf(true) }
    val bg = if (sepia) Color(0xFFF6EFE2) else Color(0xFF0F1218)
    val ink = if (sepia) Color(0xFF231F1A) else Color(0xFFE8ECEF)

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        Surface(color = bg, contentColor = ink, modifier = Modifier.fillMaxSize()) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .padding(horizontal = 20.dp, vertical = 12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Reader Mode", fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        TextButton(onClick = { fontScale = (fontScale - 2).coerceAtLeast(13) }) { Text("A-") }
                        TextButton(onClick = { fontScale = (fontScale + 2).coerceAtMost(24) }) { Text("A+") }
                        TextButton(onClick = { sepia = !sepia }) { Text(if (sepia) "Dark" else "Sepia") }
                        IconButton(onClick = onDismiss) { Icon(Icons.Rounded.Close, null) }
                    }
                }

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(doc.title, fontSize = (fontScale + 7).sp, fontWeight = FontWeight.SemiBold, lineHeight = (fontScale + 12).sp)
                    Text(UrlClassifier.extractHost(doc.url), fontSize = 12.sp, color = ink.copy(alpha = 0.6f))
                    Text(
                        text = doc.body.ifBlank { "No article paragraphs extracted on this view." },
                        fontSize = fontScale.sp,
                        lineHeight = (fontScale * 1.55).sp,
                    )
                }
            }
        }
    }
}
