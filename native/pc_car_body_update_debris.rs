//! Model-0x367 debris in the phase-two map-object callback `0040c0c0`.

use crate::pc_car_transition_effects::transformed_point;
use crate::pc_rng_stream::{DrawSource, RandomWordSource};
use crate::pc_scene_matrix::SceneMatrix;
use crate::pc_vehicle_body_transition::{
    first_free_model_effect, write_model_367_effect, EFFECT_BYTES, EFFECT_SLOTS,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarBodyUpdateDebris {
    pub draw_sources: Vec<DrawSource>,
    pub effect_slots: Vec<Option<usize>>,
}

/// `0040c0c0` emits two points per loop, 24 loops. Each point samples its
/// local depth and width, then variant base and height, and finally draws an
/// `0040f090` variant only when the shared pool has a free record.
pub fn spawn_phase_two_debris(
    exe: &[u8], object_x: i32, object_z: i32, heading: i16,
    pool: &mut [[u8; EFFECT_BYTES]; EFFECT_SLOTS],
    source: &mut dyn RandomWordSource,
) -> Result<CarBodyUpdateDebris, String> {
    let mut matrix = SceneMatrix::identity();
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    matrix.rotate_y(exe, i32::from(heading)).map_err(str::to_owned)?;
    let mut draw_sources = Vec::with_capacity(240);
    let mut effect_slots = Vec::with_capacity(48);
    for _ in 0..24 {
        for right in [false, true] {
            let kinds = if right {
                [DrawSource::CarBodyUpdateRightDepth,
                 DrawSource::CarBodyUpdateRightWidth,
                 DrawSource::CarBodyUpdateRightVariantBase,
                 DrawSource::CarBodyUpdateRightHeight]
            } else {
                [DrawSource::CarBodyUpdateLeftDepth,
                 DrawSource::CarBodyUpdateLeftWidth,
                 DrawSource::CarBodyUpdateLeftVariantBase,
                 DrawSource::CarBodyUpdateLeftHeight]
            };
            let depth = source.draw(kinds[0])?;
            let width = source.draw(kinds[1])?;
            draw_sources.extend([kinds[0], kinds[1]]);
            let signed_depth = (depth & 0x1ff) as i32 - 0x100;
            let local = if right {
                [((width & 31) as i32 + 0x90).wrapping_shl(16), 0,
                 signed_depth.wrapping_shl(16)]
            } else {
                [(-0x90 - (width & 31) as i32).wrapping_shl(16), 0,
                 ((signed_depth & !3).wrapping_add(signed_depth.wrapping_mul(4)))
                    .wrapping_mul(0x4000)]
            };
            let transformed = transformed_point(&matrix, local);
            let variant_base = source.draw(kinds[2])?;
            let height = source.draw(kinds[3])?;
            draw_sources.extend([kinds[2], kinds[3]]);
            let position = [
                object_x.wrapping_add(transformed[0]),
                (-((height & 31) as i32)).wrapping_shl(16),
                object_z.wrapping_add(transformed[2]),
            ];
            let slot = first_free_model_effect(pool);
            if let Some(slot) = slot {
                let variant_word = source.draw(DrawSource::VehicleFirstEffectVariant)?;
                draw_sources.push(DrawSource::VehicleFirstEffectVariant);
                let variant = ((variant_word & 7) + (variant_base & 3)) as i16;
                write_model_367_effect(pool, slot, position, variant);
            }
            effect_slots.push(slot);
        }
    }
    Ok(CarBodyUpdateDebris { draw_sources, effect_slots })
}
