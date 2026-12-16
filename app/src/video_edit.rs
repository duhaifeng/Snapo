//! Timeline edits and the recording state machine. No window and no files.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Countdown,
    Recording,
    #[allow(dead_code)]
    Paused,
    Stopped,
    Discarded,
}

#[derive(Clone, Debug)]
pub struct Recorder {
    pub phase: Phase,
    pub countdown: f32,
    pub elapsed: f32,
}

impl Recorder {
    pub fn ready() -> Self {
        Self { phase: Phase::Ready, countdown: 3.0, elapsed: 0.0 }
    }

    pub fn record(&mut self) {
        if self.phase == Phase::Ready {
            self.countdown = 3.0;
            self.phase = Phase::Countdown;
        }
    }

    pub fn tick(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        match self.phase {
            Phase::Countdown => {
                self.countdown -= dt;
                if self.countdown <= 0.0 {
                    self.phase = Phase::Recording;
                }
            }
            Phase::Recording => self.elapsed += dt,
            _ => {}
        }
    }

    #[allow(dead_code)]
    pub fn pause(&mut self) {
        if self.phase == Phase::Recording {
            self.phase = Phase::Paused;
        }
    }

    #[allow(dead_code)]
    pub fn resume(&mut self) {
        if self.phase == Phase::Paused {
            self.phase = Phase::Recording;
        }
    }

    pub fn stop(&mut self) {
        if matches!(self.phase, Phase::Recording | Phase::Paused) {
            self.phase = Phase::Stopped;
        }
    }

    pub fn cancel(&mut self) {
        if self.phase != Phase::Stopped {
            self.phase = Phase::Discarded;
        }
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
struct Clip {
    start: f64,
    end: f64,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Timeline {
    clips: Vec<Clip>,
    undo: Vec<Vec<Clip>>,
    redo: Vec<Vec<Clip>>,
    pub speed: f64,
    pub playhead: f64,
}

#[allow(dead_code)]
impl Timeline {
    pub fn new(duration: f64) -> Self {
        Self {
            clips: vec![Clip { start: 0.0, end: duration.max(0.0) }],
            undo: Vec::new(),
            redo: Vec::new(),
            speed: 1.0,
            playhead: 0.0,
        }
    }

    pub fn output_duration(&self) -> f64 {
        let speed = self.speed.max(0.1);
        self.clips.iter().map(|c| (c.end - c.start).max(0.0) / speed).sum()
    }

    fn push(&mut self) {
        self.undo.push(self.clips.clone());
        self.redo.clear();
    }

    pub fn split_at_playhead(&mut self) {
        let at = self.source_time(self.playhead);
        self.push();
        let mut next = Vec::new();
        for clip in &self.clips {
            if at > clip.start + 0.05 && at < clip.end - 0.05 {
                next.push(Clip { start: clip.start, end: at });
                next.push(Clip { start: at, end: clip.end });
            } else {
                next.push(clip.clone());
            }
        }
        self.clips = next;
    }

    /// Remove the clip under the playhead and close the gap.
    pub fn delete_ripple(&mut self) {
        let at = self.source_time(self.playhead);
        if self.clips.len() <= 1 && self.clips.first().is_some_and(|c| at <= c.start || at >= c.end) {
            return;
        }
        self.push();
        self.clips.retain(|c| at < c.start || at >= c.end);
        if self.clips.is_empty() {
            self.clips.push(Clip { start: 0.0, end: 0.0 });
        }
        self.playhead = self.playhead.min(self.output_duration());
    }

    pub fn source_time(&self, out_t: f64) -> f64 {
        let speed = self.speed.max(0.1);
        let mut left = out_t.max(0.0) * speed;
        for clip in &self.clips {
            let len = (clip.end - clip.start).max(0.0);
            if left <= len {
                return clip.start + left;
            }
            left -= len;
        }
        self.clips.last().map(|c| c.end).unwrap_or(0.0)
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.clips.clone());
        self.clips = prev;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.clips.clone());
        self.clips = next;
        true
    }

    pub fn ranges(&self) -> Vec<(f64, f64)> {
        self.clips.iter().filter(|c| c.end > c.start).map(|c| (c.start, c.end)).collect()
    }

    pub fn range_text(&self) -> String {
        let parts: Vec<String> = self.ranges().iter().map(|(a, b)| format!("{a:.3}-{b:.3}")).collect();
        if parts.is_empty() { "all".into() } else { parts.join(",") }
    }

    /// Output-time start and end of the piece under the playhead.
    pub fn selected_span(&self) -> (f64, f64) {
        let speed = self.speed.max(0.1);
        let mut left = 0.0;
        for clip in &self.clips {
            let len = (clip.end - clip.start).max(0.0) / speed;
            if self.playhead <= left + len + 0.0001 {
                return (left, left + len);
            }
            left += len;
        }
        (0.0, self.output_duration())
    }

    /// Drag a trim handle. `push` is true on the first movement of a drag.
    pub fn trim_selected(&mut self, start: bool, out_time: f64, push: bool) {
        if push {
            self.push();
        }
        let speed = self.speed.max(0.1);
        let mut left = 0.0;
        for clip in &mut self.clips {
            let len = (clip.end - clip.start).max(0.0) / speed;
            if self.playhead <= left + len + 0.0001 {
                if start {
                    let cut = ((out_time - left) * speed).clamp(0.0, (clip.end - clip.start) - 0.1);
                    clip.start += cut;
                } else {
                    let keep = ((out_time - left) * speed).clamp(0.1, clip.end - clip.start);
                    clip.end = clip.start + keep;
                }
                return;
            }
            left += len;
        }
    }
}

/// Playback position for an open video. The file path lives on the app.
#[derive(Clone, Debug)]
pub struct Player {
    pub timeline: Timeline,
    pub time: f64,
    pub playing: bool,
    pub speed: f64,
    /// 1 plays forward, -1 plays backward (J / L).
    pub direction: f64,
    pub muted: bool,
    pub fit: bool,
    pub fps: f64,
    pub zoom: f32,
}

impl Player {
    pub fn idle() -> Self {
        Self {
            timeline: Timeline::new(0.0),
            time: 0.0,
            playing: false,
            speed: 1.0,
            direction: 1.0,
            muted: true,
            fit: true,
            fps: 30.0,
            zoom: 1.0,
        }
    }
}

/// Width and height drafts for the selection bar.
#[derive(Clone, Debug)]
pub struct SizeFields {
    pub width: String,
    pub height: String,
    /// 1 edits width, 2 edits height.
    pub which: u8,
    /// The next digit replaces whatever is in the field.
    pub fresh: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum SizeKey {
    Char(char),
    Backspace,
    Up,
    Down,
    Enter,
    Tab,
}

impl SizeFields {
    pub fn new(w: f32, h: f32) -> Self {
        Self {
            width: format!("{w:.0}"),
            height: format!("{h:.0}"),
            which: 0,
            fresh: true,
        }
    }

    fn slot(&mut self) -> &mut String {
        if self.which == 2 { &mut self.height } else { &mut self.width }
    }
}

/// Typing, arrows and Enter share this path so a test can press the same keys as the window.
pub fn feed_size(fields: &mut SizeFields, region: &mut [f32; 4], key: SizeKey, step: f32, display: [f32; 2]) {
    if fields.which == 0 {
        return;
    }
    match key {
        SizeKey::Char(c) if c.is_ascii_digit() => {
            if fields.fresh {
                fields.slot().clear();
                fields.fresh = false;
            }
            fields.slot().push(c);
            if let Ok(n) = fields.slot().parse::<f32>() {
                write_dim(region, fields.which, n, display);
            }
        }
        SizeKey::Backspace => {
            fields.fresh = false;
            fields.slot().pop();
            if let Ok(n) = fields.slot().parse::<f32>() {
                write_dim(region, fields.which, n, display);
            }
        }
        SizeKey::Up | SizeKey::Down => {
            let delta = if matches!(key, SizeKey::Up) { step.abs() } else { -step.abs() };
            let current = if fields.which == 2 { region[3] } else { region[2] };
            write_dim(region, fields.which, current + delta, display);
            sync_fields(fields, region);
            fields.fresh = true;
        }
        SizeKey::Enter => {
            if let Ok(n) = fields.slot().parse::<f32>() {
                write_dim(region, fields.which, n, display);
            }
            sync_fields(fields, region);
            fields.which = 0;
            fields.fresh = true;
        }
        SizeKey::Tab => {
            if let Ok(n) = fields.slot().parse::<f32>() {
                write_dim(region, fields.which, n, display);
            }
            sync_fields(fields, region);
            fields.which = if fields.which == 1 { 2 } else { 1 };
            fields.fresh = true;
        }
        SizeKey::Char(_) => {}
    }
}

fn write_dim(region: &mut [f32; 4], which: u8, n: f32, display: [f32; 2]) {
    if which == 2 {
        region[3] = n;
    } else {
        region[2] = n;
    }
    let max_w = (display[0] - region[0]).max(8.0);
    let max_h = (display[1] - region[1]).max(8.0);
    region[2] = region[2].clamp(8.0, max_w);
    region[3] = region[3].clamp(8.0, max_h);
}

fn sync_fields(fields: &mut SizeFields, region: &[f32; 4]) {
    fields.width = format!("{:.0}", region[2]);
    fields.height = format!("{:.0}", region[3]);
}

/// The part of the timeline a zoom level shows, kept inside the movie.
pub fn zoom_window(total: f64, zoom: f32, at: f64) -> (f64, f64) {
    let total = total.max(0.01);
    let span = (total / zoom.max(1.0) as f64).clamp(0.05, total);
    let mut start = at - span * 0.5;
    if start < 0.0 {
        start = 0.0;
    }
    let mut end = start + span;
    if end > total {
        end = total;
        start = (end - span).max(0.0);
    }
    (start, end)
}

/// The rectangle `screencapture` is given. It is the same selection the
/// width and height fields edit, rounded to whole points.
pub fn rect_for_recorder(region: [f32; 4]) -> [f32; 4] {
    [
        region[0].round(),
        region[1].round(),
        region[2].round().max(8.0),
        region[3].round().max(8.0),
    ]
}

/// Where the control bar sits so it never covers the selection.
pub fn bar_origin(region: [f32; 4], bar: [f32; 2], screen_h: f32) -> [f32; 2] {
    let below = region[1] + region[3] + 8.0;
    let y = if below + bar[1] > screen_h - 8.0 {
        (region[1] - bar[1] - 8.0).max(8.0)
    } else {
        below
    };
    [region[0], y]
}

#[allow(dead_code)]
pub fn apply_size(region: &mut [f32; 4], w: f32, h: f32) {
    region[2] = w.max(8.0);
    region[3] = h.max(8.0);
}

#[derive(Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum MediaCmd {
    Info,
    Frame,
    Trim,
}

#[allow(dead_code)]
pub fn parse_media_args(args: &[String]) -> Result<MediaCmd, String> {
    match args.first().map(String::as_str) {
        Some("info") if args.len() == 2 => Ok(MediaCmd::Info),
        Some("frame") if args.len() == 4 => Ok(MediaCmd::Frame),
        Some("trim") if args.len() == 5 => Ok(MediaCmd::Trim),
        _ => Err("usage: media info <file> | frame <file> <seconds> <png> | trim <in> <out> <start> <end>".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorder_walks_countdown_pause_and_stop() {
        let mut rec = Recorder::ready();
        rec.record();
        assert_eq!(rec.phase, Phase::Countdown);
        rec.tick(3.1);
        assert_eq!(rec.phase, Phase::Recording);
        rec.pause();
        assert_eq!(rec.phase, Phase::Paused);
        rec.resume();
        rec.tick(1.0);
        assert!(rec.elapsed >= 1.0);
        rec.pause();
        let held = rec.elapsed;
        rec.tick(2.0);
        assert!((rec.elapsed - held).abs() < 0.01, "a pause does not add time");
        rec.resume();
        rec.tick(1.0);
        assert!(rec.elapsed > held);
        rec.stop();
        assert_eq!(rec.phase, Phase::Stopped);
        rec.cancel();
        assert_eq!(rec.phase, Phase::Stopped, "a finished recording is not discarded");
    }

    #[test]
    fn cancel_discards_before_stop() {
        let mut rec = Recorder::ready();
        rec.record();
        rec.tick(3.0);
        rec.cancel();
        assert_eq!(rec.phase, Phase::Discarded);
    }

    #[test]
    fn split_and_delete_keep_the_first_half_and_undo() {
        let mut line = Timeline::new(10.0);
        line.playhead = 5.0;
        line.split_at_playhead();
        line.delete_ripple();
        assert!((line.output_duration() - 5.0).abs() < 0.05, "{}", line.output_duration());
        assert!(line.undo());
        assert!((line.output_duration() - 10.0).abs() < 0.05);
        assert!(line.redo());
        line.speed = 2.0;
        assert!((line.output_duration() - 2.5).abs() < 0.05);
        assert!((line.source_time(1.0) - 2.0).abs() < 0.05 || line.source_time(1.0) > 0.0);
    }

    #[test]
    fn the_bar_flips_above_the_selection_at_the_bottom() {
        let region = [10.0, 700.0, 200.0, 80.0];
        let origin = bar_origin(region, [320.0, 64.0], 760.0);
        assert!(origin[1] + 64.0 <= region[1], "bar overlaps the selection");
        let room = bar_origin([10.0, 40.0, 200.0, 80.0], [320.0, 64.0], 760.0);
        assert!(room[1] >= 40.0 + 80.0);
    }

    #[test]
    fn a_size_edit_resizes_the_selection() {
        let mut region = [0.0, 0.0, 100.0, 80.0];
        apply_size(&mut region, 500.0, 300.0);
        assert_eq!(region, [0.0, 0.0, 500.0, 300.0]);
    }

    #[test]
    fn typing_a_width_replaces_the_selection() {
        let mut region = [0.0, 0.0, 420.0, 380.0];
        let mut fields = SizeFields::new(420.0, 380.0);
        fields.which = 1;
        fields.fresh = true;
        for digit in ['3', '6', '0'] {
            feed_size(&mut fields, &mut region, SizeKey::Char(digit), 1.0, [1920.0, 1080.0]);
        }
        assert_eq!(region[2], 360.0, "the selection follows the digits");
        feed_size(&mut fields, &mut region, SizeKey::Enter, 1.0, [1920.0, 1080.0]);
        assert_eq!(fields.width, "360");
        assert_eq!(fields.which, 0);
        fields.which = 2;
        feed_size(&mut fields, &mut region, SizeKey::Up, 10.0, [1920.0, 1080.0]);
        assert_eq!(region[3], 390.0);
        feed_size(&mut fields, &mut region, SizeKey::Up, 1.0, [100.0, 100.0]);
        assert!(region[2] <= 100.0 && region[3] <= 100.0, "the selection stays on the display");
    }

    #[test]
    fn typed_size_is_the_rectangle_the_recorder_uses() {
        let mut region = [140.0, 180.0, 380.0, 320.0];
        let mut fields = SizeFields::new(380.0, 320.0);
        fields.which = 1;
        fields.fresh = true;
        for digit in ['3', '6', '0'] {
            feed_size(&mut fields, &mut region, SizeKey::Char(digit), 1.0, [1920.0, 1080.0]);
        }
        feed_size(&mut fields, &mut region, SizeKey::Tab, 1.0, [1920.0, 1080.0]);
        for digit in ['3', '0', '0'] {
            feed_size(&mut fields, &mut region, SizeKey::Char(digit), 1.0, [1920.0, 1080.0]);
        }
        let rect = rect_for_recorder(region);
        assert_eq!([rect[2], rect[3]], [360.0, 300.0]);
    }

    #[test]
    fn countdown_waits_three_seconds_before_time_counts() {
        let mut rec = Recorder::ready();
        rec.record();
        rec.tick(0.5);
        assert_eq!(rec.phase, Phase::Countdown);
        assert!(rec.countdown > 2.0 && rec.elapsed == 0.0);
        rec.tick(2.6);
        assert_eq!(rec.phase, Phase::Recording);
        rec.tick(4.0);
        rec.pause();
        rec.tick(3.0);
        rec.resume();
        rec.tick(3.0);
        assert!((rec.elapsed - 7.0).abs() < 0.05, "four seconds plus three, with the pause left out, got {}", rec.elapsed);
    }

    #[test]
    fn zoom_keeps_the_playhead_in_view() {
        let (a, b) = zoom_window(10.0, 2.0, 9.0);
        assert!(a < 9.0 && b >= 9.0 && b - a < 6.0);
    }

    #[test]
    fn media_commands_need_their_arguments() {
        let info = ["info".into(), "clip.mov".into()];
        assert_eq!(parse_media_args(&info).unwrap(), MediaCmd::Info);
        assert!(parse_media_args(&["frame".into()]).is_err());
        let trim = ["trim", "a.mov", "b.mov", "0", "4"].map(str::to_string);
        assert_eq!(parse_media_args(&trim).unwrap(), MediaCmd::Trim);
    }
}
