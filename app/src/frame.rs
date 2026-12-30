//! Zweck:    Zeichnungsrahmen, Beschriftungsfeld, Copyright-Zeile und Kundendatei.
//!           Eine Beschreibung in Papier-Millimetern dient Bildschirm, PDF und DXF.
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::font::Font;
use crate::geom::*;
use crate::model::*;
use crate::settings::Settings;
use crate::{model::Align, scale};
use std::path::{Path, PathBuf};

/// Eigener Layer im DXF; beim Lesen wird er übergangen, weil der Rahmen neu erzeugt wird.
pub const LAYER: &str = "ME10NT_RAHMEN";

/// Elemente in Millimetern, bezogen auf die linke untere Blattecke
pub enum Prim {
    Line { a: V, b: V, width: f64 },
    /// `p` liegt auf der Grundlinie, `h` ist die Versalhöhe
    Text { p: V, h: f64, s: String, align: Align },
}

/// Nutzbare Fläche innerhalb des Rahmens (mm auf dem Blatt)
pub fn inner(sheet: Sheet, set: &Settings) -> (V, V) {
    let (w, h) = scale::sheet_mm(sheet);
    (v(set.margin_left, set.margin_bottom), v(w - set.margin_right, h - set.margin_top))
}

/// Fläche des Beschriftungsfeldes; Copyright und Dateipfad stehen darunter, außerhalb des Rahmens
pub fn block(doc: &Drawing, set: &Settings) -> Option<(V, V)> {
    let sheet = doc.sheet;
    if !doc.block.unwrap_or(set.block_on) {
        return None;
    }
    let (a, b) = inner(sheet, set);
    let width = set.block_width.min(b.x - a.x).max(20.0);
    Some((v(b.x - width, a.y), v(b.x, a.y + 3.0 * set.row_height)))
}

/// Felder, in die man auf der Zeichenfläche klicken kann
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Field {
    Customer,
    Title,
    Author,
}

/// Flächen dieser Felder (mm auf dem Blatt)
pub fn fields(doc: &Drawing, set: &Settings) -> Vec<(Field, V, V)> {
    let Some((lo, hi)) = block(doc, set).filter(|_| set.frame_on) else { return vec![] };
    let col = |x: f64| lo.x + x / 180.0 * (hi.x - lo.x);
    let r = set.row_height;
    [(Field::Customer, 0.0, 90.0, 1.0), (Field::Title, 90.0, 180.0, 1.0), (Field::Author, 0.0, 60.0, 2.0)]
        .map(|(f, x0, x1, row)| (f, v(col(x0), hi.y - row * r), v(col(x1), hi.y - (row - 1.0) * r)))
        .to_vec()
}

/// Kürzt am Ende (`front = false`) oder am Anfang, bis die Zeile in die Breite passt.
fn truncate(font: &Font, s: &str, h: f64, width: f64, front: bool) -> String {
    if font.text_width(s, h) <= width {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        if front {
            chars.remove(0);
        } else {
            chars.pop();
        }
        let rest: String = chars.iter().collect();
        let t = if front { format!("...{rest}") } else { format!("{rest}...") };
        if font.text_width(&t, h) <= width {
            return t;
        }
    }
    String::new()
}

pub fn copyright(set: &Settings, year: &str) -> String {
    let text = set.copyright.replace("{jahr}", year).replace("{firma}", set.company.trim());
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn today() -> String {
    chrono::Local::now().format("%d.%m.%Y").to_string()
}

/// Rahmen und Beschriftungsfeld; `file` ist die gespeicherte Zeichnung.
pub fn layout(doc: &Drawing, set: &Settings, font: &Font, file: Option<&Path>) -> Vec<Prim> {
    let mut out = vec![];
    if !set.frame_on {
        return out;
    }
    let line = |out: &mut Vec<Prim>, a: V, b: V, width: f64| out.push(Prim::Line { a, b, width });
    let (a, b) = inner(doc.sheet, set);
    let corners = [a, v(b.x, a.y), b, v(a.x, b.y)];
    for i in 0..4 {
        line(&mut out, corners[i], corners[(i + 1) % 4], set.frame_width);
    }
    let Some((lo, hi)) = block(doc, set) else { return out };
    let (bw, r) = (hi.x - lo.x, set.row_height);
    let col = |x: f64| lo.x + x / 180.0 * bw;
    line(&mut out, v(lo.x, lo.y), v(lo.x, hi.y), set.frame_width);
    line(&mut out, v(lo.x, hi.y), v(hi.x, hi.y), set.frame_width);
    let rows = [hi.y, hi.y - r, hi.y - 2.0 * r, hi.y - 3.0 * r];
    for y in &rows[1..] {
        line(&mut out, v(lo.x, *y), v(hi.x, *y), set.block_line);
    }
    // Spaltentrenner der beiden oberen Zeilen
    line(&mut out, v(col(90.0), rows[1]), v(col(90.0), rows[0]), set.block_line);
    for x in [60.0, 90.0, 120.0, 140.0, 163.0] {
        line(&mut out, v(col(x), rows[2]), v(col(x), rows[1]), set.block_line);
    }

    // Feld mit kleiner Überschrift und eingepasstem Wert
    let cell = |out: &mut Vec<Prim>, x0: f64, x1: f64, bottom: f64, label: &str, note: &str, value: &str, size: f64| {
        let (left, right, top) = (col(x0) + 1.5, col(x1) - 1.5, bottom + r - 1.0 - set.label_h);
        out.push(Prim::Text { p: v(left, top), h: set.label_h, s: label.into(), align: Align::Left });
        if !note.is_empty() {
            let note = truncate(font, note, set.label_h, right - left - font.text_width(label, set.label_h) - 2.0, false);
            out.push(Prim::Text { p: v(right, top), h: set.label_h, s: note, align: Align::Right });
        }
        if !value.is_empty() {
            let full = font.text_width(value, size);
            let h = if full > right - left { (size * (right - left) / full).max(set.label_h.min(size)) } else { size };
            let s = truncate(font, value, h, right - left, false);
            out.push(Prim::Text { p: v(left, bottom + 0.15 * r), h, s, align: Align::Left });
        }
    };
    let i = &doc.info;
    let customer = [&i.kunde, &i.strasse, &i.ort].iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    let order = if i.auftrag.trim().is_empty() { String::new() } else { format!("Auftrag {}", i.auftrag.trim()) };
    cell(&mut out, 0.0, 90.0, rows[1], "Kunde", &order, &customer, set.value_h);
    cell(&mut out, 90.0, 180.0, rows[1], "Benennung", "", i.benennung.trim(), set.value_h);
    let created = if i.created.is_empty() { today() } else { i.created.clone() };
    cell(&mut out, 0.0, 60.0, rows[2], "Ersteller", "", i.ersteller.trim(), set.value_h);
    cell(&mut out, 60.0, 90.0, rows[2], "Erstellt", "", &created, set.value_h);
    cell(&mut out, 90.0, 120.0, rows[2], "Geändert", "", &i.changed, set.value_h);
    cell(&mut out, 120.0, 140.0, rows[2], "Maßstab", "", &scale::label(doc.style.scale), set.value_h);
    let format = match doc.sheet.format {
        Format::Custom => {
            let (w, h) = scale::sheet_mm(doc.sheet);
            format!("{w:.0}x{h:.0}")
        }
        f => f.label().to_string(),
    };
    cell(&mut out, 140.0, 163.0, rows[2], "Format", "", &format, set.value_h);
    cell(&mut out, 163.0, 180.0, rows[2], "Version", "", &i.version.max(1).to_string(), set.value_h);
    let name = file.and_then(|p| p.file_stem()).map_or("(noch nicht gespeichert)".into(), |s| s.to_string_lossy().into_owned());
    cell(&mut out, 0.0, 180.0, rows[3], "Zeichnung", "", &name, set.name_h);

    let year = i.changed.rsplit('.').next().filter(|y| y.len() == 4).map_or_else(|| today()[6..].to_string(), str::to_string);
    let width = bw - 3.0;
    // beide Zeilen stehen unter der Rahmenlinie im unteren Blattrand
    let foot = |out: &mut Vec<Prim>, base: f64, h: f64, s: String| {
        out.push(Prim::Text { p: v(lo.x + 1.5, base), h, s, align: Align::Left });
    };
    let first = lo.y - set.foot_gap - set.copyright_h;
    foot(&mut out, first, set.copyright_h, truncate(font, &copyright(set, &year), set.copyright_h, width, false));
    let path_h = set.path_pt * 25.4 / 72.0 * font.cap;
    let path = file.map(|p| p.display().to_string()).unwrap_or_default();
    foot(&mut out, first - set.foot_gap - path_h, path_h, truncate(font, &path, path_h, width, true));
    out
}

/// Der automatisch gezeigte Rahmen; entfällt, sobald er in die Zeichnung übernommen wurde.
pub fn auto_layout(doc: &Drawing, set: &Settings, font: &Font, file: Option<&Path>) -> Vec<Prim> {
    if doc.has_own_frame() {
        return vec![];
    }
    layout(doc, set, font, file)
}

/// Legt das Blatt so, dass die Zeichnung mittig im freien Bereich über dem Beschriftungsfeld liegt.
pub fn center(doc: &mut Drawing, set: &Settings) {
    let Some((lo, hi)) = doc.content().extents() else { return doc.move_sheet(v(0.0, 0.0), 1.0) };
    let n = doc.style.scale;
    let (mut a, b) = inner(doc.sheet, set);
    if let Some((_, top)) = block(doc, set).filter(|_| set.frame_on) {
        // nur wenn die Zeichnung über das Feld passt, sonst die ganze Fläche nutzen
        if hi.y - lo.y <= (b.y - top.y) * n {
            a.y = top.y;
        }
    }
    doc.move_sheet(lo.mid(hi) - a.mid(b) * n, 1.0);
}

/// Liegt alles innerhalb des Rahmens?
pub fn inside_frame(doc: &Drawing, set: &Settings) -> bool {
    let (a, b) = inner(doc.sheet, set);
    let n = doc.style.scale;
    let (a, b) = (doc.origin + a * n, doc.origin + b * n);
    let tol = 1e-6 * n;
    doc.content().extents().is_none_or(|(lo, hi)| lo.x >= a.x - tol && lo.y >= a.y - tol && hi.x <= b.x + tol && hi.y <= b.y + tol)
}

/// Ragt ein Element in das Beschriftungsfeld?
pub fn hits_block(doc: &Drawing, set: &Settings) -> bool {
    let Some((a, b)) = block(doc, set).filter(|_| set.frame_on) else { return false };
    let n = doc.style.scale;
    let (a, b) = (doc.origin + a * n, doc.origin + b * n);
    let mut one = Drawing { ents: vec![], ..doc.clone() };
    doc.ents.iter().filter(|e| !doc.is_frame(e)).any(|e| {
        one.ents.clear();
        one.ents.push(e.clone());
        one.extents().is_some_and(|(lo, hi)| lo.x < b.x && hi.x > a.x && lo.y < b.y && hi.y > a.y)
    })
}

// ------------------------------------------------------------------ Kundendatei

#[derive(Default, Debug, PartialEq)]
pub struct Customer {
    pub name: String,
    pub strasse: String,
    pub ort: String,
    pub auftrag: String,
}

impl Customer {
    pub fn parse(text: &str) -> Customer {
        let mut c = Customer::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split_once(':') else { continue };
            let value = value.trim().to_string();
            match key.trim().to_lowercase().as_str() {
                "name" | "kunde" => c.name = value,
                "strasse" | "straße" => c.strasse = value,
                "ort" => c.ort = value,
                "auftrag" => c.auftrag = value,
                _ => {}
            }
        }
        c
    }

    /// Inhalt der Kundendatei; unbekannte Zeilen aus `old` bleiben erhalten.
    pub fn text(&self, old: &str) -> String {
        let mut rest = vec![("Name", &self.name), ("Strasse", &self.strasse), ("Ort", &self.ort), ("Auftrag", &self.auftrag)];
        let mut out = String::new();
        for line in old.trim_start_matches('\u{feff}').lines() {
            let key = line.split_once(':').map(|(k, _)| k.trim().to_lowercase());
            let key = match key.as_deref() {
                Some("kunde") => Some("name"),
                Some("straße") => Some("strasse"),
                k => k,
            };
            match rest.iter().position(|(k, _)| key == Some(&k.to_lowercase())) {
                Some(i) => {
                    let (k, value) = rest.remove(i);
                    out += &format!("{k}: {value}\r\n");
                }
                None => out += &format!("{line}\r\n"),
            }
        }
        for (k, value) in rest {
            out += &format!("{k}: {value}\r\n");
        }
        out
    }
}

/// Sucht die Kundendatei im Ordner der Zeichnung und darüber, höchstens bis zum Zeichnungsverzeichnis.
pub fn find_customer_file(drawing: &Path, set: &Settings) -> Option<PathBuf> {
    let name = set.customer_file.trim();
    if name.is_empty() {
        return None;
    }
    let top = PathBuf::from(set.drawing_dir.trim());
    let below = !set.drawing_dir.trim().is_empty() && drawing.starts_with(&top);
    for (depth, dir) in drawing.ancestors().skip(1).enumerate() {
        // oberhalb eines Kundenordners (im Zeichnungsverzeichnis selbst) gilt keine Datei
        if below && dir == top && depth > 0 {
            return None;
        }
        let file = dir.join(name);
        if file.is_file() {
            return Some(file);
        }
        if !below && depth >= 2 {
            return None;
        }
    }
    None
}

pub fn read_customer(file: &Path) -> Option<Customer> {
    std::fs::read(file).ok().map(|b| Customer::parse(&crate::dxf::decode_text(&b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_has_the_given_margins_and_fits_a4_portrait() {
        let set = Settings::default();
        let mut d = Drawing::default();
        d.sheet.landscape = false;
        let prims = layout(&d, &set, &Font::default(), None);
        let Prim::Line { a, width, .. } = &prims[0] else { panic!() };
        assert_eq!((*a, *width), (v(15.0, 10.0), 0.7));
        let (lo, hi) = block(&d, &set).unwrap();
        assert!(lo.x >= 15.0 && hi.x == 200.0 && hi.y - lo.y == 30.0);
        let below = prims.iter().filter(|p| matches!(p, Prim::Text { p, .. } if p.y < set.margin_bottom && p.y > 2.0)).count();
        assert_eq!(below, 2, "Copyright und Pfad unter dem Rahmen, noch auf dem Blatt");
    }

    #[test]
    fn long_texts_stay_inside_the_block() {
        let set = Settings { company: "Firma".into(), ..Settings::default() };
        let font = Font::default();
        let mut d = Drawing::default();
        d.info.kunde = "Sehr langer Kundenname ".repeat(20);
        let file = PathBuf::from(format!("C:\\{}\\Schrank.dxf", "Ordner\\".repeat(40)));
        let (lo, hi) = block(&d, &set).unwrap();
        let mut path = String::new();
        for p in layout(&d, &set, &font, Some(&file)) {
            if let Prim::Text { p, h, s, align } = p {
                let w = font.text_width(&s, h);
                let x = if align == Align::Right { p.x - w } else { p.x };
                assert!(x >= lo.x && x + w <= hi.x + 1e-9, "{s}");
                if s.contains("Schrank.dxf") {
                    path = s;
                }
            }
        }
        assert!(path.starts_with("..."), "{path}");
        assert_eq!(copyright(&set, "2026"), "© 2026 Firma - Weitergabe nur mit Zustimmung");
    }

    #[test]
    fn sheet_is_centred_above_the_title_block() {
        let set = Settings::default();
        let mut d = Drawing::default();
        d.style.scale = 10.0;
        d.ents.push(Ent { width: None, layer: 0, color: None, kind: Kind::Line { a: v(0.0, 0.0), b: v(800.0, 600.0) } });
        center(&mut d, &set);
        assert!(inside_frame(&d, &set) && !hits_block(&d, &set));
        d.origin = d.origin - v(0.0, 800.0);
        assert!(!inside_frame(&d, &set));
    }

    #[test]
    fn finds_the_customer_file_above_the_drawing() {
        let dir = std::env::temp_dir().join(format!("me10-kunde-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Muster/Kueche")).unwrap();
        let c = Customer { name: "Familie Müller".into(), ort: "Berching".into(), ..Default::default() };
        std::fs::write(dir.join("Muster/kunde.txt"), c.text("")).unwrap();
        assert_eq!(c.text("Telefon: 1\nName: alt"), "Telefon: 1\r\nName: Familie Müller\r\nStrasse: \r\nOrt: Berching\r\nAuftrag: \r\n");
        std::fs::write(dir.join("kunde.txt"), "Name: falsch").unwrap();
        let set = Settings { drawing_dir: dir.display().to_string(), ..Settings::default() };
        let found = find_customer_file(&dir.join("Muster").join("Kueche").join("a.dxf"), &set).unwrap();
        assert_eq!(read_customer(&found).unwrap(), c);
        std::fs::create_dir_all(dir.join("Ohne")).unwrap();
        assert_eq!(find_customer_file(&dir.join("Ohne").join("a.dxf"), &set), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
