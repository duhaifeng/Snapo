//! The Snapo mark: a viewfinder with a camera inside, on a violet-to-cyan
//! tile. The compact UI mark matches `assets/snapo.svg` on Linux.
//! macOS uses the shaded, inset artwork from `dock.swift`.

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, Pixmap, Point, SpreadMode,
    Stroke, Transform,
};

pub const NAME: &str = "Snapo";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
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
    draw_mark(&mut pixmap, &white, 64.0, 0.0, t);
    pixmap
}

/// Straight RGBA of the menu-bar glyph. No colour tile: macOS treats the
/// black ink as a template and tints it for the light or dark menu bar.
/// Ubuntu draws the same shape in white, which reads on a dark top panel.
pub fn tray_icon_rgba(px: u32) -> (Vec<u8>, u32) {
    let ink = if cfg!(target_os = "macos") { [0, 0, 0] } else { [255, 255, 255] };
    straight(&menu_glyph(px.max(16), ink))
}

fn menu_glyph(px: u32, ink: [u8; 3]) -> Pixmap {
    let mut pixmap = Pixmap::new(px, px).expect("a non-empty icon");
    // The viewfinder sits inside the 1024 mark. Scale it up so an 18-point
    // status icon has the same weight as the other menu-bar symbols.
    let span = 648.0;
    let fit = 0.88 * UNIT / span;
    let c = UNIT * 0.5;
    let s = px as f32 / UNIT;
    let t = Transform::identity()
        .pre_scale(s, s)
        .pre_translate(c, c)
        .pre_scale(fit, fit)
        .pre_translate(-c, -c);
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color_rgba8(ink[0], ink[1], ink[2], 255);
    // A real arc, not a round line-join. The join is only half a stroke wide,
    // so at 18 points the corner still reads as a right angle.
    draw_mark(&mut pixmap, &paint, 80.0, 154.0, t);
    pixmap
}

fn draw_mark(pixmap: &mut Pixmap, paint: &Paint, stroke_width: f32, corner_radius: f32, t: Transform) {
    let mut corners = PathBuilder::new();
    for (a, b, c) in [
        ((232.0, 400.0), (232.0, 232.0), (400.0, 232.0)),
        ((624.0, 232.0), (792.0, 232.0), (792.0, 400.0)),
        ((792.0, 624.0), (792.0, 792.0), (624.0, 792.0)),
        ((400.0, 792.0), (232.0, 792.0), (232.0, 624.0)),
    ] {
        rounded_corner(&mut corners, a, b, c, corner_radius);
    }
    let corners = corners.finish().expect("corner path");
    let stroke = Stroke { width: stroke_width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    pixmap.stroke_path(&corners, paint, &stroke, t, None);

    // Body and hump wind clockwise, the lens ring counter-clockwise, so the
    // lens is a hole and the inner dot is filled again.
    let mut camera = PathBuilder::new();
    rounded_rect(&mut camera, 342.0, 440.0, 682.0, 620.0, 40.0);
    rounded_rect(&mut camera, 426.0, 396.0, 598.0, 470.0, 24.0);
    circle(&mut camera, 512.0, 530.0, 62.0, false);
    circle(&mut camera, 512.0, 530.0, 34.0, true);
    let camera = camera.finish().expect("camera path");
    pixmap.fill_path(&camera, paint, FillRule::Winding, t, None);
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
    let id = egui::Id::unique(("snapo-mark", px));
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return tex;
    }
    let pixmap = render(px);
    let image = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data());
    let tex = ctx.load_texture(format!("snapo-mark-{px}"), image, egui::TextureOptions::LINEAR);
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
    rounded_rect(pb, x, y, x + size, y + size, r);
}

/// A rounded rectangle, clockwise on screen.
fn rounded_rect(pb: &mut PathBuilder, l: f32, t: f32, rt: f32, b: f32, r: f32) {
    let k = 0.552_284_8 * r;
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

/// One viewfinder bracket. `b` is the outer corner, `a` and `c` the arm ends.
/// `radius` 0 keeps the right angle used by the dock mark.
fn rounded_corner(pb: &mut PathBuilder, a: (f32, f32), b: (f32, f32), c: (f32, f32), radius: f32) {
    let (abx, aby) = (a.0 - b.0, a.1 - b.1);
    let (cbx, cby) = (c.0 - b.0, c.1 - b.1);
    let ab_len = (abx * abx + aby * aby).sqrt();
    let cb_len = (cbx * cbx + cby * cby).sqrt();
    let radius = radius.min(ab_len * 0.92).min(cb_len * 0.92);
    if radius < 1.0 {
        pb.move_to(a.0, a.1);
        pb.line_to(b.0, b.1);
        pb.line_to(c.0, c.1);
        return;
    }
    let (ux, uy) = (abx / ab_len, aby / ab_len);
    let (vx, vy) = (cbx / cb_len, cby / cb_len);
    let p1 = (b.0 + ux * radius, b.1 + uy * radius);
    let p2 = (b.0 + vx * radius, b.1 + vy * radius);
    let k = 0.552_284_8 * radius;
    pb.move_to(a.0, a.1);
    pb.line_to(p1.0, p1.1);
    pb.cubic_to(p1.0 - ux * k, p1.1 - uy * k, p2.0 - vx * k, p2.1 - vy * k, p2.0, p2.1);
    pb.line_to(c.0, c.1);
}

/// A circle as four cubics. `clockwise` is as seen on screen (y down).
fn circle(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32, clockwise: bool) {
    let k = 0.552_284_8 * r;
    pb.move_to(cx + r, cy);
    if clockwise {
        pb.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
        pb.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
        pb.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
        pb.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
    } else {
        pb.cubic_to(cx + r, cy - k, cx + k, cy - r, cx, cy - r);
        pb.cubic_to(cx - k, cy - r, cx - r, cy - k, cx - r, cy);
        pb.cubic_to(cx - r, cy + k, cx - k, cy + r, cx, cy + r);
        pb.cubic_to(cx + k, cy + r, cx + r, cy + k, cx + r, cy);
    }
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
    fn the_tray_icon_is_a_flat_menu_bar_glyph() {
        let (rgba, side) = super::tray_icon_rgba(32);
        assert_eq!(rgba.len(), (side * side * 4) as usize);
        assert_eq!(rgba[3], 0, "the menu-bar glyph keeps a clear margin");
        let mid = ((16 * side + 16) * 4) as usize;
        let ink = if cfg!(target_os = "macos") { [0, 0, 0, 255] } else { [255, 255, 255, 255] };
        assert_eq!(&rgba[mid..mid + 4], &ink, "the lens dot is flat ink, not the dock gradient");
        let top = ((2 * side + side / 2) * 4) as usize;
        assert_eq!(rgba[top + 3], 0, "there is no colour tile behind the glyph");
        for px in rgba.chunks(4) {
            assert_eq!(px[0], px[1], "a menu-bar icon is monochrome");
            assert_eq!(px[1], px[2], "a menu-bar icon is monochrome");
        }
        let alpha = |x: u32, y: u32| rgba[((y * side + x) * 4 + 3) as usize];
        assert_eq!(alpha(3, 3), 0, "the right-angle vertex is cut off by the arc");
        assert!(alpha(6, 6) > 200, "the corner arc is filled");
    }

    #[test]
    fn the_mark_has_a_white_centre_and_transparent_corners() {
        let (rgba, side) = super::icon_rgba_inset(64, 1.0);
        let at = |x: u32, y: u32| {
            let i = ((y * side + x) * 4) as usize;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        };
        assert_eq!(at(0, 0)[3], 0, "the rounded tile leaves the corner clear");
        assert_eq!(at(32, 32), [255, 255, 255, 255], "the lens dot fills the centre");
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
        assert_eq!(at(50, 50), [255, 255, 255, 255], "the lens dot stays in the centre");
        assert_eq!(at(10, 50)[3], 255, "the tile starts at the 80% inset");
    }
}
