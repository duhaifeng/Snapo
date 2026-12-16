//! Documents, tools and the undo stack. No pixels live here.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

use image::RgbaImage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    Favorites,
    Arrow,
    Text,
    Callout,
    Shape,
    Stamp,
    Fill,
    Move,
    Selection,
    Blur,
    Step,
    Magnify,
    Spotlight,
    Highlight,
    Pen,
    Eraser,
    Crop,
    CutOut,
    Pixelate,
}

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Tool::Favorites => "Favorites",
            Tool::Arrow => "Arrow",
            Tool::Text => "Text",
            Tool::Callout => "Callout",
            Tool::Shape => "Shape",
            Tool::Stamp => "Stamp",
            Tool::Fill => "Fill",
            Tool::Move => "Move",
            Tool::Selection => "Selection",
            Tool::Blur => "Blur",
            Tool::Step => "Step",
            Tool::Magnify => "Magnify",
            Tool::Spotlight => "Spotlight",
            Tool::Highlight => "Marker",
            Tool::Pen => "Pen",
            Tool::Eraser => "Eraser",
            Tool::Crop => "Crop",
            Tool::CutOut => "Cut-out",
            Tool::Pixelate => "Pixelate",
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            Tool::Arrow => "A",
            Tool::Text => "T",
            Tool::Callout => "C",
            Tool::Shape => "S",
            Tool::Move => "V",
            Tool::Blur => "B",
            Tool::Pen => "P",
            Tool::Eraser => "E",
            Tool::Fill => "G",
            Tool::Selection => "M",
            _ => "",
        }
    }

    pub fn is_more(self) -> bool {
        matches!(
            self,
            Tool::Step
                | Tool::Magnify
                | Tool::Spotlight
                | Tool::Highlight
                | Tool::Pen
                | Tool::Eraser
                | Tool::Crop
                | Tool::CutOut
                | Tool::Pixelate
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeKind {
    Rect,
    RoundRect,
    Ellipse,
    Line,
    Polygon,
}

impl ShapeKind {
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Rect => "Rectangle",
            ShapeKind::RoundRect => "Rounded",
            ShapeKind::Ellipse => "Ellipse",
            ShapeKind::Line => "Line",
            ShapeKind::Polygon => "Polygon",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StampKind {
    Check,
    Cross,
    Star,
    Heart,
    Bang,
    Question,
    Pin,
    Flag,
}

impl StampKind {
    pub const ALL: [StampKind; 8] = [
        StampKind::Check,
        StampKind::Cross,
        StampKind::Star,
        StampKind::Heart,
        StampKind::Bang,
        StampKind::Question,
        StampKind::Pin,
        StampKind::Flag,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StampKind::Check => "Check",
            StampKind::Cross => "Cross",
            StampKind::Star => "Star",
            StampKind::Heart => "Heart",
            StampKind::Bang => "Notice",
            StampKind::Question => "Question",
            StampKind::Pin => "Pin",
            StampKind::Flag => "Flag",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Style {
    pub rgba: [u8; 4],
    pub fill: [u8; 4],
    pub width: f32,
    pub opacity: f32,
    pub shadow: bool,
    pub start_size: f32,
    pub end_size: f32,
    pub corner: f32,
    pub font_size: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub curved: bool,
    pub dashed: bool,
    #[serde(default)]
    pub shadow_dx: f32,
    #[serde(default)]
    pub shadow_dy: f32,
    #[serde(default)]
    pub shadow_blur: f32,
    #[serde(default)]
    pub shadow_opacity: f32,
    #[serde(default = "default_shadow")]
    pub shadow_rgba: [u8; 4],
    #[serde(default)]
    pub font_family: u8,
    #[serde(default)]
    pub align: u8,
    #[serde(default = "default_ink")]
    pub text_rgba: [u8; 4],
    #[serde(default)]
    pub balloon: u8,
}

fn default_ink() -> [u8; 4] {
    [40, 44, 48, 255]
}

fn default_shadow() -> [u8; 4] {
    [0, 0, 0, 170]
}

impl Default for Style {
    fn default() -> Self {
        Self {
            rgba: [231, 16, 16, 255],
            fill: [255, 255, 255, 0],
            width: crate::paint::ARROW_STROKE,
            opacity: 100.0,
            shadow: false,
            start_size: 3.0,
            end_size: 3.0,
            corner: crate::paint::CORNER_RATIO,
            font_size: crate::paint::LABEL_SIZE,
            bold: false,
            italic: false,
            underline: false,
            curved: false,
            dashed: false,
            shadow_dx: 8.0,
            shadow_dy: 8.0,
            shadow_blur: 6.0,
            shadow_opacity: 45.0,
            shadow_rgba: default_shadow(),
            font_family: 0,
            align: 0,
            text_rgba: default_ink(),
            balloon: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuickStyle {
    pub tool: Tool,
    pub style: Style,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MarkKind {
    Arrow {
        a: [f32; 2],
        b: [f32; 2],
        #[serde(default)]
        bend: Option<[f32; 2]>,
    },
    Text {
        rect: [f32; 4],
        text: String,
    },
    Callout {
        rect: [f32; 4],
        tail: [f32; 2],
        text: String,
    },
    Shape {
        kind: ShapeKind,
        a: [f32; 2],
        b: [f32; 2],
        points: Vec<[f32; 2]>,
    },
    Stamp {
        kind: StampKind,
        rect: [f32; 4],
    },
    Blur {
        rect: [f32; 4],
        pixelate: bool,
    },
    Highlight {
        rect: [f32; 4],
    },
    Spotlight {
        rect: [f32; 4],
    },
    Magnify {
        rect: [f32; 4],
        factor: f32,
    },
    Step {
        center: [f32; 2],
        n: u32,
        radius: f32,
    },
    Pen {
        pts: Vec<[f32; 2]>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mark {
    pub id: u64,
    pub kind: MarkKind,
    pub style: Style,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub group: u64,
}

impl Mark {
    pub fn make(id: u64, kind: MarkKind, style: Style) -> Self {
        Self {
            id,
            kind,
            style,
            locked: false,
            group: 0,
        }
    }
}

impl Mark {
    pub fn bounds(&self) -> [f32; 4] {
        match &self.kind {
            MarkKind::Arrow { a, b, bend } => {
                let mut pts = vec![*a, *b];
                if let Some(bend) = bend {
                    pts.push(*bend);
                }
                rect_from_points(&pts, self.style.width + 18.0)
            }
            MarkKind::Text { rect, .. }
            | MarkKind::Stamp { rect, .. }
            | MarkKind::Blur { rect, .. }
            | MarkKind::Highlight { rect }
            | MarkKind::Spotlight { rect }
            | MarkKind::Magnify { rect, .. } => *rect,
            MarkKind::Callout { rect, tail, .. } => {
                let mut r = *rect;
                r = union_rect(r, [tail[0], tail[1], 1.0, 1.0]);
                r
            }
            MarkKind::Shape { a, b, points, .. } => {
                let mut pts = vec![*a, *b];
                pts.extend(points.iter().copied());
                rect_from_points(&pts, self.style.width)
            }
            MarkKind::Step { center, radius, .. } => {
                [center[0] - radius, center[1] - radius, radius * 2.0, radius * 2.0]
            }
            MarkKind::Pen { pts } => rect_from_points(pts, self.style.width),
        }
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        let shift = |p: &mut [f32; 2]| {
            p[0] += dx;
            p[1] += dy;
        };
        let shift_rect = |r: &mut [f32; 4]| {
            r[0] += dx;
            r[1] += dy;
        };
        match &mut self.kind {
            MarkKind::Arrow { a, b, bend } => {
                shift(a);
                shift(b);
                if let Some(bend) = bend {
                    shift(bend);
                }
            }
            MarkKind::Text { rect, .. }
            | MarkKind::Stamp { rect, .. }
            | MarkKind::Blur { rect, .. }
            | MarkKind::Highlight { rect }
            | MarkKind::Spotlight { rect }
            | MarkKind::Magnify { rect, .. } => shift_rect(rect),
            MarkKind::Callout { rect, tail, .. } => {
                shift_rect(rect);
                shift(tail);
            }
            MarkKind::Shape { a, b, points, .. } => {
                shift(a);
                shift(b);
                for p in points {
                    shift(p);
                }
            }
            MarkKind::Step { center, .. } => shift(center),
            MarkKind::Pen { pts } => pts.iter_mut().for_each(shift),
        }
    }

    /// Arrows and lines are edited from their ends. Everything else uses a box.
    pub fn uses_box_handles(&self) -> bool {
        !matches!(
            self.kind,
            MarkKind::Arrow { .. } | MarkKind::Shape { kind: ShapeKind::Line, .. }
        )
    }

    pub fn guide_points(&self) -> Vec<[f32; 2]> {
        match &self.kind {
            MarkKind::Arrow { a, b, bend } => {
                vec![*a, *b, bend.unwrap_or([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5])]
            }
            MarkKind::Shape { kind: ShapeKind::Line, a, b, .. } => {
                vec![*a, *b, [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]]
            }
            MarkKind::Callout { tail, .. } => {
                let mut pts = Self::box_points(self.edit_rect());
                pts.push(*tail);
                pts
            }
            _ => Self::box_points(self.edit_rect()),
        }
    }

fn box_points(rect: [f32; 4]) -> Vec<[f32; 2]> {
        vec![
            [rect[0], rect[1]],
            [rect[0] + rect[2] * 0.5, rect[1]],
            [rect[0] + rect[2], rect[1]],
            [rect[0] + rect[2], rect[1] + rect[3] * 0.5],
            [rect[0] + rect[2], rect[1] + rect[3]],
            [rect[0] + rect[2] * 0.5, rect[1] + rect[3]],
            [rect[0], rect[1] + rect[3]],
            [rect[0], rect[1] + rect[3] * 0.5],
        ]
    }

    /// The box the handles sit on, without the stroke padding.
    pub fn edit_rect(&self) -> [f32; 4] {
        match &self.kind {
            MarkKind::Arrow { a, b, .. } | MarkKind::Shape { a, b, .. } => norm_rect(*a, *b),
            MarkKind::Text { rect, .. }
            | MarkKind::Stamp { rect, .. }
            | MarkKind::Blur { rect, .. }
            | MarkKind::Highlight { rect }
            | MarkKind::Spotlight { rect }
            | MarkKind::Magnify { rect, .. }
            | MarkKind::Callout { rect, .. } => *rect,
            MarkKind::Step { center, radius, .. } => {
                [center[0] - radius, center[1] - radius, radius * 2.0, radius * 2.0]
            }
            MarkKind::Pen { pts } => rect_from_points(pts, 0.0),
        }
    }

    pub fn set_edit_rect(&mut self, rect: [f32; 4]) {
        let a = [rect[0], rect[1]];
        let b = [rect[0] + rect[2], rect[1] + rect[3]];
        match &mut self.kind {
            MarkKind::Arrow { a: pa, b: pb, .. } | MarkKind::Shape { a: pa, b: pb, .. } => {
                *pa = a;
                *pb = b;
            }
            MarkKind::Text { rect: slot, .. }
            | MarkKind::Stamp { rect: slot, .. }
            | MarkKind::Blur { rect: slot, .. }
            | MarkKind::Highlight { rect: slot }
            | MarkKind::Spotlight { rect: slot }
            | MarkKind::Magnify { rect: slot, .. }
            | MarkKind::Callout { rect: slot, .. } => *slot = rect,
            MarkKind::Step { center, radius, .. } => {
                *center = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
                *radius = (rect[2].min(rect[3]) * 0.5).max(6.0);
            }
            MarkKind::Pen { .. } => {}
        }
    }

    pub fn tool_family(&self) -> Tool {
        match &self.kind {
            MarkKind::Arrow { .. } => Tool::Arrow,
            MarkKind::Text { .. } => Tool::Text,
            MarkKind::Callout { .. } => Tool::Callout,
            MarkKind::Shape { .. } => Tool::Shape,
            MarkKind::Stamp { .. } => Tool::Stamp,
            MarkKind::Blur { pixelate, .. } => {
                if *pixelate {
                    Tool::Pixelate
                } else {
                    Tool::Blur
                }
            }
            MarkKind::Highlight { .. } => Tool::Highlight,
            MarkKind::Spotlight { .. } => Tool::Spotlight,
            MarkKind::Magnify { .. } => Tool::Magnify,
            MarkKind::Step { .. } => Tool::Step,
            MarkKind::Pen { .. } => Tool::Pen,
        }
    }
}

pub fn rect_from_points(pts: &[[f32; 2]], pad: f32) -> [f32; 4] {
    if pts.is_empty() {
        return [0.0, 0.0, 1.0, 1.0];
    }
    let mut min_x = pts[0][0];
    let mut min_y = pts[0][1];
    let mut max_x = pts[0][0];
    let mut max_y = pts[0][1];
    for p in pts {
        min_x = min_x.min(p[0]);
        min_y = min_y.min(p[1]);
        max_x = max_x.max(p[0]);
        max_y = max_y.max(p[1]);
    }
    [
        min_x - pad,
        min_y - pad,
        (max_x - min_x) + pad * 2.0,
        (max_y - min_y) + pad * 2.0,
    ]
}

pub fn union_rect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let x0 = a[0].min(b[0]);
    let y0 = a[1].min(b[1]);
    let x1 = (a[0] + a[2]).max(b[0] + b[2]);
    let y1 = (a[1] + a[3]).max(b[1] + b[3]);
    [x0, y0, x1 - x0, y1 - y0]
}

pub fn rect_contains(r: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[1] >= r[1] && p[0] <= r[0] + r[2] && p[1] <= r[1] + r[3]
}

pub fn rects_intersect(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && a[0] + a[2] > b[0] && a[1] < b[1] + b[3] && a[1] + a[3] > b[1]
}

pub fn norm_rect(a: [f32; 2], b: [f32; 2]) -> [f32; 4] {
    let x0 = a[0].min(b[0]);
    let y0 = a[1].min(b[1]);
    let x1 = a[0].max(b[0]);
    let y1 = a[1].max(b[1]);
    [x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0)]
}

#[derive(Clone)]
pub struct Snap {
    pub image: Arc<RgbaImage>,
    pub marks: Vec<Mark>,
    pub selected: Vec<u64>,
    pub step_n: u32,
}

#[derive(Clone)]
pub struct History {
    undo: Vec<Snap>,
    redo: Vec<Snap>,
}

impl History {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn push(&mut self, snap: Snap) {
        self.undo.push(snap);
        if self.undo.len() > 40 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: Snap) -> Option<Snap> {
        let prev = self.undo.pop()?;
        self.redo.push(current);
        Some(prev)
    }

    pub fn redo(&mut self, current: Snap) -> Option<Snap> {
        let next = self.redo.pop()?;
        self.undo.push(current);
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Editor,
    Library,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayTab {
    Recent,
    Tag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureMode {
    AllInOne,
    Image,
    Video,
    Scroll,
}

impl CaptureMode {
    pub fn label(self) -> &'static str {
        match self {
            CaptureMode::AllInOne => "All-in-One",
            CaptureMode::Image => "Image",
            CaptureMode::Video => "Video",
            CaptureMode::Scroll => "Panorama",
        }
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
