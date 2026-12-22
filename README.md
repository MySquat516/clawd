<p align="center">
  <img src="assets/icon.png" width="128" height="128" alt="">
</p>

<h1 align="center">Clawd</h1>

<p align="center">
  <b>Dein kleiner Claude-Code-Kumpel für den Schreibtisch, auf Mac und Windows</b>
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
  <a href="LICENSE"><img src="https://img.shields.io/badge/Lizenz-MIT-D97757" alt="Lizenz: MIT"></a>
</p>

<p align="center">
  <img src="assets/szenen.png" width="720" alt="Drei Szenen: Clawd denkt nach mit der Blase „✻ Pondering…“, winkt mit „Moin!“ und schläft mit kleinen z über dem Kopf">
</p>

<p align="center"><sub>Ein inoffizielles Fan-Projekt, nicht von Anthropic.</sub></p>

## 🐾 Was er macht

- 🚶 **Läuft herum**, bleibt stehen, schaut sich um, setzt sich hin, hüpft und winkt, manchmal
  mit einem Gruß wie „Moin!“, „Servus!“ oder „Ahoi!“
- 👀 **Schaut deinem Mauszeiger hinterher**, wenn der in der Nähe ist, und blinzelt
- 💭 **Denkt laut nach**, mit dem Claude-Code-Kringel: `✻ Pondering…`, `✻ Wizarding…` oder auf
  Deutsch `✻ Tüftelt…`
- 😴 **Schläft ein**, wenn 2½ Minuten lang weder du noch Claude etwas getan habt, und wacht auf,
  wenn du zurück bist oder Claude loslegt
- 🪟 **Läuft auf Fenstern**: Er landet auf ihren Titelleisten, läuft darauf entlang, fährt mit,
  wenn du ein Fenster verschiebst, und fällt herunter, wenn es verschwindet. Bei
  Vollbild-Fenstern ist über der Titelleiste kein Platz, dann bleibt er unten.
- 🤝 **Denkt bei Claude Code mit**: Solange Claude arbeitet, sitzt er da und denkt mit. Braucht
  Claude dich, winkt er, und ist Claude fertig, freut er sich
  ([mehr dazu](#-mitdenken-bei-claude-code))
- 👆 **Lässt sich anklicken, hochheben und werfen** ([so geht’s](#-bedienung))

<details>
<summary><b>Alle Posen ansehen</b></summary>
<br>
<p align="center">
  <img src="assets/posen.png" width="720" alt="Alle 16 Posen von Clawd mit Namen: stehen, drei Laufschritte, blinzeln, schaut links, schaut hoch, sitzen, schlafen, landen, hüpfen, fallen, getragen, winken, aufwachen und denkt mit">
</p>
</details>

## 📦 Installieren

### Windows

Du brauchst Windows 10 oder 11, sonst nichts.

1. **[Clawd für Windows herunterladen](https://github.com/MySquat516/clawd/releases/latest/download/Clawd-windows-x64.zip)**.
   Hat dein PC einen ARM-Prozessor (zum Beispiel Snapdragon), nimm
   [diese Datei](https://github.com/MySquat516/clawd/releases/latest/download/Clawd-windows-arm64.zip).
2. Rechtsklick auf die ZIP-Datei → *Alle extrahieren*. Leg den Ordner dorthin, wo er bleiben darf,
   zum Beispiel in deine Dokumente.
3. Doppelklick auf `Clawd.exe`.

> [!NOTE]
> **„Der Computer wurde durch Windows geschützt“?** Das zeigt Windows bei Programmen, die kein
> gekauftes Zertifikat haben. Klick auf *Weitere Informationen* und dann auf *Trotzdem ausführen*.
> Der ganze Code steht offen hier, und die ZIP-Datei baut GitHub automatisch daraus.
>
> Fehlt der Knopf *Trotzdem ausführen*, ist in Windows 11 die *Intelligente App-Steuerung* an. Sie
> kennt keine Ausnahme für einzelne Programme. Solange sie an ist, läuft Clawd auf diesem PC nicht.

**Neue Version:** Clawd im Menü beenden, die alte `Clawd.exe` durch die neue ersetzen und wieder
starten. Deine Einstellungen bleiben.

### Mac

Du brauchst einen Mac mit Apple-Chip (M1 oder neuer) und macOS 13 oder neuer, sonst nichts.

1. **[Clawd für den Mac herunterladen](https://github.com/MySquat516/clawd/releases/latest/download/Clawd-macos-arm64.zip)**
   und die ZIP-Datei mit einem Doppelklick entpacken (Safari macht das oft schon selbst).
2. `Clawd.app` in den Ordner **Programme** ziehen. Aus dem Ordner *Downloads* heraus geht nicht alles.
3. Doppelklick auf Clawd. Beim ersten Mal hält macOS ihn auf, siehe unten.

> [!NOTE]
> **macOS will Clawd nicht öffnen?** Das passiert bei Apps ohne bezahltes Entwicklerkonto bei Apple. Schließ
> die Meldung mit *Fertig* (nicht *In den Papierkorb legen*) und öffne *Systemeinstellungen → Datenschutz &
> Sicherheit*. Scroll nach unten bis zu Clawd, klick auf *Dennoch öffnen* und bestätige es. Der Knopf steht
> dort etwa eine Stunde lang. Danach startet Clawd ganz normal.
> Der ganze Code steht offen hier, und die ZIP-Datei baut GitHub automatisch daraus.

**Neue Version:** Clawd im Menü beenden, die alte `Clawd.app` in den Programmen durch die neue ersetzen und
wieder starten. Deine Einstellungen bleiben. *Dennoch öffnen* fragt macOS dabei noch einmal.

<details>
<summary><b>Du hast Clawd früher selbst mit <code>build.sh</code> gebaut?</b></summary>
<br>

Nimm im Menü des alten Clawd den Haken bei *Beim Anmelden starten* weg, beende ihn und ersetze ihn in den
Programmen durch den neuen. Anzahl, Größe und Schalter übernimmt der neue, und bei Claude Code denkt er
gleich wieder mit. Den Haken beim Anmelden setzt du danach neu.

</details>

> [!TIP]
> Soll er auch bei Claude Code mitdenken? Setz im Menü den Haken bei *Bei Claude Code mitdenken*
> (mehr dazu unter [Mitdenken bei Claude Code](#-mitdenken-bei-claude-code)).

## 🚀 Starten

**Windows:** Doppelklick auf `Clawd.exe`. Er fällt oben ins Bild und landet unten am Bildschirmrand.
In der Taskleiste hat er kein Fenster, dafür ein kleines oranges Symbol neben der Uhr. Siehst du es
nicht, steckt es hinter dem kleinen Pfeil **^**. Von dort kannst du es auf die Taskleiste ziehen,
dann bleibt es sichtbar.

**Mac:** Doppelklick auf Clawd im Ordner **Programme**, oder such ihn mit Spotlight (*Clawd*).
Er fällt oben unter der Menüleiste heraus und landet unten am Bildschirmrand. Ein Dock-Symbol
hat er nicht, dafür ein kleines oranges Symbol oben in der Menüleiste.

**Bei jedem Login starten:** Im Clawd-Menü den Haken bei *Beim Anmelden starten* setzen (oder
wieder wegnehmen). Abschalten geht auch unter Windows bei Einstellungen → Apps → Autostart und auf
dem Mac unter Systemeinstellungen → Allgemein → Anmeldeobjekte.

## 🧠 Mitdenken bei Claude Code

Sobald Claude Code arbeitet, im Terminal oder in der Claude-App, setzt Clawd sich hin und denkt
mit. In seiner Blase dreht sich der Claude-Kringel, daneben steht, was Claude gerade tut.

<p align="center">
  <img src="assets/claude.png" width="720" alt="Drei Szenen: Clawd denkt mit „✻ Führt Befehl aus…“, winkt mit einem „!“ und „Claude braucht dich!“ und freut sich mit einem Herz über „Fertig!“">
</p>

| Claude … | Clawd |
| --- | --- |
| liest Dateien | sitzt und denkt: `✻ Liest…` |
| schreibt oder ändert Dateien | `✻ Schreibt…` |
| führt einen Befehl aus | `✻ Führt Befehl aus…` |
| sucht, surft im Netz, plant | `✻ Sucht…`, `✻ Surft…`, `✻ Plant…` |
| denkt nach | ein Denkwort wie `✻ Pondering…` oder `✻ Grübelt…` |
| braucht dich (Frage oder Erlaubnis) | steht auf, winkt mit „!“: *Claude braucht dich!*, *Du bist dran!* … |
| ist fertig | hüpft vor Freude, mit Herz: *Fertig!*, *Geschafft!*, *Tadaa!* … |

- Laufen mehrere Claude-Sitzungen, denkt er mit, solange irgendeine davon arbeitet.
- Solange Claude arbeitet, schläft er nicht ein. Startest du Claude zum Beispiel vom Handy aus,
  während er wegen deiner Abwesenheit schläft, wacht er auf. Hast du ihn selbst schlafen gelegt
  (*Alle schlafen legen*), schläft er weiter.
- Abschalten: im Menü **Bei Claude Code mitdenken** (Haken weg). Dann beachtet er Claude nicht.
  Das nimmt auch seine Einträge bei Claude Code wieder heraus.

> [!NOTE]
> **Wie er davon erfährt:** Setzt du den Haken, trägt Clawd in deine Claude-Code-Einstellungen
> (`.claude/settings.json` in deinem Benutzerordner) ein paar kleine Einträge („Hooks“) ein, die Clawd bei
> jedem Schritt kurz Bescheid geben. Alles andere in der Datei bleibt, wie es ist. Davon behält er nur, *was*
> Claude tut (zum Beispiel „liest“), nie deine Nachrichten, Dateien oder Befehle, und gespeichert wird nichts.
> Läuft Clawd nicht oder ist er gelöscht, tun die Einträge nichts und bremsen Claude nicht. Vor der ersten
> Änderung legt er daneben eine Sicherung an: `settings.json.clawd-backup`.

**Gut zu wissen**

- Bei Fragen von Claude winkt er auf jeden Fall. Ob er auch bei Erlaubnis-Abfragen winkt, hängt
  davon ab, ob Claude Code dafür Bescheid gibt; das ließ sich noch nicht live ausprobieren.
- Brichst du Claude mit Esc ab, bekommt Clawd das nicht mit. Er hört dann nach spätestens 10
  bis 30 Minuten von selbst auf, oder sobald Claude das nächste Mal fertig wird.

## 👆 Bedienung

<p align="center">
  <img src="assets/bedienung.png" width="480" alt="Zwei Szenen: Clawd freut sich mit einem Herz, als er angeklickt wird, und strampelt mit einem „!“, als er hochgehoben wird">
</p>

| Aktion | Was passiert |
| --- | --- |
| **Klicken** | Er freut sich, hüpft, ein Herz steigt auf: „Hihi!“, „Das kitzelt!“ … |
| **Klicken, während er schläft** | Er wacht auf: „Gääähn…“, „Ich hab nicht geschlafen!“ … |
| **Ziehen** | Hochheben, er strampelt („Huch!“, „Lass mich runter!“); loslassen lässt ihn fallen |
| **Ziehen und schwungvoll loslassen** | Werfen! „Wuiii!“ Er prallt an den Bildschirmrändern ab |
| *(nach einer harten Landung)* | „Uff!“, „Autsch!“, „Nochmal!“ … |
| **Rechtsklick** (auf dem Mac auch ctrl-Klick) | Menü direkt an der Figur |
| **Symbol** in der Menüleiste oder neben der Uhr | Gleiches Menü |

Im Menü findest du:

- **Neuer Clawd**, bis zu einer ganzen Bande
- einen Clawd **wegschicken**, alle **schlafen legen** oder **aufwecken**
- **Zu mir rufen**, falls einer verloren geht
- Schalter für *Auf Fenstern laufen*, *Gedankenblasen*, *Bei Claude Code mitdenken* und
  *Beim Anmelden starten*
- **Größe**: Klein, Mittel oder Groß
- **Clawd beenden**

Anzahl, Größe und Schalter merkt er sich bis zum nächsten Start. Ist *Gedankenblasen* aus,
behält er alle Sprüche für sich.

Clawd klaut nie den Fokus: Du tippst einfach in deiner App weiter, auch wenn du ihn anklickst.
Nur die Figur selbst fängt Klicks ab, der Rest des Bildschirms bleibt bedienbar. Läuft vorne ein
Spiel oder Video im Vollbild, siehst du ihn so lange nicht.

## 🧹 Ganz loswerden

1. Im Menü die Haken bei **Bei Claude Code mitdenken** und **Beim Anmelden starten** entfernen,
   dann **Clawd beenden**.
2. **Windows:** den Ordner mit `Clawd.exe` löschen. Seine Einstellungen liegen in `%APPDATA%\Clawd`, den
   Ordner kannst du auch löschen.
   **Mac:** `Clawd.app` aus den Programmen in den Papierkorb ziehen. Seine Einstellungen liegen in
   `~/Library/Application Support/Clawd`, den Ordner kannst du auch löschen.

Bei Claude Code verschwinden nur Clawds eigene Einträge, alles andere in den Einstellungen bleibt, wie
es ist. Vergisst du das, ist es auch nicht schlimm: Ohne Clawd tun die Einträge einfach nichts. Die
Sicherung `settings.json.clawd-backup` im Ordner `.claude` kannst du am Ende auch löschen.

## 🔧 Selbst bauen oder ändern

Clawd ist in Rust geschrieben und liegt im Ordner [`rust`](rust). Du brauchst [Rust](https://rustup.rs),
unter Windows dazu die *Visual Studio Build Tools* mit C++, auf dem Mac die *Xcode Command Line Tools*
(`xcode-select --install`).

| Befehl (im Ordner `rust`) | Was er tut |
| --- | --- |
| `cargo build --release` | baut das Programm nach `target/release` |
| `cargo test` | prüft, ob noch alles stimmt |
| `./pack.sh` | packt auf dem Mac `Clawd.app` und die ZIP-Datei nach `target/pack` |
| `powershell -ExecutionPolicy Bypass -File pack.ps1` | packt die ZIP-Datei für Windows |

**Die erste Mac-App** steckt in einer einzigen Swift-Datei, [`Clawd.swift`](Clawd.swift). Sie ist das Vorbild
für alles hier und lässt sich weiter bauen: `./build.sh` baut sie in diesem Ordner, `./build.sh --install`
legt sie in die Programme und startet sie.

**Befehle:** `Clawd` steht für `Clawd.app/Contents/MacOS/Clawd` oder `.\Clawd.exe`.

| Befehl | Was er tut |
| --- | --- |
| `Clawd --debug` | schreibt ins Terminal, was er gerade tut |
| `Clawd --render-sheet posen.png` | zeichnet alle Posen in ein Bild; daraus stammen die Bilder hier |
| `Clawd --claude-hooks status` | zeigt, ob die Claude-Code-Einträge drin sind (`an` / `aus` schaltet sie) |
| `Clawd --selftest` | probiert alles einmal aus |

## 📄 Lizenz

Clawd steht unter der [MIT-Lizenz](LICENSE): Jeder darf den Code frei benutzen, verändern und
weitergeben, auch in eigenen Projekten, solange der Lizenzhinweis dabei bleibt.
„Claude“ und „Claude Code“ sind Marken von Anthropic.

In Clawd stecken außerdem freie Bausteine anderer und die Schrift JetBrains Mono. Ihre Lizenzen liegen bei
([Übersicht](rust/LIZENZEN.txt)): unter Windows im Ordner `Lizenzen`, auf dem Mac in `Clawd.app`
(Rechtsklick → *Paketinhalt zeigen* → `Contents/Resources/Lizenzen`).
