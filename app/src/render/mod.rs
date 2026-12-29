//! Flatten marks onto a picture at the picture's own pixel size.

pub mod stamp;
pub mod step;

use image::{ImageEncoder, RgbaImage};
#[cfg(test)]
use image::Rgba;

use crate::model::{Mark, MarkKind, ShapeKind};
use crate::paint::{self, with_alpha};

pub fn flatten(base: &RgbaImage, marks: &[Mark]) -> RgbaImage {
    let mut image = base.clone();
    for mark in marks {
        draw_mark(&mut image, mark);
    }
    image
}

fn color_of(mark: &Mark) -> [u8; 4] {
    with_alpha(mark.style.rgba, mark.style.opacity)
}

fn draw_mark(image: &mut RgbaImage, mark: &Mark) {
    draw_mark_body(image, mark);
}

fn draw_mark_body(image: &mut RgbaImage, mark: &Mark) {
    let color = color_of(mark);
    match &mark.kind {
        MarkKind::Arrow { a, b, bend } => draw_arrow(image, *a, *b, *bend, mark, color),
        MarkKind::Text { rect, text } => {
            let mut style = mark.style.clone();
            style.align = 0;
            let laid = crate::text_draw::layout(text, &style, rect[2].max(8.0), color);
            let (x, y) = crate::text_draw::placed_origin(*rect, &laid.image);
            crate::text_draw::blit(image, x.round() as i32, y.round() as i32, &laid.image);
        }
        MarkKind::Callout { .. } => {
            crate::balloon::stamp(image, mark);
        }
        MarkKind::Shape { kind, a, b, .. } => match kind {
            ShapeKind::Rect => stroke_rect(image, *a, *b, color, mark, 0.0),
            ShapeKind::RoundRect => stroke_rect(image, *a, *b, color, mark, mark.style.corner),
            ShapeKind::Ellipse => stroke_ellipse(image, *a, *b, color, mark),
            ShapeKind::Line => {
                if mark.style.dashed {
                    dash_line(image, a[0], a[1], b[0], b[1], color, mark.style.width);
                } else {
                    paint::line(image, a[0], a[1], b[0], b[1], color, mark.style.width);
                }
            }
        },
        MarkKind::Stamp { kind, rect } => stamp::draw(image, *kind, *rect, color),
        MarkKind::Blur { .. } | MarkKind::Highlight { .. } | MarkKind::Spotlight { .. } | MarkKind::Magnify { .. } => {
            // fx::apply
            crate::fx::apply(image, mark);
        }
        MarkKind::Step { .. } => {
            // step::raster
            let (origin, art) = step::raster(mark);
            for (x, y, p) in art.enumerate_pixels() {
                paint::blend(image, origin[0] as i32 + x as i32, origin[1] as i32 + y as i32, p.0);
            }
        }
        MarkKind::Pen { pts } => {
            for pair in pts.windows(2) {
                if mark.style.dashed {
                    dash_line(image, pair[0][0], pair[0][1], pair[1][0], pair[1][1], color, mark.style.width);
                } else {
                    paint::line(image, pair[0][0], pair[0][1], pair[1][0], pair[1][1], color, mark.style.width);
                }
            }
        }
        MarkKind::Image { rect, png } => draw_image(image, *rect, png, mark.style.opacity),
    }
}

pub fn decode_png(bytes: &[u8]) -> Option<RgbaImage> {
    image::load_from_memory(bytes).ok().map(|img| img.to_rgba8())
}

fn draw_image(image: &mut RgbaImage, rect: [f32; 4], png: &[u8], opacity: f32) {
    let Some(src) = decode_png(png) else {
        return;
    };
    let w = rect[2].round().max(1.0) as u32;
    let h = rect[3].round().max(1.0) as u32;
    let scaled = if src.width() == w && src.height() == h {
        src
    } else {
        image::imageops::resize(&src, w, h, image::imageops::FilterType::Triangle)
    };
    let ox = rect[0].round() as i32;
    let oy = rect[1].round() as i32;
    for (x, y, p) in scaled.enumerate_pixels() {
        paint::blend(image, ox + x as i32, oy + y as i32, with_alpha(p.0, opacity));
    }
}

fn draw_arrow(image: &mut RgbaImage, a: [f32; 2], b: [f32; 2], bend: Option<[f32; 2]>, mark: &Mark, color: [u8; 4]) {
    let pts: Vec<(f32, f32)> = if let Some(c) = bend {
        paint::bezier_points((a[0], a[1]), (c[0], c[1]), (b[0], b[1]), 24)
    } else if mark.style.curved {
        let c = paint::arrow_control_point((a[0], a[1]), (b[0], b[1]), paint::ARROW_CONTROL_X);
        paint::bezier_points((a[0], a[1]), c, (b[0], b[1]), 24)
    } else {
        vec![(a[0], a[1]), (b[0], b[1])]
    };
    for pair in pts.windows(2) {
        if mark.style.dashed {
            dash_line(image, pair[0].0, pair[0].1, pair[1].0, pair[1].1, color, mark.style.width);
        } else {
            paint::line(image, pair[0].0, pair[0].1, pair[1].0, pair[1].1, color, mark.style.width);
        }
    }
    if let (Some(prev), Some(end)) = (pts.iter().rev().nth(1), pts.last()) {
        head(image, (prev.0, prev.1), (end.0, end.1), mark.style.width, mark.style.end_size, color);
    }
}

fn head(image: &mut RgbaImage, from: (f32, f32), to: (f32, f32), width: f32, size: f32, color: [u8; 4]) {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let ux = dx / len;
    let uy = dy / len;
    let head_len = (width * (0.7 + size * 0.85)).max(8.0);
    let half = head_len * 0.42;
    let bx = to.0 - ux * head_len;
    let by = to.1 - uy * head_len;
    // Two strokes, like canvas::paint_arrow_head.
    paint::line(image, to.0, to.1, bx - uy * half, by + ux * half, color, width);
    paint::line(image, to.0, to.1, bx + uy * half, by - ux * half, color, width);
}

fn stroke_rect(image: &mut RgbaImage, a: [f32; 2], b: [f32; 2], color: [u8; 4], mark: &Mark, ratio: f32) {
    let path = paint::rounded_rect_path((a[0], a[1]), (b[0], b[1]), ratio);
    // The outline goes on top of the fill, like canvas::paint_shape.
    if mark.style.fill[3] > 0 {
        paint::fill_convex(image, &path, with_alpha(mark.style.fill, mark.style.opacity));
    }
    stroke_path(image, &path, color, mark.style.width, mark.style.dashed);
}

fn stroke_path(image: &mut RgbaImage, path: &[(f32, f32)], color: [u8; 4], width: f32, dashed: bool) {
    for pair in path.windows(2) {
        if dashed {
            dash_line(image, pair[0].0, pair[0].1, pair[1].0, pair[1].1, color, width);
        } else {
            paint::line(image, pair[0].0, pair[0].1, pair[1].0, pair[1].1, color, width);
        }
    }
}

fn stroke_ellipse(image: &mut RgbaImage, a: [f32; 2], b: [f32; 2], color: [u8; 4], mark: &Mark) {
    let cx = (a[0] + b[0]) * 0.5;
    let cy = (a[1] + b[1]) * 0.5;
    let rx = (a[0] - b[0]).abs() * 0.5;
    let ry = (a[1] - b[1]).abs() * 0.5;
    let steps = 48;
    let path: Vec<(f32, f32)> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32 * std::f32::consts::TAU;
            (cx + rx * t.cos(), cy + ry * t.sin())
        })
        .collect();
    if mark.style.fill[3] > 0 {
        paint::fill_convex(image, &path, with_alpha(mark.style.fill, mark.style.opacity));
    }
    stroke_path(image, &path, color, mark.style.width, false);
}

fn dash_line(image: &mut RgbaImage, ax: f32, ay: f32, bx: f32, by: f32, color: [u8; 4], width: f32) {
    let len = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt().max(1.0);
    let dash = 8.0;
    let gap = 5.0;
    let mut dist = 0.0;
    while dist < len {
        let t0 = dist / len;
        let t1 = ((dist + dash) / len).min(1.0);
        paint::line(
            image,
            ax + (bx - ax) * t0,
            ay + (by - ay) * t0,
            ax + (bx - ax) * t1,
            ay + (by - ay) * t1,
            color,
            width,
        );
        dist += dash + gap;
    }
}

pub fn png_bytes(image: &RgbaImage) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let encoder = image::codecs::png::PngEncoder::new(&mut buf);
    let _ = encoder.write_image(
        image.as_raw(),
        image.width(),
        image.height(),
        image::ExtendedColorType::Rgba8,
    );
    buf.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Mark, MarkKind, Style};

    #[test]
    fn flatten_keeps_the_picture_size() {
        let base = RgbaImage::from_pixel(12, 8, Rgba([1, 2, 3, 255]));
        let mark = Mark::make(
            1,
            MarkKind::Highlight {
                rect: [1.0, 1.0, 4.0, 3.0],
            },
            Style::default(),
        );
        let out = flatten(&base, &[mark]);
        assert_eq!(out.dimensions(), (12, 8));
        assert_ne!(out.get_pixel(2, 2).0, [1, 2, 3, 255]);
    }

    #[test]
    fn png_bytes_start_with_the_png_signature() {
        let image = RgbaImage::from_pixel(2, 2, Rgba([9, 8, 7, 255]));
        let bytes = png_bytes(&image);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
}
