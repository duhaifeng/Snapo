//! A borderless capture panel: modes, options, and one record button.
//! Colours, type and spacing all come from the theme tokens.

use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2};

use crate::capture_prefs::CapturePrefs;
use crate::model::CaptureMode;
use crate::state::App;
use crate::ui::{self, icons::Icon};

const PANEL_W: f32 = 724.0;
const PANEL_H: f32 = 206.0;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    if app.screenshot.is_some() || !app.capture_open || app.video_job.is_some() {
        return;
    }
    if app.overlay.open || (app.arm_capture && app.overlay.countdown <= 0.0) {
        return;
    }
    let mut caps = app.caps.clone();
    let mut menu = app.cap_menu;
    let mut more = app.cap_more;
    let mut mode = app.capture_mode;
    let mut begin = false;
    let mut closed = false;
    let mut editor = false;
    let mut preferences = false;
    let mut builder = egui::ViewportBuilder::default()
        .with_title("Capture")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size([PANEL_W, PANEL_H]);
    if app.capture_pin {
        let width = ui.input(|i| i.viewport().monitor_size).map(|s| s.x).unwrap_or(1440.0);
        let fallback = egui::pos2(((width - PANEL_W) * 0.5).max(ui::S8), ui::S24 + ui::S12);
        builder = builder.with_position(app.capture_pos.unwrap_or(fallback));
    }
    let ctx = ui.ctx().clone();
    let mut seen = None;
    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of("snapwise-capture-panel"),
        builder,
        |ui, _| {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Transparent(true));
            if let Some(rect) = ui.input(|i| i.viewport().outer_rect) {
                seen = Some(rect.min);
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested()) {
                closed = true;
            }
            let full = ui.max_rect();
            paint_panel(ui, full, &mut caps, &mut menu, &mut more, &mut mode, &mut begin, &mut closed, &mut editor, &mut preferences);
        },
    );
    if let Some(pos) = seen {
        app.capture_pos = Some(pos);
        app.capture_pin = false;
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
    app.cap_more = more;
    app.capture_mode = mode;
    if changed && app.persist {
        app.caps.save();
    }
    if closed {
        app.capture_open = false;
        app.cap_menu = 0;
    }
    if editor {
        app.capture_open = false;
        app.tab = crate::model::Tab::Editor;
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    if preferences {
        app.prefs_open = true;
    }
    if begin {
        app.capture_open = false;
        app.begin_capture();
    }
}

fn paint_panel(
    ui: &mut egui::Ui,
    full: Rect,
    caps: &mut CapturePrefs,
    menu: &mut u8,
    more: &mut bool,
    mode: &mut CaptureMode,
    begin: &mut bool,
    closed: &mut bool,
    editor: &mut bool,
    preferences: &mut bool,
) {
    let body = full;
    let p = ui.painter();
    p.rect_filled(body, ui::R12, ui::header());
    let bg = ui.interact(body, Id::unique("cap-drag"), Sense::drag());
    if bg.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    let rail = Rect::from_min_size(body.min, Vec2::new(94.0, body.height() - 40.0));
    let bar = Rect::from_min_max(Pos2::new(body.left(), body.bottom() - 40.0), body.max);
    p.rect_filled(bar, egui::CornerRadius { sw: 12, se: 12, ..Default::default() }, ui::chrome());
    p.rect_stroke(body, ui::R12, Stroke::new(1.0, ui::frame_outer()), egui::StrokeKind::Inside);
    p.hline(bar.x_range(), bar.top(), Stroke::new(1.0, ui::line()));
    for x in [rail.right(), body.right() - 132.0] {
        p.vline(x, body.top() + 16.0..=bar.top() - 16.0, Stroke::new(1.0, ui::line()));
    }
    draw_modes(ui, rail, mode);
    let button = draw_record(ui, body, bar, *mode);
    if button.clicked() {
        *begin = true;
    }
    let content = Rect::from_min_max(
        rail.right_top() + Vec2::new(ui::S12, 15.0),
        Pos2::new(body.right() - 132.0, bar.top() - 15.0),
    );
    match mode {
        CaptureMode::Video => video_column(ui, content, caps, menu),
        CaptureMode::Image | CaptureMode::Scroll => image_column(ui, content, caps, menu),
        CaptureMode::AllInOne => all_column(ui, content, caps, menu, more),
    }
    draw_bar(ui, bar, caps, menu, editor, preferences);
    let close = Rect::from_center_size(body.right_top() + Vec2::new(-18.0, 17.0), Vec2::splat(22.0));
    let close_hit = ui.interact(close, Id::unique("cap-close"), Sense::click());
    ui::control(ui.painter(), close, &close_hit, false);
    crate::ui::icons::paint(ui.painter(), close.shrink(3.0), Icon::Close, ui::label());
    if close_hit.on_hover_text("Close capture panel").clicked() {
        *closed = true;
    }
    let reset = Rect::from_center_size(bar.left_center() + Vec2::new(185.0, 0.0), Vec2::splat(22.0));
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
    paint_menu(ui, caps, menu, Pos2::new(body.left() + 96.0, body.top() + ui::S4));
}

fn draw_modes(ui: &mut egui::Ui, rail: Rect, mode: &mut CaptureMode) {
    let rows = [
        (CaptureMode::AllInOne, Icon::Radio),
        (CaptureMode::Image, Icon::Camera),
        (CaptureMode::Video, Icon::Video),
    ];
    let rail = rail.shrink(6.0);
    let h = rail.height() / 3.0;
    for (i, (kind, icon)) in rows.iter().enumerate() {
        let rect = Rect::from_min_size(rail.min + Vec2::new(0.0, i as f32 * h), Vec2::new(rail.width(), h));
        let on = *mode == *kind || (*kind == CaptureMode::Image && *mode == CaptureMode::Scroll);
        let hit = ui.interact(rect, Id::unique(("cap-mode", i)), Sense::click());
        ui::control(ui.painter(), rect.shrink(1.0), &hit, on);
        let color = if on { ui::select() } else { ui::text_body() };
        crate::ui::icons::paint(
            ui.painter(),
            Rect::from_center_size(rect.center() + Vec2::new(0.0, -8.0), Vec2::splat(20.0)),
            *icon,
            color,
        );
        ui.painter().text(
            rect.center() + Vec2::new(0.0, 11.0),
            Align2::CENTER_CENTER,
            kind.label(),
            FontId::new(ui::T11, egui::FontFamily::Proportional),
            color,
        );
        if hit.clicked() {
            *mode = *kind;
        }
    }
}

fn draw_record(ui: &mut egui::Ui, body: Rect, bar: Rect, mode: CaptureMode) -> egui::Response {
    let radius = 39.0;
    let center = Pos2::new(body.right() - 66.0, bar.top() - 93.0);
    let rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    let hit = ui.interact(rect, Id::unique("cap-go"), Sense::click());
    let drawn = if hit.is_pointer_button_down_on() { radius - 2.0 } else { radius };
    ui.painter().circle_filled(center, radius + 6.0, ui::record().gamma_multiply(if hit.hovered() { 0.34 } else { 0.16 }));
    ui.painter().circle_filled(center, drawn, ui::record());
    ui.painter().circle_stroke(center, drawn, Stroke::new(1.0, ui::record_ring()));
    let icon = if mode == CaptureMode::Video { Icon::Video } else { Icon::Capture };
    crate::ui::icons::paint(ui.painter(), Rect::from_center_size(center - Vec2::new(0.0, 10.0), Vec2::splat(22.0)), icon, ui::on_accent());
    ui.painter().text(center + Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, "Capture", ui::strong(13.0), ui::on_accent());
    keycaps(ui, Pos2::new(center.x, center.y + 63.0));
    hit
}

fn keycaps(ui: &egui::Ui, center: Pos2) {
    if !cfg!(target_os = "macos") {
        ui.painter().text(center, Align2::CENTER_CENTER, "Ctrl + Shift + S", FontId::proportional(12.0), ui::label());
        return;
    }
    let mut x = center.x - 20.0;
    for slot in [Some(Icon::Command), Some(Icon::ArrowUp), None] {
        let rect = Rect::from_center_size(Pos2::new(x, center.y), Vec2::new(16.0, 16.0));
        ui.painter().rect_filled(rect, ui::R4, ui::surface_3());
        ui.painter().rect_stroke(rect, ui::R4, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
        if let Some(icon) = slot {
            crate::ui::icons::paint(ui.painter(), rect.shrink(2.0), icon, ui::text_strong());
        } else {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "S", FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text_strong());
        }
        x += 20.0;
    }
}

fn all_column(ui: &mut egui::Ui, area: Rect, caps: &mut CapturePrefs, menu: &mut u8, more: &mut bool) {
    let button = Rect::from_center_size(area.min + Vec2::new(140.0, 118.0), Vec2::new(148.0, 26.0));
    let hit = ui.interact(button, Id::unique("cap-more"), Sense::click());
    ui::control(ui.painter(), button, &hit, *more);
    ui.painter().text(button.center(), Align2::CENTER_CENTER, if *more { "Fewer options" } else { "More options" }, FontId::proportional(13.0), ui::select());
    if hit.clicked() {
        *more = !*more;
    }
    if *more {
        image_column(ui, area, caps, menu);
    } else {
        let col = Rect::from_min_max(Pos2::new(area.left() + area.width() * 0.56 + ui::S8, area.top()), area.max);
        let at = area.min + Vec2::new(28.0, 33.0);
        ui.painter().text(at, Align2::LEFT_CENTER, "All-in-One", ui::strong(19.0), ui::text_strong());
        let summary = format!("Selection: {}   ·   Share: {}", caps.selection_label(), caps.share_label());
        ui.painter().text(at + Vec2::new(0.0, 28.0), Align2::LEFT_CENTER, summary, FontId::proportional(12.0), ui::label());
        toggle_row(ui, col, 0.0, "Preview in editor", &mut caps.preview, true, "");
        toggle_row(ui, col, 1.0, "Copy to clipboard", &mut caps.copy, true, "");
        toggle_row(ui, col, 2.0, "Cursor", &mut caps.cursor, true, "Include the pointer in the picture.");
        delay_row(ui, col, 3.0, caps, menu);
    }
}

fn image_column(ui: &mut egui::Ui, area: Rect, caps: &mut CapturePrefs, menu: &mut u8) {
    let left = Rect::from_min_size(area.min, Vec2::new(area.width() * 0.56, area.height()));
    let right = Rect::from_min_size(area.min + Vec2::new(left.width() + ui::S8, 0.0), Vec2::new(area.width() - left.width() - ui::S8, area.height()));
    field(ui, left, 0.0, "Selection", caps.selection_label(), 1, menu);
    field(ui, left, 1.0, "Effects", caps.effect_label(), 2, menu);
    field(ui, left, 2.0, "Share", caps.share_label(), 3, menu);
    toggle_row(ui, right, 0.0, "Preview in editor", &mut caps.preview, true, "");
    toggle_row(ui, right, 1.0, "Copy to clipboard", &mut caps.copy, true, "");
    toggle_row(ui, right, 2.0, "Cursor", &mut caps.cursor, true, "Include the pointer in the picture.");
    delay_row(ui, right, 3.0, caps, menu);
}

fn video_column(ui: &mut egui::Ui, area: Rect, caps: &mut CapturePrefs, menu: &mut u8) {
    let left = Rect::from_min_size(area.min, Vec2::new(area.width() * 0.52, area.height()));
    let right = Rect::from_min_size(area.min + Vec2::new(left.width() + ui::S8, 0.0), Vec2::new(area.width() - left.width() - ui::S8, area.height()));
    field(ui, left, 0.0, "Open in", caps.open_label(), 6, menu);
    field(ui, left, 1.0, "Selection", caps.selection_label(), 1, menu);
    field(ui, left, 2.0, "Share", caps.share_label(), 3, menu);
    let mut camera = false;
    toggle_row(ui, left, 3.0, "Camera", &mut camera, false, "A camera picture is not available in this build.");
    let mut draw = false;
    toggle_row(ui, right, 0.0, "Screen draw", &mut draw, false, "Drawing on the screen while recording is not available.");
    toggle_row(ui, right, 1.0, "Cursor", &mut caps.cursor, true, "Include the pointer in the picture.");
    let mut mic = false;
    toggle_row(ui, right, 2.0, "Microphone", &mut mic, false, "Microphone audio is not recorded.");
    let mut audio = false;
    toggle_row(ui, right, 3.0, "System audio", &mut audio, false, "System audio is not recorded.");
}

fn field(ui: &mut egui::Ui, area: Rect, row: f32, label: &str, value: &str, id: u8, menu: &mut u8) {
    let y = area.top() + row * 35.0;
    ui.painter().text(Pos2::new(area.left() + 76.0, y + 13.0), Align2::RIGHT_CENTER, label, FontId::new(ui::T13, egui::FontFamily::Proportional), ui::text_muted());
    let gear_w = if id == 1 { 26.0 + ui::S8 } else { 0.0 };
    let box_r = Rect::from_min_size(
        Pos2::new(area.left() + 76.0 + ui::S12, y),
        Vec2::new((area.width() - 76.0 - ui::S12 - gear_w).max(64.0), 26.0),
    );
    let hit = ui.interact(box_r, Id::unique(("cap-field", id, row as u8)), Sense::click());
    ui.painter().rect_filled(box_r, ui::R8, if hit.hovered() { ui::surface_4() } else { ui::surface_3() });
    ui.painter().text(box_r.left_center() + Vec2::new(ui::S8, 0.0), Align2::LEFT_CENTER, value, FontId::new(ui::T12, egui::FontFamily::Proportional), ui::text_body());
    crate::ui::icons::paint(ui.painter(), Rect::from_center_size(box_r.right_center() + Vec2::new(-10.0, 0.0), Vec2::splat(12.0)), Icon::Chevron, ui::text_muted());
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
}

fn toggle_row(ui: &mut egui::Ui, area: Rect, row: f32, label: &str, on: &mut bool, enabled: bool, why: &str) {
    let y = area.top() + row * 35.0;
    let label_c = if enabled { ui::text_body() } else { ui::text_faint() };
    ui.painter().text(Pos2::new(area.left() + ui::S16, y + 13.0), Align2::LEFT_CENTER, label, FontId::new(ui::T13, egui::FontFamily::Proportional), label_c);
    let track = Rect::from_min_size(Pos2::new(area.right() - ui::S16 - 34.0, y + 3.0), Vec2::new(34.0, 20.0));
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

fn delay_row(ui: &mut egui::Ui, area: Rect, row: f32, caps: &mut CapturePrefs, menu: &mut u8) {
    let delay_label = if caps.delay_on {
        format!("{} s delay", caps.delay_secs)
    } else {
        "Time delay".to_string()
    };
    toggle_row(ui, area, row, &delay_label, &mut caps.delay_on, true, "");
    let y = area.top() + row * 35.0;
    let chevron = Rect::from_center_size(Pos2::new(area.right() - ui::S16 - 34.0 - 12.0, y + 13.0), Vec2::splat(16.0));
    let hit = ui.interact(chevron, Id::unique("cap-delay-more"), Sense::click());
    crate::ui::icons::paint(ui.painter(), chevron, Icon::Chevron, ui::text_faint());
    if hit.clicked() {
        *menu = if *menu == 4 { 0 } else { 4 };
    }
}

fn paint_menu(ui: &mut egui::Ui, caps: &mut CapturePrefs, menu: &mut u8, anchor: Pos2) {
    let (id, items): (u8, Vec<String>) = match *menu {
        1 => (1, ["Region", "Window", "Full screen", "Scrolling", "Fixed size"].map(str::to_string).to_vec()),
        2 => (2, ["None", "Border", "Shadow", "Torn edge"].map(str::to_string).to_vec()),
        3 => (3, ["None", "Clipboard", "Folder"].map(str::to_string).to_vec()),
        4 => (4, ["3 seconds", "5 seconds", "10 seconds"].map(str::to_string).to_vec()),
        6 => (6, ["Editor", "Don't open"].map(str::to_string).to_vec()),
        5 => (5, caps.presets.iter().map(|p| p.name.clone()).collect()),
        _ => return,
    };
    let h = items.len() as f32 * 28.0 + ui::S8;
    let rect = Rect::from_min_size(anchor + Vec2::new(0.0, ui::S4), Vec2::new(180.0, h.max(28.0)));
    ui::shadow(ui.painter(), rect, 8);
    ui.painter().rect_filled(rect, ui::R8, ui::popup());
    ui.painter().rect_stroke(rect, ui::R8, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
    if items.is_empty() {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "No presets yet", FontId::new(ui::T12, egui::FontFamily::Proportional), ui::text_faint());
        return;
    }
    for (i, label) in items.iter().enumerate() {
        let row = Rect::from_min_size(rect.min + Vec2::new(ui::S4, ui::S4 + i as f32 * 28.0), Vec2::new(rect.width() - ui::S8, 26.0));
        let hit = ui.interact(row, Id::unique(("cap-item", id, i)), Sense::click());
        if hit.hovered() {
            ui.painter().rect_filled(row, ui::R4, ui::surface_3());
        }
        ui.painter().text(row.left_center() + Vec2::new(ui::S8, 0.0), Align2::LEFT_CENTER, label, FontId::new(ui::T12, egui::FontFamily::Proportional), ui::text_body());
        if hit.clicked() {
            match id {
                1 => caps.selection = i as u8,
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

fn draw_bar(ui: &mut egui::Ui, bar: Rect, caps: &mut CapturePrefs, menu: &mut u8, editor: &mut bool, preferences: &mut bool) {
    let presets = Rect::from_min_size(bar.min + Vec2::new(ui::S12, 4.0), Vec2::new(120.0, 28.0));
    let hit = ui.interact(presets, Id::unique("cap-presets"), Sense::click());
    if hit.hovered() {
        ui.painter().rect_filled(presets, ui::R4, ui::surface_3());
    }
    crate::ui::icons::paint(ui.painter(), Rect::from_center_size(presets.left_center() + Vec2::new(10.0, 0.0), Vec2::splat(ui::ICON_SM)), Icon::Sliders, ui::text_body());
    ui.painter().text(presets.left_center() + Vec2::new(24.0, 0.0), Align2::LEFT_CENTER, "Presets", FontId::new(ui::T12, egui::FontFamily::Proportional), ui::text_body());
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
    let mark = Rect::from_center_size(bar.center() + Vec2::new(-34.0, 0.0), Vec2::splat(14.0));
    crate::brand::paint(ui.painter(), mark, Color32::WHITE);
    ui.painter().text(mark.right_center() + Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, crate::brand::NAME, FontId::new(ui::T12, egui::FontFamily::Proportional), ui::text_faint());
    let open = Rect::from_min_size(Pos2::new(bar.right() - 168.0, bar.top() + 4.0), Vec2::new(120.0, 28.0));
    let open_hit = ui.interact(open, Id::unique("cap-editor"), Sense::click());
    if open_hit.hovered() {
        ui.painter().rect_filled(open, ui::R4, ui::surface_3());
    }
    crate::ui::icons::paint(ui.painter(), Rect::from_center_size(open.left_center() + Vec2::new(12.0, 0.0), Vec2::splat(ui::ICON_SM)), Icon::Pencil, ui::text_body());
    ui.painter().text(open.left_center() + Vec2::new(26.0, 0.0), Align2::LEFT_CENTER, "Open Editor", FontId::new(ui::T12, egui::FontFamily::Proportional), ui::text_body());
    if open_hit.clicked() {
        *editor = true;
    }
    ui.painter().line_segment([Pos2::new(bar.right() - 40.0, bar.top() + 8.0), Pos2::new(bar.right() - 40.0, bar.bottom() - 8.0)], Stroke::new(1.0, ui::line()));
    let gear = Rect::from_center_size(Pos2::new(bar.right() - 20.0, bar.center().y), Vec2::splat(22.0));
    let gear_hit = ui.interact(gear, Id::unique("cap-gear"), Sense::click());
    if gear_hit.hovered() {
        ui.painter().circle_filled(gear.center(), 12.0, ui::surface_3());
    }
    crate::ui::icons::paint(ui.painter(), gear.shrink(3.0), Icon::Gear, ui::text_body());
    gear_hit.clone().on_hover_text("Preferences");
    if gear_hit.clicked() {
        *preferences = true;
    }
}
