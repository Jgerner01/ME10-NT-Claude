# ME10-NT

Nachbau der wichtigsten 2D-Funktionen von HP ME10 (Zeichnen, Ändern, Bemaßen) in Rust mit eframe/egui.

- Speichern: DXF (R12, ASCII)
- Lesen: DXF und ME10-Modelldateien (`.mi`)

## Anleitungen

- [Schnelleinstieg](anleitung/ME10-NT-Schnelleinstieg.docx): in etwa zehn Schritten zur ersten gedruckten Zeichnung
- [Handbuch](anleitung/ME10-NT-Handbuch.docx): alle Funktionen mit Bildern

Im Programm lassen sich beide unter *Hilfe → Info* herunterladen (aus dem neuesten Release; Zielordner: *Einstellungen → Allgemein*).
Code: `src/manual.rs`.

## In Visual Studio Code arbeiten

1. Ordner `app` (oder die Datei `me10-nt.code-workspace`) in VS Code öffnen.
2. Empfohlene Erweiterungen installieren (rust-analyzer, CodeLLDB oder C/C++).
3. Rust muss installiert sein (<https://rustup.rs>).
4. `Strg+Umschalt+B` = bauen, `F5` = starten mit Debugger.
   Weitere Aufgaben: `Strg+Umschalt+P` → *Tasks: Run Task* (Starten, Tests, Bildschirmfoto).

Per Kommandozeile: `cargo run`, `cargo run -- beispiele/demo.dxf`, `cargo test`.
Bildschirmfoto für Prüfungen: `cargo run -- --screenshot shots/now.png`.

## Aufbau

| Datei | Inhalt |
|---|---|
| `src/main.rs` | Start, Fenster, Option `--screenshot` |
| `src/app.rs` | Zustand, Befehle, Eingabe |
| `src/draw.rs` | Zeichenfläche, Fangen, Vorschau |
| `src/menu.rs` | rechtes Menü im ME10-Stil |
| `src/modify.rs` | Ändern (Verschieben, Kopieren, Dehnen, ...) |
| `src/ui.rs` | Menüleiste, Layerfeld, Dialoge |
| `src/model.rs` | Elemente, Layer, Bemaßungsgeometrie |
| `src/dxf.rs`, `src/mi.rs` | Dateiformate |
| `MECHANICS.md`, `mechanics.json` | Regeln und Werte aus dem Original |
| `beispiele/` | Beispielzeichnung |

## Versionen und Update

Das Programm sucht beim Start in den GitHub-Releases nach einer neueren Version (auch über *Hilfe → Nach Updates suchen*).
Geladen wird erst auf Knopfdruck, geprüft über SHA-256; die alte EXE bleibt in `_vorherige_Version`.

Neue Version veröffentlichen:

1. `version` in `Cargo.toml` erhöhen.
2. `pwsh -File tools\Release-Paket.ps1`
3. GitHub-Release mit Tag `v<Version>` anlegen und die Dateien dieser Version aus `dist` anhängen: ZIP und Prüfsumme (mit und
   ohne Versionsnummer), `ME10-NT-Starter.exe` und beide Anleitungen (`*.docx`). Fehlen die Anleitungen, scheitert ihr
   Download im Programm.

## Starter

`starter/` ist ein kleines Programm zum Weitergeben: Es lädt die neueste Version aus dem Release, prüft sie, installiert sie nach `%LOCALAPPDATA%\Programs\ME10-NT` und legt eine Desktop-Verknüpfung an.

## Dateien und Einstellungen

- Gespeichert wird immer als DXF; MI-Dateien (meist ohne Endung) werden nur gelesen.
- Vor Beenden, Neu und Öffnen fragt das Programm bei ungespeicherter Zeichnung nach.
- Die zuletzt benutzte Zeichnung wird beim Start geladen.
- *Datei → Einstellungen* speichert Vorgaben in `%APPDATA%\ME10-NT\einstellungen.json` (Code: `src/settings.rs`).

## Versionen

Beim Speichern wird der bisherige Stand fortlaufend nummeriert ins Versionsverzeichnis kopiert
(*Datei → Einstellungen*; Vorgabe `Versionen` neben dem Zeichnungsverzeichnis, sonst `Dokumente\ME10-NT\Versionen`).
*Datei → Versionen …* öffnet ältere Stände. Code: `src/versions.rs`.

## Maßstab und Druck

Gezeichnet wird 1:1 in Millimetern. Texte, Maße und Schraffurabstände werden in mm auf dem Papier angegeben.
Maßstab 1:N und Blatt (A4 bis A0 oder frei) stehen in der Statuszeile und werden in der DXF gespeichert.
*Datei → Drucken (PDF)* erzeugt ein maßstäbliches PDF (beim Drucken „Tatsächliche Größe“ wählen).
Bei MI-Dateien wird der Maßstab geschätzt. Code: `src/scale.rs`, `src/print.rs`.

## Rahmen und Beschriftungsfeld

- Rahmen mit 15 mm Abstand links, sonst 10 mm, Strichstärke 0,7 mm. Er bleibt beim Zeichnen liegen;
  *Blatt verschieben* und *Blatt zentrieren* stehen in der Statuszeile.
- Beschriftungsfeld rechts unten: Kunde, Benennung, Datum, Ersteller, Maßstab, Format, Version, Zeichnungsname,
  Unter der Rahmenlinie stehen Copyright-Zeile und vollständiger Dateipfad. Angaben unter *Datei → Beschriftung*.
- Die Kundendaten kommen aus `kunde.txt` im Ordner der Zeichnung oder darüber (bis zum Zeichnungsverzeichnis):

```
Name: Familie Muster
Strasse: Musterweg 1
Ort: 92334 Berching
Auftrag: 2026-117
```

- Rahmen und Feld stehen auch in der DXF (Layer `ME10NT_RAHMEN`).
- Alle Maße, Strichstärken, Schrifthöhen und Texte sind unter *Datei → Einstellungen* änderbar.
- Zeichnungsschrift ist `isocpeur.ttf`, falls auf dem PC installiert (sie wird nicht mitgeliefert), sonst die Standardschrift.

Code: `src/frame.rs`, `src/font.rs`, `src/prefs_ui.rs`.

### Rahmen als eigener Layer

Nach dem ersten Speichern und nach Änderungen an der Beschriftung bietet das Programm an, Rahmen und Feld als
bearbeitbare Linien und Texte auf den Layer `Rahmen` zu übernehmen (auch über *Datei → Rahmen in Layer übernehmen*).
Ist der Layer schon belegt, stehen *Überschreiben* und *Neuer Layer* zur Wahl. Der übernommene Rahmen ersetzt den
automatischen, wandert mit dem Blatt und wächst beim Maßstabswechsel mit; seine Angaben ändern sich nicht von selbst.
Werden seine Elemente gelöscht, erscheint wieder der automatische Rahmen. Code: `src/adopt.rs`.

## Bedienung mit der Maus

- **Beschriftungsfeld:** Das Häkchen in der Statuszeile schaltet es je Zeichnung an und ab. Ohne gewähltes Werkzeug
  öffnet ein Klick auf *Kunde*, *Benennung* oder *Ersteller* die Eingabe. Kundendaten werden dabei in `kunde.txt`
  geschrieben (eigene Zeilen darin bleiben erhalten).
- **Blattlage:** *Blatt verschieben* – ziehen, auf einen Punkt klicken (linke untere Blattecke) oder X/Y eintippen.
- **Texte verschieben:** Ohne Werkzeug oder mit *Text* einen Text oder Maßtext mit gedrückter Maustaste ziehen. Die
  Maßzahl rastet nahe ihrer automatischen Lage wieder ein; neben die Maßlinie geschoben, wird diese verlängert.
  *Ortho* hält die Bewegung waagerecht oder senkrecht.
- **Texte:** Mit dem Werkzeug *Text* einen vorhandenen Text anklicken: Er hängt an der Maus, das Mausrad wählt die
  Höhe (1,8 / 2,5 / 3,5 / 5 / 7 / 10 / 14 / 20 mm, einstellbar), der nächste Klick setzt ihn ab. Code: `src/interact.rs`.

## Ändern

- **Auswählen:** Ohne Befehl (*AUSWAHL*) Elemente anklicken oder ein Fenster aufziehen (links→rechts = ganz im Fenster,
  rechts→links = berührt). Das Mausrad zoomt dabei. *Umschalt* hält das Fenster fest: Die Maustaste darf losgelassen,
  gezoomt und mit der mittleren Taste verschoben werden. Ohne *Umschalt* hängt der Endpunkt wieder an der Maus, ein
  Klick schließt ab. *ALLES* oder `Strg+A` wählt alles außer Hilfslinien, Rechtsklick oder *Aufheben* hebt auf.
- **Verschieben:** Ein gewähltes Element mit gedrückter Maustaste ziehen – die ganze Auswahl wandert mit. Genau geht es
  mit *BEWEGEN* über Bezugs- und Zielpunkt oder `@dx,dy`.
- **Anschluss:** Punkte, die mit einem bewegten Punkt zusammenfallen, gehen mit. Linien und Rechtecke, die mitten auf
  einer bewegten Kante anliegen, werden in ihrer Richtung länger oder kürzer; Maße folgen.
- **MASSSTAB:** Auswahl, Nullpunkt (bleibt fest; Klick, `x;y` oder *Mitte*), dann Faktor `2`, `0,5`, `1:2`, `150%`
  oder zwei Bezugspunkte. Maße zeigen danach die neuen Werte.
- **AUFLÖSEN** macht aus Rechtecken und Polylinien einzelne Linien, **AUF LAYER** legt die Auswahl auf den aktuellen Layer.

- **ECKE, RUNDUNG, FASE:** Zwei Linien oder Rechteckseiten an den Teilen anklicken, die bleiben. Radius bzw. Fase vorher
  eintippen. Ein abgerundetes Rechteck wird dabei in Linien aufgelöst, eine Fase bleibt im Rechteck.
- **STUTZEN, VERLÄNGERN:** Erst die Begrenzung, dann das Element anklicken: Linien, Linienzüge und Bögen; Stutzen auch
  für Rechtecke und Kreise (zwei Schnittpunkte nötig).
- **REIHE:** Auswahl, Bezugspunkt, dann Lage des zweiten Elements oder Abstand (Lochreihe: `32`). *Anzahl* zählt das
  Original mit; mit *Gesamtlänge* bestimmt der zweite Punkt das letzte Element.
- **EIGENSCH** oder Doppelklick: Layer, Farbe, Text, Schrifthöhe, Maßtext, Pfeile, Radius und Schraffur der Auswahl.

Code: `src/modify.rs`, `src/corner.rs`, `src/props.rs`. Vorgaben: *Einstellungen → Allgemein*.

## Fang

*Fang (F3)* fängt End-, Mittel- und Schnittpunkte. Der *Linienfang* (Häkchen daneben, Kurzbefehl `LF`) fängt zusätzlich
jeden Punkt auf Linien, Rechteckseiten und Hilfslinien; ausgezeichnete Punkte haben Vorrang. Ein gelbes Quadrat zeigt
einen solchen Punkt, ein gelbes Kreuz „irgendwo auf der Linie“. Mit *Ortho* wird dort gefangen, wo die waagerechte oder
senkrechte Richtung die Linie trifft. Kreise und Bögen fängt der Linienfang nicht. Startzustand und Fangbereich:
*Einstellungen → Allgemein*.

## Layer

Ein Klick auf das Farbfeld eines Layers öffnet die Farbtafel. Die gewählte Farbe gilt für den Layer und seinen ganzen
Inhalt; Elemente mit eigener Farbe werden zurückgesetzt. Code: `src/layers.rs`.

## Hilfslinien

Menü *HILFSLIN*: Kreuz, waagerecht, senkrecht, unter einem Winkel, durch zwei Punkte, parallel zu einer Kante und
Hilfskreise (Kurzbefehle `HL`, `HW`, `HS`, `HA`, `H2`, `HP`, `HK`). Schnittpunkte lassen sich fangen. Sie liegen auf
dem Layer „Hilfslinien“, werden nie gedruckt, zählen nicht für Rahmen und Zentrieren und werden von *ALLES* und der
Fensterauswahl nicht erfasst. Einzeln löschen mit *LÖSCHEN* und Klick, alle mit *ALLE LÖSCH*.

**Abstand zum Nullpunkt:** *NULLPUNKT* und eine beliebige Linie, Hilfslinie oder einen Punkt anklicken, dann im Feld
*Abstand* den Wert eingeben. Mehrere Abstände mit Semikolon trennen (`100; 350`), negative gehen nach unten bzw. links.
Es gilt die gewählte Art (waagerecht, senkrecht, Winkel, Kreuz `x; y`, Kreis = Radius), sonst parallel zur Nulllinie.
Der Nullpunkt wird in der DXF gespeichert.

Einstellbar unter *Einstellungen → Allgemein*: Layername, Farbe, Strichart (durchgezogen, gestrichelt, gepunktet,
strichpunktiert …), Linienstärke und Strichlänge (Feinheit). Das Muster wird in Bildschirmpunkten gezeichnet und
sieht deshalb bei jeder Vergrößerung gleich aus. Code: `src/helpline.rs`.
