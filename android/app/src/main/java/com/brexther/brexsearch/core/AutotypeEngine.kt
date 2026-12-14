package com.brexther.brexsearch.core

import com.brexther.brexsearch.model.BookmarkItem
import com.brexther.brexsearch.model.HistoryEntry
import com.brexther.brexsearch.model.SearchEngine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.nio.charset.StandardCharsets

enum class SuggestionKind {
    COMMAND,
    BOOKMARK,
    HISTORY,
    AUTOTYPE_SITE,
    WEB_SUGGEST,
    SEARCH_QUERY,
}

data class OmniboxSuggestion(
    val id: String,
    val kind: SuggestionKind,
    val title: String,
    val subtitle: String,
    val actionTarget: String,
    val inlineSuffix: String = "",
)

object AutotypeEngine {

    data class SlashCommandSpec(
        val command: String,
        val title: String,
        val description: String,
    )

    val SLASH_COMMANDS = listOf(
        SlashCommandSpec("/shield", "Open Shield & Ad Blocker", "View blocked requests, filter rules & bypasses"),
        SlashCommandSpec("/manage", "Open Software Control Center", "Manage tabs, permissions, storage & scripts"),
        SlashCommandSpec("/id", "Show Brexzen Member ID Card", "Inspect, tilt & flip your holographic ID pass"),
        SlashCommandSpec("/setup", "Reopen 4-Step Setup Guide", "Customize look, Shield, AI & ID card"),
        SlashCommandSpec("/ai", "Open Brexzen AI Assistant", "Summarize page or chat with Local/Cloud AI"),
        SlashCommandSpec("/spaces", "Open OKLab Space Color Studio", "Switch space, dial 0-11 tint & custom colors"),
        SlashCommandSpec("/tabs", "Open Tab & Split Switcher", "View open tabs, sleep idle tabs & split panes"),
        SlashCommandSpec("/split", "Toggle Split View", "Open side-by-side / stacked pane browsing"),
        SlashCommandSpec("/update", "Check for App Updates", "Check GitHub Releases & install latest Android APK"),
        SlashCommandSpec("/bookmarks", "Manage Bookmarks & Read Later", "Browse folders, Favorites & Read Later"),
        SlashCommandSpec("/history", "View Browsing History", "Search timeline or clear recent visits"),
        SlashCommandSpec("/downloads", "Open Downloads Manager", "View downloaded files & progress"),
        SlashCommandSpec("/passwords", "Open Password Vault", "Access AES-256 encrypted site logins"),
        SlashCommandSpec("/scripts", "Manage Userscripts & Extensions", "Configure content mods & custom scripts"),
        SlashCommandSpec("/private", "New Private (Incognito) Space Tab", "Browsing with isolated memory & cleanup"),
        SlashCommandSpec("/new-tab", "Open New Tab", "Launch a fresh Home orbital tab"),
        SlashCommandSpec("/demo", "Load Demo Workspace", "Populate Favorites, Read Later & Road Trip"),
    )

    private val POPULAR_DOMAINS = listOf(
        "youtube.com" to "YouTube",
        "github.com" to "GitHub",
        "mail.google.com" to "Gmail",
        "google.com" to "Google",
        "reddit.com" to "Reddit",
        "news.ycombinator.com" to "Hacker News",
        "developer.mozilla.org" to "MDN Web Docs",
        "en.wikipedia.org" to "Wikipedia",
        "figma.com" to "Figma",
        "chatgpt.com" to "ChatGPT",
        "x.com" to "X / Twitter",
        "stackoverflow.com" to "Stack Overflow",
        "duckduckgo.com" to "DuckDuckGo",
        "kotlinlang.org" to "Kotlin Docs",
        "developer.android.com" to "Android Developers",
    )

    fun computeInlineHint(
        rawQuery: String,
        bookmarks: List<BookmarkItem>,
        history: List<HistoryEntry>,
    ): Pair<String, String>? {
        val q = rawQuery.trim().lowercase()
        if (q.length < 2 || q.contains(' ') || q.startsWith("/")) return null
        val cleanQ = q.removePrefix("https://").removePrefix("http://").removePrefix("www.")

        val candidates = buildList {
            bookmarks.forEach {
                val host = UrlClassifier.extractHost(it.url)
                if (host.isNotEmpty()) add(host to it.url)
            }
            history.sortedByDescending { it.visitCount * 10_000_000L + it.visitedAt }.forEach {
                if (it.domain.isNotEmpty()) add(it.domain.lowercase().removePrefix("www.") to it.url)
            }
            POPULAR_DOMAINS.forEach { (domain, _) ->
                add(domain to "https://$domain")
            }
        }

        for ((host, fullUrl) in candidates) {
            if (host.startsWith(cleanQ) && host.length > cleanQ.length) {
                val suffix = host.substring(cleanQ.length)
                return suffix to fullUrl
            }
        }
        return null
    }

    fun buildLocalSuggestions(
        rawQuery: String,
        bookmarks: List<BookmarkItem>,
        history: List<HistoryEntry>,
        engine: SearchEngine,
        remoteSuggestions: List<String> = emptyList(),
    ): List<OmniboxSuggestion> {
        val q = rawQuery.trim()
        val low = q.lowercase()
        val out = mutableListOf<OmniboxSuggestion>()

        if (low.startsWith("/")) {
            SLASH_COMMANDS
                .filter { low == "/" || it.command.startsWith(low) || it.title.lowercase().contains(low.drop(1)) }
                .take(8)
                .forEach {
                    out += OmniboxSuggestion(
                        id = "cmd:${it.command}",
                        kind = SuggestionKind.COMMAND,
                        title = it.command,
                        subtitle = "${it.title} — ${it.description}",
                        actionTarget = it.command,
                    )
                }
            return out
        }

        if (q.isEmpty()) {
            history.sortedByDescending { it.visitedAt }.take(4).forEach { h ->
                out += OmniboxSuggestion(
                    id = "hist:${h.id}",
                    kind = SuggestionKind.HISTORY,
                    title = h.title.ifBlank { h.domain },
                    subtitle = h.url,
                    actionTarget = h.url,
                )
            }
            return out
        }

        computeInlineHint(q, bookmarks, history)?.let { (suffix, url) ->
            out += OmniboxSuggestion(
                id = "autotype:$url",
                kind = SuggestionKind.AUTOTYPE_SITE,
                title = UrlClassifier.extractHost(url).ifBlank { url },
                subtitle = "Autotype · $url",
                actionTarget = url,
                inlineSuffix = suffix,
            )
        }

        bookmarks.filter {
            it.title.lowercase().contains(low) || it.url.lowercase().contains(low)
        }.take(4).forEach { bm ->
            if (out.none { it.actionTarget == bm.url }) {
                out += OmniboxSuggestion(
                    id = "bm:${bm.id}",
                    kind = SuggestionKind.BOOKMARK,
                    title = bm.title,
                    subtitle = "Bookmark · ${bm.folder}",
                    actionTarget = bm.url,
                )
            }
        }

        history.filter {
            it.title.lowercase().contains(low) || it.url.lowercase().contains(low)
        }.sortedByDescending { it.visitCount * 1000L + (it.visitedAt / 1000L) }
            .take(4)
            .forEach { h ->
                if (out.none { it.actionTarget == h.url }) {
                    out += OmniboxSuggestion(
                        id = "hist:${h.id}",
                        kind = SuggestionKind.HISTORY,
                        title = h.title.ifBlank { h.domain },
                        subtitle = "History · ${h.domain}",
                        actionTarget = h.url,
                    )
                }
            }

        remoteSuggestions.take(5).forEachIndexed { index, term ->
            if (!term.equals(q, ignoreCase = true) && out.none { it.title.equals(term, ignoreCase = true) }) {
                out += OmniboxSuggestion(
                    id = "web:$index:$term",
                    kind = SuggestionKind.WEB_SUGGEST,
                    title = term,
                    subtitle = "Search with ${engine.label}",
                    actionTarget = term,
                )
            }
        }

        if (out.none { it.title.equals(q, ignoreCase = true) && it.kind == SuggestionKind.SEARCH_QUERY }) {
            out += OmniboxSuggestion(
                id = "search:$q",
                kind = SuggestionKind.SEARCH_QUERY,
                title = q,
                subtitle = "Search with ${engine.label}",
                actionTarget = q,
            )
        }

        return out.take(8)
    }

    suspend fun fetchRemoteSuggestions(query: String, engine: SearchEngine): List<String> = withContext(Dispatchers.IO) {
        val clean = query.trim()
        if (clean.length < 2 || clean.startsWith("/")) return@withContext emptyList()
        val template = engine.suggestUrl ?: return@withContext emptyList()
        val url = template.replace("%s", URLEncoder.encode(clean, StandardCharsets.UTF_8.name()))
        runCatching {
            val conn = (URL(url).openConnection() as HttpURLConnection).apply {
                connectTimeout = 1800
                readTimeout = 2000
                setRequestProperty("User-Agent", "BrexzenSearch/1.0.43 Android")
            }
            conn.inputStream.bufferedReader().use { reader ->
                val raw = reader.readText()
                val arr = JSONArray(raw)
                if (arr.length() >= 2) {
                    val items = arr.getJSONArray(1)
                    buildList {
                        for (i in 0 until items.length().coerceAtMost(6)) {
                            val s = items.optString(i).trim()
                            if (s.isNotEmpty()) add(s)
                        }
                    }
                } else {
                    emptyList()
                }
            }
        }.getOrDefault(emptyList())
    }
}
