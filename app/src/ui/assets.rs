//! Stamp artwork shared by the canvas and exported images.

use egui::{Color32, Id, Rect, Vec2};

use crate::model::StampKind;

pub(super) fn stamp(p: &egui::Painter, rect: Rect, kind: StampKind, ink: [u8; 4]) {
    // The export draws the stamp in the centred square too, so the preview must not stretch it.
    let square = Rect::from_center_size(rect.center(), Vec2::splat(rect.width().min(rect.height())));
    // Sizes step by powers of two: sharp at any zoom without a texture per zoom level.
    let px = ((square.width() * p.ctx().pixels_per_point()).ceil() as u32).clamp(32, 1024).next_power_of_two();
    let key = Id::unique(("stamp-preview", kind.label(), ink, px));
    let tex = p.ctx().data(|d| d.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        let mut image = image::RgbaImage::new(px, px);
        // render::stamp::draw — the same artwork as the exported picture.
        crate::render::stamp::draw(&mut image, kind, [0.0, 0.0, px as f32, px as f32], ink);
        let pixels = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], image.as_raw());
        let tex = p.ctx().load_texture(kind.label(), pixels, egui::TextureOptions::LINEAR);
        p.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
        tex
    });
    p.image(tex.id(), square, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
}
