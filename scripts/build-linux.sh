#!/usr/bin/env bash
set -euo pipefail

# Brexzen Search Linux build & packaging script
# Builds:
#   1. Vite + React frontend bundle (frontend/dist)
#   2. Rust core/data/services/ipc/win workspace tests
#   3. BrexzenSearchLinux native GTK3 + WebKitGTK release binary
#   4. Portable .tar.gz, Debian .deb (when dpkg-deb is installed), and .AppImage (when appimagetool is present)

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT_DIR/Cargo.toml" | head -n 1)"
ARCH="$(uname -m)"

case "$ARCH" in
  x86_64)  DEB_ARCH="amd64"; PKG_ARCH="linux-x64" ;;
  aarch64) DEB_ARCH="arm64"; PKG_ARCH="linux-arm64" ;;
  *)       DEB_ARCH="$ARCH"; PKG_ARCH="linux-$ARCH" ;;
esac

SKIP_TESTS=0
RUN_SMOKE=0
for arg in "$@"; do
  case "$arg" in
    --skip-tests) SKIP_TESTS=1 ;;
    --smoke) RUN_SMOKE=1 ;;
    *) echo "Unknown flag: $arg"; exit 2 ;;
  esac
done

echo "==> [1/5] Checking Linux toolchain & runtime dependencies..."
for cmd in cargo rustc npm; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Error: required tool '$cmd' not found in PATH." >&2
    exit 1
  fi
done

mkdir -p "$DIST_DIR"

echo "==> [2/5] Building embedded React shell (frontend/dist)..."
pushd "$ROOT_DIR/frontend" >/dev/null
if [ ! -d node_modules ]; then
  npm ci
fi
npm run typecheck
npm run build
popd >/dev/null

if [ "$SKIP_TESTS" -eq 0 ]; then
  echo "==> [3/5] Running Rust unit & integration tests on Linux..."
  cargo test --manifest-path "$ROOT_DIR/Cargo.toml" \
    -p brex_core -p brex_ipc -p brex_browser -p brex_data -p brex_downloads -p brex_services -p brex_win
  cargo test --manifest-path "$ROOT_DIR/Cargo.toml" \
    -p brex_app --no-default-features --features linux-gtk
else
  echo "==> [3/5] Skipping tests (--skip-tests)."
fi

echo "==> [4/5] Building release BrexzenSearchLinux binary..."
cargo build --manifest-path "$ROOT_DIR/Cargo.toml" \
  -p brex_app --bin BrexzenSearchLinux --no-default-features --features linux-gtk --release

BIN_SRC="$ROOT_DIR/target/release/BrexzenSearchLinux"
if [ ! -f "$BIN_SRC" ]; then
  echo "Error: expected binary missing at $BIN_SRC" >&2
  exit 1
fi

echo "Built native binary: $BIN_SRC ($(du -h "$BIN_SRC" | cut -f1))"

if [ "$RUN_SMOKE" -eq 1 ]; then
  echo "==> Running Linux GUI/runtime smoke test (4s)..."
  SMOKE_TMP="$(mktemp -d)"
  "$BIN_SRC" --smoke-data-dir="$SMOKE_TMP" --smoke-timeout-ms=3500
  rm -rf "$SMOKE_TMP"
fi

echo "==> [5/5] Packaging portable archive, .deb, and .AppImage..."

# Portable tarball
STAGE_TAR="$DIST_DIR/stage-tar"
rm -rf "$STAGE_TAR"
mkdir -p "$STAGE_TAR/brexzen-search-$VERSION-$PKG_ARCH"
PKG_ROOT="$STAGE_TAR/brexzen-search-$VERSION-$PKG_ARCH"
cp "$BIN_SRC" "$PKG_ROOT/brexzen-search"
chmod 755 "$PKG_ROOT/brexzen-search"
cp "$ROOT_DIR/assets/icons/Search_256.png" "$PKG_ROOT/brexzen-search.png"
cp "$ROOT_DIR/installer/linux/brexzen-search.desktop" "$PKG_ROOT/"
cat > "$PKG_ROOT/install-user.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${HOME}/.local"
mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" "$PREFIX/share/icons/hicolor/256x256/apps"
install -m 755 "$HERE/brexzen-search" "$PREFIX/bin/brexzen-search"
install -m 644 "$HERE/brexzen-search.png" "$PREFIX/share/icons/hicolor/256x256/apps/brexzen-search.png"
sed "s|^Exec=brexzen-search|Exec=${PREFIX//|/\\|}/bin/brexzen-search|g" "$HERE/brexzen-search.desktop" \
  > "$PREFIX/share/applications/brexzen-search.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$PREFIX/share/applications" || true
echo "Installed Brexzen Search to $PREFIX/bin/brexzen-search"
EOF
chmod 755 "$PKG_ROOT/install-user.sh"

TAR_OUT="$DIST_DIR/BrexzenSearch-${VERSION}-${PKG_ARCH}.tar.gz"
tar -C "$STAGE_TAR" -czf "$TAR_OUT" "brexzen-search-$VERSION-$PKG_ARCH"
rm -rf "$STAGE_TAR"
echo "Created: $TAR_OUT"

# Debian .deb package
if command -v dpkg-deb >/dev/null 2>&1; then
  DEB_STAGE="$DIST_DIR/stage-deb"
  rm -rf "$DEB_STAGE"
  mkdir -p "$DEB_STAGE/DEBIAN" \
           "$DEB_STAGE/usr/bin" \
           "$DEB_STAGE/usr/share/applications" \
           "$DEB_STAGE/usr/share/metainfo" \
           "$DEB_STAGE/usr/share/icons/hicolor/256x256/apps"

  install -m 755 "$BIN_SRC" "$DEB_STAGE/usr/bin/brexzen-search"
  install -m 644 "$ROOT_DIR/installer/linux/brexzen-search.desktop" "$DEB_STAGE/usr/share/applications/"
  install -m 644 "$ROOT_DIR/installer/linux/brexzen-search.appdata.xml" "$DEB_STAGE/usr/share/metainfo/"
  install -m 644 "$ROOT_DIR/assets/icons/Search_256.png" \
    "$DEB_STAGE/usr/share/icons/hicolor/256x256/apps/brexzen-search.png"

  cat > "$DEB_STAGE/DEBIAN/control" <<EOF
Package: brexzen-search
Version: ${VERSION}
Section: web
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: Brexzen Search Contributors <maintainers@brexzensearch.local>
Depends: libgtk-3-0 | libgtk-3-0t64, libwebkit2gtk-4.1-0 | libwebkit2gtk-4.0-37, libssl3 | libssl3t64 | libssl1.1, libgdk-pixbuf-2.0-0
Homepage: https://github.com/BrextherFx/brexzen-search
Description: Brexzen Search spatial browser
 Spatial, private desktop browser powered by Rust, WebKitGTK & React featuring
 persistent Workspaces, Split View, Ad Shield, AI Sidecar, Document Studio,
 and an Excel formula engine.
EOF

  DEB_OUT="$DIST_DIR/BrexzenSearch-${VERSION}-${DEB_ARCH}.deb"
  dpkg-deb --build --root-owner-group "$DEB_STAGE" "$DEB_OUT"
  rm -rf "$DEB_STAGE"
  echo "Created: $DEB_OUT"
fi

# AppImage package (optional when appimagetool is available)
if command -v appimagetool >/dev/null 2>&1; then
  APPDIR="$DIST_DIR/BrexzenSearch.AppDir"
  rm -rf "$APPDIR"
  mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/icons/hicolor/256x256/apps"
  install -m 755 "$BIN_SRC" "$APPDIR/usr/bin/brexzen-search"
  install -m 644 "$ROOT_DIR/assets/icons/Search_256.png" "$APPDIR/brexzen-search.png"
  install -m 644 "$ROOT_DIR/assets/icons/Search_256.png" \
    "$APPDIR/usr/share/icons/hicolor/256x256/apps/brexzen-search.png"
  cp "$ROOT_DIR/installer/linux/brexzen-search.desktop" "$APPDIR/brexzen-search.desktop"
  cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec "$HERE/usr/bin/brexzen-search" "$@"
EOF
  chmod 755 "$APPDIR/AppRun"
  APPIMG_OUT="$DIST_DIR/BrexzenSearch-${VERSION}-${ARCH}.AppImage"
  ARCH="$ARCH" appimagetool "$APPDIR" "$APPIMG_OUT"
  rm -rf "$APPDIR"
  echo "Created: $APPIMG_OUT"
fi

echo "==> Writing SHA-256 Linux checksums..."
(cd "$DIST_DIR" && sha256sum BrexzenSearch-* > CHECKSUMS-linux.txt 2>/dev/null || true)
echo "Done! Linux artifacts are in $DIST_DIR"
