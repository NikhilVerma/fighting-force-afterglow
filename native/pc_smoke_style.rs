//! Smoke draw requests from 00449110 and 00445c80. Age belongs to the source pool.
/// The callbacks retire these before the first out-of-range draw.
pub const LIFETIMES: [(i32, usize); 3] = [(0x23f, 16), (0x240, 64), (0x25d, 16)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceSmokeStyle {
    pub ordinal: i32,
    pub size: i32,
    pub light: i32,
}
pub fn style(model: i32, age: i16) -> Option<SourceSmokeStyle> {
    let age = i32::from(age);
    // 0040d840 / 0040d960 leave smoke behind flying fragments. 00445c80
    // shares ordinal and light with 23F but grows half as fast.
    if model == 0x25d && (0..16).contains(&age) {
        return Some(SourceSmokeStyle {
            ordinal: 0x49,
            size: (age + 16) * 16,
            light: 50 - age * 2,
        });
    }
    let (ordinal, light) = match model {
        0x23f => (0x49, 50 - age * 2),
        0x240 => (0x57, 50 - (age >> 1)),
        _ => return None,
    };
    Some(SourceSmokeStyle {
        ordinal,
        size: (age + 8) * 0x20,
        light: light.max(0),
    })
}


