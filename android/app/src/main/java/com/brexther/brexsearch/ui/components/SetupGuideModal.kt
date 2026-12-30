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
import androidx.compose.material.icons.rounded.Badge
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Key
import androidx.compose.material.icons.rounded.MailOutline
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.brexther.brexsearch.core.CloudSyncStatus
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.HomeTheme
import com.brexther.brexsearch.model.MemberIdentity
import com.brexther.brexsearch.model.NavigationLayout
import com.brexther.brexsearch.model.SearchEngine
import com.brexther.brexsearch.model.ShieldLevel
import com.brexther.brexsearch.model.ThemeLook
import com.brexther.brexsearch.ui.theme.BrexPalette

private val SUGGESTED_ROLES = listOf(
    "Developer",
    "Designer",
    "Student",
    "Founder",
    "Researcher",
    "Creator",
)

private val SECURITY_QUESTION_PRESETS = listOf(
    "What city did you grow up in?",
    "What was your first pet's name?",
    "What was the name of your first school?",
    "What is your favorite book or movie?",
    "What street did you live on as a child?",
)

private val STEP_LABELS = listOf("Look", "Login", "Security", "Your ID")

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
    cloudSyncStatus: CloudSyncStatus = CloudSyncStatus(),
    onCloudRegister: (email: String, password: String) -> Unit = { _, _ -> },
    onCloudConfirm: (email: String, code: String, password: String) -> Unit = { _, _, _ -> },
    onCloudResend: (email: String) -> Unit = {},
    onCloudSignIn: (email: String, password: String) -> Unit = { _, _ -> },
    onCloudForgot: (email: String) -> Unit = {},
    onCloudRecoverSecQa: (email: String, otp: String, newPw: String, answers: List<String>) -> Unit = { _, _, _, _ -> },
    onCloudSetupVaultWithQuestions: (passphrase: String, questions: List<String>, answers: List<String>) -> Unit = { _, _, _ -> },
    onCloudSaveQuestions: (questions: List<String>, answers: List<String>) -> Unit = { _, _ -> },
) {
    var step by remember(initialStep) { mutableIntStateOf(initialStep.coerceIn(0, 3)) }
    var firstName by remember(settings.identity.firstName) { mutableStateOf(settings.identity.firstName) }
    var age by remember(settings.identity.age) { mutableStateOf(settings.identity.age) }
    var role by remember(settings.identity.role) { mutableStateOf(settings.identity.role.ifBlank { "Developer" }) }
    var errorMsg by remember { mutableStateOf("") }

    // Auth / OTP / Security Questions state
    var authTab by remember { mutableIntStateOf(0) } // 0 = Create, 1 = Sign In, 2 = Forgot
    var email by remember(cloudSyncStatus.email) { mutableStateOf(cloudSyncStatus.email) }
    var accountPassword by remember { mutableStateOf("") }
    var otpCode by remember { mutableStateOf("") }
    var forgotSent by remember { mutableStateOf(false) }

    var q1Index by remember { mutableIntStateOf(0) }
    var q2Index by remember { mutableIntStateOf(1) }
    var a1 by remember { mutableStateOf("") }
    var a2 by remember { mutableStateOf("") }
    var unlockPassphrase by remember { mutableStateOf("") }

    val primaryInk = BrexPalette.DarkTextPrimary
    val secondaryInk = BrexPalette.DarkTextSecondary
    val cardBg = BrexPalette.DarkCard
    val raisedBg = BrexPalette.DarkRaised
    val hairline = BrexPalette.DarkHairline

    CompositionLocalProvider(LocalContentColor provides primaryInk) {
        Surface(
            modifier = Modifier.fillMaxSize(),
            color = BrexPalette.DarkDeep,
            contentColor = primaryInk,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .padding(horizontal = 20.dp, vertical = 14.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column {
                        Text("Brexzen Search", fontSize = 18.sp, fontWeight = FontWeight.Medium)
                        Text("Profile & cloud sync setup", fontSize = 12.sp, color = secondaryInk)
                    }
                    TextButton(onClick = onSkip) {
                        Text("Use local only", color = BrexPalette.AccentDark)
                    }
                }

                Spacer(Modifier.height(10.dp))

                // 4-step segmented track
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    STEP_LABELS.forEachIndexed { idx, label ->
                        val active = idx == step
                        val done = idx < step
                        Surface(
                            color = when {
                                active -> BrexPalette.AccentDark.copy(alpha = 0.2f)
                                done -> Color(0x1E4CC38A)
                                else -> cardBg
                            },
                            contentColor = primaryInk,
                            border = BorderStroke(
                                1.dp,
                                when {
                                    active -> BrexPalette.AccentDark
                                    done -> Color(0x554CC38A)
                                    else -> hairline
                                },
                            ),
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier
                                .weight(1f)
                                .clickable { errorMsg = ""; step = idx },
                        ) {
                            Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(vertical = 8.dp)) {
                                Text(
                                    text = label,
                                    fontSize = 11.5.sp,
                                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                                    maxLines = 1,
                                )
                            }
                        }
                    }
                }

                Spacer(Modifier.height(16.dp))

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
                                    icon = { Icon(Icons.Rounded.Palette, null, tint = BrexPalette.AccentDark, modifier = Modifier.size(18.dp)) },
                                    kicker = "Appearance & Privacy",
                                    title = "Choose how Brexzen looks",
                                    subtitle = "Select dark or light surfaces, navigation placement, and default tracker blocking.",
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

                                Text("Navigation Bar", fontWeight = FontWeight.Medium, fontSize = 13.sp, color = secondaryInk)
                                NavigationLayout.entries.forEach { nav ->
                                    SetupChoiceTile(
                                        title = nav.label,
                                        subtitle = nav.description,
                                        selected = settings.navLayout == nav,
                                        onClick = { onSelectNavLayout(nav) },
                                    )
                                }

                                SetupToggleRow(
                                    title = "Privacy Shield",
                                    subtitle = "Block ad trackers and telemetry parameters",
                                    checked = settings.shieldLevel != ShieldLevel.OFF,
                                    onCheckedChange = { on -> onUpdateShieldLevel(if (on) ShieldLevel.STANDARD else ShieldLevel.OFF) },
                                )
                                SetupToggleRow(
                                    title = "HTTPS-First Navigation",
                                    subtitle = "Automatically prefer HTTPS connections",
                                    checked = settings.httpsFirst,
                                    onCheckedChange = onToggleHttpsFirst,
                                )

                                Text("Search Engine", fontWeight = FontWeight.Medium, fontSize = 13.sp, color = secondaryInk)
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
                            }

                            1 -> {
                                StepHeader(
                                    icon = { Icon(Icons.Rounded.MailOutline, null, tint = BrexPalette.AccentDark, modifier = Modifier.size(18.dp)) },
                                    kicker = "Profile Sync",
                                    title = "Sign in or create your profile",
                                    subtitle = "One sign-in restores history, open tabs, passwords, and your Member ID across Windows, Linux, and Android.",
                                )

                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    listOf("Create Profile", "Sign In", "Forgot Password").forEachIndexed { idx, label ->
                                        FilterChip(
                                            selected = authTab == idx,
                                            onClick = { errorMsg = ""; authTab = idx },
                                            label = { Text(label, fontSize = 12.sp) },
                                        )
                                    }
                                }

                                if (cloudSyncStatus.signedIn) {
                                    Surface(
                                        color = cardBg,
                                        shape = RoundedCornerShape(12.dp),
                                        border = BorderStroke(1.dp, hairline),
                                        modifier = Modifier.fillMaxWidth(),
                                    ) {
                                        Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                            Text("Signed in as ${cloudSyncStatus.email}", fontSize = 14.sp, fontWeight = FontWeight.Medium)
                                            Text(
                                                if (cloudSyncStatus.unlocked) {
                                                    "Vault unlocked and syncing automatically across your devices."
                                                } else {
                                                    "Continue to Step 3 to save security questions and enable live sync."
                                                },
                                                fontSize = 12.sp,
                                                color = secondaryInk,
                                            )
                                        }
                                    }
                                } else {
                                    OutlinedTextField(
                                        value = email,
                                        onValueChange = { email = it },
                                        label = { Text("Email Address") },
                                        singleLine = true,
                                        modifier = Modifier.fillMaxWidth(),
                                    )

                                    if (authTab != 2) {
                                        OutlinedTextField(
                                            value = accountPassword,
                                            onValueChange = { accountPassword = it },
                                            label = { Text(if (authTab == 0) "Create Password (12+ chars)" else "Account Password") },
                                            visualTransformation = PasswordVisualTransformation(),
                                            singleLine = true,
                                            modifier = Modifier.fillMaxWidth(),
                                        )
                                    }

                                    Button(
                                        enabled = !cloudSyncStatus.syncing,
                                        onClick = {
                                            errorMsg = ""
                                            if (!email.contains("@")) {
                                                errorMsg = "Enter a valid email address."
                                                return@Button
                                            }
                                            when (authTab) {
                                                0 -> {
                                                    if (accountPassword.length < 12) {
                                                        errorMsg = "Use at least 12 characters for your password."
                                                    } else {
                                                        onCloudRegister(email.trim(), accountPassword)
                                                    }
                                                }
                                                1 -> onCloudSignIn(email.trim(), accountPassword)
                                                else -> {
                                                    onCloudForgot(email.trim())
                                                    forgotSent = true
                                                }
                                            }
                                        },
                                        modifier = Modifier.fillMaxWidth(),
                                    ) {
                                        Text(
                                            when (authTab) {
                                                0 -> "Send Email OTP & Create Profile"
                                                1 -> "Sign In & Restore Data"
                                                else -> "Send 6-Digit Reset OTP"
                                            },
                                        )
                                    }

                                    if (cloudSyncStatus.pendingConfirmation || (authTab == 2 && forgotSent)) {
                                        OutlinedTextField(
                                            value = otpCode,
                                            onValueChange = { otpCode = it.filter { ch -> ch.isDigit() }.take(6) },
                                            label = { Text("6-Digit Email OTP Code") },
                                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                            singleLine = true,
                                            modifier = Modifier.fillMaxWidth(),
                                        )
                                        if (authTab == 2) {
                                            OutlinedTextField(
                                                value = accountPassword,
                                                onValueChange = { accountPassword = it },
                                                label = { Text("New Password (12+ chars)") },
                                                visualTransformation = PasswordVisualTransformation(),
                                                singleLine = true,
                                                modifier = Modifier.fillMaxWidth(),
                                            )
                                            OutlinedTextField(
                                                value = a1,
                                                onValueChange = { a1 = it },
                                                label = { Text("Security Answer 1") },
                                                visualTransformation = PasswordVisualTransformation(),
                                                singleLine = true,
                                                modifier = Modifier.fillMaxWidth(),
                                            )
                                            OutlinedTextField(
                                                value = a2,
                                                onValueChange = { a2 = it },
                                                label = { Text("Security Answer 2") },
                                                visualTransformation = PasswordVisualTransformation(),
                                                singleLine = true,
                                                modifier = Modifier.fillMaxWidth(),
                                            )
                                            Button(
                                                enabled = otpCode.length == 6 && accountPassword.length >= 12,
                                                onClick = {
                                                    onCloudRecoverSecQa(email.trim(), otpCode, accountPassword, listOf(a1, a2))
                                                },
                                                modifier = Modifier.fillMaxWidth(),
                                            ) {
                                                Text("Verify OTP + Security Qs & Restore")
                                            }
                                        } else {
                                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                                OutlinedButton(
                                                    onClick = { onCloudResend(email.trim()) },
                                                    modifier = Modifier.weight(1f),
                                                ) {
                                                    Text("Resend OTP")
                                                }
                                                Button(
                                                    enabled = otpCode.length == 6,
                                                    onClick = { onCloudConfirm(email.trim(), otpCode, accountPassword) },
                                                    modifier = Modifier.weight(1.4f),
                                                ) {
                                                    Text("Verify OTP")
                                                }
                                            }
                                        }
                                    }
                                }

                                if (errorMsg.isNotBlank() || !cloudSyncStatus.lastError.isNullOrBlank()) {
                                    Text(
                                        errorMsg.ifBlank { cloudSyncStatus.lastError.orEmpty() },
                                        color = BrexPalette.SemanticRedDark,
                                        fontSize = 12.sp,
                                    )
                                }
                            }

                            2 -> {
                                StepHeader(
                                    icon = { Icon(Icons.Rounded.Key, null, tint = BrexPalette.AccentDark, modifier = Modifier.size(18.dp)) },
                                    kicker = "Zero-Knowledge Recovery",
                                    title = "Set 2 security questions",
                                    subtitle = "Hashed locally with Argon2id so Email OTP + answers restore your vault if you forget your password.",
                                )

                                Text("Question 1", fontSize = 12.sp, color = secondaryInk)
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                    SECURITY_QUESTION_PRESETS.forEachIndexed { idx, q ->
                                        FilterChip(
                                            selected = q1Index == idx,
                                            onClick = { q1Index = idx },
                                            label = { Text(q, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                                        )
                                    }
                                }
                                OutlinedTextField(
                                    value = a1,
                                    onValueChange = { a1 = it },
                                    label = { Text("Answer 1 (Saved Encrypted)") },
                                    visualTransformation = PasswordVisualTransformation(),
                                    singleLine = true,
                                    modifier = Modifier.fillMaxWidth(),
                                )

                                Text("Question 2", fontSize = 12.sp, color = secondaryInk)
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                    SECURITY_QUESTION_PRESETS.forEachIndexed { idx, q ->
                                        FilterChip(
                                            selected = q2Index == idx,
                                            onClick = { q2Index = idx },
                                            label = { Text(q, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                                        )
                                    }
                                }
                                OutlinedTextField(
                                    value = a2,
                                    onValueChange = { a2 = it },
                                    label = { Text("Answer 2 (Saved Encrypted)") },
                                    visualTransformation = PasswordVisualTransformation(),
                                    singleLine = true,
                                    modifier = Modifier.fillMaxWidth(),
                                )

                                if (cloudSyncStatus.signedIn && !cloudSyncStatus.envelopeInitialized && accountPassword.length < 8) {
                                    OutlinedTextField(
                                        value = unlockPassphrase,
                                        onValueChange = { unlockPassphrase = it },
                                        label = { Text("Vault Passphrase (8+ chars)") },
                                        visualTransformation = PasswordVisualTransformation(),
                                        singleLine = true,
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                }

                                Button(
                                    enabled = a1.trim().length >= 2 && a2.trim().length >= 2 && cloudSyncStatus.signedIn,
                                    onClick = {
                                        val qs = listOf(SECURITY_QUESTION_PRESETS[q1Index], SECURITY_QUESTION_PRESETS[q2Index])
                                        val ans = listOf(a1.trim(), a2.trim())
                                        if (!cloudSyncStatus.envelopeInitialized) {
                                            val pw = accountPassword.ifBlank { unlockPassphrase }
                                            if (pw.length >= 8) {
                                                onCloudSetupVaultWithQuestions(pw, qs, ans)
                                                step = 3
                                            } else {
                                                errorMsg = "Enter an 8+ character passphrase."
                                            }
                                        } else if (cloudSyncStatus.unlocked) {
                                            onCloudSaveQuestions(qs, ans)
                                            step = 3
                                        }
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                ) {
                                    Text("Save Questions & Enable Cloud Sync")
                                }

                                if (errorMsg.isNotBlank()) {
                                    Text(errorMsg, color = BrexPalette.SemanticRedDark, fontSize = 12.sp)
                                }
                            }

                            3 -> {
                                StepHeader(
                                    icon = { Icon(Icons.Rounded.Badge, null, tint = BrexPalette.AccentDark, modifier = Modifier.size(18.dp)) },
                                    kicker = "Member Identity",
                                    title = "Create your Brexzen ID",
                                    subtitle = "Personalize your profile pass synced across Windows, Linux, and Android.",
                                )

                                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                    OutlinedTextField(
                                        value = firstName,
                                        onValueChange = { errorMsg = ""; firstName = it },
                                        label = { Text("First Name") },
                                        singleLine = true,
                                        modifier = Modifier.weight(1.4f),
                                    )
                                    OutlinedTextField(
                                        value = age,
                                        onValueChange = { errorMsg = ""; age = it.filter { ch -> ch.isDigit() }.take(3) },
                                        label = { Text("Age") },
                                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                        singleLine = true,
                                        modifier = Modifier.weight(0.9f),
                                    )
                                }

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

                                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                    OkLabColor.OFFICIAL_SPACE_SWATCHES.forEach { sw ->
                                        val selected = activeSpace.accentHex.equals(sw.accentHex, ignoreCase = true)
                                        Box(
                                            modifier = Modifier
                                                .size(28.dp)
                                                .clip(CircleShape)
                                                .background(Color(OkLabColor.parseArgb(sw.accentHex)))
                                                .clickable { onPickSpaceColor(sw.accentHex) },
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            if (selected) {
                                                Icon(Icons.Rounded.Check, null, tint = Color.White, modifier = Modifier.size(16.dp))
                                            }
                                        }
                                    }
                                }

                                if (errorMsg.isNotEmpty()) {
                                    Text(errorMsg, color = BrexPalette.SemanticRedDark, fontSize = 12.sp)
                                }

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

                    Text("${step + 1} / 4", fontSize = 12.sp, color = secondaryInk)

                    if (step < 3) {
                        Button(onClick = { errorMsg = ""; step += 1 }) {
                            Text(if (step == 1 && !cloudSyncStatus.signedIn) "Skip" else "Continue")
                            Spacer(Modifier.width(4.dp))
                            Icon(Icons.AutoMirrored.Rounded.ArrowForward, null, modifier = Modifier.size(16.dp))
                        }
                    } else {
                        Button(
                            onClick = {
                                if (firstName.isBlank() || age.isBlank() || role.isBlank()) {
                                    errorMsg = "Enter First Name, Age, and Role."
                                } else {
                                    onMintAndFinish(firstName, age, role)
                                }
                            },
                        ) {
                            Icon(Icons.Rounded.Check, null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text("Finish")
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
    CompositionLocalProvider(LocalContentColor provides BrexPalette.DarkTextPrimary) {
        Surface(
            modifier = Modifier.fillMaxSize(),
            color = BrexPalette.DarkDeep,
            contentColor = BrexPalette.DarkTextPrimary,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .padding(horizontal = 20.dp, vertical = 20.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        "Setup complete",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                        color = BrexPalette.SemanticGreenDark,
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        identity.firstName.ifBlank { "Member Pass" },
                        fontSize = 24.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Drag to tilt or tap to inspect your Member ID card.",
                        fontSize = 12.5.sp,
                        color = BrexPalette.DarkTextSecondary,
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
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth().height(48.dp),
                ) {
                    Icon(Icons.Rounded.Check, null)
                    Spacer(Modifier.width(8.dp))
                    Text("Start Browsing", fontSize = 14.5.sp, fontWeight = FontWeight.Medium)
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
            Text(kicker, fontSize = 12.sp, fontWeight = FontWeight.Medium, color = BrexPalette.AccentDark)
        }
        Text(title, fontSize = 21.sp, fontWeight = FontWeight.Medium, color = BrexPalette.DarkTextPrimary)
        Text(subtitle, fontSize = 12.5.sp, color = BrexPalette.DarkTextSecondary)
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
        color = if (selected) BrexPalette.AccentDark.copy(alpha = 0.14f) else BrexPalette.DarkCard,
        contentColor = BrexPalette.DarkTextPrimary,
        border = BorderStroke(1.dp, if (selected) BrexPalette.AccentDark else BrexPalette.DarkHairline),
        shape = RoundedCornerShape(12.dp),
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick),
    ) {
        Row(
            modifier = Modifier.padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(title, fontWeight = FontWeight.Medium, fontSize = 13.5.sp)
                Text(subtitle, fontSize = 11.5.sp, color = BrexPalette.DarkTextSecondary)
            }
            if (selected) {
                Icon(Icons.Rounded.Check, null, tint = BrexPalette.AccentDark, modifier = Modifier.size(18.dp))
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
        color = BrexPalette.DarkCard,
        contentColor = BrexPalette.DarkTextPrimary,
        border = BorderStroke(1.dp, BrexPalette.DarkHairline),
        shape = RoundedCornerShape(12.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
                Text(title, fontWeight = FontWeight.Medium, fontSize = 13.5.sp)
                Text(subtitle, fontSize = 11.5.sp, color = BrexPalette.DarkTextSecondary)
            }
            Switch(checked = checked, onCheckedChange = onCheckedChange)
        }
    }
}
