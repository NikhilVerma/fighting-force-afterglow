//! First collision-code-12 body transition in PC `0043daa0`.
//! The callback changes model `0x42` (or `0x3e`) to `0x3f` when HP 0 is hit.
//! Impact item and eight particles precede these requests at the world edge.

use crate::pc_car_body::CarSound;
use crate::pc_car_transition_effects::transformed_point;
use crate::pc_scene_matrix::SceneMatrix;

pub const EFFECT_SLOTS: usize = 111;
pub const EFFECT_BYTES: usize = 36;

/// The shared `0040f090` model-0x367 allocation used by vehicle transitions
/// and the later car-body update callback.
pub fn first_free_model_effect(
    pool: &[[u8; EFFECT_BYTES]; EFFECT_SLOTS],
) -> Option<usize> {
    pool.iter().position(|record| i32::from_le_bytes(record[..4].try_into().unwrap()) == -1)
}

pub fn write_model_367_effect(
    pool: &mut [[u8; EFFECT_BYTES]; EFFECT_SLOTS],
    slot: usize, position: [i32; 3], variant: i16,
) {
    let record = &mut pool[slot];
    *record = [0; EFFECT_BYTES];
    record[..4].copy_from_slice(&0x367i32.to_le_bytes());
    for (axis, value) in position.into_iter().enumerate() {
        record[4 + axis * 4..8 + axis * 4].copy_from_slice(&value.to_le_bytes());
    }
    record[0x16..0x18].copy_from_slice(&variant.to_le_bytes());
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VehicleTransitionDraw {
    LeftDepth,
    LeftWidth,
    LeftVariantBase,
    LeftHeight,
    RightDepth,
    RightWidth,
    RightVariantBase,
    RightHeight,
    EffectVariant,
}

impl VehicleTransitionDraw {
    pub const fn pc_return_site(self) -> u32 {
        use VehicleTransitionDraw::*;
        match self {
            LeftDepth => 0x0043dd05,
            LeftWidth => 0x0043dd23,
            LeftVariantBase => 0x0043dd42,
            LeftHeight => 0x0043dd55,
            RightDepth => 0x0043dd7c,
            RightWidth => 0x0043dd92,
            RightVariantBase => 0x0043ddaf,
            RightHeight => 0x0043ddc2,
            EffectVariant => 0x0040f165,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VehicleFirstTransitionInput {
    pub model: i32,
    pub hits_minus_one: i16,
    pub side: i32,
    pub point_kind: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VehicleFirstTransition {
    pub model: i32,
    pub hits_minus_one: i16,
    pub pitch_target: Option<i16>,
    pub roll_target: Option<i16>,
    pub impact_model: i32,
    pub particle_count: usize,
    pub sounds: [CarSound; 2],
    pub debris_count: usize,
    pub return_code: i32,
}

/// Callback-owned writes and ordered sound requests at HP zero.
pub fn first_transition(
    input: VehicleFirstTransitionInput,
) -> Result<VehicleFirstTransition, String> {
    if !matches!(input.model, 0x3e | 0x42) || input.hits_minus_one != 0 {
        return Err("PC code-12 first transition requires model 0x3e/0x42 at HP zero".into());
    }
    let (pitch_target, roll_target) = match input.side {
        0 => (None, Some(0x180)),
        1 => (Some(0x300), None),
        2 => (None, Some(-0x180)),
        3 => (Some(-0x300), None),
        _ => (None, None),
    };
    let impact_sound = if input.point_kind == 0 {
        CarSound {
            id: 0x22,
            volume: 0xff,
            pitch: 0x1800,
        }
    } else {
        CarSound {
            id: 0x17,
            volume: 0xc0,
            pitch: 0x1800,
        }
    };
    Ok(VehicleFirstTransition {
        model: 0x3f,
        hits_minus_one: 3,
        pitch_target,
        roll_target,
        impact_model: 0x361,
        particle_count: 8,
        sounds: [
            impact_sound,
            CarSound {
                id: 0x73,
                volume: 0xff,
                pitch: 0x1800,
            },
        ],
        debris_count: 48,
        return_code: 2,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VehicleDebris {
    pub slot: Option<usize>,
    pub position: [i32; 3],
    pub variant: Option<i16>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VehicleDebrisResult {
    pub debris: Vec<VehicleDebris>,
    pub draws: Vec<VehicleTransitionDraw>,
}

/// `0043daa0`'s 24 left/right debris pairs and `0040f090` model-0x367
/// allocator. Matrix arithmetic follows the directly checked PC f32 path.
pub fn spawn_first_transition_debris(
    exe: &[u8],
    object_x: i32,
    object_z: i32,
    heading: i16,
    pool: &mut [[u8; EFFECT_BYTES]; EFFECT_SLOTS],
    draw: &mut impl FnMut(VehicleTransitionDraw) -> Result<u32, String>,
) -> Result<VehicleDebrisResult, String> {
    let mut matrix = SceneMatrix::identity();
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    matrix
        .rotate_y(exe, i32::from(heading))
        .map_err(str::to_owned)?;
    let mut debris = Vec::with_capacity(48);
    let mut draws = Vec::with_capacity(240);
    for _ in 0..24 {
        for right in [false, true] {
            let sites = if right {
                [
                    VehicleTransitionDraw::RightDepth,
                    VehicleTransitionDraw::RightWidth,
                    VehicleTransitionDraw::RightVariantBase,
                    VehicleTransitionDraw::RightHeight,
                ]
            } else {
                [
                    VehicleTransitionDraw::LeftDepth,
                    VehicleTransitionDraw::LeftWidth,
                    VehicleTransitionDraw::LeftVariantBase,
                    VehicleTransitionDraw::LeftHeight,
                ]
            };
            let depth = draw(sites[0])?;
            let width = draw(sites[1])?;
            draws.extend([sites[0], sites[1]]);
            let local = if right {
                [
                    ((0xa0 + (width & 31)) as i32).wrapping_shl(16),
                    0,
                    ((depth & 0x1ff) as i32 - 0x100).wrapping_shl(16),
                ]
            } else {
                [
                    (-0xa0 - (width & 31) as i32).wrapping_shl(16),
                    0,
                    ((((depth & 0x1ff) as i32 - 0x100) & !3)
                        .wrapping_add(((depth & 0x1ff) as i32 - 0x100).wrapping_mul(4)))
                    .wrapping_mul(0x4000),
                ]
            };
            let transformed = transformed_point(&matrix, local);
            let variant_base = draw(sites[2])?;
            let height = draw(sites[3])?;
            draws.extend([sites[2], sites[3]]);
            let position = [
                object_x.wrapping_add(transformed[0]),
                (-0x90 - (height & 0x7f) as i32).wrapping_shl(16),
                object_z.wrapping_add(transformed[2]),
            ];
            let slot = first_free_model_effect(pool);
            let variant = if let Some(slot) = slot {
                let word = draw(VehicleTransitionDraw::EffectVariant)?;
                draws.push(VehicleTransitionDraw::EffectVariant);
                let variant = ((word & 7) + (variant_base & 3)) as i16;
                write_model_367_effect(pool, slot, position, variant);
                Some(variant)
            } else {
                None
            };
            debris.push(VehicleDebris {
                slot,
                position,
                variant,
            });
        }
    }
    Ok(VehicleDebrisResult { debris, draws })
}
