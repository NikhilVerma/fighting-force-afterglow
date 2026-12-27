//! Source 0041cde0 line-effect allocation. Packed render words stay at this
//! effect-pool boundary; actor controllers supply world-space endpoints.
use crate::pc_impact_effects::{PARTICLE_RECORD_BYTES, PARTICLE_SLOTS};
pub type EffectPool = [[u8; PARTICLE_RECORD_BYTES]; PARTICLE_SLOTS];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineEffect {
    pub descriptor: i16,
    pub start: [i32; 3],
    pub end: [i32; 3],
    pub render_word: u32,
    pub color: u32,
}
pub fn spawn(pool: &mut EffectPool, effect: LineEffect) -> Option<usize> {
    let slot = pool
        .iter()
        .position(|row| i32::from_le_bytes(row[..4].try_into().unwrap()) == -1)?;
    let row = &mut pool[slot];
    *row = [0; PARTICLE_RECORD_BYTES];
    row[..4].copy_from_slice(&0x36ei32.to_le_bytes());
    for axis in 0..3 {
        row[4 + axis * 4..8 + axis * 4].copy_from_slice(&effect.start[axis].to_le_bytes());
        let delta = (effect.end[axis].wrapping_sub(effect.start[axis]) >> 16) as i16;
        row[16 + axis * 2..18 + axis * 2].copy_from_slice(&delta.to_le_bytes());
    }
    row[22..24].copy_from_slice(&effect.descriptor.to_le_bytes());
    row[24..28].copy_from_slice(&effect.render_word.to_le_bytes());
    row[28..32].copy_from_slice(&effect.color.to_le_bytes());
    Some(slot)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineView {
    pub slot: usize,
    pub descriptor: i16,
    pub start: [i32; 3],
    pub end: [i32; 3],
    pub endpoint_widths: [i16; 2],
    pub color: u32,
}
/// Read the same endpoint/width fields as 004456d0 before its projection.
pub fn views(pool: &EffectPool) -> Vec<LineView> {
    pool.iter()
        .enumerate()
        .filter_map(|(slot, row)| {
            let word = |at| i32::from_le_bytes(row[at..at + 4].try_into().unwrap());
            let short = |at| i16::from_le_bytes(row[at..at + 2].try_into().unwrap());
            if word(0) != 0x36e {
                return None;
            }
            let start = std::array::from_fn(|axis| word(4 + axis * 4));
            Some(LineView {
                slot,
                descriptor: short(22),
                start,
                end: std::array::from_fn(|axis| {
                    start[axis].wrapping_add(i32::from(short(16 + axis * 2)) << 16)
                }),
                endpoint_widths: [short(24), short(26)],
                color: word(28) as u32,
            })
        })
        .collect()
}
/// 0041ce60 changes only the model word. Keep the remaining bytes exactly as
/// the source does; presentation consumes a separate immutable view.
pub fn retire_record(row:&mut [u8;PARTICLE_RECORD_BYTES])->bool {
    if i32::from_le_bytes(row[..4].try_into().unwrap())!=0x36e {return false;}
    row[..4].copy_from_slice(&(-1i32).to_le_bytes());true
}
pub fn retire(pool:&mut EffectPool) {for row in pool {retire_record(row);}}
