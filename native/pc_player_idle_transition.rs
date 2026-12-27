//! Controlled idle movement branch of PC FFORCE.EXE 0044e970.
//!
//! This covers a healthy first player in STBY1 with digital direction input,
//! no held actor, and no two-player separation. It returns the requested clip
//! before 0044e320 applies held-item variants or 00437a60 selects the clip.

use crate::pc_player_facing::face_digital_direction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleInput {
    pub controller_word: u32,
    pub camera_heading: i16,
    /// Actor +0x38, an 11-bit heading.
    pub heading: u16,
    /// Actor +0x3e, the desired 16-bit direction.
    pub desired_heading: i16,
    /// Runtime byte 00c71855 before 00449580 decrements it this tick.
    pub run_counter: u8,
    /// Actor +0x34. `0044e970` fast-forwards the first WALK only for 0 or 2.
    pub player_character: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleMovementRequest {
    pub heading: u16,
    pub desired_heading: i16,
    pub requested_slot: Option<i32>,
    /// Hawk's first WALK selection advances 12 ADT frames in 0044e970.
    pub fast_forward_frames: u8,
}

pub fn idle_movement_request(input: IdleInput) -> IdleMovementRequest {
    let direction = input.controller_word & 0xf;
    let mut result = IdleMovementRequest {
        heading: input.heading,
        desired_heading: input.desired_heading,
        requested_slot: None,
        fast_forward_frames: 0,
    };
    if direction == 0 {
        return result;
    }
    let facing = face_digital_direction(
        0x45,
        input.controller_word,
        input.camera_heading,
        input.heading,
        input.desired_heading,
    );
    result.desired_heading = facing.desired_heading;
    result.heading = facing.heading;
    result.requested_slot = Some(
        if input.run_counter > 1 || input.controller_word & 0x400 != 0 {
            0x57
        } else if facing.reverse {
            0x5c
        } else {
            0x52
        },
    );
    if result.requested_slot == Some(0x52)
        && matches!(input.player_character, 0 | 2)
    {
        result.fast_forward_frames = 12;
    }
    result
}
