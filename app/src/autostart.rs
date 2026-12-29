//! Launch Snapo when the user logs in. macOS uses a LaunchAgent; Ubuntu and
//! other desktops use an XDG autostart entry. The files on disk are the source
//! of truth, so turning the item off in System Settings shows up here too.
//! Windows keeps the item in the registry (win.rs).

#[cfg(any(test, not(windows)))]
use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;

// 调用 win.rs autostart_on、set_autostart
#[cfg(windows)]
pub use crate::win::{autostart_on as enabled, set_autostart as set};

#[cfg(target_os = "macos")]
const LABEL: &str = "local.snapo.app";
#[cfg(target_os = "linux")]
const DESKTOP_NAME: &str = "snapo.desktop";

#[cfg(all(test, not(windows)))]
thread_local! {
    static TEST_HOME: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Whether a login item is currently registered for this user.
#[cfg(not(windows))]
pub fn enabled() -> bool {
    let Some(path) = entry_path() else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return false;
    };
    entry_enabled(&text)
}

/// Register or remove the login item. Rewrites the launch path when turning it on.
#[cfg(not(windows))]
pub fn set(on: bool) -> Result<(), String> {
    let path = entry_path().ok_or_else(|| "Could not find the home folder.".to_string())?;
    if !on {
        if path.is_file() {
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, entry_text(&exe)).map_err(|e| e.to_string())
}

/// If login launch is on, point it at the binary that is running now.
pub fn refresh() {
    if enabled() {
        let _ = set(true);
    }
}

#[cfg(not(windows))]
fn home_dir() -> Option<PathBuf> {
    #[cfg(test)]
    {
        if let Some(home) = TEST_HOME.with(|cell| cell.borrow().clone()) {
            return Some(home);
        }
    }
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(not(windows))]
fn entry_path() -> Option<PathBuf> {
    let home = home_dir()?;
    #[cfg(target_os = "macos")]
    {
        return Some(home.join("Library/LaunchAgents").join(format!("{LABEL}.plist")));
    }
    #[cfg(target_os = "linux")]
    {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        // Tests pin HOME; keep the autostart file under that folder too.
        #[cfg(test)]
        if TEST_HOME.with(|cell| cell.borrow().is_some()) {
            return Some(home.join(".config/autostart").join(DESKTOP_NAME));
        }
        return Some(config.join("autostart").join(DESKTOP_NAME));
    }
}

#[cfg(not(windows))]
fn entry_enabled(text: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        if desktop_flag(text, "Hidden") {
            return false;
        }
        if let Some(value) = desktop_value(text, "X-GNOME-Autostart-enabled") {
            return !value.eq_ignore_ascii_case("false");
        }
        return true;
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = text;
        true
    }
}

#[cfg(not(windows))]
fn entry_text(exe: &Path) -> String {
    #[cfg(target_os = "macos")]
    {
        return macos_plist(&macos_args(exe));
    }
    #[cfg(not(target_os = "macos"))]
    {
        linux_desktop(exe)
    }
}

#[cfg(any(test, target_os = "linux"))]
fn linux_desktop(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Snapo\n\
         Comment=截取一块屏幕，标注后再存成图片\n\
         Exec={}\n\
         Icon=snapo\n\
         Terminal=false\n\
         Categories=Graphics;Utility;\n\
         X-GNOME-Autostart-enabled=true\n\
         Hidden=false\n",
        desktop_exec(exe)
    )
}

#[cfg(any(test, target_os = "linux"))]
fn desktop_exec(exe: &Path) -> String {
    let raw = exe.to_string_lossy();
    if raw.chars().any(|ch| ch.is_whitespace() || matches!(ch, '"' | '\\' | '\'' | '$' | '`')) {
        format!("\"{}\"", raw.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        raw.into_owned()
    }
}

#[cfg(target_os = "linux")]
fn desktop_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    for line in text.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix(key).and_then(|rest| rest.strip_prefix('=')) {
            return Some(value.trim());
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn desktop_flag(text: &str, key: &str) -> bool {
    desktop_value(text, key).is_some_and(|value| value.eq_ignore_ascii_case("true"))
}

#[cfg(target_os = "macos")]
fn macos_args(exe: &Path) -> Vec<String> {
    if let Some(app) = exe.ancestors().find(|path| path.extension().and_then(|ext| ext.to_str()) == Some("app")) {
        return vec!["/usr/bin/open".into(), "-a".into(), app.display().to_string()];
    }
    vec![exe.display().to_string()]
}

#[cfg(target_os = "macos")]
fn macos_plist(args: &[String]) -> String {
    let mut body = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
         \t<key>Label</key>\n\
         \t<string>",
    );
    body.push_str(LABEL);
    body.push_str("</string>\n\t<key>ProgramArguments</key>\n\t<array>\n");
    for arg in args {
        body.push_str("\t\t<string>");
        body.push_str(&xml_escape(arg));
        body.push_str("</string>\n");
    }
    body.push_str(
        "\t</array>\n\
         \t<key>RunAtLoad</key>\n\
         \t<true/>\n\
         \t<key>LimitLoadToSessionType</key>\n\
         \t<string>Aqua</string>\n\
         </dict>\n\
         </plist>\n",
    );
    body
}

#[cfg(target_os = "macos")]
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    fn with_home(run: impl FnOnce(&Path)) {
        let dir = std::env::temp_dir().join(format!(
            "snapo-autostart-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TEST_HOME.with(|cell| *cell.borrow_mut() = Some(dir.clone()));
        run(&dir);
        TEST_HOME.with(|cell| *cell.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(not(windows))]
    #[test]
    fn turning_login_launch_on_and_off_writes_then_removes_the_entry() {
        with_home(|_| {
            assert!(!enabled(), "a fresh home has no login item");
            set(true).expect("register login launch");
            assert!(enabled(), "the entry should be on after set(true)");
            let path = entry_path().expect("entry path");
            let text = std::fs::read_to_string(&path).unwrap();
            let exe = std::env::current_exe().unwrap();
            assert!(text.contains(&exe.display().to_string()) || text.contains("/usr/bin/open"), "entry launches this binary: {text}");
            set(false).expect("remove login launch");
            assert!(!enabled(), "the entry should be gone after set(false)");
            assert!(!path.exists());
        });
    }

    #[test]
    fn a_linux_desktop_entry_quotes_a_path_with_spaces() {
        let text = linux_desktop(Path::new("/opt/Snapo App/snapo"));
        assert!(text.contains("Exec=\"/opt/Snapo App/snapo\""));
        assert!(text.contains("X-GNOME-Autostart-enabled=true"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn gnome_can_disable_the_desktop_entry_without_deleting_it() {
        assert!(!entry_enabled("[Desktop Entry]\nHidden=true\n"));
        assert!(!entry_enabled("[Desktop Entry]\nX-GNOME-Autostart-enabled=false\n"));
        assert!(entry_enabled("[Desktop Entry]\nExec=snapo\n"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_bundled_mac_app_is_opened_through_launch_services() {
        let args = macos_args(Path::new("/Applications/Snapo.app/Contents/MacOS/snapo"));
        assert_eq!(args, ["/usr/bin/open", "-a", "/Applications/Snapo.app"]);
        let plist = macos_plist(&args);
        assert!(plist.contains("<string>local.snapo.app</string>"));
        assert!(plist.contains("<string>/Applications/Snapo.app</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>"));
    }
}
