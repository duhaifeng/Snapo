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
        let w = app.image.width() as f32;
        let h = app.image.height() as f32;
        let avail_w = (canvas.width() - margin * 2.0).max(40.0);
        let avail_h = (canvas.height() - margin * 2.0).max(40.0);
        app.zoom = (avail_w / w).min(avail_h / h).clamp(0.1, 8.0);
        app.pan = Vec2::ZERO;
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
    if let Some(tex) = &app.tex {
        painter.image(
            tex.id(),
            view.image,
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
        if app.editing == Some(mark.id) {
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
                if matches!(mark.kind, MarkKind::Text { .. } | MarkKind::Callout { .. }) {
                    dashed_rect(&painter, r, ui::select());
                } else {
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
    if let Some(rect) = app.marquee {
        painter.rect_stroke(
            view.rect_screen(rect),
            0.0,
            Stroke::new(1.0, ui::select()),
            egui::StrokeKind::Outside,
        );
    }
    doc_handles(&painter, view.image);

    interact(app, ui, canvas, &view);
    inline_text(app, ui, &view, canvas);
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
    let mut jobs: Vec<(u64, MarkKind, [u8; 4])> = app
        .marks
        .iter()
        .filter(|m| crate::fx::is_effect(&m.kind))
        .map(|m| (m.id, m.kind.clone(), m.style.rgba))
        .collect();
    if let Some(mark) = &app.preview {
        if crate::fx::is_effect(&mark.kind) {
            jobs.push((mark.id, mark.kind.clone(), mark.style.rgba));
        }
    }
    for (id, kind, color) in jobs {
        let sig = crate::fx::signature(&kind) ^ app.image_gen.rotate_left(8) ^ ((color[0] as u64) << 40);
        let stale = app.effect_cache.get(&id).map(|(s, _)| *s != sig).unwrap_or(true);
        if stale {
            if let Some((patch, _)) = crate::fx::patch(&app.image, &kind, color) {
                let size = [patch.width() as usize, patch.height() as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, patch.as_raw());
                let tex = ctx.load_texture(format!("fx-{id}"), image, egui::TextureOptions::LINEAR);
                app.effect_cache.insert(id, (sig, tex));
            }
        }
        if let Some((_, tex)) = app.effect_cache.get(&id) {
            let rect = crate::fx::bounds(&app.image, &kind);
            painter.image(tex.id(), view.rect_screen(rect), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
    }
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
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    );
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

fn checker(painter: &egui::Painter, rect: Rect, zoom: f32) {
    let cell = (10.0 * zoom).max(2.0);
    let mut y = rect.min.y;
    let mut row = 0;
    while y < rect.max.y {
        let mut x = rect.min.x;
        let mut col = 0;
        let y2 = (y + cell).min(rect.max.y);
        while x < rect.max.x {
            let x2 = (x + cell).min(rect.max.x);
            let color = if (row + col) % 2 == 0 { ui::check_b() } else { ui::check_a() };
            painter.rect_filled(Rect::from_min_max(Pos2::new(x, y), Pos2::new(x2, y2)), 0.0, color);
            x += cell;
            col += 1;
        }
        y += cell;
        row += 1;
    }
}

include!("canvas/interact.rs");
include!("canvas/gesture.rs");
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
            if let (Some(prev), Some(end)) = (pts.iter().rev().nth(1), pts.last()) {
                painter.arrow(*prev, *end - *prev, stroke);
            }
        }
        MarkKind::Text { rect, text } => {
            let laid = crate::text_draw::layout(text, &mark.style, rect[2].max(8.0), ink);
            paint_raster(painter, view, ctx, &format!("glyph-{}", mark.id), [rect[0], rect[1]], &laid.image);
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
        MarkKind::Shape { a, b, .. } => {
            let r = view.rect_screen(norm_rect(*a, *b));
            if mark.style.fill[3] > 0 {
                let fill = crate::paint::with_alpha(mark.style.fill, mark.style.opacity);
                painter.rect_filled(r, 2.0, Color32::from_rgba_unmultiplied(fill[0], fill[1], fill[2], fill[3]));
            }
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Middle);
        }
        MarkKind::Step { center, n, radius } => {
            painter.circle_filled(view.to_screen(*center), radius * view.zoom, color);
            painter.text(
                view.to_screen(*center),
                egui::Align2::CENTER_CENTER,
                n.to_string(),
                egui::FontId::proportional(12.0),
                Color32::WHITE,
            );
        }
        MarkKind::Pen { pts } => {
            for pair in pts.windows(2) {
                painter.line_segment([view.to_screen(pair[0]), view.to_screen(pair[1])], stroke);
            }
        }
    }
}

/// A hollow dashed rectangle. The same outline is used while typing and after,
/// so the text box does not change shape when editing ends.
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

fn inline_text(app: &mut App, ui: &mut egui::Ui, view: &View, canvas: Rect) {
    let Some(id) = app.editing else {
        return;
    };
    let Some((rect, ink, mark_size)) = app.marks.iter().find(|m| m.id == id).and_then(|m| match &m.kind {
        MarkKind::Text { rect, .. } | MarkKind::Callout { rect, .. } => {
            let ink = crate::paint::with_alpha(m.style.rgba, m.style.opacity);
            Some((*rect, ink, m.style.font_size))
        }
        _ => None,
    }) else {
        return;
    };
    let screen = view.rect_screen(rect);
    let mut text = app.edit_text.clone();
    let color = Color32::from_rgba_unmultiplied(ink[0], ink[1], ink[2], ink[3]);
    let font_id = egui::FontId::proportional((mark_size * view.zoom).max(1.0));
    egui::Area::new(Id::unique(("inline-text", id)))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            ui.set_clip_rect(canvas);
            let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                let job = egui::text::LayoutJob::simple(buf.as_str().to_owned(), font_id.clone(), color, wrap);
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let resp = ui.add(
                egui::TextEdit::multiline(&mut text)
                    .id(Id::unique(("inline-edit", id)))
                    .frame(egui::Frame::NONE)
                    .desired_width(screen.width().max(8.0))
                    .min_size(Vec2::new(screen.width().max(8.0), screen.height().max(8.0)))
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
