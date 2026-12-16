# System MCP Server & Remote Debugging Guide

Brexzen Search v1.0.49 embeds a **Model Context Protocol (`2024-11-05`) System Server** and **Remote Debugging Server** across **Windows**, **Linux**, and **Android** so AI coding assistants (Antigravity, Claude Desktop, Cursor, VS Code, or custom scripts) and developer tools can inspect tabs, run JavaScript, automate pages, read documents, query system telemetry, and attach remote DevTools.

---

## 1. System MCP Server Capabilities

### Desktop Transports (Windows & Linux)
- **Streamable HTTP:** `POST http://127.0.0.1:<port>/mcp` (default port `9229`)
- **SSE Companion:** `GET http://127.0.0.1:<port>/sse` + `POST /message`
- **Health & Discovery:** `GET http://127.0.0.1:<port>/health` & `/json`
- **Stdio Bridge (`--mcp-stdio`):** Launch `BrexzenSearch.exe --mcp-stdio`, `BrexzenSearchLite.exe --mcp-stdio`, or `brexzen-search --mcp-stdio`. Proxies automatically to a running desktop instance if active, or executes standalone system/document/debug tools directly when headless.

### Security Model
- Loopback-only binding (`127.0.0.1`).
- Non-loopback `Origin` headers rejected with `403 Forbidden` (blocks browser DNS-rebinding/CSRF attacks).
- Optional Bearer Authentication (`Authorization: Bearer <token>`) with 32-char cryptographic random token and constant-time validation.
- Private Spaces / Private tabs are excluded from MCP listing, navigation, JS execution, and snapshots.
- `browser_read_page` runs `PromptInjectionDetector` on extracted web text and surfaces injection warnings cleanly.

### Desktop & Android MCP Tool Reference

| Tool | Desktop | Android | Purpose |
|---|---|---|---|
| `browser_list_tabs` | Yes | Yes | List non-private workspaces, active tab ID, titles, URLs |
| `browser_open_tab` | Yes | Yes | Open URL in active/specific Space |
| `browser_navigate` | Yes | Yes | Navigate active or target tab |
| `browser_close_tab` | Yes | Yes | Close target tab |
| `browser_read_page` | Yes | Yes | Extract title, URL, readable text & prompt-injection flags |
| `browser_execute_js` | Yes | Yes | Evaluate JavaScript in a live tab and return JSON |
| `browser_click` / `browser_type` | Yes | — | Interactive CSS selector click and typing |
| `browser_wait_for` | Yes | — | Poll selector or text presence with timeout |
| `browser_navigate_action` | Yes | — | Back, Forward, Reload, Bypass-Cache Reload |
| `browser_find_in_page` | Yes | — | Search & highlight inside live page |
| `browser_shield_stats` | Yes | Yes | Read Ad Shield, HTTPS-First, and tracker removal telemetry |
| `browser_read_document` | Yes | — | Parse local PDF/DOCX/XLSX/CSV/MD/RTF/PPTX/EPUB & evaluate Excel formulas |
| `browser_search_bookmarks_history` | Yes | — | Search bookmarks and browsing history |
| `browser_get_debug_info` | Yes | Yes | Inspect engine, active DevTools/CDP URL, MCP endpoints & ADB commands |
| `system_get_environment` | Yes | Yes | Report OS/SDK, CPU cores, paths, battery status & default browser state |

---

## 2. Client Setup Snippets

### Antigravity / Claude Desktop / Cursor (`Stdio` on Windows & Linux)
```json
{
  "mcpServers": {
    "brexzen-search": {
      "command": "BrexzenSearch",
      "args": ["--mcp-stdio"]
    }
  }
}
```
*(In Settings -> **Developer & MCP**, click **Copy Stdio Config** to pre-fill your exact executable path.)*

### Streamable HTTP (Desktop or Android via ADB)
```json
{
  "mcpServers": {
    "brexzen-search": {
      "url": "http://127.0.0.1:9229/mcp"
    }
  }
}
```
*(If Bearer Auth is enabled, add `"headers": { "Authorization": "Bearer <token>" }` — generated automatically by **Copy HTTP Config**.)*

### Connecting to Brexzen Search Android over USB / ADB
1. Open **Manage -> Settings, AI & Member ID -> System MCP Server & Remote Debugging**.
2. Toggle **Local System MCP Server** ON (and optionally **WebView Remote Debugging**).
3. Forward local ports over ADB from your PC/Mac/Linux host:
   ```bash
   adb forward tcp:9229 tcp:9229
   adb forward tcp:9222 localabstract:webview_devtools_remote_<PID>
   ```
   *(Tap **Copy ADB Cmd** in the Android app to copy the exact PID-matched command.)*

---

## 3. Remote Debugging Engines

| Platform / Edition | Engine Flag / Env | Discovery Endpoint |
|---|---|---|
| **Windows Standalone** (`BrexzenSearch.exe`) | Settings toggle or `--remote-debugging-port=9222` | `http://127.0.0.1:9222/json/list` & Chrome DevTools `ws://` |
| **Windows Lite** (`BrexzenSearchLite.exe`) | Settings toggle (`--remote-debugging-port=9222 --remote-allow-origins=*`) | `http://127.0.0.1:9222/json/list` (Microsoft Edge CDP) |
| **Linux Desktop** (`BrexzenSearchLinux`) | Settings toggle -> `WEBKIT_INSPECTOR_HTTP_SERVER=127.0.0.1:9222` | `http://127.0.0.1:9222` (WebKitGTK Remote Inspector) |
| **Android** (`BrexzenSearch-Android.apk`) | Live toggle (`WebView.setWebContentsDebuggingEnabled`) | `chrome://inspect/#devices` & `localabstract:webview_devtools_remote_<pid>` |
