<div align="center">

<img src="assets/icons/Search_256.png" width="92" height="92" alt="Brexzen Search Liquid Glass Logo" />

# Brexzen Search

**Fast, spatial Windows & Android browser powered by Rust, Chromium / WebView2, React, and Jetpack Compose.**

<p>
  <a href="https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.43"><img src="https://img.shields.io/badge/Release-v1.0.43-6366f1?style=flat-square&logo=github" alt="Release v1.0.43" /></a>
  <a href="https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.43"><img src="https://img.shields.io/badge/Windows_Lite-4.64_MB_Setup-22c55e?style=flat-square&logo=windows11&logoColor=white" alt="Windows Lite 4.64 MB" /></a>
  <a href="https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.43"><img src="https://img.shields.io/badge/Windows_Chromium-128.59_MB_Setup-3b82f6?style=flat-square" alt="Windows CEF 128.59 MB" /></a>
  <a href="https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.43"><img src="https://img.shields.io/badge/Android_APK-2.23_MB-3ddc84?style=flat-square&logo=android&logoColor=white" alt="Android APK 2.23 MB" /></a>
  <img src="https://img.shields.io/badge/Stack-Rust_%2B_React_%2B_Compose-18181b?style=flat-square" alt="Rust + React + Jetpack Compose" />
</p>

<p>
  <a href="#download">Download</a> ·
  <a href="#visual-tour">Visual Tour</a> ·
  <a href="#features">Features</a> ·
  <a href="#whats-new-in-v1043">What's New</a> ·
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

All verified installers, portable archives, Android APK builds, and SHA-256 checksums are published on the [**Brexzen Search v1.0.43 Release**](https://github.com/BrextherFx/brexzen-search/releases/tag/v1.0.43) page.

| Edition | Platform & Engine | Installer / APK | Portable ZIP | Best For |
| :--- | :--- | :--- | :--- | :--- |
| **Brexzen Search Lite** | Windows 10/11 x64 · System Edge WebView2 | `BrexzenSearchLiteSetup-1.0.43-win-x64.exe` (**4.64 MB**) | `BrexzenSearchLite-1.0.43-win-x64-portable.zip` (**2.62 MB**) | Ultra-fast lightweight desktop install (`5.42 MB` exe) |
| **Brexzen Search Standalone** | Windows 10/11 x64 · Bundled Chromium (CEF) | `BrexzenSearchSetup-1.0.43-win-x64.exe` (**128.59 MB**) | `BrexzenSearch-1.0.43-win-x64-portable.zip` (**176.10 MB**) | Isolated, sandboxed Chromium with zero runtime dependencies |
| **Brexzen Search Android** | Android 8.0+ (API 26–35) · Compose + WebView | `BrexzenSearch-Android-1.0.43.apk` (**2.23 MB**) | — | Mobile browsing, Ad Shield & in-app GitHub auto-updates |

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
      <img src="docs/screenshots/color-dial.png" alt="OKLab Space Color & Theme Dial" width="100%" /><br />
      <strong>Perceptual OKLab 0–11 Rotary Color Dial</strong><br />
      <sub>Right-anchored frosted tint dial, 8 paired swatches, Auto/Dark/Light look &amp; glass controls.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/decks-studio.png" alt="Brexzen Search Decks Studio" width="100%" /><br />
      <strong>Decks Studio &amp; Encrypted AI Sidecar</strong><br />
      <sub>Synthesize active workspace tabs into editable slide decks alongside local or cloud AI.</sub>
    </td>
  </tr>
</table>

---

## What's New in v1.0.43

- **Brexzen Search Rebrand & Studio Liquid Glass 3D Logo:** Rebranded across Windows Standalone, Windows Lite, and Android as **Brexzen Search**, anchored by a sculpted Liquid Glass 3D app icon (`assets/icons/Search_256.png`, `Search.ico`, Android adaptive launcher mipmaps) combining a deep velvet purple-obsidian tile, translucent aqua-sapphire glass pebble, and pearlescent silver calligraphic `B`.
- **Native Windows Logo Embedding (`build.rs`, `win32/mod.rs`, `BrexzenSearchSetup.iss`):** Fixed missing `.rc` icon compilation (`winres.h` removal + strict `rc.exe` check) and added direct PE `RT_GROUP_ICON #1` injection into `BrexzenSearch.exe`, `BrexzenSearch.dll`, and `BrexzenSearchLite.exe` alongside `LoadImageW` (`ICON_BIG`/`ICON_SMALL`) + `WM_SETICON` runtime binding so Desktop shortcuts, File Explorer, Taskbar, and window frames always display the Brexzen logo.
- **Minimize → Restore Compositor Fix (`win32/mod.rs`, `brex_chromium/src/host.rs`, `cef_host.rs`, `webview_lite.rs`):** Fixed blank/blurred DWM surfaces after minimizing and restoring on both Standalone CEF and Windows Lite by tracking `WindowEvent::Minimized` / `WindowEvent::Restored` and `WM_ACTIVATE`, unhiding child browser compositors, nudging bounds + `NotifyParentWindowPositionChanged()`, calling `was_resized()`, and forcing child tree redraw (`force_redraw_tree`).
- **Full Windows Reader Mode (`reader.js`, `commands.rs`, `TopBar.tsx`, `Sidebar.tsx`):** Added an isolated Shadow DOM Reader Mode overlay on Windows matching mobile parity — structured article extraction, floating toolbar (`A-`/`A+` font size `14–28px`, **Sepia** / **Paper** / **Night** themes, **Serif** / **Sans** fonts, persistent preferences), `Escape`/navigation reset, keyboard shortcuts (`Ctrl+Shift+E`, `Ctrl+Alt+R`), and a dedicated address-bar toggle button.
- **Clean Minimal Sidebar Tab Groups (`Sidebar.tsx`, `shell.css`, `messages.rs`):** Replaced noisy count badges/dots with clean translucent `.group-card` folders (`Group 1 ⌄`), auto-numbered creation, inline double-click renaming, hover-only `+` new-tab / `×` ungroup actions, and recursive nested group cleanup without losing tabs.
- **Styled Dark & Light HiDPI Installers (`BrexzenSearchSetup.iss`, `BrexzenSearchLiteSetup.iss`):** Custom `100%` + `200%` HiDPI frosted-glass wizard banners adapting automatically to Windows Dark and Light modes.
- **BugHunter Security & Stability Hardening:** UTF-8 char-safe hover URL truncation, origin-verified WebView2 shell IPC messages, HTTPS-only autofill & trusted GitHub release host verification (`crates/brex_services` + Android `AppUpdateManager.kt`), bounded 64 KB named-pipe reads, AI API-key log redaction, and hardened Android WebView file/content scheme isolation (`android:allowBackup="false"`).

<details>
<summary><strong>Previous Releases: v1.0.42, v1.0.41, v1.0.40 &amp; v1.0.39 Changelogs</strong></summary>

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

Brexzen Search pairs a ~4.6 MB **Windows Lite** WebView2 target with Rust LTO symbol stripping, single-locale CEF staging, React code-splitting (`app.js`: `308.96 KB` / `94.67 KB` gzip), and Android R8 shrinking:

| Artifact (`v1.0.43`) | Unpacked / Binary Size | Installer / Package Size |
| :--- | ---: | ---: |
| **Windows Lite (`BrexzenSearchLite`)** | **5.42 MB** (`5,680,128` B) `.exe` | **4.64 MB** Setup / **2.62 MB** ZIP |
| **Windows Standalone CEF (`BrexzenSearch`)** | **4.05 MB** `.exe` + **6.00 MB** `.dll` | **128.59 MB** Setup / **176.10 MB** ZIP |
| **Android Release APK (`BrexzenSearch-Android`)** | **2.23 MB** (`2,334,362` B) signed APK | — |

---

## Build from Source

### Windows 10/11 x64 — Lite Edition (WebView2, ~4.6 MB)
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

---

## Documentation

- [Architecture Overview](docs/ARCHITECTURE.md)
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
