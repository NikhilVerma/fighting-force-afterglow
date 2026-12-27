//! Shared Jet36B/36C effect records and exact dispatcher-step boundaries.
//! Impact executes synchronously on the live pool row, including after that
//! row has been marked free. Final ground retirement reads any reused row.
use crate::pc_charge_trail::{EFFECT_BYTES, EffectPool};
use crate::pc_item_projectile::Projectile;
fn word(row: &[u8; EFFECT_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}
fn short(row: &[u8; EFFECT_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JetTrailView {
    pub slot: usize,
    pub model: i32,
    pub position: [i32; 3],
    pub end: [i32; 3],
    pub variant: i16,
    pub age: i16,
}
pub fn views(pool: &EffectPool) -> Vec<JetTrailView> {
    pool.iter()
        .enumerate()
        .filter_map(|(slot, row)| {
            let model = word(row, 0);
            if !matches!(model, 0x36b | 0x36c) {
                return None;
            }
            let position = [4, 8, 12].map(|at| word(row, at));
            Some(JetTrailView {
                slot,
                model,
                position,
                end: std::array::from_fn(|axis| {
                    position[axis].wrapping_add(i32::from(short(row, 16 + axis * 2)) << 16)
                }),
                variant: short(row, 22),
                age: short(row, 24),
            })
        })
        .collect()
}
///0041ce60 changes only the model word; preserve every other byte.
pub fn retire_idle(row: &mut [u8; EFFECT_BYTES]) -> Result<(), String> {
    if word(row, 0) != 0x36b {
        return Err("idle Jet trail callback requires model36b".into());
    }
    row[..4].copy_from_slice(&(-1i32).to_le_bytes());
    Ok(())
}
///0041ce70 increments signed age+18, marks free at age>4, then moves even
///on retirement. A returned point requires40f7f0 against this live row.
pub fn prepare(row: &mut [u8; EFFECT_BYTES]) -> Result<Option<[i32; 3]>, String> {
    if word(row, 0) != 0x36c {
        return Err("moving Jet trail callback requires model36c".into());
    }
    let age = short(row, 24).wrapping_add(1);
    row[24..26].copy_from_slice(&age.to_le_bytes());
    if age > 4 {
        row[..4].copy_from_slice(&(-1i32).to_le_bytes());
    }
    for axis in 0..3 {
        let at = 4 + axis * 4;
        let next =
            word(row, at).wrapping_add(i32::from(short(row, 16 + axis * 2)).wrapping_mul(0x4000));
        row[at..at + 4].copy_from_slice(&next.to_le_bytes());
    }
    Ok((age > 3).then(|| [4, 8, 12].map(|at| word(row, at))))
}
///Read the actual pointer-backed projectile fields at the call boundary.
///The source allocator leaves owner0; do not substitute the emitting boss.
pub fn projectile(row: &[u8; EFFECT_BYTES]) -> Projectile {
    Projectile {
        model: word(row, 0),
        x: word(row, 4),
        y: word(row, 8),
        z: word(row, 12),
        heading: short(row, 16) as u16,
        owner: short(row, 28),
    }
}
pub fn finish(row: &mut [u8; EFFECT_BYTES]) {
    if word(row, 8) > 0 {
        row[..4].copy_from_slice(&(-1i32).to_le_bytes());
    }
}
pub fn tick_live<E>(
    pool: &mut EffectPool,
    slot: usize,
    mut impact: impl FnMut(&mut EffectPool, usize, [i32; 3]) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<String>,
{
    let row = pool
        .get_mut(slot)
        .ok_or_else(|| E::from("Jet effect slot outside shared pool".to_string()))?;
    match word(row, 0) {
        0x36b => retire_idle(row).map_err(E::from)?,
        0x36c => {
            let point = prepare(row).map_err(E::from)?;
            if let Some(point) = point {
                impact(pool, slot, point)?;
            }
            finish(&mut pool[slot]);
        }
        _ => {
            return Err(E::from(
                "Jet effect callback requires model36b/36c".to_string(),
            ));
        }
    }
    Ok(())
}
///00445dd0/445ed0 use variant+83 (not age) and submit two ribbon passes.
///448bc0 overwrites the callers' light with120 and white on all vertices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RibbonStyle {
    pub ordinal: i32,
    pub endpoint_widths: [[i16; 2]; 2],
    pub alpha: u8,
}
pub fn ribbon_style(variant: i16) -> Result<RibbonStyle, String> {
    if !(0..8).contains(&variant) {
        return Err("Jet trail variant outside allocated0..7".into());
    }
    Ok(RibbonStyle {
        ordinal: i32::from(variant) + 0x83,
        endpoint_widths: [[0x100, 0x80], [0x150, 0xb0]],
        alpha: 120,
    })
}
