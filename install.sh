#!/usr/bin/env bash
set -euo pipefail

TIER="${1:---expanded}"
REPO_URL="https://github.com/xengoski/budslinkd"
EXT_UUID="Bluetooth-Battery-Meter@maniacx.github.com"
PREFIX="${PREFIX:-$HOME/.local}"
BINDIR="$PREFIX/bin"
DATADIR="$PREFIX/share"

case "$TIER" in
  --ultralight|ultralight) MODE="ultralight" ;;
  --expanded|expanded)     MODE="expanded" ;;
  -h|--help)
    echo "Usage: ./install.sh [--expanded | --ultralight]"
    exit 0
    ;;
  *)
    echo "Unknown option: $TIER (expected --expanded or --ultralight)" >&2
    exit 1
    ;;
esac

mkdir -p "$BINDIR" "$DATADIR/applications"

if [ -d "./extension" ] && [ -f "./Makefile" ]; then
  if command -v cargo >/dev/null 2>&1; then
    echo "==> Building budslinkd ($MODE) from source..."
    make "install-$MODE" PREFIX="$PREFIX"
  else
    echo "cargo not found. Installing prebuilt release from $REPO_URL..." >&2
    exit 1
  fi
  echo "==> Installing GNOME Shell extension (Blur My Shell glass + transparent icons + macOS easing)..."
  make install-extension PREFIX="$PREFIX"
else
  TMP=$(mktemp -d)
  trap 'rm -rf "$TMP"' EXIT
  echo "==> Downloading latest budslinkd ($MODE) + GNOME Shell extension..."
  curl -fsSL "$REPO_URL/releases/latest/download/budslinkd-${MODE}-x86_64.tar.gz" -o "$TMP/pkg.tar.gz"
  curl -fsSL "$REPO_URL/releases/latest/download/budslinkd-gnome-extension.shell-extension.zip" -o "$TMP/ext.zip"

  if [ "$MODE" = "ultralight" ]; then
    tar -xzf "$TMP/pkg.tar.gz" -C "$BINDIR"
    chmod +x "$BINDIR/budslinkd"
  else
    tar -xzf "$TMP/pkg.tar.gz" -C "$PREFIX"
    chmod +x "$BINDIR/budslinkd" "$BINDIR/budslinkd-prefs"
    update-desktop-database "$DATADIR/applications" 2>/dev/null || true
  fi

  gnome-extensions install --force "$TMP/ext.zip"
  gnome-extensions enable "$EXT_UUID" 2>/dev/null || true
fi

pkill -x budslinkd 2>/dev/null || true
nohup "$BINDIR/budslinkd" --daemon >/dev/null 2>&1 &

echo "==> Done! budslinkd ($MODE) and GNOME Shell extension are active."
echo "    Log out and back in once if GNOME Shell needs a fresh session reload."
