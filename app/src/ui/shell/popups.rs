fn draw_popups(app: &mut App, ui: &mut egui::Ui) {
    if app.gallery.is_some() {
        draw_window_gallery(app, ui);
        return;
    }
    if app.close_prompt {
        close_dialog(app, ui);
    }
    if app.prefs_open {
        prefs_panel(app, ui);
    }
    if app.settings_open {
        settings_panel(app, ui);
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
        Popup::Context => 220.0,
        Popup::ShotMode => 210.0,
        _ => 180.0,
    };
    let mut rect = Rect::from_min_size(anchor.left_bottom() + Vec2::new(0.0, 6.0), Vec2::new(width, 40.0));
    if popup == Popup::Color {
        let height = if app.tool == Tool::Callout { 374.0 } else { 344.0 };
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
        Popup::ShotMode => shot_mode_menu(app, ui, rect),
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
    rect.max.y = rect.min.y + 192.0;
    paint_menu_bg(ui, rect);
    app.popup_rect = Some(rect);
    let lines = [
        "Drag on the picture to mark it.",
        "Cmd/Ctrl Z undo, Shift redo.",
        "Cmd/Ctrl C V copy and paste marks.",
        "Arrow keys nudge. Delete removes.",
        "Shortcuts live in Settings.",
        "Screenshot options are in Preferences.",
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
            app.hex_draft = format!("{:02X}{:02X}{:02X}", color[0], color[1], color[2]);
            app.set_ink(*color);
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
            app.hex_draft = format!("{:02X}{:02X}{:02X}", color[0], color[1], color[2]);
            app.set_ink(*color);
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

fn draw_window_gallery(app: &mut App, ui: &mut egui::Ui) {
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.cancel_window_pick();
        return;
    }
    if let Some(gallery) = app.gallery.as_mut() {
        for (i, shot) in gallery.shots.iter_mut().enumerate() {
            if shot.thumb.is_some() {
                continue;
            }
            let Some(img) = shot.pixels.take() else { continue };
            let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            shot.thumb = Some(ui.ctx().load_texture(format!("win-{i}-{}", shot.id), color, egui::TextureOptions::LINEAR));
        }
    }
    let screen = ui.max_rect();
    let _ = ui.interact(screen, Id::unique("gallery-block"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(150));
    let size = Vec2::new((screen.width() - 48.0).clamp(520.0, 980.0), (screen.height() - 80.0).clamp(420.0, 700.0));
    let panel = Rect::from_center_size(screen.center(), size);
    paint_menu_bg(ui, panel);
    ui.painter().text(
        panel.min + Vec2::new(20.0, 28.0),
        Align2::LEFT_CENTER,
        "Select App Window",
        ui::strong(16.0),
        ui::text(),
    );
    let body = Rect::from_min_max(panel.min + Vec2::new(16.0, 52.0), Pos2::new(panel.right() - 16.0, panel.bottom() - 64.0));
    let loading = app.gallery.as_ref().is_some_and(|gallery| gallery.loading);
    let empty = app.gallery.as_ref().is_some_and(|gallery| !gallery.loading && gallery.shots.is_empty());
    if loading {
        ui.painter().text(body.center(), Align2::CENTER_CENTER, "Loading windows…", FontId::proportional(14.0), ui::label());
    } else if empty {
        ui.painter().text(body.center(), Align2::CENTER_CENTER, "No open windows.", FontId::proportional(14.0), ui::label());
    } else {
        let ctx = ui.ctx().clone();
        egui::Area::new(Id::unique("window-gallery"))
            .order(egui::Order::Foreground)
            .fixed_pos(body.min)
            .show(&ctx, |ui| {
                ui.set_width(body.width());
                egui::ScrollArea::vertical()
                    .id_salt("window-gallery-scroll")
                    .max_height(body.height())
                    .show(ui, |ui| {
                        ui.set_min_width(body.width());
                        let cols = 3usize;
                        let gap = 12.0;
                        let cell_w = ((body.width() - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
                        let count = app.gallery.as_ref().map(|gallery| gallery.shots.len()).unwrap_or(0);
                        let mut index = 0;
                        while index < count {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for _ in 0..cols {
                                    if index >= count {
                                        break;
                                    }
                                    let i = index;
                                    index += 1;
                                    let selected = app.gallery.as_ref().and_then(|gallery| gallery.selected) == Some(i);
                                    let label = app
                                        .gallery
                                        .as_ref()
                                        .and_then(|gallery| gallery.shots.get(i))
                                        .map(window_label)
                                        .unwrap_or_default();
                                    let tex = app.gallery.as_ref().and_then(|gallery| {
                                        gallery.shots.get(i).and_then(|shot| shot.thumb.as_ref().map(|thumb| thumb.id()))
                                    });
                                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(cell_w, 196.0), Sense::click());
                                    ui.painter().rect_filled(rect, 10.0, ui::surface_2());
                                    if let Some(tex) = tex {
                                        let thumb = Rect::from_min_size(rect.min + Vec2::new(8.0, 8.0), Vec2::new(cell_w - 16.0, 142.0));
                                        ui.painter().image(tex, thumb, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                    } else {
                                        // The picture is still being taken (picker.swift); the name is already here.
                                        let thumb = Rect::from_min_size(rect.min + Vec2::new(8.0, 8.0), Vec2::new(cell_w - 16.0, 142.0));
                                        ui.painter().rect_filled(thumb, 6.0, ui::surface_3());
                                        ui.painter().text(thumb.center(), Align2::CENTER_CENTER, "…", FontId::proportional(18.0), ui::text_faint());
                                    }
                                    let galley = ui.painter().layout(label, FontId::proportional(12.0), ui::text(), cell_w - 16.0);
                                    ui.painter().galley(rect.min + Vec2::new(8.0, 156.0), galley, ui::text());
                                    if selected {
                                        ui.painter().rect_stroke(rect, 10.0, Stroke::new(3.0, ui::select()), egui::StrokeKind::Inside);
                                    } else if resp.hovered() {
                                        ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0, ui::line()), egui::StrokeKind::Inside);
                                    }
                                    if resp.double_clicked() {
                                        app.choose_window(i);
                                        app.confirm_window();
                                    } else if resp.clicked() {
                                        app.choose_window(i);
                                    }
                                }
                            });
                            ui.add_space(gap);
                        }
                    });
            });
    }
    let grabbing = app.gallery.as_ref().is_some_and(|gallery| gallery.grab.is_some());
    let chosen = app.gallery.as_ref().is_some_and(|gallery| gallery.selected.is_some());
    let cancel = Rect::from_min_size(Pos2::new(panel.right() - 196.0, panel.bottom() - 48.0), Vec2::new(84.0, 32.0));
    let ok = Rect::from_min_size(Pos2::new(panel.right() - 100.0, panel.bottom() - 48.0), Vec2::new(80.0, 32.0));
    if row_button(ui, cancel, "Cancel", false) && !grabbing {
        app.cancel_window_pick();
        return;
    }
    if row_button(ui, ok, if grabbing { "…" } else { "OK" }, chosen) && chosen && !grabbing {
        app.confirm_window();
    }
}

fn window_label(shot: &crate::state::WindowShot) -> String {
    if shot.title.is_empty() {
        shot.owner.clone()
    } else if shot.owner.is_empty() || shot.title.starts_with(&shot.owner) {
        shot.title.clone()
    } else {
        format!("{} — {}", shot.owner, shot.title)
    }
}

fn shot_mode_menu(app: &mut App, ui: &mut egui::Ui, mut rect: Rect) {
    let items = [
        (0u8, crate::i18n::t(crate::i18n::Key::ModeRegion)),
        (1u8, crate::i18n::t(crate::i18n::Key::Window)),
        (3u8, crate::i18n::t(crate::i18n::Key::ModeScroll)),
    ];
    rect.max.y = rect.min.y + items.len() as f32 * 28.0 + 8.0;
    paint_menu_bg(ui, rect);
    app.popup_rect = Some(rect);
    for (i, (mode, label)) in items.into_iter().enumerate() {
        let row = Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0 + i as f32 * 28.0), Vec2::new(rect.width() - 8.0, 26.0));
        if row_button(ui, row, label, app.caps.selection == mode) {
            if mode == 1 {
                app.start_window_shot();
            } else {
                app.set_shot_mode(mode);
                app.popup = Popup::None;
            }
        }
    }
}

fn prefs_panel(app: &mut App, ui: &mut egui::Ui) {
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        if app.cap_menu != 0 {
            app.cap_menu = 0;
        } else {
            app.prefs_open = false;
        }
    }
    let rect = Rect::from_center_size(ui.max_rect().center(), Vec2::new(680.0, 448.0));
    paint_menu_bg(ui, rect);
    ui.painter().text(rect.min + Vec2::new(16.0, 24.0), Align2::LEFT_CENTER, "Preferences", ui::strong(16.0), ui::text());
    let close = Rect::from_min_size(rect.right_top() + Vec2::new(-96.0, 12.0), Vec2::new(80.0, 28.0));
    if row_button(ui, close, "Close", false) {
        app.cap_menu = 0;
        app.prefs_open = false;
    }
    ui.painter().text(
        rect.min + Vec2::new(16.0, 56.0),
        Align2::LEFT_CENTER,
        &format!("Global shortcut: {}", app.keys.get("shot").label()),
        FontId::proportional(12.0),
        ui::text(),
    );
    let note = if app.hotkey_note.is_empty() {
        "Global shortcut status unavailable.".to_string()
    } else {
        app.hotkey_note.clone()
    };
    let text = ui.painter().layout(note, FontId::proportional(12.0), ui::label(), rect.width() - 32.0);
    let note_h = text.size().y;
    ui.painter().galley(rect.min + Vec2::new(16.0, 74.0), text, ui::label());
    let options = Rect::from_min_max(
        Pos2::new(rect.left() + 16.0, rect.top() + 86.0 + note_h),
        Pos2::new(rect.right() - 16.0, rect.bottom() - 12.0),
    );
    crate::ui::capture_panel::show_options(app, ui, options);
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
