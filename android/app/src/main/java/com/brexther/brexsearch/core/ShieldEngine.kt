package com.brexther.brexsearch.core

import com.brexther.brexsearch.model.SearchEngine
import com.brexther.brexsearch.model.ShieldLevel
import java.net.URI
import java.net.URLEncoder
import java.nio.charset.StandardCharsets

data class BlockVerdict(
    val host: String,
    val category: String,
)

/**
 * Real-time Ad, Tracker, Cryptominer, Social Pixel & YouTube Ad blocker ported from `brex_core`.
 */
object ShieldEngine {

    private val AD_NETWORK_DOMAINS = setOf(
        "doubleclick.net", "googlesyndication.com", "googleadservices.com", "googletagservices.com",
        "adservice.google.com", "amazon-adsystem.com", "rubiconproject.com", "smartadserver.com",
        "sharethrough.com", "imasdk.googleapis.com", "taboola.com", "outbrain.com", "criteo.com",
        "pubmatic.com", "openx.net", "adnxs.com", "pagead2.googlesyndication.com",
        "tpc.googlesyndication.com", "casalemedia.com", "adsrvr.org", "moatads.com",
        "media.net", "advertising.com", "adroll.com", "revcontent.com", "mgid.com",
        "popads.net", "propellerads.com", "adcolony.com", "applovin.com", "bidswitch.net",
        "2mdn.net", "adform.net", "serving-sys.com", "yieldmo.com", "triplelift.com",
        "sovrn.com", "teads.tv", "unityads.unity3d.com", "vungle.com", "inmobi.com",
        "mopub.com", "chartboost.com", "fyber.com", "ironsrc.com", "adsterra.com",
        "exoclick.com", "trafficjunky.net", "zedo.com", "buysellads.com", "carbonads.net",
    )

    private val TRACKER_DOMAINS = setOf(
        "google-analytics.com", "googletagmanager.com", "scorecardresearch.com",
        "analytics.tiktok.com", "analytics.twitter.com", "cloudflareinsights.com",
        "quantserve.com", "demdex.net", "krxd.net", "bluekai.com", "adsafeprotected.com",
        "doubleverify.com", "confiant-integrations.net", "mentorsticks.com",
        "branch.io", "app.link", "adjust.com", "appsflyer.com", "mixpanel.com",
        "amplitude.com", "segment.io", "segment.com", "hotjar.com", "fullstory.com",
        "mouseflow.com", "crazyegg.com", "clarity.ms", "omtrdc.net", "2o7.net",
        "newrelic.com", "nr-data.net", "bugsnag.com", "browser-intake-datadoghq.com",
        "heapanalytics.com", "kissmetrics.com", "statcounter.com",
    )

    private val SOCIAL_PIXEL_DOMAINS = setOf(
        "connect.facebook.net", "pixel.facebook.com", "an.facebook.com",
        "ads-twitter.com", "static.ads-twitter.com", "px.ads.linkedin.com",
        "snap.licdn.com", "ct.pinterest.com", "tr.snapchat.com", "sc-static.net",
        "bat.bing.com", "alb.reddit.com", "events.redditmedia.com",
    )

    private val MINER_DOMAINS = setOf(
        "coinhive.com", "coin-hive.com", "authedmine.com", "crypto-loot.com",
        "cryptoloot.pro", "webminepool.com", "minero.cc", "jsecoin.com",
    )

    private val COOKIE_NAG_DOMAINS = setOf(
        "consent.cookiebot.com", "consentcdn.cookiebot.com", "cdn.cookielaw.org",
        "geolocation.onetrust.com", "cdn.privacy-mgmt.com", "fundingchoicesmessages.google.com",
        "consent.trustarc.com", "app.usercentrics.eu",
    )

    private val STRICT_PATH_HINTS = listOf(
        "/pagead/", "/ptracking", "/get_midroll_info", "/api/stats/ads",
        "/youtubei/v1/player/ad_break", "/prebid", "/ads/ga-audiences",
        "/pixel.gif", "/beacon.js", "/tr/?id=", "/collect?v=",
    )

    private fun hostMatches(host: String, domainSet: Set<String>): Boolean {
        if (host in domainSet) return true
        var idx = host.indexOf('.')
        while (idx in 0 until host.length - 1) {
            val tail = host.substring(idx + 1)
            if (tail in domainSet) return true
            idx = host.indexOf('.', idx + 1)
        }
        return false
    }

    fun isYouTubeHost(host: String): Boolean {
        val h = host.lowercase()
        return h == "youtube.com" || h.endsWith(".youtube.com") ||
            h == "youtube-nocookie.com" || h.endsWith(".youtube-nocookie.com") ||
            h == "youtu.be"
    }

    private fun isYouTubeAdTelemetry(pathAndQuery: String): Boolean {
        val low = pathAndQuery.lowercase()
        return low.startsWith("/api/stats/ads") ||
            low.startsWith("/pagead/") ||
            low.startsWith("/ptracking") ||
            low.startsWith("/get_midroll_info") ||
            low.startsWith("/youtubei/v1/player/ad_break") ||
            (low.startsWith("/api/stats/qoe") && low.contains("adformat="))
    }

    fun evaluateRequest(
        requestUrl: String,
        documentHost: String?,
        level: ShieldLevel,
        whitelistedHosts: List<String>,
        customBlockedDomains: List<String>,
    ): BlockVerdict? {
        if (level == ShieldLevel.OFF) return null
        val docHost = documentHost?.lowercase().orEmpty()
        if (docHost.isNotEmpty() && whitelistedHosts.any { it.equals(docHost, ignoreCase = true) || docHost.endsWith(".${it.lowercase()}") }) {
            return null
        }

        val uri = runCatching { URI(requestUrl) }.getOrNull() ?: return null
        val reqHost = uri.host?.lowercase()?.takeIf { it.isNotBlank() } ?: return null
        val pathAndQuery = buildString {
            append(uri.rawPath ?: "")
            uri.rawQuery?.let { append('?').append(it) }
        }

        // Never block custom data/brex/localhost dev servers
        if (UrlClassifier.isLocalHost(reqHost)) return null

        // User-added custom rules apply in both Standard & Strict
        if (customBlockedDomains.any { rule ->
                val clean = rule.trim().lowercase()
                clean.isNotEmpty() && (reqHost == clean || reqHost.endsWith(".$clean"))
            }
        ) {
            return BlockVerdict(reqHost, "Custom Rule")
        }

        if (isYouTubeHost(reqHost) && isYouTubeAdTelemetry(pathAndQuery)) {
            return BlockVerdict(reqHost, "YouTube Ads")
        }

        // First-party assets only get YouTube ad telemetry stripped, never generic host block
        if (docHost.isNotEmpty() && reqHost == docHost) {
            return null
        }

        if (hostMatches(reqHost, MINER_DOMAINS)) return BlockVerdict(reqHost, "Cryptominer")
        if (hostMatches(reqHost, AD_NETWORK_DOMAINS)) return BlockVerdict(reqHost, "Ad Network")
        if (hostMatches(reqHost, TRACKER_DOMAINS)) return BlockVerdict(reqHost, "Tracker & Analytics")

        if (level == ShieldLevel.STRICT) {
            if (hostMatches(reqHost, SOCIAL_PIXEL_DOMAINS)) return BlockVerdict(reqHost, "Social Pixel")
            if (hostMatches(reqHost, COOKIE_NAG_DOMAINS)) return BlockVerdict(reqHost, "Cookie Notice")
            val lowPath = pathAndQuery.lowercase()
            if (STRICT_PATH_HINTS.any { lowPath.contains(it) }) {
                return BlockVerdict(reqHost, "Strict Telemetry")
            }
        }
        return null
    }

    fun buildCosmeticHideCss(host: String, includeStrictCookieHide: Boolean): String {
        val selectors = mutableListOf(
            "[id^=\"google_ads_\"]",
            "[id^=\"div-gpt-ad\"]",
            "[id^=\"taboola-\"]",
            "#taboola-below-article",
            "iframe[src*=\"doubleclick.net\"]",
            "iframe[src*=\"googlesyndication\"]",
            "iframe[src*=\"amazon-adsystem\"]",
            "ins.adsbygoogle",
            ".adsbygoogle",
            "[data-ad-slot]",
            "[aria-label=\"Advertisement\"]",
            ".ad-slot-container",
            ".top-banner-ad-container",
            ".ad-container",
            ".ad-banner",
            ".sponsored-post",
        )
        val low = host.lowercase()
        if (low.endsWith("reddit.com")) {
            selectors += listOf(
                "shreddit-ad-post",
                "shreddit-comments-page-ad",
                "shreddit-sidebar-ad",
                "shreddit-dynamic-ad-link",
            )
        } else if (isYouTubeHost(low)) {
            selectors += listOf(
                "ytd-ad-slot-renderer",
                "ytd-banner-promo-renderer",
                "ytd-promoted-sparkles-web-renderer",
                "ytm-promoted-sparkles-web-renderer",
                "ytm-companion-slot-renderer",
                ".ytp-ad-module",
                ".ytp-ad-overlay-container",
                "#player-ads",
            )
        }
        if (includeStrictCookieHide) {
            selectors += listOf(
                "#onetrust-banner-sdk",
                "#CybotCookiebotDialog",
                ".fc-consent-root",
                "[id*=\"cookie-banner\"]",
                "[class*=\"cookie-consent\"]",
            )
        }
        return "${selectors.joinToString(", ")} { display: none !important; }"
    }

    fun buildYouTubeAdGuardJs(): String = """
        (function() {
          if (window.__brexYtGuardInstalled) return;
          window.__brexYtGuardInstalled = true;
          const skipAds = () => {
            try {
              const btn = document.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern');
              if (btn) btn.click();
              const player = document.querySelector('.html5-video-player');
              const video = document.querySelector('video');
              if (player && player.classList.contains('ad-showing') && video) {
                video.muted = true;
                if (isFinite(video.duration) && video.duration > 0) {
                  video.currentTime = Math.max(video.currentTime, video.duration - 0.1);
                }
              }
            } catch(_) {}
          };
          setInterval(skipAds, 500);
        })();
    """.trimIndent()

    fun buildDuskDarkCss(): String = """
        html {
          filter: invert(0.91) hue-rotate(180deg) !important;
          background: #101218 !important;
        }
        img, video, picture, canvas, svg, [style*="background-image"] {
          filter: invert(1) hue-rotate(180deg) !important;
        }
    """.trimIndent()

    fun buildReaderExtractionJs(): String = """
        (function() {
          try {
            const title = document.title || location.hostname;
            const root = document.querySelector('article, main, [role="main"]') || document.body;
            const clone = root.cloneNode(true);
            clone.querySelectorAll('script,style,noscript,nav,footer,aside,iframe,ins,.ads,.ad-container').forEach(e => e.remove());
            const paragraphs = Array.from(clone.querySelectorAll('h1,h2,h3,p,li,blockquote'))
              .map(el => (el.innerText || '').trim())
              .filter(t => t.length > 24);
            const fallback = (clone.innerText || '').trim();
            return JSON.stringify({
              title: title,
              url: location.href,
              body: paragraphs.length > 2 ? paragraphs.join('\n\n') : fallback.slice(0, 12000)
            });
          } catch (e) {
            return JSON.stringify({ title: document.title || '', url: location.href || '', body: '' });
          }
        })();
    """.trimIndent()
}

object ClickTrackerStripper {
    private val TRACKING_PARAMS = setOf(
        "gclid", "gclsrc", "dclid", "wbraid", "gbraid", "fbclid", "igshid", "igsh",
        "msclkid", "mc_eid", "mc_cid", "yclid", "ymclid", "_openstat", "twclid",
        "ttclid", "li_fat_id", "vero_id", "oly_enc_id", "oly_anon_id", "wickedid",
        "rb_clickid", "s_cid", "mkt_tok",
    )

    fun strip(inputUrl: String): String {
        val uri = runCatching { URI(inputUrl) }.getOrNull() ?: return inputUrl
        val scheme = uri.scheme?.lowercase() ?: return inputUrl
        if (scheme != "http" && scheme != "https") return inputUrl
        val rawQuery = uri.rawQuery ?: return inputUrl
        if (rawQuery.isBlank()) return inputUrl

        var changed = false
        val kept = mutableListOf<String>()
        for (part in rawQuery.split('&')) {
            if (part.isEmpty()) continue
            val key = part.substringBefore('=').lowercase()
            if (key in TRACKING_PARAMS) {
                changed = true
            } else {
                kept += part
            }
        }
        if (!changed) return inputUrl
        val query = if (kept.isEmpty()) null else kept.joinToString("&")
        return URI(uri.scheme, uri.authority, uri.path, query, uri.fragment).toString()
    }
}

object UrlClassifier {
    private val SCHEME_RE = Regex("^[a-zA-Z][a-zA-Z0-9+.\\-]*://")
    private val LOCAL_OR_PORT_RE = Regex("^(?:localhost|127\\.0\\.0\\.1|0\\.0\\.0\\.0|\\[::1])(?::\\d{1,5})?(?:/.*)?$", RegexOption.IGNORE_CASE)
    private val HOST_DOMAIN_RE = Regex("^(?:[a-zA-Z0-9-]+\\.)+[a-zA-Z]{2,63}(?::\\d{1,5})?(?:/.*)?$")
    private val NON_DOMAIN_EXTS = setOf(
        "js", "ts", "tsx", "jsx", "mjs", "cjs", "py", "rb", "php", "java", "kt", "rs",
        "c", "cpp", "h", "hpp", "cs", "css", "scss", "sass", "less", "html", "htm",
        "json", "yaml", "yml", "toml", "xml", "sql", "sh", "ps1", "bat", "cmd",
        "txt", "csv", "log", "md", "pdf", "png", "jpg", "jpeg", "gif", "svg",
        "webp", "mp4", "mp3", "wav", "zip", "tar", "gz", "7z", "rar", "exe", "dll", "apk",
    )

    fun isLocalHost(host: String): Boolean {
        val clean = host.trim().lowercase().trim('[', ']')
        if (clean.isEmpty()) return false
        return clean == "localhost" || clean.endsWith(".localhost") || clean.endsWith(".local") ||
            clean == "127.0.0.1" || clean == "0.0.0.0" || clean == "::1" || clean.startsWith("192.168.") || clean.startsWith("10.")
    }

    fun applyHttpsFirst(inputUrl: String, httpsFirst: Boolean): String {
        if (!httpsFirst) return inputUrl
        val uri = runCatching { URI(inputUrl) }.getOrNull() ?: return inputUrl
        if (!uri.scheme.equals("http", ignoreCase = true)) return inputUrl
        val host = uri.host ?: ""
        if (isLocalHost(host)) return inputUrl
        return "https://${inputUrl.substringAfter("://")}"
    }

    fun tryNormalizeNavigableUrl(input: String, httpsFirst: Boolean): String? {
        val trimmed = input.trim()
        if (trimmed.isEmpty() || trimmed.contains(' ')) return null
        val low = trimmed.lowercase()
        if (low.startsWith("brex://") || low.startsWith("search://") || low.startsWith("about:")) {
            return trimmed
        }
        if (SCHEME_RE.containsMatchIn(trimmed)) {
            return applyHttpsFirst(trimmed, httpsFirst)
        }
        if (LOCAL_OR_PORT_RE.matches(trimmed) || HOST_DOMAIN_RE.matches(trimmed)) {
            val hasPathOrPort = trimmed.contains('/') || trimmed.contains(':')
            if (!hasPathOrPort && !LOCAL_OR_PORT_RE.matches(trimmed)) {
                val ext = trimmed.substringAfterLast('.', "").lowercase()
                if (ext in NON_DOMAIN_EXTS) {
                    return null
                }
            }
            val hostOnly = trimmed.substringBefore('/').substringBefore(':')
            val scheme = if (isLocalHost(hostOnly) || !httpsFirst) "http" else "https"
            return "$scheme://$trimmed"
        }
        return null
    }

    fun buildSearchUrl(engine: SearchEngine, query: String, customTemplate: String?): String {
        val encoded = URLEncoder.encode(query.trim(), StandardCharsets.UTF_8.name())
        val template = if (engine == SearchEngine.CUSTOM && !customTemplate.isNullOrBlank() && customTemplate.contains("%s")) {
            customTemplate
        } else {
            engine.template
        }
        return template.replace("%s", encoded)
    }

    fun resolveNavigationTarget(
        rawInput: String,
        engine: SearchEngine,
        customTemplate: String?,
        httpsFirst: Boolean,
        stripTrackers: Boolean,
    ): String {
        val url = tryNormalizeNavigableUrl(rawInput, httpsFirst)
            ?: buildSearchUrl(engine, rawInput, customTemplate)
        return if (stripTrackers) ClickTrackerStripper.strip(url) else url
    }

    fun extractHost(url: String): String =
        runCatching { URI(url).host?.lowercase()?.removePrefix("www.") }.getOrNull().orEmpty()
}
