//! Stamp artwork. Smooth vector shapes on a 24-unit grid, like the menu icons.

use image::RgbaImage;
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

use crate::model::StampKind;

const GRID: f32 = 24.0;

/// Draws the stamp in the largest square centred in `rect`.
pub fn draw(image: &mut RgbaImage, kind: StampKind, rect: [f32; 4], color: [u8; 4]) {
    let side = rect[2].min(rect[3]);
    if side < 1.0 {
        return;
    }
    let left = rect[0] + (rect[2] - side) * 0.5;
    let top = rect[1] + (rect[3] - side) * 0.5;
    let (x0, y0) = (left.floor(), top.floor());
    let px = side.ceil() as u32 + 1;
    let Some(mut art) = Pixmap::new(px, px) else { return };
    let at = Transform::from_scale(side / GRID, side / GRID).post_translate(left - x0, top - y0);
    let ink = Color::from_rgba8(color[0], color[1], color[2], 255);
    paint_kind(&mut art, kind, at, ink);
    // Opacity applies to the finished stamp, so overlapping parts do not show through.
    for (i, pixel) in art.pixels().iter().enumerate() {
        if pixel.alpha() == 0 {
            continue;
        }
        let c = pixel.demultiply();
        let alpha = (c.alpha() as u32 * color[3] as u32 / 255) as u8;
        let (x, y) = (i as u32 % px, i as u32 / px);
        crate::paint::blend(image, x0 as i32 + x as i32, y0 as i32 + y as i32, [c.red(), c.green(), c.blue(), alpha]);
    }
}

fn paint_kind(art: &mut Pixmap, kind: StampKind, at: Transform, ink: Color) {
    let white = Color::WHITE;
    let mut b = PathBuilder::new();
    if matches!(kind, StampKind::Check | StampKind::Cross | StampKind::Star | StampKind::Bang | StampKind::Question) {
        fill(art, PathBuilder::from_circle(12.0, 12.0, 10.1), at, ink);
    }
    match kind {
        StampKind::Check => {
            b.move_to(7.4, 12.5);
            b.line_to(10.6, 15.7);
            b.line_to(16.6, 9.0);
            stroke(art, b.finish(), at, white, 2.4);
        }
        StampKind::Cross => {
            b.move_to(8.5, 8.5);
            b.line_to(15.5, 15.5);
            b.move_to(15.5, 8.5);
            b.line_to(8.5, 15.5);
            stroke(art, b.finish(), at, white, 2.4);
        }
        StampKind::Star => {
            for i in 0..10 {
                let r = if i % 2 == 0 { 5.8 } else { 2.7 };
                let (sin, cos) = (i as f32 * std::f32::consts::PI / 5.0).sin_cos();
                let (x, y) = (12.0 + r * sin, 12.3 - r * cos);
                if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
            }
            b.close();
            solid(art, b.finish(), at, white);
        }
        StampKind::Bang => {
            b.move_to(12.0, 6.9);
            b.line_to(12.0, 12.7);
            stroke(art, b.finish(), at, white, 2.4);
            fill(art, PathBuilder::from_circle(12.0, 16.7, 1.4), at, white);
        }
        StampKind::Question => {
            b.move_to(8.9, 9.5);
            b.cubic_to(8.9, 7.9, 10.3, 6.7, 12.0, 6.7);
            b.cubic_to(13.7, 6.7, 15.1, 7.9, 15.1, 9.5);
            b.cubic_to(15.1, 11.5, 12.6, 11.6, 12.0, 13.3);
            stroke(art, b.finish(), at, white, 2.2);
            fill(art, PathBuilder::from_circle(12.0, 17.0, 1.35), at, white);
        }
        StampKind::Heart => {
            b.move_to(12.0, 20.6);
            b.cubic_to(9.0, 18.0, 2.6, 14.0, 2.6, 9.0);
            b.cubic_to(2.6, 6.0, 4.9, 3.9, 7.5, 3.9);
            b.cubic_to(9.4, 3.9, 11.0, 4.9, 12.0, 6.5);
            b.cubic_to(13.0, 4.9, 14.6, 3.9, 16.5, 3.9);
            b.cubic_to(19.1, 3.9, 21.4, 6.0, 21.4, 9.0);
            b.cubic_to(21.4, 14.0, 15.0, 18.0, 12.0, 20.6);
            b.close();
            solid(art, b.finish(), at, ink);
        }
        StampKind::Pin => {
            b.move_to(12.0, 21.6);
            b.cubic_to(10.2, 20.0, 4.5, 15.0, 4.5, 10.0);
            b.cubic_to(4.5, 5.86, 7.86, 2.5, 12.0, 2.5);
            b.cubic_to(16.14, 2.5, 19.5, 5.86, 19.5, 10.0);
            b.cubic_to(19.5, 15.0, 13.8, 20.0, 12.0, 21.6);
            b.close();
            solid(art, b.finish(), at, ink);
            fill(art, PathBuilder::from_circle(12.0, 10.0, 3.0), at, white);
        }
        StampKind::Flag => {
            b.move_to(5.0, 3.8);
            b.cubic_to(8.0, 2.4, 10.5, 2.6, 12.5, 3.8);
            b.cubic_to(14.5, 5.0, 16.8, 5.0, 19.6, 3.9);
            b.line_to(19.6, 13.4);
            b.cubic_to(16.8, 14.5, 14.5, 14.5, 12.5, 13.3);
            b.cubic_to(10.5, 12.1, 8.0, 11.9, 5.0, 13.3);
            b.close();
            solid(art, b.finish(), at, ink);
            let mut pole = PathBuilder::new();
            pole.move_to(5.0, 3.4);
            pole.line_to(5.0, 21.2);
            stroke(art, pole.finish(), at, ink, 2.2);
        }
    }
}

fn fill(art: &mut Pixmap, path: Option<Path>, at: Transform, color: Color) {
    let Some(path) = path else { return };
    let mut paint = Paint::default();
    paint.set_color(color);
    art.fill_path(&path, &paint, FillRule::Winding, at, None);
}

fn stroke(art: &mut Pixmap, path: Option<Path>, at: Transform, color: Color, width: f32) {
    let Some(path) = path else { return };
    let mut paint = Paint::default();
    paint.set_color(color);
    let pen = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    art.stroke_path(&path, &paint, &pen, at, None);
}

/// A filled shape with softly rounded corners.
fn solid(art: &mut Pixmap, path: Option<Path>, at: Transform, color: Color) {
    fill(art, path.clone(), at, color);
    stroke(art, path, at, color, 1.2);
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn every_stamp_is_smooth_and_stays_in_its_box() {
        for kind in StampKind::ALL {
            let mut image = RgbaImage::new(120, 80);
            draw(&mut image, kind, [20.0, 10.0, 80.0, 60.0], [231, 16, 16, 255]);
            let inside = |x: u32, y: u32| (29..=91).contains(&x) && (9..=71).contains(&y);
            assert!(image.enumerate_pixels().all(|(x, y, p)| p.0[3] == 0 || inside(x, y)), "{kind:?} leaves its box");
            assert!(image.pixels().any(|p| p.0 == [231, 16, 16, 255]), "{kind:?} uses the chosen colour");
            assert!(image.pixels().any(|p| p.0[3] > 0 && p.0[3] < 255), "{kind:?} has soft edges");
        }
    }

    #[test]
    fn opacity_applies_once_to_the_whole_stamp() {
        for kind in StampKind::ALL {
            let mut image = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 0]));
            draw(&mut image, kind, [8.0, 8.0, 48.0, 48.0], [231, 16, 16, 128]);
            assert_eq!(image.pixels().map(|p| p.0[3]).max(), Some(128), "{kind:?}");
        }
    }
}
