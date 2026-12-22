//! Capture options that used to live in the floating capture window.
//! Preferences draws them; the toolbar starts the capture itself.

use egui::{Align2, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2};

use crate::capture_prefs::CapturePrefs;
use crate::state::App;
use crate::ui::{self, icons::Icon};

const ROW: f32 = 32.0;

pub fn show_options(app: &mut App, ui: &mut egui::Ui, area: Rect) {
    let mut caps = app.caps.clone();
    let mut menu = app.cap_menu;
    let mut editor = false;
    let mut anchor = None;
    paint(ui, area, &mut caps, &mut menu, &mut editor, &mut anchor);
    if let Some(at) = anchor {
        paint_menu(ui, &mut caps, &mut menu, at);
    }
    let changed = caps.selection != app.caps.selection
        || caps.effect != app.caps.effect
        || caps.share != app.caps.share
        || caps.preview != app.caps.preview
        || caps.copy != app.caps.copy
        || caps.cursor != app.caps.cursor
        || caps.delay_on != app.caps.delay_on
        || caps.delay_secs != app.caps.delay_secs
        || caps.open_in != app.caps.open_in
        || caps.presets.len() != app.caps.presets.len();
    app.caps = caps;
    app.cap_menu = menu;
    if changed && app.persist {
        app.caps.save();
    }
    if editor {
        app.prefs_open = false;
        app.cap_menu = 0;
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
    }
}

fn paint(
    ui: &mut egui::Ui,
    area: Rect,
    caps: &mut CapturePrefs,
    menu: &mut u8,
    editor: &mut bool,
    anchor: &mut Option<Pos2>,
) {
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
    *anchor = screenshot_column(ui, left, caps, menu).or(*anchor);
    *anchor = recording_column(ui, right, caps, menu).or(*anchor);
    let bar = Rect::from_min_max(Pos2::new(area.left(), area.bottom() - 36.0), area.right_bottom());
    ui.painter().hline(bar.x_range(), bar.top(), Stroke::new(1.0, ui::line()));
    if let Some(at) = footer(ui, bar, caps, menu, editor) {
        *anchor = Some(at);
    }
}

fn screenshot_column(ui: &mut egui::Ui, area: Rect, caps: &mut CapturePrefs, menu: &mut u8) -> Option<Pos2> {
    let mut anchor = None;
    anchor = field(ui, area, 0.0, "Selection", caps.selection_label(), 1, menu).or(anchor);
    anchor = field(ui, area, 1.0, "Effects", caps.effect_label(), 2, menu).or(anchor);
    anchor = field(ui, area, 2.0, "Share", caps.share_label(), 3, menu).or(anchor);
    toggle_row(ui, area, 3.0, "Preview in editor", &mut caps.preview, true, "");
    toggle_row(ui, area, 4.0, "Copy to clipboard", &mut caps.copy, true, "");
    toggle_row(ui, area, 5.0, "Cursor", &mut caps.cursor, true, "Include the pointer in the picture.");
    anchor = delay_row(ui, area, 6.0, caps, menu).or(anchor);
    anchor
}

fn recording_column(ui: &mut egui::Ui, area: Rect, caps: &mut CapturePrefs, menu: &mut u8) -> Option<Pos2> {
    let anchor = field(ui, area, 0.0, "Open in", caps.open_label(), 6, menu);
    let mut camera = false;
    toggle_row(ui, area, 1.0, "Camera", &mut camera, false, "A camera picture is not available in this build.");
    let mut draw = false;
    toggle_row(ui, area, 2.0, "Screen draw", &mut draw, false, "Drawing on the screen while recording is not available.");
    let mut mic = false;
    toggle_row(ui, area, 3.0, "Microphone", &mut mic, false, "Microphone audio is not recorded.");
    let mut audio = false;
    toggle_row(ui, area, 4.0, "System audio", &mut audio, false, "System audio is not recorded.");
    anchor
}

fn field(ui: &mut egui::Ui, area: Rect, row: f32, label: &str, value: &str, id: u8, menu: &mut u8) -> Option<Pos2> {
    let y = area.top() + row * ROW;
    ui.painter().text(
        Pos2::new(area.left() + 76.0, y + 13.0),
        Align2::RIGHT_CENTER,
        label,
        FontId::new(ui::T13, egui::FontFamily::Proportional),
        ui::text_muted(),
    );
    let gear_w = if id == 1 { 26.0 + ui::S8 } else { 0.0 };
    let box_r = Rect::from_min_size(
        Pos2::new(area.left() + 76.0 + ui::S12, y),
        Vec2::new((area.width() - 76.0 - ui::S12 - gear_w).max(64.0), 26.0),
    );
    let hit = ui.interact(box_r, Id::unique(("cap-field", id, row as u8)), Sense::click());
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
        *menu = if *menu == id { 0 } else { id };
    }
    if id == 1 {
        let gear = Rect::from_min_size(Pos2::new(area.right() - 26.0, y), Vec2::splat(26.0));
        let ghit = ui.interact(gear, Id::unique(("cap-sel-gear", row as u8)), Sense::click());
        ui.painter().rect_filled(gear, ui::R8, if ghit.hovered() { ui::surface_4() } else { ui::surface_3() });
        crate::ui::icons::paint(ui.painter(), gear.shrink(6.0), Icon::Gear, ui::text_body());
        ghit.clone().on_hover_text("Selection options");
        if ghit.clicked() {
            *menu = if *menu == 1 { 0 } else { 1 };
        }
    }
    (*menu == id).then_some(box_r.left_bottom())
}

fn toggle_row(ui: &mut egui::Ui, area: Rect, row: f32, label: &str, on: &mut bool, enabled: bool, why: &str) {
    let y = area.top() + row * ROW;
    let label_c = if enabled { ui::text_body() } else { ui::text_faint() };
    ui.painter().text(
        Pos2::new(area.left() + ui::S4, y + 13.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(ui::T13, egui::FontFamily::Proportional),
        label_c,
    );
    let track = Rect::from_min_size(Pos2::new(area.right() - 34.0, y + 3.0), Vec2::new(34.0, 20.0));
    let hit = ui.interact(track, Id::unique(("cap-sw", label)), Sense::click());
    let t = ui.ctx().animate_bool_with_time(Id::unique(("cap-anim", label)), *on, 0.15);
    let track_color = if !enabled {
        ui::surface_3()
    } else if t > 0.5 {
        ui::accent()
    } else {
        ui::track_off()
    };
    ui.painter().rect_filled(track, 10.0, track_color);
    let knob_x = track.left() + 10.0 + t * 14.0;
    ui.painter().circle_filled(Pos2::new(knob_x, track.center().y), 8.0, ui::knob());
    if !enabled {
        hit.on_hover_text(why);
    } else if hit.clicked() {
        *on = !*on;
    }
}

fn delay_row(ui: &mut egui::Ui, area: Rect, row: f32, caps: &mut CapturePrefs, menu: &mut u8) -> Option<Pos2> {
    let delay_label = if caps.delay_on {
        format!("{} s delay", caps.delay_secs)
    } else {
        "Time delay".to_string()
    };
    toggle_row(ui, area, row, &delay_label, &mut caps.delay_on, true, "");
    let y = area.top() + row * ROW;
    let chevron = Rect::from_center_size(Pos2::new(area.right() - 34.0 - 14.0, y + 13.0), Vec2::splat(16.0));
    let hit = ui.interact(chevron, Id::unique("cap-delay-more"), Sense::click());
    crate::ui::icons::paint(ui.painter(), chevron, Icon::Chevron, ui::text_faint());
    if hit.clicked() {
        *menu = if *menu == 4 { 0 } else { 4 };
    }
    (*menu == 4).then_some(chevron.left_bottom())
}

/// Capture-mode values behind the rows of the mode menu: region, full screen, scrolling, fixed size.
fn shot_modes() -> &'static [u8] {
    if cfg!(target_os = "macos") {
        &[0, 2, 3, 4]
    } else {
        &[0, 2, 4]
    }
}

fn paint_menu(ui: &mut egui::Ui, caps: &mut CapturePrefs, menu: &mut u8, anchor: Pos2) {
    let (id, items): (u8, Vec<String>) = match *menu {
        1 => (
            1,
            shot_modes()
                .iter()
                .map(|&mode| match mode {
                    2 => "Full screen",
                    3 => "Scrolling",
                    4 => "Fixed size",
                    _ => "Region",
                }.to_string())
                .collect(),
        ),
        2 => (2, ["None", "Border", "Shadow", "Torn edge"].map(str::to_string).to_vec()),
        3 => (3, ["None", "Clipboard", "Folder"].map(str::to_string).to_vec()),
        4 => (4, ["3 seconds", "5 seconds", "10 seconds"].map(str::to_string).to_vec()),
        6 => (6, ["Editor", "Don't open"].map(str::to_string).to_vec()),
        5 => (5, caps.presets.iter().map(|p| p.name.clone()).collect()),
        _ => return,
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
        let on = match id {
            1 => caps.selection == shot_modes()[i],
            2 => caps.effect == i as u8,
            3 => caps.share == i as u8,
            4 => caps.delay_on && caps.delay_secs == [3, 5, 10][i],
            6 => caps.open_in == i as u8,
            _ => false,
        };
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
                1 => caps.selection = shot_modes()[i],
                2 => caps.effect = i as u8,
                3 => caps.share = i as u8,
                4 => {
                    caps.delay_on = true;
                    caps.delay_secs = [3, 5, 10][i];
                }
                6 => caps.open_in = i as u8,
                5 => caps.apply_preset(i),
                _ => {}
            }
            *menu = 0;
        }
    }
}

fn footer(ui: &mut egui::Ui, bar: Rect, caps: &mut CapturePrefs, menu: &mut u8, editor: &mut bool) -> Option<Pos2> {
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
        *menu = if *menu == 5 { 0 } else { 5 };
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
        *menu = 0;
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
    (*menu == 5).then_some(presets.left_bottom())
}
