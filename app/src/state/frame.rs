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
        if let Some(item) = self.library.trashed.clone() {
            self.library.purge_trash(&item.id);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frames += 1;
        let ctx = ui.ctx().clone();
        crate::menu_bar::poll(self, &ctx);
        if self.screenshot.is_some() {
            ctx.request_repaint();
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{} — {}", self.doc_name, crate::brand::NAME)));
        if self.frames == 2 {
            ctx.enable_accesskit();
            wake_control_names();
        }
        if self.frames < 45 {
            ctx.request_repaint();
        }
        if std::env::var_os("SNAPWISE_FRAMELOG").is_some() && self.drag.is_some() {
            let ms = ctx.input(|i| i.unstable_dt) * 1000.0;
            eprintln!("snapwise_frame_ms {ms:.3}");
        }
        let now = ctx.input(|i| i.time);
        if self.scroll_job.is_some()
            || self.video_job.is_some()
            || self.overlay.open
            || self.arm_capture
        {
            ctx.request_repaint();
        }
        self.tick_jobs(now);
        crate::ui::show(self, ui);
        self.finish_overlay_result();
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
                        eprintln!("Snapwise screenshot error: {err}");
                    }
                } else {
                    eprintln!("Snapwise screenshot error: bad pixel buffer");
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
        let helper = env!("SNAPWISE_AXWAKE");
        let _ = std::process::Command::new(helper).arg(pid).spawn();
    }
}
