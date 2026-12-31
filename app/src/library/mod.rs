//! Saved captures live in the user's own data folder. The recent tray and the
//! library page read the same list.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::model::{Mark, Style};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub created: i64,
    pub tags: Vec<String>,
    pub width: u32,
    pub height: u32,
    pub scale: u32,
    /// Seconds, when this card is a video. Zero for a still picture.
    #[serde(default)]
    pub duration: f32,
    /// File name inside images/, when this card opens in the video editor.
    #[serde(default)]
    pub video: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DocumentFile {
    name: String,
    scale: u32,
    tags: Vec<String>,
    marks: Vec<Mark>,
    style: Style,
}

#[derive(Clone, Debug)]
pub struct Library {
    pub dir: PathBuf,
    pub items: Vec<Item>,
    /// A library card the person just deleted. Files sit in `trash/` until undo or expiry.
    pub trashed: Option<Item>,
}

impl Library {
    pub fn open() -> Self {
        Self::in_dir(image_save_dir())
    }

    pub fn in_dir(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(dir.join("images"));
        let mut lib = Self { dir, items: Vec::new(), trashed: None };
        lib.reload();
        lib
    }

    pub fn memory() -> Self {
        Self {
            dir: PathBuf::from("snapo-memory"),
            items: Vec::new(),
            trashed: None,
        }
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("library.json")
    }

    pub fn reload(&mut self) {
        let path = self.index_path();
        if !path.is_file() {
            return;
        }
        self.items = match read_index(&self.dir) {
            Ok(items) => items,
            Err(_) => {
                // The next save writes a new index. Keep the damaged one so its records can be recovered.
                let _ = std::fs::rename(&path, self.dir.join(format!("library.json.broken-{}", now_secs())));
                Vec::new()
            }
        };
        let before = self.items.len();
        let missing: Vec<String> = self
            .items
            .iter()
            .filter(|it| !self.image_path(&it.id).is_file())
            .map(|it| it.id.clone())
            .collect();
        self.items.retain(|it| !missing.iter().any(|id| id == &it.id));
        // A picture that will not open leaves the list, but its files are never deleted here.
        // The header is enough: decoding every picture held up the launch of a large library.
        let broken: Vec<String> = self
            .items
            .iter()
            .filter(|it| image::image_dimensions(self.image_path(&it.id)).is_err())
            .map(|it| it.id.clone())
            .collect();
        self.items.retain(|it| !broken.contains(&it.id));
        self.items.sort_by(|a, b| b.created.cmp(&a.created));
        if self.items.len() != before {
            self.save_index();
        }
    }

    fn save_index(&self) {
        let _ = write_index(&self.dir, &self.items);
    }

    pub fn image_path(&self, id: &str) -> PathBuf {
        self.dir.join("images").join(format!("{id}.png"))
    }

    pub fn doc_path(&self, id: &str) -> PathBuf {
        self.dir.join("images").join(format!("{id}.json"))
    }

    pub fn upsert(&mut self, item: Item, png: &[u8], marks: &[Mark], style: &Style) {
        if let Some(existing) = self.items.iter_mut().find(|it| it.id == item.id) {
            *existing = item.clone();
        } else {
            self.items.insert(0, item.clone());
        }
        self.items.sort_by(|a, b| b.created.cmp(&a.created));
        let _ = std::fs::create_dir_all(self.dir.join("images"));
        // Same temporary-file swap as the index: a crash must not leave half a picture.
        let path = self.image_path(&item.id);
        let tmp = path.with_extension("png.tmp");
        if std::fs::write(&tmp, png).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
        let doc = DocumentFile {
            name: item.name.clone(),
            scale: item.scale,
            tags: item.tags.clone(),
            marks: marks.to_vec(),
            style: style.clone(),
        };
        if let Ok(text) = serde_json::to_string_pretty(&doc) {
            let _ = std::fs::write(self.doc_path(&item.id), text);
        }
        self.save_index();
    }

    /// Rewrite the sidecar only. The picture file stays the untouched capture,
    /// so marks can be moved again after a restart instead of being baked in.
    pub fn write_doc(&self, id: &str, name: &str, scale: u32, marks: &[Mark], style: &Style) -> bool {
        let Some(item) = self.items.iter().find(|it| it.id == id) else {
            return false;
        };
        let doc = DocumentFile {
            name: name.to_string(),
            scale,
            tags: item.tags.clone(),
            marks: marks.to_vec(),
            style: style.clone(),
        };
        let Ok(text) = serde_json::to_string_pretty(&doc) else {
            return false;
        };
        if std::fs::create_dir_all(self.dir.join("images")).is_err() {
            return false;
        }
        let path = self.doc_path(id);
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_err() {
            return false;
        }
        std::fs::rename(&tmp, &path).is_ok()
    }

    /// Move the picture aside so Undo can put it back. Nothing is deleted yet.
    pub fn move_to_trash(&mut self, id: &str) -> Option<Item> {
        let item = self.items.iter().find(|it| it.id == id)?.clone();
        // Undo reaches one deletion back, so the one before it is final now.
        if let Some(last) = self.trashed.clone() {
            self.purge_trash(&last.id);
        }
        let trash = self.dir.join("trash");
        let _ = std::fs::create_dir_all(&trash);
        let _ = std::fs::rename(self.image_path(id), trash.join(format!("{id}.png")));
        let _ = std::fs::rename(self.doc_path(id), trash.join(format!("{id}.json")));
        if !item.video.is_empty() {
            let _ = std::fs::rename(self.dir.join("images").join(&item.video), trash.join(&item.video));
        }
        self.items.retain(|it| it.id != id);
        self.save_index();
        self.trashed = Some(item.clone());
        Some(item)
    }

    pub fn restore_trash(&mut self, item: &Item) {
        let trash = self.dir.join("trash");
        let id = &item.id;
        let _ = std::fs::create_dir_all(self.dir.join("images"));
        let _ = std::fs::rename(trash.join(format!("{id}.png")), self.image_path(id));
        let _ = std::fs::rename(trash.join(format!("{id}.json")), self.doc_path(id));
        if !item.video.is_empty() {
            let _ = std::fs::rename(trash.join(&item.video), self.dir.join("images").join(&item.video));
        }
        self.items.insert(0, item.clone());
        self.trashed = None;
        self.save_index();
    }

    pub fn purge_trash(&mut self, id: &str) {
        let trash = self.dir.join("trash");
        let _ = std::fs::remove_file(trash.join(format!("{id}.png")));
        let _ = std::fs::remove_file(trash.join(format!("{id}.json")));
        if let Some(item) = self.trashed.clone() {
            if !item.video.is_empty() {
                let _ = std::fs::remove_file(trash.join(&item.video));
            }
        }
        if self.trashed.as_ref().is_some_and(|it| it.id == id) {
            self.trashed = None;
        }
    }

    pub fn load_doc(&self, id: &str) -> Option<(String, u32, Vec<Mark>, Style)> {
        let bytes = std::fs::read(self.doc_path(id)).ok()?;
        let doc: DocumentFile = serde_json::from_slice(&bytes).ok()?;
        Some((doc.name, doc.scale, doc.marks, doc.style))
    }
}

/// Folder that holds `save_dir.txt`. Preferences stay here when pictures move.
fn save_dir_file(config_home: &std::path::Path) -> PathBuf {
    config_home.join("save_dir.txt")
}

/// Where captured pictures are stored. A missing or unusable choice falls back to `fallback`.
pub fn read_image_save_dir(config_home: &std::path::Path, fallback: &std::path::Path) -> PathBuf {
    let Ok(text) = std::fs::read_to_string(save_dir_file(config_home)) else {
        return fallback.to_path_buf();
    };
    let raw = text.trim();
    if raw.is_empty() {
        return fallback.to_path_buf();
    }
    let path = PathBuf::from(if raw.len() > 1 { raw.trim_end_matches(['/', '\\']) } else { raw });
    if path.is_dir() { path } else { fallback.to_path_buf() }
}

pub fn image_save_dir() -> PathBuf {
    let home = data_dir();
    read_image_save_dir(&home, &home)
}

pub fn same_dir(a: &std::path::Path, b: &std::path::Path) -> bool {
    if a == b {
        return true;
    }
    let Ok(a) = std::fs::canonicalize(a) else {
        return false;
    };
    std::fs::canonicalize(b).is_ok_and(|b| a == b)
}

/// A folder without an index is an empty library. An index that cannot be read is an error.
fn read_index(dir: &std::path::Path) -> Result<Vec<Item>, String> {
    let path = dir.join("library.json");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_index(dir: &std::path::Path, items: &[Item]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    let path = dir.join("library.json");
    let tmp = dir.join("library.json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Move indexed screenshots from `from` into `to`. Each record is the picture,
/// its sidecar, and the video file named on the card. `on_step(done, total)`
/// runs once up front and again after every record. Returns `(moved, kept)`.
pub fn move_records(
    from: &std::path::Path,
    to: &std::path::Path,
    on_step: &mut dyn FnMut(usize, usize),
) -> Result<(usize, usize), String> {
    if same_dir(from, to) {
        on_step(0, 0);
        return Ok((0, 0));
    }
    let source = read_index(from)?;
    let mut dest = read_index(to)?;
    let total = source.len();
    on_step(0, total);
    if total == 0 {
        return Ok((0, 0));
    }
    std::fs::create_dir_all(to.join("images")).map_err(|e| e.to_string())?;
    let shift = |src: &std::path::Path, dst: &std::path::Path| -> Result<(), String> {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if std::fs::rename(src, dst).is_ok() {
            return Ok(());
        }
        std::fs::copy(src, dst).map_err(|e| e.to_string())?;
        std::fs::remove_file(src).map_err(|e| e.to_string())
    };
    let mut stay = vec![true; source.len()];
    let mut moved = 0usize;
    let mut kept = 0usize;
    for i in 0..source.len() {
        let item = &source[i];
        let png_name = format!("{}.png", item.id);
        let src_png = from.join("images").join(&png_name);
        if !src_png.is_file() {
            stay[i] = false;
            on_step(i + 1, total);
            continue;
        }
        let dst_png = to.join("images").join(&png_name);
        if dest.iter().any(|it| it.id == item.id) || dst_png.is_file() {
            kept += 1;
            on_step(i + 1, total);
            continue;
        }
        let mut names = vec![png_name, format!("{}.json", item.id)];
        if !item.video.is_empty() {
            names.push(item.video.clone());
        }
        let blocked = names.iter().any(|name| {
            let src = from.join("images").join(name);
            let dst = to.join("images").join(name);
            src.is_file() && dst.is_file()
        });
        if blocked {
            kept += 1;
            on_step(i + 1, total);
            continue;
        }
        let mut shifted = Vec::new();
        let mut failed = None;
        for name in &names {
            let src = from.join("images").join(name);
            if !src.is_file() {
                continue;
            }
            let dst = to.join("images").join(name);
            if let Err(err) = shift(&src, &dst) {
                failed = Some(err);
                break;
            }
            shifted.push(name.clone());
        }
        if let Some(err) = failed {
            for name in shifted.iter().rev() {
                let _ = shift(&to.join("images").join(name), &from.join("images").join(name));
            }
            let left: Vec<Item> = source
                .iter()
                .enumerate()
                .filter(|(n, _)| stay[*n])
                .map(|(_, it)| it.clone())
                .collect();
            let _ = write_index(from, &left);
            return Err(err);
        }
        dest.insert(0, item.clone());
        if let Err(err) = write_index(to, &dest) {
            dest.remove(0);
            for name in shifted.iter().rev() {
                let _ = shift(&to.join("images").join(name), &from.join("images").join(name));
            }
            let left: Vec<Item> = source
                .iter()
                .enumerate()
                .filter(|(n, _)| stay[*n])
                .map(|(_, it)| it.clone())
                .collect();
            let _ = write_index(from, &left);
            return Err(err);
        }
        stay[i] = false;
        moved += 1;
        on_step(i + 1, total);
    }
    let left: Vec<Item> = source
        .into_iter()
        .enumerate()
        .filter(|(i, _)| stay[*i])
        .map(|(_, it)| it)
        .collect();
    write_index(from, &left)?;
    Ok((moved, kept))
}

/// Remember `dir` for the next launch. Choosing the default folder clears the override.
pub fn write_image_save_dir(dir: &std::path::Path) -> bool {
    let home = data_dir();
    if std::fs::create_dir_all(&home).is_err() || std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    // On Windows `canonicalize` gives a `\\?\` path, which would show up in the settings.
    let full = |p: &std::path::Path| if cfg!(windows) { std::path::absolute(p) } else { std::fs::canonicalize(p) };
    let dir = full(dir).unwrap_or_else(|_| dir.to_path_buf());
    let home_key = full(&home).unwrap_or_else(|_| home.clone());
    let file = save_dir_file(&home);
    if dir == home_key {
        let _ = std::fs::remove_file(file);
        return true;
    }
    std::fs::write(file, format!("{}\n", dir.display())).is_ok()
}

pub fn data_dir() -> PathBuf {
    // Windows sets APPDATA, and usually no HOME.
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        return prefer_renamed(appdata.join("Snapo"), appdata.join("Snapwise"));
    }
    if let Ok(home) = std::env::var("HOME") {
        let home = PathBuf::from(home);
        if cfg!(target_os = "macos") {
            return prefer_renamed(
                home.join("Library/Application Support/Snapo"),
                home.join("Library/Application Support/Snapwise"),
            );
        }
        return prefer_renamed(
            home.join(".local/share/snapo"),
            home.join(".local/share/snapwise"),
        );
    }
    PathBuf::from("snapo-data")
}

/// Keep library files when upgrading from the previous app name.
fn prefer_renamed(neu: PathBuf, old: PathBuf) -> PathBuf {
    if !neu.exists() && old.exists() {
        let _ = std::fs::rename(&old, &neu);
    }
    neu
}

pub fn new_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{nanos:x}")
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// Local date and time of a saved capture, as `YYYY-MM-DD HH:MM:SS`.
pub fn format_created(secs: i64) -> String {
    #[cfg(windows)]
    {
        return crate::win::format_created(secs);
    }
    #[cfg(not(windows))]
    unix_format_created(secs)
}

#[cfg(not(windows))]
fn unix_format_created(secs: i64) -> String {
    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        tm_gmtoff: i64,
        tm_zone: *const std::ffi::c_char,
    }
    extern "C" {
        fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    }
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null(),
    };
    // SAFETY: `tm` is a C `tm` for this platform, and `secs` lives across the call.
    if unsafe { localtime_r(&secs, &mut tm) }.is_null() {
        return format!("{secs}");
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_or_missing_save_folder_falls_back() {
        let home = std::env::temp_dir().join(format!("snapo-save-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let fallback = home.join("default");
        std::fs::create_dir_all(&fallback).unwrap();
        assert_eq!(read_image_save_dir(&home, &fallback), fallback);

        let custom = home.join("pics");
        std::fs::create_dir_all(&custom).unwrap();
        std::fs::write(save_dir_file(&home), format!("{}\n", custom.display())).unwrap();
        assert_eq!(read_image_save_dir(&home, &fallback), custom);

        std::fs::write(save_dir_file(&home), "/no/such/snapo/folder\n").unwrap();
        assert_eq!(read_image_save_dir(&home, &fallback), fallback);
        let _ = std::fs::remove_dir_all(&home);
    }

    fn sample(id: &str, video: bool) -> Item {
        Item {
            id: id.into(),
            name: id.into(),
            created: 10,
            tags: Vec::new(),
            width: 2,
            height: 2,
            scale: 1,
            duration: 0.0,
            video: if video { format!("{id}.mp4") } else { String::new() },
        }
    }

    fn plant(dir: &std::path::Path, item: &Item, png: &[u8]) {
        let images = dir.join("images");
        std::fs::create_dir_all(&images).unwrap();
        std::fs::write(images.join(format!("{}.png", item.id)), png).unwrap();
        std::fs::write(images.join(format!("{}.json", item.id)), b"{}").unwrap();
        if !item.video.is_empty() {
            std::fs::write(images.join(&item.video), b"video").unwrap();
        }
    }

    #[test]
    fn records_move_into_the_new_folder_and_report_each_step() {
        let root = std::env::temp_dir().join(format!("snapo-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let from = root.join("old");
        let to = root.join("new");
        std::fs::create_dir_all(&from).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        let first = sample("a", false);
        let second = sample("b", true);
        plant(&from, &first, b"one");
        plant(&from, &second, b"two");
        write_index(&from, &[first.clone(), second.clone()]).unwrap();

        let mut steps = Vec::new();
        let (moved, kept) = move_records(&from, &to, &mut |done, total| steps.push((done, total))).unwrap();
        assert_eq!((moved, kept), (2, 0));
        assert_eq!(steps, vec![(0, 2), (1, 2), (2, 2)]);
        assert_eq!(std::fs::read(to.join("images/a.png")).unwrap(), b"one");
        assert_eq!(std::fs::read(to.join("images/b.mp4")).unwrap(), b"video");
        assert!(!from.join("images/a.png").exists());
        assert!(!from.join("images/b.json").exists());
        let left: Vec<Item> = serde_json::from_slice(&std::fs::read(from.join("library.json")).unwrap()).unwrap();
        let dest: Vec<Item> = serde_json::from_slice(&std::fs::read(to.join("library.json")).unwrap()).unwrap();
        assert!(left.is_empty());
        assert_eq!(dest.len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_record_already_in_the_new_folder_stays_put() {
        let root = std::env::temp_dir().join(format!("snapo-move-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let from = root.join("old");
        let to = root.join("new");
        let kept_item = sample("a", false);
        let moved_item = sample("b", false);
        plant(&from, &kept_item, b"old-a");
        plant(&from, &moved_item, b"old-b");
        plant(&to, &kept_item, b"new-a");
        write_index(&from, &[kept_item.clone(), moved_item.clone()]).unwrap();
        write_index(&to, &[kept_item.clone()]).unwrap();

        let (moved, kept) = move_records(&from, &to, &mut |_, _| {}).unwrap();
        assert_eq!((moved, kept), (1, 1));
        assert_eq!(std::fs::read(to.join("images/a.png")).unwrap(), b"new-a");
        assert_eq!(std::fs::read(from.join("images/a.png")).unwrap(), b"old-a");
        assert_eq!(std::fs::read(to.join("images/b.png")).unwrap(), b"old-b");
        let left: Vec<Item> = serde_json::from_slice(&std::fs::read(from.join("library.json")).unwrap()).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, "a");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_damaged_index_is_set_aside_instead_of_overwritten() {
        let root = std::env::temp_dir().join(format!("snapo-bad-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("library.json"), "[{\"id\": \"old\"").unwrap();
        let mut lib = Library::in_dir(root.clone());
        lib.upsert(sample("new", false), b"png", &[], &Style::default());
        let kept = std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("library.json.broken-"))
            .any(|e| std::fs::read_to_string(e.path()).unwrap().contains("old"));
        assert!(kept, "the damaged index can still be recovered by hand");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_picture_that_will_not_open_stays_on_disk() {
        let root = std::env::temp_dir().join(format!("snapo-bad-png-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let item = sample("a", false);
        plant(&root, &item, b"not a png");
        write_index(&root, &[item]).unwrap();
        let lib = Library::in_dir(root.clone());
        assert!(lib.items.is_empty(), "it leaves the list");
        assert!(lib.image_path("a").is_file(), "the picture is not deleted");
        assert!(lib.doc_path("a").is_file(), "the marks are not deleted");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn moving_records_stops_at_a_damaged_index() {
        let root = std::env::temp_dir().join(format!("snapo-move-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let from = root.join("old");
        let to = root.join("new");
        let item = sample("a", false);
        plant(&from, &item, b"one");
        write_index(&from, &[item]).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("library.json"), "[{\"id\": ").unwrap();
        assert!(move_records(&from, &to, &mut |_, _| {}).is_err());
        assert!(from.join("images/a.png").is_file(), "nothing moved");
        assert_eq!(std::fs::read_to_string(to.join("library.json")).unwrap(), "[{\"id\": ");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn created_time_follows_the_local_clock() {
        let stamp = format_created(now_secs());
        let name = crate::state::local_name();
        assert_eq!(stamp.len(), 19, "{stamp}");
        // The file name uses the same clock: YYYY-MM-DD_HH-MM-SS.
        let expect = format!("{} {}", &name[..10], name[11..].replace('-', ":"));
        assert_eq!(&stamp[..16], &expect[..16], "stamp {stamp} vs name {name}");
    }
}
