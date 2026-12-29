//! Documents, tools and the undo stack. No pixels live here.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

use image::RgbaImage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
                | Tool::Pen
                | Tool::Eraser
                | Tool::Crop
                | Tool::CutOut
                | Tool::Pixelate
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ShapeKind {
    Rect,
    RoundRect,
    Ellipse,
    Line,
}

impl<'de> Deserialize<'de> for ShapeKind {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Ok(match name.as_str() {
            "RoundRect" => ShapeKind::RoundRect,
            "Ellipse" => ShapeKind::Ellipse,
            "Line" | "Polygon" => ShapeKind::Line,
            _ => ShapeKind::Rect,
        })
    }
}

impl ShapeKind {
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Rect => "Rectangle",
            ShapeKind::RoundRect => "Rounded",
            ShapeKind::Ellipse => "Ellipse",
            ShapeKind::Line => "Line",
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

/// A field missing from an older file takes the value in `Style::default`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub rgba: [u8; 4],
    pub fill: [u8; 4],
    pub width: f32,
    pub opacity: f32,
    /// Arrow head size, relative to the stroke width.
    pub end_size: f32,
    pub corner: f32,
    pub font_size: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub curved: bool,
    pub dashed: bool,
    #[serde(default)]
    pub font_family: u8,
    #[serde(default)]
    pub align: u8,
    #[serde(default = "default_ink")]
    pub text_rgba: [u8; 4],
    #[serde(default)]
    pub balloon: u8,
    /// Blur radius, pixelate block side, and magnifier zoom.
    pub blur: f32,
    pub block: f32,
    pub zoom: f32,
}

fn default_ink() -> [u8; 4] {
    [40, 44, 48, 255]
}

impl Default for Style {
    fn default() -> Self {
        Self {
            rgba: [231, 16, 16, 255],
            fill: [255, 255, 255, 0],
            width: crate::paint::ARROW_STROKE,
            opacity: 100.0,
            end_size: 3.0,
            corner: crate::paint::CORNER_RATIO,
            font_size: crate::paint::LABEL_SIZE,
            bold: false,
            italic: false,
            underline: false,
            curved: false,
            dashed: false,
            font_family: 0,
            align: 0,
            text_rgba: default_ink(),
            balloon: 0,
            blur: 6.0,
            block: 10.0,
            zoom: 2.0,
        }
    }
}

impl Style {
    /// Letters follow the chosen ink. The interior stays as set, which is clear by default.
    /// Font size and face stay as set. The arrow's thick stroke is too heavy for a balloon,
    /// so that default becomes a thin outline.
    pub fn as_callout(&self) -> Self {
        let mut style = self.clone();
        style.text_rgba = style.rgba;
        if (style.width - crate::paint::ARROW_STROKE).abs() < 0.01 {
            style.width = 1.5;
        }
        style
    }

    /// Copy what a control of this kind draws with, and leave the rest alone.
    /// The width of a shape or balloon is not copied: arrows and pens share `width`.
    pub fn take(&mut self, from: &Style, family: Tool) {
        if !matches!(family, Tool::Blur | Tool::Pixelate | Tool::Magnify) {
            self.rgba = from.rgba;
            self.opacity = from.opacity;
        }
        match family {
            Tool::Arrow | Tool::Favorites | Tool::Pen => {
                self.width = from.width;
                self.dashed = from.dashed;
            }
            Tool::Text | Tool::Callout | Tool::Step => {
                self.font_size = from.font_size;
                self.font_family = from.font_family;
                self.bold = from.bold;
                self.italic = from.italic;
                self.underline = from.underline;
            }
            Tool::Blur => self.blur = from.blur,
            Tool::Pixelate => self.block = from.block,
            Tool::Magnify => self.zoom = from.zoom,
            _ => {}
        }
        match family {
            Tool::Arrow | Tool::Favorites => {
                self.end_size = from.end_size;
                self.curved = from.curved;
            }
            Tool::Shape => {
                self.fill = from.fill;
                self.corner = from.corner;
                self.dashed = from.dashed;
            }
            Tool::Callout => {
                self.fill = from.fill;
                self.align = from.align;
                self.balloon = from.balloon;
                self.text_rgba = from.rgba;
            }
            _ => {}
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
    },
    Step {
        center: [f32; 2],
        n: u32,
        radius: f32,
    },
    Pen {
        pts: Vec<[f32; 2]>,
    },
    Image {
        rect: [f32; 4],
        #[serde(with = "png_b64")]
        png: Arc<[u8]>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
            | MarkKind::Magnify { rect, .. }
            | MarkKind::Image { rect, .. } => *rect,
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
            | MarkKind::Magnify { rect, .. }
            | MarkKind::Image { rect, .. } => shift_rect(rect),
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
    /// Mirror every point inside a picture `size` long on `axis` (0 is x, 1 is y).
    /// Going through `edit_rect` instead would lose which end of a line is which.
    pub fn mirror(&mut self, axis: usize, size: f32) {
        let turn = |p: &mut [f32; 2]| p[axis] = size - p[axis];
        let turn_rect = |r: &mut [f32; 4]| r[axis] = size - r[axis] - r[axis + 2];
        match &mut self.kind {
            MarkKind::Arrow { a, b, bend } => {
                turn(a);
                turn(b);
                bend.iter_mut().for_each(turn);
            }
            MarkKind::Text { rect, .. }
            | MarkKind::Stamp { rect, .. }
            | MarkKind::Blur { rect, .. }
            | MarkKind::Highlight { rect }
            | MarkKind::Spotlight { rect }
            | MarkKind::Magnify { rect, .. }
            | MarkKind::Image { rect, .. } => turn_rect(rect),
            MarkKind::Callout { rect, tail, .. } => {
                turn_rect(rect);
                turn(tail);
            }
            MarkKind::Shape { a, b, points, .. } => {
                turn(a);
                turn(b);
                points.iter_mut().for_each(turn);
            }
            MarkKind::Step { center, .. } => turn(center),
            MarkKind::Pen { pts } => pts.iter_mut().for_each(turn),
        }
    }

    pub fn edit_rect(&self) -> [f32; 4] {
        match &self.kind {
            MarkKind::Arrow { a, b, .. } | MarkKind::Shape { a, b, .. } => norm_rect(*a, *b),
            MarkKind::Text { rect, .. }
            | MarkKind::Stamp { rect, .. }
            | MarkKind::Blur { rect, .. }
            | MarkKind::Highlight { rect }
            | MarkKind::Spotlight { rect }
            | MarkKind::Magnify { rect, .. }
            | MarkKind::Callout { rect, .. }
            | MarkKind::Image { rect, .. } => *rect,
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
            | MarkKind::Image { rect: slot, .. } => *slot = rect,
            MarkKind::Callout { rect: slot, tail, .. } => {
                // The tail rides on the side it points out of. Left behind, a growing body would cover it.
                for i in 0..2 {
                    if tail[i] > slot[i] + slot[i + 2] {
                        tail[i] += rect[i] + rect[i + 2] - slot[i] - slot[i + 2];
                    } else if tail[i] < slot[i] {
                        tail[i] += rect[i] - slot[i];
                    }
                }
                *slot = rect;
            }
            MarkKind::Step { center, radius, .. } => {
                *center = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
                *radius = (rect[2].min(rect[3]) * 0.5).max(6.0);
                // The number scales with its disc.
                self.style.font_size = *radius / crate::paint::STEP_RATIO;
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
            MarkKind::Image { .. } => Tool::Move,
        }
    }
}

mod png_b64 {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::sync::Arc;

    pub fn serialize<S: Serializer>(bytes: &Arc<[u8]>, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&super::b64_encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Arc<[u8]>, D::Error> {
        let text = String::deserialize(deserializer)?;
        super::b64_decode(&text).map(Arc::from).ok_or_else(|| serde::de::Error::custom("png"))
    }
}

fn b64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn b64_decode(text: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    }
    let bytes: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if bytes.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c = if chunk[2] == b'=' { 0 } else { val(chunk[2])? };
        let d = if chunk[3] == b'=' { 0 } else { val(chunk[3])? };
        let n = (u32::from(a) << 18) | (u32::from(b) << 12) | (u32::from(c) << 6) | u32::from(d);
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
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

pub fn rect_fully_inside(outer: [f32; 4], inner: [f32; 4]) -> bool {
    inner[0] >= outer[0]
        && inner[1] >= outer[1]
        && inner[0] + inner[2] <= outer[0] + outer[2]
        && inner[1] + inner[3] <= outer[1] + outer[3]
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
    pub region_sel: Option<[f32; 4]>,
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

    #[cfg(test)]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureMode {
    Image,
    Video,
    Scroll,
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
