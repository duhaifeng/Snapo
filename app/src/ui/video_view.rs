//! The video document: preview, transport and a timeline.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2};
use image::RgbaImage;

use crate::state::App;
use crate::ui::{self, icons::Icon};

static BUSY: AtomicBool = AtomicBool::new(false);
/// The last decoded frame: which video, at what second, and its pixels.
static FRAME: Mutex<Option<(PathBuf, f64, Arc<RgbaImage>)>> = Mutex::new(None);
static EXPORT: AtomicU32 = AtomicU32::new(0);
static EXPORT_NOTE: Mutex<String> = Mutex::new(String::new());

pub fn show(app: &mut App, ui: &mut egui::Ui, area: Rect) {
    let dt = ui.input(|i| i.stable_dt).min(0.1);
    if app.player.playing {
        app.player.time += dt as f64 * app.player.speed * app.player.direction;
        let end = app.player.timeline.output_duration();
        if app.player.time >= end {
            app.player.time = end;
            app.player.playing = false;
        }
        if app.player.time <= 0.0 {
            app.player.time = 0.0;
            if app.player.direction < 0.0 {
                app.player.playing = false;
            }
        }
        ui.ctx().request_repaint();
    }
    if let Some(path) = app.movie.clone() {
        let want = app.player.timeline.source_time(app.player.time);
        let stale = FRAME.lock().ok().and_then(|g| g.as_ref().map(|f| f.0 != path || (f.1 - want).abs() > 0.08)).unwrap_or(true);
        if stale && !BUSY.swap(true, Ordering::Relaxed) {
            let wake = ui.ctx().clone();
            std::thread::spawn(move || {
                let mut ready = false;
                let png = std::env::temp_dir().join("snapo-play.png");
                if crate::capture::media::frame(&path, want, &png).is_ok() {
                    if let Ok(image) = image::open(&png) {
                        if let Ok(mut slot) = FRAME.lock() {
                            *slot = Some((path, want, Arc::new(image.to_rgba8())));
                            ready = true;
                        }
                    }
                }
                BUSY.store(false, Ordering::Relaxed);
                // An idle window sleeps until something new can be shown.
                if ready {
                    wake.request_repaint();
                }
            });
        }
    }
    let frame = open_frame(app).map(|image| {
        // Uploaded once per decoded frame, for the preview and the strip.
        let key = Id::unique("video-frame");
        let held = ui.ctx().data(|d| d.get_temp::<(Arc<RgbaImage>, egui::TextureHandle)>(key));
        held.filter(|(shown, _)| Arc::ptr_eq(shown, &image)).map(|(_, tex)| tex).unwrap_or_else(|| {
            let color = egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw());
            let tex = ui.ctx().load_texture("video-frame", color, egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(key, (image, tex.clone())));
            tex
        })
    });
    let preview = Rect::from_min_max(area.left_top(), Pos2::new(area.right(), area.bottom() - 196.0));
    ui.painter().rect_filled(preview, 0.0, ui::canvas());
    if let Some(tex) = &frame {
        paint_frame(ui, preview, tex, app.player.fit);
    } else {
        ui.painter().text(preview.center(), Align2::CENTER_CENTER, "Loading the frame…", FontId::new(ui::T15, egui::FontFamily::Proportional), ui::text_muted());
    }
    let transport = Rect::from_min_max(Pos2::new(area.left(), preview.bottom()), Pos2::new(area.right(), preview.bottom() + ui::CTRL_H + ui::S16));
    let timeline = Rect::from_min_max(transport.left_bottom(), area.right_bottom());
    transport_bar(app, ui, transport);
    timeline_bar(app, ui, timeline, &frame);
    keys(app, ui);
}

/// The decoded frame, only while it belongs to the video that is open.
fn open_frame(app: &App) -> Option<Arc<RgbaImage>> {
    let held = FRAME.lock().ok()?;
    held.as_ref().filter(|f| Some(&f.0) == app.movie.as_ref()).map(|f| f.2.clone())
}

fn paint_frame(ui: &egui::Ui, preview: Rect, tex: &egui::TextureHandle, fit: bool) {
    let mut size = tex.size_vec2();
    if fit {
        let room = preview.size() - Vec2::splat(24.0);
        size *= (room.x / size.x).min(room.y / size.y).min(1.0);
    }
    let rect = Rect::from_center_size(preview.center(), size);
    ui.painter().image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
}

fn transport_bar(app: &mut App, ui: &mut egui::Ui, bar: Rect) {
    ui.painter().rect_filled(bar, 0.0, ui::surface_1());
    let mut x = bar.left() + ui::S12;
    let y = bar.center().y;
    if tool(ui, Pos2::new(x, y), if app.player.playing { Icon::Pause } else { Icon::Play }, "Play or pause") {
        app.player.playing = !app.player.playing;
    }
    x += ui::CTRL_H + ui::S8;
    if tool(ui, Pos2::new(x, y), Icon::PreviousFrame, "Previous frame") {
        step(app, -1.0);
    }
    x += ui::CTRL_H + ui::S8;
    if tool(ui, Pos2::new(x, y), Icon::NextFrame, "Next frame") {
        step(app, 1.0);
    }
    x += ui::CTRL_H + ui::S12;
    let total = app.player.timeline.output_duration();
    let label = format!("{} / {}", clock(app.player.time), clock(total));
    ui.painter().text(Pos2::new(x, y), Align2::LEFT_CENTER, label, FontId::new(ui::T18, egui::FontFamily::Proportional), ui::text());
    x += 140.0;
    for speed in [0.5, 1.0, 1.5, 2.0] {
        let r = Rect::from_center_size(Pos2::new(x, y), Vec2::new(36.0, ui::CTRL_H));
        let on = (app.player.speed - speed).abs() < 0.01;
        ui.painter().rect_filled(r, ui::R4, if on { ui::accent() } else { ui::surface_3() });
        ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{speed}x"), FontId::new(ui::T11, egui::FontFamily::Proportional), if on { ui::on_accent() } else { ui::text() });
        if ui.interact(r, Id::unique(("spd", (speed * 10.0) as i32)), Sense::click()).clicked() {
            app.player.speed = speed;
            app.player.direction = 1.0;
        }
        x += 36.0 + ui::S8;
    }
    if tool(ui, Pos2::new(x, y), if app.player.muted { Icon::SpeakerOff } else { Icon::Speaker }, if app.player.muted { "Unmute" } else { "Mute" }) {
        app.player.muted = !app.player.muted;
    }
    x += ui::CTRL_H + ui::S8;
    if text_button(ui, Pos2::new(x, y), "Snapshot") {
        snapshot(app);
    }
    x += 96.0;
    if text_button(ui, Pos2::new(x, y), "Export MP4") {
        export_mp4(app);
    }
    x += 104.0;
    if text_button(ui, Pos2::new(x, y), "Export GIF") {
        export_gif(app);
    }
    // 1 is a running export. A finished one (2) has nothing left to animate.
    if EXPORT.load(Ordering::Relaxed) == 1 {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    let note = EXPORT_NOTE.lock().map(|g| g.clone()).unwrap_or_default();
    if !note.is_empty() {
        ui.painter().text(bar.right_center() + Vec2::new(-12.0, 0.0), Align2::RIGHT_CENTER, note, FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text_muted());
    }
}

fn timeline_bar(app: &mut App, ui: &mut egui::Ui, area: Rect, frame: &Option<egui::TextureHandle>) {
    ui.painter().rect_filled(area, 0.0, ui::surface_0());
    let total = app.player.timeline.output_duration().max(0.01);
    let (win_a, win_b) = crate::video_edit::zoom_window(total, app.player.zoom, app.player.time);
    let span = (win_b - win_a).max(0.01);
    let ruler = Rect::from_min_size(area.min + Vec2::new(ui::S16, ui::S8), Vec2::new(area.width() - 32.0, 16.0));
    let mut tick = win_a.ceil();
    while tick < win_b {
        let x = ruler.left() + ruler.width() * ((tick - win_a) / span) as f32;
        ui.painter().line_segment([Pos2::new(x, ruler.bottom() - 6.0), Pos2::new(x, ruler.bottom())], Stroke::new(1.0, ui::text_faint()));
        ui.painter().text(Pos2::new(x + 2.0, ruler.center().y), Align2::LEFT_CENTER, format!("{tick:.0}s"), FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text_faint());
        tick += 1.0;
    }
    let strip = Rect::from_min_size(Pos2::new(ruler.left(), ruler.bottom() + ui::S4), Vec2::new(ruler.width(), 56.0));
    ui.painter().rect_filled(strip, ui::R4, ui::surface_2());
    if let Some(tex) = frame {
        let mut x = strip.left();
        while x < strip.right() {
            let cell = Rect::from_min_size(Pos2::new(x, strip.top()), Vec2::new(48.0, strip.height()));
            ui.painter().image(tex.id(), cell, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            x += 48.0;
        }
    }
    let to_x = |t: f64| strip.left() + strip.width() * ((t - win_a) / span) as f32;
    let (sel_a, sel_b) = app.player.timeline.selected_span();
    let sel = Rect::from_min_max(Pos2::new(to_x(sel_a), strip.top()), Pos2::new(to_x(sel_b), strip.bottom()));
    ui.painter().rect_stroke(sel, 0.0, Stroke::new(2.0, ui::accent()), egui::StrokeKind::Inside);
    let head_x = to_x(app.player.time);
    ui.painter().line_segment([Pos2::new(head_x, strip.top() - 4.0), Pos2::new(head_x, strip.bottom() + 4.0)], Stroke::new(2.0, ui::accent()));
    ui.painter().rect_filled(Rect::from_center_size(Pos2::new(head_x, strip.top() - 2.0), Vec2::new(10.0, 10.0)), ui::R4, ui::accent());
    let hit = ui.interact(strip, Id::unique("playhead"), Sense::click_and_drag());
    if let Some(pos) = hit.interact_pointer_pos() {
        let t = win_a + ((pos.x - strip.left()) / strip.width()).clamp(0.0, 1.0) as f64 * span;
        app.player.time = t.min(total);
        app.player.timeline.playhead = app.player.time;
    }
    let left = Rect::from_center_size(Pos2::new(to_x(sel_a), strip.center().y), Vec2::new(8.0, strip.height()));
    let right = Rect::from_center_size(Pos2::new(to_x(sel_b), strip.center().y), Vec2::new(8.0, strip.height()));
    ui.painter().rect_filled(left, ui::R4, ui::text());
    ui.painter().rect_filled(right, ui::R4, ui::text());
    let drag_l = ui.interact(left, Id::unique("trim-l"), Sense::click_and_drag());
    let drag_r = ui.interact(right, Id::unique("trim-r"), Sense::click_and_drag());
    if drag_l.hovered() || drag_r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if let Some(pos) = drag_l.interact_pointer_pos() {
        let t = win_a + ((pos.x - strip.left()) / strip.width()).clamp(0.0, 1.0) as f64 * span;
        app.player.timeline.trim_selected(true, t, drag_l.drag_started());
    }
    if let Some(pos) = drag_r.interact_pointer_pos() {
        let t = win_a + ((pos.x - strip.left()) / strip.width()).clamp(0.0, 1.0) as f64 * span;
        app.player.timeline.trim_selected(false, t, drag_r.drag_started());
    }
    let caption = Pos2::new(area.left() + ui::S16, strip.bottom() + ui::S12);
    ui.painter().text(caption, Align2::LEFT_CENTER, "Space plays    J and L shuttle    S splits    Delete removes the piece", FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text_faint());
    let zoom = Rect::from_min_size(Pos2::new(area.right() - 72.0, caption.y - 10.0), Vec2::new(56.0, 20.0));
    ui.painter().rect_filled(zoom, ui::R4, ui::surface_3());
    ui.painter().text(zoom.center(), Align2::CENTER_CENTER, format!("{:.0}×", app.player.zoom), FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text());
    if ui.interact(zoom, Id::unique("tl-zoom"), Sense::click()).clicked() {
        app.player.zoom = match app.player.zoom {
            z if z < 1.5 => 2.0,
            z if z < 3.0 => 4.0,
            _ => 1.0,
        };
    }
}

fn keys(app: &mut App, ui: &egui::Ui) {
    if ui.input(|i| i.key_pressed(egui::Key::Space)) {
        app.player.playing = !app.player.playing;
    }
    if ui.input(|i| i.key_pressed(egui::Key::J)) {
        app.player.direction = -1.0;
        app.player.playing = true;
    }
    if ui.input(|i| i.key_pressed(egui::Key::K)) {
        app.player.playing = false;
    }
    if ui.input(|i| i.key_pressed(egui::Key::L)) {
        app.player.direction = 1.0;
        app.player.playing = true;
    }
    if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
        step(app, -1.0);
    }
    if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
        step(app, 1.0);
    }
    if ui.input(|i| i.key_pressed(egui::Key::S)) {
        app.player.timeline.playhead = app.player.time;
        app.player.timeline.split_at_playhead();
    }
    if ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
        app.player.timeline.playhead = app.player.time;
        app.player.timeline.delete_ripple();
        app.player.time = app.player.time.min(app.player.timeline.output_duration());
    }
    let cmd = ui.input(|i| i.modifiers.command);
    if cmd && ui.input(|i| i.key_pressed(egui::Key::Z)) {
        if ui.input(|i| i.modifiers.shift) { app.player.timeline.redo(); } else { app.player.timeline.undo(); }
    }
    if ui.input(|i| i.key_pressed(egui::Key::Home)) {
        app.player.time = 0.0;
    }
    if ui.input(|i| i.key_pressed(egui::Key::End)) {
        app.player.time = app.player.timeline.output_duration();
    }
}

fn step(app: &mut App, dir: f64) {
    let frame = 1.0 / app.player.fps.max(1.0);
    app.player.time = (app.player.time + dir * frame / app.player.speed).clamp(0.0, app.player.timeline.output_duration());
    app.player.playing = false;
}

fn snapshot(app: &mut App) {
    let Some(image) = open_frame(app) else {
        app.toast("The frame is not ready yet.");
        return;
    };
    app.movie = None;
    app.player = crate::video_edit::Player::idle();
    let name = crate::state::local_name();
    app.replace_image((*image).clone(), Some(name), 1);
    app.history.clear();
    app.toast("Saved the frame as a picture.");
}

fn export_mp4(app: &mut App) {
    let Some(path) = app.movie.clone() else { return };
    let ranges = app.player.timeline.range_text();
    let speed = app.player.speed;
    let out = path.with_file_name(format!("{}-edit.mp4", path.file_stem().and_then(|s| s.to_str()).unwrap_or("video")));
    EXPORT.store(1, Ordering::Relaxed);
    if let Ok(mut note) = EXPORT_NOTE.lock() {
        *note = "Exporting…".into();
    }
    std::thread::spawn(move || {
        let result = crate::capture::media::export(&path, &out, speed, &ranges, "high");
        if let Ok(mut note) = EXPORT_NOTE.lock() {
            *note = match &result {
                Ok(()) => "Export finished".into(),
                Err(err) => err.clone(),
            };
        }
        EXPORT.store(if result.is_ok() { 2 } else { 0 }, Ordering::Relaxed);
    });
    app.toast("Exporting the video.");
}

fn export_gif(app: &mut App) {
    let Some(path) = app.movie.clone() else { return };
    let ranges = app.player.timeline.range_text();
    let out = path.with_extension("gif");
    EXPORT.store(1, Ordering::Relaxed);
    if let Ok(mut note) = EXPORT_NOTE.lock() {
        *note = "Exporting…".into();
    }
    std::thread::spawn(move || {
        let dir = std::env::temp_dir().join(format!("snapo-gif-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let ok = crate::capture::media::samples(&path, &dir, 8.0, &ranges, 480).ok().filter(|n| *n > 1).and_then(|n| {
            let mut frames = Vec::new();
            for i in 0..n {
                let png = dir.join(format!("{i:03}.png"));
                let image = image::open(&png).ok()?.to_rgba8();
                frames.push(image);
            }
            crate::capture::video::write_gif(&frames, &out).ok()
        });
        let _ = std::fs::remove_dir_all(&dir);
        if let Ok(mut note) = EXPORT_NOTE.lock() {
            *note = if ok.is_some() { "Export finished".into() } else { "The GIF was not written.".into() };
        }
        EXPORT.store(if ok.is_some() { 2 } else { 0 }, Ordering::Relaxed);
    });
    app.toast("Exporting a GIF.");
}

fn tool(ui: &mut egui::Ui, center: Pos2, icon: Icon, tip: &str) -> bool {
    let rect = Rect::from_center_size(center, Vec2::splat(ui::CTRL_H));
    let hit = ui.interact(rect, Id::unique(("vtool", tip)), Sense::click());
    if hit.hovered() {
        ui.painter().rect_filled(rect, ui::R4, ui::surface_3());
    }
    crate::ui::icons::paint(ui.painter(), rect.shrink(6.0), icon, ui::text());
    hit.clone().on_hover_text(tip);
    hit.clicked()
}

fn text_button(ui: &mut egui::Ui, at: Pos2, label: &str) -> bool {
    let rect = Rect::from_min_size(at + Vec2::new(0.0, -14.0), Vec2::new(if label.len() > 8 { 96.0 } else { 88.0 }, ui::CTRL_H));
    let hit = ui.interact(rect, Id::unique(("vtxt", label)), Sense::click());
    ui.painter().rect_filled(rect, ui::R4, if hit.hovered() { ui::accent() } else { ui::surface_3() });
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::new(ui::T11, egui::FontFamily::Proportional), ui::text());
    hit.clicked()
}

fn clock(t: f64) -> String {
    let t = t.max(0.0);
    format!("{:02}:{:02}", (t as u32) / 60, (t as u32) % 60)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_of_another_video_is_never_used() {
        let mut app = App::for_test();
        let picture = Arc::new(RgbaImage::new(8, 8));
        *FRAME.lock().unwrap() = Some(("old.mp4".into(), 0.0, picture));
        app.movie = Some("new.mp4".into());
        snapshot(&mut app);
        assert!(app.movie.is_some(), "the new video stays open until its own frame is ready");
        app.movie = Some("old.mp4".into());
        snapshot(&mut app);
        assert_eq!(app.image.dimensions(), (8, 8));
        *FRAME.lock().unwrap() = None;
    }
}
