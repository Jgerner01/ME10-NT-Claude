//! The right-hand menu of the original (seen in screen1..7.jpg): a main menu column at the far right
//! (ERSTELL, BEMASSEN, SCHRAFFUR, TEXT, DATEI, ÄNDERN ...) and next to it a two-column sub menu of
//! small boxes that changes with the main menu, with the FENSTER menu below it.
use crate::app::*;
use crate::model::*;
use crate::prefs_ui::Tab;
use eframe::egui::{self, vec2, Align2, Color32, FontId, Sense, Stroke};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    None,
    Menu(MenuId),
    Tool(Tool),
    KeepOrig(bool),
    Multiple,
    Connect,
    Axis(u8),
    MirrorAxis(u8),
    DimOrient(Tool),
    DimEinfach,
    Arrow(ArrowMode),
    Ask(Input),
    ClearPrefix,
    ClearPostfix,
    ClearDimText,
    Settings(Tab),
    SelNone,
    Center,
    Explode,
    ToLayer,
    Props,
    ArrayTotal,
    Redo,
    SnapLine,
    Print,
    Versions,
    TitleData,
    AdoptFrame,
    HelpClear,
    ZeroReset,
    Undo,
    Cancel,
    Confirm,
    All,
    Quit,
    Help,
    Snap,
    Grid,
    Ortho,
    ZoomFit,
    ZoomIn,
    ZoomOut,
    ZoomLast,
    Store(usize),
    Recall(usize),
    FileOpen,
    FileSave,
    FileSaveAs,
    FileNew,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Head,   // title, muted olive
    Cmd,    // command, slate
    Sub,    // sub command, muted teal
    Opt,    // option, near black
    Green,
    Blue,
    Red,
    Empty,
}

#[derive(Clone, Copy)]
pub struct Cell {
    pub label: &'static str,
    pub style: Style,
    pub act: Act,
}

const fn c(label: &'static str, style: Style, act: Act) -> Cell {
    Cell { label, style, act }
}
const E: Cell = c("", Style::Empty, Act::None);

pub enum Row {
    Two(Cell, Cell),
    Gap,
}

fn t(x: Tool) -> Act {
    Act::Tool(x)
}

pub fn sub_menu(id: MenuId) -> (&'static str, Vec<Row>) {
    use Row::*;
    use Style::*;
    match id {
        MenuId::Erstell => (
            "ERSTELLEN 1",
            vec![
                Gap,
                Two(c("LINIE", Cmd, t(Tool::Line)), c("Polygon", Opt, t(Tool::Poly))),
                Two(c("Waagerecht", Opt, t(Tool::LineH)), c("Senkrecht", Opt, t(Tool::LineV))),
                Two(c("Parallel", Opt, t(Tool::Offset)), c("Lotrecht", Opt, t(Tool::LineNorm))),
                Two(c("Rechteck", Opt, t(Tool::Rect)), E),
                Gap,
                Two(c("KREIS", Cmd, t(Tool::Circle)), c("3 Pkte", Opt, t(Tool::Circle3P))),
                Two(c("Durchmessr", Opt, t(Tool::Circle2P)), E),
                Gap,
                Two(c("BOGEN", Cmd, t(Tool::Arc3)), c("Mitt & End", Opt, t(Tool::ArcCSE))),
            ],
        ),
        MenuId::Aendern => (
            "ÄNDERN 1",
            vec![
                Gap,
                Two(c("AUSWAHL", Cmd, t(Tool::None)), c("Aufheben", Opt, Act::SelNone)),
                Two(c("Mit Lösch", Opt, Act::KeepOrig(false)), c("Ohne Lösch", Opt, Act::KeepOrig(true))),
                Two(c("Anschluss", Opt, Act::Connect), E),
                Gap,
                Two(c("BEWEGEN", Sub, t(Tool::Move)), c("2 Pkte", Opt, Act::Axis(0))),
                Two(c("Waagerecht", Opt, Act::Axis(1)), c("Senkrecht", Opt, Act::Axis(2))),
                Two(c("KOPIEREN", Sub, t(Tool::Copy)), c("Mehrfach", Opt, Act::Multiple)),
                Two(c("DREHEN", Sub, t(Tool::Rotate)), c("Mitte", Opt, Act::Center)),
                Two(c("MASSSTAB", Sub, t(Tool::Scale)), c("Mitte", Opt, Act::Center)),
                Two(c("SPIEGELN", Sub, t(Tool::Mirror)), c("2 Pkte", Opt, Act::MirrorAxis(0))),
                Two(c("Waagerecht", Opt, Act::MirrorAxis(1)), c("Senkrecht", Opt, Act::MirrorAxis(2))),
                Gap,
                Two(c("DEHNEN", Cmd, t(Tool::Stretch)), c("AUFLÖSEN", Cmd, Act::Explode)),
                Two(c("STUTZEN", Cmd, t(Tool::Trim)), c("VERLÄNGERN", Cmd, t(Tool::Extend))),
                Two(c("ECKE", Cmd, t(Tool::Corner)), c("RUNDUNG", Cmd, t(Tool::Fillet))),
                Two(c("FASE", Cmd, t(Tool::Chamfer)), E),
                Gap,
                Two(c("REIHE", Sub, t(Tool::Array)), c("Anzahl", Opt, Act::Ask(Input::ArrayCount))),
                Two(c("Gesamtlänge", Opt, Act::ArrayTotal), E),
                Gap,
                Two(c("EIGENSCH", Cmd, Act::Props), c("AUF LAYER", Cmd, Act::ToLayer)),
            ],
        ),
        MenuId::Bemassen => (
            "BEMASSEN",
            vec![
                Gap,
                Two(c("EINFACH", Cmd, Act::DimEinfach), c("KETTENMASS", Cmd, t(Tool::DimChain))),
                Two(c("Waagerecht", Opt, Act::DimOrient(Tool::DimH)), c("Senkrecht", Opt, Act::DimOrient(Tool::DimV))),
                Two(c("Parallel", Opt, Act::DimOrient(Tool::DimAl)), E),
                Gap,
                Two(c("RADIUS", Cmd, t(Tool::DimRad)), c("DURCHMESSR", Cmd, t(Tool::DimDia))),
                Two(c("WINKEL", Cmd, t(Tool::DimAng)), E),
                Gap,
                Two(c("Pfeil auto", Opt, Act::Arrow(ArrowMode::Auto)), c("Pfeil innen", Opt, Act::Arrow(ArrowMode::Inside))),
                Two(c("Pfeil außen", Opt, Act::Arrow(ArrowMode::Outside)), E),
                Gap,
                Two(c("PRÄFIX NEU", Sub, Act::Ask(Input::Prefix)), c("PRÄFIX ALT", Sub, Act::ClearPrefix)),
                Two(c("POSTFX NEU", Sub, Act::Ask(Input::Postfix)), c("POSTFX ALT", Sub, Act::ClearPostfix)),
                Two(c("TEXT NEU", Sub, Act::Ask(Input::DimText)), c("TEXT ALT", Sub, Act::ClearDimText)),
                Gap,
                Two(c("EINSTELLEN", Green, Act::Settings(Tab::Dim)), E),
            ],
        ),
        MenuId::Schraffur => (
            "SCHRAFFUR",
            vec![
                Gap,
                Two(c("AUTO", Cmd, t(Tool::HatchAuto)), c("MANUELL", Cmd, t(Tool::Hatch))),
                Two(c("Winkel", Opt, Act::Ask(Input::HatchAngle)), c("Abstand", Opt, Act::Ask(Input::HatchDist))),
            ],
        ),
        MenuId::Text => (
            "TEXT 1",
            vec![
                Gap,
                Two(c("EINGEBEN", Cmd, t(Tool::Text)), E),
                Two(c("Winkel", Opt, Act::Ask(Input::TextAngle)), c("Größe", Opt, Act::Ask(Input::TextSize))),
            ],
        ),
        MenuId::Hilf => (
            "HILFSLINIEN",
            vec![
                Gap,
                Two(c("KREUZ", Cmd, t(Tool::HelpCross)), E),
                Two(c("Waagerecht", Opt, t(Tool::HelpH)), c("Senkrecht", Opt, t(Tool::HelpV))),
                Two(c("Winkel", Opt, t(Tool::HelpAngle)), c("2 Punkte", Opt, t(Tool::Help2P))),
                Two(c("Parallel", Opt, t(Tool::HelpPar)), c("Kreis", Opt, t(Tool::HelpCircle))),
                Gap,
                Two(c("NULLPUNKT", Cmd, t(Tool::HelpZero)), c("auf 0 / 0", Opt, Act::ZeroReset)),
                Gap,
                Two(c("ALLE LÖSCH", Red, Act::HelpClear), E),
            ],
        ),
        MenuId::Datei => (
            "DATEI 1",
            vec![
                Gap,
                Two(c("NEU", Cmd, Act::FileNew), c("LADEN", Cmd, Act::FileOpen)),
                Two(c("SPEICHERN", Cmd, Act::FileSave), c("SPEICH UNT", Cmd, Act::FileSaveAs)),
                Two(c("DRUCKEN", Cmd, Act::Print), c("VERSIONEN", Cmd, Act::Versions)),
                Gap,
                Two(c("BESCHRIFT", Cmd, Act::TitleData), c("RAHMEN", Cmd, Act::AdoptFrame)),
                Gap,
                Two(c("EINSTELLEN", Green, Act::Settings(Tab::General)), E),
            ],
        ),
    }
}

pub fn window_menu() -> Vec<Row> {
    use Row::*;
    use Style::*;
    vec![
        Gap,
        Two(c("Einpass", Opt, Act::ZoomFit), c("Zoom", Opt, t(Tool::ZoomWin))),
        Two(c("Zoom +", Opt, Act::ZoomIn), c("Zoom −", Opt, Act::ZoomOut)),
        Two(c("Zuletzt", Opt, Act::ZoomLast), E),
        Gap,
        Two(c("Spei 1", Opt, Act::Store(0)), c("Rück 1", Opt, Act::Recall(0))),
        Two(c("Spei 2", Opt, Act::Store(1)), c("Rück 2", Opt, Act::Recall(1))),
        Two(c("Spei 3", Opt, Act::Store(2)), c("Rück 3", Opt, Act::Recall(2))),
    ]
}

pub fn main_menu() -> Vec<Cell> {
    use Style::*;
    vec![
        c("ERSTELL", Head, Act::Menu(MenuId::Erstell)),
        c("BEMASSEN", Head, Act::Menu(MenuId::Bemassen)),
        c("SCHRAFFUR", Head, Act::Menu(MenuId::Schraffur)),
        c("TEXT", Head, Act::Menu(MenuId::Text)),
        c("DATEI", Head, Act::Menu(MenuId::Datei)),
        c("ÄNDERN", Head, Act::Menu(MenuId::Aendern)),
        c("HILFSLIN", Head, Act::Menu(MenuId::Hilf)),
        c("ALLES", Blue, Act::All),
        c("BESTÄTIGEN", Blue, Act::Confirm),
        c("ZURÜCK", Blue, Act::Undo),
        c("WIEDERHOL", Blue, Act::Redo),
        c("ABBRUCH", Blue, Act::Cancel),
        c("INFO", Blue, Act::Help),
        c("ME BEENDEN", Blue, Act::Quit),
        c("LÖSCHEN", Red, t(Tool::Erase)),
        E,
        c("FANGEN", Head, Act::Snap),
        c("LINIENFANG", Head, Act::SnapLine),
        c("GITTER", Head, Act::Grid),
        c("ORTHO", Head, Act::Ortho),
    ]
}

// dunkle Pastelltöne
const HEAD: Color32 = Color32::from_rgb(110, 102, 64);
const ACTIVE: Color32 = Color32::from_rgb(138, 100, 64);
const TEXT: Color32 = Color32::from_rgb(236, 234, 230);
const EMPTY: Color32 = Color32::from_rgb(22, 24, 28);

fn colors(s: Style) -> (Color32, Color32) {
    match s {
        Style::Head => (HEAD, TEXT),
        Style::Cmd => (Color32::from_rgb(63, 70, 82), TEXT),
        Style::Sub => (Color32::from_rgb(52, 90, 96), TEXT),
        Style::Opt => (Color32::from_rgb(34, 37, 43), TEXT),
        Style::Green => (Color32::from_rgb(67, 96, 72), TEXT),
        Style::Blue => (Color32::from_rgb(65, 70, 114), TEXT),
        Style::Red => (Color32::from_rgb(115, 67, 74), TEXT),
        Style::Empty => (EMPTY, EMPTY),
    }
}

impl App {
    pub fn act_active(&self, a: Act) -> bool {
        match a {
            Act::Menu(m) => self.menu == m,
            Act::Tool(x) => self.tool == x,
            Act::KeepOrig(b) => self.keep_orig == b,
            Act::Multiple => self.multiple,
            Act::Connect => self.connect,
            Act::Axis(n) => self.axis == n,
            Act::MirrorAxis(n) => self.mirror_axis == n,
            Act::DimOrient(x) => self.dim_orient == x,
            Act::DimEinfach => self.tool == self.dim_orient,
            Act::Arrow(m) => self.doc.style.arrow == m,
            Act::Center => self.base_center,
            Act::ArrayTotal => self.array_total,
            Act::SnapLine => self.snap_obj && self.snap_line,
            Act::Snap => self.snap_obj,
            Act::Grid => self.show_grid,
            Act::Ortho => self.ortho,
            _ => false,
        }
    }

    pub fn do_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::None => {}
            Act::Menu(m) => self.menu = m,
            Act::Tool(x) => {
                if matches!(x, Tool::DimH | Tool::DimV | Tool::DimAl) {
                    self.dim_orient = x;
                }
                self.set_tool(x);
            }
            Act::KeepOrig(b) => {
                self.keep_orig = b;
                self.msg = self.prompt();
            }
            Act::Multiple => self.multiple = !self.multiple,
            Act::Connect => self.connect = !self.connect,
            Act::Axis(n) => {
                self.axis = n;
                self.msg = self.prompt();
            }
            Act::MirrorAxis(n) => self.mirror_axis = n,
            Act::DimOrient(x) => {
                self.dim_orient = x;
                if matches!(self.tool, Tool::DimH | Tool::DimV | Tool::DimAl) {
                    self.set_tool(x);
                }
            }
            Act::DimEinfach => self.set_tool(self.dim_orient),
            Act::Arrow(m) => self.doc.style.arrow = m,
            Act::Ask(k) => {
                self.pending_input = Some(k);
                self.msg = match k {
                    Input::Prefix => "Präfix eintippen (steht vor dem Maßwert) und Enter drücken".into(),
                    Input::Postfix => "Postfix eintippen (steht hinter dem Maßwert) und Enter drücken".into(),
                    Input::DimText => "Maßtext eintippen (<> = Messwert) und Enter drücken".into(),
                    Input::TextSize => format!("Texthöhe eintippen (jetzt {})", self.text_h),
                    Input::TextAngle => format!("Textwinkel in Grad eintippen (jetzt {})", self.text_rot),
                    Input::HatchAngle => format!("Schraffurwinkel in Grad eintippen (jetzt {})", self.hatch_angle),
                    Input::ArrayCount => format!("Anzahl der Reihe einschließlich Original eintippen (jetzt {})", self.array_count),
                    Input::HatchDist => format!("Schraffurabstand eintippen (jetzt {})", self.hatch_dist),
                };
            }
            Act::ClearPrefix => self.dim_prefix.clear(),
            Act::ClearPostfix => self.dim_postfix.clear(),
            Act::ClearDimText => self.dim_text.clear(),
            Act::Settings(tab) => self.open_settings(tab),
            Act::SelNone => {
                self.sel.clear();
                self.sel_done = false;
                self.pts.clear();
                self.stretch_win = None;
                self.msg = self.prompt();
            }
            Act::Center => {
                self.base_center = !self.base_center;
                self.auto_base();
                self.msg = self.prompt();
            }
            Act::Explode => self.explode_selection(),
            Act::ToLayer => self.selection_to_layer(),
            Act::Props => self.open_props(),
            Act::ArrayTotal => {
                self.array_total = !self.array_total;
                self.msg = self.prompt();
            }
            Act::Redo => self.do_redo(),
            Act::SnapLine => {
                self.snap_line = !(self.snap_obj && self.snap_line);
                self.snap_obj |= self.snap_line;
            }
            Act::Print => self.print_pdf(),
            Act::Versions => self.open_versions(),
            Act::TitleData => self.open_title(),
            Act::AdoptFrame => self.adopt_offer = true,
            Act::HelpClear => self.clear_help(),
            Act::ZeroReset => self.reset_zero(),
            Act::Undo => self.do_undo(),
            Act::Cancel => {
                self.cancel();
                self.tool = Tool::None;
                self.pending_input = None;
                self.msg = self.prompt();
            }
            Act::Confirm => self.finish(),
            Act::All => self.select_all(),
            Act::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Act::Help => self.show_about = true,
            Act::Snap => self.snap_obj = !self.snap_obj,
            Act::Grid => self.show_grid = !self.show_grid,
            Act::Ortho => self.ortho = !self.ortho,
            Act::ZoomFit => {
                self.last_view = Some(self.view);
                self.zoom_fit();
            }
            Act::ZoomIn => {
                self.last_view = Some(self.view);
                self.zoom_by(2.0)
            }
            Act::ZoomOut => {
                self.last_view = Some(self.view);
                self.zoom_by(0.5)
            }
            Act::ZoomLast => {
                if let Some(v) = self.last_view.take() {
                    self.last_view = Some(self.view);
                    self.view = v;
                }
            }
            Act::Store(i) => {
                self.views[i] = Some(self.view);
                self.msg = format!("Fenster {} gespeichert", i + 1);
            }
            Act::Recall(i) => {
                if let Some(v) = self.views[i] {
                    self.last_view = Some(self.view);
                    self.view = v;
                } else {
                    self.msg = format!("Fenster {} ist noch leer", i + 1);
                }
            }
            Act::FileOpen => self.open_dialog(),
            Act::FileSave => {
                self.save();
            }
            Act::FileSaveAs => { self.save_as(); },
            Act::FileNew => self.new_doc(),
        }
    }

    fn draw_cell(&mut self, ui: &mut egui::Ui, cell: Cell, w: f32, h: f32) -> Option<Act> {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        if cell.style == Style::Empty {
            ui.painter().rect_filled(rect, 0.0, EMPTY);
            ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_gray(35)), egui::StrokeKind::Inside);
            return None;
        }
        let (mut bg, mut fg) = colors(cell.style);
        let active = self.act_active(cell.act);
        if active && cell.act != Act::None {
            if matches!(cell.style, Style::Opt) {
                bg = ACTIVE;
                fg = TEXT;
            } else if !matches!(cell.style, Style::Head | Style::Blue | Style::Red) || matches!(cell.act, Act::Snap | Act::SnapLine | Act::Grid | Act::Ortho | Act::Menu(_)) {
                bg = ACTIVE;
            }
        }
        if resp.hovered() {
            bg = bg.gamma_multiply(0.8);
        }
        ui.painter().rect_filled(rect, 0.0, bg);
        ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_gray(60)), egui::StrokeKind::Inside);
        ui.painter().text(rect.left_center() + vec2(3.0, 0.0), Align2::LEFT_CENTER, cell.label, FontId::monospace(12.0), fg);
        if resp.clicked() && cell.act != Act::None {
            return Some(cell.act);
        }
        None
    }

    fn draw_rows(&mut self, ui: &mut egui::Ui, rows: &[Row], out: &mut Option<Act>) {
        let w = (ui.available_width() - 1.0) / 2.0;
        for r in rows {
            match r {
                Row::Gap => {
                    ui.allocate_exact_size(vec2(w * 2.0, 8.0), Sense::hover());
                }
                Row::Two(a, b) => {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
                        if let Some(x) = self.draw_cell(ui, *a, w, 21.0) {
                            *out = Some(x);
                        }
                        if let Some(x) = self.draw_cell(ui, *b, w, 21.0) {
                            *out = Some(x);
                        }
                    });
                }
            }
        }
    }

    fn title_bar(ui: &mut egui::Ui, text: &str) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, HEAD);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::monospace(12.0), TEXT);
    }

    pub fn sub_menu_panel(&mut self, ui: &mut egui::Ui) {
        let mut act = None;
        ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let (title, rows) = sub_menu(self.menu);
            Self::title_bar(ui, title);
            self.draw_rows(ui, &rows, &mut act);
            if self.menu == MenuId::Hilf {
                self.help_panel(ui);
            }
            ui.add_space(6.0);
            Self::title_bar(ui, "FENSTER");
            self.draw_rows(ui, &window_menu(), &mut act);
        });
        if let Some(a) = act {
            let ctx = ui.ctx().clone();
            self.do_act(&ctx, a);
        }
    }

    pub fn main_menu_panel(&mut self, ui: &mut egui::Ui) {
        let mut act = None;
        ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let w = ui.available_width();
            for cell in main_menu() {
                if let Some(a) = self.draw_cell(ui, cell, w, 21.0) {
                    act = Some(a);
                }
            }
        });
        if let Some(a) = act {
            let ctx = ui.ctx().clone();
            self.do_act(&ctx, a);
        }
    }
}
