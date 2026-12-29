//! The selection bar and the recording bar. Neither window covers the recorded pixels.

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Mutex;
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2, ViewportId};

use crate::state::App;
use crate::ui::{self, icons, icons::Icon};
use crate::video_edit::{self, Phase, SizeFields, SizeKey};

/// A button (or its key) on the selection bar or the recording bar.
#[derive(Clone, Copy, Debug, PartialEq)]
enum BarAct {
    ToggleCursor,
    Record,
    Pause,
    Resume,
    Stop,
    Editor,
    Reset,
    Still,
    Cancel,
}

/// What the bars show in one frame.
#[derive(Clone, Copy)]
struct BarView {
    phase: Phase,
    points: [f32; 4],
    shown: f64,
    confirm: bool,
    cursor: bool,
    countdown: i32,
    display: [f32; 2],
}

/// Clicks on the scrolling bar.
#[derive(Clone, Copy, Default, PartialEq)]
struct ScrollClicks {
    done: bool,
    restart: bool,
    cancel: bool,
}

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
    let screen = ui.input(|i| i.viewport().monitor_size).unwrap_or(Vec2::new(1920.0, 1080.0));
    let view = BarView {
        phase: job.flow.phase,
        points: job.points,
        shown: job.shown,
        confirm: job.confirm_discard,
        cursor: job.cursor,
        countdown: job.flow.countdown.ceil().max(1.0) as i32,
        display: [screen.x, screen.y],
    };
    let BarView { phase, points, .. } = view;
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
            number(&ctx, points, view.countdown);
        }
    }

    let mut acts: Vec<BarAct> = Vec::new();
    let mut fields = SizeFields::new(points[2], points[3]);
    fields.width = job.width_text.clone();
    fields.height = job.height_text.clone();
    fields.which = job.armed;
    fields.fresh = job.fresh;
    let mut edited = points;

    // Wayland drops the requested position, so the floating bar never sits on the
    // selection. It comes up under the editor instead. Draw it in this window.
    if !windows_follow_position() {
        close_floating(&ctx);
        dock_bar(ui, &view, &mut fields, &mut acts);
    } else if matches!(phase, Phase::Ready) {
        let origin = video_edit::bar_origin(points, [520.0, 64.0], screen.y);
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("snapo-video-bar"),
            egui::ViewportBuilder::default()
                .with_title("Video")
                .with_inner_size([520.0, 64.0])
                .with_position(egui::pos2(origin[0], origin[1]))
                .with_always_on_top()
                .with_taskbar(false)
                .with_decorations(false)
                .with_transparent(false)
                .with_mouse_passthrough(false)
                .with_has_shadow(false)
                .with_resizable(false),
            |ui, _| {
                // This window has its own keyboard input.
                read_size_keys(ui, &mut fields, &mut edited, view.display);
                ready_bar(ui, &view, &mut fields, &mut acts);
            },
        );
    } else if matches!(phase, Phase::Recording | Phase::Paused) {
        let origin = video_edit::bar_origin(points, [360.0, 48.0], screen.y);
        let bar_id = ViewportId::from_hash_of("snapo-video-bar");
        // The editor is parked off screen while recording and only redraws every 60 ms,
        // so an immediate bar answered clicks a frame late. Deferred (same as show_scroll
        // in this file): the bar repaints on its own input and hands its clicks back in REC_CLICKS.
        let look = (view.shown as u32) << 2 | ((phase == Phase::Paused) as u32) | (view.confirm as u32) << 1;
        if REC_LOOK.swap(look, Ordering::Relaxed) != look {
            ctx.request_repaint_of(bar_id);
        }
        ctx.show_viewport_deferred(
            bar_id,
            egui::ViewportBuilder::default()
                .with_title("Recording")
                .with_inner_size([360.0, 48.0])
                .with_position(egui::pos2(origin[0], origin[1]))
                .with_always_on_top()
                .with_taskbar(false)
                .with_decorations(false)
                .with_transparent(false)
                .with_mouse_passthrough(false)
                .with_has_shadow(false)
                .with_resizable(false),
            move |ui, _| {
                let mut clicked = Vec::new();
                record_bar(ui, &view, &mut clicked);
                if !clicked.is_empty() {
                    REC_CLICKS.lock().unwrap().append(&mut clicked);
                    ui.ctx().request_repaint_of(ViewportId::ROOT);
                }
            },
        );
        acts.append(&mut REC_CLICKS.lock().unwrap());
    }

    read_size_keys(ui, &mut fields, &mut edited, view.display);
    let Some(job) = app.video_job.as_mut() else {
        return;
    };
    job.points = edited;
    job.width_text = fields.width;
    job.height_text = fields.height;
    job.armed = fields.which;
    job.fresh = fields.fresh;
    // Applied in this order whatever order they were clicked in.
    if acts.contains(&BarAct::ToggleCursor) {
        job.cursor = !job.cursor;
    }
    if acts.contains(&BarAct::Record) {
        job.flow.record();
    }
    let space = ui.input(|i| i.key_pressed(egui::Key::Space));
    let was = job.flow.phase;
    if acts.contains(&BarAct::Pause) || (space && was == Phase::Recording) {
        job.flow.pause();
    } else if acts.contains(&BarAct::Resume) || (space && was == Phase::Paused) {
        job.flow.resume();
    }
    if acts.contains(&BarAct::Stop) {
        job.flow.stop();
    }
    if acts.contains(&BarAct::Editor) {
        job.flow.cancel();
    }
    if acts.contains(&BarAct::Reset) {
        job.reselect = true;
        job.flow.cancel();
    }
    if acts.contains(&BarAct::Still) {
        job.still = true;
        job.flow.cancel();
    }
    if acts.contains(&BarAct::Cancel) {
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
    let progress = job.progress;
    let lost = job.lost;
    let frames = job.frames;
    if job.finish {
        // The capture frame and its bar leave. The editor is already back, and the
        // stitch keeps running on the worker; this card only reports it.
        *BAR_CLICKS.lock().unwrap() = ScrollClicks::default();
        let ctx = ui.ctx().clone();
        close_floating(&ctx);
        ctx.send_viewport_cmd_to(ViewportId::from_hash_of("snapo-scrolling"), egui::ViewportCommand::Close);
        let cancel = stitch_card(ui, progress, frames);
        if let Some(job) = app.scroll_job.as_mut() {
            job.cancel |= cancel;
        }
        return;
    }
    let ctx = ui.ctx().clone();
    let screen = ui.input(|i| i.viewport().monitor_size).unwrap_or(Vec2::new(1920.0, 1080.0));
    if windows_follow_position() {
        strips(&ctx, points);
    }
    let size = [620.0, 56.0];
    let origin = if windows_follow_position() {
        let mut o = video_edit::bar_origin(points, size, screen.y);
        o[0] = o[0].clamp(8.0, (screen.x - size[0] - 8.0).max(8.0));
        o
    } else {
        [(screen.x - size[0] - 20.0).max(8.0), 28.0]
    };
    let bar_id = ViewportId::from_hash_of("snapo-scrolling");
    // Deferred: the bar repaints on its own input and this window's frames stay
    // short even while the capture stream loads the GPU. Clicks come back in BAR_CLICKS.
    let look = lost as u8 | (stitching as u8) << 1;
    if BAR_LOOK.swap(look, Ordering::Relaxed) != look {
        ctx.request_repaint_of(bar_id);
    }
    ctx.show_viewport_deferred(
        bar_id,
        egui::ViewportBuilder::default()
            .with_title("Scrolling")
            .with_inner_size(size)
            .with_position(egui::pos2(origin[0], origin[1]))
            .with_always_on_top()
            .with_taskbar(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_has_shadow(false)
            .with_resizable(false),
        move |ui, _| {
            let was = *BAR_CLICKS.lock().unwrap();
            let mut now = was;
            scroll_bar(ui, lost, stitching, &mut now);
            if now != was {
                *BAR_CLICKS.lock().unwrap() = now;
                ui.ctx().request_repaint_of(ViewportId::ROOT);
            }
        },
    );
    // Done stays set so the bar keeps looking disabled until the job leaves.
    let mut clicks = BAR_CLICKS.lock().unwrap();
    let ScrollClicks { done, restart, cancel } = *clicks;
    *clicks = ScrollClicks { done, ..ScrollClicks::default() };
    drop(clicks);
    if let Some(job) = app.scroll_job.as_mut() {
        job.finish |= done;
        job.restart |= restart;
        job.cancel |= cancel;
    }
}

/// Clicks made in the recording bar window, until the editor's next frame takes them.
static REC_CLICKS: Mutex<Vec<BarAct>> = Mutex::new(Vec::new());
/// What the recording bar last showed (seconds, paused, confirm), to repaint it only on a change.
static REC_LOOK: AtomicU32 = AtomicU32::new(0);

/// Clicks made in the scrolling bar window, until the editor's next frame takes them.
static BAR_CLICKS: Mutex<ScrollClicks> = Mutex::new(ScrollClicks { done: false, restart: false, cancel: false });
/// What the bar last showed (lost, stitching), to repaint it only on a change.
static BAR_LOOK: AtomicU8 = AtomicU8::new(0);

/// The scrolling bar: a blue Done, a yellow tip, then restart and close.
fn scroll_bar(ui: &mut egui::Ui, lost: bool, stitching: bool, clicks: &mut ScrollClicks) {
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !stitching {
        clicks.done = true;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        clicks.cancel = true;
    }
    let bar = ui.max_rect();
    let done_rect = Rect::from_min_size(bar.min + Vec2::new(8.0, 8.0), Vec2::new(112.0, 40.0));
    let close_rect = Rect::from_min_size(bar.right_top() + Vec2::new(-48.0, 8.0), Vec2::splat(40.0));
    let again_rect = close_rect.translate(Vec2::new(-48.0, 0.0));
    let live = !stitching && !clicks.done;
    if bar_hit(ui, done_rect, "scroll-done", live).0 {
        clicks.done = true;
    }
    let (again_hot, again_hover) = bar_hit(ui, again_rect, "scroll-again", live);
    let (close_hot, close_hover) = bar_hit(ui, close_rect, "scroll-close", live);
    if again_hot {
        clicks.restart = true;
    }
    if close_hot {
        clicks.cancel = true;
    }
    let p = ui.painter();
    p.rect_filled(bar, 14.0, Color32::from_rgb(46, 46, 48));
    let blue = if !stitching && !clicks.done { Color32::from_rgb(47, 116, 240) } else { Color32::from_rgb(47, 116, 240).gamma_multiply(0.45) };
    p.rect_filled(done_rect, 10.0, blue);
    let mark = Rect::from_center_size(done_rect.left_center() + Vec2::new(22.0, 0.0), Vec2::splat(13.0));
    p.rect_filled(mark, 2.5, Color32::WHITE);
    p.text(done_rect.left_center() + Vec2::new(38.0, 0.0), Align2::LEFT_CENTER, "Done", FontId::new(15.0, egui::FontFamily::Proportional), Color32::WHITE);
    let tip = if lost {
        "Tip: Scroll back up — that was too fast"
    } else {
        "Tip: Scroll slowly for the best results"
    };
    let tip_rect = Rect::from_min_max(done_rect.right_top(), again_rect.left_bottom());
    p.text(tip_rect.center(), Align2::CENTER_CENTER, tip, FontId::new(14.0, egui::FontFamily::Proportional), Color32::from_rgb(242, 186, 46));
    let again_fill = if again_hover { Color32::from_rgb(86, 86, 90) } else { Color32::from_rgb(68, 68, 72) };
    let close_fill = if close_hover { Color32::from_rgb(86, 86, 90) } else { Color32::from_rgb(68, 68, 72) };
    p.rect_filled(again_rect, 10.0, again_fill);
    p.rect_filled(close_rect, 10.0, close_fill);
    icons::paint(p, again_rect.shrink(9.0), Icon::Reset, Color32::WHITE);
    icons::paint(p, close_rect.shrink(9.0), Icon::Close, Color32::WHITE);
}

fn bar_hit(ui: &mut egui::Ui, rect: Rect, id: &str, enabled: bool) -> (bool, bool) {
    let hit = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    let pressed = enabled && (hit.clicked() || ui.input(|i| {
        i.events.iter().any(|ev| {
            matches!(ev, egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if rect.contains(*pos))
        }) || (i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p)))
    }));
    (pressed, hit.hovered())
}

/// Shown in the editor while the scrolling views are joined. The work itself is on the worker thread.
fn stitch_card(ui: &mut egui::Ui, progress: f32, frames: u32) -> bool {
    ui.ctx().request_repaint();
    let screen = ui.max_rect();
    let _ = ui.interact(screen, Id::unique("stitch-block"), Sense::click());
    let card = Rect::from_center_size(screen.center(), Vec2::new(360.0, 132.0));
    let p = ui.painter();
    p.rect_filled(screen, 0.0, Color32::from_black_alpha(110));
    p.rect_filled(card, ui::R12, ui::surface_0());
    p.rect_stroke(card, ui::R12, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
    p.text(
        card.left_top() + Vec2::new(20.0, 28.0),
        Align2::LEFT_CENTER,
        "Stitching the picture",
        FontId::new(ui::T15, egui::FontFamily::Proportional),
        ui::text(),
    );
    p.text(
        card.left_top() + Vec2::new(20.0, 50.0),
        Align2::LEFT_CENTER,
        format!("{frames} views"),
        FontId::new(ui::T12, egui::FontFamily::Proportional),
        ui::text_faint(),
    );
    let track = Rect::from_min_size(card.left_top() + Vec2::new(20.0, 72.0), Vec2::new(card.width() - 40.0, 8.0));
    p.rect_filled(track, 4.0, ui::surface_3());
    let fill = if progress > 0.0 {
        Rect::from_min_size(track.min, Vec2::new((track.width() * progress.clamp(0.0, 1.0)).max(8.0), track.height()))
    } else {
        let t = (ui.input(|i| i.time) as f32 * 0.6).fract();
        let w = track.width() * 0.3;
        Rect::from_min_size(Pos2::new(track.left() + (track.width() - w) * t, track.top()), Vec2::new(w, track.height()))
    };
    p.rect_filled(fill, 4.0, ui::accent());
    let cancel_rect = Rect::from_min_size(card.right_bottom() + Vec2::new(-92.0, -44.0), Vec2::new(72.0, 28.0));
    text_button(ui, cancel_rect, "Cancel") || ui.input(|i| i.key_pressed(egui::Key::Escape))
}

fn text_button(ui: &mut egui::Ui, rect: Rect, label: &str) -> bool {
    let id = ui.scope_id().with(("scroll-btn", label));
    let hit = ui.interact(rect, id, Sense::click());
    // The press itself counts. Waiting for the release dropped clicks on this always-on-top bar.
    let pressed = ui.input(|i| {
        i.events.iter().any(|ev| {
            matches!(ev, egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if rect.contains(*pos))
        }) || (i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p)))
    });
    let down = pressed || hit.clicked();
    let fill = if down || hit.hovered() { ui::surface_3() } else { ui::surface_2() };
    ui.painter().rect_filled(rect, ui::R8, fill);
    let ink = if down { ui::text_faint() } else { ui::text() };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::new(ui::T13, egui::FontFamily::Proportional), ink);
    down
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
        // Deferred like `strips` below: eight immediate windows made every editor frame
        // (and so every click on the selection bar) wait for eight extra window draws.
        ctx.show_viewport_deferred(
            ViewportId::from_hash_of(("snapo-handle", i)),
            egui::ViewportBuilder::default()
                .with_title("Handle")
                .with_position(egui::pos2(*x, *y))
                .with_inner_size([8.0, 8.0])
                .with_always_on_top()
                .with_taskbar(false)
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
        // Deferred: each strip repaints only when it moves, so the four extra
        // windows do not slow every frame of the main window (~60ms each).
        ctx.show_viewport_deferred(
            ViewportId::from_hash_of(("snapo-edge", i)),
            egui::ViewportBuilder::default()
                .with_title("Edge")
                .with_position(egui::pos2(*x, *y))
                .with_inner_size([*w, *h])
                .with_always_on_top()
                .with_taskbar(false)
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
            .with_taskbar(false)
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

fn dock_bar(ui: &mut egui::Ui, view: &BarView, fields: &mut SizeFields, acts: &mut Vec<BarAct>) {
    let BarView { phase, points, .. } = *view;
    let screen = ui.max_rect();
    if phase == Phase::Countdown {
        let center = screen.center();
        let size = ui::COUNT_BOX;
        ui.painter().circle_filled(center, size * 0.42, Color32::from_rgb(20, 22, 22));
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            view.countdown.to_string(),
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
            ready_bar(ui, view, fields, acts);
        } else if matches!(phase, Phase::Recording | Phase::Paused) {
            record_bar(ui, view, acts);
        }
    });
}

fn ready_bar(ui: &mut egui::Ui, view: &BarView, fields: &mut SizeFields, acts: &mut Vec<BarAct>) {
    let bar = ui.max_rect();
    let open = Rect::from_min_size(bar.min + Vec2::new(4.0, 16.0), Vec2::new(72.0, 32.0));
    ui.painter().rect_filled(open, ui::R8, ui::surface_3());
    ui.painter().text(open.center(), Align2::CENTER_CENTER, "Open editor", FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text());
    if ui.interact(open, Id::unique("vid-open"), Sense::click()).clicked() {
        acts.push(BarAct::Editor);
    }
    let body = Rect::from_min_size(bar.min + Vec2::new(82.0, 8.0), Vec2::new(bar.width() - 86.0, 48.0));
    ui.painter().rect_filled(body, ui::R12, ui::surface_0());
    let rec = Rect::from_min_size(body.min + Vec2::new(8.0, 6.0), Vec2::splat(36.0));
    ui.painter().rect_filled(rec, ui::R8, ui::record());
    ui.painter().circle_filled(rec.center(), 6.0, Color32::WHITE);
    if ui.interact(rec, Id::unique("vid-rec"), Sense::click()).clicked() {
        acts.push(BarAct::Record);
    }
    if mini_toggle(ui, body.min + Vec2::new(52.0, 6.0), Icon::Move, Some(view.cursor), "Include the pointer.") {
        acts.push(BarAct::ToggleCursor);
    }
    mini_toggle(ui, body.min + Vec2::new(52.0, 26.0), Icon::Camera, None, "A camera picture is not available in this build.");
    mini_toggle(ui, body.min + Vec2::new(120.0, 6.0), Icon::Speaker, None, "System audio stays off. The screen recorder this build uses has no switch for it.");
    mini_toggle(ui, body.min + Vec2::new(120.0, 26.0), Icon::Mic, None, "The microphone stays off. This build does not open it.");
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
    if icon_button(ui, body.min + Vec2::new(340.0, 10.0), Icon::Camera, "Capture this region as a still picture.") {
        acts.push(BarAct::Still);
    }
    if icon_button(ui, body.min + Vec2::new(372.0, 10.0), Icon::Reset, "Choose the region again.") {
        acts.push(BarAct::Reset);
    }
    if icon_button(ui, body.min + Vec2::new(404.0, 10.0), Icon::Close, "Close") {
        acts.push(BarAct::Cancel);
    }
}

fn record_bar(ui: &mut egui::Ui, view: &BarView, acts: &mut Vec<BarAct>) {
    let BarView { shown, confirm, .. } = *view;
    let paused = view.phase == Phase::Paused;
    let bar = ui.max_rect().shrink(4.0);
    ui.painter().rect_filled(bar, ui::R12, ui::surface_0());
    ui.painter().circle_filled(bar.left_center() + Vec2::new(16.0, 0.0), 5.0, ui::record());
    let label = format!("{:02}:{:02}", (shown as u32) / 60, (shown as u32) % 60);
    ui.painter().text(bar.left_center() + Vec2::new(28.0, 0.0), Align2::LEFT_CENTER, label, FontId::new(ui::T13, egui::FontFamily::Proportional), ui::text());
    let (icon, tip, flip) = if paused { (Icon::Play, "Resume", BarAct::Resume) } else { (Icon::Pause, "Pause", BarAct::Pause) };
    if icon_button(ui, bar.min + Vec2::new(88.0, 6.0), icon, tip) {
        acts.push(flip);
    }
    if icon_button(ui, bar.min + Vec2::new(124.0, 6.0), Icon::Stop, "Stop") {
        acts.push(BarAct::Stop);
    }
    if icon_button(ui, bar.min + Vec2::new(160.0, 6.0), Icon::Trash, if confirm { "Click again to discard" } else { "Discard" }) {
        acts.push(BarAct::Cancel);
    }
    if confirm {
        ui.painter().text(bar.min + Vec2::new(196.0, 16.0), Align2::LEFT_CENTER, "Discard?", FontId::new(ui::T11, egui::FontFamily::Proportional), ui::record());
    }
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        acts.push(BarAct::Stop);
    }
    if ui.input(|i| i.key_pressed(egui::Key::Space)) {
        acts.push(flip);
    }
    let cap = Rect::from_min_size(bar.right_center() + Vec2::new(-78.0, -8.0), Vec2::new(36.0, 16.0));
    ui.painter().rect_filled(cap, ui::R4, ui::surface_3());
    ui.painter().text(cap.center(), Align2::CENTER_CENTER, "Enter", FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text());
}

/// `on` is None for a switch this build does not have.
fn mini_toggle(ui: &mut egui::Ui, at: Pos2, icon: Icon, on: Option<bool>, tip: &str) -> bool {
    let enabled = on.is_some();
    let on = on == Some(true);
    let rect = Rect::from_min_size(at, Vec2::new(60.0, 18.0));
    let color = if enabled { ui::text() } else { ui::text_faint() };
    icons::paint(ui.painter(), Rect::from_min_size(at, Vec2::splat(16.0)), icon, color);
    let track = Rect::from_min_size(at + Vec2::new(20.0, 1.0), Vec2::new(28.0, 16.0));
    ui.painter().rect_filled(track, 8.0, if on { ui::accent() } else { ui::surface_3() });
    let knob = if on { track.right() - 8.0 } else { track.left() + 8.0 };
    ui.painter().circle_filled(Pos2::new(knob, track.center().y), 6.0, ui::knob());
    let hit = ui.interact(rect, Id::unique(("vid-tog", tip)), Sense::click());
    hit.clone().on_hover_text(tip);
    enabled && hit.clicked()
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

fn icon_button(ui: &mut egui::Ui, at: Pos2, icon: Icon, tip: &str) -> bool {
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
    hit.clicked() || released
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Runs one bar in a 520 × 64 screen, clicks `at` on it and returns what it asked for.
    fn click(at: [f32; 2], phase: Phase) -> Vec<BarAct> {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(520.0, 64.0));
        let view = BarView {
            phase,
            points: [0.0, 0.0, 100.0, 80.0],
            shown: 3.0,
            confirm: false,
            cursor: true,
            countdown: 3,
            display: [1920.0, 1080.0],
        };
        let mut fields = SizeFields::new(100.0, 80.0);
        let mut acts = Vec::new();
        let pos = Pos2::new(at[0], at[1]);
        let press = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        for events in [vec![], vec![egui::Event::PointerMoved(pos)], vec![press(true)], vec![press(false)]] {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                if phase == Phase::Ready {
                    ready_bar(ui, &view, &mut fields, &mut acts);
                } else {
                    record_bar(ui, &view, &mut acts);
                }
            });
            out.textures_delta.clear();
        }
        acts
    }

    #[test]
    fn each_button_on_the_selection_bar_asks_for_its_own_action() {
        assert_eq!(click([20.0, 32.0], Phase::Ready), [BarAct::Editor]);
        assert_eq!(click([108.0, 32.0], Phase::Ready), [BarAct::Record]);
        assert_eq!(click([140.0, 22.0], Phase::Ready), [BarAct::ToggleCursor]);
        assert_eq!(click([140.0, 42.0], Phase::Ready), [], "there is no camera to turn on");
        assert_eq!(click([436.0, 32.0], Phase::Ready), [BarAct::Still]);
        assert_eq!(click([468.0, 32.0], Phase::Ready), [BarAct::Reset]);
        assert_eq!(click([500.0, 32.0], Phase::Ready), [BarAct::Cancel]);
    }

    #[test]
    fn each_button_on_the_recording_bar_asks_for_its_own_action() {
        assert_eq!(click([106.0, 24.0], Phase::Recording), [BarAct::Pause]);
        assert_eq!(click([106.0, 24.0], Phase::Paused), [BarAct::Resume]);
        assert_eq!(click([142.0, 24.0], Phase::Recording), [BarAct::Stop]);
        assert_eq!(click([178.0, 24.0], Phase::Recording), [BarAct::Cancel]);
    }
}
