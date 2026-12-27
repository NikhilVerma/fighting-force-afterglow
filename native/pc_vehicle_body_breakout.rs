//! Second code-12 vehicle-body transition, PC `0043daa0`: model 0x3f to 0x40.
//! The caller performs impact item, eight particles, and sounds before the
//! ordered four item allocations returned by this module.

use crate::pc_car_body::CarSound;
use crate::pc_car_transition_effects::transformed_point;
use crate::pc_scene_matrix::SceneMatrix;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VehicleBreakoutInput {
    pub collision_code: i16,
    pub model: i32,
    pub hits_minus_one: i16,
    pub side: i32,
    pub point_kind: i32,
    pub attacker_present: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VehicleBreakoutHit {
    pub model: i32,
    pub hits_minus_one: i16,
    /// `None` means object +0x16/+0x1a is not written by this hit.
    pub pitch_target: Option<i16>,
    pub roll_target: Option<i16>,
    pub object_field_24: i32,
    pub attacker_hit_count_delta: i16,
    pub impact_model: i32,
    pub particle_count: usize,
    pub sounds: [CarSound; 2],
    pub return_code: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VehicleModel3fRegularHit {
    pub model: i32,
    pub hits_minus_one: i16,
    pub pitch_target: Option<i16>,
    pub roll_target: Option<i16>,
    pub impact_model: i32,
    pub particle_count: usize,
    pub sound: CarSound,
    pub return_code: i32,
}

/// The same `0043daa0` model-0x3f branch before HP reaches zero. No item
/// breakout, attacker credit, or `0x74` sound occurs on this path.
pub fn nonterminal_model_3f_hit(
    input: VehicleBreakoutInput,
) -> Result<VehicleModel3fRegularHit, String> {
    if input.collision_code != 12 || input.model != 0x3f || input.hits_minus_one <= 0 {
        return Err("PC model-0x3f regular hit requires code 12 and positive HP".into());
    }
    let (pitch_target, roll_target) = match input.side {
        0 => (None, Some(0x300)),
        1 => (Some(0x600), None),
        2 => (None, Some(-0x300)),
        3 => (Some(-0x600), None),
        _ => (None, None),
    };
    let sound = if input.point_kind == 0 {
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
    Ok(VehicleModel3fRegularHit {
        model: 0x3f,
        hits_minus_one: input.hits_minus_one.wrapping_sub(1),
        pitch_target,
        roll_target,
        impact_model: 0x361,
        particle_count: 8,
        sound,
        return_code: 2,
    })
}

/// Callback-owned writes at the HP-zero model-0x3f boundary.
pub fn breakout_hit(input: VehicleBreakoutInput) -> Result<VehicleBreakoutHit, String> {
    if input.collision_code != 12 || input.model != 0x3f || input.hits_minus_one != 0 {
        return Err("PC vehicle breakout requires code 12, model 0x3f, HP zero".into());
    }
    let (pitch_target, roll_target) = match input.side {
        0 => (None, Some(0x300)),
        1 => (Some(0x600), None),
        2 => (None, Some(-0x300)),
        3 => (Some(-0x600), None),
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
    Ok(VehicleBreakoutHit {
        model: 0x40,
        hits_minus_one: 3,
        pitch_target,
        roll_target,
        object_field_24: 0x37,
        attacker_hit_count_delta: i16::from(input.attacker_present),
        impact_model: 0x361,
        particle_count: 8,
        sounds: [
            impact_sound,
            CarSound {
                id: 0x74,
                volume: 0xff,
                pitch: 0x1800,
            },
        ],
        return_code: 2,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VehicleBreakoutItem {
    pub model: i32,
    pub position: [i32; 3],
    pub heading: i16,
    /// PC writes this after `00431310` to the returned item's +0x12.
    pub field_12: i16,
}

/// Four `00431310(0x45,...)` requests in original call order. `00401220`
/// uses a fresh matrix with X turn 0x8000 and the object's Y heading.
pub fn breakout_items(
    exe: &[u8],
    effect_x: i32,
    effect_z: i32,
    heading: i16,
) -> Result<[VehicleBreakoutItem; 4], String> {
    let mut matrix = SceneMatrix::identity();
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    matrix
        .rotate_y(exe, i32::from(heading))
        .map_err(str::to_owned)?;
    let local_positions = [
        [0x00ac_0000, 0, 0x0120_0000],
        [0x00ac_0000, 0, 0xfef0_0000u32 as i32],
        [0xff54_0000u32 as i32, 0, 0x0120_0000],
        [0xff54_0000u32 as i32, 0, 0xfef0_0000u32 as i32],
    ];
    Ok(std::array::from_fn(|index| {
        let transformed = transformed_point(&matrix, local_positions[index]);
        VehicleBreakoutItem {
            model: 0x45,
            position: [
                effect_x.wrapping_add(transformed[0]),
                0,
                effect_z.wrapping_add(transformed[2]),
            ],
            heading: if index < 2 {
                heading.wrapping_sub(0x4000)
            } else {
                heading.wrapping_add(0x4000)
            },
            field_12: 0x4000,
        }
    }))
}
