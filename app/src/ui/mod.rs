//! The editor window: toolbar, canvas, side panel and capture.

mod assets;
mod canvas;
mod capture_panel;
mod glass;
pub mod icons;
mod overlay;
mod shell;
mod video_chrome;
mod video_view;
mod welcome;

use std::sync::atomic::{AtomicBool, Ordering};

use egui::Color32;

// One palette, dark or light. Every screen reads these functions, so a
// widget cannot invent its own colour.
static LIGHT: AtomicBool = AtomicBool::new(false);
static ACCENT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub struct Accent {
    pub rgb: [u8; 3],
    pub deep: [u8; 3],
    pub soft_dark: [u8; 3],
    pub soft_light: [u8; 3],
}

pub const ACCENTS: [Accent; 6] = [
    Accent { rgb: [99, 94, 236], deep: [79, 72, 211], soft_dark: [170, 166, 255], soft_light: [79, 70, 203] },
    Accent { rgb: [0, 122, 255], deep: [0, 96, 214], soft_dark: [150, 196, 255], soft_light: [0, 90, 200] },
    Accent { rgb: [0, 168, 150], deep: [0, 130, 116], soft_dark: [140, 220, 210], soft_light: [0, 120, 108] },
    Accent { rgb: [46, 160, 67], deep: [30, 122, 48], soft_dark: [150, 210, 160], soft_light: [30, 120, 50] },
    Accent { rgb: [255, 149, 0], deep: [214, 120, 0], soft_dark: [255, 196, 120], soft_light: [180, 90, 0] },
    Accent { rgb: [236, 74, 95], deep: [196, 48, 70], soft_dark: [255, 160, 170], soft_light: [180, 40, 60] },
];

pub fn set_accent(ix: u8) {
    let max = ACCENTS.len() as u8;
    ACCENT.store(if ix < max { ix } else { 0 }, Ordering::Relaxed);
}

fn accent_at() -> &'static Accent {
    &ACCENTS[ACCENT.load(Ordering::Relaxed) as usize]
}

pub fn set_light(on: bool) {
    LIGHT.store(on, Ordering::Relaxed);
}

fn lit() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

#[cfg(test)]
thread_local! {
    static TEST_FRONT_PID: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
}

/// Tests pretend another app is in front. `None` keeps the old "unknown, treat as Snapo" path.
#[cfg(test)]
pub fn set_test_front_pid(pid: Option<i32>) {
    TEST_FRONT_PID.with(|slot| slot.set(pid));
}

/// Process id of the app that owns the front window, if the system reports one.
pub fn frontmost_app_pid() -> Option<i32> {
    #[cfg(test)]
    {
        TEST_FRONT_PID.with(|slot| slot.get())
    }
    #[cfg(all(not(test), target_os = "macos"))]
    {
        use objc2_app_kit::NSWorkspace;
        // SAFETY: AppKit front-app query on the main thread that runs the editor.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .map(|app| app.processIdentifier())
        }
    }
    #[cfg(all(not(test), windows))]
    {
        // 调用 win.rs front_pid
        crate::win::front_pid().map(|pid| pid as i32)
    }
    #[cfg(all(not(test), not(target_os = "macos"), not(windows)))]
    {
        None
    }
}

/// Bring Snapo itself back to the front after the capture layers close.
pub fn activate_self() {
    #[cfg(all(not(test), target_os = "macos"))]
    {
        use objc2_app_kit::{NSApplication, NSApplicationActivationOptions, NSRunningApplication};
        use objc2_foundation::MainThreadMarker;
        // SAFETY: AppKit activation on the main thread that runs the editor.
        if let Some(mtm) = MainThreadMarker::new() {
            unsafe {
                let app = NSApplication::sharedApplication(mtm);
                app.activate();
                NSRunningApplication::currentApplication().activateWithOptions(
                    NSApplicationActivationOptions::NSApplicationActivateAllWindows,
                );
                for window in app.windows().iter() {
                    if window.title().to_string() == "Snapo capture" {
                        continue;
                    }
                    window.orderFrontRegardless();
                    window.makeKeyAndOrderFront(None);
                }
            }
        }
    }
    #[cfg(all(not(test), windows))]
    crate::win::activate_pid(std::process::id());
}

/// Put `pid` back in front after a cancelled capture. Snapo itself is left alone.
pub fn activate_app_pid(pid: i32) {
    if pid == std::process::id() as i32 {
        return;
    }
    #[cfg(all(not(test), target_os = "macos"))]
    {
        use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
        // SAFETY: activating another running app by pid, from the main thread.
        unsafe {
            if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
                app.activateWithOptions(NSApplicationActivationOptions(0));
            }
        }
    }
    // 调用 win.rs activate_pid
    #[cfg(all(not(test), windows))]
    crate::win::activate_pid(pid as u32);
    #[cfg(any(test, not(any(target_os = "macos", windows))))]
    {
        let _ = pid;
    }
}

/// Whether a window can be placed or moved off the screen by the app.
pub fn windows_can_move() -> bool {
    #[cfg(target_os = "linux")]
    {
        // A native Wayland toplevel cannot be moved. X11 (including XWayland
        // when the backend is forced) still honors the position.
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && std::env::var("WINIT_UNIX_BACKEND").ok().as_deref() != Some("x11")
        {
            return false;
        }
    }
    true
}

// Once the desktop takes over a move or resize it keeps the button release,
// so egui would think the button is still held. The next frame releases it.
static GRAB_SENT: AtomicBool = AtomicBool::new(false);

pub fn begin_window_grab(ctx: &egui::Context, cmd: egui::ViewportCommand) {
    GRAB_SENT.store(true, Ordering::Relaxed);
    ctx.send_viewport_cmd(cmd);
}

pub fn take_window_grab() -> bool {
    GRAB_SENT.swap(false, Ordering::Relaxed)
}

// A maximized window has square corners; a floating one is rounded.
static ROUNDED: AtomicBool = AtomicBool::new(true);

pub fn set_rounded(on: bool) {
    ROUNDED.store(on, Ordering::Relaxed);
}

/// Corner radius for a fill that touches the top or bottom edge of the window.
pub fn window_corners(top: bool, bottom: bool) -> egui::CornerRadius {
    let r = if ROUNDED.load(Ordering::Relaxed) { WINDOW_R as u8 } else { 0 };
    egui::CornerRadius {
        nw: if top { r } else { 0 },
        ne: if top { r } else { 0 },
        sw: if bottom { r } else { 0 },
        se: if bottom { r } else { 0 },
    }
}

fn c(dark: [u8; 3], light: [u8; 3]) -> Color32 {
    let rgb = if lit() { light } else { dark };
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub fn surface_0() -> Color32 { c([20, 22, 30], [240, 243, 249]) }
pub fn surface_1() -> Color32 { c([28, 30, 40], [255, 255, 255]) }
pub fn surface_2() -> Color32 { c([34, 36, 48], [247, 248, 252]) }
pub fn surface_3() -> Color32 { c([44, 47, 61], [235, 238, 245]) }
pub fn surface_4() -> Color32 { c([57, 61, 79], [222, 226, 237]) }
// Between the two ends of the Snapo mark, dark enough for white text.
pub fn accent() -> Color32 {
    let rgb = accent_at().rgb;
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
pub fn accent_deep() -> Color32 {
    let rgb = accent_at().deep;
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
pub fn accent_soft() -> Color32 {
    let accent = accent_at();
    c(accent.soft_dark, accent.soft_light)
}
fn tint() -> Color32 { c([56, 54, 91], [232, 231, 255]) }
/// The window outline. Two lines, so it reads on a dark or a light desktop.
pub fn frame_outer() -> Color32 { c([66, 69, 85], [174, 181, 201]) }
pub fn frame_inner() -> Color32 { Color32::from_white_alpha(if lit() { 120 } else { 5 }) }
pub const WINDOW_R: f32 = 19.0;
pub fn record() -> Color32 { Color32::from_rgb(236, 74, 95) }
pub fn text_strong() -> Color32 { c([246, 247, 255], [28, 31, 52]) }
pub fn text_body() -> Color32 { c([223, 226, 241], [46, 50, 72]) }
pub fn text_muted() -> Color32 { c([179, 184, 206], [86, 94, 118]) }
pub fn text_faint() -> Color32 { c([146, 151, 173], [103, 111, 136]) }
pub fn line() -> Color32 { c([54, 57, 72], [220, 224, 235]) }
pub fn on_accent() -> Color32 { Color32::WHITE }
pub fn knob() -> Color32 { Color32::WHITE }
pub fn track_off() -> Color32 { c([81, 86, 108], [169, 177, 199]) }
pub fn check_a() -> Color32 { c([227, 230, 238], [226, 229, 237]) }
pub fn check_b() -> Color32 { c([253, 253, 253], [255, 255, 255]) }
pub fn popup() -> Color32 { c([39, 42, 55], [255, 255, 255]) }

pub fn chrome() -> Color32 { surface_2() }
pub fn canvas() -> Color32 { surface_0() }
pub fn button() -> Color32 { surface_3() }
pub fn button_hover() -> Color32 { surface_4() }
pub fn label() -> Color32 { text_muted() }
pub fn text() -> Color32 { text_body() }
pub fn muted() -> Color32 { text_faint() }
pub fn rec() -> Color32 { record() }
pub fn select() -> Color32 { accent_soft() }

pub const S4: f32 = 4.0;
pub const S8: f32 = 8.0;
pub const S12: f32 = 12.0;
pub const S16: f32 = 16.0;
pub const R4: f32 = 4.0;
pub const R8: f32 = 8.0;
pub const R12: f32 = 12.0;
pub const T11: f32 = 11.0;
pub const T12: f32 = 12.0;
pub const T13: f32 = 13.0;
pub const T15: f32 = 15.0;
pub const T18: f32 = 18.0;
/// A countdown digit is a display moment, larger than body text.
pub const T_DISPLAY: f32 = 64.0;
pub const CTRL_H: f32 = 28.0;
pub const COUNT_BOX: f32 = 128.0;
pub const ICON_SM: f32 = 16.0;
pub const ICON_LG: f32 = 24.0;

pub const TITLE_H: f32 = 34.0;
pub const TOOLBAR_H: f32 = 57.0;
pub const STATUS_H: f32 = 44.0;
pub const TRAY_H: f32 = 115.0;

fn strong(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("heading".into()))
}

fn thumbnail_bounds(texture: &egui::TextureHandle, area: egui::Rect) -> egui::Rect {
    let size = texture.size_vec2();
    let scale = (area.width() / size.x).min(area.height() / size.y);
    egui::Rect::from_center_size(area.center(), size * scale)
}

fn shadow(p: &egui::Painter, r: egui::Rect, radius: u8) {
    let shadow = egui::epaint::Shadow {
        offset: [0, 5], blur: 20, spread: 0,
        color: Color32::from_black_alpha(if lit() { 32 } else { 85 }),
    };
    p.add(shadow.as_shape(r, radius));
}

fn control(p: &egui::Painter, r: egui::Rect, resp: &egui::Response, active: bool) {
    let down = resp.is_pointer_button_down_on();
    if active || down || resp.hovered() || resp.has_focus() {
        let radius = (r.height() * 0.4).min(14.0);
        let fill = if active {
            accent().gamma_multiply(if lit() { 0.16 } else { 0.32 })
        } else if lit() {
            Color32::from_white_alpha(165)
        } else {
            Color32::from_white_alpha(28)
        };
        p.rect_filled(r, radius, fill);
        glass::bevel(p, r, radius, if down { 0.25 } else { 0.72 });
    }
    if resp.hovered() {
        p.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

fn sync_theme(ctx: &egui::Context, light: bool) {
    set_light(light);
    let key = egui::Id::unique("snapo-theme");
    if ctx.data(|d| d.get_temp::<bool>(key)) == Some(light) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(key, light));
    ctx.set_theme(if light { egui::Theme::Light } else { egui::Theme::Dark });
    let mut v = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = chrome();
    v.window_fill = popup();
    v.extreme_bg_color = surface_1();
    v.override_text_color = Some(text());
    v.widgets.inactive.weak_bg_fill = button();
    v.widgets.hovered.weak_bg_fill = button_hover();
    v.selection.bg_fill = tint();
    v.selection.stroke.color = select();
    v.hyperlink_color = select();
    ctx.set_visuals(v);
}

/// Open or close the capture layers even when the editor itself is not painted.
pub(crate) fn show_capture_layers(app: &mut crate::state::App, ctx: &egui::Context) {
    overlay::show_ctx(app, ctx);
}

pub fn show(app: &mut crate::state::App, ui: &mut egui::Ui) {
    use crate::state::ThemeMode;
    let light = match app.theme_mode {
        ThemeMode::Dark => false,
        ThemeMode::Light => true,
        ThemeMode::System => app.screenshot.is_none() && ui.ctx().system_theme() == Some(egui::Theme::Light),
    };
    sync_theme(ui.ctx(), light);
    app.screen = ui.max_rect();
    app.tick_live(ui.ctx());
    app.handle_keys(ui.ctx());
    shell::show(app, ui);
    // Same frame as the edit. A later frame may never come if the process is restarted.
    app.flush_marks();
}

pub fn fit_zoom(app: &crate::state::App) -> f32 {
    let avail_w = (app.screen.width() - if app.show_panel { app.panel_w } else { 0.0 } - 40.0).max(40.0);
    let avail_h = (app.screen.height() - TITLE_H - TOOLBAR_H - STATUS_H - TRAY_H - 40.0).max(40.0);
    (avail_w / app.image.width() as f32)
        .min(avail_h / app.image.height() as f32)
        .clamp(0.1, 4.0)
}

pub fn commit_crop(app: &mut crate::state::App) {
    canvas::commit_crop_like(app);
}
