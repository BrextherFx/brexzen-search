package com.brexther.brexsearch.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.brexther.brexsearch.core.AdaptiveWash
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.HomeTheme
import com.brexther.brexsearch.model.ThemeLook

// Unslop Graphite Neutral Ramps + Cobalt Signature Accent
object BrexPalette {
    val AccentDark = Color(0xFF3B82F6)
    val AccentLight = Color(0xFF2563EB)
    val SemanticGreenDark = Color(0xFF4CC38A)
    val SemanticGreenLight = Color(0xFF16A34A)
    val SemanticRedDark = Color(0xFFE5484D)
    val SemanticRedLight = Color(0xFFDC2626)

    // Graphite Dark
    val DarkDeep = Color(0xFF0F0F10)
    val DarkBg = Color(0xFF141415)
    val DarkCard = Color(0xFF19191B)
    val DarkRaised = Color(0xFF232325)
    val DarkHairline = Color(0x14EDEDED)
    val DarkTextPrimary = Color(0xFFEDEDED)
    val DarkTextSecondary = Color(0xFFA1A1A6)
    val DarkTextMuted = Color(0xFF85858B)

    // Graphite Light
    val LightBg = Color(0xFFFAFAFA)
    val LightCard = Color(0xFFFFFFFF)
    val LightRaised = Color(0xFFF4F4F5)
    val LightHairline = Color(0x14171717)
    val LightTextPrimary = Color(0xFF171717)
    val LightTextSecondary = Color(0xFF525252)
    val LightTextMuted = Color(0xFF737373)
}

@Composable
fun BrexSearchTheme(
    look: ThemeLook,
    homeTheme: HomeTheme,
    activeSpace: BrowserSpace?,
    isSystemDark: Boolean,
    content: @Composable (isDarkUi: Boolean, wash: AdaptiveWash) -> Unit,
) {
    val isDarkUi = when (look) {
        ThemeLook.DARK -> true
        ThemeLook.LIGHT -> false
        ThemeLook.AUTO -> if (homeTheme.isLightPaper) false else isSystemDark
    }

    val spaceHex = activeSpace?.accentHex ?: "#3B82F6"
    val strength = activeSpace?.strength ?: 4
    val wash = OkLabColor.resolveAdaptiveWash(spaceHex, strength, isDarkUi)

    val scheme = if (isDarkUi) {
        darkColorScheme(
            primary = BrexPalette.AccentDark,
            onPrimary = Color.White,
            primaryContainer = BrexPalette.DarkRaised,
            onPrimaryContainer = BrexPalette.DarkTextPrimary,
            secondary = BrexPalette.DarkTextSecondary,
            background = BrexPalette.DarkBg,
            onBackground = BrexPalette.DarkTextPrimary,
            surface = BrexPalette.DarkCard,
            onSurface = BrexPalette.DarkTextPrimary,
            surfaceVariant = BrexPalette.DarkRaised,
            onSurfaceVariant = BrexPalette.DarkTextSecondary,
            outline = BrexPalette.DarkHairline,
            outlineVariant = Color(0x10EDEDED),
            error = BrexPalette.SemanticRedDark,
            onError = Color.White,
        )
    } else {
        lightColorScheme(
            primary = BrexPalette.AccentLight,
            onPrimary = Color.White,
            primaryContainer = BrexPalette.LightRaised,
            onPrimaryContainer = BrexPalette.LightTextPrimary,
            secondary = BrexPalette.LightTextSecondary,
            background = BrexPalette.LightBg,
            onBackground = BrexPalette.LightTextPrimary,
            surface = BrexPalette.LightCard,
            onSurface = BrexPalette.LightTextPrimary,
            surfaceVariant = BrexPalette.LightRaised,
            onSurfaceVariant = BrexPalette.LightTextSecondary,
            outline = BrexPalette.LightHairline,
            outlineVariant = Color(0x10171717),
            error = BrexPalette.SemanticRedLight,
            onError = Color.White,
        )
    }

    val typography = Typography(
        headlineMedium = TextStyle(fontFamily = FontFamily.SansSerif, fontSize = 22.sp, fontWeight = FontWeight.Medium, letterSpacing = (-0.3).sp, fontFeatureSettings = "tnum"),
        headlineSmall = TextStyle(fontFamily = FontFamily.SansSerif, fontSize = 20.sp, fontWeight = FontWeight.Medium, letterSpacing = (-0.2).sp, fontFeatureSettings = "tnum"),
        titleLarge = TextStyle(fontFamily = FontFamily.SansSerif, fontSize = 18.sp, fontWeight = FontWeight.Medium, letterSpacing = (-0.2).sp),
        titleMedium = TextStyle(fontFamily = FontFamily.SansSerif, fontSize = 15.sp, fontWeight = FontWeight.Medium),
        bodyMedium = TextStyle(fontFamily = FontFamily.SansSerif, fontSize = 14.sp, lineHeight = 20.sp, fontFeatureSettings = "tnum"),
        labelLarge = TextStyle(fontFamily = FontFamily.SansSerif, fontSize = 13.sp, fontWeight = FontWeight.Medium),
        labelMedium = TextStyle(fontFamily = FontFamily.SansSerif, fontSize = 12.sp, fontWeight = FontWeight.Medium),
        labelSmall = TextStyle(fontFamily = FontFamily.SansSerif, fontSize = 11.sp, fontWeight = FontWeight.Medium, letterSpacing = 0.2.sp),
    )

    MaterialTheme(
        colorScheme = scheme,
        typography = typography,
    ) {
        content(isDarkUi, wash)
    }
}
