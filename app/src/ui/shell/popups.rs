fn draw_popups(app: &mut App, ui: &mut egui::Ui) {
    if app.close_prompt {
        close_dialog(app, ui);
    }
    if app.prefs_open {
        prefs_panel(app, ui);
    }
    let popup = app.popup;
    let Some(anchor) = app.anchor else {
        return;
    };
    if popup == Popup::None {
        return;
    }
    let width = match popup {
        Popup::Color => 256.0,
        Popup::Help => 280.0,
        Popup::Shadow | Popup::Context => 220.0,
        _ => 180.0,
    };
    let mut rect = Rect::from_min_size(anchor.left_bottom() + Vec2::new(0.0, 6.0), Vec2::new(width, 40.0));
    if matches!(popup, Popup::Shadow | Popup::Color) {
        let height = match popup {
            Popup::Color if app.tool == Tool::Callout => 374.0,
            Popup::Color => 344.0,
            _ => 200.0,
        };
        let top = (anchor.center().y - height * 0.5)
            .max(ui::TITLE_H + ui::TOOLBAR_H + 8.0)
            .min(ui.max_rect().bottom() - height - 8.0);
        rect = Rect::from_min_size(Pos2::new(ui.max_rect().right() - app.panel_w - width - 10.0, top), Vec2::new(width, height));
    }
    if rect.right() > ui.max_rect().right() - 8.0 {
        rect = rect.translate(Vec2::new(ui.max_rect().right() - 8.0 - rect.right(), 0.0));
    }
    match popup {
        Popup::More => menu(app, ui, rect, &[
            ("Step", Tool::Step),
            ("Magnify", Tool::Magnify),
            ("Spotlight", Tool::Spotlight),
            ("Marker", Tool::Highlight),
            ("Pen", Tool::Pen),
            ("Eraser", Tool::Eraser),
            ("Crop", Tool::Crop),
            ("Cut-out", Tool::CutOut),
            ("Pixelate", Tool::Pixelate),
        ]),
        Popup::Shape => {
            let kinds = [
                ShapeKind::Rect,
                ShapeKind::RoundRect,
                ShapeKind::Ellipse,
                ShapeKind::Line,
                ShapeKind::Polygon,
            ];
            let h = kinds.len() as f32 * 28.0 + 8.0;
            rect.max.y = rect.min.y + h;
            paint_menu_bg(ui, rect);
            app.popup_rect = Some(rect);
            for (i, kind) in kinds.into_iter().enumerate() {
                let row = Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0 + i as f32 * 28.0), Vec2::new(rect.width() - 8.0, 26.0));
                if row_button(ui, row, kind.label(), app.shape_kind == kind) {
                    app.shape_kind = kind;
                    app.tool = Tool::Shape;
                    app.popup = Popup::None;
                }
            }
        }
        Popup::Stamp => {
            let h = StampKind::ALL.len() as f32 * 28.0 + 8.0;
            rect.max.y = rect.min.y + h;
            paint_menu_bg(ui, rect);
            app.popup_rect = Some(rect);
            for (i, kind) in StampKind::ALL.into_iter().enumerate() {
                let row = Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0 + i as f32 * 28.0), Vec2::new(rect.width() - 8.0, 26.0));
                if row_button(ui, row, kind.label(), app.stamp_kind == kind) {
                    app.stamp_kind = kind;
                    app.tool = Tool::Stamp;
                    app.popup = Popup::None;
                }
            }
        }
        Popup::Create => action_menu(app, ui, rect, &["Blank picture", "Paste picture", "Start capture"]),
        Popup::Export => action_menu(app, ui, rect, &["PNG…", "JPEG…", "Copy picture"]),
        Popup::Shadow => shadow_popup(app, ui, rect),
        Popup::Context => action_menu(app, ui, rect, &[
            "Align left",
            "Align center",
            "Align right",
            "Align top",
            "Align middle",
            "Align bottom",
            "Distribute",
            "Bring forward",
            "Send back",
            "To front",
            "To back",
            "Lock",
            "Group",
            "Ungroup",
        ]),
        Popup::Zoom => action_menu(app, ui, rect, &["Fit", "50%", "72%", "100%", "150%"]),
        Popup::Effects => action_menu(app, ui, rect, &["Border", "Drop shadow", "Torn edge", "Grayscale", "Brighten"]),
        Popup::Theme => action_menu(app, ui, rect, &["System", "Dark", "Light"]),
        Popup::Help => help_popup(app, ui, rect),
        Popup::Color => color_popup(app, ui, rect),
        Popup::None => {}
    }
}

fn menu(app: &mut App, ui: &mut egui::Ui, mut rect: Rect, items: &[(&str, Tool)]) {
    rect.max.y = rect.min.y + items.len() as f32 * 28.0 + 8.0;
    paint_menu_bg(ui, rect);
    app.popup_rect = Some(rect);
    for (i, (label, tool)) in items.iter().enumerate() {
        let row = Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0 + i as f32 * 28.0), Vec2::new(rect.width() - 8.0, 26.0));
        let choose = menu_row(ui, row, label, app.tool == *tool, 32.0);
        icons::paint(
            ui.painter(),
            Rect::from_center_size(Pos2::new(row.left() + 14.0, row.center().y), Vec2::splat(ui::S16)),
            icons::Icon::for_tool(*tool),
            if app.tool == *tool { ui::icon_blue() } else { ui::text() },
        );
        if choose {
            app.tool = *tool;
            app.popup = Popup::None;
        }
    }
}

fn action_menu(app: &mut App, ui: &mut egui::Ui, mut rect: Rect, items: &[&str]) {
    rect.max.y = rect.min.y + items.len() as f32 * 28.0 + 8.0;
    if rect.bottom() > ui.max_rect().bottom() - 8.0 {
        let top = (app.anchor.unwrap().top() - rect.height() - 6.0).max(8.0);
        rect = Rect::from_min_size(Pos2::new(rect.left(), top), rect.size());
    }
    paint_menu_bg(ui, rect);
    app.popup_rect = Some(rect);
    let mut chosen = None;
    for (i, label) in items.iter().enumerate() {
        let row = Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0 + i as f32 * 28.0), Vec2::new(rect.width() - 8.0, 26.0));
        if row_button(ui, row, label, app.popup == Popup::Theme && app.theme_mode == i as u8) {
            chosen = Some(*label);
        }
    }
    if let Some(label) = chosen {
        app.popup = Popup::None;
        match label {
            "Blank picture" => app.new_blank(),
            "Paste picture" => app.paste_image(),
            "Start capture" => app.begin_capture(),
            "PNG…" => app.export_dialog(false),
            "JPEG…" => app.export_dialog(true),
            "Copy picture" => {
                let ctx = ui.ctx().clone();
                app.copy_all(&ctx);
            }
            "Shadow on" => {
                app.style.shadow = true;
                app.restyle_selected();
            }
            "Shadow off" => {
                app.style.shadow = false;
                app.restyle_selected();
            }
            "Align left" => app.perform("align-left"),
            "Align center" => app.perform("align-center"),
            "Align right" => app.perform("align-right"),
            "Align top" => app.perform("align-top"),
            "Align middle" => app.perform("align-middle"),
            "Align bottom" => app.perform("align-bottom"),
            "Distribute" => app.perform("distribute-h"),
            "Bring forward" => app.perform("forward"),
            "Send back" => app.perform("back"),
            "To front" => app.perform("front"),
            "To back" => app.perform("to-back"),
            "Lock" => app.perform("lock"),
            "Group" => app.perform("group"),
            "Ungroup" => app.perform("ungroup"),
            "Fit" => app.zoom = fit_zoom(app, ui.max_rect()),
            "50%" => app.zoom = 0.5,
            "72%" => app.zoom = 0.72,
            "100%" => app.zoom = 1.0,
            "150%" => app.zoom = 1.5,
            "Border" => app.bake_effect("border"),
            "Drop shadow" => app.bake_effect("shadow"),
            "Torn edge" => app.bake_effect("torn"),
            "Grayscale" => app.bake_effect("gray"),
            "Brighten" => app.bake_effect("bright"),
            "System" => app.set_theme(0, "System"),
            "Dark" => app.set_theme(1, "Dark"),
            "Light" => app.set_theme(2, "Light"),
            _ => {}
        }
    }
}

fn fit_zoom(app: &App, screen: Rect) -> f32 {
    let avail_w = (screen.width() - if app.show_panel { app.panel_w } else { 0.0 } - 40.0).max(40.0);
    let avail_h = (screen.height() - ui::TITLE_H - ui::TOOLBAR_H - ui::STATUS_H - ui::TRAY_H - 40.0).max(40.0);
    (avail_w / app.image.width() as f32).min(avail_h / app.image.height() as f32).clamp(0.1, 4.0)
}

fn help_popup(app: &mut App, ui: &mut egui::Ui, mut rect: Rect) {
    rect.max.y = rect.min.y + 168.0;
    paint_menu_bg(ui, rect);
    app.popup_rect = Some(rect);
    let lines = [
        "Drag on the picture to mark it.",
        "Cmd/Ctrl Z undo, Shift redo.",
        "Cmd/Ctrl C V copy and paste marks.",
        "Arrow keys nudge. Delete removes.",
        "Cmd/Ctrl Shift S starts a capture.",
        "Space drag pans. Cmd/Ctrl scroll zooms.",
    ];
    for (i, line) in lines.iter().enumerate() {
        ui.painter().text(
            rect.min + Vec2::new(10.0, 14.0 + i as f32 * 24.0),
            Align2::LEFT_CENTER,
            *line,
            FontId::proportional(12.0),
            ui::text(),
        );
    }
}

fn color_popup(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    paint_menu_bg(ui, rect);
    app.popup_rect = Some(rect);
    let colors = [
        [231, 16, 16, 255],
        [242, 95, 92, 255],
        [255, 176, 46, 255],
        [255, 209, 102, 255],
        [46, 160, 67, 255],
        [0, 124, 199, 255],
        [255, 255, 255, 255],
        [20, 22, 22, 255],
    ];
    for (i, color) in colors.iter().enumerate() {
        let r = Rect::from_min_size(rect.min + Vec2::new(15.0 + i as f32 * 29.0, 14.0), Vec2::splat(22.0));
        ui.painter().rect_filled(r, 6.0, Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]));
        if ui.interact(r, Id::unique(("swatch", i)), Sense::click()).clicked() {
            app.style.rgba = *color;
            app.hex_draft = format!("{:02X}{:02X}{:02X}", color[0], color[1], color[2]);
            app.remember_color(*color);
            update_selection(app);
        }
    }
    ui.painter().text(rect.min + Vec2::new(15.0, 56.0), Align2::LEFT_CENTER, "Recent", FontId::proportional(12.0), ui::label());
    if app.recent_colors.is_empty() {
        ui.painter().text(rect.min + Vec2::new(76.0, 56.0), Align2::LEFT_CENTER, "No recent colors", FontId::proportional(12.0), ui::muted());
    }
    for (i, color) in app.recent_colors.clone().iter().enumerate().take(6) {
        let r = Rect::from_min_size(rect.min + Vec2::new(76.0 + i as f32 * 28.0, 47.0), Vec2::splat(18.0));
        ui.painter().rect_filled(r, 5.0, Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]));
        if ui.interact(r, Id::unique(("recent", i)), Sense::click()).clicked() {
            app.style.rgba = *color;
            app.hex_draft = format!("{:02X}{:02X}{:02X}", color[0], color[1], color[2]);
            update_selection(app);
        }
    }
    egui::Area::new(Id::unique("color-sliders"))
        .movable(false)
        .fixed_pos(rect.min + Vec2::new(15.0, 78.0))
        .show(ui.ctx(), |ui| {
            ui.set_width(rect.width() - 30.0);
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 7.0);
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label("#");
                if ui.add(egui::TextEdit::singleline(&mut app.hex_draft).desired_width(90.0).hint_text("RRGGBB")).changed() {
                    let hex = app.hex_draft.clone();
                    app.apply_hex(&hex);
                    changed = true;
                }
                if ui.button("Eyedropper").clicked() {
                    app.picking = true;
                    app.popup = Popup::None;
                }
            });
            ui.separator();
            changed |= ui.add(egui::Slider::new(&mut app.style.start_size, 0.0..=8.0).text("Start")).changed();
            changed |= ui.add(egui::Slider::new(&mut app.style.end_size, 0.5..=8.0).text("End")).changed();
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut app.style.curved, "Curved arrow").changed();
                let mut filled = app.style.fill[3] > 0;
                if ui.checkbox(&mut filled, "Fill").changed() {
                    app.style.fill = app.style.rgba;
                    app.style.fill[3] = if filled { 255 } else { 0 };
                    changed = true;
                }
            });
            ui.separator();
            changed |= ui.add(egui::Slider::new(&mut app.style.font_size, 10.0..=64.0).text("Font")).changed();
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut app.style.bold, "Bold").changed();
                changed |= ui.checkbox(&mut app.style.italic, "Italic").changed();
                changed |= ui.checkbox(&mut app.style.underline, "Underline").changed();
            });
            ui.horizontal(|ui| {
                ui.label("Typeface");
                changed |= ui.selectable_value(&mut app.style.font_family, 0, "Sans").changed();
                changed |= ui.selectable_value(&mut app.style.font_family, 1, "Mono").changed();
            });
            ui.horizontal(|ui| {
                ui.label("Align");
                for (n, label) in [(0u8, "Left"), (1, "Center"), (2, "Right")] {
                    changed |= ui.selectable_value(&mut app.style.align, n, label).changed();
                }
            });
            if app.tool == crate::model::Tool::Callout {
                ui.horizontal(|ui| {
                    for (n, label) in [(0u8, "Balloon"), (1, "Box"), (2, "Oval"), (3, "Cloud")] {
                        changed |= ui.selectable_value(&mut app.style.balloon, n, label).changed();
                    }
                });
            }
            if changed {
                update_selection(app);
            }
        });
}

fn shadow_popup(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    paint_menu_bg(ui, rect);
    app.popup_rect = Some(rect);
    let strong = Rect::from_min_size(rect.min + Vec2::new(8.0, 16.0), Vec2::new(134.0, 28.0));
    if row_button(ui, strong, "Strong shadow", false) {
        app.perform("strong-shadow");
        app.popup = Popup::None;
    }
    for i in 0..9 {
        let dx = (i % 3) as f32 - 1.0;
        let dy = (i / 3) as f32 - 1.0;
        let center = rect.right_top() + Vec2::new(-38.0 + dx * 18.0, 36.0 + dy * 18.0);
        let cell = Rect::from_center_size(center, Vec2::splat(17.0));
        let on = app.style.shadow && app.style.shadow_dx == dx * 8.0 && app.style.shadow_dy == dy * 8.0;
        let hit = ui.interact(cell, Id::unique(("shadow-dir", i)), Sense::click());
        ui::control(ui.painter(), cell, &hit, on);
        ui.painter().circle_filled(center, 3.0, if on { ui::select() } else { ui::label() });
        if hit.clicked() {
            app.style.shadow = true;
            app.style.shadow_dx = dx * 8.0;
            app.style.shadow_dy = dy * 8.0;
            update_selection(app);
        }
    }
    egui::Area::new(Id::unique("shadow-sliders"))
        .movable(false)
        .fixed_pos(rect.min + Vec2::new(8.0, 72.0))
        .show(ui.ctx(), |ui| {
            ui.set_max_width(rect.width() - 16.0);
            let mut changed = ui.add(egui::Slider::new(&mut app.style.shadow_dx, -40.0..=40.0).text("Offset X")).changed();
            changed |= ui.add(egui::Slider::new(&mut app.style.shadow_dy, -40.0..=40.0).text("Offset Y")).changed();
            changed |= ui.add(egui::Slider::new(&mut app.style.shadow_blur, 0.0..=24.0).text("Blur")).changed();
            changed |= ui.add(egui::Slider::new(&mut app.style.shadow_opacity, 0.0..=100.0).text("Opacity")).changed();
            if changed {
                app.style.shadow = true;
                update_selection(app);
            }
        });
}

fn close_dialog(app: &mut App, ui: &mut egui::Ui) {
    let rect = Rect::from_center_size(ui.max_rect().center(), Vec2::new(300.0, 110.0));
    paint_menu_bg(ui, rect);
    ui.painter().text(
        rect.min + Vec2::new(16.0, 28.0),
        Align2::LEFT_CENTER,
        "This document has unsaved changes.",
        FontId::proportional(13.0),
        ui::text(),
    );
    let save = Rect::from_min_size(rect.min + Vec2::new(16.0, 64.0), Vec2::new(70.0, 28.0));
    let drop = Rect::from_min_size(rect.min + Vec2::new(96.0, 64.0), Vec2::new(100.0, 28.0));
    let cancel = Rect::from_min_size(rect.min + Vec2::new(206.0, 64.0), Vec2::new(74.0, 28.0));
    if row_button(ui, save, "Save", false) {
        app.perform("save");
        app.close_doc();
    }
    if row_button(ui, drop, "Don't save", false) {
        app.dirty = false;
        app.close_doc();
    }
    if row_button(ui, cancel, "Cancel", false) {
        app.close_prompt = false;
    }
}

fn prefs_panel(app: &mut App, ui: &mut egui::Ui) {
    let rect = Rect::from_center_size(ui.max_rect().center(), Vec2::new(390.0, 180.0));
    paint_menu_bg(ui, rect);
    ui.painter().text(rect.min + Vec2::new(16.0, 24.0), Align2::LEFT_CENTER, "Preferences", ui::strong(16.0), ui::text());
    ui.painter().text(
        rect.min + Vec2::new(16.0, 56.0),
        Align2::LEFT_CENTER,
        "Global shortcut: Cmd/Ctrl Shift S",
        FontId::proportional(12.0),
        ui::text(),
    );
    let note = if app.hotkey_note.is_empty() {
        "Global shortcut status unavailable.".to_string()
    } else {
        app.hotkey_note.clone()
    };
    let text = ui.painter().layout(note, FontId::proportional(12.0), ui::label(), rect.width() - 32.0);
    ui.painter().galley(rect.min + Vec2::new(16.0, 78.0), text, ui::label());
    let close = Rect::from_min_size(rect.min + Vec2::new(16.0, 136.0), Vec2::new(80.0, 28.0));
    if row_button(ui, close, "Close", false) {
        app.prefs_open = false;
    }
}

fn paint_menu_bg(ui: &egui::Ui, rect: Rect) {
    ui::shadow(ui.painter(), rect, 12);
    ui.painter().rect_filled(rect, ui::R12, ui::popup());
    ui.painter().rect_stroke(rect, ui::R12, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
}

fn row_button(ui: &egui::Ui, rect: Rect, label: &str, on: bool) -> bool {
    menu_row(ui, rect, label, on, 8.0)
}

fn menu_row(ui: &egui::Ui, rect: Rect, label: &str, on: bool, indent: f32) -> bool {
    let resp = ui.interact(rect, Id::unique(("row", label)), Sense::click());
    ui::control(ui.painter(), rect, &resp, on);
    ui.painter().text(rect.left_center() + Vec2::new(indent, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.0), if on { ui::select() } else { ui::text() });
    resp.clicked()
}

fn scroll_bar(app: &mut App, ui: &mut egui::Ui, _screen: Rect) {
    let Some(job) = app.scroll_job.as_ref() else {
        return;
    };
    if app.screenshot.is_some() {
        return;
    }
    let status = if job.waiting { "Scrolling" } else { "Finishing" };
    let label = format!("{status}  frame {}", job.frames);
    let mut stop = false;
    let width = ui.input(|i| i.viewport().monitor_size).map(|s| s.x).unwrap_or(1440.0);
    ui.ctx().show_viewport_immediate(
        egui::ViewportId::from_hash_of("snapwise-scrolling"),
        egui::ViewportBuilder::default()
            .with_title("Scrolling")
            .with_inner_size([220.0, 64.0])
            .with_position(egui::pos2((width - 240.0).max(8.0), 28.0))
            .with_always_on_top()
            .with_resizable(false),
        |ui, _| {
            ui.label(label.clone());
            if ui.button("Stop").clicked() {
                stop = true;
            }
        },
    );
    if stop {
        app.stop_scroll();
    }
}
