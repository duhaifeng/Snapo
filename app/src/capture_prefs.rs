//! Options for the capture panel. They are saved with the library and applied
//! to the picture that comes back.

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::library;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub selection: u8,
    pub effect: u8,
    pub share: u8,
    pub preview: bool,
    pub copy: bool,
    pub cursor: bool,
    pub delay_on: bool,
    pub delay_secs: u32,
    pub open_in: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CapturePrefs {
    /// 0 region (also takes the window under the pointer), 1 a chosen window, 2 full screen, 3 scrolling, 4 fixed size.
    /// Window and scrolling run on macOS only.
    pub selection: u8,
    /// 0 none, 1 border, 2 shadow, 3 torn edge.
    pub effect: u8,
    /// 0 none, 1 clipboard, 2 a folder next to the library.
    pub share: u8,
    pub preview: bool,
    pub copy: bool,
    pub cursor: bool,
    pub delay_on: bool,
    pub delay_secs: u32,
    /// 0 open the editor, 1 leave the current document alone.
    pub open_in: u8,
    /// The round magnifier beside the capture crosshair.
    #[serde(default = "magnifier_on")]
    pub magnifier: bool,
    pub presets: Vec<Preset>,
}

fn magnifier_on() -> bool {
    true
}

impl Default for CapturePrefs {
    fn default() -> Self {
        Self {
            selection: 0,
            effect: 0,
            share: 0,
            preview: true,
            copy: false,
            cursor: true,
            delay_on: false,
            delay_secs: 3,
            open_in: 0,
            magnifier: true,
            presets: Vec::new(),
        }
    }
}

/// Window (1) and scrolling (3) are macOS captures. Other systems fall back to region.
pub fn selection_for_os(selection: u8) -> u8 {
    if cfg!(target_os = "macos") || !matches!(selection, 1 | 3) {
        selection
    } else {
        0
    }
}

impl CapturePrefs {
    pub fn selection_label(&self) -> &'static str {
        match self.selection {
            1 => "Window",
            2 => "Full screen",
            3 => "Scrolling",
            4 => "Fixed size",
            _ => "Region",
        }
    }

    pub fn effect_label(&self) -> &'static str {
        match self.effect {
            1 => "Border",
            2 => "Shadow",
            3 => "Torn edge",
            _ => "None",
        }
    }

    pub fn share_label(&self) -> &'static str {
        match self.share {
            1 => "Clipboard",
            2 => "Folder",
            _ => "None",
        }
    }

    pub fn open_label(&self) -> &'static str {
        if self.open_in == 0 { "Editor" } else { "Don't open" }
    }

    pub fn load() -> Self {
        let path = library::data_dir().join("capture.json");
        let mut prefs: Self = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        prefs.selection = selection_for_os(prefs.selection);
        prefs
    }

    pub fn save(&self) {
        // Tests must not overwrite the preferences of the person running them.
        if cfg!(test) {
            return;
        }
        let path = library::data_dir().join("capture.json");
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn remember_preset(&mut self) {
        let n = self.presets.len() + 1;
        self.presets.push(Preset {
            name: format!("Preset {n}"),
            selection: self.selection,
            effect: self.effect,
            share: self.share,
            preview: self.preview,
            copy: self.copy,
            cursor: self.cursor,
            delay_on: self.delay_on,
            delay_secs: self.delay_secs,
            open_in: self.open_in,
        });
        self.save();
    }

    pub fn apply_preset(&mut self, index: usize) {
        let Some(p) = self.presets.get(index) else { return };
        self.selection = selection_for_os(p.selection);
        self.effect = p.effect;
        self.share = p.share;
        self.preview = p.preview;
        self.copy = p.copy;
        self.cursor = p.cursor;
        self.delay_on = p.delay_on;
        self.delay_secs = p.delay_secs;
        self.open_in = p.open_in;
        self.save();
    }

    pub fn decorate(&self, image: RgbaImage) -> RgbaImage {
        match self.effect {
            1 => border(image),
            2 => shadow(image),
            3 => torn(image),
            _ => image,
        }
    }

    pub fn copy_image(&self, image: &RgbaImage) {
        if let Ok(mut clip) = arboard::Clipboard::new() {
            let _ = clip.set_image(arboard::ImageData {
                width: image.width() as usize,
                height: image.height() as usize,
                bytes: std::borrow::Cow::Owned(image.as_raw().clone()),
            });
        }
    }

    pub fn save_folder(&self, image: &RgbaImage) {
        let dir = library::image_save_dir().join("shared");
        let _ = std::fs::create_dir_all(&dir);
        let name = format!("capture-{}.png", library::now_secs());
        let _ = crate::paint::save_png(image, &dir.join(name).to_string_lossy(), 1.0);
    }
}

fn border(image: RgbaImage) -> RgbaImage {
    let mut out = image;
    let w = out.width();
    let h = out.height();
    let ink = Rgba([236, 238, 239, 255]);
    for t in 0..8 {
        for x in 0..w {
            out.put_pixel(x, t, ink);
            out.put_pixel(x, h - 1 - t, ink);
        }
        for y in 0..h {
            out.put_pixel(t, y, ink);
            out.put_pixel(w - 1 - t, y, ink);
        }
    }
    out
}

fn shadow(image: RgbaImage) -> RgbaImage {
    let pad = 28u32;
    let mut out = RgbaImage::from_pixel(image.width() + pad, image.height() + pad, Rgba([0, 0, 0, 0]));
    for y in 0..image.height() {
        for x in 0..image.width() {
            let a = image.get_pixel(x, y).0[3];
            if a == 0 {
                continue;
            }
            out.put_pixel(x + 14, y + 16, Rgba([0, 0, 0, 90]));
        }
    }
    for y in 0..image.height() {
        for x in 0..image.width() {
            let src = image.get_pixel(x, y).0;
            if src[3] == 0 {
                continue;
            }
            out.put_pixel(x + 6, y + 4, Rgba(src));
        }
    }
    out
}

fn torn(mut image: RgbaImage) -> RgbaImage {
    let h = image.height();
    let w = image.width();
    let band = 22.min(h);
    for y in 0..band {
        for x in 0..w {
            let jag = ((x * 13 + y * 7) % 17) as u32;
            if y + jag < band {
                let px = image.get_pixel_mut(x, h - 1 - y);
                px.0[3] = 0;
            }
        }
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_border_paints_the_edge_and_leaves_the_middle() {
        let mut image = RgbaImage::new(80, 60);
        image.put_pixel(40, 30, Rgba([10, 20, 30, 255]));
        let prefs = CapturePrefs { effect: 1, ..CapturePrefs::default() };
        let out = prefs.decorate(image);
        assert_eq!(out.get_pixel(0, 0).0, [236, 238, 239, 255]);
        assert_eq!(out.get_pixel(40, 30).0, [10, 20, 30, 255]);
        let torn = CapturePrefs { effect: 3, ..CapturePrefs::default() }.decorate(RgbaImage::from_pixel(40, 40, Rgba([1, 2, 3, 255])));
        assert_eq!(torn.get_pixel(0, 39).0[3], 0, "the torn edge clears pixels");
        assert_eq!(torn.get_pixel(0, 0).0[3], 255, "the rest of the picture stays");
    }

    #[test]
    fn window_and_scrolling_stay_on_macos() {
        if cfg!(target_os = "macos") {
            assert_eq!(selection_for_os(1), 1);
            assert_eq!(selection_for_os(3), 3);
        } else {
            assert_eq!(selection_for_os(1), 0);
            assert_eq!(selection_for_os(3), 0);
        }
        assert_eq!(selection_for_os(0), 0);
        assert_eq!(selection_for_os(2), 2);
        assert_eq!(selection_for_os(4), 4);
    }
}
