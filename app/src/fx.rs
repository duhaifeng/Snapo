//! Pixel effects shared by the canvas preview and the exported picture.
//!
//! A patch is rebuilt only when the object or the underlying pixels change.
//! The same functions paint the saved file.

use image::{Rgba, RgbaImage};

use crate::model::MarkKind;
use crate::tools;

pub fn apply(image: &mut RgbaImage, kind: &MarkKind, color: [u8; 4]) {
    match kind {
        MarkKind::Blur { rect, pixelate: false } => tools::box_blur(image, *rect, 6),
        MarkKind::Blur { rect, pixelate: true } => tools::pixelate(image, *rect, 10),
        MarkKind::Highlight { rect } => multiply(image, *rect, color),
        MarkKind::Spotlight { rect } => dim_outside(image, *rect),
        MarkKind::Magnify { rect, factor } => magnify(image, *rect, *factor),
        _ => {}
    }
}

pub fn is_effect(kind: &MarkKind) -> bool {
    matches!(
        kind,
        MarkKind::Blur { .. } | MarkKind::Highlight { .. } | MarkKind::Spotlight { .. } | MarkKind::Magnify { .. }
    )
}

/// The rectangle of pixels an effect replaces. Spotlight covers the whole picture.
pub fn bounds(image: &RgbaImage, kind: &MarkKind) -> [f32; 4] {
    match kind {
        MarkKind::Blur { rect, .. } | MarkKind::Highlight { rect } | MarkKind::Magnify { rect, .. } => *rect,
        MarkKind::Spotlight { .. } => [0.0, 0.0, image.width() as f32, image.height() as f32],
        _ => [0.0, 0.0, 1.0, 1.0],
    }
}

pub fn signature(kind: &MarkKind) -> u64 {
    let r = match kind {
        MarkKind::Blur { rect, pixelate } => (*rect, if *pixelate { 1u64 } else { 2 }),
        MarkKind::Highlight { rect } => (*rect, 3),
        MarkKind::Spotlight { rect } => (*rect, 4),
        MarkKind::Magnify { rect, factor } => (*rect, 5 + (*factor * 10.0) as u64),
        _ => ([0.0; 4], 0),
    };
    let bits = |v: f32| v.to_bits() as u64;
    bits(r.0[0]) ^ bits(r.0[1]).rotate_left(8) ^ bits(r.0[2]).rotate_left(16) ^ bits(r.0[3]).rotate_left(24) ^ r.1.rotate_left(4)
}

fn multiply(image: &mut RgbaImage, rect: [f32; 4], color: [u8; 4]) {
    let (x0, y0, x1, y1) = tools::clamp_rect(image, rect);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = image.get_pixel(x, y).0;
            let mix = color[3] as u32;
            let mul = |c: u8, m: u8| {
                let product = c as u32 * m as u32 / 255;
                ((c as u32 * (255 - mix) + product * mix) / 255) as u8
            };
            image.put_pixel(x, y, Rgba([mul(p[0], color[0]), mul(p[1], color[1]), mul(p[2], color[2]), p[3]]));
        }
    }
}

fn dim_outside(image: &mut RgbaImage, hole: [f32; 4]) {
    let (x0, y0, x1, y1) = (
        hole[0].floor() as i32,
        hole[1].floor() as i32,
        (hole[0] + hole[2]).ceil() as i32,
        (hole[1] + hole[3]).ceil() as i32,
    );
    for y in 0..image.height() as i32 {
        for x in 0..image.width() as i32 {
            if x >= x0 && x < x1 && y >= y0 && y < y1 {
                continue;
            }
            let p = image.get_pixel(x as u32, y as u32).0;
            image.put_pixel(x as u32, y as u32, Rgba([p[0] / 3, p[1] / 3, p[2] / 3, p[3]]));
        }
    }
}

fn magnify(image: &mut RgbaImage, rect: [f32; 4], factor: f32) {
    let factor = factor.clamp(1.2, 4.0);
    let (x0, y0, x1, y1) = tools::clamp_rect(image, rect);
    let src = image.clone();
    let cx = (rect[0] + rect[2] * 0.5) as i32;
    let cy = (rect[1] + rect[3] * 0.5) as i32;
    for y in y0..y1 {
        for x in x0..x1 {
            let sx = (cx as f32 + (x as i32 - cx) as f32 / factor).round() as i32;
            let sy = (cy as f32 + (y as i32 - cy) as f32 / factor).round() as i32;
            if sx >= 0 && sy >= 0 && (sx as u32) < src.width() && (sy as u32) < src.height() {
                image.put_pixel(x, y, *src.get_pixel(sx as u32, sy as u32));
            }
        }
    }
    crate::paint::line(image, rect[0], rect[1], rect[0] + rect[2], rect[1], [255, 255, 255, 230], 2.0);
    crate::paint::line(image, rect[0], rect[1] + rect[3], rect[0] + rect[2], rect[1] + rect[3], [255, 255, 255, 230], 2.0);
    crate::paint::line(image, rect[0], rect[1], rect[0], rect[1] + rect[3], [255, 255, 255, 230], 2.0);
    crate::paint::line(image, rect[0] + rect[2], rect[1], rect[0] + rect[2], rect[1] + rect[3], [255, 255, 255, 230], 2.0);
}

pub fn patch(base: &RgbaImage, kind: &MarkKind, color: [u8; 4]) -> Option<(RgbaImage, [f32; 4])> {
    if !is_effect(kind) {
        return None;
    }
    let mut copy = base.clone();
    apply(&mut copy, kind, color);
    let rect = bounds(&copy, kind);
    Some((tools::crop(&copy, rect), rect))
}
