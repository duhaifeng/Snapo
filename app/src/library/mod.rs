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
        self.items = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let before = self.items.len();
        let missing: Vec<String> = self
            .items
            .iter()
            .filter(|it| !self.image_path(&it.id).is_file())
            .map(|it| it.id.clone())
            .collect();
        self.items.retain(|it| !missing.iter().any(|id| id == &it.id));
        let broken: Vec<String> = self
            .items
            .iter()
            .filter(|it| {
                let path = self.image_path(&it.id);
                path.is_file() && image::open(&path).is_err()
            })
            .map(|it| it.id.clone())
            .collect();
        for id in broken {
            self.remove(&id);
        }
        self.items.sort_by(|a, b| b.created.cmp(&a.created));
        if self.items.len() != before {
            self.save_index();
        }
    }

    fn save_index(&self) {
        if let Ok(text) = serde_json::to_string_pretty(&self.items) {
            let _ = std::fs::create_dir_all(&self.dir);
            let _ = std::fs::write(self.index_path(), text);
        }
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
        let _ = std::fs::write(self.image_path(&item.id), png);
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

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|it| it.id != id);
        let _ = std::fs::remove_file(self.image_path(id));
        let _ = std::fs::remove_file(self.doc_path(id));
        self.save_index();
    }

    /// Move the picture aside so Undo can put it back. Nothing is deleted yet.
    pub fn move_to_trash(&mut self, id: &str) -> Option<Item> {
        let item = self.items.iter().find(|it| it.id == id)?.clone();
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

/// Remember `dir` for the next launch. Choosing the default folder clears the override.
pub fn write_image_save_dir(dir: &std::path::Path) -> bool {
    let home = data_dir();
    if std::fs::create_dir_all(&home).is_err() || std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let home_key = std::fs::canonicalize(&home).unwrap_or_else(|_| home.clone());
    let file = save_dir_file(&home);
    if dir == home_key {
        let _ = std::fs::remove_file(file);
        return true;
    }
    std::fs::write(file, format!("{}\n", dir.display())).is_ok()
}

pub fn data_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        let home = PathBuf::from(home);
        if cfg!(target_os = "macos") {
            return prefer_renamed(
                home.join("Library/Application Support/Snapo"),
                home.join("Library/Application Support/Snapwise"),
            );
        }
        if cfg!(target_os = "windows") {
            if let Ok(appdata) = std::env::var("APPDATA") {
                let appdata = PathBuf::from(appdata);
                return prefer_renamed(appdata.join("Snapo"), appdata.join("Snapwise"));
            }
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
}
