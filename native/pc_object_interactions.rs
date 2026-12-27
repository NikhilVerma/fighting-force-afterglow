//! First eligible nearby world item, translated from PC FFORCE.EXE 00432430.
//! The caller supplies the original executable for its sine/cosine tables.

use crate::pc_collision_math::{cos, sin};

pub const WORLD_ITEM_SLOTS: usize = 64;

#[derive(Clone, Copy, Debug, Default)]
pub struct NearbyActor {
    pub x_fixed: i32,
    pub z_fixed: i32,
    /// Original actor field +0x38: an index into the PC's 2048-entry tables.
    pub heading: u16,
    /// Original actor field +0x34.
    pub character_type: i16,
    /// Original actor bytes +0x7d and +0x7e; -1 denotes an empty hand.
    pub left_item: i8,
    pub right_item: i8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NearbyItem {
    /// Original 36-byte item record fields +0, +4, +8, +12, and +0x16.
    pub model_id: i32,
    pub x_fixed: i32,
    pub y_fixed: i32,
    pub z_fixed: i32,
    pub use_count: i16,
}

fn near(x: i32, z: i32, item: &NearbyItem, limit: i32) -> bool {
    let dx = (item.x_fixed >> 16).wrapping_sub(x).wrapping_abs();
    let dz = (item.z_fixed >> 16).wrapping_sub(z).wrapping_abs();
    let distance = if dz < dx {
        dx.wrapping_add(dz >> 1)
    } else {
        dz.wrapping_add(dx >> 1)
    };
    distance < limit
}

/// Returns the first original item slot eligible for the actor, or None.
/// This is only the candidate selector: item acquisition is handled by the
/// later player state transition in 0044e970.
pub fn first_nearby_item(
    exe: &[u8],
    actor: NearbyActor,
    items: &[NearbyItem; WORLD_ITEM_SLOTS],
    radius: i32,
) -> Result<Option<usize>, String> {
    let x = actor.x_fixed >> 16;
    let z = actor.z_fixed >> 16;
    for (slot, item) in items.iter().enumerate() {
        if actor.left_item == slot as i8 || actor.right_item == slot as i8 {
            continue;
        }
        let id = item.model_id;
        if (0x24b..=0x254).contains(&id) && near(x, z, item, radius) {
            return Ok(Some(slot));
        }
        if actor.left_item != -1 || actor.right_item != -1 {
            continue;
        }
        if item.use_count < 0 || item.y_fixed != 0 || !(0x1dd..=0x232).contains(&id) {
            continue;
        }
        if id < 0x209 {
            if near(x, z, item, radius) {
                return Ok(Some(slot));
            }
            continue;
        }
        let mut limit = radius;
        if id == 0x215 || id == 0x216 {
            limit = if actor.character_type == 2 { 0x90 } else { 0 };
        } else if id == 0x21b && actor.character_type != 0 && actor.character_type != 2 {
            limit = 0;
        }
        if limit <= 0 {
            continue;
        }
        let heading = actor.heading as usize;
        let forward_x = actor.x_fixed.wrapping_add(sin(exe, heading)?.wrapping_mul(0xc0)) >> 16;
        let forward_z = actor.z_fixed.wrapping_sub(cos(exe, heading)?.wrapping_mul(0xc0)) >> 16;
        if near(forward_x, forward_z, item, limit) {
            return Ok(Some(slot));
        }
    }
    Ok(None)
}

/// Four authored can launch headings used by PC 0043e800. Keep the image
/// address at the asset boundary; gameplay retains only the cyclic index.
pub fn vending_can_heading(exe: &[u8], index: u8) -> Result<i16, String> {
    let at = crate::pc_level_data::pe_offset(exe, 0x0046_e5f8 + u32::from(index & 3) * 2)?;
    Ok(i16::from_le_bytes(exe.get(at..at + 2)
        .ok_or("vending heading table truncated")?.try_into().unwrap()))
}
