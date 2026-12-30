use crate::geom::*;
use crate::model::*;
use eframe::egui::{self, vec2, Color32};
use std::f64::consts::PI;
use std::path::PathBuf;

// ------------------------------------------------------------------ colours

pub fn aci(n: u8) -> Color32 {
    match n {
        1 => Color32::from_rgb(255, 0, 0),
        2 => Color32::from_rgb(255, 255, 0),
        3 => Color32::from_rgb(0, 255, 0),
        4 => Color32::from_rgb(0, 255, 255),
        5 => Color32::from_rgb(60, 90, 255),
        6 => Color32::from_rgb(255, 0, 255),
        7 | 0 => Color32::WHITE,
        8 => Color32::from_gray(128),
        9 => Color32::from_gray(192),
        10..=249 => {
            let idx = (n - 10) as usize;
            let hue = (idx / 10) as f32 * 15.0;
            let k = idx % 10;
            let sat = if k % 2 == 0 { 1.0 } else { 0.5 };
            let val = [1.0, 1.0, 0.65, 0.65, 0.5, 0.5, 0.3, 0.3, 0.15, 0.15][k];
            let hsv = egui::ecolor::Hsva::new(hue / 360.0, sat, val, 1.0);
            Color32::from(egui::Rgba::from(hsv))
        }
        _ => Color32::from_gray(((n as u32 - 250) * 25 + 50).min(255) as u8),
    }
}

pub const BASIC_COLORS: [(u8, &str); 8] = [(7, "Weiß"), (1, "Rot"), (2, "Gelb"), (3, "Grün"), (4, "Cyan"), (5, "Blau"), (6, "Magenta"), (8, "Grau")];

// ------------------------------------------------------------------ tools

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    None,
    Line,
    Rect,
    Poly,
    Circle,
    Circle2P,
    Circle3P,
    Arc3,
    ArcCSE,
    Text,
    Hatch,
    DimH,
    DimV,
    DimAl,
    DimChain,
    DimRad,
    DimDia,
    DimAng,
    Erase,
    Move,
    Copy,
    Rotate,
    Mirror,
    Scale,
    Stretch,
    Offset,
    Trim,
    Extend,
    Corner,
    Fillet,
    Chamfer,
    Array,
    LineH,
    LineV,
    LineNorm,
    HatchAuto,
    ZoomWin,
    HelpH,
    HelpV,
    HelpCross,
    HelpAngle,
    Help2P,
    HelpPar,
    HelpCircle,
    HelpZero,
}

/// Which of the right-hand menus is shown (ME10 style: main menu column + sub menu column).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MenuId {
    Erstell,
    Bemassen,
    Schraffur,
    Text,
    Datei,
    Aendern,
    Hilf,
}

/// A value that is asked for in the input line.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    Prefix,
    Postfix,
    DimText,
    TextSize,
    TextAngle,
    HatchAngle,
    HatchDist,
    ArrayCount,
}

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Tool::None => "",
            Tool::Line => "Linie",
            Tool::Rect => "Rechteck",
            Tool::Poly => "Polylinie",
            Tool::Circle => "Kreis M-R",
            Tool::Circle2P => "Kreis 2 Punkte",
            Tool::Circle3P => "Kreis 3 Punkte",
            Tool::Arc3 => "Bogen 3 Punkte",
            Tool::ArcCSE => "Bogen M-A-E",
            Tool::Text => "Text",
            Tool::Hatch => "Schraffur",
            Tool::DimH => "Horizontal",
            Tool::DimV => "Vertikal",
            Tool::DimAl => "Parallel",
            Tool::DimChain => "Kette",
            Tool::DimRad => "Radius",
            Tool::DimDia => "Durchmesser",
            Tool::DimAng => "Winkel",
            Tool::Erase => "Löschen",
            Tool::Move => "Verschieben",
            Tool::Copy => "Kopieren",
            Tool::Rotate => "Drehen",
            Tool::Mirror => "Spiegeln",
            Tool::Scale => "Maßstab",
            Tool::Stretch => "Strecken",
            Tool::Offset => "Parallel",
            Tool::Trim => "Stutzen",
            Tool::Extend => "Verlängern",
            Tool::Corner => "Ecke",
            Tool::Fillet => "Rundung",
            Tool::Chamfer => "Fase",
            Tool::Array => "Reihe",
            Tool::LineH => "Linie waagerecht",
            Tool::LineV => "Linie senkrecht",
            Tool::LineNorm => "Linie lotrecht",
            Tool::HatchAuto => "Schraffur auto",
            Tool::ZoomWin => "Zoom Fenster",
            Tool::HelpH => "Hilfslinie waagerecht",
            Tool::HelpV => "Hilfslinie senkrecht",
            Tool::HelpCross => "Hilfslinienkreuz",
            Tool::HelpAngle => "Hilfslinie Winkel",
            Tool::Help2P => "Hilfslinie 2 Punkte",
            Tool::HelpPar => "Hilfsparallele",
            Tool::HelpCircle => "Hilfskreis",
            Tool::HelpZero => "Nullpunkt setzen",
        }
    }
    /// tools that pick one single element
    pub fn needs_pick(self) -> bool {
        matches!(self, Tool::DimRad | Tool::DimDia | Tool::Offset | Tool::Trim | Tool::Extend | Tool::LineNorm | Tool::HatchAuto) || self.is_corner()
    }
    /// verbindet zwei Linien an ihrer Ecke
    pub fn is_corner(self) -> bool {
        matches!(self, Tool::Corner | Tool::Fillet | Tool::Chamfer)
    }
    /// tools that work on a selection (click or window)
    pub fn is_sel_tool(self) -> bool {
        matches!(self, Tool::Erase | Tool::Move | Tool::Copy | Tool::Rotate | Tool::Mirror | Tool::Scale | Tool::Stretch | Tool::Array)
    }
}

// ------------------------------------------------------------------ view

#[derive(Clone, Copy)]
pub struct View {
    pub c: V,
    pub s: f64,
}

impl View {
    pub fn w2s(&self, rect: egui::Rect, p: V) -> egui::Pos2 {
        egui::pos2(rect.center().x + ((p.x - self.c.x) * self.s) as f32, rect.center().y - ((p.y - self.c.y) * self.s) as f32)
    }
    pub fn s2w(&self, rect: egui::Rect, p: egui::Pos2) -> V {
        v(self.c.x + (p.x - rect.center().x) as f64 / self.s, self.c.y - (p.y - rect.center().y) as f64 / self.s)
    }
}

pub struct App {
    pub doc: Drawing,
    pub undo: Vec<Drawing>,
    pub redo: Vec<Drawing>,
    pub view: View,
    pub tool: Tool,
    pub pts: Vec<V>,
    pub picked: Option<usize>,
    pub dim_circ: Option<(V, f64)>,
    pub chain: Option<(f64, V)>,
    pub pending_text: Option<V>,
    pub cmd: String,
    pub msg: String,
    pub snap_obj: bool,
    pub snap_grid: bool,
    pub snap_line: bool,
    pub show_grid: bool,
    pub ortho: bool,
    pub grid_step: f64,
    pub cursor: V,
    pub snap_mark: Option<V>,
    /// der Fangpunkt liegt irgendwo auf einer Linie (kein ausgezeichneter Punkt)
    pub snap_on_line: bool,
    pub file: Option<PathBuf>,
    /// DXF-Stand beim letzten Laden/Speichern
    pub saved: Vec<u8>,
    /// zuletzt geladene oder gespeicherte Datei (auch MI)
    pub source: Option<PathBuf>,
    pub pending: Option<crate::files::Pending>,
    pub quit_confirmed: bool,
    /// Fenster „Versionen“ offen, mit der Liste der gesicherten Stände
    pub version_list: Option<Vec<(u32, PathBuf)>>,
    pub restore: Option<PathBuf>,
    pub show_sheet: bool,
    pub pending_scale: Option<f64>,
    pub logo: Option<egui::TextureHandle>,
    pub prefs: crate::settings::Settings,
    pub prefs_file: Option<PathBuf>,
    pub prefs_edit: Option<crate::settings::Settings>,
    pub text_h: f64,
    pub hatch_angle: f64,
    pub hatch_dist: f64,
    pub dim_text: String,
    pub settings_tab: crate::prefs_ui::Tab,
    /// Zeichnungsschrift für Bildschirm und PDF
    pub font: std::sync::Arc<crate::font::Font>,
    pub font_family: egui::FontFamily,
    pub font_loaded: Option<String>,
    pub font_note: String,
    pub font_install: u8,
    pub move_sheet: bool,
    pub title_edit: Option<TitleInfo>,
    pub title_asked: bool,
    /// Rückfrage „Rahmen in einen Layer übernehmen?“ offen
    pub adopt_offer: bool,
    pub held: Option<crate::interact::Held>,
    /// der gehaltene Text wird gerade mit gedrückter Taste gezogen
    pub dragging_text: bool,
    /// angesammelte Rasterungen des Mausrads
    /// Richtung der Hilfslinie „Winkel“ in Grad
    pub help_angle: f64,
    pub wheel: f32,
    /// Mausposition ohne Fang
    pub raw_cursor: V,
    /// Eingabe in ein Feld des Beschriftungsfeldes: Feld, Angaben, Bildschirmpunkt, neu geöffnet
    pub field_edit: Option<(crate::frame::Field, TitleInfo, egui::Pos2, bool)>,
    pub show_about: bool,
    pub fit_pending: bool,
    pub new_layer: String,
    pub sel_layer: usize,
    pub frame: u64,
    pub shot: Option<PathBuf>,
    pub canvas_size: Option<egui::Vec2>,
    // selection and modify options
    pub sel: Vec<usize>,
    pub sel_done: bool,
    pub win_start: Option<V>,
    pub win_now: Option<V>,
    /// das Fenster bleibt ohne gedrückte Maustaste offen (mit Umschalt losgelassen)
    pub win_free: bool,
    pub stretch_win: Option<(V, V)>,
    pub boundary: Option<usize>,
    pub offset_dist: Option<f64>,
    pub multiple: bool,
    pub connect: bool,
    pub keep_orig: bool,
    /// Drehen und Maßstab um die Mitte der Auswahl
    pub base_center: bool,
    /// die Auswahl wird gerade mit gedrückter Taste gezogen
    pub drag_sel: bool,
    /// Eingabefeld „Abstand zum Nullpunkt“
    pub help_dist: String,
    /// Radius der Rundung und Länge der Fase in mm
    pub fillet_radius: f64,
    pub chamfer: f64,
    /// Reihe: Anzahl einschließlich Original; `array_total`: der Zielpunkt ist das letzte Element
    pub array_count: usize,
    pub array_total: bool,
    /// Klick auf die erste Linie einer Ecke
    pub pick_at: V,
    /// Hinweis zum letzten Klick; steht vor der nächsten Aufforderung
    pub note: Option<String>,
    pub props: Option<crate::props::Props>,
    /// die Eingabezeile hat den Tastaturfokus
    pub cmd_focus: bool,
    // ME10 style menu state
    pub menu: MenuId,
    pub dim_orient: Tool,
    pub axis: u8,
    pub mirror_axis: u8,
    pub dim_prefix: String,
    pub dim_postfix: String,
    pub text_rot: f64,
    pub pending_input: Option<Input>,
    pub views: [Option<View>; 3],
    pub last_view: Option<View>,
    pub updater: crate::update::Updater,
    pub manuals: crate::manual::Manuals,
}

impl App {
    pub fn new(shot: Option<PathBuf>, open: Option<PathBuf>) -> Self {
        let mut a = App {
            doc: Drawing::default(),
            undo: vec![],
            redo: vec![],
            view: View { c: v(148.0, 105.0), s: 3.0 },
            tool: Tool::None,
            pts: vec![],
            picked: None,
            dim_circ: None,
            chain: None,
            pending_text: None,
            cmd: String::new(),
            msg: "Befehl wählen oder eintippen (z. B. LINIE, KREIS, BEM)".into(),
            snap_obj: true,
            snap_grid: false,
            snap_line: true,
            show_grid: true,
            ortho: false,
            grid_step: 10.0,
            cursor: v(0.0, 0.0),
            snap_mark: None,
            snap_on_line: false,
            file: None,
            saved: Vec::new(),
            source: None,
            pending: None,
            quit_confirmed: false,
            version_list: None,
            restore: None,
            show_sheet: true,
            pending_scale: None,
            logo: None,
            prefs: Default::default(),
            prefs_file: None,
            prefs_edit: None,
            text_h: 3.5,
            hatch_angle: 45.0,
            hatch_dist: 2.0,
            dim_text: String::new(),
            settings_tab: crate::prefs_ui::Tab::General,
            font: Default::default(),
            font_family: egui::FontFamily::Proportional,
            font_loaded: None,
            font_note: String::new(),
            font_install: 0,
            move_sheet: false,
            title_edit: None,
            title_asked: false,
            adopt_offer: false,
            held: None,
            dragging_text: false,
            help_angle: 45.0,
            wheel: 0.0,
            raw_cursor: v(0.0, 0.0),
            field_edit: None,
            show_about: false,
            fit_pending: false,
            new_layer: String::new(),
            sel_layer: 0,
            frame: 0,
            shot,
            canvas_size: None,
            sel: vec![],
            sel_done: false,
            win_start: None,
            win_now: None,
            win_free: false,
            stretch_win: None,
            boundary: None,
            offset_dist: None,
            multiple: true,
            connect: true,
            keep_orig: false,
            base_center: false,
            drag_sel: false,
            help_dist: String::new(),
            fillet_radius: 10.0,
            chamfer: 5.0,
            array_count: 5,
            array_total: false,
            pick_at: v(0.0, 0.0),
            note: None,
            props: None,
            cmd_focus: true,
            menu: MenuId::Erstell,
            dim_orient: Tool::DimAl,
            axis: 0,
            mirror_axis: 0,
            dim_prefix: String::new(),
            dim_postfix: String::new(),
            text_rot: 0.0,
            pending_input: None,
            views: [None, None, None],
            last_view: None,
            updater: Default::default(),
            manuals: Default::default(),
        };
        a.start(open);
        a
    }

    // -------------------------------------------------------------- undo

    pub fn push_undo(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn do_undo(&mut self) {
        if let Some(d) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.doc, d));
            self.cancel();
            self.msg = "Rückgängig".into();
        }
    }

    pub fn do_redo(&mut self) {
        if let Some(d) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.doc, d));
            self.cancel();
            self.msg = "Wiederholt".into();
        }
    }

    pub fn cancel(&mut self) {
        self.pts.clear();
        self.picked = None;
        self.dim_circ = None;
        self.chain = None;
        self.pending_text = None;
        self.held = None;
        self.sel.clear();
        self.sel_done = false;
        self.win_start = None;
        self.win_now = None;
        self.win_free = false;
        self.stretch_win = None;
        self.boundary = None;
        self.offset_dist = None;
    }

    pub fn set_tool(&mut self, t: Tool) {
        let keep = std::mem::take(&mut self.sel);
        self.cancel();
        self.tool = t;
        // elements selected before the command was chosen are used right away
        if t.is_sel_tool() && t != Tool::Stretch && !keep.is_empty() {
            self.sel = keep;
            if t == Tool::Erase {
                self.erase_selection();
            } else {
                self.sel_done = true;
            }
        } else if t == Tool::None {
            self.sel = keep;
        }
        self.auto_base();
        self.msg = self.prompt();
    }

    // -------------------------------------------------------------- prompts

    pub fn prompt(&self) -> String {
        let n = self.pts.len();
        match self.tool {
            Tool::None if !self.sel.is_empty() => format!("{} Element(e) gewählt: mit der Maus ziehen oder Befehl wählen (Entf löscht, Rechtsklick hebt auf)", self.sel.len()),
            Tool::None => "Befehl wählen oder eintippen; Elemente anklicken oder Fenster aufziehen = auswählen".to_string(),
            Tool::Line => if n == 0 { "Linie: Startpunkt wählen".into() } else { "Linie: nächsten Punkt wählen (Ende mit rechter Maustaste)".into() },
            Tool::Rect => if n == 0 { "Rechteck: erste Ecke".into() } else { "Rechteck: gegenüberliegende Ecke".into() },
            Tool::Poly => if n == 0 { "Polylinie: Startpunkt".into() } else { "Polylinie: nächster Punkt (Enter = fertig, C = schließen)".into() },
            Tool::Circle => if n == 0 { "Kreis: Mittelpunkt".into() } else { "Kreis: Punkt auf dem Kreis oder Radius eintippen".into() },
            Tool::Circle2P => if n == 0 { "Kreis: erster Durchmesserpunkt".into() } else { "Kreis: zweiter Durchmesserpunkt".into() },
            Tool::Circle3P => format!("Kreis: Punkt {} von 3", n + 1),
            Tool::Arc3 => ["Bogen: Anfangspunkt", "Bogen: Punkt auf dem Bogen", "Bogen: Endpunkt"][n.min(2)].into(),
            Tool::ArcCSE => ["Bogen: Mittelpunkt", "Bogen: Anfangspunkt", "Bogen: Endpunkt (gegen den Uhrzeigersinn)"][n.min(2)].into(),
            Tool::Text => match &self.held {
                Some(crate::interact::Held { kind: Kind::Text { h, .. }, .. }) => format!("Text hängt an der Maus: klicken setzt ab, Mausrad ändert die Höhe (jetzt {} mm), Rechtsklick bricht ab", (h / self.doc.style.scale * 100.0).round() / 100.0),
                Some(_) => "Maßtext hängt an der Maus: klicken setzt ab, Rechtsklick bricht ab".into(),
                _ if self.pending_text.is_some() => "Text: Text eintippen und Enter drücken".into(),
                _ => "Text: Position wählen oder vorhandenen Text bzw. Maßtext anklicken oder ziehen".into(),
            },
            Tool::Hatch => if n < 3 { format!("Schraffur: Umrisspunkt {} wählen", n + 1) } else { "Schraffur: weiterer Punkt oder Enter/rechte Maustaste = fertig".into() },
            Tool::DimH | Tool::DimV | Tool::DimAl => ["Bemaßung: ersten Punkt wählen", "Bemaßung: zweiten Punkt wählen", "Bemaßung: Lage der Maßlinie wählen"][n.min(2)].into(),
            Tool::DimChain => if self.chain.is_some() { "Maßkette: nächsten Punkt wählen (Ende mit rechter Maustaste)".into() } else { ["Maßkette: ersten Punkt wählen", "Maßkette: zweiten Punkt wählen", "Maßkette: Lage der Maßlinie wählen"][n.min(2)].into() },
            Tool::DimRad | Tool::DimDia => if self.dim_circ.is_none() { "Bemaßung: Kreis oder Bogen anklicken".into() } else { "Bemaßung: Lage des Maßtextes wählen".into() },
            Tool::DimAng => ["Winkel: Scheitelpunkt", "Winkel: Punkt auf dem ersten Schenkel", "Winkel: Punkt auf dem zweiten Schenkel", "Winkel: Lage des Maßbogens"][n.min(3)].into(),
            t if t.is_help() => self.help_prompt(),
            _ => self.modify_prompt(),
        }
    }

    // -------------------------------------------------------------- building entities

    /// Text of the next dimension: prefix + (own text or measured value) + postfix.
    pub fn dim_text_opt(&self) -> Option<String> {
        if self.dim_text.trim().is_empty() && self.dim_prefix.is_empty() && self.dim_postfix.is_empty() {
            return None;
        }
        let base = if self.dim_text.trim().is_empty() { "<>".to_string() } else { self.dim_text.clone() };
        Some(format!("{}{}{}", self.dim_prefix, base, self.dim_postfix))
    }

    pub fn build(&self, tool: Tool, pts: &[V]) -> Option<Vec<Kind>> {
        let n = pts.len();
        let st = self.doc.style.clone();
        let text = self.dim_text_opt();
        let dim =|kind: DimKind| Some(vec![Kind::Dim(Dim { text_at: None, kind, text: text.clone(), style: st.clone() })]);
        match tool {
            Tool::Line if n >= 2 => Some(vec![Kind::Line { a: pts[0], b: pts[1] }]),
            Tool::LineH if n >= 2 => Some(vec![Kind::Line { a: pts[0], b: v(pts[1].x, pts[0].y) }]),
            Tool::LineV if n >= 2 => Some(vec![Kind::Line { a: pts[0], b: v(pts[0].x, pts[1].y) }]),
            Tool::Rect if n >= 2 => {
                let (a, b) = (pts[0], pts[1]);
                if (a.x - b.x).abs() < 1e-9 || (a.y - b.y).abs() < 1e-9 {
                    return None;
                }
                Some(vec![Kind::Poly { pts: vec![a, v(b.x, a.y), b, v(a.x, b.y)], closed: true }])
            }
            Tool::Circle if n >= 2 => {
                let r = pts[0].dist(pts[1]);
                if r < 1e-9 { None } else { Some(vec![Kind::Circle { c: pts[0], r }]) }
            }
            Tool::Circle2P if n >= 2 => {
                let r = pts[0].dist(pts[1]) / 2.0;
                if r < 1e-9 { None } else { Some(vec![Kind::Circle { c: pts[0].mid(pts[1]), r }]) }
            }
            Tool::Circle3P if n >= 3 => circle_3p(pts[0], pts[1], pts[2]).map(|(c, r)| vec![Kind::Circle { c, r }]),
            Tool::Arc3 if n >= 3 => circle_3p(pts[0], pts[1], pts[2]).map(|(c, r)| {
                let (s, m, e) = ((pts[0] - c).ang(), (pts[1] - c).ang(), (pts[2] - c).ang());
                if in_sweep(m, s, e) { vec![Kind::Arc { c, r, a0: s, a1: e }] } else { vec![Kind::Arc { c, r, a0: e, a1: s }] }
            }),
            Tool::ArcCSE if n >= 3 => {
                let r = pts[0].dist(pts[1]);
                if r < 1e-9 { None } else { Some(vec![Kind::Arc { c: pts[0], r, a0: (pts[1] - pts[0]).ang(), a1: (pts[2] - pts[0]).ang() }]) }
            }
            Tool::DimH | Tool::DimV | Tool::DimAl if n >= 3 => {
                if pts[0].dist(pts[1]) < 1e-9 {
                    return None;
                }
                let angle = match tool {
                    Tool::DimH => 0.0,
                    Tool::DimV => PI / 2.0,
                    _ => (pts[1] - pts[0]).ang(),
                };
                dim(DimKind::Linear { p1: pts[0], p2: pts[1], q: pts[2], angle })
            }
            Tool::DimRad | Tool::DimDia if n >= 1 => {
                let (c, r) = self.dim_circ?;
                if tool == Tool::DimRad { dim(DimKind::Radius { c, r, q: pts[0] }) } else { dim(DimKind::Diameter { c, r, q: pts[0] }) }
            }
            Tool::DimAng if n >= 4 => {
                if pts[0].dist(pts[1]) < 1e-9 || pts[0].dist(pts[2]) < 1e-9 || pts[0].dist(pts[3]) < 1e-9 {
                    return None;
                }
                dim(DimKind::Angle { vtx: pts[0], p1: pts[1], p2: pts[2], q: pts[3] })
            }
            _ => None,
        }
    }

    /// Richtung einer Maßkette: gewählte Maßrichtung, bei „Parallel“ die überwiegende Richtung der Punkte
    pub fn chain_angle(&self, d: V) -> f64 {
        match self.dim_orient {
            Tool::DimH => 0.0,
            Tool::DimV => PI / 2.0,
            _ if d.x.abs() >= d.y.abs() => 0.0,
            _ => PI / 2.0,
        }
    }

    pub fn add_kinds(&mut self, kinds: Vec<Kind>) {
        self.push_undo();
        for k in kinds {
            let layer = if matches!(k, Kind::Dim(_)) { self.doc.layer_index("Bemassung") } else { self.doc.cur_layer };
            self.doc.ents.push(Ent { width: None, layer, color: None, kind: k });
        }
    }

    // -------------------------------------------------------------- input handling

    pub fn pick(&self, p: V, tol: f64) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for (i, e) in self.doc.ents.iter().enumerate() {
            if !self.doc.layers[e.layer.min(self.doc.layers.len() - 1)].visible {
                continue;
            }
            let d = e.dist_to(p);
            if d <= tol && best.map_or(true, |b| d < b.1) {
                best = Some((i, d));
            }
        }
        best.map(|b| b.0)
    }

    pub fn on_click(&mut self, p: V) {
        let tol = 8.0 / self.view.s;
        if self.tool.is_help() {
            self.help_click(p);
            self.msg = self.prompt();
            return;
        }
        if self.tool == Tool::Text && self.text_click() {
            self.msg = self.prompt();
            return;
        }
        if self.modify_click(p) {
            self.msg = self.prompt();
            if let Some(note) = self.note.take() {
                self.msg = format!("{note}. {}", self.msg);
            }
            return;
        }
        if matches!(self.tool, Tool::DimRad | Tool::DimDia) && self.dim_circ.is_none() {
            if let Some(i) = self.pick(p, tol) {
                match &self.doc.ents[i].kind {
                    Kind::Circle { c, r } | Kind::Arc { c, r, .. } => self.dim_circ = Some((*c, *r)),
                    _ => self.msg = "Das ist kein Kreis oder Bogen".into(),
                }
            } else {
                self.msg = "Nichts gefunden – bitte ein Element anklicken".into();
                return;
            }
            self.msg = self.prompt();
            return;
        }
        self.on_point(p);
        self.msg = self.prompt();
    }

    pub fn on_point(&mut self, p: V) {
        match self.tool {
            Tool::None => {}
            t if t.is_help() => self.help_click(p),
            Tool::Line => {
                self.pts.push(p);
                if self.pts.len() >= 2 {
                    let seg = self.pts[self.pts.len() - 2..].to_vec();
                    if let Some(k) = self.build(Tool::Line, &seg) {
                        self.add_kinds(k);
                    }
                    self.pts = vec![p];
                }
            }
            Tool::Poly | Tool::Hatch => self.pts.push(p),
            Tool::Text => {
                self.pending_text = Some(p);
            }
            Tool::DimChain => {
                if let Some((angle, q)) = self.chain {
                    let last = self.pts[self.pts.len() - 1];
                    let st = self.doc.style.clone();
                    let k = Kind::Dim(Dim { text_at: None, kind: DimKind::Linear { p1: last, p2: p, q, angle }, text: self.dim_text_opt(), style: st });
                    self.add_kinds(vec![k]);
                    self.pts = vec![p];
                } else {
                    self.pts.push(p);
                    if self.pts.len() == 3 {
                        let d = self.pts[1] - self.pts[0];
                        let angle = self.chain_angle(d);
                        let q = self.pts[2];
                        let st = self.doc.style.clone();
                        let k = Kind::Dim(Dim { text_at: None, kind: DimKind::Linear { p1: self.pts[0], p2: self.pts[1], q, angle }, text: self.dim_text_opt(), style: st });
                        let second = self.pts[1];
                        self.add_kinds(vec![k]);
                        self.chain = Some((angle, q));
                        self.pts = vec![second];
                    }
                }
            }
            Tool::Move | Tool::Copy | Tool::Rotate | Tool::Mirror | Tool::Scale | Tool::Stretch | Tool::Offset | Tool::Trim | Tool::Extend | Tool::Corner | Tool::Fillet | Tool::Chamfer | Tool::Array | Tool::Erase | Tool::LineNorm | Tool::HatchAuto => {}
            Tool::ZoomWin => {
                self.pts.push(p);
                if self.pts.len() == 2 {
                    let (a, b) = (self.pts[0], self.pts[1]);
                    self.last_view = Some(self.view);
                    let sz = v((a.x - b.x).abs().max(1e-6), (a.y - b.y).abs().max(1e-6));
                    let avail = self.canvas_size.unwrap_or(vec2(900.0, 600.0));
                    self.view.c = a.mid(b);
                    self.view.s = (avail.x as f64 / sz.x).min(avail.y as f64 / sz.y) * 0.95;
                    self.cancel();
                    self.tool = Tool::None;
                }
            }
            t => {
                self.pts.push(p);
                let need = match t {
                    Tool::Rect | Tool::Circle | Tool::Circle2P | Tool::LineH | Tool::LineV => 2,
                    Tool::Circle3P | Tool::Arc3 | Tool::ArcCSE | Tool::DimH | Tool::DimV | Tool::DimAl => 3,
                    Tool::DimAng => 4,
                    Tool::DimRad | Tool::DimDia => 1,
                    _ => 99,
                };
                if self.pts.len() >= need {
                    let pts = self.pts.clone();
                    if let Some(k) = self.build(t, &pts) {
                        self.add_kinds(k);
                    }
                    self.pts.clear();
                    if matches!(t, Tool::DimRad | Tool::DimDia) {
                        self.dim_circ = None;
                    }
                }
            }
        }
    }

    pub fn finish(&mut self) {
        if self.modify_finish() {
            self.msg = self.prompt();
            return;
        }
        match self.tool {
            Tool::Poly if self.pts.len() >= 2 => {
                let k = Kind::Poly { pts: self.pts.clone(), closed: false };
                self.add_kinds(vec![k]);
            }
            Tool::Hatch if self.pts.len() >= 3 => {
                let k = Kind::Hatch { pts: self.pts.clone(), angle: self.hatch_angle.to_radians(), dist: self.hatch_dist * self.doc.style.scale };
                self.add_kinds(vec![k]);
            }
            _ => {}
        }
        self.cancel();
        self.msg = self.prompt();
    }

    pub fn close_poly(&mut self) {
        if self.tool == Tool::Poly && self.pts.len() >= 3 {
            let k = Kind::Poly { pts: self.pts.clone(), closed: true };
            self.add_kinds(vec![k]);
            self.cancel();
        }
    }

    pub fn parse_point(&self, s: &str) -> Option<V> {
        let s = s.trim();
        let last = self.pts.last().copied().unwrap_or(v(0.0, 0.0));
        if let Some(rest) = s.strip_prefix('@') {
            if let Some((a, b)) = rest.split_once(',') {
                return Some(last + v(a.trim().parse().ok()?, b.trim().parse().ok()?));
            }
            if let Some((d, a)) = rest.split_once('<') {
                let d: f64 = d.trim().parse().ok()?;
                let a: f64 = a.trim().parse().ok()?;
                return Some(last + V::from_angle(a.to_radians()) * d);
            }
            return None;
        }
        if let Some((d, a)) = s.split_once('<') {
            let d: f64 = d.trim().parse().ok()?;
            let a: f64 = a.trim().parse().ok()?;
            return Some(last + V::from_angle(a.to_radians()) * d);
        }
        if let Some((a, b)) = s.split_once(';').or_else(|| s.split_once(',')) {
            return Some(v(a.trim().parse().ok()?, b.trim().parse().ok()?));
        }
        None
    }

    pub fn exec_cmd(&mut self, input: &str) {
        let s = input.trim().to_string();
        if let Some(kind) = self.pending_input.take() {
            let num = s.replace(',', ".").parse::<f64>().ok();
            match kind {
                Input::Prefix => self.dim_prefix = input.to_string(),
                Input::Postfix => self.dim_postfix = input.to_string(),
                Input::DimText => self.dim_text = input.to_string(),
                Input::TextSize => match num.filter(|x| *x > 0.0) {
                    Some(x) => self.text_h = x,
                    None => self.msg = "Bitte eine Zahl größer 0 eintippen".into(),
                },
                Input::TextAngle => match num {
                    Some(x) => self.text_rot = x,
                    None => self.msg = "Bitte einen Winkel in Grad eintippen".into(),
                },
                Input::HatchAngle => match num {
                    Some(x) => self.hatch_angle = x,
                    None => self.msg = "Bitte einen Winkel in Grad eintippen".into(),
                },
                Input::HatchDist => match num.filter(|x| *x > 0.0) {
                    Some(x) => self.hatch_dist = x,
                    None => self.msg = "Bitte eine Zahl größer 0 eintippen".into(),
                },
                Input::ArrayCount => match num.filter(|x| (2.0..=1000.0).contains(x)) {
                    Some(x) => self.array_count = x as usize,
                    None => {
                        self.msg = "Bitte eine Anzahl von 2 bis 1000 eintippen".into();
                        return;
                    }
                },
            }
            if num.is_some() || matches!(kind, Input::Prefix | Input::Postfix | Input::DimText) {
                let label = match kind {
                    Input::Prefix => "Präfix",
                    Input::Postfix => "Postfix",
                    Input::DimText => "Maßtext",
                    Input::TextSize => "Texthöhe",
                    Input::TextAngle => "Textwinkel",
                    Input::HatchAngle => "Schraffurwinkel",
                    Input::HatchDist => "Schraffurabstand",
                    Input::ArrayCount => "Anzahl",
                };
                self.msg = format!("{label} gesetzt: {s}");
            }
            return;
        }
        if let Some(p) = self.pending_text {
            if !s.is_empty() {
                let k = Kind::Text { p, h: self.text_h * self.doc.style.scale, rot: self.text_rot.to_radians(), s: s.replace("\\n", "\n") };
                self.add_kinds(vec![k]);
            }
            self.pending_text = None;
            self.msg = self.prompt();
            return;
        }
        if s.is_empty() {
            self.finish();
            return;
        }
        // hier wird eine Zahl erwartet: „0,5“ ist ein Dezimalbruch, kein Punkt
        let scaling = self.tool == Tool::Scale && self.sel_done && self.pts.len() == 1;
        let number = if matches!(self.tool, Tool::HelpH | Tool::HelpV) {
            // eine Zahl ist der Abstand zum Nullpunkt, „x;y“ bleibt ein Punkt
            if crate::helpline::distances(&s).is_some_and(|l| l.len() == 1) {
                self.help_at(&s);
                return;
            }
            None
        } else if scaling {
            crate::modify::parse_factor(&s)
        } else if (self.tool == Tool::Rotate && self.sel_done && self.pts.len() == 1) || (self.tool == Tool::Array && self.sel_done && self.pts.len() == 1) || matches!(self.tool, Tool::Offset | Tool::Fillet | Tool::Chamfer | Tool::HelpAngle | Tool::HelpPar) {
            s.replace(',', ".").parse().ok()
        } else {
            None
        };
        if let Some(x) = number {
            self.on_number(x);
            return;
        }
        let up = s.to_uppercase();
        let tool = match up.as_str() {
            "L" | "LINIE" | "LINE" => Some(Tool::Line),
            "R" | "REC" | "RECHTECK" => Some(Tool::Rect),
            "PL" | "POLY" | "POLYLINIE" => Some(Tool::Poly),
            "K" | "KREIS" | "CIRCLE" => Some(Tool::Circle),
            "K2" | "KREIS2" => Some(Tool::Circle2P),
            "K3" | "KREIS3" => Some(Tool::Circle3P),
            "B" | "BOGEN" | "ARC" | "A" => Some(Tool::Arc3),
            "BMAE" | "BOGEN2" => Some(Tool::ArcCSE),
            "T" | "TEXT" => Some(Tool::Text),
            "SCHRAFF" | "SCHRAFFUR" | "HATCH" | "H" => Some(Tool::Hatch),
            "BEM" | "BEMH" | "DIMH" => Some(Tool::DimH),
            "BEMV" | "DIMV" => Some(Tool::DimV),
            "BEMP" | "BEMPAR" | "DIMAL" => Some(Tool::DimAl),
            "KETTE" | "BEMK" => Some(Tool::DimChain),
            "BEMR" | "RADIUS" => Some(Tool::DimRad),
            "BEMD" | "DURCHMESSER" => Some(Tool::DimDia),
            "BEMW" | "WINKEL" => Some(Tool::DimAng),
            "DEL" | "LOESCHEN" | "LÖSCHEN" | "E" | "ERASE" => Some(Tool::Erase),
            "M" | "MOVE" | "VERSCHIEBEN" | "BEWEGEN" => Some(Tool::Move),
            "CP" | "COPY" | "KOPIEREN" => Some(Tool::Copy),
            "RO" | "DREHEN" | "ROTATE" => Some(Tool::Rotate),
            "MI" | "SPIEGELN" | "MIRROR" => Some(Tool::Mirror),
            "SK" | "SKALIEREN" | "SCALE" | "MASSSTAB" | "MASSTAB" => Some(Tool::Scale),
            "ST" | "STRECKEN" | "DEHNEN" | "STRETCH" => Some(Tool::Stretch),
            "PA" | "PARALLEL" | "ÄHNLICH" | "KONZENTRISCH" | "OFFSET" => Some(Tool::Offset),
            "HL" | "HILFSLINIE" => Some(Tool::HelpCross),
            "HW" => Some(Tool::HelpH),
            "HS" => Some(Tool::HelpV),
            "HA" => Some(Tool::HelpAngle),
            "H2" => Some(Tool::Help2P),
            "HP" => Some(Tool::HelpPar),
            "H0" | "NULLPUNKT" => Some(Tool::HelpZero),
            "HK" => Some(Tool::HelpCircle),
            "ECKE" => Some(Tool::Corner),
            "RUNDUNG" | "ABRUNDEN" | "FILLET" => Some(Tool::Fillet),
            "FASE" | "CHAMFER" => Some(Tool::Chamfer),
            "REIHE" | "LOCHREIHE" | "ARRAY" => Some(Tool::Array),
            "STUTZEN" | "TRIM" => Some(Tool::Trim),
            "VERLAENGERN" | "VERLÄNGERN" | "EXTEND" => Some(Tool::Extend),
            _ => None,
        };
        if let Some(t) = tool {
            self.set_tool(t);
            return;
        }
        match up.as_str() {
            "C" => self.close_poly(),
            "U" | "UNDO" | "ZURUECK" | "ZURÜCK" => self.do_undo(),
            "REDO" | "WIEDERHOLEN" => self.do_redo(),
            "Z" | "ZOOM" | "EINPASSEN" => self.zoom_fit(),
            "ALLES" => self.select_all(),
            "AUFLÖSEN" | "AUFLOESEN" => self.explode_selection(),
            "EIGENSCHAFTEN" | "EIG" => self.open_props(),
            "AUFLAYER" => self.selection_to_layer(),
            "RASTER" | "GRID" => self.show_grid = !self.show_grid,
            "FANG" | "SNAP" => self.snap_obj = !self.snap_obj,
            "LF" | "LINIENFANG" => self.snap_line = !self.snap_line,
            "ORTHO" => self.ortho = !self.ortho,
            "NEU" | "NEW" => self.new_doc(),
            "OEFFNEN" | "OPEN" => self.open_dialog(),
            "SPEICHERN" | "SAVE" => match self.file.clone() {
                Some(f) => { self.save_to(f); }
                None => { self.save_as(); },
            },
            _ => {
                if let Some(p) = self.parse_point(&s) {
                    self.on_click(p);
                } else if let Ok(x) = s.replace(',', ".").parse::<f64>() {
                    self.on_number(x);
                } else if up.starts_with("LAYER ") {
                    let name = s[6..].trim().to_string();
                    self.doc.cur_layer = self.doc.layer_index(&name);
                    self.msg = format!("Aktueller Layer: {}", name);
                } else {
                    self.msg = format!("Unbekannter Befehl: {}", s);
                }
            }
        }
    }

    pub fn on_number(&mut self, x: f64) {
        if self.help_number(x) {
            self.msg = self.prompt();
            return;
        }
        if self.modify_number(x) {
            self.msg = self.prompt();
            return;
        }
        match (self.tool, self.pts.len()) {
            (Tool::Circle, 1) if x > 0.0 => {
                let c = self.pts[0];
                self.add_kinds(vec![Kind::Circle { c, r: x }]);
                self.pts.clear();
            }
            (Tool::Line, 1) | (Tool::Poly, 1..) => {
                let last = *self.pts.last().unwrap();
                let dir = (self.cursor - last).norm();
                self.on_click(last + dir * x);
            }
            _ => self.msg = format!("Zahl {} wird jetzt nicht gebraucht", x),
        }
        self.msg = self.prompt();
    }

    // -------------------------------------------------------------- view helpers

    pub fn zoom_fit(&mut self) {
        let ext = match self.doc.extents() {
            Some(e) if !self.show_sheet => e,
            Some((a, b)) => {
                let (c, d) = crate::scale::sheet_rect(&self.doc);
                (v(a.x.min(c.x), a.y.min(c.y)), v(b.x.max(d.x), b.y.max(d.y)))
            }
            _ => crate::scale::sheet_rect(&self.doc),
        };
        let sz = v((ext.1.x - ext.0.x).max(1.0), (ext.1.y - ext.0.y).max(1.0));
        self.view.c = ext.0.mid(ext.1);
        let avail = self.canvas_size.unwrap_or(vec2(900.0, 600.0));
        self.view.s = (avail.x as f64 / sz.x).min(avail.y as f64 / sz.y) * 0.92;
        if !self.view.s.is_finite() || self.view.s <= 0.0 {
            self.view.s = 3.0;
        }
    }

    pub fn zoom_by(&mut self, k: f64) {
        self.view.s = (self.view.s * k).clamp(1e-4, 1e5);
    }
}
