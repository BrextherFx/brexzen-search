# Brexzen Search for Linux (`BrexzenSearchLinux`)

Brexzen Search ships a native Linux edition compiled directly from the shared Rust + React codebase, using **GTK3** and dynamic **WebKit2GTK** (`4.1` with automatic `4.0` LTS fallback).

## Architecture Overview

| Layer | Implementation |
|---|---|
| Shell UI | Embedded Vite + React + TypeScript app served via custom `brex://app` URI scheme (`frontend/dist`) |
| Web Engine | Dynamic `libwebkit2gtk-4.1.so.0` (fallback `libwebkit2gtk-4.0.so.37`) with isolated `WebKitUserContentManager` per tab and ephemeral `WebKitWebContext` for Private Spaces |
| Storage & Vault | SQLite + authenticated `BRXV1` SHA-256 CTR/MAC encrypted vault stored under `$XDG_DATA_HOME/BrexSearch` (`~/.local/share/BrexSearch`) with `0600` `.vault_key` |
| Desktop Integration | XDG BaseDirs (`$XDG_DATA_HOME`, `$XDG_DOWNLOAD_DIR`, `$XDG_RUNTIME_DIR`), `.desktop` default-browser handler (`xdg-settings` / `xdg-mime`), `/sys/class/power_supply` battery detection, `fprintd` biometric check, and Chrome/Chromium/Edge/Brave/Firefox profile importer |
| Local IPC & Coding Agents | Unix domain sockets in `$XDG_RUNTIME_DIR` (`0600` permissions) with `peer_cred()` PID resolution via `/proc/<pid>/exe` + SHA-256 ELF verification |
| Documents & Excel Engine | Pure Rust PDF text/metadata viewer, Word `.docx` parser, Markdown renderer, and 80+ function Excel spreadsheet engine |

---

## System Prerequisites

Because `linux_gtk` loads GTK3 & WebKit2GTK dynamically via `dlopen`, **zero `-dev` WebKit/GTK packages are needed at compile time** — you only need OpenSSL headers (`pkg-config` + `libssl-dev`) for HTTPS networking, Node.js for the frontend bundle, and standard GTK/WebKit runtime libraries to launch the browser.

### Debian / Ubuntu (22.04, 24.04+)

```bash
sudo apt update
sudo apt install -y \
  build-essential pkg-config libssl-dev \
  libgtk-3-0 libwebkit2gtk-4.1-0 libgdk-pixbuf-2.0-0 \
  xdg-utils
```
*(On older Debian 11 / Ubuntu 20.04, substitute `libwebkit2gtk-4.0-37` for `libwebkit2gtk-4.1-0`.)*

### Fedora / RHEL

```bash
sudo dnf install -y gcc gcc-c++ make pkgconf-pkg-config openssl-devel \
  gtk3 webkit2gtk4.1 gdk-pixbuf2 xdg-utils
```

### Arch Linux

```bash
sudo pacman -S --needed base-devel pkgconf openssl gtk3 webkit2gtk-4.1 gdk-pixbuf2 xdg-utils
```

---

## Building & Running on Linux

```bash
git clone https://github.com/BrextherFx/brexzen-search.git
cd brexzen-search

# 1. Build frontend & run full Linux packaging + tests:
chmod +x scripts/build-linux.sh
./scripts/build-linux.sh

# Or build & launch directly:
cd frontend && npm ci && npm run build && cd ..
cargo run --manifest-path Cargo.toml -p brex_app --bin BrexzenSearchLinux --no-default-features --features linux-gtk
```

### GUI Smoke Check (on X11 / Wayland desktop session)

```bash
./scripts/build-linux.sh --smoke
# Or manually:
./target/release/BrexzenSearchLinux --smoke-data-dir=/tmp/brex-smoke --smoke-timeout-ms=4000
```

### Installing Packaged Output

- **Debian / Ubuntu `.deb`:**
  ```bash
  sudo apt install ./dist/BrexzenSearch-*.deb
  ```
- **Portable `.tar.gz` (any distro):**
  ```bash
  tar -xzf dist/BrexzenSearch-*.tar.gz
  cd brexzen-search-*
  ./install-user.sh
  ```

---

## Keyboard Shortcuts (Linux)

| Shortcut | Action |
|---|---|
| `Ctrl+T` / `Ctrl+W` | New Tab / Close Active Tab |
| `Ctrl+Shift+T` / `Ctrl+Shift+N` | Reopen Closed Tab / New Private Tab |
| `Ctrl+L` / `Ctrl+K` | Focus Command Omnibox / Quick Switcher |
| `Ctrl+S` / `Ctrl+Alt+N` | Toggle Sidebar / Toggle Split View |
| `Ctrl+F` / `Ctrl+M` | Find in Page / Mute Tab |
| `Ctrl+Shift+E` / `Ctrl+Shift+D` | Toggle Reader Mode / Dusk Dark Mode |
| `Ctrl+Shift+A` | Toggle AI Assistant Sidecar |
| `Ctrl+1..8` | Switch Workspace |
| `F11` / `F12` | Fullscreen / WebKit Inspector DevTools |
| `Alt+Left` / `Alt+Right` | Navigate Back / Forward |
