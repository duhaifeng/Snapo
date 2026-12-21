//! Speech balloons. The canvas uploads this raster and the export paints the
//! same function, so the file matches the picture.

use image::RgbaImage;

use crate::model::{Mark, MarkKind};
use crate::paint::{self, with_alpha};
use crate::text_draw;

/// The same pixels the canvas uploads, with the balloon's top-left in image space.
pub fn raster(mark: &Mark) -> ([f32; 2], RgbaImage) {
    let rect = mark.edit_rect();
    let tail = match &mark.kind {
        MarkKind::Callout { tail, .. } => *tail,
        _ => [rect[0], rect[1]],
    };
    let min_x = (rect[0].min(tail[0]) - 6.0).floor();
    let min_y = (rect[1].min(tail[1]) - 6.0).floor();
    let max_x = ((rect[0] + rect[2]).max(tail[0]) + 6.0).ceil();
    let max_y = ((rect[1] + rect[3]).max(tail[1]) + 6.0).ceil();
    let w = (max_x - min_x).ceil().max(1.0) as u32;
    let h = (max_y - min_y).ceil().max(1.0) as u32;
    let mut image = RgbaImage::new(w, h);
    let mut shifted = mark.clone();
    shifted.translate(-min_x, -min_y);
    stamp(&mut image, &shifted);
    ([min_x, min_y], image)
}

pub fn stamp(image: &mut RgbaImage, mark: &Mark) {
    let MarkKind::Callout { rect, tail, text } = &mark.kind else {
        return;
    };
    let fill = mark.style.fill;
    let outline = with_alpha(mark.style.rgba, mark.style.opacity);
    let width = mark.style.width.max(1.0);
    let (x, y, w, h) = (rect[0], rect[1], rect[2], rect[3]);
    match mark.style.balloon {
        1 => {
            fill_box(image, x, y, w, h, fill);
            stroke_box(image, x, y, w, h, outline, width);
            tail_triangle(image, x, y, w, h, *tail, fill, outline, width);
        }
        2 => {
            fill_ellipse(image, x, y, w, h, fill);
            stroke_ellipse(image, x, y, w, h, outline, width);
            tail_triangle(image, x, y, w, h, *tail, fill, outline, width);
        }
        3 => {
            fill_ellipse(image, x, y, w, h, fill);
            stroke_ellipse(image, x, y, w, h, outline, width);
            thought(image, x, y, w, h, *tail, fill, outline);
        }
        _ => {
            fill_round(image, x, y, w, h, fill);
            stroke_round(image, x, y, w, h, outline, width);
            tail_triangle(image, x, y, w, h, *tail, fill, outline, width);
        }
    }
    if text.trim().is_empty() {
        return;
    }
    let inner = (w - 16.0).max(20.0);
    let laid = text_draw::layout(text, &mark.style, inner, mark.style.text_rgba);
    let dx = x + (w - laid.image.width() as f32) * 0.5;
    // Center the painted glyphs, not the line box. The CJK face leaves a large
    // gap under the characters, which otherwise lifts them off the balloon's midline.
    let (_, dy) = text_draw::placed_origin([x, y, w, h], &laid.image);
    text_draw::blit(image, dx.round() as i32, dy.round() as i32, &laid.image);
}

fn fill_box(image: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, color: [u8; 4]) {
    if color[3] == 0 {
        return;
    }
    paint::fill_rect(image, x as i32, y as i32, w as i32, h as i32, color);
}

fn stroke_box(image: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, color: [u8; 4], width: f32) {
    paint::line(image, x, y, x + w, y, color, width);
    paint::line(image, x + w, y, x + w, y + h, color, width);
    paint::line(image, x + w, y + h, x, y + h, color, width);
    paint::line(image, x, y + h, x, y, color, width);
}

fn fill_round(image: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, color: [u8; 4]) {
    if color[3] == 0 {
        return;
    }
    let r = (w.min(h) * 0.18).clamp(4.0, 18.0);
    paint::fill_rect(image, (x + r) as i32, y as i32, (w - r * 2.0) as i32, h as i32, color);
    paint::fill_rect(image, x as i32, (y + r) as i32, w as i32, (h - r * 2.0) as i32, color);
    for (cx, cy) in [(x + r, y + r), (x + w - r, y + r), (x + r, y + h - r), (x + w - r, y + h - r)] {
        paint::disc(image, cx, cy, r, color);
    }
}

fn stroke_round(image: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, color: [u8; 4], width: f32) {
    let path = paint::rounded_rect_path((x, y), (x + w, y + h), 0.18);
    for pair in path.windows(2) {
        paint::line(image, pair[0].0, pair[0].1, pair[1].0, pair[1].1, color, width);
    }
}

fn fill_ellipse(image: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, color: [u8; 4]) {
    if color[3] == 0 {
        return;
    }
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let y0 = y.floor() as i32;
    let y1 = (y + h).ceil() as i32;
    let x0 = x.floor() as i32;
    let x1 = (x + w).ceil() as i32;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let nx = (px as f32 - cx) / rx.max(1.0);
            let ny = (py as f32 - cy) / ry.max(1.0);
            if nx * nx + ny * ny <= 1.0 {
                put(image, px, py, color);
            }
        }
    }
}

fn stroke_ellipse(image: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, color: [u8; 4], width: f32) {
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let steps = 64;
    let mut prev = (cx + rx, cy);
    for i in 1..=steps {
        let t = i as f32 / steps as f32 * std::f32::consts::TAU;
        let p = (cx + rx * t.cos(), cy + ry * t.sin());
        paint::line(image, prev.0, prev.1, p.0, p.1, color, width);
        prev = p;
    }
}

fn tail_triangle(
    image: &mut RgbaImage,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    tail: [f32; 2],
    fill: [u8; 4],
    outline: [u8; 4],
    width: f32,
) {
    let a = (x + w * 0.28, y + h - 1.0);
    let b = (x + w * 0.55, y + h - 1.0);
    if fill[3] > 0 {
        paint::triangle(image, a, b, (tail[0], tail[1]), fill);
    }
    paint::line(image, a.0, a.1, tail[0], tail[1], outline, width);
    paint::line(image, b.0, b.1, tail[0], tail[1], outline, width);
}

fn thought(image: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, tail: [f32; 2], fill: [u8; 4], outline: [u8; 4]) {
    let from = [x + w * 0.35, y + h];
    for (t, r) in [(0.35, 7.0), (0.62, 5.0), (0.88, 3.5)] {
        let cx = from[0] + (tail[0] - from[0]) * t;
        let cy = from[1] + (tail[1] - from[1]) * t;
        if fill[3] > 0 {
            paint::disc(image, cx, cy, r, fill);
        }
        paint::disc(image, cx, cy, r.max(outline_ring(r)), outline);
        if fill[3] > 0 {
            paint::disc(image, cx, cy, (r - 1.2).max(1.0), fill);
        }
    }
}

fn outline_ring(r: f32) -> f32 {
    r
}

fn put(image: &mut RgbaImage, x: i32, y: i32, color: [u8; 4]) {
    if x < 0 || y < 0 || x >= image.width() as i32 || y >= image.height() as i32 || color[3] == 0 {
        return;
    }
    let dest = image.get_pixel_mut(x as u32, y as u32);
    if dest.0[3] == 0 || color[3] == 255 {
        *dest = image::Rgba(color);
        return;
    }
    let a = color[3] as f32 / 255.0;
    let inv = 1.0 - a;
    for i in 0..3 {
        dest.0[i] = (color[i] as f32 * a + dest.0[i] as f32 * inv).round() as u8;
    }
    dest.0[3] = (color[3] as f32 + dest.0[3] as f32 * inv).round().min(255.0) as u8;
}
