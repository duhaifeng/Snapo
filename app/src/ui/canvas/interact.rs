fn interact(app: &mut App, ui: &mut egui::Ui, canvas: Rect, view: &View) {
    app.shift_key = ui.input(|i| i.modifiers.shift);
    app.alt_key = ui.input(|i| i.modifiers.alt);
    let response = ui.interact(canvas, Id::unique("canvas"), Sense::click_and_drag());
    // 填充工具只认指针下的位置。留着选中项的话，挑颜色会改到它的描边，拖拽也会先抓到它的手柄。
    if app.tool == Tool::Fill {
        app.selected.clear();
        app.region_sel = None;
    }
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta);
        let mut zoom_delta = ui.input(|i| i.zoom_delta());
        let wheel_zoom = ui.input(|i| {
            i.events.iter().fold(0.0, |acc, event| match event {
                egui::Event::MouseWheel { delta, modifiers, .. } if modifiers.command => acc + delta.y,
                _ => acc,
            })
        });
        if wheel_zoom.abs() > 0.0 && (zoom_delta - 1.0).abs() < 0.001 {
            zoom_delta = (1.0 + wheel_zoom * 0.002).clamp(0.5, 2.0);
        }
        if (zoom_delta - 1.0).abs() > 0.001 {
            if let Some(cursor) = ui.input(|i| i.pointer.hover_pos()) {
                let before = view.to_image(cursor);
                app.zoom = (app.zoom * zoom_delta).clamp(0.1, 8.0);
                let after = View::new(canvas, app.image.width() as f32, app.image.height() as f32, app.zoom, app.pan);
                let now = after.to_screen(before);
                app.pan += cursor - now;
            }
        } else if scroll.length() > 0.0 {
            app.pan += scroll;
        }
        ui.ctx().set_cursor_icon(if space {
            egui::CursorIcon::Grab
        } else if app.tool == Tool::Move {
            egui::CursorIcon::Move
        } else if app.tool == Tool::Eraser {
            // 系统没有橡皮光标，藏起指针，由画布自己画橡皮形状。
            egui::CursorIcon::None
        } else {
            egui::CursorIcon::Crosshair
        });
        // 悬停在手柄上（含画布边缘的手柄）时显示拉缩光标；放在后面以覆盖工具光标。
        if !space && app.drag.is_none() && app.tool != Tool::Eraser {
            if let Some(p) = ui.input(|i| i.pointer.hover_pos()) {
                let grip = mark_handle_hit(app, view, p)
                    .and_then(|(id, handle, _)| app.marks.iter().find(|m| m.id == id).map(|m| handle_cursor(m.uses_box_handles(), handle as usize)))
                    .or_else(|| image_handle(view, p).map(|h| handle_cursor(true, h)));
                if let Some(icon) = grip {
                    ui.ctx().set_cursor_icon(icon);
                }
            }
        }
    }
    // 拖手柄时指针可能滑出手柄范围，光标仍保持拉缩形状。
    match &app.drag {
        Some(Drag::ResizeMark { id, handle, .. }) => {
            if let Some(mark) = app.marks.iter().find(|m| m.id == *id) {
                ui.ctx().set_cursor_icon(handle_cursor(mark.uses_box_handles(), *handle as usize));
            }
        }
        Some(Drag::ResizeImage { handle, .. }) => ui.ctx().set_cursor_icon(handle_cursor(true, *handle)),
        _ => {}
    }

    let Some(pointer) = response.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.hover_pos())) else {
        return;
    };
    if !canvas.contains(pointer) && app.drag.is_none() {
        return;
    }
    let image_pt = view.to_image(pointer);
    if let Some((start, end, _)) = same_frame_stroke(ui) {
        let a = view.to_image(start);
        let b = view.to_image(end);
        if dist(a, b) >= 3.0 && app.drag.is_none() && !space && stroke_tool(app.tool) {
            commit_new(app, a, b);
            return;
        }
    }

    if space && response.drag_started() {
        app.drag = Some(Drag::Pan {
            origin: pointer,
            pan: app.pan,
        });
    }
    if let Some(Drag::Pan { origin, pan }) = app.drag.clone() {
        if response.dragged() {
            app.pan = pan + (pointer - origin);
        }
        if response.drag_stopped() {
            app.drag = None;
        }
        return;
    }

    if response.drag_started() {
        app.popup = crate::state::Popup::None;
        // Decide from where the button went down. The drag is only recognised
        // after the pointer has already moved, and that point can sit on a handle.
        let aim = ui.input(|i| i.pointer.press_origin()).unwrap_or(pointer);
        // 橡皮擦按笔迹删控件。先于手柄判断，否则选中控件的手柄会把点击吃掉。
        if app.tool == Tool::Eraser {
            let from = view.to_image(aim);
            let saved = erase_along(app, &[from, image_pt], false);
            app.drag = Some(Drag::Eraser { last: image_pt, saved });
        } else if let Some((id, handle, origin)) = mark_handle_hit(app, view, aim) {
            app.push_undo();
            app.drag = Some(Drag::ResizeMark { id, handle, origin });
            return;
        } else if let Some(handle) = image_handle(view, aim) {
            app.push_undo();
            app.drag = Some(Drag::ResizeImage {
                handle,
                w: app.image.width(),
                h: app.image.height(),
                pan: app.pan,
                source: app.image.clone(),
                marks: app.marks.clone(),
            });
            return;
        } else {
            // 拖拽要过一小段才被识别，此时指针已偏离按下点；落点判断和移动起点都用按下点，否则会“打滑”。
            let press_pt = view.to_image(aim);
            match app.tool {
                Tool::Move => {
                    if app.region_sel.is_some_and(|rect| rect_contains(rect, press_pt)) && app.lift_region() {
                        app.drag = Some(Drag::Move {
                            origin: press_pt,
                            snapshot: app.marks.clone(),
                        });
                    } else {
                        begin_move(app, press_pt);
                    }
                }
                Tool::Selection => {
                    if hit_selected(app, press_pt) {
                        begin_move(app, press_pt);
                    } else {
                        app.drag = Some(Drag::Marquee { origin: press_pt });
                    }
                }
                Tool::Pen => {
                    app.push_undo();
                    let id = app.alloc_id();
                    let origin = press_image(ui, view, image_pt);
                    app.marks.push(Mark::make(id, MarkKind::Pen { pts: vec![origin] }, app.style.clone()));
                    app.selected = vec![id];
                    app.drag = Some(Drag::Pen);
                    app.bump();
                }
                Tool::Text | Tool::Step | Tool::Stamp => {}
                Tool::Favorites => app.apply_quick(app.quick_index),
                _ => {
                    let origin = press_image(ui, view, image_pt);
                    app.drag = Some(Drag::Create { origin });
                    app.preview = Some(draft(app, origin, origin));
                }
            }
        }
    }

    if response.dragged() {
        match app.drag.clone() {
            Some(Drag::Create { origin }) => {
                app.preview = Some(draft(app, origin, image_pt));
            }
            Some(Drag::Move { origin, snapshot }) => {
                let dx = image_pt[0] - origin[0];
                let dy = image_pt[1] - origin[1];
                for (mark, snap) in app.marks.iter_mut().zip(snapshot.into_iter()) {
                    *mark = snap;
                    if app.selected.contains(&mark.id) && !mark.locked {
                        mark.translate(dx, dy);
                    }
                }
                if let Some(id) = app.selected.first().copied() {
                    if let Some(mark) = app.marks.iter().find(|m| m.id == id) {
                        if app.region_sel.is_some() && matches!(mark.kind, MarkKind::Image { .. }) {
                            app.region_sel = Some(mark.edit_rect());
                        }
                    }
                }
                app.bump();
            }
            Some(Drag::Marquee { origin }) => {
                app.marquee = Some(norm_rect(origin, image_pt));
            }
            Some(Drag::Pen) => {
                let mut samples: Vec<[f32; 2]> = ui.input(|i| {
                    i.events
                        .iter()
                        .filter_map(|event| match event {
                            egui::Event::PointerMoved(pos) => Some(view.to_image(*pos)),
                            _ => None,
                        })
                        .collect()
                });
                if samples.is_empty() {
                    samples.push(image_pt);
                }
                if let Some(mark) = app.marks.last_mut() {
                    if let MarkKind::Pen { pts } = &mut mark.kind {
                        for p in samples {
                            if pts.last().map(|q| dist(*q, p) > 1.5).unwrap_or(true) {
                                pts.push(p);
                            }
                        }
                    }
                }
                app.bump();
            }
            Some(Drag::ResizeImage { .. }) => {
                crop_by_edge(app, canvas, pointer);
            }
            Some(Drag::ResizeMark { id, handle, origin }) => {
                if let Some(mark) = app.marks.iter_mut().find(|m| m.id == id) {
                    let follows = app.region_sel == Some(mark.edit_rect());
                    if !move_endpoint(mark, handle, image_pt) {
                        mark.set_edit_rect(resized_rect(origin, handle, image_pt));
                    }
                    if follows {
                        app.region_sel = Some(mark.edit_rect());
                    }
                }
            }
            Some(Drag::Eraser { last, saved }) => {
                let mut samples: Vec<[f32; 2]> = ui.input(|i| {
                    i.events
                        .iter()
                        .filter_map(|event| match event {
                            egui::Event::PointerMoved(pos) => Some(view.to_image(*pos)),
                            _ => None,
                        })
                        .collect()
                });
                if samples.last().map(|p| dist(*p, image_pt) > 0.5).unwrap_or(true) {
                    samples.push(image_pt);
                }
                let mut path = Vec::with_capacity(samples.len() + 1);
                path.push(last);
                path.extend(samples);
                let saved = erase_along(app, &path, saved);
                let end = *path.last().unwrap_or(&image_pt);
                app.drag = Some(Drag::Eraser { last: end, saved });
            }
            Some(Drag::Pan { .. }) | None => {}
        }
    }

    if response.drag_stopped() {
        match app.drag.take() {
            Some(Drag::Create { origin }) => {
                if dist(origin, image_pt) >= 3.0 {
                    if matches!(app.tool, Tool::Crop | Tool::CutOut) {
                        app.crop_rect = Some(norm_rect(origin, image_pt));
                        app.toast("Press Enter to crop. The thirds lines stay until then.");
                    } else {
                        commit_new(app, origin, image_pt);
                    }
                }
                app.preview = None;
            }
            Some(Drag::Marquee { origin }) => {
                let rect = norm_rect(origin, image_pt);
                let shift = ui.input(|i| i.modifiers.shift);
                if !shift {
                    app.selected.clear();
                }
                for mark in &app.marks {
                    if rects_intersect(mark.bounds(), rect) {
                        app.selected.push(mark.id);
                    }
                }
                app.marquee = None;
                if rect[2] >= 3.0 && rect[3] >= 3.0 {
                    app.region_sel = Some(rect);
                }
                if let [id] = app.selected[..] {
                    app.adopt(id);
                }
            }
            Some(Drag::Pen) => {
                if let Some(mark) = app.marks.last_mut() {
                    if let MarkKind::Pen { pts } = &mut mark.kind {
                        *pts = smooth_stroke(pts);
                    }
                }
            }
            Some(Drag::ResizeMark { id, .. }) => {
                // state::doc::adopt，序号的大小会随手柄改变。
                app.adopt(id);
                app.preview = None;
            }
            _ => app.preview = None,
        }
    }

    if response.clicked() && app.tool == Tool::Eraser {
        erase_along(app, &[image_pt], false);
    }

    if response.clicked() && app.tool == Tool::Fill && !app.picking {
        fill_at(app, image_pt);
    }

    // 任何工具下单击控件都会选中它。填充、橡皮擦、取色和待确认的裁剪，单击另有用途；
    // 弹层空白处的点击会落到画布上，也不算。
    let covered = app.prefs_open
        || app.close_prompt
        || (app.popup != crate::state::Popup::None && app.popup_rect.is_some_and(|r| r.contains(pointer)));
    let picks = response.clicked()
        && !covered
        && !app.picking
        && !matches!(app.tool, Tool::Fill | Tool::Eraser)
        && !(matches!(app.tool, Tool::Crop | Tool::CutOut) && app.crop_rect.is_some());
    let placing = matches!(app.tool, Tool::Text | Tool::Step | Tool::Stamp);
    let mut hit = if picks { top_hit(app, image_pt, placing) } else { None };
    if picks && app.tool == Tool::Text {
        if let Some(id) = text_mark_at(app, image_pt) {
            open_text(app, id);
            hit = Some(id);
        }
    }
    if picks && placing && hit.is_none() {
        match app.tool {
            Tool::Text => {
                app.finish_editing();
                place_text(app, image_pt);
            }
            Tool::Step => place_step(app, image_pt),
            Tool::Stamp => place_stamp(app, image_pt),
            _ => {}
        }
    }

    if response.secondary_clicked() {
        let pos = response.interact_pointer_pos().unwrap_or(view.to_screen(image_pt));
        app.anchor = Some(egui::Rect::from_min_size(pos, egui::Vec2::ZERO));
        app.popup = crate::state::Popup::Context;
        app.tool = Tool::Move;
    }

    if app.picking && response.clicked() {
        app.sample_pixel(image_pt[0] as i32, image_pt[1] as i32);
        return;
    }

    if response.clicked() && app.editing.is_some() {
        let inside = app
            .marks
            .iter()
            .find(|m| app.editing == Some(m.id))
            .map(|m| rect_contains(pad(m.bounds(), 6.0), image_pt))
            .unwrap_or(false);
        if !inside {
            app.finish_editing();
        }
    }

    if picks {
        let shift = ui.input(|i| i.modifiers.shift);
        if let Some(id) = hit {
            if shift {
                if let Some(pos) = app.selected.iter().position(|x| *x == id) {
                    app.selected.remove(pos);
                } else {
                    app.selected.push(id);
                }
            } else {
                app.selected = vec![id];
            }
            if app.selected.contains(&id) {
                // state::doc::adopt，之后画的同类控件沿用它的参数。
                app.adopt(id);
            }
            // 工具栏跟着切到同类工具。Move 和 Selection 保持不变，否则选中后就不能接着拖动。
            if !matches!(app.tool, Tool::Move | Tool::Selection) {
                if let Some(mark) = app.marks.iter().find(|m| m.id == id) {
                    app.tool = mark.tool_family();
                }
            }
        } else if !placing && !shift {
            let keep_region = app.tool == Tool::Move
                && app.region_sel.is_some_and(|rect| rect_contains(rect, image_pt));
            app.selected.clear();
            if !keep_region {
                app.region_sel = None;
            }
        }
    }

    if response.double_clicked() {
        if let Some(id) = text_mark_at(app, image_pt) {
            open_text(app, id);
        }
    }
}

/// 点在封闭图形或气泡里只填它的内部，点在底图上按颜色泛洪。
fn fill_at(app: &mut App, p: [f32; 2]) {
    app.push_undo();
    let color = app.style.rgba;
    let hit = app.marks.iter_mut().rev().find(|m| {
        let [x, y, w, h] = m.edit_rect();
        match &m.kind {
            MarkKind::Shape { kind: ShapeKind::Line, .. } => false,
            MarkKind::Shape { kind: ShapeKind::Ellipse, .. } => {
                let (dx, dy) = ((p[0] - x) / w * 2.0 - 1.0, (p[1] - y) / h * 2.0 - 1.0);
                dx * dx + dy * dy <= 1.0
            }
            MarkKind::Shape { .. } | MarkKind::Callout { .. } => rect_contains([x, y, w, h], p),
            _ => false,
        }
    });
    if let Some(mark) = hit {
        // 边线和内部同色的实心图形，换色时边线跟着变，不留一圈旧颜色。
        if matches!(mark.kind, MarkKind::Shape { .. }) && mark.style.fill == mark.style.rgba {
            mark.style.rgba = color;
        }
        mark.style.fill = color;
        mark.style.opacity = app.style.opacity;
        let id = mark.id;
        if app.selected == [id] {
            app.adopt(id);
        }
    } else {
        // tools::flood_fill
        let img = std::sync::Arc::make_mut(&mut app.image);
        crate::tools::flood_fill(img, p[0] as i32, p[1] as i32, color, app.fill_tolerance, app.style.opacity);
        app.note_image();
    }
    app.bump();
}

fn text_mark_at(app: &App, p: [f32; 2]) -> Option<u64> {
    app.marks.iter().rev().find_map(|m| {
        let text = matches!(m.kind, MarkKind::Text { .. } | MarkKind::Callout { .. });
        if text && rect_contains(pad(m.bounds(), 6.0), p) {
            Some(m.id)
        } else {
            None
        }
    })
}

fn open_text(app: &mut App, id: u64) {
    if app.editing == Some(id) {
        app.selected = vec![id];
        return;
    }
    let found = app.marks.iter().find(|m| m.id == id).and_then(|m| match &m.kind {
        MarkKind::Text { text, .. } | MarkKind::Callout { text, .. } => Some(text.clone()),
        _ => None,
    });
    let Some(text) = found else {
        return;
    };
    app.finish_editing();
    app.editing = Some(id);
    app.edit_text = text;
    app.selected = vec![id];
    app.adopt(id);
    app.push_undo();
}

fn smooth_stroke(pts: &[[f32; 2]]) -> Vec<[f32; 2]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len());
    out.push(pts[0]);
    for i in 1..pts.len() - 1 {
        let p = pts[i - 1];
        let c = pts[i];
        let n = pts[i + 1];
        out.push([(p[0] + c[0] + n[0]) / 3.0, (p[1] + c[1] + n[1]) / 3.0]);
    }
    out.push(pts[pts.len() - 1]);
    out
}

fn begin_move(app: &mut App, image_pt: [f32; 2]) {
    // 只移动按下点下面的控件：压在已选中的控件上则整体移动，压在别的控件上则改选它，空白处不动。
    match top_hit(app, image_pt, false) {
        Some(id) if !app.selected.contains(&id) => {
            app.selected = vec![id];
            app.adopt(id);
        }
        Some(_) => {}
        None => return,
    }
    app.expand_groups();
    app.region_sel = None;
    if app.marks.iter().any(|m| app.selected.contains(&m.id) && m.locked) && app.selected.iter().all(|id| app.marks.iter().any(|m| m.id == *id && m.locked)) {
        return;
    }
    app.push_undo();
    app.drag = Some(Drag::Move {
        origin: image_pt,
        snapshot: app.marks.clone(),
    });
}

fn hit_selected(app: &App, p: [f32; 2]) -> bool {
    app.marks.iter().rev().any(|m| app.selected.contains(&m.id) && mark_hit(m, p, 0.0))
}

/// placing 为真时（文字、序号、图章），图形和大块区域只有边线算命中，这样能把序号放进框里。
fn top_hit(app: &App, p: [f32; 2], placing: bool) -> Option<u64> {
    // 容差按屏幕 6px 折算，缩放后手感一致。
    let tol = 6.0 / app.zoom.max(0.1);
    let inside = |m: &Mark| {
        let [x, y, w, h] = pad(m.edit_rect(), -tol);
        match &m.kind {
            _ if w <= 0.0 || h <= 0.0 => false,
            MarkKind::Shape { kind: ShapeKind::Line, .. } => false,
            MarkKind::Shape { kind: ShapeKind::Ellipse, .. } => {
                let (dx, dy) = ((p[0] - x) / w * 2.0 - 1.0, (p[1] - y) / h * 2.0 - 1.0);
                dx * dx + dy * dy <= 1.0
            }
            MarkKind::Shape { .. }
            | MarkKind::Blur { .. }
            | MarkKind::Highlight { .. }
            | MarkKind::Spotlight { .. }
            | MarkKind::Magnify { .. } => rect_contains([x, y, w, h], p),
            _ => false,
        }
    };
    app.marks.iter().rev().find(|m| mark_hit(m, p, tol) && !(placing && inside(m))).map(|m| m.id)
}

fn pad(r: [f32; 4], n: f32) -> [f32; 4] {
    [r[0] - n, r[1] - n, r[2] + n * 2.0, r[3] + n * 2.0]
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt()
}

fn image_handle(view: &View, pointer: Pos2) -> Option<usize> {
    // 中心点要和 doc_handles 画出来的小方块一致（向外偏 3px），否则点在方块上也抓不到。
    let r = view.image;
    let out = |p: Pos2, ox: f32, oy: f32| p + Vec2::new(ox * 3.0, oy * 3.0);
    let pts = [
        out(r.left_top(), -1.0, -1.0),
        out(r.center_top(), 0.0, -1.0),
        out(r.right_top(), 1.0, -1.0),
        out(r.right_center(), 1.0, 0.0),
        out(r.right_bottom(), 1.0, 1.0),
        out(r.center_bottom(), 0.0, 1.0),
        out(r.left_bottom(), -1.0, 1.0),
        out(r.left_center(), -1.0, 0.0),
    ];
    pts.iter().position(|p| p.distance(pointer) <= 8.0)
}

fn crop_by_edge(app: &mut App, canvas: Rect, pointer: Pos2) {
    let Some(Drag::ResizeImage { handle, w, h, pan, source, marks }) = app.drag.clone() else {
        return;
    };
    // 指针按拖动开始时的原图坐标算。裁完后画布会重排，再用当前视图会把边拖飞。
    let origin = View::new(canvas, w as f32, h as f32, app.zoom, pan);
    let p = origin.to_image(pointer);
    let mut x0 = 0.0;
    let mut y0 = 0.0;
    let mut x1 = w as f32;
    let mut y1 = h as f32;
    match handle {
        0 | 6 | 7 => x0 = p[0],
        2 | 3 | 4 => x1 = p[0],
        _ => {}
    }
    match handle {
        0 | 1 | 2 => y0 = p[1],
        4 | 5 | 6 => y1 = p[1],
        _ => {}
    }
    let min = 1.0;
    x0 = x0.clamp(0.0, (w as f32 - min).max(0.0));
    y0 = y0.clamp(0.0, (h as f32 - min).max(0.0));
    x1 = x1.clamp((x0 + min).min(w as f32), w as f32);
    y1 = y1.clamp((y0 + min).min(h as f32), h as f32);
    let rect = [x0, y0, x1 - x0, y1 - y0];
    // tools::clamp_rect, tools::crop. 画面按整像素裁，平移也用同一组整数，否则小图会跟着小数指针晃。
    let (cx, cy, x1i, y1i) = crate::tools::clamp_rect(&source, rect);
    app.image = std::sync::Arc::new(crate::tools::crop(&source, [cx as f32, cy as f32, (x1i - cx) as f32, (y1i - cy) as f32]));
    app.note_image();
    app.marks = marks;
    for mark in &mut app.marks {
        mark.translate(-(cx as f32), -(cy as f32));
    }
    // 裁掉的边离开后，剩下的像素停在原来的屏幕位置。
    let nw = app.image.width() as f32;
    let nh = app.image.height() as f32;
    app.pan = pan + Vec2::new((cx as f32 - (w as f32 - nw) * 0.5) * app.zoom, (cy as f32 - (h as f32 - nh) * 0.5) * app.zoom);
    app.bump();
}

/// 沿笔迹删除碰到的控件，锁定的除外。容差按屏幕像素折算，和选中用的是同一套命中。
/// 一笔只记一步撤销：`saved` 表示这一笔已经记过，返回值是擦完之后的状态。
fn erase_along(app: &mut App, pts: &[[f32; 2]], saved: bool) -> bool {
    if pts.is_empty() {
        return saved;
    }
    let tol = 8.0 / app.zoom.max(0.1);
    let step = (tol * 0.5).max(0.5);
    let mut samples = vec![pts[0]];
    for pair in pts.windows(2) {
        let span = dist(pair[0], pair[1]);
        let n = (span / step).ceil().max(1.0) as i32;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            samples.push([
                pair[0][0] + (pair[1][0] - pair[0][0]) * t,
                pair[0][1] + (pair[1][1] - pair[0][1]) * t,
            ]);
        }
    }
    let hit = |m: &Mark| !m.locked && samples.iter().any(|p| mark_hit(m, *p, tol));
    if !app.marks.iter().any(hit) {
        return saved;
    }
    if !saved {
        app.push_undo();
    }
    app.marks.retain(|m| !hit(m));
    app.selected.clear();
    // 调用 state/arrange.rs renumber_steps
    app.renumber_steps();
    app.bump();
    true
}

fn place_text(app: &mut App, p: [f32; 2]) {
    app.push_undo();
    let id = app.alloc_id();
    app.marks.push(Mark::make(
        id,
        MarkKind::Text {
            rect: [p[0], p[1], crate::paint::LABEL_AREA.0, crate::paint::LABEL_AREA.1],
            text: String::new(),
        },
        app.style.clone(),
    ));
    app.selected = vec![id];
    app.editing = Some(id);
    app.edit_text.clear();
    app.bump();
}

fn place_step(app: &mut App, p: [f32; 2]) {
    app.push_undo();
    let n = app.step_n;
    app.step_n += 1;
    let id = app.alloc_id();
    app.marks.push(Mark::make(
        id,
        MarkKind::Step {
            center: p,
            n,
            radius: app.style.font_size * crate::paint::STEP_RATIO,
        },
        app.style.clone(),
    ));
    app.selected = vec![id];
    app.bump();
}

fn place_stamp(app: &mut App, p: [f32; 2]) {
    app.push_undo();
    let id = app.alloc_id();
    app.marks.push(Mark::make(
        id,
        MarkKind::Stamp {
            kind: app.stamp_kind,
            rect: [p[0] - 24.0, p[1] - 24.0, 48.0, 48.0],
        },
        app.style.clone(),
    ));
    app.selected = vec![id];
    app.bump();
}

fn constrained(a: [f32; 2], b: [f32; 2], shift: bool, alt: bool) -> ([f32; 2], [f32; 2]) {
    let mut a = a;
    let mut b = b;
    if alt {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        a = [a[0] - dx, a[1] - dy];
    }
    if shift {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        if dx.abs() > dy.abs() * 2.0 {
            b[1] = a[1];
        } else if dy.abs() > dx.abs() * 2.0 {
            b[0] = a[0];
        } else {
            let side = dx.abs().max(dy.abs());
            b[0] = a[0] + side.copysign(if dx == 0.0 { 1.0 } else { dx });
            b[1] = a[1] + side.copysign(if dy == 0.0 { 1.0 } else { dy });
        }
    }
    (a, b)
}
