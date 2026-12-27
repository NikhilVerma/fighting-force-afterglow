//! Source translation of PC front-end camera interpolation `0042f260`.

use crate::pc_collision_math::{cos, enemy_angle_and_distance, sin};
use crate::pc_level_data::pe_offset;

fn original_i32(exe: &[u8], address: u32) -> Result<i32, String> {
    let at = pe_offset(exe, address)?;
    let row: [u8; 4] = exe.get(at..at + 4)
        .ok_or("short PC front-camera constant")?.try_into().unwrap();
    Ok(i32::from_le_bytes(row))
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FrontCamera {
    /// `0046c478`, 11-bit interpolation phase advanced by 0x20.
    pub phase: i16,
    /// Start angle words `00952324/28` and deltas `0095232c/30`.
    pub start_yaw: i16,
    pub start_pitch: i16,
    pub delta_yaw: i32,
    pub delta_pitch: i32,
    /// `009522f8/fc/00952300` and `00952308/0c/10`.
    pub start_position: [i32; 3],
    pub delta_position: [i32; 3],
    /// Cached `00952334/38` and `00952318/1c/20`.
    pub target_yaw: i16,
    pub target_pitch: i16,
    pub target_position: [i32; 3],
    /// Visible `00c7888c/8e` and `00c66220/24/28`.
    pub yaw: i16,
    pub pitch: i16,
    pub position: [i32; 3],
}

impl FrontCamera {
    /// `0042f3b0`: enter the PC Options view from the opening menu.
    pub fn focus_on_options(&mut self) {
        self.start_yaw = self.yaw;
        self.start_pitch = self.pitch;
        self.delta_yaw = self.yaw.wrapping_neg() as i32;
        self.delta_pitch = 0x4000_i16.wrapping_sub(self.pitch) as i32;
        self.start_position = self.position;
        self.delta_position = [self.position[0].wrapping_neg(),
            (-0x9a00000_i32).wrapping_sub(self.position[1]),
            (-0xf800000_i32).wrapping_sub(self.position[2])];
        self.phase = 0x80;
    }

    /// `0042f730`: return from character selection to the opening view.
    /// The three destinations are the PC image's `0046c420/24/28` words.
    pub fn return_to_opening(&mut self, exe: &[u8]) -> Result<(), String> {
        let destination = [
            original_i32(exe, 0x0046_c420)?,
            original_i32(exe, 0x0046_c424)?,
            original_i32(exe, 0x0046_c428)?,
        ];
        self.start_yaw = self.yaw;
        self.start_pitch = self.pitch;
        // `0042f730` stores the wrapped 16-bit result zero-extended into
        // each 32-bit delta word, as its original x86 instructions show.
        self.delta_yaw = u16::from_le_bytes(self.yaw.wrapping_neg().to_le_bytes()) as i32;
        self.delta_pitch = u16::from_le_bytes(
            (-0x2f00_i16).wrapping_sub(self.pitch).to_le_bytes()) as i32;
        self.start_position = self.position;
        self.delta_position = [
            destination[0].wrapping_sub(self.position[0]),
            destination[1].wrapping_sub(self.position[1]).wrapping_add(0x600000),
            destination[2].wrapping_sub(self.position[2]),
        ];
        self.phase = 0x80;
        Ok(())
    }

    /// `0042fc30` returns from Options through the same destination position
    /// as `0042f730`, but writes signed 32-bit angle deltas. The selection
    /// callback's 16-bit zero-extended stores above are a distinct path.
    pub fn return_from_options(&mut self, exe: &[u8]) -> Result<(), String> {
        self.return_to_opening(exe)?;
        self.delta_yaw = -(self.yaw as i32);
        self.delta_pitch = -0x2f00 - i32::from(self.pitch);
        Ok(())
    }

    /// `0042e9f0`: retarget the orbit to the chosen actor(s) in Stage FE.
    /// Actor positions are original 16.16 words at `00c6a528/30 + index*0xf4`.
    pub fn focus_on_characters(
        &mut self, exe: &[u8], selected: &[usize],
        actor_positions: &[[i32; 2]; 4],
    ) -> Result<(), String> {
        if selected.is_empty() || selected.len() > 2 || selected.iter().any(|&n| n >= 4) {
            return Err("PC menu camera needs one or two valid actors".into());
        }
        let count = selected.len() as i32;
        let total_x = selected.iter().fold(0_i32, |sum, &index|
            sum.wrapping_add(actor_positions[index][0]));
        let total_z = selected.iter().fold(0_i32, |sum, &index|
            sum.wrapping_add(actor_positions[index][1]));
        let focus_x = original_i32(exe, 0x0045_e928)?;
        let focus_z = original_i32(exe, 0x0045_e930)?;
        let angle = enemy_angle_and_distance(
            exe, (total_x / count) >> 16, (total_z / count) >> 16,
            focus_x >> 16, focus_z >> 16,
        )?.angle_u16;
        let yaw_delta = i32::from(angle).wrapping_sub(0x8000);
        let angle_index = (((yaw_delta as i16) as i32 >> 5) & 0x7ff) as usize;
        self.start_yaw = self.yaw;
        self.start_pitch = self.pitch;
        // 0042e9f0 stores only 16-bit angle deltas. 0042f260 sign-extends them.
        self.delta_yaw = (yaw_delta.wrapping_sub(i32::from(self.yaw)) as i16) as i32;
        self.delta_pitch = (self.pitch.wrapping_neg()) as i32;
        self.start_position = self.position;
        self.delta_position = [
            sin(exe, angle_index)?.wrapping_mul(0x800)
                .wrapping_sub(self.position[0]).wrapping_add(focus_x),
            (-0xb00000_i32).wrapping_sub(self.position[1]),
            focus_z.wrapping_sub(cos(exe, angle_index)?.wrapping_mul(0x800))
                .wrapping_sub(self.position[2]),
        ];
        self.phase = 0x80;
        Ok(())
    }

    pub fn tick(&mut self, exe: &[u8]) -> Result<(), String> {
        if self.phase < 0x200 {
            let sine = sin(exe, (self.phase as usize) & 0x7ff)?;
            let scaled = sine >> 3;
            self.target_yaw = self.start_yaw.wrapping_add(
                (self.delta_yaw.wrapping_mul(sine) >> 15) as i16);
            self.target_pitch = self.start_pitch.wrapping_add(
                (self.delta_pitch.wrapping_mul(sine) >> 15) as i16);
            for axis in 0..3 {
                self.target_position[axis] = self.start_position[axis].wrapping_add(
                    (self.delta_position[axis] >> 12).wrapping_mul(scaled));
            }
            self.phase = self.phase.wrapping_add(0x20);
        }
        self.yaw = self.yaw.wrapping_add(
            ((i32::from(self.target_yaw) - i32::from(self.yaw)) >> 4) as i16);
        self.pitch = self.pitch.wrapping_add(
            ((i32::from(self.target_pitch) - i32::from(self.pitch)) >> 4) as i16);
        for axis in 0..3 {
            self.position[axis] = self.position[axis].wrapping_add(
                self.target_position[axis].wrapping_sub(self.position[axis]) >> 4);
        }
        Ok(())
    }
}
