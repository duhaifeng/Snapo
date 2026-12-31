use super::{click, drag, drag_one_frame, frame_once, hover_cursor, key_press, painted_shapes, right_click, step, type_text};
use crate::capture_prefs::ShotMode;
use crate::model::{CaptureMode, MarkKind, ShapeKind, Tool};
use crate::state::{App, Edge, SettingsTab};
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use image::Rgba;

fn at(ix: f32, iy: f32) -> Pos2 {
    let canvas = egui::Rect::from_min_max(Pos2::new(0.0, 82.0), Pos2::new(896.0, 550.0));
    let zoom = 0.72;
    let size = Vec2::new(750.0 * zoom, 600.0 * zoom);
    let origin = canvas.center() - size * 0.5;
    Pos2::new(origin.x + ix * zoom, origin.y + iy * zoom)
}

fn sharp(app: &mut App) {
    let img = std::sync::Arc::make_mut(&mut app.image);
    for y in 0..img.height() {
        for x in 0..img.width() {
            let v = if (x / 4) % 2 == 0 { 255 } else { 0 };
            img.put_pixel(x, y, Rgba([v, v, v, 255]));
        }
    }
    app.note_image();
}

fn fresh() -> (Context, App, f64) {
    (Context::default(), App::for_test(), 0.0)
}

#[test]
fn blur_changes_pixels_inside_the_region_only() {
    let (ctx, mut app, mut clock) = fresh();
    sharp(&mut app);
    let outside = app.image.get_pixel(10, 10).0;
    click(&ctx, &mut app, &mut clock, Pos2::new(762.5, 54.0));
    assert_eq!(app.tool, Tool::Blur);
    drag(&ctx, &mut app, &mut clock, at(180.0, 160.0), at(360.0, 320.0));
    assert!(matches!(app.marks[0].kind, MarkKind::Blur { pixelate: false, .. }));
    let flat = app.flat();
    assert_ne!(flat.get_pixel(260, 240).0, app.image.get_pixel(260, 240).0, "blur must change the pixels inside");
    assert_eq!(flat.get_pixel(10, 10).0, outside, "pixels outside the blur stay put");
}

#[test]
fn pixelate_spotlight_magnify_and_highlight_change_the_export() {
    for (row_y, expect) in [(300.0, "pixelate"), (160.0, "spotlight"), (132.0, "magnify")] {
        let (ctx, mut app, mut clock) = fresh();
        sharp(&mut app);
        click(&ctx, &mut app, &mut clock, Pos2::new(809.5, 54.0));
        click(&ctx, &mut app, &mut clock, Pos2::new(858.0, row_y));
        drag(&ctx, &mut app, &mut clock, at(180.0, 160.0), at(360.0, 320.0));
        let flat = app.flat();
        let mark_changed = match &app.marks[0].kind {
            MarkKind::Magnify { rect, .. } => {
                let y = rect[1].round().clamp(0.0, flat.height() as f32 - 1.0) as u32;
                (rect[0] as u32..(rect[0] + rect[2]) as u32).any(|x| {
                    x < flat.width() && app.image.get_pixel(x, y).0[0] == 0 && flat.get_pixel(x, y).0[0] > 0
                })
            }
            MarkKind::Spotlight { .. } => flat.get_pixel(10, 10).0 != app.image.get_pixel(10, 10).0,
            MarkKind::Blur { rect, .. } => {
                let x0 = rect[0].max(0.0) as u32;
                let y0 = rect[1].max(0.0) as u32;
                let x1 = (rect[0] + rect[2]).min(flat.width() as f32) as u32;
                let y1 = (rect[1] + rect[3]).min(flat.height() as f32) as u32;
                (x0..x1).any(|x| (y0..y1).any(|y| flat.get_pixel(x, y).0 != app.image.get_pixel(x, y).0))
            }
            other => panic!("{expect} did not create an effect, got {other:?}"),
        };
        assert!(mark_changed, "{expect} should change exported pixels");
    }
}

#[test]
fn align_distribute_stack_lock_group_and_paste() {
    let (ctx, mut app, mut clock) = fresh();
    let spots = [(220.0, 180.0, 300.0, 250.0), (340.0, 200.0, 430.0, 280.0), (480.0, 170.0, 560.0, 260.0)];
    for (x0, y0, x1, y1) in spots {
        click(&ctx, &mut app, &mut clock, Pos2::new(480.5, 54.0));
        drag(&ctx, &mut app, &mut clock, at(x0, y0), at(x1, y1));
    }
    assert_eq!(app.marks.len(), 3);
    click(&ctx, &mut app, &mut clock, Pos2::new(429.0, 54.0));
    drag(&ctx, &mut app, &mut clock, at(20.0, 20.0), at(700.0, 520.0));
    assert_eq!(app.selected.len(), 3, "the marquee selects every shape");
    let menu_at = at(40.0, 40.0);
    right_click(&ctx, &mut app, &mut clock, menu_at);
    click(&ctx, &mut app, &mut clock, Pos2::new(menu_at.x + 40.0, menu_at.y + 23.0 + 6.0 * 28.0));
    let mut rects: Vec<[f32; 4]> = app.marks.iter().map(|m| m.edit_rect()).collect();
    rects.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
    let gap1 = rects[1][0] - (rects[0][0] + rects[0][2]);
    let gap2 = rects[2][0] - (rects[1][0] + rects[1][2]);
    assert!((gap1 - gap2).abs() < 2.0, "distribute evens the gaps, got {rects:?}");
    right_click(&ctx, &mut app, &mut clock, menu_at);
    click(&ctx, &mut app, &mut clock, Pos2::new(menu_at.x + 40.0, menu_at.y + 23.0));
    let lefts: Vec<f32> = app.marks.iter().map(|m| m.edit_rect()[0]).collect();
    assert!(lefts.windows(2).all(|w| (w[0] - w[1]).abs() < 1.0), "align left shares one edge, got {lefts:?}");
    app.selected = vec![app.marks[0].id];
    app.perform("front");
    assert_eq!(app.marks.last().unwrap().id, app.selected[0]);
    app.perform("to-back");
    assert_eq!(app.marks[0].id, app.selected[0]);
    app.perform("lock");
    let x = app.marks[0].edit_rect()[0];
    key_press(&ctx, &mut app, &mut clock, Key::ArrowRight, false, false);
    assert!((app.marks[0].edit_rect()[0] - x).abs() < 0.1, "a locked object does not nudge");
    app.perform("lock");
    app.selected = app.marks.iter().map(|m| m.id).collect();
    app.perform("group");
    let group = app.marks[0].group;
    assert!(group != 0 && app.marks.iter().all(|m| m.group == group));
    app.perform("ungroup");
    assert!(app.marks.iter().all(|m| m.group == 0));
    app.region_sel = None;
    app.selected = vec![app.marks[0].id];
    let before = app.marks.len();
    app.perform("copy");
    app.perform("paste");
    assert_eq!(app.marks.len(), before + 1);
    let a = app.marks[0].edit_rect();
    let b = app.marks.last().unwrap().edit_rect();
    assert!((b[0] - a[0]).abs() > 5.0, "paste lands at an offset");
}

#[test]
fn quick_style_and_colour_picker() {
    let (ctx, mut app, mut clock) = fresh();
    click(&ctx, &mut app, &mut clock, Pos2::new(480.5, 54.0));
    drag(&ctx, &mut app, &mut clock, at(80.0, 80.0), at(220.0, 180.0));
    let dir = std::env::temp_dir().join(format!("snapo-styles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    click(&ctx, &mut app, &mut clock, Pos2::new(1089.0, 206.0));
    assert!(app.popup == crate::state::Popup::Color);
    let blue = app.popup_rect.unwrap().min + Vec2::new(161.0, 23.0);
    click(&ctx, &mut app, &mut clock, blue);
    assert_eq!(app.marks[0].style.rgba, [0, 124, 199, 255]);
    app.hex_draft = "00FF00".into();
    app.apply_hex("00FF00");
    assert_eq!(app.marks[0].style.rgba[1], 255);
    app.picking = true;
    click(&ctx, &mut app, &mut clock, at(4.0, 4.0));
    assert!(!app.picking, "the eyedropper takes one pixel and stops");
}

#[test]
fn pen_steps_text_fill_and_crop() {
    let (ctx, mut app, mut clock) = fresh();
    click(&ctx, &mut app, &mut clock, Pos2::new(809.5, 54.0));
    click(&ctx, &mut app, &mut clock, Pos2::new(858.0, 188.0));
    assert_eq!(app.tool, Tool::Pen);
    let start = at(80.0, 80.0);
    step(&ctx, &mut app, &mut clock, vec![egui::Event::PointerMoved(start)]);
    step(
        &ctx,
        &mut app,
        &mut clock,
        vec![egui::Event::PointerButton {
            pos: start,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::default(),
        }],
    );
    for (x, y) in [(100.0, 160.0), (140.0, 70.0), (180.0, 170.0), (220.0, 80.0)] {
        step(&ctx, &mut app, &mut clock, vec![Event::PointerMoved(at(x, y))]);
    }
    step(
        &ctx,
        &mut app,
        &mut clock,
        vec![Event::PointerButton {
            pos: at(220.0, 80.0),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
    );
    if let MarkKind::Pen { pts } = &app.marks[0].kind {
        assert!(pts.len() >= 3);
        let raw_mid_y = 160.0;
        assert!((pts[1][1] - raw_mid_y).abs() > 2.0, "smoothing pulls the corner off the raw point");
    } else {
        panic!("pen mark missing");
    }

    for p in [at(60.0, 240.0), at(120.0, 240.0), at(180.0, 240.0)] {
        click(&ctx, &mut app, &mut clock, Pos2::new(809.5, 54.0));
        click(&ctx, &mut app, &mut clock, Pos2::new(858.0, 104.0));
        click(&ctx, &mut app, &mut clock, p);
    }
    let steps_n: Vec<u32> = app
        .marks
        .iter()
        .filter_map(|m| match &m.kind {
            MarkKind::Step { n, .. } => Some(*n),
            _ => None,
        })
        .collect();
    assert_eq!(steps_n, vec![1, 2, 3]);
    app.selected = vec![app.marks.iter().find(|m| matches!(m.kind, MarkKind::Step { n: 2, .. })).unwrap().id];
    key_press(&ctx, &mut app, &mut clock, Key::Delete, false, false);
    let steps_n: Vec<u32> = app
        .marks
        .iter()
        .filter_map(|m| match &m.kind {
            MarkKind::Step { n, .. } => Some(*n),
            _ => None,
        })
        .collect();
    assert_eq!(steps_n, vec![1, 2], "deleting a step renumbers the rest");

    click(&ctx, &mut app, &mut clock, Pos2::new(527.5, 54.0));
    click(&ctx, &mut app, &mut clock, at(300.0, 300.0));
    assert!(app.editing.is_some());
    let blank = app.marks.iter().find_map(|m| match &m.kind {
        MarkKind::Text { text, .. } => Some(text.clone()),
        _ => None,
    });
    assert_eq!(blank.as_deref(), Some(""), "a new text box starts empty");
    type_text(&ctx, &mut app, &mut clock, "Hello");
    key_press(&ctx, &mut app, &mut clock, Key::Escape, false, false);
    assert!(app.editing.is_none(), "escape commits the text");
    let written = app.marks.iter().find_map(|m| match &m.kind {
        MarkKind::Text { text, .. } => Some(text.clone()),
        _ => None,
    });
    assert_eq!(written.as_deref(), Some("Hello"));
    click(&ctx, &mut app, &mut clock, at(20.0, 20.0));
    click(&ctx, &mut app, &mut clock, at(300.0, 300.0));
    click(&ctx, &mut app, &mut clock, at(300.0, 300.0));
    assert!(app.editing.is_some(), "a double click edits the text again");

    let (ctx, mut app, mut clock) = fresh();
    {
        let img = std::sync::Arc::make_mut(&mut app.image);
        for y in 0..img.height() {
            for x in 0..img.width() {
                let v = if x < 80 { 0 } else { 19 };
                img.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
    }
    app.note_image();
    click(&ctx, &mut app, &mut clock, Pos2::new(715.5, 54.0));
    assert_eq!(app.tool, Tool::Fill);
    drag(&ctx, &mut app, &mut clock, Pos2::new(40.0, 524.0), Pos2::new(220.0, 524.0));
    assert!(app.fill_tolerance > 18, "the tolerance slider is its own control");
    click(&ctx, &mut app, &mut clock, at(20.0, 20.0));
    assert_eq!(app.image.get_pixel(200, 20).0[0], app.style.rgba[0], "a wider tolerance crosses the edge");

    let (ctx, mut app, mut clock) = fresh();
    sharp(&mut app);
    let w = app.image.width();
    click(&ctx, &mut app, &mut clock, Pos2::new(809.5, 54.0));
    click(&ctx, &mut app, &mut clock, Pos2::new(858.0, 244.0));
    drag(&ctx, &mut app, &mut clock, at(100.0, 80.0), at(400.0, 300.0));
    assert_eq!(app.image.width(), w, "crop waits for Enter");
    assert!(app.crop_rect.is_some());
    key_press(&ctx, &mut app, &mut clock, Key::Enter, false, false);
    assert!(app.image.width() < w, "Enter commits the crop");
}

#[test]
fn dragging_the_picture_edge_crops_and_keeps_the_pixels() {
    let (ctx, mut app, mut clock) = fresh();
    {
        let img = std::sync::Arc::make_mut(&mut app.image);
        for y in 0..img.height() {
            for x in 0..img.width() {
                img.put_pixel(x, y, Rgba([x as u8, y as u8, 90, 255]));
            }
        }
    }
    app.note_image();
    let kept = app.image.get_pixel(80, 40).0;
    drag(&ctx, &mut app, &mut clock, at(0.0, 300.0), at(80.0, 300.0));
    assert!(app.image.width() < 750, "dragging the left edge crops the picture, width {}", app.image.width());
    assert!(app.image.width() > 600, "the crop follows the drag instead of eating the picture, width {}", app.image.width());
    assert_eq!(app.image.get_pixel(0, 40).0, kept, "the pixels that stay keep their colours");
    assert_ne!(app.image.get_pixel(10, 10).0, [0, 0, 0, 0], "the cropped picture still has its content");
    key_press(&ctx, &mut app, &mut clock, Key::Z, true, false);
    assert_eq!(app.image.width(), 750, "undo puts the uncropped picture back");
    assert_eq!(app.image.get_pixel(80, 40).0, kept);

    let (ctx, mut app, mut clock) = fresh();
    {
        let img = std::sync::Arc::make_mut(&mut app.image);
        for y in 0..img.height() {
            for x in 0..img.width() {
                img.put_pixel(x, y, Rgba([x as u8, y as u8, 90, 255]));
            }
        }
    }
    app.note_image();
    let right = app.image.get_pixel(669, 40).0;
    drag(&ctx, &mut app, &mut clock, at(750.0, 300.0), at(670.0, 300.0));
    assert!(app.image.width() < 750, "dragging the right edge crops the picture, width {}", app.image.width());
    assert!(app.image.width() > 600, "the right-edge crop follows the drag, width {}", app.image.width());
    assert_eq!(app.image.get_pixel(app.image.width() - 1, 40).0, right, "the right edge keeps the pixels inside the new border");
}

#[test]
fn cropping_a_small_picture_keeps_the_unmoved_edge_still() {
    let (ctx, mut app, mut clock) = fresh();
    app.image = std::sync::Arc::new(image::RgbaImage::from_pixel(24, 24, Rgba([200, 40, 40, 255])));
    app.note_image();
    app.zoom = 8.0;
    app.fit_pending = true;
    app.pan = Vec2::ZERO;
    frame_once(&ctx, &mut app, &mut clock);
    let canvas = egui::Rect::from_min_max(Pos2::new(0.0, 82.0), Pos2::new(896.0, 550.0));
    let origin = |app: &App| {
        let size = Vec2::new(app.image.width() as f32, app.image.height() as f32) * app.zoom;
        canvas.center() - size * 0.5 + app.pan
    };
    let start = origin(&app);
    let right = start.x + app.image.width() as f32 * app.zoom;
    let left = Pos2::new(start.x - 3.0, start.y + app.image.height() as f32 * app.zoom * 0.5);
    step(&ctx, &mut app, &mut clock, vec![Event::PointerMoved(left)]);
    step(
        &ctx,
        &mut app,
        &mut clock,
        vec![
            Event::PointerMoved(left),
            Event::PointerButton {
                pos: left,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
    );
    for i in 1..=12 {
        let pos = Pos2::new(left.x + i as f32, left.y);
        step(&ctx, &mut app, &mut clock, vec![Event::PointerMoved(pos)]);
        let now = origin(&app);
        let now_right = now.x + app.image.width() as f32 * app.zoom;
        assert!(
            (now_right - right).abs() < 0.6,
            "the uncropped right edge stays put while the left edge moves, frame {i}: {now_right} vs {right}, size {}",
            app.image.width()
        );
    }
    step(
        &ctx,
        &mut app,
        &mut clock,
        vec![Event::PointerButton {
            pos: Pos2::new(left.x + 12.0, left.y),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
    );

    let (ctx, mut app, mut clock) = fresh();
    app.image = std::sync::Arc::new(image::RgbaImage::from_pixel(8, 8, Rgba([20, 180, 90, 255])));
    app.note_image();
    app.zoom = 8.0;
    app.fit_pending = true;
    frame_once(&ctx, &mut app, &mut clock);
    let canvas = egui::Rect::from_min_max(Pos2::new(0.0, 82.0), Pos2::new(896.0, 550.0));
    let size = Vec2::new(app.image.width() as f32, app.image.height() as f32) * app.zoom;
    let start = canvas.center() - size * 0.5 + app.pan;
    let left = Pos2::new(start.x - 3.0, start.y + app.image.height() as f32 * app.zoom * 0.5);
    drag(&ctx, &mut app, &mut clock, left, Pos2::new(left.x + 16.0, left.y));
    assert!(app.image.width() >= 1, "a tiny picture can still be cropped");
    assert_eq!(app.image.get_pixel(0, 0).0, [20, 180, 90, 255], "the tiny picture keeps its colour");
}

#[test]
fn fill_click_stays_inside_the_mark_under_the_pointer() {
    let (red, blue) = ([231, 16, 16, 255], [66, 126, 255, 255]);
    let (a, b) = ([200.0, 150.0], [400.0, 300.0]);
    let shape = |kind| MarkKind::Shape { kind, a, b, points: Vec::new() };
    let callout = MarkKind::Callout { rect: [200.0, 150.0, 200.0, 150.0], tail: [240.0, 340.0], text: String::new() };
    for kind in [shape(ShapeKind::Rect), shape(ShapeKind::RoundRect), shape(ShapeKind::Ellipse), callout] {
        let (ctx, mut app, mut clock) = fresh();
        let mut style = crate::model::Style::default();
        style.width = 4.0;
        style.corner = 1.0;
        app.marks.push(crate::model::Mark::make(1, kind.clone(), style));
        app.selected = vec![1];
        app.tool = Tool::Fill;
        frame_once(&ctx, &mut app, &mut clock);
        app.set_ink(blue);
        assert_eq!(app.marks[0].style.rgba, red, "{kind:?}: picking the fill colour leaves the outline alone");
        let base = app.image.clone();
        click(&ctx, &mut app, &mut clock, at(300.0, 225.0));
        assert_eq!(app.marks[0].style.fill, blue, "{kind:?}");
        assert_eq!(app.image.as_raw(), base.as_raw(), "{kind:?}: the picture under it is untouched");
        let flat = app.flat();
        assert_eq!(flat.get_pixel(300, 225).0, blue, "{kind:?}: the export is filled too");
        assert_eq!(flat.get_pixel(100, 100).0[3], 0, "{kind:?}: nothing outside is filled");
        if !matches!(kind, MarkKind::Shape { kind: ShapeKind::Rect, .. }) {
            assert_eq!(flat.get_pixel(202, 152).0[3], 0, "{kind:?}: the fill follows the round corner");
        }
        app.undo();
        assert_eq!(app.marks[0].style.fill[3], 0, "{kind:?}: one undo empties it");
    }
}

#[test]
fn fill_drag_makes_one_solid_box() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Fill;
    let base = app.image.clone();
    drag(&ctx, &mut app, &mut clock, at(200.0, 150.0), at(400.0, 300.0));
    assert_eq!(app.marks.len(), 1);
    assert_eq!(app.image.as_raw(), base.as_raw(), "the drag does not flood the picture");
    let flat = app.flat();
    assert_eq!(flat.get_pixel(300, 225).0, app.style.rgba);
    assert_eq!(flat.get_pixel(100, 100).0[3], 0, "only the box is filled");
    let blue = [66, 126, 255, 255];
    app.tool = Tool::Move;
    app.selected = vec![app.marks[0].id];
    app.set_ink(blue);
    assert_eq!((app.marks[0].style.rgba, app.marks[0].style.fill), (blue, blue), "a solid box changes colour as one");
    app.undo();
    assert!(app.marks.is_empty(), "one undo removes the box");
}

#[test]
fn fill_opacity_lets_the_picture_show_through() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Fill;
    app.style.opacity = 40.0;
    drag(&ctx, &mut app, &mut clock, at(200.0, 150.0), at(400.0, 300.0));
    let faded = app.flat().get_pixel(300, 225).0;
    assert!(faded[3] > 80 && faded[3] < 140, "opacity thins the filled box, got {faded:?}");
}

#[test]
fn fill_undo_puts_the_old_pixels_back() {
    let mut app = App::for_test();
    {
        let img = std::sync::Arc::make_mut(&mut app.image);
        img.put_pixel(10, 10, Rgba([1, 2, 3, 255]));
    }
    app.note_image();
    app.push_undo();
    {
        let img = std::sync::Arc::make_mut(&mut app.image);
        crate::tools::flood_fill(img, 10, 10, [231, 16, 16, 255], 0, 100.0);
    }
    app.note_image();
    let shown = app.image_gen;
    assert_eq!(app.image.get_pixel(10, 10).0, [231, 16, 16, 255]);
    app.undo();
    assert_eq!(app.image.get_pixel(10, 10).0, [1, 2, 3, 255], "undo restores the pixels fill replaced");
    assert_ne!(app.image_gen, shown, "undo must refresh the picture on screen");
}

#[test]
fn double_click_edits_text_and_callout() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Move;
    let text_id = app.alloc_id();
    app.marks.push(crate::model::Mark::make(
        text_id,
        MarkKind::Text {
            rect: [200.0, 200.0, 240.0, 80.0],
            text: "Hello".into(),
        },
        crate::model::Style::default(),
    ));
    click(&ctx, &mut app, &mut clock, at(220.0, 220.0));
    assert!(app.editing.is_none(), "one click only selects a label");
    click(&ctx, &mut app, &mut clock, at(220.0, 220.0));
    assert_eq!(app.editing, Some(text_id), "a second click edits the label");
    assert_eq!(app.edit_text, "Hello");
    assert!(ctx.memory(|m| m.focused().is_some()), "the text field is on screen");

    app.finish_editing();
    // Let the double-click window close before the next one.
    for _ in 0..8 {
        frame_once(&ctx, &mut app, &mut clock);
    }
    app.tool = Tool::Move;
    let callout_id = app.alloc_id();
    app.marks.push(crate::model::Mark::make(
        callout_id,
        MarkKind::Callout {
            rect: [180.0, 320.0, 200.0, 80.0],
            tail: [180.0, 460.0],
            text: "Hi".into(),
        },
        crate::model::Style::default(),
    ));
    let before = app.marks.len();
    click(&ctx, &mut app, &mut clock, at(220.0, 350.0));
    assert!(app.editing.is_none(), "one click does not open a balloon");
    click(&ctx, &mut app, &mut clock, at(220.0, 350.0));
    assert_eq!(app.marks.len(), before, "the second click does not add a mark");
    assert_eq!(app.editing, Some(callout_id), "a second click edits the balloon");
    assert_eq!(app.edit_text, "Hi");
    assert!(ctx.memory(|m| m.focused().is_some()), "the balloon text field is on screen");
}

#[test]
fn clicking_existing_text_edits_it_again() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Text;
    let id = app.alloc_id();
    app.marks.push(crate::model::Mark::make(
        id,
        MarkKind::Text {
            rect: [200.0, 200.0, 240.0, 80.0],
            text: "Hello".into(),
        },
        crate::model::Style::default(),
    ));
    click(&ctx, &mut app, &mut clock, at(220.0, 220.0));
    assert_eq!(app.editing, Some(id), "clicking a text box opens it again");
    assert_eq!(app.edit_text, "Hello");
    assert_eq!(app.marks.len(), 1, "the click does not create a second box");
}

#[test]
fn font_size_changes_the_drawn_text() {
    let mut app = App::for_test();
    let mut style = crate::model::Style::default();
    style.font_size = 16.0;
    app.marks.push(crate::model::Mark::make(
        1,
        MarkKind::Text {
            rect: [8.0, 8.0, 400.0, 160.0],
            text: "Hello".into(),
        },
        style,
    ));
    let small = app.flat().pixels().filter(|p| p.0[3] > 20).count();
    app.marks[0].style.font_size = 48.0;
    let big = app.flat().pixels().filter(|p| p.0[3] > 20).count();
    assert!(big > small, "a larger font size draws more ink, small {small} big {big}");
}

#[test]
fn documents_prompt_and_sidecar_roundtrip() {
    let (ctx, mut app, mut clock) = fresh();
    click(&ctx, &mut app, &mut clock, Pos2::new(480.5, 54.0));
    drag(&ctx, &mut app, &mut clock, at(70.0, 70.0), at(180.0, 160.0));
    assert!(app.dirty);
    let kind = app.marks[0].kind.clone();
    key_press(&ctx, &mut app, &mut clock, Key::N, true, false);
    assert_eq!(app.docs.len(), 2);
    assert!(app.marks.is_empty(), "a new document starts blank");
    click(&ctx, &mut app, &mut clock, Pos2::new(70.0, 101.0));
    assert!(!app.marks.is_empty(), "the tab brings the first document back");
    key_press(&ctx, &mut app, &mut clock, Key::W, true, false);
    assert!(app.close_prompt, "closing a dirty document asks first");
    assert!(!app.marks.is_empty());

    let dir = std::env::temp_dir().join(format!("snapo-docs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir);
    app.close_prompt = false;
    key_press(&ctx, &mut app, &mut clock, Key::S, true, false);
    let id = app.current_id.clone();
    assert!(app.library.doc_path(&id).exists(), "a sidecar sits next to the picture");
    let mut again = App::for_test();
    again.persist = true;
    again.library = app.library.clone();
    let before = again.image_gen;
    assert!(again.load_id(&id));
    assert_ne!(again.image_gen, before, "opening a saved picture must refresh the editor texture");
    assert!(again.fit_pending);
    assert_eq!(again.marks.len(), 1);
    assert_eq!(again.marks[0].kind, kind, "reopening keeps the mark editable");
}

#[test]
fn placed_controls_are_stored_beside_the_picture() {
    let dir = std::env::temp_dir().join(format!("snapo-marks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::for_test();
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    app.image = std::sync::Arc::new(image::RgbaImage::from_pixel(4, 4, Rgba([1, 2, 3, 255])));
    app.library.upsert(
        crate::library::Item {
            id: "shot".into(),
            name: "shot".into(),
            created: 1,
            tags: Vec::new(),
            width: 4,
            height: 4,
            scale: 1,
            duration: 0.0,
            video: String::new(),
        },
        &crate::render::png_bytes(&app.image),
        &[],
        &app.style,
    );
    app.current_id = "shot".into();
    app.marks.push(crate::model::Mark::make(
        1,
        MarkKind::Arrow { a: [0.0, 0.0], b: [3.0, 3.0], bend: None },
        app.style.clone(),
    ));
    let pixel = app.image.get_pixel(0, 0).0;
    app.bump();
    app.flush_marks();
    let mut again = App::for_test();
    again.persist = true;
    again.library = crate::library::Library::in_dir(dir.clone());
    assert!(again.load_id("shot"));
    assert_eq!(again.marks.len(), 1, "a restart opens the controls that were placed");
    assert_eq!(again.image.get_pixel(0, 0).0, pixel, "the picture is not flattened");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn menu_commands_follow_the_same_path_as_shortcuts() {
    let (ctx, mut app, mut clock) = fresh();
    click(&ctx, &mut app, &mut clock, Pos2::new(480.5, 54.0));
    drag(&ctx, &mut app, &mut clock, at(80.0, 80.0), at(200.0, 160.0));
    let w = app.image.width();
    app.perform("flip-h");
    assert_eq!(app.image.width(), w);
    let moved = app.marks[0].edit_rect()[0];
    assert!(moved > 400.0, "flip horizontal mirrors the mark");
    app.perform("undo");
    assert!(app.marks[0].edit_rect()[0] < 200.0);
    let zoom = app.zoom;
    app.perform("zoom-in");
    assert!(app.zoom > zoom);
    key_press(&ctx, &mut app, &mut clock, Key::N, true, false);
    assert_eq!(app.docs.len(), 2, "the new-document shortcut uses the menu command");
    app.perform("prefs");
    assert!(app.prefs_open);
}

#[test]
fn status_menu_starts_region_scroll_and_record() {
    let mut app = App::for_test();
    app.persist = true;
    assert!(app.start_status_capture(crate::menu_bar::STATUS_REGION));
    assert!(app.arm_capture);
    assert_eq!(app.capture_mode, CaptureMode::Image);
    assert_eq!(app.caps.selection, ShotMode::Region);
    assert!(app.overlay.pick_window, "region mode also takes the outlined window on a click");

    if cfg!(target_os = "macos") {
        assert!(app.start_status_capture(crate::menu_bar::STATUS_SCROLL));
        assert_eq!(app.capture_mode, CaptureMode::Scroll);
        assert_eq!(app.caps.selection, ShotMode::Scrolling);
        assert!(!app.overlay.pick_window);
    } else {
        assert!(!app.start_status_capture(crate::menu_bar::STATUS_SCROLL), "scrolling capture stays on macOS");
        assert_eq!(app.caps.selection, ShotMode::Region);
    }

    assert!(app.start_status_capture(crate::menu_bar::STATUS_RECORD));
    assert_eq!(app.capture_mode, CaptureMode::Video);
    if cfg!(target_os = "macos") {
        assert_eq!(app.caps.selection, ShotMode::Scrolling, "a region recording leaves the still mode alone");
    } else {
        assert_eq!(app.caps.selection, ShotMode::Region, "a region recording leaves the still mode alone");
    }
    assert!(app.overlay.preset.is_none());
    assert!(app.arm_capture);
    assert!(!app.overlay.pick_window);

    app.arm_capture = false;
    assert!(!app.start_status_capture("zoom-in"), "the status menu does not steal system-menu commands");
    assert!(!app.arm_capture);
}

#[test]
fn the_screenshot_menu_changes_the_default_mode() {
    let (ctx, mut app, mut clock) = fresh();
    click(&ctx, &mut app, &mut clock, Pos2::new(64.0, 62.5));
    assert!(app.popup == crate::state::Popup::ShotMode);
    if cfg!(target_os = "macos") {
        click(&ctx, &mut app, &mut clock, Pos2::new(100.0, 165.0));
        assert!(app.popup == crate::state::Popup::None);
        assert_eq!(app.caps.selection, ShotMode::Scrolling);
        assert_eq!(crate::i18n::shot_mode(app.caps.selection), "Scrolling");
        assert!(!app.arm_capture, "picking a default mode does not start a capture");
        click(&ctx, &mut app, &mut clock, Pos2::new(64.0, 62.5));
        assert!(app.popup == crate::state::Popup::ShotMode);
        click(&ctx, &mut app, &mut clock, Pos2::new(100.0, 137.0));
        assert!(app.popup == crate::state::Popup::None);
        assert_eq!(app.caps.selection, ShotMode::Window);
        assert_eq!(crate::i18n::shot_mode(app.caps.selection), "Window");
        assert!(app.gallery.is_none(), "tests do not open the window picker");
        assert!(!app.arm_capture);
    } else {
        click(&ctx, &mut app, &mut clock, Pos2::new(100.0, 109.0));
        assert!(app.popup == crate::state::Popup::None);
        assert_eq!(app.caps.selection, ShotMode::Region);
        assert_eq!(crate::i18n::shot_mode(app.caps.selection), "Region");
        assert!(!app.arm_capture, "picking a default mode does not start a capture");
        app.set_shot_mode(ShotMode::Window);
        app.set_shot_mode(ShotMode::Scrolling);
        assert_eq!(app.caps.selection, ShotMode::Region, "window and scrolling stay off outside macOS");
    }
}

#[test]
fn the_toolbar_cursor_switch_is_what_the_next_shot_uses() {
    let (ctx, mut app, mut clock) = fresh();
    assert!(app.caps.cursor);
    click(&ctx, &mut app, &mut clock, Pos2::new(152.0, 62.5));
    assert!(!app.caps.cursor, "the toolbar switch turns the pointer off");
    app.persist = true;
    app.start_still();
    assert!(!app.cursor_mark, "the next screenshot leaves the pointer out");
    app.arm_capture = false;
    click(&ctx, &mut app, &mut clock, Pos2::new(152.0, 62.5));
    assert!(app.caps.cursor, "clicking again puts the pointer back");
}

#[test]
fn the_properties_panel_picks_the_shape() {
    let (ctx, mut app, mut clock) = fresh();
    click(&ctx, &mut app, &mut clock, Pos2::new(480.5, 62.5));
    assert_eq!(app.tool, Tool::Shape);
    click(&ctx, &mut app, &mut clock, Pos2::new(1060.6, 156.0));
    assert_eq!(app.shape_kind, ShapeKind::Ellipse);
    drag(&ctx, &mut app, &mut clock, at(80.0, 80.0), at(240.0, 180.0));
    match &app.marks.last().unwrap().kind {
        MarkKind::Shape { kind: ShapeKind::Ellipse, .. } => {}
        other => panic!("ellipse was stored as {other:?}"),
    }
    click(&ctx, &mut app, &mut clock, Pos2::new(1000.4, 156.0));
    assert_eq!(app.shape_kind, ShapeKind::RoundRect);
    match &app.marks.last().unwrap().kind {
        MarkKind::Shape { kind: ShapeKind::RoundRect, .. } => {}
        other => panic!("the selected shape follows the properties choice, got {other:?}"),
    }
}

#[test]
fn the_screenshot_button_uses_the_saved_mode() {
    let mut app = App::for_test();
    app.set_shot_mode(ShotMode::FullScreen);
    app.start_still();
    assert_eq!(app.caps.selection, ShotMode::FullScreen);
    assert_eq!(app.capture_mode, CaptureMode::Image);
    assert!(!app.arm_capture);
    app.set_shot_mode(ShotMode::Scrolling);
    app.start_still();
    if cfg!(target_os = "macos") {
        assert_eq!(app.capture_mode, CaptureMode::Scroll);
        app.set_shot_mode(ShotMode::Window);
        app.start_still();
        assert_eq!(app.caps.selection, ShotMode::Window);
        assert_eq!(app.capture_mode, CaptureMode::Image);
        assert!(app.gallery.is_none());
        assert!(!app.arm_capture, "tests do not open the system window picker");
    } else {
        assert_eq!(app.caps.selection, ShotMode::Region);
        assert_eq!(app.capture_mode, CaptureMode::Image);
        app.set_shot_mode(ShotMode::Window);
        app.start_still();
        assert_eq!(app.caps.selection, ShotMode::Region);
        assert!(app.gallery.is_none());
    }
    app.start_video();
    assert_eq!(app.capture_mode, CaptureMode::Video);
    app.set_shot_mode(ShotMode::Region);
    assert_eq!(app.caps.selection, ShotMode::Region);
    assert_eq!(app.capture_mode, CaptureMode::Video, "choosing a still mode does not start a recording");
}

#[test]
fn shortcut_capture_prefers_the_physical_key() {
    let (ctx, mut app, mut clock) = fresh();
    app.settings_open = true;
    app.shortcut_edit = Some("shot".into());
    let modifiers = Modifiers { command: true, ..Default::default() };
    step(
        &ctx,
        &mut app,
        &mut clock,
        vec![Event::Key {
            key: Key::S,
            physical_key: Some(Key::J),
            pressed: true,
            repeat: false,
            modifiers,
        }],
    );
    let shot = app.keys.get("shot");
    assert!(shot.command && !shot.shift && shot.key == "J", "physical key wins, got {}", shot.label());
}

fn tap_mod(ctx: &Context, app: &mut App, clock: &mut f64, key: Key, modifiers: Modifiers) {
    step(
        ctx,
        app,
        clock,
        vec![
            Event::ModifiersChanged(modifiers),
            Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            },
        ],
    );
    step(
        ctx,
        app,
        clock,
        vec![
            Event::Key {
                key,
                physical_key: Some(key),
                pressed: false,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Event::ModifiersChanged(Modifiers::default()),
        ],
    );
}

#[test]
fn settings_records_a_double_shift_shortcut() {
    let (ctx, mut app, mut clock) = fresh();
    app.settings_open = true;
    app.shortcut_edit = Some("shot".into());
    let shift = Modifiers { shift: true, ..Default::default() };
    tap_mod(&ctx, &mut app, &mut clock, Key::ShiftLeft, shift);
    tap_mod(&ctx, &mut app, &mut clock, Key::ShiftRight, shift);
    assert!(app.shortcut_edit.is_none(), "the second Shift finishes recording");
    let shot = app.keys.get("shot");
    assert_eq!(shot.double.as_deref(), Some("Shift"), "got {}", shot.label());
}

#[test]
fn double_shift_selects_the_bound_tool() {
    let (ctx, mut app, mut clock) = fresh();
    app.keys.assign("tool-pen", crate::shortcuts::Chord::double("Shift")).unwrap();
    let shift = Modifiers { shift: true, ..Default::default() };
    tap_mod(&ctx, &mut app, &mut clock, Key::ShiftLeft, shift);
    tap_mod(&ctx, &mut app, &mut clock, Key::ShiftLeft, shift);
    assert_eq!(app.tool, Tool::Pen);
}

#[test]
fn shift_then_a_does_not_fire_a_double_tap_binding() {
    let (ctx, mut app, mut clock) = fresh();
    app.keys.assign("tool-pen", crate::shortcuts::Chord::double("Shift")).unwrap();
    let shift = Modifiers { shift: true, ..Default::default() };
    step(
        &ctx,
        &mut app,
        &mut clock,
        vec![
            Event::ModifiersChanged(shift),
            Event::Key {
                key: Key::ShiftLeft,
                physical_key: Some(Key::ShiftLeft),
                pressed: true,
                repeat: false,
                modifiers: shift,
            },
        ],
    );
    key_press(&ctx, &mut app, &mut clock, Key::A, false, true);
    tap_mod(&ctx, &mut app, &mut clock, Key::ShiftLeft, shift);
    assert_eq!(app.tool, Tool::Arrow, "Shift+A is a combination, not Shift Shift");
}

#[test]
fn the_settings_button_opens_the_panel() {
    let (ctx, mut app, mut clock) = fresh();
    // macOS keeps the gear at the right edge. Linux and Windows put window
    // buttons there, and the gear sits just to their left.
    let gear_x = if cfg!(target_os = "macos") { 1146.0 } else { 1064.0 };
    click(&ctx, &mut app, &mut clock, Pos2::new(gear_x, 17.0));
    assert!(app.settings_open, "the gear opens settings");
    let shapes = painted_shapes(&ctx, &mut app, &mut clock);
    let version = format!("{} {}", crate::brand::NAME, env!("CARGO_PKG_VERSION"));
    assert!(painted_text(&shapes).iter().any(|(_, text, _)| text == &version),
        "the settings header shows the current build version");
    app.shortcut_edit = Some("shot".into());
    key_press(&ctx, &mut app, &mut clock, Key::J, true, false);
    assert!(app.shortcut_edit.is_none());
    let shot = app.keys.get("shot");
    assert!(shot.command && !shot.shift && shot.key == "J");
}

#[test]
fn appearance_shows_launch_at_login_and_tests_do_not_register_it() {
    let (ctx, mut app, mut clock) = fresh();
    let gear_x = if cfg!(target_os = "macos") { 1146.0 } else { 1064.0 };
    click(&ctx, &mut app, &mut clock, Pos2::new(gear_x, 17.0));
    assert!(app.settings_open, "the gear opens settings");
    // Appearance is the middle tab of the settings dialog.
    click(&ctx, &mut app, &mut clock, Pos2::new(582.5, 159.5));
    assert_eq!(app.settings_tab, SettingsTab::Appearance, "the appearance tab opens");
    let before = crate::autostart::enabled();
    click(&ctx, &mut app, &mut clock, Pos2::new(582.5, 252.5));
    assert_eq!(crate::autostart::enabled(), before, "a test window must not change the login item");
    assert!(app.settings_open, "clicking the switch keeps settings open");
}

#[test]
fn global_hotkey_reports_the_platform_result() {
    let mut app = App::for_test();
    crate::menu_bar::install(&mut app);
    assert!(!app.hotkey_note.is_empty());
    let honest = app.hotkey_note.contains("registered") || app.hotkey_note.contains("unavailable");
    assert!(honest, "the panel must say what the system actually did, got {}", app.hotkey_note);
}

#[test]
fn fast_drag_starts_where_the_button_went_down() {
    let (ctx, mut app, mut clock) = fresh();
    drag_one_frame(&ctx, &mut app, &mut clock, at(40.0, 50.0), at(400.0, 220.0));
    let MarkKind::Arrow { a, b, .. } = &app.marks[0].kind else {
        panic!("arrow missing");
    };
    assert!((a[0] - 40.0).abs() < 2.0 && (a[1] - 50.0).abs() < 2.0, "start {a:?}");
    assert!((b[0] - 400.0).abs() < 8.0 && (b[1] - 220.0).abs() < 8.0, "end {b:?}");
    assert_eq!(app.tool, Tool::Arrow, "the drawing tool stays armed");
    assert_eq!(app.marks[0].guide_points().len(), 3);
    assert!(!app.marks[0].uses_box_handles());
    click(&ctx, &mut app, &mut clock, Pos2::new(480.5, 54.0));
    drag(&ctx, &mut app, &mut clock, at(80.0, 80.0), at(200.0, 160.0));
    assert_eq!(app.tool, Tool::Shape, "a shape does not fall back to Move");
}

#[test]
fn toast_clears_after_it_expires() {
    let (ctx, mut app, mut clock) = fresh();
    app.toast("Undid the last change.");
    frame_once(&ctx, &mut app, &mut clock);
    assert!(!app.message.is_empty());
    for _ in 0..200 {
        frame_once(&ctx, &mut app, &mut clock);
    }
    assert!(app.message.is_empty(), "the toast must leave on its own");
}

#[test]
fn capture_crops_the_picture_taken_before_the_overlay() {
    let mut app = App::for_test();
    app.persist = true;
    app.begin_capture();
    assert!(app.arm_capture, "the overlay must wait until the picture exists");
    assert!(!app.overlay.open);
    let mut image = image::RgbaImage::new(400, 200);
    for y in 20..80 {
        for x in 40..160 {
            image.put_pixel(x, y, Rgba([240, 220, 30, 255]));
        }
    }
    app.receive_shot(vec![crate::capture::screen::DisplayGrab {
        index: 1,
        origin: [0.0, 0.0],
        size_pts: [200.0, 100.0],
        image: std::sync::Arc::new(image),
    }]);
    app.overlay.selection = Some([40.0, 20.0, 120.0, 60.0]);
    app.accept_overlay_selection();
    assert_eq!(app.image.dimensions(), (120, 60));
    assert_eq!(app.image.get_pixel(0, 0).0, [240, 220, 30, 255]);
    assert_eq!(app.scale, 2, "scale follows the display, in real pixels");
    assert!(app.fit_pending);
    let ctx = Context::default();
    let mut clock = 0.0;
    frame_once(&ctx, &mut app, &mut clock);
    assert!(!app.fit_pending);
    let canvas_w = 1165.0 - 269.0;
    let canvas_h = 699.0 - 34.0 - 57.0 - 1.0 - 44.0 - 115.0;
    let fill = f32::min((canvas_w as f32 - 24.0) / 120.0, (canvas_h as f32 - 24.0) / 60.0);
    let expect = fill.min(2.0);
    assert!(fill > 2.0, "this capture is small enough that filling the editor would exceed 2×, fill {fill}");
    assert!((app.zoom - expect).abs() < 0.01, "a small capture stops at 2×, zoom {} vs {}", app.zoom, expect);
}

fn scroll_selection(app: &mut App) {
    app.capture_mode = CaptureMode::Scroll;
    app.begin_capture();
    let mut image = image::RgbaImage::new(400, 200);
    for y in 20..80 {
        for x in 40..160 {
            image.put_pixel(x, y, Rgba([240, 220, 30, 255]));
        }
    }
    app.receive_shot(vec![crate::capture::screen::DisplayGrab {
        index: 1,
        origin: [0.0, 0.0],
        size_pts: [200.0, 100.0],
        image: std::sync::Arc::new(image),
    }]);
    app.overlay.mode = CaptureMode::Scroll;
    app.overlay.selection = Some([40.0, 20.0, 120.0, 60.0]);
    app.accept_overlay_selection();
}

#[test]
fn a_scrolling_capture_waits_for_the_user_and_finishes_on_done() {
    let mut app = App::for_test();
    let before = app.image.dimensions();
    scroll_selection(&mut app);
    let job = app.scroll_job.as_ref().expect("the selection starts a job that waits for the user");
    assert_eq!(job.points, [20.0, 10.0, 60.0, 30.0], "the bar and frame use screen points");
    assert_eq!(job.frames, 1);
    assert!(job.session.is_none(), "no capture worker starts until a UI context is attached");
    assert_eq!(app.image.dimensions(), before, "no picture is opened before Done");
    app.scroll_job.as_mut().unwrap().finish = true;
    app.tick_jobs(1.0);
    assert!(app.scroll_job.is_none());
    assert_eq!(app.image.dimensions(), (120, 60), "Done opens what was selected");
}

#[test]
fn escape_cancels_the_screenshot_overlay() {
    let (ctx, mut app, mut clock) = fresh();
    app.overlay.open = true;
    app.overlay.selection = Some([10.0, 10.0, 40.0, 40.0]);
    key_press(&ctx, &mut app, &mut clock, Key::Escape, false, false);
    assert!(!app.overlay.open, "esc leaves the screenshot");
    assert!(app.overlay.result.is_none(), "esc does not keep the selection");
}

#[test]
fn cancelling_a_scrolling_capture_opens_nothing() {
    let mut app = App::for_test();
    scroll_selection(&mut app);
    app.scroll_job.as_mut().unwrap().cancel = true;
    app.tick_jobs(1.0);
    assert!(app.scroll_job.is_none());
    assert_ne!(app.image.dimensions(), (120, 60));
}

#[test]
fn tall_document_is_split_into_tiles_under_gpu_limit() {
    let ctx = Context::default();
    let max_side = ctx.input(|i| i.max_texture_side) as u32;
    let tall = image::RgbaImage::new(160, 20_000);
    let mut app = App::for_test();
    app.replace_image(tall, Some("tall".into()), 2);
    app.ensure_tex(&ctx);
    assert!(app.tex.len() >= 5, "tall document must be split into multiple tiles, got {}", app.tex.len());
    for tile in &app.tex {
        assert!(tile.w <= max_side && tile.h <= max_side);
    }
    let total_h: u32 = app.tex.iter().map(|t| t.h).sum();
    assert_eq!(total_h, 20_000);
    let thumb = crate::state::downsample_color(&app.image, 512);
    assert!(thumb.size[0] <= 512 && thumb.size[1] <= 512);
}

#[test]
fn empty_text_is_discarded_and_export_has_no_frame() {
    let (ctx, mut app, mut clock) = fresh();
    click(&ctx, &mut app, &mut clock, Pos2::new(527.5, 54.0));
    click(&ctx, &mut app, &mut clock, at(120.0, 80.0));
    key_press(&ctx, &mut app, &mut clock, Key::Escape, false, false);
    assert!(app.marks.iter().all(|m| !matches!(m.kind, MarkKind::Text { .. })));
    click(&ctx, &mut app, &mut clock, Pos2::new(527.5, 54.0));
    click(&ctx, &mut app, &mut clock, at(120.0, 80.0));
    type_text(&ctx, &mut app, &mut clock, "Hello");
    key_press(&ctx, &mut app, &mut clock, Key::Escape, false, false);
    let MarkKind::Text { rect, text } = app.marks[0].kind.clone() else {
        panic!("text");
    };
    assert_eq!(text, "Hello");
    let flat = app.flat();
    let x = rect[0] as u32 + 4;
    let y = rect[1] as u32 + 40;
    assert_eq!(flat.get_pixel(x, y).0[3], 0, "text has no filled frame");
}

#[test]
fn library_drops_a_missing_picture_and_tests_avoid_the_user_folder() {
    let dir = std::env::temp_dir().join(format!("snapo-test-lib-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut lib = crate::library::Library::in_dir(dir.clone());
    let png = {
        let image = image::RgbaImage::from_pixel(2, 2, Rgba([1, 2, 3, 255]));
        let path = dir.join("tiny.png");
        image.save(&path).unwrap();
        std::fs::read(path).unwrap()
    };
    let id = "gone".to_string();
    lib.upsert(
        crate::library::Item {
            id: id.clone(),
            name: "blank".into(),
            created: 1,
            tags: Vec::new(),
            width: 2,
            height: 2,
            scale: 1,
            duration: 0.0,
            video: String::new(),
        },
        &png,
        &[],
        &crate::model::Style::default(),
    );
    std::fs::remove_file(lib.image_path(&id)).unwrap();
    lib.reload();
    assert!(lib.items.iter().all(|it| it.id != id), "a missing file leaves the list");
    let app = App::for_test();
    assert_ne!(app.library.dir, crate::library::data_dir());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hello_export_matches_the_canvas_raster() {
    let (ctx, mut app, mut clock) = fresh();
    click(&ctx, &mut app, &mut clock, Pos2::new(527.5, 54.0));
    click(&ctx, &mut app, &mut clock, at(80.0, 70.0));
    type_text(&ctx, &mut app, &mut clock, "Hello");
    key_press(&ctx, &mut app, &mut clock, Key::Escape, false, false);
    let MarkKind::Text { rect, .. } = app.marks[0].kind.clone() else {
        panic!("text");
    };
    let style = app.marks[0].style.clone();
    let laid = crate::text_draw::layout("Hello", &style, rect[2].max(8.0), app.marks[0].style.rgba);
    let flat = app.flat();
    let mut compared = 0;
    for y in 0..laid.image.height() {
        for x in 0..laid.image.width() {
            let dx = rect[0].round() as i32 + x as i32;
            // Text sits on the vertical center of its box, on the canvas and in the export.
            let dy = crate::text_draw::placed_origin(rect, &laid.image).1.round() as i32 + y as i32;
            if dx < 0 || dy < 0 || dx >= flat.width() as i32 || dy >= flat.height() as i32 {
                continue;
            }
            let a = laid.image.get_pixel(x, y).0;
            let b = flat.get_pixel(dx as u32, dy as u32).0;
            for i in 0..4 {
                assert!(a[i].abs_diff(b[i]) <= 2, "canvas raster and export differ at {x},{y}");
            }
            compared += 1;
        }
    }
    assert!(compared > 10);
    let upper = crate::text_draw::layout("HELLO", &style, rect[2].max(8.0), app.marks[0].style.rgba);
    assert_ne!(laid.image.as_raw(), upper.image.as_raw());
}

#[test]
fn callout_is_a_clear_balloon_and_export_matches() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Callout;
    drag(&ctx, &mut app, &mut clock, at(120.0, 80.0), at(320.0, 200.0));
    let mark = app.marks[0].clone();
    assert_eq!(mark.style.fill[3], 0, "the balloon interior is clear");
    assert!(mark.style.width < 3.0, "the outline is thin");
    let MarkKind::Callout { rect, tail, .. } = &mark.kind else {
        panic!("callout");
    };
    assert!(tail[1] > rect[1] + rect[3], "the tail points outside the body");
    let (origin, ras) = crate::balloon::raster(&mark);
    let flat = app.flat();
    let mut ink = 0u32;
    for y in 0..ras.height() {
        for x in 0..ras.width() {
            let dx = origin[0].round() as i32 + x as i32;
            let dy = origin[1].round() as i32 + y as i32;
            if dx < 0 || dy < 0 || dx >= flat.width() as i32 || dy >= flat.height() as i32 {
                continue;
            }
            let a = ras.get_pixel(x, y).0;
            let b = flat.get_pixel(dx as u32, dy as u32).0;
            for i in 0..4 {
                assert!(a[i].abs_diff(b[i]) <= 2);
            }
            if a[3] > 0 {
                ink += 1;
            }
        }
    }
    assert!(ink > 50, "the balloon paints pixels");
    key_press(&ctx, &mut app, &mut clock, Key::Escape, false, false);
    assert!(
        app.marks.iter().any(|m| matches!(&m.kind, MarkKind::Callout { text, .. } if text.trim().is_empty())),
        "an empty callout stays"
    );
    app.tool = Tool::Shape;
    drag(&ctx, &mut app, &mut clock, at(40.0, 40.0), at(140.0, 120.0));
    let shape = app.marks.last().unwrap();
    assert_eq!(shape.style.fill[3], 0, "a new shape is an outline");
    assert!((shape.style.width - crate::paint::RECT_STROKE).abs() < 0.1);
}

#[test]
fn callout_uses_the_chosen_color_and_font() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Callout;
    assert_eq!(app.tool, Tool::Callout);
    app.style.rgba = [0, 128, 64, 255];
    app.style.font_size = 36.0;
    app.style.font_family = 1;
    drag(&ctx, &mut app, &mut clock, at(120.0, 80.0), at(320.0, 200.0));
    let mark = &app.marks[0];
    assert_eq!(mark.style.rgba, [0, 128, 64, 255], "the outline is the chosen colour");
    assert_eq!(mark.style.text_rgba, [0, 128, 64, 255], "the letters are the chosen colour");
    assert_eq!(mark.style.font_size, 36.0, "the chosen font size is kept");
    assert_eq!(mark.style.font_family, 1, "the chosen typeface is kept");
    assert_eq!(mark.style.fill[3], 0, "the balloon interior stays clear");
    if let MarkKind::Callout { text, .. } = &mut app.marks[0].kind {
        *text = "Hi".into();
    }
    let (_, ras) = crate::balloon::raster(&app.marks[0]);
    let green = ras.pixels().filter(|p| p.0[1] > 90 && p.0[1] < 170 && p.0[0] < 40 && p.0[3] > 180).count();
    assert!(green > 8, "the drawn letters are green, not black");
    app.style.font_size = 48.0;
    app.restyle_selected();
    assert_eq!(app.marks[0].style.font_size, 48.0, "the font slider changes a callout");
    app.set_ink([20, 40, 200, 255]);
    assert_eq!(app.marks[0].style.text_rgba, [20, 40, 200, 255]);
    assert_eq!(app.marks[0].style.rgba, [20, 40, 200, 255]);
    assert_eq!(app.marks[0].style.font_size, 48.0, "a new colour keeps the font");
    assert_eq!(app.marks[0].style.fill[3], 0, "a new colour does not fill the balloon");
}

#[test]
fn blur_on_noise_changes_only_the_inside() {
    let (ctx, mut app, mut clock) = fresh();
    {
        let img = std::sync::Arc::make_mut(&mut app.image);
        for y in 0..img.height() {
            for x in 0..img.width() {
                let v = ((x.wrapping_mul(17) + y.wrapping_mul(31)) % 251) as u8;
                img.put_pixel(x, y, Rgba([v, 255 - v, ((x * y) % 200) as u8, 255]));
            }
        }
    }
    app.note_image();
    let outside = app.image.get_pixel(4, 4).0;
    click(&ctx, &mut app, &mut clock, Pos2::new(762.5, 54.0));
    drag(&ctx, &mut app, &mut clock, at(160.0, 140.0), at(340.0, 280.0));
    let flat = app.flat();
    assert_ne!(flat.get_pixel(250, 200).0, app.image.get_pixel(250, 200).0);
    assert_eq!(flat.get_pixel(4, 4).0, outside);
    let (patch, _) = crate::fx::patch(&app.image, &app.marks[..1]).unwrap();
    assert_ne!(patch.get_pixel(patch.width() / 2, patch.height() / 2).0, app.image.get_pixel(250, 200).0);
    click(&ctx, &mut app, &mut clock, Pos2::new(809.5, 54.0));
    click(&ctx, &mut app, &mut clock, Pos2::new(858.0, 300.0));
    drag(&ctx, &mut app, &mut clock, at(40.0, 40.0), at(90.0, 90.0));
    let flat = app.flat();
    assert_ne!(flat.get_pixel(60, 60).0, app.image.get_pixel(60, 60).0, "pixelate changes the noisy pixels");
    assert_eq!(flat.get_pixel(4, 4).0, outside);
}

#[test]
fn deleting_a_library_item_can_be_undone() {
    let dir = std::env::temp_dir().join(format!("snapo-trash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::for_test();
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    let id = "keep-me".to_string();
    app.library.upsert(
        crate::library::Item {
            id: id.clone(),
            name: "keep".into(),
            created: 2,
            tags: Vec::new(),
            width: 2,
            height: 2,
            scale: 1,
            duration: 0.0,
            video: String::new(),
        },
        &[0, 0, 0, 0],
        &[],
        &crate::model::Style::default(),
    );
    app.delete_item(&id);
    assert!(!app.library.image_path(&id).is_file());
    assert!(dir.join("trash").join(format!("{id}.png")).is_file());
    assert_eq!(app.message, "Deleted - Undo");
    app.undo();
    assert!(app.library.image_path(&id).is_file(), "undo puts the picture back");
    app.delete_item(&id);
    let trashed = app.library.trashed.clone().unwrap();
    app.library.purge_trash(&trashed.id);
    assert!(!dir.join("trash").join(format!("{id}.png")).exists(), "expiry removes the file for good");
    let _ = std::fs::remove_dir_all(&dir);
}

fn put_shot(app: &mut App, id: &str, created: i64, pixel: [u8; 4], size: (u32, u32)) {
    let image = image::RgbaImage::from_pixel(size.0, size.1, Rgba(pixel));
    app.library.upsert(
        crate::library::Item {
            id: id.into(),
            name: id.into(),
            created,
            tags: Vec::new(),
            width: size.0,
            height: size.1,
            scale: 1,
            duration: 0.0,
            video: String::new(),
        },
        &crate::render::png_bytes(&image),
        &[],
        &crate::model::Style::default(),
    );
}

#[test]
fn deleting_the_open_picture_replaces_the_editor_image() {
    let dir = std::env::temp_dir().join(format!("snapo-del-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::for_test();
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    put_shot(&mut app, "older-shot", 10, [1, 2, 3, 255], (4, 4));
    put_shot(&mut app, "newer-shot", 20, [9, 8, 7, 255], (6, 5));
    assert!(app.load_id("newer-shot"));
    assert_eq!(app.image.get_pixel(0, 0).0, [9, 8, 7, 255]);
    app.delete_item("newer-shot");
    assert_ne!(app.current_id, "newer-shot", "the deleted picture cannot stay open");
    assert_eq!(app.image.get_pixel(0, 0).0, [1, 2, 3, 255], "the editor must show the remaining picture");
    assert!(!app.recent_ids().iter().any(|id| id == "newer-shot" || id == "current"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deleting_the_last_picture_clears_the_editor() {
    let dir = std::env::temp_dir().join(format!("snapo-del-last-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::for_test();
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    put_shot(&mut app, "only-shot", 10, [4, 5, 6, 255], (8, 7));
    assert!(app.load_id("only-shot"));
    app.delete_item("only-shot");
    assert!(app.current_id.is_empty() || app.current_id == "current");
    assert_ne!(app.image.get_pixel(0, 0).0, [4, 5, 6, 255], "the deleted picture must leave the canvas");
    assert!(app.library.items.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clicking_tray_delete_hides_the_picture_on_the_next_frame() {
    let dir = std::env::temp_dir().join(format!("snapo-del-tray-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (ctx, mut app, mut clock) = fresh();
    crate::ui::icons::install(&ctx);
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    put_shot(&mut app, "older-shot", 10, [1, 2, 3, 255], (4, 4));
    put_shot(&mut app, "newer-shot", 20, [9, 8, 7, 255], (6, 5));
    assert!(app.load_id("newer-shot"));
    frame_once(&ctx, &mut app, &mut clock);
    // First tray card is the newest picture; its trash button sits at the card's top-right.
    click(&ctx, &mut app, &mut clock, Pos2::new(142.0, 612.0));
    assert_eq!(app.message, "Deleted - Undo");
    assert_ne!(app.image.get_pixel(0, 0).0, [9, 8, 7, 255], "the canvas must drop the deleted picture without another click");
    assert_eq!(app.current_id, "older-shot");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn trackpad_scroll_reveals_older_tray_pictures() {
    let dir = std::env::temp_dir().join(format!("snapo-tray-scroll-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (ctx, mut app, mut clock) = fresh();
    crate::ui::icons::install(&ctx);
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    for i in 0..12 {
        put_shot(&mut app, &format!("shot-{i:02}"), 12 - i, [i as u8, 20, 30, 255], (4, 4));
    }
    assert!(app.load_id("shot-00"));
    frame_once(&ctx, &mut app, &mut clock);
    // The oldest cards sit past the right edge of the 1165-wide test window.
    let tray_y = 641.0;
    click(&ctx, &mut app, &mut clock, Pos2::new(1079.0, tray_y));
    assert_ne!(app.current_id, "shot-11", "the oldest picture is off the right edge before scrolling");
    assert!(app.load_id("shot-00"));
    frame_once(&ctx, &mut app, &mut clock);

    let hover = Pos2::new(400.0, tray_y);
    step(&ctx, &mut app, &mut clock, vec![Event::PointerMoved(hover)]);
    step(
        &ctx,
        &mut app,
        &mut clock,
        vec![
            Event::PointerMoved(hover),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::ZERO,
                phase: egui::TouchPhase::Start,
                source: egui::MouseWheelSource::Trackpad,
                modifiers: Modifiers::default(),
            },
        ],
    );
    // Negative X moves the row left, so earlier pictures on the right come into view.
    step(
        &ctx,
        &mut app,
        &mut clock,
        vec![
            Event::PointerMoved(hover),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(-800.0, 0.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Trackpad,
                modifiers: Modifiers::default(),
            },
        ],
    );
    click(&ctx, &mut app, &mut clock, Pos2::new(1079.0, tray_y));
    assert_eq!(app.current_id, "shot-11", "a trackpad slide should bring the oldest picture into view");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn launch_selects_the_newest_screenshot_or_recording() {
    let dir = std::env::temp_dir().join(format!("snapo-latest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::for_test();
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    let older = image::RgbaImage::from_pixel(4, 4, Rgba([1, 2, 3, 255]));
    let newer = image::RgbaImage::from_pixel(6, 5, Rgba([9, 8, 7, 255]));
    app.library.upsert(
        crate::library::Item {
            id: "older-shot".into(),
            name: "older".into(),
            created: 10,
            tags: Vec::new(),
            width: 4,
            height: 4,
            scale: 1,
            duration: 0.0,
            video: String::new(),
        },
        &crate::render::png_bytes(&older),
        &[],
        &crate::model::Style::default(),
    );
    app.library.upsert(
        crate::library::Item {
            id: "newer-take".into(),
            name: "newer take".into(),
            created: 20,
            tags: Vec::new(),
            width: 6,
            height: 5,
            scale: 1,
            duration: 4.0,
            video: "missing.mp4".into(),
        },
        &crate::render::png_bytes(&newer),
        &[],
        &crate::model::Style::default(),
    );
    assert!(app.open_latest_capture());
    assert_eq!(app.current_id, "newer-take");
    assert_eq!(app.doc_name, "newer take");
    assert_eq!(app.image.dimensions(), (6, 5));
    assert!(!app.dirty, "opening a saved capture is not an unsaved edit");
    let _ = std::fs::remove_dir_all(&dir);

    let mut empty = App::for_test();
    empty.persist = true;
    assert!(!empty.open_latest_capture(), "a fresh library keeps the welcome picture");
}

#[test]
fn opening_a_recent_picture_replaces_the_editor_image() {
    let dir = std::env::temp_dir().join(format!("snapo-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::for_test();
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    let image = image::RgbaImage::from_pixel(4, 4, Rgba([9, 8, 7, 255]));
    let png = crate::render::png_bytes(&image);
    app.library.upsert(
        crate::library::Item {
            id: "shot".into(),
            name: "shot".into(),
            created: 1,
            tags: Vec::new(),
            width: 4,
            height: 4,
            scale: 2,
            duration: 0.0,
            video: String::new(),
        },
        &png,
        &[],
        &crate::model::Style::default(),
    );
    let before = app.image_gen;
    assert!(app.load_id("shot"));
    assert_ne!(app.image_gen, before, "the editor texture has to be rebuilt");
    assert_eq!(app.image.get_pixel(0, 0).0, [9, 8, 7, 255]);
    assert!(app.fit_pending);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_unsaved_document_is_in_recent_immediately() {
    let mut app = App::for_test();
    app.doc_name = "Notes".into();
    app.current_id = "draft".into();
    app.library.items.push(crate::library::Item {
        id: "old".into(),
        name: "old".into(),
        created: 1,
        tags: Vec::new(),
        width: 8,
        height: 8,
        scale: 1,
        duration: 0.0,
        video: String::new(),
    });
    let ids = app.recent_ids();
    assert!(ids.iter().any(|id| id == "draft"), "the open document is listed before it is saved");
    assert!(ids.iter().any(|id| id == "old"));
    app.library.items.insert(
        0,
        crate::library::Item {
            id: "newer".into(),
            name: "newer".into(),
            created: 3,
            tags: Vec::new(),
            width: 8,
            height: 8,
            scale: 1,
            duration: 0.0,
            video: String::new(),
        },
    );
    app.current_id = "old".into();
    let row = app.recent_ids();
    app.current_id = "newer".into();
    assert_eq!(app.recent_ids(), row, "selecting a recent picture does not shuffle the row");
}

#[test]
fn font_row_changes_the_selected_text() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Move;
    let mut style = crate::model::Style::default();
    style.font_size = 12.0;
    app.marks.push(crate::model::Mark::make(
        1,
        MarkKind::Text {
            rect: [40.0, 40.0, 420.0, 160.0],
            text: "Hello".into(),
        },
        style,
    ));
    app.selected = vec![1];
    let small = app.flat().pixels().filter(|p| p.0[3] > 20).count();
    drag(&ctx, &mut app, &mut clock, Pos2::new(990.0, 247.0), Pos2::new(1080.0, 247.0));
    let size = app.marks[0].style.font_size;
    let big = app.flat().pixels().filter(|p| p.0[3] > 20).count();
    assert!(size > 40.0, "the font row sets the letter size, got {size}");
    assert!(big > small, "larger letters leave more ink, {small} -> {big}");
}

/// Drags each properties row of one selected mark, and checks what it changed.
#[test]
fn the_properties_panel_offers_what_each_mark_uses() {
    let rect = [200.0, 150.0, 180.0, 100.0];
    let arrow = MarkKind::Arrow { a: [200.0, 150.0], b: [420.0, 260.0], bend: None };
    let callout = MarkKind::Callout { rect, tail: [236.0, 278.0], text: "Hi".into() };
    let round = MarkKind::Shape { kind: ShapeKind::RoundRect, a: [200.0, 150.0], b: [380.0, 250.0], points: Vec::new() };
    type Read = fn(&crate::model::Style) -> f32;
    let rows: [(MarkKind, f32, Read); 6] = [
        (arrow, 289.0, |s| s.end_size),
        (callout, 289.0, |s| s.width),
        (round, 377.0, |s| s.corner),
        (MarkKind::Blur { rect, pixelate: false }, 247.0, |s| s.blur),
        (MarkKind::Blur { rect, pixelate: true }, 247.0, |s| s.block),
        (MarkKind::Magnify { rect }, 247.0, |s| s.zoom),
    ];
    for (kind, y, read) in rows {
        let (ctx, mut app, mut clock) = fresh();
        sharp(&mut app);
        app.tool = Tool::Move;
        let mut style = crate::model::Style::default();
        style.width = 4.0;
        app.marks.push(crate::model::Mark::make(1, kind.clone(), style));
        app.selected = vec![1];
        let (before, flat) = (app.marks[0].style.clone(), app.flat());
        drag(&ctx, &mut app, &mut clock, Pos2::new(1000.0, y), Pos2::new(1084.0, y));
        let set = read(&app.marks[0].style);
        assert!(set > read(&before), "{kind:?}: the row at {y} raises its property, got {set}");
        assert_ne!(app.flat().as_raw(), flat.as_raw(), "{kind:?}: the export follows the slider");
        app.set_ink([20, 40, 200, 255]);
        assert_eq!(read(&app.marks[0].style), set, "{kind:?}: a new colour keeps the property");
        app.undo();
        assert_eq!(read(&app.marks[0].style), read(&before), "{kind:?}: one undo reverses the drag");
    }
}

#[test]
fn a_step_and_its_number_keep_one_size() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Step;
    click(&ctx, &mut app, &mut clock, at(300.0, 300.0));
    let size = |app: &App| match app.marks[0].kind {
        MarkKind::Step { radius, .. } => (radius, app.marks[0].style.font_size),
        _ => panic!("step"),
    };
    let first = size(&app);
    drag(&ctx, &mut app, &mut clock, Pos2::new(1000.0, 247.0), Pos2::new(1084.0, 247.0));
    let big = size(&app);
    assert!(big.1 > first.1 && big.0 > first.0, "the font row grows the disc too, {first:?} -> {big:?}");
    drag(&ctx, &mut app, &mut clock, Pos2::new(1084.0, 247.0), Pos2::new(1000.0, 247.0));
    assert!(size(&app).0 < big.0, "and shrinks it again");
    let r = size(&app);
    app.marks[0].set_edit_rect([200.0, 200.0, 100.0, 100.0]);
    assert!(size(&app).0 == 50.0 && size(&app).1 > r.1, "resizing the disc resizes the number");
}

#[test]
fn a_block_size_chosen_before_drawing_is_used() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Pixelate;
    app.style.block = 33.0;
    drag(&ctx, &mut app, &mut clock, at(100.0, 100.0), at(300.0, 250.0));
    assert_eq!(app.marks[0].style.block, 33.0);
}

#[test]
fn an_exported_arrow_has_one_head_like_the_canvas() {
    let mut app = App::for_test();
    let kind = MarkKind::Arrow { a: [100.0, 100.0], b: [300.0, 100.0], bend: None };
    app.marks.push(crate::model::Mark::make(1, kind, crate::model::Style::default()));
    let flat = app.flat();
    let tall = |x: u32| (0..200).filter(|y| flat.get_pixel(x, *y).0[3] > 0).count();
    assert!(tall(285) > 12, "the tip has a head");
    assert!(tall(115) <= 11, "the start is only the shaft, got {}", tall(115));
}

#[test]
fn move_tool_drags_a_callout_body() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Move;
    app.marks.push(crate::model::Mark::make(
        1,
        MarkKind::Callout {
            rect: [200.0, 150.0, 180.0, 100.0],
            tail: [236.0, 278.0],
            text: "Hi".into(),
        },
        crate::model::Style::default(),
    ));
    app.selected = vec![1];
    app.next_id = 2;
    // Still open for typing, which used to cover the balloon and swallow the drag.
    app.editing = Some(1);
    app.edit_text = "Hi".into();
    drag(&ctx, &mut app, &mut clock, at(290.0, 200.0), at(390.0, 280.0));
    let MarkKind::Callout { rect, tail, text } = app.marks[0].kind.clone() else {
        panic!("callout");
    };
    assert_eq!(text, "Hi");
    assert!((rect[2] - 180.0).abs() < 1.0, "width stays put, got {rect:?}");
    assert!((rect[3] - 100.0).abs() < 1.0, "height stays put, got {rect:?}");
    assert!(rect[0] > 240.0 && rect[1] > 180.0, "the balloon moves, got {rect:?}");
    let dx = rect[0] - 200.0;
    let dy = rect[1] - 150.0;
    assert!((tail[0] - (236.0 + dx)).abs() < 1.0 && (tail[1] - (278.0 + dy)).abs() < 1.0, "the tail moves with the body, got {tail:?}");

    let corner = at(rect[0] + rect[2], rect[1] + rect[3]);
    let grown = at(rect[0] + rect[2] + 70.0, rect[1] + rect[3] + 40.0);
    drag(&ctx, &mut app, &mut clock, corner, grown);
    let MarkKind::Callout { rect: sized, .. } = &app.marks[0].kind else {
        panic!("callout");
    };
    assert!(sized[2] > rect[2] + 20.0, "the corner handle still changes the width, {rect:?} -> {sized:?}");
    assert!(sized[3] > rect[3] + 10.0, "the corner handle still changes the height, {rect:?} -> {sized:?}");
}

#[test]
fn a_growing_callout_keeps_its_tail() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Callout;
    drag(&ctx, &mut app, &mut clock, at(120.0, 80.0), at(280.0, 140.0));
    let gap = |app: &App| match &app.marks[0].kind {
        MarkKind::Callout { rect, tail, .. } => (rect[3], tail[1] - rect[1] - rect[3]),
        other => panic!("callout, got {other:?}"),
    };
    let (height, below) = gap(&app);
    assert!(below > 0.0);
    type_text(&ctx, &mut app, &mut clock, &"many words in a small balloon ".repeat(6));
    let (tall, still) = gap(&app);
    assert!(tall > height + 60.0, "the text makes the balloon taller, {height} -> {tall}");
    assert!((still - below).abs() < 0.5, "the tail stays below the body, {below} -> {still}");

    // Pulling the bottom edge past the tail keeps it too.
    app.finish_editing();
    let MarkKind::Callout { rect, .. } = app.marks[0].kind.clone() else { panic!("callout") };
    let x = rect[0] + rect[2] * 0.5;
    drag(&ctx, &mut app, &mut clock, at(x, rect[1] + rect[3]), at(x, rect[1] + rect[3] + 60.0));
    let (pulled, still) = gap(&app);
    assert!(pulled > tall + 40.0 && (still - below).abs() < 0.5, "{tall} -> {pulled}, tail {still}");
}

#[test]
fn a_click_selects_the_control_and_its_tool() {
    let (ctx, mut app, mut clock) = fresh();
    let kinds = [
        (MarkKind::Arrow { a: [60.0, 60.0], b: [200.0, 60.0], bend: None }, [130.0, 60.0], Tool::Arrow),
        (MarkKind::Shape { kind: ShapeKind::Rect, a: [60.0, 120.0], b: [200.0, 220.0], points: Vec::new() }, [130.0, 170.0], Tool::Shape),
        (MarkKind::Callout { rect: [300.0, 60.0, 160.0, 80.0], tail: [330.0, 170.0], text: "Hi".into() }, [380.0, 100.0], Tool::Callout),
        (MarkKind::Blur { rect: [300.0, 220.0, 120.0, 80.0], pixelate: true }, [360.0, 260.0], Tool::Pixelate),
        (MarkKind::Step { center: [560.0, 100.0], n: 1, radius: 20.0 }, [560.0, 100.0], Tool::Step),
    ];
    for (i, (kind, ..)) in kinds.iter().enumerate() {
        app.marks.push(crate::model::Mark::make(i as u64 + 1, kind.clone(), crate::model::Style::default()));
    }
    app.next_id = 20;
    let count = app.marks.len();
    for (i, (_, spot, tool)) in kinds.iter().enumerate() {
        app.tool = if *tool == Tool::Arrow { Tool::Shape } else { Tool::Arrow };
        app.selected.clear();
        click(&ctx, &mut app, &mut clock, at(spot[0], spot[1]));
        assert_eq!(app.selected, vec![i as u64 + 1], "{tool:?} is selected");
        assert_eq!(app.tool, *tool, "the toolbar follows the selected control");
        click(&ctx, &mut app, &mut clock, at(620.0, 480.0));
        if *tool != Tool::Step {
            assert!(app.selected.is_empty(), "{tool:?}: a click on nothing clears the selection");
            assert_eq!(app.marks.len(), count);
        }
    }
    assert_eq!(app.marks.len(), count + 1, "the step tool still places a step on an empty spot");

    // Move stays Move, so the next drag still moves whatever it starts on.
    app.tool = Tool::Move;
    click(&ctx, &mut app, &mut clock, at(130.0, 60.0));
    assert_eq!((app.selected.clone(), app.tool), (vec![1], Tool::Move));
    click(&ctx, &mut app, &mut clock, at(500.0, 400.0));
    assert!(app.selected.is_empty());

    // A number goes inside a hollow box. Its edge selects the box.
    app.tool = Tool::Step;
    click(&ctx, &mut app, &mut clock, at(130.0, 170.0));
    assert_eq!(app.marks.len(), count + 2, "a step can be placed inside a box");
    click(&ctx, &mut app, &mut clock, at(60.0, 200.0));
    assert_eq!((app.selected.clone(), app.tool), (vec![2], Tool::Shape));

    // The empty part of a dialog belongs to the dialog.
    click(&ctx, &mut app, &mut clock, Pos2::new(1089.0, 206.0));
    assert!(app.popup == crate::state::Popup::Color);
    let blank = app.popup_rect.unwrap().left_bottom() + Vec2::new(8.0, -8.0);
    click(&ctx, &mut app, &mut clock, blank);
    assert_eq!(app.selected, vec![2], "a click inside the colour dialog leaves the selection alone");
    app.popup = crate::state::Popup::None;
    app.settings_open = true;
    click(&ctx, &mut app, &mut clock, at(500.0, 400.0));
    assert_eq!(app.selected, vec![2], "a click on a dialog leaves the selection alone");
}

#[test]
fn a_new_control_copies_the_selected_one_of_its_kind() {
    let rect = [60.0, 60.0, 140.0, 90.0];
    let shape = |kind| MarkKind::Shape { kind, a: [60.0, 60.0], b: [200.0, 150.0], points: Vec::new() };
    let kinds = [
        MarkKind::Arrow { a: [60.0, 60.0], b: [200.0, 150.0], bend: None },
        shape(ShapeKind::RoundRect),
        shape(ShapeKind::Ellipse),
        MarkKind::Callout { rect, tail: [90.0, 180.0], text: "Hi".into() },
        MarkKind::Step { center: [130.0, 105.0], n: 1, radius: 30.0 },
        MarkKind::Stamp { kind: crate::model::StampKind::Heart, rect },
        MarkKind::Blur { rect, pixelate: false },
        MarkKind::Blur { rect, pixelate: true },
        MarkKind::Magnify { rect },
    ];
    for start in [Tool::Pen, Tool::Move] {
        for kind in &kinds {
            let (ctx, mut app, mut clock) = fresh();
            let mut style = crate::model::Style::default();
            style.rgba = [20, 40, 200, 255];
            style.text_rgba = style.rgba;
            style.fill = [255, 230, 90, 255];
            style.width = 7.0;
            style.opacity = 60.0;
            style.end_size = 6.0;
            style.corner = 0.8;
            style.font_size = 31.0;
            style.bold = true;
            style.balloon = 2;
            style.align = 2;
            style.blur = 15.0;
            style.block = 22.0;
            style.zoom = 3.0;
            let mark = crate::model::Mark::make(1, kind.clone(), style.clone());
            let tool = mark.tool_family();
            app.marks.push(mark);
            // A plain arrow on top of the pile. Selecting it must not disturb the other tools.
            app.marks.push(crate::model::Mark::make(2, MarkKind::Arrow { a: [500.0, 60.0], b: [640.0, 60.0], bend: None }, Default::default()));
            app.next_id = 3;
            app.tool = start;
            click(&ctx, &mut app, &mut clock, at(130.0, 105.0));
            assert_eq!(app.selected, vec![1], "{kind:?}");
            app.tool = tool;
            if matches!(tool, Tool::Step | Tool::Stamp) {
                click(&ctx, &mut app, &mut clock, at(400.0, 350.0));
            } else {
                drag(&ctx, &mut app, &mut clock, at(330.0, 300.0), at(470.0, 400.0));
            }
            let new = app.marks.last().unwrap();
            assert_eq!((app.marks.len(), new.tool_family()), (3, tool), "{kind:?}");
            match (kind, &new.kind) {
                (MarkKind::Shape { kind: a, .. }, MarkKind::Shape { kind: b, .. }) => assert_eq!(a, b),
                (MarkKind::Stamp { kind: a, .. }, MarkKind::Stamp { kind: b, .. }) => assert_eq!(a, b),
                _ => {}
            }
            let used = |s: &crate::model::Style| match tool {
                Tool::Arrow => format!("{:?}", (s.rgba, s.opacity, s.width, s.end_size)),
                Tool::Shape => format!("{:?}", (s.rgba, s.opacity, s.width, s.fill, s.corner)),
                Tool::Callout => format!("{:?}", (s.rgba, s.opacity, s.width, s.fill, s.font_size, s.bold, s.balloon, s.align)),
                Tool::Step => format!("{:?}", (s.rgba, s.opacity, s.font_size, s.bold)),
                Tool::Stamp => format!("{:?}", (s.rgba, s.opacity)),
                Tool::Blur => format!("{:?}", s.blur),
                Tool::Pixelate => format!("{:?}", s.block),
                _ => format!("{:?}", s.zoom),
            };
            assert_eq!(used(&new.style), used(&style), "{tool:?} selected with {start:?}");
        }
    }
}

#[test]
fn each_tool_keeps_what_the_others_do_not_use() {
    let (ctx, mut app, mut clock) = fresh();
    let mut thick = crate::model::Style::default();
    thick.width = 14.0;
    thick.end_size = 7.0;
    let mut solid = crate::model::Style::default();
    solid.fill = solid.rgba;
    solid.width = 3.0;
    let shape = MarkKind::Shape { kind: ShapeKind::Rect, a: [60.0, 200.0], b: [200.0, 280.0], points: Vec::new() };
    app.marks.push(crate::model::Mark::make(1, MarkKind::Arrow { a: [60.0, 60.0], b: [200.0, 60.0], bend: None }, thick));
    app.marks.push(crate::model::Mark::make(2, shape, solid));
    app.next_id = 3;
    app.tool = Tool::Move;
    click(&ctx, &mut app, &mut clock, at(130.0, 60.0));
    click(&ctx, &mut app, &mut clock, at(130.0, 240.0));
    app.tool = Tool::Arrow;
    drag(&ctx, &mut app, &mut clock, at(330.0, 60.0), at(470.0, 100.0));
    let arrow = &app.marks.last().unwrap().style;
    assert_eq!((arrow.width, arrow.end_size), (14.0, 7.0), "a thin shape does not thin the next arrow");
    // The solid shape stays solid in a colour chosen later, with nothing selected.
    app.selected.clear();
    app.set_ink([20, 40, 200, 255]);
    app.tool = Tool::Shape;
    drag(&ctx, &mut app, &mut clock, at(330.0, 200.0), at(470.0, 280.0));
    let shape = app.marks.last().unwrap().style.clone();
    assert_eq!((shape.width, shape.rgba, shape.fill), (3.0, [20, 40, 200, 255], [20, 40, 200, 255]));
    // Recolouring a solid shape, then changing something else, must not bring the old colour back.
    app.set_ink([10, 160, 60, 255]);
    app.restyle_selected();
    let style = &app.marks.last().unwrap().style;
    assert_eq!((style.rgba, style.fill), ([10, 160, 60, 255], [10, 160, 60, 255]));
    // The Width row, with nothing selected, is what the next shape gets.
    app.selected.clear();
    drag(&ctx, &mut app, &mut clock, Pos2::new(1000.0, 293.0), Pos2::new(1050.0, 293.0));
    drag(&ctx, &mut app, &mut clock, at(330.0, 320.0), at(470.0, 400.0));
    let width = app.marks.last().unwrap().style.width;
    assert!(width > 15.0, "the width chosen before drawing is used, got {width}");
    // A step enlarged by its handle sets the size of the next one.
    app.tool = Tool::Step;
    click(&ctx, &mut app, &mut clock, at(560.0, 200.0));
    let b = app.marks.last().unwrap().bounds();
    drag(&ctx, &mut app, &mut clock, at(b[0] + b[2], b[1] + b[3]), at(b[0] + b[2] + 30.0, b[1] + b[3] + 30.0));
    let large = app.marks.last().unwrap().bounds();
    assert!(large[2] > b[2] + 20.0, "the handle enlarges the step");
    click(&ctx, &mut app, &mut clock, at(560.0, 400.0));
    let next = app.marks.last().unwrap().bounds();
    assert!(next[1] > 300.0 && (next[2] - large[2]).abs() < 0.5, "{next:?} is as large as {large:?}");
}

#[test]
fn eraser_click_removes_the_control_under_the_pointer() {
    let (ctx, mut app, mut clock) = fresh();
    app.tool = Tool::Eraser;
    let shape = |id, a: [f32; 2], b: [f32; 2]| {
        crate::model::Mark::make(
            id,
            MarkKind::Shape {
                kind: ShapeKind::Rect,
                a,
                b,
                points: Vec::new(),
            },
            crate::model::Style::default(),
        )
    };
    app.marks.push(shape(1, [80.0, 60.0], [220.0, 180.0]));
    app.marks.push(shape(2, [400.0, 60.0], [520.0, 180.0]));
    app.selected = vec![1];
    click(&ctx, &mut app, &mut clock, at(150.0, 120.0));
    assert!(app.marks.iter().all(|m| m.id != 1), "a click erases the control under the pointer");
    assert!(app.marks.iter().any(|m| m.id == 2), "a click leaves the other control");
    drag(&ctx, &mut app, &mut clock, at(360.0, 120.0), at(560.0, 120.0));
    assert!(app.marks.is_empty(), "a swipe across a control erases it");
}

/// One pass of the real window (`logic` then `ui`), with what the system reports about it.
fn window_pass(ctx: &Context, app: &mut App, clock: &mut f64, corner: Option<Pos2>) -> egui::FullOutput {
    *clock += 0.05;
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(1165.0, 699.0))),
        time: Some(*clock),
        ..Default::default()
    };
    let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
    info.title = Some(format!("{} — {}", app.doc_name, crate::brand::NAME));
    info.outer_rect = corner.map(|p| egui::Rect::from_min_size(p, Vec2::new(1165.0, 699.0)));
    let mut frame = eframe::Frame::_new_kittest();
    let mut output = ctx.run_ui(input, |ui| {
        eframe::App::logic(app, ui.ctx(), &mut frame);
        eframe::App::ui(app, ui, &mut frame);
    });
    output.textures_delta.clear();
    output
}

fn root_commands(output: &egui::FullOutput) -> &[egui::ViewportCommand] {
    &output.viewport_output[&egui::ViewportId::ROOT].commands
}

#[test]
fn an_idle_editor_stops_repainting() {
    let (ctx, mut app, mut clock) = fresh();
    app.frames = 100;
    app.image_gen = 2;
    let mut delay = std::time::Duration::ZERO;
    for _ in 0..20 {
        let output = window_pass(&ctx, &mut app, &mut clock, Some(Pos2::new(200.0, 100.0)));
        delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    }
    assert!(delay >= std::time::Duration::from_millis(100), "an idle window must sleep, next frame in {delay:?}");
}

#[test]
fn a_tall_picture_does_not_flood_the_painter() {
    let (ctx, mut app, mut clock) = fresh();
    app.frames = 100;
    app.image = std::sync::Arc::new(image::RgbaImage::new(1618, 26993));
    app.note_image();
    app.fit_pending = true;
    let output = window_pass(&ctx, &mut app, &mut clock, None);
    let begun = std::time::Instant::now();
    let shapes = output.shapes.len();
    let _ = ctx.tessellate(output.shapes, 2.0);
    println!("shapes={shapes} tessellate={:?}", begun.elapsed());
    assert!(shapes < 5_000, "{shapes} shapes in one frame");
}

#[test]
fn a_second_capture_still_brings_the_editor_home() {
    let (ctx, mut app, mut clock) = fresh();
    app.frames = 100;
    app.persist = true;
    app.library.dir = std::env::temp_dir().join(format!("snapo-home-{}", std::process::id()));
    let home = Pos2::new(200.0, 100.0);
    let parked = Pos2::new(-12000.0, -12000.0);
    app.begin_capture();
    window_pass(&ctx, &mut app, &mut clock, Some(home));
    // The shortcut is pressed again while the editor waits off the screen.
    app.begin_capture();
    app.shoot_wait = 1_000;
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    app.arm_capture = false;
    let output = window_pass(&ctx, &mut app, &mut clock, Some(parked));
    let back = root_commands(&output).iter().any(|c| *c == egui::ViewportCommand::OuterPosition(home));
    assert!(back, "the editor stays off the screen: {:?}", root_commands(&output));
}

#[test]
fn a_capture_from_the_dock_brings_the_editor_home() {
    let (ctx, mut app, mut clock) = fresh();
    app.frames = 100;
    app.persist = true;
    app.library.dir = std::env::temp_dir().join(format!("snapo-dock-{}", std::process::id()));
    app.begin_capture();
    // A minimized window reports no position.
    let output = window_pass(&ctx, &mut app, &mut clock, None);
    assert!(root_commands(&output).contains(&egui::ViewportCommand::Minimized(false)), "the window leaves the Dock");
    app.arm_capture = false;
    let output = window_pass(&ctx, &mut app, &mut clock, Some(Pos2::new(-12000.0, -12000.0)));
    let back = root_commands(&output).iter().any(|c| matches!(c, egui::ViewportCommand::OuterPosition(p) if p.x >= 0.0 && p.y >= 0.0));
    assert!(back, "the editor stays off the screen: {:?}", root_commands(&output));
}

#[test]
fn escape_cancel_does_not_raise_a_background_editor() {
    let (ctx, mut app, mut clock) = fresh();
    app.frames = 100;
    app.persist = true;
    app.library.dir = std::env::temp_dir().join(format!("snapo-esc-{}", std::process::id()));
    let home = Pos2::new(200.0, 100.0);
    let parked = Pos2::new(-12000.0, -12000.0);
    app.begin_capture();
    window_pass(&ctx, &mut app, &mut clock, Some(home));
    app.shoot_wait = 1_000;
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    // The shot started while another app was in front.
    app.editor_was_front = false;
    app.overlay.open = true;
    key_press(&ctx, &mut app, &mut clock, Key::Escape, false, false);
    assert!(!app.overlay.open, "esc leaves the screenshot");
    let output = window_pass(&ctx, &mut app, &mut clock, Some(parked));
    let commands = root_commands(&output);
    let back = commands.iter().any(|c| *c == egui::ViewportCommand::OuterPosition(home));
    assert!(back, "the editor returns to its place: {commands:?}");
    assert!(
        !commands.contains(&egui::ViewportCommand::Focus),
        "esc must not bring a background editor to the front: {commands:?}"
    );
    let later_output = window_pass(&ctx, &mut app, &mut clock, Some(home));
    let later = root_commands(&later_output);
    assert!(
        !later.contains(&egui::ViewportCommand::Focus),
        "closing the overlay must not raise a background editor: {later:?}"
    );
}

fn one_display_shot() -> crate::capture::screen::DisplayGrab {
    crate::capture::screen::DisplayGrab {
        index: 1,
        origin: [0.0, 0.0],
        size_pts: [200.0, 100.0],
        image: std::sync::Arc::new(image::RgbaImage::from_pixel(40, 20, Rgba([20, 40, 60, 255]))),
    }
}

#[test]
fn escape_keeps_a_front_editor_in_front_after_the_overlay_closes() {
    let (ctx, mut app, mut clock) = fresh();
    app.frames = 100;
    app.persist = true;
    app.library.dir = std::env::temp_dir().join(format!("snapo-esc-front-{}", std::process::id()));
    let home = Pos2::new(200.0, 100.0);
    let parked = Pos2::new(-12000.0, -12000.0);
    app.begin_capture();
    window_pass(&ctx, &mut app, &mut clock, Some(home));
    app.shoot_wait = 1_000;
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    app.editor_was_front = true;
    app.receive_shot(vec![one_display_shot()]);
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    key_press(&ctx, &mut app, &mut clock, Key::Escape, false, false);
    assert!(!app.overlay.open, "esc leaves the screenshot");
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    // Closing the capture layers can drop Snapo behind the next window. The
    // following frame has to raise the editor again when it started in front.
    let output = window_pass(&ctx, &mut app, &mut clock, Some(home));
    let commands = root_commands(&output);
    assert!(
        commands.contains(&egui::ViewportCommand::Focus),
        "esc must keep a front editor in front after the overlay closes: {commands:?}"
    );
}

#[test]
fn finishing_a_capture_keeps_the_editor_in_front_after_the_overlay_closes() {
    let (ctx, mut app, mut clock) = fresh();
    app.frames = 100;
    app.persist = true;
    app.library.dir = std::env::temp_dir().join(format!("snapo-done-front-{}", std::process::id()));
    let home = Pos2::new(200.0, 100.0);
    let parked = Pos2::new(-12000.0, -12000.0);
    app.begin_capture();
    window_pass(&ctx, &mut app, &mut clock, Some(home));
    app.shoot_wait = 1_000;
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    app.editor_was_front = true;
    app.receive_shot(vec![one_display_shot()]);
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    app.overlay.selection = Some([4.0, 4.0, 20.0, 10.0]);
    app.accept_overlay_selection();
    assert!(!app.overlay.open, "the selection finishes the screenshot");
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    let output = window_pass(&ctx, &mut app, &mut clock, Some(home));
    let commands = root_commands(&output);
    assert!(
        commands.contains(&egui::ViewportCommand::Focus),
        "a finished capture must keep the editor in front after the overlay closes: {commands:?}"
    );
}

#[test]
fn finishing_a_capture_raises_a_background_editor() {
    let (ctx, mut app, mut clock) = fresh();
    app.frames = 100;
    app.persist = true;
    app.library.dir = std::env::temp_dir().join(format!("snapo-done-back-{}", std::process::id()));
    let home = Pos2::new(200.0, 100.0);
    let parked = Pos2::new(-12000.0, -12000.0);
    app.begin_capture();
    window_pass(&ctx, &mut app, &mut clock, Some(home));
    app.shoot_wait = 1_000;
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    // The shot started while another app was in front.
    app.editor_was_front = false;
    app.receive_shot(vec![one_display_shot()]);
    window_pass(&ctx, &mut app, &mut clock, Some(parked));
    app.overlay.selection = Some([4.0, 4.0, 20.0, 10.0]);
    app.accept_overlay_selection();
    assert!(!app.overlay.open, "the selection finishes the screenshot");
    let output = window_pass(&ctx, &mut app, &mut clock, Some(parked));
    let commands = root_commands(&output);
    let back = commands.iter().any(|c| *c == egui::ViewportCommand::OuterPosition(home));
    assert!(back, "the editor returns to its place: {commands:?}");
    assert!(
        commands.contains(&egui::ViewportCommand::Focus),
        "a finished capture must bring a background editor to the front: {commands:?}"
    );
    let later_output = window_pass(&ctx, &mut app, &mut clock, Some(home));
    let later = root_commands(&later_output);
    assert!(
        later.contains(&egui::ViewportCommand::Focus),
        "the overlay close must not leave a finished capture behind: {later:?}"
    );
}

#[test]
fn a_background_shortcut_does_not_focus_the_editor() {
    let (ctx, mut app, _) = fresh();
    app.persist = true;
    crate::ui::set_test_front_pid(Some(1));
    let output = ctx.run_logic(
        &egui::RawInput {
            time: Some(1.0),
            predicted_dt: 0.05,
            ..Default::default()
        },
        |ctx| crate::menu_bar::start_shot_from_shortcut(&mut app, ctx),
    );
    crate::ui::set_test_front_pid(None);
    let commands = output
        .viewport_commands
        .get(&egui::ViewportId::ROOT)
        .cloned()
        .unwrap_or_default();
    let armed = app.arm_capture;
    let was_front = app.editor_was_front;
    app.arm_capture = false;
    app.shoot_rx = None;
    assert!(armed, "the shortcut still starts the shot");
    assert!(!was_front, "another app was in front");
    assert!(
        !commands.contains(&egui::ViewportCommand::Focus),
        "a background shortcut must not take focus from the front window: {commands:?}"
    );
}

#[test]
fn a_front_shortcut_still_focuses_the_editor() {
    let (ctx, mut app, _) = fresh();
    app.persist = true;
    crate::ui::set_test_front_pid(Some(std::process::id() as i32));
    let output = ctx.run_logic(
        &egui::RawInput {
            time: Some(1.0),
            predicted_dt: 0.05,
            ..Default::default()
        },
        |ctx| crate::menu_bar::start_shot_from_shortcut(&mut app, ctx),
    );
    crate::ui::set_test_front_pid(None);
    let commands = output
        .viewport_commands
        .get(&egui::ViewportId::ROOT)
        .cloned()
        .unwrap_or_default();
    app.arm_capture = false;
    app.shoot_rx = None;
    assert!(
        commands.contains(&egui::ViewportCommand::Focus),
        "a shortcut while Snapo is in front still focuses the editor: {commands:?}"
    );
}

#[test]
fn a_file_dialog_does_not_block_the_window() {
    let (ctx, mut app, mut clock) = fresh();
    app.frames = 100;
    let path = std::env::temp_dir().join(format!("snapo-export-{}.png", std::process::id()));
    let (answer, wait) = std::sync::mpsc::channel();
    let flat = app.flat();
    app.open_picker(crate::state::PickFor::Export(flat, false), move || wait.recv().ok());
    window_pass(&ctx, &mut app, &mut clock, None);
    assert!(app.picker.is_some(), "the window keeps drawing while the dialog is open");
    answer.send(path.clone()).unwrap();
    for _ in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        window_pass(&ctx, &mut app, &mut clock, None);
        if app.picker.is_none() {
            break;
        }
    }
    assert!(path.is_file(), "the answer still exports the picture");
    let _ = std::fs::remove_file(&path);
}

fn asking_to_move_records(app: &mut App) {
    app.settings_open = true;
    app.settings_latch = true;
    app.settings_tab = SettingsTab::Appearance;
    app.save_move = Some(crate::state::SaveMove {
        from: std::path::PathBuf::from("/tmp/snapo-from"),
        to: std::path::PathBuf::from("/tmp/snapo-to"),
        count: 3,
        done: 0,
        total: 3,
        shown: 0.0,
        moving: false,
        outcome: None,
        rx: None,
    });
}

fn painted_text(shapes: &[egui::epaint::ClippedShape]) -> Vec<(usize, String, egui::Rect)> {
    fn walk(shape: &egui::Shape, index: usize, out: &mut Vec<(usize, String, egui::Rect)>) {
        match shape {
            egui::Shape::Vec(list) => {
                for child in list {
                    walk(child, index, out);
                }
            }
            egui::Shape::Text(text) => {
                out.push((index, text.galley.text().to_string(), shape.visual_bounding_rect()));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for (index, clipped) in shapes.iter().enumerate() {
        walk(&clipped.shape, index, &mut out);
    }
    out
}

#[test]
fn the_save_move_prompt_paints_above_the_settings_body() {
    let (ctx, mut app, mut clock) = fresh();
    asking_to_move_records(&mut app);
    let mut shapes = Vec::new();
    for _ in 0..8 {
        shapes = painted_shapes(&ctx, &mut app, &mut clock);
    }
    let texts = painted_text(&shapes);
    let title = crate::i18n::t(crate::i18n::Key::MoveRecordsTitle);
    let Some((title_at, _, title_rect)) = texts.iter().find(|(_, text, _)| text == title) else {
        panic!("the move prompt title is missing");
    };
    let card = title_rect.expand2(Vec2::new(220.0, 90.0));
    let covered: Vec<_> = texts
        .iter()
        .filter(|(index, text, rect)| {
            *index > *title_at
                && card.intersects(*rect)
                && text != title
                && text != crate::i18n::t(crate::i18n::Key::MoveRecordsYes)
                && text != crate::i18n::t(crate::i18n::Key::MoveRecordsNo)
                && !text.contains("records")
                && !text.contains("记录")
        })
        .map(|(_, text, _)| text.clone())
        .collect();
    assert!(
        covered.is_empty(),
        "settings controls painted over the move prompt: {covered:?}"
    );
}

#[test]
fn clicking_keep_records_closes_the_save_move_prompt() {
    let (ctx, mut app, mut clock) = fresh();
    asking_to_move_records(&mut app);
    let dir = std::env::temp_dir().join(format!("snapo-keep-{}", std::process::id()));
    app.save_move.as_mut().unwrap().to = dir.clone();
    let mut shapes = Vec::new();
    for _ in 0..8 {
        shapes = painted_shapes(&ctx, &mut app, &mut clock);
    }
    let no = crate::i18n::t(crate::i18n::Key::MoveRecordsNo);
    let texts = painted_text(&shapes);
    let Some((_, _, rect)) = texts.iter().find(|(_, text, _)| text == no) else {
        panic!("the keep button is missing");
    };
    click(&ctx, &mut app, &mut clock, rect.center());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(app.save_move.is_none(), "Don't move closes the prompt");
    assert!(app.settings_open, "the click stays on the settings panel");
}

#[test]
fn a_selected_region_copies_and_pastes_as_an_image_control() {
    let (ctx, mut app, mut clock) = fresh();
    {
        let img = std::sync::Arc::make_mut(&mut app.image);
        for y in 40..90 {
            for x in 50..130 {
                img.put_pixel(x, y, Rgba([220, 30, 40, 255]));
            }
        }
    }
    app.note_image();
    click(&ctx, &mut app, &mut clock, Pos2::new(429.0, 54.0));
    drag(&ctx, &mut app, &mut clock, at(50.0, 40.0), at(130.0, 90.0));
    let region = app.region_sel.expect("the drag keeps the selected region");
    assert!((region[2] - 80.0).abs() < 3.0 && (region[3] - 50.0).abs() < 3.0, "region {region:?}");
    key_press(&ctx, &mut app, &mut clock, Key::C, true, false);
    let copied = app.clip_image.as_ref().expect("the region is copied");
    assert_eq!(copied.get_pixel(2, 2).0, [220, 30, 40, 255]);
    assert!((copied.width() as f32 - region[2]).abs() < 2.0 && (copied.height() as f32 - region[3]).abs() < 2.0);
    key_press(&ctx, &mut app, &mut clock, Key::V, true, false);
    assert_eq!(app.marks.len(), 1);
    let MarkKind::Image { rect, .. } = app.marks[0].kind.clone() else {
        panic!("paste places an image control");
    };
    assert!((rect[0] - (region[0] + 20.0)).abs() < 1.0);
    let before = app.marks[0].edit_rect();
    let mid = [before[0] + before[2] * 0.5, before[1] + before[3] * 0.5];
    drag(&ctx, &mut app, &mut clock, at(mid[0], mid[1]), at(mid[0] + 40.0, mid[1] + 25.0));
    let moved = app.marks[0].edit_rect();
    assert!((moved[0] - before[0] - 40.0).abs() < 3.0, "drag moves the image, {before:?} -> {moved:?}");
    let handle = [moved[0] + moved[2], moved[1] + moved[3]];
    drag(&ctx, &mut app, &mut clock, at(handle[0], handle[1]), at(handle[0] + 30.0, handle[1] + 20.0));
    let sized = app.marks[0].edit_rect();
    assert!(sized[2] > moved[2] + 20.0 && sized[3] > moved[3] + 10.0, "handle resizes the image, {moved:?} -> {sized:?}");
    let flat = app.flat();
    let sample = flat.get_pixel((sized[0] + 4.0) as u32, (sized[1] + 4.0) as u32).0;
    assert_eq!(sample, [220, 30, 40, 255], "the pasted pixels stay in the export");
}

#[test]
fn move_tool_drags_the_selected_region() {
    let (ctx, mut app, mut clock) = fresh();
    {
        let img = std::sync::Arc::make_mut(&mut app.image);
        for y in 40..90 {
            for x in 50..130 {
                img.put_pixel(x, y, Rgba([220, 30, 40, 255]));
            }
        }
    }
    app.note_image();
    click(&ctx, &mut app, &mut clock, Pos2::new(429.0, 54.0));
    drag(&ctx, &mut app, &mut clock, at(50.0, 40.0), at(130.0, 90.0));
    let region = app.region_sel.expect("the drag keeps the selected region");
    app.tool = Tool::Move;
    drag(&ctx, &mut app, &mut clock, at(region[0] + 20.0, region[1] + 16.0), at(region[0] + 90.0, region[1] + 70.0));
    let moved = app.region_sel.expect("the region follows the drag");
    assert!((moved[0] - region[0] - 70.0).abs() < 3.0 && (moved[1] - region[1] - 54.0).abs() < 3.0, "region {region:?} -> {moved:?}");
    assert!(matches!(app.marks[0].kind, MarkKind::Image { .. }), "the lifted region becomes an image control");
    let flat = app.flat();
    let hole = flat.get_pixel((region[0] + 4.0) as u32, (region[1] + 4.0) as u32).0;
    assert_eq!(hole[3], 0, "the old place is cut out, got {hole:?}");
    let landed = flat.get_pixel((moved[0] + 4.0) as u32, (moved[1] + 4.0) as u32).0;
    assert_eq!(landed, [220, 30, 40, 255], "the region pixels land at the new place");

    drag(&ctx, &mut app, &mut clock, at(moved[0] + 20.0, moved[1] + 16.0), at(moved[0] + 60.0, moved[1] + 16.0));
    let again = app.region_sel.expect("the region stays selected");
    assert!((again[0] - moved[0] - 40.0).abs() < 3.0, "a second drag moves it on, {moved:?} -> {again:?}");
    assert_eq!(app.marks.len(), 1, "a second drag reuses the lifted region");
    key_press(&ctx, &mut app, &mut clock, Key::Z, true, false);
    assert_eq!(app.region_sel, Some(moved), "undo puts the region back where it was");
    key_press(&ctx, &mut app, &mut clock, Key::Z, true, false);
    assert_eq!(app.region_sel, Some(region), "undo returns the region to where it was drawn");
    assert!(app.marks.is_empty());
    key_press(&ctx, &mut app, &mut clock, Key::Z, true, true);
    assert_eq!(app.region_sel, Some(moved), "redo moves the region forward again");
}

#[test]
fn the_selected_region_is_outlined_with_moving_dashes() {
    let (ctx, mut app, mut clock) = fresh();
    app.note_image();
    app.region_sel = Some([100.0, 100.0, 200.0, 120.0]);
    let top = at(100.0, 100.0).y;
    let dashes = |shapes: Vec<egui::epaint::ClippedShape>| -> Vec<f32> {
        shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::LineSegment { points, stroke }
                    if stroke.color == egui::Color32::from_rgb(20, 20, 20) && (points[0].y - top).abs() < 0.5 && (points[1].y - top).abs() < 0.5 =>
                {
                    Some(points[0].x)
                }
                _ => None,
            })
            .collect()
    };
    let first = dashes(painted_shapes(&ctx, &mut app, &mut clock));
    let second = dashes(painted_shapes(&ctx, &mut app, &mut clock));
    assert!(first.len() > 5, "the outline is dashed, got {first:?}");
    assert_ne!(first, second, "the dashes move over time");
}

#[test]
fn eraser_uses_a_hidden_system_cursor_over_the_canvas() {
    let (ctx, mut app, mut clock) = fresh();
    crate::ui::icons::install(&ctx);
    app.tool = Tool::Eraser;
    let icon = hover_cursor(&ctx, &mut app, &mut clock, at(200.0, 180.0));
    assert_eq!(icon, egui::CursorIcon::None, "the eraser draws its own pointer over the canvas");
}

/// 图库里放一张 100×100 的白图并打开，再画一个矩形。
fn shot_with_a_box(tag: &str) -> (App, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("snapo-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::for_test();
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    put_shot(&mut app, "shot", 10, [255, 255, 255, 255], (100, 100));
    assert!(app.load_id("shot"));
    let kind = MarkKind::Shape { kind: ShapeKind::Rect, a: [60.0, 60.0], b: [80.0, 80.0], points: Vec::new() };
    app.marks.push(crate::model::Mark::make(1, kind, crate::model::Style::default()));
    app.bump();
    (app, dir)
}

#[test]
fn saving_keeps_marks_out_of_the_stored_picture() {
    let (mut app, dir) = shot_with_a_box("save-clean");
    app.perform("save");
    assert!(app.load_id("shot"));
    assert_eq!(app.marks.len(), 1);
    assert_eq!(app.image.get_pixel(60, 70).0, [255, 255, 255, 255], "the mark is baked into the picture");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_next_capture_keeps_marks_out_of_the_previous_picture() {
    let (mut app, dir) = shot_with_a_box("next-clean");
    let next = image::RgbaImage::from_pixel(50, 50, Rgba([200, 9, 9, 255]));
    app.overlay.result = Some(crate::state::OverlayDone::Image(next));
    app.finish_overlay_result();
    assert!(app.load_id("shot"));
    assert_eq!(app.marks.len(), 1);
    assert_eq!(app.image.get_pixel(60, 70).0, [255, 255, 255, 255], "the mark is baked into the picture");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_crop_and_its_undo_are_both_stored() {
    let (mut app, dir) = shot_with_a_box("crop-stored");
    put_shot(&mut app, "newer", 20, [1, 2, 3, 255], (4, 4));
    app.flush_marks();
    app.tool = Tool::Crop;
    app.crop_rect = Some([50.0, 50.0, 40.0, 40.0]);
    crate::ui::commit_crop(&mut app);
    app.flush_marks();
    let mut again = App::for_test();
    again.persist = true;
    again.library = crate::library::Library::in_dir(dir.clone());
    assert!(again.load_id("shot"));
    assert_eq!(again.image.dimensions(), (40, 40), "the crop reaches the file");
    assert_eq!(again.marks[0].edit_rect(), [10.0, 10.0, 20.0, 20.0]);
    let item = again.library.items.iter().find(|it| it.id == "shot").unwrap();
    assert_eq!((item.width, item.height), (40, 40));
    assert_eq!(again.library.items[0].id, "newer", "an autosave does not reorder the tray");

    app.undo();
    app.flush_marks();
    assert!(again.load_id("shot"));
    assert_eq!(again.image.dimensions(), (100, 100), "undo reaches the file too");
    assert_eq!(again.marks[0].edit_rect(), [60.0, 60.0, 20.0, 20.0]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tray_thumbnail_shows_the_marks() {
    let (mut app, dir) = shot_with_a_box("thumb-marks");
    let ctx = Context::default();
    assert!(app.thumb(&ctx, "shot").is_some());
    app.flush_marks();
    let tex = app.thumb(&ctx, "shot").unwrap();
    let mut delta = ctx.tex_manager().write().take_delta();
    let egui::ImageData::Color(shown) = &delta.set[&tex.id()].last().unwrap().image;
    let marked = shown.pixels.iter().any(|p| *p != egui::Color32::WHITE);
    // epaint panics when unapplied deltas are dropped.
    delta.clear();
    assert!(marked, "the thumbnail lost the mark");
    let _ = std::fs::remove_dir_all(&dir);
}

fn put_mark(app: &mut App, kind: MarkKind) -> u64 {
    let id = app.alloc_id();
    app.marks.push(crate::model::Mark::make(id, kind, crate::model::Style::default()));
    id
}

#[test]
fn one_eraser_stroke_is_one_undo_step() {
    let (ctx, mut app, mut clock) = fresh();
    let bar = |x: f32| MarkKind::Shape { kind: ShapeKind::Rect, a: [x, 80.0], b: [x + 30.0, 200.0], points: Vec::new() };
    put_mark(&mut app, bar(120.0));
    let locked = put_mark(&mut app, bar(180.0));
    app.marks[1].locked = true;
    put_mark(&mut app, bar(240.0));
    app.tool = Tool::Eraser;
    click(&ctx, &mut app, &mut clock, at(400.0, 400.0));
    assert!(!app.history.can_undo(), "a miss leaves no undo step");
    drag(&ctx, &mut app, &mut clock, at(100.0, 140.0), at(300.0, 140.0));
    assert_eq!(app.marks.iter().map(|m| m.id).collect::<Vec<_>>(), [locked], "a locked mark stays");
    app.undo();
    assert_eq!(app.marks.len(), 3, "one undo brings the whole stroke back");
    assert!(!app.history.can_undo());
}

#[test]
fn aligning_and_distributing_move_marks_without_reshaping_them() {
    let mut app = App::for_test();
    put_mark(&mut app, MarkKind::Arrow { a: [100.0, 100.0], b: [20.0, 40.0], bend: Some([60.0, 90.0]) });
    put_mark(&mut app, MarkKind::Pen { pts: vec![[50.0, 10.0], [90.0, 30.0]] });
    put_mark(&mut app, MarkKind::Stamp { kind: crate::model::StampKind::Check, rect: [300.0, 200.0, 40.0, 40.0] });
    app.selected = app.marks.iter().map(|m| m.id).collect();
    app.align_selected(Edge::Left);
    assert_eq!(app.marks[0].kind, MarkKind::Arrow { a: [100.0, 100.0], b: [20.0, 40.0], bend: Some([60.0, 90.0]) });
    assert_eq!(app.marks[1].kind, MarkKind::Pen { pts: vec![[20.0, 10.0], [60.0, 30.0]] });
    assert_eq!(app.marks[2].edit_rect()[0], 20.0);
    app.distribute_selected(false);
    // Tops 10, 40 and 200 with heights 20, 60 and 40 leave gaps of 55.
    assert_eq!(app.marks[0].kind, MarkKind::Arrow { a: [100.0, 145.0], b: [20.0, 85.0], bend: Some([60.0, 135.0]) });
}

#[test]
fn flipping_mirrors_every_point_of_a_mark() {
    let mut app = App::for_test();
    app.image = std::sync::Arc::new(image::RgbaImage::new(200, 100));
    put_mark(&mut app, MarkKind::Arrow { a: [10.0, 10.0], b: [50.0, 40.0], bend: Some([20.0, 30.0]) });
    put_mark(&mut app, MarkKind::Pen { pts: vec![[10.0, 10.0], [20.0, 25.0]] });
    put_mark(&mut app, MarkKind::Callout { rect: [20.0, 20.0, 60.0, 30.0], tail: [30.0, 80.0], text: String::new() });
    let before = app.marks.clone();
    app.flip(true);
    assert_eq!(app.marks[0].kind, MarkKind::Arrow { a: [190.0, 10.0], b: [150.0, 40.0], bend: Some([180.0, 30.0]) });
    assert_eq!(app.marks[1].kind, MarkKind::Pen { pts: vec![[190.0, 10.0], [180.0, 25.0]] });
    assert_eq!(app.marks[2].kind, MarkKind::Callout { rect: [120.0, 20.0, 60.0, 30.0], tail: [170.0, 80.0], text: String::new() });
    app.flip(true);
    app.flip(false);
    assert_eq!(app.marks[0].kind, MarkKind::Arrow { a: [10.0, 90.0], b: [50.0, 60.0], bend: Some([20.0, 70.0]) });
    app.flip(false);
    assert!(app.marks.iter().zip(&before).all(|(m, b)| m.kind == b.kind), "flipping twice changes nothing");
}

#[test]
fn the_undo_shortcut_restores_a_deleted_picture() {
    let (mut app, dir) = shot_with_a_box("undo-key");
    let ctx = Context::default();
    let mut clock = 0.0;
    put_shot(&mut app, "other", 20, [1, 2, 3, 255], (4, 4));
    app.delete_item("other");
    assert!(!app.history.can_undo());
    key_press(&ctx, &mut app, &mut clock, Key::Z, true, false);
    assert!(app.library.items.iter().any(|it| it.id == "other"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_deletion_expires_even_when_another_message_replaces_it() {
    let (mut app, dir) = shot_with_a_box("trash-expiry");
    let ctx = Context::default();
    let mut clock = 0.0;
    put_shot(&mut app, "other", 20, [1, 2, 3, 255], (4, 4));
    app.delete_item("other");
    app.toast("Something else.");
    for _ in 0..80 {
        frame_once(&ctx, &mut app, &mut clock);
    }
    assert!(app.message.is_empty());
    app.push_undo();
    app.marks.clear();
    app.undo();
    assert_eq!(app.marks.len(), 1, "undo takes back the edit, not the old deletion");
    assert!(app.library.items.iter().all(|it| it.id != "other"));
    assert_eq!(std::fs::read_dir(dir.join("trash")).unwrap().count(), 0, "the files are gone for good");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_second_deletion_leaves_nothing_behind_in_the_trash() {
    let (mut app, dir) = shot_with_a_box("trash-two");
    put_shot(&mut app, "a", 20, [1, 2, 3, 255], (4, 4));
    put_shot(&mut app, "b", 30, [1, 2, 3, 255], (4, 4));
    app.delete_item("a");
    app.delete_item("b");
    app.undo();
    assert!(app.library.items.iter().any(|it| it.id == "b"));
    assert_eq!(std::fs::read_dir(dir.join("trash")).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_document_takes_nothing_from_the_last_one() {
    let mut app = App::for_test();
    app.image = std::sync::Arc::new(image::RgbaImage::new(33, 33));
    app.push_undo();
    app.region_sel = Some([1.0, 1.0, 20.0, 20.0]);
    app.movie = Some("clip.mp4".into());
    app.player.time = 1.5;
    app.new_document();
    assert!(app.movie.is_none() && app.region_sel.is_none());
    app.undo();
    assert_eq!(app.image.dimensions(), (750, 600), "undo stays inside the new document");
    app.switch_doc(0);
    assert_eq!(app.movie.as_deref(), Some(std::path::Path::new("clip.mp4")), "the video tab is still a video");
    assert_eq!(app.player.time, 1.5);
}

#[test]
fn opening_a_picture_drops_the_old_selection() {
    let (mut app, dir) = shot_with_a_box("region-open");
    app.region_sel = Some([1.0, 1.0, 20.0, 20.0]);
    assert!(app.load_id("shot"));
    assert!(app.region_sel.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Positions of the wanted shapes in the frame, back to front.
fn paint_order(shapes: &[egui::epaint::ClippedShape], wanted: impl Fn(&egui::Shape) -> bool) -> Vec<usize> {
    shapes.iter().enumerate().filter(|(_, s)| wanted(&s.shape)).map(|(i, _)| i).collect()
}

#[test]
fn an_effect_is_painted_between_the_marks_around_it() {
    let (ctx, mut app, mut clock) = fresh();
    sharp(&mut app);
    let line = |y: f32| MarkKind::Shape { kind: ShapeKind::Line, a: [100.0, y], b: [300.0, y], points: Vec::new() };
    put_mark(&mut app, line(150.0));
    app.marks[0].style.rgba = [1, 200, 3, 255];
    let blur = put_mark(&mut app, MarkKind::Blur { rect: [80.0, 100.0, 260.0, 100.0], pixelate: true });
    put_mark(&mut app, line(170.0));
    app.marks[2].style.rgba = [1, 3, 200, 255];
    let shapes = painted_shapes(&ctx, &mut app, &mut clock);
    let ink = |r, g, b| {
        paint_order(&shapes, |s| matches!(s, egui::Shape::LineSegment { stroke, .. } if stroke.color == egui::Color32::from_rgb(r, g, b)))
    };
    let patch = paint_order(&shapes, |s| s.texture_id() == app.mark_tex[&blur].tex.id());
    assert_eq!((ink(1, 200, 3).len(), patch.len(), ink(1, 3, 200).len()), (1, 1, 1));
    assert!(ink(1, 200, 3)[0] < patch[0], "the blur covers the line drawn before it, as in the export");
    assert!(patch[0] < ink(1, 3, 200)[0], "a line drawn later stays on top");
}

#[test]
fn unchanged_marks_upload_nothing() {
    let (ctx, mut app, mut clock) = fresh();
    sharp(&mut app);
    put_mark(&mut app, MarkKind::Text { rect: [40.0, 40.0, 200.0, 40.0], text: "Hello".into() });
    put_mark(&mut app, MarkKind::Callout { rect: [40.0, 120.0, 200.0, 60.0], tail: [60.0, 220.0], text: "Hi".into() });
    put_mark(&mut app, MarkKind::Step { center: [400.0, 100.0], n: 1, radius: 20.0 });
    put_mark(&mut app, MarkKind::Blur { rect: [30.0, 30.0, 120.0, 60.0], pixelate: false });
    let mut uploads = |app: &mut App| {
        clock += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(1165.0, 699.0))),
            time: Some(clock),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| crate::ui::show(app, ui));
        let n = output.textures_delta.set.len();
        output.textures_delta.clear();
        n
    };
    for _ in 0..10 {
        uploads(&mut app);
    }
    assert_eq!(uploads(&mut app), 0, "a still picture is not rasterised again");
    if let MarkKind::Text { text, .. } = &mut app.marks[0].kind {
        text.push('!');
    }
    assert_eq!(uploads(&mut app), 2, "the words and the blur over them are redrawn, nothing else");
}

#[test]
fn a_flipped_picture_mark_shows_its_new_pixels() {
    let (ctx, mut app, mut clock) = fresh();
    sharp(&mut app);
    let picture = |left: [u8; 4], right: [u8; 4]| {
        crate::render::png_bytes(&image::RgbaImage::from_fn(2, 1, |x, _| Rgba(if x == 0 { left } else { right })))
    };
    let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
    let (before, after) = (picture(red, blue), picture(blue, red));
    assert_eq!(before.len(), after.len(), "the two files only differ inside");
    put_mark(&mut app, MarkKind::Image { rect: [40.0, 40.0, 80.0, 40.0], png: before.into() });
    let center = at(80.0, 60.0);
    let mut texture = |app: &mut App| {
        let shapes = painted_shapes(&ctx, app, &mut clock);
        shapes
            .iter()
            .find(|s| s.shape.texture_id() != egui::TextureId::default() && (s.shape.visual_bounding_rect().center() - center).length() < 1.0)
            .map(|s| s.shape.texture_id())
            .expect("the picture mark is painted")
    };
    let first = texture(&mut app);
    assert_eq!(texture(&mut app), first, "it is decoded once");
    app.marks[0].kind = MarkKind::Image { rect: [40.0, 40.0, 80.0, 40.0], png: after.into() };
    assert_ne!(texture(&mut app), first);
}

#[test]
fn a_recording_follows_the_display_it_was_selected_on() {
    let mut app = App::for_test();
    app.capture_mode = CaptureMode::Video;
    app.begin_capture();
    let screen = |index: u32, x: f32| crate::capture::screen::DisplayGrab {
        index,
        origin: [x, 50.0 * (index - 1) as f32],
        size_pts: [200.0, 100.0],
        image: std::sync::Arc::new(image::RgbaImage::new(400, 200)),
    };
    app.receive_shot(vec![screen(1, 0.0), screen(2, 200.0)]);
    app.overlay.mode = CaptureMode::Video;
    app.overlay.active = 1;
    app.overlay.selection = Some([40.0, 20.0, 120.0, 60.0]);
    app.accept_overlay_selection();
    assert_eq!(app.video_job.as_ref().unwrap().points, [220.0, 60.0, 60.0, 30.0]);
}

#[test]
fn a_recording_keeps_its_place_on_a_display_scaled_by_half_steps() {
    let mut app = App::for_test();
    app.capture_mode = CaptureMode::Video;
    app.begin_capture();
    // Windows at 150 %: 300 real pixels are 200 points.
    app.receive_shot(vec![crate::capture::screen::DisplayGrab {
        index: 1,
        origin: [0.0, 0.0],
        size_pts: [200.0, 100.0],
        image: std::sync::Arc::new(image::RgbaImage::new(300, 150)),
    }]);
    app.overlay.mode = CaptureMode::Video;
    app.overlay.selection = Some([60.0, 30.0, 150.0, 75.0]);
    app.accept_overlay_selection();
    assert_eq!(app.video_job.as_ref().unwrap().points, [40.0, 20.0, 100.0, 50.0]);
}

#[test]
fn a_damaged_newest_picture_does_not_hide_the_others() {
    let (mut app, dir) = shot_with_a_box("latest-bad");
    put_shot(&mut app, "newest", 20, [1, 2, 3, 255], (40, 40));
    let path = app.library.image_path("newest");
    let bytes = std::fs::read(&path).unwrap();
    // The header still reads fine. Only the pixels are cut off.
    std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
    app.library = crate::library::Library::in_dir(dir.clone());
    assert!(app.open_latest_capture());
    assert_eq!(app.current_id, "shot");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn blur_on_a_pasted_region_stays_inside_the_blur() {
    let (ctx, mut app, mut clock) = fresh();
    sharp(&mut app);
    let png: std::sync::Arc<[u8]> = crate::render::png_bytes(&crate::tools::crop(&app.image, [40.0, 40.0, 160.0, 120.0])).into();
    let picture = [220.0, 80.0, 160.0, 120.0];
    put_mark(&mut app, MarkKind::Image { rect: picture, png });
    let blur_rect = [250.0, 100.0, 50.0, 40.0];
    let blur = put_mark(&mut app, MarkKind::Blur { rect: blur_rect, pixelate: false });
    painted_shapes(&ctx, &mut app, &mut clock);
    let shapes = painted_shapes(&ctx, &mut app, &mut clock);
    let dest = shapes
        .iter()
        .find(|s| s.shape.texture_id() == app.mark_tex[&blur].tex.id())
        .map(|s| s.shape.visual_bounding_rect())
        .expect("the blur is painted");
    let expect = egui::Rect::from_min_max(at(blur_rect[0], blur_rect[1]), at(blur_rect[0] + blur_rect[2], blur_rect[1] + blur_rect[3]));
    assert!((dest.width() - expect.width()).abs() < 2.0 && (dest.height() - expect.height()).abs() < 2.0, "blur drawn at {dest:?}, expected {expect:?}");
    assert!((dest.center() - expect.center()).length() < 2.0, "blur drawn at {dest:?}, expected {expect:?}");

    let flat = app.flat();
    let inside = flat.get_pixel(270, 118).0;
    let beside = flat.get_pixel(230, 90).0;
    let copy = crate::tools::crop(&app.image, [40.0, 40.0, 160.0, 120.0]);
    assert_ne!(inside, copy.get_pixel(50, 38).0, "the blur changes the pasted pixels");
    assert_eq!(beside, copy.get_pixel(10, 10).0, "the rest of the copy stays sharp");
}

#[test]
fn an_effect_on_the_canvas_matches_the_export() {
    let mut app = App::for_test();
    sharp(&mut app);
    put_mark(&mut app, MarkKind::Arrow { a: [60.0, 60.0], b: [260.0, 180.0], bend: None });
    put_mark(&mut app, MarkKind::Text { rect: [90.0, 90.0, 200.0, 40.0], text: "secret".into() });
    put_mark(&mut app, MarkKind::Blur { rect: [70.5, 70.0, 150.0, 90.0], pixelate: true });
    put_mark(&mut app, MarkKind::Magnify { rect: [180.0, 100.0, 120.0, 90.0] });
    put_mark(&mut app, MarkKind::Spotlight { rect: [100.0, 100.0, 90.0, 90.0] });
    put_mark(&mut app, MarkKind::Highlight { rect: [120.0, 80.0, 200.0, 60.0] });
    put_mark(&mut app, MarkKind::Blur { rect: [150.0, 110.0, 80.0, 50.0], pixelate: false });
    put_mark(&mut app, MarkKind::Blur { rect: [-20.0, 560.0, 90.0, 80.0], pixelate: false });
    for i in [2, 3, 5, 6, 7] {
        // fx::stack, fx::patch
        let (patch, rect) = crate::fx::patch(&app.image, &crate::fx::stack(&app.marks[..i], &app.marks[i])).unwrap();
        let export = crate::tools::crop(&crate::render::flatten(&app.image, &app.marks[..=i]), rect);
        assert_eq!(patch.dimensions(), export.dimensions(), "mark {i}");
        let worst = patch.as_raw().iter().zip(export.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(worst <= 2, "mark {i} is off by {worst}");
    }
}

#[test]
fn status_zoom_buttons_step_and_the_shot_time_is_shown() {
    let (ctx, mut app, mut clock) = fresh();
    crate::ui::icons::install(&ctx);
    let created = 1_704_067_200;
    put_shot(&mut app, "shot-now", created, [10, 20, 30, 255], (80, 40));
    app.current_id = "shot-now".into();
    app.image = std::sync::Arc::new(image::RgbaImage::from_pixel(80, 40, Rgba([10, 20, 30, 255])));
    app.scale = 2;
    let zoom = app.zoom;
    // Status bar sits above the tray. Zoom-out is left of the percent button, zoom-in is right of it.
    click(&ctx, &mut app, &mut clock, Pos2::new(585.5, 567.0));
    assert!(app.zoom > zoom, "the plus button zooms in, zoom {}", app.zoom);
    let zoomed = app.zoom;
    click(&ctx, &mut app, &mut clock, Pos2::new(455.5, 567.0));
    assert!(app.zoom < zoomed, "the minus button zooms out, zoom {}", app.zoom);

    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = painted_shapes(&ctx, &mut app, &mut clock);
    }
    let texts = painted_text(&shapes);
    let stamp = crate::library::format_created(created);
    let info = format!("80 × 40  ·  @2x  ·  {stamp}");
    assert!(
        texts.iter().any(|(_, text, _)| text == &info),
        "status info should include the shot time, painted {:?}",
        texts.iter().map(|(_, text, _)| text).collect::<Vec<_>>()
    );
}
