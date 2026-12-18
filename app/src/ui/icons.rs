//! Type and Phosphor icons. Glyphs are snapped to physical pixels.

use std::sync::Arc;

use egui::{Align2, Color32, FontFamily, FontId, Pos2, Rect};

use crate::model::Tool;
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
    #[cfg(not(target_os = "macos"))]
    if let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf") {
        fonts.font_data.insert("DejaVu Bold".into(), Arc::new(egui::FontData::from_owned(bytes)));
        headings.insert(0, "DejaVu Bold".into());
    }
    fonts.families.insert(FontFamily::Name("heading".into()), headings);
    if let Some((bytes, index)) = crate::text_draw::cjk_for_ui() {
        let data = egui::FontData::from_blob(Arc::new(bytes.to_vec()), index);
        fonts.font_data.insert("CJK".into(), Arc::new(data));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            if let Some(list) = fonts.families.get_mut(&family) {
                list.push("CJK".into());
            }
        }
    }
    let faces: &[(&str, &[u8])] = &[
        ("phosphor", include_bytes!("../../assets/fonts/Phosphor.ttf")),
        ("phosphor-bold", include_bytes!("../../assets/fonts/Phosphor-Bold.ttf")),
        ("phosphor-fill", include_bytes!("../../assets/fonts/Phosphor-Fill.ttf")),
    ];
    for (name, bytes) in faces {
        fonts.font_data.insert((*name).to_owned(), Arc::new(egui::FontData::from_static(bytes)));
        fonts.families.insert(FontFamily::Name((*name).into()), vec![(*name).to_owned()]);
    }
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
    Effects,
    Zoom,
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
    Close,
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

    /// Private-use codepoint in the Phosphor font, and whether the toolbar fill face is used.
    pub fn glyph(self) -> (char, bool) {
        let fill = |ch: char| (ch, true);
        let line = |ch: char| (ch, false);
        match self {
            Icon::Editor => line('\u{e3b4}'),
            Icon::Library => line('\u{e464}'),
            Icon::Capture => line('\u{e3ee}'),
            Icon::Create => line('\u{e3d6}'),
            Icon::Favorites => line('\u{e46a}'),
            Icon::Arrow => line('\u{e090}'),
            Icon::Text => line('\u{e6ee}'),
            Icon::Callout => line('\u{e178}'),
            Icon::Shape => line('\u{e45e}'),
            Icon::Stamp => line('\u{ea48}'),
            Icon::Fill => line('\u{e392}'),
            Icon::Move => line('\u{e1dc}'),
            Icon::Selection => line('\u{e69a}'),
            Icon::Blur => line('\u{e210}'),
            Icon::More => line('\u{e1fe}'),
            Icon::Step => fill('\u{e36a}'),
            Icon::Magnify => fill('\u{e310}'),
            Icon::Spotlight => line('\u{e246}'),
            Icon::Marker => fill('\u{e632}'),
            Icon::Pen => fill('\u{e3ac}'),
            Icon::Eraser => fill('\u{e21e}'),
            Icon::Crop => fill('\u{e1d4}'),
            Icon::CutOut => fill('\u{eae0}'),
            Icon::Pixelate => fill('\u{e296}'),
            Icon::Copy => line('\u{e1ca}'),
            Icon::Export => line('\u{eaf0}'),
            Icon::Help => line('\u{e3e8}'),
            Icon::Gear => line('\u{e270}'),
            Icon::GearSix => line('\u{e272}'),
            Icon::Sliders => line('\u{e432}'),
            Icon::Tag => line('\u{e478}'),
            Icon::Recent => line('\u{e1a0}'),
            Icon::Effects => line('\u{e6a2}'),
            Icon::Zoom => line('\u{e30c}'),
            Icon::Chevron => line('\u{e136}'),
            Icon::Reset => line('\u{e038}'),
            Icon::Camera => line('\u{e10e}'),
            Icon::Video => line('\u{e4da}'),
            Icon::Pencil => line('\u{e3b4}'),
            Icon::ArrowUp => line('\u{e08e}'),
            Icon::Command => line('\u{e1c4}'),
            Icon::Pause => line('\u{e39e}'),
            Icon::Play => line('\u{e3d0}'),
            Icon::Stop => line('\u{e46c}'),
            Icon::Trash => line('\u{e4a6}'),
            Icon::Mic => line('\u{e326}'),
            Icon::Speaker => line('\u{e44a}'),
            Icon::Close => line('\u{e4f6}'),
        }
    }
}

pub fn paint(p: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let (ch, fill) = icon.glyph();
    let ppp = p.ctx().pixels_per_point().max(1.0);
    let wanted = rect.height().clamp(12.0, ICON_LG).min(if rect.height() > ICON_SM { ICON_LG } else { ICON_SM });
    let size = (wanted * ppp).round() / ppp;
    let c = rect.center();
    let at = Pos2::new((c.x * ppp).round() / ppp, (c.y * ppp).round() / ppp);
    let face = if fill { "phosphor-fill" } else { "phosphor" };
    p.text(
        at,
        Align2::CENTER_CENTER,
        ch.to_string(),
        FontId::new(size, FontFamily::Name(face.into())),
        color,
    );
}

pub fn chevron(p: &egui::Painter, r: Rect, c: Color32) { paint(p, r, Icon::Chevron, c); }
pub fn copy(p: &egui::Painter, r: Rect, c: Color32) { paint(p, r, Icon::Copy, c); }
pub fn search(p: &egui::Painter, r: Rect, c: Color32) { paint(p, r, Icon::Zoom, c); }
pub fn spark(p: &egui::Painter, r: Rect, c: Color32) { paint(p, r, Icon::Effects, c); }
pub fn gear(p: &egui::Painter, r: Rect, c: Color32) { paint(p, r, Icon::Gear, c); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_its_own_glyph() {
        let tools = [
            Tool::Favorites, Tool::Arrow, Tool::Text, Tool::Callout, Tool::Shape, Tool::Stamp,
            Tool::Fill, Tool::Move, Tool::Selection, Tool::Blur, Tool::Step, Tool::Magnify,
            Tool::Spotlight, Tool::Highlight, Tool::Pen, Tool::Eraser, Tool::Crop, Tool::CutOut,
            Tool::Pixelate,
        ];
        let mut seen = std::collections::HashSet::new();
        for tool in tools {
            let (ch, _) = Icon::for_tool(tool).glyph();
            assert!(ch as u32 >= 0xE000, "glyph lives in the private-use area");
            assert!(seen.insert(ch), "two tools share a glyph");
        }
    }

    #[test]
    fn every_icon_glyph_exists_in_the_bundled_font() {
        use ab_glyph::{Font, FontVec};
        let regular = FontVec::try_from_vec(include_bytes!("../../assets/fonts/Phosphor.ttf").to_vec()).unwrap();
        let fill = FontVec::try_from_vec(include_bytes!("../../assets/fonts/Phosphor-Fill.ttf").to_vec()).unwrap();
        let icons = [
            Icon::Editor, Icon::Library, Icon::Capture, Icon::Create, Icon::Favorites,
            Icon::Arrow, Icon::Text, Icon::Callout, Icon::Shape, Icon::Stamp, Icon::Fill, Icon::Move,
            Icon::Selection, Icon::Blur, Icon::More, Icon::Step, Icon::Magnify, Icon::Spotlight,
            Icon::Marker, Icon::Pen, Icon::Eraser, Icon::Crop, Icon::CutOut, Icon::Pixelate, Icon::Copy,
            Icon::Export, Icon::Help, Icon::Gear, Icon::GearSix, Icon::Sliders, Icon::Tag, Icon::Recent,
            Icon::Effects, Icon::Zoom, Icon::Chevron, Icon::Reset, Icon::Camera, Icon::Video,
            Icon::Pencil, Icon::ArrowUp, Icon::Command, Icon::Pause, Icon::Play, Icon::Stop, Icon::Trash,
            Icon::Mic, Icon::Speaker, Icon::Close,
        ];
        for icon in icons {
            let (ch, solid) = icon.glyph();
            let font = if solid { &fill } else { &regular };
            assert_ne!(font.glyph_id(ch).0, 0, "{icon:?} is missing from the icon font");
        }
    }
}
