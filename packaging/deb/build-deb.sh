#!/usr/bin/env bash
set -euo pipefail

# Builds a native Debian/Ubuntu .deb package from prebuilt target/release binaries.
# Usage: ./packaging/deb/build-deb.sh <version> <distro_tag> <output_dir>

VERSION="${1:?Version required (e.g. 0.3.3)}"
DISTRO_TAG="${2:?Distro tag required (e.g. debian-trixie or ubuntu-24.04)}"
OUT_DIR="${3:?Output directory required}"
ARCH="$(dpkg --print-architecture)"
DEB_VERSION="${VERSION//-/\~}"

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

PKG_ROOT="$STAGE/pkg"
mkdir -p \
  "$PKG_ROOT/DEBIAN" \
  "$PKG_ROOT/usr/bin" \
  "$PKG_ROOT/usr/share/applications" \
  "$PKG_ROOT/usr/share/wl-screenrec-gui" \
  "$PKG_ROOT/usr/share/icons/hicolor/128x128/apps" \
  "$PKG_ROOT/usr/share/icons/hicolor/256x256/apps" \
  "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps" \
  "$PKG_ROOT/usr/share/bash-completion/completions" \
  "$PKG_ROOT/usr/share/zsh/vendor-completions" \
  "$PKG_ROOT/usr/share/fish/vendor_completions.d" \
  "$PKG_ROOT/usr/share/doc/wl-screenrec"

install -m755 "$ROOT_DIR/target/release/wl-screenrec" "$PKG_ROOT/usr/bin/wl-screenrec"
install -m755 "$ROOT_DIR/target/release/wl-screenrec-gui" "$PKG_ROOT/usr/bin/wl-screenrec-gui"

install -m644 "$ROOT_DIR/gui/assets/wl-screenrec-gui.desktop" \
  "$PKG_ROOT/usr/share/applications/wl-screenrec-gui.desktop"
install -m644 "$ROOT_DIR/gui/assets/wl-screenrec-gui.png" \
  "$PKG_ROOT/usr/share/wl-screenrec-gui/wl-screenrec-gui.png"

for size in 128 256 512; do
  install -m644 "$ROOT_DIR/gui/assets/hicolor/${size}x${size}/apps/wl-screenrec-gui.png" \
    "$PKG_ROOT/usr/share/icons/hicolor/${size}x${size}/apps/wl-screenrec-gui.png"
done

"$ROOT_DIR/target/release/wl-screenrec" --generate-completions bash \
  > "$PKG_ROOT/usr/share/bash-completion/completions/wl-screenrec"
"$ROOT_DIR/target/release/wl-screenrec" --generate-completions zsh \
  > "$PKG_ROOT/usr/share/zsh/vendor-completions/_wl-screenrec"
"$ROOT_DIR/target/release/wl-screenrec" --generate-completions fish \
  > "$PKG_ROOT/usr/share/fish/vendor_completions.d/wl-screenrec.fish"

install -m644 "$ROOT_DIR/LICENSE" "$PKG_ROOT/usr/share/doc/wl-screenrec/copyright"

# Auto-detect exact shared library package dependencies for the active Debian/Ubuntu release
SHLIB_DEPS=""
if command -v dpkg-shlibdeps >/dev/null 2>&1; then
  mkdir -p "$STAGE/debian"
  cat > "$STAGE/debian/control" <<EOF
Source: wl-screenrec
Section: video
Priority: optional
Maintainer: rry0ku <rry0ku@users.noreply.github.com>

Package: wl-screenrec
Architecture: $ARCH
EOF
  (cd "$STAGE" && dpkg-shlibdeps -O "$PKG_ROOT/usr/bin/wl-screenrec" "$PKG_ROOT/usr/bin/wl-screenrec-gui" > "$STAGE/substvars")
  SHLIB_DEPS="$(sed -n 's/^shlibs:Depends=//p' "$STAGE/substvars")"
fi

if [ -z "$SHLIB_DEPS" ]; then
  SHLIB_DEPS="libdrm2, libxkbcommon0, libxkbcommon-x11-0, libxcb1, libxcb-xkb1"
fi

# Append runtime dlopen libs and essential GUI CLI tools without duplicates
EXTRA_DEPS=()
for dep in libwayland-client0 libvulkan1 libfontconfig1 slurp ffmpeg pulseaudio-utils libnotify-bin xdg-utils; do
  case ", ${SHLIB_DEPS}," in
    *", ${dep},"*|*", ${dep} ("*) ;;
    *) EXTRA_DEPS+=("$dep") ;;
  esac
done

DEPENDS="$SHLIB_DEPS"
if [ "${#EXTRA_DEPS[@]}" -gt 0 ]; then
  DEPENDS="${SHLIB_DEPS}, $(printf '%s, ' "${EXTRA_DEPS[@]}" | sed 's/, $//')"
fi

INSTALLED_SIZE="$(du -sk "$PKG_ROOT" | awk '{print $1}')"

cat > "$PKG_ROOT/DEBIAN/control" <<EOF
Package: wl-screenrec
Version: ${DEB_VERSION}
Provides: wl-screenrec-gui
Section: video
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_SIZE}
Depends: ${DEPENDS}
Recommends: pipewire-bin, pipewire-pulse, v4l2loopback-dkms
Maintainer: rry0ku <rry0ku@users.noreply.github.com>
Homepage: https://github.com/rry0ku/wl-screenrec
Description: High-performance Wayland screen recorder with native GPUI GUI
 WL ScreenRec pairs the zero-copy DMA-BUF and VAAPI wl-screenrec backend
 with a native Rust GPUI studio interface featuring live preview, webcam
 overlay, native refresh-rate capture, per-app audio routing, and instant
 replay buffers.
EOF

for hook in postinst postrm; do
  cat > "$PKG_ROOT/DEBIAN/$hook" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
exit 0
EOF
  chmod 755 "$PKG_ROOT/DEBIAN/$hook"
done

mkdir -p "$OUT_DIR"
OUT_FILE="$OUT_DIR/wl-screenrec_${DEB_VERSION}_${ARCH}_${DISTRO_TAG}.deb"
dpkg-deb --root-owner-group --build "$PKG_ROOT" "$OUT_FILE"
echo "Built $OUT_FILE"
