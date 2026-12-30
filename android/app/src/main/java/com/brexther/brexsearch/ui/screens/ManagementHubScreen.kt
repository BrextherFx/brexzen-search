package com.brexther.brexsearch.ui.screens

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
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
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Badge
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Fingerprint
import androidx.compose.material.icons.rounded.Key
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material.icons.rounded.StarBorder
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import com.brexther.brexsearch.BuildConfig
import com.brexther.brexsearch.core.UpdateState
import com.brexther.brexsearch.core.UrlClassifier
import com.brexther.brexsearch.model.AiProviderKind
import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.ManagementSection
import com.brexther.brexsearch.model.NavigationLayout
import com.brexther.brexsearch.model.SearchEngine
import com.brexther.brexsearch.model.ShieldLevel
import com.brexther.brexsearch.model.SitePermissionRule
import com.brexther.brexsearch.viewmodel.BrowserUiState
import com.brexther.brexsearch.viewmodel.BrowserViewModel
import java.security.SecureRandom

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ManagementHubScreen(
    state: BrowserUiState,
    vm: BrowserViewModel,
    onClose: () -> Unit,
) {
    val context = LocalContext.current
    val activeHost = UrlClassifier.extractHost(state.activeTab.url)
    var section by remember(state.managementSection) { mutableStateOf(state.managementSection) }
    val ws = state.workspace
    val settings = ws.settings

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MaterialTheme.colorScheme.background,
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .imePadding(),
        ) {
            // Top Management Header
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text("Software & Browser Manager", fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
                    Text(section.subtitle, fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                IconButton(onClick = onClose) {
                    Icon(Icons.Rounded.Close, contentDescription = "Close Manager")
                }
            }

            // Section Selector Strip
            LazyRow(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(ManagementSection.entries) { item ->
                    FilterChip(
                        selected = section == item,
                        onClick = { section = item },
                        label = { Text(item.label, fontSize = 12.sp) },
                    )
                }
            }

            Spacer(Modifier.height(8.dp))

            LazyColumn(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                when (section) {
                    ManagementSection.SHIELD -> {
                        item {
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                                ManageMetricCard("Total Blocked", "${settings.totalBlockedLifetime}", Modifier.weight(1f))
                                val mb = "%.2f MB".format(settings.estimatedBytesSaved / (1024.0 * 1024.0))
                                ManageMetricCard("Bandwidth Saved", mb, Modifier.weight(1f))
                            }
                        }

                        item {
                            SectionBlock("Protection Level") {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    ShieldLevel.entries.forEach { lvl ->
                                        FilterChip(
                                            selected = settings.shieldLevel == lvl,
                                            onClick = { vm.setShieldLevel(lvl) },
                                            label = { Text(lvl.label) },
                                        )
                                    }
                                }
                                ToggleManageRow("Click-Tracker Stripper", "Clean fbclid, gclid, ttclid & ad parameters", settings.stripClickTrackers) { v ->
                                    vm.updateSettings { it.copy(stripClickTrackers = v) }
                                }
                                ToggleManageRow("HTTPS-First Upgrades", "Upgrades insecure HTTP URLs cleanly", settings.httpsFirst) { v ->
                                    vm.updateSettings { it.copy(httpsFirst = v) }
                                }
                                ToggleManageRow("Block Mixed HTTP Content", "Disallow HTTP subresources inside HTTPS pages", settings.blockMixedContent) { v ->
                                    vm.updateSettings { it.copy(blockMixedContent = v) }
                                }
                                ToggleManageRow("Popup & Window Guard", "Block unsolicited scripted popups", settings.blockPopups) { v ->
                                    vm.updateSettings { it.copy(blockPopups = v) }
                                }
                            }
                        }

                        item {
                            var newDomain by remember { mutableStateOf("") }
                            SectionBlock("Custom Blocked Domains (${settings.customBlockedDomains.size})") {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                                    OutlinedTextField(
                                        value = newDomain,
                                        onValueChange = { newDomain = it },
                                        placeholder = { Text("ads.example.com") },
                                        singleLine = true,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Button(onClick = { vm.addCustomBlockedDomain(newDomain); newDomain = "" }) {
                                        Text("Block")
                                    }
                                }
                                settings.customBlockedDomains.forEach { dom ->
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Text(dom, fontFamily = FontFamily.Monospace, fontSize = 12.5.sp)
                                        IconButton(onClick = { vm.removeCustomBlockedDomain(dom) }) {
                                            Icon(Icons.Rounded.Delete, null, modifier = Modifier.size(18.dp))
                                        }
                                    }
                                }
                            }
                        }

                        item {
                            SectionBlock("Trusted / Whitelisted Sites (${settings.whitelistedHosts.size})") {
                                if (settings.whitelistedHosts.isEmpty()) {
                                    Text("No whitelisted sites. Use Shield Inspector on any site to pause protection for that domain.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                } else {
                                    settings.whitelistedHosts.forEach { host ->
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Text(host, fontSize = 13.sp)
                                            TextButton(onClick = { vm.toggleWhitelistForHost(host) }) { Text("Remove") }
                                        }
                                    }
                                }
                            }
                        }

                        item {
                            SectionBlock("Live Interception Feed (${state.blockedEvents.size})") {
                                state.blockedEvents.take(20).forEach { evt ->
                                    Row(
                                        modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Text(evt.host, fontSize = 12.sp, fontFamily = FontFamily.Monospace, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        Text(evt.category, fontSize = 11.sp, color = Color(0xFFFCA5A5))
                                    }
                                }
                            }
                        }
                    }

                    ManagementSection.WORKSPACES -> {
                        item {
                            var spName by remember { mutableStateOf("") }
                            SectionBlock("Spaces (${ws.spaces.size})") {
                                ws.spaces.forEach { sp ->
                                    val tabCount = ws.tabs.count { it.spaceId == sp.id }
                                    Row(
                                        modifier = Modifier.fillMaxWidth().clickable { vm.switchSpace(sp.id) }.padding(vertical = 6.dp),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Column {
                                            Text("${sp.emoji} ${sp.name}${if (sp.id == ws.activeSpaceId) " (Active)" else ""}", fontWeight = FontWeight.Bold)
                                            Text("$tabCount tabs · Strength ${sp.strength}/11${if (sp.isPrivate) " · Incognito" else ""}", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                        }
                                        if (ws.spaces.size > 1) {
                                            IconButton(onClick = { vm.deleteSpace(sp.id) }) {
                                                Icon(Icons.Rounded.Delete, null, modifier = Modifier.size(18.dp))
                                            }
                                        }
                                    }
                                }
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    OutlinedTextField(
                                        value = spName,
                                        onValueChange = { spName = it },
                                        placeholder = { Text("New space name") },
                                        singleLine = true,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Button(onClick = { vm.createSpace(spName, "S", "#3EB489", false); spName = "" }) {
                                        Text("Add")
                                    }
                                }
                            }
                        }

                        item {
                            SectionBlock("RAM & Tab Lifecycle Management") {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Button(onClick = { vm.sleepInactiveTabs() }, modifier = Modifier.weight(1f)) {
                                        Text("Sleep Idle Tabs")
                                    }
                                    OutlinedButton(onClick = { vm.loadDemoWorkspace() }, modifier = Modifier.weight(1f)) {
                                        Text("Load Demo Pack")
                                    }
                                }
                                Text("Auto-sleep idle timeout: ${settings.autoSleepMinutes} min", fontSize = 12.sp)
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    listOf(10, 30, 60, 0).forEach { mins ->
                                        FilterChip(
                                            selected = settings.autoSleepMinutes == mins,
                                            onClick = { vm.updateSettings { it.copy(autoSleepMinutes = mins) } },
                                            label = { Text(if (mins == 0) "Off" else "${mins}m") },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    ManagementSection.EXTENSIONS -> {
                        item {
                            var showNewScript by remember { mutableStateOf(false) }
                            var scName by remember { mutableStateOf("") }
                            var scDomain by remember { mutableStateOf("*") }
                            var scJs by remember { mutableStateOf("") }
                            var scCss by remember { mutableStateOf("") }

                            SectionBlock("Userscripts & Content Extensions (${ws.userscripts.size})") {
                                ws.userscripts.forEach { sc ->
                                    Surface(
                                        color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.6f),
                                        contentColor = MaterialTheme.colorScheme.onSurface,
                                        shape = RoundedCornerShape(12.dp),
                                        modifier = Modifier.fillMaxWidth(),
                                    ) {
                                        Row(
                                            modifier = Modifier.padding(12.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Column(modifier = Modifier.weight(1f)) {
                                                Text(sc.name, fontWeight = FontWeight.Bold, fontSize = 13.5.sp)
                                                Text("${sc.description} (${sc.matchPattern})", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                            }
                                            if (!sc.isBuiltIn) {
                                                IconButton(onClick = { vm.deleteUserscript(sc.id) }) {
                                                    Icon(Icons.Rounded.Delete, null, modifier = Modifier.size(18.dp))
                                                }
                                            }
                                            Switch(checked = sc.enabled, onCheckedChange = { vm.toggleUserscript(sc.id) })
                                        }
                                    }
                                }
                                OutlinedButton(onClick = { showNewScript = !showNewScript }, modifier = Modifier.fillMaxWidth()) {
                                    Icon(Icons.Rounded.Add, null, modifier = Modifier.size(16.dp))
                                    Spacer(Modifier.width(6.dp))
                                    Text("Install Custom Userscript / CSS Rule")
                                }
                                if (showNewScript) {
                                    OutlinedTextField(scName, { scName = it }, label = { Text("Extension Name") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                                    OutlinedTextField(scDomain, { scDomain = it }, label = { Text("Match Domain (* for all)") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                                    OutlinedTextField(scJs, { scJs = it }, label = { Text("JavaScript Snippet (optional)") }, modifier = Modifier.fillMaxWidth())
                                    OutlinedTextField(scCss, { scCss = it }, label = { Text("Custom CSS (optional)") }, modifier = Modifier.fillMaxWidth())
                                    Button(onClick = {
                                        vm.addCustomUserscript(scName, "User script", scDomain, scJs, scCss)
                                        scName = ""; scJs = ""; scCss = ""; showNewScript = false
                                    }) { Text("Save & Enable Script") }
                                }
                            }
                        }
                    }

                    ManagementSection.SITE_DATA -> {
                        item {
                            val mb = "%.2f MB".format(state.cacheBytes / (1024.0 * 1024.0))
                            SectionBlock("Cache, Cookies & Storage Cleaner") {
                                Text("Measured Browser & WebView Storage: $mb", fontWeight = FontWeight.Bold)
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    OutlinedButton(onClick = { vm.clearWebCacheAndCookies(clearCookies = false, clearSiteStorage = false) }, modifier = Modifier.weight(1f)) {
                                        Text("Clear Cache")
                                    }
                                    Button(onClick = { vm.clearWebCacheAndCookies(clearCookies = true, clearSiteStorage = true) }, modifier = Modifier.weight(1f)) {
                                        Text("Clear All Data")
                                    }
                                }
                            }
                        }

                        item {
                            var targetHost by remember(activeHost) { mutableStateOf(activeHost.ifBlank { "example.com" }) }
                            val cleanTargetHost = UrlClassifier.extractHost(targetHost)
                                .ifBlank { targetHost.trim().lowercase().removePrefix("www.") }
                            val existing = ws.sitePermissions.find { it.host.equals(cleanTargetHost, ignoreCase = true) }
                                ?: SitePermissionRule(host = cleanTargetHost)

                            SectionBlock("Per-Site Permissions Manager") {
                                OutlinedTextField(
                                    value = targetHost,
                                    onValueChange = { targetHost = it },
                                    label = { Text("Website Domain") },
                                    singleLine = true,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                ToggleManageRow("Shield Enabled on Site", "Block ads & trackers", existing.shieldEnabled) { v ->
                                    if (cleanTargetHost.isNotBlank()) vm.upsertSitePermission(existing.copy(host = cleanTargetHost, shieldEnabled = v))
                                }
                                ToggleManageRow("JavaScript Allowed", "Disable JS on untrusted sites", existing.jsEnabled) { v ->
                                    if (cleanTargetHost.isNotBlank()) vm.upsertSitePermission(existing.copy(host = cleanTargetHost, jsEnabled = v))
                                }
                                ToggleManageRow("Cookies Allowed", "Allow site session cookies", existing.cookiesEnabled) { v ->
                                    if (cleanTargetHost.isNotBlank()) vm.upsertSitePermission(existing.copy(host = cleanTargetHost, cookiesEnabled = v))
                                }
                                ToggleManageRow("Force Dusk Dark Mode", "Apply adaptive dark style", existing.forceDark) { v ->
                                    if (cleanTargetHost.isNotBlank()) vm.upsertSitePermission(existing.copy(host = cleanTargetHost, forceDark = v))
                                }
                                ToggleManageRow("Request Desktop View", "Identify as Windows Chrome", existing.desktopMode) { v ->
                                    if (cleanTargetHost.isNotBlank()) vm.upsertSitePermission(existing.copy(host = cleanTargetHost, desktopMode = v))
                                }
                            }
                        }
                    }

                    ManagementSection.BOOKMARKS -> {
                        item {
                            var bmTitle by remember { mutableStateOf("") }
                            var bmUrl by remember { mutableStateOf("") }
                            var bmFolder by remember { mutableStateOf("Bookmarks") }
                            SectionBlock("Add Bookmark / Favorite") {
                                OutlinedTextField(bmTitle, { bmTitle = it }, label = { Text("Title") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                                OutlinedTextField(bmUrl, { bmUrl = it }, label = { Text("URL (https://...)") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    OutlinedTextField(bmFolder, { bmFolder = it }, label = { Text("Folder") }, singleLine = true, modifier = Modifier.weight(1f))
                                    Button(onClick = {
                                        vm.addBookmarkManual(bmTitle, bmUrl, bmFolder, isFav = bmFolder.equals("Favorites", true))
                                        bmTitle = ""; bmUrl = ""
                                    }) { Text("Save") }
                                }
                            }
                        }
                        items(ws.bookmarks, key = { it.id }) { bm ->
                            Surface(
                                color = MaterialTheme.colorScheme.surfaceVariant,
                                shape = RoundedCornerShape(14.dp),
                                modifier = Modifier.fillMaxWidth().clickable { vm.navigateActiveTab(bm.url); onClose() },
                            ) {
                                Row(
                                    modifier = Modifier.padding(12.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(bm.title, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        Text("${bm.folder} · ${bm.url}", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    }
                                    IconButton(onClick = { vm.toggleBookmarkFavorite(bm.id) }) {
                                        Icon(if (bm.isFavorite) Icons.Rounded.Star else Icons.Rounded.StarBorder, null, tint = MaterialTheme.colorScheme.primary)
                                    }
                                    IconButton(onClick = { vm.deleteBookmark(bm.id) }) {
                                        Icon(Icons.Rounded.Delete, null, modifier = Modifier.size(18.dp))
                                    }
                                }
                            }
                        }
                    }

                    ManagementSection.HISTORY -> {
                        item {
                            SectionBlock("History Controls (${ws.history.size} entries)") {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    OutlinedButton(onClick = { vm.clearHistory(3_600_000L) }, modifier = Modifier.weight(1f)) { Text("Clear Last Hour") }
                                    Button(onClick = { vm.clearHistory(null) }, modifier = Modifier.weight(1f)) { Text("Clear All History") }
                                }
                            }
                        }
                        items(ws.history, key = { it.id }) { h ->
                            Surface(
                                color = MaterialTheme.colorScheme.surfaceVariant,
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.fillMaxWidth().clickable { vm.navigateActiveTab(h.url); onClose() },
                            ) {
                                Row(modifier = Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(h.title, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        Text("${h.domain} · visited ${h.visitCount}x", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    }
                                    IconButton(onClick = { vm.deleteHistoryEntry(h.id) }) {
                                        Icon(Icons.Rounded.Delete, null, modifier = Modifier.size(18.dp))
                                    }
                                }
                            }
                        }
                    }

                    ManagementSection.DOWNLOADS -> {
                        if (ws.downloads.isEmpty()) {
                            item {
                                SectionBlock("Downloads Queue") {
                                    Text("No files downloaded yet. Any file downloads started in WebView route through Android DownloadManager and appear here.", fontSize = 12.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                            }
                        } else {
                            items(ws.downloads, key = { it.id }) { dl ->
                                Surface(
                                    color = MaterialTheme.colorScheme.surfaceVariant,
                                    shape = RoundedCornerShape(14.dp),
                                    modifier = Modifier.fillMaxWidth(),
                                ) {
                                    Row(modifier = Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(dl.fileName, fontWeight = FontWeight.Bold)
                                            Text("${dl.status} · ${dl.mimeType}", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                        }
                                        if (dl.status.equals("Downloading", ignoreCase = true)) {
                                            TextButton(onClick = { vm.cancelDownload(context, dl) }) {
                                                Text("Cancel", color = MaterialTheme.colorScheme.error)
                                            }
                                        } else {
                                            TextButton(onClick = { vm.openDownloadEntry(context, dl) }) {
                                                Text("Open")
                                            }
                                        }
                                        IconButton(onClick = { vm.removeDownloadRecord(context, dl) }) {
                                            Icon(Icons.Rounded.Delete, null)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    ManagementSection.PASSWORDS -> {
                        if (!state.passwordsUnlocked) {
                            item {
                                SectionBlock("AES-256 Encrypted Password Vault") {
                                    Text("Unlock the hardware-backed vault with device biometric or PIN to inspect passwords.", fontSize = 12.5.sp)
                                    Button(onClick = {
                                        val act = context as? FragmentActivity
                                        val bm = BiometricManager.from(context)
                                        if (act != null && bm.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL) == BiometricManager.BIOMETRIC_SUCCESS) {
                                            val prompt = BiometricPrompt(
                                                act,
                                                ContextCompat.getMainExecutor(context),
                                                object : BiometricPrompt.AuthenticationCallback() {
                                                    override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                                                        vm.setPasswordsUnlocked(true)
                                                    }
                                                },
                                            )
                                            val info = BiometricPrompt.PromptInfo.Builder()
                                                .setTitle("Unlock Brexzen Search Password Vault")
                                                .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL)
                                                .build()
                                            prompt.authenticate(info)
                                        } else {
                                            vm.setPasswordsUnlocked(true)
                                        }
                                    }) {
                                        Icon(Icons.Rounded.Fingerprint, null)
                                        Spacer(Modifier.width(6.dp))
                                        Text("Unlock Vault")
                                    }
                                }
                            }
                        } else {
                            item {
                                OutlinedButton(
                                    onClick = { vm.cloudLockVault() },
                                    modifier = Modifier.fillMaxWidth(),
                                ) {
                                    Text("Lock Vault & Clear Decryption Key")
                                }
                            }
                            item {
                                var dom by remember { mutableStateOf("") }
                                var user by remember { mutableStateOf("") }
                                var pass by remember { mutableStateOf("") }
                                SectionBlock("Add Encrypted Login") {
                                    OutlinedTextField(dom, { dom = it }, label = { Text("Website (e.g. github.com)") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                                    OutlinedTextField(user, { user = it }, label = { Text("Username / Email") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                                    OutlinedTextField(pass, { pass = it }, label = { Text("Password") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        OutlinedButton(onClick = { pass = generateStrongPassword() }, modifier = Modifier.weight(1f)) {
                                            Text("Generate Strong")
                                        }
                                        Button(onClick = {
                                            vm.addOrUpdatePassword(dom, dom, user, pass)
                                            dom = ""; user = ""; pass = ""
                                        }, modifier = Modifier.weight(1f)) {
                                            Text("Save to Vault")
                                        }
                                    }
                                }
                            }
                            items(state.passwords, key = { it.id }) { pw ->
                                var reveal by remember { mutableStateOf(false) }
                                Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth()) {
                                    Row(modifier = Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(pw.domain, fontWeight = FontWeight.Bold)
                                            Text(pw.username, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                            Text(if (reveal) pw.password else "••••••••••••", fontFamily = FontFamily.Monospace, fontSize = 12.sp)
                                        }
                                        IconButton(onClick = { reveal = !reveal }) {
                                            Icon(if (reveal) Icons.Rounded.VisibilityOff else Icons.Rounded.Visibility, null)
                                        }
                                        IconButton(onClick = {
                                            vm.copyPasswordWithAutoClear(context, pw.password)
                                        }) {
                                            Icon(Icons.Rounded.ContentCopy, null)
                                        }
                                        IconButton(onClick = { vm.deletePassword(pw.id) }) {
                                            Icon(Icons.Rounded.Delete, null)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    ManagementSection.CLOUD_SYNC -> {
                        item {
                            CloudSyncSectionContent(
                                state = state,
                                settings = settings,
                                vm = vm,
                            )
                        }
                    }

                    ManagementSection.SETTINGS_AI -> {
                        item {
                            SectionBlock("Software Updates (GitHub Releases)") {
                                val st = state.updateState
                                val statusLine = when (st) {
                                    is UpdateState.Idle -> "Current build: v${BuildConfig.VERSION_NAME} (Build ${BuildConfig.VERSION_CODE})"
                                    is UpdateState.Checking -> "Checking GitHub Releases…"
                                    is UpdateState.UpToDate -> "Up to date · v${st.currentVersion}"
                                    is UpdateState.Available -> "Update available: v${st.info.versionName}"
                                    is UpdateState.Downloading -> "Downloading v${st.info.versionName} (${(st.progress * 100).toInt()}%)"
                                    is UpdateState.ReadyToInstall -> "Ready to install v${st.info.versionName}"
                                    is UpdateState.Error -> "Check failed: ${st.message}"
                                }
                                Text(statusLine, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.primary)

                                if (st is UpdateState.Downloading) {
                                    LinearProgressIndicator(
                                        progress = { st.progress.coerceIn(0.02f, 1f) },
                                        modifier = Modifier.fillMaxWidth().height(4.dp),
                                    )
                                }

                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Button(
                                        onClick = {
                                            when (st) {
                                                is UpdateState.Available -> vm.startUpdateDownload()
                                                is UpdateState.ReadyToInstall -> vm.installReadyUpdate(context)
                                                else -> vm.checkForUpdates(userInitiated = true)
                                            }
                                        },
                                        enabled = st !is UpdateState.Checking && st !is UpdateState.Downloading,
                                        modifier = Modifier.weight(1f),
                                    ) {
                                        Icon(Icons.Rounded.SystemUpdate, null, modifier = Modifier.size(16.dp))
                                        Spacer(Modifier.width(6.dp))
                                        Text(
                                            when (st) {
                                                is UpdateState.Available -> "Download v${st.info.versionName}"
                                                is UpdateState.ReadyToInstall -> "Install APK"
                                                is UpdateState.Checking -> "Checking…"
                                                is UpdateState.Downloading -> "Downloading…"
                                                else -> "Check for Updates"
                                            }
                                        )
                                    }
                                    if (st is UpdateState.Available || st is UpdateState.Downloading || st is UpdateState.ReadyToInstall || st is UpdateState.Error) {
                                        OutlinedButton(onClick = { vm.setShowUpdateSheet(true) }) {
                                            Text("Details")
                                        }
                                    }
                                }

                                ToggleManageRow("Auto-check updates on launch", "Quietly check GitHub Releases for new Android APKs", settings.autoCheckUpdates) { v ->
                                    vm.updateSettings { it.copy(autoCheckUpdates = v) }
                                }
                            }
                        }

                        item {
                            SectionBlock("Identity, ID Card & Onboarding") {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Button(onClick = { vm.setShowIdCardModal(true) }, modifier = Modifier.weight(1f)) {
                                        Icon(Icons.Rounded.Badge, null, modifier = Modifier.size(16.dp))
                                        Spacer(Modifier.width(6.dp))
                                        Text("View ID Card")
                                    }
                                    OutlinedButton(onClick = { vm.openSetupWizard(0) }, modifier = Modifier.weight(1f)) {
                                        Text("Setup Guide")
                                    }
                                }
                                ToggleManageRow("Lock Password Vault with Biometrics", "Prompt fingerprint/PIN before revealing passwords", settings.requireBiometricForPasswords) { v ->
                                    vm.updateSettings { it.copy(requireBiometricForPasswords = v) }
                                }
                            }
                        }

                        item {
                            SectionBlock("Navigation & Search Engine") {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    NavigationLayout.entries.forEach { nav ->
                                        FilterChip(
                                            selected = settings.navLayout == nav,
                                            onClick = { vm.setNavLayout(nav) },
                                            label = { Text(nav.label) },
                                        )
                                    }
                                }
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                    SearchEngine.entries.filter { it != SearchEngine.CUSTOM }.forEach { eng ->
                                        FilterChip(
                                            selected = settings.defaultSearchEngine == eng,
                                            onClick = { vm.setSearchEngine(eng) },
                                            label = { Text(eng.label, fontSize = 11.5.sp) },
                                        )
                                    }
                                }
                                ToggleManageRow("Autotype Suggestions", "Inline domain completion & web autocomplete", settings.autotypeEnabled) { v ->
                                    vm.updateSettings { it.copy(autotypeEnabled = v) }
                                }
                            }
                        }

                        item {
                            var keyInput by remember(settings.activeAiProvider) { mutableStateOf("") }
                            val prov = settings.activeAiProvider
                            val hasSaved = state.keySaveStatus[prov] == true
                            var modelInput by remember(settings.activeAiModel) { mutableStateOf(settings.activeAiModel) }

                            SectionBlock("AI Assistant & Encrypted Key Vault") {
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                    AiProviderKind.entries.forEach { p ->
                                        FilterChip(
                                            selected = prov == p,
                                            onClick = {
                                                vm.updateSettings { it.copy(activeAiProvider = p, activeAiModel = p.defaultModel) }
                                                modelInput = p.defaultModel
                                            },
                                            label = { Text(p.label, fontSize = 11.5.sp) },
                                        )
                                    }
                                }

                                OutlinedTextField(
                                    value = modelInput,
                                    onValueChange = {
                                        modelInput = it
                                        vm.updateSettings { s -> s.copy(activeAiModel = it) }
                                    },
                                    label = { Text("Model Name") },
                                    singleLine = true,
                                    modifier = Modifier.fillMaxWidth(),
                                )

                                if (prov.requiresKey) {
                                    Surface(
                                        color = if (hasSaved) Color(0x224ADE80) else Color(0x22FBBF24),
                                        contentColor = if (hasSaved) Color(0xFF4ADE80) else Color(0xFFFBBF24),
                                        shape = RoundedCornerShape(999.dp),
                                    ) {
                                        Text(
                                            text = if (hasSaved) "Key Status: Saved in Android Keystore (${vm.maskedAiKey(prov)})" else "Key Status: Needs API Key",
                                            fontSize = 11.5.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            color = if (hasSaved) Color(0xFF4ADE80) else Color(0xFFFBBF24),
                                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                                        )
                                    }

                                    OutlinedTextField(
                                        value = keyInput,
                                        onValueChange = { keyInput = it },
                                        label = { Text("API Key for ${prov.label}") },
                                        visualTransformation = PasswordVisualTransformation(),
                                        singleLine = true,
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        Button(onClick = { vm.saveAiApiKey(prov, keyInput); keyInput = "" }, modifier = Modifier.weight(1f)) {
                                            Icon(Icons.Rounded.Key, null, modifier = Modifier.size(16.dp))
                                            Spacer(Modifier.width(5.dp))
                                            Text("Save Key")
                                        }
                                        OutlinedButton(onClick = { vm.clearAiApiKey(prov) }) { Text("Clear") }
                                        OutlinedButton(onClick = { vm.testAiConnection() }) { Text("Test") }
                                    }
                                } else {
                                    Button(onClick = { vm.testAiConnection() }) {
                                        Icon(Icons.Rounded.AutoAwesome, null, modifier = Modifier.size(16.dp))
                                        Spacer(Modifier.width(5.dp))
                                        Text("Test Active AI Engine")
                                    }
                                }

                                if (state.keyTestOutput.isNotEmpty()) {
                                    Text(state.keyTestOutput, fontSize = 12.sp, color = MaterialTheme.colorScheme.primary)
                                }
                            }
                        }

                        item {
                            val pid = remember { android.os.Process.myPid() }
                            val activePort = state.mcpListeningPort
                            val effectivePort = activePort ?: settings.mcpPort
                            val devtoolsSocket = "webview_devtools_remote_$pid"
                            SectionBlock("System MCP Server & Remote Debugging") {
                                Surface(
                                    color = if (activePort != null) Color(0x224ADE80) else if (state.mcpError != null) Color(0x22F87171) else Color(0x2294A3B8),
                                    shape = RoundedCornerShape(999.dp),
                                ) {
                                    Text(
                                        text = when {
                                            state.mcpError != null -> "Error: ${state.mcpError}"
                                            activePort != null -> "MCP Listening · http://127.0.0.1:$activePort/mcp (${state.mcpRequestCount} req)"
                                            else -> "MCP Server Stopped (127.0.0.1:${settings.mcpPort})"
                                        },
                                        fontSize = 11.5.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        color = if (activePort != null) Color(0xFF4ADE80) else if (state.mcpError != null) Color(0xFFF87171) else MaterialTheme.colorScheme.onSurfaceVariant,
                                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                                    )
                                }

                                ToggleManageRow(
                                    "Local System MCP Server",
                                    "Expose tabs, WebView DOM/JS execution, Ad Shield & device debug info on 127.0.0.1",
                                    settings.mcpServerEnabled,
                                ) { v ->
                                    vm.setMcpServerEnabled(v)
                                }

                                var customPortDraft by remember(settings.mcpPort) { mutableStateOf(settings.mcpPort.toString()) }
                                Text("MCP Port (${settings.mcpPort})", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    listOf(9229, 9230, 9333).forEach { port ->
                                        FilterChip(
                                            selected = settings.mcpPort == port,
                                            onClick = { vm.updateMcpPort(port) },
                                            label = { Text("$port") },
                                        )
                                    }
                                }
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                                    OutlinedTextField(
                                        value = customPortDraft,
                                        onValueChange = { s -> customPortDraft = s.filter(Char::isDigit).take(5) },
                                        label = { Text("Custom Port (1024-65535)") },
                                        singleLine = true,
                                        modifier = Modifier.weight(1f),
                                    )
                                    OutlinedButton(onClick = {
                                        val parsed = customPortDraft.toIntOrNull()
                                        if (parsed != null && parsed in 1024..65535) {
                                            vm.updateMcpPort(parsed)
                                            vm.showToast("MCP port updated to $parsed")
                                        } else {
                                            vm.showToast("Enter a valid TCP port (1024-65535)")
                                        }
                                    }) {
                                        Text("Apply")
                                    }
                                }

                                ToggleManageRow(
                                    "Require Bearer Token Auth",
                                    "Require Authorization: Bearer <token> header for /mcp requests",
                                    settings.mcpRequireAuth,
                                ) { v ->
                                    vm.updateSettings { it.copy(mcpRequireAuth = v) }
                                }

                                if (settings.mcpAuthToken.isNotBlank()) {
                                    Text(
                                        text = "Token: ${settings.mcpAuthToken.take(8)}••••••••",
                                        fontFamily = FontFamily.Monospace,
                                        fontSize = 11.5.sp,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }

                                ToggleManageRow(
                                    "WebView Remote Debugging (DevTools)",
                                    "Enable chrome://inspect/#devices & ADB DevTools socket ($devtoolsSocket)",
                                    settings.remoteDebuggingEnabled || BuildConfig.DEBUG,
                                ) { v ->
                                    vm.updateSettings { it.copy(remoteDebuggingEnabled = v) }
                                }

                                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    OutlinedButton(onClick = {
                                        val authLine = if (settings.mcpRequireAuth && settings.mcpAuthToken.isNotBlank()) {
                                            ",\n      \"headers\": { \"Authorization\": \"Bearer ${settings.mcpAuthToken}\" }"
                                        } else {
                                            ""
                                        }
                                        val cfg = """{
  "mcpServers": {
    "brexzen-search-android": {
      "url": "http://127.0.0.1:$effectivePort/mcp"$authLine
    }
  }
}"""
                                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                        cm.setPrimaryClip(ClipData.newPlainText("Brexzen Android MCP Config", cfg))
                                        vm.showToast("Copied MCP JSON config")
                                    }) {
                                        Icon(Icons.Rounded.ContentCopy, null, modifier = Modifier.size(15.dp))
                                        Spacer(Modifier.width(5.dp))
                                        Text("Copy MCP Config")
                                    }
                                    OutlinedButton(onClick = {
                                        val adbCmd = "adb forward tcp:$effectivePort tcp:$effectivePort && adb forward tcp:9222 localabstract:$devtoolsSocket"
                                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                        cm.setPrimaryClip(ClipData.newPlainText("ADB Forward Commands", adbCmd))
                                        vm.showToast("Copied ADB forward commands")
                                    }) {
                                        Icon(Icons.Rounded.ContentCopy, null, modifier = Modifier.size(15.dp))
                                        Spacer(Modifier.width(5.dp))
                                        Text("Copy ADB Cmd")
                                    }
                                    OutlinedButton(onClick = { vm.regenerateMcpToken() }) {
                                        Text("Rotate Token")
                                    }
                                    Button(onClick = { vm.testMcpServer() }) {
                                        Text("Ping MCP")
                                    }
                                }
                                if (state.mcpTestOutput.isNotEmpty()) {
                                    Text(state.mcpTestOutput, fontSize = 12.sp, color = MaterialTheme.colorScheme.primary)
                                }
                            }
                        }

                        item {
                            SectionBlock("Workspace Backup & Version Info") {
                                Text("Brexzen Search Android v${BuildConfig.VERSION_NAME} (Build ${BuildConfig.VERSION_CODE}) · Kotlin Jetpack Compose", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                OutlinedButton(
                                    onClick = {
                                        val dump = vm.exportWorkspaceJson()
                                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                        cm.setPrimaryClip(ClipData.newPlainText("Brexzen Search Backup JSON", dump))
                                        val share = Intent(Intent.ACTION_SEND).apply {
                                            type = "text/plain"
                                            putExtra(Intent.EXTRA_TEXT, dump)
                                        }
                                        context.startActivity(Intent.createChooser(share, "Export Brexzen Search Workspace JSON"))
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                ) {
                                    Icon(Icons.Rounded.Share, null, modifier = Modifier.size(16.dp))
                                    Spacer(Modifier.width(6.dp))
                                    Text("Export Workspace Backup JSON")
                                }
                            }
                        }
                    }
                }
                item { Spacer(Modifier.height(24.dp)) }
            }
        }
    }
}

@Composable
private fun ManageMetricCard(label: String, value: String, modifier: Modifier) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceVariant,
        shape = RoundedCornerShape(16.dp),
        modifier = modifier,
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Text(value, fontWeight = FontWeight.SemiBold, fontSize = 20.sp, color = MaterialTheme.colorScheme.primary)
            Text(label, fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun SectionBlock(title: String, content: @Composable () -> Unit) {
    Surface(
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(title, fontWeight = FontWeight.Bold, fontSize = 14.5.sp)
            content()
        }
    }
}

@Composable
private fun ToggleManageRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
            Text(title, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
            Text(subtitle, fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

private fun generateStrongPassword(length: Int = 18): String {
    val chars = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*"
    val rng = SecureRandom()
    return (1..length).map { chars[rng.nextInt(chars.length)] }.joinToString("")
}

@Composable
private fun CloudSyncSectionContent(
    state: BrowserUiState,
    settings: AppSettings,
    vm: BrowserViewModel,
) {
    val context = LocalContext.current
    val cs = state.cloudSyncStatus
    var authTab by remember { mutableStateOf(0) } // 0 = Sign In, 1 = Create Profile, 2 = Forgot Password
    var emailDraft by remember(cs.email) { mutableStateOf(cs.email) }
    var accPass by remember { mutableStateOf("") }
    var confirmCode by remember { mutableStateOf("") }
    var forgotOtpSent by remember { mutableStateOf(false) }
    var masterPass by remember { mutableStateOf("") }
    var unlockCode by remember { mutableStateOf("") }
    var useCodeUnlock by remember { mutableStateOf(false) }
    var rememberDev by remember { mutableStateOf(true) }
    var q1Idx by remember { mutableStateOf(0) }
    var q2Idx by remember { mutableStateOf(1) }
    var a1 by remember { mutableStateOf("") }
    var a2 by remember { mutableStateOf("") }
    var showDevEndpoint by remember { mutableStateOf(false) }
    var epDraft by remember(cs.endpoint) { mutableStateOf(settings.cloudSyncEndpoint) }

    val qPresets = remember {
        listOf(
            "What city did you grow up in?",
            "What was your first pet's name?",
            "What was the name of your first school?",
            "What is your favorite book or movie?",
        )
    }

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        // Header matching Demo 3: Live Profile Sync Status + Connected Devices
        SectionBlock("Cloud Profile & Sync") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = settings.identity.firstName.ifBlank { cs.email.substringBefore('@').ifBlank { "Profile" } },
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    Text(
                        text = if (cs.signedIn) "${cs.email} · Rev #${cs.revision}" else "Sign in once to sync everywhere",
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Surface(
                    color = if (cs.unlocked) Color(0x1E4CC38A) else MaterialTheme.colorScheme.surfaceVariant,
                    shape = RoundedCornerShape(999.dp),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                ) {
                    Text(
                        text = when {
                            cs.syncing -> "Syncing"
                            cs.unlocked -> "Live Sync ON"
                            cs.signedIn -> "Locked"
                            else -> "Local"
                        },
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                        color = if (cs.unlocked) Color(0xFF4CC38A) else MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                    )
                }
            }

            if (!cs.lastError.isNullOrBlank()) {
                Text(cs.lastError, fontSize = 12.sp, color = MaterialTheme.colorScheme.error)
            }

            if (cs.signedIn && cs.connectedDevices.isNotEmpty()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Connected Devices", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    TextButton(onClick = { vm.cloudRefreshDevices() }) { Text("Refresh", fontSize = 12.sp) }
                }
                cs.connectedDevices.forEach { dev ->
                    val isSelf = dev.deviceId == cs.deviceId
                    Surface(
                        color = MaterialTheme.colorScheme.surfaceVariant,
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = if (isSelf) "${dev.deviceName} (This Device)" else dev.deviceName,
                                    fontSize = 12.5.sp,
                                    fontWeight = FontWeight.Medium,
                                )
                                Text(
                                    text = "${dev.platform} · ${dev.engine}",
                                    fontSize = 11.sp,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            if (!isSelf) {
                                TextButton(onClick = { vm.cloudRevokeDevice(dev.deviceId) }) {
                                    Text("Revoke", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.error)
                                }
                            } else {
                                Text("Online", fontSize = 11.sp, color = Color(0xFF4CC38A))
                            }
                        }
                    }
                }
            }

            if (cs.unlocked) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = { vm.cloudSyncNow() }, modifier = Modifier.weight(1f)) {
                        Text(if (cs.syncing) "Syncing…" else "Restore All Data & Sync Now")
                    }
                    OutlinedButton(onClick = { vm.cloudSignOut() }) { Text("Sign Out") }
                }
            } else if (cs.signedIn) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { vm.cloudLockVault() }, modifier = Modifier.weight(1f)) { Text("Lock") }
                    OutlinedButton(onClick = { vm.cloudSignOut() }, modifier = Modifier.weight(1f)) { Text("Sign Out") }
                }
            }
        }

        if (!state.cloudSaveCodeReveal.isNullOrBlank()) {
            val code = state.cloudSaveCodeReveal
            SectionBlock("Emergency User Save Code") {
                Text("Optional offline recovery code alongside Email OTP + Security Questions:", fontSize = 12.sp)
                Text(code, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Medium, fontSize = 12.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = {
                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                        cm.setPrimaryClip(ClipData.newPlainText("User Save Code", code))
                        vm.showToast("Save Code copied")
                    }, modifier = Modifier.weight(1f)) { Text("Copy") }
                    OutlinedButton(onClick = { vm.ackCloudSaveCode() }) { Text("Dismiss") }
                }
            }
        }

        if (!cs.signedIn && !cs.pendingConfirmation) {
            SectionBlock("Profile Login, Creation & OTP Recovery") {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("Sign In", "Create Profile", "Forgot Password").forEachIndexed { idx, lbl ->
                        FilterChip(
                            selected = authTab == idx,
                            onClick = { authTab = idx },
                            label = { Text(lbl, fontSize = 11.5.sp) },
                        )
                    }
                }
                OutlinedTextField(emailDraft, { emailDraft = it }, label = { Text("Email") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                if (authTab != 2) {
                    OutlinedTextField(
                        accPass,
                        { accPass = it },
                        label = { Text(if (authTab == 1) "Create Password (12+ chars)" else "Account Password") },
                        visualTransformation = PasswordVisualTransformation(),
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Button(
                        enabled = !cs.syncing && emailDraft.contains("@"),
                        onClick = {
                            if (authTab == 0) vm.cloudSignIn("", emailDraft, accPass)
                            else vm.cloudRegister("", emailDraft, accPass)
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(if (authTab == 0) "Sign In & Auto-Restore" else "Create Profile & Send OTP")
                    }
                } else {
                    Button(
                        enabled = emailDraft.contains("@"),
                        onClick = {
                            vm.cloudForgotPassword("", emailDraft)
                            forgotOtpSent = true
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Send 6-Digit Reset OTP") }
                    if (forgotOtpSent) {
                        OutlinedTextField(confirmCode, { confirmCode = it }, label = { Text("6-Digit Email OTP") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                        OutlinedTextField(accPass, { accPass = it }, label = { Text("New Password (12+ chars)") }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
                        OutlinedTextField(a1, { a1 = it }, label = { Text("Security Answer 1") }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
                        OutlinedTextField(a2, { a2 = it }, label = { Text("Security Answer 2") }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
                        Button(
                            enabled = confirmCode.length == 6 && accPass.length >= 12,
                            onClick = { vm.cloudRecoverWithOtpAndSecQa("", emailDraft, confirmCode, accPass, listOf(a1, a2)) },
                            modifier = Modifier.fillMaxWidth(),
                        ) { Text("Verify OTP + Questions & Restore") }
                    }
                }
            }
        } else if (cs.pendingConfirmation && !cs.signedIn) {
            SectionBlock("Verify 6-Digit Email OTP") {
                OutlinedTextField(confirmCode, { confirmCode = it }, label = { Text("6-Digit OTP") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { vm.cloudResendCode("", emailDraft) }, modifier = Modifier.weight(1f)) { Text("Resend") }
                    Button(onClick = { vm.cloudConfirm("", emailDraft, confirmCode, accPass) }, modifier = Modifier.weight(1.4f)) { Text("Verify & Sign In") }
                }
            }
        } else if (!cs.envelopeInitialized) {
            SectionBlock("Set Security Questions & Initialize Vault") {
                OutlinedTextField(masterPass, { masterPass = it }, label = { Text("Vault Passphrase (8+ chars)") }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(a1, { a1 = it }, label = { Text(qPresets[q1Idx]) }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(a2, { a2 = it }, label = { Text(qPresets[q2Idx]) }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
                Button(
                    onClick = {
                        vm.cloudSetupVault(masterPass, rememberDev, listOf(qPresets[q1Idx], qPresets[q2Idx]), listOf(a1, a2))
                        masterPass = ""
                        a1 = ""
                        a2 = ""
                    },
                    enabled = masterPass.length >= 8,
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Enable Live Cloud Sync") }
            }
        } else if (!cs.unlocked) {
            SectionBlock("Unlock Cloud Vault") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(selected = !useCodeUnlock, onClick = { useCodeUnlock = false }, label = { Text("Passphrase") })
                    FilterChip(selected = useCodeUnlock, onClick = { useCodeUnlock = true }, label = { Text("Save Code") })
                }
                if (!useCodeUnlock) {
                    OutlinedTextField(masterPass, { masterPass = it }, label = { Text("Passphrase") }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
                    Button(onClick = { vm.cloudUnlock(masterPass, false, rememberDev); masterPass = "" }, modifier = Modifier.fillMaxWidth()) { Text("Unlock & Sync") }
                } else {
                    OutlinedTextField(unlockCode, { unlockCode = it }, label = { Text("BREX-XXXX-... Save Code") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                    Button(onClick = { vm.cloudUnlock(unlockCode, true, rememberDev); unlockCode = "" }, modifier = Modifier.fillMaxWidth()) { Text("Restore via Save Code") }
                }
            }
        } else {
            SectionBlock("Cloud Recovery Security Questions") {
                Text(
                    if (cs.hasSecurityQuestions) "Two Argon2id-encrypted recovery questions saved on cloud." else "Add 2 security questions for instant OTP password recovery.",
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                OutlinedTextField(a1, { a1 = it }, label = { Text(qPresets[q1Idx]) }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(a2, { a2 = it }, label = { Text(qPresets[q2Idx]) }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
                Button(
                    enabled = a1.trim().length >= 2 && a2.trim().length >= 2,
                    onClick = {
                        vm.cloudSaveSecurityQuestions(listOf(qPresets[q1Idx], qPresets[q2Idx]), listOf(a1.trim(), a2.trim()))
                        a1 = ""
                        a2 = ""
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text(if (cs.hasSecurityQuestions) "Update Security Questions" else "Save Security Questions") }
            }
        }

        SectionBlock("Synced Automatically") {
            ToggleManageRow("History & Open Tabs", "Live timeline & non-private tabs", settings.cloudSyncHistoryRules) { v ->
                vm.updateSettings { it.copy(cloudSyncHistoryRules = v) }
            }
            ToggleManageRow("Passwords Vault & AI Keys", "E2EE encrypted credentials", settings.cloudSyncPasswords) { v ->
                vm.updateSettings { it.copy(cloudSyncPasswords = v) }
            }
            ToggleManageRow("Spaces, Bookmarks & Member ID", "Workspaces, Favorites & Pass card", settings.cloudSyncSpacesBookmarks) { v ->
                vm.updateSettings { it.copy(cloudSyncSpacesBookmarks = v && true, cloudSyncProfile = v) }
            }
            ToggleManageRow("Shield Rules & Preferences", "Filter lists, search engine & look", settings.cloudSyncProfile) { v ->
                vm.updateSettings { it.copy(cloudSyncProfile = v) }
            }
            TextButton(onClick = { showDevEndpoint = !showDevEndpoint }) {
                Text(if (showDevEndpoint) "Hide Developer Server Override" else "Developer: Custom Sync Server URL")
            }
            if (showDevEndpoint) {
                OutlinedTextField(
                    value = epDraft,
                    onValueChange = { epDraft = it },
                    label = { Text("Custom AWS Sync URL (Optional)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Button(
                    onClick = { vm.updateSettings { it.copy(cloudSyncEndpoint = epDraft.trim().trimEnd('/')) }; vm.showToast("Saved server override") },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Save Server Override") }
            }
        }
    }
}
