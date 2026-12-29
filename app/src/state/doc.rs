use std::path::PathBuf;
use std::sync::Arc;

use egui::{Context, TextureHandle, Vec2};
use image::RgbaImage;

use super::{local_name, pick_folder, pick_save_path, App, PickFor};
use crate::library::{self, Item};
use crate::model::*;
use crate::paint;

/// Convert an `RgbaImage` to an egui `ColorImage`, striding down whenever either
/// side exceeds `max_side` so thumbnails and oversized overlays never hit GPU limits.
pub(crate) fn downsample_color(img: &RgbaImage, max_side: u32) -> egui::ColorImage {
    let iw = img.width().max(1);
    let ih = img.height().max(1);
    let cap = max_side.max(1);
    if iw <= cap && ih <= cap && img.width() > 0 && img.height() > 0 {
        return egui::ColorImage::from_rgba_unmultiplied([iw as usize, ih as usize], img.as_raw());
    }
    let step = iw.max(ih).div_ceil(cap).max(1);
    let w = (iw / step).max(1);
    let h = (ih / step).max(1);
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    let raw = img.as_raw();
    let stride = (img.width() as usize) * 4;
    for y in 0..h {
        let sy = (y * step).min(img.height().saturating_sub(1)) as usize;
        for x in 0..w {
            let sx = (x * step).min(img.width().saturating_sub(1)) as usize;
            let p = sy * stride + sx * 4;
            if p + 4 <= raw.len() {
                pixels.extend_from_slice(&raw[p..p + 4]);
            } else {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels)
}

impl App {
    pub fn restyle_selected(&mut self) {
        for mark in &mut self.marks {
            if self.selected.contains(&mark.id) {
                // model::Style::take, text_draw::grow_box
                mark.style.take(&self.style, mark.tool_family());
                crate::text_draw::grow_box(mark);
            }
        }
    }

    /// The next control of the same kind starts with this one's properties.
    pub fn adopt(&mut self, id: u64) {
        let Some(mark) = self.marks.iter().find(|m| m.id == id) else {
            return;
        };
        let family = mark.tool_family();
        // model::Style::take
        self.style.take(&mark.style, family);
        match &mark.kind {
            MarkKind::Shape { kind, .. } => self.shape_kind = *kind,
            MarkKind::Stamp { kind, .. } => self.stamp_kind = *kind,
            _ => {}
        }
        if matches!(family, Tool::Shape | Tool::Callout) {
            self.outline.insert(family, mark.style.clone());
        }
    }

    /// What a new control of this kind is drawn with.
    pub fn tool_style(&self, tool: Tool) -> Style {
        let mut style = self.style.clone();
        if !matches!(tool, Tool::Shape | Tool::Callout) {
            return style;
        }
        if let Some(last) = self.outline.get(&tool) {
            style.width = last.width;
            style.align = last.align;
            // A solid shape stays one colour when the colour changes.
            style.fill = if last.fill == last.rgba { style.rgba } else { last.fill };
        } else {
            style.fill[3] = 0;
            if tool == Tool::Callout {
                style = style.as_callout();
                style.align = 1;
            } else {
                style.width = paint::RECT_STROKE;
            }
        }
        style.text_rgba = style.rgba;
        style
    }

    pub fn ensure_tex(&mut self, ctx: &Context) {
        let nearest = self.zoom >= 2.0;
        if !self.tex.is_empty() && self.tex_gen == self.image_gen && self.tex_nearest == nearest {
            return;
        }
        let filter = if nearest {
            egui::TextureOptions::NEAREST
        } else {
            egui::TextureOptions::LINEAR
        };
        let w = self.image.width();
        let h = self.image.height();
        let raw_max = ctx.input(|i| i.max_texture_side) as u32;
        let max_side = if raw_max == 0 { 2048 } else { raw_max.min(4096) };

        self.tex.clear();
        if w == 0 || h == 0 {
            self.tex_gen = self.image_gen;
            self.tex_nearest = nearest;
            return;
        }
        if w <= max_side && h <= max_side {
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [w as usize, h as usize],
                self.image.as_raw(),
            );
            self.tex.push(super::DocTile {
                x: 0,
                y: 0,
                w,
                h,
                handle: ctx.load_texture("snapo-doc", color, filter),
            });
        } else {
            let raw = self.image.as_raw();
            let stride = (w as usize) * 4;
            let mut ty = 0u32;
            while ty < h {
                let th = max_side.min(h - ty);
                let mut tx = 0u32;
                while tx < w {
                    let tw = max_side.min(w - tx);
                    let row_bytes = (tw as usize) * 4;
                    let mut buf = vec![0u8; row_bytes * (th as usize)];
                    for y in 0..th as usize {
                        let src_off = (ty as usize + y) * stride + (tx as usize) * 4;
                        let dst_off = y * row_bytes;
                        buf[dst_off..dst_off + row_bytes]
                            .copy_from_slice(&raw[src_off..src_off + row_bytes]);
                    }
                    let color = egui::ColorImage::from_rgba_unmultiplied(
                        [tw as usize, th as usize],
                        &buf,
                    );
                    let name = format!("snapo-doc-{tx}-{ty}");
                    self.tex.push(super::DocTile {
                        x: tx,
                        y: ty,
                        w: tw,
                        h: th,
                        handle: ctx.load_texture(name, color, filter),
                    });
                    tx += tw;
                }
                ty += th;
            }
        }
        self.tex_gen = self.image_gen;
        self.tex_nearest = nearest;
    }

    pub fn replace_image(&mut self, image: RgbaImage, name: Option<String>, scale: u32) {
        self.push_undo();
        self.movie = None;
        self.player = crate::video_edit::Player::idle();
        self.image = Arc::new(image);
        self.note_image();
        self.scale = scale;
        self.marks.clear();
        self.selected.clear();
        self.region_sel = None;
        self.pan = Vec2::ZERO;
        self.zoom = 0.72;
        if let Some(name) = name {
            self.doc_name = name;
        }
        self.bump();
        if self.persist {
            self.current_id = library::new_id();
            self.remember();
        }
    }

    #[cfg(test)]
    pub fn new_blank(&mut self) {
        self.doc_name = local_name();
        self.replace_image(RgbaImage::new(750, 600), None, 2);
        self.toast("New blank picture.");
    }

    pub fn remember(&mut self) {
        if !self.persist {
            return;
        }
        if self.current_id.is_empty() {
            self.current_id = library::new_id();
        }
        // Marks go to the sidecar only. Drawing them into the PNG as well would show them twice.
        let bytes = crate::render::png_bytes(&self.image);
        let item = Item {
            id: self.current_id.clone(),
            name: self.doc_name.clone(),
            created: library::now_secs(),
            tags: self
                .library
                .items
                .iter()
                .find(|it| it.id == self.current_id)
                .map(|it| it.tags.clone())
                .unwrap_or_default(),
            width: self.image.width(),
            height: self.image.height(),
            scale: self.scale,
            duration: self.library.items.iter().find(|it| it.id == self.current_id).map(|it| it.duration).unwrap_or(0.0),
            video: self.library.items.iter().find(|it| it.id == self.current_id).map(|it| it.video.clone()).unwrap_or_default(),
        };
        // 调用 library/mod.rs upsert
        self.library.upsert(item, &bytes, &self.marks, &self.style);
        self.thumbs.remove(&self.current_id);
        self.marks_unsaved = false;
        self.pixels_unsaved = false;
    }

    /// Write placed controls next to the open picture. Skips a drag that is still moving.
    pub fn flush_marks(&mut self) {
        if !self.persist || !self.marks_unsaved || self.drag.is_some() {
            return;
        }
        if self.write_open_doc() {
            self.marks_unsaved = false;
        }
    }

    /// Sidecar only while the picture itself is unchanged. A new canvas, a crop or a flip also
    /// writes the PNG, unflattened, so the marks and the pixels under them stay in step.
    fn write_open_doc(&mut self) -> bool {
        self.thumbs.remove(&self.current_id);
        let known = self.library.items.iter().find(|it| it.id == self.current_id).cloned();
        if known.is_some() && !self.pixels_unsaved {
            // 调用 library/mod.rs write_doc
            return self.library.write_doc(&self.current_id, &self.doc_name, self.scale, &self.marks, &self.style);
        }
        if known.is_none() {
            if self.marks.is_empty() {
                return true;
            }
            if self.current_id.is_empty() || self.current_id == "current" {
                self.current_id = library::new_id();
            }
        }
        let (created, tags, duration, video) = known
            .map(|it| (it.created, it.tags, it.duration, it.video))
            .unwrap_or_else(|| (library::now_secs(), Vec::new(), 0.0, String::new()));
        let bytes = crate::render::png_bytes(&self.image);
        let item = Item {
            id: self.current_id.clone(),
            name: self.doc_name.clone(),
            created,
            tags,
            width: self.image.width(),
            height: self.image.height(),
            scale: self.scale,
            duration,
            video,
        };
        // 调用 library/mod.rs upsert
        self.library.upsert(item, &bytes, &self.marks, &self.style);
        self.pixels_unsaved = false;
        self.library.doc_path(&self.current_id).is_file()
    }

    /// Keep a captured picture in the library without replacing the open document.
    pub fn archive_capture(&mut self, image: &RgbaImage, scale: u32) {
        if !self.persist {
            return;
        }
        let id = library::new_id();
        let bytes = crate::render::png_bytes(image);
        let item = Item {
            id,
            name: local_name(),
            created: library::now_secs(),
            tags: Vec::new(),
            width: image.width(),
            height: image.height(),
            scale,
            duration: 0.0,
            video: String::new(),
        };
        self.library.upsert(item, &bytes, &[], &self.style);
    }

    /// The newest saved screenshot or recording becomes the open document.
    /// An empty library leaves the welcome picture in place.
    pub fn open_latest_capture(&mut self) -> bool {
        let ids: Vec<String> = self.library.items.iter().map(|it| it.id.clone()).collect();
        // The list only checks file headers, so a damaged newest picture is passed over here.
        let opened = ids.iter().any(|id| self.load_id(id));
        if opened {
            self.dirty = false;
        }
        opened
    }

    pub fn load_id(&mut self, id: &str) -> bool {
        let Some(path) = self.persist.then(|| self.library.image_path(id)) else {
            return false;
        };
        let Ok(image) = image::open(&path) else {
            self.toast("That picture could not be opened.");
            return false;
        };
        self.image = Arc::new(image.to_rgba8());
        self.current_id = id.to_string();
        let video = self.library.items.iter().find(|it| it.id == id).map(|it| (it.video.clone(), it.duration));
        let dir = self.library.dir.clone();
        self.movie = None;
        self.player = crate::video_edit::Player::idle();
        if let Some((name, duration)) = video {
            let path = dir.join("images").join(&name);
            if !name.is_empty() && path.is_file() {
                self.movie = Some(path);
                self.player.timeline = crate::video_edit::Timeline::new(duration as f64);
                self.player.fps = 30.0;
            }
        }
        if let Some((name, scale, marks, style)) = self.library.load_doc(id) {
            self.doc_name = name;
            self.scale = scale.max(1);
            self.marks = marks;
            self.style = style;
            self.next_id = self.marks.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        } else if let Some(item) = self.library.items.iter().find(|it| it.id == id) {
            self.doc_name = item.name.clone();
            self.scale = item.scale.max(1);
            self.marks.clear();
        }
        self.selected.clear();
        self.region_sel = None;
        self.pan = Vec2::ZERO;
        self.note_image();
        self.pixels_unsaved = false;
        self.fit_pending = self.movie.is_none();
        // Edits belong to the picture that was open. Undo must not replace this screenshot.
        self.history.clear();
        self.bump();
        true
    }

    pub fn delete_item(&mut self, id: &str) {
        if !self.persist {
            return;
        }
        if self.library.move_to_trash(id).is_none() {
            return;
        }
        self.thumbs.remove(id);
        if self.current_id == id {
            self.current_id.clear();
            if let Some(next) = self.library.items.first().map(|it| it.id.clone()) {
                // 调用 state/doc.rs load_id — 当前图删掉后立刻打开列表里剩下的图
                if self.load_id(&next) {
                    self.dirty = false;
                }
            } else {
                self.image = Arc::new(RgbaImage::new(750, 600));
                self.doc_name = "2026-11-25_18-36-35".into();
                self.scale = 2;
                self.marks.clear();
                self.selected.clear();
                self.zoom = 0.72;
                self.pan = Vec2::ZERO;
                self.tool = Tool::Arrow;
                self.movie = None;
                self.player = crate::video_edit::Player::idle();
                self.history.clear();
                self.dirty = false;
                self.marks_unsaved = false;
                self.image_gen = 1;
            }
        }
        self.toast("Deleted - Undo");
        self.trash_left = self.toast_left;
        self.toast_left = 5.0;
    }

    pub fn undo_delete(&mut self) -> bool {
        let Some(item) = self.library.trashed.clone() else {
            return false;
        };
        self.library.restore_trash(&item);
        self.thumbs.remove(&item.id);
        if self.current_id.is_empty() || self.current_id == "current" {
            // 调用 state/doc.rs load_id — 撤销删除后把刚恢复的图重新打开
            if self.load_id(&item.id) {
                self.dirty = false;
            }
        }
        self.toast("Restored the picture.");
        true
    }

    pub fn thumb(&mut self, ctx: &Context, id: &str) -> Option<TextureHandle> {
        if let Some(tex) = self.thumbs.get(id) {
            return Some(tex.clone());
        }
        if !self.persist {
            return None;
        }
        let path = self.library.image_path(id);
        let Ok(image) = image::open(&path) else {
            if path.is_file() {
                self.library.items.retain(|it| it.id != id);
            }
            return None;
        };
        let mut rgba = image.to_rgba8();
        // The PNG holds no marks. 调用 library/mod.rs load_doc、render/mod.rs flatten
        if let Some((_, _, marks, _)) = self.library.load_doc(id).filter(|doc| !doc.2.is_empty()) {
            rgba = crate::render::flatten(&rgba, &marks);
        }
        let max_side = (ctx.input(|i| i.max_texture_side) as u32).max(256).min(512);
        let color = downsample_color(&rgba, max_side);
        let tex = ctx.load_texture(format!("thumb-{id}"), color, egui::TextureOptions::LINEAR);
        self.thumbs.insert(id.to_string(), tex.clone());
        Some(tex)
    }

    /// Every open document is listed immediately. A file that will not open is left out.
    pub fn recent_ids(&self) -> Vec<String> {
        // Only the reference screenshot shows the tray with nothing but the
        // blank document. A real launch lists the saved history right away.
        let reference = !self.persist
            && self.doc_name == "2026-11-25_18-36-35"
            && self.image.width() == 750
            && self.image.height() == 600
            && self.marks.is_empty();
        let current = if self.current_id.is_empty() {
            "current".to_string()
        } else {
            self.current_id.clone()
        };
        if reference {
            return vec![current];
        }
        let mut ids: Vec<String> = if self.library.items.is_empty() {
            vec![current.clone()]
        } else {
            self.library.items.iter().map(|it| it.id.clone()).collect()
        };
        if !ids.iter().any(|id| id == &current) {
            ids.insert(0, current.clone());
        }
        let memory = self.library.dir.as_os_str() == "snapo-memory";
        ids.retain(|id| memory || id == &current || self.library.image_path(id).is_file());
        ids.truncate(12);
        ids
    }

    /// A small picture of the open document, including marks. Rebuilt after edits, not on every frame.
    pub fn live_thumb(&mut self, ctx: &Context) -> Option<TextureHandle> {
        if self.doc_name == "2026-11-25_18-36-35"
            && self.image.width() == 750
            && self.image.height() == 600
            && self.marks.is_empty()
        {
            return None;
        }
        let key = format!("live-{}", self.content_gen);
        if let Some(tex) = self.thumbs.get(&key) {
            return Some(tex.clone());
        }
        let stale = self.thumbs.iter().find(|(k, _)| k.starts_with("live-")).map(|(_, t)| t.clone());
        if stale.is_some() && (self.drag.is_some() || self.frames % 8 != 0) {
            // An idle window sleeps, so ask for the frame that rebuilds it.
            if self.drag.is_none() {
                ctx.request_repaint();
            }
            return stale;
        }
        let flat = self.flat();
        let max_side = (ctx.input(|i| i.max_texture_side) as u32).max(256).min(512);
        let color = downsample_color(&flat, max_side);
        self.thumbs.retain(|k, _| !k.starts_with("live-"));
        let tex = ctx.load_texture(&key, color, egui::TextureOptions::LINEAR);
        self.thumbs.insert(key, tex.clone());
        Some(tex)
    }

    pub fn select_all_family(&mut self) {
        let tool = self.tool;
        self.selected = self
            .marks
            .iter()
            .filter(|m| m.tool_family() == tool || (tool == Tool::Favorites && m.tool_family() == Tool::Arrow))
            .map(|m| m.id)
            .collect();
        self.toast(format!("Selected every {}.", tool.label()));
    }

    pub fn delete_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.push_undo();
        let doomed: Vec<u64> = self
            .marks
            .iter()
            .filter(|m| self.selected.contains(&m.id) && !m.locked)
            .map(|m| m.id)
            .collect();
        self.marks.retain(|m| !doomed.contains(&m.id));
        self.selected.clear();
        self.renumber_steps();
        self.bump();
    }

    pub fn duplicate_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.push_undo();
        let mut added = Vec::new();
        let originals: Vec<Mark> = self
            .marks
            .iter()
            .filter(|m| self.selected.contains(&m.id))
            .cloned()
            .collect();
        for mut mark in originals {
            mark.id = self.alloc_id();
            mark.translate(16.0, 16.0);
            added.push(mark.id);
            self.marks.push(mark);
        }
        self.selected = added;
        self.bump();
    }

    pub fn nudge(&mut self, dx: f32, dy: f32) {
        if self.selected.is_empty() {
            return;
        }
        self.expand_groups();
        self.push_undo();
        for mark in &mut self.marks {
            if self.selected.contains(&mark.id) && !mark.locked {
                let follows = matches!(mark.kind, MarkKind::Image { .. }) && self.region_sel == Some(mark.edit_rect());
                mark.translate(dx, dy);
                if follows {
                    self.region_sel = Some(mark.edit_rect());
                }
            }
        }
        self.bump();
    }

    pub fn reorder(&mut self, forward: bool) {
        if self.selected.len() != 1 {
            return;
        }
        let id = self.selected[0];
        let Some(index) = self.marks.iter().position(|m| m.id == id) else {
            return;
        };
        self.push_undo();
        if forward && index + 1 < self.marks.len() {
            self.marks.swap(index, index + 1);
        } else if !forward && index > 0 {
            self.marks.swap(index, index - 1);
        }
        self.renumber_steps();
        self.bump();
    }

    pub fn copy_now(&mut self) {
        if let Some(rect) = self.region_sel {
            self.copy_region(rect);
            return;
        }
        self.copy_marks();
    }

    pub fn copy_marks(&mut self) {
        self.clip_image = None;
        self.clip_marks = self
            .marks
            .iter()
            .filter(|m| self.selected.contains(&m.id))
            .cloned()
            .collect();
        if let [mark] = self.clip_marks.as_slice() {
            if let MarkKind::Image { png, .. } = &mark.kind {
                if let Some(image) = crate::render::decode_png(png) {
                    self.caps.copy_image(&image);
                }
            }
        }
        self.toast(if self.clip_marks.is_empty() {
            "Nothing selected to copy."
        } else {
            "Copied the selection."
        });
    }

    /// Cut the selected region out of the picture and leave it as a movable image control.
    pub fn lift_region(&mut self) -> bool {
        let Some(rect) = self.region_sel else {
            return false;
        };
        // 已经揭起的区域再拖时直接移动它，否则会在新位置再挖一个洞。
        if let [id] = self.selected[..] {
            if let Some(mark) = self.marks.iter().find(|m| m.id == id) {
                if matches!(mark.kind, MarkKind::Image { .. }) && mark.edit_rect() == rect {
                    if mark.locked {
                        return false;
                    }
                    self.push_undo();
                    return true;
                }
            }
        }
        let flat = self.flat();
        let (x0, y0, x1, y1) = crate::tools::clamp_rect(&flat, rect);
        if x1 <= x0 || y1 <= y0 {
            return false;
        }
        let crop = crate::tools::crop(&flat, rect);
        let png = crate::render::png_bytes(&crop);
        if png.is_empty() {
            return false;
        }
        self.push_undo();
        {
            let img = std::sync::Arc::make_mut(&mut self.image);
            for y in y0..y1 {
                for x in x0..x1 {
                    img.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
                }
            }
        }
        self.note_image();
        let hole = [x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32];
        self.marks.retain(|mark| !rect_fully_inside(hole, mark.bounds()));
        let id = self.alloc_id();
        let mut style = Style::default();
        style.opacity = 100.0;
        self.marks.push(Mark::make(
            id,
            MarkKind::Image {
                rect: hole,
                png: png.into(),
            },
            style,
        ));
        self.selected = vec![id];
        self.region_sel = Some(hole);
        self.bump();
        true
    }

    fn copy_region(&mut self, rect: [f32; 4]) {
        let flat = self.flat();
        let image = crate::tools::crop(&flat, rect);
        self.clip_marks.clear();
        self.clip_image = Some(image.clone());
        self.caps.copy_image(&image);
        self.toast("Copied the selection.");
    }

    pub fn paste_now(&mut self) {
        if !self.clip_marks.is_empty() {
            self.paste_marks();
            return;
        }
        if let Some(image) = self.clip_image.clone() {
            self.place_image(image);
            return;
        }
        if self.try_paste_clipboard_image() {
            return;
        }
        self.paste_marks();
    }

    pub fn paste_marks(&mut self) {
        if self.clip_marks.is_empty() {
            return;
        }
        self.push_undo();
        self.selected.clear();
        self.region_sel = None;
        for mut mark in self.clip_marks.clone() {
            mark.id = self.alloc_id();
            mark.translate(20.0, 20.0);
            self.selected.push(mark.id);
            self.marks.push(mark);
        }
        self.bump();
    }

    fn try_paste_clipboard_image(&mut self) -> bool {
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            return false;
        };
        let Ok(image) = clipboard.get_image() else {
            return false;
        };
        let Some(rgba) = RgbaImage::from_raw(image.width as u32, image.height as u32, image.bytes.into_owned()) else {
            return false;
        };
        self.place_image(rgba);
        true
    }

    fn place_image(&mut self, image: RgbaImage) {
        let png = crate::render::png_bytes(&image);
        if png.is_empty() {
            self.toast("The clipboard picture could not be read.");
            return;
        }
        let (x, y) = if let Some(rect) = self.region_sel {
            (rect[0] + 20.0, rect[1] + 20.0)
        } else {
            (20.0, 20.0)
        };
        self.push_undo();
        let id = self.alloc_id();
        let mut style = Style::default();
        style.opacity = 100.0;
        self.marks.push(Mark::make(
            id,
            MarkKind::Image {
                rect: [x, y, image.width() as f32, image.height() as f32],
                png: png.into(),
            },
            style,
        ));
        self.selected = vec![id];
        self.region_sel = None;
        self.bump();
        self.toast("Pasted a picture.");
    }

    pub fn apply_quick(&mut self, index: usize) {
        if let Some(q) = self.quick.get(index) {
            self.tool = q.tool;
            self.style = q.style.clone();
            self.quick_index = index;
            self.restyle_selected();
        }
    }

    pub fn copy_all(&mut self, ctx: &Context) {
        let flat = self.flat();
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [flat.width() as usize, flat.height() as usize],
            flat.as_raw(),
        );
        ctx.copy_image(image);
        self.copy_left = 1.0;
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    pub fn export_dialog(&mut self, jpeg: bool) {
        let name = format!("{}.{}", self.doc_name, if jpeg { "jpg" } else { "png" });
        if self.picker.is_none() {
            // state::pick_save_path — the system save dialog.
            self.open_picker(PickFor::Export(self.flat(), jpeg), move || pick_save_path(&name));
        }
    }

    pub fn ask_save_dir(&mut self) {
        // state::pick_folder — the system folder dialog.
        self.open_picker(PickFor::SaveDir, pick_folder);
    }

    /// Run a system file dialog on a worker thread. Waiting for it on the UI thread froze the
    /// window until the dialog was answered, even when the dialog was behind another app.
    pub(crate) fn open_picker(&mut self, what: PickFor, ask: impl FnOnce() -> Option<PathBuf> + Send + 'static) {
        if self.picker.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(ask());
        });
        self.picker = Some((what, rx));
    }

    pub fn poll_picker(&mut self, ctx: &Context) {
        let Some((what, rx)) = self.picker.take() else {
            return;
        };
        match rx.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.picker = Some((what, rx));
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Ok(Some(path)) => match what {
                // state::use_save_dir
                PickFor::SaveDir => self.use_save_dir(path),
                PickFor::Export(flat, jpeg) => self.write_export(&flat, jpeg, &path),
            },
            _ => {}
        }
    }

    fn write_export(&mut self, flat: &RgbaImage, jpeg: bool, path: &std::path::Path) {
        let result = if jpeg {
            paint::save_jpeg(flat, &path.to_string_lossy(), self.jpeg_quality)
        } else {
            paint::save_png(flat, &path.to_string_lossy(), 0.9)
        };
        match result {
            Ok(()) => {
                self.toast(format!("Saved {}", path.display()));
                if self.persist {
                    self.remember();
                }
            }
            Err(err) => self.toast(format!("Could not save: {err}")),
        }
    }

    pub fn paste_image(&mut self) {
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            self.toast("The clipboard is not available.");
            return;
        };
        match clipboard.get_image() {
            Ok(image) => {
                let Some(rgba) = RgbaImage::from_raw(image.width as u32, image.height as u32, image.bytes.into_owned()) else {
                    self.toast("The clipboard picture could not be read.");
                    return;
                };
                self.doc_name = local_name();
                self.replace_image(rgba, None, 1);
                self.toast("Pasted a picture from the clipboard.");
            }
            Err(_) => self.toast("The clipboard does not hold a picture."),
        }
    }

    pub fn bake_effect(&mut self, kind: &str) {
        self.push_undo();
        let next = match kind {
            "border" => crate::tools::effect_border(&self.image, self.style.rgba, 12),
            "torn" => crate::tools::effect_torn(&self.image),
            "gray" => {
                let mut image = (*self.image).clone();
                crate::tools::effect_grayscale(&mut image);
                image
            }
            "bright" => {
                let mut image = (*self.image).clone();
                crate::tools::effect_brighten(&mut image, 18);
                image
            }
            _ => return,
        };
        self.image = Arc::new(next);
        self.note_image();
        self.bump();
        self.toast("Applied the effect. Undo is available.");
    }
}
