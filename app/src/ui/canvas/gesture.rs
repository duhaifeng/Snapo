fn stroke_tool(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Arrow
            | Tool::Favorites
            | Tool::Shape
            | Tool::Callout
            | Tool::Blur
            | Tool::Pixelate
            | Tool::Highlight
            | Tool::Spotlight
            | Tool::Magnify
            | Tool::Crop
            | Tool::CutOut
            | Tool::Stamp
    )
}

fn press_image(ui: &egui::Ui, view: &View, fallback: [f32; 2]) -> [f32; 2] {
    ui.input(|i| i.pointer.press_origin())
        .map(|p| view.to_image(p))
        .unwrap_or(fallback)
}

fn same_frame_stroke(ui: &egui::Ui) -> Option<(Pos2, Pos2, Vec<Pos2>)> {
    let mut down = None;
    let mut up = None;
    let mut moves = Vec::new();
    let mut pressed = false;
    ui.input(|i| {
        for event in &i.events {
            match event {
                egui::Event::PointerButton { pos, button, pressed: down_now, .. }
                    if *button == egui::PointerButton::Primary =>
                {
                    if *down_now {
                        down = Some(*pos);
                        pressed = true;
                    } else {
                        up = Some(*pos);
                    }
                }
                egui::Event::PointerMoved(pos) => moves.push(*pos),
                _ => {}
            }
        }
    });
    if pressed {
        let start = down?;
        let end = up.or_else(|| moves.last().copied()).unwrap_or(start);
        if up.is_some() {
            return Some((start, end, moves));
        }
    }
    None
}

fn commit_new(app: &mut App, origin: [f32; 2], end: [f32; 2]) {
    if dist(origin, end) < 3.0 {
        return;
    }
    let mut mark = draft(app, origin, end);
    mark.id = app.alloc_id();
    let id = mark.id;
    if matches!(mark.kind, MarkKind::Text { .. } | MarkKind::Callout { .. }) {
        app.editing = Some(id);
        app.edit_text.clear();
    }
    app.push_undo();
    app.marks.push(mark);
    app.selected = vec![id];
    app.bump();
}

fn move_endpoint(mark: &mut Mark, handle: u8, p: [f32; 2]) -> bool {
    match &mut mark.kind {
        MarkKind::Arrow { a, b, bend } => {
            match handle {
                0 => *a = p,
                1 => *b = p,
                2 => *bend = Some(p),
                _ => return false,
            }
            true
        }
        MarkKind::Shape { kind: ShapeKind::Line, a, b, .. } => {
            match handle {
                0 => *a = p,
                1 => *b = p,
                _ => {}
            }
            true
        }
        MarkKind::Callout { tail, .. } if handle == 8 => {
            *tail = p;
            true
        }
        _ => false,
    }
}

fn mark_handle_hit(app: &App, view: &View, pointer: Pos2) -> Option<(u64, u8, [f32; 4])> {
    let id = *app.selected.last()?;
    let mark = app.marks.iter().find(|m| m.id == id)?;
    let zoom = view.zoom.max(0.2);
    // Edge handles otherwise claim the whole balloon: their grab radius is
    // larger than a typical callout, so Move could only stretch it.
    let on_callout_body = app.tool == Tool::Move
        && matches!(mark.kind, MarkKind::Callout { .. })
        && rect_contains(mark.edit_rect(), view.to_image(pointer));
    let reach = if on_callout_body { 10.0 / zoom } else { 36.0 / zoom };
    if let MarkKind::Callout { tail, .. } = &mark.kind {
        if dist(view.to_image(pointer), *tail) <= reach {
            return Some((id, 8, mark.edit_rect()));
        }
    }
    if !mark.uses_box_handles() {
        for (handle, p) in mark.guide_points().into_iter().enumerate() {
            if dist(view.to_image(pointer), p) <= reach {
                return Some((id, handle as u8, mark.edit_rect()));
            }
        }
        return None;
    }
    let rect = mark.edit_rect();
    for (handle, p) in handle_points(&rect).into_iter().enumerate() {
        if dist(view.to_image(pointer), p) <= reach {
            return Some((id, handle as u8, rect));
        }
    }
    None
}

fn resized_rect(origin: [f32; 4], handle: u8, p: [f32; 2]) -> [f32; 4] {
    let mut x0 = origin[0];
    let mut y0 = origin[1];
    let mut x1 = origin[0] + origin[2];
    let mut y1 = origin[1] + origin[3];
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
    norm_rect([x0, y0], [x1, y1])
}

fn draft(app: &mut App, a: [f32; 2], b: [f32; 2]) -> Mark {
    let (a, b) = constrained(a, b, app.shift_key, app.alt_key);
    let mut style = app.style.clone();
    if app.tool == Tool::Shape {
        style.width = crate::paint::RECT_STROKE;
        style.fill[3] = 0;
    }
    if app.tool == Tool::Callout {
        style = style.as_callout();
        style.align = 1;
    }
    let kind = match app.tool {
        Tool::Arrow | Tool::Favorites => MarkKind::Arrow { a, b, bend: None },
        Tool::Callout => {
            let rect = norm_rect(a, b);
            MarkKind::Callout {
                tail: [rect[0] + rect[2] * 0.2, rect[1] + rect[3] + 28.0],
                rect,
                text: String::new(),
            }
        }
        Tool::Shape => MarkKind::Shape {
            kind: app.shape_kind,
            a,
            b,
            points: Vec::new(),
        },
        Tool::Blur => MarkKind::Blur {
            rect: norm_rect(a, b),
            pixelate: false,
        },
        Tool::Pixelate => MarkKind::Blur {
            rect: norm_rect(a, b),
            pixelate: true,
        },
        Tool::Highlight => MarkKind::Highlight { rect: norm_rect(a, b) },
        Tool::Spotlight => MarkKind::Spotlight { rect: norm_rect(a, b) },
        Tool::Magnify => MarkKind::Magnify {
            rect: norm_rect(a, b),
            factor: 2.0,
        },
        Tool::Crop | Tool::CutOut => MarkKind::Highlight { rect: norm_rect(a, b) },
        Tool::Stamp => MarkKind::Stamp {
            kind: app.stamp_kind,
            rect: norm_rect(a, b),
        },
        Tool::Text => MarkKind::Text {
            rect: norm_rect(a, b),
            text: String::new(),
        },
        _ => MarkKind::Arrow { a, b, bend: None },
    };
    let id = app.next_id;
    let mut mark = Mark::make(id, kind, style);
    if app.tool == Tool::Crop || app.tool == Tool::CutOut {
        // The preview is only a rectangle. The real edit happens in a dedicated kind.
        mark.kind = MarkKind::Highlight {
            rect: norm_rect(a, b),
        };
    }
    mark
}

