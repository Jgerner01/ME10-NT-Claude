use crate::app::*;
use crate::model::*;
use eframe::egui::{self, vec2, Align2, Color32, FontId, Key, Sense, Stroke};
use std::path::PathBuf;

impl App {
    fn tool_button(&mut self, ui: &mut egui::Ui, t: Tool) {
        let active = self.tool == t;
        let (bg, fg) = if active { (Color32::from_rgb(0, 200, 0), Color32::BLACK) } else { (Color32::from_rgb(25, 25, 25), Color32::from_rgb(230, 230, 230)) };
        let b = egui::Button::new(egui::RichText::new(t.label()).color(fg).size(13.0)).fill(bg).stroke(Stroke::new(1.0, Color32::from_gray(110))).min_size(vec2(ui.available_width(), 21.0));
        if ui.add(b).clicked() {
            self.set_tool(if active { Tool::None } else { t });
        }
    }

    fn menu_header(ui: &mut egui::Ui, text: &str) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(20, 40, 170));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), Color32::WHITE);
    }

    fn action_button(ui: &mut egui::Ui, text: &str) -> bool {
        let b = egui::Button::new(egui::RichText::new(text).color(Color32::BLACK).size(13.0)).fill(Color32::from_rgb(0, 170, 0)).stroke(Stroke::new(1.0, Color32::from_gray(110))).min_size(vec2(ui.available_width(), 21.0));
        ui.add(b).clicked()
    }

    pub fn tools_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            Self::menu_header(ui, "ZEICHNEN");
            for t in DRAW_TOOLS {
                self.tool_button(ui, t);
            }
            Self::menu_header(ui, "BEMASSUNG");
            for t in DIM_TOOLS {
                self.tool_button(ui, t);
            }
            Self::menu_header(ui, "ÄNDERN");
            for t in EDIT_TOOLS {
                self.tool_button(ui, t);
            }
            ui.checkbox(&mut self.connect, "Anschlüsse mitziehen").on_hover_text("Angeschlossene Linien und Maße werden länger oder kürzer");
            ui.checkbox(&mut self.keep_orig, "Original behalten").on_hover_text("Drehen, Spiegeln, Skalieren: als Kopie, das Original bleibt");
            ui.checkbox(&mut self.multiple, "Mehrfach kopieren").on_hover_text("Kopieren: mehrere Ziele nacheinander (MULTIPLE)");
            Self::menu_header(ui, "FENSTER");
            if Self::action_button(ui, "Einpassen") {
                self.zoom_fit();
            }
            if Self::action_button(ui, "Zoom +") {
                self.zoom_by(1.5);
            }
            if Self::action_button(ui, "Zoom −") {
                self.zoom_by(1.0 / 1.5);
            }
            if Self::action_button(ui, "Rückgängig") {
                self.do_undo();
            }
        });
    }

    pub fn layer_panel(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        Self::menu_header(ui, "LAYER");
        egui::ScrollArea::vertical().max_height((ui.available_height() - 170.0).max(60.0)).show(ui, |ui| {
            for i in 0..self.doc.layers.len() {
                ui.horizontal(|ui| {
                    let cur = self.doc.cur_layer == i;
                    if ui.radio(cur, "").on_hover_text("aktueller Layer").clicked() {
                        self.doc.cur_layer = i;
                        self.sel_layer = i;
                    }
                    ui.checkbox(&mut self.doc.layers[i].visible, "").on_hover_text("sichtbar");
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                    ui.painter().rect_filled(r, 0.0, aci(self.doc.layers[i].color));
                    let sel = self.sel_layer == i;
                    let name = self.doc.layers[i].name.clone();
                    if ui.selectable_label(sel, name).clicked() {
                        self.sel_layer = i;
                    }
                });
            }
        });
        ui.separator();
        if self.sel_layer >= self.doc.layers.len() {
            self.sel_layer = 0;
        }
        let i = self.sel_layer;
        ui.label("Gewählter Layer:");
        let mut name = self.doc.layers[i].name.clone();
        if ui.text_edit_singleline(&mut name).changed() && !name.is_empty() {
            self.doc.layers[i].name = name;
        }
        let cur_col = BASIC_COLORS.iter().find(|c| c.0 == self.doc.layers[i].color).map(|c| c.1).unwrap_or("Farbe");
        egui::ComboBox::from_id_salt("lcol").selected_text(cur_col).show_ui(ui, |ui| {
            for (n, s) in BASIC_COLORS {
                ui.selectable_value(&mut self.doc.layers[i].color, n, s);
            }
        });
        let lt_label = self.doc.layers[i].ltype.label();
        egui::ComboBox::from_id_salt("lltype").selected_text(lt_label).show_ui(ui, |ui| {
            for lt in LType::ALL {
                ui.selectable_value(&mut self.doc.layers[i].ltype, lt, lt.label());
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_layer).desired_width(80.0));
            if ui.button("Neu").clicked() && !self.new_layer.trim().is_empty() {
                let n = self.new_layer.trim().to_string();
                self.doc.cur_layer = self.doc.layer_index(&n);
                self.sel_layer = self.doc.cur_layer;
                self.new_layer.clear();
            }
        });
        if i != 0 && ui.button("Layer löschen").clicked() {
            self.push_undo();
            self.doc.delete_layer(i);
            self.sel_layer = 0;
        }
    }

    pub fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Datei", |ui| {
                if ui.button("Neu").clicked() {
                    self.new_doc();
                    ui.close();
                }
                if ui.button("Öffnen (DXF / ME10 MI) …").clicked() {
                    self.open_dialog();
                    ui.close();
                }
                if ui.button("Speichern (DXF)").clicked() {
                    self.save();
                    ui.close();
                }
                if ui.button("Speichern unter …").clicked() {
                    self.save_as();
                    ui.close();
                }
                ui.separator();
                if ui.button("Drucken (PDF) …").clicked() {
                    self.print_pdf();
                    ui.close();
                }
                if ui.button("Versionen …").clicked() {
                    self.open_versions();
                    ui.close();
                }
                if ui.button("Einstellungen …").clicked() {
                    self.open_settings();
                    ui.close();
                }
                ui.separator();
                if ui.button("Beenden").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Bearbeiten", |ui| {
                if ui.button("Rückgängig").clicked() {
                    self.do_undo();
                    ui.close();
                }
                if ui.button("Wiederholen").clicked() {
                    self.do_redo();
                    ui.close();
                }
            });
            ui.menu_button("Ansicht", |ui| {
                if ui.button("Einpassen").clicked() {
                    self.zoom_fit();
                    ui.close();
                }
                ui.checkbox(&mut self.show_grid, "Raster anzeigen");
                ui.checkbox(&mut self.snap_grid, "Auf Raster fangen");
                ui.checkbox(&mut self.snap_obj, "Objektfang");
                ui.checkbox(&mut self.ortho, "Ortho");
            });
            ui.menu_button("Einstellungen", |ui| {
                if ui.button("Bemaßung / Text …").clicked() {
                    self.show_settings = true;
                    ui.close();
                }
            });
            ui.menu_button("Hilfe", |ui| {
                self.updater.menu_entry(ui);
                if ui.button("Info").clicked() {
                    self.show_about = true;
                    ui.close();
                }
            });
        });
    }

    pub fn bottom_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        let msg = self.msg.clone();
        ui.label(egui::RichText::new(msg).color(Color32::from_rgb(255, 255, 0)).monospace().size(14.0));
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Eingabe:").monospace());
            let r = ui.add(egui::TextEdit::singleline(&mut self.cmd).desired_width(ui.available_width() - 6.0).font(egui::TextStyle::Monospace).hint_text("Befehl, Punkt (x,y  @dx,dy  länge<winkel) oder Zahl"));
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let c = std::mem::take(&mut self.cmd);
                self.exec_cmd(&c);
                r.request_focus();
            } else if self.dlg.is_none() && !self.show_settings && ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("X {:>10.3}  Y {:>10.3}", self.cursor.x, self.cursor.y)).monospace());
            ui.separator();
            ui.checkbox(&mut self.snap_obj, "Fang (F3)");
            ui.checkbox(&mut self.show_grid, "Raster (F7)");
            ui.checkbox(&mut self.snap_grid, "Rasterfang");
            ui.checkbox(&mut self.ortho, "Ortho (F8)");
            ui.separator();
            self.scale_bar(ui);
            ui.separator();
            let ln = self.doc.layers[self.doc.cur_layer.min(self.doc.layers.len() - 1)].name.clone();
            ui.label(format!("Layer: {}", ln));
            ui.separator();
            ui.label(format!("{} Elemente", self.doc.ents.len()));
            if self.tool != Tool::None {
                ui.separator();
                ui.label(egui::RichText::new(self.tool.label()).color(Color32::from_rgb(0, 220, 0)));
            }
        });
    }

    pub fn dialogs(&mut self, ctx: &egui::Context) {
        let mut action: Option<(bool, PathBuf)> = None;
        let mut close = false;
        if let Some(d) = self.dlg.as_mut() {
            let title = if d.save { "Speichern unter (DXF)" } else { "Öffnen (DXF oder ME10 MI)" };
            egui::Window::new(title).collapsible(false).default_width(480.0).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Ordner:");
                    let mut s = d.dir.to_string_lossy().to_string();
                    if ui.add(egui::TextEdit::singleline(&mut s).desired_width(360.0)).changed() {
                        d.dir = PathBuf::from(s);
                    }
                    if ui.button("↑").clicked() {
                        if let Some(p) = d.dir.parent() {
                            d.dir = p.to_path_buf();
                        }
                    }
                });
                let mut dirs = vec![];
                let mut files = vec![];
                if let Ok(rd) = std::fs::read_dir(&d.dir) {
                    for e in rd.flatten() {
                        let name = e.file_name().to_string_lossy().to_string();
                        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                        if is_dir {
                            dirs.push(name);
                        } else {
                            let ext = std::path::Path::new(&name).extension().map(|x| x.to_string_lossy().to_lowercase());
                            let ok = matches!(ext.as_deref(), Some("dxf") | Some("mi")) || (!d.save && ext.is_none());
                            if ok {
                                files.push(name);
                            }
                        }
                    }
                }
                dirs.sort_by_key(|s| s.to_lowercase());
                files.sort_by_key(|s| s.to_lowercase());
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for dname in &dirs {
                        if ui.selectable_label(false, format!("[{}]", dname)).clicked() {
                            d.dir = d.dir.join(dname);
                        }
                    }
                    for f in &files {
                        if ui.selectable_label(d.name == *f, f).clicked() {
                            d.name = f.clone();
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Datei:");
                    ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(300.0));
                    if ui.button(if d.save { "Speichern" } else { "Öffnen" }).clicked() && !d.name.trim().is_empty() {
                        action = Some((d.save, d.dir.join(d.name.trim())));
                    }
                    if ui.button("Abbrechen").clicked() {
                        close = true;
                    }
                });
                if !d.msg.is_empty() {
                    ui.label(&d.msg);
                }
            });
        }
        if let Some((save, p)) = action {
            self.dlg = None;
            if save {
                self.save_to(p);
            } else {
                self.load(p)
            }
        } else if close {
            self.dlg = None;
        }

        if self.show_settings {
            let mut open = true;
            egui::Window::new("Bemaßung und Text").open(&mut open).show(ctx, |ui| {
                let st = &mut self.doc.style;
                egui::Grid::new("dimgrid").num_columns(2).show(ui, |ui| {
                    ui.label("DIM_TEXT_SIZE (Texthöhe, mm auf Papier)");
                    ui.add(egui::DragValue::new(&mut st.text_size).speed(0.1).range(0.1..=100.0));
                    ui.end_row();
                    ui.label("Pfeillänge (mm auf Papier)");
                    ui.add(egui::DragValue::new(&mut st.arrow_len).speed(0.1).range(0.1..=50.0));
                    ui.end_row();
                    ui.label("DIM_EXTENSION_LENGTH");
                    ui.add(egui::DragValue::new(&mut st.ext_len).speed(0.1).range(0.0..=50.0));
                    ui.end_row();
                    ui.label("DIM_OFFSET_POINT");
                    ui.add(egui::DragValue::new(&mut st.offset_point).speed(0.1).range(0.0..=50.0));
                    ui.end_row();
                    ui.label("DIM_TEXT_GAP");
                    ui.add(egui::DragValue::new(&mut st.text_gap).speed(0.1).range(0.0..=50.0));
                    ui.end_row();
                    ui.label("DIM_OFFSET_LINE (Maßlinienabstand)");
                    ui.add(egui::DragValue::new(&mut st.offset_line).speed(0.1).range(0.0..=100.0));
                    ui.end_row();
                    ui.label("Nachkommastellen");
                    ui.add(egui::DragValue::new(&mut st.decimals).range(0..=6));
                    ui.end_row();
                    ui.label("ARROW_TYPE");
                    let sel = match st.arrow {
                        ArrowMode::Auto => "Automatisch",
                        ArrowMode::Inside => "Innen",
                        ArrowMode::Outside => "Außen",
                    };
                    egui::ComboBox::from_id_salt("arr").selected_text(sel).show_ui(ui, |ui| {
                        ui.selectable_value(&mut st.arrow, ArrowMode::Auto, "Automatisch");
                        ui.selectable_value(&mut st.arrow, ArrowMode::Inside, "Innen");
                        ui.selectable_value(&mut st.arrow, ArrowMode::Outside, "Außen");
                    });
                    ui.end_row();
                    ui.label("ARROW_FILL");
                    ui.checkbox(&mut st.arrow_fill, "gefüllt");
                    ui.end_row();
                    ui.label("Maßtext (leer = automatisch, <> = Messwert)");
                    ui.text_edit_singleline(&mut self.dim_text);
                    ui.end_row();
                    ui.label("Texthöhe Text (mm auf Papier)");
                    ui.add(egui::DragValue::new(&mut self.text_h).speed(0.1).range(0.1..=500.0));
                    ui.end_row();
                    ui.label("Schraffur Winkel / Abstand (mm auf Papier)");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut self.hatch_angle).suffix("°"));
                        ui.add(egui::DragValue::new(&mut self.hatch_dist).speed(0.1).range(0.1..=100.0));
                    });
                    ui.end_row();
                    ui.label("Rasterweite");
                    ui.add(egui::DragValue::new(&mut self.grid_step).speed(0.5).range(0.1..=1000.0));
                    ui.end_row();
                });
            });
            self.show_settings = open;
        }
        if self.show_about {
            let mut open = true;
            let logo = self.logo.get_or_insert_with(|| {
                let img = image::load_from_memory(crate::LOGO).map(|i| i.into_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
                let size = [img.width() as usize, img.height() as usize];
                ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR)
            });
            egui::Window::new("Info").open(&mut open).show(ctx, |ui| {
                ui.vertical_centered(|ui| ui.image((logo.id(), logo.size_vec2())));
                ui.add_space(6.0);
                ui.label(format!("ME10-Nachbau: 2D-Zeichnen und Bemaßen. Version {}", crate::version::VERSION));
                ui.label("Speichern im DXF-Format; Lesen von DXF und ME10-MI-Dateien.");
            });
            self.show_about = open;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame += 1;

        let (esc, f3, f7, f8, undo) = ctx.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::F3), i.key_pressed(Key::F7), i.key_pressed(Key::F8), i.modifiers.command && i.key_pressed(Key::Z)));
        if esc {
            if self.dlg.is_some() {
                self.dlg = None;
            } else if self.pts.is_empty() && self.picked.is_none() && self.dim_circ.is_none() && self.chain.is_none() && self.pending_text.is_none() {
                self.tool = Tool::None;
                self.msg = self.prompt();
            } else {
                self.cancel();
                self.msg = self.prompt();
            }
        }
        if f3 {
            self.snap_obj = !self.snap_obj;
        }
        if f7 {
            self.show_grid = !self.show_grid;
        }
        if f8 {
            self.ortho = !self.ortho;
        }
        if undo {
            self.do_undo();
        }
        let (del, all) = ctx.input(|i| (i.key_pressed(Key::Delete), i.modifiers.command && i.key_pressed(Key::A)));
        if del && !self.sel.is_empty() && self.tool != Tool::Erase {
            self.erase_selection();
        }
        if all && (self.tool == Tool::None || (self.tool.is_sel_tool() && !self.sel_done)) {
            self.sel = (0..self.doc.ents.len()).filter(|i| self.doc.layers[self.doc.ents[*i].layer.min(self.doc.layers.len() - 1)].visible).collect();
            self.msg = format!("{} Element(e) gewählt", self.sel.len());
        }

        // screenshot mode: keep drawing, take the picture after ~120 frames
        if let Some(path) = self.shot.clone() {
            ctx.request_repaint();
            if self.frame == 120 {
                ctx.request_screenshot(move |img| {
                    let [w, h] = img.size;
                    let mut raw = Vec::with_capacity(w * h * 4);
                    for p in &img.pixels {
                        raw.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
                    }
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, raw) {
                        let _ = buf.save(&path);
                    }
                    std::process::exit(0);
                });
            }
            if self.frame > 1500 {
                std::process::exit(2);
            }
        }

        egui::Panel::top("menubar").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("bottom").show(ui, |ui| self.bottom_panel(ui));
        egui::Panel::right("mainmenu").resizable(false).exact_size(96.0).frame(egui::Frame::new().fill(Color32::BLACK)).show(ui, |ui| self.main_menu_panel(ui));
        egui::Panel::right("submenu").resizable(false).exact_size(192.0).frame(egui::Frame::new().fill(Color32::BLACK)).show(ui, |ui| self.sub_menu_panel(ui));
        egui::Panel::left("layers").resizable(false).exact_size(170.0).show(ui, |ui| self.layer_panel(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ui, |ui| self.canvas(ui));
        self.dialogs(&ctx);
        // search for a new version once at start, never during a screenshot check
        if self.frame == 1 && self.shot.is_none() {
            self.updater.search_quietly(&ctx);
        }
        let unsaved = self.updater.is_open() && self.unsaved();
        self.updater.show(&ctx, unsaved);
        self.file_windows(&ctx);
        self.scale_question(&ctx);
        if self.show_settings {
            self.doc.apply_dim_sizes();
        }
    }
}
