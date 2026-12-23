//! Speech balloons. The canvas uploads this raster and the export paints the
//! same function, so the file matches the picture.

use image::RgbaImage;
use tiny_skia::{FillRule, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

use crate::model::{Mark, MarkKind};
use crate::paint;
use crate::text_draw;

/// The whole pixels a balloon can touch: body, tail and outline.
fn bounds(mark: &Mark) -> [f32; 4] {
    let rect = mark.edit_rect();
    let tail = match &mark.kind {
        MarkKind::Callout { tail, .. } => *tail,
        _ => [rect[0], rect[1]],
    };
    let pad = 6.0 + mark.style.width;
    let x0 = (rect[0].min(tail[0]) - pad).floor();
    let y0 = (rect[1].min(tail[1]) - pad).floor();
    let x1 = ((rect[0] + rect[2]).max(tail[0]) + pad).ceil();
    let y1 = ((rect[1] + rect[3]).max(tail[1]) + pad).ceil();
    [x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0)]
}

/// The same pixels the canvas uploads, with the balloon's top-left in image space.
pub fn raster(mark: &Mark) -> ([f32; 2], RgbaImage) {
    let [x0, y0, bw, bh] = bounds(mark);
    let mut image = RgbaImage::new(bw as u32, bh as u32);
    let MarkKind::Callout { rect, tail, text } = &mark.kind else {
        return ([x0, y0], image);
    };
    let (x, y, w, h) = (rect[0], rect[1], rect[2], rect[3]);
    if let (Some(path), Some(mut art)) = (outline(*rect, *tail, mark.style.balloon), Pixmap::new(bw as u32, bh as u32)) {
        let at = Transform::from_translate(-x0, -y0);
        let mut ink = Paint::default();
        let [r, g, b, a] = mark.style.fill;
        if a > 0 {
            ink.set_color_rgba8(r, g, b, a);
            art.fill_path(&path, &ink, FillRule::Winding, at, None);
        }
        let [r, g, b, a] = mark.style.rgba;
        ink.set_color_rgba8(r, g, b, a);
        let pen = Stroke { width: mark.style.width.max(1.0), line_join: LineJoin::Round, ..Stroke::default() };
        art.stroke_path(&path, &ink, &pen, at, None);
        // Opacity applies to the finished balloon, so the outline does not show the fill under it.
        for (i, pixel) in art.pixels().iter().enumerate() {
            if pixel.alpha() == 0 {
                continue;
            }
            let c = pixel.demultiply();
            let (px, py) = (i as i32 % bw as i32, i as i32 / bw as i32);
            // paint::with_alpha, paint::blend
            let color = paint::with_alpha([c.red(), c.green(), c.blue(), c.alpha()], mark.style.opacity);
            paint::blend(&mut image, px, py, color);
        }
    }
    if text.trim().is_empty() {
        return ([x0, y0], image);
    }
    let inner = (w - 16.0).max(20.0);
    let laid = text_draw::layout(text, &mark.style, inner, mark.style.text_rgba);
    let dx = x + (w - laid.image.width() as f32) * 0.5;
    // Center the painted glyphs, not the line box. The CJK face leaves a large
    // gap under the characters, which otherwise lifts them off the balloon's midline.
    let (_, dy) = text_draw::placed_origin([x, y, w, h], &laid.image);
    text_draw::blit(&mut image, (dx - x0).round() as i32, (dy - y0).round() as i32, &laid.image);
    ([x0, y0], image)
}

/// Lays the canvas raster on the exported picture.
pub fn stamp(image: &mut RgbaImage, mark: &Mark) {
    let (origin, art) = raster(mark);
    for (x, y, p) in art.enumerate_pixels() {
        paint::blend(image, origin[0] as i32 + x as i32, origin[1] as i32 + y as i32, p.0);
    }
}

/// Body and tail as one closed path. Stroking them separately left the body's
/// edge running across the opening of the tail.
fn outline(rect: [f32; 4], tail: [f32; 2], balloon: u8) -> Option<Path> {
    let [x, y, w, h] = rect;
    let [tx, ty] = tail;
    let mut b = PathBuilder::new();
    if balloon == 2 || balloon == 3 {
        let (cx, cy) = (x + w * 0.5, y + h * 0.5);
        let (rx, ry) = ((w * 0.5).max(1.0), (h * 0.5).max(1.0));
        let (nx, ny) = ((tx - cx) / rx, (ty - cy) / ry);
        let outside = nx * nx + ny * ny > 1.0;
        let aim = ny.atan2(nx);
        // Leave a gap around the direction of the tail and close it through the tip.
        let gap = if balloon == 2 && outside { 0.2 } else { 0.0 };
        let steps = 120;
        for i in 0..=steps {
            let t = aim + gap + (std::f32::consts::TAU - gap * 2.0) * i as f32 / steps as f32;
            let (px, py) = (cx + rx * t.cos(), cy + ry * t.sin());
            if i == 0 { b.move_to(px, py) } else { b.line_to(px, py) }
        }
        if gap > 0.0 {
            b.line_to(tx, ty);
        }
        b.close();
        if balloon == 3 && outside {
            let (fx, fy) = (cx + rx * aim.cos(), cy + ry * aim.sin());
            for (t, r) in [(0.35, 7.0), (0.62, 5.0), (0.88, 3.5)] {
                b.push_circle(fx + (tx - fx) * t, fy + (ty - fy) * t, r);
            }
        }
        return b.finish();
    }
    let r = if balloon == 1 { 0.0 } else { (w.min(h) * 0.18).clamp(4.0, 18.0).min(w * 0.5).min(h * 0.5) };
    // Clockwise from the top edge: where each side starts, its direction, its
    // length, and how far the tip lies beyond it. The tail leaves the farthest one.
    let sides = [
        ((x, y), (1.0, 0.0), w, y - ty),
        ((x + w, y), (0.0, 1.0), h, tx - (x + w)),
        ((x + w, y + h), (-1.0, 0.0), w, ty - (y + h)),
        ((x, y + h), (0.0, -1.0), h, x - tx),
    ];
    let far = sides.iter().map(|s| s.3).fold(0.0, f32::max);
    let mut open = far > 0.0;
    b.move_to(x + r, y);
    for i in 0..4 {
        let ((sx, sy), (dx, dy), len, beyond) = sides[i];
        if open && beyond == far {
            open = false;
            let half = (w.min(h) * 0.16).clamp(5.0, 18.0).min((len * 0.5 - r).max(0.0));
            let along = (tx - sx) * dx + (ty - sy) * dy;
            // Follow the tip, but stay on the straight part of the side.
            let mid = (len * 0.5 + (along - len * 0.5) * 0.6).max(r + half).min(len - r - half);
            b.line_to(sx + dx * (mid - half), sy + dy * (mid - half));
            b.line_to(tx, ty);
            b.line_to(sx + dx * (mid + half), sy + dy * (mid + half));
        }
        b.line_to(sx + dx * (len - r), sy + dy * (len - r));
        if r > 0.0 {
            let ((ex, ey), (nx, ny), ..) = sides[(i + 1) % 4];
            b.quad_to(ex, ey, ex + nx * r, ey + ny * r);
        }
    }
    b.close();
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Style;

    /// The tail opens into the body: no line crosses its base, and the outline has no leak.
    #[test]
    fn the_tail_opens_into_the_body_on_every_side() {
        let (rect, mid) = ([60.0, 60.0, 200.0, 100.0], [160.0, 110.0]);
        for balloon in 0..3u8 {
            // The tip, and the point where the tail meets the body.
            for (tail, base) in [
                ([160.0, 200.0], [160.0, 160.0]),
                ([160.0, 20.0], [160.0, 60.0]),
                ([20.0, 110.0], [60.0, 110.0]),
                ([300.0, 110.0], [260.0, 110.0]),
            ] {
                let mut style = Style { width: 2.0, ..Style::default() };
                style.balloon = balloon;
                let mark = Mark::make(1, MarkKind::Callout { rect, tail, text: String::new() }, style);
                let (origin, mut image) = raster(&mark);
                let at = |p: [f32; 2]| ((p[0] - origin[0]) as u32, (p[1] - origin[1]) as u32);
                let (bx, by) = at(base);
                for (x, y) in (bx - 3..=bx + 3).flat_map(|x| (by - 3..=by + 3).map(move |y| (x, y))) {
                    assert_eq!(image.get_pixel(x, y).0[3], 0, "style {balloon}, tail {tail:?}: a line crosses the opening");
                }
                let (cx, cy) = at(mid);
                crate::tools::flood_fill(&mut image, cx as i32, cy as i32, [0, 0, 255, 255], 0, 100.0);
                assert_eq!(image.get_pixel(bx, by).0, [0, 0, 255, 255], "the body and the tail are one space");
                assert_eq!(image.get_pixel(0, 0).0[3], 0, "style {balloon}, tail {tail:?}: the outline leaks");
            }
        }
    }
}
