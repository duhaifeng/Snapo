//! Stamp artwork shared by the canvas and exported images.

use egui::{Color32, Id, Rect};

use crate::model::{Mark, MarkKind, StampKind, Style};

pub(super) fn stamp(p: &egui::Painter, rect: Rect, kind: StampKind, ink: [u8; 4]) {
    let key = Id::unique(("stamp-preview", kind.label(), ink));
    let tex = p.ctx().data(|d| d.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        let mark = Mark::make(0, MarkKind::Stamp { kind, rect: [0.0, 0.0, 48.0, 48.0] }, Style { rgba: ink, ..Style::default() });
        let image = crate::render::flatten(&image::RgbaImage::new(48, 48), &[mark]);
        let pixels = egui::ColorImage::from_rgba_unmultiplied([48, 48], image.as_raw());
        let tex = p.ctx().load_texture(kind.label(), pixels, egui::TextureOptions::LINEAR);
        p.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
        tex
    });
    p.image(tex.id(), rect, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
}
