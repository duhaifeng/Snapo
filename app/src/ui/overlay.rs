//! One always-on-top layer per display. The picture was taken before these
//! windows existed, then drawn here dimmed with the selection left clear.

use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2, ViewportId};

use crate::capture::screen::DisplayGrab;
use crate::model::{norm_rect, CaptureMode};
use crate::state::{App, Overlay, OverlayDone};

/// The capture layers were on screen in the last frame.
static SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The previous app was already put back after these capture layers opened.
static RESTORED_FRONT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    show_ctx(app, ui.ctx());
}

/// Draw the capture layers from `logic` as well: a background editor may never get `ui`.
pub fn show_ctx(app: &mut App, ctx: &egui::Context) {
    let open = app.overlay.open && app.screenshot.is_none();
    let shown = SHOWN.swap(open, std::sync::atomic::Ordering::Relaxed);
    if !open {
        // Closing is a command, and every command asks for another frame. Send it once.
        if !shown {
            return;
        }
        for index in 0..4 {
            ctx.send_viewport_cmd_to(
                ViewportId::from_hash_of(("snapo-overlay", index as u32)),
                egui::ViewportCommand::Close,
            );
        }
        RESTORED_FRONT.store(false, std::sync::atomic::Ordering::Relaxed);
        return;
    }
    let mut overlay = std::mem::take(&mut app.overlay);
    let ctx = ctx.clone();
    // A shot started from the background must not activate Snapo, or the
    // window that was in front loses focus as soon as the shortcut fires.
    let steal_focus = app.editor_was_front;
    if overlay.grabs.is_empty() {
        let builder = egui::ViewportBuilder::default()
            .with_title("Snapo capture")
            .with_inner_size([420.0, 120.0])
            .with_always_on_top()
            .with_decorations(false)
            .with_active(steal_focus);
        ctx.show_viewport_immediate(ViewportId::from_hash_of("snapo-overlay-error"), builder, |ui, _| {
            ui.painter().text(
                ui.max_rect().center(),
                Align2::CENTER_CENTER,
                if overlay.error.is_empty() { "Nothing was captured." } else { overlay.error.as_str() },
                FontId::proportional(14.0),
                Color32::WHITE,
            );
            // The editor waits off the screen behind this note, so a click dismisses it too.
            if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.pointer.any_click()) {
                overlay.open = false;
            }
        });
        app.overlay = overlay;
        return;
    }
    let count = overlay.grabs.len();
    for index in 0..count {
        let grab = overlay.grabs[index].clone();
        // Windows finds each layer by its title (win.rs cover_screens).
        let title = if cfg!(windows) { format!("Snapo capture {}", grab.index) } else { "Snapo capture".into() };
        let builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_position(grab.origin)
            .with_inner_size(grab.size_pts)
            .with_decorations(false)
            .with_always_on_top()
            // GNOME picks its own place for a new window and keeps it below the top bar.
            .with_fullscreen(cfg!(target_os = "linux"))
            .with_taskbar(false)
            // On Windows the shadow adds a border, and the layer would miss the screen edge.
            .with_has_shadow(!cfg!(windows))
            .with_resizable(false)
            .with_active(steal_focus && index == overlay.active);
        let id = ViewportId::from_hash_of(("snapo-overlay", grab.index));
        ctx.show_viewport_immediate(id, builder, |ui, _| {
            paint_display(ui, &mut overlay, index, &grab, steal_focus);
        });
        if overlay.result.is_some() {
            break;
        }
    }
    cover_screens();
    if !steal_focus && !RESTORED_FRONT.swap(true, std::sync::atomic::Ordering::Relaxed) {
        if let Some(pid) = app.previous_front_pid {
            // ui::activate_app_pid — opening the capture layers must not take the front app's focus.
            crate::ui::activate_app_pid(pid);
        }
    }
    app.overlay = overlay;
}

/// macOS keeps an ordinary window below the menu bar and shorter than the display,
/// so a strip at the top would stay undimmed and a window near the menu bar lost its
/// top border. Lift the capture layers above the menu bar and stretch each to its display.
#[cfg(target_os = "macos")]
fn cover_screens() {
    use objc2_app_kit::NSApplication;
    use objc2_foundation::MainThreadMarker;
    // Above the main menu (24), at the status window level.
    const ABOVE_MENU_BAR: isize = 25;
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    for window in NSApplication::sharedApplication(mtm).windows().iter() {
        // SAFETY: plain getters and setters on a window of this process, on the main thread.
        unsafe {
            if window.title().to_string() != "Snapo capture" {
                continue;
            }
            if window.level() != ABOVE_MENU_BAR {
                window.setLevel(ABOVE_MENU_BAR);
            }
            if let Some(screen) = window.screen() {
                let (want, have) = (screen.frame(), window.frame());
                if want.origin.x != have.origin.x
                    || want.origin.y != have.origin.y
                    || want.size.width != have.size.width
                    || want.size.height != have.size.height
                {
                    window.setFrame_display(want, true);
                }
            }
            // Show the layer without making Snapo the active app.
            window.orderFrontRegardless();
        }
    }
}

#[cfg(windows)]
use crate::win::cover_screens;

#[cfg(not(any(target_os = "macos", windows)))]
fn cover_screens() {}

fn paint_display(ui: &mut egui::Ui, overlay: &mut Overlay, index: usize, grab: &DisplayGrab, steal_focus: bool) {
    ui.ctx().request_repaint();
    // Checked before a drag can commit, and on every display, not only the active one.
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        overlay.open = false;
        overlay.result = None;
        overlay.drag_from = None;
        overlay.moving = false;
        overlay.resize = None;
        return;
    }
    if steal_focus && overlay.active == index {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    let screen = ui.max_rect();
    // The system may push the window below the menu bar. The picture is still
    // the whole display, so shift it until the pixels sit on the same screen point.
    let actual = ui.input(|i| i.viewport().outer_rect).map(|r| r.min).unwrap_or(Pos2::new(grab.origin[0], grab.origin[1]));
    let ox = actual.x - grab.origin[0];
    let oy = actual.y - grab.origin[1];
    ensure_tex(ui, overlay, index, grab);
    if let Some(Some(tex)) = overlay.texs.get(index) {
        let img_rect = Rect::from_min_size(Pos2::new(-ox, -oy), Vec2::new(grab.size_pts[0], grab.size_pts[1]));
        ui.painter().image(tex.id(), img_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
    let sx = grab.image.width() as f32 / grab.size_pts[0].max(1.0);
    let sy = grab.image.height() as f32 / grab.size_pts[1].max(1.0);
    let to_px = move |p: Pos2| [(p.x + ox) * sx, (p.y + oy) * sy];
    let to_pt = move |p: [f32; 2]| Pos2::new(p[0] / sx - ox, p[1] / sy - oy);
    let response = ui.interact(screen, Id::unique(("overlay-canvas", grab.index)), Sense::click_and_drag());
    let pointer = response.interact_pointer_pos().or(ui.input(|i| i.pointer.hover_pos()));
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    let here = pointer.filter(|p| screen.contains(*p)).is_some();
    if here {
        overlay.active = index;
    }
    if overlay.active == index {
        if let Some(pos) = pointer {
            let ip = to_px(pos);
            if overlay.pick_window && !response.dragged() && overlay.drag_from.is_none() {
                // Windows are listed front to back in global points. The first one
                // under the pointer wins, clipped to this display, as image pixels.
                let (gx, gy) = (grab.origin[0] + pos.x + ox, grab.origin[1] + pos.y + oy);
                overlay.hover_window = overlay
                    .windows
                    .iter()
                    .find(|(r, _)| gx >= r[0] && gy >= r[1] && gx <= r[0] + r[2] && gy <= r[1] + r[3])
                    .map(|(r, _)| {
                        let (x0, y0) = ((r[0] - grab.origin[0]).max(0.0), (r[1] - grab.origin[1]).max(0.0));
                        let x1 = (r[0] + r[2] - grab.origin[0]).min(grab.size_pts[0]);
                        let y1 = (r[1] + r[3] - grab.origin[1]).min(grab.size_pts[1]);
                        [x0 * sx, y0 * sy, (x1 - x0) * sx, (y1 - y0) * sy]
                    });
                // The outlined window is the selection until the click takes it.
                overlay.selection = overlay.hover_window;
            }
            if response.drag_started() {
                // Region mode outlines the window under the pointer, so a press near its
                // corner starts a new region instead of resizing or moving that window.
                overlay.hover_window = None;
                if space && !overlay.pick_window {
                    overlay.moving = true;
                    overlay.move_last = Some(ip);
                    overlay.resize = None;
                } else if let Some(handle) = overlay.selection.filter(|_| !overlay.pick_window).and_then(|sel| corner_hit(&to_pt, sel, pos)) {
                    overlay.resize = Some(handle);
                    overlay.drag_from = Some(opposite(overlay.selection.unwrap_or(sel_zero()), handle));
                    overlay.moving = false;
                } else {
                    let origin = ui.input(|i| i.pointer.press_origin()).map(to_px).unwrap_or(ip);
                    overlay.resize = None;
                    overlay.moving = false;
                    overlay.drag_from = Some(origin);
                    overlay.selection = Some([origin[0], origin[1], 1.0, 1.0]);
                }
            }
            if response.dragged() {
                if overlay.moving {
                    if let (Some(sel), Some(last)) = (overlay.selection.as_mut(), overlay.move_last) {
                        sel[0] += ip[0] - last[0];
                        sel[1] += ip[1] - last[1];
                    }
                    overlay.move_last = Some(ip);
                } else if let Some(origin) = overlay.drag_from {
                    overlay.selection = Some(norm_rect(origin, ip));
                }
            }
            if response.drag_stopped() {
                // The last motion can arrive on the release frame. Fold it in
                // before deciding, so a fast drag is the rectangle the user drew.
                if !overlay.moving {
                    if let Some(origin) = overlay.drag_from {
                        overlay.selection = Some(norm_rect(origin, ip));
                    }
                }
                let commit = release_opens_editor(overlay.mode, overlay.selection);
                overlay.moving = false;
                overlay.resize = None;
                overlay.drag_from = None;
                if commit {
                    accept(overlay, grab);
                    return;
                }
            }
            if response.clicked() {
                if let Some(win) = overlay.hover_window.filter(|_| overlay.pick_window) {
                    overlay.selection = Some(win);
                    accept(overlay, grab);
                    return;
                }
            }
            if response.double_clicked() && overlay.selection.is_some() {
                accept(overlay, grab);
            }
        }
        nudge(ui, overlay);
        if ui.input(|i| i.pointer.secondary_clicked()) {
            overlay.open = false;
            overlay.result = None;
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            accept(overlay, grab);
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::G)) {
            overlay.guides = !overlay.guides;
        }
        if ui.input(|i| i.key_pressed(egui::Key::M)) {
            overlay.loupe_on = !overlay.loupe_on;
        }
        if ui.input(|i| i.key_pressed(egui::Key::H)) {
            overlay.hints = !overlay.hints;
        }
    }
    if let Some(sel) = overlay.selection.filter(|_| overlay.active == index) {
        let hole = Rect::from_min_size(to_pt([sel[0], sel[1]]), Vec2::new(sel[2] / sx, sel[3] / sy));
        shade_outside(ui, screen, hole);
        // Window outline and region frame: the same deep yellow as the crosshair, as
        // flowing dashes. Drawn just inside the rectangle, so a full-screen window
        // is still outlined at the screen edge.
        let flow = ui.input(|i| i.time) as f32 * 40.0;
        dashed_rect(ui.painter(), hole.shrink(1.25), Stroke::new(2.5, CROSSHAIR), flow);
        if !(overlay.pick_window && overlay.hover_window == Some(sel)) {
            for corner in corners(sel) {
                let hr = Rect::from_center_size(to_pt(corner), Vec2::splat(8.0));
                ui.painter().rect_filled(hr, 1.0, Color32::WHITE);
            }
        }
        ui.painter().text(
            hole.left_top() + Vec2::new(6.0, -18.0),
            Align2::LEFT_BOTTOM,
            format!("{} × {}", sel[2].round() as i32, sel[3].round() as i32),
            FontId::proportional(13.0),
            Color32::WHITE,
        );
    } else if overlay.active == index {
        ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(80));
    } else {
        ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(110));
    }
    if let Some(pos) = pointer.filter(|p| screen.contains(*p)) {
        if overlay.guides {
            crosshair(ui, pos, to_px(pos), overlay, grab);
        }
    }
    if overlay.hints && overlay.active == index {
        hint_card(ui, screen);
    }
}

/// Orange from the capture crosshair, also used for the window outline and the region frame.
const CROSSHAIR: Color32 = Color32::from_rgb(184, 112, 42);

/// A dashed rectangle whose dashes travel along its edge. `flow` is the distance they have moved.
fn dashed_rect(painter: &egui::Painter, rect: Rect, stroke: Stroke, flow: f32) {
    let dash = 8.0;
    let period = dash + 5.0;
    let corners = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    let mut walked = 0.0;
    for i in 0..4 {
        let a = corners[i];
        let delta = corners[(i + 1) % 4] - a;
        let len = delta.length();
        if len < 1.0 {
            continue;
        }
        let step = delta / len;
        // The pattern runs on around the corners instead of restarting on each edge.
        let mut dist = -(walked - flow).rem_euclid(period);
        while dist < len {
            let (from, to) = (dist.max(0.0), (dist + dash).min(len));
            if to > from {
                painter.line_segment([a + step * from, a + step * to], stroke);
            }
            dist += period;
        }
        walked += len;
    }
}

fn hint_card(ui: &egui::Ui, screen: Rect) {
    let card = Rect::from_min_size(screen.left_bottom() + Vec2::new(16.0, -132.0), Vec2::new(280.0, 116.0));
    let p = ui.painter();
    p.rect_filled(card, 8.0, Color32::from_black_alpha(180));
    let lines = [
        "Esc  cancel",
        "G  size guides",
        "M  magnifier",
        "Space  move the selection",
        "H  hide these hints",
    ];
    for (i, line) in lines.iter().enumerate() {
        p.text(
            card.left_top() + Vec2::new(12.0, 14.0 + i as f32 * 20.0),
            Align2::LEFT_CENTER,
            *line,
            FontId::new(12.0, egui::FontFamily::Proportional),
            Color32::WHITE,
        );
    }
}

fn sel_zero() -> [f32; 4] {
    [0.0, 0.0, 1.0, 1.0]
}

/// Releasing a region large enough starts the take: the editor for a still,
/// the record bar for video, the scroll take for a panorama.
fn release_opens_editor(mode: CaptureMode, selection: Option<[f32; 4]>) -> bool {
    selection.is_some_and(|sel| sel[2] >= 4.0 && sel[3] >= 4.0) && matches!(mode, CaptureMode::Image | CaptureMode::Video | CaptureMode::Scroll)
}

fn ensure_tex(ui: &egui::Ui, overlay: &mut Overlay, index: usize, grab: &DisplayGrab) {
    if overlay.texs.len() <= index {
        overlay.texs.resize_with(index + 1, || None);
    }
    if overlay.texs[index].is_some() {
        return;
    }
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [grab.image.width() as usize, grab.image.height() as usize],
        grab.image.as_raw(),
    );
    overlay.texs[index] = Some(ui.ctx().load_texture(
        format!("overlay-{index}"),
        color,
        egui::TextureOptions::NEAREST,
    ));
}

fn accept(overlay: &mut Overlay, grab: &DisplayGrab) {
    let region = overlay.selection.unwrap_or([0.0, 0.0, grab.image.width() as f32, grab.image.height() as f32]);
    let cropped = crate::tools::crop(&grab.image, region);
    overlay.shot_scale = (grab.image.width() as f32 / grab.size_pts[0].max(1.0)).round().max(1.0) as u32;
    overlay.result = Some(match overlay.mode {
        CaptureMode::Video => OverlayDone::Video(region, overlay.selection.is_none()),
        CaptureMode::Scroll => OverlayDone::Scroll(region, cropped),
        _ => OverlayDone::Image(cropped),
    });
    overlay.open = false;
}

fn nudge(ui: &egui::Ui, overlay: &mut Overlay) {
    let step = if ui.input(|i| i.modifiers.shift) { 10.0 } else { 1.0 };
    let (l, r, u, d) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowLeft),
            i.key_pressed(egui::Key::ArrowRight),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
        )
    });
    if let Some(sel) = overlay.selection.as_mut() {
        if l { sel[0] -= step; }
        if r { sel[0] += step; }
        if u { sel[1] -= step; }
        if d { sel[1] += step; }
    }
}

fn corners(sel: [f32; 4]) -> [[f32; 2]; 4] {
    [
        [sel[0], sel[1]],
        [sel[0] + sel[2], sel[1]],
        [sel[0] + sel[2], sel[1] + sel[3]],
        [sel[0], sel[1] + sel[3]],
    ]
}

fn corner_hit(to_pt: &impl Fn([f32; 2]) -> Pos2, sel: [f32; 4], pos: Pos2) -> Option<u8> {
    corners(sel).iter().position(|p| to_pt(*p).distance(pos) < 12.0).map(|i| i as u8)
}

fn opposite(sel: [f32; 4], handle: u8) -> [f32; 2] {
    match handle {
        0 => [sel[0] + sel[2], sel[1] + sel[3]],
        1 => [sel[0], sel[1] + sel[3]],
        2 => [sel[0], sel[1]],
        _ => [sel[0] + sel[2], sel[1]],
    }
}

fn shade_outside(ui: &egui::Ui, outer: Rect, hole: Rect) {
    let shade = Color32::from_black_alpha(130);
    let p = ui.painter();
    if hole.min.y > outer.min.y {
        p.rect_filled(Rect::from_min_max(outer.min, Pos2::new(outer.max.x, hole.min.y)), 0.0, shade);
    }
    if hole.max.y < outer.max.y {
        p.rect_filled(Rect::from_min_max(Pos2::new(outer.min.x, hole.max.y), outer.max), 0.0, shade);
    }
    p.rect_filled(Rect::from_min_max(Pos2::new(outer.min.x, hole.min.y), Pos2::new(hole.min.x, hole.max.y)), 0.0, shade);
    p.rect_filled(Rect::from_min_max(Pos2::new(hole.max.x, hole.min.y), Pos2::new(outer.max.x, hole.max.y)), 0.0, shade);
}

/// Thin orange lines through the pointer, a hint on the left, and a round magnifier below.
/// `ip` is the same point in the pixels of `grab`.
fn crosshair(ui: &egui::Ui, pos: Pos2, ip: [f32; 2], overlay: &Overlay, grab: &DisplayGrab) {
    let screen = ui.max_rect();
    let p = ui.painter();
    let line = Stroke::new(1.5, CROSSHAIR);
    p.line_segment([Pos2::new(screen.left(), pos.y), Pos2::new(screen.right(), pos.y)], line);
    p.line_segment([Pos2::new(pos.x, screen.top()), Pos2::new(pos.x, screen.bottom())], line);
    // 8mm out from the center, each arm carries a 15mm bar. One point is 1/72 inch.
    let gap = 8.0 / 25.4 * 72.0;
    let bar = 15.0 / 25.4 * 72.0;
    let thick = Stroke::new(4.0, CROSSHAIR);
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let from = pos + Vec2::new(dx * gap, dy * gap);
        let to = pos + Vec2::new(dx * (gap + bar), dy * (gap + bar));
        p.line_segment([from, to], thick);
    }
    if overlay.selection.is_none() {
        let galley = p.layout_no_wrap("Click, hold, and drag to select region".to_string(), FontId::proportional(13.0), Color32::WHITE);
        let mut pill = Rect::from_center_size(
            Pos2::new(pos.x - galley.size().x * 0.5 - 36.0, pos.y),
            Vec2::new(galley.size().x + 22.0, 28.0),
        );
        if pill.left() < screen.left() + 8.0 {
            pill = pill.translate(Vec2::new(pos.x + 28.0 - pill.left(), 0.0));
        }
        p.rect_filled(pill, 8.0, Color32::from_rgb(28, 28, 30));
        p.galley(pill.center() - galley.size() * 0.5, galley, Color32::WHITE);
    }
    if overlay.loupe_on {
        let size = match overlay.selection {
            Some(sel) => format!("{} x {}", sel[2].round() as i32, sel[3].round() as i32),
            None => format!("{} x {}", grab.size_pts[0].round() as i32, grab.size_pts[1].round() as i32),
        };
        round_loupe(ui, pos, ip, size, &grab.image);
    }
}

/// A circle of the pixels under the pointer, with the capture size underneath.
/// It sits in one quadrant of the cross so the screen-long lines never run through it.
fn round_loupe(ui: &egui::Ui, pos: Pos2, ip: [f32; 2], size: String, image: &image::RgbaImage) {
    let (p, screen) = (ui.painter(), ui.max_rect());
    let radius = 46.0;
    let galley = p.layout_no_wrap(size, FontId::proportional(12.0), Color32::WHITE);
    let label_w = galley.size().x + 18.0;
    // Right and below when the pointer is in the top-left of the screen, and the opposite
    // way as it crosses the middle, so the circle stays on screen and off both axes.
    let sx = if pos.x < screen.center().x { 1.0 } else { -1.0 };
    let sy = if pos.y < screen.center().y { 1.0 } else { -1.0 };
    let clear_x = label_w.max(radius * 2.0) * 0.5 + 12.0;
    let clear_y = if sy > 0.0 { radius + 12.0 } else { radius + 24.0 };
    let center = Pos2::new(pos.x + sx * clear_x, pos.y + sy * clear_y);
    let cells = 11i32;
    let cell = radius * 2.0 / cells as f32;
    let origin = center - Vec2::splat(radius);
    let x0 = ip[0] as i32 - cells / 2;
    let y0 = ip[1] as i32 - cells / 2;
    for row in 0..cells {
        for col in 0..cells {
            let at = origin + Vec2::new((col as f32 + 0.5) * cell, (row as f32 + 0.5) * cell);
            if at.distance(center) > radius - 1.0 {
                continue;
            }
            let x = x0 + col;
            let y = y0 + row;
            let color = if x >= 0 && y >= 0 && (x as u32) < image.width() && (y as u32) < image.height() {
                let px = image.get_pixel(x as u32, y as u32).0;
                Color32::from_rgb(px[0], px[1], px[2])
            } else {
                Color32::from_rgb(40, 40, 40)
            };
            p.rect_filled(Rect::from_center_size(at, Vec2::splat(cell + 0.6)), 0.0, color);
        }
    }
    let hair = Stroke::new(1.0, CROSSHAIR);
    p.line_segment([Pos2::new(center.x - radius, center.y), Pos2::new(center.x + radius, center.y)], hair);
    p.line_segment([Pos2::new(center.x, center.y - radius), Pos2::new(center.x, center.y + radius)], hair);
    p.circle_stroke(center, radius, Stroke::new(3.0, Color32::from_rgb(20, 20, 20)));
    let label = Rect::from_center_size(Pos2::new(center.x, center.y + radius - 2.0), Vec2::new(label_w, 22.0));
    p.rect_filled(label, 6.0, Color32::from_rgb(20, 20, 20));
    p.galley(label.center() - galley.size() * 0.5, galley, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::release_opens_editor;
    use crate::model::CaptureMode;

    #[test]
    fn releasing_a_region_opens_the_editor() {
        assert!(release_opens_editor(CaptureMode::Image, Some([10.0, 20.0, 120.0, 80.0])));
        assert!(!release_opens_editor(CaptureMode::Image, Some([0.0, 0.0, 2.0, 80.0])), "a click is not a region");
        assert!(!release_opens_editor(CaptureMode::Image, None));
        assert!(release_opens_editor(CaptureMode::Video, Some([0.0, 0.0, 200.0, 100.0])), "letting go starts the recording");
        assert!(release_opens_editor(CaptureMode::Scroll, Some([0.0, 0.0, 200.0, 100.0])), "letting go starts the panorama");
    }
}
