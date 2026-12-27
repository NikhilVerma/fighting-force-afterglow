//! Nearby actor aim assist from PC 0042b9a0 and the heading step in 0044e970.
//! Game code supplies living actors in slot order; source coordinate math stays here.
use super::enemy_steering;
use super::world_collision::FixedPoint;

#[derive(Clone, Copy)]
pub struct NearbyActor {
    pub slot: u8,
    pub position: FixedPoint,
}

#[derive(Clone, Copy, Default)]
pub struct ProximityDirection {
    pub front: bool,
    pub rear: bool,
    pub front_error: i16,
    pub rear_error: i16,
    pub target_slot: u8,
    pub front_distance: i32,
}

/// The PC compares approximate 16.16 X/Z distance before choosing the
/// nearest actor in its front or rear cone.
pub fn direction_to_nearby_actor(
    player_position: FixedPoint,
    heading: u16,
    actors: impl IntoIterator<Item = NearbyActor>,
    extended_reach: bool,
) -> ProximityDirection {
    let mut result = ProximityDirection::default();
    let mut nearest_front = i32::MAX;
    let mut nearest_rear = i32::MAX;
    let distance_limit = if extended_reach {
        0x3fff_0000
    } else {
        0x0240_0000
    };
    let angle_limit = if extended_reach { 0x2000 } else { 0x4000 };
    let own_x = player_position.x;
    let own_z = player_position.z;
    for actor in actors {
        let x = actor.position.x;
        let z = actor.position.z;
        let dx = own_x.wrapping_sub(x).wrapping_abs();
        let dz = own_z.wrapping_sub(z).wrapping_abs();
        let distance = dx.max(dz).wrapping_add(dx.min(dz) >> 1);
        if distance >= distance_limit {
            continue;
        }
        let bearing =
            enemy_steering::bearing_source((own_x >> 16, own_z >> 16), (x >> 16, z >> 16)) as i16;
        let error = bearing.wrapping_sub(heading.wrapping_mul(32) as i16);
        if distance < nearest_front && error < angle_limit && error > -angle_limit {
            result.front = true;
            result.rear = false;
            result.front_error = error;
            result.front_distance = distance >> 16;
            result.target_slot = actor.slot;
            nearest_front = distance;
        }
        if !result.front && distance < nearest_rear && (error > 0x3fff || error < -0x3fff) {
            result.rear = true;
            result.rear_error = error.wrapping_sub(i16::MIN);
            result.target_slot = actor.slot;
            nearest_rear = distance;
        }
    }
    result
}

pub fn aim_heading(heading: u16, direction: ProximityDirection) -> u16 {
    let mut heading = heading;
    if direction.front && direction.front_error > -0x2000 && direction.front_error < 0x2000 {
        heading = heading.wrapping_add((direction.front_error >> 8) as u16) & 0x7ff;
    }
    if direction.rear && direction.rear_error > -0x2000 && direction.rear_error < 0x2000 {
        heading = heading.wrapping_add((direction.rear_error >> 8) as u16) & 0x7ff;
    }
    heading
}


