package com.brexther.brexsearch.core

import kotlin.math.cbrt
import kotlin.math.pow
import kotlin.math.roundToInt

/**
 * Perceptual OKLab color math ported from `crates/brex_core/src/color/mod.rs`
 * for adaptive Space washes, rotary 0..11 contrast dial, and high-contrast ink checks.
 */
data class OkLab(val l: Double, val a: Double, val b: Double)

data class SpaceSwatchPair(
    val id: String,
    val name: String,
    val accentHex: String,
    val secondaryHex: String,
)

data class AdaptiveWash(
    val topArgb: Int,
    val bottomArgb: Int,
    val accentArgb: Int,
    val onWashArgb: Int,
    val secondaryOnWashArgb: Int,
)

object OkLabColor {
    val OFFICIAL_SPACE_SWATCHES = listOf(
        SpaceSwatchPair("neutral", "Neutral", "#E3E6EC", "#D3CDD6"),
        SpaceSwatchPair("green", "Green", "#3EB489", "#C8E8AD"),
        SpaceSwatchPair("blue", "Blue", "#3A88C4", "#CFEFE9"),
        SpaceSwatchPair("purple", "Purple", "#5F5B9E", "#E2BEBF"),
        SpaceSwatchPair("yellow", "Yellow", "#E3AC38", "#F9E6C0"),
        SpaceSwatchPair("pink", "Pink", "#D37B8B", "#D4D5F0"),
        SpaceSwatchPair("red", "Red", "#C1575C", "#FCD098"),
        SpaceSwatchPair("orange", "Orange", "#D87249", "#FFD1B1"),
    )

    fun parseHex(hex: String): Triple<Int, Int, Int> {
        var clean = hex.trim().removePrefix("#")
        if (clean.length == 3) {
            clean = "${clean[0]}${clean[0]}${clean[1]}${clean[1]}${clean[2]}${clean[2]}"
        }
        if (clean.length != 6) {
            return Triple(58, 136, 196)
        }
        val r = clean.substring(0, 2).toIntOrNull(16) ?: return Triple(58, 136, 196)
        val g = clean.substring(2, 4).toIntOrNull(16) ?: return Triple(58, 136, 196)
        val b = clean.substring(4, 6).toIntOrNull(16) ?: return Triple(58, 136, 196)
        return Triple(r, g, b)
    }

    fun toHex(r: Int, g: Int, b: Int): String =
        "#%02X%02X%02X".format(r.coerceIn(0, 255), g.coerceIn(0, 255), b.coerceIn(0, 255))

    fun toArgb(r: Int, g: Int, b: Int, alpha: Int = 255): Int =
        ((alpha and 0xFF) shl 24) or ((r and 0xFF) shl 16) or ((g and 0xFF) shl 8) or (b and 0xFF)

    fun parseArgb(hex: String, alpha: Int = 255): Int {
        val (r, g, b) = parseHex(hex)
        return toArgb(r, g, b, alpha)
    }

    fun fromSrgb(r: Int, g: Int, b: Int): OkLab {
        fun toLinear(c: Int): Double {
            val v = c / 255.0
            return if (v <= 0.04045) v / 12.92 else ((v + 0.055) / 1.055).pow(2.4)
        }
        val lr = toLinear(r)
        val lg = toLinear(g)
        val lb = toLinear(b)

        val l = cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb)
        val m = cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb)
        val s = cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb)

        return OkLab(
            l = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            b = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
        )
    }

    fun toSrgb(lab: OkLab): Triple<Int, Int, Int> {
        val l_ = lab.l + 0.3963377774 * lab.a + 0.2158037573 * lab.b
        val m_ = lab.l - 0.1055613458 * lab.a - 0.0638541728 * lab.b
        val s_ = lab.l - 0.0894841775 * lab.a - 1.2914855480 * lab.b

        val l = l_ * l_ * l_
        val m = m_ * m_ * m_
        val s = s_ * s_ * s_

        val lr = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s
        val lg = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s
        val lb = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s

        fun toChannel(v: Double): Int {
            val clamped = v.coerceIn(0.0, 1.0)
            val srgb = if (clamped <= 0.0031308) {
                12.92 * clamped
            } else {
                1.055 * clamped.pow(1.0 / 2.4) - 0.055
            }
            return (srgb * 255.0).roundToInt().coerceIn(0, 255)
        }

        return Triple(toChannel(lr), toChannel(lg), toChannel(lb))
    }

    fun lerpHex(hexA: String, hexB: String, t: Double): Triple<Int, Int, Int> {
        val clamped = t.coerceIn(0.0, 1.0)
        val (r1, g1, b1) = parseHex(hexA)
        val (r2, g2, b2) = parseHex(hexB)
        val labA = fromSrgb(r1, g1, b1)
        val labB = fromSrgb(r2, g2, b2)
        return toSrgb(
            OkLab(
                l = labA.l + (labB.l - labA.l) * clamped,
                a = labA.a + (labB.a - labA.a) * clamped,
                b = labA.b + (labB.b - labA.b) * clamped,
            )
        )
    }

    /**
     * Clamps perceptual OkLab lightness of a Space accent color so primary UI ink/controls
     * maintain accessible contrast on light paper (#FAFAFA/#FFF) and dark zinc (#09090B) surfaces.
     */
    fun accessibleUiAccent(spaceHex: String, darkTheme: Boolean): Triple<Int, Int, Int> {
        val (ar, ag, ab) = parseHex(spaceHex)
        val lab = fromSrgb(ar, ag, ab)
        val targetL = if (darkTheme) lab.l.coerceIn(0.62, 0.84) else lab.l.coerceIn(0.28, 0.48)
        return toSrgb(lab.copy(l = targetL))
    }

    /**
     * Resolves Space adaptive wash based on 0..11 rotary dial strength & dark/light look.
     */
    fun resolveAdaptiveWash(spaceHex: String, strength0To11: Int, darkTheme: Boolean): AdaptiveWash {
        val s = strength0To11.coerceIn(0, 11) / 11.0
        val (cr, cg, cb) = accessibleUiAccent(spaceHex, darkTheme)
        val accentArgb = toArgb(cr, cg, cb)

        if (darkTheme) {
            val mixTop = 0.86 - (s * 0.28) // higher strength = richer color wash
            val mixBottom = 0.93 - (s * 0.16)
            val c1 = lerpHex(spaceHex, "#131722", mixTop)
            val c2 = lerpHex(spaceHex, "#0B0E17", mixBottom)
            return AdaptiveWash(
                topArgb = toArgb(c1.first, c1.second, c1.third),
                bottomArgb = toArgb(c2.first, c2.second, c2.third),
                accentArgb = accentArgb,
                onWashArgb = toArgb(244, 246, 250),
                secondaryOnWashArgb = toArgb(203, 213, 225, 200),
            )
        }

        val mixLightTop = 0.30 - (s * 0.22)
        val mixLightBot = 0.42 - (s * 0.24)
        val c1 = lerpHex(spaceHex, "#F5F7FB", mixLightTop)
        val c2 = lerpHex(spaceHex, "#E5E7EB", mixLightBot)
        return AdaptiveWash(
            topArgb = toArgb(c1.first, c1.second, c1.third),
            bottomArgb = toArgb(c2.first, c2.second, c2.third),
            accentArgb = accentArgb,
            onWashArgb = toArgb(20, 24, 34),
            secondaryOnWashArgb = toArgb(55, 65, 81, 200),
        )
    }

    fun isBrightArgb(argb: Int): Boolean {
        val r = (argb shr 16) and 0xFF
        val g = (argb shr 8) and 0xFF
        val b = argb and 0xFF
        val lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
        return lum > 0.62
    }

    fun isBrightHex(hex: String): Boolean {
        val (r, g, b) = parseHex(hex)
        val lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
        return lum > 0.62
    }
}
