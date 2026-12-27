//! Concrete projectile hit selectors from PC 00437690 and 00437800.

use crate::pc_collision_math;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapHitGeometry {
    Rectangle { min_x: i32, max_x: i32, min_z: i32, max_z: i32 },
    Circle { center_x: i32, center_z: i32, radius: i32 },
    OrientedRectangle {
        center_x: i32, center_z: i32, half_width_x: i32,
        half_length_z: i32, heading: u16,
        /// A kind-one record with a null object pointer makes 00437690
        /// return -1 immediately, even if later records would hit.
        has_object: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapHitRecord {
    pub geometry: MapHitGeometry,
    pub gate: i16,
}

/// Returns the first matching runtime record index, or -1.
pub fn select_map(
    exe: &[u8], x_fixed: i32, z_fixed: i32, records: &[MapHitRecord],
) -> Result<i32, String> {
    let x = x_fixed >> 16;
    let z = z_fixed >> 16;
    for (index, record) in records.iter().enumerate() {
        if record.gate <= 1 { continue; }
        let hit = match record.geometry {
            MapHitGeometry::Rectangle { min_x, max_x, min_z, max_z } =>
                min_x < x && x < max_x && min_z < z && z < max_z,
            MapHitGeometry::Circle { center_x, center_z, radius } =>
                pc_collision_math::approximate_distance(x, z, center_x, center_z) < radius,
            MapHitGeometry::OrientedRectangle {
                center_x, center_z, half_width_x, half_length_z, heading, has_object,
            } => {
                if !has_object { return Ok(-1); }
                let angle = ((heading >> 5) & 0x7ff) as usize;
                let sin = pc_collision_math::sin(exe, angle)?;
                let cos = pc_collision_math::cos(exe, angle)?;
                let dx = x.wrapping_sub(center_x);
                let dz = z.wrapping_sub(center_z);
                let local_x = cos.wrapping_mul(dx).wrapping_add(sin.wrapping_mul(dz)) >> 15;
                let local_z = cos.wrapping_mul(dz).wrapping_sub(sin.wrapping_mul(dx)) >> 15;
                -half_width_x < local_x && local_x < half_width_x &&
                    -half_length_z < local_z && local_z < half_length_z
            }
        };
        if hit { return Ok(index as i32); }
    }
    Ok(-1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorHitCandidate {
    pub animation_slot: i32,
    pub root_y: i32,
    pub height: i32,
    pub x_fixed: i32,
    pub z_fixed: i32,
    /// Original actor bytes +0x78 and +0x7a; both must be -1.
    pub byte_78: i8,
    pub byte_7a: i8,
    pub health: i16,
}

/// PC 0042afd0 gate used by the actor selector.
pub fn excluded_animation(slot: i32) -> bool {
    matches!(slot, 0x93 | 0x9a | 0x95 | 0x96 | 0x29 | 0x84 |
        0x82 | 0x83 | 0x4d | 0xa7 | 0xa9 | 0x21 | 0x94 | 0xac) ||
        (0xb1..=0xbd).contains(&slot)
}

/// PC 00437800. A null projectile pointer returns actor zero before scanning.
/// The array order is the PC's eight actor slots.
pub fn select_actor(
    x_fixed: i32, z_fixed: i32, owner: Option<i16>, actors: &[ActorHitCandidate; 8],
) -> i32 {
    let Some(owner) = owner else { return 0; };
    let x = x_fixed >> 16;
    let z = z_fixed >> 16;
    for (index, actor) in actors.iter().enumerate() {
        if excluded_animation(actor.animation_slot)
            || owner == index as i16
            || actor.root_y.wrapping_add(actor.height) <= -0x1000001
            || actor.byte_78 != -1 || actor.byte_7a != -1
            || actor.health <= 0 { continue; }
        if pc_collision_math::approximate_distance(
            x, z, actor.x_fixed >> 16, actor.z_fixed >> 16,
        ) < 0x40 { return index as i32; }
    }
    -1
}
