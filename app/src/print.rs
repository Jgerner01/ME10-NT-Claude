//! Zweck:    Maßstäbliche PDF-Ausgabe (schwarz) mit Rahmen und Beschriftungsfeld
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::App;
use crate::font::Font;
use crate::frame::{self, Prim};
use crate::geom::*;
use crate::model::*;
use crate::scale;
use crate::settings::Settings;
use std::path::Path;
use std::f64::consts::PI;
use std::fmt::Write as _;

const PT_PER_MM: f64 = 72.0 / 25.4;
struct Page<'a> {
    font: &'a Font,
    wide: f64,
    thin: f64,
    ops: Vec<u8>,
    origin: V,
    scale: f64,
}

impl Page<'_> {
    /// Zeichnungspunkt in PDF-Punkte
    fn pt(&self, p: V) -> (f64, f64) {
        let q = (p - self.origin) * (PT_PER_MM / self.scale);
        (q.x, q.y)
    }

    fn op(&mut self, s: String) {
        self.ops.extend_from_slice(s.as_bytes());
        self.ops.push(b'\n');
    }

    /// Linienzug; `pattern` ist das Strichmuster in mm auf dem Papier
    fn path(&mut self, pts: &[V], closed: bool, width: f64, pattern: &[f64]) {
        if pts.len() < 2 {
            return;
        }
        let dash: Vec<String> = pattern.iter().map(|x| format!("{:.2}", x * PT_PER_MM)).collect();
        let mut s = format!("{:.3} w [{}] 0 d", width * PT_PER_MM, dash.join(" "));
        for (i, p) in pts.iter().enumerate() {
            let (x, y) = self.pt(*p);
            let _ = write!(s, " {x:.3} {y:.3} {}", if i == 0 { "m" } else { "l" });
        }
        s.push_str(if closed { " h S" } else { " S" });
        self.op(s);
    }

    fn arrow(&mut self, t: &[V; 3], filled: bool) {
        if !filled {
            return self.path(t, true, self.thin, &[]);
        }
        let [a, b, c] = t.map(|p| self.pt(p));
        self.op(format!("{:.3} {:.3} m {:.3} {:.3} l {:.3} {:.3} l f", a.0, a.1, b.0, b.1, c.0, c.1));
    }

    fn text(&mut self, p: V, h: f64, rot: f64, s: &str, align: Align) {
        let size = h / self.scale * PT_PER_MM / self.font.cap;
        for (i, line) in s.split('\n').enumerate() {
            let base = p - V::from_angle(rot + PI / 2.0) * (1.5 * h * i as f64);
            let shift = self.font.width(line) * size * match align { Align::Left => 0.0, Align::Center => 0.5, Align::Right => 1.0 };
            let (x, y) = self.pt(base);
            let (sn, cs) = rot.sin_cos();
            self.op(format!("BT /F1 {size:.3} Tf {cs:.5} {sn:.5} {:.5} {cs:.5} {:.3} {:.3} Tm", -sn, x - shift * cs, y - shift * sn));
            // WinAnsi: Latin-1 passt für die deutschen Zeichen, Ø und °
            self.ops.push(b'(');
            for c in line.chars() {
                if matches!(c, '(' | ')' | '\\') {
                    self.ops.push(b'\\');
                }
                self.ops.push(if (c as u32) < 256 { c as u8 } else { b'?' });
            }
            self.op(") Tj ET".into());
        }
    }
}

fn arc(c: V, r: f64, a0: f64, a1: f64) -> Vec<V> {
    let s = norm_ang(a1 - a0);
    arc_points(c, r, a0, a1, if s < 1e-12 { 180 } else { (s * 30.0) as usize + 8 })
}

/// PDF-Objekte der Schrift; das erste ist die Schrift selbst (Nummer 5), weitere folgen.
fn font_objects(font: &Font) -> Vec<Vec<u8>> {
    let Some(data) = &font.data else {
        return vec![b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec()];
    };
    let widths: Vec<String> = font.widths.iter().map(u16::to_string).collect();
    let [x0, y0, x1, y1] = font.bbox;
    vec![
        format!("<< /Type /Font /Subtype /TrueType /BaseFont /ZeichnungsSchrift /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 255 /Widths [{}] /FontDescriptor 6 0 R >>", widths.join(" ")).into_bytes(),
        format!("<< /Type /FontDescriptor /FontName /ZeichnungsSchrift /Flags 32 /FontBBox [{x0} {y0} {x1} {y1}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {:.0} /StemV 80 /FontFile2 7 0 R >>", font.ascent, font.descent, font.cap * 1000.0).into_bytes(),
        [format!("<< /Length {0} /Length1 {0} >>\nstream\n", data.len()).into_bytes(), data.clone(), b"\nendstream".to_vec()].concat(),
    ]
}

pub fn pdf(doc: &Drawing, set: &Settings, font: &Font, file: Option<&Path>) -> Vec<u8> {
    let (w, h) = scale::sheet_mm(doc.sheet);
    let n = doc.style.scale;
    let (wide, thin) = (set.line_wide, set.line_thin);
    let mut page = Page { ops: Vec::new(), origin: scale::sheet_rect(doc).0, scale: n, font, wide, thin };
    page.op("1 J 1 j 0 G 0 g".into());
    for e in &doc.ents {
        let layer = &doc.layers[e.layer.min(doc.layers.len() - 1)];
        if !layer.visible || layer.help {
            continue;
        }
        let pat = layer.ltype.pattern();
        match &e.kind {
            Kind::Line { a, b } => page.path(&[*a, *b], false, e.width.unwrap_or(page.wide), pat),
            Kind::Circle { c, r } => page.path(&arc(*c, *r, 0.0, 0.0), true, page.wide, pat),
            Kind::Arc { c, r, a0, a1 } => page.path(&arc(*c, *r, *a0, *a1), false, page.wide, pat),
            Kind::Poly { pts, closed } => page.path(pts, *closed, page.wide, pat),
            Kind::Text { p, h, rot, s } => page.text(*p, *h, *rot, s, Align::Left),
            Kind::Hatch { pts, angle, dist } => {
                for (a, b) in hatch_lines(pts, *angle, *dist) {
                    page.path(&[a, b], false, page.thin, &[]);
                }
            }
            Kind::Dim(d) => {
                let g = d.geometry();
                for (a, b) in &g.lines {
                    page.path(&[*a, *b], false, page.thin, &[]);
                }
                for (c, r, a0, a1) in &g.arcs {
                    page.path(&arc(*c, *r, *a0, *a1), false, page.thin, &[]);
                }
                for t in &g.arrows {
                    page.arrow(t, g.filled);
                }
                for t in &g.texts {
                    page.text(t.p, t.h, t.rot, &t.s, t.align);
                }
            }
        }
    }
    let at = |p: V| doc.origin + p * n;
    for prim in frame::auto_layout(doc, set, font, file) {
        match prim {
            Prim::Line { a, b, width } => page.path(&[at(a), at(b)], false, width, &[]),
            Prim::Text { p, h, s, align } => page.text(at(p), h * n, 0.0, &s, align),
        }
    }

    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>", w * PT_PER_MM, h * PT_PER_MM).into_bytes(),
        [format!("<< /Length {} >>\nstream\n", page.ops.len()).into_bytes(), page.ops, b"endstream".to_vec()].concat(),
    ];
    objects.extend(font_objects(font));
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![];
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for o in offsets {
        let _ = write!(tail, "{o:010} 00000 n \n");
    }
    let _ = write!(tail, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1);
    out.extend_from_slice(tail.as_bytes());
    out
}

impl App {
    pub fn print_pdf(&mut self) {
        if !frame::inside_frame(&self.doc, &self.prefs) {
            let answer = rfd::MessageDialog::new()
                .set_title("Drucken")
                .set_description("Die Zeichnung liegt nicht vollständig innerhalb des Rahmens.\nTrotzdem ausgeben?")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if answer != rfd::MessageDialogResult::Yes {
                return;
            }
        }
        let name = self.source.as_ref().and_then(|p| p.file_stem()).map_or("zeichnung".into(), |s| s.to_string_lossy().into_owned());
        let mut dlg = rfd::FileDialog::new().set_title("Als PDF ausgeben").set_file_name(format!("{name}.pdf")).add_filter("PDF (*.pdf)", &["pdf"]);
        if let Some(dir) = self.source.as_ref().and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        let Some(mut path) = dlg.save_file() else { return };
        path.set_extension("pdf");
        match std::fs::write(&path, pdf(&self.doc, &self.prefs, &self.font, self.file.as_deref())) {
            Ok(()) => {
                // im Standard-Betrachter öffnen; dort mit „Tatsächliche Größe“ drucken
                let _ = std::process::Command::new("explorer").arg(&path).spawn();
                self.msg = format!("PDF {} erstellt. Beim Drucken „Tatsächliche Größe“ (100 %) wählen.", scale::label(self.doc.style.scale));
            }
            Err(e) => self.msg = format!("PDF nicht geschrieben: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_has_sheet_size_and_true_scale() {
        let mut d = Drawing::default();
        d.style.scale = 10.0;
        d.ents.push(Ent { width: None, layer: 0, color: None, kind: Kind::Line { a: v(0.0, 0.0), b: v(1000.0, 0.0) } });
        let set = Settings { frame_on: false, ..Settings::default() };
        d.origin = v(500.0, 0.0) - v(1485.0, 1050.0);
        let text = String::from_utf8_lossy(&pdf(&d, &set, &Font::default(), None)).into_owned();
        assert!(text.contains("/MediaBox [0 0 841.890 595.276]"), "A4 quer");
        // 1000 mm bei 1:10 sind 100 mm = 283,465 pt, mittig auf dem Blatt
        assert!(text.contains("279.213 297.638 m 562.677 297.638 l S"), "{text}");
        assert!(text.ends_with("%%EOF\n"));
    }
}
