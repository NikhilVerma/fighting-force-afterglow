//! Water spray after a hydrant breaks. The static object dispatches once per
//! tick. Each droplet then runs independently in the combat particle pool.
use crate::{
    pc_impact_effects::{ImpactParticlePool, PARTICLE_RECORD_BYTES},
    pc_rng_stream::DrawSource,
    pc_stage21_helicopter_strike::{ModelEffect, allocate_model_effect},
};

pub const WATER_JET: i32 = 0x369;

/// 0041d350. Two offsets are sampled before 0040f090 looks for free space.
/// Only an allocated droplet consumes the animation phase draw.
pub fn emit(
    pool: &mut ImpactParticlePool,
    [x, y, z]: [i32; 3],
    mut draw: impl FnMut(DrawSource) -> u32,
) -> Option<usize> {
    let z = z.wrapping_add(((draw(DrawSource::HydrantOffsetZ) & 31) as i32) << 16);
    let x = x.wrapping_add(((draw(DrawSource::HydrantOffsetX) & 31) as i32) << 16);
    let effect = ModelEffect {
        model: WATER_JET,
        position: [x, y.wrapping_sub(0x100000), z],
        variant_base: 0,
        heading: 0,
        auxiliary_angle: 0,
    };
    allocate_model_effect(pool, effect, || draw(DrawSource::HydrantPhase))
}

/// 0041cff0. The jet fans out at phase 11. PC vertical units are a quarter
/// of horizontal units, with positive Y pointing down. The final update
/// still integrates the position when retiring the record.
pub fn tick(
    row: &mut [u8; PARTICLE_RECORD_BYTES],
    mut draw: impl FnMut(DrawSource) -> Result<u32, String>,
) -> Result<bool, String> {
    let phase = i16::from_le_bytes(row[0x16..0x18].try_into().unwrap()).wrapping_add(1);
    if phase == 11 {
        let dx = (draw(DrawSource::HydrantDriftX)? & 15) as i16 - 8;
        let dz = (draw(DrawSource::HydrantDriftZ)? & 15) as i16 - 8;
        row[0x10..0x12].copy_from_slice(&dx.to_le_bytes());
        row[0x14..0x16].copy_from_slice(&dz.to_le_bytes());
    }
    let dx = i16::from_le_bytes(row[0x10..0x12].try_into().unwrap());
    let dz = i16::from_le_bytes(row[0x14..0x16].try_into().unwrap());
    let rise = i16::from_le_bytes(row[0x1a..0x1c].try_into().unwrap()).wrapping_sub(13);
    row[0x1a..0x1c].copy_from_slice(&rise.to_le_bytes());
    row[0x16..0x18].copy_from_slice(&phase.to_le_bytes());
    let velocity = [
        i32::from(dx) << 16,
        -(i32::from(rise) << 14),
        i32::from(dz) << 16,
    ];
    for (axis, delta) in row[4..16].chunks_exact_mut(4).zip(velocity) {
        let next = i32::from_le_bytes((&*axis).try_into().unwrap()).wrapping_add(delta);
        axis.copy_from_slice(&next.to_le_bytes());
    }
    let retired = phase >= 28;
    if retired {
        row[..4].copy_from_slice(&(-1i32).to_le_bytes());
    }
    Ok(retired)
}
