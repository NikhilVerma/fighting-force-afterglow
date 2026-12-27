//! First-level BOXMETL2 object tick and attack contact from the PC executable.
//! The caller scans the complete stage collision list in original order.

use crate::pc_breakable_box::{self, Event, MetalBox};
use crate::pc_collision_math::sin;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxObject {
    pub box_state: MetalBox,
    /// Object record +0x12. This is changed by the PC per-frame callback.
    pub angle: i16,
    /// Object record +0x14. Retained so the 36-byte record can be round-tripped.
    pub alternate_angle: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rectangle {
    pub min_x: i16,
    pub min_z: i16,
    pub max_x: i16,
    pub max_z: i16,
}

/// `0040bd30`, installed at `00c71900 + 0x260 * 4` by `00418f00`.
/// `0043b000` calls it after the player and enemy updates each frame while
/// the object's model remains 0x260. A strike sets +0x16 to 16; this call
/// computes the pose and vertical offset, then decrements that counter.
pub fn tick(exe: &[u8], object: &mut BoxObject) -> Result<(), String> {
    if object.box_state.model_id != 0x260 {
        return Ok(());
    }
    let timer = object.box_state.object_flags_16;
    let wobble_sine = sin(exe, ((timer as i32 & 7) << 8) as usize)?;
    let new_angle = ((wobble_sine.wrapping_mul(i32::from(timer))) >> 9) as i16;
    object.angle = new_angle;
    let index = ((i32::from(object.angle) >> 5) & 0x3ff) as usize;
    object.box_state.y = sin(exe, index)?.wrapping_neg().wrapping_shl(8);
    if timer > 0 {
        object.box_state.object_flags_16 = timer.wrapping_sub(1);
    }
    Ok(())
}

/// Rectangle branch of `004391c0` for one BOXMETL2 collision record.
/// This is the attack-point test, not character movement collision.
/// The caller must preserve the full PC collision-record order before
/// invoking this branch; an earlier non-box collision may consume a strike.
pub fn attack_contact(
    object: &mut BoxObject,
    bounds: Rectangle,
    point_fixed: [i32; 3],
    attacker_contact_flags: &mut u16,
    attacker_hits: &mut i16,
    attacker_heading: i16,
    random_values: &[u32; 9],
    events: &mut Vec<Event>,
) -> bool {
    let x = point_fixed[0] >> 16;
    let z = point_fixed[2] >> 16;
    let state = &object.box_state;
    if *attacker_contact_flags & 0x8000 != 0
        || state.collision_code != 6
        || state.hits_minus_one < 0
        || !(i32::from(bounds.min_x) < x && x < i32::from(bounds.max_x))
        || !(i32::from(bounds.min_z) < z && z < i32::from(bounds.max_z))
    {
        return false;
    }
    *attacker_contact_flags |= 0x8000;
    pc_breakable_box::hit(
        &mut object.box_state,
        point_fixed,
        Some(attacker_hits),
        attacker_heading,
        random_values,
        events,
    ) != 0
}
