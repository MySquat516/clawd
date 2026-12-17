# Clawd – dein kleiner Claude-Code-Kumpel für den Mac-Schreibtisch

Clawd ist das orange Pixel-Wesen aus dem Startbildschirm von Claude Code. Er läuft
unten am Bildschirmrand herum, klettert auf Fenster, schläft ein, wenn du weg bist, und
denkt mit, während Claude Code für dich arbeitet.

Ein inoffizielles Fan-Projekt, nicht von Anthropic.

## Installieren

Du brauchst einen Mac mit Apple-Chip (M1 oder neuer), macOS 13 oder neuer und die
Xcode Command Line Tools (`xcode-select --install`).

```bash
git clone https://github.com/MySquat516/clawd.git
cd clawd
./build.sh --install
```

Das baut Clawd, legt ihn in den Programme-Ordner und startet ihn. Soll er bei Claude Code
mitdenken, schalte das einmal ein (mehr dazu unter *Mitdenken bei Claude Code*):

```bash
/Applications/Clawd.app/Contents/MacOS/Clawd --claude-hooks an
```

## Starten

Nach dem Installieren liegt Clawd in deinem **Programme**-Ordner.
Von Hand startest du ihn über Launchpad, Spotlight (*Clawd*) oder im Terminal:

```bash
open /Applications/Clawd.app
```

Er fällt dann oben unter der Menüleiste heraus und landet unten am Bildschirmrand.
Clawd hat kein Dock-Symbol, sondern ein kleines oranges Symbol oben in der Menüleiste.

## Was er macht

- läuft herum, bleibt stehen, schaut sich um, setzt sich hin, hüpft und winkt (manchmal mit
  einem Gruß wie „Moin!“, „Servus!“ oder „Ahoi!“)
- blinzelt und **schaut deinem Mauszeiger hinterher**, wenn der in der Nähe ist
- denkt manchmal laut nach, mit dem Claude-Code-Kringel: `✻ Pondering…`, `✻ Wizarding…`
  oder auf Deutsch `✻ Tüftelt…`
- schläft ein, wenn 2½ Minuten lang weder du noch Claude etwas getan habt (z z z), und wacht
  auf, wenn du zurück bist oder Claude loslegt
- landet auf den **Titelleisten von Fenstern**, läuft darauf entlang, fährt mit, wenn du das
  Fenster verschiebst, und fällt herunter, wenn es verschwindet (bei Vollbild-Fenstern ist
  über der Titelleiste kein Platz, dann bleibt er unten)

## Mitdenken bei Claude Code

Sobald Claude Code arbeitet, im Terminal oder in der Claude-App, setzt Clawd sich hin und
denkt mit. In seiner Blase dreht sich der Claude-Kringel, daneben steht, was Claude gerade tut:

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

**Wie er davon erfährt:** `Clawd --claude-hooks an` (siehe *Installieren*) trägt in deine
Claude-Code-Einstellungen (`~/.claude/settings.json`) ein paar kleine Einträge („Hooks“) ein,
die Clawd bei jedem Schritt kurz Bescheid geben. Alles andere in der Datei bleibt, wie es ist.
Davon behält er nur, *was* Claude tut (zum Beispiel „liest“), nie deine Nachrichten,
Dateien oder Befehle, und gespeichert wird nichts. Läuft Clawd nicht oder ist er gelöscht,
tun die Einträge nichts und bremsen Claude nicht. Vor der ersten Änderung legt er eine
Sicherung an: `~/.claude/settings.json.clawd-backup`.

Gut zu wissen:
- Bei Fragen von Claude winkt er auf jeden Fall. Ob er auch bei Erlaubnis-Abfragen winkt, hängt
  davon ab, ob Claude Code dafür Bescheid gibt; das ließ sich noch nicht live ausprobieren.
- Brichst du Claude mit Esc ab, bekommt Clawd das nicht mit. Er hört dann nach spätestens 10
  bis 30 Minuten von selbst auf, oder sobald Claude das nächste Mal fertig wird.

## Bedienung

| Aktion | Was passiert |
| --- | --- |
| **Klicken** | Er freut sich, hüpft, ein Herz steigt auf: „Hihi!“, „Das kitzelt!“ … |
| **Klicken, während er schläft** | Er wacht auf: „Gääähn…“, „Ich hab nicht geschlafen!“ … |
| **Ziehen** | Hochheben, er strampelt („Huch!“, „Lass mich runter!“); loslassen lässt ihn fallen |
| **Ziehen und schwungvoll loslassen** | Werfen! „Wuiii!“ Er prallt an den Bildschirmrändern ab |
| *(nach einer harten Landung)* | „Uff!“, „Autsch!“, „Nochmal!“ … |
| **Rechtsklick** (oder ctrl-Klick) | Menü direkt an der Figur |
| **Menüleisten-Symbol** | Gleiches Menü |

Im Menü: **Neuer Clawd** (bis zu einer ganzen Bande), wegschicken, alle schlafen legen
oder aufwecken, **zu mir rufen** (falls einer verloren geht), *Auf Fenstern laufen*,
*Gedankenblasen* und *Bei Claude Code mitdenken* an/aus, **Größe** (Klein / Mittel / Groß),
*Beim Anmelden starten* an/aus und **Clawd beenden**.
Anzahl, Größe und Schalter merkt er sich bis zum nächsten Start.

Ist *Gedankenblasen* aus, behält er alle Sprüche für sich.

Clawd klaut nie den Fokus: Du tippst einfach in deiner App weiter, auch wenn du ihn anklickst.
Nur die Figur selbst fängt Klicks ab, der Rest des Bildschirms bleibt bedienbar.

## Bei jedem Login starten

Im Clawd-Menü den Haken bei **Beim Anmelden starten** setzen (oder wieder wegnehmen).
Abschalten geht auch unter Systemeinstellungen → Allgemein → Anmeldeobjekte.

## Ganz loswerden

1. Die Claude-Code-Einträge entfernen (am besten zuerst, solange die App noch da ist):

   ```bash
   /Applications/Clawd.app/Contents/MacOS/Clawd --claude-hooks aus
   ```

   Nur Clawds eigene Einträge verschwinden, alles andere in den Einstellungen bleibt, wie es ist.
   Vergisst du das, ist es auch nicht schlimm: Ohne Clawd tun die Einträge einfach nichts.
2. Im Menü den Haken bei **Beim Anmelden starten** entfernen und **Clawd beenden**.
3. `Clawd.app` aus dem Programme-Ordner in den Papierkorb ziehen. Die Sicherung
   `~/.claude/settings.json.clawd-backup` kannst du dann auch löschen.

## Selbst bauen oder ändern

Alles steckt in einer Datei, `Clawd.swift`. Neu bauen (braucht nur die Xcode Command Line Tools):

```bash
./build.sh
```

Mit `./build.sh --install` ersetzt das Skript danach auch die App im Programme-Ordner und
startet Clawd neu.

Für Neugierige: `Clawd.app/Contents/MacOS/Clawd --debug` schreibt ins Terminal, was er gerade
tut, und `--render-sheet posen.png` zeichnet alle Posen in ein Bild.
`--claude-hooks status` zeigt, ob die Claude-Code-Einträge drin sind (`an` / `aus` schaltet sie),
`--unittest` und `--selftest` prüfen, ob noch alles stimmt.

## Lizenz

Clawd steht unter der MIT-Lizenz (siehe [LICENSE](LICENSE)): Jeder darf den Code frei benutzen,
verändern und weitergeben, auch in eigenen Projekten, solange der Lizenzhinweis dabei bleibt.
„Claude“ und „Claude Code“ sind Marken von Anthropic.
