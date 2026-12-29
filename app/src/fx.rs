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

/// The pixels an effect reads around itself. `None` when each pixel only depends on itself.
fn reach(mark: &Mark) -> Option<[f32; 4]> {
    let pad = match &mark.kind {
        MarkKind::Blur { pixelate: false, .. } => mark.style.blur.max(0.0) + 2.0,
        MarkKind::Blur { .. } | MarkKind::Magnify { .. } => 2.0,
        _ => return None,
    };
    let [x, y, w, h] = mark.edit_rect();
    Some([x - pad, y - pad, w + pad * 2.0, h + pad * 2.0])
}

fn union(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    [x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y]
}

/// The marks of `below` that show through `mark`, in order, and then `mark` itself.
pub fn stack(below: &[Mark], mark: &Mark) -> Vec<Mark> {
    let mut area = reach(mark).unwrap_or(mark.edit_rect());
    let mut out = vec![mark.clone()];
    for m in below.iter().rev() {
        // Strokes and arrow heads stick out of the bounds.
        let pad = m.style.width * 8.0 + 16.0;
        let [x, y, w, h] = m.bounds();
        let touches = x - pad < area[0] + area[2] && x + w + pad > area[0] && y - pad < area[1] + area[3] && y + h + pad > area[1];
        if touches || matches!(m.kind, MarkKind::Spotlight { .. }) {
            area = reach(m).map_or(area, |r| union(area, r));
            out.push(m.clone());
        }
    }
    out.reverse();
    out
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

/// The pixels under the last mark of `stack`, with the marks below it drawn in, and where they go.
/// Only the part of the picture the effects read is copied.
pub fn patch(base: &RgbaImage, stack: &[Mark]) -> Option<(RgbaImage, [f32; 4])> {
    let (mark, below) = stack.split_last()?;
    if !is_effect(&mark.kind) {
        return None;
    }
    let area = stack.iter().filter_map(reach).fold(mark.edit_rect(), union);
    let (ax, ay, _, _) = tools::clamp_rect(base, area);
    let moved = |m: &Mark| {
        let mut m = m.clone();
        m.translate(-(ax as f32), -(ay as f32));
        m
    };
    // 调用 tools/mod.rs crop、render/mod.rs flatten
    let mut copy = crate::render::flatten(&tools::crop(base, area), &below.iter().map(moved).collect::<Vec<_>>());
    let top = moved(mark);
    apply(&mut copy, &top);
    let (x0, y0, x1, y1) = tools::clamp_rect(base, mark.edit_rect());
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some((tools::crop(&copy, top.edit_rect()), [x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32]))
}
