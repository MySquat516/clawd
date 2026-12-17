#!/bin/bash
# Baut Clawd.app aus Clawd.swift (braucht nur die Xcode Command Line Tools).
#
#   ./build.sh            baut Clawd.app in diesem Ordner
#   ./build.sh --install  baut, ersetzt /Applications/Clawd.app und startet Clawd neu
set -euo pipefail
cd "$(dirname "$0")"

APP="Clawd.app"
BIN="$APP/Contents/MacOS/Clawd"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

echo "→ Kompiliere Clawd.swift …"
swiftc -O -swift-version 5 -parse-as-library -target arm64-apple-macos13.0 Clawd.swift -o "$BIN"
cp Info.plist "$APP/Contents/Info.plist"

echo "→ Zeichne das App-Symbol …"
"$BIN" --render-iconset "$TMP/AppIcon.iconset"
iconutil -c icns "$TMP/AppIcon.iconset" -o "$APP/Contents/Resources/AppIcon.icns"

codesign --force --sign - "$APP" >/dev/null 2>&1
echo "✓ Gebaut: $(pwd)/$APP"

if [[ "${1:-}" == "--install" ]]; then
    echo "→ Installiere nach /Applications …"
    pkill -x Clawd 2>/dev/null && sleep 1 || true
    rm -rf /Applications/Clawd.app
    ditto "$APP" /Applications/Clawd.app
    open /Applications/Clawd.app
    echo "✓ Installiert und gestartet: /Applications/Clawd.app"
fi
