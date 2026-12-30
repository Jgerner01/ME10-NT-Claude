use crate::geom::*;
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LType {
    Solid,
    Dashed,
    Dotted,
    DashDot,
    Center,
    Phantom,
}

impl LType {
    pub const ALL: [LType; 6] = [
        LType::Solid,
        LType::Dashed,
        LType::Dotted,
        LType::DashDot,
        LType::Center,
        LType::Phantom,
    ];
    pub fn dxf_name(self) -> &'static str {
        match self {
            LType::Solid => "CONTINUOUS",
            LType::Dashed => "DASHED",
            LType::Dotted => "DOT",
            LType::DashDot => "DASHDOT",
            LType::Center => "CENTER",
            LType::Phantom => "PHANTOM",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            LType::Solid => "Durchgezogen",
            LType::Dashed => "Gestrichelt",
            LType::Dotted => "Gepunktet",
            LType::DashDot => "Strich-Punkt",
            LType::Center => "Mittellinie",
            LType::Phantom => "Phantom",
        }
    }
    pub fn from_dxf(s: &str) -> LType {
        let u = s.to_ascii_uppercase();
        match u.as_str() {
            "DASHED" | "HIDDEN" | "HIDDEN2" | "ACAD_ISO02W100" => LType::Dashed,
            "DOT" | "DOT2" | "DOTX2" | "DOTTED" => LType::Dotted,
            "DASHDOT" | "DASHDOT2" | "BORDER" | "BORDER2" => LType::DashDot,
            "CENTER" | "CENTER2" | "CENTERX2" => LType::Center,
            "PHANTOM" | "PHANTOM2" | "DIVIDE" | "DIVIDE2" => LType::Phantom,
            _ => LType::Solid,
        }
    }
    /// dash pattern in drawing units: dash, gap, dash, gap ...
    pub fn pattern(self) -> &'static [f64] {
        match self {
            LType::Solid => &[],
            LType::Dashed => &[6.0, 3.0],
            LType::Dotted => &[0.5, 2.5],
            LType::DashDot => &[8.0, 2.0, 0.5, 2.0],
            LType::Center => &[14.0, 2.5, 2.0, 2.5],
            LType::Phantom => &[14.0, 2.0, 2.0, 2.0, 2.0, 2.0],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub name: String,
    pub color: u8, // AutoCAD colour index 1..255
    pub ltype: LType,
    pub visible: bool,
    /// enthält einen übernommenen Zeichnungsrahmen: ersetzt den automatischen und wandert mit dem Blatt
    pub frame: bool,
    /// Konstruktionsgeometrie: wird nicht gedruckt und zählt nicht zur Zeichnung
    pub help: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ArrowMode {
    Auto,
    Inside,
    Outside,
}

/// Dimension settings. Names follow the ME10 commands (DIM_TEXT_SIZE, DIM_EXTENSION_LENGTH ...).
#[derive(Clone, Debug)]
pub struct DimStyle {
    pub text_size: f64,
    pub arrow_len: f64,
    pub ext_len: f64,
    pub offset_point: f64,
    pub text_gap: f64,
    pub offset_line: f64,
    pub decimals: usize,
    pub arrow: ArrowMode,
    pub arrow_fill: bool,
    /// Zeichnungsmaßstab 1:scale; die Längen oben sind Millimeter auf dem Papier
    pub scale: f64,
}

/// Blattformat für Anzeige und Druck
#[derive(Clone, Copy, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Format {
    #[default]
    A4,
    A3,
    A2,
    A1,
    A0,
    Custom,
}

impl Format {
    pub const ALL: [Format; 6] = [Format::A4, Format::A3, Format::A2, Format::A1, Format::A0, Format::Custom];
    pub fn label(self) -> &'static str {
        match self {
            Format::A4 => "A4",
            Format::A3 => "A3",
            Format::A2 => "A2",
            Format::A1 => "A1",
            Format::A0 => "A0",
            Format::Custom => "Frei",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sheet {
    pub format: Format,
    pub landscape: bool,
    /// Seiten des freien Formats in mm
    pub custom: (f64, f64),
}

impl Default for Sheet {
    fn default() -> Self {
        Sheet { format: Format::A4, landscape: true, custom: (420.0, 297.0) }
    }
}

/// Angaben für das Beschriftungsfeld, je Zeichnung gespeichert
#[derive(Clone, PartialEq, Debug, Default)]
pub struct TitleInfo {
    pub benennung: String,
    pub ersteller: String,
    pub kunde: String,
    pub strasse: String,
    pub ort: String,
    pub auftrag: String,
    pub created: String,
    pub changed: String,
    pub version: u32,
}

impl TitleInfo {
    /// Schlüssel im DXF und zugehöriger Wert
    pub fn texts(&mut self) -> [(&'static str, &mut String); 8] {
        [("benennung", &mut self.benennung), ("ersteller", &mut self.ersteller), ("kunde", &mut self.kunde), ("strasse", &mut self.strasse), ("ort", &mut self.ort), ("auftrag", &mut self.auftrag), ("erstellt", &mut self.created), ("geaendert", &mut self.changed)]
    }
}

impl DimStyle {
    /// Längen in Zeichnungseinheiten
    pub fn scaled(&self) -> DimStyle {
        let n = self.scale;
        DimStyle { text_size: self.text_size * n, arrow_len: self.arrow_len * n, ext_len: self.ext_len * n, offset_point: self.offset_point * n, text_gap: self.text_gap * n, offset_line: self.offset_line * n, ..self.clone() }
    }
}

impl Default for DimStyle {
    fn default() -> Self {
        DimStyle {
            text_size: 3.5,
            arrow_len: 3.0,
            ext_len: 2.0,
            offset_point: 1.0,
            text_gap: 1.0,
            offset_line: 7.0,
            decimals: 2,
            arrow: ArrowMode::Auto,
            arrow_fill: true,
            scale: 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub enum DimKind {
    /// two points, a point on the dimension line, direction angle of the dimension line
    Linear { p1: V, p2: V, q: V, angle: f64 },
    Radius { c: V, r: f64, q: V },
    Diameter { c: V, r: f64, q: V },
    Angle { vtx: V, p1: V, p2: V, q: V },
}

#[derive(Clone, Debug)]
pub struct Dim {
    pub kind: DimKind,
    pub text: Option<String>,
    pub style: DimStyle,
    /// von Hand verschobener Text (Ankerpunkt der Grundlinie); `None` = automatische Lage
    pub text_at: Option<V>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug)]
pub struct TextPrim {
    pub p: V,
    pub h: f64,
    pub rot: f64,
    pub s: String,
    pub align: Align,
}

#[derive(Default, Clone, Debug)]
pub struct DimGeo {
    pub lines: Vec<(V, V)>,
    pub arcs: Vec<(V, f64, f64, f64)>,
    pub arrows: Vec<[V; 3]>,
    pub texts: Vec<TextPrim>,
    pub filled: bool,
}

fn readable(rot: f64) -> f64 {
    // keep text readable (never upside down)
    let r = norm_ang(rot);
    if r > PI / 2.0 + 1e-9 && r <= 3.0 * PI / 2.0 + 1e-9 {
        r + PI
    } else {
        r
    }
}

fn arrow(tip: V, dir_to_base: V, len: f64) -> [V; 3] {
    let d = dir_to_base.norm();
    let base = tip + d * len;
    let w = len / 6.0;
    [tip, base + d.perp() * w, base - d.perp() * w]
}

impl Dim {
    pub fn value(&self) -> f64 {
        match &self.kind {
            DimKind::Linear { p1, p2, angle, .. } => (*p2 - *p1).dot(V::from_angle(*angle)).abs(),
            DimKind::Radius { r, .. } => *r,
            DimKind::Diameter { r, .. } => 2.0 * *r,
            DimKind::Angle { vtx, p1, p2, q } => {
                let (a0, sw) = angle_arc(*vtx, *p1, *p2, *q);
                let _ = a0;
                sw.to_degrees()
            }
        }
    }

    pub fn text_string(&self) -> String {
        let val = fmt_num(self.value(), self.style.decimals);
        let auto = match &self.kind {
            DimKind::Linear { .. } => val,
            DimKind::Radius { .. } => format!("R{}", val),
            DimKind::Diameter { .. } => format!("\u{d8}{}", val),
            DimKind::Angle { .. } => format!("{}\u{b0}", val),
        };
        match &self.text {
            Some(t) if !t.is_empty() => {
                if t.contains("<>") {
                    t.replace("<>", &auto)
                } else {
                    t.clone()
                }
            }
            _ => auto,
        }
    }

    pub fn geometry(&self) -> DimGeo {
        let st = &self.style.scaled();
        let mut g = DimGeo {
            filled: st.arrow_fill,
            ..Default::default()
        };
        let txt = self.text_string();
        let h = st.text_size;
        let tw = txt.chars().count() as f64 * h * 0.6;
        match &self.kind {
            DimKind::Linear { p1, p2, q, angle } => {
                let u = V::from_angle(*angle);
                let n = u.perp();
                let d1 = (*q - *p1).dot(n);
                let d2 = (*q - *p2).dot(n);
                let a = *p1 + n * d1;
                let b = *p2 + n * d2;
                let s1 = if d1 >= 0.0 { 1.0 } else { -1.0 };
                let s2 = if d2 >= 0.0 { 1.0 } else { -1.0 };
                if d1.abs() > st.offset_point {
                    g.lines.push((*p1 + n * (s1 * st.offset_point), a + n * (s1 * st.ext_len)));
                }
                if d2.abs() > st.offset_point {
                    g.lines.push((*p2 + n * (s2 * st.offset_point), b + n * (s2 * st.ext_len)));
                }
                let len = a.dist(b);
                let dir = (b - a).norm();
                let inside = match st.arrow {
                    ArrowMode::Inside => true,
                    ArrowMode::Outside => false,
                    ArrowMode::Auto => len >= 2.0 * st.arrow_len + 0.5 * st.scale,
                };
                let mut text_c = a.mid(b);
                if len < 1e-9 {
                    g.lines.push((a, b));
                } else if inside {
                    g.lines.push((a, b));
                    g.arrows.push(arrow(a, dir, st.arrow_len));
                    g.arrows.push(arrow(b, -dir, st.arrow_len));
                } else {
                    let t = st.arrow_len * 2.0;
                    g.lines.push((a - dir * t, b + dir * t));
                    g.arrows.push(arrow(a, -dir, st.arrow_len));
                    g.arrows.push(arrow(b, dir, st.arrow_len));
                    if tw > len {
                        // text moves outside, behind the second arrow
                        text_c = b + dir * (t + tw / 2.0 + st.text_gap);
                    }
                }
                let rot = readable(u.ang());
                let up = V::from_angle(rot + PI / 2.0);
                // neben die Maßlinie geschobener Text: Maßlinie bis unter den Text verlängern
                if let Some(at) = self.text_at {
                    let (s, off) = ((at - a).dot(dir), (at - a).dot(dir.perp()).abs());
                    if len > 1e-9 && off <= 2.0 * h + st.text_gap && !(0.0..=len).contains(&s) {
                        let (from, end) = if s < 0.0 { (a, s - tw / 2.0) } else { (b, s + tw / 2.0) };
                        g.lines.push((from, a + dir * end));
                    }
                }
                g.texts.push(TextPrim {
                    p: text_c + up * st.text_gap,
                    h,
                    rot,
                    s: txt,
                    align: Align::Center,
                });
            }
            DimKind::Radius { c, r, q } | DimKind::Diameter { c, r, q } => {
                let dia = matches!(self.kind, DimKind::Diameter { .. });
                let e = (*q - *c).norm();
                let pe = *c + e * *r;
                let outside = c.dist(*q) > *r;
                if dia {
                    let pf = *c - e * *r;
                    g.arrows.push(arrow(pe, -e, st.arrow_len));
                    g.arrows.push(arrow(pf, e, st.arrow_len));
                    if outside {
                        g.lines.push((pf, *q));
                        let sx = if e.x >= 0.0 { 1.0 } else { -1.0 };
                        let end = *q + v(sx * st.text_gap * 3.0, 0.0);
                        g.lines.push((*q, end));
                        g.texts.push(TextPrim {
                            p: end + v(sx * st.text_gap, -h * 0.35),
                            h,
                            rot: 0.0,
                            s: txt,
                            align: if sx > 0.0 { Align::Left } else { Align::Right },
                        });
                    } else {
                        g.lines.push((pf, pe));
                        let rot = readable(e.ang());
                        let up = V::from_angle(rot + PI / 2.0);
                        g.texts.push(TextPrim {
                            p: c.mid(pe) + up * st.text_gap,
                            h,
                            rot,
                            s: txt,
                            align: Align::Center,
                        });
                    }
                } else if outside {
                    g.arrows.push(arrow(pe, e, st.arrow_len));
                    g.lines.push((pe, *q));
                    let sx = if e.x >= 0.0 { 1.0 } else { -1.0 };
                    let end = *q + v(sx * st.text_gap * 3.0, 0.0);
                    g.lines.push((*q, end));
                    g.texts.push(TextPrim {
                        p: end + v(sx * st.text_gap, -h * 0.35),
                        h,
                        rot: 0.0,
                        s: txt,
                        align: if sx > 0.0 { Align::Left } else { Align::Right },
                    });
                } else {
                    g.arrows.push(arrow(pe, -e, st.arrow_len));
                    g.lines.push((pe, *c));
                    let rot = readable(e.ang());
                    let up = V::from_angle(rot + PI / 2.0);
                    g.texts.push(TextPrim {
                        p: c.mid(pe) + up * st.text_gap,
                        h,
                        rot,
                        s: txt,
                        align: Align::Center,
                    });
                }
            }
            DimKind::Angle { vtx, p1, p2, q } => {
                let rr = vtx.dist(*q).max(1e-6);
                let (a0, sw) = angle_arc(*vtx, *p1, *p2, *q);
                let a1 = a0 + sw;
                g.arcs.push((*vtx, rr, a0, a1));
                for p in [*p1, *p2] {
                    let pa = (p - *vtx).ang();
                    let ang = if norm_ang(pa - a0).min(norm_ang(a0 - pa)) < norm_ang(pa - a1).min(norm_ang(a1 - pa)) { a0 } else { a1 };
                    let dir = V::from_angle(ang);
                    let pd = vtx.dist(p);
                    if pd + st.offset_point < rr {
                        g.lines.push((*vtx + dir * (pd + st.offset_point), *vtx + dir * (rr + st.ext_len)));
                    }
                }
                g.arrows.push(arrow(*vtx + V::from_angle(a0) * rr, V::from_angle(a0 + PI / 2.0), st.arrow_len));
                g.arrows.push(arrow(*vtx + V::from_angle(a1) * rr, V::from_angle(a1 - PI / 2.0), st.arrow_len));
                let am = a0 + sw / 2.0;
                let rot = readable(am + PI / 2.0);
                let flipped = norm_ang(rot - (am + PI / 2.0)) > 1e-6 && norm_ang((am + PI / 2.0) - rot) > 1e-6;
                let radial = V::from_angle(am);
                let pos = *vtx + radial * (rr + st.text_gap + if flipped { h } else { 0.0 });
                g.texts.push(TextPrim { p: pos, h, rot, s: txt, align: Align::Center });
            }
        }
        if let (Some(at), Some(t)) = (self.text_at, g.texts.first_mut()) {
            t.p = at;
        }
        g
    }

    /// Ankerpunkt, an dem der Text ohne Verschieben stünde
    pub fn default_text_at(&self) -> Option<V> {
        Dim { text_at: None, ..self.clone() }.geometry().texts.first().map(|t| t.p)
    }

    pub fn defining_points(&self) -> Vec<V> {
        match &self.kind {
            DimKind::Linear { p1, p2, q, .. } => vec![*p1, *p2, *q],
            DimKind::Radius { c, q, .. } | DimKind::Diameter { c, q, .. } => vec![*c, *q],
            DimKind::Angle { vtx, p1, p2, q } => vec![*vtx, *p1, *p2, *q],
        }
    }
}

/// start angle and counter-clockwise sweep of the dimension arc
pub fn angle_arc(vtx: V, p1: V, p2: V, q: V) -> (f64, f64) {
    let a1 = (p1 - vtx).ang();
    let a2 = (p2 - vtx).ang();
    let aq = (q - vtx).ang();
    if in_sweep(aq, a1, a2) {
        (a1, norm_ang(a2 - a1))
    } else {
        (a2, norm_ang(a1 - a2))
    }
}

#[derive(Clone, Debug)]
pub enum Kind {
    Line { a: V, b: V },
    Circle { c: V, r: f64 },
    Arc { c: V, r: f64, a0: f64, a1: f64 },
    Poly { pts: Vec<V>, closed: bool },
    Text { p: V, h: f64, rot: f64, s: String },
    Dim(Dim),
    Hatch { pts: Vec<V>, angle: f64, dist: f64 },
}

#[derive(Clone, Debug)]
pub struct Ent {
    pub layer: usize,
    pub color: Option<u8>,
    pub kind: Kind,
    /// eigene Strichbreite in mm auf dem Papier (übernommener Rahmen)
    pub width: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Drawing {
    pub layers: Vec<Layer>,
    pub ents: Vec<Ent>,
    pub cur_layer: usize,
    pub style: DimStyle,
    pub sheet: Sheet,
    /// linke untere Blattecke in Zeichnungskoordinaten
    pub origin: V,
    pub info: TitleInfo,
    /// Beschriftungsfeld an oder aus; `None` = Vorgabe aus den Einstellungen
    pub block: Option<bool>,
    /// Nullpunkt, auf den sich Abstände von Hilfslinien beziehen
    pub zero: V,
    /// Richtung der Linie, auf der er liegt (Bogenmaß)
    pub zero_dir: Option<f64>,
}

impl Default for Drawing {
    fn default() -> Self {
        Drawing {
            layers: vec![
                Layer { name: "0".into(), color: 7, ltype: LType::Solid, visible: true, frame: false, help: false },
                Layer { name: "Bemassung".into(), color: 3, ltype: LType::Solid, visible: true, frame: false, help: false },
                Layer { name: "Mittellinien".into(), color: 1, ltype: LType::Center, visible: true, frame: false, help: false },
            ],
            ents: vec![],
            cur_layer: 0,
            style: DimStyle::default(),
            sheet: Sheet::default(),
            origin: v(0.0, 0.0),
            info: TitleInfo::default(),
            block: None,
            zero: v(0.0, 0.0),
            zero_dir: None,
        }
    }
}

impl Drawing {
    pub fn layer_index(&mut self, name: &str) -> usize {
        if let Some(i) = self.layers.iter().position(|l| l.name.eq_ignore_ascii_case(name)) {
            return i;
        }
        self.layers.push(Layer { name: name.to_string(), color: 7, ltype: LType::Solid, visible: true, frame: false, help: false });
        self.layers.len() - 1
    }

    pub fn delete_layer(&mut self, idx: usize) {
        if idx == 0 || idx >= self.layers.len() {
            return;
        }
        self.layers.remove(idx);
        for e in &mut self.ents {
            if e.layer == idx {
                e.layer = 0;
            } else if e.layer > idx {
                e.layer -= 1;
            }
        }
        if self.cur_layer == idx {
            self.cur_layer = 0;
        } else if self.cur_layer > idx {
            self.cur_layer -= 1;
        }
    }

    pub fn extents(&self) -> Option<(V, V)> {
        let mut mn = v(f64::MAX, f64::MAX);
        let mut mx = v(f64::MIN, f64::MIN);
        let mut any = false;
        let mut add = |p: V| {
            if p.x.is_finite() && p.y.is_finite() {
                mn.x = mn.x.min(p.x);
                mn.y = mn.y.min(p.y);
                mx.x = mx.x.max(p.x);
                mx.y = mx.y.max(p.y);
                any = true;
            }
        };
        for e in self.ents.iter().filter(|e| !self.is_help(e)) {
            match &e.kind {
                Kind::Line { a, b } => {
                    add(*a);
                    add(*b)
                }
                Kind::Circle { c, r } | Kind::Arc { c, r, .. } => {
                    add(*c + v(*r, *r));
                    add(*c - v(*r, *r))
                }
                Kind::Poly { pts, .. } | Kind::Hatch { pts, .. } => pts.iter().for_each(|p| add(*p)),
                Kind::Text { p, h, s, .. } => {
                    add(*p);
                    add(*p + v(*h * 0.6 * s.chars().count() as f64, *h))
                }
                Kind::Dim(d) => {
                    d.defining_points().into_iter().for_each(&mut add);
                    for t in d.geometry().texts {
                        add(t.p)
                    }
                }
            }
        }
        if any { Some((mn, mx)) } else { None }
    }
}

// ---------------------------------------------------------------- transforms

#[derive(Clone, Copy)]
pub enum Xf {
    Move(V),
    Rot(V, f64),
    Mirror(V, V),
    Scale(V, f64),
}

impl Xf {
    pub fn pt(self, p: V) -> V {
        match self {
            Xf::Move(d) => p + d,
            Xf::Scale(c, k) => c + (p - c) * k,
            Xf::Rot(c, a) => p.rot_about(c, a),
            Xf::Mirror(a, b) => {
                let d = (b - a).norm();
                let rel = p - a;
                let par = d * rel.dot(d);
                a + par * 2.0 - rel
            }
        }
    }
    pub fn ang(self, ang: f64) -> f64 {
        match self {
            Xf::Move(_) | Xf::Scale(..) => ang,
            Xf::Rot(_, a) => ang + a,
            Xf::Mirror(a, b) => 2.0 * (b - a).ang() - ang,
        }
    }
    fn flips(self) -> bool {
        matches!(self, Xf::Mirror(..))
    }
    pub fn k(self) -> f64 {
        match self {
            Xf::Scale(_, k) => k,
            _ => 1.0,
        }
    }
}

impl Ent {
    pub fn transform(&mut self, xf: Xf) {
        if let Kind::Dim(d) = &mut self.kind {
            d.text_at = d.text_at.map(|t| xf.pt(t));
        }
        match &mut self.kind {
            Kind::Line { a, b } => {
                *a = xf.pt(*a);
                *b = xf.pt(*b);
            }
            Kind::Circle { c, r } => {
                *c = xf.pt(*c);
                *r *= xf.k();
            }
            Kind::Arc { c, r, a0, a1 } => {
                *c = xf.pt(*c);
                *r *= xf.k();
                let (n0, n1) = (xf.ang(*a0), xf.ang(*a1));
                if xf.flips() {
                    *a0 = n1;
                    *a1 = n0;
                } else {
                    *a0 = n0;
                    *a1 = n1;
                }
            }
            Kind::Poly { pts, .. } => pts.iter_mut().for_each(|p| *p = xf.pt(*p)),
            Kind::Hatch { pts, angle, .. } => {
                pts.iter_mut().for_each(|p| *p = xf.pt(*p));
                *angle = xf.ang(*angle);
            }
            Kind::Text { p, rot, h, .. } => {
                *p = xf.pt(*p);
                *rot = xf.ang(*rot);
                *h *= xf.k();
            }
            Kind::Dim(d) => match &mut d.kind {
                DimKind::Linear { p1, p2, q, angle } => {
                    *p1 = xf.pt(*p1);
                    *p2 = xf.pt(*p2);
                    *q = xf.pt(*q);
                    *angle = xf.ang(*angle);
                }
                DimKind::Radius { c, q, r } | DimKind::Diameter { c, q, r } => {
                    *c = xf.pt(*c);
                    *q = xf.pt(*q);
                    *r *= xf.k();
                }
                DimKind::Angle { vtx, p1, p2, q } => {
                    *vtx = xf.pt(*vtx);
                    *p1 = xf.pt(*p1);
                    *p2 = xf.pt(*p2);
                    *q = xf.pt(*q);
                }
            },
        }
    }

    /// Distance from point to the drawn shape (for picking).
    pub fn dist_to(&self, p: V) -> f64 {
        match &self.kind {
            Kind::Line { a, b } => seg_dist(p, *a, *b),
            Kind::Circle { c, r } => (p.dist(*c) - *r).abs(),
            Kind::Arc { c, r, a0, a1 } => {
                if in_sweep((p - *c).ang(), *a0, *a1) {
                    (p.dist(*c) - *r).abs()
                } else {
                    let s = *c + V::from_angle(*a0) * *r;
                    let e = *c + V::from_angle(*a1) * *r;
                    p.dist(s).min(p.dist(e))
                }
            }
            Kind::Poly { pts, closed } => poly_dist(pts, *closed, p),
            Kind::Hatch { pts, .. } => poly_dist(pts, true, p),
            Kind::Text { p: tp, h, s, rot } => text_dist(p, *tp, *h, *rot, s, Align::Left),
            Kind::Dim(d) => {
                let g = d.geometry();
                let mut m = f64::MAX;
                for (a, b) in &g.lines {
                    m = m.min(seg_dist(p, *a, *b));
                }
                for (c, r, a0, a1) in &g.arcs {
                    let pts = arc_points(*c, *r, *a0, *a1, 16);
                    m = m.min(poly_dist(&pts, false, p));
                }
                for t in &g.texts {
                    m = m.min(text_dist(p, t.p, t.h, t.rot, &t.s, t.align));
                }
                m
            }
        }
    }

    pub fn snap_points(&self) -> Vec<V> {
        match &self.kind {
            Kind::Line { a, b } => vec![*a, *b, a.mid(*b)],
            Kind::Circle { c, r } => vec![*c, *c + v(*r, 0.0), *c + v(-*r, 0.0), *c + v(0.0, *r), *c + v(0.0, -*r)],
            Kind::Arc { c, r, a0, a1 } => {
                let sw = norm_ang(a1 - a0);
                vec![*c, *c + V::from_angle(*a0) * *r, *c + V::from_angle(*a1) * *r, *c + V::from_angle(a0 + sw / 2.0) * *r]
            }
            Kind::Poly { pts, closed } => {
                let mut r = pts.clone();
                let n = pts.len();
                for i in 0..n {
                    if i + 1 < n || *closed {
                        r.push(pts[i].mid(pts[(i + 1) % n]));
                    }
                }
                r
            }
            Kind::Hatch { .. } => vec![],
            Kind::Text { p, .. } => vec![*p],
            Kind::Dim(d) => d.defining_points(),
        }
    }
}

/// Abstand eines Punktes zum (gedrehten) Rechteck eines Textes; 0 innerhalb
pub fn text_dist(p: V, anchor: V, h: f64, rot: f64, s: &str, align: Align) -> f64 {
    let w = h * 0.6 * s.chars().count() as f64;
    let d = p - anchor;
    let u = V::from_angle(rot);
    let x = d.dot(u)
        + match align {
            Align::Left => 0.0,
            Align::Center => w / 2.0,
            Align::Right => w,
        };
    let y = d.dot(u.perp());
    let dx = (-x).max(x - w).max(0.0);
    let dy = (-y).max(y - h).max(0.0);
    dx.hypot(dy)
}

pub fn poly_dist(pts: &[V], closed: bool, p: V) -> f64 {
    let n = pts.len();
    let mut m = f64::MAX;
    if n == 1 {
        return p.dist(pts[0]);
    }
    for i in 0..n {
        if i + 1 < n {
            m = m.min(seg_dist(p, pts[i], pts[i + 1]));
        } else if closed && n > 2 {
            m = m.min(seg_dist(p, pts[i], pts[0]));
        }
    }
    m
}

/// Hatch lines (pairs of points) filling polygon `pts` with parallel lines.
pub fn hatch_lines(pts: &[V], angle: f64, dist: f64) -> Vec<(V, V)> {
    let mut out = vec![];
    if pts.len() < 3 || dist <= 1e-9 {
        return out;
    }
    let q: Vec<V> = pts.iter().map(|p| p.rot(-angle)).collect();
    let ymin = q.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let ymax = q.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    let nlines = ((ymax - ymin) / dist).floor() as i64;
    if nlines > 4000 {
        return out;
    }
    let n = q.len();
    for k in 0..=nlines {
        let y = ymin + dist * (k as f64 + 0.5) * (1.0 - 1e-9) + 1e-7;
        let y = if k == 0 && ymax - ymin < dist { (ymin + ymax) / 2.0 } else { y };
        let mut xs = vec![];
        for i in 0..n {
            let a = q[i];
            let b = q[(i + 1) % n];
            if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
                let t = (y - a.y) / (b.y - a.y);
                xs.push(a.x + t * (b.x - a.x));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in xs.chunks(2) {
            if pair.len() == 2 && pair[1] - pair[0] > 1e-9 {
                out.push((v(pair[0], y).rot(angle), v(pair[1], y).rot(angle)));
            }
        }
    }
    out
}

// ---------------------------------------------------------------- vertices, outlines, window selection

impl Ent {
    /// Points that can be dragged (line ends, polyline corners, centres, text position, dimension points).
    pub fn vertices(&self) -> Vec<V> {
        match &self.kind {
            Kind::Line { a, b } => vec![*a, *b],
            Kind::Circle { c, .. } | Kind::Arc { c, .. } => vec![*c],
            Kind::Poly { pts, .. } | Kind::Hatch { pts, .. } => pts.clone(),
            Kind::Text { p, .. } => vec![*p],
            // ein verschobener Maßtext ist ein zusätzlicher Punkt (fürs Strecken)
            Kind::Dim(d) => d.defining_points().into_iter().chain(d.text_at).collect(),
        }
    }

    pub fn set_vertex(&mut self, i: usize, np: V) {
        match &mut self.kind {
            Kind::Line { a, b } => {
                if i == 0 {
                    *a = np
                } else {
                    *b = np
                }
            }
            Kind::Circle { c, .. } | Kind::Arc { c, .. } => *c = np,
            Kind::Poly { pts, .. } | Kind::Hatch { pts, .. } => {
                if let Some(p) = pts.get_mut(i) {
                    *p = np
                }
            }
            Kind::Text { p, .. } => *p = np,
            Kind::Dim(d) if d.text_at.is_some() && i == d.defining_points().len() => d.text_at = Some(np),
            Kind::Dim(d) => match &mut d.kind {
                DimKind::Linear { p1, p2, q, .. } => match i {
                    0 => *p1 = np,
                    1 => *p2 = np,
                    _ => *q = np,
                },
                DimKind::Radius { c, q, .. } | DimKind::Diameter { c, q, .. } => {
                    if i == 0 {
                        *c = np
                    } else {
                        *q = np
                    }
                }
                DimKind::Angle { vtx, p1, p2, q } => match i {
                    0 => *vtx = np,
                    1 => *p1 = np,
                    2 => *p2 = np,
                    _ => *q = np,
                },
            },
        }
    }

    /// Elements whose end points follow when a connected element is changed.
    pub fn connectable(&self) -> bool {
        matches!(self.kind, Kind::Line { .. } | Kind::Poly { .. } | Kind::Dim(_) | Kind::Hatch { .. })
    }

    /// Outline as polylines (used for window selection).
    pub fn outline(&self) -> Vec<Vec<V>> {
        match &self.kind {
            Kind::Line { a, b } => vec![vec![*a, *b]],
            Kind::Circle { c, r } => vec![arc_points(*c, *r, 0.0, 0.0, 48)],
            Kind::Arc { c, r, a0, a1 } => vec![arc_points(*c, *r, *a0, *a1, 32)],
            Kind::Poly { pts, closed } => {
                let mut p = pts.clone();
                if *closed && !p.is_empty() {
                    p.push(p[0]);
                }
                vec![p]
            }
            Kind::Hatch { pts, .. } => {
                let mut p = pts.clone();
                if !p.is_empty() {
                    p.push(p[0]);
                }
                vec![p]
            }
            Kind::Text { p, h, s, rot } => {
                let w = h * 0.6 * s.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f64;
                let u = V::from_angle(*rot);
                let n = u.perp();
                vec![vec![*p, *p + u * w, *p + u * w + n * *h, *p + n * *h, *p]]
            }
            Kind::Dim(d) => {
                let g = d.geometry();
                let mut out: Vec<Vec<V>> = g.lines.iter().map(|(a, b)| vec![*a, *b]).collect();
                for (c, r, a0, a1) in &g.arcs {
                    out.push(arc_points(*c, *r, *a0, *a1, 16));
                }
                for t in &g.texts {
                    let w = t.h * 0.6 * t.s.chars().count() as f64;
                    let u = V::from_angle(t.rot);
                    let n = u.perp();
                    let o = match t.align {
                        Align::Left => t.p,
                        Align::Center => t.p - u * (w / 2.0),
                        Align::Right => t.p - u * w,
                    };
                    out.push(vec![o, o + u * w, o + u * w + n * t.h, o + n * t.h, o]);
                }
                for a in &g.arrows {
                    out.push(vec![a[0], a[1], a[2], a[0]]);
                }
                out
            }
        }
    }

    /// `crossing`: touched by the window; otherwise: completely inside.
    pub fn in_window(&self, lo: V, hi: V, crossing: bool) -> bool {
        let inside = |p: V| p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y;
        let lines = self.outline();
        if !crossing {
            return lines.iter().all(|pl| pl.iter().all(|p| inside(*p)));
        }
        for pl in &lines {
            if pl.iter().any(|p| inside(*p)) {
                return true;
            }
            for w in pl.windows(2) {
                if seg_hits_rect(w[0], w[1], lo, hi) {
                    return true;
                }
            }
        }
        false
    }
}

fn seg_hits_rect(a: V, b: V, lo: V, hi: V) -> bool {
    // Liang-Barsky
    let d = b - a;
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-d.x, a.x - lo.x), (d.x, hi.x - a.x), (-d.y, a.y - lo.y), (d.y, hi.y - a.y)] {
        if p.abs() < 1e-15 {
            if q < 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return false;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return false;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    true
}

/// Intersections of the (infinite) line a-b with a circle.
pub fn line_circle(a: V, b: V, c: V, r: f64) -> Vec<V> {
    let d = (b - a).norm();
    let f = a - c;
    let bq = f.dot(d);
    let disc = bq * bq - (f.dot(f) - r * r);
    if disc < 0.0 {
        return vec![];
    }
    let s = disc.sqrt();
    vec![a + d * (-bq - s), a + d * (-bq + s)]
}

/// Intersection points of the infinite line a-b with an element (line = infinite, circle, arc).
pub fn line_hits(a: V, b: V, e: &Ent) -> Vec<V> {
    match &e.kind {
        Kind::Line { a: c, b: d } => line_intersection(a, b, *c, *d).into_iter().collect(),
        Kind::Circle { c, r } => line_circle(a, b, *c, *r),
        Kind::Arc { c, r, a0, a1 } => line_circle(a, b, *c, *r).into_iter().filter(|p| in_sweep((*p - *c).ang(), *a0, *a1)).collect(),
        Kind::Poly { pts, closed } => {
            let n = pts.len();
            let mut out = vec![];
            for i in 0..n {
                if i + 1 < n || *closed {
                    let (c, d) = (pts[i], pts[(i + 1) % n]);
                    if let Some(p) = line_intersection(a, b, c, d) {
                        if seg_dist(p, c, d) < 1e-9 {
                            out.push(p);
                        }
                    }
                }
            }
            out
        }
        _ => vec![],
    }
}
