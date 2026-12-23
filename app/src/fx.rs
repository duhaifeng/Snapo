//! Pixel effects shared by the canvas preview and the exported picture.
//!
//! A patch is rebuilt only when the object or the underlying pixels change.
//! The same functions paint the saved file.

use image::{Rgba, RgbaImage};

use crate::model::{Mark, MarkKind};
use crate::tools;

pub fn apply(image: &mut RgbaImage, mark: &Mark) {
    let style = &mark.style;
    let color = crate::paint::with_alpha(style.rgba, style.opacity);
    match &mark.kind {
        // tools::box_blur, tools::pixelate
        MarkKind::Blur { rect, pixelate: false } => tools::box_blur(image, *rect, style.blur as i32),
        MarkKind::Blur { rect, pixelate: true } => tools::pixelate(image, *rect, style.block as u32),
        MarkKind::Highlight { rect } => multiply(image, *rect, color),
        MarkKind::Spotlight { rect } => dim_outside(image, *rect, color[3]),
        MarkKind::Magnify { rect } => magnify(image, *rect, style.zoom),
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

/// Changes whenever the mark would paint a different patch.
pub fn signature(mark: &Mark) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    let style = &mark.style;
    mark.tool_family().label().hash(&mut hash);
    style.rgba.hash(&mut hash);
    let [x, y, w, h] = mark.edit_rect();
    for v in [x, y, w, h, style.opacity, style.blur, style.block, style.zoom] {
        v.to_bits().hash(&mut hash);
    }
    hash.finish()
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

/// Full opacity leaves a third of the light. Lower opacity dims less.
fn dim_outside(image: &mut RgbaImage, hole: [f32; 4], alpha: u8) {
    let keep = 255 - alpha as u32 * 170 / 255;
    let dim = |c: u8| (c as u32 * keep / 255) as u8;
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
            image.put_pixel(x as u32, y as u32, Rgba([dim(p[0]), dim(p[1]), dim(p[2]), p[3]]));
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

pub fn patch(base: &RgbaImage, mark: &Mark) -> Option<(RgbaImage, [f32; 4])> {
    if !is_effect(&mark.kind) {
        return None;
    }
    let mut copy = base.clone();
    apply(&mut copy, mark);
    let rect = bounds(&copy, &mark.kind);
    Some((tools::crop(&copy, rect), rect))
}
