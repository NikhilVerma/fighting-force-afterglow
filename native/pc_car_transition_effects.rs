//! Model-0x366 debris from PC car callback `0043ceb0`.
//!
//! The callback makes 24 lower and 16 upper samples. Each sample draws X,
//! then Z, transforms that local point by the PC matrix, and asks `0040f090`
//! to allocate a model effect. A successful allocation draws one variant.

use crate::pc_rng_stream::{DrawSource, RandomWordSource};
use crate::pc_scene_matrix::SceneMatrix;

pub const EFFECT_SLOTS: usize = 111;
pub const EFFECT_RECORD_BYTES: usize = 36;
pub const TRANSITION_EFFECT_MODEL: i32 = 0x366;
pub const TRANSITION_EFFECT_Y: i32 = 0xff60_0000u32 as i32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CarTransitionEffect {
    pub slot: Option<usize>,
    pub position: [i32; 3],
    pub variant: Option<u16>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarTransitionEffectResult {
    pub effects: Vec<CarTransitionEffect>,
    pub draw_sources: Vec<DrawSource>,
}

pub fn transformed_point(matrix: &SceneMatrix, local: [i32; 3]) -> [i32; 3] {
    matrix.transform_fixed(local)
}

fn first_free(pool: &[[u8; EFFECT_RECORD_BYTES]; EFFECT_SLOTS]) -> Option<usize> {
    pool.iter()
        .position(|record| i32::from_le_bytes(record[..4].try_into().unwrap()) == -1)
}

/// Shared PC `0040f090` model-0x366 allocator. Its variant draw occurs only
/// when the 111-record effect pool contains a free slot.
pub fn spawn_model_366(
    position: [i32; 3],
    pool: &mut [[u8; EFFECT_RECORD_BYTES]; EFFECT_SLOTS],
    source: &mut dyn RandomWordSource,
) -> Result<(CarTransitionEffect, Vec<DrawSource>), String> {
    let (slot, variant, draws) = if let Some(slot) = first_free(pool) {
        let word = source.draw(DrawSource::CarTransitionEffectVariant)?;
        let variant = (word & 3) as u16;
        let record = &mut pool[slot];
        *record = [0; EFFECT_RECORD_BYTES];
        record[..4].copy_from_slice(&TRANSITION_EFFECT_MODEL.to_le_bytes());
        for (axis, value) in position.into_iter().enumerate() {
            let at = 4 + axis * 4;
            record[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        record[0x16..0x18].copy_from_slice(&variant.to_le_bytes());
        (Some(slot), Some(variant), vec![DrawSource::CarTransitionEffectVariant])
    } else {
        (None, None, Vec::new())
    };
    Ok((CarTransitionEffect { slot, position, variant }, draws))
}

/// Execute only the debris loop entered when `0x5e→0x5f` or
/// `0x6c→0x6d`. Call after the eight impact particles have been allocated
/// and after sound `0x73` is requested, matching the PC callback order.
pub fn spawn_transition_effects(
    exe: &[u8],
    object_x: i32,
    object_z: i32,
    object_heading: i16,
    pool: &mut [[u8; EFFECT_RECORD_BYTES]; EFFECT_SLOTS],
    source: &mut dyn RandomWordSource,
) -> Result<CarTransitionEffectResult, String> {
    // 00401170 saves the enclosing matrix; 004010f0 resets the new frame.
    // 004014f0 and 004013f0 then apply the fixed X turn and object Y turn.
    let mut matrix = SceneMatrix::identity();
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    matrix
        .rotate_y(exe, i32::from(object_heading))
        .map_err(str::to_owned)?;
    let mut effects = Vec::with_capacity(40);
    let mut draw_sources = Vec::with_capacity(120);
    for index in 0..40 {
        let (x_source, z_source) = if index < 24 {
            (
                DrawSource::CarTransitionLowerX,
                DrawSource::CarTransitionLowerZ,
            )
        } else {
            (
                DrawSource::CarTransitionUpperX,
                DrawSource::CarTransitionUpperZ,
            )
        };
        let x_word = source.draw(x_source)?;
        let z_word = source.draw(z_source)?;
        draw_sources.extend([x_source, z_source]);
        let low_x = (x_word & 0xff) as i32;
        let local_x = ((low_x >> 3).wrapping_add(low_x).wrapping_sub(0x90)) << 16;
        let low_z = (z_word & 0x7f) as i32;
        let local_z = (if index < 24 {
            low_z.wrapping_sub(0x13c)
        } else {
            low_z.wrapping_add(0xd8)
        }) << 16;
        let transformed = transformed_point(&matrix, [local_x, 0, local_z]);
        let position = [
            object_x.wrapping_add(transformed[0]),
            TRANSITION_EFFECT_Y,
            object_z.wrapping_add(transformed[2]),
        ];
        let (effect, variant_draws) = spawn_model_366(position, pool, source)?;
        draw_sources.extend(variant_draws);
        effects.push(effect);
    }
    Ok(CarTransitionEffectResult {
        effects,
        draw_sources,
    })
}
