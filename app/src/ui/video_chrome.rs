//! The selection bar and the recording bar. Neither window covers the recorded pixels.

use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Vec2, ViewportId};

use crate::state::App;
use crate::ui::{self, icons, icons::Icon};
use crate::video_edit::{self, Phase, SizeFields, SizeKey};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    if app.screenshot.is_some() {
        return;
    }
    let Some(job) = app.video_job.as_ref() else {
        return;
    };
    if matches!(job.flow.phase, Phase::Recording | Phase::Paused) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
    } else {
        ui.ctx().request_repaint();
    }
    for index in 0..4 {
        ui.ctx().send_viewport_cmd_to(
            ViewportId::from_hash_of(("snapo-overlay", index as u32)),
            egui::ViewportCommand::Close,
        );
    }
    let phase = job.flow.phase;
    let points = job.points;
    let shown = job.shown;
    let countdown = job.flow.countdown.ceil().max(1.0) as i32;
    let confirm = job.confirm_discard;
    let cursor = job.cursor;
    let width_text = job.width_text.clone();
    let height_text = job.height_text.clone();
    let screen = ui.input(|i| i.viewport().monitor_size).unwrap_or(Vec2::new(1920.0, 1080.0));
    let screen_h = screen.y;
    let ctx = ui.ctx().clone();
    if phase != Phase::Countdown {
        ctx.send_viewport_cmd_to(ViewportId::from_hash_of("snapo-countdown"), egui::ViewportCommand::Close);
    }

    if windows_follow_position() {
        if matches!(phase, Phase::Ready | Phase::Countdown) {
            outline(&ctx, points, phase == Phase::Countdown);
        } else if matches!(phase, Phase::Recording | Phase::Paused) {
            strips(&ctx, points);
        }
        if phase == Phase::Countdown {
            number(&ctx, points, countdown);
        }
    }

    let mut record = false;
    let mut pause = false;
    let mut resume = false;
    let mut stop = false;
    let mut cancel = false;
    let mut reset = false;
    let mut still = false;
    let mut editor = false;
    let mut toggle_cursor = false;
    let mut fields = SizeFields::new(points[2], points[3]);
    fields.width = width_text;
    fields.height = height_text;
    fields.which = job.armed;
    fields.fresh = job.fresh;
    let mut edited = points;

    // Wayland drops the requested position, so the floating bar never sits on the
    // selection. It comes up under the editor instead. Draw it in this window.
    if !windows_follow_position() {
        close_floating(&ctx);
        dock_bar(
            ui,
            phase,
            points,
            shown,
            confirm,
            cursor,
            countdown,
            &mut fields,
            &mut edited,
            [screen.x, screen.y],
            &mut record,
            &mut pause,
            &mut resume,
            &mut stop,
            &mut cancel,
            &mut reset,
            &mut still,
            &mut editor,
            &mut toggle_cursor,
        );
    } else if matches!(phase, Phase::Ready) {
        let origin = video_edit::bar_origin(points, [520.0, 64.0], screen_h);
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("snapo-video-bar"),
            egui::ViewportBuilder::default()
                .with_title("Video")
                .with_inner_size([520.0, 64.0])
                .with_position(egui::pos2(origin[0], origin[1]))
                .with_always_on_top()
                .with_decorations(false)
                .with_transparent(false)
                .with_mouse_passthrough(false)
                .with_has_shadow(false)
                .with_resizable(false),
            |ui, _| ready_bar(ui, &mut fields, &mut edited, [screen.x, screen.y], cursor, true, &mut record, &mut toggle_cursor, &mut still, &mut reset, &mut cancel, &mut editor),
        );
    } else if matches!(phase, Phase::Recording | Phase::Paused) {
        let origin = video_edit::bar_origin(points, [360.0, 48.0], screen_h);
        let paused = phase == Phase::Paused;
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("snapo-video-bar"),
            egui::ViewportBuilder::default()
                .with_title("Recording")
                .with_inner_size([360.0, 48.0])
                .with_position(egui::pos2(origin[0], origin[1]))
                .with_always_on_top()
                .with_decorations(false)
                .with_transparent(false)
                .with_mouse_passthrough(false)
                .with_has_shadow(false)
                .with_resizable(false),
            |ui, _| record_bar(ui, shown, paused, confirm, &mut pause, &mut resume, &mut stop, &mut cancel),
        );
    }

    read_size_keys(ui, &mut fields, &mut edited, [screen.x, screen.y]);
    let Some(job) = app.video_job.as_mut() else {
        return;
    };
    job.points = edited;
    job.width_text = fields.width;
    job.height_text = fields.height;
    job.armed = fields.which;
    job.fresh = fields.fresh;
    if toggle_cursor {
        job.cursor = !job.cursor;
    }
    if record {
        job.flow.record();
    }
    let space = ui.input(|i| i.key_pressed(egui::Key::Space));
    let was = job.flow.phase;
    if pause || (space && was == Phase::Recording) {
        job.flow.pause();
    } else if resume || (space && was == Phase::Paused) {
        job.flow.resume();
    }
    if stop {
        job.flow.stop();
    }
    if editor {
        job.flow.cancel();
    }
    if reset {
        job.reselect = true;
        job.flow.cancel();
    }
    if still {
        job.still = true;
        job.flow.cancel();
    }
    if cancel {
        if job.confirm_discard || job.flow.phase == Phase::Ready {
            job.flow.cancel();
        } else {
            job.confirm_discard = true;
        }
    }
}

/// The bar for a scrolling capture. The user scrolls the selected area in the
/// app underneath, so nothing here covers it: a frame sits just outside the
/// selection and the bar sits below it (or above, near the screen edge).
pub fn show_scroll(app: &mut App, ui: &mut egui::Ui) {
    if app.screenshot.is_some() {
        return;
    }
    let Some(job) = app.scroll_job.as_ref() else {
        return;
    };
    let points = job.points;
    let stitching = job.stitching;
    let lost = job.lost;
    let label = if stitching {
        format!("Stitching {} views…", job.frames)
    } else if lost {
        format!("{} views  ·  too fast, scroll back up", job.frames)
    } else if job.frames <= 1 {
        "Scroll the area, then click Done".to_string()
    } else {
        format!("{} views  ·  ~{} px tall", job.frames, job.est_height)
    };
    let ctx = ui.ctx().clone();
    let screen = ui.input(|i| i.viewport().monitor_size).unwrap_or(Vec2::new(1920.0, 1080.0));
    if windows_follow_position() {
        strips(&ctx, points);
    }
    let size = [396.0, 48.0];
    let origin = if windows_follow_position() {
        let mut o = video_edit::bar_origin(points, size, screen.y);
        o[0] = o[0].clamp(8.0, (screen.x - size[0] - 8.0).max(8.0));
        o
    } else {
        [(screen.x - size[0] - 20.0).max(8.0), 28.0]
    };
    let mut done = false;
    let mut cancel = false;
    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("snapo-scrolling"),
        egui::ViewportBuilder::default()
            .with_title("Scrolling")
            .with_inner_size(size)
            .with_position(egui::pos2(origin[0], origin[1]))
            .with_always_on_top()
            .with_decorations(false)
            .with_transparent(false)
            .with_has_shadow(false)
            .with_resizable(false),
        |ui, _| {
            let bar = ui.max_rect().shrink(4.0);
            ui.painter().rect_filled(bar, ui::R12, ui::surface_0());
            let color = if lost && !stitching { ui::record() } else { ui::text() };
            ui.painter().text(bar.left_center() + Vec2::new(12.0, 0.0), Align2::LEFT_CENTER, &label, FontId::new(ui::T13, egui::FontFamily::Proportional), color);
            let done_rect = Rect::from_min_size(bar.right_top() + Vec2::new(-132.0, 6.0), Vec2::new(60.0, 28.0));
            let cancel_rect = Rect::from_min_size(bar.right_top() + Vec2::new(-66.0, 6.0), Vec2::new(60.0, 28.0));
            if !stitching {
                text_button(ui, done_rect, "Done", true, &mut done);
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = true;
                }
            }
            text_button(ui, cancel_rect, "Cancel", false, &mut cancel);
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
        },
    );
    if let Some(job) = app.scroll_job.as_mut() {
        job.finish |= done;
        job.cancel |= cancel;
    }
}

fn text_button(ui: &mut egui::Ui, rect: Rect, label: &str, primary: bool, flag: &mut bool) {
    let hit = ui.interact(rect, Id::unique(("scroll-btn", label)), Sense::click());
    let fill = match (primary, hit.hovered()) {
        (true, true) => ui::accent().gamma_multiply(0.85),
        (true, false) => ui::accent(),
        (false, true) => ui::surface_3(),
        (false, false) => ui::surface_2(),
    };
    ui.painter().rect_filled(rect, ui::R8, fill);
    let ink = if primary { Color32::WHITE } else { ui::text() };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::new(ui::T13, egui::FontFamily::Proportional), ink);
    // Same as the icon buttons: a click on an always-on-top bar can arrive as press and release in one frame.
    let released = ui.input(|i| {
        i.events.iter().any(|ev| matches!(ev, egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, .. } if rect.contains(*pos)))
    });
    if hit.clicked() || released {
        *flag = true;
    }
}

fn outline(ctx: &egui::Context, points: [f32; 4], countdown: bool) {
    strips(ctx, points);
    if countdown {
        return;
    }
    let handles = [
        (points[0] - 8.0, points[1] - 8.0),
        (points[0] + points[2] * 0.5 - 4.0, points[1] - 8.0),
        (points[0] + points[2], points[1] - 8.0),
        (points[0] + points[2], points[1] + points[3] * 0.5 - 4.0),
        (points[0] + points[2], points[1] + points[3]),
        (points[0] + points[2] * 0.5 - 4.0, points[1] + points[3]),
        (points[0] - 8.0, points[1] + points[3]),
        (points[0] - 8.0, points[1] + points[3] * 0.5 - 4.0),
    ];
    for (i, (x, y)) in handles.iter().enumerate() {
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of(("snapo-handle", i)),
            egui::ViewportBuilder::default()
                .with_title("Handle")
                .with_position(egui::pos2(*x, *y))
                .with_inner_size([8.0, 8.0])
                .with_always_on_top()
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false),
            |ui, _| {
                ui.painter().rect_filled(ui.max_rect(), 1.0, ui::surface_1());
            },
        );
    }
}

pub(super) fn strips(ctx: &egui::Context, points: [f32; 4]) {
    let edges = [
        (points[0] - 3.0, points[1] - 3.0, points[2] + 6.0, 3.0),
        (points[0] - 3.0, points[1] + points[3], points[2] + 6.0, 3.0),
        (points[0] - 3.0, points[1], 3.0, points[3]),
        (points[0] + points[2], points[1], 3.0, points[3]),
    ];
    for (i, (x, y, w, h)) in edges.iter().enumerate() {
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of(("snapo-edge", i)),
            egui::ViewportBuilder::default()
                .with_title("Edge")
                .with_position(egui::pos2(*x, *y))
                .with_inner_size([*w, *h])
                .with_always_on_top()
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false),
            |ui, _| {
                ui.painter().rect_filled(ui.max_rect(), 0.0, ui::accent());
            },
        );
    }
}

fn number(ctx: &egui::Context, points: [f32; 4], n: i32) {
    let size = ui::COUNT_BOX;
    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("snapo-countdown"),
        egui::ViewportBuilder::default()
            .with_title("Countdown")
            .with_position(egui::pos2(points[0] + points[2] * 0.5 - size * 0.5, points[1] + points[3] * 0.5 - size * 0.5))
            .with_inner_size([size, size])
            .with_always_on_top()
            .with_decorations(false)
            .with_transparent(true)
            .with_has_shadow(false)
            .with_resizable(false),
        |ui, _| {
            // The shared GL window only keeps the transparent pixels when the child asks each frame.
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Transparent(true));
            let center = ui.max_rect().center();
            ui.painter().circle_filled(center, size * 0.42, Color32::from_rgb(20, 22, 22));
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                n.to_string(),
                FontId::new(ui::T_DISPLAY, egui::FontFamily::Proportional),
                ui::text_strong(),
            );
        },
    );
}

fn windows_follow_position() -> bool {
    ui::windows_can_move()
}

fn close_floating(ctx: &egui::Context) {
    ctx.send_viewport_cmd_to(ViewportId::from_hash_of("snapo-video-bar"), egui::ViewportCommand::Close);
    ctx.send_viewport_cmd_to(ViewportId::from_hash_of("snapo-countdown"), egui::ViewportCommand::Close);
    for index in 0..4 {
        ctx.send_viewport_cmd_to(ViewportId::from_hash_of(("snapo-edge", index)), egui::ViewportCommand::Close);
    }
    for index in 0..8 {
        ctx.send_viewport_cmd_to(ViewportId::from_hash_of(("snapo-handle", index)), egui::ViewportCommand::Close);
    }
}

fn dock_bar(
    ui: &mut egui::Ui,
    phase: Phase,
    points: [f32; 4],
    shown: f64,
    confirm: bool,
    cursor: bool,
    countdown: i32,
    fields: &mut SizeFields,
    edited: &mut [f32; 4],
    display: [f32; 2],
    record: &mut bool,
    pause: &mut bool,
    resume: &mut bool,
    stop: &mut bool,
    cancel: &mut bool,
    reset: &mut bool,
    still: &mut bool,
    editor: &mut bool,
    toggle_cursor: &mut bool,
) {
    let screen = ui.max_rect();
    if phase == Phase::Countdown {
        let center = screen.center();
        let size = ui::COUNT_BOX;
        ui.painter().circle_filled(center, size * 0.42, Color32::from_rgb(20, 22, 22));
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            countdown.to_string(),
            FontId::new(ui::T_DISPLAY, egui::FontFamily::Proportional),
            ui::text_strong(),
        );
        return;
    }
    let (w, h) = if phase == Phase::Ready {
        (520.0, 64.0)
    } else {
        (360.0, 48.0)
    };
    let y = (screen.bottom() - ui::STATUS_H - ui::TRAY_H - h - 12.0).max(screen.top() + ui::TITLE_H + ui::TOOLBAR_H);
    let origin = Pos2::new((screen.center().x - w * 0.5).max(screen.left() + 8.0), y);
    let rect = Rect::from_min_size(origin, Vec2::new(w, h));
    ui.painter().rect_filled(rect.expand(8.0), ui::R12, Color32::from_black_alpha(180));
    let note = format!("{:.0} × {:.0}", points[2], points[3]);
    ui.painter().text(
        Pos2::new(rect.left(), rect.top() - 8.0),
        Align2::LEFT_BOTTOM,
        note,
        FontId::new(ui::T13, egui::FontFamily::Proportional),
        ui::text_strong(),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        if phase == Phase::Ready {
            ready_bar(ui, fields, edited, display, cursor, false, record, toggle_cursor, still, reset, cancel, editor);
        } else if matches!(phase, Phase::Recording | Phase::Paused) {
            record_bar(ui, shown, phase == Phase::Paused, confirm, pause, resume, stop, cancel);
        }
    });
}

fn ready_bar(
    ui: &mut egui::Ui,
    fields: &mut SizeFields,
    region: &mut [f32; 4],
    display: [f32; 2],
    cursor: bool,
    read_keys: bool,
    record: &mut bool,
    toggle_cursor: &mut bool,
    still: &mut bool,
    reset: &mut bool,
    cancel: &mut bool,
    editor: &mut bool,
) {
    if read_keys {
        read_size_keys(ui, fields, region, display);
    }
    let bar = ui.max_rect();
    let open = Rect::from_min_size(bar.min + Vec2::new(4.0, 16.0), Vec2::new(72.0, 32.0));
    ui.painter().rect_filled(open, ui::R8, ui::surface_3());
    ui.painter().text(open.center(), Align2::CENTER_CENTER, "Open editor", FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text());
    if ui.interact(open, Id::unique("vid-open"), Sense::click()).clicked() {
        *editor = true;
    }
    let body = Rect::from_min_size(bar.min + Vec2::new(82.0, 8.0), Vec2::new(bar.width() - 86.0, 48.0));
    ui.painter().rect_filled(body, ui::R12, ui::surface_0());
    let rec = Rect::from_min_size(body.min + Vec2::new(8.0, 6.0), Vec2::splat(36.0));
    ui.painter().rect_filled(rec, ui::R8, ui::record());
    ui.painter().circle_filled(rec.center(), 6.0, Color32::WHITE);
    if ui.interact(rec, Id::unique("vid-rec"), Sense::click()).clicked() {
        *record = true;
    }
    mini_toggle(ui, body.min + Vec2::new(52.0, 6.0), Icon::Move, cursor, true, "Include the pointer.", toggle_cursor);
    let mut ignored = false;
    mini_toggle(ui, body.min + Vec2::new(52.0, 26.0), Icon::Camera, false, false, "A camera picture is not available in this build.", &mut ignored);
    mini_toggle(ui, body.min + Vec2::new(120.0, 6.0), Icon::Speaker, false, false, "System audio stays off. The screen recorder this build uses has no switch for it.", &mut ignored);
    mini_toggle(ui, body.min + Vec2::new(120.0, 26.0), Icon::Mic, false, false, "The microphone stays off. This build does not open it.", &mut ignored);
    if number_box(ui, body.min + Vec2::new(196.0, 12.0), &fields.width, fields.which == 1) {
        fields.which = 1;
        fields.fresh = true;
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    ui.painter().text(body.min + Vec2::new(256.0, 22.0), Align2::LEFT_CENTER, "×", FontId::new(ui::T13, egui::FontFamily::Proportional), ui::text_muted());
    if number_box(ui, body.min + Vec2::new(270.0, 12.0), &fields.height, fields.which == 2) {
        fields.which = 2;
        fields.fresh = true;
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    icon_button(ui, body.min + Vec2::new(340.0, 10.0), Icon::Camera, "Capture this region as a still picture.", still);
    icon_button(ui, body.min + Vec2::new(372.0, 10.0), Icon::Reset, "Choose the region again.", reset);
    icon_button(ui, body.min + Vec2::new(404.0, 10.0), Icon::Close, "Close", cancel);
}

fn record_bar(ui: &mut egui::Ui, shown: f64, paused: bool, confirm: bool, pause: &mut bool, resume: &mut bool, stop: &mut bool, cancel: &mut bool) {
    let bar = ui.max_rect().shrink(4.0);
    ui.painter().rect_filled(bar, ui::R12, ui::surface_0());
    ui.painter().circle_filled(bar.left_center() + Vec2::new(16.0, 0.0), 5.0, ui::record());
    let label = format!("{:02}:{:02}", (shown as u32) / 60, (shown as u32) % 60);
    ui.painter().text(bar.left_center() + Vec2::new(28.0, 0.0), Align2::LEFT_CENTER, label, FontId::new(ui::T13, egui::FontFamily::Proportional), ui::text());
    if paused {
        icon_button(ui, bar.min + Vec2::new(88.0, 6.0), Icon::Play, "Resume", resume);
    } else {
        icon_button(ui, bar.min + Vec2::new(88.0, 6.0), Icon::Pause, "Pause", pause);
    }
    icon_button(ui, bar.min + Vec2::new(124.0, 6.0), Icon::Stop, "Stop", stop);
    icon_button(ui, bar.min + Vec2::new(160.0, 6.0), Icon::Trash, if confirm { "Click again to discard" } else { "Discard" }, cancel);
    if confirm {
        ui.painter().text(bar.min + Vec2::new(196.0, 16.0), Align2::LEFT_CENTER, "Discard?", FontId::new(ui::T11, egui::FontFamily::Proportional), ui::record());
    }
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        *stop = true;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Space)) {
        if paused {
            *resume = true;
        } else {
            *pause = true;
        }
    }
    let cap = Rect::from_min_size(bar.right_center() + Vec2::new(-78.0, -8.0), Vec2::new(36.0, 16.0));
    ui.painter().rect_filled(cap, ui::R4, ui::surface_3());
    ui.painter().text(cap.center(), Align2::CENTER_CENTER, "Enter", FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text());
}

fn mini_toggle(ui: &mut egui::Ui, at: Pos2, icon: Icon, on: bool, enabled: bool, tip: &str, flip: &mut bool) {
    let rect = Rect::from_min_size(at, Vec2::new(60.0, 18.0));
    let color = if enabled { ui::text() } else { ui::text_faint() };
    icons::paint(ui.painter(), Rect::from_min_size(at, Vec2::splat(16.0)), icon, color);
    let track = Rect::from_min_size(at + Vec2::new(20.0, 1.0), Vec2::new(28.0, 16.0));
    ui.painter().rect_filled(track, 8.0, if on { ui::accent() } else { ui::surface_3() });
    let knob = if on { track.right() - 8.0 } else { track.left() + 8.0 };
    ui.painter().circle_filled(Pos2::new(knob, track.center().y), 6.0, ui::knob());
    let hit = ui.interact(rect, Id::unique(("vid-tog", tip)), Sense::click());
    hit.clone().on_hover_text(tip);
    if enabled && hit.clicked() {
        *flip = true;
    }
}

fn number_box(ui: &mut egui::Ui, at: Pos2, text: &str, armed: bool) -> bool {
    let rect = Rect::from_min_size(at, Vec2::new(58.0, ui::CTRL_H));
    let fill = if armed { ui::surface_1() } else { ui::surface_2() };
    ui.painter().rect_filled(rect, ui::R4, fill);
    if armed {
        ui.painter().rect_stroke(rect, ui::R4, egui::Stroke::new(1.0, ui::accent()), egui::StrokeKind::Inside);
    }
    let shown = if text.is_empty() { "0" } else { text };
    ui.painter().text(rect.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, shown, FontId::new(ui::T13, egui::FontFamily::Proportional), ui::text());
    let hit = ui.interact(rect, Id::unique(("vid-num", armed, (at.x as i32), (at.y as i32))), Sense::click());
    let released = ui.input(|i| {
        i.events.iter().any(|ev| matches!(ev, egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, .. } if rect.contains(*pos)))
    });
    hit.clicked() || released
}

fn read_size_keys(ui: &mut egui::Ui, fields: &mut SizeFields, region: &mut [f32; 4], display: [f32; 2]) {
    if fields.which == 0 {
        return;
    }
    let events = ui.input(|i| i.events.clone());
    for ev in events {
        match ev {
            egui::Event::Key { key, pressed: true, modifiers, .. } => {
                let step = if modifiers.shift { 10.0 } else { 1.0 };
                let which = match key {
                    egui::Key::Num0 => Some(SizeKey::Char('0')),
                    egui::Key::Num1 => Some(SizeKey::Char('1')),
                    egui::Key::Num2 => Some(SizeKey::Char('2')),
                    egui::Key::Num3 => Some(SizeKey::Char('3')),
                    egui::Key::Num4 => Some(SizeKey::Char('4')),
                    egui::Key::Num5 => Some(SizeKey::Char('5')),
                    egui::Key::Num6 => Some(SizeKey::Char('6')),
                    egui::Key::Num7 => Some(SizeKey::Char('7')),
                    egui::Key::Num8 => Some(SizeKey::Char('8')),
                    egui::Key::Num9 => Some(SizeKey::Char('9')),
                    egui::Key::Backspace => Some(SizeKey::Backspace),
                    egui::Key::Enter => Some(SizeKey::Enter),
                    egui::Key::Tab => Some(SizeKey::Tab),
                    egui::Key::ArrowUp => Some(SizeKey::Up),
                    egui::Key::ArrowDown => Some(SizeKey::Down),
                    egui::Key::Escape => {
                        fields.which = 0;
                        None
                    }
                    _ => None,
                };
                if let Some(key) = which {
                    video_edit::feed_size(fields, region, key, step, display);
                }
            }
            _ => {}
        }
    }
}

fn icon_button(ui: &mut egui::Ui, at: Pos2, icon: Icon, tip: &str, flag: &mut bool) {
    let rect = Rect::from_min_size(at, Vec2::splat(28.0));
    let hit = ui.interact(rect, Id::unique(("vid-ico", tip)), Sense::click());
    ui.painter().rect_filled(rect, ui::R8, if hit.hovered() { ui::surface_3() } else { ui::surface_2() });
    icons::paint(ui.painter(), rect.shrink(6.0), icon, ui::text());
    hit.clone().on_hover_text(tip);
    // A click on this always-on-top bar often arrives as a press and a release
    // in one frame, which the usual widget click can miss. A release inside the
    // button is enough.
    let released = ui.input(|i| {
        i.events.iter().any(|ev| matches!(ev, egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, .. } if rect.contains(*pos)))
    });
    if hit.clicked() || released {
        *flag = true;
    }
}

