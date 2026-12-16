//! Headless timing for a large picture. `snapwise --bench` prints the average
//! and the 95th percentile frame time.

use std::time::Instant;

use crate::harness;
use crate::state::App;

pub fn run() {
    let mut app = App::for_test();
    let image = image::RgbaImage::from_fn(5120, 2880, |x, y| {
        let v = if ((x / 8) + (y / 8)) % 2 == 0 { 220 } else { 30 };
        image::Rgba([v, v, v, 255])
    });
    app.image = std::sync::Arc::new(image);
    app.note_image();
    app.zoom = 0.25;
    let ctx = egui::Context::default();
    let mut clock = 0.0;
    let mut times = Vec::with_capacity(300);
    for frame in 0..300 {
        let t0 = Instant::now();
        app.pan.x = ((frame % 40) as f32 - 20.0) * 4.0;
        app.pan.y = ((frame % 25) as f32 - 12.0) * 3.0;
        if frame % 30 == 0 {
            app.zoom = if app.zoom < 0.4 { 0.55 } else { 0.22 };
        }
        if frame == 40 {
            app.tool = crate::model::Tool::Pen;
        }
        harness::frame_once(&ctx, &mut app, &mut clock);
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let avg = times.iter().sum::<f64>() / times.len() as f64;
    let p95 = times[(times.len() as f64 * 0.95) as usize];
    println!("bench frames={} avg_ms={avg:.2} p95_ms={p95:.2}", times.len());
}
