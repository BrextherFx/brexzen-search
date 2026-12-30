package com.brexther.brexsearch.ui.browser

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.MutableContextWrapper
import android.graphics.Bitmap
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewFeature
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull
import java.util.concurrent.ConcurrentHashMap
import com.brexther.brexsearch.core.BlockVerdict
import com.brexther.brexsearch.core.ClickTrackerStripper
import com.brexther.brexsearch.core.ShieldEngine
import com.brexther.brexsearch.core.UrlClassifier
import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.ShieldLevel
import com.brexther.brexsearch.model.SitePermissionRule
import com.brexther.brexsearch.model.UserscriptRule
import org.json.JSONObject
import java.io.ByteArrayInputStream

data class WebHostCallbacks(
    val getSettings: () -> AppSettings,
    val getSiteRules: () -> List<SitePermissionRule>,
    val getUserscripts: () -> List<UserscriptRule>,
    val isDesktopMode: (tabId: String) -> Boolean,
    val isPrivateTab: (tabId: String) -> Boolean,
    val onPageStarted: (paneKey: String, tabId: String, url: String) -> Unit,
    val onProgressChanged: (tabId: String, progress: Int) -> Unit,
    val onPageFinished: (paneKey: String, tabId: String, url: String, title: String, canBack: Boolean, canForward: Boolean) -> Unit,
    val onRequestBlocked: (tabId: String, url: String, verdict: BlockVerdict) -> Unit,
    val onDownload: (url: String, ua: String, disposition: String, mime: String, length: Long) -> Unit,
)

class WebViewHostManager(
    appContext: Context,
    private val callbacks: WebHostCallbacks,
) {
    private val appCtx = appContext.applicationContext
    private val mainHandler = Handler(Looper.getMainLooper())
    private val pool = ConcurrentHashMap<String, WebView>()
    private val accessOrder = ConcurrentHashMap<String, Long>()
    private val currentDocHosts = ConcurrentHashMap<String, String>()
    private val lastLoadedUrls = ConcurrentHashMap<String, String>()
    private val activeEvalDeferreds = ConcurrentHashMap<String, MutableList<CompletableDeferred<Result<String>>>>()
    private val pendingReadyWaiters = ConcurrentHashMap<String, CompletableDeferred<Unit>>()
    private val desktopAgents = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"

    companion object {
        private const val MAX_LIVE_WEBVIEWS = 5
    }

    private fun pauseOtherWebViews(activePaneKey: String) {
        for ((key, wv) in pool) {
            if (key == activePaneKey) {
                runCatching { wv.onResume() }
            } else if (!key.startsWith("${activePaneKey.substringBefore('_')}_")) {
                runCatching { wv.onPause() }
            }
        }
    }

    private fun evictIfOverLimit(keepPaneKey: String) {
        if (pool.size < MAX_LIVE_WEBVIEWS) return
        val victim = accessOrder.entries
            .filter { it.key != keepPaneKey && pool.containsKey(it.key) }
            .minByOrNull { it.value }
            ?.key ?: return
        destroyPane(victim)
    }

    @SuppressLint("SetJavaScriptEnabled")
    fun obtainWebView(
        hostContext: Context,
        paneKey: String,
        tabId: String,
        targetUrl: String,
        isSecondaryPane: Boolean = false,
    ): WebView {
        accessOrder[paneKey] = System.nanoTime()
        val existing = pool[paneKey]
        if (existing != null) {
            pauseOtherWebViews(paneKey)
            (existing.context as? MutableContextWrapper)?.baseContext = hostContext
            if (targetUrl.isNotBlank() && !targetUrl.startsWith("brex://")) {
                val nextHost = UrlClassifier.extractHost(targetUrl)
                if (nextHost.isNotBlank()) currentDocHosts[paneKey] = nextHost
            }
            applyDynamicSettings(existing, tabId, currentDocHosts[paneKey].orEmpty())
            if (targetUrl.isNotBlank() && lastLoadedUrls[paneKey] != targetUrl && !targetUrl.startsWith("brex://")) {
                lastLoadedUrls[paneKey] = targetUrl
                existing.loadUrl(targetUrl)
            }
            return existing
        }

        evictIfOverLimit(paneKey)
        pauseOtherWebViews(paneKey)

        val wrapper = MutableContextWrapper(hostContext)
        val wv = WebView(wrapper).apply {
            setBackgroundColor(0xFF0B0E14.toInt())
            isFocusable = true
            isFocusableInTouchMode = true

            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                databaseEnabled = true
                useWideViewPort = true
                loadWithOverviewMode = true
                builtInZoomControls = true
                displayZoomControls = false
                setSupportZoom(true)
                mediaPlaybackRequiresUserGesture = false
                mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
                allowFileAccess = false
                allowContentAccess = false
                @Suppress("DEPRECATION")
                allowFileAccessFromFileURLs = false
                @Suppress("DEPRECATION")
                allowUniversalAccessFromFileURLs = false
            }

            setDownloadListener { url, ua, disposition, mime, contentLength ->
                callbacks.onDownload(url, ua, disposition, mime, contentLength)
            }

            webChromeClient = object : WebChromeClient() {
                override fun onProgressChanged(view: WebView?, newProgress: Int) {
                    if (!isSecondaryPane) {
                        callbacks.onProgressChanged(tabId, newProgress)
                    }
                }
            }

            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(view: WebView?, request: WebResourceRequest?): WebResourceResponse? {
                    val reqUrl = request?.url?.toString() ?: return null
                    val docHost = currentDocHosts[paneKey]
                    val s = callbacks.getSettings()
                    val siteRule = callbacks.getSiteRules().find { it.host.equals(docHost, ignoreCase = true) }
                    val effectiveLevel = if (siteRule != null && !siteRule.shieldEnabled) ShieldLevel.OFF else s.shieldLevel

                    val verdict = ShieldEngine.evaluateRequest(
                        requestUrl = reqUrl,
                        documentHost = docHost,
                        level = effectiveLevel,
                        whitelistedHosts = s.whitelistedHosts,
                        customBlockedDomains = s.customBlockedDomains,
                    )
                    if (verdict != null) {
                        mainHandler.post {
                            callbacks.onRequestBlocked(tabId, reqUrl, verdict)
                        }
                        return WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(ByteArray(0)))
                    }
                    return null
                }

                override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                    val raw = request?.url?.toString() ?: return false
                    val low = raw.lowercase()
                    if (low.startsWith("file:") || low.startsWith("content:") || low.startsWith("javascript:") || low.startsWith("data:")) {
                        return true
                    }
                    val isMainFrame = request?.isForMainFrame != false
                    if (!low.startsWith("http://") && !low.startsWith("https://")) {
                        if (!isMainFrame) return false
                        return tryLaunchExternalUri(raw)
                    }
                    if (!isMainFrame) {
                        return false
                    }
                    val s = callbacks.getSettings()
                    var next = UrlClassifier.applyHttpsFirst(raw, s.httpsFirst)
                    if (s.stripClickTrackers) {
                        next = ClickTrackerStripper.strip(next)
                    }
                    if (next != raw && view != null) {
                        currentDocHosts[paneKey] = UrlClassifier.extractHost(next)
                        lastLoadedUrls[paneKey] = next
                        view.loadUrl(next)
                        return true
                    }
                    return false
                }

                override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
                    val safeUrl = url ?: return
                    val host = UrlClassifier.extractHost(safeUrl)
                    currentDocHosts[paneKey] = host
                    lastLoadedUrls[paneKey] = safeUrl
                    view?.let { applyDynamicSettings(it, tabId, host) }
                    if (!isSecondaryPane) {
                        callbacks.onPageStarted(paneKey, tabId, safeUrl)
                    }
                }

                override fun onPageFinished(view: WebView?, url: String?) {
                    val safeUrl = url ?: return
                    val host = UrlClassifier.extractHost(safeUrl)
                    currentDocHosts[paneKey] = host
                    lastLoadedUrls[paneKey] = safeUrl
                    pendingReadyWaiters.remove(paneKey)?.complete(Unit)
                    val w = view ?: return
                    injectShieldAndUserscripts(w, host)
                    if (!isSecondaryPane) {
                        callbacks.onPageFinished(
                            paneKey,
                            tabId,
                            safeUrl,
                            w.title.orEmpty(),
                            w.canGoBack(),
                            w.canGoForward(),
                        )
                    }
                }
            }
        }

        pool[paneKey] = wv
        val host = UrlClassifier.extractHost(targetUrl)
        currentDocHosts[paneKey] = host
        applyDynamicSettings(wv, tabId, host)
        if (targetUrl.isNotBlank() && !targetUrl.startsWith("brex://")) {
            lastLoadedUrls[paneKey] = targetUrl
            wv.loadUrl(targetUrl)
        }
        return wv
    }

    fun applyDynamicSettings(wv: WebView, tabId: String, host: String) {
        val s = callbacks.getSettings()
        val rule = callbacks.getSiteRules().find { it.host.equals(host, ignoreCase = true) }
        val desktop = callbacks.isDesktopMode(tabId) || (rule?.desktopMode == true)
        val wantJs = rule?.jsEnabled ?: true
        val wantCookies = !callbacks.isPrivateTab(tabId) && (rule?.cookiesEnabled ?: true)
        val wantPopupsBlocked = rule?.popupsBlocked ?: s.blockPopups
        val wantDark = rule?.forceDark ?: s.darkenLightPages

        wv.settings.javaScriptEnabled = wantJs
        wv.settings.javaScriptCanOpenWindowsAutomatically = !wantPopupsBlocked
        wv.settings.userAgentString = if (desktop) desktopAgents else null
        wv.settings.mixedContentMode = if (s.httpsFirst && s.blockMixedContent) {
            WebSettings.MIXED_CONTENT_NEVER_ALLOW
        } else {
            WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
        }
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.O) {
            wv.settings.safeBrowsingEnabled = true
        }
        CookieManager.getInstance().setAcceptThirdPartyCookies(wv, wantCookies)

        if (WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING)) {
            runCatching {
                WebSettingsCompat.setAlgorithmicDarkeningAllowed(wv.settings, wantDark)
            }
        }
    }

    private fun injectShieldAndUserscripts(wv: WebView, host: String) {
        val s = callbacks.getSettings()
        val rule = callbacks.getSiteRules().find { it.host.equals(host, ignoreCase = true) }
        val shieldActive = s.shieldLevel != ShieldLevel.OFF &&
            (rule == null || rule.shieldEnabled) &&
            s.whitelistedHosts.none { host.equals(it, ignoreCase = true) || host.endsWith(".${it.lowercase()}") }

        val cssParts = mutableListOf<String>()
        if (shieldActive) {
            cssParts += ShieldEngine.buildCosmeticHideCss(host, s.shieldLevel == ShieldLevel.STRICT)
        }
        if (s.darkenLightPages || rule?.forceDark == true) {
            cssParts += ShieldEngine.buildDuskDarkCss()
        }

        val matchingScripts = callbacks.getUserscripts().filter { sc ->
            val p = sc.matchPattern.trim()
            sc.enabled && (p == "*" || host.equals(p, ignoreCase = true) || host.endsWith(".${p.lowercase()}", ignoreCase = true))
        }
        matchingScripts.forEach { if (it.cssCode.isNotBlank()) cssParts += it.cssCode }

        if (cssParts.isNotEmpty()) {
            val escapedCss = JSONObject.quote(cssParts.joinToString("\n"))
            wv.evaluateJavascript(
                "(function(){var st=document.getElementById('__brex_shield_css');if(!st){st=document.createElement('style');st.id='__brex_shield_css';(document.head||document.documentElement).appendChild(st);}st.textContent=$escapedCss;})();",
                null,
            )
        }

        if (shieldActive && ShieldEngine.isYouTubeHost(host)) {
            wv.evaluateJavascript(ShieldEngine.buildYouTubeAdGuardJs(), null)
        }

        matchingScripts.forEach { sc ->
            if (sc.jsCode.isNotBlank()) {
                wv.evaluateJavascript(sc.jsCode, null)
            }
        }
    }

    fun invalidateLoadedUrl(paneKey: String) {
        lastLoadedUrls.remove(paneKey)
    }

    suspend fun ensureLoadedAndReady(tabId: String, targetUrl: String) {
        val paneKey = "${tabId}_main"
        if (pool.containsKey(paneKey) || targetUrl.isBlank() || targetUrl.startsWith("brex://")) {
            return
        }
        val ready = CompletableDeferred<Unit>()
        pendingReadyWaiters[paneKey] = ready
        mainHandler.post {
            runCatching {
                obtainWebView(appCtx, paneKey, tabId, targetUrl, isSecondaryPane = false)
            }.onFailure {
                pendingReadyWaiters.remove(paneKey)?.complete(Unit)
            }
        }
        withTimeoutOrNull(6_000L) { ready.await() }
        pendingReadyWaiters.remove(paneKey)
    }

    private fun tryLaunchExternalUri(raw: String): Boolean {
        return runCatching {
            val intent = if (raw.startsWith("intent:", ignoreCase = true)) {
                Intent.parseUri(raw, Intent.URI_INTENT_SCHEME)
            } else {
                Intent(Intent.ACTION_VIEW, Uri.parse(raw))
            }.apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                addCategory(Intent.CATEGORY_BROWSABLE)
            }
            if (intent.resolveActivity(appCtx.packageManager) != null) {
                appCtx.startActivity(intent)
                true
            } else {
                val fallback = intent.getStringExtra("browser_fallback_url")
                if (!fallback.isNullOrBlank() && (fallback.startsWith("http://") || fallback.startsWith("https://"))) {
                    false
                } else {
                    true
                }
            }
        }.getOrDefault(true)
    }

    fun getWebView(paneKey: String): WebView? = pool[paneKey]

    fun reload(paneKey: String) {
        val wv = pool[paneKey] ?: return
        val cur = wv.url
        if (!cur.isNullOrBlank()) {
            wv.reload()
        } else {
            lastLoadedUrls[paneKey]?.let { u ->
                if (!u.startsWith("brex://")) wv.loadUrl(u)
            }
        }
    }

    fun goBack(paneKey: String): Boolean {
        val wv = pool[paneKey] ?: return false
        return if (wv.canGoBack()) { wv.goBack(); true } else false
    }

    fun goForward(paneKey: String): Boolean {
        val wv = pool[paneKey] ?: return false
        return if (wv.canGoForward()) { wv.goForward(); true } else false
    }

    fun findInPage(paneKey: String, query: String) {
        val wv = pool[paneKey] ?: return
        if (query.isBlank()) {
            wv.clearMatches()
        } else {
            wv.findAllAsync(query)
        }
    }

    fun findNext(paneKey: String, forward: Boolean) {
        pool[paneKey]?.findNext(forward)
    }

    fun setRemoteDebuggingEnabled(enabled: Boolean) {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            runCatching { WebView.setWebContentsDebuggingEnabled(enabled) }
        } else {
            mainHandler.post {
                runCatching { WebView.setWebContentsDebuggingEnabled(enabled) }
            }
        }
    }

    suspend fun evaluateJs(paneKey: String, script: String): Result<String> {
        val deferred = CompletableDeferred<Result<String>>()
        activeEvalDeferreds.computeIfAbsent(paneKey) { mutableListOf() }.let { list ->
            synchronized(list) { list.add(deferred) }
        }
        mainHandler.post {
            val wv = pool[paneKey]
            if (wv == null) {
                deferred.complete(Result.failure(IllegalStateException("WebView pane '$paneKey' is not loaded.")))
                return@post
            }
            val quoted = JSONObject.quote(script)
            val wrapped = "(function(){try{var r=(0,eval)($quoted);return JSON.stringify(r===undefined?null:r);}catch(e){return JSON.stringify({__brexEvalErr:String(e)});}})()"
            wv.evaluateJavascript(wrapped) { rawJson ->
                val decoded = runCatching {
                    if (rawJson != null && rawJson.startsWith("\"")) {
                        JSONObject("{\"v\":$rawJson}").getString("v")
                    } else {
                        rawJson ?: "null"
                    }
                }.getOrElse { rawJson ?: "null" }
                val errMsg = runCatching {
                    JSONObject(decoded).optString("__brexEvalErr").takeIf { it.isNotEmpty() }
                }.getOrNull()
                if (errMsg != null) {
                    deferred.complete(Result.failure(IllegalStateException(errMsg)))
                } else {
                    deferred.complete(Result.success(decoded))
                }
            }
        }
        return try {
            withTimeoutOrNull(8_000L) { deferred.await() }
                ?: Result.failure(IllegalStateException("Timed out executing JavaScript in WebView."))
        } finally {
            activeEvalDeferreds[paneKey]?.let { list ->
                synchronized(list) { list.remove(deferred) }
            }
        }
    }

    suspend fun extractPageSnapshot(paneKey: String): Triple<String, String, String>? {
        val deferred = CompletableDeferred<Triple<String, String, String>?>()
        mainHandler.post {
            val wv = pool[paneKey]
            if (wv == null) {
                deferred.complete(null)
                return@post
            }
            extractPageContent(paneKey) { title, url, body ->
                deferred.complete(Triple(title, url, body))
            }
        }
        return withTimeoutOrNull(6_000L) { deferred.await() }
    }

    fun extractPageContent(paneKey: String, onResult: (title: String, url: String, body: String) -> Unit) {
        val wv = pool[paneKey]
        if (wv == null) {
            onResult("", "", "")
            return
        }
        wv.evaluateJavascript(ShieldEngine.buildReaderExtractionJs()) { rawJson ->
            runCatching {
                val decoded = if (rawJson != null && rawJson.startsWith("\"")) {
                    JSONObject("{\"v\":$rawJson}").getString("v")
                } else {
                    rawJson.orEmpty()
                }
                val obj = JSONObject(decoded)
                onResult(obj.optString("title"), obj.optString("url"), obj.optString("body"))
            }.getOrElse {
                onResult(wv.title.orEmpty(), wv.url.orEmpty(), "")
            }
        }
    }

    fun destroyPane(paneKey: String) {
        pendingReadyWaiters.remove(paneKey)?.complete(Unit)
        activeEvalDeferreds.remove(paneKey)?.let { list ->
            val err = Result.failure<String>(IllegalStateException("WebView pane '$paneKey' was destroyed."))
            synchronized(list) {
                list.forEach { it.complete(err) }
                list.clear()
            }
        }
        val wv = pool.remove(paneKey)
        accessOrder.remove(paneKey)
        currentDocHosts.remove(paneKey)
        lastLoadedUrls.remove(paneKey)
        if (wv != null) {
            mainHandler.post {
                (wv.parent as? android.view.ViewGroup)?.removeView(wv)
                wv.stopLoading()
                wv.loadUrl("about:blank")
                wv.clearHistory()
                wv.destroy()
            }
        }
    }

    fun destroyTab(tabId: String) {
        destroyPane("${tabId}_main")
        destroyPane("${tabId}_split")
    }

    fun detachActivityContexts() {
        pool.values.forEach { wv ->
            (wv.context as? MutableContextWrapper)?.baseContext = appCtx
        }
    }

    fun destroyAll() {
        pendingReadyWaiters.values.forEach { it.complete(Unit) }
        pendingReadyWaiters.clear()
        val err = Result.failure<String>(IllegalStateException("WebView host destroyed."))
        activeEvalDeferreds.values.forEach { list ->
            synchronized(list) {
                list.forEach { it.complete(err) }
                list.clear()
            }
        }
        activeEvalDeferreds.clear()
        pool.values.forEach {
            it.stopLoading()
            it.destroy()
        }
        pool.clear()
        accessOrder.clear()
        currentDocHosts.clear()
        lastLoadedUrls.clear()
    }
}
