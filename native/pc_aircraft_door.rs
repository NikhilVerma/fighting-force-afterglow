//! Aircraft door state from the Stage63 branch of PC 0042c560.
//!
//! Call once per registered door, in placement order, after selecting the
//! nearest eligible enemy. The opening and hold timer are shared across doors.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AircraftDoor {
    /// PC 00c63e80, also consumed by aircraft surface callback 0044c840.
    pub opening: i32,
    /// PC 00c74598. Remaining updates before a distant door starts closing.
    pub hold_frames: i32,
}

impl AircraftDoor {
    /// `stage_phase` is PC 00c5a6c0; positive phases force the door open.
    /// Distance is the integer result of 00431080, not world-space floats.
    pub fn update_control(&mut self, nearest_distance: i32, stage_phase: i32, heading: &mut i16) {
        update_control_fields(&mut self.opening,&mut self.hold_frames,nearest_distance,stage_phase,heading);
    }
}

///Borrow the actual shared globals without a second persistent state owner.
pub fn update_control_fields(opening:&mut i32,hold_frames:&mut i32,nearest_distance:i32,stage_phase:i32,heading:&mut i16){
        if stage_phase > 0 || nearest_distance < 0x180 {
            *hold_frames = 60;
            if *opening < 64 {
                *opening = (*opening).wrapping_add(8);
            }
        } else {
            if *hold_frames > 0 {
                *hold_frames -= 1;
            }
            if *hold_frames == 0 && *opening > 0 {
                *opening = (*opening).wrapping_sub(8);
            }
        }
        // 0042c9a4 truncates the difference to AX before arithmetic shift.
        *heading = heading.wrapping_add(0i16.wrapping_sub(*heading) >> 2);
}
