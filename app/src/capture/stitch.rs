//! Join two pictures that share a band of pixels, the way a scrolling capture does.

use image::RgbaImage;
#[cfg(test)]
use image::Rgba;

/// Find how many rows at the top of `below` repeat the bottom of `above`,
/// then return one tall picture and that overlap. Zero overlap means the
/// pictures were stacked with a small gap rather than a match.
#[allow(dead_code)]
pub fn stitch_vertical(above: &RgbaImage, below: &RgbaImage) -> (RgbaImage, u32) {
    let w = above.width().min(below.width());
    if w == 0 || above.height() < 4 || below.height() < 4 {
        return (above.clone(), 0);
    }
    let max_overlap = (above.height().min(below.height()) * 4 / 5).max(4);
    let min_overlap = 4u32.min(max_overlap);
    let mut best = min_overlap;
    let mut best_score = u64::MAX;
    let mut y = min_overlap;
    while y <= max_overlap {
        let score = band_sad(above, below, w, y);
        if score < best_score || (score == best_score && y > best) {
            best_score = score;
            best = y;
        }
        y += (y / 8).max(1);
    }
    // A poor match is not an overlap. Average channel error above ~28 means
    // the frames do not share a band.
    let pixels = (w as u64) * (best as u64).max(1) * 3;
    let mean = best_score / pixels.max(1);
    // A poor match is left out, so a repeating page is not glued on twice.
    if mean > 28 {
        return (above.clone(), 0);
    }
    let overlap = best;
    // The new frame is already inside the picture (the page did not move).
    if overlap + 2 >= max_overlap && mean < 6 {
        return (above.clone(), overlap);
    }
    let extra = below.height().saturating_sub(overlap);
    let mut out = RgbaImage::new(w, above.height() + extra);
    for (x, y, p) in above.enumerate_pixels() {
        if x < w {
            out.put_pixel(x, y, *p);
        }
    }
    for y in overlap..below.height() {
        for x in 0..w {
            out.put_pixel(x, above.height() + y - overlap, *below.get_pixel(x, y));
        }
    }
    (out, overlap)
}

#[allow(dead_code)]
fn band_sad(above: &RgbaImage, below: &RgbaImage, w: u32, overlap: u32) -> u64 {
    let mut sad = 0u64;
    let y0 = above.height() - overlap;
    let step = if w > 400 { 3 } else { 1 };
    for y in (0..overlap).step_by(step) {
        for x in (0..w).step_by(step) {
            let a = above.get_pixel(x, y0 + y).0;
            let b = below.get_pixel(x, y).0;
            for c in 0..3 {
                sad += a[c].abs_diff(b[c]) as u64;
            }
        }
    }
    // Scale the sampled score back toward a full-band sum so the threshold holds.
    sad.saturating_mul(step as u64).saturating_mul(step as u64)
}

/// What a new window adds underneath the picture already stitched.
pub struct Pair {
    pub strip: RgbaImage,
    pub footer: u32,
    pub same: bool,
}

/// Match two views of one page. A sticky header, a sticky footer and a
/// scrollbar are left out of the match, and a frame that did not move
/// adds nothing.
pub fn stitch_pair(prev: &RgbaImage, next: &RgbaImage) -> Pair {
    let bar = scrollbar_width(prev).max(scrollbar_width(next));
    let prev = crop_right(prev, bar);
    let next = crop_right(next, bar);
    let h = prev.height().min(next.height());
    let w = prev.width().min(next.width());
    if h < 8 || w < 4 {
        return Pair { strip: RgbaImage::new(w.max(1), 0), footer: 0, same: true };
    }
    let header = solid_edge(&prev, &next, w, h, true).min(h / 5);
    let footer = solid_edge(&prev, &next, w, h, false).min(h / 5).min(h - header);
    let content = h - header - footer;
    if content < 4 {
        return Pair { strip: RgbaImage::new(w, 0), footer, same: true };
    }
    if band_mean(&prev, &next, w, header, content, 0, 1) < 1.5 {
        return Pair { strip: RgbaImage::new(w, 0), footer, same: true };
    }
    let Some(best) = content_shift(&prev, &next, w, header, content) else {
        return Pair { strip: RgbaImage::new(w, 0), footer, same: false };
    };
    let mut strip = RgbaImage::new(w, best);
    for y in 0..best {
        for x in 0..w {
            let src_y = header + content - best + y;
            strip.put_pixel(x, y, *next.get_pixel(x, src_y));
        }
    }
    Pair { strip, footer, same: false }
}

/// Insert new rows just above the sticky footer.
pub fn append_strip(canvas: &RgbaImage, strip: &RgbaImage, footer: u32) -> RgbaImage {
    if strip.height() == 0 {
        return canvas.clone();
    }
    let w = canvas.width().min(strip.width()).max(1);
    let footer = footer.min(canvas.height().saturating_sub(1));
    let head = canvas.height() - footer;
    let mut out = RgbaImage::new(w, head + strip.height() + footer);
    for y in 0..head {
        for x in 0..w {
            out.put_pixel(x, y, *canvas.get_pixel(x, y));
        }
    }
    for y in 0..strip.height() {
        for x in 0..w {
            out.put_pixel(x, head + y, *strip.get_pixel(x, y));
        }
    }
    for y in 0..footer {
        for x in 0..w {
            out.put_pixel(x, head + strip.height() + y, *canvas.get_pixel(x, head + y));
        }
    }
    out
}

pub fn prepare_first(img: &RgbaImage) -> RgbaImage {
    crop_right(img, scrollbar_width(img))
}

fn crop_right(img: &RgbaImage, bar: u32) -> RgbaImage {
    let w = img.width().saturating_sub(bar).max(1);
    let mut out = RgbaImage::new(w, img.height().max(1));
    for (x, y, p) in img.enumerate_pixels() {
        if x < w {
            out.put_pixel(x, y, *p);
        }
    }
    out
}

fn scrollbar_width(img: &RgbaImage) -> u32 {
    let w = img.width();
    if w < 8 {
        return 0;
    }
    let inner = column_var(img, w / 2);
    if inner < 4.0 {
        return 0;
    }
    let mut n = 0u32;
    while n < w / 6 {
        let x = w - 1 - n;
        if column_var(img, x) + 1.0 < inner * 0.4 {
            n += 1;
        } else {
            break;
        }
    }
    n
}

fn column_var(img: &RgbaImage, x: u32) -> f32 {
    let (_, var) = column_stats(img, x, x);
    var
}

fn column_stats(img: &RgbaImage, x: u32, left: u32) -> (f32, f32) {
    let y0 = img.height() / 5;
    let y1 = (img.height() * 4 / 5).max(y0 + 1);
    let h = (y1 - y0) as f32;
    let mut diff = 0.0f32;
    let mut sum = [0.0f32; 3];
    for y in y0..y1 {
        let a = img.get_pixel(x, y).0;
        let b = img.get_pixel(left, y).0;
        for c in 0..3 {
            diff += a[c].abs_diff(b[c]) as f32;
            sum[c] += a[c] as f32;
        }
    }
    let mut var = 0.0f32;
    for y in y0..y1 {
        let a = img.get_pixel(x, y).0;
        for c in 0..3 {
            let d = a[c] as f32 - sum[c] / h;
            var += d * d;
        }
    }
    (diff / (h * 3.0), (var / (h * 3.0)).sqrt())
}

fn solid_edge(prev: &RgbaImage, next: &RgbaImage, w: u32, h: u32, top: bool) -> u32 {
    let mut n = 0u32;
    while n < h {
        let y = if top { n } else { h - 1 - n };
        if row_mean(prev, next, w, y) > 3.0 {
            break;
        }
        n += 1;
    }
    n
}

fn row_mean(a: &RgbaImage, b: &RgbaImage, w: u32, y: u32) -> f32 {
    let mut sad = 0.0f32;
    for x in 0..w {
        let p = a.get_pixel(x, y).0;
        let q = b.get_pixel(x, y).0;
        for c in 0..3 {
            sad += p[c].abs_diff(q[c]) as f32;
        }
    }
    sad / (w.max(1) as f32 * 3.0)
}

/// How far the page moved, in rows. A coarse pass may skip every other row;
/// the rows next to that guess are scored again so a one-row decoy does not win.
fn content_shift(prev: &RgbaImage, next: &RgbaImage, w: u32, header: u32, content: u32) -> Option<u32> {
    let coarse = if content > 40 { 2 } else { 1 };
    let mut guess = 1u32;
    let mut guess_score = f32::MAX;
    let mut shift = 1u32;
    while shift < content {
        let score = band_mean(prev, next, w, header, content - shift, shift, coarse);
        if score < guess_score {
            guess_score = score;
            guess = shift;
        }
        shift += 1;
    }
    let lo = guess.saturating_sub(3).max(1);
    let hi = (guess + 3).min(content - 1);
    let mut best = guess;
    let mut best_score = f32::MAX;
    let mut shift = lo;
    while shift <= hi {
        let score = band_mean(prev, next, w, header, content - shift, shift, 1);
        if score < best_score {
            best_score = score;
            best = shift;
        }
        shift += 1;
    }
    if best_score > 22.0 {
        None
    } else {
        Some(best)
    }
}

/// Mean error between prev's content, shifted down by `shift`, and next's content.
fn band_mean(prev: &RgbaImage, next: &RgbaImage, w: u32, header: u32, rows: u32, shift: u32, y_step: u32) -> f32 {
    if rows == 0 {
        return 0.0;
    }
    let x_step = if w > 240 { 2 } else { 1 };
    let y_step = y_step.max(1);
    let mut sad = 0.0f32;
    let mut seen = 0.0f32;
    let mut y = 0u32;
    while y < rows {
        let py = header + shift + y;
        let ny = header + y;
        let mut x = 0u32;
        while x < w {
            let p = prev.get_pixel(x, py).0;
            let q = next.get_pixel(x, ny).0;
            for c in 0..3 {
                sad += p[c].abs_diff(q[c]) as f32;
            }
            seen += 3.0;
            x += x_step;
        }
        y += y_step;
    }
    sad / seen.max(1.0)
}

#[cfg(test)]
pub fn solid(w: u32, h: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(w, h, Rgba(color))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stitch_drops_a_known_overlap() {
        let mut above = solid(8, 20, [10, 20, 30, 255]);
        let mut below = solid(8, 16, [10, 20, 30, 255]);
        for x in 0..8 {
            above.put_pixel(x, 12, Rgba([200, 10, 10, 255]));
            below.put_pixel(x, 0, Rgba([200, 10, 10, 255]));
            above.put_pixel(x, 19, Rgba([10, 180, 40, 255]));
            below.put_pixel(x, 7, Rgba([10, 180, 40, 255]));
        }
        let (joined, overlap) = stitch_vertical(&above, &below);
        assert!(overlap >= 4, "overlap {overlap}");
        assert!(joined.height() < above.height() + below.height());
        assert!(joined.height() > above.height());
    }

    #[test]
    fn unrelated_frames_are_not_forced_to_overlap() {
        let above = solid(6, 10, [255, 0, 0, 255]);
        let below = solid(6, 10, [0, 0, 255, 255]);
        let (joined, overlap) = stitch_vertical(&above, &below);
        assert_eq!(overlap, 0);
        assert_eq!(joined.height(), above.height());
    }

    #[test]
    fn an_unchanged_frame_does_not_grow_the_picture() {
        let frame = solid(12, 40, [20, 30, 40, 255]);
        let (joined, _) = stitch_vertical(&frame, &frame);
        assert_eq!(joined.height(), frame.height());
    }

    fn view(start: u32, content: u32, header: u32, footer: u32, bar: u32) -> RgbaImage {
        let h = header + content + footer;
        let w = 24 + bar;
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let px = if y < header {
                    Rgba([220, 30, 30, 255])
                } else if y >= header + content {
                    Rgba([30, 30, 220, 255])
                } else if x >= 24 {
                    Rgba([70, 70, 70, 255])
                } else {
                    let row = (start + (y - header)) as u8;
                    Rgba([row, row, row, 255])
                };
                img.put_pixel(x, y, px);
            }
        }
        img
    }

    fn content_rows(img: &RgbaImage) -> Vec<u8> {
        let mut rows = Vec::new();
        for y in 0..img.height() {
            let p = img.get_pixel(0, y).0;
            if p[0] == p[1] && p[1] == p[2] && p[0] != 70 {
                rows.push(p[0]);
            }
        }
        rows
    }

    #[test]
    fn sticky_chrome_is_kept_once_and_the_page_grows_in_order() {
        let prev = view(0, 30, 6, 4, 3);
        let next = view(12, 30, 6, 4, 3);
        let pair = stitch_pair(&prev, &next);
        assert!(!pair.same);
        assert_eq!(pair.strip.height(), 12);
        let joined = append_strip(&prepare_first(&prev), &pair.strip, pair.footer);
        assert_eq!(joined.width(), 24, "scrollbar is not copied");
        let rows = content_rows(&joined);
        let expect: Vec<u8> = (0..42).collect();
        assert_eq!(rows, expect);
    }

    #[test]
    fn a_short_last_step_appends_only_the_new_rows() {
        let prev = view(0, 30, 6, 4, 0);
        let next = view(5, 30, 6, 4, 0);
        let pair = stitch_pair(&prev, &next);
        assert_eq!(pair.strip.height(), 5);
        let joined = append_strip(&prev, &pair.strip, pair.footer);
        assert_eq!(content_rows(&joined), (0..35).collect::<Vec<u8>>());
    }

    #[test]
    fn two_identical_views_do_not_extend_the_page() {
        let frame = view(0, 30, 6, 4, 3);
        let pair = stitch_pair(&frame, &frame);
        assert!(pair.same);
        assert_eq!(pair.strip.height(), 0);
        let joined = append_strip(&prepare_first(&frame), &pair.strip, pair.footer);
        assert_eq!(joined.height(), prepare_first(&frame).height());
    }

    #[test]
    fn a_skipped_row_decoy_does_not_beat_the_true_shift() {
        // Even rows favour a neighbouring shift. Every row still agrees on 4.
        let h = 48u32;
        let w = 16u32;
        let mut prev = RgbaImage::new(w, h);
        let mut next = RgbaImage::new(w, h);
        for y in 0..h {
            let prev_g = if y % 2 == 0 { 112 } else { 100 };
            let prev_px = Rgba([(3 * y) as u8, prev_g, 0, 255]);
            let next_px = Rgba([(3 * (y + 4)) as u8, 100, 0, 255]);
            for x in 0..w {
                prev.put_pixel(x, y, prev_px);
                next.put_pixel(x, y, next_px);
            }
        }
        let pair = stitch_pair(&prev, &next);
        assert_eq!(pair.strip.height(), 4, "the page moved four rows");
        assert_eq!(pair.strip.get_pixel(0, 0).0[0], 144);
    }
}
