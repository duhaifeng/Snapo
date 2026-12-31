use icons::Icon;

fn draw_toolbar(app: &mut App, ui: &mut egui::Ui, bar: Rect) {
    let p = ui.painter();
    let center = bar.center().y;
    let slot = |x, width| Rect::from_center_size(Pos2::new(x, center), Vec2::new(width, 47.0));
    // The tool row stays on its old coordinates. On a 1024-wide window those
    // tools begin near x = 284, so this cluster has to finish before that.
    let shot = slot(bar.left() + 36.0, 40.0);
    let record = slot(shot.center().x + 60.0, 40.0);
    let cursor = slot(record.center().x + 56.0, 52.0);
    glass::panel(p, shot.union(cursor).expand2(vec2(8.0, 2.5)), 20.0);
    p.vline(record.right() + 5.0, center - 12.0..=center + 12.0, Stroke::new(1.0, ui::text().gamma_multiply(0.2)));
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
    icons::chevron(p, Rect::from_center_size(caret.center(), Vec2::splat(12.0)), if app.popup == Popup::ShotMode { ui::select() } else { ui::label() });
    if caret_hit.clicked() {
        if app.popup == Popup::ShotMode {
            app.popup = Popup::None;
        } else {
            app.open_popup(Popup::ShotMode, caret);
        }
    }
    caret_hit.on_hover_text(crate::i18n::t(crate::i18n::Key::ShotModeTip));
    let record_hit = toolbar_item(ui, record, crate::i18n::t(crate::i18n::Key::Video), Icon::Video, false, false);
    if record_hit.clicked() {
        app.start_video();
    }
    record_hit.on_hover_text(crate::i18n::t(crate::i18n::Key::RecordTip));
    let cursor_hit = cursor_switch(ui, cursor, app.caps.cursor);
    if cursor_hit.clicked() {
        app.caps.cursor = !app.caps.cursor;
        if app.persist {
            app.caps.save();
        }
    }
    cursor_hit.on_hover_text(crate::i18n::t(crate::i18n::Key::CursorTip));

    let copy_width = if bar.width() < 1100.0 { 36.0 } else { 94.0 };
    let mut copy = Rect::from_min_size(Pos2::new(bar.right() - copy_width - 16.0, center - 16.5), Vec2::new(copy_width, 33.0));
    let tools = [
        Tool::Move, Tool::Selection, Tool::Shape, Tool::Text, Tool::Arrow,
        Tool::Callout, Tool::Stamp, Tool::Fill, Tool::Blur,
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
    let strip = slot((left + right) * 0.5, step * slots + extra);
    glass::panel(p, strip.expand2(vec2(6.0, 2.5)), 20.0);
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
            if tool == Tool::Stamp {
                app.open_popup(Popup::Stamp, rect);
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
    glass::button(p, copy, &hit, false);
    if copied {
        paint_copied(p, copy);
    } else {
        let icon = copy.left_center() + Vec2::new(18.0, 0.0);
        icons::copy(p, Rect::from_center_size(icon, Vec2::splat(16.0)), ui::text());
        if copy_width > 36.0 {
            p.text(icon + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, "Copy All", FontId::proportional(13.0), ui::text());
        }
    }
    hit.on_hover_text("Copy the flattened picture");
}

fn paint_copied(p: &egui::Painter, rect: Rect) {
    let color = ui::select();
    let c = rect.left_center() + Vec2::new(16.0, 0.0);
    icons::paint(p, Rect::from_center_size(c, Vec2::splat(16.0)), Icon::CheckCircle, color);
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
    let face = rect.shrink(1.0);
    if active {
        p.rect_filled(face, 15.0, ui::accent());
        glass::bevel(p, face, 15.0, 1.0);
    } else {
        ui::control(p, face, &hit, false);
    }
    let color = if active {
        ui::on_accent()
    } else if icon == Icon::Video {
        ui::rec()
    } else if icon == Icon::Camera {
        ui::select()
    } else {
        ui::text()
    };
    icons::paint(p, Rect::from_center_size(rect.center() - Vec2::new(0.0, 8.0), Vec2::splat(20.0)), icon, color);
    p.text(rect.center() + Vec2::new(0.0, 11.0), Align2::CENTER_CENTER, label,
        FontId::proportional(ui::T11), if active { ui::on_accent() } else { ui::text() });
    hit
}

fn cursor_switch(ui: &egui::Ui, rect: Rect, on: bool) -> egui::Response {
    let label = crate::i18n::t(crate::i18n::Key::Cursor);
    let hit = ui.interact(rect, Id::unique("shot-cursor"), Sense::click());
    ax_check(&hit, label, on);
    let p = ui.painter();
    ui::control(p, rect.shrink(1.0), &hit, false);
    let track = Rect::from_center_size(rect.center() - Vec2::new(0.0, 8.0), Vec2::new(34.0, 20.0));
    let t = ui.ctx().animate_bool_with_time(Id::unique("shot-cursor-anim"), on, 0.15);
    glass::toggle(p, track, t, if t > 0.5 { ui::accent() } else { ui::track_off() });
    p.text(
        rect.center() + Vec2::new(0.0, 11.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(ui::T11),
        if on { ui::select() } else { ui::label() },
    );
    hit
}
