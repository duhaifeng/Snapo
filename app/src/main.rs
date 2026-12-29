//! Snapo — an original screen capture and marking desk.
//! Rust + eframe/egui. The name, icons and wording are Snapo's own.

// A release build opens no console window beside the editor. A debug build keeps it for messages.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod autostart;
mod bench;
mod brand;
mod fx;
mod harness;
mod i18n;
mod menu_bar;
mod mod_listen;
mod shortcuts;
mod balloon;
mod capture_prefs;
mod text_draw;
mod capture;
mod library;
mod model;
mod paint;
mod render;
mod state;
mod tools;
mod ui;
mod video_edit;
#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))]
mod win;

use egui::ViewportBuilder;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--bench") {
        bench::run();
        return Ok(());
    }
    let screenshot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(std::path::PathBuf::from);
    if let Some(path) = args
        .iter()
        .position(|a| a == "--script")
        .and_then(|i| args.get(i + 1))
    {
        std::env::set_var("SNAPO_SCRIPT", path);
    }

    let mut options = eframe::NativeOptions {
        persist_window: false,
        ..Default::default()
    };
    options.renderer = eframe::Renderer::Glow;
    options.viewport = ViewportBuilder::default()
        .with_title(brand::NAME)
        // Matches the desktop entry, so the dock shows the Snapo icon.
        .with_app_id("snapo")
        .with_icon(brand::app_icon())
        .with_inner_size([1165.0, 699.0])
        .with_min_inner_size([1024.0, 614.0])
        .with_decorations(false)
        .with_resizable(true)
        .with_transparent(true)
        .with_active(screenshot.is_none());
    // A tray click gives a native Wayland app no right to raise a window, and Wayland has no
    // always-on-top, so the capture layer opened behind other apps. XWayland allows both.
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some() {
        use winit::platform::x11::EventLoopBuilderExtX11;
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_x11();
        }));
    }
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        brand::NAME,
        options,
        Box::new(move |cc| Ok(Box::new(state::App::new(cc, screenshot.clone())))),
    )
}
