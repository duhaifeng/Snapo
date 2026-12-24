//! Shortcuts the settings panel can change. Defaults match the keys the editor
//! already used. The screenshot chord is also the global hotkey.

use serde::{Deserialize, Serialize};

use crate::i18n::{self, t, Key};
use crate::model::Tool;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String,
    /// When set, this binding is a double tap of that modifier, not a combination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double: Option<String>,
}

impl Chord {
    fn combo(command: bool, shift: bool, alt: bool, key: &str) -> Self {
        Self { command, shift, alt, key: key.into(), double: None }
    }

    fn plain(key: &str) -> Self {
        Self::combo(false, false, false, key)
    }

    fn command(key: &str) -> Self {
        Self::combo(true, false, false, key)
    }

    fn command_shift(key: &str) -> Self {
        Self::combo(true, true, false, key)
    }

    fn alt(key: &str) -> Self {
        Self::combo(false, false, true, key)
    }

    pub fn double(modifier: &str) -> Self {
        Self { command: false, shift: false, alt: false, key: String::new(), double: Some(modifier.into()) }
    }

    pub fn is_double(&self) -> bool {
        self.double.is_some()
    }

    pub fn matches_double(&self, fired: Option<&str>) -> bool {
        matches!((self.double.as_deref(), fired), (Some(want), Some(got)) if want == got)
    }

    /// One keycap per modifier, then the key itself.
    pub fn parts(&self) -> Vec<String> {
        if let Some(modifier) = &self.double {
            let name = tap_label(modifier);
            return vec![name.clone(), name];
        }
        let mut parts = Vec::new();
        if self.command {
            parts.push(if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" }.to_string());
        }
        if self.alt {
            parts.push(if cfg!(target_os = "macos") { "Opt" } else { "Alt" }.to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        parts.push(self.key.clone());
        parts
    }

    pub fn label(&self) -> String {
        self.parts().join(" ")
    }

    pub fn hit(&self, ctx: &egui::Context) -> bool {
        if self.double.is_some() {
            return false;
        }
        let Some(key) = egui_key(&self.key) else {
            return false;
        };
        ctx.input(|i| {
            let pressed = i.key_pressed(key) || (self.key == "=" && i.key_pressed(egui::Key::Plus));
            pressed && i.modifiers.command == self.command && i.modifiers.shift == self.shift && i.modifiers.alt == self.alt
        })
    }

    pub fn to_global(&self) -> Result<global_hotkey::hotkey::HotKey, String> {
        use global_hotkey::hotkey::{Code, HotKey, Modifiers};
        if let Some(modifier) = &self.double {
            return Err(format!("double tap {modifier}"));
        }
        let code: Code = code_token(&self.key)?.parse().map_err(|_| format!("unsupported key {}", self.key))?;
        let mut mods = Modifiers::empty();
        if self.command {
            mods |= global_hotkey::hotkey::CMD_OR_CTRL;
        }
        if self.shift {
            mods |= Modifiers::SHIFT;
        }
        if self.alt {
            mods |= Modifiers::ALT;
        }
        let mods = if mods.is_empty() { None } else { Some(mods) };
        Ok(HotKey::new(mods, code))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Binding {
    pub id: String,
    pub chord: Chord,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shortcuts {
    pub bindings: Vec<Binding>,
}

impl Default for Shortcuts {
    fn default() -> Self {
        let rows = [
            ("shot", Chord::alt("A")),
            ("new", Chord::command("N")),
            ("save", Chord::command("S")),
            ("close", Chord::command("W")),
            ("export", Chord::command("E")),
            ("undo", Chord::command("Z")),
            ("redo", Chord::command_shift("Z")),
            ("redo-y", Chord::command("Y")),
            ("copy", Chord::command("C")),
            ("paste", Chord::command("V")),
            ("duplicate", Chord::command("D")),
            ("select-all", Chord::command("A")),
            ("zoom-in", Chord::command("=")),
            ("zoom-out", Chord::command("-")),
            ("fit", Chord::command("0")),
            ("actual", Chord::command("1")),
            ("tool-arrow", Chord::plain("A")),
            ("tool-text", Chord::plain("T")),
            ("tool-callout", Chord::plain("C")),
            ("tool-shape", Chord::plain("S")),
            ("tool-move", Chord::plain("V")),
            ("tool-blur", Chord::plain("B")),
            ("tool-pen", Chord::plain("P")),
            ("tool-eraser", Chord::plain("E")),
            ("tool-fill", Chord::plain("G")),
            ("tool-selection", Chord::plain("M")),
        ];
        Self {
            bindings: rows
                .into_iter()
                .map(|(id, chord)| Binding { id: id.into(), chord })
                .collect(),
        }
    }
}

impl Shortcuts {
    pub fn get(&self, id: &str) -> Chord {
        self.bindings
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.chord.clone())
            .unwrap_or_else(|| Chord::plain(""))
    }

    pub fn hit(&self, ctx: &egui::Context, id: &str, fired: Option<&str>) -> bool {
        let chord = self.get(id);
        chord.matches_double(fired) || chord.hit(ctx)
    }

    pub fn assign(&mut self, id: &str, chord: Chord) -> Result<(), String> {
        if chord.double.is_none() && chord.key.is_empty() {
            return Err(t(Key::PressKeys).into());
        }
        if let Some(other) = self.bindings.iter().find(|b| b.id != id && b.chord == chord) {
            let who = binding_label(&other.id);
            return Err(match i18n::lang() {
                i18n::Lang::Zh => format!("{} 已被「{who}」使用", chord.label()),
                i18n::Lang::En => format!("{} is already used by {who}.", chord.label()),
            });
        }
        let Some(slot) = self.bindings.iter_mut().find(|b| b.id == id) else {
            return Err(id.into());
        };
        slot.chord = chord;
        Ok(())
    }

    pub fn tool_hint(&self, tool: Tool) -> String {
        let id = match tool {
            Tool::Arrow => "tool-arrow",
            Tool::Text => "tool-text",
            Tool::Callout => "tool-callout",
            Tool::Shape => "tool-shape",
            Tool::Move => "tool-move",
            Tool::Blur => "tool-blur",
            Tool::Pen => "tool-pen",
            Tool::Eraser => "tool-eraser",
            Tool::Fill => "tool-fill",
            Tool::Selection => "tool-selection",
            _ => return tool.shortcut().to_string(),
        };
        self.get(id).label()
    }
}

pub fn binding_label(id: &str) -> String {
    let key = match id {
        "shot" => Key::Shot,
        "new" => Key::New,
        "save" => Key::Save,
        "close" => Key::Close,
        "export" => Key::Export,
        "undo" => Key::Undo,
        "redo" => Key::Redo,
        "redo-y" => return format!("{} · 2", t(Key::Redo)),
        "copy" => Key::Copy,
        "paste" => Key::Paste,
        "duplicate" => Key::Duplicate,
        "select-all" => Key::SelectAll,
        "zoom-in" => Key::ZoomIn,
        "zoom-out" => Key::ZoomOut,
        "fit" => Key::ZoomFit,
        "actual" => Key::ActualSize,
        "tool-arrow" => return Tool::Arrow.label().into(),
        "tool-text" => return Tool::Text.label().into(),
        "tool-callout" => return Tool::Callout.label().into(),
        "tool-shape" => return Tool::Shape.label().into(),
        "tool-move" => return Tool::Move.label().into(),
        "tool-blur" => return Tool::Blur.label().into(),
        "tool-pen" => return Tool::Pen.label().into(),
        "tool-eraser" => return Tool::Eraser.label().into(),
        "tool-fill" => return Tool::Fill.label().into(),
        "tool-selection" => return Tool::Selection.label().into(),
        _ => return id.into(),
    };
    t(key).into()
}

pub fn canonical(key: egui::Key) -> Option<String> {
    let name = match key {
        egui::Key::Equals | egui::Key::Plus => "=",
        egui::Key::Minus => "-",
        other => {
            let name = other.name();
            if name.len() == 1 && name.chars().all(|ch| ch.is_ascii_alphanumeric()) {
                name
            } else {
                return None;
            }
        }
    };
    Some(name.to_string())
}

/// Two presses of the same modifier must land inside this window.
pub const TAP_WINDOW: f64 = 0.4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModsDown {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub cmd: bool,
}

impl ModsDown {
    pub fn from_egui(modifiers: egui::Modifiers) -> Self {
        Self {
            shift: modifiers.shift,
            alt: modifiers.alt,
            ctrl: modifiers.ctrl,
            cmd: cfg!(target_os = "macos") && modifiers.mac_cmd,
        }
    }

    fn any(self) -> bool {
        self.shift || self.alt || self.ctrl || self.cmd
    }

    fn sole(self) -> Option<&'static str> {
        match (self.shift, self.alt, self.ctrl, self.cmd) {
            (true, false, false, false) => Some("Shift"),
            (false, true, false, false) => Some("Alt"),
            (false, false, true, false) => Some("Ctrl"),
            (false, false, false, true) => Some("Cmd"),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TapWatch {
    prev: ModsDown,
    first: Option<(&'static str, f64)>,
    released: bool,
    fired: Option<&'static str>,
}

impl Default for TapWatch {
    fn default() -> Self {
        Self::new()
    }
}

impl TapWatch {
    pub const fn new() -> Self {
        Self {
            prev: ModsDown { shift: false, alt: false, ctrl: false, cmd: false },
            first: None,
            released: false,
            fired: None,
        }
    }

    pub fn observe(&mut self, time: f64, now: ModsDown, other_key: bool) {
        self.fired = None;
        if self.first.is_some_and(|(_, at)| time - at > TAP_WINDOW) {
            self.first = None;
            self.released = false;
        }
        if other_key || (now.any() && now.sole().is_none()) {
            self.first = None;
            self.released = false;
            self.prev = now;
            return;
        }
        let prev_sole = if self.prev.any() { self.prev.sole() } else { None };
        if prev_sole.is_none() && !self.prev.any() {
            if let Some(name) = now.sole() {
                if self.released && self.first.is_some_and(|(first, at)| first == name && time - at <= TAP_WINDOW) {
                    self.fired = Some(name);
                    self.first = None;
                    self.released = false;
                    self.prev = now;
                    return;
                }
                self.first = Some((name, time));
                self.released = false;
            }
        }
        if prev_sole.is_some() && !now.any() && self.first.map(|(name, _)| name) == prev_sole {
            self.released = true;
        }
        self.prev = now;
    }

    pub fn fired(&self) -> Option<&'static str> {
        self.fired
    }

    pub fn waiting(&self) -> bool {
        self.first.is_some()
    }
}

fn tap_label(modifier: &str) -> String {
    match modifier {
        "Alt" if cfg!(target_os = "macos") => "Opt".into(),
        "Cmd" if !cfg!(target_os = "macos") => "Ctrl".into(),
        other => other.into(),
    }
}

fn egui_key(name: &str) -> Option<egui::Key> {
    match name {
        "=" => Some(egui::Key::Equals),
        "-" => Some(egui::Key::Minus),
        other => egui::Key::from_name(other),
    }
}

fn code_token(name: &str) -> Result<String, String> {
    if name == "=" {
        Ok("Equal".into())
    } else if name == "-" {
        Ok("Minus".into())
    } else if name.len() == 1 && name.chars().all(|ch| ch.is_ascii_alphabetic()) {
        Ok(format!("Key{name}"))
    } else if name.len() == 1 && name.chars().all(|ch| ch.is_ascii_digit()) {
        Ok(format!("Digit{name}"))
    } else {
        Err(format!("unsupported key {name}"))
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    accent: u8,
    shortcuts: Shortcuts,
}

pub fn load() -> (u8, Shortcuts) {
    let path = crate::library::data_dir().join("settings.json");
    let mut keys = Shortcuts::default();
    let mut accent = 0u8;
    if let Ok(bytes) = std::fs::read(path) {
        if let Ok(saved) = serde_json::from_slice::<Saved>(&bytes) {
            accent = saved.accent;
            for binding in saved.shortcuts.bindings {
                if let Some(slot) = keys.bindings.iter_mut().find(|b| b.id == binding.id) {
                    slot.chord = binding.chord;
                }
            }
        }
    }
    (accent, keys)
}

pub fn save(accent: u8, keys: &Shortcuts) {
    let path = crate::library::data_dir().join("settings.json");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let saved = Saved { accent, shortcuts: keys.clone() };
    if let Ok(text) = serde_json::to_string_pretty(&saved) {
        let _ = std::fs::write(path, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_screenshot_is_alt_a() {
        let keys = Shortcuts::default();
        let shot = keys.get("shot");
        assert!(!shot.command && !shot.shift && shot.alt && shot.key == "A");
        assert!(shot.label().ends_with('A'));
    }

    #[test]
    fn command_n_is_the_new_shortcut() {
        use egui::{Context, Event, Key, Modifiers, RawInput};
        let ctx = Context::default();
        let keys = Shortcuts::default();
        let modifiers = Modifiers { command: true, ..Default::default() };
        let events = vec![
            Event::ModifiersChanged(modifiers),
            Event::Key {
                key: Key::N,
                physical_key: Some(Key::N),
                pressed: true,
                repeat: false,
                modifiers,
            },
        ];
        let mut output = ctx.run_ui(
            RawInput { events, time: Some(1.0), ..Default::default() },
            |ui| {
                assert!(keys.hit(ui.ctx(), "new", None), "mods {:?}", ui.input(|i| i.modifiers));
            },
        );
        output.textures_delta.clear();
    }

    #[test]
    fn a_shortcut_cannot_copy_another() {
        let mut keys = Shortcuts::default();
        let save = keys.get("save");
        let err = keys.assign("shot", save).unwrap_err();
        assert!(err.contains("Save"), "{err}");
    }

    #[test]
    fn a_double_shift_labels_as_two_shift_keys() {
        let chord = Chord::double("Shift");
        assert_eq!(chord.parts(), vec!["Shift".to_string(), "Shift".to_string()]);
        assert_eq!(chord.label(), "Shift Shift");
    }

    #[test]
    fn a_double_tap_can_be_assigned() {
        let mut keys = Shortcuts::default();
        keys.assign("shot", Chord::double("Shift")).unwrap();
        let shot = keys.get("shot");
        assert_eq!(shot.double.as_deref(), Some("Shift"));
        assert_eq!(shot.label(), "Shift Shift");
    }

    #[test]
    fn a_double_tap_cannot_copy_another() {
        let mut keys = Shortcuts::default();
        keys.assign("undo", Chord::double("Alt")).unwrap();
        let err = keys.assign("shot", Chord::double("Alt")).unwrap_err();
        assert!(err.contains("Undo") || err.contains("撤销"), "{err}");
    }

    #[test]
    fn an_old_combination_still_loads_without_double() {
        let raw = r#"{"command":false,"shift":false,"alt":true,"key":"A"}"#;
        let chord: Chord = serde_json::from_str(raw).unwrap();
        assert!(chord.double.is_none());
        assert!(chord.alt && chord.key == "A");
    }

    #[test]
    fn a_double_tap_is_not_a_system_combination() {
        let err = Chord::double("Shift").to_global().unwrap_err();
        assert!(err.contains("double") || err.contains("Shift"), "{err}");
    }

    fn shift_down() -> ModsDown {
        ModsDown { shift: true, ..ModsDown::default() }
    }

    #[test]
    fn two_shift_presses_complete_a_double_tap() {
        let mut watch = TapWatch::default();
        watch.observe(0.00, shift_down(), false);
        watch.observe(0.05, ModsDown::default(), false);
        watch.observe(0.20, shift_down(), false);
        assert_eq!(watch.fired(), Some("Shift"));
    }

    #[test]
    fn shift_then_a_letter_is_not_a_double_tap() {
        let mut watch = TapWatch::default();
        watch.observe(0.00, shift_down(), false);
        watch.observe(0.05, shift_down(), true);
        watch.observe(0.10, ModsDown::default(), false);
        watch.observe(0.20, shift_down(), false);
        assert_eq!(watch.fired(), None);
    }

    #[test]
    fn a_late_second_shift_does_not_fire() {
        let mut watch = TapWatch::default();
        watch.observe(0.00, shift_down(), false);
        watch.observe(0.05, ModsDown::default(), false);
        watch.observe(0.50, shift_down(), false);
        assert_eq!(watch.fired(), None);
    }

    #[test]
    fn a_one_second_poll_misses_a_double_shift() {
        let mut watch = TapWatch::default();
        // The taps happen between two slow samples, so both keys look up.
        watch.observe(0.00, ModsDown::default(), false);
        watch.observe(1.00, ModsDown::default(), false);
        assert_eq!(watch.fired(), None);
    }

    #[test]
    fn left_then_right_shift_counts_as_one_modifier() {
        let mut watch = TapWatch::default();
        watch.observe(0.00, shift_down(), false);
        watch.observe(0.04, ModsDown::default(), false);
        watch.observe(0.18, shift_down(), false);
        assert_eq!(watch.fired(), Some("Shift"));
        assert!(Chord::double("Shift").matches_double(watch.fired()));
    }
}
