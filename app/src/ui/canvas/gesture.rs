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
    let rect = mark.edit_rect();
    // 手柄画出来只有 7px，命中范围按屏幕像素算（约 10px），小控件再收窄，
    // 否则手柄会盖住整个控件，Move 变成拉伸；多个手柄重叠时取最近的。
    let side = rect[2].min(rect[3]) * view.zoom;
    let reach = (if mark.uses_box_handles() { (side * 0.3).clamp(5.0, 10.0) } else { 10.0 }) / view.zoom;
    // 手柄序号与 guide_points 一致：箱形 0..7，气泡尾巴 8，箭头/线的端点与弯曲点 0..2。
    mark.guide_points()
        .into_iter()
        .enumerate()
        .map(|(handle, p)| (handle, dist(view.to_image(pointer), p)))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(handle, _)| (id, handle as u8, rect))
}

/// 手柄对应的光标：角用斜向拉缩，边用横/竖拉缩，箭头端点等用抓手。
fn handle_cursor(box_handle: bool, handle: usize) -> egui::CursorIcon {
    if !box_handle || handle > 7 {
        return egui::CursorIcon::Grab;
    }
    match handle {
        0 | 4 => egui::CursorIcon::ResizeNwSe,
        2 | 6 => egui::CursorIcon::ResizeNeSw,
        1 | 5 => egui::CursorIcon::ResizeVertical,
        _ => egui::CursorIcon::ResizeHorizontal,
    }
}

/// 点 p 到线段 ab 的距离。
fn seg_dist(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 <= f32::EPSILON { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) };
    dist([a[0] + dx * t, a[1] + dy * t], p)
}

/// 控件是否被 p 命中。箭头、线、画笔按笔迹距离判断，其余按外框，
/// 避免斜箭头的外框盖住下面的控件。tol 是图像坐标下的容差。
fn mark_hit(mark: &Mark, p: [f32; 2], tol: f32) -> bool {
    let path: Vec<[f32; 2]> = match &mark.kind {
        MarkKind::Arrow { a, b, bend } => match bend {
            Some(c) => (0..=16)
                .map(|i| {
                    let (t, u) = (i as f32 / 16.0, 1.0 - i as f32 / 16.0);
                    [u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]]
                })
                .collect(),
            None if mark.style.curved => {
                let c = crate::paint::arrow_control_point((a[0], a[1]), (b[0], b[1]), crate::paint::ARROW_CONTROL_X);
                (0..=16)
                    .map(|i| {
                        let (t, u) = (i as f32 / 16.0, 1.0 - i as f32 / 16.0);
                        [u * u * a[0] + 2.0 * u * t * c.0 + t * t * b[0], u * u * a[1] + 2.0 * u * t * c.1 + t * t * b[1]]
                    })
                    .collect()
            }
            None => vec![*a, *b],
        },
        MarkKind::Shape { kind: ShapeKind::Line, a, b, .. } => vec![*a, *b],
        MarkKind::Pen { pts } => pts.clone(),
        _ => return rect_contains(pad(mark.bounds(), tol), p),
    };
    let reach = mark.style.width * 0.5 + tol;
    match path.len() {
        0 => false,
        1 => dist(path[0], p) <= reach,
        _ => path.windows(2).any(|s| seg_dist(s[0], s[1], p) <= reach),
    }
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
        style.fill[3] = 0;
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

