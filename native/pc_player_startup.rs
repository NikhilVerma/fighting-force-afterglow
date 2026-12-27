//! Player placement at the original PC `00440a40` boundary.
//!
//! Character selection, health, model binding, and animation binding have
//! already happened before this function. This only translates its writes.

use crate::pc_actor_spawn::ACTOR_BYTES;
use crate::pc_level_data::{
    STAGE11_PLAYER_START_HEADING, STAGE11_PLAYER_START_X_FIXED, STAGE11_PLAYER_START_Z_FIXED,
    pe_offset,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerStartCamera {
    pub x_fixed: i32,
    pub y_fixed: i32,
    pub z_fixed: i32,
    pub yaw: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerStart {
    pub camera: PlayerStartCamera,
    /// `00440a40` resets this per-player six-byte array through `00449600`.
    pub player_input_latches: Vec<[u8; 6]>,
    /// Six reset words in the callback whose individual gameplay meanings
    /// are not yet recovered. Addresses are listed in the evidence document.
    pub cleared_runtime_words: [i32; 6],
}

/// Values supplied by the three campaign-indexed tables initialized by PC
/// `0041a590` and consumed by `00440a40`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StagePlayerPose {
    pub x_units: i16,
    pub z_units: i16,
    pub heading_index: i16,
}

/// Stage entry coordinates in source 16.16 units. A missing Y reset leaves
/// the existing actor elevation in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerPlacement {
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub y_reset_fixed: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerPlacements {
    Solo(PlayerPlacement),
    Pair([PlayerPlacement; 2]),
}

impl PlayerPlacements {
    pub fn as_slice(&self) -> &[PlayerPlacement] {
        match self {
            Self::Solo(placement) => std::slice::from_ref(placement),
            Self::Pair(placements) => placements,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerStartLayout {
    /// Both active slots start with the same source heading index.
    pub heading_index: i16,
    pub placements: PlayerPlacements,
    pub camera: PlayerStartCamera,
}

fn write_i16(actor: &mut [u8; ACTOR_BYTES], offset: usize, value: i16) {
    actor[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_i32(actor: &mut [u8; ACTOR_BYTES], offset: usize, value: i32) {
    actor[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn exe_i16(exe: &[u8], va: u32) -> Result<i16, String> {
    let offset = pe_offset(exe, va)?;
    let bytes = exe
        .get(offset..offset + 2)
        .ok_or("short PC trigonometry table")?;
    Ok(i16::from_le_bytes([bytes[0], bytes[1]]))
}

fn validate_player_count(player_count: usize) -> Result<(), String> {
    if !(1..=2).contains(&player_count) {
        return Err("PC player count must be one or two".into());
    }
    Ok(())
}

/// Resolve the placement portion of PC `00440a40` without actor records.
/// The pair is ordered by actor slot, and its Y values are untouched.
pub fn player_start_layout(
    exe: &[u8],
    player_count: usize,
    pose: StagePlayerPose,
) -> Result<PlayerStartLayout, String> {
    validate_player_count(player_count)?;
    let heading_index = pose.heading_index;
    let x_fixed = i32::from(pose.x_units).wrapping_shl(16);
    let z_fixed = i32::from(pose.z_units).wrapping_shl(16);
    let (first, placements) = if player_count == 1 {
        let first = PlayerPlacement {
            x_fixed,
            z_fixed,
            y_reset_fixed: Some(0),
        };
        (first, PlayerPlacements::Solo(first))
    } else {
        let table_offset = (i32::from(heading_index).wrapping_mul(2)) as u32;
        let z_dir = i32::from(exe_i16(exe, 0x0046_7f50u32.wrapping_add(table_offset))?);
        let x_dir = i32::from(exe_i16(exe, 0x0046_8350u32.wrapping_add(table_offset))?);
        let x_delta = x_dir.wrapping_mul(0xc0);
        let z_delta = z_dir.wrapping_mul(0xc0);
        let first = PlayerPlacement {
            x_fixed: x_fixed.wrapping_add(x_delta),
            z_fixed: z_fixed.wrapping_add(z_delta),
            y_reset_fixed: None,
        };
        let second = PlayerPlacement {
            x_fixed: x_fixed.wrapping_sub(x_delta),
            z_fixed: z_fixed.wrapping_sub(z_delta),
            y_reset_fixed: None,
        };
        (first, PlayerPlacements::Pair([first, second]))
    };
    Ok(PlayerStartLayout {
        heading_index,
        placements,
        camera: PlayerStartCamera {
            x_fixed: first.x_fixed,
            y_fixed: 0xfe80_0000u32 as i32,
            z_fixed: first.z_fixed,
            yaw: heading_index.wrapping_sub(0x400).wrapping_mul(0x20),
        },
    })
}

/// Compatibility adapter for callers that own original actor records.
pub fn position_players(
    exe: &[u8],
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    player_count: usize,
    pose: StagePlayerPose,
) -> Result<PlayerStart, String> {
    validate_player_count(player_count)?;
    let heading = pose.heading_index;
    // The compatibility adapter has always published these writes before
    // trying the paired direction tables. Keep malformed-EXE failure behavior.
    for actor in actors.iter_mut().take(player_count) {
        write_i16(actor, 0x38, heading);
        write_i16(actor, 0x3a, 0);
        write_i16(actor, 0x3c, 0);
        write_i16(actor, 0x3e, heading.wrapping_mul(32));
        actor[0x7a] = 0xff;
    }
    let layout = player_start_layout(exe, player_count, pose)?;
    for (actor, placement) in actors.iter_mut().zip(layout.placements.as_slice()) {
        write_i32(actor, 0x28, placement.x_fixed);
        if let Some(y) = placement.y_reset_fixed {
            write_i32(actor, 0x2c, y);
        }
        write_i32(actor, 0x30, placement.z_fixed);
    }
    Ok(PlayerStart {
        camera: layout.camera,
        player_input_latches: vec![[0; 6]; player_count],
        cleared_runtime_words: [0; 6],
    })
}

/// First-level convenience boundary for the existing fresh-game caller.
pub fn position_stage11_players(
    exe: &[u8],
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    player_count: usize,
) -> Result<PlayerStart, String> {
    position_players(
        exe,
        actors,
        player_count,
        StagePlayerPose {
            x_units: (STAGE11_PLAYER_START_X_FIXED >> 16) as i16,
            z_units: (STAGE11_PLAYER_START_Z_FIXED >> 16) as i16,
            heading_index: STAGE11_PLAYER_START_HEADING,
        },
    )
}


