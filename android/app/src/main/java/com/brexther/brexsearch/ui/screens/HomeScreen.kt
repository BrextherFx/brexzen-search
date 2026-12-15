package com.brexther.brexsearch.ui.screens

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Badge
import androidx.compose.material.icons.rounded.BookmarkBorder
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material.icons.rounded.ViewColumn
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.core.UpdateState
import com.brexther.brexsearch.core.UrlClassifier
import com.brexther.brexsearch.model.BookmarkItem
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.HomeTheme
import com.brexther.brexsearch.model.ManagementSection
import com.brexther.brexsearch.model.MemberIdentity
import com.brexther.brexsearch.model.ShieldLevel
import com.brexther.brexsearch.ui.components.OrbitalWallpaper

@OptIn(ExperimentalLayoutApi::class)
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
    onOpenDocumentPicker: () -> Unit = {},
    onOpenManage: (ManagementSection) -> Unit,
    onOpenSetupGuide: () -> Unit,
    onOpenUpdateSheet: () -> Unit,
    onDismissUpdate: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val cardBg = if (isDarkUi) Color(0xE0111114) else Color(0xF0FFFFFF)
    val cardBorder = if (isDarkUi) Color(0xFF27272A) else Color(0xFFE4E4E7)
    val inkPrimary = if (isDarkUi) Color(0xFFFAFAFA) else Color(0xFF09090B)
    val inkMuted = if (isDarkUi) Color(0xFFA1A1AA) else Color(0xFF52525B)
    val spaceAccent = Color(OkLabColor.parseArgb(activeSpace.accentHex))
    val lightPaper = homeTheme.isLightPaper

    val beamAnim = rememberInfiniteTransition(label = "aceternity_beam")
    val beamShift by beamAnim.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(tween(4200, easing = LinearEasing), RepeatMode.Reverse),
        label = "beamShift",
    )

    val favorites = bookmarks.filter { it.isFavorite || it.folder.equals("Favorites", ignoreCase = true) }.take(12)
    val readLater = bookmarks.filter { it.folder.equals("Read Later", ignoreCase = true) }.take(4)

    Box(modifier = modifier.fillMaxSize()) {
        OrbitalWallpaper(theme = homeTheme, modifier = Modifier.fillMaxSize())

        BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
            val isWide = maxWidth >= 600.dp
            val favCols = if (isWide) 6 else 4
            val horizontalPad = if (isWide) 28.dp else 18.dp

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = horizontalPad, vertical = 14.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .widthIn(max = 640.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
            // Clean Header Bar: Space Pill | Shield Counter | Member ID Pass
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Surface(
                    color = cardBg,
                    contentColor = inkPrimary,
                    shape = RoundedCornerShape(999.dp),
                    border = BorderStroke(1.dp, cardBorder),
                    modifier = Modifier.clickable(onClick = onOpenSpacesStudio),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Box(Modifier.size(9.dp).clip(CircleShape).background(spaceAccent))
                        Text(activeSpace.name, fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = inkPrimary)
                    }
                }

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Surface(
                        color = cardBg,
                        contentColor = inkPrimary,
                        shape = RoundedCornerShape(999.dp),
                        border = BorderStroke(1.dp, cardBorder),
                        modifier = Modifier.clickable(onClick = onOpenShieldInspector),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Icon(
                                Icons.Rounded.Shield,
                                null,
                                tint = if (shieldLevel == ShieldLevel.OFF) Color(0xFF94A3B8) else Color(0xFF22C55E),
                                modifier = Modifier.size(15.dp),
                            )
                            Text(
                                text = "$totalBlockedLifetime",
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Bold,
                                color = inkPrimary,
                            )
                        }
                    }

                    Surface(
                        color = cardBg,
                        contentColor = inkPrimary,
                        shape = RoundedCornerShape(999.dp),
                        border = BorderStroke(1.dp, cardBorder),
                        modifier = Modifier.clickable(onClick = onOpenIdCard),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Icon(Icons.Rounded.Badge, null, tint = spaceAccent, modifier = Modifier.size(15.dp))
                            Text(
                                text = identity.firstName.ifBlank { "Member ID" },
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = inkPrimary,
                                maxLines = 1,
                            )
                        }
                    }
                }
            }

            val updateBannerInfo = when (updateState) {
                is UpdateState.Available ->
                    updateState.info.takeIf { it.versionName != dismissedUpdateVersion }?.let {
                        "Update Available · v${it.versionName}" to "Tap to download & install"
                    }
                is UpdateState.Downloading ->
                    "Downloading v${updateState.info.versionName}" to "${(updateState.progress * 100).toInt()}% complete"
                is UpdateState.ReadyToInstall ->
                    "v${updateState.info.versionName} Ready to Install" to "Tap to install APK"
                else -> null
            }

            if (updateBannerInfo != null) {
                Spacer(Modifier.height(14.dp))
                Surface(
                    color = spaceAccent.copy(alpha = if (isDarkUi) 0.22f else 0.14f),
                    contentColor = inkPrimary,
                    shape = RoundedCornerShape(16.dp),
                    border = BorderStroke(1.dp, spaceAccent.copy(alpha = 0.55f)),
                    modifier = Modifier.fillMaxWidth().clickable(onClick = onOpenUpdateSheet),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 13.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(Icons.Rounded.SystemUpdate, null, tint = spaceAccent, modifier = Modifier.size(18.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(updateBannerInfo.first, fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = inkPrimary)
                            Text(updateBannerInfo.second, fontSize = 11.sp, color = inkMuted)
                        }
                        if (updateState is UpdateState.Available) {
                            IconButton(onClick = onDismissUpdate, modifier = Modifier.size(26.dp)) {
                                Icon(Icons.Rounded.Close, contentDescription = "Dismiss update banner", tint = inkMuted, modifier = Modifier.size(15.dp))
                            }
                        }
                    }
                }
            }

            Spacer(Modifier.height(26.dp))

            // Brexzen Search Frosted Glass Brand Emblem
            androidx.compose.foundation.Image(
                painter = androidx.compose.ui.res.painterResource(
                    id = com.brexther.brexsearch.R.drawable.brexzen_glass_logo,
                ),
                contentDescription = "Brexzen Search",
                contentScale = androidx.compose.ui.layout.ContentScale.Fit,
                modifier = Modifier.size(64.dp),
            )

            Spacer(Modifier.height(18.dp))

            // Aceternity Moving-Border + shadcn Zinc Omnibox Composer Pill
            val beamBrush = Brush.horizontalGradient(
                colors = listOf(
                    cardBorder,
                    spaceAccent.copy(alpha = 0.78f),
                    Color(0xFFF472B6).copy(alpha = 0.55f * (0.5f + beamShift * 0.5f)),
                    cardBorder,
                ),
            )
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .border(1.3.dp, beamBrush, RoundedCornerShape(18.dp))
                    .background(cardBg)
                    .clickable(onClick = onOpenOmnibox),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 15.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(Icons.Rounded.Search, null, tint = spaceAccent, modifier = Modifier.size(19.dp))
                    Text(
                        text = "Search web, type URL or /command…",
                        fontSize = 14.sp,
                        color = inkMuted,
                        modifier = Modifier.weight(1f),
                    )
                    Surface(
                        color = if (isDarkUi) Color(0xFF18181B) else Color(0xFFF4F4F5),
                        contentColor = spaceAccent,
                        border = BorderStroke(1.dp, spaceAccent.copy(alpha = 0.45f)),
                        shape = RoundedCornerShape(8.dp),
                        modifier = Modifier.clickable(onClick = onOpenAi),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 9.dp, vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Icon(Icons.Rounded.AutoAwesome, null, tint = spaceAccent, modifier = Modifier.size(13.dp))
                            Text("AI", fontSize = 11.5.sp, fontWeight = FontWeight.Bold, color = spaceAccent)
                        }
                    }
                }
            }

            Spacer(Modifier.height(16.dp))

            // Responsive Favorites Dock (4 cols on phone, 6 cols on tablet/landscape)
            if (favorites.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    favorites.chunked(favCols).forEach { row ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            row.forEach { bm ->
                                val host = UrlClassifier.extractHost(bm.url).ifBlank { bm.title }
                                Surface(
                                    color = cardBg,
                                    contentColor = inkPrimary,
                                    shape = RoundedCornerShape(16.dp),
                                    border = BorderStroke(1.dp, cardBorder),
                                    modifier = Modifier
                                        .weight(1f)
                                        .clickable { onNavigate(bm.url) },
                                ) {
                                    Column(
                                        modifier = Modifier.padding(vertical = 12.dp, horizontal = 6.dp),
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        verticalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(34.dp)
                                                .clip(CircleShape)
                                                .background(spaceAccent.copy(alpha = 0.18f)),
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Text(
                                                text = bm.title.take(1).uppercase(),
                                                fontSize = 15.sp,
                                                fontWeight = FontWeight.ExtraBold,
                                                color = spaceAccent,
                                            )
                                        }
                                        Text(
                                            text = bm.title.ifBlank { host },
                                            fontSize = 11.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            color = inkPrimary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                            repeat(favCols - row.size) {
                                Spacer(Modifier.weight(1f))
                            }
                        }
                    }
                }
            }

            Spacer(Modifier.height(16.dp))

            // Quick Management & Software Tools Strip
            Surface(
                color = cardBg,
                contentColor = inkPrimary,
                shape = RoundedCornerShape(18.dp),
                border = BorderStroke(1.dp, cardBorder),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Software & Browser Control", fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = inkPrimary)
                        val savedMb = "%.1f MB".format(estimatedBytesSaved / (1024.0 * 1024.0))
                        Text("$savedMb saved", fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = Color(0xFF22C55E))
                    }

                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        HomeActionChip(Icons.Rounded.Shield, "Ad Blocker", cardBorder, inkPrimary) {
                            onOpenManage(ManagementSection.SHIELD)
                        }
                        HomeActionChip(Icons.Rounded.ViewColumn, "Split View", cardBorder, inkPrimary, onToggleSplit)
                        HomeActionChip(Icons.Rounded.Description, "Open Doc", cardBorder, inkPrimary, onOpenDocumentPicker)
                        HomeActionChip(Icons.Rounded.Palette, "Space Dial", cardBorder, inkPrimary, onOpenSpacesStudio)
                        HomeActionChip(Icons.Rounded.Settings, "Manage Hub", cardBorder, inkPrimary) {
                            onOpenManage(ManagementSection.WORKSPACES)
                        }
                        HomeActionChip(Icons.Rounded.BookmarkBorder, "Bookmarks", cardBorder, inkPrimary) {
                            onOpenManage(ManagementSection.BOOKMARKS)
                        }
                        HomeActionChip(Icons.Rounded.Badge, "Setup & ID", cardBorder, inkPrimary, onOpenSetupGuide)
                    }
                }
            }

            if (readLater.isNotEmpty()) {
                Spacer(Modifier.height(14.dp))
                Surface(
                    color = cardBg,
                    contentColor = inkPrimary,
                    shape = RoundedCornerShape(18.dp),
                    border = BorderStroke(1.dp, cardBorder),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text("Read Later Queue", fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = inkPrimary)
                        readLater.forEach { item ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .clickable { onNavigate(item.url) }
                                    .padding(vertical = 6.dp, horizontal = 6.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(item.title, fontSize = 13.sp, fontWeight = FontWeight.Medium, color = inkPrimary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text(UrlClassifier.extractHost(item.url), fontSize = 11.sp, color = inkMuted, maxLines = 1)
                                }
                            }
                        }
                    }
                }
            }

            Spacer(Modifier.height(68.dp))
                }
            }
        }
    }
}

@Composable
private fun HomeActionChip(
    icon: ImageVector,
    label: String,
    border: Color,
    ink: Color,
    onClick: () -> Unit,
) {
    Surface(
        color = MaterialTheme.colorScheme.primary.copy(alpha = 0.14f),
        contentColor = ink,
        border = BorderStroke(0.9.dp, border),
        shape = RoundedCornerShape(999.dp),
        modifier = Modifier.clickable(onClick = onClick),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 11.dp, vertical = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Icon(icon, null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(14.dp))
            Text(label, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold, color = ink)
        }
    }
}
