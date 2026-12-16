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
            app.style.rgba = ink;
            app.remember_color(ink);
            update_selection(app);
        }
    }
    property_slider(app, ui, row(266.0, 28.0), false);
    property_slider(app, ui, row(308.0, 28.0), true);
    let shadow = row(352.0, 28.0);
    let options = Rect::from_min_size(shadow.min, Vec2::new(88.0, shadow.height()));
    let hit = ui.interact(options, Id::unique("shadow"), Sense::click());
    ax_button(&hit, "Shadow options");
    p.text(options.left_center(), Align2::LEFT_CENTER, "Shadow", FontId::proportional(13.0), ui::label());
    icons::chevron(p, Rect::from_center_size(options.left_center() + Vec2::new(63.0, 0.0), Vec2::splat(13.0)), ui::label());
    if hit.on_hover_text("Shadow direction and strength").clicked() {
        app.open_popup(Popup::Shadow, options);
    }
    let toggle = Rect::from_center_size(Pos2::new(right - 17.0, shadow.center().y), Vec2::new(34.0, 20.0));
    let hit = ui.interact(toggle.expand(3.0), Id::unique("toggle-shadow"), Sense::click());
    ax_check(&hit, "Shadow", app.style.shadow);
    if hit.clicked() {
        if !app.selected.is_empty() {
            app.push_undo();
        }
        app.style.shadow = !app.style.shadow;
        update_selection(app);
    }
    p.rect_filled(toggle, 10.0, if app.style.shadow { ui::accent() } else { ui::track_off() });
    let t = ui.ctx().animate_bool_with_time(hit.id, app.style.shadow, 0.12);
    p.circle_filled(toggle.left_center() + Vec2::new(10.0 + t * 14.0, 0.0), 7.5, ui::knob());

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

fn property_slider(app: &mut App, ui: &egui::Ui, row: Rect, opacity: bool) {
    let p = ui.painter();
    let (label, min, max, unit) = if opacity { ("Opacity", 5.0, 100.0, "%") } else { ("Width", 1.0, 32.0, " px") };
    let track = Rect::from_min_max(row.left_top() + Vec2::new(64.0, 0.0), row.right_bottom() - Vec2::new(60.0, 0.0));
    let hit = ui.interact(track.expand2(Vec2::new(5.0, 0.0)), Id::unique(("property", label)), Sense::click_and_drag());
    if !app.selected.is_empty() && (hit.clicked() || hit.drag_started()) {
        app.push_undo();
    }
    if let Some(point) = hit.interact_pointer_pos().filter(|_| hit.clicked() || hit.dragged() || hit.drag_stopped()) {
        let new = egui::remap_clamp(point.x, track.x_range(), min..=max).round();
        if opacity { app.style.opacity = new; } else { app.style.width = new; }
        update_selection(app);
    }
    let value = if opacity { app.style.opacity } else { app.style.width };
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
    let recent = Rect::from_min_size(Pos2::new(bar.left() + 18.0, bar.top()), Vec2::new(76.0, bar.height()));
    let tag = Rect::from_min_size(Pos2::new(recent.right() + 12.0, bar.top()), Vec2::new(52.0, bar.height()));
    let recent_on = app.tray == TrayTab::Recent;
    let active = if recent_on { recent } else { tag };
    crate::brand::gradient_band(p, Rect::from_min_size(active.left_bottom() - Vec2::new(0.0, 2.0), Vec2::new(active.width(), 2.0)));
    icons::clock(&p, Rect::from_center_size(Pos2::new(recent.left() + 10.0, recent.center().y), Vec2::splat(14.0)), if recent_on { ui::select() } else { ui::label() });
    p.text(Pos2::new(recent.left() + 22.0, recent.center().y), Align2::LEFT_CENTER, "Recent", FontId::proportional(12.0), if recent_on { ui::select() } else { ui::label() });
    let tag_color = if recent_on { ui::label() } else { ui::select() };
    icons::tag(p, Rect::from_center_size(Pos2::new(tag.left() + 8.0, tag.center().y), Vec2::splat(15.0)), tag_color);
    p.text(Pos2::new(tag.left() + 20.0, tag.center().y), Align2::LEFT_CENTER, "Tag", FontId::proportional(12.0), tag_color);
    let recent_r = ui.interact(recent, Id::unique("tray-recent"), Sense::click());
    ax_button(&recent_r, "Recent");
    if recent_r.clicked() {
        app.tray = TrayTab::Recent;
    }
    let tag_r = ui.interact(tag, Id::unique("tray-tag"), Sense::click());
    ax_button(&tag_r, "Tag");
    if tag_r.clicked() {
        app.tray = TrayTab::Tag;
    }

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
    if app.tray == TrayTab::Tag {
        let field = Rect::from_min_size(tray.min + Vec2::new(12.0, 16.0), Vec2::new(280.0, 28.0));
        let mut text = app.tag_draft.clone();
        egui::Area::new(Id::unique("tags"))
            .fixed_pos(field.min)
            .show(ui.ctx(), |ui| {
                ui.add(egui::TextEdit::singleline(&mut text).desired_width(220.0).hint_text("tag, another"));
                if ui.button("Save tags").clicked() {
                    app.tag_draft = text.clone();
                    app.save_tags();
                }
            });
        if text != app.tag_draft {
            app.tag_draft = text;
        }
        return;
    }
    let mut x = tray.left() + 16.0;
    let mut ids = app.recent_ids();
    if canvas::is_start(app) {
        ids.retain(|id| id != "current");
    }
    if ids.is_empty() {
        icons::clock(p, Rect::from_center_size(tray.center() - Vec2::new(0.0, 13.0), Vec2::splat(22.0)), ui::muted());
        p.text(tray.center() + Vec2::new(0.0, 13.0), Align2::CENTER_CENTER,
            "Your recent captures will appear here", FontId::proportional(13.0), ui::muted());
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
        if hit.clicked() && app.persist && !selected {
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

