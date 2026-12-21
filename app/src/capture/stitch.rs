//! Join frames from a scrolling capture into one tall image.
//!
//! Each frame is summarised into a compact 64-column row signature (both raw
//! and vertically 3-tap smoothed). Shifts are located with Normalized Cross-
//! Correlation (NCC) so matching is naturally immune to:
//! - flat dark/light backgrounds (zero variance contributes nothing and is
//!   rejected instead of producing false matches across gaps), and
//! - subpixel Retina scrolling / font anti-aliasing / 1 px thin borders (where
//!   raw pixel-difference thresholds reject true matches).
//!
//! Matching ignores a narrow strip on the right edge (where a scrollbar lives)
//! without ever cropping the output image.

use image::RgbaImage;
#[cfg(test)]
use image::Rgba;

const SIG_COLS: usize = 64;
/// Minimum horizontal + vertical row gradient for a row to count as textured
/// rather than flat background (used when trimming sticky-chrome candidates).
const ACTIVE_ROW_ENERGY: f32 = 18.0;
/// Minimum per-sample variance (std dev >= 3.0 luma levels) required for an
/// overlap to be considered textured rather than flat background.
const MIN_VARIANCE: f64 = 9.0;

/// Outcome of matching two consecutive views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftMatch {
    Same,
    /// Positive means `next` shows content further down (`prev[y + s] ≈ next[y]`).
    /// Negative means `next` scrolled back up (`prev[y] ≈ next[y + |s|]`).
    Moved(i32),
    Lost,
}

/// Compact per-frame row signature used for fast shift estimation and
/// sticky-chrome detection.
#[derive(Clone)]
pub struct FrameSig {
    pub width: u32,
    pub height: u32,
    pub match_w: u32,
    /// `height * SIG_COLS` row-averaged luma values (0..255).
    rows: Vec<f32>,
    /// `height * SIG_COLS` vertically 3-tap smoothed luma for subpixel tolerance.
    blur: Vec<f32>,
    /// Per-row texture energy (horizontal + vertical gradient).
    energy: Vec<f32>,
}

/// Result of stitching a full sequence of captured frames.
pub struct StitchResult {
    pub image: RgbaImage,
    pub used: u32,
    pub gaps: u32,
    pub truncated: bool,
}

/// Columns excluded on the right edge strictly during matching so an overlay
/// scrollbar does not throw off alignment. Never cropped from the output image.
fn match_width(w: u32) -> u32 {
    if w >= 80 {
        w.saturating_sub((w / 24).clamp(12, 28))
    } else {
        w
    }
}

impl FrameSig {
    pub fn from_image(img: &RgbaImage) -> Self {
        let width = img.width();
        let height = img.height();
        let match_w = match_width(width).max(1);
        let raw = img.as_raw();
        let stride = (width as usize) * 4;
        let h = height as usize;
        let mut rows = vec![0.0f32; h * SIG_COLS];
        let mut blur = vec![0.0f32; h * SIG_COLS];
        let mut energy = vec![0.0f32; h];
        if width == 0 || height == 0 {
            return Self { width, height, match_w, rows, blur, energy };
        }

        let mw = match_w as usize;
        // Sample at least ~6 points per bucket on wide frames so 1 px glyphs are not missed.
        let x_step = (mw / (SIG_COLS * 6)).max(1);
        let mut sums = [0.0f32; SIG_COLS];
        let mut cnts = [0u32; SIG_COLS];

        for y in 0..h {
            sums.fill(0.0);
            cnts.fill(0);
            let row = &raw[y * stride..y * stride + mw * 4];
            let mut x = 0usize;
            while x < mw {
                let p = x * 4;
                let luma = row[p] as f32 * 0.299 + row[p + 1] as f32 * 0.587 + row[p + 2] as f32 * 0.114;
                let bucket = (x * SIG_COLS) / mw;
                sums[bucket] += luma;
                cnts[bucket] += 1;
                x += x_step;
            }
            let dst = &mut rows[y * SIG_COLS..(y + 1) * SIG_COLS];
            for c in 0..SIG_COLS {
                if cnts[c] > 0 {
                    dst[c] = sums[c] / cnts[c] as f32;
                } else {
                    let sx = ((c * mw) / SIG_COLS).min(mw - 1) * 4;
                    dst[c] = row[sx] as f32 * 0.299 + row[sx + 1] as f32 * 0.587 + row[sx + 2] as f32 * 0.114;
                }
            }
        }

        for y in 0..h {
            let ym = y.saturating_sub(1);
            let yp = (y + 1).min(h - 1);
            let rm = &rows[ym * SIG_COLS..(ym + 1) * SIG_COLS];
            let r0 = &rows[y * SIG_COLS..(y + 1) * SIG_COLS];
            let rp = &rows[yp * SIG_COLS..(yp + 1) * SIG_COLS];
            let bd = &mut blur[y * SIG_COLS..(y + 1) * SIG_COLS];
            let mut h_grad = 0.0f32;
            let mut v_grad = 0.0f32;
            for c in 0..SIG_COLS {
                bd[c] = (rm[c] + r0[c] + rp[c]) * (1.0 / 3.0);
                if c > 0 {
                    h_grad += (r0[c] - r0[c - 1]).abs();
                }
                if y > 0 {
                    v_grad += (r0[c] - rm[c]).abs();
                }
            }
            energy[y] = h_grad + v_grad * 0.5;
        }

        Self { width, height, match_w, rows, blur, energy }
    }

    #[inline]
    fn raw_row(&self, y: u32) -> &[f32] {
        let i = (y as usize) * SIG_COLS;
        &self.rows[i..i + SIG_COLS]
    }

    #[inline]
    fn blur_row(&self, y: u32) -> &[f32] {
        let i = (y as usize) * SIG_COLS;
        &self.blur[i..i + SIG_COLS]
    }
}

fn sig_row_mad(a: &[f32], b: &[f32]) -> f32 {
    let mut sad = 0.0f32;
    for c in 0..SIG_COLS {
        sad += (a[c] - b[c]).abs();
    }
    sad / SIG_COLS as f32
}

/// Compute Normalized Cross-Correlation and MAD between `a` and `b` over
/// `[header, header + content)` at signed `shift`.
/// Returns `None` if either overlapping band is nearly flat (std dev < 3).
fn sig_ncc(
    a: &FrameSig,
    b: &FrameSig,
    use_blur: bool,
    header: u32,
    content: u32,
    shift: i32,
    y_step: u32,
) -> Option<(f32, f32)> {
    let abs_s = shift.unsigned_abs();
    if abs_s >= content {
        return None;
    }
    let overlap = content - abs_s;
    let (ay0, by0) = if shift >= 0 {
        (header + abs_s, header)
    } else {
        (header, header + abs_s)
    };
    let step = y_step.max(1);
    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    let mut sum_xx = 0.0f64;
    let mut sum_yy = 0.0f64;
    let mut sum_xy = 0.0f64;
    let mut sad = 0.0f64;
    let mut rows_seen = 0u32;

    let mut y = 0u32;
    while y < overlap {
        let ra = if use_blur { a.blur_row(ay0 + y) } else { a.raw_row(ay0 + y) };
        let rb = if use_blur { b.blur_row(by0 + y) } else { b.raw_row(by0 + y) };
        for c in 0..SIG_COLS {
            let x = ra[c] as f64;
            let v = rb[c] as f64;
            sum_x += x;
            sum_y += v;
            sum_xx += x * x;
            sum_yy += v * v;
            sum_xy += x * v;
            sad += (x - v).abs();
        }
        rows_seen += 1;
        y += step;
    }

    let n = (rows_seen as usize * SIG_COLS) as f64;
    if n < SIG_COLS as f64 {
        return None;
    }
    let vx = sum_xx - (sum_x * sum_x) / n;
    let vy = sum_yy - (sum_y * sum_y) / n;
    if vx < n * MIN_VARIANCE || vy < n * MIN_VARIANCE {
        return None;
    }
    let cov = sum_xy - (sum_x * sum_y) / n;
    let ncc = (cov / (vx * vy).sqrt()) as f32;
    let mad = (sad / n) as f32;
    Some((ncc, mad))
}

/// Row-centered NCC on the smoothed signature: subtracting each row's own mean
/// removes full-width horizontal card borders so periodic borders cannot create
/// false matches between unrelated text lines. Returns `None` if the overlap
/// has no horizontal variation (e.g. solid vertical-gradient test stripes).
fn sig_horiz_ncc(
    a: &FrameSig,
    b: &FrameSig,
    header: u32,
    content: u32,
    shift: i32,
    y_step: u32,
) -> Option<f32> {
    let abs_s = shift.unsigned_abs();
    if abs_s >= content {
        return None;
    }
    let overlap = content - abs_s;
    let (ay0, by0) = if shift >= 0 {
        (header + abs_s, header)
    } else {
        (header, header + abs_s)
    };
    let step = y_step.max(1);
    let mut vx = 0.0f64;
    let mut vy = 0.0f64;
    let mut cov = 0.0f64;
    let mut rows_seen = 0u32;

    let mut y = 0u32;
    while y < overlap {
        let ra = a.blur_row(ay0 + y);
        let rb = b.blur_row(by0 + y);
        let mut ma = 0.0f64;
        let mut mb = 0.0f64;
        for c in 0..SIG_COLS {
            ma += ra[c] as f64;
            mb += rb[c] as f64;
        }
        ma /= SIG_COLS as f64;
        mb /= SIG_COLS as f64;
        for c in 0..SIG_COLS {
            let da = ra[c] as f64 - ma;
            let db = rb[c] as f64 - mb;
            vx += da * da;
            vy += db * db;
            cov += da * db;
        }
        rows_seen += 1;
        y += step;
    }
    let n = (rows_seen as usize * SIG_COLS) as f64;
    if vx < n * 4.0 || vy < n * 4.0 {
        return None;
    }
    Some((cov / (vx * vy).sqrt()) as f32)
}

fn horiz_ok(a: &FrameSig, b: &FrameSig, header: u32, content: u32, shift: i32) -> bool {
    let step = if content.saturating_sub(shift.unsigned_abs()) > 400 { 2 } else { 1 };
    match sig_horiz_ncc(a, b, header, content, shift, step) {
        Some(h) => h >= 0.72,
        None => true,
    }
}

fn min_overlap_rows(content: u32) -> u32 {
    (content / 5).clamp(16, 160).min(content.saturating_sub(1).max(1))
}

/// Returns true when two frames are visually the same view (tolerating a small
/// cursor difference and a ±6 px subpixel/rounding offset between the initial
/// overlay crop and the first live stream frame).
pub fn is_same_frame(a: &FrameSig, b: &FrameSig) -> bool {
    let h = a.height.min(b.height);
    if h < 12 || a.width != b.width {
        return false;
    }
    let step = if h > 400 { 2 } else { 1 };
    let mut best_ncc = -1.0f32;
    let mut best_mad = 255.0f32;
    let mut flat = true;
    for s in -4..=4 {
        if let Some((ncc, mad)) = sig_ncc(a, b, true, 0, h, s, step) {
            flat = false;
            if ncc > best_ncc {
                best_ncc = ncc;
                best_mad = mad;
            }
        }
    }
    if flat {
        // Both frames are flat; compare row-0 directly.
        let mut sad = 0.0f32;
        for y in (0..h).step_by(step as usize) {
            sad += sig_row_mad(a.blur_row(y), b.blur_row(y));
        }
        return sad / ((h / step).max(1) as f32) < 2.0;
    }
    best_ncc >= 0.78 && best_mad <= 10.0
}

fn coarse_candidates(a: &FrameSig, b: &FrameSig, header: u32, content: u32, allow_up: bool) -> Vec<(i32, f32)> {
    let min_ov = min_overlap_rows(content);
    let max_shift = content.saturating_sub(min_ov) as i32;
    if max_shift < 0 {
        return Vec::new();
    }
    let stride = if content > 320 { 4 } else if content > 100 { 2 } else { 1 };
    let mut top: Vec<(i32, f32)> = Vec::with_capacity(8);

    let mut try_shift = |s: i32| {
        let Some((ncc, _)) = sig_ncc(a, b, true, header, content, s, stride) else {
            return;
        };
        if ncc < 0.30 {
            return;
        }
        let overlap_frac = 1.0 - (s.abs() as f32) / content as f32;
        // Mild tie-breaker preferring larger overlap when NCC values nearly tie.
        let score = ncc - (1.0 - overlap_frac) * 0.04;
        if top.len() < 6 {
            top.push((s, score));
            top.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal));
        } else if score > top[5].1 {
            top[5] = (s, score);
            top.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal));
        }
    };

    let mut s = 0i32;
    while s <= max_shift {
        try_shift(s);
        s += stride as i32;
    }
    if allow_up {
        let mut s = -(stride as i32);
        while s >= -max_shift {
            try_shift(s);
            s -= stride as i32;
        }
    }
    top
}

fn best_sig_shift(
    a: &FrameSig,
    b: &FrameSig,
    header: u32,
    content: u32,
    allow_up: bool,
) -> Option<(i32, f32, f32)> {
    let min_ov = min_overlap_rows(content);
    let max_shift = content.saturating_sub(min_ov) as i32;
    let stride = if content > 320 { 4 } else if content > 100 { 2 } else { 1 } as i32;
    let candidates = coarse_candidates(a, b, header, content, allow_up);
    if candidates.is_empty() {
        return None;
    }

    // Fine search on smoothed signature around each coarse candidate.
    let lo_bound = if allow_up { -max_shift } else { 0 };
    let mut best_blur: Option<(i32, f32, f32)> = None;
    for &(cand, _) in &candidates {
        let lo = (cand - stride).max(lo_bound);
        let hi = (cand + stride).min(max_shift);
        for s in lo..=hi {
            let Some((ncc, mad)) = sig_ncc(a, b, true, header, content, s, 1) else {
                continue;
            };
            let overlap_frac = 1.0 - (s.abs() as f32) / content as f32;
            let score = ncc - (1.0 - overlap_frac) * 0.005;
            if best_blur.is_none() || score > best_blur.unwrap().1 {
                best_blur = Some((s, score, mad));
            }
        }
    }
    let (s_blur, _, _) = best_blur?;

    // 1 px alignment using the unsmoothed signature so seam lines stay crisp.
    let lo = (s_blur - 2).max(lo_bound);
    let hi = (s_blur + 2).min(max_shift);
    let mut best_raw = s_blur;
    let mut best_raw_ncc = -1.0f32;
    for s in lo..=hi {
        if let Some((ncc, _)) = sig_ncc(a, b, false, header, content, s, 1) {
            if ncc > best_raw_ncc {
                best_raw_ncc = ncc;
                best_raw = s;
            }
        }
    }
    let (blur_ncc, mad) = sig_ncc(a, b, true, header, content, best_raw, 1)?;
    Some((best_raw, blur_ncc, mad))
}

/// Fast shift estimate that also ignores any sticky header/footer shared by the two frames.
pub fn estimate_shift_auto(a: &FrameSig, b: &FrameSig) -> ShiftMatch {
    let h = a.height.min(b.height);
    if h < 16 {
        return ShiftMatch::Same;
    }
    let (header, footer) = detect_pair_chrome(a, b);
    estimate_shift_fast(a, b, header, footer)
}

/// Fast signature-only shift estimate used during live capture so the capture
/// thread never stalls.
pub fn estimate_shift_fast(a: &FrameSig, b: &FrameSig, header: u32, footer: u32) -> ShiftMatch {
    let h = a.height.min(b.height);
    if h < 12 || header + footer >= h {
        return ShiftMatch::Same;
    }
    let content = h - header - footer;
    if content < 8 {
        return ShiftMatch::Same;
    }

    match best_sig_shift(a, b, header, content, true) {
        Some((0, ncc, _)) if ncc >= 0.90 => ShiftMatch::Same,
        Some((s, ncc, mad)) if ncc >= 0.80 && mad <= 28.0 && horiz_ok(a, b, header, content, s) => {
            if s == 0 {
                ShiftMatch::Same
            } else {
                ShiftMatch::Moved(s)
            }
        }
        _ => ShiftMatch::Lost,
    }
}

/// Full-resolution RGB NCC used to verify the winning signature shift and pin
/// down the exact 1 px seam.
fn rgb_ncc(
    a: &RgbaImage,
    b: &RgbaImage,
    match_w: u32,
    header: u32,
    content: u32,
    shift: i32,
) -> Option<f32> {
    let abs_s = shift.unsigned_abs();
    if abs_s >= content {
        return None;
    }
    let overlap = content - abs_s;
    let (ay0, by0) = if shift >= 0 {
        (header + abs_s, header)
    } else {
        (header, header + abs_s)
    };
    let mw = match_w.min(a.width()).min(b.width()) as usize;
    let x_step = (mw / 320).max(1);
    let y_step = if overlap > 500 { 2 } else { 1 };
    let a_raw = a.as_raw();
    let b_raw = b.as_raw();
    let a_stride = (a.width() as usize) * 4;
    let b_stride = (b.width() as usize) * 4;

    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    let mut sum_xx = 0.0f64;
    let mut sum_yy = 0.0f64;
    let mut sum_xy = 0.0f64;
    let mut cnt = 0usize;

    let mut y = 0u32;
    while y < overlap {
        let ar = &a_raw[(ay0 + y) as usize * a_stride..(ay0 + y) as usize * a_stride + mw * 4];
        let br = &b_raw[(by0 + y) as usize * b_stride..(by0 + y) as usize * b_stride + mw * 4];
        let mut x = 0usize;
        while x < mw {
            let p = x * 4;
            let la = ar[p] as f64 * 0.299 + ar[p + 1] as f64 * 0.587 + ar[p + 2] as f64 * 0.114;
            let lb = br[p] as f64 * 0.299 + br[p + 1] as f64 * 0.587 + br[p + 2] as f64 * 0.114;
            sum_x += la;
            sum_y += lb;
            sum_xx += la * la;
            sum_yy += lb * lb;
            sum_xy += la * lb;
            cnt += 1;
            x += x_step;
        }
        y += y_step;
    }

    let n = cnt as f64;
    if n < 64.0 {
        return None;
    }
    let vx = sum_xx - (sum_x * sum_x) / n;
    let vy = sum_yy - (sum_y * sum_y) / n;
    if vx < n * MIN_VARIANCE || vy < n * MIN_VARIANCE {
        return None;
    }
    let cov = sum_xy - (sum_x * sum_y) / n;
    Some((cov / (vx * vy).sqrt()) as f32)
}

/// Full-resolution verified shift match used when stitching the final image.
fn find_shift_verified(
    a_img: &RgbaImage,
    a_sig: &FrameSig,
    b_img: &RgbaImage,
    b_sig: &FrameSig,
    header: u32,
    footer: u32,
    allow_up: bool,
) -> ShiftMatch {
    let h = a_sig.height.min(b_sig.height);
    if h < 12 || header + footer >= h {
        return ShiftMatch::Same;
    }
    let content = h - header - footer;
    if content < 8 {
        return ShiftMatch::Same;
    }

    let Some((sig_s, blur_ncc, _)) = best_sig_shift(a_sig, b_sig, header, content, allow_up) else {
        return ShiftMatch::Lost;
    };
    if blur_ncc < 0.74 || !horiz_ok(a_sig, b_sig, header, content, sig_s) {
        return ShiftMatch::Lost;
    }

    let min_ov = min_overlap_rows(content);
    let max_shift = content.saturating_sub(min_ov) as i32;
    let lo = (sig_s - 1).max(if allow_up { -max_shift } else { 0 });
    let hi = (sig_s + 1).min(max_shift);
    let match_w = a_sig.match_w.min(b_sig.match_w);

    let mut best_s = sig_s;
    let mut best_rgb = -1.0f32;
    for s in lo..=hi {
        if let Some(c) = rgb_ncc(a_img, b_img, match_w, header, content, s) {
            if c > best_rgb {
                best_rgb = c;
                best_s = s;
            }
        }
    }

    if best_rgb < 0.64 {
        return ShiftMatch::Lost;
    }
    if best_s == 0 {
        ShiftMatch::Same
    } else {
        ShiftMatch::Moved(best_s)
    }
}

fn detect_pair_chrome(a: &FrameSig, b: &FrameSig) -> (u32, u32) {
    let h = a.height.min(b.height);
    let max_bar = h / 4;
    let mut raw_header = 0u32;
    while raw_header < max_bar && sig_row_mad(a.blur_row(raw_header), b.blur_row(raw_header)) <= 4.5 {
        raw_header += 1;
    }
    let mut header = raw_header;
    while header > 0 && a.energy[(header - 1) as usize] < ACTIVE_ROW_ENERGY {
        header -= 1;
    }

    let mut raw_footer = 0u32;
    while raw_footer < max_bar {
        let y = h - 1 - raw_footer;
        if sig_row_mad(a.blur_row(y), b.blur_row(y)) > 4.5 {
            break;
        }
        raw_footer += 1;
    }
    let mut footer = raw_footer;
    while footer > 0 && a.energy[(h - footer) as usize] < ACTIVE_ROW_ENERGY {
        footer -= 1;
    }

    if header + footer > h / 2 {
        (0, 0)
    } else {
        (header, footer)
    }
}

/// Detect sticky header and footer across multiple distinct frames so plain
/// background margins are never mistaken for fixed UI chrome.
fn detect_sticky_chrome(sigs: &[FrameSig]) -> (u32, u32) {
    if sigs.len() < 2 {
        return (0, 0);
    }
    let h = sigs[0].height;
    if h < 16 {
        return (0, 0);
    }

    let mut picks = vec![0usize];
    let step = (sigs.len() / 5).max(1);
    let y_step = (h / 120).max(1);
    let differs_at_zero = |a: &FrameSig, b: &FrameSig| -> bool {
        match sig_ncc(a, b, true, 0, h, 0, y_step) {
            Some((ncc, mad)) => ncc < 0.94 || mad > 4.0,
            None => false,
        }
    };
    let mut i = step;
    while i < sigs.len() && picks.len() < 5 {
        let last = &sigs[*picks.last().unwrap()];
        if differs_at_zero(last, &sigs[i]) {
            picks.push(i);
        }
        i += step;
    }
    if picks.len() < 2 {
        let last_idx = sigs.len() - 1;
        if differs_at_zero(&sigs[0], &sigs[last_idx]) {
            picks.push(last_idx);
        } else {
            return (0, 0);
        }
    }

    let max_bar = h / 4;
    let mut raw_header = 0u32;
    while raw_header < max_bar {
        let r0 = sigs[picks[0]].blur_row(raw_header);
        let static_row = picks[1..].iter().all(|&pi| sig_row_mad(r0, sigs[pi].blur_row(raw_header)) <= 4.5);
        if !static_row {
            break;
        }
        raw_header += 1;
    }
    let mut header = raw_header;
    while header > 0 && sigs[picks[0]].energy[(header - 1) as usize] < ACTIVE_ROW_ENERGY {
        header -= 1;
    }

    let mut raw_footer = 0u32;
    while raw_footer < max_bar {
        let y = h - 1 - raw_footer;
        let r0 = sigs[picks[0]].blur_row(y);
        let static_row = picks[1..].iter().all(|&pi| sig_row_mad(r0, sigs[pi].blur_row(y)) <= 4.5);
        if !static_row {
            break;
        }
        raw_footer += 1;
    }
    let mut footer = raw_footer;
    while footer > 0 && sigs[picks[0]].energy[(h - footer) as usize] < ACTIVE_ROW_ENERGY {
        footer -= 1;
    }

    if header + footer > h / 2 {
        (0, 0)
    } else {
        (header, footer)
    }
}

struct Segment {
    anchors: Vec<(usize, i32)>,
    tail_idx: usize,
    tail_y: i32,
    last_idx: usize,
    last_y: i32,
    slices: Vec<(usize, u32, u32)>,
}

/// Stitch a sequence of captured frames into one tall image, preserving full
/// frame width. Handles scroll-back without duplicating rows, keeps sticky
/// headers/footers once, and counts unrecoverable fast-scroll gaps.
#[cfg(test)]
pub fn stitch_sequence(frames: &[RgbaImage], max_height: u32) -> StitchResult {
    stitch_sequence_progress(frames, max_height, &mut |_| {})
}

/// Same as `stitch_sequence`. `on_progress` is called with 0..=1 as each view is matched.
pub fn stitch_sequence_progress(frames: &[RgbaImage], max_height: u32, on_progress: &mut dyn FnMut(f32)) -> StitchResult {
    if frames.is_empty() {
        return StitchResult { image: RgbaImage::new(1, 1), used: 0, gaps: 0, truncated: false };
    }
    if frames.len() == 1 {
        return StitchResult { image: frames[0].clone(), used: 1, gaps: 0, truncated: false };
    }

    let w = frames[0].width();
    let h = frames[0].height();
    let sigs: Vec<FrameSig> = frames.iter().map(FrameSig::from_image).collect();
    let (header, footer) = detect_sticky_chrome(&sigs);
    let content = h - header - footer;
    let body_cap = max_height.saturating_sub(header + footer).max(content);

    let mut cur = Segment {
        anchors: vec![(0, 0)],
        tail_idx: 0,
        tail_y: 0,
        last_idx: 0,
        last_y: 0,
        slices: vec![(0, header, content)],
    };
    let mut all_slices: Vec<(usize, u32, u32)> = Vec::new();
    let mut body_h = content;
    let mut used = 1u32;
    let mut gaps = 0u32;
    let mut truncated = false;
    let mut orphan: Vec<usize> = Vec::new();
    let mut final_idx = 0usize;

    let match_into = |seg: &Segment, idx: usize| -> Option<(usize, i32, ShiftMatch)> {
        let m_tail = find_shift_verified(
            &frames[seg.tail_idx],
            &sigs[seg.tail_idx],
            &frames[idx],
            &sigs[idx],
            header,
            footer,
            true,
        );
        if !matches!(m_tail, ShiftMatch::Lost) {
            return Some((seg.tail_idx, seg.tail_y, m_tail));
        }
        if seg.last_idx != seg.tail_idx {
            let m_last = find_shift_verified(
                &frames[seg.last_idx],
                &sigs[seg.last_idx],
                &frames[idx],
                &sigs[idx],
                header,
                footer,
                true,
            );
            if !matches!(m_last, ShiftMatch::Lost) {
                return Some((seg.last_idx, seg.last_y, m_last));
            }
        }
        for &(ai, ay) in seg.anchors.iter().rev().take(8) {
            if ai == seg.tail_idx || ai == seg.last_idx {
                continue;
            }
            let m = find_shift_verified(&frames[ai], &sigs[ai], &frames[idx], &sigs[idx], header, footer, true);
            if !matches!(m, ShiftMatch::Lost) {
                return Some((ai, ay, m));
            }
        }
        None
    };

    let apply_match = |seg: &mut Segment,
                       idx: usize,
                       ref_y: i32,
                       m: ShiftMatch,
                       body_h: &mut u32,
                       used: &mut u32,
                       final_idx: &mut usize,
                       truncated: &mut bool| {
        if let ShiftMatch::Moved(shift) = m {
            let new_y = ref_y + shift;
            seg.last_idx = idx;
            seg.last_y = new_y;
            if new_y > seg.tail_y {
                let delta = (new_y - seg.tail_y) as u32;
                let take = delta.min(content);
                let room = body_cap.saturating_sub(*body_h);
                let add = take.min(room);
                if add > 0 {
                    let src_y = header + content - take;
                    seg.slices.push((idx, src_y, add));
                    *body_h += add;
                    *used += 1;
                    *final_idx = idx;
                }
                if add < take {
                    *truncated = true;
                }
                seg.tail_idx = idx;
                seg.tail_y = new_y;
                seg.anchors.push((idx, new_y));
                if seg.anchors.len() > 24 {
                    seg.anchors.remove(0);
                }
            }
        }
    };

    let open_gap_segment = |batch: Vec<usize>,
                            cur: &mut Segment,
                            all_slices: &mut Vec<(usize, u32, u32)>,
                            body_h: &mut u32,
                            used: &mut u32,
                            gaps: &mut u32,
                            final_idx: &mut usize,
                            truncated: &mut bool|
     -> Vec<usize> {
        let mut leftover = Vec::new();
        let Some(&start) = batch.first() else {
            return leftover;
        };
        // Safety guard: never stack a near-duplicate of the tail as a new segment.
        if is_same_frame(&sigs[cur.tail_idx], &sigs[start]) {
            return batch[1..].to_vec();
        }
        let room = body_cap.saturating_sub(*body_h);
        if room == 0 {
            *truncated = true;
            return leftover;
        }
        all_slices.append(&mut cur.slices);
        let add = content.min(room);
        *cur = Segment {
            anchors: vec![(start, 0)],
            tail_idx: start,
            tail_y: 0,
            last_idx: start,
            last_y: 0,
            slices: vec![(start, header, add)],
        };
        *body_h += add;
        *used += 1;
        *gaps += 1;
        *final_idx = start;
        if add < content {
            *truncated = true;
            return leftover;
        }
        for &oi in &batch[1..] {
            if let Some((_, ref_y, m)) = match_into(cur, oi) {
                apply_match(cur, oi, ref_y, m, body_h, used, final_idx, truncated);
                if *truncated {
                    break;
                }
            } else {
                leftover.push(oi);
            }
        }
        leftover
    };

    let steps = (frames.len() - 1).max(1) as f32;
    for i in 1..frames.len() {
        on_progress(i as f32 / steps);
        if truncated {
            break;
        }
        if let Some((_, ref_y, m)) = match_into(&cur, i) {
            orphan.clear();
            apply_match(&mut cur, i, ref_y, m, &mut body_h, &mut used, &mut final_idx, &mut truncated);
        } else {
            orphan.push(i);
            if orphan.len() >= 3 {
                let batch = std::mem::take(&mut orphan);
                orphan = open_gap_segment(
                    batch,
                    &mut cur,
                    &mut all_slices,
                    &mut body_h,
                    &mut used,
                    &mut gaps,
                    &mut final_idx,
                    &mut truncated,
                );
            }
        }
    }

    if !orphan.is_empty() && !truncated {
        let batch = std::mem::take(&mut orphan);
        let _ = open_gap_segment(
            batch,
            &mut cur,
            &mut all_slices,
            &mut body_h,
            &mut used,
            &mut gaps,
            &mut final_idx,
            &mut truncated,
        );
    }
    all_slices.append(&mut cur.slices);

    let total_h = (header + body_h + footer).max(1);
    let mut out = RgbaImage::new(w, total_h);
    let row_bytes = (w as usize) * 4;
    let dst = out.as_mut();
    let mut dst_y = 0usize;

    let mut copy_rows = |frame_idx: usize, src_y: u32, count: u32| {
        let src = frames[frame_idx].as_raw();
        let src_stride = (frames[frame_idx].width() as usize) * 4;
        let n = count as usize;
        let copy_w = row_bytes.min(src_stride);
        for k in 0..n {
            if dst_y >= total_h as usize {
                break;
            }
            let sy = (src_y as usize + k) * src_stride;
            let dy = dst_y * row_bytes;
            dst[dy..dy + copy_w].copy_from_slice(&src[sy..sy + copy_w]);
            dst_y += 1;
        }
    };

    if header > 0 {
        copy_rows(0, 0, header);
    }
    for (fi, sy, cnt) in all_slices {
        copy_rows(fi, sy, cnt);
    }
    if footer > 0 {
        copy_rows(final_idx, h - footer, footer);
    }

    StitchResult { image: out, used, gaps, truncated }
}

/// What a new window adds underneath the picture already stitched.
#[cfg(test)]
pub struct Pair {
    pub strip: RgbaImage,
    #[allow(dead_code)]
    pub footer: u32,
    pub same: bool,
}

/// Match two views of one page (kept for unit tests; live capture uses
/// `stitch_sequence`).
#[cfg(test)]
pub fn stitch_pair(prev: &RgbaImage, next: &RgbaImage) -> Pair {
    let a_sig = FrameSig::from_image(prev);
    let b_sig = FrameSig::from_image(next);
    let (header, footer) = detect_sticky_chrome(&[a_sig.clone(), b_sig.clone()]);
    let h = prev.height().min(next.height());
    let w = prev.width().min(next.width());
    if h < 12 || w < 4 || header + footer >= h {
        return Pair { strip: RgbaImage::new(w.max(1), 0), footer: 0, same: true };
    }
    let content = h - header - footer;
    match find_shift_verified(prev, &a_sig, next, &b_sig, header, footer, false) {
        ShiftMatch::Same => Pair { strip: RgbaImage::new(w, 0), footer, same: true },
        ShiftMatch::Lost => Pair { strip: RgbaImage::new(w, 0), footer, same: false },
        ShiftMatch::Moved(shift) if shift > 0 => {
            let s = shift as u32;
            let mut strip = RgbaImage::new(w, s);
            for y in 0..s {
                for x in 0..w {
                    strip.put_pixel(x, y, *next.get_pixel(x, header + content - s + y));
                }
            }
            Pair { strip, footer, same: false }
        }
        ShiftMatch::Moved(_) => Pair { strip: RgbaImage::new(w, 0), footer, same: false },
    }
}

#[cfg(test)]
pub fn solid(w: u32, h: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(w, h, Rgba(color))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dark_text_page(w: u32, total_h: u32) -> RgbaImage {
        let mut img = solid(w, total_h, [10, 12, 16, 255]);
        for y in 0..total_h {
            let line = y / 18;
            let seed = line.wrapping_mul(2654435761) ^ 0x9e37_79b9;
            let y_in = y % 18;
            if y_in == 0 && line % 4 == 0 {
                // Thin 1 px horizontal card border.
                for x in 8..(w - 8) {
                    img.put_pixel(x, y, Rgba([110, 180, 210, 255]));
                }
            }
            if (3..=12).contains(&y_in) {
                let len = ((seed >> 8) % (w - 60).max(40)) + 40;
                for x in 12..(12 + len).min(w - 8) {
                    let bit = (x.wrapping_mul(31) ^ seed.wrapping_mul(17).wrapping_add(y_in * 13)) & 7;
                    if bit < 3 {
                        let v = 180 + ((seed.wrapping_add(x * 3)) & 55) as u8;
                        img.put_pixel(x, y, Rgba([v, v.saturating_add(4), v.saturating_add(8), 255]));
                    }
                }
                let code = ((seed >> 3) & 0xff) as u8;
                for b in 0..8u32 {
                    if code & (1 << b) != 0 && y + 1 < total_h {
                        img.put_pixel(4 + b, y, Rgba([240, 240, 245, 255]));
                        img.put_pixel(4 + b, y + 1, Rgba([240, 240, 245, 255]));
                    }
                }
            }
        }
        img
    }

    fn crop_y(page: &RgbaImage, y0: u32, h: u32) -> RgbaImage {
        let mut out = RgbaImage::new(page.width(), h);
        for y in 0..h {
            for x in 0..page.width() {
                out.put_pixel(x, y, *page.get_pixel(x, y0 + y));
            }
        }
        out
    }

    /// Crop at a fractional vertical offset (simulating Retina subpixel scrolling).
    fn crop_y_subpixel(page: &RgbaImage, y0: f32, h: u32) -> RgbaImage {
        let mut out = RgbaImage::new(page.width(), h);
        let yi = y0.floor() as u32;
        let frac = y0 - yi as f32;
        for y in 0..h {
            let r0 = (yi + y).min(page.height() - 1);
            let r1 = (yi + y + 1).min(page.height() - 1);
            for x in 0..page.width() {
                let p0 = page.get_pixel(x, r0).0;
                let p1 = page.get_pixel(x, r1).0;
                let blend = |c: usize| ((p0[c] as f32) * (1.0 - frac) + (p1[c] as f32) * frac).round() as u8;
                out.put_pixel(x, y, Rgba([blend(0), blend(1), blend(2), 255]));
            }
        }
        out
    }

    fn view(start: u32, content: u32, header: u32, footer: u32) -> RgbaImage {
        let h = header + content + footer;
        let w = 120;
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let px = if y < header {
                    let v = if (x / 8 + y) % 2 == 0 { 220 } else { 180 };
                    Rgba([v, 30, 30, 255])
                } else if y >= header + content {
                    let v = if (x / 8 + y) % 2 == 0 { 220 } else { 180 };
                    Rgba([30, 30, v, 255])
                } else {
                    let row = start + (y - header);
                    let hval = row.wrapping_mul(2654435761) ^ ((x / 10).wrapping_mul(2246822519));
                    let v = (hval >> 24) as u8;
                    Rgba([v, v.wrapping_add(40), v.wrapping_add(80), 255])
                };
                img.put_pixel(x, y, px);
            }
        }
        img
    }

    #[test]
    fn sticky_chrome_is_kept_once_and_full_width_is_preserved() {
        let f0 = view(0, 80, 12, 10);
        let f1 = view(30, 80, 12, 10);
        let f2 = view(60, 80, 12, 10);
        let res = stitch_sequence(&[f0, f1, f2], 4000);
        assert_eq!(res.gaps, 0);
        assert_eq!(res.image.width(), 120, "output keeps the full selected width");
        assert_eq!(res.image.height(), 12 + 80 + 60 + 10);
    }

    #[test]
    fn dark_text_page_stitches_cleanly_without_cropping_right_edge() {
        let page = dark_text_page(400, 1200);
        let frames = vec![
            crop_y(&page, 0, 240),
            crop_y(&page, 100, 240),
            crop_y(&page, 210, 240),
            crop_y(&page, 310, 240),
        ];
        let res = stitch_sequence(&frames, 4000);
        assert_eq!(res.gaps, 0);
        assert_eq!(res.image.width(), 400);
        assert_eq!(res.image.height(), 550);
    }

    #[test]
    fn subpixel_scrolled_dark_frames_with_thin_borders_do_not_duplicate() {
        let page = dark_text_page(400, 1200);
        let frames = vec![
            crop_y(&page, 0, 300),
            crop_y_subpixel(&page, 41.5, 300),
            crop_y_subpixel(&page, 85.25, 300),
            crop_y_subpixel(&page, 132.5, 300),
        ];
        let res = stitch_sequence(&frames, 4000);
        assert_eq!(res.gaps, 0, "subpixel frames must not be dropped into duplicate gap segments");
        assert!((res.image.height() as i32 - 432).abs() <= 2, "got height {}", res.image.height());
    }

    #[test]
    fn disjoint_dark_frames_are_not_falsely_matched_on_black_background() {
        let page = dark_text_page(400, 1200);
        let a = crop_y(&page, 0, 240);
        let b = crop_y(&page, 600, 240);
        let pair = stitch_pair(&a, &b);
        assert!(!pair.same);
        assert_eq!(pair.strip.height(), 0, "must not glue disjoint dark frames");
    }

    #[test]
    fn scrolling_back_up_and_resuming_does_not_duplicate_rows() {
        let page = dark_text_page(400, 1200);
        let frames = vec![
            crop_y(&page, 0, 240),
            crop_y(&page, 100, 240),
            crop_y(&page, 40, 240),
            crop_y(&page, 100, 240),
            crop_y(&page, 200, 240),
        ];
        let res = stitch_sequence(&frames, 4000);
        assert_eq!(res.gaps, 0);
        assert_eq!(res.image.height(), 440);
    }

    #[test]
    fn transient_fast_frame_followed_by_recovery_has_zero_gaps() {
        let page = dark_text_page(400, 1600);
        let frames = vec![
            crop_y(&page, 0, 240),
            crop_y(&page, 100, 240),
            crop_y(&page, 900, 240),
            crop_y(&page, 180, 240),
        ];
        let res = stitch_sequence(&frames, 4000);
        assert_eq!(res.gaps, 0);
        assert_eq!(res.image.height(), 420);
    }

    #[test]
    fn unrecovered_jump_records_gap_and_keeps_both_segments() {
        let page = dark_text_page(400, 1600);
        let frames = vec![
            crop_y(&page, 0, 240),
            crop_y(&page, 100, 240),
            crop_y(&page, 800, 240),
            crop_y(&page, 900, 240),
            crop_y(&page, 1000, 240),
        ];
        let res = stitch_sequence(&frames, 4000);
        assert_eq!(res.gaps, 1);
        assert_eq!(res.image.height(), 340 + 440);
    }

    #[test]
    fn two_identical_views_do_not_extend_the_page() {
        let frame = view(0, 80, 12, 10);
        let pair = stitch_pair(&frame, &frame);
        assert!(pair.same);
        assert_eq!(pair.strip.height(), 0);
    }
}
