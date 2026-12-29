//! Vector text for the canvas and the PNG export. Both call `layout`, so the
//! glyphs on screen and in the file are the same pixels.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};
use std::sync::OnceLock;

use crate::model::Style;

struct Faces {
    sans: FontVec,
    mono: FontVec,
    /// Fallback face for characters the Latin fonts do not cover, plus the collection index.
    cjk: Option<(FontVec, u32)>,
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
                cjk: load_cjk(),
            })
        })
        .as_ref()
}

/// The typeface, size and ink one block of text is drawn with.
struct Pen<'a> {
    faces: &'a Faces,
    style: &'a Style,
    scale: PxScale,
    ink: [u8; 4],
}

fn primary<'a>(faces: &'a Faces, family: u8) -> &'a FontVec {
    if family == 1 { &faces.mono } else { &faces.sans }
}

fn pick<'a>(faces: &'a Faces, family: u8, ch: char) -> &'a FontVec {
    let latin = primary(faces, family);
    if latin.glyph_id(ch).0 != 0 {
        return latin;
    }
    if let Some((cjk, _)) = &faces.cjk {
        if cjk.glyph_id(ch).0 != 0 {
            return cjk;
        }
    }
    latin
}

/// Bytes and face index of the system CJK font, for the on-screen text field.
pub fn cjk_for_ui() -> Option<(&'static [u8], u32)> {
    let faces = faces()?;
    faces.cjk.as_ref().map(|(font, index)| (font.as_slice(), *index))
}

fn load_cjk() -> Option<(FontVec, u32)> {
    for (path, index) in cjk_candidates() {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(font) = FontVec::try_from_vec_and_index(bytes, *index) else {
            continue;
        };
        let id = font.glyph_id('中');
        if id.0 == 0 {
            continue;
        }
        let glyph = id.with_scale_and_position(PxScale::from(32.0), ab_glyph::point(0.0, 28.0));
        if font.outline_glyph(glyph).is_some() {
            return Some((font, *index));
        }
    }
    None
}

fn cjk_candidates() -> &'static [(&'static str, u32)] {
    &[
        ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
        ("/System/Library/Fonts/STHeiti Medium.ttc", 0),
        ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
        ("/Library/Fonts/Arial Unicode.ttf", 0),
        ("/System/Library/Fonts/PingFang.ttc", 0),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0),
        ("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc", 0),
        ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 0),
        ("C:\\Windows\\Fonts\\msyh.ttc", 0),
        ("C:\\Windows\\Fonts\\msyh.ttf", 0),
        ("C:\\Windows\\Fonts\\simhei.ttf", 0),
    ]
}

pub struct Laid {
    pub image: RgbaImage,
    pub lines: usize,
}

/// How many wrapped lines `text` needs inside `max_width`.
pub fn line_count(text: &str, style: &Style, max_width: f32) -> usize {
    layout(text, style, max_width, style.rgba).lines
}

#[cfg(test)]
pub fn measure_width(text: &str, size: f32, family: u8) -> f32 {
    let Some(faces) = faces() else {
        return size * text.chars().count() as f32 * 0.5;
    };
    let style = Style { font_family: family, ..Style::default() };
    width_of(&Pen { faces, style: &style, scale: PxScale::from(size.max(1.0)), ink: style.rgba }, text)
}

/// Grow a text or callout box so a larger font size stays inside the handles.
/// A step's disc follows the size of its number both ways.
pub fn grow_box(mark: &mut crate::model::Mark) {
    let style = mark.style.clone();
    match &mut mark.kind {
        crate::model::MarkKind::Text { rect, text } if !text.is_empty() => {
            let laid = layout(text, &style, rect[2].max(8.0), style.rgba);
            let need = laid.image.height() as f32;
            if need > rect[3] {
                rect[3] = need;
            }
        }
        crate::model::MarkKind::Callout { rect, text, .. } if !text.is_empty() => {
            let lines = line_count(text, &style, (rect[2] - 16.0).max(24.0));
            let need = lines as f32 * style.font_size * 1.35 + 28.0;
            if need > rect[3] {
                // model::Mark::set_edit_rect moves the tail with the edge.
                let grown = [rect[0], rect[1], rect[2], need];
                mark.set_edit_rect(grown);
            }
        }
        crate::model::MarkKind::Step { radius, .. } => *radius = style.font_size * crate::paint::STEP_RATIO,
        _ => {}
    }
}

/// Top-left of a text block: flush with the left of `rect`, centered on its height.
pub fn block_origin(rect: [f32; 4], block_h: f32) -> (f32, f32) {
    (rect[0], rect[1] + (rect[3] - block_h).max(0.0) * 0.5)
}

/// Where to put `image` so its painted glyphs, not the line box, sit on the
/// vertical center of `rect`. CJK faces carry a large line gap under the
/// characters; centering that empty gap lifts the characters off the midline.
pub fn placed_origin(rect: [f32; 4], image: &RgbaImage) -> (f32, f32) {
    let Some((top, bottom)) = ink_span(image) else {
        return block_origin(rect, image.height() as f32);
    };
    let mid = (top + bottom) * 0.5;
    (rect[0], rect[1] + rect[3] * 0.5 - mid)
}

/// Inclusive top and exclusive bottom of pixels that actually carry ink.
fn ink_span(image: &RgbaImage) -> Option<(f32, f32)> {
    let width = image.width();
    if width == 0 {
        return None;
    }
    let mut top = u32::MAX;
    let mut bottom = 0u32;
    for (i, px) in image.pixels().enumerate() {
        if px.0[3] <= 20 {
            continue;
        }
        let y = (i as u32) / width;
        top = top.min(y);
        bottom = bottom.max(y + 1);
    }
    (top < bottom).then_some((top as f32, bottom as f32))
}

/// Rasterise `text`. `ink` is the glyph colour. `max_width` wraps lines.
pub fn layout(text: &str, style: &Style, max_width: f32, ink: [u8; 4]) -> Laid {
    let size = style.font_size.max(8.0);
    let Some(faces) = faces() else {
        return Laid {
            image: RgbaImage::new(1, 1),
            lines: 0,
        };
    };
    let scale = PxScale::from(size);
    let pen = Pen { faces, style, scale, ink };
    let line_h = line_height(&pen);
    let lines = wrap(&pen, text, max_width);
    let n = lines.len().max(1);
    let width = max_width.max(1.0).ceil() as u32;
    let height = (line_h * n as f32).ceil().max(1.0) as u32;
    let mut image = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    if text.trim().is_empty() {
        return Laid { image, lines: 0 };
    }
    for (i, line) in lines.iter().enumerate() {
        let natural = width_of(&pen, line);
        let x0 = match style.align {
            1 => ((width as f32 - natural) * 0.5).max(0.0),
            2 => (width as f32 - natural).max(0.0),
            _ => 0.0,
        };
        let line_top = line_h * i as f32;
        draw_line(&pen, &mut image, line, x0, line_top);
        if style.underline {
            let baseline = line_top + primary(faces, style.font_family).as_scaled(scale).ascent();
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

fn line_height(pen: &Pen) -> f32 {
    let mut height = metrics(primary(pen.faces, pen.style.font_family), pen.scale);
    if let Some((cjk, _)) = &pen.faces.cjk {
        height = height.max(metrics(cjk, pen.scale));
    }
    height
}

fn metrics(font: &FontVec, scale: PxScale) -> f32 {
    let scaled = font.as_scaled(scale);
    (scaled.ascent() - scaled.descent() + scaled.line_gap()).ceil().max(scale.y)
}

fn width_of(pen: &Pen, text: &str) -> f32 {
    text.chars()
        .map(|ch| {
            let font = pick(pen.faces, pen.style.font_family, ch);
            font.as_scaled(pen.scale).h_advance(font.glyph_id(ch))
        })
        .sum()
}

fn wrap(pen: &Pen, text: &str, max_width: f32) -> Vec<String> {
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
            if max_width > 8.0 && width_of(pen, &trial) > max_width && !line.is_empty() {
                out.push(std::mem::take(&mut line));
                line = break_wide(pen, word, max_width, &mut out);
            } else if max_width > 8.0 && width_of(pen, word) > max_width {
                line = break_wide(pen, word, max_width, &mut out);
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

/// Split a word that has no spaces, such as a run of Chinese, onto several lines.
fn break_wide(pen: &Pen, word: &str, max_width: f32, out: &mut Vec<String>) -> String {
    let mut line = String::new();
    for ch in word.chars() {
        let trial = format!("{line}{ch}");
        if max_width > 8.0 && width_of(pen, &trial) > max_width && !line.is_empty() {
            out.push(std::mem::take(&mut line));
        }
        line.push(ch);
    }
    line
}

fn draw_line(pen: &Pen, image: &mut RgbaImage, text: &str, mut x: f32, line_top: f32) {
    let Style { bold, italic, .. } = *pen.style;
    let scale = pen.scale;
    let shear = if italic { 0.22 } else { 0.0 };
    let passes = if bold { [0.0_f32, 0.7] } else { [0.0, 0.0] };
    for ch in text.chars() {
        let font = pick(pen.faces, pen.style.font_family, ch);
        let scaled = font.as_scaled(scale);
        let id = font.glyph_id(ch);
        let baseline = line_top + scaled.ascent();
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
                    let mut color = pen.ink;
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

    #[test]
    fn chinese_glyphs_leave_ink() {
        let laid = layout("中文", &style(32.0), 80.0, [0, 0, 0, 255]);
        let ink = laid.image.pixels().filter(|p| p.0[3] > 20).count();
        assert!(cjk_for_ui().is_some(), "a system font that can draw 中文");
        assert!(ink > 10, "Chinese characters are drawn, not skipped");
    }

    #[test]
    fn latin_and_cjk_share_the_vertical_center() {
        let center = 24.0;
        for sample in ["Ag", "中文"] {
            let laid = layout(sample, &style(24.0), 400.0, [0, 0, 0, 255]);
            let (_, y) = placed_origin([0.0, 0.0, 200.0, 48.0], &laid.image);
            let (top, bottom) = ink_span(&laid.image).expect("glyphs");
            let mid = y + (top + bottom) * 0.5;
            assert!((mid - center).abs() < 0.6, "{sample} ink mid {mid} left the box center");
        }
    }

    #[test]
    fn a_short_line_sits_on_the_box_center() {
        let (x, y) = block_origin([10.0, 20.0, 200.0, 80.0], 20.0);
        assert_eq!(x, 10.0);
        assert_eq!(y, 50.0);
    }
}
