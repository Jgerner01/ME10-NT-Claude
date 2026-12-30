# ME10 – Funktionsübersicht

Stand: 30.12.2026

ME10 ist ein 2D-CAD-System, ursprünglich von HP; seit 2010 Creo Elements/Direct Drafting, heute PTC.

**Grundlage:** Inhaltsverzeichnis der PTC-Dokumentation zu Version 20.8 (nur teilweise gelesen) und Makrohandbuch zu Version 20.1 (nur teilweise gelesen). Die Übersicht ist daher nicht vollständig. Ältere ME10-Versionen können einen geringeren Umfang haben.

## 1 Funktionsbereiche

| Bereich | Funktionen |
|---|---|
| Geometrie | Linien, Rechtecke, Kreise, Bögen, Splines, Ellipsen, Hyperbeln, Parabeln, Punkte, Polylinien, Fasen, Verrundungen, Mittellinien, Parallelkonturen |
| Ändern | Verschieben, Drehen, Spiegeln, Skalieren, Trimmen, Gruppieren, Teilen, Zusammenführen |
| Hilfsgeometrie | Konstruktionslinien, Konstruktionskreise |
| Bemaßung | Einzel-, Ketten-, Bezugs-, Radius-, Durchmesser- und Winkelmaße, Bemaßungsstile, Einheiten |
| Schraffur | automatisch und manuell, Standardmuster und eigene Muster, Umwandlung in Geometrie |
| Symbole | Form- und Lagetoleranzen, Oberflächen, Schweißnähte |
| Teilestruktur | Teile, Unterteile, Teilebrowser, gemeinsam genutzte Teile, Verdecktlinien über Z-Werte |
| Layer | anlegen, aktivieren, ein- und ausblenden |
| Messen | Abstände, Radien, Längen, Winkel, Punktkoordinaten, Flächeneigenschaften; Rechner, Lineal, Raster |
| Parametrik | Zwangsbedingungen, Parameter, maßgesteuerte Änderung, Zonen, starre Körper, Solver |
| Datenaustausch | MI (eigenes Format), DWG/DXF, IGES 2D, DWF, VRML, HPGL, PDF |
| Plotten | Druckkonfigurationen, Papiergröße, Maßstab, Farb- und Stiftzuordnung, Vorschau |
| Mehrblatt | mehrere Blätter in einer MI-Datei (ab Version 20.7), durchsuchbare PDF-Ausgabe (ab 20.7) |

## 2 Makrosprache

- **Aufbau:** `DEFINE name` … `END_DEFINE`; optional `PARAMETER` und `LOCAL`
- **Variablen:** global, sofern nicht mit `LOCAL` vereinbart; keine formale Typdeklaration
- **Eingabe:** `READ NUMBER`, `READ STRING`, `READ PNT`; Vorschau mit `RUBBER_LINE`
- **Ablaufsteuerung:** `IF`/`ELSE_IF`/`ELSE`/`END_IF`, `WHILE`/`END_WHILE`, `LOOP`/`EXIT_IF`/`END_LOOP`, `REPEAT`/`UNTIL`
- **Punktrechnung:** Punkte sind Ortsvektoren; `PNT_XY`, `PNT_RA`, `X_OF`, `Y_OF`, `LEN`, `ANG`, `ROT`, `SQRT`
- **Zeichnen:** z. B. `LINE TWO_PTS`, `LINE POLYGON`, `CIRCLE CENTER`
- **Abfragen:** `INQ`, `INQ_ELEM`, `INQ_ENV`, `GETENV`
- **Dateien und Bearbeitung:** `INPUT`, `STORE`, `EDIT_FILE`, `EDIT_MACRO`
- **Fehlersuche:** `TRACE`, `BREAKPOINT`, `DISPLAY_NO_WAIT`

## 3 Einschätzung für die Vermessung (Claude, nicht PTC)

- **Geeignet:** Detailpläne, Skizzen, Gehäusezeichnungen, makrogestützte Punktkartierung
- **Weniger geeignet:** Lagepläne mit Koordinatenbezug
- **In den gelesenen Abschnitten nicht gefunden:** UTM/GK, Helmert-Transformation, Punktnummernverwaltung, ALKIS/NAS
- **Zu prüfen:** Genauigkeit bei großen UTM-Koordinaten

## 4 Quellen

- Hilfe 20.8: https://support.ptc.com/help/creo/ced_drafting/r20.8.0.0/en/ced_drafting.html
- Makrohandbuch 20.1: https://support.ptc.com/help/creo/ced_drafting/r20.1.1.0/en/ced_drafting/baggage/writemac.pdf
- Neuerungen 20.7: https://www.ptc.com/en/blogs/cad/whats-in-creo-elements-direct-20-7
- Produktgeschichte: https://wikipedia.com/wiki/PTC_Creo_Elements/Direct_Drafting
