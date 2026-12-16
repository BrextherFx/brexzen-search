package com.brexther.brexsearch.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.brexther.brexsearch.core.AdaptiveWash
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.HomeTheme
import com.brexther.brexsearch.model.ThemeLook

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

    val spaceHex = activeSpace?.accentHex ?: "#3A88C4"
    val strength = activeSpace?.strength ?: 6
    val wash = OkLabColor.resolveAdaptiveWash(spaceHex, strength, isDarkUi)
    val accent = Color(wash.accentArgb)

    val scheme = if (isDarkUi) {
        darkColorScheme(
            primary = accent,
            onPrimary = if (OkLabColor.isBrightArgb(wash.accentArgb)) Color(0xFF09090B) else Color.White,
            secondary = Color(0xFF8FB5FF),
            background = Color(0xFF09090B),
            surface = Color(0xFF111114),
            surfaceVariant = Color(0xFF18181B),
            onBackground = Color(0xFFFAFAFA),
            onSurface = Color(0xFFFAFAFA),
            onSurfaceVariant = Color(0xFFA1A1AA),
            outline = Color(0xFF27272A),
            error = Color(0xFFF87171),
        )
    } else {
        lightColorScheme(
            primary = accent,
            onPrimary = if (OkLabColor.isBrightArgb(wash.accentArgb)) Color(0xFF09090B) else Color.White,
            secondary = Color(0xFF2563EB),
            background = Color(0xFFFAFAFA),
            surface = Color(0xFFFFFFFF),
            surfaceVariant = Color(0xFFF4F4F5),
            onBackground = Color(0xFF09090B),
            onSurface = Color(0xFF09090B),
            onSurfaceVariant = Color(0xFF52525B),
            outline = Color(0xFFE4E4E7),
            error = Color(0xFFDC2626),
        )
    }

    val typography = Typography(
        headlineMedium = TextStyle(fontSize = 23.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.4).sp, fontFeatureSettings = "tnum"),
        titleLarge = TextStyle(fontSize = 18.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.2).sp),
        titleMedium = TextStyle(fontSize = 15.sp, fontWeight = FontWeight.SemiBold),
        bodyMedium = TextStyle(fontSize = 13.5.sp, lineHeight = 19.sp, fontFeatureSettings = "tnum"),
        labelLarge = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
        labelSmall = TextStyle(fontSize = 11.sp, fontWeight = FontWeight.Medium, letterSpacing = 0.2.sp),
    )

    MaterialTheme(
        colorScheme = scheme,
        typography = typography,
    ) {
        content(isDarkUi, wash)
    }
}
