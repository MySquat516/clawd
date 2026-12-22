#!/bin/bash
# Packt Clawd.app mit Symbol und Lizenzen in eine ZIP-Datei zum Herunterladen:
#
#   cargo build --release
#   ./pack.sh             ->  target/pack/Clawd-macos-arm64.zip
#
# Vorher prüft es, was auf einem fremden Mac schiefginge: ob Clawd etwas braucht, das dort fehlt, und ob es
# für macOS 13 gebaut ist.
set -euo pipefail

die() { echo "$1" >&2; exit 1; }

exe="$(cd "$(dirname "${1:-$(dirname "$0")/target/release/clawd}")" && pwd)/$(basename "${1:-clawd}")"
cd "$(dirname "$0")"
[[ -x "$exe" ]] || die "$exe fehlt. Erst bauen: cargo build --release"

arch="$(lipo -archs "$exe")"
libs="$(otool -L "$exe" | tail -n +2 | awk '{print $1}')"
grep -q '^/System/Library/Frameworks/AppKit' <<<"$libs" || grep -q libSystem <<<"$libs" ||
    die "In Clawd stehen keine Bibliotheken. Die Prüfung taugt so nichts."
extra="$(grep -v -e '^/System/' -e '^/usr/lib/' <<<"$libs" || true)"
[[ -z "$extra" ]] || die "Clawd braucht etwas, das nicht jeder Mac hat: $extra"
minimum="$(vtool -show-build "$exe" | awk '$1 == "minos" {print $2}')"
[[ "$minimum" == 13.0 ]] || die "Clawd ist für macOS $minimum gebaut, nicht für 13.0."

# Zusammenstellen
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
app=target/pack/Clawd.app
zip="target/pack/Clawd-macos-$arch.zip"
rm -rf "$app" "$zip"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/Lizenzen/Rust"
cp "$exe" "$app/Contents/MacOS/Clawd"
sed "s/@VERSION@/$version/" macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
"$exe" --render-icns "$app/Contents/Resources/AppIcon.icns"
cp ../LICENSE "$app/Contents/Resources/Lizenzen/Clawd.txt"
cp LIZENZEN.txt "$app/Contents/Resources/Lizenzen/Bausteine.txt"

# Die Standardbibliothek von Rust steckt auch in Clawd; ihre Lizenzen liegen jeder Rust-Version bei.
rust="$(rustc --print sysroot)/share/doc/rust"
cp "$rust/COPYRIGHT-library.html" "$rust/licenses/MIT.txt" "$rust/licenses/Unicode-3.0.txt" \
    "$app/Contents/Resources/Lizenzen/Rust/"

# macOS selbst muss das Symbol lesen können, in allen zehn Größen.
images="$(mktemp -d)"
trap 'rm -rf "$images"' EXIT
iconutil -c iconset "$app/Contents/Resources/AppIcon.icns" -o "$images/AppIcon.iconset"
count="$(find "$images/AppIcon.iconset" -name '*.png' | wc -l | tr -d ' ')"
[[ "$count" == 10 ]] || die "Im Symbol liest macOS nur $count von 10 Größen."

# Ohne Unterschrift startet auf Macs mit Apple-Chip nichts. Diese hier nennt keinen Entwickler.
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --norsrc --noextattr --keepParent "$app" "$zip"
echo "$zip: $(($(stat -f %z "$zip") / 1024)) KB, Version $version, ab macOS $minimum"
shasum -a 256 "$zip"
