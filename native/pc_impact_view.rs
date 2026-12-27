//! Horizontal projection-center displacement from PC 004256e0.
//! This is a screen-space impact cue, independent of camera follow or yaw.

/// PC 004257d3–00425806. Normal producers write timers in 0..=16.
/// Units are target pixels: the source constant is not resolution-scaled.
/// A timer of18 is outside that producer domain and returns a non-finite
/// result; presentation callers must reject it before constructing a view.
pub fn horizontal_offset(timer: i32) -> f32 {
    ((timer & 1) << 5) as f32 / (18_i32.wrapping_sub(timer)) as f32
}
