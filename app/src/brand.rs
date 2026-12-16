//! The Snapwise mark: a viewfinder with a spark inside, on a violet-to-cyan
//! tile. The compact UI mark matches `assets/snapwise.svg` on Linux.
//! macOS uses the shaded, inset artwork from `dock.swift`.

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, Pixmap, Point, SpreadMode,
    Stroke, Transform,
};

pub const NAME: &str = "Snapwise";
pub const BRAND_A: [u8; 3] = [124, 92, 255];
pub const BRAND_B: [u8; 3] = [34, 195, 238];

const UNIT: f32 = 1024.0;

/// The mark at `px` × `px`, premultiplied RGBA.
pub fn render(px: u32) -> Pixmap {
    let px = px.max(8);
    let mut pixmap = Pixmap::new(px, px).expect("a non-empty icon");
    let s = px as f32 / UNIT;
    let t = Transform::from_scale(s, s);

    let mut tile = PathBuilder::new();
    rounded_square(&mut tile, 0.0, 0.0, UNIT, 232.0);
    let tile = tile.finish().expect("tile path");
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(UNIT, UNIT),
        vec![
            GradientStop::new(0.0, rgb(BRAND_A)),
            GradientStop::new(1.0, rgb(BRAND_B)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .expect("gradient");
    pixmap.fill_path(&tile, &paint, FillRule::Winding, t, None);

    let mut white = Paint::default();
    white.anti_alias = true;
    white.set_color_rgba8(255, 255, 255, 255);

    let mut corners = PathBuilder::new();
    for (a, b, c) in [
        ((232.0, 400.0), (232.0, 232.0), (400.0, 232.0)),
        ((624.0, 232.0), (792.0, 232.0), (792.0, 400.0)),
        ((792.0, 624.0), (792.0, 792.0), (624.0, 792.0)),
        ((400.0, 792.0), (232.0, 792.0), (232.0, 624.0)),
    ] {
        corners.move_to(a.0, a.1);
        corners.line_to(b.0, b.1);
        corners.line_to(c.0, c.1);
    }
    let corners = corners.finish().expect("corner path");
    let stroke = Stroke { width: 64.0, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    pixmap.stroke_path(&corners, &white, &stroke, t, None);

    let mut sparks = PathBuilder::new();
    spark(&mut sparks, 512.0, 512.0, 168.0);
    spark(&mut sparks, 664.0, 360.0, 56.0);
    let sparks = sparks.finish().expect("spark path");
    pixmap.fill_path(&sparks, &white, FillRule::Winding, t, None);
    pixmap
}

pub fn app_icon() -> egui::IconData {
    // The generated tile already includes its clear margin and drop shadow.
    #[cfg(target_os = "macos")]
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/Dock.png"))) {
        return icon;
    }
    let scale = if cfg!(target_os = "macos") { 0.8 } else { 1.0 };
    let (rgba, side) = icon_rgba_inset(256, scale);
    egui::IconData { rgba, width: side, height: side }
}

/// Straight RGBA of the mark, centered at `scale` of the canvas.
/// The macOS Dock shows this image edge to edge, so 0.8 leaves the margin
/// other Dock icons have. `1.0` is the full tile.
pub fn icon_rgba_inset(px: u32, scale: f32) -> (Vec<u8>, u32) {
    let scale = scale.clamp(0.1, 1.0);
    let inner = ((px as f32) * scale).round().max(1.0) as u32;
    let mark = render(inner);
    let mut canvas = Pixmap::new(px, px).expect("a non-empty icon");
    let offset = px.saturating_sub(inner) as i32 / 2;
    canvas.draw_pixmap(
        offset,
        offset,
        mark.as_ref(),
        &tiny_skia::PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    straight(&canvas)
}

fn straight(pixmap: &Pixmap) -> (Vec<u8>, u32) {
    let mut out = Vec::with_capacity((pixmap.width() * pixmap.height() * 4) as usize);
    for p in pixmap.pixels() {
        let c = p.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    (out, pixmap.width())
}

/// The mark as an egui texture, drawn once per pixel size.
pub fn texture(ctx: &egui::Context, px: u32) -> egui::TextureHandle {
    let id = egui::Id::unique(("snapwise-mark", px));
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return tex;
    }
    let pixmap = render(px);
    let image = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data());
    let tex = ctx.load_texture(format!("snapwise-mark-{px}"), image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// Paint the mark into `rect` (square), sharp at the current scale.
pub fn paint(painter: &egui::Painter, rect: egui::Rect, tint: egui::Color32) {
    let ppp = painter.ctx().pixels_per_point();
    let want = (rect.width().max(rect.height()) * ppp).ceil() as u32;
    // A few fixed sizes keep the cache small; the GPU scales the rest down.
    let px = [32, 64, 128, 256, 512].into_iter().find(|s| *s >= want).unwrap_or(512);
    let tex = texture(painter.ctx(), px);
    painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), tint);
}

pub fn color_a() -> egui::Color32 {
    egui::Color32::from_rgb(BRAND_A[0], BRAND_A[1], BRAND_A[2])
}

pub fn color_b() -> egui::Color32 {
    egui::Color32::from_rgb(BRAND_B[0], BRAND_B[1], BRAND_B[2])
}

/// A horizontal violet-to-cyan band, used as the brand stripe under the toolbar.
pub fn gradient_band(painter: &egui::Painter, rect: egui::Rect) {
    let mut mesh = egui::Mesh::default();
    let (a, b) = (color_a(), color_b());
    mesh.colored_vertex(rect.left_top(), a);
    mesh.colored_vertex(rect.right_top(), b);
    mesh.colored_vertex(rect.right_bottom(), b);
    mesh.colored_vertex(rect.left_bottom(), a);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}

fn rounded_square(pb: &mut PathBuilder, x: f32, y: f32, size: f32, r: f32) {
    let k = 0.552_284_8 * r;
    let (l, t, rt, b) = (x, y, x + size, y + size);
    pb.move_to(l + r, t);
    pb.line_to(rt - r, t);
    pb.cubic_to(rt - r + k, t, rt, t + r - k, rt, t + r);
    pb.line_to(rt, b - r);
    pb.cubic_to(rt, b - r + k, rt - r + k, b, rt - r, b);
    pb.line_to(l + r, b);
    pb.cubic_to(l + r - k, b, l, b - r + k, l, b - r);
    pb.line_to(l, t + r);
    pb.cubic_to(l, t + r - k, l + r - k, t, l + r, t);
    pb.close();
}

/// A four-point star with curved, pinched sides.
fn spark(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32) {
    let a = r * 0.07;
    let b = r * 0.21;
    pb.move_to(cx, cy - r);
    pb.cubic_to(cx + a, cy - b, cx + b, cy - a, cx + r, cy);
    pb.cubic_to(cx + b, cy + a, cx + a, cy + b, cx, cy + r);
    pb.cubic_to(cx - a, cy + b, cx - b, cy + a, cx - r, cy);
    pb.cubic_to(cx - b, cy - a, cx - a, cy - b, cx, cy - r);
    pb.close();
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "macos")]
    #[test]
    fn dock_artwork_has_one_inset_and_a_clear_silhouette() {
        let icon = super::app_icon();
        assert_eq!((icon.width, icon.height), (512, 512));
        let pixel = |x: usize, y: usize| {
            let i = (y * 512 + x) * 4;
            &icon.rgba[i..i + 4]
        };
        assert_eq!(pixel(0, 0)[3], 0);
        assert_eq!(pixel(256, 256), &[255, 255, 255, 255]);
        let solid = |x| pixel(x, 256)[3] == 255;
        assert_eq!((0..512).find(|&x| solid(x)), Some(51));
        assert_eq!((0..512).rfind(|&x| solid(x)), Some(460));
        assert!(pixel(256, 470)[3] > 0, "shadow below the tile");
    }

    #[test]
    fn the_mark_has_a_white_centre_and_transparent_corners() {
        let (rgba, side) = super::icon_rgba_inset(64, 1.0);
        let at = |x: u32, y: u32| {
            let i = ((y * side + x) * 4) as usize;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        };
        assert_eq!(at(0, 0)[3], 0, "the rounded tile leaves the corner clear");
        assert_eq!(at(32, 32), [255, 255, 255, 255], "the spark fills the centre");
        let edge = at(32, 2);
        assert!(edge[3] == 255 && edge[2] > edge[1], "the tile is the brand gradient");
    }

    #[test]
    fn the_dock_icon_is_eighty_percent_of_the_tile() {
        let (rgba, side) = super::icon_rgba_inset(100, 0.8);
        let at = |x: u32, y: u32| {
            let i = ((y * side + x) * 4) as usize;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        };
        assert_eq!(at(2, 50)[3], 0, "the margin around the smaller tile is clear");
        assert_eq!(at(50, 50), [255, 255, 255, 255], "the spark stays in the centre");
        assert_eq!(at(10, 50)[3], 255, "the tile starts at the 80% inset");
    }
}
