#!/bin/bash
# Packt Clawd mit Anleitung und Lizenzen in ein Archiv zum Herunterladen:
#
#   rustup target add x86_64-unknown-linux-musl
#   cargo build --release --target x86_64-unknown-linux-musl
#   ./pack-linux.sh       ->  target/pack/Clawd-linux-x64.tar.gz
#
# Vorher prüft es, ob Clawd auf jedem Linux startet: Er darf keine Bibliothek des Systems brauchen, denn
# davon hat jede Distribution eine andere Version.
set -euo pipefail

die() { echo "$1" >&2; exit 1; }

target=x86_64-unknown-linux-musl
exe="$(realpath "${1:-$(dirname "$0")/target/$target/release/clawd}")"
cd "$(dirname "$0")"
[[ -x "$exe" ]] || die "$exe fehlt. Erst bauen: cargo build --release --target $target"

grep -q 'X86-64' <<<"$(readelf -h "$exe")" || die "Clawd ist nicht für 64-Bit-PCs (x86-64) gebaut."
libs="$(readelf -d "$exe" | sed -n 's/.*(NEEDED).*\[\(.*\)\].*/\1/p' | paste -sd ' ')"
[[ -z "$libs" ]] || die "Clawd braucht Bibliotheken, die nicht überall passen: $libs"
if grep -q INTERP <<<"$(readelf -l "$exe")"; then die "Clawd ist nicht eigenständig gebaut."; fi

# Zusammenstellen
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
[[ "$("$exe" --version)" == "clawd $version" ]] || die "$exe ist nicht Version $version. Bitte neu bauen."
dir=target/pack/linux/Clawd
archive=target/pack/Clawd-linux-x64.tar.gz
rm -rf target/pack/linux "$archive"
mkdir -p "$dir/Lizenzen/Rust"
install -m 755 "$exe" "$dir/clawd"
cp LIESMICH-linux.txt "$dir/LIESMICH.txt"
cp ../LICENSE "$dir/Lizenzen/Clawd.txt"
cp LIZENZEN.txt "$dir/Lizenzen/Bausteine.txt"

# Die Standardbibliothek von Rust steckt auch in Clawd; ihre Lizenzen liegen jeder Rust-Version bei.
rust="$(rustc --print sysroot)/share/doc/rust"
cp "$rust/COPYRIGHT-library.html" "$rust/licenses/MIT.txt" "$rust/licenses/Unicode-3.0.txt" "$dir/Lizenzen/Rust/"

# Ohne den Namen dessen, der packt.
chmod -R u+rwX,go+rX,go-w "$dir"
tar --owner=0 --group=0 --numeric-owner --sort=name -czf "$archive" -C target/pack/linux Clawd
echo "$archive: $(($(stat -c %s "$archive") / 1024)) KB, Version $version"
sha256sum "$archive"
