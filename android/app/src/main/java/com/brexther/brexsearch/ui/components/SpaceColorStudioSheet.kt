package com.brexther.brexsearch.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.ThemeLook
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun SpaceColorStudioSheet(
    spaces: List<BrowserSpace>,
    activeSpace: BrowserSpace,
    currentLook: ThemeLook,
    onDismiss: () -> Unit,
    onSwitchSpace: (String) -> Unit,
    onCreateSpace: (name: String, emoji: String, hex: String, isPrivate: Boolean) -> Unit,
    onUpdateSpaceAppearance: (accentHex: String?, strength: Int?) -> Unit,
    onChangeLook: (ThemeLook) -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var showCreateBox by remember { mutableStateOf(false) }
    var newSpaceName by remember { mutableStateOf("") }
    var customHex by remember(activeSpace.accentHex) { mutableStateOf(activeSpace.accentHex) }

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
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 18.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text("Space & OKLab Color Studio", fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
                    Text("Isolate tabs, adjust rotary 0–11 contrast & craft custom themes", fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                OutlinedButton(onClick = { showCreateBox = !showCreateBox }) {
                    Icon(Icons.Rounded.Add, null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Space")
                }
            }

            // Space Switcher Bar
            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                items(spaces, key = { it.id }) { sp ->
                    val selected = sp.id == activeSpace.id
                    Surface(
                        color = if (selected) Color(OkLabColor.parseArgb(sp.accentHex)).copy(alpha = 0.24f) else MaterialTheme.colorScheme.surfaceVariant,
                        contentColor = MaterialTheme.colorScheme.onSurface,
                        border = BorderStroke(
                            1.2.dp,
                            if (selected) Color(OkLabColor.parseArgb(sp.accentHex)) else Color.Transparent,
                        ),
                        shape = RoundedCornerShape(999.dp),
                        modifier = Modifier.clickable { onSwitchSpace(sp.id) },
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(sp.emoji, fontSize = 14.sp)
                            Text(sp.name, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                            if (sp.isPrivate) {
                                Icon(Icons.Rounded.Lock, null, modifier = Modifier.size(13.dp))
                            }
                        }
                    }
                }
            }

            if (showCreateBox) {
                Surface(
                    color = MaterialTheme.colorScheme.surfaceVariant,
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = newSpaceName,
                            onValueChange = { newSpaceName = it },
                            label = { Text("New Space Name (e.g. Research)") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedButton(
                                onClick = {
                                    onCreateSpace(newSpaceName.ifBlank { "Research" }, "S", customHex, false)
                                    newSpaceName = ""
                                    showCreateBox = false
                                },
                                modifier = Modifier.weight(1f),
                            ) {
                                Text("Add Standard Space")
                            }
                            OutlinedButton(
                                onClick = {
                                    onCreateSpace(newSpaceName.ifBlank { "Vault Private" }, "P", "#C1575C", true)
                                    newSpaceName = ""
                                    showCreateBox = false
                                },
                                modifier = Modifier.weight(1f),
                            ) {
                                Text("Add Private Space")
                            }
                        }
                    }
                }
            }

            // Look Mode Row + Swatches + Rotary 0-11 Dial
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RotaryTintDial(
                    value = activeSpace.strength,
                    accentColor = Color(OkLabColor.parseArgb(activeSpace.accentHex)),
                    onValueChange = { s -> onUpdateSpaceAppearance(null, s) },
                )

                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        ThemeLook.entries.forEach { look ->
                            FilterChip(
                                selected = currentLook == look,
                                onClick = { onChangeLook(look) },
                                label = { Text(look.label, fontSize = 11.5.sp) },
                            )
                        }
                    }

                    // 8 Official Swatches (4x2)
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        OkLabColor.OFFICIAL_SPACE_SWATCHES.chunked(4).forEach { row ->
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                row.forEach { sw ->
                                    val selected = activeSpace.accentHex.equals(sw.accentHex, ignoreCase = true)
                                    Box(
                                        modifier = Modifier
                                            .size(34.dp)
                                            .clip(CircleShape)
                                            .background(
                                                Brush.linearGradient(
                                                    listOf(
                                                        Color(OkLabColor.parseArgb(sw.accentHex)),
                                                        Color(OkLabColor.parseArgb(sw.secondaryHex)),
                                                    )
                                                )
                                            )
                                            .border(
                                                if (selected) 2.5.dp else 1.dp,
                                                if (selected) Color.White else Color(0x33FFFFFF),
                                                CircleShape,
                                            )
                                            .clickable {
                                                customHex = sw.accentHex
                                                onUpdateSpaceAppearance(sw.accentHex, null)
                                            },
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        if (selected) {
                                            Icon(Icons.Rounded.Check, null, tint = Color.White, modifier = Modifier.size(16.dp))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Custom Hue Slider for infinite Space color tuning
            var hue by remember { mutableStateOf(210f) }
            Column {
                Text("Custom Hue Fine-Tuner (${activeSpace.accentHex})", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Slider(
                    value = hue,
                    onValueChange = { newHue ->
                        hue = newHue
                        val hsv = floatArrayOf(newHue, 0.58f, 0.78f)
                        val argb = android.graphics.Color.HSVToColor(hsv)
                        val hex = "#%06X".format(0xFFFFFF and argb)
                        customHex = hex
                        onUpdateSpaceAppearance(hex, null)
                    },
                    valueRange = 0f..360f,
                )
            }

            Spacer(Modifier.height(10.dp))
        }
    }
}

@Composable
private fun RotaryTintDial(
    value: Int,
    accentColor: Color,
    onValueChange: (Int) -> Unit,
) {
    val haptics = LocalHapticFeedback.current
    val currentVal by rememberUpdatedState(value)
    val currentOnValueChange by rememberUpdatedState(onValueChange)

    fun mapOffsetToTick(x: Float, y: Float, w: Float, h: Float): Int {
        val cx = w / 2f
        val cy = h / 2f
        val dx = x - cx
        val dy = y - cy
        var deg = Math.toDegrees(atan2(dy.toDouble(), dx.toDouble())).toFloat() + 90f
        if (deg < 0f) deg += 360f
        // Map -140..+140 deg arc symmetrically through 220..360..140 deg to ticks 0..11
        val arcDeg = ((deg + 140f) % 360f).coerceIn(0f, 280f)
        return ((arcDeg / 280f) * 11f).roundToInt().coerceIn(0, 11)
    }

    Box(
        modifier = Modifier
            .size(124.dp)
            .pointerInput(Unit) {
                detectTapGestures { offset ->
                    val nextVal = mapOffsetToTick(offset.x, offset.y, size.width.toFloat(), size.height.toFloat())
                    if (nextVal != currentVal) {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        currentOnValueChange(nextVal)
                    }
                }
            }
            .pointerInput(Unit) {
                detectDragGestures { change, _ ->
                    change.consume()
                    val nextVal = mapOffsetToTick(
                        change.position.x,
                        change.position.y,
                        size.width.toFloat(),
                        size.height.toFloat(),
                    )
                    if (nextVal != currentVal) {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        currentOnValueChange(nextVal)
                    }
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.size(120.dp)) {
            val c = center
            val radius = size.minDimension * 0.42f
            drawCircle(color = accentColor.copy(alpha = 0.14f), radius = radius + 8f)
            drawCircle(color = Color(0x30FFFFFF), radius = radius, style = Stroke(width = 2.5f))

            for (tick in 0..11) {
                val angleRad = ((-140.0 + (tick / 11.0) * 280.0 - 90.0) * PI / 180.0)
                val lit = tick <= value
                val r1 = radius + 6f
                val r2 = radius + 13f
                drawLine(
                    color = if (lit) accentColor else Color(0x4594A3B8),
                    start = Offset((c.x + cos(angleRad) * r1).toFloat(), (c.y + sin(angleRad) * r1).toFloat()),
                    end = Offset((c.x + cos(angleRad) * r2).toFloat(), (c.y + sin(angleRad) * r2).toFloat()),
                    strokeWidth = if (lit) 5f else 3f,
                )
            }

            val knobAngle = ((-140.0 + (value / 11.0) * 280.0 - 90.0) * PI / 180.0)
            val kx = (c.x + cos(knobAngle) * (radius * 0.72f)).toFloat()
            val ky = (c.y + sin(knobAngle) * (radius * 0.72f)).toFloat()
            drawCircle(color = accentColor, radius = 9f, center = Offset(kx, ky))
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text("$value", fontWeight = FontWeight.ExtraBold, fontSize = 20.sp)
            Text("TINT", fontSize = 9.5.sp, letterSpacing = 1.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}
