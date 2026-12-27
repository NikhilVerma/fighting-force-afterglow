//! The Stage 0 branch of PC 0042c560, called once per update by 00440d40.
//!
//! Door coordinates and mutable near targets belong to stage state. The far
//! target angles remain in the original EXE table at 0046bc98.

use crate::pc_collision_math::approximate_distance;
use crate::pc_level_data::pe_offset;

const FAR_TARGETS_VA: u32 = 0x0046_bc98;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorControl {
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub heading: i16,
    /// PC 00952060[index], initialized separately by the stage.
    pub near_target: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorActor {
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub actor_type: i16,
    /// Actor record +0x50 (spawn grace); only positive values join proximity.
    pub proximity: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorSelection {
    pub nearest_distance: i32,
    pub target: i16,
    pub heading: i16,
}

pub fn far_target(exe: &[u8], index: usize) -> Result<i16, String> {
    let address = FAR_TARGETS_VA
        .checked_add(
            u32::try_from(index)
                .map_err(|_| "too many PC door controls")?
                .checked_mul(2)
                .ok_or("PC door target address overflow")?,
        )
        .ok_or("PC door target address overflow")?;
    let offset = pe_offset(exe, address)?;
    let value = exe
        .get(offset..offset + 2)
        .ok_or("short PC door target table")?;
    Ok(i16::from_le_bytes([value[0], value[1]]))
}

/// Reproduces the Stage 0 branch after the shared entry work in 0042c560.
/// `enemies` are PC actor slots 2..7; `player_z_fixed` are active players.
/// `player_gate` is the stage final-wave flag at 00c6a4e0, compared with 1.
pub fn tick_stage0(
    exe: &[u8],
    controls: &mut [DoorControl],
    enemies: &[DoorActor; 6],
    player_gate: u8,
    player_z_fixed: &[i32],
) -> Result<Vec<DoorSelection>, String> {
    let mut selections = Vec::with_capacity(controls.len());
    for (index, control) in controls.iter_mut().enumerate() {
        let mut nearest = 0x7fff;
        for actor in enemies {
            if actor.actor_type == -1 {
                continue;
            }
            let distance = approximate_distance(
                control.x_fixed >> 16,
                control.z_fixed >> 16,
                actor.x_fixed >> 16,
                actor.z_fixed >> 16,
            );
            if distance < nearest && actor.proximity > 0 {
                nearest = distance;
            }
        }
        if player_gate == 1 && player_z_fixed.iter().any(|&z| z < 0x0a60_0000) {
            nearest = 0;
        }
        let target = if nearest < 0x180 {
            control.near_target
        } else {
            far_target(exe, index)?
        };
        // PC 0042c9ad stores a short after sign-extending the short delta.
        smooth_heading(&mut control.heading,target);
        selections.push(DoorSelection {
            nearest_distance: nearest,
            target,
            heading: control.heading,
        });
    }
    Ok(selections)
}

///42C9AD truncates the target difference to a signed short before shifting.
pub fn smooth_heading(heading:&mut i16,target:i16){*heading=heading.wrapping_add(target.wrapping_sub(*heading)>>2);}
