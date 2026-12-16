//! Start and stop one screen-recording segment, then join them.

use std::path::PathBuf;

use super::media::{self, Info};
use super::screen;
use super::VideoJob;

pub fn begin_segment(job: &mut VideoJob) -> Result<(), String> {
    let path = job.dir.join(format!("seg-{:02}.mov", job.next_seg));
    job.next_seg += 1;
    let rect = crate::video_edit::rect_for_recorder(job.points);
    job.points = rect;
    let child = screen::start_movie(rect[0], rect[1], rect[2], rect[3], &path, job.cursor)?;
    job.current = Some(path);
    job.child = Some(child);
    job.run_at = Some(std::time::Instant::now());
    Ok(())
}

pub fn end_segment(job: &mut VideoJob) {
    if let Some(mut child) = job.child.take() {
        screen::finish_movie(&mut child);
    }
    if let Some(t0) = job.run_at.take() {
        job.accrued += t0.elapsed().as_secs_f64();
    }
    if let Some(path) = job.current.take() {
        if path.is_file() {
            job.segments.push(path);
        }
    }
    job.shown = job.accrued;
}

/// Join the segments and, when the file runs long, trim it to the timer.
pub fn seal_movie(segments: &[PathBuf], out: &std::path::Path, recorded: f64) -> Result<(PathBuf, Info), String> {
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    media::join(out, segments)?;
    let mut info = media::info(out)?;
    let mut path = out.to_path_buf();
    if recorded > 0.4 && info.duration > recorded + 0.45 {
        let trimmed = out.with_file_name("take-trim.mp4");
        let spec = format!("0.000-{recorded:.3}");
        if media::export(out, &trimmed, 1.0, &spec, "high").is_ok() {
            if let Ok(next) = media::info(&trimmed) {
                info = next;
                path = trimmed;
            }
        }
    }
    Ok((path, info))
}
