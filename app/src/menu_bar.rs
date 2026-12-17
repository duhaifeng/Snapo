//! The system menu and the background shortcut. Both call the same commands
//! as the toolbar. If the operating system refuses the shortcut, the Capture
//! panel says so.

use std::sync::OnceLock;

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, Submenu};

use crate::state::App;

pub fn install(app: &mut App) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let menu = std::panic::catch_unwind(install_menu);
    let hotkey = std::panic::catch_unwind(register_hotkey);
    std::panic::set_hook(previous);
    if menu.is_err() {
        app.toast("The system menu could not be installed on this thread.");
    }
    app.hotkey_note = match hotkey {
        Ok(Ok(())) => "System shortcut Cmd/Ctrl Shift S is registered.".into(),
        Ok(Err(err)) => format!("macOS is blocking the global shortcut ({err}). Open System Settings, Privacy & Security, Accessibility, allow Snapo, then restart."),
        Err(_) => "macOS is blocking the global shortcut. Open System Settings, Privacy & Security, Accessibility, allow Snapo, then restart.".into(),
    };
}

pub fn poll(app: &mut App, ctx: &egui::Context) {
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        let id = event.id.0;
        if id == "copy-flat" {
            app.copy_all(ctx);
        } else {
            app.perform(&id);
        }
    }
    while let Ok(event) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
        if event.state == global_hotkey::HotKeyState::Pressed {
            app.capture_open = !app.capture_open;
            if app.capture_open {
                app.capture_pin = true;
                app.capture_just_opened = true;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }
    if app.hotkey_note.starts_with("System shortcut Cmd") && !ctx.input(|i| i.focused) {
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

fn accel(code: Code) -> Option<Accelerator> {
    Some(Accelerator::new(Some(Modifiers::SUPER), code))
}

fn item(id: &str, text: &str, shortcut: Option<Accelerator>) -> MenuItem {
    MenuItem::with_id(id, text, true, shortcut)
}

fn install_menu() {
    let file = vec![
        item("paste-image", "New from Clipboard", None),
        item("new", "New", accel(Code::KeyN)),
        item("save", "Save", accel(Code::KeyS)),
        item("save-as", "Save As", None),
        item("export", "Export", accel(Code::KeyE)),
        item("copy-flat", "Copy Flattened", None),
        item("close", "Close", accel(Code::KeyW)),
    ];
    let edit = vec![
        item("undo", "Undo", accel(Code::KeyZ)),
        item("redo", "Redo", Some(Accelerator::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyZ))),
        item("cut", "Cut", accel(Code::KeyX)),
        item("copy", "Copy", accel(Code::KeyC)),
        item("paste", "Paste", accel(Code::KeyV)),
        item("duplicate", "Duplicate", accel(Code::KeyD)),
        item("delete", "Delete", None),
        item("select-all", "Select All", accel(Code::KeyA)),
    ];
    let view = vec![
        item("zoom-in", "Zoom In", Some(Accelerator::new(Some(Modifiers::SUPER), Code::Equal))),
        item("zoom-out", "Zoom Out", accel(Code::Minus)),
        item("fit", "Zoom to Fit", accel(Code::Digit0)),
        item("actual", "Actual Size", accel(Code::Digit1)),
    ];
    let image = vec![
        item("crop", "Crop", None),
        item("resize", "Resize Canvas", None),
        item("flip-h", "Flip Horizontal", None),
        item("flip-v", "Flip Vertical", None),
        item("rotate", "Rotate", None),
    ];
    let tools = vec![
        item("align-left", "Align Left", None),
        item("align-center", "Align Center", None),
        item("align-right", "Align Right", None),
        item("distribute-h", "Distribute", None),
        item("front", "Bring to Front", None),
        item("to-back", "Send to Back", None),
        item("group", "Group", None),
        item("ungroup", "Ungroup", None),
        item("lock", "Lock", None),
    ];
    let window = vec![item("prefs", "Preferences", None)];
    let help = vec![item("about", "About Snapo", None)];
    let menu = Menu::new();
    for (title, items) in [
        ("File", file),
        ("Edit", edit),
        ("View", view),
        ("Image", image),
        ("Tools", tools),
        ("Window", window),
        ("Help", help),
    ] {
        let refs: Vec<&dyn muda::IsMenuItem> = items.iter().map(|it| it as _).collect();
        if let Ok(sub) = Submenu::with_items(title, true, &refs) {
            let _ = menu.append(&sub);
            std::mem::forget(sub);
        }
        std::mem::forget(items);
    }
    #[cfg(target_os = "macos")]
    menu.init_for_nsapp();
    std::mem::forget(menu);
}

fn register_hotkey() -> Result<(), String> {
    use global_hotkey::hotkey::{Code as HotCode, HotKey, Modifiers as HotMods};
    use global_hotkey::GlobalHotKeyManager;
    let manager = GlobalHotKeyManager::new().map_err(|err| err.to_string())?;
    let hotkey = HotKey::new(Some(HotMods::META | HotMods::SHIFT), HotCode::KeyS);
    manager.register(hotkey).map_err(|err| err.to_string())?;
    let _ = MANAGER.set(manager);
    Ok(())
}

static MANAGER: OnceLock<global_hotkey::GlobalHotKeyManager> = OnceLock::new();
