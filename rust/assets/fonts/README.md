# Schrift für die Sprechblasen

`JetBrainsMono-Medium.ttf` ist eine verkleinerte Fassung von **JetBrains Mono 2.304, Schnitt Medium**
(<https://github.com/JetBrains/JetBrainsMono>). Die Schrift steht unter der SIL Open Font License 1.1,
der Lizenztext liegt daneben in [`OFL.txt`](OFL.txt). Die Lizenz kennt keinen reservierten Namen, darum
heißt auch die verkleinerte Fassung JetBrains Mono.

Die Rust-Version bettet sie ins Programm ein, damit die Worte in den Blasen auf macOS, Windows und Linux
gleich aussehen. Die Mac-App nimmt SF Mono vom System; die Maße der Blasen stammen weiter von dort
(`core/bubble.rs`), jedes Zeichen steht mittig in einer Zelle von 7,41 Punkten.

## Verkleinert auf Latein

Behalten sind ASCII, Latin-1 und Latin Extended-A (`ä ö ü ß é …`), die Satzzeichen von U+2010 bis
U+203A (Striche, Anführungszeichen, „…“), € und die vier Pfeile. Hinting und OpenType-Funktionen
(Ligaturen) sind entfernt, denn die Blasen setzen jedes Zeichen einzeln. Ergebnis: rund 24 KB statt 267 KB.

Gemacht mit fontTools 4.69.1 aus der Datei des Ubuntu-Pakets `fonts-jetbrains-mono` (Version 2.304,
SHA-256 `712b76d2f7cabaa50799d5775b8de657b8ca07dd3abb95bd793effb71b754c8d`):

```sh
pyftsubset JetBrainsMono-Medium.ttf \
  --unicodes="U+0020-007E,U+00A0-017F,U+2010-2027,U+2030-203A,U+20AC,U+2190-2193" \
  --layout-features='' --no-hinting --name-IDs='0,1,2,3,4,5,6,13,14' \
  --drop-tables+=DSIG,GSUB,GPOS,GDEF \
  --output-file=JetBrainsMono-Medium.ttf
```

Das Ergebnis hat SHA-256 `680b2da9b40f036cdd87ff11640fda19fbed8e2a1125ef64f830638611bb98f6`.

Neue Sprüche dürfen nur Zeichen aus diesen Bereichen nutzen. Der Test `every_character_has_a_glyph`
in `src/render/text.rs` schlägt an, wenn eines fehlt. Die Kringel-Zeichen (✢ ✳ ∗ ✻ ✽) hat die Schrift
nicht; sie werden als Formen gezeichnet (`src/render/glyphs.rs`).
