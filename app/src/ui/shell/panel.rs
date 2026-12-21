const SWATCHES: [[u8; 4]; 8] = [
    [231, 16, 16, 255], [255, 125, 64, 255], [255, 192, 54, 255], [40, 193, 136, 255],
    [42, 179, 222, 255], [66, 126, 255, 255], [154, 100, 242, 255], [238, 92, 154, 255],
];

fn draw_panel(app: &mut App, ui: &mut egui::Ui, panel: Rect) {
    let p = ui.painter();
    p.rect_filled(panel, 0.0, ui::header());
    p.vline(panel.left(), panel.y_range(), Stroke::new(1.0, ui::line()));
    let inset = panel.shrink2(Vec2::new(18.0, 0.0));
    let left = inset.left();
    let right = inset.right();
    // Tighten the gaps on small displays without shrinking the hit targets.
    let scale = (panel.height() / 448.0).clamp(0.8, 1.1);
    let y = |offset| panel.top() + offset * scale;
    let row = |offset, h| Rect::from_center_size(Pos2::new(panel.center().x, y(offset)), Vec2::new(inset.width(), h));
    for (top, title, icon) in [(26.0, "Quick Styles", Icon::Favorites), (137.0, "Tool Properties", Icon::Sliders)] {
        let r = row(top, 22.0);
        ax_label(&ui.interact(r, Id::unique(title), Sense::hover()), title);
        icons::paint(p, Rect::from_center_size(r.left_center() + Vec2::new(9.0, 0.0), Vec2::splat(18.0)), icon, ui::label());
        p.text(r.left_center() + Vec2::new(26.0, 0.0), Align2::LEFT_CENTER, title, ui::strong(14.0), ui::text_strong());
    }
    quick_styles(app, ui, row(70.0, 40.0));
    p.hline(panel.x_range(), y(109.0), Stroke::new(1.0, ui::line()));
    p.text(Pos2::new(right, y(137.0)), Align2::RIGHT_CENTER, app.tool.label(), FontId::proportional(12.0), ui::select());
    let color = row(179.0, 28.0);
    p.text(color.left_center(), Align2::LEFT_CENTER, "Color", FontId::proportional(13.0), ui::label());
    let field = Rect::from_min_size(color.right_top() - Vec2::new(116.0, 0.0), Vec2::new(116.0, 28.0));
    let hit = ui.interact(field, Id::unique("color-well"), Sense::click());
    ax_button(&hit, "Color and advanced properties");
    p.rect_filled(field, 7.0, if hit.hovered() { ui::button_hover() } else { ui::button() });
    let [r, g, b, _] = app.style.rgba;
    p.rect_filled(Rect::from_center_size(field.left_center() + Vec2::new(15.0, 0.0), Vec2::splat(15.0)), 4.0, Color32::from_rgb(r, g, b));
    p.text(field.left_center() + Vec2::new(30.0, 0.0), Align2::LEFT_CENTER, format!("#{r:02X}{g:02X}{b:02X}"), FontId::monospace(12.0), ui::text());
    icons::chevron(p, Rect::from_center_size(field.right_center() - Vec2::new(14.0, 0.0), Vec2::splat(13.0)), ui::label());
    if hit.on_hover_text("Color, font and advanced properties").clicked() {
        if app.selected.len() == 1 {
            if let Some(mark) = app.marks.iter().find(|m| {
                m.id == app.selected[0] && matches!(m.kind, MarkKind::Text { .. } | MarkKind::Callout { .. })
            }) {
                let stroke = app.style.width;
                app.style = mark.style.clone();
                if matches!(mark.kind, MarkKind::Callout { .. }) {
                    app.style.width = stroke;
                }
            }
        }
        let [r, g, b, _] = app.style.rgba;
        app.hex_draft = format!("{r:02X}{g:02X}{b:02X}");
        app.open_popup(Popup::Color, field);
    }
    for (i, ink) in SWATCHES.into_iter().enumerate() {
        let at = Pos2::new(left + 12.0 + i as f32 * (inset.width() - 24.0) / 7.0, y(218.0));
        let hit = ui.interact(Rect::from_center_size(at, Vec2::splat(26.0)), Id::unique(("ink", i)), Sense::click());
        let color = Color32::from_rgb(ink[0], ink[1], ink[2]);
        p.circle_filled(at, if hit.hovered() { 11.0 } else { 9.5 }, color);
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
    // Width does not change a letter. While text or a callout is selected, that row sets the font size.
    let font = matches!(app.tool, Tool::Text | Tool::Callout)
        || app.selected.iter().any(|id| {
            app.marks
                .iter()
                .any(|m| m.id == *id && matches!(m.kind, MarkKind::Text { .. } | MarkKind::Callout { .. }))
        });
    property_slider(app, ui, row(266.0, 28.0), if font { Prop::Font } else { Prop::Width });
    property_slider(app, ui, row(308.0, 28.0), Prop::Opacity);

    let button = Rect::from_center_size(inset.center_bottom() - Vec2::new(0.0, 34.0), Vec2::new(inset.width(), 32.0));
    let resp = ui.interact(button, Id::unique("select-all"), Sense::click());
    let label = format!("Select All ({})", app.tool.label());
    ax_button(&resp, &label);
    p.rect_filled(button, ui::R8, if resp.hovered() { ui::button_hover() } else { ui::button() });
    p.text(button.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), ui::text());
    if resp.clicked() {
        app.select_all_family();
    }
}

fn update_selection(app: &mut App) {
    if !app.selected.is_empty() {
        app.restyle_selected();
        app.bump();
    }
}

enum Prop {
    Width,
    Opacity,
    Font,
}

fn property_slider(app: &mut App, ui: &egui::Ui, row: Rect, kind: Prop) {
    let p = ui.painter();
    let (label, min, max, unit) = match kind {
        Prop::Opacity => ("Opacity", 5.0, 100.0, "%"),
        Prop::Width => ("Width", 1.0, 32.0, " px"),
        Prop::Font => ("Font", 10.0, 64.0, " px"),
    };
    let track = Rect::from_min_max(row.left_top() + Vec2::new(64.0, 0.0), row.right_bottom() - Vec2::new(60.0, 0.0));
    let hit = ui.interact(track.expand2(Vec2::new(5.0, 0.0)), Id::unique(("property", label)), Sense::click_and_drag());
    if !app.selected.is_empty() && (hit.clicked() || hit.drag_started()) {
        app.push_undo();
    }
    if let Some(point) = hit.interact_pointer_pos().filter(|_| hit.clicked() || hit.dragged() || hit.drag_stopped()) {
        let new = egui::remap_clamp(point.x, track.x_range(), min..=max).round();
        if app.selected.len() == 1 {
            if let Some(mark) = app.marks.iter().find(|m| m.id == app.selected[0]) {
                if matches!(mark.kind, MarkKind::Text { .. } | MarkKind::Callout { .. }) {
                    let stroke = app.style.width;
                    app.style = mark.style.clone();
                    if matches!(mark.kind, MarkKind::Callout { .. }) {
                        app.style.width = stroke;
                    }
                }
            }
        }
        match kind {
            Prop::Opacity => app.style.opacity = new,
            Prop::Width => app.style.width = new,
            Prop::Font => app.style.font_size = new,
        }
        update_selection(app);
    }
    let value = match kind {
        Prop::Opacity => app.style.opacity,
        Prop::Width => app.style.width,
        Prop::Font => app
            .selected
            .first()
            .and_then(|id| app.marks.iter().find(|m| m.id == *id))
            .map(|m| m.style.font_size)
            .unwrap_or(app.style.font_size),
    };
    hit.widget_info(|| egui::WidgetInfo::slider(true, value as f64, label));
    let at = Pos2::new(egui::remap_clamp(value, min..=max, track.x_range()), row.center().y);
    p.text(row.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(13.0), ui::label());
    p.line_segment([track.left_center(), track.right_center()], Stroke::new(4.0, ui::surface_4()));
    p.line_segment([track.left_center(), at], Stroke::new(4.0, ui::accent()));
    p.circle_filled(at, if hit.hovered() || hit.dragged() { 7.5 } else { 6.0 }, ui::knob());
    p.circle_stroke(at, 6.0, Stroke::new(1.5, ui::accent()));
    let box_r = Rect::from_center_size(row.right_center() - Vec2::new(22.0, 0.0), Vec2::new(44.0, 25.0));
    p.rect_filled(box_r, 6.0, ui::button());
    p.text(box_r.center(), Align2::CENTER_CENTER, format!("{value:.0}{unit}"), FontId::proportional(12.0), ui::text());
}

fn quick_styles(app: &mut App, ui: &egui::Ui, row: Rect) {
    let p = ui.painter();
    let presets = [(Tool::Shape, SWATCHES[5]), (Tool::Highlight, SWATCHES[2]), (Tool::Callout, SWATCHES[3]), (Tool::Arrow, SWATCHES[0])];
    let start = app.quick.len().saturating_sub(4);
    for i in 0..5 {
        let at = row.left_center() + Vec2::new(20.0 + (row.width() - 40.0) * i as f32 / 4.0, 0.0);
        let r = Rect::from_center_size(at, Vec2::splat(40.0));
        let hit = ui.interact(r, Id::unique(("quick-tile", i)), Sense::click());
        p.rect_filled(r, ui::R8, if hit.hovered() { ui::button_hover() } else { ui::chrome() });
        let glyph = Rect::from_center_size(at, Vec2::splat(22.0));
        if i == 4 {
            icons::paint(p, glyph, Icon::Create, ui::label());
            if hit.on_hover_text("Save current style").clicked() {
                app.add_quick();
            }
            break;
        }
        let index = start + i;
        let saved = app.quick.get(index);
        let (tool, rgba) = match saved {
            Some(q) => (q.tool, q.style.rgba),
            None => presets[index - app.quick.len()],
        };
        if app.tool == tool && app.style.rgba == rgba && (saved.is_none() || index == app.quick_index) {
            p.rect_filled(r, ui::R8, ui::tint());
            p.rect_stroke(r, ui::R8, Stroke::new(1.5, ui::select()), egui::StrokeKind::Inside);
        }
        icons::paint(p, glyph, Icon::for_tool(tool), Color32::from_rgb(rgba[0], rgba[1], rgba[2]));
        if hit.clicked() {
            if saved.is_some() {
                app.apply_quick(index);
            } else {
                app.tool = tool;
                app.style.rgba = rgba;
                update_selection(app);
            }
        } else if saved.is_some() && hit.secondary_clicked() {
            app.delete_quick(index);
        }
        hit.on_hover_text(tool.label());
    }
}

fn draw_status(app: &mut App, ui: &mut egui::Ui, bar: Rect) {
    let p = ui.painter();
    p.rect_filled(bar, 0.0, ui::header());
    p.hline(bar.x_range(), bar.top(), Stroke::new(1.0, ui::line()));
    let shots = crate::i18n::t(crate::i18n::Key::ScreenshotList);
    let text_w = p.layout_no_wrap(shots.to_owned(), FontId::proportional(12.0), ui::select()).size().x;
    let recent = Rect::from_min_size(
        Pos2::new(bar.left() + 18.0, bar.top()),
        Vec2::new(22.0 + text_w + 8.0, bar.height()),
    );
    crate::brand::gradient_band(p, Rect::from_min_size(recent.left_bottom() - Vec2::new(0.0, 2.0), Vec2::new(recent.width(), 2.0)));
    icons::paint(p, Rect::from_center_size(Pos2::new(recent.left() + 10.0, recent.center().y), Vec2::splat(14.0)), Icon::Camera, ui::select());
    p.text(Pos2::new(recent.left() + 22.0, recent.center().y), Align2::LEFT_CENTER, shots, FontId::proportional(12.0), ui::select());
    let recent_r = ui.interact(recent, Id::unique("tray-shots"), Sense::hover());
    ax_label(&recent_r, shots);

    let mid = bar.center();
    let percent = Rect::from_center_size(mid - Vec2::new(62.0, 0.0), Vec2::new(90.0, 28.0));
    let zoom_r = ui.interact(percent, Id::unique("zoom"), Sense::click());
    p.rect_filled(percent, 7.0, if zoom_r.hovered() { ui::button() } else { ui::chrome() });
    icons::search(p, Rect::from_center_size(percent.left_center() + Vec2::new(15.0, 0.0), Vec2::splat(15.0)), ui::label());
    p.text(percent.center(), Align2::CENTER_CENTER, format!("{:.0}%", app.zoom * 100.0), FontId::proportional(12.0), ui::text());
    icons::chevron(p, Rect::from_center_size(percent.right_center() - Vec2::new(14.0, 0.0), Vec2::splat(12.0)), ui::label());
    ax_button(&zoom_r, &format!("{:.0}%", app.zoom * 100.0));
    if zoom_r.clicked() {
        app.open_popup(Popup::Zoom, percent);
    }
    let size = format!("{} × {}  ·  @{}x", app.image.width(), app.image.height(), app.scale.max(1));
    p.text(mid, Align2::LEFT_CENTER, size, FontId::proportional(12.0), ui::label());

    let props = Rect::from_min_size(Pos2::new(bar.right() - 110.0, bar.top()), Vec2::new(100.0, bar.height()));
    let effects = Rect::from_min_size(Pos2::new(props.left() - 84.0, bar.top()), Vec2::new(80.0, bar.height()));
    let effects_r = ui.interact(effects, Id::unique("effects"), Sense::click());
    let props_r = ui.interact(props, Id::unique("properties-toggle"), Sense::click());
    ui::control(p, effects.shrink2(Vec2::new(0.0, 7.0)), &effects_r, app.popup == Popup::Effects);
    ui::control(p, props.shrink2(Vec2::new(0.0, 7.0)), &props_r, app.show_panel);
    icons::spark(&p, Rect::from_center_size(Pos2::new(effects.left() + 12.0, effects.center().y), Vec2::splat(14.0)), ui::text());
    p.text(Pos2::new(effects.left() + 24.0, effects.center().y), Align2::LEFT_CENTER, "Effects", FontId::proportional(12.0), ui::text());
    icons::paint(&p, Rect::from_center_size(Pos2::new(props.left() + 12.0, props.center().y), Vec2::splat(ui::S16)), icons::Icon::GearSix, if app.show_panel { ui::select() } else { ui::label() });
    p.text(
        Pos2::new(props.left() + 24.0, props.center().y),
        Align2::LEFT_CENTER,
        "Properties",
        FontId::proportional(12.0),
        if app.show_panel { ui::select() } else { ui::label() },
    );
    ax_button(&effects_r, "Effects");
    if effects_r.clicked() {
        app.open_popup(Popup::Effects, effects);
    }
    ax_button(&props_r, "Properties");
    if props_r.clicked() {
        app.show_panel = !app.show_panel;
    }
}

fn draw_tray(app: &mut App, ui: &mut egui::Ui, tray: Rect) {
    let p = ui.painter();
    p.rect_filled(tray, ui::window_corners(false, true), ui::chrome());
    let mut x = tray.left() + 16.0;
    let mut ids = app.recent_ids();
    if canvas::is_start(app) {
        ids.retain(|id| id != "current");
    }
    if ids.is_empty() {
        icons::paint(p, Rect::from_center_size(tray.center() - Vec2::new(0.0, 13.0), Vec2::splat(22.0)), Icon::Camera, ui::muted());
        p.text(
            tray.center() + Vec2::new(0.0, 13.0),
            Align2::CENTER_CENTER,
            crate::i18n::t(crate::i18n::Key::ScreenshotsEmpty),
            FontId::proportional(13.0),
            ui::muted(),
        );
    }
    for id in ids {
        let rect = Rect::from_min_size(Pos2::new(x, tray.top() + 14.0), Vec2::new(140.0, 87.0));
        let selected = id == app.current_id || (app.current_id.is_empty() && id == "current");
        let hit = ui.interact(rect, Id::unique(("recent", &id)), Sense::click());
        p.rect_filled(rect, ui::R8, ui::canvas());
        let tex = if selected { app.live_thumb(ui.ctx()) } else { app.thumb(ui.ctx(), &id) };
        if let Some(tex) = tex {
            let bounds = ui::thumbnail_bounds(&tex, rect.shrink(5.0));
            checker_mini(p, bounds);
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
        p.rect_stroke(
            rect,
            ui::R8,
            Stroke::new(if selected { 2.0 } else { 1.0 }, if selected || hit.hovered() { ui::select() } else { ui::line() }),
            egui::StrokeKind::Inside,
        );
        let can_delete = app.persist && app.library.items.iter().any(|it| it.id == id);
        let del = Rect::from_min_size(rect.right_top() + Vec2::new(-24.0, 4.0), Vec2::splat(20.0));
        let mut trashed = false;
        if can_delete {
            let del_hit = ui.interact(del, Id::unique(("shot-trash", &id)), Sense::click());
            p.rect_filled(del, 5.0, if del_hit.hovered() { ui::record() } else { Color32::from_black_alpha(170) });
            icons::paint(p, del.shrink(3.0), Icon::Trash, Color32::WHITE);
            if del_hit
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(crate::i18n::t(crate::i18n::Key::MoveToTrash))
                .clicked()
            {
                app.delete_item(&id);
                trashed = true;
            }
        }
        let on_delete = can_delete && hit.interact_pointer_pos().is_some_and(|pos| del.contains(pos));
        if !trashed && !on_delete && hit.clicked() && app.persist && !selected {
            app.load_id(&id);
        }
        x += 148.0;
        if x > tray.right() - 140.0 {
            break;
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

