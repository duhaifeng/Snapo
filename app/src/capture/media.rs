//! Talks to the Swift media helper. No window code.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug)]
pub struct Info {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub fps: f64,
    pub container: String,
    pub audio: String,
}

fn bin() -> Option<PathBuf> {
    option_env!("SNAPO_MEDIA").map(PathBuf::from).filter(|p| p.is_file())
}

fn run(args: &[String]) -> Result<String, String> {
    if let Some(bin) = bin() {
        return run_helper(&bin, args);
    }
    if which("ffmpeg").is_some() && which("ffprobe").is_some() {
        return ffmpeg_media(args);
    }
    Err("Video needs ffmpeg, which is not installed.".into())
}

fn run_helper(bin: &Path, args: &[String]) -> Result<String, String> {
    let out = Command::new(bin)
        .args(args)
        .output()
        .map_err(|e| format!("the media helper did not start: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn which(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(format!("/usr/bin/{name}"));
    if path.is_file() {
        return Some(path);
    }
    Command::new(name)
        .arg("-version")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|_| PathBuf::from(name))
}

fn ffmpeg_media(args: &[String]) -> Result<String, String> {
    let cmd = args.first().map(String::as_str).unwrap_or("");
    match cmd {
        "info" if args.len() >= 2 => ffmpeg_info(Path::new(&args[1])),
        "frame" if args.len() >= 4 => {
            let max_w = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
            ffmpeg_frame(Path::new(&args[1]), args[2].parse().unwrap_or(0.0), Path::new(&args[3]), max_w)?;
            Ok(String::new())
        }
        "thumbs" if args.len() >= 4 => ffmpeg_thumbs(Path::new(&args[1]), Path::new(&args[2]), args[3].parse().unwrap_or(1)),
        "samples" if args.len() >= 5 => {
            let max_w = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(480);
            ffmpeg_samples(Path::new(&args[1]), Path::new(&args[2]), args[3].parse().unwrap_or(8.0), &args[4], max_w)
        }
        "join" if args.len() >= 3 => {
            let parts: Vec<PathBuf> = args.iter().skip(2).map(PathBuf::from).collect();
            ffmpeg_join(Path::new(&args[1]), &parts)?;
            Ok("done".into())
        }
        "pad" if args.len() >= 4 => {
            let have = ffmpeg_info(Path::new(&args[1]))?
                .lines()
                .find_map(|line| line.strip_prefix("duration ").and_then(|s| s.parse::<f64>().ok()))
                .unwrap_or(0.0);
            let more = args[3].parse::<f64>().unwrap_or(0.0) - have;
            let result = Command::new(which("ffmpeg").ok_or_else(|| "ffmpeg is not installed".to_string())?)
                .args(["-y", "-i", &args[1], "-vf", &format!("tpad=stop_mode=clone:stop_duration={:.3}", more.max(0.0))])
                .args(["-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", &args[2]])
                .output()
                .map_err(|err| format!("ffmpeg did not start: {err}"))?;
            if result.status.success() { Ok("done".into()) } else { Err("could not pad the movie".into()) }
        }
        "export" if args.len() >= 5 => {
            let quality = args.get(5).map(String::as_str).unwrap_or("high");
            ffmpeg_export(Path::new(&args[1]), Path::new(&args[2]), args[3].parse().unwrap_or(1.0), &args[4], quality)?;
            Ok("done".into())
        }
        _ => Err("that media command is not available without the macOS helper".into()),
    }
}

fn ffprobe_json(path: &Path) -> Result<serde_json::Value, String> {
    let bin = which("ffprobe").ok_or_else(|| "ffprobe is not installed".to_string())?;
    let out = Command::new(bin)
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(path)
        .output()
        .map_err(|err| format!("ffprobe did not start: {err}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(if err.trim().is_empty() { "ffprobe could not read that file".into() } else { err.trim().to_string() });
    }
    serde_json::from_slice(&out.stdout).map_err(|err| format!("ffprobe returned nothing usable: {err}"))
}

fn ffmpeg_info(path: &Path) -> Result<String, String> {
    let value = ffprobe_json(path)?;
    let streams = value.get("streams").and_then(|v| v.as_array());
    let video = streams.and_then(|list| list.iter().find(|s| s.get("codec_type").and_then(|t| t.as_str()) == Some("video")));
    let audio = streams.and_then(|list| list.iter().find(|s| s.get("codec_type").and_then(|t| t.as_str()) == Some("audio")));
    let width = video.and_then(|s| s.get("width")).and_then(|v| v.as_u64()).unwrap_or(0);
    let height = video.and_then(|s| s.get("height")).and_then(|v| v.as_u64()).unwrap_or(0);
    let codec = video.and_then(|s| s.get("codec_name")).and_then(|v| v.as_str()).unwrap_or("none");
    let fps = video.and_then(|s| s.get("avg_frame_rate")).and_then(|v| v.as_str()).map(parse_rate).unwrap_or(0.0);
    let duration = value
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    let audio = audio.and_then(|s| s.get("codec_name")).and_then(|v| v.as_str()).unwrap_or("none");
    let container = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    Ok(format!(
        "duration {duration}\nwidth {width}\nheight {height}\ncodec {codec}\nfps {fps}\ncontainer {container}\naudio {audio}\n"
    ))
}

fn parse_rate(text: &str) -> f64 {
    let mut parts = text.split('/');
    let num: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let den: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    if den == 0.0 { 0.0 } else { num / den }
}

fn ffmpeg_frame(path: &Path, seconds: f64, png: &Path, max_w: u32) -> Result<(), String> {
    let bin = which("ffmpeg").ok_or_else(|| "ffmpeg is not installed".to_string())?;
    if let Some(parent) = png.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut cmd = Command::new(bin);
    cmd.args(["-y", "-ss", &format!("{seconds:.3}"), "-i"]).arg(path).args(["-frames:v", "1"]);
    if max_w > 0 {
        cmd.args(["-vf", &format!("scale={max_w}:-2")]);
    }
    let out = cmd.arg(png).output().map_err(|err| format!("ffmpeg did not start: {err}"))?;
    if out.status.success() && png.is_file() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(if err.trim().is_empty() { "could not read a frame".into() } else { err.lines().last().unwrap_or("could not read a frame").to_string() })
    }
}

fn ffmpeg_thumbs(path: &Path, dir: &Path, count: u32) -> Result<String, String> {
    let count = count.max(1);
    let _ = std::fs::create_dir_all(dir);
    let duration = ffmpeg_info(path)?
        .lines()
        .find_map(|line| line.strip_prefix("duration ").and_then(|s| s.parse::<f64>().ok()))
        .unwrap_or(0.1)
        .max(0.1);
    for i in 0..count {
        let t = duration * (i as f64 + 0.5) / count as f64;
        ffmpeg_frame(path, t, &dir.join(format!("{i:03}.png")), 160)?;
    }
    Ok(format!("done {count}"))
}

fn parse_ranges(text: &str) -> Vec<(f64, f64)> {
    if text == "all" || text.is_empty() {
        return Vec::new();
    }
    text.split(',')
        .filter_map(|part| {
            let mut bits = part.split('-');
            let start = bits.next()?.parse().ok()?;
            let end = bits.next()?.parse().ok()?;
            if end > start { Some((start, end)) } else { None }
        })
        .collect()
}

fn ffmpeg_samples(path: &Path, dir: &Path, fps: f64, ranges: &str, max_w: u32) -> Result<String, String> {
    let _ = std::fs::create_dir_all(dir);
    let duration = ffmpeg_info(path)?
        .lines()
        .find_map(|line| line.strip_prefix("duration ").and_then(|s| s.parse::<f64>().ok()))
        .unwrap_or(0.0);
    let pieces = {
        let parsed = parse_ranges(ranges);
        if parsed.is_empty() { vec![(0.0, duration)] } else { parsed }
    };
    let step = if fps > 0.0 { 1.0 / fps } else { 0.125 };
    let mut written = 0u32;
    for (start, end) in pieces {
        let mut t = start;
        while t < end - 0.01 && written < 80 {
            ffmpeg_frame(path, t, &dir.join(format!("{written:03}.png")), max_w)?;
            written += 1;
            t += step;
        }
    }
    Ok(format!("done {written}"))
}

fn ffmpeg_join(out: &Path, parts: &[PathBuf]) -> Result<(), String> {
    if parts.is_empty() {
        return Err("there are no recorded segments".into());
    }
    let bin = which("ffmpeg").ok_or_else(|| "ffmpeg is not installed".to_string())?;
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let list = out.with_extension("concat.txt");
    let mut text = String::new();
    for part in parts {
        text.push_str("file '");
        text.push_str(&part.display().to_string().replace('\'', "'\\''"));
        text.push_str("'\n");
    }
    std::fs::write(&list, text).map_err(|err| format!("could not list the segments: {err}"))?;
    let copied = Command::new(&bin)
        .args(["-y", "-f", "concat", "-safe", "0", "-i"])
        .arg(&list)
        .args(["-c", "copy"])
        .arg(out)
        .output();
    let _ = std::fs::remove_file(&list);
    match copied {
        Ok(result) if result.status.success() && out.is_file() => Ok(()),
        Ok(_) | Err(_) => {
            let mut cmd = Command::new(bin);
            cmd.arg("-y");
            for part in parts {
                cmd.arg("-i").arg(part);
            }
            let n = parts.len();
            let mut filter = String::new();
            for i in 0..n {
                filter.push_str(&format!("[{i}:v]"));
            }
            filter.push_str(&format!("concat=n={n}:v=1:a=0[v]"));
            let result = cmd.args(["-filter_complex", &filter, "-map", "[v]", "-c:v", "libx264", "-pix_fmt", "yuv420p"]).arg(out).output()
                .map_err(|err| format!("ffmpeg did not start: {err}"))?;
            if result.status.success() && out.is_file() {
                Ok(())
            } else {
                let err = String::from_utf8_lossy(&result.stderr);
                Err(err.lines().last().unwrap_or("could not join the movie").to_string())
            }
        }
    }
}

fn ffmpeg_export(input: &Path, out: &Path, speed: f64, ranges: &str, quality: &str) -> Result<(), String> {
    let bin = which("ffmpeg").ok_or_else(|| "ffmpeg is not installed".to_string())?;
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let speed = if speed > 0.05 { speed } else { 1.0 };
    let crf = match quality {
        "low" => "30",
        "medium" => "23",
        _ => "18",
    };
    let duration = ffmpeg_info(input)?
        .lines()
        .find_map(|line| line.strip_prefix("duration ").and_then(|s| s.parse::<f64>().ok()))
        .unwrap_or(0.0);
    let pieces = {
        let parsed = parse_ranges(ranges);
        if parsed.is_empty() { vec![(0.0, duration.max(0.01))] } else { parsed }
    };
    let mut filter = String::new();
    for (i, (start, end)) in pieces.iter().enumerate() {
        filter.push_str(&format!("[0:v]trim=start={start:.3}:end={end:.3},setpts=(PTS-STARTPTS)/{speed:.3}[v{i}];"));
    }
    for i in 0..pieces.len() {
        filter.push_str(&format!("[v{i}]"));
    }
    filter.push_str(&format!("concat=n={}:v=1:a=0[v]", pieces.len()));
    let result = Command::new(bin)
        .args(["-y", "-i"])
        .arg(input)
        .args(["-filter_complex", &filter, "-map", "[v]", "-an", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", crf])
        .arg(out)
        .output()
        .map_err(|err| format!("ffmpeg did not start: {err}"))?;
    if result.status.success() && out.is_file() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&result.stderr);
        Err(err.lines().last().unwrap_or("export failed").to_string())
    }
}

pub fn info(path: &Path) -> Result<Info, String> {
    let text = run(&["info".into(), path.display().to_string()])?;
    let mut info = Info {
        duration: 0.0,
        width: 0,
        height: 0,
        codec: String::new(),
        fps: 0.0,
        container: String::new(),
        audio: String::new(),
    };
    for line in text.lines() {
        let mut parts = line.splitn(2, ' ');
        let key = parts.next().unwrap_or("");
        let val = parts.next().unwrap_or("");
        match key {
            "duration" => info.duration = val.parse().unwrap_or(0.0),
            "width" => info.width = val.parse().unwrap_or(0),
            "height" => info.height = val.parse().unwrap_or(0),
            "codec" => info.codec = val.to_string(),
            "fps" => info.fps = val.parse().unwrap_or(0.0),
            "container" => info.container = val.to_string(),
            "audio" => info.audio = val.to_string(),
            _ => {}
        }
    }
    if info.width == 0 {
        return Err("the media helper could not read that file".into());
    }
    Ok(info)
}

pub fn frame(path: &Path, seconds: f64, png: &Path) -> Result<(), String> {
    run(&["frame".into(), path.display().to_string(), format!("{seconds:.3}"), png.display().to_string()])?;
    if png.is_file() { Ok(()) } else { Err("the frame was not written".into()) }
}

pub fn thumbs(path: &Path, dir: &Path, count: u32) -> Result<(), String> {
    run(&["thumbs".into(), path.display().to_string(), dir.display().to_string(), count.to_string()])?;
    Ok(())
}

pub fn samples(path: &Path, dir: &Path, fps: f64, ranges: &str, max_w: u32) -> Result<u32, String> {
    let text = run(&[
        "samples".into(),
        path.display().to_string(),
        dir.display().to_string(),
        format!("{fps:.2}"),
        ranges.into(),
        max_w.to_string(),
    ])?;
    let n = text.lines().find_map(|l| l.strip_prefix("done ").and_then(|n| n.parse().ok())).unwrap_or(0);
    Ok(n)
}

pub fn join(out: &Path, parts: &[PathBuf]) -> Result<(), String> {
    if parts.is_empty() {
        return Err("there are no recorded segments".into());
    }
    let mut args = vec!["join".into(), out.display().to_string()];
    args.extend(parts.iter().map(|p| p.display().to_string()));
    run(&args)?;
    if out.is_file() { Ok(()) } else { Err("the joined movie was not written".into()) }
}

/// Make a recorded piece `seconds` long by holding its last frame. `screencapture` only
/// writes a frame when the picture changes, so a still tail would otherwise be missing.
/// Rewrites `path` in place; runs the `pad` command of this module's helper (app/media.swift).
pub fn pad(path: &Path, seconds: f64) -> Result<(), String> {
    let tmp = path.with_extension("pad.mov");
    run(&["pad".into(), path.display().to_string(), tmp.display().to_string(), format!("{seconds:.3}")])?;
    if tmp.is_file() {
        std::fs::rename(&tmp, path).map_err(|err| format!("could not replace the piece: {err}"))
    } else {
        Err("the padded movie was not written".into())
    }
}

pub fn export(input: &Path, out: &Path, speed: f64, ranges: &str, quality: &str) -> Result<(), String> {
    run(&[
        "export".into(),
        input.display().to_string(),
        out.display().to_string(),
        format!("{speed:.2}"),
        ranges.into(),
        quality.into(),
    ])?;
    if out.is_file() { Ok(()) } else { Err("the export was not written".into()) }
}

/// Spawn a helper that can grab frames and play audio without starting again.
#[allow(dead_code)]
pub fn serve(path: &Path) -> Result<std::process::Child, String> {
    let Some(bin) = bin() else {
        return Err("Video needs the media helper, which is built on macOS.".into());
    };
    Command::new(bin)
        .args(["serve", &path.display().to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start playback: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_can_describe_join_and_read_a_frame() {
        if which("ffmpeg").is_none() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("snapo-media-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("clip.mov");
        let made = Command::new(which("ffmpeg").unwrap())
            .args(["-y", "-f", "lavfi", "-i", "color=c=orange:s=320x180:d=1", "-c:v", "libx264", "-pix_fmt", "yuv420p"])
            .arg(&clip)
            .output()
            .unwrap();
        assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        let clip_info = info(&clip).unwrap();
        assert!(clip_info.duration > 0.5, "{}", clip_info.duration);
        assert_eq!((clip_info.width, clip_info.height), (320, 180));
        let png = dir.join("frame.png");
        frame(&clip, 0.2, &png).unwrap();
        assert!(png.metadata().unwrap().len() > 32);
        let joined = dir.join("take.mp4");
        join(&joined, &[clip.clone(), clip]).unwrap();
        let joined_info = info(&joined).unwrap();
        assert!(joined_info.duration > clip_info.duration + 0.4, "{}", joined_info.duration);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
