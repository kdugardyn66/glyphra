#!/usr/bin/env bash
# Build Glyphra for Linux into dist/.
#
#   ./scripts/build-linux.sh              # release build → .tar.gz, plus .deb / .rpm / AppImage
#                                         #   when dpkg-deb / rpmbuild / appimagetool are installed
#   ./scripts/build-linux.sh --run        # build and start the app
#   ./scripts/build-linux.sh --tar-only   # only the .tar.gz
#   ./scripts/build-linux.sh --target aarch64-unknown-linux-gnu
#   ./scripts/build-linux.sh --clean
#
# Build dependencies (Debian/Ubuntu):
#   sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libssl-dev
# Fedora:
#   sudo dnf install gcc pkgconf webkit2gtk4.1-devel gtk3-devel libxdo-devel openssl-devel rpm-build
# At run time Glyphra needs WebKitGTK 4.1 (libwebkit2gtk-4.1-0), GTK 3 and libxdo.
# A cross build (--target) also needs that target's C toolchain and its development libraries.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

APP_NAME="Glyphra"          # file names of the packages
PKG_NAME="glyphra"          # .deb / .rpm package
BIN_NAME="glyphra"          # cargo package and binary
APP_ID="app.glyphra.Glyphra" # placeholder until the domain is registered; keep in step with Dioxus.toml
DIST="$ROOT/dist"
ICONS="$ROOT/apps/glyphra/icons"

RUN=0 TAR_ONLY=0 CLEAN=0 TARGET=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --run) RUN=1 ;;
    --tar-only) TAR_ONLY=1 ;;
    --clean) CLEAN=1 ;;
    --target) [[ $# -ge 2 ]] || { echo "--target needs a value" >&2; exit 2; }; TARGET="$2"; shift ;;
    -h|--help) sed -n '2,16p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1 (see --help)" >&2; exit 2 ;;
  esac
  shift
done

step() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }
die() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

[[ "$(uname -s)" == "Linux" ]] || die "this script runs on Linux"
command -v cargo >/dev/null || die "Rust is not installed: https://rustup.rs"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
[[ -n "$VERSION" ]] || die "could not read the version from Cargo.toml"

# The webview and the menu bar link against these; say which is missing instead of failing
# deep inside a build script. (Skipped for cross builds: pkg-config then describes the host.)
if [[ -z "$TARGET" ]] && command -v pkg-config >/dev/null; then
  missing=()
  for lib in webkit2gtk-4.1 gtk+-3.0; do
    pkg-config --exists "$lib" || missing+=("$lib")
  done
  # libxdo ships no .pc file: look for its header instead.
  [[ -f /usr/include/xdo.h || -f /usr/local/include/xdo.h ]] || missing+=("xdo (libxdo-dev)")
  [[ ${#missing[@]} -eq 0 ]] || die "missing development libraries: ${missing[*]} (see --help)"
fi

if [[ $CLEAN -eq 1 ]]; then step "cargo clean"; cargo clean; fi

if [[ -n "$TARGET" ]]; then
  if command -v rustup >/dev/null; then rustup target add "$TARGET" >/dev/null; fi
  step "Building $TARGET (release)"
  cargo build --release --locked -p "$BIN_NAME" --target "$TARGET"
  BIN="target/$TARGET/release/$BIN_NAME"
  ARCH="${TARGET%%-*}"
else
  step "Building $(uname -m) (release)"
  cargo build --release --locked -p "$BIN_NAME"
  BIN="target/release/$BIN_NAME"
  ARCH="$(uname -m)"
fi
case "$ARCH" in x86_64) DEB_ARCH=amd64 ;; aarch64) DEB_ARCH=arm64 ;; *) DEB_ARCH="$ARCH" ;; esac

# ---------------------------------------------------------------- install tree
# A FHS tree (usr/bin, usr/share/…) reused by every package format.
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
TREE="$STAGE/tree"
install -Dm755 "$BIN" "$TREE/usr/bin/$BIN_NAME"
for s in 32 128 256 512; do
  install -Dm644 "$ICONS/${s}x${s}.png" "$TREE/usr/share/icons/hicolor/${s}x${s}/apps/$APP_ID.png"
done
install -Dm644 "$ICONS/glyphra-dark.svg" "$TREE/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg"
install -Dm644 "$ICONS/1024x1024.png" "$TREE/usr/share/pixmaps/$APP_ID.png"
install -Dm644 "packaging/linux/$APP_ID.desktop" "$TREE/usr/share/applications/$APP_ID.desktop"
install -Dm644 "packaging/linux/$APP_ID.mime.xml" "$TREE/usr/share/mime/packages/$APP_ID.xml"
sed "s/@VERSION@/$VERSION/; s/@DATE@/$(date +%F)/" "packaging/linux/$APP_ID.metainfo.xml" \
  | install -Dm644 /dev/stdin "$TREE/usr/share/metainfo/$APP_ID.metainfo.xml"
install -Dm644 LICENSE-MIT "$TREE/usr/share/licenses/$PKG_NAME/LICENSE-MIT"
install -Dm644 LICENSE-APACHE "$TREE/usr/share/licenses/$PKG_NAME/LICENSE-APACHE"
mkdir -p "$DIST"

# ---------------------------------------------------------------- tar.gz
BASE="$APP_NAME-$VERSION-linux-$ARCH"
step "Creating $BASE.tar.gz"
mkdir -p "$STAGE/$BASE"
cp -R "$TREE/usr/." "$STAGE/$BASE/"
cp README.md "$STAGE/$BASE/"
cat > "$STAGE/$BASE/install.sh" <<'SH'
#!/usr/bin/env sh
# Install into ~/.local (no root needed): ./install.sh   or system-wide: sudo ./install.sh /usr/local
set -e
PREFIX="${1:-$HOME/.local}"
HERE="$(cd "$(dirname "$0")" && pwd)"
for d in bin share; do mkdir -p "$PREFIX/$d" && cp -R "$HERE/$d/." "$PREFIX/$d/"; done
command -v update-desktop-database >/dev/null && update-desktop-database "$PREFIX/share/applications" 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" 2>/dev/null || true
command -v update-mime-database >/dev/null && update-mime-database "$PREFIX/share/mime" 2>/dev/null || true
# the templates that come with Glyphra, for everyone on this computer (as root; else Glyphra does it when it can)
"$PREFIX/bin/glyphra" --install-templates >/dev/null 2>&1 || true
echo "Glyphra installed in $PREFIX (run: glyphra)"
SH
chmod +x "$STAGE/$BASE/install.sh"
tar -C "$STAGE" -czf "$DIST/$BASE.tar.gz" "$BASE"

# ---------------------------------------------------------------- .deb
if [[ $TAR_ONLY -eq 0 ]] && command -v dpkg-deb >/dev/null; then
  DEB="$DIST/${PKG_NAME}_${VERSION}_${DEB_ARCH}.deb"
  step "Creating $(basename "$DEB")"
  DROOT="$STAGE/deb"
  mkdir -p "$DROOT/DEBIAN"
  cp -R "$TREE/usr" "$DROOT/"
  SIZE_KB="$(du -sk "$DROOT/usr" | cut -f1)"
  cat > "$DROOT/DEBIAN/control" <<CTRL
Package: $PKG_NAME
Version: $VERSION
Section: editors
Priority: optional
Architecture: $DEB_ARCH
Installed-Size: $SIZE_KB
Depends: libc6 (>= 2.31), libgtk-3-0 | libgtk-3-0t64, libwebkit2gtk-4.1-0, libxdo3
Maintainer: Kris Dugardyn <kris.dugardyn@gmail.com>
Homepage: https://github.com/kdugardyn66/glyphra
Description: Markdown documents and presentations in one workspace, with Glyphra AI
 Glyphra is a workspace for technical writing: Markdown documents and presentations,
 with Glyphra AI and team collaboration on your own server.
CTRL
  # the templates that come with Glyphra go to /usr/local/share/glyphra/templates/en-US, the folder all users share
  cat > "$DROOT/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-mime-database >/dev/null && update-mime-database /usr/share/mime >/dev/null 2>&1 || true
command -v update-desktop-database >/dev/null && update-desktop-database -q /usr/share/applications 2>/dev/null || true
/usr/bin/glyphra --install-templates >/dev/null 2>&1 || true
exit 0
POST
  cat > "$DROOT/DEBIAN/postrm" <<'POST'
#!/bin/sh
set -e
if [ "$1" = remove ] || [ "$1" = purge ]; then
  find /usr/local/share/glyphra/templates -maxdepth 2 -type f \( -name '*.mtd' -o -name '*.mts' -o -name '*.mtp' -o -name '.glyphra-templates' \) -delete 2>/dev/null || true
  find /usr/local/share/glyphra -type d -empty -delete 2>/dev/null || true
  command -v update-mime-database >/dev/null && update-mime-database /usr/share/mime >/dev/null 2>&1 || true
fi
exit 0
POST
  chmod 755 "$DROOT/DEBIAN/postinst" "$DROOT/DEBIAN/postrm"
  find "$DROOT" -type d -exec chmod 755 {} +
  dpkg-deb --root-owner-group --build "$DROOT" "$DEB" >/dev/null
fi

# ---------------------------------------------------------------- .rpm
if [[ $TAR_ONLY -eq 0 ]] && command -v rpmbuild >/dev/null; then
  step "Creating .rpm"
  RTOP="$STAGE/rpm"
  mkdir -p "$RTOP"/{BUILD,RPMS,SOURCES,SPECS,SRPMS,BUILDROOT}
  cat > "$RTOP/SPECS/$PKG_NAME.spec" <<SPEC
Name:           $PKG_NAME
Version:        $VERSION
Release:        1
Summary:        Markdown documents and presentations in one workspace, with Glyphra AI
License:        MIT OR Apache-2.0
URL:            https://github.com/kdugardyn66/glyphra
Requires:       gtk3 webkit2gtk4.1 libxdo
%global debug_package %{nil}
%global __strip /bin/true

%description
Glyphra is a workspace for technical writing: Markdown documents and presentations,
with Glyphra AI and team collaboration on your own server.

%install
mkdir -p %{buildroot}
cp -R $TREE/usr %{buildroot}/

%post
/usr/bin/glyphra --install-templates >/dev/null 2>&1 || :
command -v update-mime-database >/dev/null && update-mime-database /usr/share/mime >/dev/null 2>&1 || :

%postun
if [ "\$1" = 0 ]; then
  find /usr/local/share/glyphra/templates -maxdepth 2 -type f \( -name '*.mtd' -o -name '*.mts' -o -name '*.mtp' -o -name '.glyphra-templates' \) -delete 2>/dev/null || :
  find /usr/local/share/glyphra -type d -empty -delete 2>/dev/null || :
fi

%files
/usr/bin/$BIN_NAME
/usr/share/mime/packages/$APP_ID.xml
/usr/share/applications/$APP_ID.desktop
/usr/share/metainfo/$APP_ID.metainfo.xml
/usr/share/icons/hicolor/32x32/apps/$APP_ID.png
/usr/share/icons/hicolor/128x128/apps/$APP_ID.png
/usr/share/icons/hicolor/256x256/apps/$APP_ID.png
/usr/share/icons/hicolor/512x512/apps/$APP_ID.png
/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg
/usr/share/pixmaps/$APP_ID.png
/usr/share/licenses/$PKG_NAME
SPEC
  rpmbuild --quiet --define "_topdir $RTOP" --target "$ARCH" -bb "$RTOP/SPECS/$PKG_NAME.spec"
  find "$RTOP/RPMS" -name '*.rpm' -exec cp {} "$DIST/" \;
fi

# ---------------------------------------------------------------- AppImage
# The AppImage bundles only Glyphra; WebKitGTK still comes from the system (bundling it
# needs linuxdeploy's gtk plugin, which is not wired up here).
if [[ $TAR_ONLY -eq 0 ]] && command -v appimagetool >/dev/null; then
  APPIMG="$DIST/$APP_NAME-$VERSION-$ARCH.AppImage"
  step "Creating $(basename "$APPIMG")"
  AD="$STAGE/$APP_NAME.AppDir"
  mkdir -p "$AD"
  cp -R "$TREE/usr" "$AD/"
  cp "$TREE/usr/share/applications/$APP_ID.desktop" "$AD/"
  cp "$ICONS/256x256.png" "$AD/$APP_ID.png"
  printf '#!/bin/sh\nHERE="$(dirname "$(readlink -f "$0")")"\nexec "$HERE/usr/bin/%s" "$@"\n' "$BIN_NAME" > "$AD/AppRun"
  chmod +x "$AD/AppRun"
  ARCH="$ARCH" appimagetool --no-appstream "$AD" "$APPIMG" >/dev/null
fi

(cd "$DIST" && for f in "$APP_NAME-$VERSION"* "${PKG_NAME}_$VERSION"* "$PKG_NAME-$VERSION"*; do
  [[ -f "$f" && "$f" != *.sha256 ]] && sha256sum "$f" > "$f.sha256"; done; true)

step "Done"
for f in "$DIST"/*; do [[ "$f" == *.sha256 ]] || echo "  ${f#"$DIST"/}"; done

if [[ $RUN -eq 1 ]]; then exec "$BIN"; fi
