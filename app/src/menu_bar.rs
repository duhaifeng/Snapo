//! The system menu, the background shortcut, and the resident status icon.
//! The menu and the shortcut call the same commands as the toolbar. The
//! status icon stays in the macOS menu bar and the Ubuntu top panel; its
//! menu starts a capture directly, as a single list, and can quit the app.
//! Screenshot options live in Preferences.

use std::cell::OnceCell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

pub const STATUS_REGION: &str = "tray-shot-region";
pub const STATUS_SCROLL: &str = "tray-shot-scroll";
pub const STATUS_RECORD: &str = "tray-record-region";
pub const STATUS_QUIT: &str = "tray-quit";

use crate::i18n::{t, Key};
use crate::state::App;

pub fn install(app: &mut App) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let menu = std::panic::catch_unwind(install_menu);
    let chord = app.keys.get("shot");
    let hotkey = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| register_hotkey(&chord)));
    std::panic::set_hook(previous);
    if menu.is_err() {
        app.toast("The system menu could not be installed on this thread.");
    }
    app.hotkey_live = apply_hotkey_result(&chord, hotkey, &mut app.hotkey_note);
}

/// Register `chord` with the system. Returns whether it is live, and writes the status into `note`.
pub fn sync_shot_hotkey(chord: &crate::shortcuts::Chord, note: &mut String) -> bool {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let hotkey = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| register_hotkey(chord)));
    std::panic::set_hook(previous);
    apply_hotkey_result(chord, hotkey, note)
}

fn apply_hotkey_result(
    chord: &crate::shortcuts::Chord,
    hotkey: std::thread::Result<Result<(), String>>,
    note: &mut String,
) -> bool {
    match hotkey {
        Ok(Ok(())) => {
            *note = format!("System shortcut {} is registered.", chord.label());
            true
        }
        Ok(Err(err)) => {
            *note = format!("Global shortcut unavailable ({err}).");
            false
        }
        Err(_) => {
            *note = "Global shortcut unavailable.".into();
            false
        }
    }
}

pub fn poll(app: &mut App, ctx: &egui::Context) {
    ensure_status_item(app, ctx);
    // Ubuntu delivers status-menu clicks on the GTK context. Winit does not
    // pump that context, so a short wake keeps the icon's menu live.
    // Tests call `logic` from worker threads, and GTK may only run on the main thread.
    #[cfg(all(target_os = "linux", not(test)))]
    if TRAY_ON.load(Ordering::Acquire) {
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    for id in drain_menu_ids() {
        dispatch(app, ctx, &id);
    }
    while let Ok(event) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
        if event.state == global_hotkey::HotKeyState::Pressed {
            start_shot_from_shortcut(app, ctx);
        }
    }
    poll_double_shot(app, ctx);
    // Carbon delivers the hotkey into a channel, but it does not wake this
    // loop. Without a pending timer the process sleeps until Snapo is focused
    // again, so the shortcut appears to work only while the window is active.
    if app.hotkey_live {
        let wait = if LISTEN_DOUBLE.load(Ordering::Acquire) { 40 } else { 200 };
        ctx.request_repaint_after(Duration::from_millis(wait));
    } else if app.persist {
        // Another app may hold the chord when Snapo starts at login, and the
        // system does not report when it lets go. Keep asking until it is free.
        let mut tried = HOTKEY_TRIED.lock().unwrap_or_else(|err| err.into_inner());
        if tried.is_none_or(|at| at.elapsed() >= HOTKEY_RETRY) {
            *tried = Some(Instant::now());
            // menu_bar::sync_shot_hotkey — register the screenshot chord again.
            app.hotkey_live = sync_shot_hotkey(&app.keys.get("shot"), &mut app.hotkey_note);
        }
        ctx.request_repaint_after(if app.hotkey_live { Duration::from_millis(200) } else { HOTKEY_RETRY });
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
        item("paste-image", t(Key::NewFromClipboard), None),
        item("new", t(Key::New), accel(Code::KeyN)),
        item("save", t(Key::Save), accel(Code::KeyS)),
        item("save-as", t(Key::SaveAs), None),
        item("export", t(Key::Export), accel(Code::KeyE)),
        item("copy-flat", t(Key::CopyFlattened), None),
        item("close", t(Key::Close), accel(Code::KeyW)),
    ];
    let edit = vec![
        item("undo", t(Key::Undo), accel(Code::KeyZ)),
        item("redo", t(Key::Redo), Some(Accelerator::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyZ))),
        item("cut", t(Key::Cut), accel(Code::KeyX)),
        item("copy", t(Key::Copy), accel(Code::KeyC)),
        item("paste", t(Key::Paste), accel(Code::KeyV)),
        item("duplicate", t(Key::Duplicate), accel(Code::KeyD)),
        item("delete", t(Key::Delete), None),
        item("select-all", t(Key::SelectAll), accel(Code::KeyA)),
    ];
    let view = vec![
        item("zoom-in", t(Key::ZoomIn), Some(Accelerator::new(Some(Modifiers::SUPER), Code::Equal))),
        item("zoom-out", t(Key::ZoomOut), accel(Code::Minus)),
        item("fit", t(Key::ZoomFit), accel(Code::Digit0)),
        item("actual", t(Key::ActualSize), accel(Code::Digit1)),
    ];
    let image = vec![
        item("crop", t(Key::Crop), None),
        item("resize", t(Key::ResizeCanvas), None),
        item("flip-h", t(Key::FlipH), None),
        item("flip-v", t(Key::FlipV), None),
        item("rotate", t(Key::Rotate), None),
    ];
    let tools = vec![
        item("align-left", t(Key::AlignLeft), None),
        item("align-center", t(Key::AlignCenter), None),
        item("align-right", t(Key::AlignRight), None),
        item("distribute-h", t(Key::Distribute), None),
        item("front", t(Key::BringFront), None),
        item("to-back", t(Key::SendBack), None),
        item("group", t(Key::Group), None),
        item("ungroup", t(Key::Ungroup), None),
        item("lock", t(Key::Lock), None),
    ];
    let window = vec![item("prefs", t(Key::Preferences), None)];
    let help = vec![item("about", t(Key::About), None)];
    let menu = Menu::new();
    for (title, items) in [
        (t(Key::File), file),
        (t(Key::Edit), edit),
        (t(Key::View), view),
        (t(Key::Image), image),
        (t(Key::Tools), tools),
        (t(Key::Window), window),
        (t(Key::Help), help),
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

fn poll_double_shot(app: &mut App, ctx: &egui::Context) {
    let listen = LISTEN_DOUBLE.load(Ordering::Acquire);
    let want = app.keys.get("shot").double.clone().unwrap_or_default();
    // mod_listen::sync_background — keep the background sampler in step with the screenshot shortcut.
    crate::mod_listen::sync_background(listen, &want, ctx);
    let focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
    let recording = app.settings_open || app.shortcut_edit.is_some();
    // The worker checks the front window itself. The editor loop can see unfocus
    // about a second late, which is longer than the double-tap window.
    crate::mod_listen::set_ui_front(focused);
    crate::mod_listen::set_background_active(listen && !recording);
    if !listen || recording {
        let _ = crate::mod_listen::take_fired();
        return;
    }
    // mod_listen::take_fired — the worker already saw the double tap.
    if crate::mod_listen::take_fired() {
        start_shot_from_shortcut(app, ctx);
    }
}

/// Start the screenshot shortcut. If another app is in front, leave that
/// window focused: raising Snapo would deactivate it before the picture is taken.
pub(crate) fn start_shot_from_shortcut(app: &mut App, ctx: &egui::Context) {
    // state::capture::remember_capture_front — snapshot the front app before any Focus.
    app.remember_capture_front();
    let stay_behind = !app.editor_was_front;
    app.start_still();
    ctx.request_repaint();
    // The window gallery is Snapo's own picker, so that path still comes forward.
    if stay_behind && app.gallery.is_none() {
        return;
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
}

fn register_hotkey(chord: &crate::shortcuts::Chord) -> Result<(), String> {
    if chord.is_double() {
        unregister_combo()?;
        crate::mod_listen::snapshot()?;
        LISTEN_DOUBLE.store(true, Ordering::Release);
        return Ok(());
    }
    LISTEN_DOUBLE.store(false, Ordering::Release);
    use global_hotkey::GlobalHotKeyManager;
    let hotkey = chord.to_global()?;
    let manager = if let Some(manager) = MANAGER.with(|cell| cell.get().copied()) {
        manager
    } else {
        // It stays for the life of the process, like the menu and the status icon.
        let created: &'static GlobalHotKeyManager = Box::leak(Box::new(GlobalHotKeyManager::new().map_err(|err| err.to_string())?));
        let _ = MANAGER.with(|cell| cell.set(created));
        created
    };
    let mut current = CURRENT.lock().map_err(|err| err.to_string())?;
    if let Some(prev) = *current {
        if prev == hotkey {
            return Ok(());
        }
        let _ = manager.unregister(prev);
        // If the new chord is refused, going back to the old one must register it again.
        *current = None;
    }
    manager.register(hotkey).map_err(|err| err.to_string())?;
    *current = Some(hotkey);
    Ok(())
}

fn unregister_combo() -> Result<(), String> {
    let mut current = CURRENT.lock().map_err(|err| err.to_string())?;
    if let Some(prev) = current.take() {
        if let Some(manager) = MANAGER.with(|cell| cell.get().copied()) {
            let _ = manager.unregister(prev);
        }
    }
    Ok(())
}

thread_local! {
    // On Windows the manager owns a window, which only the thread that made it may use.
    // Every caller is on the UI thread.
    static MANAGER: OnceCell<&'static global_hotkey::GlobalHotKeyManager> = const { OnceCell::new() };
}
static CURRENT: Mutex<Option<global_hotkey::hotkey::HotKey>> = Mutex::new(None);
static LISTEN_DOUBLE: AtomicBool = AtomicBool::new(false);
static HOTKEY_TRIED: Mutex<Option<Instant>> = Mutex::new(None);
const HOTKEY_RETRY: Duration = Duration::from_secs(3);
static MENU_QUEUE: Mutex<VecDeque<MenuEvent>> = Mutex::new(VecDeque::new());
static MENU_HANDLER: AtomicBool = AtomicBool::new(false);
static TRAY_ON: AtomicBool = AtomicBool::new(false);
static STATUS_TRIED: AtomicBool = AtomicBool::new(false);

fn dispatch(app: &mut App, ctx: &egui::Context, id: &str) {
    match id {
        STATUS_REGION | STATUS_SCROLL | STATUS_RECORD => {
            // The capture prompt on Ubuntu only appears for the focused app,
            // and the shot itself waits until this window has left the screen.
            // state::capture::remember_capture_front — snapshot the front app before this Focus.
            app.remember_capture_front();
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            if app.start_status_capture(id) {
                ctx.request_repaint();
            }
        }
        STATUS_QUIT => {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        "copy-flat" => app.copy_all(ctx),
        other => app.perform(other),
    }
}

fn drain_menu_ids() -> Vec<String> {
    if MENU_HANDLER.load(Ordering::Acquire) {
        let mut queue = MENU_QUEUE.lock().unwrap_or_else(|err| err.into_inner());
        queue.drain(..).map(|event| event.id.0).collect()
    } else {
        let mut ids = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            ids.push(event.id.0);
        }
        ids
    }
}

fn arm_menu_handler(ctx: egui::Context) {
    if MENU_HANDLER.swap(true, Ordering::AcqRel) {
        return;
    }
    // A handler replaces the channel. Poll reads the queue instead, and the
    // repaint wakes winit so a click is not stuck until the next keypress.
    MenuEvent::set_event_handler(Some(move |event| {
        if let Ok(mut queue) = MENU_QUEUE.lock() {
            queue.push_back(event);
        }
        ctx.request_repaint();
    }));
}

fn ensure_status_item(app: &mut App, ctx: &egui::Context) {
    // The status item is created once the window is already on the run loop.
    // Doing it during application startup leaves the button off the menu bar.
    if !app.persist || app.frames < 3 || TRAY_ON.load(Ordering::Acquire) || STATUS_TRIED.swap(true, Ordering::AcqRel) {
        return;
    }
    let ctx = ctx.clone();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let tray = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| install_status_item(ctx)));
    std::panic::set_hook(previous);
    if let Err(_) | Ok(Err(_)) = tray.as_ref() {
        app.toast("The menu bar icon could not be installed. On Ubuntu install libayatana-appindicator3-1 and restart Snapo.");
    }
}

fn install_status_item(ctx: egui::Context) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    gtk::init().map_err(|err| err.to_string())?;
    arm_menu_handler(ctx);
    let region = item(STATUS_REGION, t(Key::CaptureRegion), None);
    let record = item(STATUS_RECORD, t(Key::RecordRegion), None);
    let quit = item(STATUS_QUIT, t(Key::Quit), None);
    let sep = PredefinedMenuItem::separator();
    #[cfg(target_os = "macos")]
    let scroll = item(STATUS_SCROLL, t(Key::CaptureScroll), None);
    let menu = Menu::new();
    menu.append(&region).map_err(|err| err.to_string())?;
    #[cfg(target_os = "macos")]
    menu.append(&scroll).map_err(|err| err.to_string())?;
    menu.append(&record).map_err(|err| err.to_string())?;
    menu.append(&sep).map_err(|err| err.to_string())?;
    menu.append(&quit).map_err(|err| err.to_string())?;
    // The Windows taskbar can be light, where the white glyph would vanish. The colour tile reads on both.
    let (rgba, side) = if cfg!(windows) { crate::brand::icon_rgba_inset(64, 1.0) } else { crate::brand::tray_icon_rgba(128) };
    let icon = tray_icon::Icon::from_rgba(rgba, side, side).map_err(|err| err.to_string())?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_id("snapo")
        .with_tooltip("Snapo")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(true);
    // A template follows the menu bar: black on a light bar, white on a dark one.
    #[cfg(target_os = "macos")]
    let tray = tray.with_icon_as_template(true);
    let tray = tray.build().map_err(|err| err.to_string())?;
    // Dropping the icon removes it. It stays for the life of the process.
    std::mem::forget(tray);
    std::mem::forget(region);
    #[cfg(target_os = "macos")]
    std::mem::forget(scroll);
    std::mem::forget(record);
    std::mem::forget(sep);
    std::mem::forget(quit);
    TRAY_ON.store(true, Ordering::Release);
    Ok(())
}
