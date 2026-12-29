//! Saves the frames of a recording as a GIF.

use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, RgbaImage};
use std::fs::File;
use std::path::Path;
use std::time::Duration;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gif_is_written() {
        let frame = RgbaImage::from_pixel(4, 4, image::Rgba([20, 40, 60, 255]));
        let path = std::env::temp_dir().join("snapo-clip-test.gif");
        write_gif(&[frame.clone(), frame], &path).unwrap();
        assert!(path.metadata().unwrap().len() > 16);
        let _ = std::fs::remove_file(&path);
    }
}
