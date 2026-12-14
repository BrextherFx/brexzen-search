package com.brexther.brexsearch

import com.brexther.brexsearch.core.AiAssistantEngine
import com.brexther.brexsearch.core.ApkAssetChoice
import com.brexther.brexsearch.core.AppUpdateManager
import com.brexther.brexsearch.core.AutotypeEngine
import com.brexther.brexsearch.core.ClickTrackerStripper
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.core.ShieldEngine
import com.brexther.brexsearch.core.SuggestionKind
import com.brexther.brexsearch.core.UrlClassifier
import com.brexther.brexsearch.model.BookmarkItem
import com.brexther.brexsearch.model.HistoryEntry
import com.brexther.brexsearch.model.SearchEngine
import com.brexther.brexsearch.model.ShieldLevel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BrexCoreTests {

    @Test
    fun shieldBlocksThirdPartyAdsTrackersAndYoutubeAdBreak() {
        assertNotNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
                documentHost = "news.example.com",
                level = ShieldLevel.STANDARD,
                whitelistedHosts = emptyList(),
                customBlockedDomains = emptyList(),
            )
        )
        assertNotNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://www.youtube.com/youtubei/v1/player/ad_break?key=123",
                documentHost = "www.youtube.com",
                level = ShieldLevel.STANDARD,
                whitelistedHosts = emptyList(),
                customBlockedDomains = emptyList(),
            )
        )
        assertNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
                documentHost = "www.youtube.com",
                level = ShieldLevel.STRICT,
                whitelistedHosts = emptyList(),
                customBlockedDomains = emptyList(),
            )
        )
    }

    @Test
    fun shieldRespectsWhitelistCustomRulesAndStrictSocialBlocking() {
        assertNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://doubleclick.net/pixel.gif",
                documentHost = "trusted.org",
                level = ShieldLevel.STRICT,
                whitelistedHosts = listOf("trusted.org"),
                customBlockedDomains = emptyList(),
            )
        )
        assertNotNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://connect.facebook.net/en_US/fbevents.js",
                documentHost = "shop.com",
                level = ShieldLevel.STRICT,
                whitelistedHosts = emptyList(),
                customBlockedDomains = emptyList(),
            )
        )
        val customVerdict = ShieldEngine.evaluateRequest(
            requestUrl = "https://telemetry.mycustomhost.io/collect",
            documentHost = "app.com",
            level = ShieldLevel.STANDARD,
            whitelistedHosts = emptyList(),
            customBlockedDomains = listOf("mycustomhost.io"),
        )
        assertEquals("Custom Rule", customVerdict?.category)
    }

    @Test
    fun clickTrackerStripperRemovesAdParamsPreservingUtm() {
        val cleaned = ClickTrackerStripper.strip(
            "https://example.com/post?fbclid=IwAR123&gclid=abc&utm_source=newsletter&id=42"
        )
        assertEquals("https://example.com/post?utm_source=newsletter&id=42", cleaned)
    }

    @Test
    fun urlClassifierUpgradesHttpsAndRoutesCodeNamesToSearch() {
        assertEquals("https://example.com/path", UrlClassifier.tryNormalizeNavigableUrl("http://example.com/path", true))
        assertEquals("http://localhost:3000/api", UrlClassifier.tryNormalizeNavigableUrl("localhost:3000/api", true))
        assertNull(UrlClassifier.tryNormalizeNavigableUrl("next.js", true))
        assertNull(UrlClassifier.tryNormalizeNavigableUrl("main.rs", true))
        val target = UrlClassifier.resolveNavigationTarget(
            rawInput = "next.js",
            engine = SearchEngine.GOOGLE,
            customTemplate = null,
            httpsFirst = true,
            stripTrackers = true,
        )
        assertTrue(target.startsWith("https://www.google.com/search?q=next.js"))
    }

    @Test
    fun okLabColorRoundtripAndAdaptiveWash() {
        val lab = OkLabColor.fromSrgb(58, 136, 196)
        val rgb = OkLabColor.toSrgb(lab)
        assertTrue(kotlin.math.abs(rgb.first - 58) <= 2)
        assertTrue(kotlin.math.abs(rgb.second - 136) <= 2)
        assertTrue(kotlin.math.abs(rgb.third - 196) <= 2)
        val subtle = OkLabColor.resolveAdaptiveWash("#3A88C4", 1, darkTheme = true)
        val vivid = OkLabColor.resolveAdaptiveWash("#3A88C4", 11, darkTheme = true)
        assertFalse(subtle.topArgb == vivid.topArgb)
    }

    @Test
    fun autotypeEngineSlashCommandsAndInlineCompletion() {
        val cmds = AutotypeEngine.buildLocalSuggestions("/sh", emptyList(), emptyList(), SearchEngine.GOOGLE)
        assertTrue(cmds.any { it.kind == SuggestionKind.COMMAND && it.actionTarget == "/shield" })

        val hint = AutotypeEngine.computeInlineHint(
            "git",
            listOf(BookmarkItem("1", "GitHub", "https://github.com")),
            listOf(HistoryEntry("h1", "Kotlin", "https://kotlinlang.org", "kotlinlang.org")),
        )
        assertEquals("hub.com", hint?.first)
    }

    @Test
    fun localAiAnalyzerExtractsReadableTakeaways() {
        val result = AiAssistantEngine.analyzeLocally(
            prompt = "Summarize",
            pageTitle = "Android Architecture",
            pageUrl = "https://developer.android.com/guide",
            extractedBody = "Modern Android apps separate UI state cleanly with ViewModels and Compose. Hardware backed Android Keystore encrypts user secrets with AES-256-GCM.",
        )
        assertFalse(result.isError)
        assertTrue(result.content.contains("words extracted"))
    }

    @Test
    fun appUpdateManagerVersionComparisonAssetAndChecksumSelection() {
        assertEquals(listOf(1, 0, 41), AppUpdateManager.parseVersionParts("v1.0.41-debug"))
        assertTrue(AppUpdateManager.isNewerVersion("v1.0.41", "1.0.40"))
        assertTrue(AppUpdateManager.isNewerVersion("1.0.10", "1.0.9"))
        assertFalse(AppUpdateManager.isNewerVersion("v1.0.41", "1.0.41-debug"))
        assertFalse(AppUpdateManager.isNewerVersion("1.0.40", "1.0.41"))

        val candidates = listOf(
            ApkAssetChoice("BrexSearchSetup-1.0.41-win-x64.exe", "https://example.com/win.exe", 1000L),
            ApkAssetChoice("BrexSearch-Android-1.0.41-debug.apk", "https://example.com/debug.apk", 2000L),
            ApkAssetChoice("BrexSearch-Android-1.0.41.apk", "https://example.com/release.apk", 3000L),
        )
        val releaseChoice = AppUpdateManager.selectAndroidApkAsset(candidates, preferDebug = false)
        assertEquals("BrexSearch-Android-1.0.41.apk", releaseChoice?.name)
        val debugChoice = AppUpdateManager.selectAndroidApkAsset(candidates, preferDebug = true)
        assertEquals("BrexSearch-Android-1.0.41-debug.apk", debugChoice?.name)

        val sha = "a".repeat(64)
        val parsedSha = AppUpdateManager.parseChecksumForFile(
            "deadbeef  other.zip\n$sha  BrexSearch-Android-1.0.41.apk\n",
            "BrexSearch-Android-1.0.41.apk",
        )
        assertEquals(sha, parsedSha)

        assertTrue(AppUpdateManager.isTrustedDownloadUrl("https://github.com/BrextherFx/brexzen-search/releases/download/v1.0.43/BrexzenSearch-Android-1.0.43.apk"))
        assertTrue(AppUpdateManager.isTrustedDownloadUrl("https://release-assets.githubusercontent.com/app.apk"))
        assertFalse(AppUpdateManager.isTrustedDownloadUrl("http://github.com/BrextherFx/brexzen-search/app.apk"))
        assertFalse(AppUpdateManager.isTrustedDownloadUrl("https://evil.example/fake.apk"))
    }
}
