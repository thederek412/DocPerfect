mod app;
mod chrome;
mod dict;
mod model;
mod preview;
mod theme;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut screenshot: Option<std::path::PathBuf> = None;
    let mut show_fonts = false;
    let mut show_preview = false;
    let mut show_codes = false;
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            screenshot = args.next().map(std::path::PathBuf::from);
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            screenshot = Some(std::path::PathBuf::from(rest));
        } else if arg == "--show-fonts" {
            show_fonts = true;
        } else if arg == "--show-preview" {
            show_preview = true;
        } else if arg == "--show-codes" {
            show_codes = true;
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([976.0, 588.0])
        .with_min_inner_size([640.0, 480.0])
        .with_decorations(false)
        .with_title("DocPerfect");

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
            )) as Box<dyn eframe::App>)
        }),
    )
}