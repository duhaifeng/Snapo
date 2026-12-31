const SWATCHES: [[u8; 4]; 8] = [
    [231, 16, 16, 255], [255, 125, 64, 255], [255, 192, 54, 255], [40, 193, 136, 255],
    [42, 179, 222, 255], [66, 126, 255, 255], [154, 100, 242, 255], [238, 92, 154, 255],
];

fn draw_panel(app: &mut App, ui: &mut egui::Ui, panel: Rect) {
    let p = ui.painter();
    let pane = panel.shrink2(vec2(7.0, 2.0));
    glass::panel(p, pane, 20.0);
    let inset = panel.shrink2(Vec2::new(22.0, 0.0));
    let left = inset.left();
    let right = inset.right();
    // Tighten the gaps on small displays without shrinking the hit targets.
    let scale = (panel.height() / 448.0).clamp(0.8, 1.1);
    let y = |offset| panel.top() + offset * scale;
    let row = |offset, h| Rect::from_center_size(Pos2::new(panel.center().x, y(offset)), Vec2::new(inset.width(), h));
    let title = row(26.0, 22.0);
    ax_label(&ui.interact(title, Id::unique("Tool Properties"), Sense::hover()), "Tool Properties");
    icons::paint(p, Rect::from_center_size(title.left_center() + Vec2::new(9.0, 0.0), Vec2::splat(16.0)), Icon::Sliders, ui::select());
    p.text(title.left_center() + Vec2::new(26.0, 0.0), Align2::LEFT_CENTER, "Tool Properties", ui::strong(14.0), ui::text_strong());
    p.text(Pos2::new(right, y(26.0)), Align2::RIGHT_CENTER, app.tool.label(), FontId::proportional(12.0), ui::select());
    p.hline(inset.x_range(), y(44.0), Stroke::new(1.0, ui::text().gamma_multiply(0.14)));
    // The shape picker sits right under the title, so everything below it moves down.
    let shaping = app.tool == Tool::Shape
        || app.selected.iter().any(|id| {
            app.marks.iter().any(|m| m.id == *id && matches!(m.kind, MarkKind::Shape { .. }))
        });
    let shift = if shaping { 46.0 } else { 0.0 };
    if shaping {
        shape_choices(app, ui, row(64.0, 34.0));
    }
    let color = row(68.0 + shift, 28.0);
    p.text(color.left_center(), Align2::LEFT_CENTER, "Color", FontId::proportional(13.0), ui::label());
    let field = Rect::from_min_size(color.right_top() - Vec2::new(116.0, 0.0), Vec2::new(116.0, 28.0));
    let hit = ui.interact(field, Id::unique("color-well"), Sense::click());
    ax_button(&hit, "Color and advanced properties");
    glass::button(p, field, &hit, false);
    let [r, g, b, _] = app.style.rgba;
    p.rect_filled(Rect::from_center_size(field.left_center() + Vec2::new(15.0, 0.0), Vec2::splat(15.0)), 4.0, Color32::from_rgb(r, g, b));
    p.text(field.left_center() + Vec2::new(30.0, 0.0), Align2::LEFT_CENTER, format!("#{r:02X}{g:02X}{b:02X}"), FontId::monospace(12.0), ui::text());
    icons::chevron(p, Rect::from_center_size(field.right_center() - Vec2::new(14.0, 0.0), Vec2::splat(14.0)), ui::label());
    if hit.on_hover_text("Color, font and advanced properties").clicked() {
        // The dialog edits the tool style, so start it from the selected mark.
        if let [id] = app.selected[..] {
            // state::doc::adopt
            app.adopt(id);
        } else {
            let next = app.tool_style(app.tool);
            (app.style.fill, app.style.align) = (next.fill, next.align);
        }
        let [r, g, b, _] = app.style.rgba;
        app.hex_draft = format!("{r:02X}{g:02X}{b:02X}");
        app.open_popup(Popup::Color, field);
    }
    for (i, ink) in SWATCHES.into_iter().enumerate() {
        let at = Pos2::new(left + 12.0 + i as f32 * (inset.width() - 24.0) / 7.0, y(107.0 + shift));
        let hit = ui.interact(Rect::from_center_size(at, Vec2::splat(26.0)), Id::unique(("ink", i)), Sense::click());
        let color = Color32::from_rgb(ink[0], ink[1], ink[2]);
        let radius = if hit.hovered() { 11.0 } else { 9.5 };
        p.circle_filled(at, radius, color);
        glass::bevel(p, Rect::from_center_size(at, Vec2::splat(radius * 2.0)), radius, 0.95);
        if app.style.rgba == ink {
            p.circle_stroke(at, 12.5, Stroke::new(1.5, color));
        }
        if hit.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            if !app.selected.is_empty() {
                app.push_undo();
            }
            app.set_ink(ink);
        }
    }
    // Only what the mark really uses. A blur has no stroke; a letter has no width.
    let round = app
        .selected
        .first()
        .and_then(|id| app.marks.iter().find(|m| m.id == *id))
        .and_then(|m| match &m.kind {
            MarkKind::Shape { kind, .. } => Some(*kind),
            _ => None,
        })
        .unwrap_or(app.shape_kind)
        == ShapeKind::RoundRect;
    let props: &[Prop] = match panel_family(app) {
        Tool::Arrow | Tool::Favorites => &[Prop::Width, Prop::Head, Prop::Opacity],
        Tool::Shape if round => &[Prop::Width, Prop::Opacity, Prop::Corner],
        Tool::Text => &[Prop::Font, Prop::Opacity],
        Tool::Callout => &[Prop::Font, Prop::Width, Prop::Opacity],
        Tool::Step => &[Prop::Font, Prop::Opacity],
        Tool::Blur => &[Prop::Blur],
        Tool::Pixelate => &[Prop::Block],
        Tool::Magnify => &[Prop::Zoom],
        Tool::Stamp | Tool::Spotlight | Tool::Highlight | Tool::Fill => &[Prop::Opacity],
        Tool::Eraser | Tool::Crop | Tool::CutOut => &[],
        Tool::Shape | Tool::Pen | Tool::Move | Tool::Selection => &[Prop::Width, Prop::Opacity],
    };
    for (i, prop) in props.iter().enumerate() {
        property_slider(app, ui, row(155.0 + shift + i as f32 * 42.0, 28.0), *prop);
    }

    let button = Rect::from_center_size(inset.center_bottom() - Vec2::new(0.0, 34.0), Vec2::new(inset.width(), 32.0));
    let resp = ui.interact(button, Id::unique("select-all"), Sense::click());
    let label = format!("Select All ({})", app.tool.label());
    ax_button(&resp, &label);
    glass::button(p, button, &resp, false);
    p.text(button.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), ui::text());
    if resp.clicked() {
        app.select_all_family();
    }
}

/// Whose properties the panel shows: the drawing tool, or the selected mark while a pointer tool is active.
fn panel_family(app: &App) -> Tool {
    if !matches!(app.tool, Tool::Move | Tool::Selection) {
        return app.tool;
    }
    app.selected
        .first()
        .and_then(|id| app.marks.iter().find(|m| m.id == *id))
        .map(|m| m.tool_family())
        .unwrap_or(app.tool)
}

fn shape_choices(app: &mut App, ui: &egui::Ui, area: Rect) {
    let kinds = [ShapeKind::Rect, ShapeKind::RoundRect, ShapeKind::Ellipse, ShapeKind::Line];
    let chosen = app
        .selected
        .first()
        .and_then(|id| app.marks.iter().find(|m| m.id == *id))
        .and_then(|m| match &m.kind {
            MarkKind::Shape { kind, .. } => Some(*kind),
            _ => None,
        })
        .unwrap_or(app.shape_kind);
    let gap = 8.0;
    let w = (area.width() - gap * 3.0) / 4.0;
    let p = ui.painter();
    for (i, kind) in kinds.into_iter().enumerate() {
        let rect = Rect::from_min_size(area.min + Vec2::new(i as f32 * (w + gap), 0.0), Vec2::new(w, area.height()));
        let hit = ui.interact(rect, Id::unique(("shape-kind", kind.label())), Sense::click());
        ax_check(&hit, kind.label(), chosen == kind);
        let on = chosen == kind;
        glass::button(p, rect, &hit, on);
        // A small drawing of the shape instead of its name. The name is the hover tip.
        let ink = if on { ui::on_accent() } else { ui::text() };
        let stroke = Stroke::new(1.8, ink);
        let art = Rect::from_center_size(rect.center(), Vec2::new(w - 16.0, area.height() - 14.0).min(Vec2::new(30.0, 20.0)));
        match kind {
            ShapeKind::Rect => {
                p.rect_stroke(art, 0.0, stroke, egui::StrokeKind::Middle);
            }
            ShapeKind::RoundRect => {
                p.rect_stroke(art, 6.0, stroke, egui::StrokeKind::Middle);
            }
            ShapeKind::Ellipse => {
                p.add(egui::Shape::ellipse_stroke(art.center(), art.size() * 0.5, stroke));
            }
            ShapeKind::Line => {
                p.line_segment([art.left_bottom(), art.right_top()], stroke);
            }
        }
        hit.clone().on_hover_text(kind.label());
        if hit.clicked() && chosen != kind {
            let touches = app.selected.iter().any(|id| {
                app.marks.iter().any(|m| m.id == *id && matches!(m.kind, MarkKind::Shape { .. }))
            });
            if touches {
                app.push_undo();
            }
            app.shape_kind = kind;
            for mark in &mut app.marks {
                if app.selected.contains(&mark.id) {
                    if let MarkKind::Shape { kind: slot, .. } = &mut mark.kind {
                        *slot = kind;
                    }
                }
            }
            if touches {
                app.bump();
            }
        }
    }
}

fn update_selection(app: &mut App) {
    if !app.selected.is_empty() {
        app.restyle_selected();
        app.bump();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Prop {
    Width,
    Opacity,
    Font,
    Head,
    Corner,
    Blur,
    Block,
    Zoom,
}

fn prop_slot(style: &mut Style, kind: Prop) -> &mut f32 {
    match kind {
        Prop::Width => &mut style.width,
        Prop::Opacity => &mut style.opacity,
        Prop::Font => &mut style.font_size,
        Prop::Head => &mut style.end_size,
        Prop::Corner => &mut style.corner,
        Prop::Blur => &mut style.blur,
        Prop::Block => &mut style.block,
        Prop::Zoom => &mut style.zoom,
    }
}

fn property_slider(app: &mut App, ui: &egui::Ui, row: Rect, kind: Prop) {
    let p = ui.painter();
    let family = panel_family(app);
    let callout = family == Tool::Callout;
    let (label, min, max, step) = match kind {
        Prop::Opacity => ("Opacity", 5.0, 100.0, 1.0),
        // A balloon has a thin outline.
        Prop::Width => ("Width", 1.0, if callout { 8.0 } else { 32.0 }, 1.0),
        Prop::Font => ("Font", 10.0, 64.0, 1.0),
        Prop::Head => ("Head", 1.0, 10.0, 0.5),
        Prop::Corner => ("Corner", 0.0, 1.0, 0.01),
        Prop::Blur => ("Strength", 1.0, 24.0, 1.0),
        Prop::Block => ("Block", 2.0, 40.0, 1.0),
        Prop::Zoom => ("Zoom", 1.2, 4.0, 0.1),
    };
    let track = Rect::from_min_max(row.left_top() + Vec2::new(64.0, 0.0), row.right_bottom() - Vec2::new(60.0, 0.0));
    let hit = ui.interact(track.expand2(Vec2::new(5.0, 0.0)), Id::unique(("property", label)), Sense::click_and_drag());
    if !app.selected.is_empty() && (hit.clicked() || hit.drag_started()) {
        app.push_undo();
    }
    if let Some(point) = hit.interact_pointer_pos().filter(|_| hit.clicked() || hit.dragged() || hit.drag_stopped()) {
        let new = ((egui::remap_clamp(point.x, track.x_range(), min..=max) / step).round() * step).clamp(min, max);
        // 只改正在拖的那一项。直接套用工具样式会把别处的填充盖到空心图形上。
        for mark in &mut app.marks {
            if app.selected.contains(&mark.id) {
                *prop_slot(&mut mark.style, kind) = new;
                if kind == Prop::Font {
                    // text_draw::grow_box
                    crate::text_draw::grow_box(mark);
                }
            }
        }
        // The next mark uses it too. A shape's or balloon's width is its own, not the arrow's.
        if kind == Prop::Width && matches!(family, Tool::Shape | Tool::Callout) {
            let mut next = app.tool_style(family);
            next.width = new;
            app.outline.insert(family, next);
        } else {
            *prop_slot(&mut app.style, kind) = new;
        }
        if !app.selected.is_empty() {
            app.bump();
        }
    }
    let mut shown = app
        .selected
        .first()
        .and_then(|id| app.marks.iter().find(|m| m.id == *id))
        .map(|m| m.style.clone())
        .unwrap_or_else(|| app.tool_style(family));
    let value = *prop_slot(&mut shown, kind);
    let shown = match kind {
        Prop::Opacity => format!("{value:.0}%"),
        Prop::Corner => format!("{:.0}%", value * 100.0),
        Prop::Head => format!("{value:.1}"),
        Prop::Zoom => format!("{value:.1}×"),
        _ => format!("{value:.0} px"),
    };
    hit.widget_info(|| egui::WidgetInfo::slider(true, value as f64, label));
    let at = Pos2::new(egui::remap_clamp(value, min..=max, track.x_range()), row.center().y);
    p.text(row.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(13.0), ui::label());
    p.line_segment([track.left_center(), track.right_center()], Stroke::new(5.0, ui::text().gamma_multiply(0.18)));
    p.line_segment([track.left_center(), at], Stroke::new(5.0, ui::accent()));
    glass::knob(p, at, if hit.hovered() || hit.dragged() { 9.0 } else { 7.5 });
    let box_r = Rect::from_center_size(row.right_center() - Vec2::new(22.0, 0.0), Vec2::new(44.0, 25.0));
    p.rect_filled(box_r, 8.0, Color32::from_black_alpha(if ui::lit() { 14 } else { 40 }));
    p.text(box_r.center(), Align2::CENTER_CENTER, shown, FontId::proportional(12.0), ui::text());
}

fn draw_status(app: &mut App, ui: &mut egui::Ui, bar: Rect) {
    let p = ui.painter();
    let bar = bar.translate(vec2(0.0, 5.0));
    let shots = crate::i18n::t(crate::i18n::Key::ScreenshotList);
    let text_w = p.layout_no_wrap(shots.to_owned(), ui::strong(13.0), ui::text_strong()).size().x;
    let recent = Rect::from_min_size(
        Pos2::new(bar.left() + 25.0, bar.top()),
        Vec2::new(22.0 + text_w + 8.0, bar.height()),
    );
    icons::paint(p, Rect::from_center_size(Pos2::new(recent.left() + 10.0, recent.center().y), Vec2::splat(14.0)), Icon::Camera, ui::select());
    p.text(Pos2::new(recent.left() + 22.0, recent.center().y), Align2::LEFT_CENTER, shots, ui::strong(13.0), ui::text_strong());
    let recent_r = ui.interact(recent, Id::unique("tray-shots"), Sense::hover());
    ax_label(&recent_r, shots);

    let mid = bar.center();
    let percent = Rect::from_center_size(mid - Vec2::new(62.0, 0.0), Vec2::new(90.0, 28.0));
    let zoom_out = Rect::from_center_size(Pos2::new(percent.left() - 20.0, percent.center().y), Vec2::splat(28.0));
    let zoom_in = Rect::from_center_size(Pos2::new(percent.right() + 20.0, percent.center().y), Vec2::splat(28.0));
    zoom_step(app, ui, zoom_out, "zoom-out", Icon::ZoomOut, crate::i18n::Key::ZoomOut);
    let zoom_r = ui.interact(percent, Id::unique("zoom"), Sense::click());
    glass::button(p, percent, &zoom_r, false);
    icons::search(p, Rect::from_center_size(percent.left_center() + Vec2::new(15.0, 0.0), Vec2::splat(14.0)), ui::label());
    p.text(percent.center(), Align2::CENTER_CENTER, format!("{:.0}%", app.zoom * 100.0), FontId::proportional(12.0), ui::text());
    icons::chevron(p, Rect::from_center_size(percent.right_center() - Vec2::new(14.0, 0.0), Vec2::splat(14.0)), ui::label());
    ax_button(&zoom_r, &format!("{:.0}%", app.zoom * 100.0));
    if zoom_r.clicked() {
        app.open_popup(Popup::Zoom, percent);
    }
    zoom_step(app, ui, zoom_in, "zoom-in", Icon::ZoomIn, crate::i18n::Key::ZoomIn);
    let mut size = format!("{} × {}  ·  @{}x", app.image.width(), app.image.height(), app.scale.max(1));
    if let Some(created) = app
        .library
        .items
        .iter()
        .find(|it| it.id == app.current_id)
        .map(|it| it.created)
        .filter(|created| *created > 0)
    {
        size.push_str("  ·  ");
        size.push_str(&crate::library::format_created(created));
    }
    p.text(Pos2::new(zoom_in.right() + 10.0, mid.y), Align2::LEFT_CENTER, size, FontId::proportional(12.0), ui::label());
}

fn zoom_step(app: &mut App, ui: &egui::Ui, rect: Rect, id: &str, icon: Icon, tip: crate::i18n::Key) {
    let p = ui.painter();
    let hit = ui.interact(rect, Id::unique(id), Sense::click());
    let label = crate::i18n::t(tip);
    ax_button(&hit, label);
    glass::button(p, rect, &hit, false);
    icons::paint(p, Rect::from_center_size(rect.center(), Vec2::splat(14.0)), icon, ui::label());
    if hit.on_hover_text(label).clicked() {
        app.perform(id);
    }
}

fn draw_tray(app: &mut App, ui: &mut egui::Ui, tray: Rect) {
    let p = ui.painter();
    let mut ids = app.recent_ids();
    if canvas::is_start(app) {
        ids.retain(|id| id != "current");
    }
    if ids.is_empty() {
        icons::paint(p, Rect::from_center_size(tray.center() - Vec2::new(0.0, 13.0), Vec2::splat(24.0)), Icon::Camera, ui::label());
        p.text(
            tray.center() + Vec2::new(0.0, 13.0),
            Align2::CENTER_CENTER,
            crate::i18n::t(crate::i18n::Key::ScreenshotsEmpty),
            FontId::proportional(13.0),
            ui::label(),
        );
        app.tray_scroll = 0.0;
        return;
    }
    // Cards are 140 wide with an 8 gap. The row keeps 16 of padding on both ends.
    let content_w = 16.0 + ids.len() as f32 * 148.0 - 8.0 + 16.0;
    let max_scroll = (content_w - tray.width()).max(0.0);
    let tray_hit = ui.interact(tray, Id::unique("tray-scroll"), Sense::hover());
    if tray_hit.contains_pointer() {
        // Trackpad swipe is two-axis. A vertical swipe still moves this horizontal list.
        let scroll = ui.input(|i| i.smooth_scroll_delta);
        let delta = scroll.x + scroll.y;
        if delta.abs() > 0.0 {
            app.tray_scroll -= delta;
            ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }
    app.tray_scroll = app.tray_scroll.clamp(0.0, max_scroll);
    let clip = tray.shrink2(vec2(12.0, 0.0));
    let p = ui.painter().with_clip_rect(clip);
    let mut x = tray.left() + 16.0 - app.tray_scroll;
    for id in ids {
        let rect = Rect::from_min_size(Pos2::new(x, tray.top() + 14.0), Vec2::new(140.0, 87.0));
        x += 148.0;
        if !rect.intersects(clip) {
            continue;
        }
        let selected = id == app.current_id || (app.current_id.is_empty() && id == "current");
        let hit = ui.interact(rect.intersect(clip), Id::unique(("recent", &id)), Sense::click());
        p.rect_filled(rect, ui::R12, ui::canvas().gamma_multiply(0.68));
        glass::bevel(&p, rect, ui::R12, 0.7);
        let tex = if selected { app.live_thumb(ui.ctx()) } else { app.thumb(ui.ctx(), &id) };
        if let Some(tex) = tex {
            let bounds = ui::thumbnail_bounds(&tex, rect.shrink(5.0));
            checker_mini(&p, bounds);
            p.image(tex.id(), bounds, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        if let Some(it) = app.library.items.iter().find(|it| it.id == id) {
            if it.duration > 0.2 {
                let badge = Rect::from_min_size(rect.right_bottom() + Vec2::new(-48.0, -22.0), Vec2::new(42.0, 16.0));
                p.rect_filled(badge, 4.0, Color32::from_black_alpha(170));
                let secs = it.duration.round() as u32;
                p.text(badge.center(), Align2::CENTER_CENTER, format!("{:02}:{:02}", secs / 60, secs % 60), FontId::proportional(10.0), Color32::WHITE);
            }
        }
        if selected || hit.hovered() {
            let stroke = Stroke::new(if selected { 2.0 } else { 1.0 }, ui::select());
            p.rect_stroke(rect, ui::R12, stroke, egui::StrokeKind::Inside);
        }
        let can_delete = app.persist && app.library.items.iter().any(|it| it.id == id);
        let del = Rect::from_min_size(rect.right_top() + Vec2::new(-24.0, 4.0), Vec2::splat(20.0));
        let mut trashed = false;
        if can_delete && del.intersects(clip) {
            let del_hit = ui.interact(del.intersect(clip), Id::unique(("shot-trash", &id)), Sense::click());
            p.rect_filled(del, 5.0, if del_hit.hovered() { ui::record() } else { Color32::from_black_alpha(170) });
            icons::paint(&p, del.shrink(3.0), Icon::Trash, Color32::WHITE);
            if del_hit
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(crate::i18n::t(crate::i18n::Key::MoveToTrash))
                .clicked()
            {
                app.delete_item(&id);
                trashed = true;
                ui.ctx().request_repaint();
            }
        }
        let on_delete = can_delete && hit.interact_pointer_pos().is_some_and(|pos| del.contains(pos));
        if !trashed && !on_delete && hit.clicked() && app.persist && !selected {
            app.load_id(&id);
        }
    }
}

fn checker_mini(p: &egui::Painter, rect: Rect) {
    let cell = 4.0;
    let mut y = rect.min.y;
    let mut row = 0;
    while y < rect.max.y {
        let mut x = rect.min.x;
        let mut col = 0;
        while x < rect.max.x {
            let color = if (row + col) % 2 == 0 { ui::check_b() } else { ui::check_a() };
            p.rect_filled(
                Rect::from_min_max(Pos2::new(x, y), Pos2::new((x + cell).min(rect.max.x), (y + cell).min(rect.max.y))),
                0.0,
                color,
            );
            x += cell;
            col += 1;
        }
        y += cell;
        row += 1;
    }
}

