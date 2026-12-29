//! Grab pixels from the screen with the operating system's own tools.
//! When that fails, the caller is told. Nothing here invents a successful capture.

use image::RgbaImage;
#[cfg(not(windows))]
use std::path::PathBuf;
#[cfg(not(windows))]
use std::process::Command;
#[cfg(not(windows))]
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(not(windows))]
fn temp_png(tag: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("snapo-{tag}-{}-{nonce}.png", std::process::id()))
}

#[cfg(not(windows))]
fn load_png(path: &PathBuf) -> Result<RgbaImage, String> {
    let img = image::open(path)
        .map_err(|e| format!("could not read the captured picture: {e}"))?
        .to_rgba8();
    let _ = std::fs::remove_file(path);
    Ok(img)
}

#[cfg(not(windows))]
pub fn capture_screen(cursor: bool) -> Result<RgbaImage, String> {
    let path = temp_png("screen");
    let flag = if cursor { vec!["-C".to_string()] } else { Vec::new() };
    let args: Vec<&str> = flag.iter().map(|s| s.as_str()).collect();
    let run = capture_command(&path, &args);
    match run {
        Ok(out) if out.status.success() && path.exists() => load_png(&path),
        Ok(out) => {
            let _ = std::fs::remove_file(&path);
            let err = String::from_utf8_lossy(&out.stderr);
            let msg = err.trim();
            if msg.is_empty() {
                Err("the screen capture tool did not produce a picture".to_string())
            } else {
                Err(format!("screen capture failed: {msg}"))
            }
        }
        Err(e) => Err(format!("screen capture tool is not available: {e}")),
    }
}

/// Capture only the selected rectangle (without the pointer).
/// On macOS this is the fallback when ScreenCaptureKit streaming is unavailable.
pub fn capture_rect(
    display: u32,
    global_pts: [f32; 4],
    region_px: [f32; 4],
    out_w: u32,
    out_h: u32,
) -> Result<RgbaImage, String> {
    #[cfg(target_os = "macos")]
    {
        let _ = (display, region_px);
        let path = temp_png("r");
        let rect = format!(
            "{:.0},{:.0},{:.0},{:.0}",
            global_pts[0],
            global_pts[1],
            global_pts[2].max(1.0),
            global_pts[3].max(1.0)
        );
        let run = Command::new("/usr/sbin/screencapture")
            .args(["-x", "-t", "png", "-R", &rect])
            .arg(&path)
            .output();
        let img = match run {
            Ok(out) if out.status.success() && path.exists() => load_png(&path)?,
            _ => {
                let _ = std::fs::remove_file(&path);
                return Err("the selected area could not be captured".to_string());
            }
        };
        if img.width() == out_w && img.height() == out_h {
            Ok(img)
        } else {
            Ok(fit_dimensions(&img, out_w, out_h))
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = global_pts;
        let shot = capture_display(display, false)?;
        let img = crate::tools::crop(&shot, region_px);
        if img.width() == out_w && img.height() == out_h {
            Ok(img)
        } else {
            Ok(fit_dimensions(&img, out_w, out_h))
        }
    }
}

fn fit_dimensions(img: &RgbaImage, out_w: u32, out_h: u32) -> RgbaImage {
    let w = out_w.max(1);
    let h = out_h.max(1);
    let mut out = RgbaImage::new(w, h);
    let cw = img.width().min(w);
    let ch = img.height().min(h);
    for y in 0..ch {
        for x in 0..cw {
            out.put_pixel(x, y, *img.get_pixel(x, y));
        }
    }
    out
}

/// Start the macOS ScreenCaptureKit helper that streams raw RGBA frames of one
/// display sub-rectangle to stdout. Excludes this app's own windows and cursor.
#[cfg(target_os = "macos")]
pub fn start_scroll_stream(
    display: u32,
    local_pts: [f32; 4],
    out_w: u32,
    out_h: u32,
) -> std::io::Result<std::process::Child> {
    Command::new(env!("SNAPO_STREAM"))
        .args([
            display.to_string(),
            format!("{:.3}", local_pts[0]),
            format!("{:.3}", local_pts[1]),
            format!("{:.3}", local_pts[2]),
            format!("{:.3}", local_pts[3]),
            out_w.to_string(),
            out_h.to_string(),
            std::process::id().to_string(),
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
}

/// Take one display again, without the pointer unless asked.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn capture_display(index: u32, cursor: bool) -> Result<RgbaImage, String> {
    #[cfg(target_os = "macos")]
    {
        let path = temp_png(&format!("w{index}"));
        let mut args = vec!["-D".to_string(), index.to_string()];
        if cursor {
            args.insert(0, "-C".to_string());
        }
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        return match capture_command(&path, &refs) {
            Ok(out) if out.status.success() && path.exists() => load_png(&path),
            _ => {
                let _ = std::fs::remove_file(&path);
                Err("the display could not be captured".to_string())
            }
        };
    }
    #[cfg(windows)]
    {
        // 调用 win.rs capture_displays
        let grabs = crate::win::capture_displays(cursor)?;
        let grab = grabs.into_iter().find(|g| g.index == index).ok_or("the display could not be captured")?;
        Ok(std::sync::Arc::unwrap_or_clone(grab.image))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = index;
        capture_screen(cursor)
    }
}

#[cfg(not(windows))]
fn capture_command(path: &PathBuf, extra: &[&str]) -> std::io::Result<std::process::Output> {
    #[cfg(target_os = "macos")]
    {
        // The format follows the file name. BMP skips PNG's slow compression, which
        // matters for a retina display, so a still shot opens sooner.
        let format = path.extension().and_then(|e| e.to_str()).unwrap_or("png");
        let mut cmd = Command::new("/usr/sbin/screencapture");
        cmd.args(["-x", "-t", format]);
        cmd.args(extra);
        cmd.arg(path);
        return cmd.output();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let cursor = extra.iter().any(|flag| *flag == "-C");
        match linux_capture_to(path, cursor) {
            Ok(()) => Ok(std::process::Output {
                status: std::os::unix::process::ExitStatusExt::from_raw(0),
                stdout: Vec::new(),
                stderr: Vec::new(),
            }),
            Err(err) => Err(std::io::Error::other(err)),
        }
    }
}

/// Ask the desktop for screenshot permission while this window is still focused.
/// The picture taken here is thrown away; the real one is taken after the editor hides.
#[cfg(all(target_os = "linux", not(test)))]
pub fn prime_screenshot_access() -> Result<(), String> {
    if screenshot_allowed() {
        return Ok(());
    }
    let path = temp_png("permit");
    let result = portal_capture(&path, std::time::Duration::from_secs(60));
    let _ = std::fs::remove_file(&path);
    result
}

#[cfg(target_os = "linux")]
fn linux_capture_to(path: &PathBuf, cursor: bool) -> Result<(), String> {
    // The desktop portal does not take a pointer flag. gnome-screenshot does.
    match portal_capture(path, std::time::Duration::from_secs(15)) {
        Ok(()) => Ok(()),
        Err(err) if err.starts_with("portal:") => tool_capture(path, cursor).map_err(|tool| format!("{err} {tool}")),
        Err(err) => Err(err),
    }
}

#[cfg(target_os = "linux")]
fn tool_capture(path: &PathBuf, cursor: bool) -> Result<(), String> {
    let mut cmd = Command::new("gnome-screenshot");
    cmd.arg("-f").arg(path);
    if cursor {
        cmd.arg("-p");
    }
    match cmd.output() {
        Ok(out) if out.status.success() && path.exists() => Ok(()),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            let err = err.trim();
            if err.is_empty() {
                Err("gnome-screenshot did not write a picture.".into())
            } else {
                Err(format!("gnome-screenshot failed: {err}"))
            }
        }
        Err(err) => Err(format!("gnome-screenshot is not available ({err}).")),
    }
}

#[cfg(target_os = "linux")]
#[cfg_attr(test, allow(dead_code))]
fn screenshot_allowed() -> bool {
    let Ok(conn) = zbus::blocking::Connection::session() else {
        return false;
    };
    let Ok(proxy) = zbus::blocking::Proxy::new(
        &conn,
        "org.freedesktop.impl.portal.PermissionStore",
        "/org/freedesktop/impl/portal/PermissionStore",
        "org.freedesktop.impl.portal.PermissionStore",
    ) else {
        return false;
    };
    permission_yes(&proxy, "") || host_app_id().is_some_and(|id| permission_yes(&proxy, &id))
}

#[cfg(target_os = "linux")]
fn permission_yes(proxy: &zbus::blocking::Proxy, app: &str) -> bool {
    let Ok(perms): Result<Vec<String>, zbus::Error> = proxy.call("GetPermission", &("screenshot", "screenshot", app)) else {
        return false;
    };
    perms.iter().any(|perm| perm == "yes")
}

/// Desktop id the portal uses for this process, taken from its systemd app scope.
#[cfg(target_os = "linux")]
fn host_app_id() -> Option<String> {
    let text = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    for line in text.lines() {
        let path = line.rsplit(':').next().unwrap_or(line);
        for part in path.split('/') {
            if let Some(id) = app_id_from_unit(part) {
                return Some(id);
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn app_id_from_unit(unit: &str) -> Option<String> {
    let rest = unit.strip_prefix("app-")?;
    let rest = rest.strip_suffix(".scope").or_else(|| rest.strip_suffix(".slice"))?;
    let (body, random) = rest.rsplit_once('-')?;
    if random.is_empty() || !random.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        return None;
    }
    if body.is_empty() {
        None
    } else {
        Some(body.to_string())
    }
}

/// Take one full-screen picture through xdg-desktop-portal and store it at `path`.
#[cfg(target_os = "linux")]
fn portal_capture(path: &PathBuf, timeout: std::time::Duration) -> Result<(), String> {
    let path = path.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(portal_capture_blocking(&path));
    });
    match rx.recv_timeout(timeout) {
        Ok(result) => result,
        Err(_) => Err("The screenshot prompt did not finish. Try Capture again and allow the system dialog.".into()),
    }
}

#[cfg(target_os = "linux")]
fn portal_capture_blocking(path: &std::path::Path) -> Result<(), String> {
    use std::collections::HashMap;
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    let conn = zbus::blocking::Connection::session().map_err(|err| format!("portal: {err}"))?;
    let unique = conn
        .unique_name()
        .map(|name| name.trim_start_matches(':').replace('.', "_"))
        .ok_or_else(|| "portal: this process has no bus name".to_string())?;
    let token = format!(
        "snapo{}",
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos()
    );
    let request_path = format!("/org/freedesktop/portal/desktop/request/{unique}/{token}");
    let request = zbus::blocking::Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        request_path.as_str(),
        "org.freedesktop.portal.Request",
    )
    .map_err(|err| format!("portal: {err}"))?;
    let mut signals = request.receive_signal("Response").map_err(|err| format!("portal: {err}"))?;

    let portal = zbus::blocking::Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Screenshot",
    )
    .map_err(|err| format!("portal: {err}"))?;
    let options: HashMap<&str, Value> = HashMap::from([
        ("handle_token", Value::from(token)),
        ("interactive", Value::from(false)),
        ("modal", Value::from(false)),
    ]);
    let returned: OwnedObjectPath = portal
        .call("Screenshot", &("", options))
        .map_err(|err| format!("portal: {err}"))?;
    if returned.as_str() != request_path {
        return Err(format!("portal: unexpected request {returned}"));
    }
    let Some(message) = signals.next() else {
        return Err("portal: the screenshot request ended without a result".into());
    };
    let (response, results): (u32, HashMap<String, OwnedValue>) = message
        .body()
        .deserialize()
        .map_err(|err| format!("portal: {err}"))?;
    if response == 1 {
        return Err("Screen capture was cancelled.".into());
    }
    if response != 0 {
        return Err("The system did not allow a screenshot. Allow it when prompted, then try Capture again.".into());
    }
    let uri = results
        .get("uri")
        .and_then(owned_string)
        .ok_or_else(|| "portal: the screenshot had no file".to_string())?;
    place_screenshot(&uri, path)
}

#[cfg(target_os = "linux")]
fn owned_string(value: &zbus::zvariant::OwnedValue) -> Option<String> {
    String::try_from(value.clone()).ok()
}

#[cfg(target_os = "linux")]
fn place_screenshot(uri: &str, dest: &std::path::Path) -> Result<(), String> {
    let rest = uri
        .strip_prefix("file://")
        .ok_or_else(|| format!("unexpected screenshot location {uri}"))?;
    let src = std::path::PathBuf::from(percent_decode(rest));
    if src != dest {
        std::fs::copy(&src, dest).map_err(|err| format!("could not read the screenshot: {err}"))?;
        let _ = std::fs::remove_file(&src);
    }
    if dest.is_file() {
        Ok(())
    } else {
        Err("the screenshot file was empty".into())
    }
}

#[cfg(target_os = "linux")]
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// On-screen app windows, front to back, as x, y, w, h in global display points.
/// Returns an empty list, never a made-up window, when the platform cannot answer.
/// macOS: runs the `windows.swift` helper (CGWindowListCopyWindowInfo); no Python needed.
pub fn window_rects() -> Vec<([f32; 4], String)> {
    #[cfg(target_os = "macos")]
    {
        let Ok(out) = Command::new(env!("SNAPO_WINDOWS")).arg(std::process::id().to_string()).output() else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&out.stdout);
        return text
            .lines()
            .filter_map(|line| {
                let mut p = line.splitn(5, ' ');
                let mut num = || p.next()?.parse::<f32>().ok();
                let rect = [num()?, num()?, num()?, num()?];
                Some((rect, p.next().unwrap_or("").to_string()))
            })
            .collect();
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

// Window thumbnail list. 1 while thumbnails are taken, 2 when manifest.txt is ready, 4 on failure.
#[cfg(target_os = "macos")]
#[link(name = "snapopicker", kind = "dylib")]
extern "C" {
    fn snapo_window_gallery_start(pid: i32, dir: *const std::ffi::c_char) -> i32;
    fn snapo_window_gallery_poll(error_out: *mut std::ffi::c_char, error_cap: i32) -> i32;
    fn snapo_window_gallery_cancel();
}

pub enum WindowPickerUpdate {
    // Constructed on macOS only; kept for cross-platform match arms.
    #[allow(dead_code)]
    Running,
    #[allow(dead_code)]
    Ready,
    #[allow(dead_code)]
    Cancelled,
    Failed(String),
}

/// Take thumbnails of the on-screen windows into `dir` (writes manifest.txt).
pub fn begin_window_gallery(dir: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let text = dir.to_string_lossy();
        let c = std::ffi::CString::new(text.as_ref()).map_err(|_| "bad capture path".to_string())?;
        let rc = unsafe { snapo_window_gallery_start(std::process::id() as i32, c.as_ptr()) };
        return match rc {
            0 => Ok(()),
            2 => Err("Finish the window picker already open.".into()),
            _ => Err("The window picker did not open.".into()),
        };
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = dir;
        Err("Window capture is available on macOS.".into())
    }
}

pub fn poll_window_gallery() -> WindowPickerUpdate {
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0 as std::ffi::c_char; 512];
        let code = unsafe { snapo_window_gallery_poll(buf.as_mut_ptr(), buf.len() as i32) };
        return match code {
            1 => WindowPickerUpdate::Running,
            2 => WindowPickerUpdate::Ready,
            4 => {
                let msg = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }
                    .to_string_lossy()
                    .trim()
                    .to_string();
                if msg.is_empty() {
                    WindowPickerUpdate::Failed("The window list could not be taken.".into())
                } else {
                    WindowPickerUpdate::Failed(msg)
                }
            }
            _ => WindowPickerUpdate::Cancelled,
        };
    }
    #[cfg(not(target_os = "macos"))]
    {
        WindowPickerUpdate::Failed("Window capture is available on macOS.".into())
    }
}

pub fn cancel_window_gallery() {
    #[cfg(target_os = "macos")]
    unsafe {
        snapo_window_gallery_cancel();
    }
}

/// Capture one window by id, without its shadow, into `path`.
pub fn capture_window_id(id: u32, path: &std::path::Path) -> Result<std::process::Child, String> {
    #[cfg(target_os = "macos")]
    {
        return std::process::Command::new("/usr/sbin/screencapture")
            .args(["-x", "-o", "-l", &id.to_string()])
            .arg(path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|err| format!("could not capture that window: {err}"));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (id, path);
        Err("Window capture is available on macOS.".into())
    }
}

/// Record a screen rectangle to a movie until the process is interrupted.
pub fn start_movie(x: f32, y: f32, w: f32, h: f32, path: &std::path::Path, cursor: bool) -> Result<std::process::Child, String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    #[cfg(target_os = "macos")]
    {
        let rect = format!("{x:.0},{y:.0},{w:.0},{h:.0}");
        let mut args = vec!["-v".to_string()];
        if cursor {
            args.push("-C".into());
        }
        args.push("-R".into());
        args.push(rect);
        args.push(path.to_string_lossy().to_string());
        Command::new("/usr/sbin/screencapture")
            .args(&args)
            .stdin(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("could not start the video recorder: {e}"))
    }
    #[cfg(target_os = "linux")]
    {
        linux_start_movie(x, y, w, h, path, cursor)
    }
    #[cfg(windows)]
    {
        // 调用 win.rs start_movie
        crate::win::start_movie([x, y, w, h], path, cursor)
    }
}

#[cfg(target_os = "linux")]
fn linux_start_movie(x: f32, y: f32, w: f32, h: f32, path: &std::path::Path, cursor: bool) -> Result<std::process::Child, String> {
    let mut child = Command::new("/usr/bin/python3")
        .arg("-c")
        .arg(include_str!("../../record.py"))
        .arg(format!("{x:.0}"))
        .arg(format!("{y:.0}"))
        .arg(format!("{w:.0}"))
        .arg(format!("{h:.0}"))
        .arg(if cursor { "1" } else { "0" })
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|err| format!("could not start the video recorder: {err}"))?;
    let stdout = child.stdout.take().ok_or_else(|| "the video recorder has no status pipe".to_string())?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = std::io::BufRead::read_line(&mut std::io::BufReader::new(stdout), &mut line);
        let _ = tx.send(line);
    });
    match rx.recv_timeout(std::time::Duration::from_secs(12)) {
        Ok(line) if line.starts_with("ready") => Ok(child),
        Ok(line) => {
            let _ = child.kill();
            let _ = child.wait();
            let msg = line.trim().strip_prefix("error ").unwrap_or(line.trim());
            if msg.is_empty() {
                Err("the video recorder stopped before it was ready".into())
            } else {
                Err(msg.to_string())
            }
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            Err("the video recorder did not start".into())
        }
    }
}

/// `screencapture -v` loses an interrupt that arrives while it is still starting
/// (about the first 0.2 s). It then never exits and never writes the file, so a
/// quick Stop or Pause would hang the caller and drop the piece.
const MIN_RECORDER_UPTIME: std::time::Duration = std::time::Duration::from_millis(900);
const RECORDER_EXIT_PATIENCE: std::time::Duration = std::time::Duration::from_secs(10);

/// Ask the recorder to stop. Does not wait.
pub fn interrupt_movie(child: &std::process::Child) {
    #[cfg(windows)]
    if let Some(mut keys) = child.stdin.as_ref() {
        // Windows has no interrupt for one process. ffmpeg closes the file on `q`.
        let _ = std::io::Write::write_all(&mut keys, b"q");
    }
    #[cfg(not(windows))]
    let _ = Command::new("kill").args(["-INT", &child.id().to_string()]).status();
}

/// Stop the recorder and wait until the file is closed. Blocks, so run it off
/// the UI thread. Returns false when the recorder had to be killed, which means
/// the file was not written.
pub fn finish_movie(child: &mut std::process::Child, started: std::time::Instant) -> bool {
    let up = started.elapsed();
    if up < MIN_RECORDER_UPTIME {
        std::thread::sleep(MIN_RECORDER_UPTIME - up);
    }
    let begun = std::time::Instant::now();
    let mut last_signal: Option<std::time::Instant> = None;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) => {}
            Err(_) => return false,
        }
        if begun.elapsed() > RECORDER_EXIT_PATIENCE {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        if last_signal.map_or(true, |t| t.elapsed() > std::time::Duration::from_secs(2)) {
            interrupt_movie(child);
            last_signal = Some(std::time::Instant::now());
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}

/// One display's pixels, taken before any of our windows cover it.
#[derive(Clone)]
pub struct DisplayGrab {
    pub index: u32,
    pub origin: [f32; 2],
    pub size_pts: [f32; 2],
    pub image: std::sync::Arc<RgbaImage>,
}

/// One display in real pixels, as Windows reports it.
#[cfg(any(test, windows))]
#[derive(Clone, Copy)]
pub struct Monitor {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f32,
}

/// The real pixels under `points`, on the display that holds its middle. The
/// video encoder needs an even width and height.
#[cfg(any(test, windows))]
pub fn movie_pixels(points: [f32; 4], displays: &[Monitor]) -> Option<[i32; 4]> {
    let middle = [points[0] + points[2] * 0.5, points[1] + points[3] * 0.5];
    let m = displays.iter().find(|m| {
        let (x, y) = (middle[0] * m.scale - m.left as f32, middle[1] * m.scale - m.top as f32);
        x >= 0.0 && y >= 0.0 && x < m.width as f32 && y < m.height as f32
    })?;
    let px = points.map(|v| (v * m.scale).round() as i32);
    let (x, y) = (px[0].max(m.left), px[1].max(m.top));
    let w = px[2].min(m.left + m.width - x) & !1;
    let h = px[3].min(m.top + m.height - y) & !1;
    (w > 0 && h > 0).then_some([x, y, w, h])
}

/// Capture every active display. The editor must already be off the screen.
#[cfg(windows)]
pub fn capture_displays(cursor: bool, _pixels_per_point: f32) -> Result<Vec<DisplayGrab>, String> {
    // 调用 win.rs capture_displays
    crate::win::capture_displays(cursor)
}

/// Capture every active display. The editor must already be off the screen.
#[cfg(not(windows))]
pub fn capture_displays(cursor: bool, pixels_per_point: f32) -> Result<Vec<DisplayGrab>, String> {
    let list = display_list();
    if list.is_empty() {
        let image = capture_screen(cursor)?;
        let w = image.width() as f32;
        let h = image.height() as f32;
        let scale = if pixels_per_point.is_finite() && pixels_per_point >= 1.0 {
            pixels_per_point
        } else {
            1.0
        };
        return Ok(vec![DisplayGrab {
            index: 1,
            origin: [0.0, 0.0],
            size_pts: [w / scale, h / scale],
            image: std::sync::Arc::new(image),
        }]);
    }
    // One screencapture per display, side by side: they take the same time as one.
    let out: Vec<DisplayGrab> = std::thread::scope(|s| {
        let jobs: Vec<_> = list
            .into_iter()
            .map(|(index, origin, size_pts, _pw, _ph)| {
                s.spawn(move || {
                    let path = temp_png(&format!("d{index}")).with_extension("bmp");
                    let mut args = vec!["-D".to_string(), index.to_string()];
                    if cursor {
                        args.insert(0, "-C".to_string());
                    }
                    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                    match capture_command(&path, &arg_refs) {
                        Ok(result) if result.status.success() && path.exists() => load_png(&path).ok().map(|mut image| {
                            // A BMP from screencapture carries no usable alpha.
                            image.pixels_mut().for_each(|p| p.0[3] = 255);
                            DisplayGrab { index, origin, size_pts, image: std::sync::Arc::new(image) }
                        }),
                        _ => {
                            let _ = std::fs::remove_file(&path);
                            None
                        }
                    }
                })
            })
            .collect();
        jobs.into_iter().filter_map(|job| job.join().ok().flatten()).collect()
    });
    if out.is_empty() {
        Err("no display could be captured".into())
    } else {
        Ok(out)
    }
}

#[cfg(target_os = "macos")]
fn display_list() -> Vec<(u32, [f32; 2], [f32; 2], u32, u32)> {
    let Ok(out) = Command::new(env!("SNAPO_DISPLAYS")).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut rows = Vec::new();
    for line in text.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() != 7 {
            continue;
        }
        let Ok(index) = p[0].parse::<u32>() else { continue };
        let Ok(x) = p[1].parse::<f32>() else { continue };
        let Ok(y) = p[2].parse::<f32>() else { continue };
        let Ok(w) = p[3].parse::<f32>() else { continue };
        let Ok(h) = p[4].parse::<f32>() else { continue };
        let Ok(pw) = p[5].parse::<u32>() else { continue };
        let Ok(ph) = p[6].parse::<u32>() else { continue };
        if w < 2.0 || h < 2.0 {
            continue;
        }
        rows.push((index, [x, y], [w, h], pw, ph));
    }
    rows
}

#[cfg(not(any(target_os = "macos", windows)))]
fn display_list() -> Vec<(u32, [f32; 2], [f32; 2], u32, u32)> {
    Vec::new()
}

pub fn permission_hint() -> String {
    if cfg!(target_os = "macos") {
        "The picture came back blank. On macOS, open System Settings → Privacy & Security → Screen Recording, turn Snapo on, then capture again.".to_string()
    } else if cfg!(target_os = "windows") {
        "The picture came back blank. Check that this app is allowed to capture the screen.".to_string()
    } else {
        "The picture came back blank. The capture tool may be missing a permission or a running session.".to_string()
    }
}

#[cfg(test)]
mod monitor_tests {
    use super::{movie_pixels, Monitor};

    #[test]
    fn a_recording_area_becomes_real_pixels_of_its_own_display() {
        let displays = [
            Monitor { left: 0, top: 0, width: 2880, height: 1620, scale: 1.5 },
            Monitor { left: -1920, top: 100, width: 1920, height: 1080, scale: 1.0 },
        ];
        assert_eq!(movie_pixels([40.0, 20.0, 100.0, 50.0], &displays), Some([60, 30, 150, 74]), "an odd height loses one row");
        assert_eq!(movie_pixels([-1900.0, 120.0, 300.0, 200.0], &displays), Some([-1900, 120, 300, 200]));
        assert_eq!(movie_pixels([1890.0, 1050.0, 40.0, 40.0], &displays), Some([2835, 1575, 44, 44]), "the area stays on the display");
        assert_eq!(movie_pixels([9000.0, 0.0, 40.0, 40.0], &displays), None);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod recorder_tests {
    /// Needs Screen Recording permission, so it only runs on request:
    /// `cargo test quick_stop -- --ignored`
    #[test]
    #[ignore]
    fn quick_stop_never_hangs_and_still_writes_the_file() {
        let dir = std::env::temp_dir().join(format!("snapo-rec-{}", std::process::id()));
        for round in 0..6 {
            let path = dir.join(format!("q{round}.mov"));
            let started = std::time::Instant::now();
            let mut child = super::start_movie(100.0, 100.0, 300.0, 200.0, &path, false).unwrap();
            let exited = super::finish_movie(&mut child, started);
            assert!(exited, "round {round}: the recorder had to be killed");
            assert!(path.is_file(), "round {round}: no file");
            assert!(started.elapsed() < std::time::Duration::from_secs(5), "round {round}: too slow");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
