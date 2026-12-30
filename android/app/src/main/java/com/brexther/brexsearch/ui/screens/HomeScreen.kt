package com.brexther.brexsearch.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowForward
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Bookmarks
import androidx.compose.material.icons.rounded.CloudDone
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Key
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.ViewColumn
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.brexther.brexsearch.core.CloudSyncStatus
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.core.UpdateState
import com.brexther.brexsearch.core.UrlClassifier
import com.brexther.brexsearch.model.BookmarkItem
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.HomeTheme
import com.brexther.brexsearch.model.ManagementSection
import com.brexther.brexsearch.model.MemberIdentity
import com.brexther.brexsearch.model.ShieldLevel
import com.brexther.brexsearch.ui.theme.BrexPalette

private data class StartFavorite(val title: String, val url: String)

private val FALLBACK_FAVORITES = listOf(
    StartFavorite("GitHub", "https://github.com"),
    StartFavorite("Wikipedia", "https://en.wikipedia.org"),
    StartFavorite("DuckDuckGo", "https://duckduckgo.com"),
    StartFavorite("Hacker News", "https://news.ycombinator.com"),
)

@Composable
fun HomeScreen(
    homeTheme: HomeTheme,
    isDarkUi: Boolean,
    activeSpace: BrowserSpace,
    identity: MemberIdentity,
    shieldLevel: ShieldLevel,
    totalBlockedLifetime: Long,
    estimatedBytesSaved: Long,
    bookmarks: List<BookmarkItem>,
    updateState: UpdateState,
    dismissedUpdateVersion: String,
    onOpenOmnibox: () -> Unit,
    onNavigate: (String) -> Unit,
    onOpenSpacesStudio: () -> Unit,
    onOpenShieldInspector: () -> Unit,
    onOpenIdCard: () -> Unit,
    onOpenAi: () -> Unit,
    onToggleSplit: () -> Unit,
    onOpenDocumentPicker: () -> Unit,
    onOpenManage: (ManagementSection) -> Unit,
    onOpenSetupGuide: () -> Unit,
    onOpenUpdateSheet: () -> Unit,
    onDismissUpdate: () -> Unit,
    cloudSyncStatus: CloudSyncStatus = CloudSyncStatus(),
) {
    // Pass 2: Strict Graphite Neutral Ramp + Cobalt accent
    val bgColor = if (isDarkUi) BrexPalette.DarkBg else BrexPalette.LightBg
    val cardColor = if (isDarkUi) BrexPalette.DarkCard else BrexPalette.LightCard
    val raisedColor = if (isDarkUi) BrexPalette.DarkRaised else BrexPalette.LightRaised
    val hairlineColor = if (isDarkUi) BrexPalette.DarkHairline else BrexPalette.LightHairline
    val primaryInk = if (isDarkUi) BrexPalette.DarkTextPrimary else BrexPalette.LightTextPrimary
    val secondaryInk = if (isDarkUi) BrexPalette.DarkTextSecondary else BrexPalette.LightTextSecondary
    val mutedInk = if (isDarkUi) BrexPalette.DarkTextMuted else BrexPalette.LightTextMuted
    val accent = if (isDarkUi) BrexPalette.AccentDark else BrexPalette.AccentLight
    val greenDot = if (isDarkUi) BrexPalette.SemanticGreenDark else BrexPalette.SemanticGreenLight
    val spaceDot = Color(OkLabColor.parseArgb(activeSpace.accentHex))

    val customFavs = bookmarks
        .filter { it.isFavorite || it.folder.equals("Favorites", ignoreCase = true) }
        .take(8)
        .map { StartFavorite(it.title.ifBlank { UrlClassifier.extractHost(it.url) }, it.url) }
    val favorites = customFavs.ifEmpty { FALLBACK_FAVORITES }

    val showUpdateRow = when (updateState) {
        is UpdateState.Available -> updateState.info.versionName != dismissedUpdateVersion
        is UpdateState.ReadyToInstall -> true
        else -> false
    }

    val profileDisplayName = (identity.firstName.trim().ifBlank { null }
        ?: cloudSyncStatus.email.substringBefore('@').ifBlank { null }
        ?: "Profile")
    val profileInitial = profileDisplayName.first().uppercaseChar().toString()

    CompositionLocalProvider(LocalContentColor provides primaryInk) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(bgColor),
        ) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = 20.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                // Pass 6: Quiet Top Chrome — Space selector on left, Sync/Profile pill on right
                item {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Surface(
                            color = cardColor,
                            contentColor = primaryInk,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, hairlineColor),
                            modifier = Modifier.clickable(onClick = onOpenSpacesStudio),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(8.dp)
                                        .clip(CircleShape)
                                        .background(spaceDot),
                                )
                                Text(
                                    text = activeSpace.name,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Medium,
                                )
                                Icon(
                                    Icons.Rounded.Palette,
                                    contentDescription = "Theme",
                                    tint = mutedInk,
                                    modifier = Modifier.size(15.dp),
                                )
                            }
                        }

                        Surface(
                            color = cardColor,
                            contentColor = primaryInk,
                            shape = RoundedCornerShape(999.dp),
                            border = BorderStroke(1.dp, hairlineColor),
                            modifier = Modifier.clickable {
                                if (identity.isMinted) onOpenIdCard() else onOpenManage(ManagementSection.CLOUD_SYNC)
                            },
                        ) {
                            Row(
                                modifier = Modifier.padding(start = 5.dp, end = 11.dp, top = 5.dp, bottom = 5.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(22.dp)
                                        .clip(CircleShape)
                                        .background(accent),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = profileInitial,
                                        fontSize = 11.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        color = Color.White,
                                    )
                                }
                                Text(
                                    text = profileDisplayName,
                                    fontSize = 12.5.sp,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Box(
                                    modifier = Modifier
                                        .size(6.dp)
                                        .clip(CircleShape)
                                        .background(
                                            when {
                                                cloudSyncStatus.unlocked -> greenDot
                                                cloudSyncStatus.signedIn -> accent
                                                else -> mutedInk.copy(alpha = 0.5f)
                                            },
                                        ),
                                )
                            }
                        }
                    }
                }

                // Quiet Release Update Banner (when present)
                if (showUpdateRow) {
                    item {
                        Surface(
                            color = cardColor,
                            contentColor = primaryInk,
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, hairlineColor),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(onClick = onOpenUpdateSheet),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    val lbl = if (updateState is UpdateState.ReadyToInstall) {
                                        "Update ready · v${updateState.info.versionName}"
                                    } else {
                                        val av = updateState as UpdateState.Available
                                        "Brexzen v${av.info.versionName} available"
                                    }
                                    Text(lbl, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                                    Text("Tap to review & install", fontSize = 12.sp, color = secondaryInk)
                                }
                                Text(
                                    text = "Later",
                                    fontSize = 12.sp,
                                    color = mutedInk,
                                    modifier = Modifier
                                        .padding(horizontal = 8.dp)
                                        .clickable(onClick = onDismissUpdate),
                                )
                            }
                        }
                    }
                }

                // One Clear Center Wordmark + Focal Element: Search Pill (Clean iOS Browser Kit style)
                item {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 18.dp, bottom = 4.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(18.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                text = "Brexzen Search",
                                fontSize = 26.sp,
                                fontWeight = FontWeight.Medium,
                                letterSpacing = (-0.5).sp,
                                color = primaryInk,
                            )
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(accent),
                            )
                        }

                        // Focal Element: Clean Search Pill
                        Surface(
                            color = cardColor,
                            contentColor = primaryInk,
                            shape = RoundedCornerShape(26.dp),
                            border = BorderStroke(1.dp, hairlineColor),
                            shadowElevation = if (isDarkUi) 0.dp else 2.dp,
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(52.dp)
                                .clickable(onClick = onOpenOmnibox),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .padding(horizontal = 16.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Icon(
                                    Icons.Rounded.Search,
                                    contentDescription = "Search",
                                    tint = mutedInk,
                                    modifier = Modifier.size(18.dp),
                                )
                                Text(
                                    text = "Search or type URL",
                                    fontSize = 15.sp,
                                    color = secondaryInk,
                                    modifier = Modifier.weight(1f),
                                )
                                Surface(
                                    color = raisedColor,
                                    shape = RoundedCornerShape(8.dp),
                                    modifier = Modifier.clickable(onClick = onOpenShieldInspector),
                                ) {
                                    Icon(
                                        Icons.Rounded.Shield,
                                        contentDescription = "Shield",
                                        tint = if (shieldLevel == ShieldLevel.OFF) mutedInk else greenDot,
                                        modifier = Modifier.padding(6.dp).size(16.dp),
                                    )
                                }
                                Icon(
                                    Icons.Rounded.AutoAwesome,
                                    contentDescription = "AI Assistant",
                                    tint = mutedInk,
                                    modifier = Modifier
                                        .size(18.dp)
                                        .clickable(onClick = onOpenAi),
                                )
                            }
                        }
                    }
                }

                // Favorites 4-Column Row (matching clean iOS Browser Kit reference)
                item {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text(
                            text = "Favorites",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium,
                            color = secondaryInk,
                        )
                        favorites.chunked(4).forEach { rowItems ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                rowItems.forEach { fav ->
                                    val letter = fav.title.firstOrNull()?.uppercaseChar()?.toString() ?: "W"
                                    Column(
                                        modifier = Modifier
                                            .weight(1f)
                                            .clip(RoundedCornerShape(12.dp))
                                            .clickable { onNavigate(fav.url) }
                                            .padding(vertical = 4.dp),
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        verticalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        Surface(
                                            color = cardColor,
                                            contentColor = primaryInk,
                                            shape = RoundedCornerShape(14.dp),
                                            border = BorderStroke(1.dp, hairlineColor),
                                            modifier = Modifier.size(48.dp),
                                        ) {
                                            Box(contentAlignment = Alignment.Center) {
                                                Text(
                                                    text = letter,
                                                    fontSize = 17.sp,
                                                    fontWeight = FontWeight.Medium,
                                                    color = primaryInk,
                                                )
                                            }
                                        }
                                        Text(
                                            text = fav.title,
                                            fontSize = 11.5.sp,
                                            color = secondaryInk,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                                repeat(4 - rowItems.size) {
                                    Spacer(Modifier.weight(1f))
                                }
                            }
                        }
                    }
                }

                // 2x2 Clean Shortcut Cards (matching Figma / iOS Kit Shortcuts Grid)
                item {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text(
                            text = "Shortcuts",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium,
                            color = secondaryInk,
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            HomeShortcutCard(
                                label = "Cloud Profile",
                                meta = if (cloudSyncStatus.unlocked) "Synced" else "Sign in",
                                icon = Icons.Rounded.CloudDone,
                                cardColor = cardColor,
                                hairline = hairlineColor,
                                primaryInk = primaryInk,
                                secondaryInk = if (cloudSyncStatus.unlocked) greenDot else mutedInk,
                                modifier = Modifier.weight(1f),
                                onClick = {
                                    if (!cloudSyncStatus.signedIn && !identity.isMinted) {
                                        onOpenSetupGuide()
                                    } else {
                                        onOpenManage(ManagementSection.CLOUD_SYNC)
                                    }
                                },
                            )
                            HomeShortcutCard(
                                label = "Passwords",
                                meta = "AES-256",
                                icon = Icons.Rounded.Key,
                                cardColor = cardColor,
                                hairline = hairlineColor,
                                primaryInk = primaryInk,
                                secondaryInk = mutedInk,
                                modifier = Modifier.weight(1f),
                                onClick = { onOpenManage(ManagementSection.PASSWORDS) },
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            HomeShortcutCard(
                                label = "Bookmarks",
                                meta = "${bookmarks.size} saved",
                                icon = Icons.Rounded.Bookmarks,
                                cardColor = cardColor,
                                hairline = hairlineColor,
                                primaryInk = primaryInk,
                                secondaryInk = mutedInk,
                                modifier = Modifier.weight(1f),
                                onClick = { onOpenManage(ManagementSection.BOOKMARKS) },
                            )
                            HomeShortcutCard(
                                label = "History",
                                meta = "Recent",
                                icon = Icons.Rounded.History,
                                cardColor = cardColor,
                                hairline = hairlineColor,
                                primaryInk = primaryInk,
                                secondaryInk = mutedInk,
                                modifier = Modifier.weight(1f),
                                onClick = { onOpenManage(ManagementSection.HISTORY) },
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            HomeShortcutCard(
                                label = "Documents",
                                meta = "PDF · XLSX",
                                icon = Icons.Rounded.Description,
                                cardColor = cardColor,
                                hairline = hairlineColor,
                                primaryInk = primaryInk,
                                secondaryInk = mutedInk,
                                modifier = Modifier.weight(1f),
                                onClick = onOpenDocumentPicker,
                            )
                            HomeShortcutCard(
                                label = "Split View",
                                meta = "Two panes",
                                icon = Icons.Rounded.ViewColumn,
                                cardColor = cardColor,
                                hairline = hairlineColor,
                                primaryInk = primaryInk,
                                secondaryInk = mutedInk,
                                modifier = Modifier.weight(1f),
                                onClick = onToggleSplit,
                            )
                        }
                    }
                }

                // Setup Card / Cloud Onboarding Prompt if not yet completed
                if (!identity.isMinted || !cloudSyncStatus.signedIn) {
                    item {
                        Surface(
                            color = cardColor,
                            contentColor = primaryInk,
                            shape = RoundedCornerShape(14.dp),
                            border = BorderStroke(1.dp, hairlineColor),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(onClick = onOpenSetupGuide),
                        ) {
                            Row(
                                modifier = Modifier.padding(14.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = if (!cloudSyncStatus.signedIn) {
                                            "Sign in once for live sync"
                                        } else {
                                            "Complete profile setup"
                                        },
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.Medium,
                                    )
                                    Text(
                                        text = "Keep history, open tabs, passwords & Member ID synced with Windows & Linux",
                                        fontSize = 12.sp,
                                        color = secondaryInk,
                                    )
                                }
                                Spacer(Modifier.width(8.dp))
                                Icon(
                                    Icons.AutoMirrored.Rounded.ArrowForward,
                                    contentDescription = "Open setup",
                                    tint = accent,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                }

                // Quiet footer strip (Downloads, Settings, Shield tally in tabular monospace)
                item {
                    Surface(
                        color = cardColor,
                        contentColor = secondaryInk,
                        shape = RoundedCornerShape(12.dp),
                        border = BorderStroke(1.dp, hairlineColor),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 14.dp, vertical = 12.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            val savedMb = "%.1f MB".format(estimatedBytesSaved / (1024.0 * 1024.0))
                            Text(
                                text = "$totalBlockedLifetime blocked · $savedMb saved",
                                fontSize = 12.sp,
                                fontFamily = FontFamily.Monospace,
                                color = mutedInk,
                                modifier = Modifier.clickable(onClick = onOpenShieldInspector),
                            )
                            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                                Icon(
                                    Icons.Rounded.Download,
                                    contentDescription = "Downloads",
                                    tint = secondaryInk,
                                    modifier = Modifier
                                        .size(18.dp)
                                        .clickable { onOpenManage(ManagementSection.DOWNLOADS) },
                                )
                                Icon(
                                    Icons.Rounded.Settings,
                                    contentDescription = "Settings",
                                    tint = secondaryInk,
                                    modifier = Modifier
                                        .size(18.dp)
                                        .clickable { onOpenManage(ManagementSection.SETTINGS_AI) },
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun HomeShortcutCard(
    label: String,
    meta: String,
    icon: ImageVector,
    cardColor: Color,
    hairline: Color,
    primaryInk: Color,
    secondaryInk: Color,
    modifier: Modifier,
    onClick: () -> Unit,
) {
    Surface(
        color = cardColor,
        contentColor = primaryInk,
        shape = RoundedCornerShape(12.dp),
        border = BorderStroke(1.dp, hairline),
        modifier = modifier.clickable(onClick = onClick),
    ) {
        Row(
            modifier = Modifier.padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(icon, contentDescription = null, tint = secondaryInk, modifier = Modifier.size(18.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(label, fontSize = 13.5.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(meta, fontSize = 11.5.sp, color = secondaryInk, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}
