//! Start and stop one screen-recording segment, then join them.
//!
//! Stopping a recorder and joining the pieces can take seconds, so none of it
//! runs on the UI thread. The UI only sends the stop, then polls for the result.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

use super::media::{self, Info};
use super::screen;
use super::{SealOutcome, VideoJob};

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

/// Stop the running piece without waiting for it. The recorder is closed on a
/// worker thread; `collect_closed` picks the finished file up later.
pub fn end_segment(job: &mut VideoJob) {
    let started = job.run_at.take();
    if let Some(t0) = started {
        job.accrued += t0.elapsed().as_secs_f64();
    }
    job.shown = job.accrued;
    let path = job.current.take();
    if let Some(mut child) = job.child.take() {
        let path = path.clone();
        let started = started.unwrap_or_else(std::time::Instant::now);
        // finish_movie (capture/screen.rs) keeps the recorder up at least 0.9 s; the file starts
        // about 0.2 s after the spawn.
        let ran = started.elapsed().as_secs_f64().max(0.9) - 0.2;
        job.closing.push(std::thread::spawn(move || {
            let exited = screen::finish_movie(&mut child, started);
            let path = path.filter(|p| exited && p.is_file())?;
            // The recorder writes a frame only when the picture changes, so a still tail is
            // missing from the file. Hold the last frame up to the real length (media::pad).
            let have = media::info(&path).map(|i| i.duration).unwrap_or(ran);
            if ran > have + 0.3 {
                let _ = media::pad(&path, ran);
            }
            Some(path)
        }));
    } else if let Some(path) = path {
        if path.is_file() {
            job.segments.push(path);
        }
    }
}

/// Move the pieces that have finished closing into `segments`, keeping order.
pub fn collect_closed(job: &mut VideoJob) {
    while job.closing.first().is_some_and(|h| h.is_finished()) {
        let handle = job.closing.remove(0);
        match handle.join() {
            Ok(Some(path)) => job.segments.push(path),
            _ => job.lost += 1,
        }
    }
}

/// True while an earlier piece is still being closed. The next piece must wait,
/// because two recorders on the same screen at once is what trips the system one.
pub fn still_closing(job: &VideoJob) -> bool {
    !job.closing.is_empty()
}

/// Wait for the recorders, join the pieces and report. Runs on a worker thread.
pub fn seal_in_background(job: VideoJob) -> Receiver<SealOutcome> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let VideoJob { closing, mut segments, final_path, mut lost, .. } = job;
        for handle in closing {
            match handle.join() {
                Ok(Some(path)) => segments.push(path),
                _ => lost += 1,
            }
        }
        let pieces = segments.len();
        let result = if segments.is_empty() {
            Err("The video file was not written. Check Screen Recording permission for Snapo, then try again.".to_string())
        } else {
            seal_movie(&segments, &final_path)
        };
        if let Ok((path, _)) = &result {
            for seg in &segments {
                if seg != path {
                    let _ = std::fs::remove_file(seg);
                }
            }
        }
        let _ = tx.send(SealOutcome { result, pieces, lost });
    });
    rx
}

/// Stop the recorders and delete everything the take wrote. Runs on a worker thread.
pub fn discard_in_background(job: VideoJob) {
    std::thread::spawn(move || {
        let VideoJob { closing, segments, dir, .. } = job;
        for handle in closing {
            let _ = handle.join();
        }
        for path in &segments {
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_dir_all(&dir);
    });
}

/// Join the segments into one movie. The recorder's own timing is the truth:
/// the file is never cut to the on-screen timer, which can only drop the end.
pub fn seal_movie(segments: &[PathBuf], out: &std::path::Path) -> Result<(PathBuf, Info), String> {
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    media::join(out, segments)?;
    let info = media::info(out)?;
    Ok((out.to_path_buf(), info))
}
