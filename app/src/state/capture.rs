use egui::{Context, Rect, Vec2};

use super::{guess_scale, local_name, App, CapMenu, Overlay, OverlayDone, Popup, WindowGallery, WindowShot};
use crate::capture::{ScrollJob, VideoJob};
use crate::capture_prefs::{selection_for_os, OpenIn, ShareTo, ShotMode};
use crate::model::*;

/// A scrolling picture stops growing here so a page that never ends cannot fill memory.
const MAX_SCROLL_HEIGHT: u32 = 40_000;

impl App {
    /// Remember which still the screenshot button runs, without starting one.
    pub fn set_shot_mode(&mut self, selection: ShotMode) {
        self.caps.selection = selection_for_os(selection);
        if self.persist {
            self.caps.save();
        }
    }

    /// Start a still in the saved default mode.
    pub fn start_still(&mut self) {
        self.caps.selection = selection_for_os(self.caps.selection);
        if self.caps.selection == ShotMode::Window {
            self.start_window_shot();
            return;
        }
        self.capture_mode = if self.caps.selection == ShotMode::Scrolling {
            CaptureMode::Scroll
        } else {
            CaptureMode::Image
        };
        self.popup = Popup::None;
        self.begin_capture();
    }

    /// Remember window mode and list every on-screen window as a thumbnail.
    /// The one the user picks is then captured into the editor.
    pub fn start_window_shot(&mut self) {
        if !cfg!(target_os = "macos") {
            self.set_shot_mode(ShotMode::Region);
            return;
        }
        self.set_shot_mode(ShotMode::Window);
        self.popup = Popup::None;
        self.capture_mode = CaptureMode::Image;
        if self.screenshot.is_some() || !self.persist || cfg!(test) {
            return;
        }
        if self.gallery.is_some() || self.video_job.is_some() || self.scroll_job.is_some() || self.arm_capture {
            self.toast("Finish the capture already running.");
            return;
        }
        let dir = std::env::temp_dir().join(format!(
            "snapo-windows-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        if std::fs::create_dir_all(&dir).is_err() {
            self.toast("The window list could not be started.");
            return;
        }
        match crate::capture::screen::begin_window_gallery(&dir) {
            Ok(()) => {
                self.gallery = Some(WindowGallery {
                    grab_path: dir.join("chosen.png"),
                    dir,
                    loading: true,
                    shots: Vec::new(),
                    selected: None,
                    grab: None,
                });
            }
            Err(err) => {
                let _ = std::fs::remove_dir_all(&dir);
                self.toast(err);
            }
        }
    }

    pub(crate) fn cancel_window_pick(&mut self) {
        if let Some(mut gallery) = self.gallery.take() {
            crate::capture::screen::cancel_window_gallery();
            if let Some(mut child) = gallery.grab.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            let _ = std::fs::remove_dir_all(&gallery.dir);
        }
    }

    pub fn choose_window(&mut self, index: usize) {
        let Some(gallery) = self.gallery.as_mut() else { return };
        if gallery.loading || gallery.grab.is_some() || index >= gallery.shots.len() {
            return;
        }
        gallery.selected = Some(index);
    }

    pub fn confirm_window(&mut self) {
        let Some(gallery) = self.gallery.as_mut() else { return };
        if gallery.grab.is_some() {
            return;
        }
        let Some(index) = gallery.selected else {
            self.toast("Choose a window.");
            return;
        };
        let Some(id) = gallery.shots.get(index).map(|shot| shot.id) else { return };
        let path = gallery.grab_path.clone();
        match crate::capture::screen::capture_window_id(id, &path) {
            Ok(child) => {
                if let Some(gallery) = self.gallery.as_mut() {
                    gallery.grab = Some(child);
                }
            }
            Err(err) => self.toast(err),
        }
    }

    /// Thumbnails arrive on a background helper. The chosen window is captured after OK.
    pub(crate) fn poll_window_pick(&mut self, ctx: &egui::Context) {
        let Some(loading) = self.gallery.as_ref().map(|gallery| gallery.loading) else { return };
        if loading {
            match crate::capture::screen::poll_window_gallery() {
                crate::capture::screen::WindowPickerUpdate::Running => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                crate::capture::screen::WindowPickerUpdate::Ready => {
                    let dir = self.gallery.as_ref().map(|gallery| gallery.dir.clone()).unwrap_or_default();
                    let shots = read_window_manifest(&dir);
                    if let Some(gallery) = self.gallery.as_mut() {
                        gallery.selected = if shots.is_empty() { None } else { Some(0) };
                        gallery.shots = shots;
                        gallery.loading = false;
                    }
                    ctx.request_repaint();
                }
                crate::capture::screen::WindowPickerUpdate::Cancelled => self.cancel_window_pick(),
                crate::capture::screen::WindowPickerUpdate::Failed(err) => {
                    self.cancel_window_pick();
                    self.toast(err);
                }
            }
            return;
        }
        // Thumbnails land in the folder one by one (written by picker.swift, ending with a
        // file named "done"). Read a few per frame so the grid fills in without a stall.
        if let Some(gallery) = self.gallery.as_mut() {
            let dir = gallery.dir.clone();
            let finished = dir.join("done").exists();
            let mut read = 0;
            let mut missing = false;
            for shot in gallery.shots.iter_mut().filter(|shot| shot.pixels.is_none() && shot.thumb.is_none()) {
                let path = dir.join(format!("{}.png", shot.id));
                if read < 6 && path.is_file() {
                    shot.pixels = image::open(&path).ok().map(|img| img.to_rgba8());
                    read += 1;
                }
                missing |= shot.pixels.is_none();
            }
            if read > 0 {
                ctx.request_repaint();
            } else if missing && !finished {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        let mut child = match self.gallery.as_mut().and_then(|gallery| gallery.grab.take()) {
            Some(child) => child,
            None => return,
        };
        match child.try_wait() {
            Ok(None) => {
                if let Some(gallery) = self.gallery.as_mut() {
                    gallery.grab = Some(child);
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
            Ok(Some(status)) if status.success() => {
                let path = self.gallery.as_ref().map(|gallery| gallery.grab_path.clone()).unwrap_or_default();
                match image::open(&path) {
                    Ok(img) => {
                        let image = img.to_rgba8();
                        let blank = crate::tools::looks_blank(&image);
                        self.cancel_window_pick();
                        self.doc_name = local_name();
                        self.present_still(image, guess_scale());
                        if blank {
                            self.toast(crate::capture::screen::permission_hint());
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                        ctx.request_repaint();
                    }
                    Err(err) => {
                        self.cancel_window_pick();
                        self.toast(format!("could not read the window picture: {err}"));
                    }
                }
            }
            _ => {
                self.cancel_window_pick();
                self.toast("The window could not be captured.");
            }
        }
    }

    /// Start a region recording. The still mode stays as it was.
    pub fn start_video(&mut self) {
        self.capture_mode = CaptureMode::Video;
        self.popup = Popup::None;
        self.begin_capture();
    }

    pub fn begin_capture(&mut self) {
        self.cancel_window_pick();
        // Tests and the screenshot run never touch the real screen.
        if self.screenshot.is_some() || !self.persist {
            return;
        }
        // The picture is taken a few frames later, after this window has left
        // the display. Opening the dim layer first is what made captures black.
        self.popup = Popup::None;
        self.prefs_open = false;
        self.cap_menu = CapMenu::None;
        self.delay_secs = if self.caps.delay_on { self.caps.delay_secs.max(1) } else { 0 };
        self.cursor_mark = self.caps.cursor;
        if self.capture_mode != CaptureMode::Video && self.caps.selection == ShotMode::Scrolling {
            self.capture_mode = CaptureMode::Scroll;
        }
        // Recording is always a region the user draws. The still mode
        // (window, full screen, fixed size) does not apply to it.
        self.preset = if self.capture_mode != CaptureMode::Video && self.caps.selection == ShotMode::FixedSize {
            Some([800.0, 600.0])
        } else {
            None
        };
        self.overlay = Overlay {
            open: false,
            countdown: self.delay_secs as f32,
            mode: self.capture_mode,
            preset: self.preset,
            pick_window: self.capture_mode == CaptureMode::Image && self.caps.selection == ShotMode::Region,
            loupe_on: self.caps.magnifier,
            ..Overlay::default()
        };
        // GNOME only shows the screenshot prompt for the focused app. Ask now,
        // before this window is moved off the screen.
        #[cfg(all(target_os = "linux", not(test)))]
        if let Err(err) = crate::capture::screen::prime_screenshot_access() {
            self.overlay.error = err;
            self.overlay.open = true;
            self.arm_capture = false;
            return;
        }
        self.arm_capture = true;
        self.shoot_wait = 0;
        self.shoot_rx = None;
        self.editor_hidden = false;
        self.shot_accepted = false;
        // ui::frontmost_app_pid — remember who was in front before the overlay takes over.
        self.remember_capture_front();
    }

    /// Record the front app once per capture. A later Focus must not overwrite it.
    pub(crate) fn remember_capture_front(&mut self) {
        if self.capture_front_remembered {
            return;
        }
        let pid = crate::ui::frontmost_app_pid();
        self.previous_front_pid = pid;
        self.editor_was_front = pid.map(|front| front == std::process::id() as i32).unwrap_or(true);
        self.capture_front_remembered = true;
    }

    /// The menu-bar icon starts one of the four captures. The id is ignored
    /// when it is not one of those items, so the system menu can share the
    /// same event queue.
    pub fn start_status_capture(&mut self, id: &str) -> bool {
        if self.screenshot.is_some() || !self.persist {
            return false;
        }
        if self.video_job.is_some() || self.scroll_job.is_some() {
            self.toast("Finish the capture already running.");
            return false;
        }
        match id {
            crate::menu_bar::STATUS_REGION => self.caps.selection = ShotMode::Region,
            crate::menu_bar::STATUS_SCROLL => {
                if !cfg!(target_os = "macos") {
                    return false;
                }
                self.caps.selection = ShotMode::Scrolling;
            }
            crate::menu_bar::STATUS_RECORD => {
                self.start_video();
                return true;
            }
            _ => return false,
        }
        self.start_still();
        true
    }

    /// A test hands in a picture that was taken before any overlay existed.
    #[cfg(test)]
    pub fn receive_shot(&mut self, grabs: Vec<crate::capture::screen::DisplayGrab>) {
        self.arm_capture = false;
        self.overlay.grabs = grabs;
        self.overlay.texs.clear();
        self.overlay.error.clear();
        self.overlay.open = !self.overlay.grabs.is_empty();
        self.overlay.active = 0;
        self.note_shot();
    }

    #[cfg(test)]
    pub fn accept_overlay_selection(&mut self) {
        let active = self.overlay.active;
        let Some(grab) = self.overlay.grabs.get(active).cloned() else {
            return;
        };
        let region = self.overlay.selection.unwrap_or([
            0.0,
            0.0,
            grab.image.width() as f32,
            grab.image.height() as f32,
        ]);
        let cropped = crate::tools::crop(&grab.image, region);
        let scale = if grab.size_pts[0] > 1.0 {
            (grab.image.width() as f32 / grab.size_pts[0]).round().max(1.0) as u32
        } else {
            1
        };
        self.overlay.shot_scale = scale;
        self.overlay.result = Some(match self.overlay.mode {
            CaptureMode::Video => OverlayDone::Video(region, self.overlay.selection.is_none()),
            CaptureMode::Scroll => OverlayDone::Scroll(region, cropped),
            _ => OverlayDone::Image(cropped),
        });
        self.overlay.open = false;
        self.finish_overlay_result();
    }

    pub(super) fn tick_armed_capture(&mut self, ctx: &egui::Context, dt: f32) {
        if !self.arm_capture {
            self.shoot_rx = None;
            // A scrolling take stays off-screen only while the user is still scrolling.
            // Done brings the editor back at once; stitching continues behind the progress bar.
            let park = self.editor_home.is_some()
                && (self.video_job.is_some() || self.scroll_job.as_ref().is_some_and(|job| !job.finish));
            if park {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(-12000.0, -12000.0)));
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
                self.editor_hidden = true;
            } else if !self.overlay.open {
                // Esc leaves no picture. If another app was in front, put the
                // editor back without raising it over that app.
                let returning = self.editor_home.is_some() || self.editor_hidden;
                let stay_behind = returning
                    && self.overlay.result.is_none()
                    && !self.shot_accepted
                    && self.video_job.is_none()
                    && self.scroll_job.is_none()
                    && !self.editor_was_front;
                if let Some(home) = self.editor_home.take() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(home));
                    if !stay_behind {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
                // Show the editor again only after a capture hid it. Sending
                // this on every idle frame would keep the window awake.
                if self.editor_hidden && !crate::ui::windows_can_move() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    if !stay_behind {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
                if stay_behind {
                    if let Some(pid) = self.previous_front_pid {
                        // ui::activate_app_pid — give the previous app the front again.
                        crate::ui::activate_app_pid(pid);
                    }
                } else if returning {
                    // ui::activate_self — Focus alone can lose to the overlay closing.
                    crate::ui::activate_self();
                }
                if returning {
                    // Closing the capture layers happens after this restore and
                    // can drop Snapo behind the next window. Hold the front
                    // until those windows are gone, so Esc and a finished shot
                    // stay put.
                    self.overlay_raise_frames = 20;
                    self.overlay_yield = stay_behind;
                    self.overlay_yield_pid = if stay_behind { self.previous_front_pid } else { None };
                    self.editor_was_front = true;
                    self.previous_front_pid = None;
                    self.capture_front_remembered = false;
                    self.shot_accepted = false;
                }
                self.editor_hidden = false;
            }
            if !park {
                self.hold_capture_front(ctx);
            }
            return;
        }
        ctx.request_repaint();
        if self.overlay.countdown > 0.0 {
            self.overlay.countdown = (self.overlay.countdown - dt).max(0.0);
            return;
        }
        if !self.editor_hidden {
            let corner = ctx.input(|i| i.viewport().outer_rect).map(|r| r.min);
            // A capture can start again while the editor is still parked. The first home stays,
            // or the parking spot itself would be remembered and the editor would never return.
            // A minimized window reports no position, so it comes back near the top left.
            // Native Wayland never reports one and never moves the window (ui::windows_can_move).
            // With DISPLAY set, main.rs runs on X11, where the move below does happen.
            let docked = corner.is_none() && (crate::ui::windows_can_move() || std::env::var_os("DISPLAY").is_some());
            if self.editor_home.is_none() && (corner.is_some() || docked) {
                self.editor_home = Some(corner.filter(|p| p.x > -10000.0).unwrap_or(egui::pos2(120.0, 80.0)));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(-12000.0, -12000.0)));
            // A window in the Dock cannot take focus, and the capture layers would crawl behind it.
            // On X11 eframe also cannot open them from a minimized or hidden parent (it panics), so
            // Linux never hides the editor: where it cannot leave the screen it draws nothing instead.
            if docked || cfg!(target_os = "linux") {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            // Milliseconds the window gets to leave the screen (or the Dock) before the picture is taken.
            self.shoot_wait = if docked { 400 } else { 90 };
            self.editor_hidden = true;
            // An off-screen window stops redrawing, so a short burst of wakes
            // finishes the wait and takes the picture. It does not keep running.
            let wake = ctx.clone();
            std::thread::spawn(move || {
                for _ in 0..16 {
                    std::thread::sleep(std::time::Duration::from_millis(16));
                    wake.request_repaint();
                }
            });
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(-12000.0, -12000.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        if self.shoot_wait > 0 {
            self.shoot_wait = self.shoot_wait.saturating_sub(((dt * 1000.0) as u32).max(1));
            return;
        }
        // The pictures and the window list are taken off the UI thread, so the
        // frame that starts a capture does not freeze. Displays are taken side by
        // side (capture::screen::capture_displays), the window list beside them.
        if self.shoot_rx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            let (cursor, ppp, pick) = (self.cursor_mark, ctx.pixels_per_point(), self.overlay.pick_window);
            let wake = ctx.clone();
            std::thread::spawn(move || {
                let (grabs, windows) = std::thread::scope(|s| {
                    let windows = s.spawn(move || if pick { crate::capture::screen::window_rects() } else { Vec::new() });
                    (crate::capture::screen::capture_displays(cursor, ppp), windows.join().unwrap_or_default())
                });
                let _ = tx.send((grabs, windows));
                wake.request_repaint();
            });
            self.shoot_rx = Some(rx);
        }
        let done = match self.shoot_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(done)) => done,
            Some(Err(std::sync::mpsc::TryRecvError::Empty)) | None => return,
            Some(Err(_)) => (Err("the capture stopped before it finished".to_string()), Vec::new()),
        };
        self.shoot_rx = None;
        match done.0 {
            Ok(grabs) => {
                self.overlay.grabs = grabs;
                // Under XWayland with fractional scaling the picture has fewer pixels than
                // the window system reports (150% captures 3840 but draws 5120 at 2x), so take
                // the size in points from the monitor. A different shape means several monitors.
                #[cfg(target_os = "linux")]
                if let (Some(screen), [grab]) = (ctx.input(|i| i.viewport().monitor_size), self.overlay.grabs.as_mut_slice()) {
                    let (w, h) = (grab.image.width() as f32, grab.image.height() as f32);
                    if (w / h - screen.x / screen.y).abs() < 0.01 {
                        grab.size_pts = [screen.x, screen.y];
                    }
                }
                self.overlay.error.clear();
            }
            Err(err) => {
                self.overlay.grabs.clear();
                self.overlay.error = err;
            }
        }
        self.overlay.windows = done.1;
        self.overlay.texs.clear();
        self.overlay.open = true;
        self.arm_capture = false;
        self.editor_hidden = true;
        self.note_shot();
    }

    /// Keep the front app stable while the capture layers finish closing.
    fn hold_capture_front(&mut self, ctx: &egui::Context) {
        if self.overlay.open || self.arm_capture || self.overlay_raise_frames == 0 {
            return;
        }
        self.overlay_raise_frames -= 1;
        if self.overlay_yield {
            if let Some(pid) = self.overlay_yield_pid {
                // ui::activate_app_pid — overlay close must not raise a background editor.
                crate::ui::activate_app_pid(pid);
            }
            if self.overlay_raise_frames == 0 {
                self.overlay_yield = false;
                self.overlay_yield_pid = None;
            }
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            // ui::activate_self — bring Snapo back if the overlay close deactivated it.
            crate::ui::activate_self();
        }
        ctx.request_repaint();
    }

    fn note_shot(&mut self) {
        let Some(grab) = self.overlay.grabs.first().cloned() else {
            return;
        };
        if self.overlay.mode == CaptureMode::Video {
            return;
        }
        if let Some(size) = self.overlay.preset {
            let scale = grab.image.width() as f32 / grab.size_pts[0].max(1.0);
            let w = (size[0] * scale).min(grab.image.width() as f32);
            let h = (size[1] * scale).min(grab.image.height() as f32);
            self.overlay.selection = Some([
                (grab.image.width() as f32 - w) * 0.5,
                (grab.image.height() as f32 - h) * 0.5,
                w,
                h,
            ]);
        } else if self.caps.selection == ShotMode::FullScreen {
            self.overlay.selection = Some([0.0, 0.0, grab.image.width() as f32, grab.image.height() as f32]);
        }
    }

    fn present_still(&mut self, image: image::RgbaImage, scale: u32) {
        let image = self.caps.decorate(image);
        if self.caps.share == ShareTo::Clipboard || self.caps.copy {
            self.caps.copy_image(&image);
        }
        if self.caps.share == ShareTo::Folder {
            self.caps.save_folder(&image);
        }
        if self.caps.preview && self.caps.open_in == OpenIn::Editor {
            // Keep annotations on the picture being left. The new screenshot is
            // the floor of undo: Cmd+Z must not walk back through earlier shots.
            if self.persist && self.library.items.iter().any(|it| it.id == self.current_id) {
                self.remember();
            }
            self.doc_name = local_name();
            self.replace_image(image, None, scale);
            self.history.clear();
            self.fit_pending = true;
        } else {
            self.archive_capture(&image, scale);
            self.toast("Saved.");
            self.toast_left = 5.0;
        }
    }

    pub fn finish_overlay_result(&mut self) {
        let Some(result) = self.overlay.result.take() else {
            return;
        };
        self.overlay.open = false;
        self.shot_accepted = true;
        match result {
            OverlayDone::Image(image) => {
                if crate::tools::looks_blank(&image) {
                    self.toast(crate::capture::screen::permission_hint());
                }
                let scale = if self.overlay.shot_scale > 0 {
                    self.overlay.shot_scale
                } else {
                    guess_scale()
                };
                self.present_still(image, scale);
            }
            OverlayDone::Scroll(region, first) => {
                let scale_u32 = self.overlay.shot_scale.max(1);
                let grab = self.overlay.grabs.get(self.overlay.active).or_else(|| self.overlay.grabs.first());
                let origin = grab.map(|g| g.origin).unwrap_or([0.0, 0.0]);
                let display = grab.map(|g| g.index).unwrap_or(1);
                let (sx, sy) = match grab {
                    Some(g) if g.size_pts[0] > 1.0 && g.size_pts[1] > 1.0 => (
                        g.image.width() as f32 / g.size_pts[0],
                        g.image.height() as f32 / g.size_pts[1],
                    ),
                    _ => (scale_u32 as f32, scale_u32 as f32),
                };
                let local_pts = [
                    region[0] / sx,
                    region[1] / sy,
                    (region[2] / sx).max(8.0),
                    (region[3] / sy).max(8.0),
                ];
                let points = [
                    origin[0] + local_pts[0],
                    origin[1] + local_pts[1],
                    local_pts[2],
                    local_pts[3],
                ];
                let est_height = first.height();
                self.scroll_job = Some(ScrollJob {
                    region,
                    local_pts,
                    points,
                    display,
                    scale: scale_u32,
                    first: Some(first),
                    session: None,
                    frames: 1,
                    est_height,
                    lost: false,
                    stitching: false,
                    progress: 0.0,
                    finish: false,
                    cancel: false,
                    restart: false,
                });
                self.toast("Scroll the selected area yourself, then click Done.");
            }
            OverlayDone::Video(region, full) => {
                let grab = self.overlay.grabs.get(self.overlay.active).or_else(|| self.overlay.grabs.first());
                // Not `shot_scale`: that is rounded, and a display can be at 125 % or 150 %.
                let scale = grab.map(|g| g.image.width() as f32 / g.size_pts[0].max(1.0)).unwrap_or(1.0);
                let origin = grab.map(|g| g.origin).unwrap_or([0.0, 0.0]);
                let points = if full {
                    let size = grab.map(|g| g.size_pts).unwrap_or([region[2], region[3]]);
                    [origin[0], origin[1], size[0], size[1]]
                } else {
                    [
                        origin[0] + region[0] / scale,
                        origin[1] + region[1] / scale,
                        (region[2] / scale).max(8.0),
                        (region[3] / scale).max(8.0),
                    ]
                };
                let stem = local_name();
                let dir = self.library.dir.join("videos").join(&stem);
                self.video_job = Some(VideoJob {
                    points,
                    flow: crate::video_edit::Recorder::ready(),
                    child: None,
                    closing: Vec::new(),
                    lost: 0,
                    dir: dir.clone(),
                    segments: Vec::new(),
                    current: None,
                    final_path: dir.join("take.mp4"),
                    next_seg: 0,
                    last_tick: 0.0,
                    cursor: self.caps.cursor,
                    width_text: format!("{:.0}", points[2]),
                    height_text: format!("{:.0}", points[3]),
                    armed: 0,
                    fresh: true,
                    confirm_discard: false,
                    hold: 0,
                    accrued: 0.0,
                    run_at: None,
                    shown: 0.0,
                    reselect: false,
                    still: false,
                });
                self.overlay.open = false;
                self.toast("Adjust the selection, then press Record.");
            }
        }
    }

    /// Start the background capture stream once a scrolling job has a UI context
    /// to wake. Skipped in unit tests so tests never capture the live screen.
    pub fn ensure_scroll_session(&mut self, ctx: &Context) {
        let Some(job) = self.scroll_job.as_mut() else {
            return;
        };
        if job.session.is_some() || job.finish || job.cancel || cfg!(test) {
            return;
        }
        let Some(first) = job.first.take() else {
            return;
        };
        let wake_ctx = ctx.clone();
        let wake = std::sync::Arc::new(move || wake_ctx.request_repaint());
        job.session = Some(crate::capture::scroll::ScrollSession::start(
            job.display,
            job.local_pts,
            job.points,
            job.region,
            first,
            MAX_SCROLL_HEIGHT,
            wake,
        ));
    }

    /// Poll the background scrolling session, or start the final stitch on Done.
    fn tick_scroll(&mut self, mut job: ScrollJob) {
        if job.cancel {
            if let Some(mut session) = job.session.take() {
                session.cancel();
            }
            self.toast("Scrolling capture cancelled.");
            return;
        }
        if job.restart {
            if let Some(mut session) = job.session.take() {
                session.cancel();
            }
            let w = job.region[2].max(1.0) as u32;
            let h = job.region[3].max(1.0) as u32;
            match crate::capture::screen::capture_rect(job.display, job.points, job.region, w, h) {
                Ok(image) => {
                    job.est_height = image.height();
                    job.first = Some(image);
                    job.frames = 1;
                    job.lost = false;
                    job.restart = false;
                    self.scroll_job = Some(job);
                }
                Err(err) => self.toast(err),
            }
            return;
        }
        if let Some(session) = job.session.as_mut() {
            if job.finish {
                session.finish();
            }
            let st = session.status();
            job.frames = st.frames;
            job.est_height = st.est_height;
            job.lost = st.lost;
            job.stitching = st.stitching || job.finish;
            job.progress = st.progress;

            if let Some(outcome) = session.poll_done() {
                let scale = job.scale.max(1);
                match outcome {
                    Ok(res) => {
                        self.doc_name = local_name();
                        self.present_still(res.image, scale);
                        if res.truncated {
                            self.toast("The picture reached its maximum height, so it was finished here.");
                        } else if res.gaps > 0 {
                            self.toast(format!(
                                "Stitched {} views ({} fast-scroll gap(s) may be missing content).",
                                res.used, res.gaps
                            ));
                        } else if res.used <= 1 {
                            self.toast("The page was not scrolled, so this is a single picture.");
                        } else {
                            self.toast(format!("Stitched {} views.", res.used));
                        }
                    }
                    Err(err) => {
                        self.toast(err);
                    }
                }
                return;
            }
            self.scroll_job = Some(job);
            return;
        }

        // No live worker (e.g. unit tests or Done pressed before the worker started).
        if job.finish {
            if let Some(first) = job.first.take() {
                self.doc_name = local_name();
                self.present_still(first, job.scale.max(1));
                self.toast("The page was not scrolled, so this is a single picture.");
            }
            return;
        }
        self.scroll_job = Some(job);
    }

    pub fn tick_jobs(&mut self, now: f64) {
        if let Some(job) = self.scroll_job.take() {
            self.tick_scroll(job);
        }

        if let Some(mut job) = self.video_job.take() {
            let dt = if job.last_tick == 0.0 { 0.0 } else { (now - job.last_tick) as f32 };
            job.last_tick = now;
            let was = job.flow.phase;
            job.flow.tick(dt);
            let phase = job.flow.phase;
            crate::capture::record::collect_closed(&mut job);
            // The countdown window must leave before the first piece starts.
            // A resume has no countdown, so it starts the next piece at once.
            if was == crate::video_edit::Phase::Countdown && phase == crate::video_edit::Phase::Recording {
                job.hold = 4;
            }
            // Pause is applied in the window after this tick, so the next frame
            // already sees Paused. Stop the recorder whenever it is still running
            // outside the recording phase, not only on the transition frame.
            if phase != crate::video_edit::Phase::Recording && job.child.is_some() {
                crate::capture::record::end_segment(&mut job);
            }
            if phase == crate::video_edit::Phase::Recording && job.child.is_none() {
                if job.hold > 0 {
                    job.hold -= 1;
                } else if crate::capture::record::still_closing(&job) {
                    // The last piece is still being closed on a worker thread.
                } else if let Err(err) = crate::capture::record::begin_segment(&mut job) {
                    self.toast(err);
                    job.flow.cancel();
                }
            } else if phase == crate::video_edit::Phase::Recording {
                if let Some(t0) = job.run_at {
                    job.shown = job.accrued + t0.elapsed().as_secs_f64();
                }
            }
            if matches!(phase, crate::video_edit::Phase::Stopped | crate::video_edit::Phase::Discarded) {
                self.video_job = Some(job);
                self.stop_video();
            } else {
                self.video_job = Some(job);
            }
        }

        self.poll_video_seal();
    }

    /// Pick up a finished take from the worker thread and open it.
    fn poll_video_seal(&mut self) {
        let Some(rx) = self.video_seal.as_ref() else {
            return;
        };
        let outcome = match rx.try_recv() {
            Ok(outcome) => outcome,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.video_seal = None;
                self.toast("Saving the video stopped unexpectedly.");
                return;
            }
        };
        self.video_seal = None;
        match outcome.result {
            Ok((path, info)) => {
                let mut note = format!("Joined {} pieces into {:.1} s.", outcome.pieces, info.duration);
                if outcome.lost > 0 {
                    note.push_str(&format!(" {} piece(s) could not be saved.", outcome.lost));
                }
                self.toast(note);
                self.open_movie(path, info, true);
            }
            Err(err) => self.toast(format!("Joining failed, so the pieces were kept. {err}")),
        }
    }

    pub fn stop_video(&mut self) {
        let Some(mut job) = self.video_job.take() else {
            return;
        };
        // Stopping the recorder and joining the pieces happen on worker threads,
        // so the window keeps responding however long the take was.
        crate::capture::record::end_segment(&mut job);
        let discard = job.flow.phase == crate::video_edit::Phase::Discarded;
        let reselect = job.reselect;
        let still = job.still;
        let points = job.points;
        if discard || still {
            crate::capture::record::discard_in_background(job);
            if still {
                self.capture_still_region(points);
            } else if reselect {
                self.toast("Select a region again.");
                self.capture_mode = crate::model::CaptureMode::Video;
                self.begin_capture();
            } else {
                self.toast("Recording discarded.");
            }
            return;
        }
        self.toast("Saving the video…");
        self.video_seal = Some(crate::capture::record::seal_in_background(job));
    }

    fn capture_still_region(&mut self, points: [f32; 4]) {
        let ratio = |g: &crate::capture::screen::DisplayGrab| g.image.width() as f32 / g.size_pts[0].max(1.0);
        let scale = self.overlay.grabs.get(self.overlay.active).map(ratio).unwrap_or(1.0);
        // 调用 capture/screen.rs capture_displays — `points` spans every display, a picture only one.
        match crate::capture::screen::capture_displays(self.caps.cursor, scale) {
            Ok(grabs) => {
                let on = |g: &&crate::capture::screen::DisplayGrab| (0..2).all(|i| points[i] >= g.origin[i] && points[i] < g.origin[i] + g.size_pts[i]);
                let Some(grab) = grabs.iter().find(on).or(grabs.first()) else {
                    return;
                };
                let scale = ratio(grab);
                let region = [(points[0] - grab.origin[0]) * scale, (points[1] - grab.origin[1]) * scale, points[2] * scale, points[3] * scale];
                let image = crate::tools::crop(&grab.image, region);
                self.doc_name = local_name();
                self.present_still(image, scale.round().max(1.0) as u32);
            }
            Err(err) => self.toast(err),
        }
    }

    pub fn open_movie(&mut self, path: std::path::PathBuf, info: crate::capture::media::Info, save: bool) {
        self.movie = Some(path.clone());
        self.player = crate::video_edit::Player::idle();
        self.player.timeline = crate::video_edit::Timeline::new(info.duration);
        self.player.fps = if info.fps > 1.0 { info.fps } else { 30.0 };
        self.player.muted = true;
        self.doc_name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("video").to_string();
        self.marks.clear();
        self.selected.clear();
        let poster = std::env::temp_dir().join("snapo-poster.png");
        if crate::capture::media::frame(&path, 0.05, &poster).is_ok() {
            if let Ok(image) = image::open(&poster) {
                self.image = std::sync::Arc::new(image.to_rgba8());
                self.bump();
            }
        }
        if save && self.persist {
            self.current_id = crate::library::new_id();
            let stored = self.library.dir.join("images").join(format!("{}.mp4", self.current_id));
            if std::fs::copy(&path, &stored).is_ok() {
                self.movie = Some(stored);
            }
            let bytes = std::fs::read(&poster).unwrap_or_default();
            let item = crate::library::Item {
                id: self.current_id.clone(),
                name: self.doc_name.clone(),
                created: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0),
                tags: Vec::new(),
                width: info.width,
                height: info.height,
                scale: 1,
                duration: info.duration as f32,
                video: format!("{}.mp4", self.current_id),
            };
            self.library.upsert(item, &bytes, &[], &self.style);
        }
        self.toast(format!("Saved the video. {:.1}s", info.duration));
        self.toast_left = 6.0;
    }

    /// Esc cancels a shot that is armed or on the selection layer.
    pub(crate) fn cancel_overlay_shot(&mut self) {
        self.arm_capture = false;
        self.shoot_wait = 0;
        self.shoot_rx = None;
        self.overlay.open = false;
        self.overlay.result = None;
        self.overlay.drag_from = None;
        self.overlay.moving = false;
        self.overlay.resize = None;
    }

    /// Enter accepts the current selection while the previous app keeps focus.
    fn confirm_overlay_shot(&mut self) {
        if !self.overlay.open || self.overlay.result.is_some() {
            return;
        }
        let active = self.overlay.active;
        let Some(grab) = self.overlay.grabs.get(active).cloned() else {
            return;
        };
        let region = self.overlay.selection.unwrap_or([
            0.0,
            0.0,
            grab.image.width() as f32,
            grab.image.height() as f32,
        ]);
        let cropped = crate::tools::crop(&grab.image, region);
        let scale = if grab.size_pts[0] > 1.0 {
            (grab.image.width() as f32 / grab.size_pts[0]).round().max(1.0) as u32
        } else {
            1
        };
        self.overlay.shot_scale = scale;
        self.overlay.result = Some(match self.overlay.mode {
            CaptureMode::Video => OverlayDone::Video(region, self.overlay.selection.is_none()),
            CaptureMode::Scroll => OverlayDone::Scroll(region, cropped),
            _ => OverlayDone::Image(cropped),
        });
        self.overlay.open = false;
    }

    /// When Snapo is not the front app, the overlay never becomes key, so Esc
    /// and Enter are read from the hardware instead of from egui input.
    pub(crate) fn poll_background_overlay_keys(&mut self) {
        if self.editor_was_front || !(self.overlay.open || self.arm_capture) {
            self.overlay_esc_held = false;
            self.overlay_enter_held = false;
            return;
        }
        let esc = crate::mod_listen::escape_down();
        let enter = crate::mod_listen::enter_down();
        if esc && !self.overlay_esc_held {
            self.cancel_overlay_shot();
        } else if enter && !self.overlay_enter_held {
            self.confirm_overlay_shot();
        }
        self.overlay_esc_held = esc;
        self.overlay_enter_held = enter;
    }

    pub fn handle_keys(&mut self, ctx: &Context) {
        // The selection layer is a second window and often is not the key
        // window, so Esc still arrives here while a shot is armed or on screen.
        if self.overlay.open || self.arm_capture {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.cancel_overlay_shot();
                ctx.request_repaint();
            }
            return;
        }
        if self.settings_open {
            self.read_shortcut(ctx);
            return;
        }
        self.watch_taps(ctx, false);
        if self.editing.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.finish_editing();
            }
            return;
        }
        let (shift, del, esc) = ctx.input(|i| {
            (
                i.modifiers.shift,
                i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let fired = self.taps.fired();
        if self.keys.hit(ctx, "redo", fired) && self.history.can_redo() {
            self.redo();
        } else if self.keys.hit(ctx, "undo", fired) {
            // Also with an empty history: a picture that was just deleted can still come back.
            self.undo();
        } else if self.keys.hit(ctx, "redo-y", fired) {
            self.redo();
        } else if self.keys.hit(ctx, "duplicate", fired) {
            self.duplicate_selected();
        } else if self.keys.hit(ctx, "copy", fired) {
            self.copy_now();
        } else if self.keys.hit(ctx, "paste", fired) {
            self.paste_now();
        } else if self.keys.hit(ctx, "select-all", fired) {
            self.selected = self.marks.iter().map(|m| m.id).collect();
        } else if del {
            self.delete_selected();
        } else if esc {
            self.selected.clear();
            self.region_sel = None;
            self.popup = Popup::None;
            self.drag = None;
            self.preview = None;
            self.tool = Tool::Move;
        } else if self.keys.hit(ctx, "shot", fired) {
            self.start_still();
        } else if self.keys.hit(ctx, "new", fired) {
            self.perform("new");
        } else if self.keys.hit(ctx, "close", fired) {
            self.perform("close");
        } else if self.keys.hit(ctx, "save", fired) {
            if self.persist {
                self.remember();
                self.dirty = false;
                self.toast("Saved. The marks stay editable next to the picture.");
            } else {
                self.toast("Saved for this session.");
            }
        } else if self.keys.hit(ctx, "export", fired) {
            self.toast("Export is ready from the blue button.");
        } else if self.keys.hit(ctx, "fit", fired) {
            self.pan = Vec2::ZERO;
            self.zoom = crate::ui::fit_zoom(self);
        } else if self.keys.hit(ctx, "actual", fired) {
            self.pan = Vec2::ZERO;
            self.zoom = 1.0;
        } else if self.keys.hit(ctx, "zoom-in", fired) {
            self.zoom = (self.zoom * 1.1).clamp(0.1, 8.0);
        } else if self.keys.hit(ctx, "zoom-out", fired) {
            self.zoom = (self.zoom / 1.1).clamp(0.1, 8.0);
        } else if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            crate::ui::commit_crop(self);
        }
        let (left, right, up, down) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
            )
        });
        let step = if shift { 10.0 } else { 1.0 };
        if left {
            self.nudge(-step, 0.0);
        }
        if right {
            self.nudge(step, 0.0);
        }
        if up {
            self.nudge(0.0, -step);
        }
        if down {
            self.nudge(0.0, step);
        }
        for (id, tool) in [
            ("tool-arrow", Tool::Arrow),
            ("tool-text", Tool::Text),
            ("tool-callout", Tool::Callout),
            ("tool-shape", Tool::Shape),
            ("tool-move", Tool::Move),
            ("tool-blur", Tool::Blur),
            ("tool-pen", Tool::Pen),
            ("tool-eraser", Tool::Eraser),
            ("tool-fill", Tool::Fill),
            ("tool-selection", Tool::Selection),
        ] {
            if self.keys.hit(ctx, id, fired) {
                self.tool = tool;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::CloseBracket) && i.modifiers.command) {
            self.reorder(true);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::OpenBracket) && i.modifiers.command) {
            self.reorder(false);
        }
    }

    fn watch_taps(&mut self, ctx: &Context, recording: bool) {
        let (time, mods, other) = ctx.input(|i| {
            let other = i.events.iter().any(|event| match event {
                egui::Event::Text(_) => true,
                egui::Event::Key { key, pressed: true, repeat: false, .. } => {
                    !matches!(
                        key,
                        egui::Key::ShiftLeft
                            | egui::Key::ShiftRight
                            | egui::Key::AltLeft
                            | egui::Key::AltRight
                            | egui::Key::ControlLeft
                            | egui::Key::ControlRight
                            | egui::Key::SuperLeft
                            | egui::Key::SuperRight
                            | egui::Key::Escape
                    )
                }
                _ => false,
            });
            (i.time, crate::shortcuts::ModsDown::from_egui(i.modifiers), other)
        });
        if recording {
            if self.record_for != self.shortcut_edit {
                self.record_taps = crate::shortcuts::TapWatch::default();
                self.record_for = self.shortcut_edit.clone();
            }
            // shortcuts::TapWatch::observe — record a double modifier while settings waits.
            self.record_taps.observe(time, mods, other);
        } else {
            // shortcuts::TapWatch::observe — match a double modifier in the editor.
            self.taps.observe(time, mods, other);
        }
        if self.taps.waiting() || self.record_taps.waiting() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    fn read_shortcut(&mut self, ctx: &Context) {
        let Some(id) = self.shortcut_edit.clone() else {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.settings_open = false;
            }
            return;
        };
        self.watch_taps(ctx, true);
        if let Some(modifier) = self.record_taps.fired() {
            self.finish_shortcut(&id, crate::shortcuts::Chord::double(modifier));
            return;
        }
        let found = ctx.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                return Some(None);
            }
            // On Ubuntu an active input method rewrites the logical key, so a
            // shortcut capture can see S for every letter. The physical key is
            // the one the user pressed.
            for event in &i.events {
                let egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers, .. } = event else {
                    continue;
                };
                if *key == egui::Key::Escape || *physical_key == Some(egui::Key::Escape) {
                    return Some(None);
                }
                let source = physical_key.filter(|k| crate::shortcuts::canonical(*k).is_some()).unwrap_or(*key);
                let Some(name) = crate::shortcuts::canonical(source) else {
                    continue;
                };
                return Some(Some(crate::shortcuts::Chord {
                    command: modifiers.command,
                    shift: modifiers.shift,
                    alt: modifiers.alt,
                    key: name,
                    double: None,
                }));
            }
            None
        });
        match found {
            Some(None) => self.shortcut_edit = None,
            Some(Some(chord)) => self.finish_shortcut(&id, chord),
            None => {}
        }
    }

    fn finish_shortcut(&mut self, id: &str, chord: crate::shortcuts::Chord) {
        if let Err(msg) = self.keys.assign(id, chord) {
            self.toast(msg);
            self.shortcut_edit = None;
        } else {
            if id == "shot" {
                self.hotkey_live = crate::menu_bar::sync_shot_hotkey(&self.keys.get("shot"), &mut self.hotkey_note);
            }
            self.shortcut_edit = None;
            self.save_settings();
        }
        self.record_for = None;
        self.record_taps = crate::shortcuts::TapWatch::default();
    }

    pub fn open_popup(&mut self, popup: Popup, anchor: Rect) {
        self.popup = popup;
        self.anchor = Some(anchor);
        self.opened_popup = true;
    }
}

fn read_window_manifest(dir: &std::path::Path) -> Vec<WindowShot> {
    let text = std::fs::read_to_string(dir.join("manifest.txt")).unwrap_or_default();
    let mut shots = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(4, '\t');
        let Some(id) = parts.next().and_then(|text| text.parse::<u32>().ok()) else { continue };
        let owner = parts.next().unwrap_or("").to_string();
        let title = parts.next().unwrap_or("").to_string();
        let file = parts.next().unwrap_or("");
        if file.is_empty() {
            continue;
        }
        // The pictures come later (poll_window_pick); the grid shows the names at once.
        shots.push(WindowShot {
            id,
            owner,
            title,
            pixels: None,
            thumb: None,
        });
    }
    shots
}

#[cfg(test)]
mod tests {
    use super::App;
    use egui::{Context, Event, Key, Modifiers, RawInput};

    #[test]
    fn a_covered_window_still_starts_the_tray_capture() {
        let ctx = Context::default();
        let mut app = App::for_test();
        app.persist = true;
        assert!(app.start_status_capture(crate::menu_bar::STATUS_REGION));
        assert!(app.arm_capture);
        assert!(!app.editor_hidden);

        // The compositor can withhold a paint while another window is in front.
        // eframe then runs only App::logic, which is what a tray click gets.
        let mut frame = eframe::Frame::_new_kittest();
        let output = ctx.run_logic(
            &RawInput {
                time: Some(1.0),
                predicted_dt: 0.05,
                ..Default::default()
            },
            |ctx| eframe::App::logic(&mut app, ctx, &mut frame),
        );
        let hidden = app.editor_hidden;
        let commands = output
            .viewport_commands
            .get(&egui::ViewportId::ROOT)
            .cloned()
            .unwrap_or_default();
        app.arm_capture = false;
        app.shoot_rx = None;
        assert!(hidden, "the tray capture must leave the editor even when the window is not painted");
        assert!(
            !commands.contains(&egui::ViewportCommand::Visible(false)),
            "a hidden editor cannot open the capture layers on X11: {commands:?}"
        );
    }

    #[test]
    fn escape_cancels_an_armed_screenshot() {
        let ctx = Context::default();
        let mut app = App::for_test();
        app.arm_capture = true;
        app.overlay.countdown = 2.0;
        let mut output = ctx.run_ui(
            RawInput {
                events: vec![Event::Key {
                    key: Key::Escape,
                    physical_key: Some(Key::Escape),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::default(),
                }],
                time: Some(1.0),
                ..Default::default()
            },
            |ui| app.handle_keys(ui.ctx()),
        );
        output.textures_delta.clear();
        assert!(!app.arm_capture, "esc stops a shot that has not been taken yet");
        assert!(!app.overlay.open);
        assert_eq!(app.shoot_wait, 0);
    }

    #[test]
    fn undo_does_not_remove_consecutive_screenshots() {
        let mut app = App::for_test();
        let first = image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 0, 0, 255]));
        let second = image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 2, 0, 255]));
        app.present_still(first, 1);
        app.present_still(second, 1);
        assert_eq!(app.image.get_pixel(0, 0).0, [0, 2, 0, 255]);

        app.push_undo();
        let id = app.alloc_id();
        app.marks.push(crate::model::Mark::make(
            id,
            crate::model::MarkKind::Text {
                rect: [1.0, 1.0, 4.0, 4.0],
                text: "note".into(),
            },
            crate::model::Style::default(),
        ));

        app.undo();
        assert!(app.marks.is_empty(), "undo still removes the annotation");
        assert_eq!(app.image.get_pixel(0, 0).0, [0, 2, 0, 255]);

        app.undo();
        app.undo();
        assert_eq!(
            app.image.get_pixel(0, 0).0,
            [0, 2, 0, 255],
            "further undo must not delete the screenshots"
        );
        assert!(!app.history.can_undo());
    }
}
