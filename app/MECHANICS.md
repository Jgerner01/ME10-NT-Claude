# ME10 rebuild – mechanics sheet

Sources: strings and functions of ME10F.EXE (Ghidra), the `.MI` sample files, `DXF/DXF.CON` and `*.MAC` macros that ship with the program.
"estimated" = looked for, not found in the code that could be read, value chosen by the rebuild.

## Data format
- Saved format: ASCII DXF, version R12 (AC1009): HEADER (with DIMTXT/DIMASZ/DIMEXE/DIMEXO/DIMGAP), TABLES (LTYPE, LAYER, STYLE), BLOCKS (one anonymous `*Dn` block per dimension), ENTITIES (LINE, CIRCLE, ARC, POLYLINE, TEXT, DIMENSION, SOLID for arrows). Hatches are written as plain lines.
- Read: DXF (LINE, CIRCLE, ARC, LWPOLYLINE, POLYLINE with bulges, TEXT, MTEXT, POINT, SOLID, ELLIPSE, SPLINE control points, INSERT blocks, DIMENSION types 0/1/3/4; other dimensions via their block geometry) and ME10 model files ("MI", text records ended by `|~`).
- Linetype mapping MI → DXF (DXF.CON): 0 CONTINUOUS, 1 DASHED, 2 DOT, 3 DASHDOT, 5 DASHED, 6 CENTER, 7 DIVIDE, 10 PHANTOM.

## MI record layout (derived from OVLD_A.MI, GOODIES/DAM_DB.MI)
- `P id x y` point; `ASSP id n text` attribute (text `LAYER: n` = layer membership); records end with `|~`.
- `LIN id colour 0 0 0 N attr*N p1 p2`; `ARC`/`FIL id colour 0 0 0 N attr*N centre start end 0` (counter-clockwise start→end; FIL = fillet arc); `CIR … centre point-on-circle`.
- `TEX id colour 0 0 0 N attr*N 5 a 0 tx 0 d ty 0 0 1 0 0 font 0 0 height width 0 2.2 flag count (line 0)*count` – matrix `a b tx / c d ty` gives position and rotation, `height*d` is the text height.
- HAT, COC, PFA (hatch / composite curve / part) are skipped on reading (estimated: not needed to show the geometry).
- Colour numbers 0..7 → black/white, white, red, green, yellow, blue, magenta, cyan (order of PLOT_TRANSFORMATION in DEFAULTS.MAC; estimated for the screen).

## Layers (simplified as requested)
- A layer = name + colour + line type + visible. One current layer. Element belongs to exactly one layer (the first `LAYER:` attribute of an MI element; layer 0 otherwise).
- Dimensions are put on layer "Bemassung".

## Dimensions (ME10 parameter names found at 0x519540…0x5195a0 in function 0x271edc, and the CHANGE_DIM_* strings around 0x51ef0c)
- Types (strings at 0x5167b8..0x51682c): DIM_LINE, DIM_RADIUS, DIM_CHAIN, DIM_DATUM, DIM_COORD, DIM_DIAMETER, DIM_ARC, DIM_ANGLE, DIM_CHAMFER – rebuilt: horizontal, vertical, parallel, chain, radius, diameter, angle.
- Parameters rebuilt with the ME10 names: DIM_TEXT_SIZE, DIM_EXTENSION_LENGTH, DIM_OFFSET_POINT (gap between object point and extension line), DIM_OFFSET_LINE, DIM_TEXT_GAP, ARROW_TYPE (AUTO / INSIDE / OUTSIDE), ARROW_FILL ON/OFF, text parts MAIN_NUM, MAIN_TOL, PREFIX, POSTFIX (rebuilt: main number plus text override with `<>`).
- Default numbers (text 3.5, arrow 3.0, extension 2.0, offset point 1.0, text gap 1.0, line offset 7.0, 2 decimals): estimated, the code stores them in the dimension attribute records at run time.
- Geometry: dimension line through the picked point parallel to the measuring direction; extension lines start `offset_point` from the point and end `ext_len` beyond the dimension line; arrows inside when the line is at least 2·arrow+0.5 long (ARROW_AUTO), otherwise outside with tails; text centred above the line at `text_gap`, always readable; radius text "R", diameter "Ø", angle "°".

## Drawing functions
- Line, rectangle, polyline, circle (centre–radius, 2 points, 3 points), arc (3 points, centre–start–end), text, hatch (parallel lines at angle/distance, default 45°/2), delete, move, copy, rotate, mirror, undo/redo; snap to end/mid/centre points, grid snap, ortho.
- Rubber band names in the exe (RUBBER_ARC_BEG_END, RUBBER_ARC_CEN_BEG, RUBBER_ARC_CEN_END, RUBBER_CIRCLE_2_PTS, RUBBER_CIRCLE_CEN) correspond to the arc/circle variants above.
- Command line accepts `x,y`, `@dx,dy`, `length<angle`, or a number (radius / length / angle).

## Screen layout
- Black drawing area, menu column with blue headers (macros use `MENU white blue` / `black green`), prompt line at the bottom (yellow), coordinate display. Exact look of the original: estimated (the original was never run).

## Changing elements (MODIFY) – analysed in ME10F.EXE
- The change command family lives in source modules A_MODIFY.c / M_CHG.c (path strings at 0x5183e8 and 0x5185e0). Keyword table at 0x5184a0..0x518570 (read from the file bytes): MERGE, MODIFY, SPLIT, STRETCH, CHG_SYMLINE, CHG_CENLINE, TRIM_ONE, TRIM_TWO, CUT_MIDDLE, CONTOUR, AFFINE, ASSIST, CENTER, COPY, DEL_OLD, EXTEND, HORIZONTAL, MIRROR, MOVE, MULTIPLE, OFFSET, ROTATE, SCALE, SIMILAR, TWO_PTS, VERTICAL, CHAIN, OPEN, CLOSED; DELETE has ALL / CONFIRM / GLOBAL / UNDO (0x518418); CHANGE_FILLET at 0x51847c.
- Function 0xe8ae3 runs the interactive "MODIFY COPY INFOS … MOVE MULTIPLE" flow (string at 0x50b6a4): choose elements, then base point and target, repeated for MULTIPLE.
- Rebuilt behaviour:
  - choose elements by click or by window; window left→right = only elements completely inside, right→left = everything the window touches (estimated: the exact window rule of the original was not found in code);
  - Move / Copy (copy keeps the original = DEL_OLD off; "Mehrfach" = MULTIPLE) / Rotate / Mirror / Scale: all work on the chosen set; "Original behalten" makes them copies;
  - connected elements follow: any unchosen line, polyline corner or dimension point that lies on a moved point is moved with the same transformation, so connected lines get longer or shorter (the MI format links lines to shared points – P records – which is why the original does this);
  - Stretch: window; every point inside the window moves by the offset, the rest stays – lines crossing the window get longer/shorter; connected elements follow;
  - Offset (parallel line / circle / arc, distance typed or through a clicked point), Trim (TRIM_ONE; with two cuts CUT_MIDDLE removes the middle), Extend (extends the nearer end to the boundary).

## Right-hand menu (from the screenshots ME10/screen1..7.jpg)
- Two columns of small boxes at the right edge: far right the main menu (yellow: ERSTELL, BEMASSEN, SCHRAFFUR, TEXT, DATEI, ÄNDERN; blue: ENDE, ALLES, BESTÄTIGEN, HILFE, ZURÜCK, ABBRUCH, ME BEENDEN; red: LÖSCHEN; yellow: FANGEN, GITTER ...), next to it the sub menu (yellow title such as "ÄNDERN 1", white = commands, cyan = sub commands, black = options, green = settings) with the FENSTER menu (Neuzch, Einpass, Zuletzt, Zoom, Spei/Rück 1–3) below.
- Rebuilt: ERSTELLEN (Linie 2 Pkte/Waagerecht/Senkrecht/Parallel/Lotrecht, Polygon, Rechteck, Kreis Mitt&Umf/R, 3 Pkte, Durchmessr, Konzentr, Bogen 3 Pkte, Mitt & End), ÄNDERN (Mit/Ohne Lösch, Bewegen with 2 Pkte/Waagerecht/Senkrecht/Mehrfach, Drehen, Spiegeln with Waagerecht/Senkrecht, Maßstab, Ähnlich, Dehnen, Stutzen, Verlängern, Kopieren, Löschen), BEMASSEN (Einfach with Maßrichtung Parallel/Waagerecht/Senkrecht, Kettenmaß, Radius, Durchmesser, Winkel, Präfix/Postfix/Text neu/alt, Pfeil auto/innen/außen, Linien/Texte set), SCHRAFFUR (Auto/Manuell, Winkel, Abstand), TEXT (Eingeben, Winkel, Größe), DATEI (Laden, Speichern, Neu – the same functions as the menu bar).
- Not rebuilt (no equivalent yet): Nachzeichnen, Tangenten, Mittellinien, Symmetrielinien, Trennen/Verschmelzen, Fase, Toleranzen, Bogen-/Koordinatenmaße, Formändern, Isometrie.
- "Mit Lösch" = original is removed (move), "Ohne Lösch" = original stays (copy), as in the screenshots of ÄNDERN 1.
