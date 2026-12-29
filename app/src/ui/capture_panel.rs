//! Capture options that used to live in the floating capture window.
//! Preferences draws them; the toolbar starts the capture itself.

use egui::{Align2, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2};

use crate::capture_prefs::{selection_for_os, CapturePrefs, OpenIn, ShareTo, ShotEffect, ShotMode};
use crate::state::{App, CapMenu};
use crate::ui::{self, icons::Icon};

const ROW: f32 = 32.0;
const DELAYS: [u32; 3] = [3, 5, 10];

pub fn show_options(app: &mut App, ui: &mut egui::Ui, area: Rect) {
    let mut caps = app.caps.clone();
    let mut menu = app.cap_menu;
    let mut editor = false;
    if let Some(at) = paint(ui, area, &mut caps, &mut menu, &mut editor) {
        paint_menu(ui, &mut caps, &mut menu, at);
    }
    let changed = caps != app.caps;
    app.caps = caps;
    app.cap_menu = menu;
    if changed && app.persist {
        app.caps.save();
    }
    if editor {
        app.prefs_open = false;
        app.cap_menu = CapMenu::None;
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
    }
}

/// Returns where the open list hangs.
fn paint(ui: &mut egui::Ui, area: Rect, caps: &mut CapturePrefs, menu: &mut CapMenu, editor: &mut bool) -> Option<Pos2> {
    {
        let p = ui.painter();
        p.text(area.left_top() + Vec2::new(0.0, 8.0), Align2::LEFT_CENTER, "Screenshot", ui::strong(13.0), ui::text_strong());
        p.text(
            Pos2::new(area.center().x + 8.0, area.top() + 8.0),
            Align2::LEFT_CENTER,
            "Recording",
            ui::strong(13.0),
            ui::text_strong(),
        );
    }
    let body = Rect::from_min_max(area.left_top() + Vec2::new(0.0, 22.0), area.right_bottom() - Vec2::new(0.0, 40.0));
    let left = Rect::from_min_size(body.min, Vec2::new(body.width() * 0.5 - 8.0, body.height()));
    let right = Rect::from_min_size(
        body.min + Vec2::new(left.width() + 16.0, 0.0),
        Vec2::new(body.width() - left.width() - 16.0, body.height()),
    );
    let left_list = screenshot_column(ui, left, caps, menu);
    let right_list = recording_column(ui, right, caps, menu);
    let bar = Rect::from_min_max(Pos2::new(area.left(), area.bottom() - 36.0), area.right_bottom());
    ui.painter().hline(bar.x_range(), bar.top(), Stroke::new(1.0, ui::line()));
    footer(ui, bar, caps, menu, editor).or(right_list).or(left_list)
}

fn screenshot_column(ui: &mut egui::Ui, area: Rect, caps: &mut CapturePrefs, menu: &mut CapMenu) -> Option<Pos2> {
    let row = |n: f32| area.translate(Vec2::new(0.0, n * ROW));
    let selection = field(ui, row(0.0), ["Selection", caps.selection.label()], CapMenu::Selection, menu);
    let effect = field(ui, row(1.0), ["Effects", caps.effect.label()], CapMenu::Effect, menu);
    let share = field(ui, row(2.0), ["Share", caps.share.label()], CapMenu::Share, menu);
    toggle_row(ui, row(3.0), "Preview in editor", Ok(&mut caps.preview));
    toggle_row(ui, row(4.0), "Copy to clipboard", Ok(&mut caps.copy));
    toggle_row(ui, row(5.0), "Cursor", Ok(&mut caps.cursor));
    delay_row(ui, row(6.0), caps, menu).or(share).or(effect).or(selection)
}

fn recording_column(ui: &mut egui::Ui, area: Rect, caps: &mut CapturePrefs, menu: &mut CapMenu) -> Option<Pos2> {
    let row = |n: f32| area.translate(Vec2::new(0.0, n * ROW));
    let open_in = field(ui, row(0.0), ["Open in", caps.open_in.label()], CapMenu::OpenIn, menu);
    toggle_row(ui, row(1.0), "Camera", Err("A camera picture is not available in this build."));
    toggle_row(ui, row(2.0), "Screen draw", Err("Drawing on the screen while recording is not available."));
    toggle_row(ui, row(3.0), "Microphone", Err("Microphone audio is not recorded."));
    toggle_row(ui, row(4.0), "System audio", Err("System audio is not recorded."));
    open_in
}

/// One option that opens a list. `row` starts at the top of its line.
fn field(ui: &mut egui::Ui, row: Rect, [label, value]: [&str; 2], id: CapMenu, menu: &mut CapMenu) -> Option<Pos2> {
    let y = row.top();
    ui.painter().text(
        Pos2::new(row.left() + 76.0, y + 13.0),
        Align2::RIGHT_CENTER,
        label,
        FontId::new(ui::T13, egui::FontFamily::Proportional),
        ui::text_muted(),
    );
    let gear_w = if id == CapMenu::Selection { 26.0 + ui::S8 } else { 0.0 };
    let box_r = Rect::from_min_size(
        Pos2::new(row.left() + 76.0 + ui::S12, y),
        Vec2::new((row.width() - 76.0 - ui::S12 - gear_w).max(64.0), 26.0),
    );
    let hit = ui.interact(box_r, Id::unique(("cap-field", id)), Sense::click());
    ui.painter().rect_filled(box_r, ui::R8, if hit.hovered() { ui::surface_4() } else { ui::surface_3() });
    ui.painter().text(
        box_r.left_center() + Vec2::new(ui::S8, 0.0),
        Align2::LEFT_CENTER,
        value,
        FontId::new(ui::T12, egui::FontFamily::Proportional),
        ui::text_body(),
    );
    crate::ui::icons::paint(
        ui.painter(),
        Rect::from_center_size(box_r.right_center() + Vec2::new(-10.0, 0.0), Vec2::splat(12.0)),
        Icon::Chevron,
        ui::text_muted(),
    );
    if hit.clicked() {
        *menu = if *menu == id { CapMenu::None } else { id };
    }
    if id == CapMenu::Selection {
        let gear = Rect::from_min_size(Pos2::new(row.right() - 26.0, y), Vec2::splat(26.0));
        let ghit = ui.interact(gear, Id::unique("cap-sel-gear"), Sense::click());
        ui.painter().rect_filled(gear, ui::R8, if ghit.hovered() { ui::surface_4() } else { ui::surface_3() });
        crate::ui::icons::paint(ui.painter(), gear.shrink(6.0), Icon::Gear, ui::text_body());
        ghit.clone().on_hover_text("Selection options");
        if ghit.clicked() {
            *menu = if *menu == id { CapMenu::None } else { id };
        }
    }
    (*menu == id).then_some(box_r.left_bottom())
}

/// A switch, or the reason it is not available.
fn toggle_row(ui: &mut egui::Ui, row: Rect, label: &str, on: Result<&mut bool, &str>) {
    let y = row.top();
    let label_c = if on.is_ok() { ui::text_body() } else { ui::text_faint() };
    ui.painter().text(
        Pos2::new(row.left() + ui::S4, y + 13.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(ui::T13, egui::FontFamily::Proportional),
        label_c,
    );
    let track = Rect::from_min_size(Pos2::new(row.right() - 34.0, y + 3.0), Vec2::new(34.0, 20.0));
    let hit = ui.interact(track, Id::unique(("cap-sw", label)), Sense::click());
    let t = ui.ctx().animate_bool_with_time(Id::unique(("cap-anim", label)), matches!(on, Ok(&mut true)), 0.15);
    let track_color = if on.is_err() {
        ui::surface_3()
    } else if t > 0.5 {
        ui::accent()
    } else {
        ui::track_off()
    };
    ui.painter().rect_filled(track, 10.0, track_color);
    let knob_x = track.left() + 10.0 + t * 14.0;
    ui.painter().circle_filled(Pos2::new(knob_x, track.center().y), 8.0, ui::knob());
    match on {
        Ok(on) if hit.clicked() => *on = !*on,
        Ok(_) => {}
        Err(why) => {
            hit.on_hover_text(why);
        }
    }
}

fn delay_row(ui: &mut egui::Ui, row: Rect, caps: &mut CapturePrefs, menu: &mut CapMenu) -> Option<Pos2> {
    let delay_label = if caps.delay_on {
        format!("{} s delay", caps.delay_secs)
    } else {
        "Time delay".to_string()
    };
    toggle_row(ui, row, &delay_label, Ok(&mut caps.delay_on));
    let chevron = Rect::from_center_size(Pos2::new(row.right() - 34.0 - 14.0, row.top() + 13.0), Vec2::splat(16.0));
    let hit = ui.interact(chevron, Id::unique("cap-delay-more"), Sense::click());
    crate::ui::icons::paint(ui.painter(), chevron, Icon::Chevron, ui::text_faint());
    if hit.clicked() {
        *menu = if *menu == CapMenu::Delay { CapMenu::None } else { CapMenu::Delay };
    }
    (*menu == CapMenu::Delay).then_some(chevron.left_bottom())
}

fn paint_menu(ui: &mut egui::Ui, caps: &mut CapturePrefs, menu: &mut CapMenu, anchor: Pos2) {
    // A chosen window has its own entry in the toolbar menu.
    let modes: Vec<ShotMode> = ShotMode::ALL.iter().copied().filter(|&m| m != ShotMode::Window && selection_for_os(m) == m).collect();
    let id = *menu;
    let (items, picked): (Vec<String>, Option<usize>) = match id {
        CapMenu::Selection => (modes.iter().map(|m| m.label().into()).collect(), modes.iter().position(|&m| m == caps.selection)),
        CapMenu::Effect => (ShotEffect::ALL.iter().map(|e| e.label().into()).collect(), Some(caps.effect as usize)),
        CapMenu::Share => (ShareTo::ALL.iter().map(|s| s.label().into()).collect(), Some(caps.share as usize)),
        CapMenu::Delay => (
            DELAYS.iter().map(|secs| format!("{secs} seconds")).collect(),
            DELAYS.iter().position(|&secs| caps.delay_on && secs == caps.delay_secs),
        ),
        CapMenu::OpenIn => (OpenIn::ALL.iter().map(|o| o.label().into()).collect(), Some(caps.open_in as usize)),
        CapMenu::Presets => (caps.presets.iter().map(|p| p.name.clone()).collect(), None),
        CapMenu::None => return,
    };
    let h = items.len() as f32 * 28.0 + ui::S8;
    let mut rect = Rect::from_min_size(anchor + Vec2::new(0.0, ui::S4), Vec2::new(180.0, h.max(28.0)));
    if rect.bottom() > ui.max_rect().bottom() - 8.0 {
        rect = Rect::from_min_size(Pos2::new(rect.left(), anchor.y - rect.height() - ui::S4), rect.size());
    }
    if rect.right() > ui.max_rect().right() - 8.0 {
        rect = rect.translate(Vec2::new(ui.max_rect().right() - 8.0 - rect.right(), 0.0));
    }
    ui::shadow(ui.painter(), rect, 8);
    ui.painter().rect_filled(rect, ui::R8, ui::popup());
    ui.painter().rect_stroke(rect, ui::R8, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
    if items.is_empty() {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No presets yet",
            FontId::new(ui::T12, egui::FontFamily::Proportional),
            ui::text_faint(),
        );
        return;
    }
    for (i, label) in items.iter().enumerate() {
        let row = Rect::from_min_size(rect.min + Vec2::new(ui::S4, ui::S4 + i as f32 * 28.0), Vec2::new(rect.width() - ui::S8, 26.0));
        let on = picked == Some(i);
        let hit = ui.interact(row, Id::unique(("cap-item", id, i)), Sense::click());
        if hit.hovered() || on {
            ui.painter().rect_filled(row, ui::R4, ui::surface_3());
        }
        ui.painter().text(
            row.left_center() + Vec2::new(ui::S8, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::new(ui::T12, egui::FontFamily::Proportional),
            if on { ui::select() } else { ui::text_body() },
        );
        if hit.clicked() {
            match id {
                CapMenu::Selection => caps.selection = modes[i],
                CapMenu::Effect => caps.effect = ShotEffect::ALL[i],
                CapMenu::Share => caps.share = ShareTo::ALL[i],
                CapMenu::Delay => {
                    caps.delay_on = true;
                    caps.delay_secs = DELAYS[i];
                }
                CapMenu::OpenIn => caps.open_in = OpenIn::ALL[i],
                CapMenu::Presets => caps.apply_preset(i),
                CapMenu::None => {}
            }
            *menu = CapMenu::None;
        }
    }
}

fn footer(ui: &mut egui::Ui, bar: Rect, caps: &mut CapturePrefs, menu: &mut CapMenu, editor: &mut bool) -> Option<Pos2> {
    let presets = Rect::from_min_size(bar.min + Vec2::new(0.0, 4.0), Vec2::new(120.0, 28.0));
    let hit = ui.interact(presets, Id::unique("cap-presets"), Sense::click());
    if hit.hovered() {
        ui.painter().rect_filled(presets, ui::R4, ui::surface_3());
    }
    crate::ui::icons::paint(
        ui.painter(),
        Rect::from_center_size(presets.left_center() + Vec2::new(10.0, 0.0), Vec2::splat(ui::ICON_SM)),
        Icon::Sliders,
        ui::text_body(),
    );
    ui.painter().text(
        presets.left_center() + Vec2::new(24.0, 0.0),
        Align2::LEFT_CENTER,
        "Presets",
        FontId::new(ui::T12, egui::FontFamily::Proportional),
        ui::text_body(),
    );
    let add = Rect::from_center_size(presets.right_center() + Vec2::new(16.0, 0.0), Vec2::splat(22.0));
    let add_hit = ui.interact(add, Id::unique("cap-preset-add"), Sense::click());
    crate::ui::icons::paint(ui.painter(), add, Icon::Create, ui::text_body());
    add_hit.clone().on_hover_text("Save these options as a preset");
    if add_hit.clicked() {
        caps.remember_preset();
    }
    if hit.clicked() {
        *menu = if *menu == CapMenu::Presets { CapMenu::None } else { CapMenu::Presets };
    }
    let reset = Rect::from_center_size(add.right_center() + Vec2::new(20.0, 0.0), Vec2::splat(22.0));
    let reset_hit = ui.interact(reset, Id::unique("cap-reset"), Sense::click());
    if reset_hit.hovered() {
        ui.painter().circle_filled(reset.center(), 11.0, ui::surface_3());
    }
    crate::ui::icons::paint(ui.painter(), reset.shrink(3.0), Icon::Reset, ui::text_body());
    reset_hit.clone().on_hover_text("Reset these options");
    if reset_hit.clicked() {
        let presets = caps.presets.clone();
        *caps = CapturePrefs::default();
        caps.presets = presets;
        *menu = CapMenu::None;
    }
    let open = Rect::from_min_size(Pos2::new(bar.right() - 120.0, bar.top() + 4.0), Vec2::new(120.0, 28.0));
    let open_hit = ui.interact(open, Id::unique("cap-editor"), Sense::click());
    if open_hit.hovered() {
        ui.painter().rect_filled(open, ui::R4, ui::surface_3());
    }
    crate::ui::icons::paint(
        ui.painter(),
        Rect::from_center_size(open.left_center() + Vec2::new(12.0, 0.0), Vec2::splat(ui::ICON_SM)),
        Icon::Pencil,
        ui::text_body(),
    );
    ui.painter().text(
        open.left_center() + Vec2::new(26.0, 0.0),
        Align2::LEFT_CENTER,
        "Open Editor",
        FontId::new(ui::T12, egui::FontFamily::Proportional),
        ui::text_body(),
    );
    if open_hit.clicked() {
        *editor = true;
    }
    (*menu == CapMenu::Presets).then_some(presets.left_bottom())
}
