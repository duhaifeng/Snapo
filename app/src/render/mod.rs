//! Flatten marks onto a picture at the picture's own pixel size.

use image::{ImageEncoder, RgbaImage};
#[cfg(test)]
use image::Rgba;

use crate::model::{Mark, MarkKind, ShapeKind, StampKind};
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
        MarkKind::Stamp { kind, rect } => draw_stamp(image, *kind, *rect, color),
        MarkKind::Blur { .. } | MarkKind::Highlight { .. } | MarkKind::Spotlight { .. } | MarkKind::Magnify { .. } => {
            crate::fx::apply(image, &mark.kind, color);
        }
        MarkKind::Step { center, n, radius } => {
            paint::disc(image, center[0], center[1], *radius, color);
            let hole = (*radius - mark.style.width.max(2.0)).max(1.0);
            if hole < *radius {
                paint::disc(image, center[0], center[1], hole, [255, 255, 255, 255]);
            }
            stamp_glyph(image, &n.to_string(), center[0], center[1], *radius, color, Some(&mark.style));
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
    if mark.style.start_size > 0.4 {
        if let (Some(first), Some(next)) = (pts.first(), pts.get(1)) {
            head(image, (next.0, next.1), (first.0, first.1), mark.style.width, mark.style.start_size, color);
        }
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
    paint::triangle(
        image,
        to,
        (bx - uy * half, by + ux * half),
        (bx + uy * half, by - ux * half),
        color,
    );
}

fn stroke_rect(image: &mut RgbaImage, a: [f32; 2], b: [f32; 2], color: [u8; 4], mark: &Mark, ratio: f32) {
    let path = paint::rounded_rect_path((a[0], a[1]), (b[0], b[1]), ratio);
    stroke_path(image, &path, color, mark.style.width, mark.style.dashed);
    if mark.style.fill[3] > 0 {
        let x0 = a[0].min(b[0]);
        let y0 = a[1].min(b[1]);
        let w = (a[0] - b[0]).abs();
        let h = (a[1] - b[1]).abs();
        paint::fill_rect(
            image,
            (x0 + 2.0) as i32,
            (y0 + 2.0) as i32,
            (w - 4.0) as i32,
            (h - 4.0) as i32,
            with_alpha(mark.style.fill, mark.style.opacity),
        );
    }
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
    let mut prev = (cx + rx, cy);
    for i in 1..=steps {
        let t = i as f32 / steps as f32 * std::f32::consts::TAU;
        let p = (cx + rx * t.cos(), cy + ry * t.sin());
        paint::line(image, prev.0, prev.1, p.0, p.1, color, mark.style.width);
        prev = p;
    }
}

fn stamp_glyph(
    image: &mut RgbaImage,
    glyph: &str,
    cx: f32,
    cy: f32,
    r: f32,
    ink: [u8; 4],
    font: Option<&crate::model::Style>,
) {
    let mut style = font.cloned().unwrap_or_else(|| {
        let mut fitted = crate::model::Style::default();
        fitted.font_size = (r * 0.9).max(10.0);
        fitted
    });
    style.align = 1;
    let laid = crate::text_draw::layout(glyph, &style, (r * 2.0).max(style.font_size), ink);
    crate::text_draw::blit(
        image,
        (cx - laid.image.width() as f32 * 0.5).round() as i32,
        (cy - laid.image.height() as f32 * 0.5).round() as i32,
        &laid.image,
    );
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

fn draw_stamp(image: &mut RgbaImage, kind: StampKind, rect: [f32; 4], color: [u8; 4]) {
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let r = rect[2].min(rect[3]) * 0.42;
    match kind {
        StampKind::Check => {
            paint::disc(image, cx, cy, r, color);
            paint::line(image, cx - r * 0.45, cy, cx - r * 0.1, cy + r * 0.4, [255, 255, 255, 255], 3.0);
            paint::line(image, cx - r * 0.1, cy + r * 0.4, cx + r * 0.5, cy - r * 0.4, [255, 255, 255, 255], 3.0);
        }
        StampKind::Cross => {
            paint::disc(image, cx, cy, r, color);
            paint::line(image, cx - r * 0.4, cy - r * 0.4, cx + r * 0.4, cy + r * 0.4, [255, 255, 255, 255], 3.0);
            paint::line(image, cx + r * 0.4, cy - r * 0.4, cx - r * 0.4, cy + r * 0.4, [255, 255, 255, 255], 3.0);
        }
        StampKind::Star => {
            paint::disc(image, cx, cy, r, color);
            paint::triangle(image, (cx, cy - r * 0.55), (cx - r * 0.22, cy + r * 0.15), (cx + r * 0.22, cy + r * 0.15), [255, 255, 255, 255]);
            paint::triangle(image, (cx, cy + r * 0.55), (cx - r * 0.22, cy - r * 0.1), (cx + r * 0.22, cy - r * 0.1), [255, 255, 255, 255]);
        }
        StampKind::Heart => {
            paint::disc(image, cx - r * 0.28, cy - r * 0.1, r * 0.38, color);
            paint::disc(image, cx + r * 0.28, cy - r * 0.1, r * 0.38, color);
            paint::triangle(image, (cx - r * 0.7, cy), (cx + r * 0.7, cy), (cx, cy + r * 0.85), color);
        }
        StampKind::Bang => {
            paint::disc(image, cx, cy, r, color);
            stamp_glyph(image, "!", cx, cy, r, [255, 255, 255, 255], None);
        }
        StampKind::Question => {
            paint::disc(image, cx, cy, r, color);
            stamp_glyph(image, "?", cx, cy, r, [255, 255, 255, 255], None);
        }
        StampKind::Pin => {
            paint::disc(image, cx, cy - r * 0.25, r * 0.55, color);
            paint::triangle(image, (cx - 4.0, cy), (cx + 4.0, cy), (cx, cy + r), [color[0], color[1], color[2], 255]);
        }
        StampKind::Flag => {
            paint::line(image, rect[0] + 8.0, rect[1] + 4.0, rect[0] + 8.0, rect[1] + rect[3] - 4.0, color, 3.0);
            paint::triangle(
                image,
                (rect[0] + 8.0, rect[1] + 6.0),
                (rect[0] + rect[2] - 8.0, rect[1] + rect[3] * 0.28),
                (rect[0] + 8.0, rect[1] + rect[3] * 0.48),
                color,
            );
        }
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
    fn step_width_changes_the_ring_and_font_size_changes_the_digit() {
        let base = RgbaImage::from_pixel(80, 80, Rgba([0, 0, 0, 255]));
        let mut style = Style::default();
        style.rgba = [231, 16, 16, 255];
        style.width = 4.0;
        style.font_size = 11.0;
        let thin = flatten(
            &base,
            &[Mark::make(
                1,
                MarkKind::Step {
                    center: [40.0, 40.0],
                    n: 8,
                    radius: 22.0,
                },
                style.clone(),
            )],
        );
        style.width = 14.0;
        let thick = flatten(
            &base,
            &[Mark::make(
                1,
                MarkKind::Step {
                    center: [40.0, 40.0],
                    n: 8,
                    radius: 22.0,
                },
                style.clone(),
            )],
        );
        // 16px from the centre: inside the thin hole, on the thick ring.
        assert_eq!(thin.get_pixel(56, 40).0, [255, 255, 255, 255]);
        assert!(thick.get_pixel(56, 40).0[0] > 180 && thick.get_pixel(56, 40).0[1] < 80);

        style.width = 4.0;
        style.font_size = 32.0;
        let large = flatten(
            &base,
            &[Mark::make(
                1,
                MarkKind::Step {
                    center: [40.0, 40.0],
                    n: 8,
                    radius: 22.0,
                },
                style,
            )],
        );
        let ink = |image: &RgbaImage| {
            image
                .enumerate_pixels()
                .filter(|(x, y, p)| {
                    let dx = *x as f32 - 40.0;
                    let dy = *y as f32 - 40.0;
                    dx * dx + dy * dy < 15.0 * 15.0 && p.0[0] > 150 && p.0[1] < 80
                })
                .count()
        };
        assert!(ink(&large) > ink(&thin), "a larger font paints more of the digit");
    }

    #[test]
    fn png_bytes_start_with_the_png_signature() {
        let image = RgbaImage::from_pixel(2, 2, Rgba([9, 8, 7, 255]));
        let bytes = png_bytes(&image);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
}
