// The settings dialog: Shortcuts, Appearance and About. Included by shell.rs.

use crate::i18n::{t as tr, Key as Txt};
use egui::{pos2, vec2};

const SETTINGS_W: f32 = 600.0;
const SETTINGS_H: f32 = 580.0;
const ROW_H: f32 = 42.0;

/// Fill for the inset cards. A touch darker than the dialog in dark mode.
fn card_fill() -> Color32 {
    if ui::lit() { ui::surface_2() } else { ui::surface_1() }
}

fn card(p: &egui::Painter, r: Rect, radius: f32) {
    p.rect_filled(r, radius, card_fill());
    p.rect_stroke(r, radius, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
}

fn settings_panel(app: &mut App, ui: &mut egui::Ui) {
    // The click that opened the dialog must not also count as a click outside it.
    let latch = std::mem::take(&mut app.settings_latch);
    let screen = ui.max_rect();
    let p = ui.painter().clone();
    p.rect_filled(screen, ui::window_corners(true, true), Color32::from_black_alpha(if ui::lit() { 70 } else { 120 }));
    let size = vec2(SETTINGS_W.min(screen.width() - 48.0), SETTINGS_H.min(screen.height() - 48.0));
    let rect = Rect::from_center_size(screen.center(), size);
    let dim = ui.interact(screen, Id::unique("settings-dim"), Sense::click());
    let _sink = ui.interact(rect, Id::unique("settings-sink"), Sense::click());
    if !latch && dim.clicked() {
        app.settings_open = false;
        app.shortcut_edit = None;
        return;
    }

    ui::shadow(&p, rect, 16);
    p.rect_filled(rect, 16.0, ui::popup());
    p.rect_stroke(rect, 16.0, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);

    // Header: icon tile, title, version line, close button.
    let tile = Rect::from_min_size(rect.min + vec2(24.0, 20.0), Vec2::splat(40.0));
    p.rect_filled(tile, 12.0, ui::accent());
    icons::paint(&p, tile.shrink(10.0), icons::Icon::GearSix, ui::on_accent());
    p.text(
        pos2(tile.right() + 14.0, tile.center().y - 9.0),
        Align2::LEFT_CENTER,
        tr(Txt::Settings),
        ui::strong(18.0),
        ui::text_strong(),
    );
    p.text(
        pos2(tile.right() + 14.0, tile.center().y + 12.0),
        Align2::LEFT_CENTER,
        format!("{} {}", crate::brand::NAME, crate::brand::VERSION),
        FontId::proportional(12.0),
        ui::muted(),
    );
    let close = Rect::from_min_size(pos2(rect.right() - 24.0 - 30.0, rect.top() + 25.0), Vec2::splat(30.0));
    let close_hit = ui.interact(close, Id::unique("settings-close"), Sense::click());
    ui::control(&p, close, &close_hit, false);
    icons::paint(&p, close.shrink(7.0), icons::Icon::Close, ui::label());
    if close_hit.clicked() {
        app.settings_open = false;
        app.shortcut_edit = None;
        return;
    }

    // Segmented tabs.
    let tabs = [
        (SettingsTab::Shortcuts, icons::Icon::Command, Txt::Shortcuts),
        (SettingsTab::Appearance, icons::Icon::Sliders, Txt::Appearance),
        (SettingsTab::About, icons::Icon::Help, Txt::AboutTab),
    ];
    let seg = Rect::from_center_size(pos2(rect.center().x, rect.top() + 100.0), vec2(352.0, 38.0));
    card(&p, seg, 12.0);
    for (i, (tab, icon, key)) in tabs.into_iter().enumerate() {
        let cell = Rect::from_min_size(seg.min + vec2(4.0 + i as f32 * 114.0, 4.0), vec2(112.0, 30.0));
        let hit = ui.interact(cell, Id::unique(("settings-tab", i)), Sense::click());
        let on = app.settings_tab == tab;
        if on {
            p.rect_filled(cell, 9.0, if ui::lit() { ui::popup() } else { ui::surface_3() });
            p.rect_stroke(cell, 9.0, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
        } else if hit.hovered() {
            p.rect_filled(cell, 9.0, ui::surface_3().gamma_multiply(0.5));
        }
        if hit.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let color = if on { ui::select() } else { ui::label() };
        let text_color = if on { ui::text_strong() } else { ui::label() };
        let galley = p.layout_no_wrap(tr(key).to_string(), FontId::proportional(13.0), text_color);
        let total = 16.0 + 6.0 + galley.size().x;
        let x = cell.center().x - total * 0.5;
        icons::paint(&p, Rect::from_center_size(pos2(x + 8.0, cell.center().y), Vec2::splat(16.0)), icon, color);
        p.galley(pos2(x + 22.0, cell.center().y - galley.size().y * 0.5), galley, text_color);
        if hit.clicked() {
            app.settings_tab = tab;
            app.shortcut_edit = None;
        }
    }

    let body = Rect::from_min_max(rect.min + vec2(24.0, 134.0), rect.max - vec2(24.0, 12.0));
    egui::Area::new(Id::unique("settings-body"))
        .order(egui::Order::Foreground)
        .movable(false)
        .fixed_pos(body.min)
        .show(ui.ctx(), |ui| {
            ui.set_width(body.width());
            ui.set_height(body.height());
            ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            egui::ScrollArea::vertical()
                .id_salt(("settings-scroll", app.settings_tab))
                .max_height(body.height())
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(body.width() - 10.0);
                    match app.settings_tab {
                        SettingsTab::Shortcuts => shortcuts_tab(app, ui),
                        SettingsTab::Appearance => appearance_tab(app, ui),
                        SettingsTab::About => about_tab(ui),
                    }
                });
            // Fade the bottom edge so a row is never cut off hard.
            let fade = Rect::from_min_max(pos2(rect.left() + 1.0, body.bottom() - 26.0), pos2(rect.right() - 1.0, rect.bottom() - 1.0));
            let (clear, solid) = (ui::popup().gamma_multiply(0.0), ui::popup());
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(fade.left_top(), clear);
            mesh.colored_vertex(fade.right_top(), clear);
            mesh.colored_vertex(fade.right_bottom(), solid);
            mesh.colored_vertex(fade.left_bottom(), solid);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            ui.painter().add(egui::Shape::mesh(mesh));
        });
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    ui.painter().text(
        pos2(r.left() + 4.0, r.bottom() - 8.0),
        Align2::LEFT_CENTER,
        text.to_uppercase(),
        ui::strong(11.0),
        ui::muted(),
    );
}

/// Right-aligned keycaps ending at `right`. Returns the left edge.
fn keycaps(p: &egui::Painter, right: Pos2, parts: &[String], active: bool) -> f32 {
    let font = FontId::proportional(12.0);
    let ink = if active { ui::on_accent() } else { ui::text_strong() };
    let galleys: Vec<_> = parts.iter().map(|s| p.layout_no_wrap(s.clone(), font.clone(), ink)).collect();
    let widths: Vec<f32> = galleys.iter().map(|g| (g.size().x + 16.0).max(28.0)).collect();
    let total = widths.iter().sum::<f32>() + 5.0 * parts.len().saturating_sub(1) as f32;
    let mut x = right.x - total;
    let left = x;
    for (galley, w) in galleys.into_iter().zip(widths) {
        let cap = Rect::from_min_size(pos2(x, right.y - 12.0), vec2(w, 24.0));
        if active {
            p.rect_filled(cap, 7.0, ui::accent());
        } else {
            p.rect_filled(cap.translate(vec2(0.0, 1.5)), 7.0, ui::line());
            p.rect_filled(cap, 7.0, ui::surface_3());
            p.rect_stroke(cap, 7.0, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
        }
        p.galley(cap.center() - galley.size() * 0.5, galley, ink);
        x += w + 5.0;
    }
    left
}

fn shortcuts_tab(app: &mut App, ui: &mut egui::Ui) {
    let w = ui.available_width();
    let p = ui.painter().clone();

    // Global shortcut status.
    let ok = app.hotkey_live;
    let (pill, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
    card(&p, pill, 12.0);
    let dot = if ok { Color32::from_rgb(46, 160, 67) } else { Color32::from_rgb(255, 149, 0) };
    p.circle_filled(pill.left_center() + vec2(18.0, 0.0), 8.0, dot.gamma_multiply(0.25));
    p.circle_filled(pill.left_center() + vec2(18.0, 0.0), 4.0, dot);
    let status = if ok { tr(Txt::GlobalActive) } else { tr(Txt::GlobalUnavailable) };
    p.text(pill.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, status, FontId::proportional(13.0), ui::text());
    let (hint, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    p.text(hint.left_center() + vec2(4.0, 2.0), Align2::LEFT_CENTER, tr(Txt::ShortcutHint), FontId::proportional(12.0), ui::muted());

    let groups: [(Txt, &[&str]); 4] = [
        (Txt::GroupGeneral, &["shot", "new", "save", "close", "export"]),
        (Txt::GroupEdit, &["undo", "redo", "redo-y", "copy", "paste", "duplicate", "select-all"]),
        (Txt::GroupView, &["zoom-in", "zoom-out", "fit", "actual"]),
        (
            Txt::GroupTools,
            &[
                "tool-move", "tool-shape", "tool-text", "tool-arrow", "tool-callout",
                "tool-fill", "tool-selection", "tool-blur", "tool-pen", "tool-eraser",
            ],
        ),
    ];
    for (title, ids) in groups {
        section_title(ui, tr(title));
        let (group, _) = ui.allocate_exact_size(vec2(w, ROW_H * ids.len() as f32), Sense::hover());
        card(&p, group, 12.0);
        for (i, id) in ids.iter().enumerate() {
            let row = Rect::from_min_size(group.min + vec2(0.0, i as f32 * ROW_H), vec2(w, ROW_H));
            let hit = ui.interact(row, Id::unique(("shortcut-row", *id)), Sense::click());
            let editing = app.shortcut_edit.as_deref() == Some(*id);
            if editing {
                p.rect_filled(row.shrink2(vec2(4.0, 3.0)), 9.0, ui::tint());
            } else if hit.hovered() {
                p.rect_filled(row.shrink2(vec2(4.0, 3.0)), 9.0, ui::surface_3().gamma_multiply(0.6));
            } else if i > 0 {
                p.hline(row.left() + 16.0..=row.right() - 16.0, row.top(), Stroke::new(1.0, ui::line()));
            }
            if hit.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            p.text(
                row.left_center() + vec2(18.0, 0.0),
                Align2::LEFT_CENTER,
                crate::shortcuts::binding_label(id),
                FontId::proportional(13.0),
                ui::text(),
            );
            let parts = if editing { vec![tr(Txt::PressKeys).to_string()] } else { app.keys.get(id).parts() };
            let left = keycaps(&p, row.right_center() - vec2(16.0, 0.0), &parts, editing);
            if hit.hovered() && !editing {
                p.text(pos2(left - 10.0, row.center().y), Align2::RIGHT_CENTER, tr(Txt::Change), FontId::proportional(12.0), ui::select());
            }
            if hit.clicked() {
                app.shortcut_edit = Some((*id).to_string());
            }
        }
    }

    // Reset.
    let (foot, _) = ui.allocate_exact_size(vec2(w, 64.0), Sense::hover());
    let button = Rect::from_center_size(foot.center(), vec2(176.0, 34.0));
    let hit = ui.interact(button, Id::unique("shortcut-reset"), Sense::click());
    ui::control(&p, button, &hit, false);
    p.rect_stroke(button, ui::R8, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
    let galley = p.layout_no_wrap(tr(Txt::ResetDefaults).to_string(), FontId::proportional(13.0), ui::text());
    let x = button.center().x - (16.0 + 6.0 + galley.size().x) * 0.5;
    icons::paint(&p, Rect::from_center_size(pos2(x + 8.0, button.center().y), Vec2::splat(16.0)), icons::Icon::Reset, ui::label());
    p.galley(pos2(x + 22.0, button.center().y - galley.size().y * 0.5), galley, ui::text());
    if hit.clicked() {
        app.reset_shortcuts();
    }
}

/// A tiny editor window, dark or light, drawn in the current accent.
fn mini_window(p: &egui::Painter, r: Rect, dark: bool) {
    let (canvas, chrome, block) = if dark {
        (Color32::from_rgb(20, 22, 30), Color32::from_rgb(34, 36, 48), Color32::from_rgb(57, 61, 79))
    } else {
        (Color32::from_rgb(240, 243, 249), Color32::from_rgb(255, 255, 255), Color32::from_rgb(222, 226, 237))
    };
    p.rect_filled(r, 8.0, canvas);
    let title = Rect::from_min_size(r.min, vec2(r.width(), 14.0));
    p.rect_filled(title, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, chrome);
    for (i, c) in [(255, 95, 87), (254, 188, 46), (40, 200, 64)].into_iter().enumerate() {
        p.circle_filled(pos2(r.left() + 8.0 + i as f32 * 6.0, title.center().y), 1.8, Color32::from_rgb(c.0, c.1, c.2));
    }
    let side = Rect::from_min_max(pos2(r.right() - 24.0, title.bottom()), r.max);
    p.rect_filled(side, egui::CornerRadius { nw: 0, ne: 0, sw: 0, se: 8 }, chrome);
    for i in 0..5 {
        let tool = Rect::from_min_size(pos2(r.left() + 8.0 + i as f32 * 13.0, title.bottom() + 6.0), vec2(9.0, 7.0));
        p.rect_filled(tool, 2.0, if i == 1 { ui::accent() } else { block });
    }
    p.rect_filled(Rect::from_min_size(pos2(r.left() + 10.0, title.bottom() + 22.0), vec2(r.width() - 46.0, 22.0)), 3.0, block);
    p.line_segment(
        [pos2(r.left() + 16.0, title.bottom() + 42.0), pos2(r.right() - 38.0, title.bottom() + 26.0)],
        Stroke::new(2.0, ui::accent()),
    );
    for i in 0..3 {
        p.rect_filled(Rect::from_min_size(pos2(side.left() + 5.0, side.top() + 6.0 + i as f32 * 9.0), vec2(14.0, 5.0)), 2.0, block);
    }
}

fn appearance_tab(app: &mut App, ui: &mut egui::Ui) {
    let w = ui.available_width();
    let p = ui.painter().clone();

    section_title(ui, tr(Txt::GroupGeneral));
    let (row, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
    card(&p, row, 12.0);
    let hit = ui.interact(row, Id::unique("settings-autostart"), Sense::click());
    if hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    p.text(row.left_center() + vec2(18.0, -9.0), Align2::LEFT_CENTER, tr(Txt::Autostart), FontId::proportional(13.0), ui::text());
    p.text(row.left_center() + vec2(18.0, 10.0), Align2::LEFT_CENTER, tr(Txt::AutostartHint), FontId::proportional(12.0), ui::muted());
    // autostart::enabled — the login item on disk is the source of truth.
    let on = crate::autostart::enabled();
    let track = Rect::from_min_size(pos2(row.right() - 18.0 - 36.0, row.center().y - 10.0), vec2(36.0, 20.0));
    p.rect_filled(track, 10.0, if on { ui::accent() } else { ui::track_off() });
    let knob_x = if on { track.right() - 10.0 } else { track.left() + 10.0 };
    p.circle_filled(pos2(knob_x, track.center().y), 7.5, ui::knob());
    if hit.clicked() && app.persist {
        // autostart::set — register or remove the macOS LaunchAgent / Linux autostart entry.
        if crate::autostart::set(!on).is_err() {
            app.toast(tr(Txt::AutostartFailed));
        }
    }

    section_title(ui, tr(Txt::Theme));
    let (row, _) = ui.allocate_exact_size(vec2(w, 132.0), Sense::hover());
    let gap = 12.0;
    let cw = (w - 2.0 * gap) / 3.0;
    let modes = [
        (ThemeMode::System, Txt::ThemeSystem),
        (ThemeMode::Dark, Txt::ThemeDark),
        (ThemeMode::Light, Txt::ThemeLight),
    ];
    for (i, (mode, key)) in modes.into_iter().enumerate() {
        let cell = Rect::from_min_size(row.min + vec2(i as f32 * (cw + gap), 0.0), vec2(cw, row.height()));
        let hit = ui.interact(cell, Id::unique(("theme-card", i)), Sense::click());
        let on = app.theme_mode == mode;
        p.rect_filled(cell, 12.0, if on { ui::tint() } else { card_fill() });
        if on {
            p.rect_stroke(cell, 12.0, Stroke::new(2.0, ui::accent()), egui::StrokeKind::Inside);
        } else {
            let line = if hit.hovered() { ui::frame_outer() } else { ui::line() };
            p.rect_stroke(cell, 12.0, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        }
        if hit.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let preview = Rect::from_min_max(cell.min + vec2(10.0, 10.0), pos2(cell.right() - 10.0, cell.top() + 90.0));
        match mode {
            ThemeMode::System => {
                mini_window(&p, preview, true);
                let half = Rect::from_min_max(pos2(preview.center().x, preview.top()), preview.max);
                mini_window(&p.with_clip_rect(half), preview, false);
            }
            ThemeMode::Dark => mini_window(&p, preview, true),
            ThemeMode::Light => mini_window(&p, preview, false),
        }
        let radio = pos2(cell.left() + 22.0, cell.bottom() - 20.0);
        if on {
            p.circle_filled(radio, 7.0, ui::accent());
            p.circle_filled(radio, 2.8, ui::on_accent());
        } else {
            p.circle_stroke(radio, 6.5, Stroke::new(1.5, ui::track_off()));
        }
        p.text(
            radio + vec2(16.0, 0.0),
            Align2::LEFT_CENTER,
            tr(key),
            FontId::proportional(13.0),
            if on { ui::text_strong() } else { ui::text() },
        );
        if hit.clicked() {
            app.set_theme(mode);
        }
    }

    section_title(ui, tr(Txt::AccentColor));
    let (panel, _) = ui.allocate_exact_size(vec2(w, 118.0), Sense::hover());
    card(&p, panel, 12.0);
    let n = ui::ACCENTS.len();
    let step = (w - 72.0) / (n - 1) as f32;
    for (i, accent) in ui::ACCENTS.iter().enumerate() {
        let c = pos2(panel.left() + 36.0 + i as f32 * step, panel.top() + 34.0);
        let hit = ui.interact(Rect::from_center_size(c, Vec2::splat(38.0)), Id::unique(("accent", i)), Sense::click());
        let color = Color32::from_rgb(accent.rgb[0], accent.rgb[1], accent.rgb[2]);
        let on = app.accent == i as u8;
        if hit.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        p.circle_filled(c, if hit.hovered() { 15.0 } else { 14.0 }, color);
        if on {
            p.circle_stroke(c, 19.0, Stroke::new(2.0, color));
            icons::paint(&p, Rect::from_center_size(c, Vec2::splat(18.0)), icons::Icon::Check, Color32::WHITE);
        }
        if hit.clicked() {
            app.pick_accent(i as u8);
        }
    }
    // A live sample: button, switch and slider in the chosen accent.
    let y = panel.bottom() - 30.0;
    p.hline(panel.left() + 16.0..=panel.right() - 16.0, panel.bottom() - 58.0, Stroke::new(1.0, ui::line()));
    let button = Rect::from_min_size(pos2(panel.left() + 18.0, y - 13.0), vec2(96.0, 26.0));
    p.rect_filled(button, ui::R8, ui::accent());
    p.text(button.center(), Align2::CENTER_CENTER, tr(Txt::Shot), FontId::proportional(12.0), ui::on_accent());
    let track = Rect::from_min_size(pos2(button.right() + 22.0, y - 10.0), vec2(36.0, 20.0));
    p.rect_filled(track, 10.0, ui::accent());
    p.circle_filled(pos2(track.right() - 10.0, track.center().y), 7.5, ui::knob());
    let bar = Rect::from_min_max(pos2(track.right() + 26.0, y - 2.0), pos2(panel.right() - 22.0, y + 2.0));
    p.rect_filled(bar, 2.0, ui::surface_4());
    let filled = Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * 0.62, bar.bottom()));
    p.rect_filled(filled, 2.0, ui::accent());
    p.circle_filled(pos2(filled.right(), bar.center().y), 7.0, ui::knob());
    p.circle_stroke(pos2(filled.right(), bar.center().y), 7.0, Stroke::new(1.0, ui::line()));

    section_title(ui, tr(Txt::Shot));
    let (row, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
    card(&p, row, 12.0);
    let hit = ui.interact(row, Id::unique("settings-magnifier"), Sense::click());
    if hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    p.text(row.left_center() + vec2(18.0, -9.0), Align2::LEFT_CENTER, tr(Txt::Magnifier), FontId::proportional(13.0), ui::text());
    p.text(row.left_center() + vec2(18.0, 10.0), Align2::LEFT_CENTER, tr(Txt::MagnifierHint), FontId::proportional(12.0), ui::muted());
    let on = app.caps.magnifier;
    let track = Rect::from_min_size(pos2(row.right() - 18.0 - 36.0, row.center().y - 10.0), vec2(36.0, 20.0));
    p.rect_filled(track, 10.0, if on { ui::accent() } else { ui::track_off() });
    let knob_x = if on { track.right() - 10.0 } else { track.left() + 10.0 };
    p.circle_filled(pos2(knob_x, track.center().y), 7.5, ui::knob());
    if hit.clicked() {
        app.caps.magnifier = !on;
        app.caps.save();
    }

    section_title(ui, tr(Txt::SavePath));
    let (row, _) = ui.allocate_exact_size(vec2(w, 64.0), Sense::hover());
    card(&p, row, 12.0);
    let shown = app
        .save_move
        .as_ref()
        .map(|job| job.to.clone())
        .unwrap_or_else(|| app.library.dir.clone());
    let custom = shown != crate::library::data_dir();
    let change = tr(Txt::Change).to_string();
    let change_w = (p.layout_no_wrap(change.clone(), FontId::proportional(13.0), ui::text()).size().x + 28.0).max(64.0);
    let change_rect = Rect::from_min_size(pos2(row.right() - 14.0 - change_w, row.center().y - 15.0), vec2(change_w, 30.0));
    let default_rect = if custom {
        let label = tr(Txt::SavePathDefault).to_string();
        let bw = (p.layout_no_wrap(label, FontId::proportional(13.0), ui::text()).size().x + 28.0).max(64.0);
        Some(Rect::from_min_size(pos2(change_rect.left() - 8.0 - bw, change_rect.top()), vec2(bw, 30.0)))
    } else {
        None
    };
    let text_right = default_rect.map(|r| r.left()).unwrap_or(change_rect.left()) - 12.0;
    let path = shown.display().to_string();
    let galley = p.layout_no_wrap(path, FontId::proportional(13.0), ui::text());
    let path_clip = Rect::from_min_max(pos2(row.left() + 18.0, row.top() + 6.0), pos2(text_right, row.center().y + 2.0));
    p.with_clip_rect(path_clip).galley(pos2(path_clip.left(), row.center().y - 10.0 - galley.size().y * 0.5), galley, ui::text());
    let hint = p.layout_no_wrap(tr(Txt::SavePathHint).to_string(), FontId::proportional(12.0), ui::muted());
    let hint_clip = Rect::from_min_max(pos2(row.left() + 18.0, row.center().y), pos2(text_right, row.bottom() - 6.0));
    p.with_clip_rect(hint_clip).galley(pos2(hint_clip.left(), row.center().y + 10.0 - hint.size().y * 0.5), hint, ui::muted());
    if let Some(btn) = default_rect {
        let hit = ui.interact(btn, Id::unique("settings-save-dir-default"), Sense::click());
        ax_button(&hit, tr(Txt::SavePathDefault));
        ui::control(&p, btn, &hit, false);
        p.rect_stroke(btn, ui::R8, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
        p.text(btn.center(), Align2::CENTER_CENTER, tr(Txt::SavePathDefault), FontId::proportional(13.0), ui::text());
        if hit.clicked() && app.save_move.is_none() {
            app.use_save_dir(crate::library::data_dir());
        }
    }
    let hit = ui.interact(change_rect, Id::unique("settings-save-dir"), Sense::click());
    ax_button(&hit, &change);
    ui::control(&p, change_rect, &hit, false);
    p.rect_stroke(change_rect, ui::R8, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
    p.text(change_rect.center(), Align2::CENTER_CENTER, change, FontId::proportional(13.0), ui::text());
    if hit.clicked() && app.save_move.is_none() {
        // state::doc::ask_save_dir
        app.ask_save_dir();
    }
}

fn draw_save_move(app: &mut App, ui: &mut egui::Ui) {
    app.poll_save_move();
    let dt = (ui.input(|i| i.stable_dt) as f32).min(0.05);
    let mut caught_up = false;
    if let Some(job) = app.save_move.as_mut() {
        if job.moving {
            let actual = if job.total == 0 { 1.0 } else { job.done as f32 / job.total as f32 };
            job.shown = (job.shown + dt * 2.2).min(actual);
            caught_up = job.outcome.is_some() && job.shown + 0.001 >= actual;
        }
    }
    let Some(job) = &app.save_move else {
        return;
    };
    let mut moving = job.moving;
    let shown = job.shown;
    let total = job.total;
    let count = job.count;
    if moving {
        ui.ctx().request_repaint();
    }
    let screen = ui.max_rect();
    // The settings body is an Area on Order::Foreground, so this prompt has to
    // sit above that layer or the appearance controls paint through the card.
    let ctx = ui.ctx().clone();
    egui::Area::new(Id::unique("save-move"))
        .order(egui::Order::Tooltip)
        .movable(false)
        .fade_in(false)
        .constrain(false)
        .fixed_pos(screen.min)
        .show(&ctx, |ui| {
            ui.set_min_size(screen.size());
            let _block = ui.interact(screen, Id::unique("save-move-dim"), Sense::click());
            if !moving {
                let no = tr(Txt::MoveRecordsNo).to_string();
                let yes = tr(Txt::MoveRecordsYes).to_string();
                let question = crate::i18n::move_records_prompt(count);
                let p = ui.painter().clone();
                let wrapped = p.layout(question, FontId::proportional(13.5), ui::text(), 392.0);
                let card_h = 36.0 + wrapped.size().y + 74.0;
                let card = Rect::from_center_size(screen.center(), vec2(440.0, card_h));
                let yes_w = (p.layout_no_wrap(yes.clone(), FontId::proportional(13.0), ui::on_accent()).size().x + 28.0).max(72.0);
                let no_w = (p.layout_no_wrap(no.clone(), FontId::proportional(13.0), ui::text()).size().x + 28.0).max(72.0);
                let yes_rect = Rect::from_min_size(pos2(card.right() - 20.0 - yes_w, card.bottom() - 20.0 - 32.0), vec2(yes_w, 32.0));
                let no_rect = Rect::from_min_size(pos2(yes_rect.left() - 8.0 - no_w, yes_rect.top()), vec2(no_w, 32.0));
                let yes_hit = ui.interact(yes_rect, Id::unique("save-move-yes"), Sense::click());
                let no_hit = ui.interact(no_rect, Id::unique("save-move-no"), Sense::click());
                if yes_hit.clicked() {
                    app.accept_record_move();
                    moving = true;
                } else if no_hit.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    app.decline_record_move();
                    return;
                }
                if !moving {
                    paint_move_ask(ui, card, &wrapped, (&no, &no_hit), (&yes, &yes_hit));
                    return;
                }
            }
            let done = if total == 0 { 0 } else { (shown * total as f32).round() as usize };
            paint_move_progress(ui, screen, done, total, shown);
            if caught_up {
                app.complete_save_move();
            }
        });
}

fn paint_move_ask(ui: &mut egui::Ui, card: Rect, wrapped: &egui::Galley, no: (&str, &egui::Response), yes: (&str, &egui::Response)) {
    let ((no, no_hit), (yes, yes_hit)) = (no, yes);
    let p = ui.painter();
    p.rect_filled(ui.max_rect(), 0.0, Color32::from_black_alpha(120));
    ui::shadow(p, card, 16);
    p.rect_filled(card, 16.0, ui::popup());
    p.rect_stroke(card, 16.0, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
    p.text(
        card.left_top() + vec2(24.0, 28.0),
        Align2::LEFT_CENTER,
        tr(Txt::MoveRecordsTitle),
        ui::strong(16.0),
        ui::text_strong(),
    );
    p.galley(pos2(card.left() + 24.0, card.top() + 48.0), wrapped.clone().into(), ui::text());
    ui::control(p, no_hit.rect, no_hit, false);
    p.rect_stroke(no_hit.rect, ui::R8, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
    p.text(no_hit.rect.center(), Align2::CENTER_CENTER, no, FontId::proportional(13.0), ui::text());
    p.rect_filled(yes_hit.rect, ui::R8, ui::accent());
    p.text(yes_hit.rect.center(), Align2::CENTER_CENTER, yes, FontId::proportional(13.0), ui::on_accent());
    if yes_hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ax_button(no_hit, no);
    ax_button(yes_hit, yes);
}

fn paint_move_progress(ui: &mut egui::Ui, screen: Rect, done: usize, total: usize, shown: f32) {
    ui.ctx().request_repaint();
    let card = Rect::from_center_size(screen.center(), vec2(420.0, 118.0));
    let p = ui.painter();
    p.rect_filled(screen, 0.0, Color32::from_black_alpha(120));
    ui::shadow(p, card, 16);
    p.rect_filled(card, 16.0, ui::popup());
    p.rect_stroke(card, 16.0, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
    p.text(
        card.left_top() + vec2(22.0, 32.0),
        Align2::LEFT_CENTER,
        tr(Txt::MovingRecords),
        ui::strong(16.0),
        ui::text_strong(),
    );
    let label = if total == 0 { "0 / 0".to_string() } else { format!("{done} / {total}") };
    p.text(
        card.left_top() + vec2(22.0, 56.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        ui::muted(),
    );
    let track = Rect::from_min_size(card.left_top() + vec2(22.0, 78.0), vec2(card.width() - 44.0, 8.0));
    p.rect_filled(track, 4.0, ui::surface_4());
    let progress = shown.clamp(0.0, 1.0);
    let fill = if progress > 0.0 {
        Rect::from_min_size(track.min, vec2((track.width() * progress.clamp(0.0, 1.0)).max(8.0), track.height()))
    } else {
        let t = (ui.input(|i| i.time) as f32 * 0.7).fract();
        let w = track.width() * 0.28;
        Rect::from_min_size(pos2(track.left() + (track.width() - w) * t, track.top()), vec2(w, track.height()))
    };
    p.rect_filled(fill, 4.0, ui::accent());
}

fn about_tab(ui: &mut egui::Ui) {
    let w = ui.available_width();
    let p = ui.painter().clone();

    let (hero, _) = ui.allocate_exact_size(vec2(w, 190.0), Sense::hover());
    card(&p, hero, 14.0);
    let cx = hero.center().x;
    let mark = Rect::from_center_size(pos2(cx, hero.top() + 60.0), Vec2::splat(76.0));
    crate::brand::paint(&p, mark, Color32::WHITE);
    p.text(pos2(cx, hero.top() + 114.0), Align2::CENTER_CENTER, crate::brand::NAME, ui::strong(22.0), ui::text_strong());
    let version = format!("v{}", crate::brand::VERSION);
    let galley = p.layout_no_wrap(version, FontId::proportional(12.0), ui::select());
    let chip = Rect::from_center_size(pos2(cx, hero.top() + 144.0), vec2(galley.size().x + 22.0, 22.0));
    p.rect_filled(chip, 11.0, ui::tint());
    p.galley(chip.center() - galley.size() * 0.5, galley, ui::select());
    crate::brand::gradient_band(&p, Rect::from_center_size(pos2(cx, hero.bottom() - 14.0), vec2(96.0, 3.0)));

    ui.add_space(14.0);
    let os = if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "windows") {
        "Windows"
    } else {
        "Linux"
    };
    let rows = [
        (tr(Txt::Version), crate::brand::VERSION.to_string()),
        (tr(Txt::Platform), format!("{os} · {}", std::env::consts::ARCH)),
        (tr(Txt::BuiltWith), "Rust · egui".to_string()),
        (tr(Txt::License), "MIT".to_string()),
    ];
    let (info, _) = ui.allocate_exact_size(vec2(w, ROW_H * rows.len() as f32), Sense::hover());
    card(&p, info, 12.0);
    for (i, (label, value)) in rows.into_iter().enumerate() {
        let row = Rect::from_min_size(info.min + vec2(0.0, i as f32 * ROW_H), vec2(w, ROW_H));
        if i > 0 {
            p.hline(row.left() + 16.0..=row.right() - 16.0, row.top(), Stroke::new(1.0, ui::line()));
        }
        p.text(row.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.0), ui::label());
        p.text(row.right_center() - vec2(18.0, 0.0), Align2::RIGHT_CENTER, value, FontId::proportional(13.0), ui::text_strong());
    }
}
