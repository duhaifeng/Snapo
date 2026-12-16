//! Point the pointer at the captured page and roll the wheel a short way.
//! A full-page key jumps past the overlap the stitcher needs, and on Ubuntu
//! Wayland an X11 tool never reaches a native window.

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use std::process::Command;

/// Which kind of desktop session we are sending input into.
#[cfg(any(test, target_os = "linux"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionKind {
    Wayland,
    X11,
    Unknown,
}

#[cfg(any(test, target_os = "linux"))]
pub fn session_kind(session_type: &str, has_wayland: bool, has_display: bool) -> SessionKind {
    match session_type {
        "wayland" => SessionKind::Wayland,
        "x11" => SessionKind::X11,
        _ if has_wayland => SessionKind::Wayland,
        _ if has_display => SessionKind::X11,
        _ => SessionKind::Unknown,
    }
}

/// Wheel notches for a pixel step. One notch is about 80 logical pixels.
/// More than three notches leaves the next frame with nothing in common.
#[cfg(any(test, target_os = "linux", target_os = "windows"))]
pub fn wheel_notches(dy_px: i32) -> i32 {
    if dy_px == 0 {
        return 0;
    }
    let n = (dy_px.abs() / 80).clamp(1, 3);
    if dy_px < 0 {
        -n
    } else {
        n
    }
}

/// Mutter `NotifyPointerAxisDiscrete` steps. Positive moves down the page.
#[cfg(any(test, target_os = "linux"))]
pub fn discrete_steps(dy_px: i32) -> i32 {
    -wheel_notches(dy_px)
}

/// X11 button 5 rolls down, button 4 rolls up, plus how many clicks.
#[cfg(any(test, target_os = "linux"))]
pub fn xdotool_button(dy_px: i32) -> Option<(&'static str, u32)> {
    let n = wheel_notches(dy_px);
    if n == 0 {
        None
    } else if n < 0 {
        Some(("5", n.unsigned_abs()))
    } else {
        Some(("4", n as u32))
    }
}

#[cfg(any(test, target_os = "linux"))]
pub fn xdotool_click_args(dy_px: i32) -> Option<Vec<String>> {
    let (button, repeat) = xdotool_button(dy_px)?;
    Some(vec![
        "click".into(),
        "--repeat".into(),
        repeat.to_string(),
        "--delay".into(),
        "20".into(),
        button.into(),
    ])
}

/// `ydotool mousemove --wheel -- 0 N`. Negative N rolls down.
#[cfg(any(test, target_os = "linux"))]
pub fn ydotool_wheel_args(dy_px: i32) -> Option<Vec<String>> {
    let n = wheel_notches(dy_px);
    if n == 0 {
        return None;
    }
    Some(vec![
        "mousemove".into(),
        "--wheel".into(),
        "--".into(),
        "0".into(),
        n.to_string(),
    ])
}

#[cfg(any(test, target_os = "linux"))]
pub fn unavailable_reason(session: SessionKind) -> String {
    match session {
        SessionKind::X11 => {
            "Scrolling on Xorg needs xdotool. Install it with sudo apt install xdotool, then try the panorama again.".into()
        }
        SessionKind::Wayland => {
            "Scrolling on this Wayland session needs the GNOME desktop pointer, and it was not available. On another desktop, run ydotoold with access to /dev/uinput and try again.".into()
        }
        SessionKind::Unknown => {
            "Scrolling is not available in this session. On Ubuntu, use the desktop session. On Xorg, install xdotool.".into()
        }
    }
}

pub struct ScrollInput {
    #[cfg(target_os = "linux")]
    backend: LinuxBackend,
}

impl ScrollInput {
    pub fn open() -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        {
            return open_linux();
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(Self {})
        }
    }

    pub fn roll(&mut self, x: f32, y: f32, dy: i32) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            return self.backend.roll(x, y, dy);
        }
        #[cfg(not(target_os = "linux"))]
        {
            host_roll(x, y, dy)
        }
    }
}

#[cfg(target_os = "macos")]
fn host_roll(x: f32, y: f32, dy: i32) -> Result<(), String> {
    let bin = env!("SNAPWISE_SCROLL");
    let out = Command::new(bin)
        .args([
            format!("{x:.1}"),
            format!("{y:.1}"),
            dy.to_string(),
            "pixel".to_string(),
        ])
        .output()
        .map_err(|e| format!("the scroll helper could not be started: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let err = err.trim();
        if err.is_empty() {
            Err("scrolling was blocked. On macOS, allow Snapwise under Privacy & Security, Accessibility, then try the panorama again.".into())
        } else {
            Err(err.to_string())
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn host_roll(x: f32, y: f32, dy: i32) -> Result<(), String> {
    let _ = (x, y, dy);
    Err("scrolling is not available on this system".into())
}

#[cfg(target_os = "windows")]
fn host_roll(x: f32, y: f32, dy: i32) -> Result<(), String> {
    let delta = wheel_notches(dy) * 120;
    let ix = x.round() as i32;
    let iy = y.round() as i32;
    let script = format!(
        "$s=@'\nusing System;\nusing System.Runtime.InteropServices;\npublic class SnapwiseWheel {{\n  [DllImport(\"user32.dll\")] public static extern bool SetCursorPos(int x, int y);\n  [DllImport(\"user32.dll\")] public static extern void mouse_event(uint f, uint dx, uint dy, int data, System.UIntPtr e);\n}}\n'@; Add-Type -TypeDefinition $s; [SnapwiseWheel]::SetCursorPos({ix},{iy}); [SnapwiseWheel]::mouse_event(0x800,0,0,{delta},[System.UIntPtr]::Zero)"
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .map_err(|e| format!("could not send a scroll: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err("scrolling is not available from this Windows session".into())
    }
}

#[cfg(target_os = "linux")]
enum LinuxBackend {
    Gnome(GnomePointer),
    Xdotool,
    Ydotool,
}

#[cfg(target_os = "linux")]
impl LinuxBackend {
    fn roll(&mut self, x: f32, y: f32, dy: i32) -> Result<(), String> {
        match self {
            LinuxBackend::Gnome(gnome) => gnome.roll(x, y, dy),
            LinuxBackend::Xdotool => xdotool_roll(x, y, dy),
            LinuxBackend::Ydotool => ydotool_roll(x, y, dy),
        }
    }
}

#[cfg(target_os = "linux")]
fn open_linux() -> Result<ScrollInput, String> {
    let session = current_session();
    if let Ok(conn) = zbus::blocking::Connection::session() {
        if let Ok(gnome) = GnomePointer::connect(conn) {
            return Ok(ScrollInput {
                backend: LinuxBackend::Gnome(gnome),
            });
        }
    }
    if session == SessionKind::X11 && program_starts("xdotool") {
        return Ok(ScrollInput {
            backend: LinuxBackend::Xdotool,
        });
    }
    if ydotool_ready() {
        return Ok(ScrollInput {
            backend: LinuxBackend::Ydotool,
        });
    }
    Err(unavailable_reason(session))
}

#[cfg(target_os = "linux")]
fn current_session() -> SessionKind {
    let kind = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    session_kind(
        &kind,
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
        std::env::var_os("DISPLAY").is_some(),
    )
}

#[cfg(target_os = "linux")]
fn program_starts(name: &str) -> bool {
    Command::new(name).arg("--help").output().is_ok()
}

#[cfg(target_os = "linux")]
fn ydotool_ready() -> bool {
    Command::new("ydotool")
        .args(["mousemove", "--", "0", "0"])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn xdotool_roll(x: f32, y: f32, dy: i32) -> Result<(), String> {
    let args = xdotool_click_args(dy).ok_or_else(|| "the scroll distance was zero".to_string())?;
    let moved = Command::new("xdotool")
        .args([
            "mousemove",
            "--sync",
            &format!("{:.0}", x.round()),
            &format!("{:.0}", y.round()),
        ])
        .output()
        .map_err(|_| "scrolling on Xorg needs xdotool, which is not installed".to_string())?;
    if !moved.status.success() {
        return Err("xdotool could not move the pointer onto the page".into());
    }
    let clicked = Command::new("xdotool")
        .args(args)
        .output()
        .map_err(|err| format!("xdotool could not roll the wheel: {err}"))?;
    if clicked.status.success() {
        Ok(())
    } else {
        Err("xdotool could not roll the wheel on the page".into())
    }
}

#[cfg(target_os = "linux")]
fn ydotool_roll(x: f32, y: f32, dy: i32) -> Result<(), String> {
    let wheel = ydotool_wheel_args(dy).ok_or_else(|| "the scroll distance was zero".to_string())?;
    let moved = Command::new("ydotool")
        .args([
            "mousemove",
            "--absolute",
            "--",
            &format!("{:.0}", x.round()),
            &format!("{:.0}", y.round()),
        ])
        .output()
        .map_err(|_| "ydotool is not installed".to_string())?;
    if !moved.status.success() {
        return Err("ydotool could not move the pointer onto the page. Its daemon needs access to /dev/uinput.".into());
    }
    let rolled = Command::new("ydotool")
        .args(wheel)
        .output()
        .map_err(|err| format!("ydotool could not roll the wheel: {err}"))?;
    if rolled.status.success() {
        Ok(())
    } else {
        Err("ydotool could not roll the wheel. Check that ydotoold is running.".into())
    }
}

/// GNOME pointer, held for one panorama. The cast exists only so absolute
/// motion has a coordinate space; the frames themselves still come from the
/// screenshot path.
#[cfg(target_os = "linux")]
struct GnomePointer {
    conn: zbus::blocking::Connection,
    remote: String,
    cast: String,
    stream: Option<String>,
    started: bool,
}

#[cfg(target_os = "linux")]
impl GnomePointer {
    fn connect(conn: zbus::blocking::Connection) -> Result<Self, String> {
        let remote = {
            let desktop = zbus::blocking::Proxy::new(
                &conn,
                "org.gnome.Mutter.RemoteDesktop",
                "/org/gnome/Mutter/RemoteDesktop",
                "org.gnome.Mutter.RemoteDesktop",
            )
            .map_err(|err| err.to_string())?;
            let path: zbus::zvariant::OwnedObjectPath = desktop
                .call("CreateSession", &())
                .map_err(|err| err.to_string())?;
            path.to_string()
        };
        let id = match session_id(&conn, &remote) {
            Ok(id) => id,
            Err(err) => {
                let _ = stop_path(&conn, "org.gnome.Mutter.RemoteDesktop", &remote);
                return Err(err);
            }
        };
        let mut props = std::collections::HashMap::new();
        props.insert("remote-desktop-session-id", zbus::zvariant::Value::from(id));
        let cast = {
            let screencast = zbus::blocking::Proxy::new(
                &conn,
                "org.gnome.Mutter.ScreenCast",
                "/org/gnome/Mutter/ScreenCast",
                "org.gnome.Mutter.ScreenCast",
            )
            .map_err(|err| err.to_string())?;
            let path: Result<zbus::zvariant::OwnedObjectPath, String> = screencast
                .call("CreateSession", &(props,))
                .map_err(|err| err.to_string());
            match path {
                Ok(path) => path.to_string(),
                Err(err) => {
                    let _ = stop_path(&conn, "org.gnome.Mutter.RemoteDesktop", &remote);
                    return Err(err);
                }
            }
        };
        Ok(Self {
            conn,
            remote,
            cast,
            stream: None,
            started: false,
        })
    }

    fn roll(&mut self, x: f32, y: f32, dy: i32) -> Result<(), String> {
        if !self.started {
            self.arm(x, y)?;
        }
        let stream = self
            .stream
            .clone()
            .ok_or_else(|| "the pointer stream is missing".to_string())?;
        let proxy = remote_proxy(&self.conn, &self.remote)?;
        let _: () = proxy
            .call(
                "NotifyPointerMotionAbsolute",
                &(stream.as_str(), 0.0f64, 0.0f64),
            )
            .map_err(|err| format!("could not move the pointer onto the page: {err}"))?;
        let steps = discrete_steps(dy);
        if steps == 0 {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        let _: () = proxy
            .call("NotifyPointerAxisDiscrete", &(0u32, steps))
            .map_err(|err| format!("could not roll the wheel: {err}"))?;
        Ok(())
    }

    fn arm(&mut self, x: f32, y: f32) -> Result<(), String> {
        let stream = {
            let empty: std::collections::HashMap<&str, zbus::zvariant::Value> =
                std::collections::HashMap::new();
            let cast = zbus::blocking::Proxy::new(
                &self.conn,
                "org.gnome.Mutter.ScreenCast",
                self.cast.as_str(),
                "org.gnome.Mutter.ScreenCast.Session",
            )
            .map_err(|err| err.to_string())?;
            let stream: zbus::zvariant::OwnedObjectPath = cast
                .call(
                    "RecordArea",
                    &(x.round() as i32, y.round() as i32, 8i32, 8i32, empty),
                )
                .map_err(|err| format!("could not place the pointer on the page: {err}"))?;
            let remote = remote_proxy(&self.conn, &self.remote)?;
            let _: () = remote
                .call("Start", &())
                .map_err(|err| format!("the desktop pointer did not start: {err}"))?;
            stream.to_string()
        };
        self.stream = Some(stream);
        self.started = true;
        std::thread::sleep(std::time::Duration::from_millis(40));
        Ok(())
    }
}

#[cfg(target_os = "linux")]
impl Drop for GnomePointer {
    fn drop(&mut self) {
        let _ = stop_path(&self.conn, "org.gnome.Mutter.RemoteDesktop", &self.remote);
        let _ = stop_path(&self.conn, "org.gnome.Mutter.ScreenCast", &self.cast);
    }
}

#[cfg(target_os = "linux")]
fn remote_proxy<'a>(
    conn: &'a zbus::blocking::Connection,
    path: &str,
) -> Result<zbus::blocking::Proxy<'a>, String> {
    zbus::blocking::Proxy::new(
        conn,
        "org.gnome.Mutter.RemoteDesktop",
        path,
        "org.gnome.Mutter.RemoteDesktop.Session",
    )
    .map_err(|err| err.to_string())
}

#[cfg(target_os = "linux")]
fn session_id(conn: &zbus::blocking::Connection, path: &str) -> Result<String, String> {
    let props = zbus::blocking::Proxy::new(
        conn,
        "org.gnome.Mutter.RemoteDesktop",
        path,
        "org.freedesktop.DBus.Properties",
    )
    .map_err(|err| err.to_string())?;
    let value: zbus::zvariant::OwnedValue = props
        .call(
            "Get",
            &("org.gnome.Mutter.RemoteDesktop.Session", "SessionId"),
        )
        .map_err(|err| err.to_string())?;
    String::try_from(value).map_err(|err| err.to_string())
}

#[cfg(target_os = "linux")]
fn stop_path(conn: &zbus::blocking::Connection, dest: &str, path: &str) -> Result<(), String> {
    let iface = if dest.ends_with("ScreenCast") {
        "org.gnome.Mutter.ScreenCast.Session"
    } else {
        "org.gnome.Mutter.RemoteDesktop.Session"
    };
    let proxy =
        zbus::blocking::Proxy::new(conn, dest, path, iface).map_err(|err| err.to_string())?;
    let _: () = proxy.call("Stop", &()).map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_downward_step_is_a_few_wheel_clicks_not_a_page() {
        assert_eq!(wheel_notches(-160), -2);
        assert_eq!(wheel_notches(-48), -1);
        assert_eq!(wheel_notches(0), 0);
        assert_eq!(wheel_notches(80), 1);
        assert!(wheel_notches(-4000).abs() <= 3);
        assert_eq!(
            discrete_steps(-160),
            2,
            "positive mutter steps move down the page"
        );
        assert_eq!(xdotool_button(-160), Some(("5", 2)));
        assert_eq!(xdotool_button(80), Some(("4", 1)));
        let wheel = ydotool_wheel_args(-160).unwrap();
        assert!(wheel.contains(&"--wheel".to_string()));
        assert_eq!(wheel.last().map(String::as_str), Some("-2"));
        assert!(!wheel.iter().any(|arg| arg == "Next" || arg == "Prior"));
        let click = xdotool_click_args(-48).unwrap();
        assert_eq!(click.first().map(String::as_str), Some("click"));
        assert_eq!(click.last().map(String::as_str), Some("5"));
    }

    #[test]
    fn wayland_is_not_treated_as_an_x11_session() {
        assert_eq!(session_kind("wayland", true, true), SessionKind::Wayland);
        assert_eq!(session_kind("x11", false, true), SessionKind::X11);
        assert_eq!(session_kind("", true, true), SessionKind::Wayland);
        assert_eq!(session_kind("", false, true), SessionKind::X11);
        assert_eq!(session_kind("", false, false), SessionKind::Unknown);
        assert!(unavailable_reason(SessionKind::Wayland).contains("GNOME"));
        assert!(unavailable_reason(SessionKind::X11).contains("xdotool"));
    }
}
