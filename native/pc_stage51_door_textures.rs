//! Animated Stage51 door descriptor strips from PC0044cb00.
//! The caller selects the stage texture group's descriptor window; GPU upload
//! and descriptor ownership remain renderer responsibilities.
pub fn update_door_strips(
    descriptors: &mut [u8],
    offsets: [i16; 6],
    counters: [i32; 2],
    half_resolution: bool,
) -> Result<(), String> {
    if descriptors.len() < 0x380 {
        return Err("door descriptor window is shorter than 896 bytes".into());
    }
    // Six pairs of 32-byte descriptors. Preserve every field that the PC
    // copies, including the flipped descriptor of each source record.
    descriptors.copy_within(0..0x180, 0x200);
    let spans = door_spans(offsets, counters, half_resolution);
    for (window, rows) in [0, 0x200].into_iter().zip(spans) {
        for (row, [near, far]) in rows.into_iter().enumerate() {
            let at = window + row * 64 + 8;
            descriptors[at..at + 4].copy_from_slice(&near.to_le_bytes());
            descriptors[at + 4..at + 8].copy_from_slice(&far.to_le_bytes());
        }
    }
    Ok(())
}

/// Primary and duplicated descriptor V spans. Rendering consumes these
/// values directly; byte-layout probes use the same arithmetic above.
pub fn door_spans(
    offsets: [i16; 6],
    counters: [i32; 2],
    half_resolution: bool,
) -> [[[f32; 2]; 6]; 2] {
    let span = if half_resolution { 15.0f64 } else { 31.0 } / 256.0;
    std::array::from_fn(|window| {
        std::array::from_fn(|row| {
            let counter = counters[usize::from(row >= 3)];
            let counter = if half_resolution {
                counter >> 1
            } else {
                counter
            };
            let base = f64::from(counter.wrapping_add(i32::from(offsets[row]))) / 256.0;
            let near = base + window as f64 * span;
            [near as f32, (near + span) as f32]
        })
    })
}
