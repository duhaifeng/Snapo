//! The launch surface is editor chrome, never a layer in the exported picture.

use egui::{pos2, vec2, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Sense, Stroke, Vec2};

use super::{self as ui, icons::{self, Icon}};
use crate::state::App;

pub fn show(app: &mut App, ui: &egui::Ui, p: &Painter, canvas: Rect) {
    let c = canvas.center();
    let dots = ui::dot();
    let cols = (canvas.width() / 48.0) as i32;
    let rows = (canvas.height() / 48.0) as i32;
    for i in -cols..=cols {
        for j in -rows..=rows {
            let offset = vec2(i as f32, j as f32) * 24.0;
            let fade = ((offset.length() - 100.0) / 120.0).clamp(0.0, 1.0);
            if fade > 0.0 {
                p.circle_filled(c + offset, 0.9, dots.gamma_multiply(fade));
            }
        }
    }
    let picture = c - vec2(0.0, 72.0);
    illustration(p, picture);
    p.text(c + vec2(0.0, 16.0), Align2::CENTER_CENTER, "Start with a capture", ui::strong(25.0), ui::text_strong());
    let shortcut = if cfg!(target_os = "macos") { "Cmd + Shift + S" } else { "Ctrl + Shift + S" };
    p.text(c + vec2(0.0, 46.0), Align2::CENTER_CENTER, format!("Press {shortcut} or paste an image from the clipboard"),
        FontId::proportional(14.0), ui::label());

    let capture = Rect::from_center_size(c + vec2(-55.0, 99.0), vec2(164.0, 40.0));
    let paste = Rect::from_center_size(c + vec2(88.0, 99.0), vec2(98.0, 40.0));
    for (r, primary, icon, label) in [
        (capture, true, Icon::Camera, "New capture"),
        (paste, false, Icon::Copy, "Paste"),
    ] {
        let hit = ui.interact(r, Id::unique(("welcome", label)), Sense::click());
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let ink = if primary { ui::on_accent() } else { ui::text() };
        if primary {
            ui::shadow(p, r, 10);
            p.rect_filled(r, 10.0, if hit.hovered() { ui::accent_deep() } else { ui::accent() });
        } else {
            p.rect_filled(r, 10.0, if hit.hovered() { ui::button() } else { ui::header() });
            p.rect_stroke(r, 10.0, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
        }
        let center = r.center() + vec2(0.0, if hit.is_pointer_button_down_on() { 1.0 } else { 0.0 });
        let glyph = center - vec2(if primary { 48.0 } else { 24.0 }, 0.0);
        icons::paint(p, Rect::from_center_size(glyph, Vec2::splat(19.0)), icon, ink);
        p.text(center + vec2(13.0, 0.0), Align2::CENTER_CENTER, label, ui::strong(14.0), ink);
        if hit.clicked() {
            if primary {
                app.capture_open = true;
                app.capture_pin = true;
                app.capture_just_opened = true;
            } else {
                app.paste_image();
            }
        }
        hit.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

// A small landscape inside a viewfinder. Render once at high resolution so
// the skyline and framing remain smooth at fractional display scales.
fn illustration(p: &Painter, center: Pos2) {
    let key = Id::unique("welcome-landscape");
    let tex = p.ctx().data(|d| d.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        let pixels = landscape();
        let image = egui::ColorImage::from_rgba_premultiplied(
            [pixels.width() as usize, pixels.height() as usize], pixels.data());
        let tex = p.ctx().load_texture("landscape", image, egui::TextureOptions::LINEAR);
        p.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
        tex
    });
    let card = Rect::from_center_size(center, vec2(136.0, 94.0));
    let glow = egui::epaint::Shadow {
        offset: [0, 5], spread: 4, blur: 60, color: ui::accent().gamma_multiply(0.24),
    };
    p.add(glow.as_shape(card, 22));
    p.image(tex.id(), card, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
    let frame = card.expand(9.0);
    let stroke = Stroke::new(2.5, ui::select());
    for (corner, dx, dy) in [
        (frame.left_top(), 1.0, 1.0), (frame.right_top(), -1.0, 1.0),
        (frame.left_bottom(), 1.0, -1.0), (frame.right_bottom(), -1.0, -1.0),
    ] {
        p.add(egui::Shape::line(vec![
            corner + vec2(dx * 17.0, 0.0), corner + vec2(dx * 6.0, 0.0),
            corner + vec2(dx * 2.0, dy * 2.0), corner + vec2(0.0, dy * 6.0),
            corner + vec2(0.0, dy * 17.0),
        ], stroke));
    }
    for (x, y, r, color) in [
        (-100.0, -18.0, 9.0, crate::brand::color_b()),
        (-110.0, -34.0, 4.0, ui::select()),
        (100.0, 10.0, 7.0, crate::brand::color_a()),
    ] {
        let at = center + vec2(x, y);
        for axis in [Vec2::X, Vec2::Y] {
            let side = axis.rot90() * (0.28 * r);
            p.add(egui::Shape::convex_polygon(vec![at - axis * r, at + side, at + axis * r, at - side], color, Stroke::NONE));
        }
    }
}

fn landscape() -> tiny_skia::Pixmap {
    use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Point, SpreadMode, Transform};
    let mut image = tiny_skia::Pixmap::new(408, 282).unwrap();
    let scale = Transform::from_scale(3.0, 3.0);
    let mut paint = Paint::default();
    let rgb = |r, g, b| Color::from_rgba8(r, g, b, 255);
    let mut sky = PathBuilder::new();
    sky.move_to(0.0, 64.0);
    sky.line_to(0.0, 12.0);
    sky.quad_to(0.0, 0.0, 12.0, 0.0);
    sky.line_to(124.0, 0.0);
    sky.quad_to(136.0, 0.0, 136.0, 12.0);
    sky.line_to(136.0, 64.0);
    sky.close();
    paint.shader = LinearGradient::new(
        Point::from_xy(52.0, 0.0), Point::from_xy(70.0, 66.0),
        vec![GradientStop::new(0.0, rgb(107, 111, 253)), GradientStop::new(0.58, rgb(192, 162, 252)),
             GradientStop::new(1.0, rgb(255, 196, 171))],
        SpreadMode::Pad, Transform::identity()).unwrap();
    image.fill_path(&sky.finish().unwrap(), &paint, FillRule::Winding, scale, None);
    paint.set_color(rgb(255, 238, 194));
    image.fill_path(&PathBuilder::from_circle(93.0, 30.0, 12.0).unwrap(), &paint, FillRule::Winding, scale, None);
    for (color, start, points) in [
        (rgb(125, 106, 228), 56.0, [(19., 46.), (38., 29.), (59., 47.), (76., 56.), (115., 37.), (136., 49.)]),
        (rgb(85, 79, 201), 42.0, [(23., 51.), (45., 69.), (65., 65.), (85., 54.), (109., 60.), (136., 55.)]),
        (rgb(49, 48, 139), 76.0, [(26., 57.), (44., 82.), (72., 73.), (98., 68.), (113., 46.), (136., 40.)]),
    ] {
        let mut ridge = PathBuilder::new();
        ridge.move_to(0.0, start);
        for chunk in points.chunks_exact(3) {
            let [a, b, c] = chunk else { unreachable!() };
            ridge.cubic_to(a.0, a.1, b.0, b.1, c.0, c.1);
        }
        ridge.line_to(136.0, 82.0);
        ridge.quad_to(136.0, 94.0, 124.0, 94.0);
        ridge.line_to(12.0, 94.0);
        ridge.quad_to(0.0, 94.0, 0.0, 82.0);
        ridge.close();
        paint.set_color(color);
        image.fill_path(&ridge.finish().unwrap(), &paint, FillRule::Winding, scale, None);
    }
    image
}
