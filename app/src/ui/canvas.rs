//! The picture, its handles, and the tools that draw on it.

use egui::{Color32, Id, Pos2, Rect, Sense, Stroke, Vec2};

use crate::model::*;
use crate::state::{App, Drag};
use crate::ui;

pub struct View {
    pub origin: Pos2,
    pub zoom: f32,
    pub image: Rect,
}

impl View {
    pub fn new(canvas: Rect, w: f32, h: f32, zoom: f32, pan: Vec2) -> Self {
        let size = Vec2::new(w.max(1.0), h.max(1.0)) * zoom;
        let origin = canvas.center() - size * 0.5 + pan;
        Self {
            origin,
            zoom,
            image: Rect::from_min_size(origin, size),
        }
    }

    pub fn to_image(&self, p: Pos2) -> [f32; 2] {
        let d = p - self.origin;
        [d.x / self.zoom, d.y / self.zoom]
    }

    pub fn to_screen(&self, p: [f32; 2]) -> Pos2 {
        self.origin + Vec2::new(p[0], p[1]) * self.zoom
    }

    pub fn rect_screen(&self, r: [f32; 4]) -> Rect {
        Rect::from_min_size(self.to_screen([r[0], r[1]]), Vec2::new(r[2], r[3]) * self.zoom)
    }
}

fn doc_handles(p: &egui::Painter, r: Rect) {
    let s = 6.0;
    let spots = [
        (r.left_top(), -1.0, -1.0),
        (r.center_top(), 0.0, -1.0),
        (r.right_top(), 1.0, -1.0),
        (r.right_center(), 1.0, 0.0),
        (r.right_bottom(), 1.0, 1.0),
        (r.center_bottom(), 0.0, 1.0),
        (r.left_bottom(), -1.0, 1.0),
        (r.left_center(), -1.0, 0.0),
    ];
    let stroke = Stroke::new(1.0, ui::line());
    for (pt, ox, oy) in spots {
        let cx = if ox == 0.0 { pt.x } else { pt.x + ox * s * 0.5 };
        let cy = if oy == 0.0 { pt.y } else { pt.y + oy * s * 0.5 };
        let hr = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(s));
        p.rect_stroke(hr, 0.0, stroke, egui::StrokeKind::Inside);
    }
}

fn clamp_pan(app: &mut App, canvas: Rect) {
    let w = app.image.width() as f32 * app.zoom;
    let h = app.image.height() as f32 * app.zoom;
    let slack = 48.0;
    let max_x = (canvas.width() + w) * 0.5 - slack;
    let max_y = (canvas.height() + h) * 0.5 - slack;
    app.pan.x = app.pan.x.clamp(-max_x.max(0.0), max_x.max(0.0));
    app.pan.y = app.pan.y.clamp(-max_y.max(0.0), max_y.max(0.0));
}

// Only the launch document gets the welcome artwork. Transparent pixels at
// the corners of an imported picture don't imply that the picture is empty.
pub(super) fn is_start(app: &App) -> bool {
    app.image_gen == 1 && app.marks.is_empty() && app.movie.is_none() && app.docs.is_empty()
}

pub fn show(app: &mut App, ui: &mut egui::Ui, canvas: Rect) {
    if app.fit_pending {
        let margin = 12.0;
        let w = app.image.width().max(1) as f32;
        let h = app.image.height().max(1) as f32;
        let avail_w = (canvas.width() - margin * 2.0).max(40.0);
        let avail_h = (canvas.height() - margin * 2.0).max(40.0);
        let fit_w = avail_w / w;
        let fit_h = avail_h / h;
        if h > w * 2.5 && fit_w > fit_h * 1.5 {
            // Very tall scrolling captures: fit to width and start at the top
            // instead of shrinking the whole page into a tiny sliver.
            app.zoom = fit_w.clamp(0.1, 1.0);
            let scaled_h = h * app.zoom;
            app.pan = Vec2::new(0.0, ((scaled_h - canvas.height()) * 0.5 + margin).max(0.0));
        } else {
            // Fit to the canvas, but never enlarge a small capture past 2×.
            app.zoom = fit_w.min(fit_h).clamp(0.1, 2.0);
            app.pan = Vec2::ZERO;
        }
        app.fit_pending = false;
    }
    clamp_pan(app, canvas);
    let painter = ui.painter().with_clip_rect(canvas);
    painter.rect_filled(canvas, 0.0, ui::canvas());
    let view = View::new(
        canvas,
        app.image.width() as f32,
        app.image.height() as f32,
        app.zoom,
        app.pan,
    );
    if is_start(app) && app.tool == Tool::Arrow && app.drag.is_none() && app.preview.is_none()
        && !app.picking && app.pan == Vec2::ZERO && (app.zoom - 0.72).abs() < 0.001
    {
        interact(app, ui, canvas, &view);
        ui::welcome::show(app, ui, &painter, canvas);
        return;
    }
    app.ensure_tex(ui.ctx());
    ui::shadow(&painter, view.image, 0);
    checker(&painter, view.image, view.zoom);
    let visible = canvas.expand(2.0);
    for tile in &app.tex {
        let rect = view.rect_screen([tile.x as f32, tile.y as f32, tile.w as f32, tile.h as f32]);
        if !rect.intersects(visible) {
            continue;
        }
        painter.image(
            tile.handle.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    painter.rect_stroke(
        view.image,
        0.0,
        Stroke::new(1.0, ui::line()),
        egui::StrokeKind::Outside,
    );
    paint_effects(app, &painter, &view, ui.ctx());
    let drawn: Vec<Mark> = app.marks.clone();
    for mark in &drawn {
        if crate::fx::is_effect(&mark.kind) {
            continue;
        }
        // The text field draws the glyphs while editing. The raster would sit
        // under it as a second, different copy.
        let typing = app.editing == Some(mark.id);
        if typing {
            match &mark.kind {
                MarkKind::Text { .. } => continue,
                MarkKind::Callout { .. } => {
                    let mut ghost = mark.clone();
                    if let MarkKind::Callout { text, .. } = &mut ghost.kind {
                        text.clear();
                    }
                    paint_mark(&painter, &view, ui.ctx(), &ghost);
                    continue;
                }
                _ => {}
            }
        }
        paint_mark(&painter, &view, ui.ctx(), mark);
    }
    if let Some(mark) = &app.preview {
        if !crate::fx::is_effect(&mark.kind) {
            paint_mark(&painter, &view, ui.ctx(), mark);
        }
    }
    if let Some(rect) = app.crop_rect {
        let r = view.rect_screen(rect);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, ui::select()), egui::StrokeKind::Outside);
        let guide = Stroke::new(1.0, Color32::from_white_alpha(170));
        for i in 1..3 {
            let x = r.left() + r.width() * i as f32 / 3.0;
            let y = r.top() + r.height() * i as f32 / 3.0;
            painter.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], guide);
            painter.line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], guide);
        }
    }
    for id in &app.selected {
        if let Some(mark) = app.marks.iter().find(|m| m.id == *id) {
            if mark.uses_box_handles() {
                let r = view.rect_screen(mark.edit_rect());
                if matches!(mark.kind, MarkKind::Text { .. }) {
                    dashed_rect(&painter, r, ui::select());
                } else if !matches!(mark.kind, MarkKind::Callout { .. }) && app.region_sel != Some(mark.edit_rect()) {
                    // A balloon shows its own outline. A box here would cross the opening of the tail.
                    painter.rect_stroke(r, 2.0, Stroke::new(1.0, ui::select()), egui::StrokeKind::Outside);
                }
            }
            for p in mark.guide_points() {
                let hr = Rect::from_center_size(view.to_screen(p), Vec2::splat(7.0));
                painter.rect_filled(hr, 1.0, Color32::WHITE);
                painter.rect_stroke(hr, 1.0, Stroke::new(1.0, ui::select()), egui::StrokeKind::Inside);
            }
        }
    }
    if let Some(rect) = app.marquee.or(app.region_sel) {
        marching_rect(&painter, view.rect_screen(rect));
    }
    doc_handles(&painter, view.image);

    interact(app, ui, canvas, &view);
    inline_text(app, ui, &view, canvas);
    if app.tool == Tool::Eraser {
        paint_eraser_cursor(ui, canvas);
    }
    if app.tool == Tool::Fill && app.screenshot.is_none() {
        let bar = Rect::from_min_size(canvas.min + Vec2::new(16.0, canvas.height() - 36.0), Vec2::new(240.0, 22.0));
        ui.put(bar, egui::Slider::new(&mut app.fill_tolerance, 0..=80).text("Tolerance"));
    }
    if app.docs.len() > 1 && app.screenshot.is_none() {
        let names: Vec<String> = app.docs.iter().map(|d| d.name.clone()).collect();
        let mut switch = None;
        for (i, name) in names.iter().enumerate() {
            let tab = Rect::from_min_size(canvas.min + Vec2::new(8.0 + i as f32 * 148.0, 8.0), Vec2::new(140.0, 22.0));
            let on = i == app.doc_index;
            painter.rect_filled(tab, 6.0, if on { ui::tint() } else { ui::chrome() });
            painter.with_clip_rect(tab).text(tab.left_center() + Vec2::new(8.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(11.0), if on { ui::select() } else { ui::text() });
            if ui.interact(tab, Id::unique(("doctab", i)), Sense::click()).clicked() {
                switch = Some(i);
            }
        }
        if let Some(i) = switch {
            app.switch_doc(i);
        }
    }

}

fn paint_effects(app: &mut App, painter: &egui::Painter, view: &View, ctx: &egui::Context) {
    let mut jobs: Vec<Mark> = app.marks.iter().filter(|m| crate::fx::is_effect(&m.kind)).cloned().collect();
    jobs.extend(app.preview.iter().filter(|m| crate::fx::is_effect(&m.kind)).cloned());
    for mark in jobs {
        let id = mark.id;
        // fx::signature, fx::patch
        let sig = crate::fx::signature(&mark) ^ app.image_gen.rotate_left(8);
        let stale = app.effect_cache.get(&id).map(|(s, _)| *s != sig).unwrap_or(true);
        if stale {
            if let Some((patch, _)) = crate::fx::patch(&app.image, &mark) {
                let raw_max = ctx.input(|i| i.max_texture_side) as u32;
                let max_side = if raw_max == 0 { 2048 } else { raw_max };
                let image = crate::state::downsample_color(&patch, max_side);
                // 马赛克要保住方块边缘。线性过滤会把格子抹开，看起来就像模糊。
                let filter = if matches!(mark.kind, MarkKind::Blur { pixelate: true, .. }) {
                    egui::TextureOptions::NEAREST
                } else {
                    egui::TextureOptions::LINEAR
                };
                let tex = ctx.load_texture(format!("fx-{id}"), image, filter);
                app.effect_cache.insert(id, (sig, tex));
            }
        }
        if let Some((_, tex)) = app.effect_cache.get(&id) {
            let rect = crate::fx::bounds(&app.image, &mark.kind);
            painter.image(tex.id(), view.rect_screen(rect), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
    }
}

/// 从尖端往回取一段，当作箭头方向。最后一段在弯曲后太短，不能用。
fn arrow_tangent(pts: &[Pos2]) -> Option<Vec2> {
    let tip = *pts.last()?;
    let mut fallback = None;
    for p in pts.iter().rev().skip(1) {
        let dir = tip - *p;
        if dir.length_sq() < 0.25 {
            continue;
        }
        fallback = Some(dir);
        if dir.length_sq() >= 36.0 {
            return Some(dir);
        }
    }
    fallback
}

fn paint_arrow_head(painter: &egui::Painter, tip: Pos2, dir: Vec2, stroke: Stroke, size: f32) {
    let len = dir.length();
    if len < 0.5 {
        return;
    }
    let u = dir / len;
    let head_len = (stroke.width * (0.7 + size * 0.85)).max(8.0);
    let half = head_len * 0.42;
    let base = tip - u * head_len;
    let side = Vec2::new(-u.y, u.x) * half;
    painter.line_segment([tip, base + side], stroke);
    painter.line_segment([tip, base - side], stroke);
}

fn arrow_screen(view: &View, a: [f32; 2], b: [f32; 2], bend: Option<[f32; 2]>, curved: bool) -> Vec<Pos2> {
    if let Some(c) = bend {
        (0..=16)
            .map(|i| {
                let t = i as f32 / 16.0;
                let u = 1.0 - t;
                let x = u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0];
                let y = u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1];
                view.to_screen([x, y])
            })
            .collect()
    } else if curved {
        let c = crate::paint::arrow_control_point((a[0], a[1]), (b[0], b[1]), crate::paint::ARROW_CONTROL_X);
        arrow_screen(view, a, b, Some([c.0, c.1]), false)
    } else {
        vec![view.to_screen(a), view.to_screen(b)]
    }
}

fn paint_raster(painter: &egui::Painter, view: &View, ctx: &egui::Context, key: &str, origin: [f32; 2], image: &image::RgbaImage) {
    if image.width() == 0 || image.height() == 0 {
        return;
    }
    let raw_max = ctx.input(|i| i.max_texture_side) as u32;
    let max_side = if raw_max == 0 { 2048 } else { raw_max };
    let color = crate::state::downsample_color(image, max_side);
    let tex = ctx.load_texture(key, color, egui::TextureOptions::LINEAR);
    let rect = Rect::from_min_size(
        view.to_screen(origin),
        Vec2::new(image.width() as f32, image.height() as f32) * view.zoom,
    );
    painter.image(
        tex.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// The transparency squares, as one repeated 2×2 texture. One rectangle per square was
/// hundreds of thousands of shapes a frame on a tall capture.
fn checker(painter: &egui::Painter, rect: Rect, zoom: f32) {
    let cell = (10.0 * zoom).max(2.0);
    let ctx = painter.ctx();
    let key = Id::unique(("snapo-checker", ui::lit()));
    let tex = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        let (a, b) = (ui::check_a(), ui::check_b());
        let tile = egui::ColorImage::new([2, 2], vec![b, a, a, b]);
        let tex = ctx.load_texture("snapo-checker", tile, egui::TextureOptions::NEAREST_REPEAT);
        ctx.data_mut(|d| d.insert_temp(key, tex.clone()));
        tex
    });
    let uv = Rect::from_min_size(Pos2::ZERO, rect.size() / (cell * 2.0));
    painter.image(tex.id(), rect, uv, Color32::WHITE);
}

include!("canvas/interact.rs");
include!("canvas/gesture.rs");

fn paint_eraser_cursor(ui: &egui::Ui, canvas: Rect) {
    if ui.input(|i| i.key_down(egui::Key::Space)) {
        return;
    }
    let Some(pos) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    if !canvas.contains(pos) {
        return;
    }
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("eraser-cursor")));
    let size = 22.0;
    // 热点落在橡皮下沿，看起来像在擦指针所指的位置。
    let center = pos + Vec2::new(7.0, -8.0);
    let glyph = crate::ui::icons::Icon::Eraser.glyph().to_string();
    let font = egui::FontId::new(size, egui::FontFamily::Name("lucide".into()));
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)] {
        painter.text(center + Vec2::new(dx, dy), egui::Align2::CENTER_CENTER, glyph.clone(), font.clone(), Color32::WHITE);
    }
    painter.text(center, egui::Align2::CENTER_CENTER, glyph, font, Color32::from_rgb(36, 38, 42));
}

fn paint_mark(painter: &egui::Painter, view: &View, ctx: &egui::Context, mark: &Mark) {
    let ink = crate::paint::with_alpha(mark.style.rgba, mark.style.opacity);
    let color = Color32::from_rgba_unmultiplied(ink[0], ink[1], ink[2], ink[3]);
    let stroke = Stroke::new((mark.style.width * view.zoom).max(1.0), color);
    match &mark.kind {
        MarkKind::Arrow { a, b, bend } => {
            let pts = arrow_screen(view, *a, *b, *bend, mark.style.curved);
            for pair in pts.windows(2) {
                painter.line_segment([pair[0], pair[1]], stroke);
            }
            // 箭头大小跟线宽走。弯曲后最后一段很短，按那段长度算会把箭头缩没。
            if let Some(dir) = arrow_tangent(&pts) {
                let tip = pts[pts.len() - 1];
                paint_arrow_head(painter, tip, dir, stroke, mark.style.end_size);
            }
        }
        MarkKind::Text { rect, text } => {
            let mut style = mark.style.clone();
            style.align = 0;
            let laid = crate::text_draw::layout(text, &style, rect[2].max(8.0), ink);
            let (x, y) = crate::text_draw::placed_origin(*rect, &laid.image);
            paint_raster(painter, view, ctx, &format!("glyph-{}", mark.id), [x, y], &laid.image);
        }
        MarkKind::Highlight { rect } => {
            let mut fill = color;
            fill = Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), 90);
            painter.rect_filled(view.rect_screen(*rect), 1.0, fill);
        }
        MarkKind::Blur { rect, .. }
        | MarkKind::Spotlight { rect }
        | MarkKind::Magnify { rect, .. } => {
            painter.rect_stroke(view.rect_screen(*rect), 2.0, stroke, egui::StrokeKind::Middle);
        }
        MarkKind::Stamp { kind, rect } => ui::assets::stamp(painter, view.rect_screen(*rect), *kind, ink),
        MarkKind::Callout { .. } => {
            let (origin, image) = crate::balloon::raster(mark);
            paint_raster(painter, view, ctx, &format!("balloon-{}", mark.id), origin, &image);
        }
        MarkKind::Shape { kind, a, b, .. } => paint_shape(painter, view, mark, *kind, *a, *b, stroke),
        MarkKind::Step { .. } => {
            // render::step::raster
            let (origin, image) = crate::render::step::raster(mark);
            paint_raster(painter, view, ctx, &format!("step-{}", mark.id), origin, &image);
        }
        MarkKind::Pen { pts } => {
            for pair in pts.windows(2) {
                painter.line_segment([view.to_screen(pair[0]), view.to_screen(pair[1])], stroke);
            }
        }
        MarkKind::Image { rect, png } => {
            paint_image_mark(painter, view, ctx, mark.id, *rect, png, mark.style.opacity);
        }
    }
}

fn paint_image_mark(
    painter: &egui::Painter,
    view: &View,
    ctx: &egui::Context,
    id: u64,
    rect: [f32; 4],
    png: &[u8],
    opacity: f32,
) {
    let sig = png_sig(png);
    let key = Id::unique(("pic-mark", id, sig));
    let tex = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        let Some(image) = crate::render::decode_png(png) else {
            return ctx.load_texture(format!("pic-empty-{id}"), egui::ColorImage::filled([1, 1], Color32::TRANSPARENT), egui::TextureOptions::LINEAR);
        };
        let raw_max = ctx.input(|i| i.max_texture_side) as u32;
        let max_side = if raw_max == 0 { 2048 } else { raw_max };
        let color = crate::state::downsample_color(&image, max_side);
        let handle = ctx.load_texture(format!("pic-{id}-{sig}"), color, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(key, handle.clone()));
        handle
    });
    let alpha = ((opacity.clamp(0.0, 100.0) / 100.0) * 255.0).round() as u8;
    painter.image(
        tex.id(),
        view.rect_screen(rect),
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
    );
}

fn png_sig(png: &[u8]) -> u64 {
    let mut h = png.len() as u64;
    if let Some(&b) = png.first() {
        h = h.wrapping_mul(16777619) ^ u64::from(b);
    }
    if let Some(&b) = png.last() {
        h = h.wrapping_mul(16777619) ^ u64::from(b);
    }
    h
}

/// A hollow dashed rectangle. The same outline is used while typing and after,
/// so the text box does not change shape when editing ends.
fn paint_shape(
    painter: &egui::Painter,
    view: &View,
    mark: &Mark,
    kind: ShapeKind,
    a: [f32; 2],
    b: [f32; 2],
    stroke: Stroke,
) {
    let fill = if mark.style.fill[3] > 0 {
        let ink = crate::paint::with_alpha(mark.style.fill, mark.style.opacity);
        Some(Color32::from_rgba_unmultiplied(ink[0], ink[1], ink[2], ink[3]))
    } else {
        None
    };
    match kind {
        ShapeKind::Line => {
            painter.line_segment([view.to_screen(a), view.to_screen(b)], stroke);
        }
        ShapeKind::Ellipse => {
            let r = view.rect_screen(norm_rect(a, b));
            let radius = Vec2::new(r.width() * 0.5, r.height() * 0.5);
            if let Some(fill) = fill {
                painter.add(egui::Shape::ellipse_filled(r.center(), radius, fill));
            }
            painter.add(egui::Shape::ellipse_stroke(r.center(), radius, stroke));
        }
        ShapeKind::Rect | ShapeKind::RoundRect => {
            let rect = norm_rect(a, b);
            let r = view.rect_screen(rect);
            let radius = if kind == ShapeKind::RoundRect {
                (crate::paint::corner_inset(rect[2], rect[3], mark.style.corner) * view.zoom)
                    .min(r.width() * 0.5)
                    .min(r.height() * 0.5)
            } else {
                0.0
            };
            if let Some(fill) = fill {
                painter.rect_filled(r, radius, fill);
            }
            painter.rect_stroke(r, radius, stroke, egui::StrokeKind::Middle);
        }
    }
}

/// 选区的流动虚线框。白底配深色虚线，深浅背景上都看得见；只画可见的那一段。
fn marching_rect(painter: &egui::Painter, rect: Rect) {
    let ctx = painter.ctx();
    let clip = painter.clip_rect().expand(2.0);
    if !rect.expand(2.0).intersects(clip) {
        return;
    }
    painter.rect_stroke(rect, 0.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Middle);
    let dash = 5.0;
    let period = dash * 2.0;
    let phase = ((ctx.input(|i| i.time) * 20.0) % period as f64) as f32;
    let ink = Stroke::new(1.5, Color32::from_rgb(20, 20, 20));
    let corners = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    let mut walked = 0.0;
    for i in 0..4 {
        let a = corners[i];
        let delta = corners[(i + 1) % 4] - a;
        let len = delta.length();
        if len <= 0.0 {
            continue;
        }
        let dir = delta / len;
        // 每条边都是水平或竖直的，按裁剪范围截出要画的区间。
        let (start, lo, hi, across, across_lo, across_hi) = if dir.x.abs() > 0.5 {
            (a.x, clip.left(), clip.right(), a.y, clip.top(), clip.bottom())
        } else {
            (a.y, clip.top(), clip.bottom(), a.x, clip.left(), clip.right())
        };
        if across >= across_lo && across <= across_hi {
            let sign = dir.x + dir.y;
            let (p, q) = ((lo - start) * sign, (hi - start) * sign);
            let from = p.min(q).max(0.0);
            let to = p.max(q).min(len);
            let mut at = from - (walked + from - phase).rem_euclid(period);
            while at < to {
                let s = at.max(from);
                let e = (at + dash).min(to);
                if e > s {
                    painter.line_segment([a + dir * s, a + dir * e], ink);
                }
                at += period;
            }
        }
        walked += len;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
}

fn dashed_rect(painter: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.0, color);
    let dash = 5.0;
    let gap = 3.0;
    let corners = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        let delta = b - a;
        let len = delta.length();
        if len < 1.0 {
            continue;
        }
        let step = delta / len;
        let mut dist = 0.0;
        while dist < len {
            let end = (dist + dash).min(len);
            painter.line_segment([a + step * dist, a + step * end], stroke);
            dist += dash + gap;
        }
    }
}

/// How far to move a line-box-centered field so the glyph ink is centered instead.
fn editor_ink_shift(ui: &egui::Ui, text: &str, font: egui::FontId, color: Color32, wrap: f32, halign: egui::Align) -> f32 {
    if text.chars().all(char::is_whitespace) {
        return 0.0;
    }
    let galley = editor_galley(ui, text, font, color, wrap, halign);
    let mesh = galley.mesh_bounds;
    if mesh.height() <= 0.0 {
        return 0.0;
    }
    galley.rect.center().y - mesh.center().y
}

fn editor_galley(ui: &egui::Ui, text: &str, font: egui::FontId, color: Color32, wrap: f32, halign: egui::Align) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, wrap.max(8.0));
    job.halign = halign;
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    // The font cache owns this galley. Clone before editing so the next frame
    // does not apply the baseline nudge a second time.
    let mut galley = (*galley).clone();
    raise_latin_to_cjk_baseline(&mut galley);
    std::sync::Arc::new(galley)
}

/// egui draws a fallback CJK face above the Latin baseline. Lift Latin so the
/// two scripts share the line the committed raster already uses.
fn raise_latin_to_cjk_baseline(galley: &mut egui::Galley) {
    for placed in &mut galley.rows {
        let row = std::sync::Arc::make_mut(&mut placed.row);
        let cjk_y = row.glyphs.iter().find(|g| is_cjk_face(g.font_face_height, g.font_height)).map(|g| g.pos.y);
        let latin_y = row
            .glyphs
            .iter()
            .find(|g| !is_cjk_face(g.font_face_height, g.font_height) && !g.chr.is_whitespace())
            .map(|g| g.pos.y);
        let Some(delta) = cjk_y.zip(latin_y).map(|(cjk, latin)| latin - cjk) else {
            continue;
        };
        if delta.abs() < 0.5 {
            continue;
        }
        for glyph in &mut row.glyphs {
            if is_cjk_face(glyph.font_face_height, glyph.font_height) {
                continue;
            }
            glyph.pos.y -= delta;
            if glyph.uv_rect.is_nothing() {
                continue;
            }
            let start = glyph.first_vertex as usize;
            let verts = &mut row.visuals.mesh.vertices;
            let end = (start + 4).min(verts.len());
            if start < end {
                for vert in &mut verts[start..end] {
                    vert.pos.y -= delta;
                }
            }
        }
        row.visuals.mesh_bounds = row.visuals.mesh.calc_bounds();
    }
    let mut bounds = egui::Rect::NOTHING;
    for placed in &galley.rows {
        bounds |= placed.visuals.mesh_bounds.translate(placed.pos.to_vec2());
    }
    galley.mesh_bounds = bounds;
}

fn is_cjk_face(face_height: f32, font_height: f32) -> bool {
    face_height > font_height + 0.5
}

fn inline_text(app: &mut App, ui: &mut egui::Ui, view: &View, canvas: Rect) {
    let Some(id) = app.editing else {
        return;
    };
    let Some((rect, ink, mark_size, family, callout)) = app.marks.iter().find(|m| m.id == id).and_then(|m| {
        let ink_of = |rgba: [u8; 4]| crate::paint::with_alpha(rgba, m.style.opacity);
        match &m.kind {
            MarkKind::Text { rect, .. } => Some((*rect, ink_of(m.style.rgba), m.style.font_size, m.style.font_family, false)),
            MarkKind::Callout { rect, .. } => Some((*rect, ink_of(m.style.text_rgba), m.style.font_size, m.style.font_family, true)),
            _ => None,
        }
    }) else {
        return;
    };
    let screen = view.rect_screen(rect);
    let mut text = app.edit_text.clone();
    let color = Color32::from_rgba_unmultiplied(ink[0], ink[1], ink[2], ink[3]);
    let face = if family == 1 {
        egui::FontFamily::Monospace
    } else {
        egui::FontFamily::Proportional
    };
    let font_id = egui::FontId::new((mark_size * view.zoom).max(1.0), face);
    // The field centers its line box. CJK ink sits above that box, so drop the
    // field until the glyphs land on the frame's midline. Callouts stay centered
    // across the balloon; text boxes stay flush left.
    let halign = if callout { egui::Align::Center } else { egui::Align::LEFT };
    let shift_y = editor_ink_shift(ui, &text, font_id.clone(), color, screen.width(), halign);
    egui::Area::new(Id::unique(("inline-text", id)))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min + Vec2::new(0.0, shift_y))
        .constrain(false)
        .show(ui.ctx(), |ui| {
            ui.set_clip_rect(canvas);
            let placed = if callout { egui::Align2::CENTER_CENTER } else { egui::Align2::LEFT_CENTER };
            let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                editor_galley(ui, buf.as_str(), font_id.clone(), color, wrap, halign)
            };
            let resp = ui.add(
                egui::TextEdit::multiline(&mut text)
                    .id(Id::unique(("inline-edit", id)))
                    .frame(egui::Frame::NONE)
                    .desired_width(screen.width().max(8.0))
                    .desired_rows(1)
                    .min_size(Vec2::new(screen.width().max(8.0), screen.height().max(8.0)))
                    .align(placed)
                    .layouter(&mut layouter),
            );
            // Requesting focus every frame cancels an IME composition, so Chinese never arrives.
            if !resp.has_focus() {
                resp.request_focus();
            }
        });
    if text != app.edit_text {
        app.edit_text = text.clone();
        if let Some(mark) = app.marks.iter_mut().find(|m| m.id == id) {
            match &mut mark.kind {
                MarkKind::Text { text: slot, .. } | MarkKind::Callout { text: slot, .. } => *slot = text,
                _ => {}
            }
            crate::text_draw::grow_box(mark);
        }
        app.bump();
    }
}

pub fn commit_crop_like(app: &mut App) {
    if !matches!(app.tool, Tool::Crop | Tool::CutOut) {
        return;
    }
    let Some(rect) = app.crop_rect.take().or_else(|| {
        let id = app.selected.last().copied()?;
        app.marks.iter().find(|m| m.id == id).and_then(|m| match &m.kind {
            MarkKind::Highlight { rect } => Some(*rect),
            _ => None,
        })
    }) else {
        return;
    };
    app.push_undo();
    if app.tool == Tool::Crop {
        let next = crate::tools::crop(&app.image, rect);
        app.image = std::sync::Arc::new(next);
        app.note_image();
        let dx = -rect[0];
        let dy = -rect[1];
        for mark in &mut app.marks {
            mark.translate(dx, dy);
        }
    } else {
        let img = std::sync::Arc::make_mut(&mut app.image);
        crate::tools::clear_rect(img, rect);
        app.note_image();
    }
    app.selected.clear();
    app.bump();
    app.toast(if app.tool == Tool::Crop {
        "Cropped the picture."
    } else {
        "Cut that region out."
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn latin_shares_the_cjk_baseline_while_editing() {
        let ctx = egui::Context::default();
        crate::ui::icons::install(&ctx);
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0)));
        let mut output = ctx.run_ui(input, |ui| {
            let galley = super::editor_galley(
                ui,
                "我是ad",
                egui::FontId::proportional(24.0),
                egui::Color32::WHITE,
                200.0,
                egui::Align::LEFT,
            );
            let row = &galley.rows[0];
            let baseline = |ch: char| row.glyphs.iter().find(|g| g.chr == ch).expect("glyph").pos.y;
            let zh = baseline('我');
            let en = baseline('a');
            assert!((zh - en).abs() < 0.6, "我 baseline {zh}, a baseline {en}");
        });
        output.textures_delta.clear();
    }
}
