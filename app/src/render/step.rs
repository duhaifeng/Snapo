//! Step badges: a solid disc with its number. The canvas uploads this raster
//! and the export paints the same one, so the file matches the picture.

use image::RgbaImage;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

use crate::model::{Mark, MarkKind};
use crate::{paint, text_draw};

/// How far from the centre the number may reach, as a share of the radius.
const REACH: f32 = 0.72;

/// The badge's pixels, with its top-left in image space.
pub fn raster(mark: &Mark) -> ([f32; 2], RgbaImage) {
    let MarkKind::Step { center, n, radius } = &mark.kind else {
        return ([0.0, 0.0], RgbaImage::new(1, 1));
    };
    let origin = [(center[0] - radius - 1.0).floor(), (center[1] - radius - 1.0).floor()];
    let side = (radius * 2.0).ceil() as u32 + 3;
    let mut image = RgbaImage::new(side, side);
    let (cx, cy) = (center[0] - origin[0], center[1] - origin[1]);
    let [r, g, b, _] = mark.style.rgba;
    if let (Some(path), Some(mut art)) = (PathBuilder::from_circle(cx, cy, *radius), Pixmap::new(side, side)) {
        let mut ink = Paint::default();
        ink.set_color_rgba8(r, g, b, 255);
        art.fill_path(&path, &ink, FillRule::Winding, Transform::identity(), None);
        for (pixel, out) in art.pixels().iter().zip(image.pixels_mut()) {
            let c = pixel.demultiply();
            out.0 = [c.red(), c.green(), c.blue(), c.alpha()];
        }
    }
    // White on most colours, dark on the light ones.
    let light = 0.3 * r as f32 + 0.59 * g as f32 + 0.11 * b as f32 > 180.0;
    let ink = if light { [30, 32, 36, 255] } else { [255, 255, 255, 255] };
    let label = n.to_string();
    let mut style = mark.style.clone();
    style.bold = true;
    style.underline = false;
    style.align = 1;
    // Shrink a number that is too long for the disc. The last pass always paints.
    for pass in 0..3 {
        // text_draw::layout
        let laid = text_draw::layout(&label, &style, style.font_size.max(8.0) * label.len() as f32, ink).image;
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for (x, y, _) in laid.enumerate_pixels().filter(|(_, _, p)| p.0[3] > 20) {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
        if x0 >= x1 {
            break;
        }
        let half = ((x1 - x0) as f32).hypot((y1 - y0) as f32) * 0.5;
        if pass < 2 && half > radius * REACH && style.font_size > 8.0 {
            style.font_size = (style.font_size * radius * REACH / half).max(8.0);
            continue;
        }
        // Centre the painted digits, not the line box.
        let x = cx - (x0 + x1) as f32 * 0.5;
        let y = cy - (y0 + y1) as f32 * 0.5;
        text_draw::blit(&mut image, x.round() as i32, y.round() as i32, &laid);
        break;
    }
    // Opacity applies to the finished badge, so the disc does not show through the number.
    for pixel in image.pixels_mut() {
        pixel.0 = paint::with_alpha(pixel.0, mark.style.opacity);
    }
    (origin, image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Style;

    #[test]
    fn the_number_is_centred_and_never_leaves_the_disc() {
        for n in [1, 4, 8, 10, 27, 100] {
            for (radius, font_size) in [(10.5, 10.0), (26.0, 24.0), (26.0, 64.0), (67.0, 64.0)] {
                let style = Style { font_size, ..Style::default() };
                let center = [100.3, 80.6];
                let (origin, image) = raster(&Mark::make(1, MarkKind::Step { center, n, radius }, style));
                let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
                for (x, y, p) in image.enumerate_pixels() {
                    // The disc is red, so only the number has green in it.
                    if p.0[3] == 0 || p.0[1] < 100 {
                        continue;
                    }
                    let at = [origin[0] + x as f32 + 0.5, origin[1] + y as f32 + 0.5];
                    let away = (at[0] - center[0]).hypot(at[1] - center[1]);
                    assert!(away < radius - 0.5, "{n} at size {font_size} leaves a disc of {radius}");
                    for i in 0..2 {
                        (lo[i], hi[i]) = (lo[i].min(at[i]), hi[i].max(at[i]));
                    }
                }
                for i in 0..2 {
                    let off = (lo[i] + hi[i]) * 0.5 - center[i];
                    assert!(off.abs() <= 1.1, "{n} at size {font_size} in {radius} is {off} off centre");
                }
            }
        }
    }
}
