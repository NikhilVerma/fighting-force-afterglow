//! Healthy digital-input facing branch of PC FFORCE.EXE 0044e970.
//!
//! The actor heading is an 11-bit index at +0x38. The desired heading is a
//! signed 16-bit angle at +0x3e. Locked actions and analog input use other
//! paths in the same function.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FacingResult {
    pub heading: u16,
    pub desired_heading: i16,
    pub reverse: bool,
}

/// The eight non-conflicting digital directions in `0044e970`'s low input
/// nibble, before the source adds the camera heading.
pub fn digital_input_angle(controller_word: u32) -> Option<i16> {
    Some(match controller_word & 0xf {
        1 => i16::MIN,
        9 => 0x6000,
        8 => 0x4000,
        10 => 0x2000,
        2 => 0,
        6 => -0x2000,
        4 => -0x4000,
        5 => -0x6000,
        _ => return None,
    })
}

pub fn face_digital_direction(
    current_base_slot: i32,
    controller_word: u32,
    camera_heading: i16,
    heading: u16,
    desired_heading: i16,
) -> FacingResult {
    let direction = controller_word & 0xf;
    if direction == 0 {
        return FacingResult {
            heading,
            desired_heading,
            reverse: false,
        };
    }
    let angle = digital_input_angle(controller_word).unwrap_or(desired_heading);
    face_target_angle(
        current_base_slot,
        angle.wrapping_add(camera_heading),
        heading,
        desired_heading,
    )
}

/// Shared `0044e970` turn/reverse rule after a digital or vector target has
/// already been converted to the actor's desired 16-bit direction.
pub fn face_target_angle(
    current_base_slot: i32,
    desired: i16,
    heading: u16,
    previous_desired_heading: i16,
) -> FacingResult {
    let facing = (i32::from(heading) * 0x20) as i16;
    let reverse_error = facing.wrapping_sub(desired).wrapping_sub(i16::MIN);
    let reverse = reverse_error > -0x2000 && reverse_error < 0x2000;
    if reverse && current_base_slot == 0x45 {
        return FacingResult {
            heading,
            desired_heading: previous_desired_heading,
            reverse,
        };
    }
    let mut step = i32::from(desired.wrapping_sub(facing) >> 7).clamp(-0x80, 0x80);
    if step == 0 {
        step = 1;
    }
    FacingResult {
        heading: (i32::from(heading) + step).rem_euclid(0x800) as u16,
        desired_heading: desired,
        reverse,
    }
}
