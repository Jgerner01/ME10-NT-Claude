# ME10-NT

Nachbau der wichtigsten 2D-Funktionen von HP ME10 (Zeichnen, Ändern, Bemaßen) in Rust mit eframe/egui.

- Speichern: DXF (R12, ASCII)
- Lesen: DXF und ME10-Modelldateien (`.mi`)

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
3. GitHub-Release mit Tag `v<Version>` anlegen und beide Dateien aus `dist` anhängen.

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

Gezeichnet wird 1:1 in Millimetern. Texte, Maße und Schraffurabstände werden in mm auf dem Papier angegeben;
Maßstab 1:N und Blatt (A4/A3) stehen in der Statuszeile und werden in der DXF gespeichert (`$DIMSCALE`).
*Datei → Drucken (PDF)* erzeugt ein maßstäbliches PDF (beim Drucken „Tatsächliche Größe“ wählen).
Bei MI-Dateien wird der Maßstab geschätzt. Code: `src/scale.rs`, `src/print.rs`.
