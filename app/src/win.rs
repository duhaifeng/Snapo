//! Everything Snapo asks Windows for directly: screen pixels, the recorder,
//! global keys, the front window, the login item, the clock and the language.
//! The other files only pick the platform and call in here.

use std::path::Path;
use std::process::{Child, Stdio};
use std::ptr::{null, null_mut};

use image::RgbaImage;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{FILETIME, HWND, LPARAM, RECT, SYSTEMTIME};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Time::{FileTimeToLocalFileTime, FileTimeToSystemTime};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::capture::screen::{movie_pixels, DisplayGrab, Monitor};
use crate::shortcuts::ModsDown;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
// Tests must not touch the real login item.
const RUN_VALUE: &str = if cfg!(test) { "Snapo-test" } else { "Snapo" };

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Every display, the main one first. winit has already made the process
/// DPI-aware, so these are real pixels.
fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let out = &mut *(out as *mut Vec<(bool, Monitor)>);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            let (mut dpi, mut dpi_y) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
            let r = info.rcMonitor;
            out.push((
                info.dwFlags & MONITORINFOF_PRIMARY != 0,
                Monitor {
                    left: r.left,
                    top: r.top,
                    width: r.right - r.left,
                    height: r.bottom - r.top,
                    scale: dpi.max(96) as f32 / 96.0,
                },
            ));
        }
        1
    }
    let mut found: Vec<(bool, Monitor)> = Vec::new();
    // SAFETY: the callback only runs during this call, while `found` is alive.
    unsafe {
        EnumDisplayMonitors(null_mut(), null(), Some(add), &mut found as *mut _ as LPARAM);
    }
    found.sort_by_key(|(main, _)| !main);
    found.into_iter().map(|(_, monitor)| monitor).collect()
}

/// Take a picture of every display.
pub fn capture_displays(cursor: bool) -> Result<Vec<DisplayGrab>, String> {
    let grabs: Vec<DisplayGrab> = monitors()
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            Some(DisplayGrab {
                index: i as u32 + 1,
                origin: [m.left as f32 / m.scale, m.top as f32 / m.scale],
                size_pts: [m.width as f32 / m.scale, m.height as f32 / m.scale],
                image: std::sync::Arc::new(copy_pixels(m, cursor)?),
            })
        })
        .collect();
    if grabs.is_empty() {
        return Err("no display could be captured".into());
    }
    Ok(grabs)
}

fn copy_pixels(m: &Monitor, cursor: bool) -> Option<RgbaImage> {
    let (w, h) = (m.width, m.height);
    let mut pixels = vec![0u8; w.max(0) as usize * h.max(0) as usize * 4];
    // SAFETY: every handle made here is released here, and `pixels` holds w × h × 4 bytes.
    let copied = unsafe {
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let before = SelectObject(memory, bitmap);
        let drawn = BitBlt(memory, 0, 0, w, h, screen, m.left, m.top, SRCCOPY | CAPTUREBLT) != 0;
        let mut pointer = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        if cursor && GetCursorInfo(&mut pointer) != 0 && pointer.flags & CURSOR_SHOWING != 0 {
            let mut icon = ICONINFO::default();
            if GetIconInfo(pointer.hCursor, &mut icon) != 0 {
                let x = pointer.ptScreenPos.x - icon.xHotspot as i32 - m.left;
                let y = pointer.ptScreenPos.y - icon.yHotspot as i32 - m.top;
                DrawIconEx(memory, x, y, pointer.hCursor, 0, 0, 0, null_mut(), DI_NORMAL);
                DeleteObject(icon.hbmMask);
                DeleteObject(icon.hbmColor);
            }
        }
        // GetDIBits needs the bitmap out of the device context.
        SelectObject(memory, before);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        // Negative: the first row is the top one.
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let rows = GetDIBits(memory, bitmap, 0, h as u32, pixels.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        drawn && rows == h
    };
    if !copied {
        return None;
    }
    // GDI gives BGRA with no usable alpha.
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
        px[3] = 255;
    }
    RgbaImage::from_raw(w as u32, h as u32, pixels)
}

/// Put each capture layer exactly over its display. winit places a new window with
/// the scale of the display it was created on, which is wrong for one with another scale.
pub fn cover_screens() {
    for (i, m) in monitors().iter().enumerate() {
        let title = wide(&format!("Snapo capture {}", i + 1));
        // SAFETY: plain window queries; a missing window is a null handle.
        unsafe {
            let window = FindWindowW(null(), title.as_ptr());
            let mut have = RECT::default();
            if window.is_null() || GetWindowRect(window, &mut have) == 0 {
                continue;
            }
            if (have.left, have.top, have.right - have.left, have.bottom - have.top) != (m.left, m.top, m.width, m.height) {
                SetWindowPos(window, null_mut(), m.left, m.top, m.width, m.height, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            ShowWindow(window, SW_SHOWNOACTIVATE);
        }
    }
}

/// Record a screen area with ffmpeg until `q` arrives on its input
/// (capture/screen.rs interrupt_movie).
pub fn start_movie(points: [f32; 4], path: &Path, cursor: bool) -> Result<Child, String> {
    // 调用 capture/screen.rs movie_pixels
    let [x, y, w, h] = movie_pixels(points, &monitors()).ok_or("the recording area is not on a display")?;
    // 调用 capture/media.rs tool
    crate::capture::media::tool("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "gdigrab", "-framerate", "30"])
        .args(["-draw_mouse", if cursor { "1" } else { "0" }])
        .args(["-offset_x", &x.to_string(), "-offset_y", &y.to_string()])
        .args(["-video_size", &format!("{w}x{h}"), "-i", "desktop"])
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p"])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => "Video needs ffmpeg, which is not installed. Nothing was recorded.".to_string(),
            _ => format!("could not start the video recorder: {err}"),
        })
}

/// Modifier keys, and whether any other key is down, whichever app is in front.
pub fn keys_down() -> (ModsDown, bool) {
    // SAFETY: a plain key state query.
    let down = |key: i32| unsafe { GetAsyncKeyState(key) } < 0;
    let mods = ModsDown {
        shift: down(0x10),
        ctrl: down(0x11),
        alt: down(0x12),
        cmd: down(0x5B) || down(0x5C),
    };
    // 0x01–0x07 are mouse buttons, 0x14 is Caps Lock, 0x15–0x1A belong to input methods.
    let other = (0x08..=0xFE).any(|key| !matches!(key, 0x10..=0x12 | 0x14..=0x1A | 0x5B | 0x5C | 0xA0..=0xA5 | 0xE5) && down(key));
    (mods, other)
}

/// Process id of the front window.
pub fn front_pid() -> Option<u32> {
    let mut pid = 0;
    // SAFETY: plain window queries; a null window leaves `pid` at 0.
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    }
    (pid != 0).then_some(pid)
}

/// Bring the topmost window of `pid` to the front.
pub fn activate_pid(pid: u32) {
    unsafe extern "system" fn visit(window: HWND, want: LPARAM) -> BOOL {
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if pid as LPARAM != want || IsWindowVisible(window) == 0 || IsIconic(window) != 0 || GetWindowTextLengthW(window) == 0 {
            return 1;
        }
        SetForegroundWindow(window);
        0
    }
    // SAFETY: the callback only reads window properties.
    unsafe {
        EnumWindows(Some(visit), pid as LPARAM);
    }
}

/// Whether Windows starts Snapo at login.
pub fn autostart_on() -> bool {
    // SAFETY: with no buffer this only asks whether the value exists.
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide(RUN_VALUE).as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0
    }
}

/// Add or remove the login item of this user.
pub fn set_autostart(on: bool) -> Result<(), String> {
    if !on && !autostart_on() {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    let command = wide(&format!("\"{}\"", exe.display()));
    let (key, name) = (wide(RUN_KEY), wide(RUN_VALUE));
    // SAFETY: the strings end in a zero and outlive the calls; the size is in bytes.
    let code = unsafe {
        if on {
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, command.as_ptr().cast(), command.len() as u32 * 2)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
        }
    };
    if code == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(code as i32).to_string()) }
}

/// Local time in the form used for file names.
pub fn local_stamp() -> String {
    let mut t = SYSTEMTIME::default();
    // SAFETY: fills the struct it is given.
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Local date and time of a saved capture, as `YYYY-MM-DD HH:MM:SS`.
pub fn format_created(secs: i64) -> String {
    // FILETIME counts 100 ns ticks from 1601-01-01. Unix time starts in 1970.
    let ticks = (secs + 11_644_473_600).saturating_mul(10_000_000) as u64;
    let utc = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut local = FILETIME::default();
    let mut t = SYSTEMTIME::default();
    // SAFETY: both conversions write only the structs they are given.
    let ok = unsafe {
        FileTimeToLocalFileTime(&utc, &mut local) != 0 && FileTimeToSystemTime(&local, &mut t) != 0
    };
    if !ok {
        return format!("{secs}");
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Display language of Windows, as a tag for i18n.rs lang_from_tags.
pub fn ui_language() -> String {
    const CHINESE: u16 = 0x04;
    // SAFETY: a plain query. The low ten bits are the main language.
    let id = unsafe { GetUserDefaultUILanguage() };
    if id & 0x3FF == CHINESE { "zh".into() } else { "en".into() }
}

/// Run a PowerShell file dialog and return the chosen path. `script` prints the path
/// and shows its dialog with `$top`, so it opens above the editor.
pub fn dialog(script: &str) -> Option<String> {
    let script = format!(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Add-Type -AssemblyName System.Windows.Forms; \
         $top=New-Object System.Windows.Forms.Form; $top.TopMost=$true; {script}"
    );
    // 调用 capture/media.rs tool
    let out = crate::capture::media::tool("powershell").args(["-NoProfile", "-STA", "-Command", &script]).output().ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim_start_matches('\u{feff}').trim().to_string();
    (out.status.success() && !path.is_empty()).then_some(path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_login_item_can_be_turned_on_and_off() {
        let _ = super::set_autostart(false);
        assert!(!super::autostart_on());
        super::set_autostart(true).expect("register login launch");
        assert!(super::autostart_on());
        super::set_autostart(false).expect("remove login launch");
        assert!(!super::autostart_on());
    }

    #[test]
    fn every_display_gives_a_picture_of_its_own_size() {
        let displays = super::monitors();
        let grabs = super::capture_displays(true).expect("a desktop session");
        assert_eq!(grabs.len(), displays.len());
        for (grab, m) in grabs.iter().zip(&displays) {
            assert_eq!(grab.image.dimensions(), (m.width as u32, m.height as u32));
        }
    }
}
