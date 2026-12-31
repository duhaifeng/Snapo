//! The launch surface is editor chrome, never a layer in the exported picture.

use egui::{pos2, vec2, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Sense, Stroke, Vec2};

use super::{
    self as ui, glass,
    icons::{self, Icon},
};
use crate::state::App;

pub fn show(app: &mut App, ui: &egui::Ui, p: &Painter, canvas: Rect) {
    let c = canvas.center();
    let picture = c - vec2(0.0, 74.0);
    illustration(p, picture);
    p.text(c + vec2(0.0, 18.0), Align2::CENTER_CENTER, "Start with a capture", ui::strong(28.0), ui::text_strong());
    let shortcut = app.keys.get("shot").label();
    p.text(
        c + vec2(0.0, 49.0),
        Align2::CENTER_CENTER,
        format!("Press {shortcut} or paste an image from the clipboard"),
        FontId::proportional(14.0),
        ui::text(),
    );

    let capture = Rect::from_center_size(c + vec2(-59.0, 102.0), vec2(170.0, 44.0));
    let paste = Rect::from_center_size(c + vec2(91.0, 102.0), vec2(106.0, 44.0));
    for (r, primary, icon, label) in [(capture, true, Icon::Camera, "New capture"), (paste, false, Icon::Copy, "Paste")]
    {
        let hit = ui.interact(r, Id::unique(("welcome", label)), Sense::click());
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let ink = if primary { ui::on_accent() } else { ui::text() };
        glass::button(p, r, &hit, primary);
        let center = r.center() + vec2(0.0, if hit.is_pointer_button_down_on() { 1.0 } else { 0.0 });
        let glyph = center - vec2(if primary { 48.0 } else { 24.0 }, 0.0);
        icons::paint(p, Rect::from_center_size(glyph, Vec2::splat(18.0)), icon, ink);
        p.text(center + vec2(13.0, 0.0), Align2::CENTER_CENTER, label, ui::strong(14.0), ink);
        if hit.clicked() {
            if primary {
                app.start_still();
            } else {
                app.paste_image();
            }
        }
    }
}

// A polished camera lens inside Snapo's four viewfinder corners.
fn illustration(p: &Painter, center: Pos2) {
    let key = Id::unique("welcome-lens");
    let tex = p.ctx().data(|d| d.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        let tex = p.ctx().load_texture("lens", lens(), egui::TextureOptions::LINEAR);
        p.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
        tex
    });
    let card = Rect::from_center_size(center, Vec2::splat(116.0));
    let glow = egui::epaint::Shadow {
        offset: [0, 8],
        spread: 3,
        blur: 58,
        color: crate::brand::color_a().gamma_multiply(0.42),
    };
    p.add(glow.as_shape(card, 32));
    ui::shadow(p, card, 32);
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    p.add(egui::epaint::RectShape::filled(card, 32, Color32::WHITE).with_texture(tex.id(), uv));
    glass::bevel(p, card, 32.0, 1.55);
    let frame = card.shrink(19.0);
    let stroke = Stroke::new(3.0, Color32::from_white_alpha(226));
    for (corner, dx, dy) in [
        (frame.left_top(), 1.0, 1.0),
        (frame.right_top(), -1.0, 1.0),
        (frame.left_bottom(), 1.0, -1.0),
        (frame.right_bottom(), -1.0, -1.0),
    ] {
        let curve = egui::epaint::CubicBezierShape::from_points_stroke(
            [corner + vec2(dx * 17., 0.), corner, corner, corner + vec2(0., dy * 17.)],
            false,
            Color32::TRANSPARENT,
            stroke,
        );
        p.add(curve);
    }
    glass::bevel(p, Rect::from_center_size(center, Vec2::splat(70.0)), 35.0, 1.55);
}

fn lens() -> egui::ColorImage {
    const SIDE: usize = 464;
    let mut pixels = Vec::with_capacity(SIDE * SIDE);
    for i in 0..SIDE * SIDE {
        let xy = (vec2((i % SIDE) as f32, (i / SIDE) as f32) + Vec2::splat(0.5)) / 4. - Vec2::splat(58.);
        let r = xy.length();
        let (x, y) = (xy.x, xy.y);
        let glow = |d: f32, width: f32| 1. / (1. + (d / width).powi(2));
        let spot = |x, y, width| glow((xy - vec2(x, y)).length(), width);
        let (red, green, blue) = if r > 35. {
            let sky = spot(42., -46., 51.);
            let iris = spot(-42., 30., 52.);
            let shine = 96. * glow(y + 25. + x * 0.42, 17.) + 120. * glow(r - 35., 1.);
            let shadow = 1. - 0.66 * glow((xy - vec2(0., 5.)).length() - 34., 7.);
            ((32. + 108. * iris + shine) * shadow, (65. + 164. * sky + shine) * shadow, (236. + shine) * shadow)
        } else if r > 29. {
            let metal = ((x + y) / r).powi(2) * 83. + 100. * glow(r - 32., 0.8);
            (42. + metal, 66. + metal, 137. + metal)
        } else {
            let cyan = 210. * spot(10., 17., 7.) + 120. * glow(r - 27., 0.65);
            let violet = 192. * spot(-12., -16., 9.) + 98. * glow(r - 13., 1.2);
            let white = 370. * spot(-9., -10., 2.6) + 155. * spot(15., 8., 1.6);
            (5. + white + violet * 0.68, 10. + white + cyan, 33. + white + violet + cyan)
        };
        pixels.push(Color32::from_rgb(red as u8, green as u8, blue as u8));
    }
    egui::ColorImage::new([SIDE, SIDE], pixels)
}
