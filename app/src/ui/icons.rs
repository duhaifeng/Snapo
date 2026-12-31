//! Type and Lucide icons. Glyphs are snapped to physical pixels.

use std::sync::Arc;

use egui::{Align2, Color32, FontFamily, FontId, Pos2, Rect};

use crate::model::{StampKind, Tool};
use crate::ui::{ICON_LG, ICON_SM};

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Keep egui's bundled fallbacks for systems without the platform faces.
    let mut headings = fonts.families[&FontFamily::Proportional].clone();
    #[cfg(target_os = "macos")]
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/HelveticaNeue.ttc") {
        let regular = egui::FontData::from_owned(bytes);
        let mut bold = regular.clone();
        bold.index = 1;
        fonts.font_data.insert("Helvetica".into(), Arc::new(regular));
        fonts.font_data.insert("Helvetica Bold".into(), Arc::new(bold));
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "Helvetica".into());
        headings.insert(0, "Helvetica Bold".into());
    }
    #[cfg(windows)]
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf") {
        fonts.font_data.insert("Segoe Bold".into(), Arc::new(egui::FontData::from_owned(bytes)));
        headings.insert(0, "Segoe Bold".into());
    }
    #[cfg(target_os = "linux")]
    if let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf") {
        fonts.font_data.insert("DejaVu Bold".into(), Arc::new(egui::FontData::from_owned(bytes)));
        headings.insert(0, "DejaVu Bold".into());
    }
    fonts.families.insert(FontFamily::Name("heading".into()), headings);
    if let Some((bytes, index)) = crate::text_draw::cjk_for_ui() {
        let data = egui::FontData::from_blob(Arc::new(bytes.to_vec()), index);
        fonts.font_data.insert("CJK".into(), Arc::new(data));
        for family in [FontFamily::Proportional, FontFamily::Monospace, FontFamily::Name("heading".into())] {
            if let Some(list) = fonts.families.get_mut(&family) {
                list.push("CJK".into());
            }
        }
    }
    fonts.font_data.insert("lucide".into(), Arc::new(egui::FontData::from_static(include_bytes!("../../assets/fonts/Lucide.ttf"))));
    fonts.families.insert(FontFamily::Name("lucide".into()), vec!["lucide".to_owned()]);
    ctx.set_fonts(fonts);
}

/// Every icon the app draws, in one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    Editor,
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    Library,
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    Capture,
    Create,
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
    More,
    Step,
    Magnify,
    Spotlight,
    Marker,
    Pen,
    Eraser,
    Crop,
    CutOut,
    Pixelate,
    Copy,
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    Export,
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    Help,
    Gear,
    GearSix,
    Sliders,
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    Tag,
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    Recent,
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    Effects,
    Zoom,
    ZoomIn,
    ZoomOut,
    Chevron,
    Reset,
    Camera,
    Video,
    Pencil,
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    ArrowUp,
    #[allow(dead_code)] // The icon-font test still checks this glyph.
    Command,
    Pause,
    Play,
    Stop,
    Trash,
    Mic,
    Speaker,
    SpeakerOff,
    Close,
    Check,
    CheckCircle,
    PreviousFrame,
    NextFrame,
    Region,
    Window,
    Scroll,
    Heart,
    Notice,
    Pin,
    Flag,
}

impl Icon {
    pub fn for_tool(tool: Tool) -> Self {
        match tool {
            Tool::Favorites => Icon::Favorites,
            Tool::Arrow => Icon::Arrow,
            Tool::Text => Icon::Text,
            Tool::Callout => Icon::Callout,
            Tool::Shape => Icon::Shape,
            Tool::Stamp => Icon::Stamp,
            Tool::Fill => Icon::Fill,
            Tool::Move => Icon::Move,
            Tool::Selection => Icon::Selection,
            Tool::Blur => Icon::Blur,
            Tool::Step => Icon::Step,
            Tool::Magnify => Icon::Magnify,
            Tool::Spotlight => Icon::Spotlight,
            Tool::Highlight => Icon::Marker,
            Tool::Pen => Icon::Pen,
            Tool::Eraser => Icon::Eraser,
            Tool::Crop => Icon::Crop,
            Tool::CutOut => Icon::CutOut,
            Tool::Pixelate => Icon::Pixelate,
        }
    }

    pub fn for_stamp(kind: StampKind) -> Self {
        match kind {
            StampKind::Check => Icon::Check,
            StampKind::Cross => Icon::Close,
            StampKind::Star => Icon::Favorites,
            StampKind::Heart => Icon::Heart,
            StampKind::Bang => Icon::Notice,
            StampKind::Question => Icon::Help,
            StampKind::Pin => Icon::Pin,
            StampKind::Flag => Icon::Flag,
        }
    }

    /// Private-use codepoint in the Lucide font.
    pub fn glyph(self) -> char {
        match self {
            Icon::Editor => '\u{e1f9}',
            Icon::Library => '\u{e0ff}',
            Icon::Capture => '\u{e0ac}',
            Icon::Create => '\u{e081}',
            Icon::Favorites => '\u{e176}',
            Icon::Arrow => '\u{e04d}',
            Icon::Text => '\u{e198}',
            Icon::Callout => '\u{e575}',
            Icon::Shape => '\u{e167}',
            Icon::Stamp => '\u{e3bb}',
            Icon::Fill => '\u{e2e6}',
            Icon::Move => '\u{e1c3}',
            Icon::Selection => '\u{e1cb}',
            Icon::Blur => '\u{e0b4}',
            Icon::More => '\u{e0b6}',
            Icon::Step => '\u{e1d1}',
            Icon::Magnify => '\u{e1b6}',
            Icon::Spotlight => '\u{e682}',
            Icon::Marker => '\u{e0f4}',
            Icon::Pen => '\u{e12f}',
            Icon::Eraser => '\u{e28f}',
            Icon::Crop => '\u{e0ab}',
            Icon::CutOut => '\u{e14e}',
            Icon::Pixelate => '\u{e0e9}',
            Icon::Copy => '\u{e09e}',
            Icon::Export => '\u{e155}',
            Icon::Help => '\u{e082}',
            Icon::Gear => '\u{e154}',
            Icon::GearSix => '\u{e154}',
            Icon::Sliders => '\u{e29a}',
            Icon::Tag => '\u{e17f}',
            Icon::Recent => '\u{e1f5}',
            Icon::Effects => '\u{e412}',
            Icon::Zoom => '\u{e151}',
            Icon::ZoomIn => '\u{e1b6}',
            Icon::ZoomOut => '\u{e1b7}',
            Icon::Chevron => '\u{e06d}',
            Icon::Reset => '\u{e148}',
            Icon::Camera => '\u{e064}',
            Icon::Video => '\u{e1a5}',
            Icon::Pencil => '\u{e1f9}',
            Icon::ArrowUp => '\u{e04a}',
            Icon::Command => '\u{e09a}',
            Icon::Pause => '\u{e12e}',
            Icon::Play => '\u{e13c}',
            Icon::Stop => '\u{e167}',
            Icon::Trash => '\u{e18e}',
            Icon::Mic => '\u{e118}',
            Icon::Speaker => '\u{e1ab}',
            Icon::SpeakerOff => '\u{e1ac}',
            Icon::Close => '\u{e1b2}',
            Icon::Check => '\u{e06c}',
            Icon::CheckCircle => '\u{e226}',
            Icon::PreviousFrame => '\u{e3e9}',
            Icon::NextFrame => '\u{e3ea}',
            Icon::Region => '\u{e257}',
            Icon::Window => '\u{e426}',
            Icon::Scroll => '\u{e1c7}',
            Icon::Heart => '\u{e0f2}',
            Icon::Notice => '\u{e077}',
            Icon::Pin => '\u{e111}',
            Icon::Flag => '\u{e0d1}',
        }
    }
}

pub fn paint(p: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let ppp = p.ctx().pixels_per_point().max(1.0);
    let wanted = rect.height().clamp(12.0, ICON_LG).min(if rect.height() > ICON_SM { ICON_LG } else { ICON_SM });
    let size = (wanted * ppp).round() / ppp;
    let c = rect.center();
    let at = Pos2::new((c.x * ppp).round() / ppp, (c.y * ppp).round() / ppp);
    p.text(
        at,
        Align2::CENTER_CENTER,
        icon.glyph().to_string(),
        FontId::new(size, FontFamily::Name("lucide".into())),
        color,
    );
}

pub fn chevron(p: &egui::Painter, r: Rect, c: Color32) { paint(p, r, Icon::Chevron, c); }
pub fn copy(p: &egui::Painter, r: Rect, c: Color32) { paint(p, r, Icon::Copy, c); }
pub fn search(p: &egui::Painter, r: Rect, c: Color32) { paint(p, r, Icon::Zoom, c); }
pub fn gear(p: &egui::Painter, r: Rect, c: Color32) { paint(p, r, Icon::Gear, c); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_its_own_glyph() {
        let tools = [
            Tool::Favorites, Tool::Arrow, Tool::Text, Tool::Callout, Tool::Shape, Tool::Stamp,
            Tool::Fill, Tool::Move, Tool::Selection, Tool::Blur, Tool::Step, Tool::Magnify,
            Tool::Spotlight, Tool::Pen, Tool::Eraser, Tool::Crop, Tool::CutOut,
            Tool::Pixelate,
        ];
        let mut seen = std::collections::HashSet::new();
        for tool in tools {
            let ch = Icon::for_tool(tool).glyph();
            assert!(ch as u32 >= 0xE000, "glyph lives in the private-use area");
            assert!(seen.insert(ch), "two tools share a glyph");
        }
    }

    #[test]
    fn every_icon_glyph_exists_in_the_bundled_font() {
        use ab_glyph::{Font, FontVec};
        let font = FontVec::try_from_vec(include_bytes!("../../assets/fonts/Lucide.ttf").to_vec()).unwrap();
        let icons = [
            Icon::Editor, Icon::Library, Icon::Capture, Icon::Create, Icon::Favorites,
            Icon::Arrow, Icon::Text, Icon::Callout, Icon::Shape, Icon::Stamp, Icon::Fill, Icon::Move,
            Icon::Selection, Icon::Blur, Icon::More, Icon::Step, Icon::Magnify, Icon::Spotlight,
            Icon::Marker, Icon::Pen, Icon::Eraser, Icon::Crop, Icon::CutOut, Icon::Pixelate, Icon::Copy,
            Icon::Export, Icon::Help, Icon::Gear, Icon::GearSix, Icon::Sliders, Icon::Tag, Icon::Recent,
            Icon::Effects, Icon::Zoom, Icon::ZoomIn, Icon::ZoomOut, Icon::Chevron, Icon::Reset, Icon::Camera, Icon::Video,
            Icon::Pencil, Icon::ArrowUp, Icon::Command, Icon::Pause, Icon::Play, Icon::Stop, Icon::Trash,
            Icon::Mic, Icon::Speaker, Icon::SpeakerOff, Icon::Close, Icon::Check, Icon::CheckCircle,
            Icon::PreviousFrame, Icon::NextFrame, Icon::Region, Icon::Window, Icon::Scroll, Icon::Heart,
            Icon::Notice, Icon::Pin, Icon::Flag,
        ];
        for icon in icons {
            assert_ne!(font.glyph_id(icon.glyph()).0, 0, "{icon:?} is missing from the icon font");
        }
    }
}
