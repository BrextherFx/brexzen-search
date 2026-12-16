package com.brexther.brexsearch.ui.components

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas as AndroidCanvas
import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path as AndroidPath
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import com.brexther.brexsearch.BuildConfig
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.model.MemberIdentity
import java.io.File
import java.io.FileOutputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private data class EditorialPalette(
    val id: String,
    val label: String,
    val paper: Color,
    val ink: Color,
    val inkMuted: Color,
    val artGradA: Color,
    val artGradB: Color,
    val artArc: Color,
    val artMoon: Color,
    val artPlanet: Color,
    val border: Color,
)

private val EDITORIAL_CORAL = EditorialPalette(
    id = "editorial",
    label = "Editorial",
    paper = Color(0xFFFFFBE8),
    ink = Color(0xFFDF3B24),
    inkMuted = Color(0xB8DF3B24),
    artGradA = Color(0xFFF6BE9E),
    artGradB = Color(0xFFEB785C),
    artArc = Color(0xFFFBDAC9),
    artMoon = Color(0xFFFFF6E6),
    artPlanet = Color(0xFFE86344),
    border = Color(0x38DF3B24),
)

private val EDITORIAL_OBSIDIAN = EditorialPalette(
    id = "obsidian",
    label = "Obsidian",
    paper = Color(0xFF0C0C0F),
    ink = Color(0xFFFAFAFA),
    inkMuted = Color(0xB0FAFAFA),
    artGradA = Color(0xFF27272A),
    artGradB = Color(0xFF18181B),
    artArc = Color(0xFF3F3F46),
    artMoon = Color(0xFFF4F4F5),
    artPlanet = Color(0xFFF43F5E),
    border = Color(0x30FFFFFF),
)

private val EDITORIAL_COBALT = EditorialPalette(
    id = "cobalt",
    label = "Cobalt",
    paper = Color(0xFFF7F8FC),
    ink = Color(0xFF1D4ED8),
    inkMuted = Color(0xB81D4ED8),
    artGradA = Color(0xFFBFDBFE),
    artGradB = Color(0xFF3B82F6),
    artArc = Color(0xFFDBEAFE),
    artMoon = Color(0xFFF8FAFC),
    artPlanet = Color(0xFF2563EB),
    border = Color(0x381D4ED8),
)

private fun resolvePalette(variant: String): EditorialPalette = when (variant.lowercase()) {
    "obsidian" -> EDITORIAL_OBSIDIAN
    "cobalt" -> EDITORIAL_COBALT
    else -> EDITORIAL_CORAL
}

private fun deriveThreeLetterCode(name: String): String {
    val letters = name.filter { it.isLetter() }.uppercase(Locale.US)
    if (letters.isEmpty()) return "BRX"
    if (letters.length <= 3) return letters.padEnd(3, 'X')
    return "${letters.first()}${letters[letters.length / 2]}${letters.last()}"
}

private fun formatMintedDate(): String =
    SimpleDateFormat("MMM dd, yyyy", Locale.US).format(Date())

@Composable
fun BrexMemberIdCard(
    identity: MemberIdentity,
    spaceName: String,
    spaceHex: String,
    shieldEnabled: Boolean,
    aiEnabled: Boolean,
    preview: Boolean = false,
    cardWidth: Dp = 276.dp,
    onVariantChange: ((String) -> Unit)? = null,
    showControls: Boolean = true,
) {
    val context = LocalContext.current
    val density = LocalDensity.current.density
    var flipped by remember { mutableStateOf(false) }
    var variant by remember(identity.cardVariant) {
        val norm = when (identity.cardVariant.lowercase()) {
            "obsidian" -> "obsidian"
            "cobalt" -> "cobalt"
            else -> "editorial"
        }
        mutableStateOf(norm)
    }
    var dragTiltX by remember { mutableStateOf(0f) }
    var dragTiltY by remember { mutableStateOf(0f) }

    val flipRot by animateFloatAsState(
        targetValue = if (flipped) 180f else 0f,
        animationSpec = spring(dampingRatio = 0.76f, stiffness = 260f),
        label = "flipRot",
    )
    val animTiltX by animateFloatAsState(targetValue = dragTiltX, label = "tx")
    val animTiltY by animateFloatAsState(targetValue = dragTiltY, label = "ty")

    val cleanName = identity.firstName.trim().ifBlank { "Explorer" }
    val cleanAge = identity.age.trim().takeIf { it.isNotEmpty() }?.let { "$it yrs" } ?: "—"
    val cleanRole = identity.role.trim().ifBlank { "Tabkeeper" }
    val subtitle = if (identity.age.trim().isNotEmpty()) "$cleanRole · $cleanAge" else "Zesty $cleanRole"
    val handle = cleanName.lowercase(Locale.US).replace(Regex("[^a-z0-9]+"), "").take(14).ifBlank { "explorer" }
    val code = deriveThreeLetterCode(cleanName)
    val mintedDate = remember { formatMintedDate() }
    val num = identity.memberIdNumber.ifBlank { "020040" }.padStart(6, '0')
    val serial = "BS-$num"

    val pal = resolvePalette(variant)
    val spaceDotColor = Color(OkLabColor.parseArgb(spaceHex))
    val planetColor = if (pal.id == "obsidian") spaceDotColor else pal.artPlanet
    val cardHeight = cardWidth * 1.48f

    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            modifier = Modifier
                .width(cardWidth)
                .height(cardHeight)
                .pointerInput(Unit) {
                    detectDragGestures(
                        onDragEnd = { dragTiltX = 0f; dragTiltY = 0f },
                        onDragCancel = { dragTiltX = 0f; dragTiltY = 0f },
                        onDrag = { change, dragAmount ->
                            change.consume()
                            dragTiltY = (dragTiltY + dragAmount.x * 0.015f).coerceIn(-0.9f, 0.9f)
                            dragTiltX = (dragTiltX - dragAmount.y * 0.015f).coerceIn(-0.9f, 0.9f)
                        },
                    )
                }
                .graphicsLayer {
                    rotationX = animTiltX * 12f
                    rotationY = flipRot + animTiltY * 14f
                    cameraDistance = 14f * density
                }
                .clip(RoundedCornerShape(20.dp))
                .background(pal.paper)
                .border(1.2.dp, pal.border, RoundedCornerShape(20.dp))
                .clickable { flipped = !flipped },
        ) {
            val showingBack = flipRot > 90f
            if (!showingBack) {
                // FRONT FACE — Editorial Poster Passport Card
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(horizontal = 18.dp, vertical = 17.dp),
                    verticalArrangement = Arrangement.SpaceBetween,
                ) {
                    // Top Geometric Orbital Artwork Window
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .aspectRatio(1f / 0.93f)
                            .clip(RoundedCornerShape(7.dp)),
                    ) {
                        Canvas(modifier = Modifier.fillMaxSize()) {
                            drawRect(
                                brush = Brush.linearGradient(
                                    colors = listOf(pal.artGradA, pal.artGradB),
                                    start = Offset.Zero,
                                    end = Offset(size.width, size.height),
                                ),
                            )
                            // Sweeping pale apricot crescent disc
                            drawCircle(
                                color = pal.artArc,
                                radius = size.width * 0.605f,
                                center = Offset(size.width * 0.71f, size.height * 0.70f),
                            )
                            // Upper soft cream oval moon
                            rotate(degrees = -26f, pivot = Offset(size.width * 0.55f, size.height * 0.225f)) {
                                drawOval(
                                    color = pal.artMoon,
                                    topLeft = Offset(
                                        size.width * 0.55f - size.width * 0.165f,
                                        size.height * 0.225f - size.width * 0.132f,
                                    ),
                                    size = Size(size.width * 0.33f, size.width * 0.264f),
                                )
                            }
                            // Lower-left vertical oval moon
                            rotate(degrees = 5f, pivot = Offset(size.width * 0.24f, size.height * 0.655f)) {
                                drawOval(
                                    color = pal.artMoon,
                                    topLeft = Offset(
                                        size.width * 0.24f - size.width * 0.128f,
                                        size.height * 0.655f - size.width * 0.172f,
                                    ),
                                    size = Size(size.width * 0.256f, size.width * 0.344f),
                                )
                            }
                            // Foreground coral planet circle
                            drawCircle(
                                color = planetColor,
                                radius = size.width * 0.375f,
                                center = Offset(size.width * 0.70f, size.height * 0.685f),
                            )
                        }
                    }

                    // Bold Editorial Name + Monospace Role + Circular Rubber Stamp
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f)
                            .padding(top = 12.dp),
                        horizontalAlignment = Alignment.Start,
                    ) {
                        Text(
                            text = cleanName,
                            fontSize = 30.sp,
                            fontWeight = FontWeight.Black,
                            letterSpacing = (-1.1).sp,
                            lineHeight = 32.sp,
                            color = pal.ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.height(3.dp))
                        Text(
                            text = subtitle,
                            fontSize = 12.5.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.SemiBold,
                            color = pal.ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )

                        Spacer(Modifier.height(if (cardWidth < 250.dp) 4.dp else 7.dp))

                        // Circular Tilted Rubber Stamp Seal ("EARLY '26")
                        val stampSize = (cardWidth * 0.195f).coerceIn(40.dp, 54.dp)
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier
                                .size(stampSize)
                                .rotate(-11f),
                        ) {
                            Canvas(modifier = Modifier.fillMaxSize()) {
                                val r = size.minDimension / 2f
                                drawCircle(
                                    color = pal.ink,
                                    radius = r - 1.5.dp.toPx(),
                                    style = Stroke(width = 2.dp.toPx()),
                                )
                                drawCircle(
                                    color = pal.ink,
                                    radius = r - 5.dp.toPx(),
                                    style = Stroke(
                                        width = 1.2.dp.toPx(),
                                        pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 5f), 0f),
                                    ),
                                )
                            }
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                Text(
                                    text = "EARLY",
                                    fontSize = 7.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                    letterSpacing = 0.6.sp,
                                    lineHeight = 8.sp,
                                    color = pal.ink,
                                )
                                Text(
                                    text = "'26",
                                    fontSize = 15.5.sp,
                                    fontWeight = FontWeight.Black,
                                    letterSpacing = (-0.6).sp,
                                    lineHeight = 16.sp,
                                    color = pal.ink,
                                )
                            }
                        }
                    }

                    // Bottom Footer: 3-Part Hatched Ticket Pill + OPEN SOURCE Serif Mark
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.Bottom,
                    ) {
                        Row(
                            modifier = Modifier
                                .height(24.dp)
                                .clip(RoundedCornerShape(6.dp))
                                .background(pal.paper)
                                .border(1.4.dp, pal.ink, RoundedCornerShape(6.dp)),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = code,
                                fontSize = 9.5.sp,
                                fontWeight = FontWeight.ExtraBold,
                                letterSpacing = 0.4.sp,
                                color = pal.ink,
                                modifier = Modifier.padding(horizontal = 7.dp),
                            )
                            Box(
                                modifier = Modifier
                                    .width(15.dp)
                                    .fillMaxHeight(),
                            ) {
                                Canvas(modifier = Modifier.fillMaxSize()) {
                                    drawLine(
                                        color = pal.ink,
                                        start = Offset(0f, 0f),
                                        end = Offset(0f, size.height),
                                        strokeWidth = 1.3.dp.toPx(),
                                    )
                                    drawLine(
                                        color = pal.ink,
                                        start = Offset(size.width, 0f),
                                        end = Offset(size.width, size.height),
                                        strokeWidth = 1.3.dp.toPx(),
                                    )
                                    var x = -size.height
                                    while (x < size.width + size.height) {
                                        drawLine(
                                            color = pal.ink,
                                            start = Offset(x, size.height),
                                            end = Offset(x + size.height, 0f),
                                            strokeWidth = 1.1.dp.toPx(),
                                        )
                                        x += 4.2.dp.toPx()
                                    }
                                }
                            }
                            Text(
                                text = mintedDate,
                                fontSize = 9.5.sp,
                                fontWeight = FontWeight.Bold,
                                color = pal.ink,
                                modifier = Modifier.padding(horizontal = 8.dp),
                            )
                        }

                        Column(horizontalAlignment = Alignment.End) {
                            Text(
                                text = "OPEN",
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Serif,
                                fontWeight = FontWeight.SemiBold,
                                lineHeight = 12.sp,
                                letterSpacing = 0.4.sp,
                                color = pal.ink,
                            )
                            Text(
                                text = "SOURCE",
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Serif,
                                fontWeight = FontWeight.SemiBold,
                                lineHeight = 12.sp,
                                letterSpacing = 0.4.sp,
                                color = pal.ink,
                            )
                        }
                    }
                }
            } else {
                // BACK FACE — Matching Editorial Passport Sheet
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .graphicsLayer { rotationY = 180f }
                        .padding(horizontal = 18.dp, vertical = 17.dp),
                    verticalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Surface(
                            color = pal.ink,
                            contentColor = pal.paper,
                            shape = RoundedCornerShape(5.dp),
                        ) {
                            Text(
                                "MEMBER PASS",
                                fontSize = 9.sp,
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.ExtraBold,
                                letterSpacing = 0.8.sp,
                                color = pal.paper,
                                modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
                            )
                        }
                        Text(
                            "#$num",
                            fontSize = 10.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Bold,
                            color = pal.ink,
                        )
                    }

                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            "@$handle",
                            fontSize = 19.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.ExtraBold,
                            color = pal.ink,
                        )
                        // Diagonal hatched vermilion security ribbon
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(18.dp)
                                .border(1.2.dp, pal.ink, RoundedCornerShape(3.dp)),
                        ) {
                            Canvas(modifier = Modifier.fillMaxSize()) {
                                var x = -size.height
                                while (x < size.width + size.height) {
                                    drawLine(
                                        color = pal.ink,
                                        start = Offset(x, size.height),
                                        end = Offset(x + size.height, 0f),
                                        strokeWidth = 1.2.dp.toPx(),
                                    )
                                    x += 6.dp.toPx()
                                }
                            }
                        }
                    }

                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        IdMetaRow("NAME", cleanName, pal.inkMuted, pal.ink, pal.border)
                        IdMetaRow("ROLE", cleanRole, pal.inkMuted, pal.ink, pal.border)
                        IdMetaRow("AGE", cleanAge, pal.inkMuted, pal.ink, pal.border)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(bottom = 4.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("SPACE", fontSize = 9.5.sp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, color = pal.inkMuted)
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                Box(Modifier.size(7.dp).clip(CircleShape).background(spaceDotColor))
                                Text(spaceName, fontSize = 11.5.sp, fontWeight = FontWeight.Bold, color = pal.ink)
                            }
                        }
                        IdMetaRow("SHIELD", if (shieldEnabled) "ACTIVE" else "PAUSED", pal.inkMuted, pal.ink, pal.border)
                        IdMetaRow("AI SIDECAR", if (aiEnabled) "READY" else "OFF", pal.inkMuted, pal.ink, pal.border)
                    }

                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(22.dp),
                            horizontalArrangement = Arrangement.spacedBy(2.dp),
                            verticalAlignment = Alignment.Bottom,
                        ) {
                            val widths = listOf(3, 1, 2, 1, 3, 2, 1, 1, 2, 3, 1, 2, 1, 2, 1, 3, 2, 1, 2, 1)
                            widths.forEach { w ->
                                Box(
                                    modifier = Modifier
                                        .width((w * 2.1).dp)
                                        .height(20.dp)
                                        .background(pal.ink),
                                )
                            }
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            val verNum = BuildConfig.VERSION_NAME.substringBefore("-")
                            Text(
                                if (preview) "DRAFT · V$verNum" else "BREXZEN v$verNum",
                                fontSize = 8.5.sp,
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.Bold,
                                color = pal.inkMuted,
                            )
                            Text(
                                serial,
                                fontSize = 8.5.sp,
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.Bold,
                                color = pal.inkMuted,
                            )
                        }
                    }
                }
            }
        }

        if (showControls) {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                // shadcn-style Segmented Finish Switcher
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = Color(0xFF18181B),
                    contentColor = Color.White,
                    border = BorderStroke(1.dp, Color(0xFF27272A)),
                ) {
                    Row(
                        modifier = Modifier.padding(3.dp),
                        horizontalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        listOf(EDITORIAL_CORAL, EDITORIAL_OBSIDIAN, EDITORIAL_COBALT).forEach { opt ->
                            val selected = variant == opt.id
                            Surface(
                                shape = RoundedCornerShape(7.dp),
                                color = if (selected) Color(0xFFFAFAFA) else Color.Transparent,
                                contentColor = if (selected) Color(0xFF09090B) else Color(0xFFA1A1AA),
                                modifier = Modifier.clickable {
                                    variant = opt.id
                                    onVariantChange?.invoke(opt.id)
                                },
                            ) {
                                Text(
                                    text = opt.label,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    color = if (selected) Color(0xFF09090B) else Color(0xFFA1A1AA),
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 5.dp),
                                )
                            }
                        }
                    }
                }

                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedButton(
                        onClick = { flipped = !flipped },
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, Color(0xFF3F3F46)),
                        colors = ButtonDefaults.outlinedButtonColors(contentColor = Color(0xFFFAFAFA)),
                    ) {
                        Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(5.dp))
                        Text("Flip Card", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    }

                    Button(
                        onClick = {
                            shareMemberCardBitmap(
                                context = context,
                                identity = identity.copy(cardVariant = variant),
                                spaceHex = spaceHex,
                                mintedDate = mintedDate,
                            )
                        },
                        shape = RoundedCornerShape(10.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = Color(0xFFDF3B24),
                            contentColor = Color(0xFFFFFBE8),
                        ),
                    ) {
                        Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Share Card", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }
    }
}

@Composable
private fun IdMetaRow(label: String, value: String, muted: Color, primary: Color, divider: Color) {
    Column {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(label, fontSize = 9.5.sp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, color = muted)
            Text(value, fontSize = 11.5.sp, fontWeight = FontWeight.Bold, color = primary, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Spacer(Modifier.height(4.dp))
        Box(Modifier.fillMaxWidth().height(0.8.dp).background(divider))
    }
}

/**
 * Renders the EXACT same 1080x1600 editorial poster card as the live UI composable
 * and shares it as a high-resolution PNG via Android FileProvider.
 */
private fun shareMemberCardBitmap(
    context: Context,
    identity: MemberIdentity,
    spaceHex: String,
    mintedDate: String,
) {
    runCatching {
        val w = 1080
        val h = 1600
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = AndroidCanvas(bmp)
        val pal = resolvePalette(identity.cardVariant)

        val cleanName = identity.firstName.trim().ifBlank { "Explorer" }
        val cleanRole = identity.role.trim().ifBlank { "Tabkeeper" }
        val cleanAge = identity.age.trim()
        val subtitle = if (cleanAge.isNotEmpty()) "$cleanRole · $cleanAge yrs" else "Zesty $cleanRole"
        val code = deriveThreeLetterCode(cleanName)

        // Outer warm paper poster clip
        val cardPath = AndroidPath().apply {
            addRoundRect(RectF(0f, 0f, w.toFloat(), h.toFloat()), 56f, 56f, AndroidPath.Direction.CW)
        }
        c.save()
        c.clipPath(cardPath)
        c.drawColor(pal.paper.toArgb())

        // Top artwork window
        val pad = 72f
        val artW = w - pad * 2f
        val artH = artW * 0.94f
        val artRect = RectF(pad, pad, pad + artW, pad + artH)
        val artPath = AndroidPath().apply {
            addRoundRect(artRect, 20f, 20f, AndroidPath.Direction.CW)
        }
        c.save()
        c.clipPath(artPath)

        val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = LinearGradient(
                artRect.left,
                artRect.top,
                artRect.right,
                artRect.bottom,
                pal.artGradA.toArgb(),
                pal.artGradB.toArgb(),
                Shader.TileMode.CLAMP,
            )
        }
        c.drawRect(artRect, bgPaint)

        // Outer crescent disc
        val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
        fillPaint.color = pal.artArc.toArgb()
        c.drawCircle(artRect.left + artW * 0.71f, artRect.top + artH * 0.70f, artW * 0.605f, fillPaint)

        // Upper cream oval moon
        c.save()
        val m1x = artRect.left + artW * 0.55f
        val m1y = artRect.top + artH * 0.225f
        c.rotate(-26f, m1x, m1y)
        fillPaint.color = pal.artMoon.toArgb()
        c.drawOval(RectF(m1x - artW * 0.165f, m1y - artW * 0.132f, m1x + artW * 0.165f, m1y + artW * 0.132f), fillPaint)
        c.restore()

        // Lower-left cream vertical oval moon
        c.save()
        val m2x = artRect.left + artW * 0.24f
        val m2y = artRect.top + artH * 0.655f
        c.rotate(5f, m2x, m2y)
        fillPaint.color = pal.artMoon.toArgb()
        c.drawOval(RectF(m2x - artW * 0.128f, m2y - artW * 0.172f, m2x + artW * 0.128f, m2y + artW * 0.172f), fillPaint)
        c.restore()

        // Foreground coral planet circle
        fillPaint.color = if (pal.id == "obsidian") OkLabColor.parseArgb(spaceHex) else pal.artPlanet.toArgb()
        c.drawCircle(artRect.left + artW * 0.70f, artRect.top + artH * 0.685f, artW * 0.375f, fillPaint)
        c.restore()

        // Bold Display Name
        val namePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = pal.ink.toArgb()
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
            textSize = 114f
            letterSpacing = -0.03f
        }
        while (namePaint.measureText(cleanName) > artW && namePaint.textSize > 62f) {
            namePaint.textSize -= 6f
        }
        val nameY = artRect.bottom + 148f
        c.drawText(cleanName, pad, nameY, namePaint)

        // Monospace Role Subtitle
        val rolePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = pal.ink.toArgb()
            typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
            textSize = 44f
        }
        c.drawText(subtitle, pad, nameY + 66f, rolePaint)

        // Tilted Double-Ring Circular Stamp ("EARLY '26")
        val stampR = 92f
        val stampCx = pad + stampR + 4f
        val stampCy = nameY + 190f
        c.save()
        c.rotate(-11f, stampCx, stampCy)
        val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = pal.ink.toArgb()
            style = Paint.Style.STROKE
            strokeWidth = 6.5f
        }
        c.drawCircle(stampCx, stampCy, stampR, strokePaint)
        strokePaint.strokeWidth = 4f
        strokePaint.pathEffect = DashPathEffect(floatArrayOf(10f, 8f), 0f)
        c.drawCircle(stampCx, stampCy, stampR - 14f, strokePaint)

        val stampTopPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = pal.ink.toArgb()
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
            textSize = 26f
            textAlign = Paint.Align.CENTER
            letterSpacing = 0.08f
        }
        c.drawText("EARLY", stampCx, stampCy - 18f, stampTopPaint)

        val stampYrPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = pal.ink.toArgb()
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
            textSize = 62f
            textAlign = Paint.Align.CENTER
        }
        c.drawText("'26", stampCx, stampCy + 44f, stampYrPaint)
        c.restore()

        // Bottom-Left 3-Part Hatched Passport Ticket Pill ([CODE | //// | DATE])
        val footerBottom = h - pad
        val pillH = 74f
        val pillY = footerBottom - pillH
        val codeW = 148f
        val hatchW = 54f
        val ticketPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = pal.ink.toArgb()
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
            textSize = 32f
            textAlign = Paint.Align.CENTER
        }
        val dateW = maxOf(255f, ticketPaint.measureText(mintedDate) + 56f)
        val pillRect = RectF(pad, pillY, pad + codeW + hatchW + dateW, pillY + pillH)
        val pillPath = AndroidPath().apply { addRoundRect(pillRect, 18f, 18f, AndroidPath.Direction.CW) }

        c.save()
        c.clipPath(pillPath)
        val hx = pad + codeW
        val hatchPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = pal.ink.toArgb()
            strokeWidth = 3.2f
        }
        var off = -pillH
        while (off < hatchW + pillH) {
            c.drawLine(hx + off, pillY + pillH, hx + off + pillH, pillY, hatchPaint)
            off += 12f
        }
        fillPaint.color = pal.paper.toArgb()
        c.drawRect(pad, pillY, hx, pillY + pillH, fillPaint)
        c.drawRect(hx + hatchW, pillY, pillRect.right, pillY + pillH, fillPaint)
        hatchPaint.strokeWidth = 4f
        c.drawLine(hx, pillY, hx, pillY + pillH, hatchPaint)
        c.drawLine(hx + hatchW, pillY, hx + hatchW, pillY + pillH, hatchPaint)
        c.restore()

        val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = pal.ink.toArgb()
            style = Paint.Style.STROKE
            strokeWidth = 4.5f
        }
        c.drawRoundRect(pillRect, 18f, 18f, borderPaint)

        val textMidY = pillY + pillH / 2f + 11f
        c.drawText(code, pad + codeW / 2f, textMidY, ticketPaint)
        c.drawText(mintedDate, hx + hatchW + dateW / 2f, textMidY, ticketPaint)

        // Bottom-Right Editorial Serif Mark ("OPEN / SOURCE")
        val brandPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = pal.ink.toArgb()
            typeface = Typeface.create(Typeface.SERIF, Typeface.NORMAL)
            textSize = 44f
            textAlign = Paint.Align.RIGHT
        }
        c.drawText("OPEN", w - pad, footerBottom - 54f, brandPaint)
        c.drawText("SOURCE", w - pad, footerBottom - 4f, brandPaint)

        c.restore()

        val outFile = File(context.cacheDir, "brexzen_search_id_pass.png")
        FileOutputStream(outFile).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", outFile)
        val shareIntent = Intent(Intent.ACTION_SEND).apply {
            type = "image/png"
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_TEXT, "My Brexzen Search Member ID — $cleanName ($subtitle)")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(
            Intent.createChooser(shareIntent, "Share Brexzen Search Member ID")
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    }
}
