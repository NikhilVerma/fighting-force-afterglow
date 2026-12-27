//! Charge streak allocation0041cd60 and model36d update0041cee0.
//! Pool records and PC truncation remain at this boundary; native callers
//! supply world-space points and the shared stage RNG, labelled by return site.
use crate::pc_prop_motion::{SmokeEffect, allocate_smoke};

pub const EFFECT_SLOTS: usize = 111;
pub const EFFECT_BYTES: usize = 36;
pub type EffectPool = [[u8; EFFECT_BYTES]; EFFECT_SLOTS];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trail {
    pub model: i32,
    pub position: [i32; 3],
    pub delta: [i32; 3],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailView {
    pub slot: usize,
    pub position: [i32; 3],
    pub age: i16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailTick {
    pub retired: bool,
    pub ground_contact: bool,
    pub smoke_slot: Option<usize>,
}
fn word(row: &[u8; EFFECT_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}
fn short(row: &[u8; EFFECT_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}
fn put_word(row: &mut [u8; EFFECT_BYTES], at: usize, value: i32) {
    row[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
/// Full pools consume no words. Successful0041cd60 allocation consumes an
/// ignored word, then a variant word; model36d uses bit0, other models bit0..2.
pub fn spawn(
    pool: &mut EffectPool,
    trail: Trail,
    mut random: impl FnMut(u32) -> Result<u32, String>,
) -> Result<Option<usize>, String> {
    let Some(slot) = pool.iter().position(|row| word(row, 0) == -1) else {
        return Ok(None);
    };
    pool[slot] = [0; EFFECT_BYTES];
    random(0x0041cd7d)?;
    let site = if trail.model == 0x36d {
        0x0041cd8e
    } else {
        0x0041cd98
    };
    let variant = random(site)? & if trail.model == 0x36d { 1 } else { 7 };
    let row = &mut pool[slot];
    put_word(row, 0, trail.model);
    for axis in 0..3 {
        put_word(row, 4 + axis * 4, trail.position[axis]);
        row[16 + axis * 2..18 + axis * 2]
            .copy_from_slice(&((trail.delta[axis] >> 16) as i16).to_le_bytes());
    }
    row[22..24].copy_from_slice(&(variant as i16).to_le_bytes());
    Ok(Some(slot))
}
/// Called at the slot's ordinary turn in the shared update loop. Expiry
/// happens before movement/ground handling. A retired own slot can therefore
/// be reused by smoke, and the final source Y=0 write affects that reused row.
pub fn tick(
    pool: &mut EffectPool,
    slot: usize,
    mut random: impl FnMut(u32) -> Result<u32, String>,
) -> Result<TrailTick, String> {
    if slot >= EFFECT_SLOTS || word(&pool[slot], 0) != 0x36d {
        return Err("charge trail update requires a live model36d slot".into());
    }
    let row = &mut pool[slot];
    let age = short(row, 22).wrapping_add(1);
    row[22..24].copy_from_slice(&age.to_le_bytes());
    let retired = age >= 8;
    if retired {
        put_word(row, 0, -1);
    }
    for axis in 0..3 {
        let position = word(row, 4 + axis * 4)
            .wrapping_add(i32::from(short(row, 16 + axis * 2)).wrapping_mul(0x8000));
        put_word(row, 4 + axis * 4, position);
    }
    let ground_contact = word(row, 8) > 0;
    let mut smoke_slot = None;
    if ground_contact {
        let draw = random(0x0041cf2f)?;
        let request = SmokeEffect {
            model: 0x367,
            position: [
                word(&pool[slot], 4)
                    .wrapping_add(((draw & 0x7f) as i32 - 0x40).wrapping_mul(0x10000)),
                (((draw as i32 >> 6) & 0xc0) as i32).wrapping_mul(-0x400),
                word(&pool[slot], 12)
                    .wrapping_add((((draw as i32 >> 6) & 0x7f) - 0x40).wrapping_mul(0x10000)),
            ],
            variant_base: 0,
        };
        // Reuse the shared0040f090 allocator. Its callback is infallible;
        // request the conditional word first only when a free slot exists.
        let variant = if pool.iter().any(|row| word(row, 0) == -1) {
            Some(random(0x0040f165)?)
        } else {
            None
        };
        smoke_slot = allocate_smoke(pool, request, |_| {
            variant.expect("free smoke slot has variant")
        });
        put_word(&mut pool[slot], 8, 0);
    }
    Ok(TrailTick {
        retired,
        ground_contact,
        smoke_slot,
    })
}
pub fn views(pool: &EffectPool) -> Vec<TrailView> {
    pool.iter()
        .enumerate()
        .filter_map(|(slot, row)| {
            (word(row, 0) == 0x36d).then(|| TrailView {
                slot,
                position: std::array::from_fn(|axis| word(row, 4 + axis * 4)),
                age: short(row, 22),
            })
        })
        .collect()
}
