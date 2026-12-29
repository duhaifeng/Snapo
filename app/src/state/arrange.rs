//! Align, stack, lock and group the selection. Menus and the right-click
//! menu both call these.

use std::sync::Arc;

use egui::Vec2;
use image::RgbaImage;

use super::{App, Edge};
use crate::model::Mark;

#[derive(Clone)]
pub struct DocBuf {
    pub name: String,
    pub image: Arc<RgbaImage>,
    pub marks: Vec<Mark>,
    pub scale: u32,
    pub zoom: f32,
    pub pan: Vec2,
    pub id: String,
    pub dirty: bool,
    pub movie: Option<std::path::PathBuf>,
    pub player: crate::video_edit::Player,
}

impl App {
    pub fn expand_groups(&mut self) {
        let groups: Vec<u64> = self
            .marks
            .iter()
            .filter(|m| self.selected.contains(&m.id) && m.group != 0)
            .map(|m| m.group)
            .collect();
        for mark in &self.marks {
            if mark.group != 0 && groups.contains(&mark.group) && !self.selected.contains(&mark.id) {
                self.selected.push(mark.id);
            }
        }
    }

    fn selected_unlocked(&self) -> Vec<u64> {
        self.marks
            .iter()
            .filter(|m| self.selected.contains(&m.id) && !m.locked)
            .map(|m| m.id)
            .collect()
    }

    pub fn align_selected(&mut self, edge: Edge) {
        self.expand_groups();
        let ids = self.selected_unlocked();
        if ids.len() < 2 {
            return;
        }
        let rects: Vec<(u64, [f32; 4])> = self
            .marks
            .iter()
            .filter(|m| ids.contains(&m.id))
            .map(|m| (m.id, m.edit_rect()))
            .collect();
        let min_x = rects.iter().map(|(_, r)| r[0]).fold(f32::MAX, f32::min);
        let max_r = rects.iter().map(|(_, r)| r[0] + r[2]).fold(f32::MIN, f32::max);
        let min_y = rects.iter().map(|(_, r)| r[1]).fold(f32::MAX, f32::min);
        let max_b = rects.iter().map(|(_, r)| r[1] + r[3]).fold(f32::MIN, f32::max);
        self.push_undo();
        for mark in &mut self.marks {
            if !ids.contains(&mark.id) {
                continue;
            }
            let r = mark.edit_rect();
            let (dx, dy) = match edge {
                Edge::Left => (min_x - r[0], 0.0),
                Edge::Right => (max_r - r[2] - r[0], 0.0),
                Edge::Center => ((min_x + max_r) * 0.5 - r[2] * 0.5 - r[0], 0.0),
                Edge::Top => (0.0, min_y - r[1]),
                Edge::Bottom => (0.0, max_b - r[3] - r[1]),
                Edge::Middle => (0.0, (min_y + max_b) * 0.5 - r[3] * 0.5 - r[1]),
            };
            // 调用 model.rs translate
            mark.translate(dx, dy);
        }
        self.bump();
    }

    pub fn distribute_selected(&mut self, horizontal: bool) {
        self.expand_groups();
        let ids = self.selected_unlocked();
        if ids.len() < 3 {
            return;
        }
        let mut rects: Vec<(u64, [f32; 4])> = self
            .marks
            .iter()
            .filter(|m| ids.contains(&m.id))
            .map(|m| (m.id, m.edit_rect()))
            .collect();
        if horizontal {
            rects.sort_by(|a, b| a.1[0].partial_cmp(&b.1[0]).unwrap_or(std::cmp::Ordering::Equal));
        } else {
            rects.sort_by(|a, b| a.1[1].partial_cmp(&b.1[1]).unwrap_or(std::cmp::Ordering::Equal));
        }
        let first = rects[0].1;
        let last = rects[rects.len() - 1].1;
        let span = if horizontal {
            (last[0] + last[2]) - first[0]
        } else {
            (last[1] + last[3]) - first[1]
        };
        let total: f32 = rects.iter().map(|(_, r)| if horizontal { r[2] } else { r[3] }).sum();
        let gap = (span - total) / (rects.len() - 1) as f32;
        let mut cursor = if horizontal { first[0] } else { first[1] };
        self.push_undo();
        for (id, rect) in &rects {
            if let Some(mark) = self.marks.iter_mut().find(|m| m.id == *id) {
                // 调用 model.rs translate
                if horizontal {
                    mark.translate(cursor - rect[0], 0.0);
                    cursor += rect[2] + gap;
                } else {
                    mark.translate(0.0, cursor - rect[1]);
                    cursor += rect[3] + gap;
                }
            }
        }
        self.bump();
    }

    pub fn bring(&mut self, forward: bool, all_the_way: bool) {
        let ids = self.selected_unlocked();
        if ids.is_empty() {
            return;
        }
        if !all_the_way {
            if ids.len() == 1 {
                self.reorder(forward);
                self.renumber_steps();
            }
            return;
        }
        self.push_undo();
        if forward {
            let mut top = Vec::new();
            self.marks.retain(|m| {
                if ids.contains(&m.id) {
                    top.push(m.clone());
                    false
                } else {
                    true
                }
            });
            self.marks.extend(top);
        } else if all_the_way {
            let mut bottom = Vec::new();
            self.marks.retain(|m| {
                if ids.contains(&m.id) {
                    bottom.push(m.clone());
                    false
                } else {
                    true
                }
            });
            bottom.append(&mut self.marks);
            self.marks = bottom;
        }
        self.renumber_steps();
        self.bump();
    }

    pub fn toggle_lock(&mut self) {
        let ids = self.selected.clone();
        if ids.is_empty() {
            return;
        }
        self.push_undo();
        for mark in &mut self.marks {
            if ids.contains(&mark.id) {
                mark.locked = !mark.locked;
            }
        }
        self.bump();
    }

    pub fn group_selected(&mut self) {
        let ids = self.selected_unlocked();
        if ids.len() < 2 {
            return;
        }
        self.push_undo();
        let group = self.alloc_id();
        for mark in &mut self.marks {
            if ids.contains(&mark.id) {
                mark.group = group;
            }
        }
        self.bump();
    }

    pub fn ungroup_selected(&mut self) {
        let groups: Vec<u64> = self
            .marks
            .iter()
            .filter(|m| self.selected.contains(&m.id))
            .map(|m| m.group)
            .filter(|g| *g != 0)
            .collect();
        if groups.is_empty() {
            return;
        }
        self.push_undo();
        for mark in &mut self.marks {
            if groups.contains(&mark.group) {
                mark.group = 0;
            }
        }
        self.bump();
    }

    pub fn renumber_steps(&mut self) {
        let mut n = 1u32;
        for mark in &mut self.marks {
            if let crate::model::MarkKind::Step { n: slot, .. } = &mut mark.kind {
                *slot = n;
                n += 1;
            }
        }
        self.step_n = n;
    }

    pub fn apply_hex(&mut self, text: &str) {
        let hex = text.trim().trim_start_matches('#');
        if hex.len() != 6 {
            return;
        }
        let Ok(value) = u32::from_str_radix(hex, 16) else {
            return;
        };
        self.set_ink([(value >> 16) as u8, (value >> 8) as u8, value as u8, 255]);
    }

    /// Paint with `rgba`. Selected marks change colour only; a callout's letters follow.
    pub fn set_ink(&mut self, rgba: [u8; 4]) {
        if self.style.fill == self.style.rgba {
            self.style.fill = rgba;
        }
        self.style.rgba = rgba;
        self.remember_color(rgba);
        if self.selected.is_empty() {
            return;
        }
        for mark in &mut self.marks {
            if self.selected.contains(&mark.id) {
                // A solid shape is one colour, so its interior follows the outline.
                if matches!(mark.kind, crate::model::MarkKind::Shape { .. }) && mark.style.fill == mark.style.rgba {
                    mark.style.fill = rgba;
                }
                mark.style.rgba = rgba;
                if matches!(mark.kind, crate::model::MarkKind::Callout { .. }) {
                    mark.style.text_rgba = rgba;
                }
            }
        }
        self.bump();
    }

    pub fn remember_color(&mut self, color: [u8; 4]) {
        self.recent_colors.retain(|c| c != &color);
        self.recent_colors.insert(0, color);
        self.recent_colors.truncate(8);
    }

    pub fn sample_pixel(&mut self, x: i32, y: i32) {
        if x < 0 || y < 0 || x as u32 >= self.image.width() || y as u32 >= self.image.height() {
            self.picking = false;
            return;
        }
        let p = self.image.get_pixel(x as u32, y as u32).0;
        self.hex_draft = format!("{:02X}{:02X}{:02X}", p[0], p[1], p[2]);
        self.picking = false;
        self.set_ink(p);
    }

    pub fn take_slot(&self) -> DocBuf {
        DocBuf {
            name: self.doc_name.clone(),
            image: std::sync::Arc::clone(&self.image),
            marks: self.marks.clone(),
            scale: self.scale,
            zoom: self.zoom,
            pan: self.pan,
            id: self.current_id.clone(),
            dirty: self.dirty,
            movie: self.movie.clone(),
            player: self.player.clone(),
        }
    }

    pub fn install_slot(&mut self, slot: DocBuf) {
        self.doc_name = slot.name;
        self.image = slot.image;
        self.marks = slot.marks;
        self.scale = slot.scale;
        self.zoom = slot.zoom;
        self.pan = slot.pan;
        self.current_id = slot.id;
        self.dirty = slot.dirty;
        self.movie = slot.movie;
        self.player = slot.player;
        self.selected.clear();
        self.region_sel = None;
        self.note_image();
        self.mark_tex.clear();
        self.history.clear();
    }

    pub fn sync_slot(&mut self) {
        if self.docs.is_empty() {
            self.docs.push(self.take_slot());
            self.doc_index = 0;
            return;
        }
        if self.doc_index >= self.docs.len() {
            self.doc_index = 0;
        }
        self.docs[self.doc_index] = self.take_slot();
    }

    pub fn new_document(&mut self) {
        self.sync_slot();
        self.doc_name = super::local_name();
        self.image = std::sync::Arc::new(image::RgbaImage::new(750, 600));
        self.marks.clear();
        self.selected.clear();
        self.region_sel = None;
        self.movie = None;
        self.player = crate::video_edit::Player::idle();
        // Undo must not bring the previous document into this one.
        self.history.clear();
        self.scale = 2;
        self.zoom = 0.72;
        self.pan = egui::Vec2::ZERO;
        self.current_id.clear();
        self.dirty = false;
        self.note_image();
        self.docs.push(self.take_slot());
        self.doc_index = self.docs.len() - 1;
        self.toast("New document.");
    }

    pub fn switch_doc(&mut self, index: usize) {
        if index >= self.docs.len() || index == self.doc_index {
            return;
        }
        self.sync_slot();
        self.doc_index = index;
        let slot = self.docs[index].clone();
        self.install_slot(slot);
    }

    pub fn request_close_doc(&mut self) {
        if self.dirty {
            self.close_prompt = true;
            return;
        }
        self.close_doc();
    }

    pub fn close_doc(&mut self) {
        self.close_prompt = false;
        if self.docs.len() <= 1 {
            self.dirty = false;
            return;
        }
        self.docs.remove(self.doc_index);
        if self.doc_index >= self.docs.len() {
            self.doc_index = self.docs.len() - 1;
        }
        let slot = self.docs[self.doc_index].clone();
        self.install_slot(slot);
    }

    pub fn load_quicks(&mut self) {
        let path = self.library.dir.join("styles.json");
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(quick) = serde_json::from_slice(&bytes) {
                self.quick = quick;
            }
        }
    }

    pub fn flip(&mut self, horizontal: bool) {
        self.push_undo();
        let flipped = if horizontal {
            image::imageops::flip_horizontal(&*self.image)
        } else {
            image::imageops::flip_vertical(&*self.image)
        };
        let (axis, size) = if horizontal { (0, flipped.width()) } else { (1, flipped.height()) };
        self.image = std::sync::Arc::new(flipped);
        for mark in &mut self.marks {
            // 调用 model.rs mirror
            mark.mirror(axis, size as f32);
            flip_image_pixels(mark, horizontal);
        }
        self.note_image();
        self.bump();
    }

    pub fn perform(&mut self, id: &str) {
        match id {
            "new" => self.new_document(),
            "paste-image" => self.paste_image(),
            "save" => {
                self.remember();
                self.dirty = false;
                self.toast("Saved. The marks stay editable next to the picture.");
            }
            "save-as" | "export" => self.export_dialog(false),
            "copy-flat" => {}
            "undo" => self.undo(),
            "redo" => self.redo(),
            "cut" => {
                self.copy_now();
                if self.region_sel.is_none() {
                    self.delete_selected();
                }
            }
            "copy" => self.copy_now(),
            "paste" => self.paste_now(),
            "duplicate" => self.duplicate_selected(),
            "delete" => self.delete_selected(),
            "select-all" => self.selected = self.marks.iter().map(|m| m.id).collect(),
            "zoom-in" => self.zoom = (self.zoom * 1.1).clamp(0.1, 8.0),
            "zoom-out" => self.zoom = (self.zoom / 1.1).clamp(0.1, 8.0),
            "fit" => self.zoom = crate::ui::fit_zoom(self),
            "actual" => {
                self.zoom = 1.0;
                self.pan = egui::Vec2::ZERO;
            }
            "crop" => self.tool = crate::model::Tool::Crop,
            "resize" => self.resize_canvas_by(40, 40),
            "flip-h" => self.flip(true),
            "flip-v" => self.flip(false),
            "rotate" => self.rotate_image(),
            "prefs" => self.prefs_open = true,
            "about" => {
                self.popup = crate::state::Popup::Help;
            }
            "close" => self.request_close_doc(),
            "align-left" => self.align_selected(Edge::Left),
            "align-center" => self.align_selected(Edge::Center),
            "align-right" => self.align_selected(Edge::Right),
            "align-top" => self.align_selected(Edge::Top),
            "align-middle" => self.align_selected(Edge::Middle),
            "align-bottom" => self.align_selected(Edge::Bottom),
            "distribute-h" => self.distribute_selected(true),
            "distribute-v" => self.distribute_selected(false),
            "forward" => self.bring(true, false),
            "back" => self.bring(false, false),
            "front" => self.bring(true, true),
            "to-back" => self.bring(false, true),
            "lock" => self.toggle_lock(),
            "group" => self.group_selected(),
            "ungroup" => self.ungroup_selected(),
            _ => {}
        }
    }

    pub fn resize_canvas_by(&mut self, dw: i32, dh: i32) {
        self.push_undo();
        let w = (self.image.width() as i32 + dw).max(1) as u32;
        let h = (self.image.height() as i32 + dh).max(1) as u32;
        let mut next = image::RgbaImage::new(w, h);
        for (x, y, p) in self.image.enumerate_pixels() {
            if x < w && y < h {
                next.put_pixel(x, y, *p);
            }
        }
        self.image = std::sync::Arc::new(next);
        self.note_image();
        self.bump();
    }

    pub fn rotate_image(&mut self) {
        self.push_undo();
        let rotated = image::imageops::rotate90(&*self.image);
        self.image = std::sync::Arc::new(rotated);
        self.marks.clear();
        self.selected.clear();
        self.note_image();
        self.bump();
        self.toast("Rotated the picture. Marks were cleared because the page size changed.");
    }
}

fn flip_image_pixels(mark: &mut crate::model::Mark, horizontal: bool) {
    let crate::model::MarkKind::Image { png, .. } = &mut mark.kind else {
        return;
    };
    let Some(src) = crate::render::decode_png(png) else {
        return;
    };
    let flipped = if horizontal {
        image::imageops::flip_horizontal(&src)
    } else {
        image::imageops::flip_vertical(&src)
    };
    *png = crate::render::png_bytes(&flipped).into();
}
