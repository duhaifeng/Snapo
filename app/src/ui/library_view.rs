//! A grid of saved pictures: search, tags, open, delete.

use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Vec2};

use crate::state::App;
use crate::ui;

pub fn show(app: &mut App, ui: &mut egui::Ui, area: Rect) {
    let p = ui.painter().clone();
    p.rect_filled(area, ui::window_corners(false, true), ui::canvas());
    p.text(
        area.left_top() + Vec2::new(32.0, 40.0),
        Align2::LEFT_CENTER,
        "Library",
        ui::strong(23.0),
        ui::text_strong(),
    );
    let search = Rect::from_min_size(area.right_top() + Vec2::new(-312.0, 23.0), Vec2::new(280.0, 34.0));
    p.rect_filled(search, ui::R8, ui::header());
    ui::icons::search(&p, Rect::from_center_size(search.left_center() + Vec2::new(18.0, 0.0), Vec2::splat(17.0)), ui::label());
    let field = Rect::from_min_max(search.min + Vec2::new(34.0, 5.0), search.max - Vec2::new(8.0, 5.0));
    let edit = ui.put(field, egui::TextEdit::singleline(&mut app.search).frame(egui::Frame::NONE).hint_text("Search by name or tag"));
    p.rect_stroke(search, ui::R8, egui::Stroke::new(1.0, if edit.has_focus() { ui::select() } else { ui::line() }), egui::StrokeKind::Inside);
    let q = app.search.to_lowercase();
    let items: Vec<(String, String, String, f32)> = app
        .library
        .items
        .iter()
        .filter(|it| {
            (it.id != "current" || !ui::canvas::is_start(app)) && (q.is_empty()
                || it.name.to_lowercase().contains(&q)
                || it.tags.iter().any(|t| t.to_lowercase().contains(&q)))
        })
        .map(|it| (it.id.clone(), it.name.clone(), it.tags.join(", "), it.duration))
        .collect();
    if items.is_empty() {
        let center = area.center();
        let (title, hint) = if q.is_empty() {
            ("No captures yet", "Your saved images and recordings will appear here.")
        } else {
            ("No matches", "Try a different name or tag.")
        };
        p.rect_filled(Rect::from_center_size(center - Vec2::new(0.0, 48.0), Vec2::splat(54.0)), 16.0, ui::tint());
        ui::icons::paint(&p, Rect::from_center_size(center - Vec2::new(0.0, 48.0), Vec2::splat(24.0)), ui::icons::Icon::Library, ui::select());
        p.text(center + Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, title, ui::strong(20.0), ui::text_strong());
        p.text(center + Vec2::new(0.0, 36.0), Align2::CENTER_CENTER, hint, FontId::proportional(14.0), ui::label());
        return;
    }
    let list = Rect::from_min_max(area.min + Vec2::new(32.0, 80.0), area.max - Vec2::new(20.0, 16.0));
    let columns = ((list.width() / 216.0).floor() as usize).max(1);
    let step = list.width() / columns as f32;
    let mut grid = ui.new_child(egui::UiBuilder::new().max_rect(list));
    grid.spacing_mut().item_spacing.y = 16.0;
    egui::ScrollArea::vertical().id_salt("pictures").show_rows(&mut grid, 180.0, items.len().div_ceil(columns), |ui, rows| {
        for row in rows {
            let (line, _) = ui.allocate_exact_size(Vec2::new(list.width(), 180.0), Sense::hover());
            for (column, (id, name, tags, duration)) in items.iter().skip(row * columns).take(columns).enumerate() {
                let card = Rect::from_min_size(line.min + Vec2::new(column as f32 * step, 0.0), Vec2::new(step - 16.0, 180.0));
                picture(app, ui, card, id, name, tags, *duration);
            }
        }
    });
}

fn picture(app: &mut App, ui: &egui::Ui, card: Rect, id: &str, name: &str, tags: &str, duration: f32) {
    let p = ui.painter();
    let thumb = Rect::from_min_size(card.min + Vec2::splat(8.0), Vec2::new(card.width() - 16.0, 118.0));
    let open = ui.interact(thumb, Id::unique(("lib-open", id)), Sense::click());
    let border = if open.hovered() { ui::select() } else { ui::line() };
    p.rect_filled(card, ui::R12, ui::header());
    p.rect_stroke(card, ui::R12, egui::Stroke::new(1.0, border), egui::StrokeKind::Inside);
    p.rect_filled(thumb, 6.0, ui::canvas());
    if let Some(tex) = app.thumb(ui.ctx(), id) {
        p.image(tex.id(), ui::thumbnail_bounds(&tex, thumb), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
    if duration > 0.2 {
        let badge = Rect::from_min_size(thumb.right_bottom() + Vec2::new(-46.0, -22.0), Vec2::new(40.0, 16.0));
        p.rect_filled(badge, 4.0, Color32::from_black_alpha(170));
        let secs = duration.round() as u32;
        let time = format!("{:02}:{:02}", secs / 60, secs % 60);
        p.text(badge.center(), Align2::CENTER_CENTER, time, FontId::proportional(10.0), Color32::WHITE);
    }
    let del = Rect::from_min_size(card.right_bottom() - Vec2::new(40.0, 42.0), Vec2::splat(30.0));
    let caption = p.with_clip_rect(Rect::from_min_max(card.min, Pos2::new(del.left() - 4.0, card.bottom())));
    let at = card.min + Vec2::new(12.0, if tags.is_empty() { 153.0 } else { 143.0 });
    caption.text(at, Align2::LEFT_CENTER, name, ui::strong(13.0), ui::text());
    if !tags.is_empty() {
        caption.text(card.min + Vec2::new(12.0, 163.0), Align2::LEFT_CENTER, tags, FontId::proportional(12.0), ui::label());
    }
    if open.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(name).clicked() {
        app.load_id(id);
    }
    let hit = ui.interact(del, Id::unique(("lib-del", id)), Sense::click());
    ui::icons::paint(p, del.shrink(6.0), ui::icons::Icon::Trash, if hit.hovered() { ui::record() } else { ui::muted() });
    if hit.on_hover_text("Delete this picture. You can undo it for a few seconds.").clicked() {
        app.delete_item(id);
    }
}
