//! Options for the capture panel. They are saved with the library and applied
//! to the picture that comes back.

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::library;

/// A list of choices, kept in capture.json as numbers. A number this build does not
/// know reads as the first choice.
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $first:ident = $zero:literal $first_label:literal, $($item:ident = $n:literal $label:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(from = "u8", into = "u8")]
        pub enum $name {
            #[default]
            $first = $zero,
            $($item = $n),+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[Self::$first, $(Self::$item),+];

            pub fn label(self) -> &'static str {
                match self {
                    Self::$first => $first_label,
                    $(Self::$item => $label),+
                }
            }
        }

        impl From<u8> for $name {
            fn from(n: u8) -> Self {
                match n {
                    $($n => Self::$item,)+
                    _ => Self::$first,
                }
            }
        }

        impl From<$name> for u8 {
            fn from(choice: $name) -> u8 {
                choice as u8
            }
        }
    };
}

choices! {
    /// What a still takes. Region also takes the window under the pointer.
    /// Window and scrolling run on macOS only.
    ShotMode {
        Region = 0 "Region",
        Window = 1 "Window",
        FullScreen = 2 "Full screen",
        Scrolling = 3 "Scrolling",
        FixedSize = 4 "Fixed size",
    }
}

choices! {
    ShotEffect {
        None = 0 "None",
        Border = 1 "Border",
        Shadow = 2 "Shadow",
        TornEdge = 3 "Torn edge",
    }
}

choices! {
    /// Folder is one next to the library.
    ShareTo {
        None = 0 "None",
        Clipboard = 1 "Clipboard",
        Folder = 2 "Folder",
    }
}

choices! {
    /// Nowhere leaves the current document alone.
    OpenIn {
        Editor = 0 "Editor",
        Nowhere = 1 "Don't open",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub selection: ShotMode,
    pub effect: ShotEffect,
    pub share: ShareTo,
    pub preview: bool,
    pub copy: bool,
    pub cursor: bool,
    pub delay_on: bool,
    pub delay_secs: u32,
    pub open_in: OpenIn,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CapturePrefs {
    pub selection: ShotMode,
    pub effect: ShotEffect,
    pub share: ShareTo,
    pub preview: bool,
    pub copy: bool,
    pub cursor: bool,
    pub delay_on: bool,
    pub delay_secs: u32,
    pub open_in: OpenIn,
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
            selection: ShotMode::Region,
            effect: ShotEffect::None,
            share: ShareTo::None,
            preview: true,
            copy: false,
            cursor: true,
            delay_on: false,
            delay_secs: 3,
            open_in: OpenIn::Editor,
            magnifier: true,
            presets: Vec::new(),
        }
    }
}

/// Window and scrolling are macOS captures. Other systems fall back to region.
pub fn selection_for_os(selection: ShotMode) -> ShotMode {
    if cfg!(target_os = "macos") || !matches!(selection, ShotMode::Window | ShotMode::Scrolling) {
        selection
    } else {
        ShotMode::Region
    }
}

impl CapturePrefs {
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
            ShotEffect::Border => border(image),
            ShotEffect::Shadow => shadow(image),
            ShotEffect::TornEdge => torn(image),
            ShotEffect::None => image,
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
        let prefs = CapturePrefs { effect: ShotEffect::Border, ..CapturePrefs::default() };
        let out = prefs.decorate(image);
        assert_eq!(out.get_pixel(0, 0).0, [236, 238, 239, 255]);
        assert_eq!(out.get_pixel(40, 30).0, [10, 20, 30, 255]);
        let torn = CapturePrefs { effect: ShotEffect::TornEdge, ..CapturePrefs::default() }.decorate(RgbaImage::from_pixel(40, 40, Rgba([1, 2, 3, 255])));
        assert_eq!(torn.get_pixel(0, 39).0[3], 0, "the torn edge clears pixels");
        assert_eq!(torn.get_pixel(0, 0).0[3], 255, "the rest of the picture stays");
    }

    /// capture.json as earlier versions wrote it, with every choice away from its default.
    const SAVED: &str = r#"{
        "selection": 4, "effect": 3, "share": 2, "preview": false, "copy": true, "cursor": false,
        "delay_on": true, "delay_secs": 5, "open_in": 1, "magnifier": false,
        "presets": [{
            "name": "Preset 1", "selection": 2, "effect": 1, "share": 1, "preview": true, "copy": false,
            "cursor": true, "delay_on": false, "delay_secs": 3, "open_in": 1
        }]
    }"#;

    #[test]
    fn saved_options_keep_their_numbers() {
        let prefs: CapturePrefs = serde_json::from_str(SAVED).unwrap();
        let old: serde_json::Value = serde_json::from_str(SAVED).unwrap();
        assert_eq!(serde_json::to_value(&prefs).unwrap(), old, "an older build still reads the file");
        assert_eq!((prefs.selection, prefs.effect), (ShotMode::FixedSize, ShotEffect::TornEdge));
        assert_eq!((prefs.share, prefs.open_in), (ShareTo::Folder, OpenIn::Nowhere));
        assert_eq!(prefs.presets[0].selection, ShotMode::FullScreen);
    }

    #[test]
    fn a_number_this_build_does_not_know_reads_as_the_default() {
        let newer = SAVED.replace("\"selection\": 4, \"effect\": 3", "\"selection\": 9, \"effect\": 9");
        let prefs: CapturePrefs = serde_json::from_str(&newer).unwrap();
        assert_eq!((prefs.selection, prefs.effect), (ShotMode::Region, ShotEffect::None));
        assert_eq!(prefs.share, ShareTo::Folder, "the rest of the file is kept");
    }

    #[test]
    fn window_and_scrolling_stay_on_macos() {
        for &mode in ShotMode::ALL {
            let mac_only = matches!(mode, ShotMode::Window | ShotMode::Scrolling);
            let kept = cfg!(target_os = "macos") || !mac_only;
            assert_eq!(selection_for_os(mode), if kept { mode } else { ShotMode::Region });
        }
    }
}
