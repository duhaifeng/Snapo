//! Reads whether Shift, Alt, Ctrl or Cmd is down, even while another app is in front.
//! Combination screenshot shortcuts still use the system hotkey. This path is only
//! for a double tap, which that hotkey cannot register.
//!
//! The editor loop can sleep for about a second while Snapo is in the background,
//! which is longer than the double-tap window. A worker thread samples the keys.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::shortcuts::{ModsDown, TapWatch};

static LISTEN_ON: AtomicBool = AtomicBool::new(false);
static FIRED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static WANT: Mutex<String> = Mutex::new(String::new());
static CTX: OnceLock<Mutex<Option<egui::Context>>> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();
static THREAD: OnceLock<()> = OnceLock::new();
static SNAPSHOT: Mutex<()> = Mutex::new(());
static UI_FRONT: AtomicBool = AtomicBool::new(true);

/// True while Escape is held, even if another app is in front.
pub fn escape_down() -> bool {
    hid_down_escape()
}

/// True while Enter is held, even if another app is in front.
pub fn enter_down() -> bool {
    hid_down_enter()
}

fn hid_down_escape() -> bool {
    #[cfg(test)]
    {
        false
    }
    #[cfg(all(not(test), target_os = "macos"))]
    {
        mac_down(0x35)
    }
    #[cfg(all(not(test), windows))]
    {
        unsafe { GetAsyncKeyState(0x1B) < 0 }
    }
    #[cfg(all(not(test), target_os = "linux"))]
    {
        linux_sym_down(0xff1b)
    }
    #[cfg(all(not(test), not(any(target_os = "macos", windows, target_os = "linux"))))]
    {
        false
    }
}

fn hid_down_enter() -> bool {
    #[cfg(test)]
    {
        false
    }
    #[cfg(all(not(test), target_os = "macos"))]
    {
        mac_down(0x24) || mac_down(0x4C)
    }
    #[cfg(all(not(test), windows))]
    {
        unsafe { GetAsyncKeyState(0x0D) < 0 }
    }
    #[cfg(all(not(test), target_os = "linux"))]
    {
        linux_sym_down(0xff0d) || linux_sym_down(0xff8d)
    }
    #[cfg(all(not(test), not(any(target_os = "macos", windows, target_os = "linux"))))]
    {
        false
    }
}

/// Current modifier keys, and whether any other key is down.
pub fn snapshot() -> Result<(ModsDown, bool), String> {
    let _guard = SNAPSHOT.lock().unwrap_or_else(|err| err.into_inner());
    snapshot_locked()
}

fn snapshot_locked() -> Result<(ModsDown, bool), String> {
    #[cfg(test)]
    {
        Err("tests do not listen for global keys.".into())
    }
    #[cfg(all(not(test), target_os = "linux"))]
    {
        linux_snapshot()
    }
    #[cfg(all(not(test), target_os = "macos"))]
    {
        macos_snapshot()
    }
    #[cfg(all(not(test), windows))]
    {
        // 调用 win.rs keys_down
        Ok(crate::win::keys_down())
    }
}

#[cfg(all(not(test), windows))]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

/// Keep a background sampler running while the screenshot shortcut is a double tap.
pub fn sync_background(listen: bool, want: &str, ctx: &egui::Context) {
    LISTEN_ON.store(listen, Ordering::Release);
    if let Ok(mut slot) = WANT.lock() {
        *slot = want.to_string();
    }
    let slot = CTX.get_or_init(|| Mutex::new(None));
    if let Ok(mut current) = slot.lock() {
        *current = Some(ctx.clone());
    }
    if listen {
        start_thread();
    } else {
        FIRED.store(false, Ordering::Release);
    }
}

/// Tell the sampler whether shortcut recording should ignore taps.
pub fn set_background_active(active: bool) {
    ACTIVE.store(active, Ordering::Release);
}

/// Remember whether the editor loop currently thinks Snapo is in front.
pub fn set_ui_front(front: bool) {
    UI_FRONT.store(front, Ordering::Release);
}

/// True when this process owns the front window. The editor loop can notice
/// unfocus about a second late, which is longer than the double-tap window.
fn this_app_is_front() -> bool {
    #[cfg(test)]
    {
        false
    }
    #[cfg(all(not(test), target_os = "linux"))]
    {
        linux_app_is_front().unwrap_or_else(|_| UI_FRONT.load(Ordering::Acquire))
    }
    #[cfg(all(not(test), target_os = "macos"))]
    {
        UI_FRONT.load(Ordering::Acquire)
    }
    #[cfg(all(not(test), windows))]
    {
        // 调用 win.rs front_pid
        crate::win::front_pid() == Some(std::process::id())
    }
}

/// True once after the worker sees the configured double tap.
pub fn take_fired() -> bool {
    FIRED.swap(false, Ordering::AcqRel)
}

fn wake_ui() {
    #[cfg(all(not(test), target_os = "linux"))]
    {
        let _ = linux_wake_ui();
    }
}

fn start_thread() {
    if THREAD.set(()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("snapo-double-tap".into()).spawn(|| {
        let mut listen = BackgroundListen::default();
        loop {
            std::thread::sleep(Duration::from_millis(20));
            if !LISTEN_ON.load(Ordering::Acquire) {
                listen = BackgroundListen::default();
                continue;
            }
            let Ok((mods, other)) = snapshot() else {
                continue;
            };
            let time = START.get_or_init(Instant::now).elapsed().as_secs_f64();
            let want = WANT.lock().map(|want| want.clone()).unwrap_or_default();
            let recording = !ACTIVE.load(Ordering::Acquire);
            // mod_listen::this_app_is_front — do not wait for the editor loop to notice unfocus.
            let watch = !recording && !this_app_is_front();
            // mod_listen::BackgroundListen::observe — sample keys while Snapo is in the background.
            if listen.observe(time, mods, other, watch, &want) {
                FIRED.store(true, Ordering::Release);
                if let Some(slot) = CTX.get() {
                    if let Ok(current) = slot.lock() {
                        if let Some(ctx) = current.as_ref() {
                            ctx.request_repaint();
                        }
                    }
                }
                // Unfocused XWayland only redraws about once a second, so raise
                // the window. Focus then runs the editor loop immediately.
                wake_ui();
            }
        }
    });
}

#[derive(Default)]
struct BackgroundListen {
    watch: TapWatch,
}

impl BackgroundListen {
    fn observe(&mut self, time: f64, mods: ModsDown, other: bool, active: bool, want: &str) -> bool {
        if !active || want.is_empty() {
            self.watch = TapWatch::default();
            return false;
        }
        // shortcuts::TapWatch::observe — look for two presses of the same modifier.
        self.watch.observe(time, mods, other);
        self.watch.fired() == Some(want)
    }
}

#[cfg(all(not(test), target_os = "linux"))]
static LINUX_CONN: OnceLock<x11rb::rust_connection::RustConnection> = OnceLock::new();

#[cfg(all(not(test), target_os = "linux"))]
fn linux_conn() -> Result<&'static x11rb::rust_connection::RustConnection, String> {
    if LINUX_CONN.get().is_none() {
        let (conn, _) = x11rb::connect(None).map_err(|err| err.to_string())?;
        let _ = LINUX_CONN.set(conn);
    }
    LINUX_CONN.get().ok_or_else(|| "X11 keyboard unavailable.".to_string())
}

#[cfg(all(not(test), target_os = "linux"))]
fn linux_sym_down(sym: u32) -> bool {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt;

    let Ok(conn) = linux_conn() else {
        return false;
    };
    let setup = conn.setup();
    let min = setup.min_keycode;
    let max = setup.max_keycode;
    let Ok(mapping) = conn.get_keyboard_mapping(min, max - min + 1) else {
        return false;
    };
    let Ok(mapping) = mapping.reply() else {
        return false;
    };
    let Ok(keymap) = conn.query_keymap() else {
        return false;
    };
    let Ok(keymap) = keymap.reply() else {
        return false;
    };
    let per = mapping.keysyms_per_keycode as usize;
    for keycode in min..=max {
        let start = (keycode - min) as usize * per;
        if mapping.keysyms[start..start + per].contains(&sym) {
            let code = keycode as usize;
            return keymap.keys[code / 8] & (1 << (code % 8)) != 0;
        }
    }
    false
}

#[cfg(all(not(test), target_os = "linux"))]
fn linux_snapshot() -> Result<(ModsDown, bool), String> {
    use x11rb::protocol::xproto::ConnectionExt;

    static KEYS: OnceLock<LinuxKeys> = OnceLock::new();

    let conn = linux_conn()?;
    if KEYS.get().is_none() {
        let _ = KEYS.set(LinuxKeys::read(conn)?);
    }
    let keys = KEYS.get().ok_or_else(|| "X11 keyboard unavailable.".to_string())?;
    let keymap = conn.query_keymap().map_err(|err| err.to_string())?.reply().map_err(|err| err.to_string())?;
    Ok(keys.pressed(&keymap.keys))
}

#[cfg(all(not(test), target_os = "linux"))]
struct LinuxKeys {
    shift: Vec<u8>,
    alt: Vec<u8>,
    ctrl: Vec<u8>,
    cmd: Vec<u8>,
    modifiers: Vec<u8>,
}

#[cfg(all(not(test), target_os = "linux"))]
impl LinuxKeys {
    fn read(conn: &x11rb::rust_connection::RustConnection) -> Result<Self, String> {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::ConnectionExt as _;

        let setup = conn.setup();
        let min = setup.min_keycode;
        let max = setup.max_keycode;
        let reply = conn
            .get_keyboard_mapping(min, max - min + 1)
            .map_err(|err| err.to_string())?
            .reply()
            .map_err(|err| err.to_string())?;
        let per = reply.keysyms_per_keycode as usize;
        let mut keys = Self { shift: Vec::new(), alt: Vec::new(), ctrl: Vec::new(), cmd: Vec::new(), modifiers: Vec::new() };
        for keycode in min..=max {
            let start = (keycode - min) as usize * per;
            let syms = &reply.keysyms[start..start + per];
            let mut modifier = false;
            if syms.iter().any(|sym| matches!(*sym, 0xffe1 | 0xffe2)) {
                keys.shift.push(keycode);
                modifier = true;
            }
            if syms.iter().any(|sym| matches!(*sym, 0xffe9 | 0xffea | 0xffe7 | 0xffe8 | 0xfe03)) {
                keys.alt.push(keycode);
                modifier = true;
            }
            if syms.iter().any(|sym| matches!(*sym, 0xffe3 | 0xffe4)) {
                keys.ctrl.push(keycode);
                modifier = true;
            }
            if syms.iter().any(|sym| matches!(*sym, 0xffeb | 0xffec)) {
                keys.cmd.push(keycode);
                modifier = true;
            }
            if modifier || syms.iter().any(|sym| matches!(*sym, 0xffe5 | 0xffed | 0xffee)) {
                keys.modifiers.push(keycode);
            }
        }
        Ok(keys)
    }

    fn pressed(&self, keymap: &[u8; 32]) -> (ModsDown, bool) {
        let down = |codes: &[u8]| codes.iter().any(|code| keymap[(*code as usize) / 8] & (1 << (*code % 8)) != 0);
        let mods = ModsDown {
            shift: down(&self.shift),
            alt: down(&self.alt),
            ctrl: down(&self.ctrl),
            cmd: false,
        };
        let other = (8u8..=255).any(|code| {
            keymap[(code as usize) / 8] & (1 << (code % 8)) != 0 && !self.modifiers.contains(&code)
        });
        (mods, other)
    }
}

#[cfg(all(not(test), target_os = "linux"))]
fn linux_app_is_front() -> Result<bool, String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

    let _guard = SNAPSHOT.lock().unwrap_or_else(|err| err.into_inner());
    let conn = linux_conn()?;
    static ATOMS: OnceLock<(u32, u32)> = OnceLock::new();
    if ATOMS.get().is_none() {
        let active = conn.intern_atom(false, b"_NET_ACTIVE_WINDOW").map_err(|err| err.to_string())?.reply().map_err(|err| err.to_string())?.atom;
        let pid = conn.intern_atom(false, b"_NET_WM_PID").map_err(|err| err.to_string())?.reply().map_err(|err| err.to_string())?.atom;
        let _ = ATOMS.set((active, pid));
    }
    let (active_atom, pid_atom) = *ATOMS.get().ok_or_else(|| "X11 focus unavailable.".to_string())?;
    let root = conn.setup().roots[0].root;
    let active = conn
        .get_property(false, root, active_atom, AtomEnum::WINDOW, 0, 1)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    let Some(window) = active.value32().and_then(|mut values| values.next()) else {
        return Ok(false);
    };
    if window == 0 {
        return Ok(false);
    }
    let pid = conn
        .get_property(false, window, pid_atom, AtomEnum::CARDINAL, 0, 1)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    Ok(pid.value32().and_then(|mut values| values.next()) == Some(std::process::id()))
}

#[cfg(all(not(test), target_os = "linux"))]
fn linux_wake_ui() -> Result<(), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask};

    let _guard = SNAPSHOT.lock().unwrap_or_else(|err| err.into_inner());
    let conn = linux_conn()?;
    static ATOMS: OnceLock<(u32, u32, u32)> = OnceLock::new();
    if ATOMS.get().is_none() {
        let clients = conn.intern_atom(false, b"_NET_CLIENT_LIST").map_err(|err| err.to_string())?.reply().map_err(|err| err.to_string())?.atom;
        let pid = conn.intern_atom(false, b"_NET_WM_PID").map_err(|err| err.to_string())?.reply().map_err(|err| err.to_string())?.atom;
        let active = conn.intern_atom(false, b"_NET_ACTIVE_WINDOW").map_err(|err| err.to_string())?.reply().map_err(|err| err.to_string())?.atom;
        let _ = ATOMS.set((clients, pid, active));
    }
    let (clients_atom, pid_atom, active_atom) = *ATOMS.get().ok_or_else(|| "X11 wake unavailable.".to_string())?;
    let root = conn.setup().roots[0].root;
    let list = conn
        .get_property(false, root, clients_atom, AtomEnum::WINDOW, 0, 1024)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    let Some(windows) = list.value32() else {
        return Ok(());
    };
    let me = std::process::id();
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    for window in windows {
        let pid = conn
            .get_property(false, window, pid_atom, AtomEnum::CARDINAL, 0, 1)
            .map_err(|err| err.to_string())?
            .reply()
            .map_err(|err| err.to_string())?;
        if pid.value32().and_then(|mut values| values.next()) != Some(me) {
            continue;
        }
        // Pager-style activation. CurrentTime is accepted here because the
        // user just pressed the shortcut.
        let event = ClientMessageEvent::new(32, window, active_atom, [1u32, 0, 0, 0, 0]);
        conn.send_event(false, root, mask, event).map_err(|err| err.to_string())?;
        break;
    }
    conn.flush().map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(all(not(test), target_os = "macos"))]
fn macos_snapshot() -> Result<(ModsDown, bool), String> {
    let mods = ModsDown {
        shift: mac_down(0x38) || mac_down(0x3C),
        alt: mac_down(0x3A) || mac_down(0x3D),
        ctrl: mac_down(0x3B) || mac_down(0x3E),
        cmd: mac_down(0x37) || mac_down(0x36),
    };
    let other = (0u16..=127).any(|code| {
        !matches!(code, 0x36 | 0x37 | 0x38 | 0x3A | 0x3B | 0x3C | 0x3D | 0x3E | 0x39 | 0x3F) && mac_down(code)
    });
    Ok((mods, other))
}

#[cfg(all(not(test), target_os = "macos"))]
fn mac_down(code: u16) -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
    }
    // Combined session state, so a key held in another app is still visible.
    unsafe { CGEventSourceKeyState(0, code) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::ModsDown;

    fn shift() -> ModsDown {
        ModsDown { shift: true, ..ModsDown::default() }
    }

    #[test]
    fn background_listen_fires_on_a_fast_double_shift() {
        let mut listen = BackgroundListen::default();
        assert!(!listen.observe(0.00, shift(), false, true, "Shift"));
        assert!(!listen.observe(0.05, ModsDown::default(), false, true, "Shift"));
        assert!(listen.observe(0.20, shift(), false, true, "Shift"));
    }

    #[test]
    fn background_listen_ignores_taps_while_snapo_is_focused() {
        let mut listen = BackgroundListen::default();
        assert!(!listen.observe(0.00, shift(), false, false, "Shift"));
        assert!(!listen.observe(0.05, ModsDown::default(), false, false, "Shift"));
        assert!(!listen.observe(0.20, shift(), false, false, "Shift"));
    }
}
