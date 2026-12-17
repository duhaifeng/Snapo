//! Title bar, toolbar, side panel, status and the recent tray.

use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2};

use crate::model::*;
use crate::state::{App, Popup};
use crate::ui::{self, canvas, icons};

fn ax_button(resp: &egui::Response, label: &str) {
    let label = label.to_string();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
}

fn ax_label(resp: &egui::Response, label: &str) {
    let label = label.to_string();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label.clone()));
}

fn ax_check(resp: &egui::Response, label: &str, on: bool) {
    let label = label.to_string();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label.clone()));
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    // Where the editor cannot leave the screen (Wayland), it draws nothing and
    // lets clicks through while a still is taken, so it is not in the picture.
    let ghost = !ui::windows_can_move()
        && app.screenshot.is_none()
        && ((app.arm_capture && app.editor_hidden) || (app.overlay.open && !app.overlay.grabs.is_empty()));
    static GHOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if GHOST.swap(ghost, std::sync::atomic::Ordering::Relaxed) != ghost {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::MousePassthrough(ghost));
    }
    if ghost {
        crate::ui::overlay::show(app, ui);
        return;
    }
    let screen = ui.max_rect();
    let maximized = ui.input(|i| i.viewport().maximized).unwrap_or(app.maximized);
    let fullscreen = ui.input(|i| i.viewport().fullscreen).unwrap_or(false);
    ui::set_rounded(!maximized && !fullscreen);
    let painter = ui.painter();
    painter.rect_filled(screen, ui::window_corners(true, true), ui::chrome());

    let title = Rect::from_min_size(screen.min, Vec2::new(screen.width(), ui::TITLE_H));
    let toolbar = Rect::from_min_size(title.left_bottom(), Vec2::new(screen.width(), ui::TOOLBAR_H));
    let divider = Rect::from_min_size(toolbar.left_bottom(), Vec2::new(screen.width(), 1.0));
    let bottom = ui::STATUS_H + ui::TRAY_H;
    let body = Rect::from_min_max(divider.left_bottom(), Pos2::new(screen.right(), screen.bottom() - bottom));
    let status = Rect::from_min_max(
        Pos2::new(screen.left(), screen.bottom() - bottom),
        Pos2::new(screen.right(), screen.bottom() - ui::TRAY_H),
    );
    let tray = Rect::from_min_max(status.left_bottom(), screen.right_bottom());

    painter.rect_filled(divider, 0.0, ui::line());

    draw_title(app, ui, title);
    draw_toolbar(app, ui, toolbar);

    let panel_w = if app.show_panel && app.tab == Tab::Editor {
        app.panel_w
    } else {
        0.0
    };
    let panel = Rect::from_min_max(Pos2::new(body.right() - panel_w, body.top()), body.right_bottom());
    let canvas_rect = Rect::from_min_max(body.left_top(), Pos2::new(panel.left(), body.bottom()));

    match app.tab {
        Tab::Editor => {
            if app.movie.is_some() {
                crate::ui::video_view::show(app, ui, canvas_rect);
            } else {
                canvas::show(app, ui, canvas_rect);
            }
            if panel_w > 0.0 {
                draw_panel(app, ui, panel);
            }
            draw_status(app, ui, status);
            draw_tray(app, ui, tray);
        }
        Tab::Library => {
            crate::ui::library_view::show(app, ui, Rect::from_min_max(body.left_top(), screen.right_bottom()));
        }
    }

    if !app.message.is_empty() && app.screenshot.is_none() {
        let p = ui.painter();
        let message = p.layout(app.message.clone(), FontId::proportional(13.0), ui::text(), body.width() - 80.0);
        let size = message.size() + Vec2::new(32.0, 16.0);
        let bar = Rect::from_center_size(body.center_top() + Vec2::new(0.0, 14.0 + size.y * 0.5), size);
        paint_menu_bg(ui, bar);
        p.galley(bar.min + Vec2::new(16.0, 8.0), message, ui::text());
        if app.message.starts_with("Deleted") && ui.interact(bar, Id::unique("toast-undo"), Sense::click()).clicked() {
            app.undo_delete();
        }
        if app.message.contains("Show in Library") && ui.interact(bar, Id::unique("toast-library"), Sense::click()).clicked() {
            app.tab = crate::model::Tab::Library;
            app.message.clear();
        }
    }

    draw_popups(app, ui);
    crate::ui::capture_panel::show(app, ui);
    crate::ui::overlay::show(app, ui);
    crate::ui::video_chrome::show(app, ui);
    scroll_bar(app, ui, screen);
    window_frame(ui, screen, maximized || fullscreen);

    if app.opened_popup {
        app.opened_popup = false;
    } else if ui.input(|i| i.pointer.any_click()) {
        if let (Some(popup), Some(pos)) = (app.popup_rect, ui.input(|i| i.pointer.interact_pos())) {
            let anchor = app.anchor.unwrap_or(Rect::NOTHING);
            if !popup.contains(pos) && !anchor.contains(pos) {
                app.popup = Popup::None;
                app.popup_rect = None;
            }
        }
    }
    // Capture is a separate viewport: a click on this window means "elsewhere".
    if app.capture_just_opened {
        app.capture_just_opened = false;
    } else if app.capture_open && ui.input(|i| i.pointer.any_click()) {
        app.capture_open = false;
        app.cap_menu = 0;
    }
}

fn draw_title(app: &mut App, ui: &mut egui::Ui, title: Rect) {
    let p = ui.painter();
    p.rect_filled(title, ui::window_corners(true, false), ui::chrome());
    // macOS keeps its buttons on the left; GNOME and Windows put them on the right.
    let mac = cfg!(target_os = "macos");
    let mut left = title.left() + 12.0;
    if mac {
        for (i, color) in [
            Color32::from_rgb(255, 95, 87),
            Color32::from_rgb(254, 188, 46),
            Color32::from_rgb(40, 200, 64),
        ]
        .into_iter()
        .enumerate()
        {
            let c = Pos2::new(title.left() + 20.0 + i as f32 * 20.0, title.center().y);
            let r = Rect::from_center_size(c, Vec2::splat(12.0));
            p.circle_filled(c, 6.0, color);
            let resp = ui.interact(r, Id::unique(("traffic", i)), Sense::click());
            if resp.clicked() {
                window_action(app, ui, i);
            }
        }
        left = title.left() + 78.0;
    }

    let mark = Rect::from_min_size(Pos2::new(left + 4.0, title.center().y - 9.0), Vec2::splat(18.0));
    crate::brand::paint(&p, mark, Color32::WHITE);
    p.text(
        Pos2::new(mark.right() + 7.0, title.center().y),
        Align2::LEFT_CENTER,
        crate::brand::NAME,
        ui::strong(13.0),
        ui::text_strong(),
    );

    let name = if canvas::is_start(app) { "Untitled" } else { &app.doc_name };
    p.with_clip_rect(title.shrink2(Vec2::new(190.0, 0.0)))
        .text(title.center(), Align2::CENTER_CENTER, name, FontId::proportional(12.0), ui::label());

    let mut right = title.right() - 6.0;
    if !mac {
        // Close, maximize, minimize, from the right edge inward.
        for i in 0..3 {
            let c = Pos2::new(right - 12.0, title.center().y);
            let hit_r = Rect::from_center_size(c, Vec2::new(24.0, 22.0));
            let resp = ui.interact(hit_r, Id::unique(("winbtn", i)), Sense::click());
            let close = i == 0;
            if resp.hovered() {
                let fill = if close { ui::record() } else { ui::surface_4() };
                p.circle_filled(c, 10.0, fill);
            }
            let color = if resp.hovered() && close { Color32::WHITE } else { ui::text_body() };
            let s = Stroke::new(1.3, color);
            match i {
                0 => {
                    p.line_segment([c + Vec2::new(-4.0, -4.0), c + Vec2::new(4.0, 4.0)], s);
                    p.line_segment([c + Vec2::new(4.0, -4.0), c + Vec2::new(-4.0, 4.0)], s);
                }
                1 => {
                    p.rect_stroke(Rect::from_center_size(c, Vec2::splat(8.0)), 1.5, s, egui::StrokeKind::Middle);
                }
                _ => {
                    p.line_segment([c + Vec2::new(-4.0, 0.5), c + Vec2::new(4.0, 0.5)], s);
                }
            }
            ax_button(&resp, ["Close", "Maximize", "Minimize"][i]);
            if resp.clicked() {
                window_action(app, ui, [0, 2, 1][i]);
            }
            right -= 26.0;
        }
        right -= 4.0;
    }

    let help = Rect::from_center_size(Pos2::new(right - 12.0, title.center().y), Vec2::splat(16.0));
    icons::help(&p, help, ui::text_muted());
    let resp = ui.interact(help.expand(4.0), Id::unique("help"), Sense::click());
    ax_button(&resp, "Help");
    resp.clone().on_hover_text("Shortcuts");
    if resp.clicked() {
        app.open_popup(Popup::Help, help);
    }
    let theme = Rect::from_center_size(help.center() - Vec2::new(30.0, 0.0), Vec2::splat(26.0));
    let hit = ui.interact(theme, Id::unique("appearance"), Sense::click());
    ax_button(&hit, "Appearance");
    ui::control(p, theme, &hit, app.popup == Popup::Theme);
    icons::gear(p, theme.shrink(4.0), ui::label());
    if hit.clicked() {
        app.open_popup(Popup::Theme, theme);
    }
    hit.on_hover_text(format!("Appearance · {}", app.theme_name));
    let drag = Rect::from_min_max(Pos2::new(left, title.top()), Pos2::new(theme.left() - 4.0, title.bottom()));
    let drag_resp = ui.interact(drag, Id::unique("title-drag"), Sense::click_and_drag());
    ax_label(&drag_resp, &app.doc_name);
    if drag_resp.drag_started() {
        ui::begin_window_grab(ui.ctx(), egui::ViewportCommand::StartDrag);
    }
    if drag_resp.double_clicked() {
        window_action(app, ui, 2);
    }
}

/// 0 closes, 1 minimizes, 2 toggles maximize.
fn window_action(app: &mut App, ui: &egui::Ui, which: usize) {
    match which {
        0 => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
        1 => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
        _ => {
            // The desktop can maximize the window too (Super+Up), so ask it, not our flag.
            let now = ui.input(|i| i.viewport().maximized).unwrap_or(app.maximized);
            app.maximized = !now;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(app.maximized));
        }
    }
}

/// The outline drawn over everything, and the edges that resize the window.
/// The window has no system frame, so without these it could not be resized.
fn window_frame(ui: &mut egui::Ui, screen: Rect, square: bool) {
    let r = if square { 0.0 } else { ui::WINDOW_R };
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("window-frame")));
    painter.rect_stroke(screen, r, Stroke::new(1.0, ui::frame_outer()), egui::StrokeKind::Inside);
    painter.rect_stroke(screen.shrink(1.0), (r - 1.0).max(0.0), Stroke::new(1.0, ui::frame_inner()), egui::StrokeKind::Inside);
    if square {
        return;
    }
    use egui::viewport::ResizeDirection as D;
    let e = 5.0;
    let k = 14.0;
    let (l, t, rr, b) = (screen.left(), screen.top(), screen.right(), screen.bottom());
    let zones = [
        (Rect::from_min_max(Pos2::new(l, t), Pos2::new(l + k, t + k)), D::NorthWest, egui::CursorIcon::ResizeNorthWest),
        (Rect::from_min_max(Pos2::new(rr - k, t), Pos2::new(rr, t + k)), D::NorthEast, egui::CursorIcon::ResizeNorthEast),
        (Rect::from_min_max(Pos2::new(l, b - k), Pos2::new(l + k, b)), D::SouthWest, egui::CursorIcon::ResizeSouthWest),
        (Rect::from_min_max(Pos2::new(rr - k, b - k), Pos2::new(rr, b)), D::SouthEast, egui::CursorIcon::ResizeSouthEast),
        (Rect::from_min_max(Pos2::new(l + k, t), Pos2::new(rr - k, t + e)), D::North, egui::CursorIcon::ResizeNorth),
        (Rect::from_min_max(Pos2::new(l + k, b - e), Pos2::new(rr - k, b)), D::South, egui::CursorIcon::ResizeSouth),
        (Rect::from_min_max(Pos2::new(l, t + k), Pos2::new(l + e, b - k)), D::West, egui::CursorIcon::ResizeWest),
        (Rect::from_min_max(Pos2::new(rr - e, t + k), Pos2::new(rr, b - k)), D::East, egui::CursorIcon::ResizeEast),
    ];
    for (i, (zone, dir, cursor)) in zones.into_iter().enumerate() {
        let resp = ui.interact(zone, Id::unique(("window-resize", i)), Sense::drag());
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(cursor);
        }
        if resp.drag_started() {
            ui::begin_window_grab(ui.ctx(), egui::ViewportCommand::BeginResize(dir));
        }
    }
}

include!("shell/toolbar.rs");
include!("shell/panel.rs");
include!("shell/popups.rs");
