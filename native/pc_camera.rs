//! Translation of the PC executable's camera integrator at 00404200.
//!
//! All coordinates and accumulators retain the original signed integer units.
//! Feed this with targets recovered from the stage camera callbacks; this module
//! deliberately does not choose those targets.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CameraTargets {
    /// `00c6d31c`: horizontal target, 16.16 stage coordinates.
    pub x: i32,
    /// `00c6d324`: height target, 16.16 stage coordinates.
    pub y: i32,
    /// `00c6d328`: depth target, 16.16 stage coordinates.
    pub z: i32,
    /// `00c6d318`: camera heading, 16-bit angular units.
    pub heading: i16,
    /// `00c74cf2`: camera pitch/zoom control, 16-bit angular units.
    pub pitch: i16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CameraSmoothingState {
    /// `00c744a8`, horizontal response accumulator.
    pub x_response: i32,
    /// `00c66220`, smoothed horizontal coordinate.
    pub x: i32,
    /// `00c651a4`, height response accumulator.
    pub y_response: i32,
    /// `00c66224`, smoothed height coordinate.
    pub y: i32,
    /// `00c689f8`, depth response accumulator.
    pub z_response: i32,
    /// `00c66228`, smoothed depth coordinate.
    pub z: i32,
    /// `00c7888c`.
    pub heading: i16,
    /// `00c7888e`.
    pub pitch: i16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CameraRenderOffsets {
    /// `00c78708` (the original negates before shifting by 12).
    pub x: i32,
    /// `00c66214`.
    pub y: i32,
    /// `00c6bf0c` (the original negates before shifting by 12).
    pub z: i32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CameraFocus {
    /// `00c78720`, in 16.16 stage coordinates.
    pub x: i32,
    /// `00c7887c`, in 16.16 stage coordinates.
    pub z: i32,
    /// `00c78714`, approximate two-player separation in stage units.
    pub spread: i32,
}

/// The player-presence selection in `FFORCE.EXE` 004042f0.
///
/// A zero presence mask retains the previous focus coordinates but clears the
/// separation. The stage callback calls this before choosing camera targets.
pub fn select_focus(
    prior: CameraFocus,
    first_alive: bool,
    second_alive: bool,
    first_x: i32,
    first_z: i32,
    second_x: i32,
    second_z: i32,
) -> CameraFocus {
    match (first_alive, second_alive) {
        (false, false) => CameraFocus { spread: 0, ..prior },
        (true, false) => CameraFocus {
            x: first_x,
            z: first_z,
            spread: 0,
        },
        (false, true) => CameraFocus {
            x: second_x,
            z: second_z,
            spread: 0,
        },
        (true, true) => {
            let dx = (second_x >> 16).wrapping_sub(first_x >> 16).wrapping_abs();
            let dz = (second_z >> 16).wrapping_sub(first_z >> 16).wrapping_abs();
            CameraFocus {
                x: ((first_x >> 1) & !0x7fff).wrapping_add((second_x >> 1) & !0x7fff),
                z: ((first_z >> 1) & !0x7fff).wrapping_add((second_z >> 1) & !0x7fff),
                spread: if dz < dx {
                    (dz >> 1).wrapping_add(dx)
                } else {
                    (dx >> 1).wrapping_add(dz)
                },
            }
        }
    }
}

impl CameraSmoothingState {
    /// One invocation of `FFORCE.EXE` 00404200.
    pub fn step(&mut self, target: CameraTargets) -> CameraRenderOffsets {
        let x_error = target.x.wrapping_sub(self.x_response).wrapping_sub(self.x);
        self.x_response = self.x_response.wrapping_add(x_error >> 1);
        self.x = self.x.wrapping_add(self.x_response >> 2);

        let y_error = target.y.wrapping_sub(self.y_response).wrapping_sub(self.y);
        self.y_response = self.y_response.wrapping_add(y_error >> 4);
        self.y = self.y.wrapping_add(self.y_response >> 5);

        let z_error = target.z.wrapping_sub(self.z_response).wrapping_sub(self.z);
        self.z_response = self.z_response.wrapping_add(z_error >> 1);
        self.z = self.z.wrapping_add(self.z_response >> 2);

        self.heading = self
            .heading
            .wrapping_add(target.heading.wrapping_sub(self.heading) >> 3);
        let pitch_error = target.pitch.wrapping_sub(self.pitch).wrapping_add(15);
        self.pitch = self.pitch.wrapping_add(pitch_error >> 5);

        CameraRenderOffsets {
            x: self.x.wrapping_neg() >> 12,
            y: self.y >> 12,
            z: self.z.wrapping_neg() >> 12,
        }
    }
}
