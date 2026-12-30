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
