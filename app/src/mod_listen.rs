//! Reads whether Shift, Alt, Ctrl or Cmd is down, even while another app is in front.
//! Combination screenshot shortcuts still use the system hotkey. This path is only
//! for a double tap, which that hotkey cannot register.

use crate::shortcuts::ModsDown;

/// Current modifier keys, and whether any other key is down.
pub fn snapshot() -> Result<(ModsDown, bool), String> {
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
    #[cfg(all(not(test), not(target_os = "linux"), not(target_os = "macos")))]
    {
        Err("Global double-tap shortcut unavailable.".into())
    }
}

#[cfg(all(not(test), target_os = "linux"))]
fn linux_snapshot() -> Result<(ModsDown, bool), String> {
    use std::sync::OnceLock;
    use x11rb::protocol::xproto::ConnectionExt;
    use x11rb::rust_connection::RustConnection;

    static CONN: OnceLock<RustConnection> = OnceLock::new();
    static KEYS: OnceLock<LinuxKeys> = OnceLock::new();

    if CONN.get().is_none() {
        let (conn, _) = x11rb::connect(None).map_err(|err| err.to_string())?;
        let _ = CONN.set(conn);
    }
    let conn = CONN.get().ok_or_else(|| "X11 keyboard unavailable.".to_string())?;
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
