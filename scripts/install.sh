#!/bin/bash
# Installs (or updates) the latest Sen Control release.
#   curl -fsSL https://raw.githubusercontent.com/3ig/sen-control/main/scripts/install.sh | bash
set -euo pipefail

URL="https://github.com/3ig/sen-control/releases/latest/download/Sen-Control.dmg"
APP="Sen Control.app"

if [ "$(uname -s)" != "Darwin" ]; then
  echo "Sen Control currently runs on macOS only." >&2
  exit 1
fi

DEST="/Applications"
[ -w "$DEST" ] || DEST="$HOME/Applications"
mkdir -p "$DEST"

TMP=$(mktemp -d)
MNT="$TMP/mnt"
cleanup() {
  hdiutil detach -quiet "$MNT" 2>/dev/null || true
  rm -rf "$TMP"
}
trap cleanup EXIT

echo "Downloading Sen Control…"
curl -fL --progress-bar -o "$TMP/Sen-Control.dmg" "$URL"
if curl -fsL -o "$TMP/Sen-Control.dmg.sha256" "$URL.sha256"; then
  (cd "$TMP" && shasum -a 256 -c Sen-Control.dmg.sha256 >/dev/null) || {
    echo "Checksum mismatch, not installing." >&2
    exit 1
  }
fi

mkdir -p "$MNT"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$MNT" "$TMP/Sen-Control.dmg"

# Quit a running copy so it can be replaced.
if pgrep -qf "$APP/Contents/MacOS/"; then
  osascript -e 'quit app "Sen Control"' 2>/dev/null || pkill -f "$APP/Contents/MacOS/" || true
  sleep 1
fi

rm -rf "${DEST:?}/$APP"
ditto "$MNT/$APP" "$DEST/$APP"

echo "Installed to $DEST/$APP"
open "$DEST/$APP"
echo "Look for the headphones icon in the menu bar. Allow Bluetooth access when macOS asks."
