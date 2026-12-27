//! Spawn requests from PC `0043ceb0` when a car changes 0x5f→0x60 or
//! 0x6d→0x6e. Allocation and post-spawn item writes belong to the caller.

use crate::pc_car_transition_effects::transformed_point;
use crate::pc_scene_matrix::SceneMatrix;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BreakoutItem {
    pub model_id: i32,
    pub position: [i32; 3],
    pub heading: i16,
    /// The four model-0x69 fragments receive 0x4000 in PC item +0x12.
    pub item_field_12: Option<i16>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BreakoutPickup {
    pub model_id: i32,
    pub position: [i32; 3],
    pub heading: i16,
    /// Writes after 00431290: item record +0x18, +0x20, +0x22.
    pub field_18: i16,
    pub field_20: i16,
    pub field_22: i16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BreakoutSpawns {
    pub items: [BreakoutItem; 5],
    pub pickup: Option<BreakoutPickup>,
}

/// PC call order: five 00431310 item allocators, then optional 00431290.
/// Stage state 0 selects a pickup from car model; state 10 uses object Z;
/// all other states skip the sixth item.
pub fn breakout_spawns(
    exe: &[u8], object_x: i32, object_z: i32, object_heading: i16,
    new_model: i32, stage_state: i32,
) -> Result<BreakoutSpawns, String> {
    if !matches!(new_model, 0x60 | 0x6e) {
        return Err("0043ceb0 breakout requires new model 0x60 or 0x6e".into());
    }
    let mut matrix = SceneMatrix::identity();
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    matrix.rotate_y(exe, i32::from(object_heading)).map_err(str::to_owned)?;
    let origin = [object_x, 0, object_z];
    let fixed_positions = [
        [0, 0, -0x0108_0000],
        [0x0090_0000, 0, 0x00d8_0000],
        [0x0090_0000, 0, -0x00fc_0000],
        [-0x0090_0000, 0, 0x00d8_0000],
        [-0x0090_0000, 0, -0x00fc_0000],
    ];
    let items = std::array::from_fn(|index| {
        let transformed = transformed_point(&matrix, fixed_positions[index]);
        let position = std::array::from_fn(|axis| {
            if axis == 1 { 0 } else { origin[axis].wrapping_add(transformed[axis]) }
        });
        let (model_id, heading, item_field_12) = match index {
            0 => (0x216, object_heading, None),
            1 | 2 => (0x69, object_heading.wrapping_sub(0x4000), Some(0x4000)),
            _ => (0x69, object_heading.wrapping_add(0x4000), Some(0x4000)),
        };
        BreakoutItem { model_id, position, heading, item_field_12 }
    });
    let pickup_id = match stage_state {
        0 => Some(if new_model == 0x60 { 0x1f8 } else { 0x1fa }),
        10 => Some(if object_z >= 0 { 0x1f8 } else { 0x1f7 }),
        _ => None,
    };
    let pickup = pickup_id.map(|model_id| {
        let transformed = transformed_point(&matrix, [0, 0, 0x0100_0000]);
        BreakoutPickup {
            model_id,
            position: [object_x.wrapping_add(transformed[0]),
                       -0x0050_0000,
                       object_z.wrapping_add(transformed[2])],
            heading: object_heading,
            field_18: 0x46,
            field_20: 0x60,
            field_22: 1,
        }
    });
    Ok(BreakoutSpawns { items, pickup })
}
