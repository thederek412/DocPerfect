#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod dict;
mod hyphen;
mod macros;
mod markdown;
mod model;
mod odf;
mod pdf;
mod preview;
mod printing;
mod theme;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut screenshot: Option<std::path::PathBuf> = None;
    let mut export_pdf: Option<std::path::PathBuf> = None;
    let mut input_file: Option<std::path::PathBuf> = None;
    let mut show_fonts = false;
    let mut show_preview = false;
    let mut show_codes = false;
    let mut show_about = false;
    let mut show_page_setup = false;
    let mut show_print = false;
    let mut show_spell = false;
    let mut show_table = false;
    let mut show_menu = false;
    let mut show_splash = false;
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            screenshot = args.next().map(std::path::PathBuf::from);
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            screenshot = Some(std::path::PathBuf::from(rest));
        } else if arg == "--export-pdf" || arg == "--pdf" {
            export_pdf = args.next().map(std::path::PathBuf::from);
        } else if let Some(rest) = arg.strip_prefix("--export-pdf=").or_else(|| arg.strip_prefix("--pdf=")) {
            export_pdf = Some(std::path::PathBuf::from(rest));
        } else if arg == "--show-fonts" {
            show_fonts = true;
        } else if arg == "--show-preview" {
            show_preview = true;
        } else if arg == "--show-codes" {
            show_codes = true;
        } else if arg == "--show-about" {
            show_about = true;
        } else if arg == "--show-page-setup" {
            show_page_setup = true;
        } else if arg == "--show-print" {
            show_print = true;
        } else if arg == "--show-spell" {
            show_spell = true;
        } else if arg == "--show-table" {
            show_table = true;
        } else if arg == "--show-menu" {
            show_menu = true;
        } else if arg == "--show-splash" {
            show_splash = true;
        } else if !arg.starts_with('-') && input_file.is_none() {
            input_file = Some(std::path::PathBuf::from(arg));
        }
    }

    if let Some(pdf_path) = export_pdf {
        let doc = if let Some(input) = input_file {
            match model::Doc::open(&input) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("Failed to open {}: {}", input.display(), e);
                    std::process::exit(1);
                }
            }
        } else {
            model::Doc::welcome()
        };
        let prev = preview::build_for_test(&doc);
        match pdf::export_pdf(&prev) {
            Ok(bytes) => {
                if let Err(e) = std::fs::write(&pdf_path, bytes) {
                    eprintln!("Failed to write {}: {}", pdf_path.display(), e);
                    std::process::exit(1);
                }
                println!("Exported PDF to {}", pdf_path.display());
                return Ok(());
            }
            Err(e) => {
                eprintln!("Failed to export PDF: {}", e);
                std::process::exit(1);
            }
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([976.0, 588.0])
        .with_min_inner_size([640.0, 480.0])
        .with_decorations(true)
        .with_title("DocPerfect");
    if let Some(icon) = theme::window_icon() {
        viewport = viewport.with_icon(icon);
    }

    if screenshot.is_some() {
        viewport = viewport.with_active(false);
    }

    #[cfg(target_os = "windows")]
    if screenshot.is_some() {
        viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        // In screenshot mode the window is deliberately not focused.  Some
        // X11 drivers/window managers then only hand out one buffer swap per
        // second, which would make 120 frames take well over a minute, so
        // draw without waiting for the display's vertical blank.
        vsync: screenshot.is_none(),
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    let shot = screenshot.clone();
    eframe::run_native(
        "DocPerfect",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::App::new(
                cc,
                shot.clone(),
                show_fonts,
                show_preview,
                show_codes,
                show_about,
                show_page_setup,
                show_print,
                show_spell,
                show_table,
                show_menu,
                show_splash,
                input_file,
            )) as Box<dyn eframe::App>)
        }),
    )
}