<div align="center">

<img src="assets/icons/Search_256.png" width="92" height="92" alt="Brexzen Search Obsidian Silver Logo" />

# Brexzen Search

**Fast, spatial Windows, Linux & Android browser powered by Rust, Chromium / WebView2 / WebKitGTK, React, and Jetpack Compose — with built-in MCP Server & Remote Debugging.**

<p>
  <a href="https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.52"><img src="https://img.shields.io/badge/Release-v1.0.52-3b74e8?style=flat-square&logo=github" alt="Release v1.0.52" /></a>
  <a href="https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.52"><img src="https://img.shields.io/badge/Windows_Lite-6.11_MB_Setup-22c55e?style=flat-square&logo=windows11&logoColor=white" alt="Windows Lite 6.11 MB" /></a>
  <a href="https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.52"><img src="https://img.shields.io/badge/Windows_Chromium-129.85_MB_Setup-3b82f6?style=flat-square" alt="Windows CEF 129.85 MB" /></a>
  <a href="https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.52"><img src="https://img.shields.io/badge/Linux-GTK3_%2B_WebKitGTK-fcc624?style=flat-square&logo=linux&logoColor=black" alt="Linux GTK3 + WebKitGTK" /></a>
  <a href="https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.52"><img src="https://img.shields.io/badge/Android_APK-3.51_MB-3ddc84?style=flat-square&logo=android&logoColor=white" alt="Android APK 3.51 MB" /></a>
  <img src="https://img.shields.io/badge/Stack-Rust_%2B_React_%2B_Compose-18181b?style=flat-square" alt="Rust + React + Jetpack Compose" />
</p>

<p>
  <a href="#download">Download</a> ·
  <a href="#visual-tour">Visual Tour</a> ·
  <a href="#features">Features</a> ·
  <a href="#whats-new-in-v1052">What's New</a> ·
  <a href="#size--performance-engineering">Size Optimization</a> ·
  <a href="#build-from-source">Build from Source</a>
</p>

<!-- Adaptive Hero Screenshot: automatically swaps between Dark and Light GitHub themes -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/hero-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/hero-light.png">
  <img alt="Brexzen Search Orbital Home & Inline Autotype" src="docs/screenshots/hero-dark.png" width="100%">
</picture>

<sub><i>Orbital home canvas with the Liquid Glass 3D mark and live inline Tab-autotype (adapts automatically between Dark <b>Eclipse Noir</b> and Light <b>Zenith Ivory</b> to match your GitHub theme).</i></sub>

</div>

---

## Download

All verified installers, portable archives, Android APK builds, and SHA-256 checksums are published on the [**Brexzen Search v1.0.52 Release**](https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.52) page.

| Edition | Platform & Engine | Installer / APK | Portable ZIP | Best For |
| :--- | :--- | :--- | :--- | :--- |
| **Brexzen Search Lite** | Windows 10/11 x64 · System Edge WebView2 | `BrexzenSearchLiteSetup-1.0.52-win-x64.exe` (**6.11 MB**) | `BrexzenSearchLite-1.0.52-win-x64-portable.zip` (**5.01 MB**) | Fast lightweight install + Cloud Sync (`11.20 MB` exe) |
| **Brexzen Search Standalone** | Windows 10/11 x64 · Bundled Chromium (CEF) | `BrexzenSearchSetup-1.0.52-win-x64.exe` (**129.85 MB**) | `BrexzenSearch-1.0.52-win-x64-portable.zip` (**178.23 MB**) | Isolated Chromium with zero runtime dependencies |
| **Brexzen Search Linux** | Linux x86\_64 / ARM64 · GTK3 + WebKit2GTK (`4.1` / `4.0`) | Build `.deb` / `.AppImage` via [`scripts/build-linux.sh`](scripts/build-linux.sh) | Portable `.tar.gz` via [`scripts/build-linux.sh`](scripts/build-linux.sh) | Native X11/Wayland Linux desktop with auto Cloud Sync & MCP |
| **Brexzen Search Android** | Android 8.0+ (API 26–35) · Compose + WebView | `BrexzenSearch-Android-1.0.52.apk` (**3.51 MB**) | — | Quiet Graphite mobile UI, Shield, Docs, Excel, Cloud Profile Sync |

---

## Visual Tour

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/split-view.png" alt="Brexzen Search Split View & Sidebar Groups" width="100%" /><br />
      <strong>Spatial Workspaces, Clean Groups &amp; Split View</strong><br />
      <sub>Resizable side-by-side panes, clean expandable <code>Group 1</code> cards, 4-column Favorites &amp; live autotype.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/member-id.png" alt="Brexzen Search Setup Guide & 3D Editorial Member ID Card" width="100%" /><br />
      <strong>4-Step Setup &amp; 3D Editorial Member ID Card</strong><br />
      <sub>Flippable passport card with live tilt glare, Obsidian/Cobalt/Editorial finishes &amp; PNG share.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/excel-studio.png" alt="Brexzen Search Excel Formula Engine & Document Studio" width="100%" /><br />
      <strong>Excel Formula Engine &amp; Document Studio</strong><br />
      <sub>Live <code>fx</code> evaluator, uncached formula calculation, 80+ documented functions, column quick-stats &amp; PDF/Word/Slides reading.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/decks-studio.png" alt="Brexzen Search Decks Studio" width="100%" /><br />
      <strong>Decks Studio &amp; Component UI</strong><br />
      <sub>Synthesize active workspace tabs into editable slide decks on calm Graphite/Ink surfaces with tabular numerals.</sub>
    </td>
  </tr>
</table>

---

## What's New in v1.0.52

- **Chromium CEF FedCM `0xc0000005` Crash Fix & Recovery Logging (`app.rs`, `client.rs`, `cef_host.rs`):** Root-caused the `v1.0.51` `libcef.dll+0x440bb0` crash dumps via binary disassembly to Alloy-mode `FedCmAccountSelectionViewDesktop` invoking a null `BrowserView` virtual slot (`+0xe0`) on login pages. Disabled `FedCm` / `FedCm*` features at Chromium startup and wired `on_render_process_terminated` (`EngineEvent::RendererCrashed`) to recover cleanly and log diagnostics to `%LOCALAPPDATA%\BrexSearch\crash_recovery.log`.
- **Upgraded Shield Adblocker & YouTube Ad Guard (`security/mod.rs`, `youtube_ads.js`, `SecondaryModals.tsx`):** Expanded ad-domain & third-party ad-path rules (blocking Google/YouTube ad slots while keeping clean `googlevideo.com` video streams intact), upgraded `youtube_ads.js` with `MutationObserver` skip-button automation, speed-skip + mute handling, and adblock-wall dismissal, and added live blocked counters & global/YouTube controls in the Shield modal.
- **Built-In Media Downloader (`media_sniffer.js`, `messages.rs`, `CaptureMediaModals.tsx`, `TopBar.tsx`):** Automatically sniffs `<video>`, `<audio>`, `<source>`, OpenGraph media metadata, and high-res images on live webpages, lets users paste direct media URLs or scan from the topbar Media badge, streams files asynchronously with `Referer` + progress tracking to the Downloads folder, and supports immediate cancellation & context-menu **"Download Media with Brexzen"**.
- **Screenshot Studio (`snap.js`, `host.rs`, `webview_lite.rs`, `CaptureMediaModals.tsx`, `system/mod.rs`):** Added `Ctrl+Shift+X` + TopBar Camera Studio supporting **Visible Page**, interactive **Select Area** crosshair drag capture, and **Full Page** (`captureBeyondViewport`) lossless PNG captures across both CEF and WebView2 Lite — complete with freehand draw/rectangle annotation, interactive crop, native Windows `CF_DIB`+`PNG` clipboard copy, and **Save PNG…** dialog.
- **Search Bar `Ctrl+A`, Copy/Paste & Context Menu Fixes (`client.rs`, `webview_lite.rs`, `tokens.css`, `tabs.rs`, `commands.rs`, `TopBar.tsx`):** Removed `Ctrl+A` interception in `BrexKeyboardHandler`, enabled right-click Undo/Redo/Cut/Copy/Paste/Delete/Select All on editable inputs in both CEF and WebView2 Lite, added `user-select: text` rules for shell inputs, restored `HostCommand::FocusChrome` on New Tab / omnibox focus, and added right-click **Copy URL / Copy Clean Link / Paste & Go** on the address pill.
- **Live AWS + Cloudflare Cloud Sync Default (`crypto/mod.rs`, `CloudSyncEngine.kt`, `aws-backend/template.yaml`):** Pre-configured `https://sync.brexzen.site` across Windows, Linux, and Android builds so cloud profile registration, OTP verification, and end-to-end sync work seamlessly out of the box.

<details>
<summary><strong>Previous Releases: v1.0.51, v1.0.50, v1.0.49, v1.0.48, v1.0.46, v1.0.45, v1.0.44, v1.0.43, v1.0.42, v1.0.41, v1.0.40 &amp; v1.0.39 Changelogs</strong></summary>

### v1.0.51 — Unified Cloud Profile Sync & Unslop Android Redesign

- **MCP Security & Protocol Hardening (`mcp.rs`, `McpHttpServer.kt`, `security/mod.rs`, `settings.rs`):** Defaulted `mcpRequireAuth = true` on both Desktop and Android, blocked unvalidated URL schemes (`javascript:` / `data:`) in `browser_navigate` / `browser_open_tab`, routed local `file://` documents automatically into Document Studio, enforced URI-parsed exact loopback `Origin` checks & `Content-Type: application/json`, added HTTP `Transfer-Encoding: chunked` decoding, `413` body limits, `400 -32600` empty-batch & `202` notification-batch compliance, and wired full `GET /sse` + `POST /message?sessionId=...` SSE event streaming across Desktop and Android.
- **Cross-Engine MCP Automation & Settings Parity (`page_hands.js`, `ai_page.js`, `cef_host.rs`, `webview_lite.rs`, `SettingsPage.tsx`):** Fixed `browser_type` (`"type"` / `"fill"` + `"value"` / `"text"` alias with native React value setters), `browser_read_page` `.text` unwrapping, Rust-polled `browser_wait_for`, CEF JS syntax error propagation (`isError: true`), WebView2 CDP `Runtime.evaluate` async `Promise` resolution, GUI `--mcp-port` CLI retention, live `Enter`-to-rebind MCP port edits, ARIA `role="switch"` toggles, and accurate `(WebView2)` engine labels in Lite.
- **Desktop UI, Excel & Installer Fixes (`StageSurface.tsx`, `Sidebar.tsx`, `WelcomeModal.tsx`, `excel_eval.rs`, `documents.rs`, `BrexzenSearchLiteSetup.iss`):** Wired `Wake Tab`, separated Favorite `unload_pinned_tab` vs Split pane `close_split_pane`, fixed Site Veil (`r.selector`), OS clipboard copy, profile-switch cleanup, `AppearanceLook::System` light/dark resolution, `IFERROR`/`IFNA` formula propagation + CSV `=` preservation, Lite installer `URLAssociations` (`http`/`https`) + `ShouldRelaunchAfterSilent` + `BrexzenSearchLiteHTML` ProgID isolation, and removed `mailto` hijacking.
- **Linux Safety & Storage Reliability (`linux_gtk/host.rs`, `linux_main.rs`, `brex_data`, `scripts/build-linux.sh`):** Fixed `CloseTabWebView` / `DiscardTabWebView` & `AgentWaitFor` reference-counting UAFs, `on_decide_policy` `GType` checks, `window.brexPage` tab registration, `sanitize_download_filename`, private-mode history/favicon isolation, separate `WEBKIT_INSPECTOR_HTTP_SERVER` / `WEBKIT_INSPECTOR_SERVER` ports, SQLite `busy_timeout(5000)` + WAL recovery, `.vault_key` `.bak` backups, and `-p brex_app` tests in `build-linux.sh`.
- **Android Stability, Document Engine & Release Signing (`WebViewHostManager.kt`, `BrowserViewModel.kt`, `DocumentEngine.kt`, `ExcelFormulaEngine.kt`, `build.gradle.kts`):** Configured proper release APK signing (`CN=Brexzen Search`), dropped `REQUEST_INSTALL_PACKAGES`, fixed background-tab evaluation, iframe redirect hijacks, `FileProvider` downloads, ZIP/PDF/Excel bounds & error propagation, and synced UI versions & contrast.

### v1.0.49 — System MCP Server, Remote Debugging & Linux Desktop Edition
- **Built-in System MCP Server (`mcp.rs`, `McpHttpServer.kt`, `SettingsPage.tsx`):** Added full Model Context Protocol (`2024-11-05`) servers on Windows, Linux, and Android so external AI tools (Antigravity, Claude Desktop, Cursor, VS Code) can connect via localhost Streamable HTTP/SSE (`http://127.0.0.1:9229/mcp`), Desktop `--mcp-stdio` proxy/standalone mode, or Android USB `adb forward tcp:9229 tcp:9229`. Includes 16 Desktop tools and 9 Android tools (`browser_list_tabs`, `browser_open_tab`, `browser_navigate`, `browser_close_tab`, `browser_read_page`, `browser_execute_js`, `browser_click`/`browser_type`/`browser_wait_for`, `browser_shield_stats`, `browser_read_document`, `browser_search_bookmarks_history`, `browser_get_debug_info`, `system_get_environment`), loopback Origin checking, and optional Bearer token rotation.
- **Cross-Platform Remote Debugging System (`lib.rs`, `webview_lite.rs`, `linux_main.rs`, `WebViewHostManager.kt`):** Unified live DevTools & remote debugging controls in Settings (`Developer & MCP` on Desktop and `System MCP & Remote Debugging` on Android) — enabling Chrome DevTools Protocol (`http://127.0.0.1:9222/json/list`) on Windows Standalone CEF & Windows Lite WebView2, `WEBKIT_INSPECTOR_HTTP_SERVER` on Linux WebKitGTK, and `WebView.setWebContentsDebuggingEnabled` (`chrome://inspect/#devices` + PID ADB socket) on Android.
- **Native Linux Desktop Edition (`linux_gtk/`, `linux_main.rs`, `brex_win` Unix adapters, `scripts/build-linux.sh`):** Added dynamic `dlopen` GTK3 + WebKit2GTK (`4.1` with `4.0` LTS fallback) host with embedded `brex://app` custom URI scheme, isolated normal/ephemeral Private `WebKitWebContext`s, `BRXV1` encrypted `.vault_key` secret storage, Unix domain sockets (`peer_cred()` PID + SHA-256 verification), XDG paths & `.desktop` browser registration, `/sys/class/power_supply` battery awareness, and `.tar.gz`/`.deb`/`.AppImage` packaging.

### v1.0.48 — Excel Formula Engine, Document Studio & Component UI Redesign

### v1.0.46 — Zero-Button Auto-Installing Windows Setup & Minimal In-App Onboarding
- Simplified Windows installers (`BrexzenSearchSetup`, `BrexzenSearchLiteSetup`) to zero-button auto-installing windows with automatic Desktop shortcut creation and refreshed `WelcomeModal.tsx`.

### v1.0.45 — Normal-User Execution, Multi-Monitor `SC_RESTORE` & Tab Hydration
- **Multi-Monitor `SC_RESTORE` & Borderless Client Frame Fix (`win32/mod.rs`, `brex_chromium/src/host.rs`, `webview_lite.rs`):** Fixed `WM_NCCALCSIZE` calling `MonitorFromWindow` instead of `MonitorFromRect(&proposed)` while restoring from a minimized `(-32000, -32000)` window rect, which previously mapped maximized client coordinates onto an adjacent monitor (`(-1920, 0)` on dual-monitor setups) and left restored windows transparent/unpainted until elevated; added `IsIconic` and `rcWork` intersection guards, `SC_RESTORE` `SWP_FRAMECHANGED` foreground sync, and live child HWND screen-origin checks across both Standalone Chromium and Windows Lite.
- **Minimized Window Save & Corrupted DB Self-Healing (`win32/mod.rs`, `bridge/mod.rs`):** Updated `get_window_rect_tuple()` to inspect `GetWindowPlacement` (`rcNormalPosition` + `WPF_RESTORETOMAXIMIZED`) when iconic so closing while minimized never saves `(-32000, -32000, 280x200)`, hardened `clamp_window_rect()` to re-center corrupted or detached rects onto the primary monitor work area, and added automatic startup repair for existing corrupted `windows_json` records in `brexsearch.db`.
- **Startup Active & Split-View Tab Hydration (`bridge/messages.rs`):** Updated `"ui_ready"` to automatically issue `EnsureTabLoaded` for the active tab and all active Split View sibling panes so restored workspaces load live web content immediately instead of empty dark rectangles.
- **Normal-User Chromium LPAC Sandbox & Installer ACL Hardening (`lib.rs`, `BrexzenSearchSetup.iss`, `BrexzenSearchLiteSetup.iss`):** Granted both `ALL APPLICATION PACKAGES` (`S-1-15-2-1`) and `ALL RESTRICTED APPLICATION PACKAGES` (`S-1-15-2-2` LPAC) across install directories and `%LOCALAPPDATA%\BrexSearch\CefData` so Chromium utility/network processes run reliably without requiring **Run as administrator**, alongside `SingleInstancePipe` retry forwarding on initialization races.

### v1.0.44 — Obsidian-Violet Brand Kit, Composer Stabilization & Polar Glass Installers
- Refined the obsidian-violet 3D silver `B` app icon, upgraded Inno Setup 6.7.3 installers to Polar Glass styling (`WizardImageStretch=yes`), replaced DWM Mica/Acrylic backdrops with `DWMSBT_NONE` under `WS_CLIPCHILDREN`, disabled Chromium native window occlusion throttling, and eliminated `BrexzenSearchLite` zombie exit processes.

### v1.0.43 — Brexzen Search Rebrand, Reader Mode & Clean Groups

- **Brexzen Search Rebrand & Studio Liquid Glass 3D Logo:** Rebranded across Windows Standalone, Windows Lite, and Android as **Brexzen Search**, anchored by a sculpted Liquid Glass 3D app icon (`assets/icons/Search_256.png`, `Search.ico`, Android adaptive launcher mipmaps) combining a deep velvet purple-obsidian tile, translucent aqua-sapphire glass pebble, and pearlescent silver calligraphic `B`.
- **Native Windows Logo Embedding (`build.rs`, `win32/mod.rs`, `BrexzenSearchSetup.iss`):** Fixed missing `.rc` icon compilation (`winres.h` removal + strict `rc.exe` check) and added direct PE `RT_GROUP_ICON #1` injection into `BrexzenSearch.exe`, `BrexzenSearch.dll`, and `BrexzenSearchLite.exe` alongside `LoadImageW` (`ICON_BIG`/`ICON_SMALL`) + `WM_SETICON` runtime binding so Desktop shortcuts, File Explorer, Taskbar, and window frames always display the Brexzen logo.
- **Minimize → Restore Compositor Fix (`win32/mod.rs`, `brex_chromium/src/host.rs`, `cef_host.rs`, `webview_lite.rs`):** Fixed blank/blurred DWM surfaces after minimizing and restoring on both Standalone CEF and Windows Lite by tracking `WindowEvent::Minimized` / `WindowEvent::Restored` and `WM_ACTIVATE`, unhiding child browser compositors, nudging bounds + `NotifyParentWindowPositionChanged()`, calling `was_resized()`, and forcing child tree redraw (`force_redraw_tree`).
- **Full Windows Reader Mode (`reader.js`, `commands.rs`, `TopBar.tsx`, `Sidebar.tsx`):** Added an isolated Shadow DOM Reader Mode overlay on Windows matching mobile parity — structured article extraction, floating toolbar (`A-`/`A+` font size `14–28px`, **Sepia** / **Paper** / **Night** themes, **Serif** / **Sans** fonts, persistent preferences), `Escape`/navigation reset, keyboard shortcuts (`Ctrl+Shift+E`, `Ctrl+Alt+R`), and a dedicated address-bar toggle button.
- **Clean Minimal Sidebar Tab Groups (`Sidebar.tsx`, `shell.css`, `messages.rs`):** Replaced noisy count badges/dots with clean translucent `.group-card` folders (`Group 1 ⌄`), auto-numbered creation, inline double-click renaming, hover-only `+` new-tab / `×` ungroup actions, and recursive nested group cleanup without losing tabs.
- **Styled Dark & Light HiDPI Installers (`BrexzenSearchSetup.iss`, `BrexzenSearchLiteSetup.iss`):** Custom `100%` + `200%` HiDPI frosted-glass wizard banners adapting automatically to Windows Dark and Light modes.
- **BugHunter Security & Stability Hardening:** UTF-8 char-safe hover URL truncation, origin-verified WebView2 shell IPC messages, HTTPS-only autofill & trusted GitHub release host verification (`crates/brex_services` + Android `AppUpdateManager.kt`), bounded 64 KB named-pipe reads, AI API-key log redaction, and hardened Android WebView file/content scheme isolation (`android:allowBackup="false"`).

### v1.0.42 — Windows Lite Edition, Slimmer Builds & Modular Engine
- Introduced **Brexzen Search Lite** powered by Windows Edge WebView2 (`BrexzenSearchLite.exe`), slimmed CEF staging (`en-US.pak` + `lzma2/ultra64` + LTO symbol stripping), refactored the bridge into 8 focused modules, added React `React.lazy()` code splitting, and shrank Android R8 resources.

### v1.0.41 — Favorites Management, Gesture Mobile UI & Android Updater
- Added hover `×` Favorites removal, `unload_pinned_tab`, bottom gesture pill + vertical Tab Sheet on Android, and SHA-256 verified GitHub in-app updates.

### v1.0.40 — shadcn/Aceternity UI, Editorial Member ID & Split View Stability
- Zinc neutral surfaces, Editorial Poster 3D Member ID cards on Windows and Android with PNG sharing, and safe Alloy Split View child-HWND closure.

### v1.0.39 — Native Android Launch & Contrast Fixes
- Shipped the 9-module Jetpack Compose Management Hub (`ShieldEngine`, Keystore `VaultStorage`, Userscripts, Passwords, Downloads, Backup) and Edge-to-Edge system bar sync.

</details>

---

## Features

| Capability | Windows (`BrexzenSearch` & `BrexzenSearchLite`) | Android (`com.brexther.brexsearch`) |
| :--- | :--- | :--- |
| **Workspaces, Groups & Split View** | OKLab-tinted Spaces, 4-col Favorites grid, clean `.group-card` Tab Groups (double-click rename, `+` tab, `×` ungroup), `Read Later`, 2–4 pane resizable Split View | Bottom 48dp gesture pill (tap Omnibox, swipe L/R tabs, swipe up Tab Sheet, long-press actions) + tablet 6-col Favorites grid |
| **Reader Mode & Privacy Shield** | Shadow DOM Reader Mode (`Sepia`/`Paper`/`Night`, `Serif`/`Sans`, `A-`/`A+`), tracker blocking, click-tracker stripping (`fbclid`, `gclid`, `ttclid`), HTTPS-First upgrades | Built-in Reader Mode dialog (`Sepia`/`Dark`, `A-`/`A+`), native `shouldInterceptRequest` ad/tracker/cryptominer filter & YouTube guard |
| **Appearance & Wallpapers** | Generative **Orbital Wallpapers** (`Eclipse Noir`, `Zenith Ivory`, `Terracotta Orbit`, `Lunar Slate`), Dusk darkening & frosted glass | Shared Orbital Canvas wallpapers, adaptive Dark/Light system bars & centered tablet/landscape layout |
| **Member ID & Setup** | 4-step onboarding + interactive 3D tilt/flip Editorial Member ID with clipboard PNG copy & `1080×1600` download | Matching 4-step Setup Guide + AGSL `RuntimeShader` 3D tilt/flip Member ID with native Android `FileProvider` PNG sharing |
| **AI, Vault & Utilities** | Offline page summarizer + Windows DPAPI-encrypted keys (Gemini, OpenAI, Anthropic, OpenRouter, Ollama), SQLite vault, Decks Studio | Offline summarizer + Android Keystore `EncryptedSharedPreferences`, optional Biometric lock, 9-module Management Hub & in-app updater |

---

## Size & Performance Engineering

Brexzen Search pairs a **6.11 MB Windows Lite** WebView2 setup with Rust LTO symbol stripping, single-locale CEF staging, React code-splitting (`app.js`: `322.69 KB` / `98.35 KB` gzip), and Android R8 shrinking:

| Artifact (`v1.0.52`) | Unpacked / Binary Size | Installer / Package Size |
| :--- | ---: | ---: |
| **Windows Lite (`BrexzenSearchLite`)** | **11.20 MB** (`11,739,136` B) `.exe` | **6.11 MB** Setup / **5.01 MB** ZIP |
| **Windows Standalone CEF (`BrexzenSearch`)** | **4.02 MB** `.exe` + **11.09 MB** `.dll` | **129.85 MB** Setup / **178.23 MB** ZIP |
| **Android Release APK (`BrexzenSearch-Android`)** | **3.51 MB** (`3,677,995` B) signed APK | — |

---

## Build from Source

### Windows 10/11 x64 — Lite Edition (WebView2, ~4.80 MB Setup)
Prerequisites: Rust (`rustc`), MSVC Build Tools / Windows SDK (`rc.exe`), Node.js & npm, and Inno Setup 6 (`ISCC.exe` for installer packaging).

```powershell
git clone https://github.com/BrextherFx/brexzen-search.git
cd brexzen-search
.\scripts\build-lite.ps1
```

### Windows 10/11 x64 — Standalone Chromium (CEF)
```powershell
.\scripts\fetch-cef.ps1
.\scripts\build-release.ps1
```

### Android (API 26+ / Target SDK 35)
Prerequisites: JDK 21 and Android SDK (`platforms;android-35`, `build-tools;35.0.0`).

```powershell
cd android
.\gradlew.bat testDebugUnitTest assembleDebug assembleRelease --no-daemon
```

APKs output to `android\app\build\outputs\apk\debug\app-debug.apk` and `android\app\build\outputs\apk\release\app-release.apk`.

### Linux Desktop (`BrexzenSearchLinux` — GTK3 + WebKitGTK)
Prerequisites: Rust (`rustc`), Node.js & npm, `pkg-config`, OpenSSL dev headers (`libssl-dev`), and GTK3 / WebKit2GTK runtime libraries (`libgtk-3-0`, `libwebkit2gtk-4.1-0` or `4.0-37`). No compile-time WebKit `-dev` headers are required.

```bash
chmod +x scripts/build-linux.sh
./scripts/build-linux.sh
```

See [docs/LINUX.md](docs/LINUX.md) for distro setup, packaging (`.deb`, `.tar.gz`, `.AppImage`), and troubleshooting.

---

## Documentation

- [Architecture Overview](docs/ARCHITECTURE.md)
- [System MCP & Remote Debugging](docs/MCP_AND_DEBUGGING.md)
- [Linux Desktop Guide (GTK3 + WebKitGTK)](docs/LINUX.md)
- [Chromium / CEF Integration](docs/CHROMIUM_INTEGRATION.md)
- [React & TypeScript Frontend](docs/FRONTEND.md)
- [Rust & Win32 Backend](docs/BACKEND.md)
- [Security & Isolation Model](docs/SECURITY.md)
- [SQLite Schema & Migrations](docs/DATABASE.md)
- [Build & Installer Guide](docs/BUILD.md)
- [Testing & Verification](docs/TESTING.md)
- [Feature Inventory](docs/FEATURES.md)
- [Architecture Audit](docs/ARCHITECTURE_AUDIT.md)
- [Roadmap](docs/ROADMAP.md)
