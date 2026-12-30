use crate::frame::{self, Prim};
use crate::geom::*;
use crate::model::*;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::fmt::Write as _;

// ------------------------------------------------------------------ writing (R12 ASCII DXF)

pub fn aci_name_ok(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '-' || c == '$' { c } else { '_' }).collect()
}

struct W {
    s: String,
}
impl W {
    fn g(&mut self, code: i32, val: &str) {
        let _ = write!(self.s, "{:>3}\r\n{}\r\n", code, val);
    }
    fn f(&mut self, code: i32, val: f64) {
        let t = if val.abs() < 1e-12 { 0.0 } else { val };
        let _ = write!(self.s, "{:>3}\r\n{}\r\n", code, fmt_g(t));
    }
    fn i(&mut self, code: i32, val: i64) {
        let _ = write!(self.s, "{:>3}\r\n{}\r\n", code, val);
    }
    fn pt(&mut self, base: i32, p: V) {
        self.f(base, p.x);
        self.f(base + 10, p.y);
        self.f(base + 20, 0.0);
    }
}

fn fmt_g(x: f64) -> String {
    let s = format!("{:.9}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s.is_empty() || s == "-" { "0".into() } else { s }
}

fn ent_head(w: &mut W, kind: &str, doc: &Drawing, e: &Ent) {
    w.g(0, kind);
    w.g(8, &aci_name_ok(&doc.layers[e.layer.min(doc.layers.len() - 1)].name));
    if let Some(c) = e.color {
        w.i(62, c as i64);
    }
}

fn write_text(w: &mut W, doc: &Drawing, e: &Ent, t: &TextPrim) {
    for (i, line) in t.s.split('\n').enumerate() {
        let p = t.p - V::from_angle(t.rot + PI / 2.0) * (1.5 * t.h * i as f64);
        ent_head(w, "TEXT", doc, e);
        w.pt(10, p);
        w.f(40, t.h);
        w.g(1, line);
        if t.rot.abs() > 1e-9 {
            w.f(50, t.rot.to_degrees());
        }
        match t.align {
            Align::Left => {}
            Align::Center => {
                w.i(72, 1);
                w.pt(11, p);
                w.i(73, 0);
            }
            Align::Right => {
                w.i(72, 2);
                w.pt(11, p);
                w.i(73, 0);
            }
        }
    }
}

fn write_dim_geo(w: &mut W, doc: &Drawing, e: &Ent, g: &DimGeo) {
    for (a, b) in &g.lines {
        ent_head(w, "LINE", doc, e);
        w.pt(10, *a);
        w.pt(11, *b);
    }
    for (c, r, a0, a1) in &g.arcs {
        ent_head(w, "ARC", doc, e);
        w.pt(10, *c);
        w.f(40, *r);
        w.f(50, norm_ang(*a0).to_degrees());
        w.f(51, norm_ang(*a1).to_degrees());
    }
    for t in &g.arrows {
        ent_head(w, "SOLID", doc, e);
        w.pt(10, t[0]);
        w.pt(11, t[1]);
        w.pt(12, t[2]);
        w.pt(13, t[2]);
    }
    for t in &g.texts {
        write_text(w, doc, e, t);
    }
}

pub fn write_dxf(doc: &Drawing) -> Vec<u8> {
    write_dxf_with(doc, &[], "")
}

/// Zusatzangaben als Kommentare (Gruppe 999), die andere Programme übergehen
fn write_info(w: &mut W, doc: &Drawing) {
    let mut put = |key: &str, val: String| w.g(999, &format!("ME10NT:{key}={}", val.replace(['\r', '\n'], " ")));
    let format = Format::ALL.iter().position(|f| *f == doc.sheet.format).unwrap_or(0);
    put("format", format.to_string());
    put("frei", format!("{};{}", doc.sheet.custom.0, doc.sheet.custom.1));
    put("blatt", format!("{};{}", fmt_g(doc.origin.x), fmt_g(doc.origin.y)));
    put("version", doc.info.version.to_string());
    if let Some(on) = doc.block {
        put("feld", u8::from(on).to_string());
    }
    if doc.zero != v(0.0, 0.0) || doc.zero_dir.is_some() {
        put("nullpunkt", format!("{};{}", fmt_g(doc.zero.x), fmt_g(doc.zero.y)));
    }
    if let Some(dir) = doc.zero_dir {
        put("nullrichtung", dir.to_string());
    }
    for l in doc.layers.iter().filter(|l| l.frame) {
        put("rahmenlayer", aci_name_ok(&l.name));
    }
    for l in doc.layers.iter().filter(|l| l.help) {
        put("hilfslayer", aci_name_ok(&l.name));
    }
    for (key, val) in doc.info.clone().texts() {
        put(key, val.clone());
    }
}

fn read_info(doc: &mut Drawing, comment: &str) {
    let Some((key, val)) = comment.strip_prefix("ME10NT:").and_then(|c| c.split_once('=')) else { return };
    let pair = || val.split_once(';').and_then(|(a, b)| Some(v(a.parse().ok()?, b.parse().ok()?)));
    match key {
        "format" => {
            if let Some(f) = val.parse::<usize>().ok().and_then(|i| Format::ALL.get(i)) {
                doc.sheet.format = *f;
            }
        }
        "frei" => {
            if let Some(p) = pair() {
                doc.sheet.custom = (p.x, p.y);
            }
        }
        "blatt" => doc.origin = pair().unwrap_or(doc.origin),
        "version" => doc.info.version = val.parse().unwrap_or(0),
        "nullpunkt" => doc.zero = pair().unwrap_or(doc.zero),
        "nullrichtung" => doc.zero_dir = val.parse().ok(),
        "feld" => doc.block = Some(val == "1"),
        _ => {
            if let Some((_, text)) = doc.info.texts().into_iter().find(|(k, _)| *k == key) {
                *text = val.to_string();
            }
        }
    }
}

/// Wie `write_dxf`, zusätzlich Rahmen und Beschriftungsfeld auf eigenem Layer
pub fn write_dxf_with(doc: &Drawing, frame: &[Prim], font_file: &str) -> Vec<u8> {
    let mut w = W { s: String::new() };
    let ext = doc.extents().unwrap_or((v(0.0, 0.0), v(420.0, 297.0)));
    write_info(&mut w, doc);
    w.g(0, "SECTION");
    w.g(2, "HEADER");
    w.g(9, "$ACADVER");
    w.g(1, "AC1009");
    w.g(9, "$INSBASE");
    w.pt(10, v(0.0, 0.0));
    w.g(9, "$EXTMIN");
    w.pt(10, ext.0);
    w.g(9, "$EXTMAX");
    w.pt(10, ext.1);
    w.g(9, "$DIMTXT");
    w.f(40, doc.style.text_size);
    w.g(9, "$DIMASZ");
    w.f(40, doc.style.arrow_len);
    w.g(9, "$DIMEXE");
    w.f(40, doc.style.ext_len);
    w.g(9, "$DIMEXO");
    w.f(40, doc.style.offset_point);
    w.g(9, "$DIMGAP");
    w.f(40, doc.style.text_gap);
    w.g(9, "$DIMDLI");
    w.f(40, doc.style.offset_line);
    w.g(9, "$DIMSCALE");
    w.f(40, doc.style.scale);
    w.g(9, "$LTSCALE");
    w.f(40, doc.style.scale);
    // Blatt und Nachkommastellen in den freien Benutzervariablen (0 = nicht angegeben)
    w.g(9, "$USERI1");
    w.i(70, if doc.sheet.format == Format::A3 { 3 } else { 4 });
    w.g(9, "$USERI2");
    w.i(70, if doc.sheet.landscape { 1 } else { 2 });
    w.g(9, "$USERI3");
    w.i(70, doc.style.decimals as i64 + 1);
    w.g(0, "ENDSEC");

    w.g(0, "SECTION");
    w.g(2, "TABLES");
    w.g(0, "TABLE");
    w.g(2, "LTYPE");
    w.i(70, LType::ALL.len() as i64);
    for lt in LType::ALL {
        w.g(0, "LTYPE");
        w.g(2, lt.dxf_name());
        w.i(70, 0);
        w.g(3, lt.label());
        w.i(72, 65);
        let pat = lt.pattern();
        w.i(73, pat.len() as i64);
        w.f(40, pat.iter().sum::<f64>());
        for (i, p) in pat.iter().enumerate() {
            w.f(49, if i % 2 == 0 { *p } else { -*p });
        }
    }
    w.g(0, "ENDTAB");
    w.g(0, "TABLE");
    w.g(2, "APPID");
    w.i(70, 1);
    w.g(0, "APPID");
    w.g(2, "ME10NT");
    w.i(70, 0);
    w.g(0, "ENDTAB");
    w.g(0, "TABLE");
    w.g(2, "LAYER");
    w.i(70, (doc.layers.len() + usize::from(!frame.is_empty())) as i64);
    for l in &doc.layers {
        w.g(0, "LAYER");
        w.g(2, &aci_name_ok(&l.name));
        w.i(70, 0);
        w.i(62, if l.visible { l.color as i64 } else { -(l.color as i64) });
        w.g(6, l.ltype.dxf_name());
    }
    if !frame.is_empty() {
        w.g(0, "LAYER");
        w.g(2, frame::LAYER);
        w.i(70, 0);
        w.i(62, 7);
        w.g(6, "CONTINUOUS");
    }
    w.g(0, "ENDTAB");
    w.g(0, "TABLE");
    w.g(2, "STYLE");
    w.i(70, 1);
    w.g(0, "STYLE");
    w.g(2, "STANDARD");
    w.i(70, 0);
    w.f(40, 0.0);
    w.f(41, 1.0);
    w.f(50, 0.0);
    w.i(71, 0);
    w.f(42, 2.5);
    let font = std::path::Path::new(font_file.trim()).file_name().and_then(|n| n.to_str());
    w.g(3, font.unwrap_or("txt"));
    w.g(4, "");
    w.g(0, "ENDTAB");
    w.g(0, "ENDSEC");

    // blocks for dimensions
    w.g(0, "SECTION");
    w.g(2, "BLOCKS");
    let mut dim_no = 0;
    for e in &doc.ents {
        if let Kind::Dim(d) = &e.kind {
            dim_no += 1;
            let name = format!("*D{}", dim_no);
            w.g(0, "BLOCK");
            w.g(8, "0");
            w.g(2, &name);
            w.i(70, 1);
            w.pt(10, v(0.0, 0.0));
            w.g(3, &name);
            write_dim_geo(&mut w, doc, e, &d.geometry());
            w.g(0, "ENDBLK");
            w.g(8, "0");
        }
    }
    w.g(0, "ENDSEC");

    w.g(0, "SECTION");
    w.g(2, "ENTITIES");
    let mut dim_no = 0;
    for e in &doc.ents {
        match &e.kind {
            Kind::Line { a, b } => {
                ent_head(&mut w, "LINE", doc, e);
                w.pt(10, *a);
                w.pt(11, *b);
                if let Some(width) = e.width {
                    w.g(1001, "ME10NT");
                    w.f(1040, width);
                }
            }
            Kind::Circle { c, r } => {
                ent_head(&mut w, "CIRCLE", doc, e);
                w.pt(10, *c);
                w.f(40, *r);
            }
            Kind::Arc { c, r, a0, a1 } => {
                ent_head(&mut w, "ARC", doc, e);
                w.pt(10, *c);
                w.f(40, *r);
                w.f(50, norm_ang(*a0).to_degrees());
                w.f(51, norm_ang(*a1).to_degrees());
            }
            Kind::Poly { pts, closed } => {
                ent_head(&mut w, "POLYLINE", doc, e);
                w.i(66, 1);
                w.pt(10, v(0.0, 0.0));
                w.i(70, if *closed { 1 } else { 0 });
                for p in pts {
                    ent_head(&mut w, "VERTEX", doc, e);
                    w.pt(10, *p);
                }
                ent_head(&mut w, "SEQEND", doc, e);
            }
            Kind::Text { p, h, rot, s } => write_text(&mut w, doc, e, &TextPrim { p: *p, h: *h, rot: *rot, s: s.clone(), align: Align::Left }),
            Kind::Hatch { pts, angle, dist } => {
                for (a, b) in hatch_lines(pts, *angle, *dist) {
                    ent_head(&mut w, "LINE", doc, e);
                    w.pt(10, a);
                    w.pt(11, b);
                }
            }
            Kind::Dim(d) => {
                dim_no += 1;
                ent_head(&mut w, "DIMENSION", doc, e);
                w.g(2, &format!("*D{}", dim_no));
                let g = d.geometry();
                let tp = g.texts.first().map(|t| t.p).unwrap_or(v(0.0, 0.0));
                match &d.kind {
                    DimKind::Linear { p1, p2, q, angle } => {
                        let n = V::from_angle(*angle).perp();
                        let a = *p1 + n * (*q - *p1).dot(n);
                        w.pt(10, a);
                        w.pt(11, tp);
                        let aligned = (*p2 - *p1).norm().dot(V::from_angle(*angle)).abs() > 1.0 - 1e-9 && angle.rem_euclid(PI / 2.0).abs() > 1e-9;
                        w.i(70, if aligned { 1 } else { 0 });
                        if let Some(t) = &d.text {
                            w.g(1, t);
                        }
                        w.pt(13, *p1);
                        w.pt(14, *p2);
                        if !aligned {
                            w.f(50, angle.to_degrees());
                        }
                    }
                    DimKind::Radius { c, r, q } => {
                        let e = (*q - *c).norm();
                        w.pt(10, *c);
                        w.pt(11, tp);
                        w.i(70, 4);
                        if let Some(t) = &d.text {
                            w.g(1, t);
                        }
                        w.pt(15, *c + e * *r);
                        w.f(40, 0.0);
                    }
                    DimKind::Diameter { c, r, q } => {
                        let e = (*q - *c).norm();
                        w.pt(10, *c + e * *r);
                        w.pt(11, tp);
                        w.i(70, 3);
                        if let Some(t) = &d.text {
                            w.g(1, t);
                        }
                        w.pt(15, *c - e * *r);
                        w.f(40, 0.0);
                    }
                    DimKind::Angle { vtx, p1, p2, q } => {
                        w.pt(10, *vtx);
                        w.pt(11, tp);
                        w.i(70, 2);
                        if let Some(t) = &d.text {
                            w.g(1, t);
                        }
                        w.pt(13, *vtx);
                        w.pt(14, *p1);
                        w.pt(15, *p2);
                        w.pt(16, *q);
                    }
                }
                // Pfeilart je Maß
                w.g(1001, "ME10NT");
                w.i(1070, match d.style.arrow { ArrowMode::Auto => 0, ArrowMode::Inside => 1, ArrowMode::Outside => 2 });
                w.i(1070, d.style.arrow_fill as i64);
                if let Some(at) = d.text_at {
                    w.f(1040, at.x);
                    w.f(1040, at.y);
                }
            }
        }
    }
    let at = |p: V| doc.origin + p * doc.style.scale;
    for prim in frame {
        match prim {
            Prim::Line { a, b, .. } => {
                w.g(0, "LINE");
                w.g(8, frame::LAYER);
                w.pt(10, at(*a));
                w.pt(11, at(*b));
            }
            Prim::Text { p, h, s, align } => {
                w.g(0, "TEXT");
                w.g(8, frame::LAYER);
                w.pt(10, at(*p));
                w.f(40, *h * doc.style.scale);
                w.g(1, s);
                if *align != Align::Left {
                    w.i(72, if *align == Align::Center { 1 } else { 2 });
                    w.pt(11, at(*p));
                }
            }
        }
    }
    w.g(0, "ENDSEC");
    w.g(0, "EOF");
    // text is written in Windows-1252
    w.s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
}

// ------------------------------------------------------------------ reading

pub fn decode_text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

type Pair = (i32, String);

fn pairs(text: &str) -> Vec<Pair> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::with_capacity(lines.len() / 2);
    let mut i = 0;
    while i + 1 < lines.len() {
        if let Ok(c) = lines[i].trim().parse::<i32>() {
            out.push((c, lines[i + 1].trim_end_matches('\r').to_string()));
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

#[derive(Default, Clone)]
struct RawEnt {
    kind: String,
    d: Vec<Pair>,
    verts: Vec<Vec<Pair>>, // POLYLINE vertices
}

impl RawEnt {
    fn f(&self, code: i32) -> Option<f64> {
        self.d.iter().find(|p| p.0 == code).and_then(|p| p.1.trim().parse().ok())
    }
    fn fd(&self, code: i32, def: f64) -> f64 {
        self.f(code).unwrap_or(def)
    }
    fn s(&self, code: i32) -> Option<&str> {
        self.d.iter().find(|p| p.0 == code).map(|p| p.1.as_str())
    }
    fn pt(&self, base: i32) -> V {
        v(self.fd(base, 0.0), self.fd(base + 10, 0.0))
    }
    fn has(&self, code: i32) -> bool {
        self.d.iter().any(|p| p.0 == code)
    }
    fn all(&self, code: i32) -> Vec<f64> {
        self.d.iter().filter(|p| p.0 == code).filter_map(|p| p.1.trim().parse().ok()).collect()
    }
}

fn group_entities(prs: &[Pair]) -> Vec<RawEnt> {
    let mut out: Vec<RawEnt> = vec![];
    let mut cur: Option<RawEnt> = None;
    let mut in_poly = false;
    let mut vert: Option<Vec<Pair>> = None;
    for p in prs {
        if p.0 == 0 {
            if let Some(vv) = vert.take() {
                if let Some(c) = cur.as_mut() {
                    c.verts.push(vv);
                }
            }
            match p.1.as_str() {
                "VERTEX" if in_poly => {
                    vert = Some(vec![]);
                    continue;
                }
                "SEQEND" if in_poly => {
                    in_poly = false;
                    if let Some(c) = cur.take() {
                        out.push(c);
                    }
                    continue;
                }
                _ => {}
            }
            if let Some(c) = cur.take() {
                out.push(c);
            }
            in_poly = p.1 == "POLYLINE";
            cur = Some(RawEnt { kind: p.1.clone(), ..Default::default() });
        } else if let Some(vv) = vert.as_mut() {
            vv.push(p.clone());
        } else if let Some(c) = cur.as_mut() {
            c.d.push(p.clone());
        }
    }
    if let Some(vv) = vert.take() {
        if let Some(c) = cur.as_mut() {
            c.verts.push(vv);
        }
    }
    if let Some(c) = cur.take() {
        out.push(c);
    }
    out
}

fn bulge_arc(p0: V, p1: V, bulge: f64) -> Kind {
    let d = p0.dist(p1);
    let theta = 4.0 * bulge.atan();
    let r = d / (2.0 * (theta / 2.0).sin().abs());
    let mid = p0.mid(p1);
    let h = r * (theta / 2.0).cos();
    let n = (p1 - p0).perp().norm();
    let c = if bulge > 0.0 { mid - n * h } else { mid + n * h };
    let (a0, a1) = if bulge > 0.0 { ((p0 - c).ang(), (p1 - c).ang()) } else { ((p1 - c).ang(), (p0 - c).ang()) };
    Kind::Arc { c, r: r.abs(), a0, a1 }
}

fn poly_kinds(pts: Vec<V>, bulges: Vec<f64>, closed: bool) -> Vec<Kind> {
    if bulges.iter().all(|b| b.abs() < 1e-12) {
        return vec![Kind::Poly { pts, closed }];
    }
    let n = pts.len();
    let mut out = vec![];
    for i in 0..n {
        if i + 1 >= n && !closed {
            break;
        }
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let bu = bulges.get(i).copied().unwrap_or(0.0);
        if bu.abs() < 1e-12 {
            out.push(Kind::Line { a, b });
        } else {
            out.push(bulge_arc(a, b, bu));
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Ins {
    t: V,
    sx: f64,
    sy: f64,
    rot: f64,
}

fn ins_pt(i: &Ins, p: V) -> V {
    v(p.x * i.sx, p.y * i.sy).rot(i.rot) + i.t
}

fn entity_kinds(r: &RawEnt, blocks: &HashMap<String, Vec<RawEnt>>, depth: usize, out: &mut Vec<(Kind, Option<String>, Option<u8>)>) {
    let layer = r.s(8).map(|s| s.to_string());
    let color = r.f(62).map(|c| c as i64).filter(|c| *c > 0 && *c < 256).map(|c| c as u8);
    let mut push = |k: Kind| out.push((k, layer.clone(), color));
    match r.kind.as_str() {
        "LINE" => push(Kind::Line { a: r.pt(10), b: r.pt(11) }),
        "CIRCLE" => push(Kind::Circle { c: r.pt(10), r: r.fd(40, 1.0) }),
        "ARC" => push(Kind::Arc { c: r.pt(10), r: r.fd(40, 1.0), a0: r.fd(50, 0.0).to_radians(), a1: r.fd(51, 360.0).to_radians() }),
        "POINT" => {
            let p = r.pt(10);
            push(Kind::Line { a: p - v(0.5, 0.0), b: p + v(0.5, 0.0) });
            push(Kind::Line { a: p - v(0.0, 0.5), b: p + v(0.0, 0.5) });
        }
        "LWPOLYLINE" => {
            let xs = r.all(10);
            let ys = r.all(20);
            // bulges follow their vertex: walk the pairs in order
            let mut pts = vec![];
            let mut bul = vec![];
            for p in &r.d {
                match p.0 {
                    10 => {
                        pts.push(v(p.1.trim().parse().unwrap_or(0.0), 0.0));
                        bul.push(0.0);
                    }
                    20 => {
                        if let Some(l) = pts.last_mut() {
                            l.y = p.1.trim().parse().unwrap_or(0.0);
                        }
                    }
                    42 => {
                        if let Some(l) = bul.last_mut() {
                            *l = p.1.trim().parse().unwrap_or(0.0);
                        }
                    }
                    _ => {}
                }
            }
            let _ = (xs, ys);
            if pts.len() >= 2 {
                for k in poly_kinds(pts, bul, (r.fd(70, 0.0) as i64) & 1 == 1) {
                    push(k);
                }
            }
        }
        "POLYLINE" => {
            let mut pts = vec![];
            let mut bul = vec![];
            for vt in &r.verts {
                let vr = RawEnt { kind: "V".into(), d: vt.clone(), verts: vec![] };
                if (vr.fd(70, 0.0) as i64) & 16 != 0 {
                    continue;
                }
                pts.push(vr.pt(10));
                bul.push(vr.fd(42, 0.0));
            }
            if pts.len() >= 2 {
                for k in poly_kinds(pts, bul, (r.fd(70, 0.0) as i64) & 1 == 1) {
                    push(k);
                }
            }
        }
        "SOLID" | "TRACE" => {
            let (a, b, c, d) = (r.pt(10), r.pt(11), r.pt(12), r.pt(13));
            let pts = if c.dist(d) < 1e-12 { vec![a, b, c] } else { vec![a, b, d, c] };
            push(Kind::Poly { pts, closed: true });
        }
        "3DFACE" => push(Kind::Poly { pts: vec![r.pt(10), r.pt(11), r.pt(12), r.pt(13)], closed: true }),
        "TEXT" | "ATTRIB" | "ATTDEF" => {
            let s = r.s(1).unwrap_or("").to_string();
            let h = r.fd(40, 2.5);
            let mut p = r.pt(10);
            let hal = r.fd(72, 0.0) as i64;
            if (hal != 0 || r.fd(73, 0.0) != 0.0) && r.has(11) {
                p = r.pt(11);
                // approximate: shift so that the text starts at the left
                let w = s.chars().count() as f64 * h * 0.6;
                let rot = r.fd(50, 0.0).to_radians();
                let sh = if hal == 1 || hal == 4 { w / 2.0 } else if hal == 2 { w } else { 0.0 };
                p = p - V::from_angle(rot) * sh;
            }
            push(Kind::Text { p, h, rot: r.fd(50, 0.0).to_radians(), s });
        }
        "MTEXT" => {
            let mut s: String = r.d.iter().filter(|p| p.0 == 3).map(|p| p.1.clone()).collect::<String>() + r.s(1).unwrap_or("");
            s = s.replace("\\P", "\n").replace("\\p", "\n");
            // strip simple formatting codes like {\fArial;text}
            let mut clean = String::new();
            let mut skip = false;
            for ch in s.chars() {
                match ch {
                    '{' | '}' => {}
                    '\\' => skip = true,
                    ';' if skip => skip = false,
                    _ if skip => {}
                    _ => clean.push(ch),
                }
            }
            let rot = if r.has(50) { r.fd(50, 0.0).to_radians() } else if r.has(11) { (r.pt(11)).ang() } else { 0.0 };
            let h = r.fd(40, 2.5);
            let p = r.pt(10);
            push(Kind::Text { p: p - V::from_angle(rot + PI / 2.0) * h, h, rot, s: clean });
        }
        "ELLIPSE" => {
            let c = r.pt(10);
            let m = r.pt(11);
            let ratio = r.fd(40, 1.0);
            let a0 = r.fd(41, 0.0);
            let a1 = r.fd(42, 2.0 * PI);
            let sw = if norm_ang(a1 - a0) < 1e-9 { 2.0 * PI } else { norm_ang(a1 - a0) };
            let mv = m.perp() * ratio;
            let n = 72;
            let pts: Vec<V> = (0..=n).map(|i| {
                let t = a0 + sw * i as f64 / n as f64;
                c + m * t.cos() + mv * t.sin()
            }).collect();
            push(Kind::Poly { pts, closed: false });
        }
        "SPLINE" => {
            let xs = r.all(10);
            let ys = r.all(20);
            let pts: Vec<V> = xs.iter().zip(ys.iter()).map(|(x, y)| v(*x, *y)).collect();
            if pts.len() >= 2 {
                push(Kind::Poly { pts, closed: false });
            }
        }
        "INSERT" => {
            if depth > 6 {
                return;
            }
            if let Some(name) = r.s(2) {
                if let Some(ents) = blocks.get(name) {
                    let ins = Ins { t: r.pt(10), sx: r.fd(41, 1.0), sy: r.fd(42, 1.0), rot: r.fd(50, 0.0).to_radians() };
                    let mut inner = vec![];
                    for e in ents {
                        entity_kinds(e, blocks, depth + 1, &mut inner);
                    }
                    for (mut k, l, c) in inner {
                        map_kind(&mut k, &ins);
                        // layer "0" inside blocks takes the layer of the insert
                        let lay = match (&l, &layer) {
                            (Some(x), Some(ly)) if x == "0" => Some(ly.clone()),
                            _ => l.or(layer.clone()),
                        };
                        out.push((k, lay, c.or(color)));
                    }
                }
            }
        }
        "DIMENSION" => {
            let t = r.fd(70, 0.0) as i64 & 7;
            let mut text = r.s(1).map(|s| s.to_string()).filter(|s| !s.trim().is_empty());
            if text.as_deref() == Some("<>") {
                text = None;
            }
            let mut dim: Option<DimKind> = None;
            match t {
                0 | 1 => {
                    let (p1, p2, q) = (r.pt(13), r.pt(14), r.pt(10));
                    let angle = if t == 1 { (p2 - p1).ang() } else { r.fd(50, 0.0).to_radians() };
                    dim = Some(DimKind::Linear { p1, p2, q, angle });
                }
                3 => {
                    let (a, b) = (r.pt(10), r.pt(15));
                    let c = a.mid(b);
                    dim = Some(DimKind::Diameter { c, r: a.dist(b) / 2.0, q: r.pt(11) });
                }
                4 => {
                    let (c, p) = (r.pt(10), r.pt(15));
                    dim = Some(DimKind::Radius { c, r: c.dist(p), q: r.pt(11) });
                }
                _ => {}
            }
            // eigene Winkelmaße bleiben Maße; fremde werden als Geometrie übernommen
            let own: Vec<i64> = r.d.iter().filter(|p| p.0 == 1070).filter_map(|p| p.1.trim().parse().ok()).collect();
            if t == 2 && !own.is_empty() {
                dim = Some(DimKind::Angle { vtx: r.pt(10), p1: r.pt(14), p2: r.pt(15), q: r.pt(16) });
            }
            if let Some(kind) = dim {
                let mut style = DimStyle::default();
                if let [arrow, fill] = own[..] {
                    style.arrow = match arrow { 1 => ArrowMode::Inside, 2 => ArrowMode::Outside, _ => ArrowMode::Auto };
                    style.arrow_fill = fill != 0;
                }
                let at: Vec<f64> = r.d.iter().filter(|p| p.0 == 1040).filter_map(|p| p.1.trim().parse().ok()).collect();
                let text_at = match at[..] {
                    [x, y] if r.s(1001) == Some("ME10NT") => Some(v(x, y)),
                    _ => None,
                };
                push(Kind::Dim(Dim { kind, text, style, text_at }));
            } else if let Some(name) = r.s(2) {
                // fall back to the geometry stored in the dimension's block
                if let Some(ents) = blocks.get(name) {
                    for e in ents {
                        entity_kinds(e, blocks, depth + 1, out);
                    }
                    let n = out.len();
                    for item in out.iter_mut().skip(n.saturating_sub(ents.len())) {
                        if item.1.as_deref() == Some("0") || item.1.is_none() {
                            item.1 = layer.clone();
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

fn map_kind(k: &mut Kind, i: &Ins) {
    match k {
        Kind::Line { a, b } => {
            *a = ins_pt(i, *a);
            *b = ins_pt(i, *b);
        }
        Kind::Circle { c, r } => {
            *c = ins_pt(i, *c);
            *r *= i.sx.abs();
        }
        Kind::Arc { c, r, a0, a1 } => {
            *c = ins_pt(i, *c);
            *r *= i.sx.abs();
            let mirror = (i.sx < 0.0) != (i.sy < 0.0);
            let f = |a: f64| {
                let d = V::from_angle(a);
                v(d.x * i.sx.signum(), d.y * i.sy.signum()).ang() + i.rot
            };
            let (n0, n1) = (f(*a0), f(*a1));
            if mirror {
                *a0 = n1;
                *a1 = n0;
            } else {
                *a0 = n0;
                *a1 = n1;
            }
        }
        Kind::Poly { pts, .. } | Kind::Hatch { pts, .. } => pts.iter_mut().for_each(|p| *p = ins_pt(i, *p)),
        Kind::Text { p, h, rot, .. } => {
            *p = ins_pt(i, *p);
            *h *= i.sy.abs();
            *rot += i.rot;
        }
        Kind::Dim(_) => {}
    }
}

pub fn read_dxf(bytes: &[u8]) -> Result<Drawing, String> {
    let text = decode_text(bytes);
    let prs = pairs(&text);
    if prs.is_empty() {
        return Err("Keine DXF-Daten gefunden".into());
    }
    let mut doc = Drawing { layers: vec![Layer { name: "0".into(), color: 7, ltype: LType::Solid, visible: true, frame: false, help: false }], ents: vec![], cur_layer: 0, style: DimStyle::default(), sheet: Sheet::default(), origin: v(f64::NAN, f64::NAN), info: TitleInfo::default(), block: None, zero: v(0.0, 0.0), zero_dir: None };
    for p in prs.iter().filter(|p| p.0 == 999) {
        read_info(&mut doc, &p.1);
    }
    // split sections
    let mut sections: HashMap<String, Vec<Pair>> = HashMap::new();
    let mut cur: Option<String> = None;
    let mut i = 0;
    while i < prs.len() {
        let p = &prs[i];
        if p.0 == 0 && p.1 == "SECTION" && i + 1 < prs.len() && prs[i + 1].0 == 2 {
            cur = Some(prs[i + 1].1.clone());
            i += 2;
            continue;
        }
        if p.0 == 0 && p.1 == "ENDSEC" {
            cur = None;
        } else if let Some(c) = &cur {
            sections.entry(c.clone()).or_default().push(p.clone());
        }
        i += 1;
    }
    // header: dimension variables
    if let Some(h) = sections.get("HEADER") {
        let mut var = String::new();
        for p in h {
            if p.0 == 9 {
                var = p.1.clone();
            } else if p.0 == 70 {
                match (var.as_str(), p.1.trim().parse::<i64>().unwrap_or(0)) {
                    ("$USERI1", 3) if doc.sheet.format == Format::A4 => doc.sheet.format = Format::A3,
                    ("$USERI2", x @ (1 | 2)) => doc.sheet.landscape = x == 1,
                    ("$USERI3", x @ 1..=7) => doc.style.decimals = x as usize - 1,
                    _ => {}
                }
            }
        }
    }
    if let Some(h) = sections.get("HEADER") {
        let mut var = String::new();
        for p in h {
            if p.0 == 9 {
                var = p.1.clone();
            } else if p.0 == 40 {
                let x: f64 = p.1.trim().parse().unwrap_or(0.0);
                match var.as_str() {
                    "$DIMTXT" if x > 0.0 => doc.style.text_size = x,
                    "$DIMASZ" if x > 0.0 => doc.style.arrow_len = x,
                    "$DIMEXE" if x >= 0.0 => doc.style.ext_len = x,
                    "$DIMEXO" if x >= 0.0 => doc.style.offset_point = x,
                    "$DIMGAP" if x >= 0.0 => doc.style.text_gap = x,
                    "$DIMDLI" if x >= 0.0 => doc.style.offset_line = x,
                    "$DIMSCALE" if x > 0.0 => doc.style.scale = x,
                    _ => {}
                }
            }
        }
    }
    // layer table
    if let Some(t) = sections.get("TABLES") {
        let mut in_layer = false;
        let mut cur_l: Option<Layer> = None;
        for p in t {
            if p.0 == 0 {
                if let Some(l) = cur_l.take() {
                    if l.name != frame::LAYER && !doc.layers.iter().any(|x| x.name.eq_ignore_ascii_case(&l.name)) {
                        doc.layers.push(l);
                    }
                }
                in_layer = p.1 == "LAYER";
                if in_layer {
                    cur_l = Some(Layer { name: String::new(), color: 7, ltype: LType::Solid, visible: true, frame: false, help: false });
                }
            } else if in_layer {
                if let Some(l) = cur_l.as_mut() {
                    match p.0 {
                        2 => l.name = p.1.clone(),
                        62 => {
                            let c: i64 = p.1.trim().parse().unwrap_or(7);
                            if c < 0 {
                                l.visible = false;
                            }
                            l.color = c.unsigned_abs().clamp(1, 255) as u8;
                        }
                        6 => l.ltype = LType::from_dxf(&p.1),
                        70 => {
                            if p.1.trim().parse::<i64>().unwrap_or(0) & 1 != 0 {
                                l.visible = false;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some(l) = cur_l.take() {
            if !l.name.is_empty() && l.name != frame::LAYER && !doc.layers.iter().any(|x| x.name.eq_ignore_ascii_case(&l.name)) {
                doc.layers.push(l);
            }
        }
        // the layer named "0" from the file overrides the default
    }
    // blocks
    let mut blocks: HashMap<String, Vec<RawEnt>> = HashMap::new();
    if let Some(b) = sections.get("BLOCKS") {
        let raws = group_entities(b);
        let mut name: Option<String> = None;
        for r in raws {
            match r.kind.as_str() {
                "BLOCK" => name = r.s(2).map(|s| s.to_string()),
                "ENDBLK" => name = None,
                _ => {
                    if let Some(n) = &name {
                        blocks.entry(n.clone()).or_default().push(r);
                    }
                }
            }
        }
    }
    let mut all: Vec<(Kind, Option<String>, Option<u8>)> = vec![];
    let mut widths: Vec<(usize, f64)> = vec![];
    if let Some(e) = sections.get("ENTITIES") {
        for r in group_entities(e).iter().filter(|r| r.s(8) != Some(frame::LAYER)) {
            if let Some(width) = r.f(1040).filter(|_| r.kind == "LINE" && r.s(1001) == Some("ME10NT")) {
                widths.push((all.len(), width));
            }
            entity_kinds(r, &blocks, 0, &mut all);
        }
    } else {
        // some files have no sections: treat everything as entities
        for r in &group_entities(&prs) {
            if let Some(width) = r.f(1040).filter(|_| r.kind == "LINE" && r.s(1001) == Some("ME10NT")) {
                widths.push((all.len(), width));
            }
            entity_kinds(r, &blocks, 0, &mut all);
        }
    }
    for (k, l, c) in all {
        let layer = match l {
            Some(n) => doc.layer_index(&n),
            None => 0,
        };
        doc.ents.push(Ent { width: None, layer, color: c, kind: k });
    }
    doc.apply_dim_sizes();
    for (i, width) in widths {
        if let Some(e) = doc.ents.get_mut(i) {
            e.width = Some(width);
        }
    }
    for name in prs.iter().filter(|p| p.0 == 999).filter_map(|p| p.1.strip_prefix("ME10NT:rahmenlayer=")) {
        if let Some(l) = doc.layers.iter_mut().find(|l| l.name == name) {
            l.frame = true;
        }
    }
    for name in prs.iter().filter(|p| p.0 == 999).filter_map(|p| p.1.strip_prefix("ME10NT:hilfslayer=")) {
        if let Some(l) = doc.layers.iter_mut().find(|l| l.name == name) {
            l.help = true;
        }
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_sheet_and_dimension_sizes_survive_saving() {
        let mut d = Drawing::default();
        d.style = DimStyle { scale: 20.0, text_size: 5.0, decimals: 0, offset_line: 9.0, ..DimStyle::default() };
        d.sheet = Sheet { format: Format::Custom, landscape: false, custom: (600.0, 297.0) };
        d.origin = v(-12.5, 7.0);
        d.info = TitleInfo { kunde: "Familie Müller".into(), benennung: "Schrank".into(), version: 3, ..Default::default() };
        let style = DimStyle { arrow: ArrowMode::Outside, arrow_fill: false, ..d.style.clone() };
        let kind = DimKind::Angle { vtx: v(0.0, 0.0), p1: v(40.0, 0.0), p2: v(30.0, 30.0), q: v(30.0, 8.0) };
        d.ents.push(Ent { width: None, layer: 0, color: None, kind: Kind::Dim(Dim { text_at: None, kind, text: None, style }) });
        let back = read_dxf(&write_dxf(&d)).unwrap();
        assert_eq!((back.style.scale, back.style.text_size, back.style.decimals, back.style.offset_line), (20.0, 5.0, 0, 9.0));
        assert_eq!(back.sheet, d.sheet);
        assert_eq!((back.origin, &back.info), (d.origin, &d.info));
        let prims = frame::layout(&d, &Default::default(), &Default::default(), None);
        let framed = write_dxf_with(&d, &prims, "");
        assert!(framed.len() > write_dxf(&d).len());
        assert_eq!(write_dxf(&read_dxf(&framed).unwrap()), write_dxf(&d), "Rahmen wird nicht mitgelesen");
        let Kind::Dim(dim) = &back.ents[0].kind else { panic!("kein Maß") };
        assert_eq!((dim.style.text_size, dim.style.scale), (5.0, 20.0));
        assert!(dim.style.arrow == ArrowMode::Outside && !dim.style.arrow_fill);
        assert_eq!(write_dxf(&back), write_dxf(&d), "unverändert");
    }

    #[test]
    fn roundtrip_and_demo() {
        let mut d = Drawing::default();
        let st = DimStyle::default();
        let mk = |k: Kind, layer: usize| Ent { width: None, layer, color: None, kind: k };
        d.ents.push(mk(Kind::Poly { pts: vec![v(0.0, 0.0), v(100.0, 0.0), v(100.0, 60.0), v(0.0, 60.0)], closed: true }, 0));
        d.ents.push(mk(Kind::Circle { c: v(50.0, 30.0), r: 12.0 }, 0));
        d.ents.push(mk(Kind::Arc { c: v(0.0, 0.0), r: 20.0, a0: 0.0, a1: 1.2 }, 0));
        d.ents.push(mk(Kind::Hatch { pts: vec![v(10.0, 10.0), v(30.0, 10.0), v(30.0, 25.0), v(10.0, 25.0)], angle: 0.785, dist: 2.0 }, 0));
        d.ents.push(mk(Kind::Text { p: v(60.0, 50.0), h: 3.5, rot: 0.0, s: "Bohrung \u{c4}".into() }, 0));
        d.ents.push(mk(Kind::Dim(Dim { text_at: None, kind: DimKind::Linear { p1: v(0.0, 0.0), p2: v(100.0, 0.0), q: v(50.0, -12.0), angle: 0.0 }, text: None, style: st.clone() }), 1));
        d.ents.push(mk(Kind::Dim(Dim { text_at: None, kind: DimKind::Linear { p1: v(100.0, 0.0), p2: v(100.0, 60.0), q: v(115.0, 30.0), angle: PI / 2.0 }, text: None, style: st.clone() }), 1));
        d.ents.push(mk(Kind::Dim(Dim { text_at: None, kind: DimKind::Diameter { c: v(50.0, 30.0), r: 12.0, q: v(58.0, 36.0) }, text: None, style: st.clone() }), 1));
        d.ents.push(mk(Kind::Dim(Dim { text_at: None, kind: DimKind::Radius { c: v(0.0, 0.0), r: 20.0, q: v(30.0, 22.0) }, text: None, style: st.clone() }), 1));
        d.ents.push(mk(Kind::Dim(Dim { text_at: None, kind: DimKind::Angle { vtx: v(0.0, 0.0), p1: v(40.0, 0.0), p2: v(30.0, 30.0), q: v(30.0, 8.0) }, text: None, style: st.clone() }), 1));
        let bytes = write_dxf(&d);
        std::fs::create_dir_all("shots").unwrap();
        std::fs::write("shots/demo.dxf", &bytes).unwrap();
        let back = read_dxf(&bytes).unwrap();
        let dims = back.ents.iter().filter(|e| matches!(e.kind, Kind::Dim(_))).count();
        assert_eq!(dims, 5, "auch das Winkelmaß bleibt ein Maß");
        assert!(back.ents.len() >= d.ents.len());
    }
}
