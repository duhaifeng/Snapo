//! Vector text for the canvas and the PNG export. Both call `layout`, so the
//! glyphs on screen and in the file are the same pixels.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};
use std::sync::OnceLock;

use crate::model::Style;

struct Faces {
    sans: FontVec,
    mono: FontVec,
}

fn faces() -> Option<&'static Faces> {
    static FACES: OnceLock<Option<Faces>> = OnceLock::new();
    FACES
        .get_or_init(|| {
            let defs = egui::FontDefinitions::default();
            let sans = defs.font_data.get("Ubuntu-Light")?.font.as_ref().as_ref().to_vec();
            let mono = defs.font_data.get("Hack")?.font.as_ref().as_ref().to_vec();
            Some(Faces {
                sans: FontVec::try_from_vec(sans).ok()?,
                mono: FontVec::try_from_vec(mono).ok()?,
            })
        })
        .as_ref()
}

fn face(family: u8) -> Option<&'static FontVec> {
    let faces = faces()?;
    Some(if family == 1 { &faces.mono } else { &faces.sans })
}

pub struct Laid {
    pub image: RgbaImage,
    pub lines: usize,
}

/// How many wrapped lines `text` needs inside `max_width`.
pub fn line_count(text: &str, style: &Style, max_width: f32) -> usize {
    layout(text, style, max_width, style.rgba).lines
}

pub fn measure_width(text: &str, size: f32, family: u8) -> f32 {
    let Some(font) = face(family) else {
        return size * text.chars().count() as f32 * 0.5;
    };
    width_of(font, PxScale::from(size.max(1.0)), text)
}

/// Rasterise `text`. `ink` is the glyph colour. `max_width` wraps lines.
pub fn layout(text: &str, style: &Style, max_width: f32, ink: [u8; 4]) -> Laid {
    let size = style.font_size.max(8.0);
    let Some(font) = face(style.font_family) else {
        return Laid {
            image: RgbaImage::new(1, 1),
            lines: 0,
        };
    };
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let line_h = (scaled.ascent() - scaled.descent() + scaled.line_gap()).ceil().max(size);
    let lines = wrap(font, scale, text, max_width);
    let n = lines.len().max(1);
    let width = max_width.max(1.0).ceil() as u32;
    let height = (line_h * n as f32).ceil().max(1.0) as u32;
    let mut image = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    if text.trim().is_empty() {
        return Laid { image, lines: 0 };
    }
    for (i, line) in lines.iter().enumerate() {
        let natural = width_of(font, scale, line);
        let x0 = match style.align {
            1 => ((width as f32 - natural) * 0.5).max(0.0),
            2 => (width as f32 - natural).max(0.0),
            _ => 0.0,
        };
        let baseline = line_h * i as f32 + scaled.ascent();
        draw_line(font, scale, &mut image, line, x0, baseline, ink, style.bold, style.italic);
        if style.underline {
            let y = (baseline + 2.0).round() as i32;
            crate::paint::line(&mut image, x0, y as f32, x0 + natural, y as f32, ink, 1.0);
        }
    }
    Laid { image, lines: lines.len() }
}

/// Paint the raster into `image` at `x`,`y`, blending over what is already there.
pub fn blit(image: &mut RgbaImage, x: i32, y: i32, src: &RgbaImage) {
    for sy in 0..src.height() {
        for sx in 0..src.width() {
            let px = src.get_pixel(sx, sy).0;
            if px[3] == 0 {
                continue;
            }
            let dx = x + sx as i32;
            let dy = y + sy as i32;
            if dx < 0 || dy < 0 || dx >= image.width() as i32 || dy >= image.height() as i32 {
                continue;
            }
            let dest = image.get_pixel_mut(dx as u32, dy as u32);
            blend(dest, px);
        }
    }
}

/// Straight-alpha source-over. A transparent destination keeps the source pixel unchanged,
/// so the canvas texture and the exported PNG match.
fn blend(dest: &mut Rgba<u8>, src: [u8; 4]) {
    let sa = src[3] as f32 / 255.0;
    let da = dest.0[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return;
    }
    for i in 0..3 {
        let pre = src[i] as f32 * sa + dest.0[i] as f32 * da * (1.0 - sa);
        dest.0[i] = (pre / out_a).round().clamp(0.0, 255.0) as u8;
    }
    dest.0[3] = (out_a * 255.0).round().min(255.0) as u8;
}

fn width_of(font: &FontVec, scale: PxScale, text: &str) -> f32 {
    let scaled = font.as_scaled(scale);
    text.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum()
}

fn wrap(font: &FontVec, scale: PxScale, text: &str, max_width: f32) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.split('\n') {
        if raw.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        for word in raw.split(' ') {
            let trial = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if max_width > 8.0 && width_of(font, scale, &trial) > max_width && !line.is_empty() {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = trial;
            }
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn draw_line(
    font: &FontVec,
    scale: PxScale,
    image: &mut RgbaImage,
    text: &str,
    mut x: f32,
    baseline: f32,
    ink: [u8; 4],
    bold: bool,
    italic: bool,
) {
    let scaled = font.as_scaled(scale);
    let shear = if italic { 0.22 } else { 0.0 };
    let passes = if bold { [0.0_f32, 0.7] } else { [0.0, 0.0] };
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        for extra in passes {
            let glyph = id.with_scale_and_position(scale, ab_glyph::point(x + extra, baseline));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    if cov < 0.02 {
                        return;
                    }
                    let px = bounds.min.x as i32 + gx as i32 + (gy as f32 * shear) as i32;
                    let py = bounds.min.y as i32 + gy as i32;
                    if px < 0 || py < 0 || px >= image.width() as i32 || py >= image.height() as i32 {
                        return;
                    }
                    let mut color = ink;
                    color[3] = (color[3] as f32 * cov).round() as u8;
                    blend(image.get_pixel_mut(px as u32, py as u32), color);
                });
            }
            if !bold {
                break;
            }
        }
        x += scaled.h_advance(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(size: f32) -> Style {
        let mut style = Style::default();
        style.font_size = size;
        style.rgba = [20, 20, 20, 255];
        style
    }

    #[test]
    fn hello_keeps_lowercase_and_grows_with_size() {
        let small = layout("Hello", &style(18.0), 400.0, [20, 20, 20, 255]);
        let big = layout("Hello", &style(36.0), 400.0, [20, 20, 20, 255]);
        let upper = layout("HELLO", &style(36.0), 400.0, [20, 20, 20, 255]);
        assert!(big.image.height() > small.image.height(), "a larger size is taller");
        assert_ne!(big.image.as_raw(), upper.image.as_raw(), "lowercase is not the uppercase bitmap");
        let ink = |img: &RgbaImage| img.pixels().filter(|p| p.0[3] > 20).count();
        assert!(ink(&big.image) > 10, "the word leaves anti-aliased ink");
    }

    #[test]
    fn a_narrow_box_wraps_onto_more_lines() {
        let wide = layout("alpha beta gamma delta", &style(18.0), 800.0, [0, 0, 0, 255]);
        let narrow = layout("alpha beta gamma delta", &style(18.0), 70.0, [0, 0, 0, 255]);
        assert!(narrow.lines > wide.lines, "a narrower box wraps");
        assert!(narrow.lines >= 2);
    }
}
