#!/usr/bin/env bash
set -euo pipefail

MODE="${1:-expanded}"
PREFIX="${PREFIX:-$HOME/.local}"
BINDIR="$PREFIX/bin"
DATADIR="$PREFIX/share"
REPO="xengoski/budslinkd"

usage() {
    echo "usage: $0 [ultralight|expanded] [--from-release]"
    exit 1
}

FROM_RELEASE=0
for arg in "$@"; do
    case "$arg" in
        ultralight|expanded) MODE="$arg" ;;
        --from-release) FROM_RELEASE=1 ;;
        -h|--help) usage ;;
        *) usage ;;
    esac
done

mkdir -p "$BINDIR" "$DATADIR/dbus-1/services" "$DATADIR/applications"

if [ "$FROM_RELEASE" -eq 1 ] || ! command -v cargo >/dev/null 2>&1; then
    TMP=$(mktemp -d)
    trap 'rm -rf "$TMP"' EXIT
    TAG=$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" | grep -o '"tag_name": *"[^"]*"' | head -n1 | cut -d'"' -f4)
    URL="https://github.com/$REPO/releases/download/$TAG/budslinkd-$MODE-linux-x86_64.tar.gz"
    echo "downloading $URL"
    curl -fsSL "$URL" | tar -xz -C "$TMP"
    install -Dm755 "$TMP/budslinkd" "$BINDIR/budslinkd"
    if [ -f "$TMP/budslinkd-prefs" ]; then
        install -Dm755 "$TMP/budslinkd-prefs" "$BINDIR/budslinkd-prefs"
    fi
else
    make "install-$MODE" PREFIX="$PREFIX"
fi

if [ -d "$HOME/.local/share/gnome-shell/extensions/Bluetooth-Battery-Meter@maniacx.github.com" ]; then
    if [ -f "$(dirname "$0")/extension/apply.py" ]; then
        python3 "$(dirname "$0")/extension/apply.py" || true
    fi
fi

echo "installed budslinkd ($MODE) to $BINDIR"
