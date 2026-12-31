//! Editor-only materials. The frosted layer samples our own backdrop, never
//! the document or the desktop. All dimensions below are in logical points.

use egui::{pos2, vec2, Color32, Id, Mesh, Painter, Rect, Response, Shape, Vec2};

use super::{accent, accent_deep, c, lit};

// Two overlapping folds of light around the quieter centre of the work area.
// Generate a small, softened version for the glass as well as the sharp one.
fn backdrop(light: bool, frost: bool) -> egui::ColorImage {
    let [w, h] = if frost { [80, 48] } else { [960, 576] };
    let mut pixels = Vec::with_capacity(w * h);
    let base = if light { [244., 247., 255.] } else { [10., 15., 30.] };
    let violet = if light { [171., 153., 255.] } else { [99., 63., 205.] };
    let blue = if light { [99., 184., 255.] } else { [20., 108., 221.] };
    let ice = if light { [255., 255., 255.] } else { [104., 224., 255.] };
    for j in 0..h {
        let y = (j as f32 + 0.5) / h as f32;
        for i in 0..w {
            let x = (i as f32 + 0.5) / w as f32;
            let mut rgb = base;
            let mut mix = |color: [f32; 3], t: f32| {
                for (v, target) in rgb.iter_mut().zip(color) {
                    *v += (target - *v) * t;
                }
            };
            let glow = |d: f32, width: f32| 1.0 / (1.0 + (d / width).powi(2));
            mix(violet, 0.41 * glow(x + y * 0.55, 0.29));
            mix(blue, 0.26 * glow(x - 0.98 + y * 0.3, 0.35));
            let left = y - 0.23 - x * (3.42 - 4.46 * x);
            let right = x - 0.83 + 0.55 * y * y;
            for (d, color, power) in [
                (left, violet, 0.86 * (1. - 2.0 * x).max(0.)),
                (right, blue, 0.95),
                (y - 0.57 - x * (1.16 - 0.62 * x), blue, 0.8),
                (right - 0.2 + 0.37 * y - 0.24 * y * y, violet, 0.82),
            ] {
                let width = if frost { 0.036 } else { 0.002 };
                let face = (0.5 + d / (2.0 * width)).clamp(0.0, 1.0);
                mix(color, power * (0.14 + 0.84 * face) * glow(d - 0.025, 0.09));
                let reflection = if frost { 0.17 } else { 0.55 };
                mix(ice, power * (0.2 * glow(d - 0.018, 0.03) + reflection * glow(d, width)));
            }
            pixels.push(Color32::from_rgb(rgb[0] as u8, rgb[1] as u8, rgb[2] as u8));
        }
    }
    egui::ColorImage::new([w, h], pixels)
}

fn texture(p: &Painter, frost: bool) -> egui::TextureId {
    let light = lit();
    let key = Id::unique(("glass-backdrop", light, frost));
    if let Some(tex) = p.ctx().data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return tex.id();
    }
    let tex = p.ctx().load_texture("glass", backdrop(light, frost), egui::TextureOptions::LINEAR);
    let id = tex.id();
    p.ctx().data_mut(|d| d.insert_temp(key, tex));
    id
}

pub fn background(p: &Painter, screen: Rect, welcome: bool) {
    let corners = super::window_corners(true, true);
    let shape = egui::epaint::RectShape::filled(screen, corners, Color32::WHITE)
        .with_texture(texture(p, !welcome), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)));
    p.add(shape);
    if !welcome {
        p.rect_filled(screen, corners, super::chrome().gamma_multiply(0.64));
    }
}

pub fn panel(p: &Painter, r: Rect, radius: f32) {
    let radius = radius.min(0.5 * r.width().min(r.height()));
    if radius < 3.0 || !p.clip_rect().intersects(r) {
        return;
    }
    super::shadow(p, r, radius as u8);
    // Bend the frosted texture inwards along the curved rim. The face itself
    // stays aligned with the window, even when a panel moves or resizes.
    let edge = bevel_mesh(p, r, radius, 1.);
    let mut glass = edge.clone();
    glass.texture_id = texture(p, true);
    let screen = p.ctx().content_rect();
    for strip in glass.vertices.chunks_exact_mut(4) {
        let inward = (strip[3].pos - strip[0].pos).normalized();
        for (v, shift) in strip.iter_mut().zip([36., 24., 11., 0.]) {
            v.uv = ((v.pos + inward * shift - screen.min) / screen.size()).to_pos2();
            v.color = Color32::WHITE;
        }
        strip[0].color = Color32::TRANSPARENT;
    }
    let center = glass.vertices.last_mut().expect("bevel mesh has a centre vertex");
    center.uv = ((r.center() - screen.min) / screen.size()).to_pos2();
    center.color = Color32::WHITE;
    p.add(Shape::mesh(glass));
    let tint = c([21, 25, 41], [249, 251, 255]);
    p.rect_filled(r, radius, tint.gamma_multiply(if lit() { 0.47 } else { 0.65 }));
    p.add(Shape::mesh(edge));
}

/// Concentric rounded contours form the polished lip, its inner shadow and
/// the face. Light catches opposite edges and follows the pointer locally.
pub fn bevel(p: &Painter, r: Rect, radius: f32, strength: f32) {
    let radius = radius.min(0.5 * r.width().min(r.height()));
    if radius < 3.0 || !p.clip_rect().intersects(r) {
        return;
    }
    p.add(Shape::mesh(bevel_mesh(p, r, radius, strength)));
}

// Four vertices per contour sample, followed by one shared centre vertex.
fn bevel_mesh(p: &Painter, r: Rect, radius: f32, strength: f32) -> Mesh {
    let pointer = p.ctx().pointer_hover_pos();
    let light = lit();
    let mut mesh = Mesh::default();
    let inner = r.shrink(radius);
    let steps = (radius * 0.6).ceil().clamp(5., 18.) as usize;
    let samples = 4 * (steps + 1) + ((inner.width() + inner.height()) / 20.).ceil() as usize;
    mesh.vertices.reserve(samples * 4 + 1);
    mesh.indices.reserve(samples * 21);
    let mut contour = |center: egui::Pos2, normal: Vec2| {
        let outer = center + normal * radius;
        let t = (outer.y - r.top()) / r.height();
        let shine = normal.dot(vec2(-0.52, -0.85));
        let near = pointer.map_or(0., |pos| 1. / (1. + pos.distance_sq(outer) / 5400.));
        let glint = shine.powi(4) * (0.88 + 0.12 * shine) + near * 0.78;
        let white = |alpha: f32| Color32::from_white_alpha((alpha * strength) as u8);
        let black = |alpha: f32| Color32::from_black_alpha((alpha * strength) as u8);
        let face = if light { white(46. * (1. - t)) } else { white(20. * (1. - t)) };
        let rim = if light { white(84. + 204. * glint) } else { white(32. + 198. * glint) };
        let lip = if shine > 0. { white(14. + 42. * glint) } else { black(14. - 22. * shine) };
        for (depth, color) in [(0., Color32::TRANSPARENT), (0.65, rim), (1.45, lip), ((radius * 0.52).min(6.0), face)] {
            mesh.colored_vertex(outer - normal * depth, color);
        }
    };
    let corners = [inner.right_top(), inner.right_bottom(), inner.left_bottom(), inner.left_top()];
    for (i, &corner) in corners.iter().enumerate() {
        for j in 0..=steps {
            let angle = (i as f32 - 1. + j as f32 / steps as f32) * std::f32::consts::FRAC_PI_2;
            contour(corner, Vec2::angled(angle));
        }
        // Subdivide long straight spans so the moving highlight stays local.
        let next = corners[(i + 1) % 4];
        let segments = (next.distance(corner) / 40.).ceil() as usize;
        for j in 1..segments {
            let normal = [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y][i];
            contour(corner.lerp(next, j as f32 / segments as f32), normal);
        }
    }
    let count = mesh.vertices.len() as u32;
    mesh.colored_vertex(r.center(), Color32::TRANSPARENT);
    for a in (0..count).step_by(4) {
        let b = (a + 4) % count;
        for j in 0..3 {
            mesh.add_triangle(a + j, b + j, b + j + 1);
            mesh.add_triangle(a + j, b + j + 1, a + j + 1);
        }
        mesh.add_triangle(a + 3, b + 3, count);
    }
    mesh
}

pub fn button(p: &Painter, r: Rect, hit: &Response, primary: bool) {
    let down = hit.is_pointer_button_down_on();
    let hot = hit.hovered() || hit.has_focus();
    let radius = (r.height() * 0.5).min(22.0);
    let r = r.shrink(if down { 1.0 } else { 0.0 });
    let shadow = egui::epaint::Shadow {
        offset: [0, if down { 1 } else { 3 }],
        blur: if primary { 14 } else { 7 },
        spread: 0,
        color: if primary { accent_deep().gamma_multiply(0.38) } else { Color32::from_black_alpha(32) },
    };
    p.add(shadow.as_shape(r, radius as u8));
    let fill = if primary {
        if down {
            accent_deep()
        } else {
            accent()
        }
    } else if lit() {
        Color32::from_white_alpha(if hot { 246 } else { 195 })
    } else {
        Color32::from_white_alpha(if hot { 46 } else { 24 })
    };
    p.rect_filled(r, radius, fill);
    bevel(
        p,
        r,
        radius,
        if down {
            0.4
        } else if hot {
            1.2
        } else {
            0.9
        },
    );
    if hit.hovered() {
        p.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

pub fn knob(p: &Painter, at: egui::Pos2, radius: f32) {
    let r = Rect::from_center_size(at, Vec2::splat(radius * 2.0));
    let shadow = egui::epaint::Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(98) };
    p.add(shadow.as_shape(r, radius as u8));
    p.circle_filled(at, radius, super::knob());
    bevel(p, r, radius, 1.);
}

pub fn toggle(p: &Painter, track: Rect, t: f32, color: Color32) {
    let radius = track.height() * 0.5;
    p.rect_filled(track, radius, color);
    bevel(p, track, radius, 0.8);
    let x = track.left() + radius + t * (track.width() - track.height());
    knob(p, pos2(x, track.center().y), radius - 2.);
}
