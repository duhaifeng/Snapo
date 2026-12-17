//! Pixel edits: fill, blur, crop, and simple effects. Each one works on the
//! picture itself and can be undone by the caller.

use image::{Rgba, RgbaImage};

pub fn flood_fill(image: &mut RgbaImage, x: i32, y: i32, color: [u8; 4], tolerance: u8) {
    if x < 0 || y < 0 || x as u32 >= image.width() || y as u32 >= image.height() {
        return;
    }
    let target = image.get_pixel(x as u32, y as u32).0;
    if target == color {
        return;
    }
    let w = image.width() as i32;
    let h = image.height() as i32;
    let mut stack = vec![(x, y)];
    let mut guard = 0;
    while let Some((cx, cy)) = stack.pop() {
        guard += 1;
        if guard > w as usize * h as usize * 2 {
            break;
        }
        if cx < 0 || cy < 0 || cx >= w || cy >= h {
            continue;
        }
        let px = image.get_pixel(cx as u32, cy as u32).0;
        if !close(px, target, tolerance) {
            continue;
        }
        image.put_pixel(cx as u32, cy as u32, Rgba(color));
        stack.push((cx + 1, cy));
        stack.push((cx - 1, cy));
        stack.push((cx, cy + 1));
        stack.push((cx, cy - 1));
    }
}

fn close(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter().zip(b.iter()).all(|(p, q)| p.abs_diff(*q) <= tolerance)
}

pub fn box_blur(image: &mut RgbaImage, rect: [f32; 4], radius: i32) {
    let (x0, y0, x1, y1) = clamp_rect(image, rect);
    if x1 <= x0 || y1 <= y0 || radius <= 0 {
        return;
    }
    let src = image.clone();
    let r = radius as i32;
    for y in y0..y1 {
        for x in x0..x1 {
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for dy in -r..=r {
                for dx in -r..=r {
                    let xx = x as i32 + dx;
                    let yy = y as i32 + dy;
                    if xx < 0 || yy < 0 || xx >= src.width() as i32 || yy >= src.height() as i32 {
                        continue;
                    }
                    let p = src.get_pixel(xx as u32, yy as u32).0;
                    for c in 0..4 {
                        acc[c] += p[c] as u32;
                    }
                    n += 1;
                }
            }
            if n > 0 {
                let out = [
                    (acc[0] / n) as u8,
                    (acc[1] / n) as u8,
                    (acc[2] / n) as u8,
                    (acc[3] / n) as u8,
                ];
                image.put_pixel(x, y, Rgba(out));
            }
        }
    }
}

pub fn pixelate(image: &mut RgbaImage, rect: [f32; 4], block: u32) {
    let (x0, y0, x1, y1) = clamp_rect(image, rect);
    let block = block.max(2);
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for yy in y..(y + block).min(y1) {
                for xx in x..(x + block).min(x1) {
                    let p = image.get_pixel(xx, yy).0;
                    for c in 0..4 {
                        acc[c] += p[c] as u32;
                    }
                    n += 1;
                }
            }
            if n > 0 {
                let out = Rgba([
                    (acc[0] / n) as u8,
                    (acc[1] / n) as u8,
                    (acc[2] / n) as u8,
                    (acc[3] / n) as u8,
                ]);
                for yy in y..(y + block).min(y1) {
                    for xx in x..(x + block).min(x1) {
                        image.put_pixel(xx, yy, out);
                    }
                }
            }
            x += block;
        }
        y += block;
    }
}

pub fn clear_rect(image: &mut RgbaImage, rect: [f32; 4]) {
    let (x0, y0, x1, y1) = clamp_rect(image, rect);
    for y in y0..y1 {
        for x in x0..x1 {
            image.put_pixel(x, y, Rgba([0, 0, 0, 0]));
        }
    }
}

pub fn crop(image: &RgbaImage, rect: [f32; 4]) -> RgbaImage {
    let (x0, y0, x1, y1) = clamp_rect(image, rect);
    // An empty clamp at the far edge used to force 1×1 and then read
    // `get_pixel(_, height)`, which panics. Keep a tiny blank tile instead.
    if x1 <= x0 || y1 <= y0 || image.width() == 0 || image.height() == 0 {
        return RgbaImage::from_pixel(1, 1, Rgba([0, 0, 0, 0]));
    }
    let w = x1 - x0;
    let h = y1 - y0;
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            out.put_pixel(x, y, *image.get_pixel(x0 + x, y0 + y));
        }
    }
    out
}

pub fn resize_canvas(image: &RgbaImage, new_w: u32, new_h: u32, ax: i32, ay: i32) -> RgbaImage {
    let mut out = RgbaImage::new(new_w.max(1), new_h.max(1));
    for (x, y, p) in image.enumerate_pixels() {
        let nx = x as i32 + ax;
        let ny = y as i32 + ay;
        if nx >= 0 && ny >= 0 && (nx as u32) < out.width() && (ny as u32) < out.height() {
            out.put_pixel(nx as u32, ny as u32, *p);
        }
    }
    out
}

pub fn effect_border(image: &RgbaImage, color: [u8; 4], thickness: u32) -> RgbaImage {
    let t = thickness.max(1);
    let w = image.width() + t * 2;
    let h = image.height() + t * 2;
    let mut out = RgbaImage::from_pixel(w, h, Rgba(color));
    for (x, y, p) in image.enumerate_pixels() {
        out.put_pixel(x + t, y + t, *p);
    }
    out
}

pub fn effect_torn(image: &RgbaImage) -> RgbaImage {
    let mut out = image.clone();
    let h = out.height();
    let w = out.width();
    for x in 0..w {
        let wave = ((x as f32 * 0.35).sin() * 6.0 + 8.0).round() as i32;
        for y in 0..wave.max(0) as u32 {
            if y < h {
                out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
            }
        }
    }
    out
}

pub fn effect_grayscale(image: &mut RgbaImage) {
    for p in image.pixels_mut() {
        let y = (0.3 * p[0] as f32 + 0.59 * p[1] as f32 + 0.11 * p[2] as f32).round() as u8;
        *p = Rgba([y, y, y, p[3]]);
    }
}

pub fn effect_brighten(image: &mut RgbaImage, delta: i16) {
    for p in image.pixels_mut() {
        for c in 0..3 {
            p[c] = (p[c] as i16 + delta).clamp(0, 255) as u8;
        }
    }
}

pub fn looks_blank(image: &RgbaImage) -> bool {
    if image.width() == 0 || image.height() == 0 {
        return true;
    }
    let mut min = [255u8; 3];
    let mut max = [0u8; 3];
    let step_x = (image.width() / 16).max(1);
    let step_y = (image.height() / 16).max(1);
    let mut n = 0u32;
    let mut alpha = 0u32;
    for y in (0..image.height()).step_by(step_y as usize) {
        for x in (0..image.width()).step_by(step_x as usize) {
            let p = image.get_pixel(x, y).0;
            alpha += p[3] as u32;
            for c in 0..3 {
                min[c] = min[c].min(p[c]);
                max[c] = max[c].max(p[c]);
            }
            n += 1;
        }
    }
    if n == 0 {
        return true;
    }
    let flat = (0..3).all(|c| max[c] - min[c] < 8);
    let dark = max[0] < 12 && max[1] < 12 && max[2] < 12;
    let clear = alpha / n < 8;
    clear || (flat && dark)
}

pub fn clamp_rect(image: &RgbaImage, rect: [f32; 4]) -> (u32, u32, u32, u32) {
    let x0 = rect[0].floor().max(0.0) as u32;
    let y0 = rect[1].floor().max(0.0) as u32;
    let x1 = (rect[0] + rect[2]).ceil().max(0.0) as u32;
    let y1 = (rect[1] + rect[3]).ceil().max(0.0) as u32;
    (
        x0.min(image.width()),
        y0.min(image.height()),
        x1.min(image.width()),
        y1.min(image.height()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flood_fill_stops_at_a_different_color() {
        let mut image = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 0, 255]));
        image.put_pixel(3, 0, Rgba([255, 0, 0, 255]));
        flood_fill(&mut image, 0, 0, [0, 255, 0, 255], 18);
        assert_eq!(image.get_pixel(0, 0).0, [0, 255, 0, 255]);
        assert_eq!(image.get_pixel(3, 0).0, [255, 0, 0, 255]);
    }

    #[test]
    fn crop_keeps_the_chosen_pixels() {
        let mut image = RgbaImage::new(6, 4);
        image.put_pixel(2, 1, Rgba([9, 8, 7, 255]));
        let cropped = crop(&image, [2.0, 1.0, 2.0, 2.0]);
        assert_eq!(cropped.dimensions(), (2, 2));
        assert_eq!(cropped.get_pixel(0, 0).0, [9, 8, 7, 255]);
    }

    #[test]
    fn crop_at_the_far_edge_does_not_panic() {
        let image = RgbaImage::from_pixel(210, 214, Rgba([1, 2, 3, 255]));
        // Clamps to an empty strip on the bottom / right edge.
        let bottom = crop(&image, [35.0, 214.0, 40.0, 10.0]);
        assert_eq!(bottom.dimensions(), (1, 1));
        assert_eq!(bottom.get_pixel(0, 0).0, [0, 0, 0, 0]);
        let right = crop(&image, [210.0, 10.0, 20.0, 20.0]);
        assert_eq!(right.dimensions(), (1, 1));
        let last_row = crop(&image, [0.0, 213.0, 10.0, 5.0]);
        assert_eq!(last_row.dimensions(), (10, 1));
        assert_eq!(last_row.get_pixel(0, 0).0, [1, 2, 3, 255]);
    }
}
