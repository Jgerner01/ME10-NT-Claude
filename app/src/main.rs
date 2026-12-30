// ohne Konsolenfenster starten (nur Release; Debug-Builds behalten die Konsole für Meldungen)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod adopt;
mod interact;
mod helpline;
mod dxf;
mod geom;
mod mi;
mod model;
mod draw;
mod ui;
mod modify;
mod corner;
mod props;
mod layers;
mod manual;
mod menu;
mod files;
mod settings;
mod scale;
mod font;
mod frame;
mod prefs_ui;
mod print;
mod versions;
mod update;
mod version;

use eframe::egui;
use std::path::PathBuf;

pub const LOGO: &[u8] = include_bytes!("../assets/logo.png");

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut shot: Option<PathBuf> = None;
    let mut open: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--screenshot" && i + 1 < args.len() {
            shot = Some(PathBuf::from(&args[i + 1]));
            i += 2;
            continue;
        }
        if args[i] == "--menu" { i += 2; continue; }
        if !args[i].starts_with("--") {
            open = Some(PathBuf::from(&args[i]));
        }
        i += 1;
    }

    let mut vp = egui::ViewportBuilder::default()
        .with_title("ME10 Nachbau – 2D-Zeichnen und Bemaßen")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([900.0, 560.0]);
    if shot.is_some() {
        // a check must never get in the way of the person: no focus, behind other windows
        vp = vp.with_active(false);
        #[cfg(target_os = "windows")]
        {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    // Fenster- und Taskleistensymbol
    if let Ok(img) = image::load_from_memory(LOGO) {
        let img = img.into_rgba8();
        let (width, height) = img.dimensions();
        vp = vp.with_icon(egui::IconData { rgba: img.into_raw(), width, height });
    }
    let mut options = eframe::NativeOptions {
        viewport: vp,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = &mut options;

    eframe::run_native(
        "ME10 Nachbau",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);
            let mut a = app::App::new(shot, open);
            if let Some(m) = args.iter().position(|x| x == "--menu").and_then(|i| args.get(i + 1)) {
                a.menu = match m.as_str() {
                    "aendern" => app::MenuId::Aendern,
                    "bemassen" => app::MenuId::Bemassen,
                    "schraffur" => app::MenuId::Schraffur,
                    "text" => app::MenuId::Text,
                    "datei" => app::MenuId::Datei,
                    _ => app::MenuId::Erstell,
                };
            }
            Ok(Box::new(a))
        }),
    )
}
