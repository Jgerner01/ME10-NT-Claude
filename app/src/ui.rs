use crate::app::*;
use crate::model::*;
use eframe::egui::{self, vec2, Align2, Color32, FontId, Key, Sense};

impl App {
    fn menu_header(ui: &mut egui::Ui, text: &str) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(20, 40, 170));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), Color32::WHITE);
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
                    if let Some(c) = crate::layers::color_button(ui, self.doc.layers[i].color, 14.0) {
                        self.set_layer_color(i, c);
                    }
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
        ui.horizontal(|ui| {
            let color = self.doc.layers[i].color;
            if let Some(c) = crate::layers::color_button(ui, color, 18.0) {
                self.set_layer_color(i, c);
            }
            ui.label(crate::layers::color_name(color));
        });
        let before = self.doc.layers[i].ltype;
        let lt_label = self.doc.layers[i].ltype.label();
        egui::ComboBox::from_id_salt("lltype").selected_text(lt_label).show_ui(ui, |ui| {
            for lt in LType::ALL {
                ui.selectable_value(&mut self.doc.layers[i].ltype, lt, lt.label());
            }
        });
        if self.doc.layers[i].ltype != before {
            self.keep_help_style(i);
        }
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
            // die Nummern der gewählten Elemente gelten nicht mehr
            self.cancel();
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
                if ui.button("Beschriftung …").clicked() {
                    self.open_title();
                    ui.close();
                }
                if ui.button("Rahmen in Layer übernehmen …").clicked() {
                    self.adopt_offer = true;
                    ui.close();
                }
                if ui.button("Versionen …").clicked() {
                    self.open_versions();
                    ui.close();
                }
                if ui.button("Einstellungen …").clicked() {
                    self.open_settings(crate::prefs_ui::Tab::General);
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
                ui.separator();
                if ui.button("Alles auswählen").clicked() {
                    self.select_all();
                    ui.close();
                }
                if ui.button("Auswahl löschen").clicked() {
                    self.erase_selection();
                    ui.close();
                }
                if ui.button("Eigenschaften der Auswahl …").clicked() {
                    self.open_props();
                    ui.close();
                }
                if ui.button("Auswahl auf aktuellen Layer").clicked() {
                    self.selection_to_layer();
                    ui.close();
                }
                if ui.button("Auswahl in Linien auflösen").clicked() {
                    self.explode_selection();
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
                ui.checkbox(&mut self.snap_line, "Linienfang");
                ui.checkbox(&mut self.ortho, "Ortho");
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
            } else if self.props.is_none() && self.prefs_edit.is_none() && self.title_edit.is_none() && self.field_edit.is_none() && ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            self.cmd_focus = r.has_focus();
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("X {:>10.3}  Y {:>10.3}", self.cursor.x, self.cursor.y)).monospace());
            ui.separator();
            ui.checkbox(&mut self.snap_obj, "Fang (F3)");
            ui.add_enabled(self.snap_obj, egui::Checkbox::new(&mut self.snap_line, "Linienfang"));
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
        if self.show_about {
            let mut open = true;
            let logo = self.logo.get_or_insert_with(|| {
                let img = image::load_from_memory(crate::LOGO).map(|i| i.into_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
                let size = [img.width() as usize, img.height() as usize];
                ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR)
            });
            let logo = (logo.id(), logo.size_vec2());
            egui::Window::new("Info").open(&mut open).show(ctx, |ui| {
                ui.vertical_centered(|ui| ui.image(logo));
                ui.add_space(6.0);
                ui.label(format!("ME10-Nachbau: 2D-Zeichnen und Bemaßen. Version {}", crate::version::VERSION));
                ui.label("Speichern im DXF-Format; Lesen von DXF und ME10-MI-Dateien.");
                ui.separator();
                self.manuals_ui(ui);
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
        if esc && self.props.is_none() {
            if self.pts.is_empty() && self.picked.is_none() && self.dim_circ.is_none() && self.chain.is_none() && self.pending_text.is_none() && self.held.is_none() {
                self.cancel();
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
        // Tasten für die Zeichnung nur, wenn gerade nirgends Text bearbeitet wird
        let window = self.props.is_some() || self.prefs_edit.is_some() || self.title_edit.is_some() || self.field_edit.is_some();
        let free = !window && self.cmd.is_empty() && (self.cmd_focus || ctx.memory(|m| m.focused().is_none()));
        if undo && free {
            self.do_undo();
        }
        let (del, all, redo, save) = ctx.input(|i| {
            let ctrl = |k| i.modifiers.command && i.key_pressed(k);
            (i.key_pressed(Key::Delete), ctrl(Key::A), ctrl(Key::Y), ctrl(Key::S))
        });
        if del && free && !self.sel.is_empty() && !self.drag_sel {
            self.erase_selection();
        }
        if all && free {
            self.select_all();
        }
        if redo && free {
            self.do_redo();
        }
        if save {
            self.save();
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

        self.install_font(&ctx);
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
        if self.prefs_edit.is_some() {
            self.doc.apply_dim_sizes();
        }
    }
}
