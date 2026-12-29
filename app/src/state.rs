//! Snapo's document, history and the actions the window can take.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use egui::{Pos2, Rect, TextureHandle, Vec2};
use image::RgbaImage;

use crate::capture::{ScrollJob, VideoJob};
use crate::library::{self, Item, Library};
use crate::model::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    None,
    More,
    Stamp,
    Color,
    Zoom,
    Theme,
    Help,
    Context,
    /// Default still mode: region, window, or scrolling.
    ShotMode,
}

#[derive(Clone)]
pub enum Drag {
    Create { origin: [f32; 2] },
    Move { origin: [f32; 2], snapshot: Vec<Mark> },
    ResizeImage {
        handle: usize,
        w: u32,
        h: u32,
        pan: Vec2,
        source: Arc<image::RgbaImage>,
        marks: Vec<Mark>,
    },
    ResizeMark { id: u64, handle: u8, origin: [f32; 4] },
    Marquee { origin: [f32; 2] },
    Pan { origin: Pos2, pan: Vec2 },
    Pen,
    /// `saved` once this stroke has put its undo step down.
    Eraser { last: [f32; 2], saved: bool },
}

pub struct Overlay {
    pub open: bool,
    pub countdown: f32,
    pub selection: Option<[f32; 4]>,
    pub drag_from: Option<[f32; 2]>,
    pub moving: bool,
    pub move_last: Option<[f32; 2]>,
    pub hover_window: Option<[f32; 4]>,
    pub windows: Vec<([f32; 4], String)>,
    pub error: String,
    pub mode: CaptureMode,
    /// Window capture: a click on the outlined window takes that window.
    pub pick_window: bool,
    pub preset: Option<[f32; 2]>,
    pub result: Option<OverlayDone>,
    pub grabs: Vec<crate::capture::screen::DisplayGrab>,
    pub texs: Vec<Option<TextureHandle>>,
    pub active: usize,
    pub resize: Option<u8>,
    pub shot_scale: u32,
    pub hints: bool,
    pub guides: bool,
    pub loupe_on: bool,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            open: false,
            countdown: 0.0,
            selection: None,
            drag_from: None,
            moving: false,
            move_last: None,
            hover_window: None,
            windows: Vec::new(),
            error: String::new(),
            mode: CaptureMode::Image,
            pick_window: false,
            preset: None,
            result: None,
            grabs: Vec::new(),
            texs: Vec::new(),
            active: 0,
            resize: None,
            shot_scale: 0,
            hints: true,
            guides: true,
            loupe_on: true,
        }
    }
}

pub enum OverlayDone {
    Image(RgbaImage),
    Scroll([f32; 4], RgbaImage),
    Video([f32; 4], bool),
}

/// One GPU texture slice of the open document so tall captures stay under `max_texture_side`.
pub struct DocTile {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub handle: TextureHandle,
}

/// One on-screen window in the picker grid.
pub struct WindowShot {
    pub id: u32,
    pub owner: String,
    pub title: String,
    pub pixels: Option<RgbaImage>,
    pub thumb: Option<TextureHandle>,
}

/// Thumbnails of the open windows, then the full capture of the one the user picks.
pub struct WindowGallery {
    pub dir: PathBuf,
    pub loading: bool,
    pub shots: Vec<WindowShot>,
    pub selected: Option<usize>,
    pub grab: Option<std::process::Child>,
    pub grab_path: PathBuf,
}

/// One mark as a texture. It is rebuilt when `marks` or `image_gen` no longer match.
pub struct MarkTex {
    /// What the pixels were made from: the mark, after the marks an effect covers.
    pub marks: Vec<Mark>,
    /// The picture under an effect. 0 for marks that do not read it.
    pub image_gen: u64,
    /// Where it goes, in picture pixels.
    pub rect: [f32; 4],
    pub tex: TextureHandle,
}

pub struct App {
    pub doc_name: String,
    pub image: Arc<RgbaImage>,
    pub scale: u32,
    pub marks: Vec<Mark>,
    pub next_id: u64,
    pub step_n: u32,
    pub selected: Vec<u64>,
    pub history: History,
    pub tool: Tool,
    pub shape_kind: ShapeKind,
    pub stamp_kind: StampKind,
    pub style: Style,
    pub quick: Vec<QuickStyle>,
    pub quick_index: usize,
    pub zoom: f32,
    pub pan: Vec2,
    /// The next editor frame scales a new capture to the canvas, up to 2×.
    pub fit_pending: bool,
    pub show_panel: bool,
    pub panel_w: f32,
    pub popup: Popup,
    pub popup_rect: Option<Rect>,
    pub anchor: Option<Rect>,
    pub opened_popup: bool,
    pub drag: Option<Drag>,
    pub preview: Option<Mark>,
    pub editing: Option<u64>,
    pub edit_text: String,
    pub marquee: Option<[f32; 4]>,
    /// Kept after a Selection drag so Cmd+C can copy that patch of the picture.
    pub region_sel: Option<[f32; 4]>,
    pub message: String,
    pub screenshot: Option<PathBuf>,
    pub frames: u32,
    pub shot_done: bool,
    pub tex: Vec<DocTile>,
    pub tex_gen: u64,
    pub content_gen: u64,
    pub library: Library,
    pub current_id: String,
    pub persist: bool,
    pub thumbs: HashMap<String, TextureHandle>,
    pub capture_mode: CaptureMode,
    pub delay_secs: u32,
    pub copy_after: bool,
    pub cursor_mark: bool,
    pub preset: Option<[f32; 2]>,
    pub overlay: Overlay,
    pub scroll_job: Option<ScrollJob>,
    pub video_job: Option<VideoJob>,
    /// A finished take being closed and joined on a worker thread.
    pub video_seal: Option<std::sync::mpsc::Receiver<crate::capture::SealOutcome>>,
    pub movie: Option<std::path::PathBuf>,
    pub player: crate::video_edit::Player,
    pub jpeg_quality: u8,
    pub clip_marks: Vec<Mark>,
    /// Pixels last copied from a region or the system clipboard, pasted as an image control.
    pub clip_image: Option<RgbaImage>,
    pub theme_name: &'static str,
    /// 0 follows the system, 1 dark, 2 light.
    pub theme_mode: u8,
    pub maximized: bool,
    pub tool_locked: bool,
    pub image_gen: u64,
    pub tex_nearest: bool,
    pub editor_hidden: bool,
    pub screen: Rect,
    /// Horizontal offset of the screenshot list at the bottom of the editor.
    pub tray_scroll: f32,
    pub shift_key: bool,
    pub alt_key: bool,
    pub fill_tolerance: u8,
    /// Textures of the marks that are painted as pictures, by mark id.
    pub mark_tex: HashMap<u64, MarkTex>,
    /// The last selected shape and balloon. Their width, fill and alignment are not shared with other tools.
    pub outline: HashMap<Tool, Style>,
    pub dirty: bool,
    /// Marks changed since the sidecar was last written.
    marks_unsaved: bool,
    /// The picture itself changed since its PNG was last written.
    pixels_unsaved: bool,
    /// Seconds before the last deleted picture leaves the trash for good.
    trash_left: f32,
    pub close_prompt: bool,
    pub docs: Vec<crate::state::DocBuf>,
    pub doc_index: usize,
    pub recent_colors: Vec<[u8; 4]>,
    pub hotkey_note: String,
    /// The screenshot chord is registered with the system, so it works while another app is in front.
    pub hotkey_live: bool,
    pub picking: bool,
    pub prefs_open: bool,
    pub crop_rect: Option<[f32; 4]>,
    pub hex_draft: String,
    pub toast_left: f32,
    /// How long the Copy All button stays on the "Copied!" look.
    pub copy_left: f32,
    pub arm_capture: bool,
    /// `logic` already advanced the capture this pass, so `ui` must not tick it again.
    capture_ticked: bool,
    /// Milliseconds left for the editor to leave the screen before a shot.
    pub shoot_wait: u32,
    /// The shot being taken on a worker thread: pictures and the window list.
    pub shoot_rx: Option<std::sync::mpsc::Receiver<(Result<Vec<crate::capture::screen::DisplayGrab>, String>, Vec<([f32; 4], String)>)>>,
    /// Thumbnail grid of the on-screen windows.
    pub gallery: Option<WindowGallery>,
    pub editor_home: Option<Pos2>,
    /// The editor was the front window when this capture started.
    pub editor_was_front: bool,
    /// Front app at the start of this capture, restored if Esc leaves the shot.
    pub previous_front_pid: Option<i32>,
    /// Front-app snapshot is already taken for the capture now running.
    capture_front_remembered: bool,
    pub caps: crate::capture_prefs::CapturePrefs,
    pub cap_menu: u8,
    pub settings_open: bool,
    /// The click that opened settings must not also dismiss it.
    pub settings_latch: bool,
    pub shortcut_edit: Option<String>,
    pub keys: crate::shortcuts::Shortcuts,
    /// Double-tap matching while the editor is handling keys.
    pub taps: crate::shortcuts::TapWatch,
    /// Double-tap matching while a settings row is waiting for a shortcut.
    record_taps: crate::shortcuts::TapWatch,
    record_for: Option<String>,
    pub accent: u8,
    /// 0 shortcuts, 1 appearance, 2 about.
    pub settings_tab: u8,
    /// Asked after the save folder changes, while old records are still in place.
    pub save_move: Option<SaveMove>,
    /// A system file dialog that is open, and what its answer is for.
    pub picker: Option<(PickFor, std::sync::mpsc::Receiver<Option<PathBuf>>)>,
}

pub enum PickFor {
    SaveDir,
    /// The flattened picture as it was when the dialog opened, and whether it becomes a JPEG.
    Export(RgbaImage, bool),
}

pub(crate) enum SaveMoveNote {
    Step(usize, usize),
    Done(Result<(usize, usize), String>),
}

pub struct SaveMove {
    pub from: PathBuf,
    pub to: PathBuf,
    pub count: usize,
    pub done: usize,
    pub total: usize,
    /// Painted fraction, chasing `done / total` so a fast move still shows the bar.
    pub shown: f32,
    pub moving: bool,
    pub(crate) outcome: Option<Result<(usize, usize), String>>,
    pub(crate) rx: Option<std::sync::mpsc::Receiver<SaveMoveNote>>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>) -> Self {
        // Screenshot mode renders a fixed 2× framebuffer. A live window keeps
        // the display's own scale: forcing 2× on a 1× monitor doubled the UI.
        // A fractional desktop (1.5× on GNOME) would squeeze a forced 2× into
        // fewer points than the window has, so only macOS pins it.
        if screenshot.is_some() && cfg!(target_os = "macos") {
            cc.egui_ctx.set_pixels_per_point(2.0);
        }
        crate::ui::icons::install(&cc.egui_ctx);

        let mut app = Self {
            doc_name: "2026-11-25_18-36-35".into(),
            image: Arc::new(RgbaImage::new(750, 600)),
            scale: 2,
            marks: Vec::new(),
            next_id: 1,
            step_n: 1,
            selected: Vec::new(),
            history: History::new(),
            tool: Tool::Arrow,
            shape_kind: ShapeKind::Rect,
            stamp_kind: StampKind::Check,
            // 10px 的格子在视网膜截图上太细，远看像模糊，所以起始值给大一些。
            style: Style { block: 20.0, ..Style::default() },
            quick: vec![QuickStyle {
                tool: Tool::Arrow,
                style: Style::default(),
            }],
            quick_index: 0,
            zoom: 0.72,
            pan: Vec2::ZERO,
            fit_pending: false,
            show_panel: true,
            panel_w: 269.0,
            popup: Popup::None,
            popup_rect: None,
            anchor: None,
            opened_popup: false,
            drag: None,
            preview: None,
            editing: None,
            edit_text: String::new(),
            marquee: None,
            region_sel: None,
            message: String::new(),
            screenshot: screenshot.clone(),
            frames: 0,
            shot_done: false,
            tex: Vec::new(),
            tex_gen: 0,
            content_gen: 1,
            library: if screenshot.is_some() {
                Library::memory()
            } else {
                Library::open()
            },
            current_id: String::new(),
            persist: screenshot.is_none(),
            thumbs: HashMap::new(),
            capture_mode: CaptureMode::Image,
            delay_secs: 0,
            copy_after: false,
            cursor_mark: false,
            preset: None,
            overlay: Overlay::default(),
            scroll_job: None,
            video_job: None,
            video_seal: None,
            movie: None,
            player: crate::video_edit::Player::idle(),
            jpeg_quality: 90,
            clip_marks: Vec::new(),
            clip_image: None,
            theme_name: "System",
            theme_mode: 0,
            maximized: false,
            tool_locked: false,
            image_gen: 1,
            tex_nearest: false,
            editor_hidden: false,
            screen: Rect::from_min_size(Pos2::ZERO, Vec2::new(1165.0, 699.0)),
            tray_scroll: 0.0,
            shift_key: false,
            alt_key: false,
            fill_tolerance: 18,
            mark_tex: HashMap::new(),
            outline: HashMap::new(),
            dirty: false,
            marks_unsaved: false,
            pixels_unsaved: false,
            trash_left: 0.0,
            close_prompt: false,
            docs: Vec::new(),
            doc_index: 0,
            recent_colors: Vec::new(),
            hotkey_note: String::new(),
            hotkey_live: false,
            picking: false,
            prefs_open: false,
            crop_rect: None,
            hex_draft: "E71010".into(),
            toast_left: 0.0,
            copy_left: 0.0,
            arm_capture: false,
            capture_ticked: false,
            shoot_wait: 0,
            shoot_rx: None,
            gallery: None,
            editor_home: None,
            editor_was_front: true,
            previous_front_pid: None,
            capture_front_remembered: false,
            caps: crate::capture_prefs::CapturePrefs::default(),
            cap_menu: 0,
            settings_open: false,
            settings_latch: false,
            shortcut_edit: None,
            keys: crate::shortcuts::Shortcuts::default(),
            taps: crate::shortcuts::TapWatch::default(),
            record_taps: crate::shortcuts::TapWatch::default(),
            record_for: None,
            accent: 0,
            settings_tab: 0,
            save_move: None,
            picker: None,
        };
        if screenshot.is_some() {
            app.current_id = "current".into();
            app.library.items.push(Item {
                id: "current".into(),
                name: app.doc_name.clone(),
                created: library::now_secs(),
                tags: Vec::new(),
                width: 750,
                height: 600,
                scale: 2,
                duration: 0.0,
                video: String::new(),
            });
        } else if !app.open_latest_capture() {
            // No saved screenshot or recording yet, so the welcome picture stays.
            // Do not write that blank into the library.
            app.doc_name = "2026-11-25_18-36-35".into();
            app.image = Arc::new(RgbaImage::new(750, 600));
            app.scale = 2;
            app.marks.clear();
            app.zoom = 0.72;
            app.pan = Vec2::ZERO;
            app.tool = Tool::Arrow;
            if let Some(existing) = app
                .library
                .items
                .iter()
                .find(|it| it.name == app.doc_name && it.width == 750 && it.height == 600)
            {
                app.current_id = existing.id.clone();
            } else {
                app.current_id = "current".into();
            }
        }
        if app.persist {
            app.load_quicks();
            app.caps = crate::capture_prefs::CapturePrefs::load();
            if let Ok(text) = std::fs::read_to_string(crate::library::data_dir().join("theme.txt")) {
                let (mode, name) = match text.trim() {
                    "dark" => (1, "Dark"),
                    "light" => (2, "Light"),
                    _ => (0, "System"),
                };
                app.theme_mode = mode;
                app.theme_name = name;
            }
            app.load_settings();
            // autostart::refresh — keep the login item pointing at this binary.
            crate::autostart::refresh();
        }
        crate::menu_bar::install(&mut app);
        if let Some(steps) = std::env::var_os("SNAPO_SCRIPT") {
            if let Ok(text) = std::fs::read_to_string(steps) {
                if let Ok(steps) = crate::harness::parse_script(&text) {
                    crate::harness::replay(&mut app, &steps);
                }
            }
        }
        app
    }

    pub fn load_settings(&mut self) {
        let (accent, keys) = crate::shortcuts::load();
        self.accent = accent;
        self.keys = keys;
        crate::ui::set_accent(accent);
    }

    pub fn save_settings(&self) {
        if self.persist {
            crate::shortcuts::save(self.accent, &self.keys);
        }
    }

    pub fn reset_shortcuts(&mut self) {
        self.keys = crate::shortcuts::Shortcuts::default();
        self.shortcut_edit = None;
        if self.persist {
            self.hotkey_live = crate::menu_bar::sync_shot_hotkey(&self.keys.get("shot"), &mut self.hotkey_note);
        }
        self.save_settings();
    }

    pub fn pick_accent(&mut self, ix: u8) {
        self.accent = ix;
        crate::ui::set_accent(ix);
        self.save_settings();
    }

    /// Switch the folder new screenshots are written to. When the old folder
    /// still has records, ask before moving them. `library::move_records` does the move.
    pub fn use_save_dir(&mut self, dir: std::path::PathBuf) {
        if !self.persist || self.save_move.is_some() {
            return;
        }
        let from = self.library.dir.clone();
        if !crate::library::write_image_save_dir(&dir) {
            self.toast("Could not use that folder.");
            return;
        }
        let to = crate::library::image_save_dir();
        if crate::library::same_dir(&to, &from) {
            return;
        }
        let count = self.library.items.len();
        if count == 0 {
            self.switch_library(to.clone());
            self.toast(format!("Images will be saved to {}", to.display()));
            return;
        }
        self.save_move = Some(SaveMove {
            from,
            to,
            count,
            done: 0,
            total: count,
            shown: 0.0,
            moving: false,
            outcome: None,
            rx: None,
        });
    }

    pub fn accept_record_move(&mut self) {
        let Some(job) = self.save_move.as_mut() else {
            return;
        };
        if job.moving {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let from = job.from.clone();
        let to = job.to.clone();
        job.moving = true;
        job.done = 0;
        job.shown = 0.0;
        job.outcome = None;
        job.rx = Some(rx);
        std::thread::spawn(move || {
            let result = crate::library::move_records(&from, &to, &mut |done, total| {
                let _ = tx.send(SaveMoveNote::Step(done, total));
            });
            let _ = tx.send(SaveMoveNote::Done(result));
        });
    }

    pub fn decline_record_move(&mut self) {
        let Some(job) = self.save_move.take() else {
            return;
        };
        if job.moving {
            self.save_move = Some(job);
            return;
        }
        let to = job.to;
        self.switch_library(to.clone());
        self.toast(format!("Images will be saved to {}", to.display()));
    }

    pub fn poll_save_move(&mut self) {
        let notes = {
            let Some(job) = &self.save_move else {
                return;
            };
            let Some(rx) = &job.rx else {
                return;
            };
            let mut notes = Vec::new();
            let mut saw_done = false;
            loop {
                match rx.try_recv() {
                    Ok(note) => {
                        saw_done = saw_done || matches!(note, SaveMoveNote::Done(_));
                        notes.push(note);
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        if !saw_done {
                            notes.push(SaveMoveNote::Done(Err("The move stopped before it finished.".into())));
                        }
                        break;
                    }
                }
            }
            notes
        };
        if notes.is_empty() {
            return;
        }
        let mut finished = None;
        if let Some(job) = &mut self.save_move {
            for note in notes {
                match note {
                    SaveMoveNote::Step(done, total) => {
                        job.done = done;
                        job.total = total;
                    }
                    SaveMoveNote::Done(result) => {
                        finished = Some(result);
                    }
                }
            }
        }
        let Some(result) = finished else {
            return;
        };
        if let Some(job) = &mut self.save_move {
            job.outcome = Some(result);
            job.rx = None;
        }
    }

    pub fn complete_save_move(&mut self) {
        let Some(job) = self.save_move.take() else {
            return;
        };
        let Some(result) = job.outcome else {
            self.save_move = Some(job);
            return;
        };
        let from = job.from;
        let to = job.to;
        self.switch_library(to.clone());
        if let Some(path) = self.movie.clone() {
            if let Ok(rest) = path.strip_prefix(&from) {
                let next = to.join(rest);
                if next.is_file() {
                    self.movie = Some(next);
                }
            }
        }
        match result {
            Ok((moved, kept)) => self.toast(crate::i18n::moved_records(moved, kept)),
            Err(err) => self.toast(crate::i18n::move_records_failed(&err)),
        }
    }

    fn switch_library(&mut self, dir: PathBuf) {
        self.library = Library::in_dir(dir);
        self.thumbs.clear();
        self.load_quicks();
        self.save_move = None;
    }

    pub fn set_theme(&mut self, mode: u8, name: &'static str) {
        self.theme_mode = mode;
        self.theme_name = name;
        if self.persist {
            let word = match mode {
                1 => "dark",
                2 => "light",
                _ => "plain",
            };
            let _ = std::fs::write(crate::library::data_dir().join("theme.txt"), word);
        }
    }

    /// A windowless document for the interaction tests and the bench. Nothing is written to disk.
    pub fn for_test() -> Self {
        let mut app = Self::new_detached();
        app.persist = false;
        app.library = Library::memory();
        app.screenshot = None;
        app
    }

    fn new_detached() -> Self {
        Self {
            doc_name: "2026-11-25_18-36-35".into(),
            image: Arc::new(RgbaImage::new(750, 600)),
            scale: 2,
            marks: Vec::new(),
            next_id: 1,
            step_n: 1,
            selected: Vec::new(),
            history: History::new(),
            tool: Tool::Arrow,
            shape_kind: ShapeKind::Rect,
            stamp_kind: StampKind::Check,
            // 10px 的格子在视网膜截图上太细，远看像模糊，所以起始值给大一些。
            style: Style { block: 20.0, ..Style::default() },
            quick: vec![QuickStyle {
                tool: Tool::Arrow,
                style: Style::default(),
            }],
            quick_index: 0,
            zoom: 0.72,
            pan: Vec2::ZERO,
            fit_pending: false,
            show_panel: true,
            panel_w: 269.0,
            popup: Popup::None,
            popup_rect: None,
            anchor: None,
            opened_popup: false,
            drag: None,
            preview: None,
            editing: None,
            edit_text: String::new(),
            marquee: None,
            region_sel: None,
            message: String::new(),
            screenshot: None,
            frames: 0,
            shot_done: false,
            tex: Vec::new(),
            tex_gen: 0,
            content_gen: 1,
            library: Library::memory(),
            current_id: "current".into(),
            persist: false,
            thumbs: HashMap::new(),
            capture_mode: CaptureMode::Image,
            delay_secs: 0,
            copy_after: false,
            cursor_mark: false,
            preset: None,
            overlay: Overlay::default(),
            scroll_job: None,
            video_job: None,
            video_seal: None,
            movie: None,
            player: crate::video_edit::Player::idle(),
            jpeg_quality: 90,
            clip_marks: Vec::new(),
            clip_image: None,
            theme_name: "System",
            theme_mode: 0,
            maximized: false,
            tool_locked: false,
            image_gen: 1,
            tex_nearest: false,
            editor_hidden: false,
            screen: Rect::from_min_size(Pos2::ZERO, Vec2::new(1165.0, 699.0)),
            tray_scroll: 0.0,
            shift_key: false,
            alt_key: false,
            fill_tolerance: 18,
            mark_tex: HashMap::new(),
            outline: HashMap::new(),
            dirty: false,
            marks_unsaved: false,
            pixels_unsaved: false,
            trash_left: 0.0,
            close_prompt: false,
            docs: Vec::new(),
            doc_index: 0,
            recent_colors: Vec::new(),
            hotkey_note: String::new(),
            hotkey_live: false,
            picking: false,
            prefs_open: false,
            crop_rect: None,
            hex_draft: "E71010".into(),
            toast_left: 0.0,
            copy_left: 0.0,
            arm_capture: false,
            capture_ticked: false,
            shoot_wait: 0,
            shoot_rx: None,
            gallery: None,
            editor_home: None,
            editor_was_front: true,
            previous_front_pid: None,
            capture_front_remembered: false,
            caps: crate::capture_prefs::CapturePrefs::default(),
            cap_menu: 0,
            settings_open: false,
            settings_latch: false,
            shortcut_edit: None,
            keys: crate::shortcuts::Shortcuts::default(),
            taps: crate::shortcuts::TapWatch::default(),
            record_taps: crate::shortcuts::TapWatch::default(),
            record_for: None,
            accent: 0,
            settings_tab: 0,
            save_move: None,
            picker: None,
        }
    }

    pub fn toast(&mut self, text: impl AsRef<str>) {
        self.message = text.as_ref().to_string();
        self.toast_left = 2.5;
    }

    /// Commit the words being typed. An empty text box is thrown away. An empty callout stays.
    pub fn finish_editing(&mut self) {
        let Some(id) = self.editing.take() else {
            return;
        };
        let empty = self
            .marks
            .iter()
            .find(|m| m.id == id)
            .map(|m| match &m.kind {
                MarkKind::Text { text, .. } => text.trim().is_empty(),
                _ => false,
            })
            .unwrap_or(false);
        if empty {
            self.marks.retain(|m| m.id != id);
            self.selected.retain(|i| *i != id);
            self.bump();
        }
    }

    /// Timers, the caret and a capture that is waiting to shoot all live here,
    /// because this is the function the real window and the harness both call.
    pub fn tick_live(&mut self, ctx: &egui::Context) {
        // Real time since the last frame. `stable_dt` assumes 1/60 s after a sleep, which would
        // keep a message up many times too long now that an idle window sleeps.
        let dt = ctx.input(|i| i.unstable_dt).min(0.25);
        if self.toast_left > 0.0 {
            self.toast_left = (self.toast_left - dt).max(0.0);
            if self.toast_left <= 0.0 {
                self.message.clear();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f32(self.toast_left.min(0.2)));
            }
        }
        // Its own clock: another message may replace "Deleted - Undo" before it runs out.
        if self.trash_left > 0.0 {
            self.trash_left = (self.trash_left - dt).max(0.0);
            if self.trash_left > 0.0 {
                ctx.request_repaint_after(std::time::Duration::from_secs_f32(self.trash_left.min(0.2)));
            } else if let Some(item) = self.library.trashed.clone() {
                // 调用 library/mod.rs purge_trash
                self.library.purge_trash(&item.id);
            }
        }
        if self.copy_left > 0.0 {
            self.copy_left = (self.copy_left - dt).max(0.0);
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if self.editing.is_some() || self.overlay.countdown > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        }
        // `logic` already ran this on a covered window. A painted frame must not
        // hide the editor and start the shot a second time.
        if self.capture_ticked {
            self.capture_ticked = false;
        } else {
            self.tick_armed_capture(ctx, dt);
        }
    }

    pub fn bump(&mut self) {
        self.content_gen = self.content_gen.wrapping_add(1);
        self.dirty = true;
        self.marks_unsaved = true;
    }

    pub fn snap(&self) -> Snap {
        Snap {
            image: Arc::clone(&self.image),
            marks: self.marks.clone(),
            selected: self.selected.clone(),
            region_sel: self.region_sel,
            step_n: self.step_n,
        }
    }

    pub fn restore(&mut self, snap: Snap) {
        let image_changed = !Arc::ptr_eq(&self.image, &snap.image);
        self.image = snap.image;
        self.marks = snap.marks;
        self.selected = snap.selected;
        self.region_sel = snap.region_sel;
        self.step_n = snap.step_n;
        if image_changed {
            self.note_image();
        }
        self.bump();
    }

    pub fn push_undo(&mut self) {
        self.history.push(self.snap());
    }

    pub fn undo(&mut self) {
        if self.undo_delete() {
            return;
        }
        let current = self.snap();
        if let Some(prev) = self.history.undo(current) {
            self.restore(prev);
            self.toast("Undid the last change.");
        }
    }

    pub fn redo(&mut self) {
        let current = self.snap();
        if let Some(next) = self.history.redo(current) {
            self.restore(next);
            self.toast("Redid the change.");
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn flat(&self) -> RgbaImage {
        crate::render::flatten(&self.image, &self.marks)
    }

    pub fn note_image(&mut self) {
        self.image_gen = self.image_gen.wrapping_add(1);
        self.pixels_unsaved = true;
    }
}

mod doc;
pub(crate) use doc::downsample_color;
mod capture;
mod arrange;
mod frame;

pub use arrange::DocBuf;

pub fn pick_folder() -> Option<PathBuf> {
    let raw = {
        #[cfg(target_os = "macos")]
        {
            let out = std::process::Command::new("osascript")
                .arg("-e")
                .arg("POSIX path of (choose folder with prompt \"Save images\")")
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
        #[cfg(target_os = "windows")]
        {
            let script = "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description='Save images'; if($d.ShowDialog() -eq 'OK'){ $d.SelectedPath }";
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", script])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let out = std::process::Command::new("zenity")
                .args(["--file-selection", "--directory", "--title=Save images"])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
    };
    if raw.is_empty() {
        return None;
    }
    let path = if raw.len() > 1 { raw.trim_end_matches(['/', '\\']) } else { raw.as_str() };
    let dir = PathBuf::from(path);
    dir.is_dir().then_some(dir)
}

fn pick_save_path(name: &str) -> Option<PathBuf> {
    let safe = name.replace('"', "");
    #[cfg(target_os = "macos")]
    {
        let script = format!("POSIX path of (choose file name with prompt \"Export\" default name \"{safe}\")");
        let out = std::process::Command::new("osascript").arg("-e").arg(script).output().ok()?;
        if !out.status.success() {
            return None;
        }
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return if path.is_empty() { None } else { Some(PathBuf::from(path)) };
    }
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.SaveFileDialog; $d.FileName='{safe}'; if($d.ShowDialog() -eq 'OK'){{ $d.FileName }}"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return if path.is_empty() { None } else { Some(PathBuf::from(path)) };
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let out = std::process::Command::new("zenity")
            .args(["--file-selection", "--save", "--confirm-overwrite", "--filename", &safe])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() { None } else { Some(PathBuf::from(path)) }
    }
}

pub fn local_name() -> String {
    if let Ok(out) = std::process::Command::new("date").arg("+%Y-%m-%d_%H-%M-%S").output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !text.is_empty() {
                return text;
            }
        }
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("capture-{secs}")
}

fn guess_scale() -> u32 {
    2
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn crop_region(image: &RgbaImage, region: [f32; 4]) -> RgbaImage {
    crate::tools::crop(image, region)
}
