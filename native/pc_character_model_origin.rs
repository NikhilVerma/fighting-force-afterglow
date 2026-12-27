//! Actor model-origin Y initialized by PC00443680, read by00427bc0/00443a20.
//! This is a source asset coordinate, not a tunable body/capsule height.
pub fn origin_y_fixed(actor_type: u16) -> i32 {
    let units = match actor_type {
        0 | 5..=10 => -168i32,
        1 => -152,
        2 | 31 => -164,
        3 => -140,
        11 => -172,
        12 | 13 | 38 => -160,
        28 => -80,
        48 => -148,
        51 => -64,
        _ => -176,
    };
    units << 16
}
