package com.brexther.brexsearch.ui.components

import androidx.compose.animation.AnimatedContent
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.ArrowForward
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Badge
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import com.brexther.brexsearch.BuildConfig
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.HomeTheme
import com.brexther.brexsearch.model.MemberIdentity
import com.brexther.brexsearch.model.NavigationLayout
import com.brexther.brexsearch.model.SearchEngine
import com.brexther.brexsearch.model.ShieldLevel
import com.brexther.brexsearch.model.ThemeLook

private val STEP_LABELS = listOf("1. Look", "2. Workspace", "3. Shield & AI", "4. Your ID")
private val SUGGESTED_ROLES = listOf("Developer", "Designer", "Student", "Founder", "Researcher", "Creator")

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SetupGuideOverlay(
    initialStep: Int,
    settings: AppSettings,
    activeSpace: BrowserSpace,
    onSelectHomeTheme: (HomeTheme) -> Unit,
    onSelectLook: (ThemeLook) -> Unit,
    onSelectNavLayout: (NavigationLayout) -> Unit,
    onSelectSearchEngine: (SearchEngine) -> Unit,
    onLoadDemoWorkspace: () -> Unit,
    onUpdateShieldLevel: (ShieldLevel) -> Unit,
    onToggleClickStripper: (Boolean) -> Unit,
    onToggleHttpsFirst: (Boolean) -> Unit,
    onToggleDusk: (Boolean) -> Unit,
    onToggleAi: (Boolean) -> Unit,
    onPickSpaceColor: (String) -> Unit,
    onSkip: () -> Unit,
    onMintAndFinish: (firstName: String, age: String, role: String) -> Unit,
) {
    var step by remember(initialStep) { mutableIntStateOf(initialStep.coerceIn(0, 3)) }
    var firstName by remember(settings.identity.firstName) { mutableStateOf(settings.identity.firstName) }
    var age by remember(settings.identity.age) { mutableStateOf(settings.identity.age) }
    var role by remember(settings.identity.role) { mutableStateOf(settings.identity.role.ifBlank { "Developer" }) }
    var errorMsg by remember { mutableStateOf("") }

    val wizardScheme = darkColorScheme(
        primary = MaterialTheme.colorScheme.primary,
        onPrimary = Color.White,
        background = Color(0xFF09090B),
        surface = Color(0xFF111114),
        surfaceVariant = Color(0xFF18181B),
        onBackground = Color(0xFFFAFAFA),
        onSurface = Color(0xFFFAFAFA),
        onSurfaceVariant = Color(0xFFA1A1AA),
        outline = Color(0xFF27272A),
    )

    MaterialTheme(colorScheme = wizardScheme) {
        CompositionLocalProvider(LocalContentColor provides Color(0xFFFAFAFA)) {
            Surface(
                modifier = Modifier.fillMaxSize(),
                color = Color(0xFA09090B),
                contentColor = Color(0xFFFAFAFA),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .statusBarsPadding()
                        .navigationBarsPadding()
                        .imePadding()
                        .padding(horizontal = 18.dp, vertical = 14.dp),
                ) {
                    // Top Brand Bar + Skip
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text("Brexzen Search Android", fontWeight = FontWeight.SemiBold, fontSize = 16.sp, color = Color.White)
                            Text("Setup Guide · v${BuildConfig.VERSION_NAME.substringBefore("-")}", fontSize = 11.5.sp, color = Color(0xFFA1A1AA))
                        }
                        TextButton(onClick = onSkip) {
                            Text("Skip Setup", color = Color(0xFF93C5FD))
                        }
                    }

            Spacer(Modifier.height(10.dp))

            // Step Progress Track
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                STEP_LABELS.forEachIndexed { idx, label ->
                    val active = idx == step
                    val done = idx < step
                    Surface(
                        color = when {
                            active -> MaterialTheme.colorScheme.primary.copy(alpha = 0.25f)
                            done -> Color(0x224ADE80)
                            else -> Color(0x14FFFFFF)
                        },
                        contentColor = Color.White,
                        border = BorderStroke(
                            1.dp,
                            when {
                                active -> MaterialTheme.colorScheme.primary
                                done -> Color(0x664ADE80)
                                else -> Color(0x22FFFFFF)
                            },
                        ),
                        shape = RoundedCornerShape(999.dp),
                        modifier = Modifier
                            .weight(1f)
                            .clickable { errorMsg = ""; step = idx },
                    ) {
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier.padding(vertical = 7.dp, horizontal = 4.dp),
                        ) {
                            Text(
                                text = label,
                                fontSize = 11.sp,
                                fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                color = Color.White,
                                maxLines = 1,
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(14.dp))

            // Main Step Content
            AnimatedContent(
                targetState = step,
                modifier = Modifier.weight(1f),
                label = "setup_step",
            ) { currentStep ->
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    when (currentStep) {
                        0 -> {
                            StepHeader(
                                icon = { Icon(Icons.Rounded.Palette, null, tint = Color(0xFF93C5FD), modifier = Modifier.size(16.dp)) },
                                kicker = "Welcome to your calmer mobile browser",
                                title = "Choose Your Orbital Look",
                                subtitle = "Pick a generative orbital wallpaper and surface mode for Home & Spaces.",
                            )

                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                ThemeLook.entries.forEach { look ->
                                    FilterChip(
                                        selected = settings.look == look,
                                        onClick = { onSelectLook(look) },
                                        label = { Text(look.label) },
                                    )
                                }
                            }

                            HomeTheme.entries.forEach { theme ->
                                val selected = settings.homeTheme == theme
                                Surface(
                                    color = if (selected) MaterialTheme.colorScheme.primary.copy(alpha = 0.2f) else Color(0x14FFFFFF),
                                    contentColor = Color.White,
                                    border = BorderStroke(1.2.dp, if (selected) MaterialTheme.colorScheme.primary else Color(0x24FFFFFF)),
                                    shape = RoundedCornerShape(16.dp),
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable { onSelectHomeTheme(theme) },
                                ) {
                                    Row(
                                        modifier = Modifier.padding(12.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(width = 64.dp, height = 46.dp)
                                                .clip(RoundedCornerShape(10.dp)),
                                        ) {
                                            OrbitalWallpaper(theme = theme)
                                        }
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(theme.label, fontWeight = FontWeight.Bold, fontSize = 14.sp, color = Color.White)
                                            Text(theme.subtitle, fontSize = 11.5.sp, color = Color(0xFF94A3B8))
                                        }
                                        if (selected) {
                                            Icon(Icons.Rounded.Check, null, tint = MaterialTheme.colorScheme.primary)
                                        }
                                    }
                                }
                            }
                        }

                        1 -> {
                            StepHeader(
                                icon = { Icon(Icons.Rounded.Layers, null, tint = Color(0xFF93C5FD), modifier = Modifier.size(16.dp)) },
                                kicker = "Command Bar & Workspace Management",
                                title = "Ergonomic Mobile Controls",
                                subtitle = "Decide where your thumb reaches, choose your default search engine, and load starter spaces.",
                            )

                            Text("Navigation Bar Placement", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                            NavigationLayout.entries.forEach { nav ->
                                val selected = settings.navLayout == nav
                                SetupChoiceTile(
                                    title = nav.label,
                                    subtitle = nav.description,
                                    selected = selected,
                                    onClick = { onSelectNavLayout(nav) },
                                )
                            }

                            Spacer(Modifier.height(4.dp))
                            Text("Default Search Engine", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                SearchEngine.entries.filter { it != SearchEngine.CUSTOM }.forEach { eng ->
                                    FilterChip(
                                        selected = settings.defaultSearchEngine == eng,
                                        onClick = { onSelectSearchEngine(eng) },
                                        label = { Text(eng.label) },
                                    )
                                }
                            }

                            Spacer(Modifier.height(4.dp))
                            Surface(
                                color = Color(0x16FFFFFF),
                                contentColor = Color.White,
                                shape = RoundedCornerShape(16.dp),
                                border = BorderStroke(1.dp, Color(0x24FFFFFF)),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Row(
                                    modifier = Modifier.padding(14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text("Arc-Style Demo Workspace", fontWeight = FontWeight.Bold, fontSize = 13.5.sp)
                                        Text("Populate Favorites dock, Read Later & Road Trip folders", fontSize = 11.5.sp, color = Color(0xFF94A3B8))
                                    }
                                    Spacer(Modifier.width(8.dp))
                                    OutlinedButton(onClick = onLoadDemoWorkspace) {
                                        Text("Load Demo")
                                    }
                                }
                            }
                        }

                        2 -> {
                            StepHeader(
                                icon = { Icon(Icons.Rounded.Shield, null, tint = Color(0xFF4ADE80), modifier = Modifier.size(16.dp)) },
                                kicker = "Built-in Ad Blocker, Privacy & AI",
                                title = "Brexzen Shield & Assistants",
                                subtitle = "Configure real-time ad & tracker blocking, YouTube guard, Dusk darkener, and AI sidecar.",
                            )

                            Text("Ad & Tracker Blocking Mode", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                            ShieldLevel.entries.forEach { lvl ->
                                SetupChoiceTile(
                                    title = "Shield: ${lvl.label}",
                                    subtitle = lvl.description,
                                    selected = settings.shieldLevel == lvl,
                                    onClick = { onUpdateShieldLevel(lvl) },
                                )
                            }

                            SetupToggleRow(
                                title = "Click-Tracker URL Stripper",
                                subtitle = "Strips fbclid, gclid, ttclid & ad parameters automatically",
                                checked = settings.stripClickTrackers,
                                onCheckedChange = onToggleClickStripper,
                            )
                            SetupToggleRow(
                                title = "HTTPS-First Navigation",
                                subtitle = "Automatically upgrades insecure HTTP sites to HTTPS",
                                checked = settings.httpsFirst,
                                onCheckedChange = onToggleHttpsFirst,
                            )
                            SetupToggleRow(
                                title = "Dusk Smart Dark Mode",
                                subtitle = "Adaptive dark filter for bright white web pages",
                                checked = settings.darkenLightPages,
                                onCheckedChange = onToggleDusk,
                            )
                            SetupToggleRow(
                                title = "Brexzen AI Sidecar",
                                subtitle = "Instant offline page summarizer + Keystore-encrypted cloud AI",
                                checked = settings.aiEnabled,
                                onCheckedChange = onToggleAi,
                            )
                        }

                        3 -> {
                            StepHeader(
                                icon = { Icon(Icons.Rounded.Badge, null, tint = Color(0xFFFDE047), modifier = Modifier.size(16.dp)) },
                                kicker = "Final Step · Mint Your Personal Pass",
                                title = "Create Your Brexzen ID Card",
                                subtitle = "Enter your First Name, Age, and Role to generate your interactive brushed-metal HoloSpot Member ID right after setup.",
                            )

                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                OutlinedTextField(
                                    value = firstName,
                                    onValueChange = { errorMsg = ""; firstName = it },
                                    label = { Text("First Name") },
                                    placeholder = { Text("Alex") },
                                    singleLine = true,
                                    modifier = Modifier.weight(1.4f),
                                )
                                OutlinedTextField(
                                    value = age,
                                    onValueChange = { errorMsg = ""; age = it.filter { ch -> ch.isDigit() }.take(3) },
                                    label = { Text("Age") },
                                    placeholder = { Text("22") },
                                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                    singleLine = true,
                                    modifier = Modifier.weight(0.9f),
                                )
                            }

                            Text("Role", fontWeight = FontWeight.SemiBold, fontSize = 12.5.sp)
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                SUGGESTED_ROLES.forEach { r ->
                                    FilterChip(
                                        selected = role.equals(r, ignoreCase = true),
                                        onClick = { errorMsg = ""; role = r },
                                        label = { Text(r, fontSize = 12.sp) },
                                    )
                                }
                            }
                            OutlinedTextField(
                                value = role,
                                onValueChange = { errorMsg = ""; role = it },
                                label = { Text("Custom Role") },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )

                            Text("Space Accent Color", fontWeight = FontWeight.SemiBold, fontSize = 12.5.sp)
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                OkLabColor.OFFICIAL_SPACE_SWATCHES.forEach { sw ->
                                    val selected = activeSpace.accentHex.equals(sw.accentHex, ignoreCase = true)
                                    Box(
                                        modifier = Modifier
                                            .size(28.dp)
                                            .clip(CircleShape)
                                            .background(Color(OkLabColor.parseArgb(sw.accentHex)))
                                            .clickable { onPickSpaceColor(sw.accentHex) }
                                            .then(
                                                if (selected) Modifier.padding(2.dp) else Modifier
                                            ),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        if (selected) {
                                            Icon(Icons.Rounded.Check, null, tint = Color.White, modifier = Modifier.size(16.dp))
                                        }
                                    }
                                }
                            }

                            if (errorMsg.isNotEmpty()) {
                                Text(errorMsg, color = Color(0xFFFCA5A5), fontSize = 12.sp)
                            }

                            Spacer(Modifier.height(6.dp))
                            Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                                BrexMemberIdCard(
                                    identity = MemberIdentity(
                                        firstName = firstName,
                                        age = age,
                                        role = role,
                                        memberIdNumber = settings.identity.memberIdNumber.ifBlank { "020037" },
                                        cardVariant = settings.identity.cardVariant,
                                    ),
                                    spaceName = activeSpace.name,
                                    spaceHex = activeSpace.accentHex,
                                    shieldEnabled = settings.shieldLevel != ShieldLevel.OFF,
                                    aiEnabled = settings.aiEnabled,
                                    preview = true,
                                    cardWidth = 224.dp,
                                    showControls = false,
                                )
                            }
                        }
                    }
                }
            }

            Spacer(Modifier.height(10.dp))

            // Footer Navigation
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedButton(
                    enabled = step > 0,
                    onClick = { errorMsg = ""; step = (step - 1).coerceAtLeast(0) },
                ) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Back")
                }

                Text("Step ${step + 1} / 4", fontSize = 12.sp, color = Color(0xFF94A3B8))

                if (step < 3) {
                    Button(onClick = { step += 1 }) {
                        Text("Continue")
                        Spacer(Modifier.width(4.dp))
                        Icon(Icons.AutoMirrored.Rounded.ArrowForward, null, modifier = Modifier.size(16.dp))
                    }
                } else {
                    Button(
                        onClick = {
                            if (firstName.isBlank() || age.isBlank() || role.isBlank()) {
                                errorMsg = "Please fill in First Name, Age, and Role to mint your ID Card."
                            } else {
                                onMintAndFinish(firstName, age, role)
                            }
                        },
                    ) {
                        Icon(Icons.Rounded.AutoAwesome, null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Mint ID & Finish")
                    }
                }
            }
        }
            }
        }
    }
}

@Composable
fun MintedIdCelebrationOverlay(
    identity: MemberIdentity,
    activeSpace: BrowserSpace,
    shieldEnabled: Boolean,
    aiEnabled: Boolean,
    onVariantChange: (String) -> Unit,
    onDone: () -> Unit,
) {
    CompositionLocalProvider(LocalContentColor provides Color.White) {
        Surface(
            modifier = Modifier.fillMaxSize(),
            color = Color(0xFA07090E),
            contentColor = Color.White,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .padding(horizontal = 20.dp, vertical = 18.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Surface(
                        color = Color(0x224ADE80),
                        contentColor = Color(0xFF86EFAC),
                        border = BorderStroke(1.dp, Color(0x664ADE80)),
                        shape = RoundedCornerShape(999.dp),
                    ) {
                        Text(
                            "SETUP COMPLETE · PASS MINTED",
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            letterSpacing = 1.4.sp,
                            color = Color(0xFF86EFAC),
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 5.dp),
                        )
                    }
                    Spacer(Modifier.height(10.dp))
                    Text(
                        "Welcome, ${identity.firstName.ifBlank { "Explorer" }}",
                        fontSize = 24.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Drag to tilt your editorial ID pass in 3D, tap to flip, or share as PNG.",
                        fontSize = 12.5.sp,
                        color = Color(0xFFA1A1AA),
                    )
                }

                BrexMemberIdCard(
                    identity = identity,
                    spaceName = activeSpace.name,
                    spaceHex = activeSpace.accentHex,
                    shieldEnabled = shieldEnabled,
                    aiEnabled = aiEnabled,
                    preview = false,
                    cardWidth = 264.dp,
                    onVariantChange = onVariantChange,
                    showControls = true,
                )

                Button(
                    onClick = onDone,
                    shape = RoundedCornerShape(999.dp),
                    modifier = Modifier.fillMaxWidth().height(50.dp),
                ) {
                    Icon(Icons.Rounded.Check, null)
                    Spacer(Modifier.width(8.dp))
                    Text("Enter Brexzen Search", fontSize = 15.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

@Composable
private fun StepHeader(
    icon: @Composable () -> Unit,
    kicker: String,
    title: String,
    subtitle: String,
) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            icon()
            Text(kicker, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold, color = Color(0xFF93C5FD))
        }
        Text(title, fontSize = 22.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
        Text(subtitle, fontSize = 12.5.sp, color = Color(0xFF94A3B8))
    }
}

@Composable
private fun SetupChoiceTile(
    title: String,
    subtitle: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        color = if (selected) MaterialTheme.colorScheme.primary.copy(alpha = 0.2f) else Color(0x14FFFFFF),
        contentColor = Color.White,
        border = BorderStroke(1.dp, if (selected) MaterialTheme.colorScheme.primary else Color(0x22FFFFFF)),
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick),
    ) {
        Row(
            modifier = Modifier.padding(13.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(title, fontWeight = FontWeight.Bold, fontSize = 13.5.sp, color = Color.White)
                Text(subtitle, fontSize = 11.5.sp, color = Color(0xFF94A3B8))
            }
            if (selected) {
                Icon(Icons.Rounded.Check, null, tint = MaterialTheme.colorScheme.primary)
            }
        }
    }
}

@Composable
private fun SetupToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Surface(
        color = Color(0x14FFFFFF),
        contentColor = Color.White,
        border = BorderStroke(1.dp, Color(0x20FFFFFF)),
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
                Text(title, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp, color = Color.White)
                Text(subtitle, fontSize = 11.5.sp, color = Color(0xFF94A3B8))
            }
            Switch(checked = checked, onCheckedChange = onCheckedChange)
        }
    }
}
