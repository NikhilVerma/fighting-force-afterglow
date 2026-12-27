//! PC 0042b9a0: nearby actor direction hints used by player control.

use crate::pc_actor_spawn::ACTOR_BYTES;
use crate::pc_collision_math::enemy_angle_and_distance;
use crate::pc_spawn_item::ItemPool;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProximityDirection {
    pub front: bool,
    pub rear: bool,
    pub front_error: i16,
    pub rear_error: i16,
    pub target_slot: usize,
    pub front_distance: i32,
}

fn i32_at(row: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(row[offset..offset + 4].try_into().unwrap())
}

fn i16_at(row: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes(row[offset..offset + 2].try_into().unwrap())
}

/// The exact one-player and two-player actor scan. `mode` is PC 00c5a6bc.
pub fn direction_to_nearby_actor(
    exe: &[u8], actors: &[[u8; ACTOR_BYTES]; 8], items: &ItemPool,
    self_slot: usize, mode: i32, own_heading: i16,
) -> Result<ProximityDirection, String> {
    let own = actors.get(self_slot).ok_or("PC proximity actor slot outside eight records")?;
    let mut distance_limit = 0x0240_0000;
    let mut angle_limit = 0x4000;
    if own[0x7d] != 0xff {
        distance_limit = 0x3fff_0000;
        angle_limit = 0x2000;
    }
    if own[0x7e] != 0xff {
        let slot = i8::from_le_bytes([own[0x7e]]) as isize;
        let item = items.records.get(slot as usize)
            .ok_or("PC proximity right item index outside item pool")?;
        let model = i32_at(item, 0);
        // The executable's signed comparisons at 0042b9fd..0042ba17
        // leave only these two model IDs in this branch.
        if model == 0x1f9 || model == 0x1fa {
            distance_limit = 0x3fff_0000;
            angle_limit = 0x2000;
        }
    }
    let mut out = ProximityDirection::default();
    let mut nearest_front = i32::MAX;
    let mut nearest_rear = i32::MAX;
    let own_x = i32_at(own, 0x28);
    let own_z = i32_at(own, 0x30);
    for (slot, other) in actors.iter().enumerate() {
        if slot == self_slot || (mode <= 1 && slot <= 1) { continue; }
        if mode == 2 && slot >= 2 { break; }
        let kind = i16_at(other, 0x34);
        if kind == -1 || kind == 0x11 || i16_at(other, 0x42) <= 0
            || i32_at(other, 0x2c) != 0 { continue; }
        let x = i32_at(other, 0x28);
        let z = i32_at(other, 0x30);
        let dx = own_x.wrapping_sub(x).wrapping_abs();
        let dz = own_z.wrapping_sub(z).wrapping_abs();
        let distance = if dz < dx { dx.wrapping_add(dz >> 1) }
                       else { dz.wrapping_add(dx >> 1) };
        if distance >= distance_limit { continue; }
        let bearing = enemy_angle_and_distance(
            exe, own_x >> 16, own_z >> 16, x >> 16, z >> 16,
        )?.angle_u16 as i16;
        let error = bearing.wrapping_sub(own_heading.wrapping_mul(32));
        if distance < nearest_front && error < angle_limit && error > -angle_limit {
            out.front_distance = distance >> 16;
            out.front = true;
            out.rear = false;
            out.front_error = error;
            out.target_slot = slot;
            nearest_front = distance;
        }
        if !out.front && distance < nearest_rear
            && (error > 0x3fff || error < -0x3fff) {
            out.rear_error = error.wrapping_sub(i16::MIN);
            out.rear = true;
            out.target_slot = slot;
            nearest_rear = distance;
        }
    }
    Ok(out)
}

/// PC 0044e970 applies one signed 8-bit fraction of the angle error.
pub fn apply_proximity_heading(heading: u16, direction: ProximityDirection) -> u16 {
    let mut heading = heading;
    if direction.front && direction.front_error > -0x2000 && direction.front_error < 0x2000 {
        heading = heading.wrapping_add((direction.front_error >> 8) as u16) & 0x7ff;
    }
    if direction.rear && direction.rear_error > -0x2000 && direction.rear_error < 0x2000 {
        heading = heading.wrapping_add((direction.rear_error >> 8) as u16) & 0x7ff;
    }
    heading
}

/// PC 0044e970 treats a nearby actor in these grounded reaction clips as a
/// low target for punch or kick, choosing attack clip 0x1c.
pub fn low_target_attack(
    direction: ProximityDirection, actors: &[[u8; ACTOR_BYTES]; 8],
) -> bool {
    direction.front && direction.front_error > -0x4000
        && direction.front_error < 0x4000
        && matches!(i32_at(&actors[direction.target_slot], 0x0c),
                    0xfc | 0xfd | 0xed | 0xee | 0xef)
}
