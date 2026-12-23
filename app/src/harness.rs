//! Drives the real editor with synthetic clicks, keys and scrolling. No window is opened.

use egui::{
    Context, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, TouchPhase, Vec2,
};
use serde::Deserialize;

use crate::state::App;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Step {
    Click { x: f32, y: f32 },
    Drag { x0: f32, y0: f32, x1: f32, y1: f32 },
    Key { key: String, command: Option<bool>, shift: Option<bool> },
    Text { s: String },
    Wheel { y: f32, command: Option<bool> },
}

pub fn parse_script(text: &str) -> Result<Vec<Step>, String> {
    serde_json::from_str(text).map_err(|err| err.to_string())
}

pub fn replay(app: &mut App, steps: &[Step]) {
    let ctx = Context::default();
    let mut clock = 0.0;
    for step in steps {
        match step {
            Step::Click { x, y } => click(&ctx, app, &mut clock, Pos2::new(*x, *y)),
            Step::Drag { x0, y0, x1, y1 } => drag(&ctx, app, &mut clock, Pos2::new(*x0, *y0), Pos2::new(*x1, *y1)),
            Step::Key { key, command, shift } => {
                if let Some(key) = parse_key(key) {
                    key_press(&ctx, app, &mut clock, key, command.unwrap_or(false), shift.unwrap_or(false));
                }
            }
            Step::Text { s } => type_text(&ctx, app, &mut clock, s),
            Step::Wheel { y, command } => wheel(&ctx, app, &mut clock, *y, command.unwrap_or(false)),
        }
    }
    // The native preview renders in a different context; its texture IDs
    // cannot be reused from this off-screen replay.
    app.tex.clear();
    app.thumbs.clear();
    app.effect_cache.clear();
}

fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::new(1165.0, 699.0))
}

pub fn frame_once(ctx: &Context, app: &mut App, clock: &mut f64) {
    *clock += 0.05;
    frame(ctx, app, Vec::new(), *clock);
}

fn frame(ctx: &Context, app: &mut App, events: Vec<Event>, time: f64) -> egui::CursorIcon {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(screen()),
            time: Some(time),
            predicted_dt: 1.0 / 60.0,
            events,
            ..Default::default()
        },
        |ui| crate::ui::show(app, ui),
    );
    output.textures_delta.clear();
    output.platform_output.cursor_icon
}

#[cfg(test)]
fn painted_shapes(ctx: &Context, app: &mut App, clock: &mut f64) -> Vec<egui::epaint::ClippedShape> {
    *clock += 0.05;
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(screen()),
            time: Some(*clock),
            predicted_dt: 1.0 / 60.0,
            events: Vec::new(),
            ..Default::default()
        },
        |ui| crate::ui::show(app, ui),
    );
    output.textures_delta.clear();
    output.shapes
}

fn click(ctx: &Context, app: &mut App, clock: &mut f64, pos: Pos2) {
    pointer(ctx, app, clock, pos, PointerButton::Primary);
}

#[cfg(test)]
fn right_click(ctx: &Context, app: &mut App, clock: &mut f64, pos: Pos2) {
    pointer(ctx, app, clock, pos, PointerButton::Secondary);
}

fn pointer(ctx: &Context, app: &mut App, clock: &mut f64, pos: Pos2, button: PointerButton) {
    step(ctx, app, clock, vec![Event::PointerMoved(pos)]);
    step(
        ctx,
        app,
        clock,
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
    );
    step(
        ctx,
        app,
        clock,
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers: Modifiers::default(),
            },
        ],
    );
}

fn step(ctx: &Context, app: &mut App, clock: &mut f64, events: Vec<Event>) {
    *clock += 0.05;
    frame(ctx, app, events, *clock);
}

#[cfg(test)]
fn hover_cursor(ctx: &Context, app: &mut App, clock: &mut f64, pos: Pos2) -> egui::CursorIcon {
    step(ctx, app, clock, vec![Event::PointerMoved(pos)]);
    *clock += 0.05;
    frame(ctx, app, vec![Event::PointerMoved(pos)], *clock)
}

#[cfg(test)]
fn drag_one_frame(ctx: &Context, app: &mut App, clock: &mut f64, from: Pos2, to: Pos2) {
    *clock += 0.05;
    let mut events = vec![
        Event::PointerMoved(from),
        Event::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::default(),
        },
    ];
    for i in 1..=24 {
        let t = i as f32 / 24.0;
        events.push(Event::PointerMoved(from + (to - from) * t));
    }
    events.push(Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::default(),
    });
    frame(ctx, app, events, *clock);
}

fn drag(ctx: &Context, app: &mut App, clock: &mut f64, from: Pos2, to: Pos2) {
    step(ctx, app, clock, vec![Event::PointerMoved(from)]);
    step(
        ctx,
        app,
        clock,
        vec![
            Event::PointerMoved(from),
            Event::PointerButton {
                pos: from,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
    );
    let steps = 4;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let pos = from + (to - from) * t;
        step(ctx, app, clock, vec![Event::PointerMoved(pos)]);
    }
    step(
        ctx,
        app,
        clock,
        vec![
            Event::PointerMoved(to),
            Event::PointerButton {
                pos: to,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            },
        ],
    );
}

fn key_press(ctx: &Context, app: &mut App, clock: &mut f64, key: Key, command: bool, shift: bool) {
    let modifiers = Modifiers {
        command,
        shift,
        ..Default::default()
    };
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
}

fn type_text(ctx: &Context, app: &mut App, clock: &mut f64, text: &str) {
    let mut events = Vec::new();
    for ch in text.chars() {
        events.push(Event::Text(ch.to_string()));
    }
    step(ctx, app, clock, events);
}

fn wheel(ctx: &Context, app: &mut App, clock: &mut f64, y: f32, command: bool) {
    let modifiers = Modifiers {
        command,
        ..Default::default()
    };
    step(ctx, app, clock, vec![Event::PointerMoved(Pos2::new(400.0, 300.0)), Event::ModifiersChanged(modifiers)]);
    step(
        ctx,
        app,
        clock,
        vec![
            Event::PointerMoved(Pos2::new(400.0, 300.0)),
            Event::ModifiersChanged(modifiers),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: Vec2::new(0.0, y),
                phase: TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers,
            },
        ],
    );
}

fn parse_key(name: &str) -> Option<Key> {
    Some(match name {
        "Delete" | "Backspace" => Key::Delete,
        "Enter" => Key::Enter,
        "Escape" => Key::Escape,
        "Z" | "z" => Key::Z,
        "A" | "a" => Key::A,
        "S" | "s" => Key::S,
        "T" | "t" => Key::T,
        "0" => Key::Num0,
        "1" => Key::Num1,
        other => return Key::from_name(other),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MarkKind, Tool};

    fn image_to_screen(ix: f32, iy: f32) -> (f32, f32) {
        let canvas = Rect::from_min_max(Pos2::new(0.0, 82.0), Pos2::new(896.0, 550.0));
        let zoom = 0.72;
        let size = Vec2::new(750.0 * zoom, 600.0 * zoom);
        let origin = canvas.center() - size * 0.5;
        (origin.x + ix * zoom, origin.y + iy * zoom)
    }

    #[test]
    fn drawing_selects_resizes_and_undoes() {
        let ctx = Context::default();
        let mut app = App::for_test();
        let mut clock = 0.0;
        click(&ctx, &mut app, &mut clock, Pos2::new(570.0, 54.0));
        assert_eq!(app.tool, Tool::Shape);
        let (x0, y0) = image_to_screen(80.0, 80.0);
        let (x1, y1) = image_to_screen(280.0, 220.0);
        drag(&ctx, &mut app, &mut clock, Pos2::new(x0, y0), Pos2::new(x1, y1));
        assert_eq!(app.marks.len(), 1, "a shape should exist after the drag");
        assert_eq!(app.selected.len(), 1, "the new shape stays selected");
        let before = app.marks[0].edit_rect();
        let rect = before;
        let (hx, hy) = image_to_screen(rect[0] + rect[2], rect[1] + rect[3]);
        let (nx, ny) = image_to_screen(rect[0] + rect[2] + 80.0, rect[1] + rect[3] + 40.0);
        drag(&ctx, &mut app, &mut clock, Pos2::new(hx, hy), Pos2::new(nx, ny));
        let after = app.marks[0].edit_rect();
        assert!(
            after[2] > before[2] + 20.0,
            "dragging the corner handle makes it wider ({:?} -> {:?}, screen {:?})",
            before,
            after,
            app.zoom
        );
        key_press(&ctx, &mut app, &mut clock, Key::Z, true, false);
        let undone = app.marks[0].edit_rect();
        assert!(undone[2] < after[2], "undo restores the smaller shape");
        key_press(&ctx, &mut app, &mut clock, Key::Z, true, true);
        let redone = app.marks[0].edit_rect();
        assert!(redone[2] > undone[2], "redo puts the wider shape back");
        key_press(&ctx, &mut app, &mut clock, Key::Delete, false, false);
        assert!(app.marks.is_empty(), "delete removes the shape");
        key_press(&ctx, &mut app, &mut clock, Key::Z, true, false);
        assert_eq!(app.marks.len(), 1, "undo brings the shape back");
    }

    #[test]
    fn typing_edits_the_text_object() {
        let ctx = Context::default();
        let mut app = App::for_test();
        let mut clock = 0.0;
        click(&ctx, &mut app, &mut clock, Pos2::new(477.0, 54.0));
        let (x, y) = image_to_screen(120.0, 140.0);
        click(&ctx, &mut app, &mut clock, Pos2::new(x, y));
        assert!(matches!(app.marks[0].kind, MarkKind::Text { .. }));
        step(&ctx, &mut app, &mut clock, vec![]);
        type_text(&ctx, &mut app, &mut clock, "Hello");
        match &app.marks[0].kind {
            MarkKind::Text { text, .. } => assert!(text.contains("Hello"), "typed letters land in the label, got {text}"),
            other => panic!("expected text, got {other:?}"),
        }
    }

    #[test]
    fn colour_change_updates_the_selected_object() {
        let ctx = Context::default();
        let mut app = App::for_test();
        let mut clock = 0.0;
        click(&ctx, &mut app, &mut clock, Pos2::new(570.0, 54.0));
        let (x0, y0) = image_to_screen(90.0, 90.0);
        let (x1, y1) = image_to_screen(200.0, 180.0);
        drag(&ctx, &mut app, &mut clock, Pos2::new(x0, y0), Pos2::new(x1, y1));
        click(&ctx, &mut app, &mut clock, Pos2::new(1075.0, 199.0));
        assert!(
            app.marks[0].style.rgba[2] > app.marks[0].style.rgba[0],
            "the blue swatch recolours the shape that is already there"
        );
        click(&ctx, &mut app, &mut clock, Pos2::new(1032.0, 247.0));
        assert_eq!(app.marks[0].style.width, 16.0);
        drag(&ctx, &mut app, &mut clock, Pos2::new(1086.0, 289.0), Pos2::new(1030.0, 289.0));
        assert!((45.0..55.0).contains(&app.marks[0].style.opacity));
        app.undo();
        assert_eq!(app.marks[0].style.opacity, 100.0, "one undo reverses the whole drag");
    }

    #[test]
    fn launch_artwork_is_not_part_of_the_document() {
        let ctx = Context::default();
        let mut app = App::for_test();
        let mut clock = 0.0;
        app.screenshot = Some("preview.png".into());
        click(&ctx, &mut app, &mut clock, Pos2::new(393.0, 415.0));
        assert!(app.marks.is_empty());
        assert!(app.flat().pixels().all(|pixel| pixel.0[3] == 0));
        assert!(!app.arm_capture, "the welcome button does not grab the screen during a screenshot run");
        app.new_blank();
        click(&ctx, &mut app, &mut clock, Pos2::new(393.0, 415.0));
        assert!(!app.arm_capture, "a new transparent picture is editable, not the launch screen");
    }

    #[test]
    fn zoom_stays_on_the_editor() {
        let ctx = Context::default();
        let mut app = App::for_test();
        let mut clock = 0.0;
        let start = app.zoom;
        wheel(&ctx, &mut app, &mut clock, 80.0, true);
        assert!(app.zoom > start, "the wheel with the command key zooms in");
    }
}

#[cfg(test)]
#[path = "flows.rs"]
mod flows;
