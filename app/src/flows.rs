use super::{click, drag, drag_one_frame, frame_once, hover_cursor, key_press, painted_shapes, right_click, step, type_text};
use crate::model::{CaptureMode, MarkKind, ShapeKind, Tool};
use crate::state::App;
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
    click(&ctx, &mut app, &mut clock, Pos2::new(796.0, 54.0));
    assert_eq!(app.tool, Tool::Blur);
    drag(&ctx, &mut app, &mut clock, at(180.0, 160.0), at(360.0, 320.0));
    assert!(matches!(app.marks[0].kind, MarkKind::Blur { pixelate: false, .. }));
    let flat = app.flat();
    assert_ne!(flat.get_pixel(260, 240).0, app.image.get_pixel(260, 240).0, "blur must change the pixels inside");
    assert_eq!(flat.get_pixel(10, 10).0, outside, "pixels outside the blur stay put");
}

#[test]
fn pixelate_spotlight_magnify_and_highlight_change_the_export() {
    for (row_y, expect) in [(328.0, "pixelate"), (160.0, "spotlight"), (132.0, "magnify"), (188.0, "highlight")] {
        let (ctx, mut app, mut clock) = fresh();
        sharp(&mut app);
        click(&ctx, &mut app, &mut clock, Pos2::new(841.0, 54.0));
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
            MarkKind::Blur { rect, .. } | MarkKind::Highlight { rect } => {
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
        click(&ctx, &mut app, &mut clock, Pos2::new(570.0, 54.0));
        drag(&ctx, &mut app, &mut clock, at(x0, y0), at(x1, y1));
    }
    assert_eq!(app.marks.len(), 3);
    click(&ctx, &mut app, &mut clock, Pos2::new(745.0, 54.0));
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
    click(&ctx, &mut app, &mut clock, Pos2::new(570.0, 54.0));
    drag(&ctx, &mut app, &mut clock, at(80.0, 80.0), at(220.0, 180.0));
    let dir = std::env::temp_dir().join(format!("snapo-styles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    app.persist = true;
    app.library = crate::library::Library::in_dir(dir.clone());
    click(&ctx, &mut app, &mut clock, Pos2::new(1089.0, 160.0));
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
    click(&ctx, &mut app, &mut clock, Pos2::new(841.0, 54.0));
    click(&ctx, &mut app, &mut clock, Pos2::new(858.0, 216.0));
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
        click(&ctx, &mut app, &mut clock, Pos2::new(841.0, 54.0));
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

    click(&ctx, &mut app, &mut clock, Pos2::new(477.0, 54.0));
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
    click(&ctx, &mut app, &mut clock, Pos2::new(657.0, 54.0));
    assert_eq!(app.tool, Tool::Fill);
    drag(&ctx, &mut app, &mut clock, Pos2::new(40.0, 524.0), Pos2::new(220.0, 524.0));
    assert!(app.fill_tolerance > 18, "the tolerance slider is its own control");
    click(&ctx, &mut app, &mut clock, at(20.0, 20.0));
    assert_eq!(app.image.get_pixel(200, 20).0[0], app.style.rgba[0], "a wider tolerance crosses the edge");

    let (ctx, mut app, mut clock) = fresh();
    sharp(&mut app);
    let w = app.image.width();
    click(&ctx, &mut app, &mut clock, Pos2::new(841.0, 54.0));
    click(&ctx, &mut app, &mut clock, Pos2::new(858.0, 272.0));
    drag(&ctx, &mut app, &mut clock, at(100.0, 80.0), at(400.0, 300.0));
    assert_eq!(app.image.width(), w, "crop waits for Enter");
    assert!(app.crop_rect.is_some());
    key_press(&ctx, &mut app, &mut clock, Key::Enter, false, false);
    assert!(app.image.width() < w, "Enter commits the crop");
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
        crate::tools::flood_fill(img, 10, 10, [231, 16, 16, 255], 0);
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
    click(&ctx, &mut app, &mut clock, Pos2::new(570.0, 54.0));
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
    click(&ctx, &mut app, &mut clock, Pos2::new(570.0, 54.0));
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
    assert_eq!(app.caps.selection, 0);
    assert!(app.overlay.pick_window, "region mode also takes the outlined window on a click");

    if cfg!(target_os = "macos") {
        assert!(app.start_status_capture(crate::menu_bar::STATUS_SCROLL));
        assert_eq!(app.capture_mode, CaptureMode::Scroll);
        assert_eq!(app.caps.selection, 3);
        assert!(!app.overlay.pick_window);
    } else {
        assert!(!app.start_status_capture(crate::menu_bar::STATUS_SCROLL), "scrolling capture stays on macOS");
        assert_eq!(app.caps.selection, 0);
    }

    assert!(app.start_status_capture(crate::menu_bar::STATUS_RECORD));
    assert_eq!(app.capture_mode, CaptureMode::Video);
    if cfg!(target_os = "macos") {
        assert_eq!(app.caps.selection, 3, "a region recording leaves the still mode alone");
    } else {
        assert_eq!(app.caps.selection, 0, "a region recording leaves the still mode alone");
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
        assert_eq!(app.caps.selection, 3);
        assert_eq!(crate::i18n::shot_mode(app.caps.selection), "Scrolling");
        assert!(!app.arm_capture, "picking a default mode does not start a capture");
        click(&ctx, &mut app, &mut clock, Pos2::new(64.0, 62.5));
        assert!(app.popup == crate::state::Popup::ShotMode);
        click(&ctx, &mut app, &mut clock, Pos2::new(100.0, 137.0));
        assert!(app.popup == crate::state::Popup::None);
        assert_eq!(app.caps.selection, 1);
        assert_eq!(crate::i18n::shot_mode(app.caps.selection), "Window");
        assert!(app.gallery.is_none(), "tests do not open the window picker");
        assert!(!app.arm_capture);
    } else {
        click(&ctx, &mut app, &mut clock, Pos2::new(100.0, 109.0));
        assert!(app.popup == crate::state::Popup::None);
        assert_eq!(app.caps.selection, 0);
        assert_eq!(crate::i18n::shot_mode(app.caps.selection), "Region");
        assert!(!app.arm_capture, "picking a default mode does not start a capture");
        app.set_shot_mode(1);
        app.set_shot_mode(3);
        assert_eq!(app.caps.selection, 0, "window and scrolling stay off outside macOS");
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
    click(&ctx, &mut app, &mut clock, Pos2::new(424.5, 62.5));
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
    app.set_shot_mode(2);
    app.start_still();
    assert_eq!(app.caps.selection, 2);
    assert_eq!(app.capture_mode, CaptureMode::Image);
    assert!(!app.arm_capture);
    app.set_shot_mode(3);
    app.start_still();
    if cfg!(target_os = "macos") {
        assert_eq!(app.capture_mode, CaptureMode::Scroll);
        app.set_shot_mode(1);
        app.start_still();
        assert_eq!(app.caps.selection, 1);
        assert_eq!(app.capture_mode, CaptureMode::Image);
        assert!(app.gallery.is_none());
        assert!(!app.arm_capture, "tests do not open the system window picker");
    } else {
        assert_eq!(app.caps.selection, 0);
        assert_eq!(app.capture_mode, CaptureMode::Image);
        app.set_shot_mode(1);
        app.start_still();
        assert_eq!(app.caps.selection, 0);
        assert!(app.gallery.is_none());
    }
    app.start_video();
    assert_eq!(app.capture_mode, CaptureMode::Video);
    app.set_shot_mode(0);
    assert_eq!(app.caps.selection, 0);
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

#[test]
fn the_settings_button_opens_the_panel() {
    let (ctx, mut app, mut clock) = fresh();
    // macOS keeps the gear at the right edge. Linux and Windows put window
    // buttons there, and the gear sits just to their left.
    let gear_x = if cfg!(target_os = "macos") { 1146.0 } else { 1064.0 };
    click(&ctx, &mut app, &mut clock, Pos2::new(gear_x, 17.0));
    assert!(app.settings_open, "the gear opens settings");
    app.shortcut_edit = Some("shot".into());
    key_press(&ctx, &mut app, &mut clock, Key::J, true, false);
    assert!(app.shortcut_edit.is_none());
    let shot = app.keys.get("shot");
    assert!(shot.command && !shot.shift && shot.key == "J");
    assert_eq!(crate::brand::VERSION, "0.1.1");
}

#[test]
fn appearance_shows_launch_at_login_and_tests_do_not_register_it() {
    let (ctx, mut app, mut clock) = fresh();
    let gear_x = if cfg!(target_os = "macos") { 1146.0 } else { 1064.0 };
    click(&ctx, &mut app, &mut clock, Pos2::new(gear_x, 17.0));
    assert!(app.settings_open, "the gear opens settings");
    // Appearance is the middle tab of the settings dialog.
    click(&ctx, &mut app, &mut clock, Pos2::new(582.5, 159.5));
    assert_eq!(app.settings_tab, 1, "the appearance tab opens");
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
    click(&ctx, &mut app, &mut clock, Pos2::new(570.0, 54.0));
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
    let expect = f32::min((canvas_w as f32 - 24.0) / 120.0, (canvas_h as f32 - 24.0) / 60.0);
    assert!((app.zoom - expect).abs() < 0.01, "a new capture fills the editor, zoom {} vs {}", app.zoom, expect);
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
    click(&ctx, &mut app, &mut clock, Pos2::new(477.0, 54.0));
    click(&ctx, &mut app, &mut clock, at(120.0, 80.0));
    key_press(&ctx, &mut app, &mut clock, Key::Escape, false, false);
    assert!(app.marks.iter().all(|m| !matches!(m.kind, MarkKind::Text { .. })));
    click(&ctx, &mut app, &mut clock, Pos2::new(477.0, 54.0));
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
    click(&ctx, &mut app, &mut clock, Pos2::new(477.0, 54.0));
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
            let dy = rect[1].round() as i32 + y as i32;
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
    click(&ctx, &mut app, &mut clock, Pos2::new(796.0, 54.0));
    drag(&ctx, &mut app, &mut clock, at(160.0, 140.0), at(340.0, 280.0));
    let flat = app.flat();
    assert_ne!(flat.get_pixel(250, 200).0, app.image.get_pixel(250, 200).0);
    assert_eq!(flat.get_pixel(4, 4).0, outside);
    let kind = app.marks[0].kind.clone();
    let (patch, _) = crate::fx::patch(&app.image, &kind, app.marks[0].style.rgba).unwrap();
    assert_ne!(patch.get_pixel(patch.width() / 2, patch.height() / 2).0, app.image.get_pixel(250, 200).0);
    click(&ctx, &mut app, &mut clock, Pos2::new(841.0, 54.0));
    click(&ctx, &mut app, &mut clock, Pos2::new(858.0, 328.0));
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
    app.settings_tab = 1;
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
fn eraser_uses_a_hidden_system_cursor_over_the_canvas() {
    let (ctx, mut app, mut clock) = fresh();
    crate::ui::icons::install(&ctx);
    app.tool = Tool::Eraser;
    let icon = hover_cursor(&ctx, &mut app, &mut clock, at(200.0, 180.0));
    assert_eq!(icon, egui::CursorIcon::None, "the eraser draws its own pointer over the canvas");
}
