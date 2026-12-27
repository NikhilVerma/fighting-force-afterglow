//! Wall-clock application frame pacing. This does not measure GPU execution.
use bevy::prelude::*;
use std::time::Instant;

pub struct FrameMetricsPlugin;

impl Plugin for FrameMetricsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Last, record_frames);
    }
}

#[derive(Default)]
struct FrameWindow {
    samples_ms: Vec<f64>,
    started: Option<Instant>,
    previous: Option<Instant>,
    seconds: f64,
}

fn record_frames(mut window: Local<FrameWindow>) {
    // Replay mode overrides Bevy's Real clock; use the OS monotonic clock
    // so faster simulation cannot be mistaken for slow application frames.
    let now = Instant::now();
    let started = *window.started.get_or_insert(now);
    let previous = window.previous.replace(now);
    if now.duration_since(started).as_secs_f64() < 2.0 { return; }
    let Some(previous) = previous else { return };
    let seconds = now.duration_since(previous).as_secs_f64();
    if seconds <= 0.0 { return; }
    window.samples_ms.push(seconds * 1000.0);
    window.seconds += seconds;
    if window.seconds < 5.0 { return; }
    window.samples_ms.sort_unstable_by(f64::total_cmp);
    let samples = &window.samples_ms;
    let percentile = |p: f64| samples[((samples.len() - 1) as f64 * p).ceil() as usize];
    info!("application frame pacing: frames={} avg_fps={:.1} p50_ms={:.2} p95_ms={:.2} max_ms={:.2}; wall-clock intervals, not GPU timings",
        samples.len(), samples.len() as f64 / window.seconds,
        percentile(0.5), percentile(0.95), samples[samples.len()-1]);
    window.samples_ms.clear();
    window.seconds = 0.0;
}
