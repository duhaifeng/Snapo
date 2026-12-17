//! Geometry and pixel helpers shared by the on-screen preview and the saved file.
//!
//! Stroke widths, the corner-radius ratio, the arrow control clamp and the text
//! fit factor are the numbers already recorded for this project. See MECHANICS.md.

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, Rgba, RgbaImage};
use std::fs::File;

pub const ARROW_STROKE: f32 = 10.0;
pub const RECT_STROKE: f32 = 5.0;
pub const CORNER_RATIO: f32 = 0.25;
pub const LABEL_SIZE: f32 = 24.0;
pub const ARROW_CONTROL_X: f32 = 0.9;
pub const ARROW_CONTROL_MIN: f32 = 0.6;
pub const ARROW_CONTROL_MAX: f32 = 0.95;
pub const ARROW_CONTROL_Y: f32 = 1.0;
pub const QUALITY_SCALE: f32 = 100.0;
pub const LABEL_AREA: (f32, f32) = (240.0, 48.0);

pub fn blend(image: &mut RgbaImage, x: i32, y: i32, src: [u8; 4]) {
    if x < 0 || y < 0 || x as u32 >= image.width() || y as u32 >= image.height() {
        return;
    }
    let dst = image.get_pixel_mut(x as u32, y as u32);
    let a = src[3] as f32 / 255.0;
    if a <= 0.0 {
        return;
    }
    if a >= 0.999 {
        *dst = Rgba(src);
        return;
    }
    let inv = 1.0 - a;
    let out_a = src[3] as f32 + dst[3] as f32 * inv;
    if out_a <= 0.0 {
        *dst = Rgba([0, 0, 0, 0]);
        return;
    }
    for c in 0..3 {
        dst[c] = ((src[c] as f32 * a + dst[c] as f32 * (dst[3] as f32 / 255.0) * inv) / (out_a / 255.0))
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    dst[3] = out_a.round().clamp(0.0, 255.0) as u8;
}

pub fn disc(image: &mut RgbaImage, cx: f32, cy: f32, radius: f32, color: [u8; 4]) {
    if radius <= 0.0 {
        return;
    }
    let r = radius.ceil() as i32 + 1;
    for y in (cy as i32 - r)..=(cy as i32 + r) {
        for x in (cx as i32 - r)..=(cx as i32 + r) {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx * dx + dy * dy <= radius * radius {
                blend(image, x, y, color);
            }
        }
    }
}

pub fn line(image: &mut RgbaImage, ax: f32, ay: f32, bx: f32, by: f32, color: [u8; 4], width: f32) {
    let steps = ((bx - ax).abs().max((by - ay).abs()).ceil() as usize).max(1);
    let radius = (width / 2.0).max(0.5);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        disc(image, ax + (bx - ax) * t, ay + (by - ay) * t, radius, color);
    }
}

pub fn triangle(image: &mut RgbaImage, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: [u8; 4]) {
    let sign = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
        (p.0 - r.0) * (q.1 - r.1) - (q.0 - r.0) * (p.1 - r.1)
    };
    let d1 = sign(a, b, c);
    let neg = d1 < 0.0;
    let inside = |x: f32, y: f32| {
        let p = (x, y);
        let s1 = sign(p, b, c);
        let s2 = sign(p, c, a);
        let s3 = sign(p, a, b);
        if neg {
            s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0
        } else {
            s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0
        }
    };
    let min_x = a.0.min(b.0).min(c.0).floor() as i32;
    let max_x = a.0.max(b.0).max(c.0).ceil() as i32;
    let min_y = a.1.min(b.1).min(c.1).floor() as i32;
    let max_y = a.1.max(b.1).max(c.1).ceil() as i32;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if inside(x as f32 + 0.5, y as f32 + 0.5) {
                blend(image, x, y, color);
            }
        }
    }
}

pub fn fill_rect(image: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, color: [u8; 4]) {
    if w <= 0 || h <= 0 {
        return;
    }
    for yy in y..(y + h) {
        for xx in x..(x + w) {
            blend(image, xx, yy, color);
        }
    }
}

fn quad(a: (f32, f32), control: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (
        u * u * a.0 + 2.0 * u * t * control.0 + t * t * b.0,
        u * u * a.1 + 2.0 * u * t * control.1 + t * t * b.1,
    )
}

pub fn corner_inset(w: f32, h: f32, ratio: f32) -> f32 {
    w.min(h) * 0.5 * ratio
}

pub fn rounded_rect_path(from: (f32, f32), to: (f32, f32), ratio: f32) -> Vec<(f32, f32)> {
    let x0 = from.0.min(to.0);
    let x1 = from.0.max(to.0);
    let y0 = from.1.min(to.1);
    let y1 = from.1.max(to.1);
    let w = x1 - x0;
    let h = y1 - y0;
    let r = corner_inset(w, h, ratio).min(w * 0.5).min(h * 0.5);
    if r <= 0.0 {
        return vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
    }
    let mut pts = vec![(x0 + r, y0), (x1 - r, y0)];
    for t in 1..=6 {
        let f = t as f32 / 6.0;
        pts.push(quad((x1 - r, y0), (x1, y0), (x1, y0 + r), f));
    }
    pts.push((x1, y1 - r));
    for t in 1..=6 {
        let f = t as f32 / 6.0;
        pts.push(quad((x1, y1 - r), (x1, y1), (x1 - r, y1), f));
    }
    pts.push((x0 + r, y1));
    for t in 1..=6 {
        let f = t as f32 / 6.0;
        pts.push(quad((x0 + r, y1), (x0, y1), (x0, y1 - r), f));
    }
    pts.push((x0, y0 + r));
    for t in 1..=6 {
        let f = t as f32 / 6.0;
        pts.push(quad((x0, y0 + r), (x0, y0), (x0 + r, y0), f));
    }
    pts.push((x0 + r, y0));
    pts
}

pub fn control_x(requested: f32) -> f32 {
    requested.clamp(ARROW_CONTROL_MIN, ARROW_CONTROL_MAX)
}

pub fn arrow_control_point(from: (f32, f32), to: (f32, f32), requested_x: f32) -> (f32, f32) {
    (
        from.0.min(to.0) + (to.0 - from.0).abs() * control_x(requested_x),
        from.1.min(to.1) + (to.1 - from.1).abs() * ARROW_CONTROL_Y,
    )
}

pub fn bezier_points(a: (f32, f32), control: (f32, f32), b: (f32, f32), steps: usize) -> Vec<(f32, f32)> {
    (0..=steps.max(1))
        .map(|i| quad(a, control, b, i as f32 / steps.max(1) as f32))
        .collect()
}

pub fn save_png(image: &RgbaImage, path: &str, fraction: f32) -> image::ImageResult<()> {
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let compression = if fraction >= 0.9 {
        CompressionType::Best
    } else if fraction >= 0.5 {
        CompressionType::Default
    } else {
        CompressionType::Fast
    };
    let encoder = PngEncoder::new_with_quality(File::create(path)?, compression, FilterType::Adaptive);
    encoder.write_image(image.as_raw(), image.width(), image.height(), ExtendedColorType::Rgba8)
}

pub fn save_jpeg(image: &RgbaImage, path: &str, quality: u8) -> image::ImageResult<()> {
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let rgb = image::DynamicImage::ImageRgba8(flatten_on_white(image)).to_rgb8();
    let file = File::create(path)?;
    let mut encoder = JpegEncoder::new_with_quality(file, quality.clamp(1, QUALITY_SCALE as u8));
    encoder.encode(rgb.as_raw(), rgb.width(), rgb.height(), ExtendedColorType::Rgb8)
}

pub fn flatten_on_white(image: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::from_pixel(image.width(), image.height(), Rgba([255, 255, 255, 255]));
    for (x, y, p) in image.enumerate_pixels() {
        blend(&mut out, x as i32, y as i32, p.0);
    }
    out
}

pub fn with_alpha(color: [u8; 4], opacity_percent: f32) -> [u8; 4] {
    let a = (color[3] as f32 * (opacity_percent / 100.0)).round().clamp(0.0, 255.0) as u8;
    [color[0], color[1], color[2], a]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fill factor from the label-sizing formula in MECHANICS.md.
    const TEXT_FILL: f32 = 0.75;

    fn fit_font_size(text: &str, area_w: f32, area_h: f32, base: f32) -> f32 {
        if area_w <= 0.0 || area_h <= 0.0 || text.is_empty() {
            return 0.0;
        }
        let measured = crate::text_draw::measure_width(text, base, 0).max(base);
        let ratio = (measured / (area_w * TEXT_FILL)).max(measured / (area_h * TEXT_FILL));
        if ratio <= 0.0 {
            0.0
        } else {
            (base / ratio).floor()
        }
    }

    #[test]
    fn control_point_stays_inside_the_known_range() {
        assert!((control_x(0.2) - ARROW_CONTROL_MIN).abs() < 1e-6);
        assert!((control_x(2.0) - ARROW_CONTROL_MAX).abs() < 1e-6);
        assert!((control_x(0.9) - 0.9).abs() < 1e-6);
    }

    #[test]
    fn corner_inset_uses_half_the_short_side() {
        let inset = corner_inset(80.0, 40.0, CORNER_RATIO);
        assert!((inset - 5.0).abs() < 1e-4);
    }

    #[test]
    fn font_fit_shrinks_when_the_box_is_small() {
        let fitted = fit_font_size("HELLO", 40.0, 20.0, LABEL_SIZE);
        assert!(fitted < LABEL_SIZE);
        assert_eq!(fit_font_size("", 100.0, 40.0, LABEL_SIZE), 0.0);
    }
}
