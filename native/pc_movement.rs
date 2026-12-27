//! PC player movement proposals from FFORCE.EXE FUN_00438670 and FUN_0044e970.
//!
//! Normal WALK/RUN movement uses animation root values in FUN_00438670.
//! FUN_0044e970's 0x2000 branch is used by special animations including
//! JUMP1. Neither function below commits movement or resolves collision.

use crate::pc_level_data::pe_offset;

const SINE_TABLE_VA: u32 = 0x0046_7f50;
const COSINE_TABLE_VA: u32 = 0x0046_8350;
const QUARTER_TURN: usize = 512;
const FULL_TURN: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovementProposal {
    pub speed: i32,
    pub angle_index: usize,
    pub x_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RootMotionProposal {
    pub x_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
}

///00438670 clamps the CURRENT source X before decoding or proposing motion.
/// Only campaign indices4 and18 do this. Z and all other stages are unbounded
/// here; the authored collision map decides whether a proposal is blocked.
pub fn source_entry_x(stage_index:i32,current_x:i32)->i32 {
    match stage_index {
        4=>current_x.clamp(-0x02d0_0000,0x02d0_0000),
        18=>current_x.clamp(-0x04b0_0000,0x04b0_0000),
        _=>current_x,
    }
}

/// FUN_00438670 rotates the previous frame's ADT root words 1 and 2 by
/// the actor heading. The WALK/RUN animation slots have metadata flag 0x2,
/// selected through the name/slot table at 0x0046c8b0 by FUN_00431ad0.
/// This is the branch used when that metadata's low bit is clear.
pub fn propose_root_motion(
    exe: &[u8],
    animation_metadata_flags: u16,
    heading_index: i16,
    previous_root_lateral: i32,
    previous_root_forward: i32,
    x_fixed_16_16: i32,
    z_fixed_16_16: i32,
) -> Result<Option<RootMotionProposal>, String> {
    if animation_metadata_flags & 1 != 0 {
        return Ok(None);
    }
    // 00438776 sign-extends the actor's short heading and indexes both
    // tables directly. It does not mask to 11 bits here. That distinction
    // matters for a negative or otherwise out-of-range actor heading.
    let heading = i32::from(heading_index);
    let sin = signed_table_entry(exe, SINE_TABLE_VA, heading)?;
    let cos = signed_table_entry(exe, COSINE_TABLE_VA, heading)?;
    let lateral = previous_root_lateral >> 15;
    let forward = previous_root_forward >> 15;
    Ok(Some(RootMotionProposal {
        x_fixed_16_16: x_fixed_16_16
            .wrapping_add(cos.wrapping_mul(lateral))
            .wrapping_add(sin.wrapping_mul(forward)),
        z_fixed_16_16: z_fixed_16_16
            .wrapping_add(sin.wrapping_mul(lateral))
            .wrapping_sub(cos.wrapping_mul(forward)),
    }))
}

fn direction_angle(code: u8) -> Option<i32> {
    match code {
        1 => Some(-0x8000),
        2 => Some(0),
        4 => Some(-0x4000),
        5 => Some(-0x6000),
        6 => Some(-0x2000),
        8 => Some(0x4000),
        9 => Some(0x6000),
        10 => Some(0x2000),
        _ => None,
    }
}

fn sine(exe: &[u8], index: usize) -> Result<i32, String> {
    let at = pe_offset(exe, SINE_TABLE_VA + (index * 2) as u32)?;
    let bytes = exe.get(at..at + 2).ok_or("short PC sine table")?;
    Ok(i16::from_le_bytes([bytes[0], bytes[1]]) as i32)
}

fn signed_table_entry(exe: &[u8], table_va: u32, index: i32) -> Result<i32, String> {
    let va = table_va.wrapping_add(index.wrapping_mul(2) as u32);
    let at = pe_offset(exe, va)?;
    let bytes = exe.get(at..at + 2).ok_or("short PC trigonometry table")?;
    Ok(i16::from_le_bytes([bytes[0], bytes[1]]) as i32)
}

/// Calculate FUN_0044e970's special 0x2000-flag pre-collision target.
/// `speed` and positions are the actor's PC integer fields, not Bevy units.
pub fn propose_special(
    exe: &[u8],
    direction_code: u8,
    camera_heading: i32,
    speed: i32,
    x_fixed_16_16: i32,
    z_fixed_16_16: i32,
) -> Result<Option<MovementProposal>, String> {
    let Some(direction) = direction_angle(direction_code) else {
        return Ok(None);
    };
    let speed = if speed < 0x40 {
        speed.wrapping_add(8)
    } else {
        speed
    };
    let angle_index =
        (((direction.wrapping_add(camera_heading) >> 5) as u16) as usize) & (FULL_TURN - 1);
    let sin = sine(exe, angle_index)?;
    let cos = sine(exe, angle_index + QUARTER_TURN)?;
    Ok(Some(MovementProposal {
        speed,
        angle_index,
        x_fixed_16_16: x_fixed_16_16.wrapping_add(sin.wrapping_mul(speed)),
        z_fixed_16_16: z_fixed_16_16.wrapping_sub(cos.wrapping_mul(speed)),
    }))
}
