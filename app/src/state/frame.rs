use super::App;
use image::RgbaImage;

impl eframe::App for App {
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if !crate::ui::take_window_grab() {
            return;
        }
        let released = raw_input
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: false, .. }));
        if !released {
            let pos = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
            raw_input.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: ctx.input(|i| i.modifiers),
            });
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_marks();
        // Do not leave a recorder, scroll stream, or window picker running after the window is gone.
        self.cancel_window_pick();
        self.scroll_job = None;
        if let Some(child) = self.video_job.as_ref().and_then(|job| job.child.as_ref()) {
            crate::capture::screen::interrupt_movie(child);
        }
        if let Some(item) = self.library.trashed.clone() {
            self.library.purge_trash(&item.id);
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Runs even when the window is hidden or another app is in front.
        crate::menu_bar::poll(self, ctx);
        self.poll_window_pick(ctx);
        // state::doc::poll_picker — the answer of an open file dialog.
        self.poll_picker(ctx);
        // A covered or unfocused window may never get `ui`. The tray click is
        // handled above, so the shot itself has to start here as well
        // (state::capture::tick_armed_capture).
        let dt = ctx.input(|i| i.unstable_dt).min(0.25);
        self.tick_armed_capture(ctx, dt);
        self.capture_ticked = true;
        // Esc and Enter still have to work when the previous app keeps focus.
        self.poll_background_overlay_keys();
        // A background editor may never get `ui`, so the capture layers are
        // opened here as well (ui::overlay::show_ctx).
        if self.overlay.open || self.editor_hidden || self.arm_capture {
            crate::ui::show_capture_layers(self, ctx);
            self.overlay_drawn = true;
        }
        // The overlay writes its result from a child window. A covered editor
        // may only run logic, so the still has to be accepted here as well
        // (state::capture::finish_overlay_result).
        self.finish_overlay_result();
        // `ui` is skipped while the window is covered, minimized or parked off the screen, but a
        // capture is started and the editor is brought back there (tick_armed_capture). Asking
        // from here, which always runs, means one missed frame cannot strand the window.
        if self.arm_capture || self.overlay.open || self.editor_hidden || self.overlay_raise_frames > 0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frames += 1;
        let ctx = ui.ctx().clone();
        if self.screenshot.is_some() {
            ctx.request_repaint();
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }
        // Every viewport command asks for another frame, so an unchanged title is not sent again.
        let title = format!("{} — {}", self.doc_name, crate::brand::NAME);
        if ctx.input(|i| i.viewport().title.as_deref() != Some(title.as_str())) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        if self.frames == 2 {
            ctx.enable_accesskit();
            wake_control_names();
        }
        if self.frames < 45 {
            ctx.request_repaint();
        }
        if std::env::var_os("SNAPO_FRAMELOG").is_some() && (self.drag.is_some() || self.video_job.is_some()) {
            let ms = ctx.input(|i| i.unstable_dt) * 1000.0;
            eprintln!("snapo_frame_ms {ms:.3}");
        }
        let now = ctx.input(|i| i.time);
        // While a take runs, the screen recorder shares the GPU and the CPU with
        // this window. The timer only needs a few updates a second, and input
        // already wakes the window, so do not redraw every window at full rate.
        let taking = self
            .video_job
            .as_ref()
            .is_some_and(|job| matches!(job.flow.phase, crate::video_edit::Phase::Recording | crate::video_edit::Phase::Paused));
        if taking || self.video_seal.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        } else if self.scroll_job.is_some() {
            // The worker thread captures frames and wakes us on changes; keep a
            // light fallback poll so Done/Cancel and completion always render.
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        } else if self.video_job.is_some()
            || self.overlay.open
            || self.arm_capture
            || self.editor_hidden
        {
            ctx.request_repaint();
        }
        self.ensure_scroll_session(&ctx);
        self.tick_jobs(now);
        crate::ui::show(self, ui);
        self.finish_overlay_result();
        // Overlay selection writes `overlay.result` from a child window. If the
        // editor is hidden on Wayland, bring it back on this same painted frame
        // (state::capture::tick_armed_capture).
        if !self.overlay.open && self.editor_hidden && !self.arm_capture {
            let dt = ctx.input(|i| i.unstable_dt).min(0.25);
            self.tick_armed_capture(&ctx, dt);
        }
        if self.screenshot.is_some() && !self.shot_done && self.frames >= 120 {
            self.shot_done = true;
            let path = self.screenshot.clone().unwrap();
            ctx.request_screenshot(move |image| {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Some(picture) = RgbaImage::from_raw(
                    image.width() as u32,
                    image.height() as u32,
                    image.as_raw().to_vec(),
                ) {
                    if let Err(err) = picture.save(&path) {
                        eprintln!("Snapo screenshot error: {err}");
                    }
                } else {
                    eprintln!("Snapo screenshot error: bad pixel buffer");
                }
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn wake_control_names() {
    #[cfg(target_os = "macos")]
    {
        let pid = std::process::id().to_string();
        let helper = env!("SNAPO_AXWAKE");
        let _ = std::process::Command::new(helper).arg(pid).spawn();
    }
}
