package com.brexther.brexsearch.data

import android.content.Context
import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.BookmarkItem
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.BrowserTab
import com.brexther.brexsearch.model.PersistedWorkspace
import com.brexther.brexsearch.model.UserscriptRule
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File

class BrowserRepository(private val context: Context) {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        prettyPrint = true
    }

    private val workspaceFile: File
        get() = File(context.filesDir, "brex_workspace_v1.json")

    private val backupWorkspaceFile: File
        get() = File(context.filesDir, "brex_workspace_v1.json.bak")

    private val workspaceIoLock = Any()

    fun loadWorkspace(): PersistedWorkspace = synchronized(workspaceIoLock) {
        val candidates = listOf(workspaceFile, backupWorkspaceFile)
        val existing = candidates.firstNotNullOfOrNull { f ->
            if (f.isFile) {
                runCatching { json.decodeFromString<PersistedWorkspace>(f.readText()) }
                    .getOrNull()
                    ?.takeIf { it.spaces.isNotEmpty() }
            } else null
        }

        if (existing != null) {
            val withScripts = if (existing.userscripts.isEmpty()) {
                existing.copy(userscripts = defaultBuiltInUserscripts())
            } else existing
            val withTabs = if (withScripts.tabs.isEmpty()) {
                val tab = BrowserTab(
                    id = "tab-home",
                    spaceId = withScripts.activeSpaceId,
                    title = "Home",
                    url = "brex://home",
                )
                withScripts.copy(tabs = listOf(tab), activeTabId = tab.id)
            } else withScripts
            return@synchronized withTabs
        }

        return@synchronized createDefaultWorkspace()
    }

    fun saveWorkspace(workspace: PersistedWorkspace) {
        synchronized(workspaceIoLock) {
            runCatching {
                val payload = json.encodeToString(workspace)
                val tmp = File(context.filesDir, "brex_workspace_v1.tmp")
                tmp.writeText(payload)
                if (workspaceFile.isFile) {
                    runCatching { workspaceFile.copyTo(backupWorkspaceFile, overwrite = true) }
                    workspaceFile.delete()
                }
                if (!tmp.renameTo(workspaceFile)) {
                    workspaceFile.writeText(payload)
                    tmp.delete()
                }
            }
        }
    }

    fun exportBackupJson(workspace: PersistedWorkspace): String = json.encodeToString(workspace)

    fun importBackupJson(rawJson: String): PersistedWorkspace? =
        runCatching { json.decodeFromString<PersistedWorkspace>(rawJson) }
            .getOrNull()
            ?.takeIf { it.spaces.isNotEmpty() }

    fun createDefaultWorkspace(): PersistedWorkspace {
        val personal = BrowserSpace(
            id = "personal",
            name = "Personal",
            emoji = "✦",
            accentHex = "#3A88C4",
            strength = 6,
        )
        val work = BrowserSpace(
            id = "work",
            name = "Studio",
            emoji = "W",
            accentHex = "#5F5B9E",
            strength = 7,
        )
        val privateSpace = BrowserSpace(
            id = "private",
            name = "Incognito",
            emoji = "P",
            accentHex = "#C1575C",
            strength = 5,
            isPrivate = true,
        )
        val homeTab = BrowserTab(
            id = "tab-home",
            spaceId = personal.id,
            title = "Home",
            url = "brex://home",
        )
        return PersistedWorkspace(
            activeSpaceId = personal.id,
            activeTabId = homeTab.id,
            settings = AppSettings(),
            spaces = listOf(personal, work, privateSpace),
            tabs = listOf(homeTab),
            bookmarks = defaultQuickBookmarks(personal.id),
            userscripts = defaultBuiltInUserscripts(),
        )
    }

    fun defaultQuickBookmarks(spaceId: String): List<BookmarkItem> = listOf(
        BookmarkItem("bm-gh", "GitHub", "https://github.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("bm-yt", "YouTube", "https://www.youtube.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("bm-wiki", "Wikipedia", "https://en.wikipedia.org", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("bm-mdn", "MDN Docs", "https://developer.mozilla.org", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("bm-hn", "Hacker News", "https://news.ycombinator.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("bm-fig", "Figma", "https://www.figma.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("bm-rl1", "Kotlin Multiplatform Guide", "https://kotlinlang.org", "Read Later", spaceId, isFavorite = false),
        BookmarkItem("bm-rl2", "Android Developers Blog", "https://android-developers.googleblog.com", "Read Later", spaceId, isFavorite = false),
    )

    fun demoWorkspaceBookmarks(spaceId: String): List<BookmarkItem> = listOf(
        BookmarkItem("demo-yt", "YouTube", "https://www.youtube.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("demo-gh", "GitHub", "https://github.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("demo-gm", "Gmail", "https://mail.google.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("demo-fg", "Figma", "https://www.figma.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("demo-rd", "Reddit", "https://www.reddit.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("demo-hn", "Hacker News", "https://news.ycombinator.com", "Favorites", spaceId, isFavorite = true),
        BookmarkItem("demo-rl1", "Arc Architecture Notes", "https://developer.mozilla.org", "Read Later", spaceId, isFavorite = false),
        BookmarkItem("demo-rl2", "Shader Grating Reference", "https://thebookofshaders.com", "Read Later", spaceId, isFavorite = false),
        BookmarkItem("demo-rt1", "Big Sur Coastline", "https://en.wikipedia.org/wiki/Big_Sur", "Road Trip", spaceId, isFavorite = false),
        BookmarkItem("demo-rt2", "Kyoto Coffee Map", "https://en.wikipedia.org/wiki/Kyoto", "Road Trip", spaceId, isFavorite = false),
        BookmarkItem("demo-rt3", "Alps Scenic Passes", "https://en.wikipedia.org/wiki/Swiss_Alps", "Road Trip", spaceId, isFavorite = false),
    )

    fun defaultBuiltInUserscripts(): List<UserscriptRule> = listOf(
        UserscriptRule(
            id = "ext-cookie-reject",
            name = "Cookie Banner Auto-Dismiss",
            description = "Automatically dismisses nagging GDPR / cookie consent overlays cleanly",
            matchPattern = "*",
            cssCode = "#onetrust-banner-sdk, #CybotCookiebotDialog, .fc-consent-root, .cc-window { display: none !important; }",
            jsCode = "(function(){ const sel='button[id*=\"reject\"],button[aria-label*=\"Reject\"],button[class*=\"decline\"]'; document.querySelectorAll(sel).forEach(b=>b.click()); })();",
            enabled = true,
            isBuiltIn = true,
        ),
        UserscriptRule(
            id = "ext-clean-scroll",
            name = "Mobile Layout & Anti-Nag Guard",
            description = "Unlocks scroll when signup modals freeze body overflow on mobile articles",
            matchPattern = "*",
            cssCode = "body.modal-open, html.is-locked { overflow: auto !important; position: static !important; }",
            jsCode = "(function(){ try { if(document.body) { document.body.style.overflow='auto'; } } catch(_){} })();",
            enabled = true,
            isBuiltIn = true,
        ),
        UserscriptRule(
            id = "ext-yt-sponsor-clean",
            name = "YouTube Ad & Shelf Suppressor",
            description = "Mutes and auto-skips pre-roll ads and hides sponsored home shelves",
            matchPattern = "youtube.com",
            cssCode = "ytm-promoted-sparkles-web-renderer, ytm-companion-slot-renderer { display: none !important; }",
            enabled = true,
            isBuiltIn = true,
        ),
        UserscriptRule(
            id = "ext-serif-reader-hint",
            name = "High-Contrast Link Focus",
            description = "Sharpens link readability & focus rings for external developer docs",
            matchPattern = "developer.mozilla.org",
            cssCode = "article p { line-height: 1.68 !important; }",
            enabled = false,
            isBuiltIn = true,
        ),
    )
}
