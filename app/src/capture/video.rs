#![allow(dead_code)]
//! Record a region to a GIF, and to MP4 when ffmpeg is installed.
//! Audio is not mixed in. The caller says so instead of pretending it was.

use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, RgbaImage};
use std::fs::File;
use std::path::Path;
use std::time::Duration;

use super::screen::ffmpeg_path;

pub fn write_gif(frames: &[RgbaImage], path: &Path) -> Result<(), String> {
    if frames.is_empty() {
        return Err("there are no frames to save".into());
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = File::create(path).map_err(|e| format!("could not create the GIF: {e}"))?;
    let mut enc = GifEncoder::new(file);
    enc.set_repeat(Repeat::Infinite)
        .map_err(|e| format!("could not set the GIF loop: {e}"))?;
    for frame in frames {
        let part = Frame::from_parts(
            frame.clone(),
            0,
            0,
            Delay::from_saturating_duration(Duration::from_millis(100)),
        );
        enc.encode_frame(part)
            .map_err(|e| format!("could not write a GIF frame: {e}"))?;
    }
    Ok(())
}

/// Returns the mp4 path when ffmpeg accepts the frames. Otherwise the error
/// explains that MP4 is unavailable and the GIF is the recording that exists.
pub fn write_mp4(frames: &[RgbaImage], path: &Path) -> Result<(), String> {
    let Some(ffmpeg) = ffmpeg_path() else {
        return Err("MP4 needs ffmpeg, which is not installed. The recording was saved as a GIF instead.".into());
    };
    if frames.is_empty() {
        return Err("there are no frames to save".into());
    }
    let dir = std::env::temp_dir().join(format!("snapwise-vid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (i, frame) in frames.iter().enumerate() {
        let file = dir.join(format!("f{i:04}.png"));
        frame
            .save(&file)
            .map_err(|e| format!("could not write a video frame: {e}"))?;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let pattern = dir.join("f%04d.png");
    let out = std::process::Command::new(ffmpeg)
        .args([
            "-y",
            "-framerate",
            "10",
            "-i",
            &pattern.to_string_lossy(),
            "-pix_fmt",
            "yuv420p",
            &path.to_string_lossy(),
        ])
        .output()
        .map_err(|e| format!("ffmpeg did not start: {e}"))?;
    let _ = std::fs::remove_dir_all(&dir);
    if out.status.success() && path.exists() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!(
            "ffmpeg could not write MP4 ({}). The GIF copy is the one that was kept.",
            err.lines().last().unwrap_or("unknown error")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gif_is_written_and_mp4_says_when_ffmpeg_is_missing() {
        let frame = RgbaImage::from_pixel(4, 4, image::Rgba([20, 40, 60, 255]));
        let small = downscale(&frame, 2);
        assert_eq!(small.width(), 2);
        let path = std::env::temp_dir().join("snapwise-clip-test.gif");
        write_gif(&[frame.clone(), frame], &path).unwrap();
        assert!(path.metadata().unwrap().len() > 16);
        let _ = std::fs::remove_file(&path);
        let mp4 = std::env::temp_dir().join("snapwise-clip-test.mp4");
        let result = write_mp4(&[small], &mp4);
        if ffmpeg_path().is_none() {
            assert!(result.is_err());
        }
        let _ = std::fs::remove_file(&mp4);
    }
}

pub fn downscale(image: &RgbaImage, max_w: u32) -> RgbaImage {
    if image.width() <= max_w || max_w == 0 {
        return image.clone();
    }
    let h = ((image.height() as f32) * (max_w as f32 / image.width() as f32)).round() as u32;
    image::imageops::resize(image, max_w, h.max(1), image::imageops::FilterType::Triangle)
}
