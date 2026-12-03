#!/usr/bin/env bash
# Regenerates docs/screenshots/*.png from the browser preview (demo data).
# Needs Google Chrome and a running dev server: `npm run dev`.
# Usage: scripts/screenshots.sh [chrome-binary]
set -euo pipefail

CHROME=${1:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
URL=${URL:-http://localhost:1420}
OUT="$(cd "$(dirname "$0")/.." && pwd)/docs/screenshots"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT"

# name, panel height (the app sizes its window to each tab), query string
shot() {
  # Chrome won't make a 400 px window, so render 600 px wide with the panel
  # centred (?frame=1) and crop the middle 400 px (800 px at 2x).
  "$CHROME" --headless=new --disable-gpu --hide-scrollbars \
    --user-data-dir="$TMP/profile" --force-device-scale-factor=2 \
    --default-background-color=00000000 --virtual-time-budget=4000 \
    --window-size=600,"$2" --screenshot="$TMP/$1.png" "$URL/?frame=1&$3" >/dev/null 2>&1
  sips -c $(($2 * 2)) 800 "$TMP/$1.png" --out "$OUT/$1.png" >/dev/null
  echo "wrote $OUT/$1.png"
}

shot noise-dark 461 "tab=noise&theme=dark"
shot sound-light 572 "tab=sound&theme=light&model=M4AEBT%20Denim&preset=Dance"
shot controls-dark 503 "tab=controls&theme=dark"
shot connect-light 500 "state=headsetOff&theme=light"
