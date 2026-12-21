use icons::Icon;

fn draw_toolbar(app: &mut App, ui: &mut egui::Ui, bar: Rect) {
    let p = ui.painter();
    p.rect_filled(bar, 0.0, ui::header());
    let center = bar.center().y;
    let slot = |x, width| Rect::from_center_size(Pos2::new(x, center), Vec2::new(width, 47.0));
    let divider = |x| p.vline(x, center - 15.0..=center + 15.0, Stroke::new(1.0, ui::line()));
    // The tool row stays on its old coordinates. On a 1024-wide window those
    // tools begin near x = 284, so this cluster has to finish before that.
    let shot = slot(bar.left() + 36.0, 40.0);
    let shot_label = crate::i18n::shot_button_label(app.caps.selection);
    let shot_hit = toolbar_item(ui, shot, shot_label, Icon::Camera, false, false);
    if shot_hit.clicked() {
        app.start_still();
    }
    let shortcut = app.keys.get("shot").label();
    shot_hit.on_hover_text(format!("{}  ({shortcut})", crate::i18n::shot_hover_label(app.caps.selection)));
    let caret = Rect::from_min_size(shot.right_top(), Vec2::new(16.0, shot.height()));
    let caret_hit = ui.interact(caret, Id::unique("shot-mode"), Sense::click());
    ax_button(&caret_hit, crate::i18n::t(crate::i18n::Key::ShotModeTip));
    ui::control(p, caret, &caret_hit, app.popup == Popup::ShotMode);
    paint_caret(p, caret, if app.popup == Popup::ShotMode { ui::select() } else { ui::label() });
    if caret_hit.clicked() {
        if app.popup == Popup::ShotMode {
            app.popup = Popup::None;
        } else {
            app.open_popup(Popup::ShotMode, caret);
        }
    }
    caret_hit.on_hover_text(crate::i18n::t(crate::i18n::Key::ShotModeTip));
    let record = slot(shot.center().x + 60.0, 40.0);
    let record_hit = toolbar_item(ui, record, crate::i18n::t(crate::i18n::Key::Video), Icon::Video, false, false);
    if record_hit.clicked() {
        app.start_video();
    }
    record_hit.on_hover_text(crate::i18n::t(crate::i18n::Key::RecordTip));
    // Sits with the capture buttons. The drawing tools still start near x = 284.
    let cursor = slot(record.center().x + 56.0, 52.0);
    let cursor_hit = cursor_switch(ui, cursor, app.caps.cursor);
    if cursor_hit.clicked() {
        app.caps.cursor = !app.caps.cursor;
        if app.persist {
            app.caps.save();
        }
    }
    cursor_hit.on_hover_text(crate::i18n::t(crate::i18n::Key::CursorTip));
    divider(cursor.right() + 8.0);

    let copy_width = if bar.width() < 1100.0 { 36.0 } else { 94.0 };
    let mut copy = Rect::from_min_size(Pos2::new(bar.right() - copy_width - 16.0, center - 16.5), Vec2::new(copy_width, 33.0));
    let tools = [
        Tool::Move, Tool::Shape, Tool::Text, Tool::Arrow, Tool::Callout,
        Tool::Stamp, Tool::Fill, Tool::Selection, Tool::Blur,
    ];
    // Reserve the wider Selection label before centering the entire tool group.
    let left = bar.left() + 260.0;
    // The drawing tools keep the gap the export button used to leave.
    let right = bar.right() - copy_width - 144.0;
    // Nine tools plus More. Selection's label is 9px wider than the other slots.
    let slots = 10.0;
    let extra = 9.0;
    let step = ((right - left - extra) / slots).min(47.0);
    let mut x = (left + right - step * slots - extra) * 0.5;
    for tool in tools {
        let w = step + if matches!(tool, Tool::Selection) { extra } else { 0.0 };
        let rect = slot(x + w * 0.5, w - 1.0);
        let hit = toolbar_item(ui, rect, tool.label(), Icon::for_tool(tool), app.tool == tool, true);
        if hit.double_clicked() {
            app.tool = Tool::Move;
            app.tool_locked = false;
            app.popup = Popup::None;
        } else if hit.clicked() {
            app.tool = tool;
            app.tool_locked = false;
            app.popup = Popup::None;
            match tool {
                Tool::Shape => app.open_popup(Popup::Shape, rect),
                Tool::Stamp => app.open_popup(Popup::Stamp, rect),
                _ => {}
            }
        }
        let letter = app.keys.tool_hint(tool);
        let tip = if letter.is_empty() {
            tool.label().to_string()
        } else {
            format!("{}  ({letter})", tool.label())
        };
        hit.on_hover_text(tip);
        x += w;
    }
    let more = slot(x + step * 0.5, step);
    let hit = toolbar_item(ui, more, "More", Icon::More, app.tool.is_more() || app.popup == Popup::More, false);
    if hit.clicked() {
        app.open_popup(Popup::More, more);
    }
    hit.on_hover_text("More tools");

    let hit = ui.interact(copy, Id::unique("copy-all"), Sense::click());
    if hit.clicked() {
        app.copy_all(ui.ctx());
    }
    let copied = app.copy_left > 0.0;
    if copied && copy.width() < 100.0 {
        copy.min.x = copy.max.x - 108.0;
    }
    ax_button(&hit, if copied { "Copied!" } else { "Copy All" });
    if copied {
        paint_copied(p, copy);
    } else {
        ui::control(p, copy, &hit, false);
        p.rect_stroke(copy, ui::R8, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
        let icon = copy.left_center() + Vec2::new(18.0, 0.0);
        icons::copy(p, Rect::from_center_size(icon, Vec2::splat(17.0)), ui::text());
        if copy_width > 36.0 {
            p.text(icon + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, "Copy All", FontId::proportional(13.0), ui::text());
        }
    }
    hit.on_hover_text("Copy the flattened picture");
}

fn paint_copied(p: &egui::Painter, rect: Rect) {
    let color = ui::select();
    let c = rect.left_center() + Vec2::new(16.0, 0.0);
    p.circle_stroke(c, 8.0, Stroke::new(1.5, color));
    let stroke = Stroke::new(1.6, color);
    p.line_segment([c + Vec2::new(-3.4, 0.4), c + Vec2::new(-0.8, 3.0)], stroke);
    p.line_segment([c + Vec2::new(-0.8, 3.0), c + Vec2::new(3.8, -3.2)], stroke);
    p.text(c + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, "Copied!", FontId::proportional(13.0), color);
}

fn toolbar_item(ui: &egui::Ui, rect: Rect, label: &str, icon: Icon, active: bool, tool: bool) -> egui::Response {
    let hit = ui.interact(rect, Id::unique(("toolbar", label)), Sense::click());
    if tool {
        ax_check(&hit, label, active);
    } else {
        ax_button(&hit, label);
    }
    let p = ui.painter();
    ui::control(p, rect, &hit, active);
    let color = if active {
        ui::select()
    } else if matches!(icon, Icon::Camera | Icon::Video) {
        ui::rec()
    } else {
        ui::text()
    };
    icons::paint(p, Rect::from_center_size(rect.center() - Vec2::new(0.0, 8.0), Vec2::splat(21.0)), icon, color);
    p.text(rect.center() + Vec2::new(0.0, 11.0), Align2::CENTER_CENTER, label,
        FontId::proportional(ui::T11), if active { ui::select() } else { ui::label() });
    hit
}

fn cursor_switch(ui: &egui::Ui, rect: Rect, on: bool) -> egui::Response {
    let label = crate::i18n::t(crate::i18n::Key::Cursor);
    let hit = ui.interact(rect, Id::unique("shot-cursor"), Sense::click());
    ax_check(&hit, label, on);
    let p = ui.painter();
    ui::control(p, rect, &hit, on);
    let track = Rect::from_center_size(rect.center() - Vec2::new(0.0, 8.0), Vec2::new(34.0, 20.0));
    let t = ui.ctx().animate_bool_with_time(Id::unique("shot-cursor-anim"), on, 0.15);
    p.rect_filled(track, 10.0, if t > 0.5 { ui::accent() } else { ui::track_off() });
    p.circle_filled(Pos2::new(track.left() + 10.0 + t * 14.0, track.center().y), 8.0, ui::knob());
    p.text(
        rect.center() + Vec2::new(0.0, 11.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(ui::T11),
        if on { ui::select() } else { ui::label() },
    );
    hit
}

fn paint_caret(p: &egui::Painter, rect: Rect, color: egui::Color32) {
    let c = rect.center();
    p.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(c.x - 4.5, c.y - 2.0),
            Pos2::new(c.x + 4.5, c.y - 2.0),
            Pos2::new(c.x, c.y + 3.5),
        ],
        color,
        Stroke::NONE,
    ));
}
