<p align="center">
  <img src="assets/icon.png" width="128" height="128" alt="">
</p>

<h1 align="center">Clawd</h1>

<p align="center">
  <b>Dein kleiner Claude-Code-Kumpel für den Schreibtisch, auf Mac, Windows und Linux</b>
</p>

<p align="center">
  Das orange Pixel-Wesen aus dem Startbildschirm von Claude Code läuft unten an deinem
  Bildschirmrand herum, klettert auf Fenster, schläft ein, wenn du weg bist, und denkt mit,
  während Claude Code für dich arbeitet.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS-13%2B-000000?logo=apple&amp;logoColor=white" alt="macOS 13 oder neuer">
  <img src="https://img.shields.io/badge/Apple--Chip-M1%2B-000000" alt="Mac mit Apple-Chip">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4" alt="Windows 10 oder 11">
  <img src="https://img.shields.io/badge/Linux-64%20Bit-F5C211?logo=linux&amp;logoColor=black" alt="Linux, 64 Bit">
  <a href="LICENSE"><img src="https://img.shields.io/badge/Lizenz-MIT-D97757" alt="Lizenz: MIT"></a>
</p>

<p align="center">
  <img src="assets/szenen.png" width="720" alt="Drei Szenen: Clawd denkt nach mit der Blase „✻ Pondering…“, winkt mit „Moin!“ und schläft mit kleinen z über dem Kopf">
</p>

<p align="center"><sub>Ein inoffizielles Fan-Projekt, nicht von Anthropic.</sub></p>

## Was er macht

- **Läuft herum**, schaut sich um, setzt sich hin, hüpft und winkt, manchmal mit einem Gruß wie
  „Moin!“ oder „Servus!“
- **Schaut deinem Mauszeiger hinterher**, wenn der in der Nähe ist
- **Klettert auf Fenster**, fährt mit, wenn du sie verschiebst, und fällt herunter, wenn sie
  verschwinden
- **Denkt laut nach**, mit dem Kringel aus Claude Code: `✻ Pondering…` oder `✻ Tüftelt…`
- **Schläft ein**, wenn 2½ Minuten lang weder du noch Claude etwas getan habt
- **Denkt bei Claude Code mit** und winkt, wenn Claude dich braucht
  ([mehr dazu](#mitdenken-bei-claude-code))
- **Lässt sich anklicken, hochheben und werfen** ([so geht’s](#bedienung))

<details>
<summary><b>Alle Posen ansehen</b></summary>
<br>
<p align="center">
  <img src="assets/posen.png" width="720" alt="Alle 16 Posen von Clawd mit Namen: stehen, drei Laufschritte, blinzeln, schaut links, schaut hoch, sitzen, schlafen, landen, hüpfen, fallen, getragen, winken, aufwachen und denkt mit">
</p>
</details>

## Installieren

| Dein Computer | Download |
| --- | --- |
| Mac mit Apple-Chip (M1 oder neuer), ab macOS 13 | [Clawd-macos-arm64.zip](https://github.com/MySquat516/clawd/releases/latest/download/Clawd-macos-arm64.zip) |
| Windows 10 oder 11, fast alle PCs | [Clawd-windows-x64.zip](https://github.com/MySquat516/clawd/releases/latest/download/Clawd-windows-x64.zip) |
| Windows mit ARM-Prozessor (zum Beispiel Snapdragon) | [Clawd-windows-arm64.zip](https://github.com/MySquat516/clawd/releases/latest/download/Clawd-windows-arm64.zip) |
| Linux, fast alle PCs (64 Bit, x86) | [Clawd-linux-x64.tar.gz](https://github.com/MySquat516/clawd/releases/latest/download/Clawd-linux-x64.tar.gz) |

### Mac

1. ZIP-Datei mit einem Doppelklick entpacken.
2. `Clawd.app` in den Ordner *Programme* ziehen. In *Downloads* funktionieren nicht alle Schalter.
3. Clawd mit einem Doppelklick starten. Beim ersten Mal hält macOS ihn auf, weil er kein bezahltes
   Entwicklerkonto bei Apple hat:
   - Schließ die Meldung mit *Fertig*, nicht mit *In den Papierkorb legen*.
   - Öffne *Systemeinstellungen → Datenschutz & Sicherheit* und scroll nach unten bis zu Clawd.
   - Klick auf *Dennoch öffnen* und bestätige es. Der Knopf steht dort etwa eine Stunde lang.

### Windows

1. Rechtsklick auf die ZIP-Datei → *Alle extrahieren*. Leg den Ordner dorthin, wo er bleiben darf,
   zum Beispiel in deine Dokumente.
2. Clawd mit einem Doppelklick auf `Clawd.exe` starten.
3. Sagt Windows „Der Computer wurde durch Windows geschützt“, klick auf *Weitere Informationen* und
   dann auf *Trotzdem ausführen*. Das kommt bei Programmen ohne gekauftes Zertifikat.

Fehlt der Knopf *Trotzdem ausführen*, ist in Windows 11 die *Intelligente App-Steuerung* an. Sie kennt
keine Ausnahme für einzelne Programme. Solange sie an ist, läuft Clawd auf diesem PC nicht.

### Linux

Öffne ein Terminal in dem Ordner, in dem der Download liegt, und gib ein:

```bash
tar -xzf Clawd-linux-x64.tar.gz
./Clawd/clawd --install
```

Danach steht Clawd im Startmenü und startet von dort. Er liegt in deinem Benutzerordner unter
`~/.local/bin`, ein Passwort brauchst du nicht. Den entpackten Ordner kannst du löschen. Clawd ist eine
einzige Datei und braucht nichts Weiteres, egal welche Distribution du benutzt.

<details>
<summary><b>Was unter Wayland anders ist</b></summary>
<br>

Viele Linux-Desktops laufen heute mit Wayland. Dort dürfen Programme absichtlich nicht sehen, was andere
Programme machen. Clawd läuft über XWayland, das fast überall dabei ist, und kann ein paar Dinge nicht:

- Er läuft unten am Bildschirmrand, aber nur auf den Fenstern älterer Programme (X11).
- Er schaut dem Mauszeiger nur hinterher, wenn der über ihm oder über so einem Fenster ist.
- Er versteckt sich nicht vor jedem Video oder Spiel im Vollbild.
- Dass du weg bist und er ein Nickerchen machen kann, merkt er nur unter GNOME.

Auf manchen Systemen kannst du beim Anmelden statt Wayland „X11“ oder „Xorg“ wählen. Dann kann er alles.

</details>

### Nach dem Start

Clawd fällt oben ins Bild und landet unten am Bildschirmrand. Dazu gehört ein kleines oranges Symbol:
auf dem Mac oben in der Menüleiste, unter Windows neben der Uhr. Siehst du es dort nicht, steckt es
hinter dem kleinen Pfeil **^** und lässt sich von da auf die Taskleiste ziehen. Unter Linux steht es in
der Leiste mit den anderen Symbolen, bei GNOME nur mit der Erweiterung *AppIndicator* (Ubuntu hat sie
schon). Ohne Symbol öffnest du das Menü mit einem Rechtsklick auf Clawd.

In seinem Menü schaltest du zwei Dinge ein, wenn du sie haben möchtest:

- *Beim Anmelden starten*: Clawd ist nach jedem Anmelden von selbst da.
- *Bei Claude Code mitdenken*: Er zeigt, was Claude gerade tut.

### Neue Version

Clawd im Menü beenden, die alte `Clawd.app` oder `Clawd.exe` durch die neue ersetzen und wieder starten.
Deine Einstellungen bleiben. Auf dem Mac brauchst du dabei noch einmal *Dennoch öffnen*. Unter Linux gibst
du nach dem Beenden dieselben zwei Zeilen ein wie beim ersten Mal.

<details>
<summary><b>Du hast Clawd früher selbst mit <code>build.sh</code> gebaut?</b></summary>
<br>

Nimm im Menü des alten Clawd den Haken bei *Beim Anmelden starten* weg, beende ihn und ersetze ihn in den
Programmen durch den neuen. Anzahl, Größe und Schalter übernimmt der neue, und bei Claude Code denkt er
gleich wieder mit. Den Haken beim Anmelden setzt du danach neu.

</details>

## Bedienung

<p align="center">
  <img src="assets/bedienung.png" width="480" alt="Zwei Szenen: Clawd freut sich mit einem Herz, als er angeklickt wird, und strampelt mit einem „!“, als er hochgehoben wird">
</p>

| Aktion | Was passiert |
| --- | --- |
| Klicken | Er freut sich und hüpft, ein Herz steigt auf. Schläft er, wacht er auf. |
| Ziehen | Du hebst ihn hoch und er strampelt. Lässt du los, fällt er. |
| Mit Schwung loslassen | Er fliegt und prallt an den Bildschirmrändern ab. |
| Rechtsklick (auf dem Mac auch ctrl-Klick) | Das Menü geht auf, dasselbe wie am orangen Symbol. |

Im Menü kannst du

- weitere Clawds holen, wegschicken, schlafen legen, wecken oder zu dir rufen,
- die Größe wählen: Klein, Mittel oder Groß,
- *Auf Fenstern laufen*, *Gedankenblasen*, *Bei Claude Code mitdenken* und *Beim Anmelden starten*
  ein- und ausschalten,
- Clawd beenden.

Anzahl, Größe und Schalter merkt er sich. Ohne *Gedankenblasen* behält er alle Sprüche für sich.

Clawd stört nicht beim Arbeiten: Du tippst einfach in deiner App weiter, auch wenn du ihn anklickst, und
nur die Figur selbst fängt Klicks ab. Läuft vorne ein Spiel oder Video im Vollbild, siehst du ihn so
lange nicht.

## Mitdenken bei Claude Code

Sobald Claude Code arbeitet, im Terminal oder in der Claude-App, setzt Clawd sich hin und denkt mit.
Dafür muss im Menü der Haken bei *Bei Claude Code mitdenken* gesetzt sein.

<p align="center">
  <img src="assets/claude.png" width="720" alt="Drei Szenen: Clawd denkt mit „✻ Führt Befehl aus…“, winkt mit einem „!“ und „Claude braucht dich!“ und freut sich mit einem Herz über „Fertig!“">
</p>

| Claude … | Clawd |
| --- | --- |
| liest, schreibt oder ändert Dateien | `✻ Liest…`, `✻ Schreibt…` |
| führt einen Befehl aus | `✻ Führt Befehl aus…` |
| sucht, surft im Netz, plant | `✻ Sucht…`, `✻ Surft…`, `✻ Plant…` |
| denkt nach | ein Denkwort wie `✻ Pondering…` oder `✻ Grübelt…` |
| braucht dich | steht auf und winkt: „Claude braucht dich!“ |
| ist fertig | hüpft vor Freude, mit Herz: „Fertig!“ |

- Laufen mehrere Claude-Sitzungen, denkt er mit, solange eine davon arbeitet.
- Schläft er, weil du weg bist, und Claude legt los, wacht er auf. Hast du ihn selbst schlafen gelegt,
  schläft er weiter.
- Bei Fragen von Claude winkt er immer. Bei Erlaubnis-Abfragen hängt es davon ab, ob Claude Code ihm
  dafür Bescheid gibt.
- Brichst du Claude mit Esc ab, merkt er das nicht. Er hört dann nach 10 bis 30 Minuten auf, oder sobald
  Claude das nächste Mal fertig wird.

<details>
<summary><b>Was dabei auf deinem Computer passiert</b></summary>
<br>

Setzt du den Haken, trägt Clawd in deine Claude-Code-Einstellungen (`.claude/settings.json` in deinem
Benutzerordner) ein paar kleine Einträge („Hooks“) ein. Sie geben ihm bei jedem Schritt kurz Bescheid.
Alles andere in der Datei bleibt, wie es ist, und vor der ersten Änderung legt er daneben eine Sicherung
an: `settings.json.clawd-backup`.

Clawd behält nur, *was* Claude tut (zum Beispiel „liest“), nie deine Nachrichten, Dateien oder Befehle.
Gespeichert wird davon nichts.

Nimmst du den Haken weg, verschwinden die Einträge wieder. Läuft Clawd nicht oder ist er gelöscht, tun sie
nichts und bremsen Claude nicht.

</details>

## Entfernen

Auf Mac und Windows:

1. Im Menü die Haken bei *Bei Claude Code mitdenken* und *Beim Anmelden starten* wegnehmen und Clawd
   beenden.
2. Auf dem Mac `Clawd.app` aus den Programmen in den Papierkorb ziehen, unter Windows den Ordner mit
   `Clawd.exe` löschen.

Unter Linux beendest du Clawd im Menü und gibst im Terminal `~/.local/bin/clawd --uninstall` ein. Das
erledigt alles auf einmal, auch die Einstellungen.

Soll gar nichts übrig bleiben, lösch auch seine Einstellungen und die Sicherung im Ordner `.claude`:

- Mac: `~/Library/Application Support/Clawd`
- Windows: `%APPDATA%\Clawd`
- Sicherung: `settings.json.clawd-backup`

## Selbst bauen

Clawd ist in Rust geschrieben, der Code liegt im Ordner [`rust`](rust). Du brauchst
[Rust](https://rustup.rs), auf dem Mac dazu die *Xcode Command Line Tools* (`xcode-select --install`) und
unter Windows die *Visual Studio Build Tools* mit C++. Unter Linux genügt Rust; für die Tests kommen `xvfb`
und `dbus` dazu. Die Dateien zum Herunterladen baut GitHub automatisch aus genau diesem Code.

| Befehl im Ordner `rust` | Was er tut |
| --- | --- |
| `cargo run --release` | baut Clawd und startet ihn |
| `cargo test` | prüft, ob noch alles stimmt |
| `cargo run --release -- --debug` | schreibt ins Terminal, was er gerade tut |
| `cargo run --release -- --selftest` | probiert alles einmal aus |
| `cargo run --release -- --render-sheet posen.png` | zeichnet alle Posen in ein Bild |
| `./pack.sh` | packt auf dem Mac nach `cargo build --release` die ZIP-Datei |
| `powershell -ExecutionPolicy Bypass -File pack.ps1` | dasselbe unter Windows |
| `./pack-linux.sh` | dasselbe unter Linux; wie man dafür baut, steht oben in der Datei |

Die erste Mac-App steckt in einer einzigen Swift-Datei, [`Clawd.swift`](Clawd.swift). Sie ist das Vorbild
für alles hier und lässt sich weiter bauen: `./build.sh --install` legt sie in die Programme und startet sie.

## Lizenz

Clawd steht unter der [MIT-Lizenz](LICENSE): Jeder darf den Code frei benutzen, verändern und weitergeben,
solange der Lizenzhinweis dabei bleibt. In Clawd stecken außerdem freie Bausteine anderer und die Schrift
JetBrains Mono; ihre Lizenzen stehen in der [Übersicht](rust/LIZENZEN.txt) und liegen jedem Download bei.

„Claude“ und „Claude Code“ sind Marken von Anthropic.
