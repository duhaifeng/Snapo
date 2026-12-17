use icons::Icon;

fn draw_toolbar(app: &mut App, ui: &mut egui::Ui, bar: Rect) {
    let p = ui.painter();
    p.rect_filled(bar, 0.0, ui::header());
    let center = bar.center().y;
    let slot = |x, width| Rect::from_center_size(Pos2::new(x, center), Vec2::new(width, 47.0));
    let mut x = bar.left() + 36.0;
    for (tab, label, icon) in [
        (Tab::Editor, "Editor", Icon::Editor),
        (Tab::Library, "Library", Icon::Library),
    ] {
        let hit = toolbar_item(ui, slot(x, 52.0), label, icon, app.tab == tab, false);
        if hit.clicked() {
            app.tab = tab;
            app.popup = Popup::None;
        }
        x += 54.0;
    }
    let divider = |x| p.vline(x, center - 15.0..=center + 15.0, Stroke::new(1.0, ui::line()));
    divider(x - 19.0);
    let capture = toolbar_item(ui, slot(x + 18.0, 56.0), "Capture", Icon::Camera, app.capture_open, false);
    if capture.clicked() {
        app.capture_open = !app.capture_open;
        app.capture_pin = true;
        if app.capture_open {
            app.capture_just_opened = true;
        }
    }
    capture.on_hover_text("Capture  (Ctrl/Cmd Shift S)");
    let create = slot(x + 72.0, 50.0);
    let hit = toolbar_item(ui, create, "Create", Icon::Create, app.popup == Popup::Create, false);
    if hit.clicked() {
        app.open_popup(Popup::Create, create);
    }
    hit.on_hover_text("New picture");
    divider(x + 106.0);

    let compact = bar.width() < 1100.0;
    let export = Rect::from_center_size(Pos2::new(bar.right() - 70.0, center), Vec2::new(108.0, 33.0));
    let copy_width = if compact { 36.0 } else { 94.0 };
    let copy = Rect::from_min_size(export.min - Vec2::new(copy_width + 10.0, 0.0), Vec2::new(copy_width, export.height()));
    let tools = [
        Tool::Favorites, Tool::Arrow, Tool::Text, Tool::Callout, Tool::Shape,
        Tool::Stamp, Tool::Fill, Tool::Move, Tool::Selection, Tool::Blur,
    ];
    // Reserve the wider labels before centering the entire tool group.
    let left = x + 116.0;
    let right = copy.left() - 10.0;
    let step = ((right - left - 18.0) / 11.0).min(47.0);
    x = (left + right - step * 11.0 - 18.0) * 0.5;
    for tool in tools {
        let w = step + if matches!(tool, Tool::Favorites | Tool::Selection) { 9.0 } else { 0.0 };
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
                Tool::Favorites => {
                    app.apply_quick(app.quick_index);
                    app.tool = Tool::Favorites;
                }
                _ => {}
            }
        }
        let tip = if tool.shortcut().is_empty() {
            tool.label().to_string()
        } else {
            format!("{}  ({})", tool.label(), tool.shortcut())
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
    ax_button(&hit, "Copy All");
    ui::control(p, copy, &hit, false);
    p.rect_stroke(copy, ui::R8, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
    let icon = copy.left_center() + Vec2::new(18.0, 0.0);
    icons::copy(p, Rect::from_center_size(icon, Vec2::splat(17.0)), ui::text());
    if !compact {
        p.text(icon + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, "Copy All", FontId::proportional(13.0), ui::text());
    }
    if hit.clicked() {
        app.copy_all(ui.ctx());
    }
    hit.on_hover_text("Copy the flattened picture");

    let hit = ui.interact(export, Id::unique("export"), Sense::click());
    ax_button(&hit, "Export");
    p.rect_filled(export, ui::R8, if hit.hovered() || app.popup == Popup::Export { ui::accent_deep() } else { ui::accent() });
    let icon = export.left_center() + Vec2::new(19.0, 0.0);
    icons::export_mark(p, Rect::from_center_size(icon, Vec2::splat(17.0)), ui::on_accent());
    p.text(icon + Vec2::new(15.0, 0.0), Align2::LEFT_CENTER, "Export", ui::strong(13.0), ui::on_accent());
    icons::chevron(p, Rect::from_center_size(export.right_center() - Vec2::new(16.0, 0.0), Vec2::splat(13.0)), ui::on_accent());
    if hit.clicked() {
        app.open_popup(Popup::Export, export);
    }
    hit.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Export the picture");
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
    let color = if active { ui::select() } else if icon == Icon::Camera { ui::rec() } else { ui::text() };
    icons::paint(p, Rect::from_center_size(rect.center() - Vec2::new(0.0, 8.0), Vec2::splat(21.0)), icon, color);
    p.text(rect.center() + Vec2::new(0.0, 11.0), Align2::CENTER_CENTER, label,
        FontId::proportional(ui::T11), if active { ui::select() } else { ui::label() });
    hit
}
