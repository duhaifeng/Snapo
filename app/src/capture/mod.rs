pub mod media;
pub mod record;
pub mod screen;
pub mod scroll;
pub mod stitch;
pub mod video;

use image::RgbaImage;

/// A scrolling capture. The user picks a region, scrolls it by hand, and clicks
/// Done. Frames are collected on a background worker and stitched once at the end.
pub struct ScrollJob {
    /// Selection in pixels of the display it was taken on.
    pub region: [f32; 4],
    /// Selection in local points of that display (for ScreenCaptureKit `sourceRect`).
    pub local_pts: [f32; 4],
    /// Selection in global screen points, so the bar and frame can sit outside it.
    pub points: [f32; 4],
    pub display: u32,
    pub scale: u32,
    /// Initial crop held until the background worker starts (also used by tests).
    pub first: Option<RgbaImage>,
    pub session: Option<scroll::ScrollSession>,
    pub frames: u32,
    pub est_height: u32,
    pub lost: bool,
    pub stitching: bool,
    /// 0..=1 while the views are being stitched. 0 until Done.
    pub progress: f32,
    pub finish: bool,
    pub cancel: bool,
    /// Drop what was collected and capture the same area again.
    pub restart: bool,
}

/// What the worker thread reports once a take has been closed and joined.
pub struct SealOutcome {
    pub result: Result<(std::path::PathBuf, media::Info), String>,
    pub pieces: usize,
    /// Pieces whose recorder never wrote a file.
    pub lost: u32,
}

pub struct VideoJob {
    /// Selection in screen points, so the control bar can sit outside it.
    pub points: [f32; 4],
    pub flow: crate::video_edit::Recorder,
    pub child: Option<std::process::Child>,
    /// Pieces whose recorder is still being stopped on a worker thread, in order.
    pub closing: Vec<std::thread::JoinHandle<Option<std::path::PathBuf>>>,
    /// Pieces that never produced a file.
    pub lost: u32,
    pub dir: std::path::PathBuf,
    pub segments: Vec<std::path::PathBuf>,
    pub current: Option<std::path::PathBuf>,
    pub final_path: std::path::PathBuf,
    pub next_seg: u32,
    pub last_tick: f64,
    pub cursor: bool,
    pub width_text: String,
    pub height_text: String,
    /// 1 edits width, 2 edits height, 0 edits neither.
    pub armed: u8,
    /// The next digit replaces the field instead of appending.
    pub fresh: bool,
    pub confirm_discard: bool,
    /// Frames to wait so the countdown window is gone before the recorder starts.
    pub hold: u8,
    pub accrued: f64,
    pub run_at: Option<std::time::Instant>,
    pub shown: f64,
    pub reselect: bool,
    pub still: bool,
}
