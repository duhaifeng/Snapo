//! Background frame collector for manual scrolling captures.
//!
//! While the user scrolls the selected region, this module captures frames as
//! fast as possible (20 fps via ScreenCaptureKit on macOS, with a region-only
//! fallback elsewhere) and retains only well-spaced keyframes using the fast
//! row-signature matcher. When the user clicks Done, the collected keyframes
//! are stitched once in a single verified pass so slow stitching can never
//! cause dropped frames.

#[cfg(target_os = "macos")]
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::RgbaImage;

use super::screen;
use super::stitch::{self, FrameSig, ShiftMatch, StitchResult};

/// Cap on retained keyframes to bound memory even on very long captures.
const MAX_KEYFRAMES: usize = 160;

/// Live progress reported from the worker thread to the floating bar.
#[derive(Clone, Default)]
pub struct ScrollStatus {
    pub frames: u32,
    pub est_height: u32,
    pub lost: bool,
    pub stitching: bool,
    /// 0 while capturing, then 0..=1 while the views are stitched.
    pub progress: f32,
    pub error: Option<String>,
}

/// Pure keyframe selector fed with raw frames during a scrolling capture.
pub struct ScrollCollector {
    width: u32,
    height: u32,
    max_height: u32,
    keyframes: Vec<RgbaImage>,
    /// Signature of the last keyframe on the main continuous chain.
    last_saved_sig: FrameSig,
    /// Most recent frame seen that has not yet been promoted to a keyframe.
    latest: Option<(RgbaImage, FrameSig)>,
    /// Signature of the most recent frame saved while `lost == true`, used to
    /// space out post-gap keyframes without losing the main-chain reference.
    lost_tail_sig: Option<FrameSig>,
    first_is_overlay: bool,
    est_height: u32,
    lost: bool,
}

impl ScrollCollector {
    pub fn new(first: RgbaImage, max_height: u32) -> Self {
        let width = first.width();
        let height = first.height();
        let sig = FrameSig::from_image(&first);
        Self {
            width,
            height,
            max_height: max_height.max(height),
            keyframes: vec![first],
            last_saved_sig: sig,
            latest: None,
            lost_tail_sig: None,
            first_is_overlay: true,
            est_height: height,
            lost: false,
        }
    }

    pub fn full(&self) -> bool {
        self.keyframes.len() >= MAX_KEYFRAMES || self.est_height >= self.max_height
    }

    pub fn status(&self) -> ScrollStatus {
        ScrollStatus {
            frames: self.keyframes.len() as u32,
            est_height: self.est_height,
            lost: self.lost,
            stitching: false,
            progress: 0.0,
            error: None,
        }
    }

    /// Feed a newly captured frame. Returns true if visible status changed.
    pub fn push(&mut self, frame: RgbaImage) -> bool {
        if frame.width() != self.width || frame.height() != self.height || self.full() {
            return false;
        }
        let sig = FrameSig::from_image(&frame);
        let prev_status = (self.keyframes.len(), self.est_height, self.lost);

        // Replace the initial overlay crop (which may contain the cursor) with
        // the first clean stream frame when the view has not moved yet.
        if self.first_is_overlay && self.keyframes.len() == 1 {
            self.first_is_overlay = false;
            if stitch::is_same_frame(&self.last_saved_sig, &sig) {
                self.keyframes[0] = frame;
                self.last_saved_sig = sig;
                return false;
            }
        }
        self.first_is_overlay = false;

        let h = self.height;
        let low = (h / 6).max(20);
        let high = (h * 3 / 5).max(low + 1);

        match stitch::estimate_shift_auto(&self.last_saved_sig, &sig) {
            ShiftMatch::Same => {}
            ShiftMatch::Moved(shift) if shift > 0 => {
                let s = shift as u32;
                self.lost = false;
                self.lost_tail_sig = None;
                if s < low {
                    self.latest = Some((frame, sig));
                } else if s <= high {
                    self.keyframes.push(frame);
                    self.last_saved_sig = sig;
                    self.latest = None;
                    self.est_height = self.est_height.saturating_add(s);
                } else {
                    // Large step: promote the buffered `latest` frame first as a
                    // bridge so adjacent keyframes still share generous overlap.
                    if let Some((bridge, bsig)) = self.latest.take() {
                        if let ShiftMatch::Moved(bs) = stitch::estimate_shift_auto(&self.last_saved_sig, &bsig) {
                            if bs > 0 {
                                self.est_height = self.est_height.saturating_add(bs as u32);
                            }
                        }
                        self.keyframes.push(bridge);
                        self.last_saved_sig = bsig;
                        if let ShiftMatch::Moved(rem) = stitch::estimate_shift_auto(&self.last_saved_sig, &sig) {
                            if rem > 0 {
                                self.est_height = self.est_height.saturating_add(rem as u32);
                            }
                        } else {
                            self.est_height = self.est_height.saturating_add(s);
                        }
                    } else {
                        self.est_height = self.est_height.saturating_add(s);
                    }
                    if self.keyframes.len() < MAX_KEYFRAMES {
                        self.keyframes.push(frame);
                        self.last_saved_sig = sig;
                    }
                }
            }
            ShiftMatch::Moved(shift) => {
                // Scrolled back up: keep spaced keyframes so final stitching can
                // follow the path cleanly without losing overlap on resumption.
                let s = shift.unsigned_abs();
                self.lost = false;
                self.lost_tail_sig = None;
                if s >= low {
                    self.latest = Some((frame, sig));
                }
            }
            ShiftMatch::Lost => {
                // First see if the buffered `latest` frame bridges `last_saved` and `frame`.
                if let Some((bridge, bsig)) = self.latest.take() {
                    if let ShiftMatch::Moved(rem) = stitch::estimate_shift_auto(&bsig, &sig) {
                        if let ShiftMatch::Moved(bs) = stitch::estimate_shift_auto(&self.last_saved_sig, &bsig) {
                            if bs > 0 {
                                self.est_height = self.est_height.saturating_add(bs as u32);
                            }
                        }
                        self.keyframes.push(bridge);
                        if self.keyframes.len() < MAX_KEYFRAMES {
                            self.keyframes.push(frame);
                            self.last_saved_sig = sig;
                        } else {
                            self.last_saved_sig = bsig;
                        }
                        if rem > 0 {
                            self.est_height = self.est_height.saturating_add(rem as u32);
                        }
                        self.lost = false;
                        self.lost_tail_sig = None;
                        return prev_status != (self.keyframes.len(), self.est_height, self.lost);
                    }
                }

                // Still unmatched: keep `last_saved_sig` pointing at the main
                // chain so scrolling back up recovers automatically, while
                // saving spaced post-gap frames so later content is not lost.
                self.lost = true;
                let save = match self.lost_tail_sig.as_ref() {
                    None => true,
                    Some(lsig) => match stitch::estimate_shift_auto(lsig, &sig) {
                        ShiftMatch::Same => false,
                        ShiftMatch::Moved(s) => s.unsigned_abs() >= low,
                        ShiftMatch::Lost => true,
                    },
                };
                if save && self.keyframes.len() < MAX_KEYFRAMES {
                    self.lost_tail_sig = Some(sig);
                    self.keyframes.push(frame);
                } else {
                    self.latest = Some((frame, sig));
                }
            }
        }

        prev_status != (self.keyframes.len(), self.est_height, self.lost)
    }

    /// Flush the most recent buffered frame and stitch all retained keyframes.
    #[cfg(test)]
    pub fn finish(self) -> StitchResult {
        self.finish_with(&mut |_| {})
    }

    pub fn finish_with(mut self, on_progress: &mut dyn FnMut(f32)) -> StitchResult {
        if let Some((last, _)) = self.latest.take() {
            if self.keyframes.len() < MAX_KEYFRAMES {
                self.keyframes.push(last);
            }
        }
        stitch::stitch_sequence_progress(&self.keyframes, self.max_height, on_progress)
    }
}

/// Active background capture + final-stitch session.
pub struct ScrollSession {
    stop: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    stdin_handle: Arc<Mutex<Option<std::process::ChildStdin>>>,
    status: Arc<Mutex<ScrollStatus>>,
    done: Receiver<Result<StitchResult, String>>,
    stopping: bool,
}

impl ScrollSession {
    pub fn start(
        display: u32,
        local_pts: [f32; 4],
        global_pts: [f32; 4],
        region_px: [f32; 4],
        first: RgbaImage,
        max_height: u32,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        let stdin_handle: Arc<Mutex<Option<std::process::ChildStdin>>> = Arc::new(Mutex::new(None));
        let initial = ScrollStatus {
            frames: 1,
            est_height: first.height(),
            lost: false,
            stitching: false,
            progress: 0.0,
            error: None,
        };
        let status = Arc::new(Mutex::new(initial));
        let (tx, rx) = mpsc::channel();

        let stop_t = Arc::clone(&stop);
        let cancel_t = Arc::clone(&cancel);
        let stdin_t = Arc::clone(&stdin_handle);
        let status_t = Arc::clone(&status);

        std::thread::spawn(move || {
            let out_w = first.width();
            let out_h = first.height();
            let mut collector = ScrollCollector::new(first, max_height);
            let mut error: Option<String> = None;

            let update_status = |col: &ScrollCollector, stitching: bool, err: Option<String>| {
                if let Ok(mut st) = status_t.lock() {
                    let mut next = col.status();
                    next.stitching = stitching;
                    next.error = err;
                    *st = next;
                }
                wake();
            };

            #[cfg(target_os = "macos")]
            let mut used_stream = false;
            #[cfg(not(target_os = "macos"))]
            let used_stream = false;
            #[cfg(target_os = "macos")]
            {
                if let Ok(mut child) = screen::start_scroll_stream(display, local_pts, out_w, out_h) {
                    let stdin = child.stdin.take();
                    if let Ok(mut guard) = stdin_t.lock() {
                        *guard = stdin;
                    }
                    if let Some(mut err) = child.stderr.take() {
                        std::thread::spawn(move || {
                            let mut buf = [0u8; 256];
                            while std::io::Read::read(&mut err, &mut buf).unwrap_or(0) > 0 {}
                        });
                    }
                    if let Some(mut stdout) = child.stdout.take() {
                        let (frame_tx, frame_rx) = mpsc::channel::<RgbaImage>();
                        std::thread::spawn(move || {
                            let mut hdr = [0u8; 8];
                            loop {
                                if stdout.read_exact(&mut hdr).is_err() {
                                    break;
                                }
                                let fw = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
                                let fh = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
                                let bytes = (fw as usize).saturating_mul(fh as usize).saturating_mul(4);
                                if bytes == 0 || bytes > 128 * 1024 * 1024 {
                                    break;
                                }
                                let mut buf = vec![0u8; bytes];
                                if stdout.read_exact(&mut buf).is_err() {
                                    break;
                                }
                                if let Some(img) = RgbaImage::from_raw(fw, fh, buf) {
                                    if frame_tx.send(img).is_err() {
                                        break;
                                    }
                                }
                            }
                        });

                        let mut received = 0u32;
                        let started = Instant::now();
                        let give_up = Duration::from_millis(500);
                        let mut draining = false;
                        let mut drain_until = Instant::now();
                        loop {
                            if cancel_t.load(Ordering::Acquire) {
                                break;
                            }
                            match frame_rx.recv_timeout(Duration::from_millis(40)) {
                                Ok(img) => {
                                    received += 1;
                                    if collector.push(img) {
                                        update_status(&collector, false, None);
                                    }
                                    if collector.full() {
                                        stop_t.store(true, Ordering::Release);
                                        if let Ok(mut guard) = stdin_t.lock() {
                                            *guard = None;
                                        }
                                        break;
                                    }
                                    if draining && Instant::now() >= drain_until {
                                        break;
                                    }
                                }
                                Err(mpsc::RecvTimeoutError::Timeout) => {
                                    if received == 0 && started.elapsed() > give_up {
                                        // Helper never produced a frame (usually missing Screen Recording permission).
                                        break;
                                    }
                                    if stop_t.load(Ordering::Acquire) {
                                        if !draining {
                                            draining = true;
                                            drain_until = Instant::now() + Duration::from_millis(120);
                                            if let Ok(mut guard) = stdin_t.lock() {
                                                *guard = None;
                                            }
                                        } else if Instant::now() >= drain_until {
                                            break;
                                        }
                                    }
                                }
                                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                            }
                        }
                        used_stream = received > 0;
                    }
                    if let Ok(mut guard) = stdin_t.lock() {
                        *guard = None;
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = (local_pts, &stdin_t);
            }

            if !used_stream && !stop_t.load(Ordering::Acquire) {
                // Fallback polling loop: captures only the selected rectangle.
                let mut consecutive_errs = 0u32;
                while !stop_t.load(Ordering::Acquire) && !collector.full() {
                    let t0 = Instant::now();
                    match screen::capture_rect(display, global_pts, region_px, out_w, out_h) {
                        Ok(img) => {
                            consecutive_errs = 0;
                            if collector.push(img) {
                                update_status(&collector, false, None);
                            }
                        }
                        Err(err) => {
                            consecutive_errs += 1;
                            if consecutive_errs >= 3 {
                                error = Some(err);
                                break;
                            }
                        }
                    }
                    let elapsed = t0.elapsed();
                    if elapsed < Duration::from_millis(40) {
                        std::thread::sleep(Duration::from_millis(40) - elapsed);
                    }
                }
            }

            if cancel_t.load(Ordering::Acquire) {
                return;
            }

            // On the fallback path (or if the stream ended cleanly), take one
            // final grab right as the user clicked Done so the very bottom is kept.
            if !used_stream && error.is_none() && !collector.full() {
                if let Ok(img) = screen::capture_rect(display, global_pts, region_px, out_w, out_h) {
                    collector.push(img);
                }
            }

            update_status(&collector, true, error.clone());
            let status_p = Arc::clone(&status_t);
            let wake_p = Arc::clone(&wake);
            let result = match error {
                Some(err) if collector.status().frames <= 1 => Err(err),
                _ => Ok(collector.finish_with(&mut |progress| {
                    if let Ok(mut st) = status_p.lock() {
                        st.stitching = true;
                        st.progress = progress;
                    }
                    wake_p();
                })),
            };
            let _ = tx.send(result);
            wake();
        });

        Self { stop, cancel, stdin_handle, status, done: rx, stopping: false }
    }

    pub fn status(&self) -> ScrollStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn finish(&mut self) {
        if !self.stopping {
            self.stopping = true;
            self.stop.store(true, Ordering::Release);
            if let Ok(mut guard) = self.stdin_handle.lock() {
                *guard = None;
            }
        }
    }

    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Release);
        self.finish();
    }

    pub fn poll_done(&self) -> Option<Result<StitchResult, String>> {
        self.done.try_recv().ok()
    }
}

impl Drop for ScrollSession {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn page(w: u32, h: u32) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(w, h, Rgba([10, 12, 16, 255]));
        for y in 0..h {
            let line = y / 18;
            let seed = line.wrapping_mul(2654435761) ^ 0x9e37_79b9;
            let y_in = y % 18;
            if y_in >= 3 && y_in <= 12 {
                let len = ((seed >> 8) % (w - 60).max(40)) + 40;
                for x in 12..(12 + len).min(w - 8) {
                    let bit = (x.wrapping_mul(31) ^ seed.wrapping_mul(17).wrapping_add(y_in * 13)) & 7;
                    if bit < 3 {
                        let v = 180 + ((seed.wrapping_add(x * 3)) & 55) as u8;
                        img.put_pixel(x, y, Rgba([v, v.saturating_add(4), v.saturating_add(8), 255]));
                    }
                }
                let code = ((seed >> 3) & 0xff) as u8;
                for b in 0..8u32 {
                    if code & (1 << b) != 0 {
                        for dy in 0..2 {
                            if y + dy < h {
                                img.put_pixel(4 + b, y + dy, Rgba([240, 240, 245, 255]));
                            }
                        }
                    }
                }
            }
        }
        img
    }

    fn slice(p: &RgbaImage, y0: u32, h: u32) -> RgbaImage {
        let mut out = RgbaImage::new(p.width(), h);
        for y in 0..h {
            for x in 0..p.width() {
                out.put_pixel(x, y, *p.get_pixel(x, y0 + y));
            }
        }
        out
    }

    #[test]
    fn collector_keeps_dense_scroll_complete_and_flushes_last_frame() {
        let p = page(400, 1200);
        let mut col = ScrollCollector::new(slice(&p, 0, 240), 4000);
        // Simulate 20 fps scrolling in small 20 px steps down to y=460.
        let mut y = 20u32;
        while y <= 460 {
            col.push(slice(&p, y, 240));
            y += 20;
        }
        let st = col.status();
        assert!(!st.lost);
        assert!(st.frames < 20, "keyframes are spaced instead of storing every frame");
        let res = col.finish();
        assert_eq!(res.gaps, 0);
        assert_eq!(res.image.height(), 700, "exact height including the final buffered frame");
    }

    #[test]
    fn collector_recovers_after_fast_jump_when_user_scrolls_back() {
        let p = page(400, 1600);
        let mut col = ScrollCollector::new(slice(&p, 0, 240), 4000);
        col.push(slice(&p, 100, 240));
        col.push(slice(&p, 900, 240));
        assert!(col.status().lost);
        col.push(slice(&p, 180, 240));
        assert!(!col.status().lost);
        let res = col.finish();
        assert_eq!(res.gaps, 0);
        assert_eq!(res.image.height(), 420);
    }
}
