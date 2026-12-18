#!/usr/bin/env bash
set -euo pipefail

# Portable installer/uninstaller for the WL ScreenRec Linux release archive.
# Usage:
#   sudo ./install.sh              # System-wide install into /usr/local
#   ./install.sh --user            # User-local install into ~/.local (no sudo)
#   sudo ./install.sh --uninstall  # Remove installed files

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PREFIX="/usr/local"
ACTION="install"

for arg in "$@"; do
  case "$arg" in
    --user)
      PREFIX="${XDG_DATA_HOME:-$HOME/.local}"
      PREFIX="${PREFIX%/share}"
      ;;
    --uninstall)
      ACTION="uninstall"
      ;;
    --prefix=*)
      PREFIX="${arg#*=}"
      ;;
    -h|--help)
      echo "Usage: $0 [--user | --prefix=/path] [--uninstall]"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

BIN_DIR="$PREFIX/bin"
SHARE_DIR="$PREFIX/share"

if [ "$ACTION" = "uninstall" ]; then
  rm -f \
    "$BIN_DIR/wl-screenrec" \
    "$BIN_DIR/wl-screenrec-gui" \
    "$SHARE_DIR/applications/wl-screenrec-gui.desktop" \
    "$SHARE_DIR/wl-screenrec-gui/wl-screenrec-gui.png" \
    "$SHARE_DIR/icons/hicolor/128x128/apps/wl-screenrec-gui.png" \
    "$SHARE_DIR/icons/hicolor/256x256/apps/wl-screenrec-gui.png" \
    "$SHARE_DIR/icons/hicolor/512x512/apps/wl-screenrec-gui.png" \
    "$SHARE_DIR/bash-completion/completions/wl-screenrec" \
    "$SHARE_DIR/zsh/site-functions/_wl-screenrec" \
    "$SHARE_DIR/fish/vendor_completions.d/wl-screenrec.fish"
  if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$SHARE_DIR/applications" ]; then
    update-desktop-database "$SHARE_DIR/applications" >/dev/null 2>&1 || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -d "$SHARE_DIR/icons/hicolor" ]; then
    gtk-update-icon-cache -f -t "$SHARE_DIR/icons/hicolor" >/dev/null 2>&1 || true
  fi
  echo "Uninstalled WL ScreenRec from $PREFIX"
  exit 0
fi

install -Dm755 "$SCRIPT_DIR/bin/wl-screenrec" "$BIN_DIR/wl-screenrec"
install -Dm755 "$SCRIPT_DIR/bin/wl-screenrec-gui" "$BIN_DIR/wl-screenrec-gui"

install -Dm644 "$SCRIPT_DIR/share/applications/wl-screenrec-gui.desktop" \
  "$SHARE_DIR/applications/wl-screenrec-gui.desktop"
install -Dm644 "$SCRIPT_DIR/share/wl-screenrec-gui/wl-screenrec-gui.png" \
  "$SHARE_DIR/wl-screenrec-gui/wl-screenrec-gui.png"

for size in 128 256 512; do
  install -Dm644 "$SCRIPT_DIR/share/icons/hicolor/${size}x${size}/apps/wl-screenrec-gui.png" \
    "$SHARE_DIR/icons/hicolor/${size}x${size}/apps/wl-screenrec-gui.png"
done

install -Dm644 "$SCRIPT_DIR/completions/wl-screenrec.bash" \
  "$SHARE_DIR/bash-completion/completions/wl-screenrec"
install -Dm644 "$SCRIPT_DIR/completions/_wl-screenrec" \
  "$SHARE_DIR/zsh/site-functions/_wl-screenrec"
install -Dm644 "$SCRIPT_DIR/completions/wl-screenrec.fish" \
  "$SHARE_DIR/fish/vendor_completions.d/wl-screenrec.fish"

# Point .desktop Exec and Icon to exact install paths when installing into a non-standard prefix
if [ "$PREFIX" != "/usr" ] && [ "$PREFIX" != "/usr/local" ]; then
  sed -i \
    -e "s|^Exec=wl-screenrec-gui$|Exec=$BIN_DIR/wl-screenrec-gui|" \
    -e "s|^Icon=wl-screenrec-gui$|Icon=$SHARE_DIR/wl-screenrec-gui/wl-screenrec-gui.png|" \
    "$SHARE_DIR/applications/wl-screenrec-gui.desktop"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$SHARE_DIR/applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$SHARE_DIR/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Installed WL ScreenRec into $PREFIX"

# Warn early if host distro ships a different FFmpeg SONAME than the generic archive
if command -v ldd >/dev/null 2>&1; then
  MISSING="$(ldd "$BIN_DIR/wl-screenrec" "$BIN_DIR/wl-screenrec-gui" 2>/dev/null | grep 'not found' || true)"
  if [ -n "$MISSING" ]; then
    echo "" >&2
    echo "Warning: some shared libraries were not found on this system:" >&2
    echo "$MISSING" >&2
    echo "Use the native package for your distro (.pkg.tar.zst, .deb, .rpm) or build from source." >&2
  fi
fi

# Check essential GUI runtime tools and notify if any are missing on the host
MISSING_TOOLS=()
for tool in slurp ffmpeg ffprobe pactl notify-send xdg-open; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    MISSING_TOOLS+=("$tool")
  fi
done
if [ "${#MISSING_TOOLS[@]}" -gt 0 ]; then
  echo "" >&2
  echo "Note: missing runtime tool(s) for full GUI features: ${MISSING_TOOLS[*]}" >&2
  echo "Install them with your distro package manager (or use the native .pkg.tar.zst/.deb/.rpm package)." >&2
fi

echo "Run: wl-screenrec-gui (GUI) or wl-screenrec (CLI)"
