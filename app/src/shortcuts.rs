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
}

impl Chord {
    fn plain(key: &str) -> Self {
        Self { command: false, shift: false, alt: false, key: key.into() }
    }

    fn command(key: &str) -> Self {
        Self { command: true, shift: false, alt: false, key: key.into() }
    }

    fn command_shift(key: &str) -> Self {
        Self { command: true, shift: true, alt: false, key: key.into() }
    }

    fn alt(key: &str) -> Self {
        Self { command: false, shift: false, alt: true, key: key.into() }
    }

    /// One keycap per modifier, then the key itself.
    pub fn parts(&self) -> Vec<String> {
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

    pub fn hit(&self, ctx: &egui::Context, id: &str) -> bool {
        self.get(id).hit(ctx)
    }

    pub fn assign(&mut self, id: &str, chord: Chord) -> Result<(), String> {
        if chord.key.is_empty() {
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
                assert!(keys.hit(ui.ctx(), "new"), "mods {:?}", ui.input(|i| i.modifiers));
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
}
