# Schrift für die Sprechblasen

`JetBrainsMono-Bold.ttf` ist eine verkleinerte Fassung von **JetBrains Mono 2.304, Schnitt Bold**
(<https://github.com/JetBrains/JetBrainsMono>). Die Schrift steht unter der SIL Open Font License 1.1,
der Lizenztext liegt daneben in [`OFL.txt`](OFL.txt). Die Lizenz kennt keinen reservierten Namen, darum
heißt auch die verkleinerte Fassung JetBrains Mono.

Die Rust-Version bettet sie ins Programm ein, damit die Worte in den Blasen auf macOS, Windows und Linux
gleich aussehen. Die Mac-App nimmt SF Mono Medium vom System; die Maße der Blasen stammen weiter von dort
(`core/bubble.rs`), jedes Zeichen steht mittig in einer Zelle von 7,41 Punkten. Der fette Schnitt ist
Absicht: macOS malt Schrift etwas kräftiger, und im Bild der Mac-App haben die Worte fast so viel Tinte wie
JetBrains Mono Bold (Medium hätte nur drei Viertel davon; Test `words_are_as_heavy_as_on_the_mac`).

## Verkleinert auf Latein

Behalten sind ASCII, Latin-1 und Latin Extended-A (`ä ö ü ß é …`), die Satzzeichen von U+2010 bis
U+203A (Striche, Anführungszeichen, „…“), € und die vier Pfeile. Hinting und OpenType-Funktionen
(Ligaturen) sind entfernt, denn die Blasen setzen jedes Zeichen einzeln. Ergebnis: rund 24 KB statt 270 KB.

Gemacht mit fontTools 4.69.1 aus der Datei des Ubuntu-Pakets `fonts-jetbrains-mono` (Version 2.304,
SHA-256 `587fe1c01c3c1a8c579edd0d213476b3db625269bd5f43a7ec4ead6826f64557`):

```sh
pyftsubset JetBrainsMono-Bold.ttf \
  --unicodes="U+0020-007E,U+00A0-017F,U+2010-2027,U+2030-203A,U+20AC,U+2190-2193" \
  --layout-features='' --no-hinting --name-IDs='0,1,2,3,4,5,6,13,14' \
  --drop-tables+=DSIG,GSUB,GPOS,GDEF \
  --output-file=JetBrainsMono-Bold.ttf
```

Das Ergebnis hat SHA-256 `e82e282c6f7ee7ddf32d5fc1e765e174afaeb43e7c538841822ef4d20604f21c`.

Neue Sprüche dürfen nur Zeichen aus diesen Bereichen nutzen. Der Test `every_character_has_a_glyph`
in `src/render/text.rs` schlägt an, wenn eines fehlt. Die Kringel-Zeichen (✢ ✳ ∗ ✻ ✽) hat die Schrift
nicht; sie werden als Formen gezeichnet (`src/render/glyphs.rs`).
