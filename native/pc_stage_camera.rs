//! First-stage camera update in the order used by PC 00440d40/00407aa0.
//!
//! Stage progression supplies the result of its separately verified gate.
//! Camera state remains explicit so other levels can provide their own target
//! selection without changing the focus, target, or smoothing subsystems.

use crate::pc_camera::{
    CameraFocus, CameraRenderOffsets, CameraSmoothingState, CameraTargets, select_focus,
};
use crate::pc_camera_target::{CameraActor, TargetSelectionInput, select_target};
use crate::pc_collision_math::{enemy_angle_and_distance, sin};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageCameraPlayer {
    pub health: i16,
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageCameraFrame {
    pub players: [StageCameraPlayer; 2],
    pub player_count: usize,
    pub enemies: [CameraActor; 6],
    pub stage_state: i32,
    pub wave_lock: bool,
    /// Result of the original stage position gate, 00404140.
    pub wave_gate_open: bool,
    pub final_wave: bool,
    pub single_player_distance_flag: bool,
    pub pitch_override: i32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StageCameraState {
    pub focus: CameraFocus,
    pub smooth: CameraSmoothingState,
    pub targets: CameraTargets,
    pub nearby_mask: i32,
    pub nearby_hold: i32,
    pub last_angle_distance: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageCameraStep {
    /// 00440d40 copies this heading before the player movement update.
    pub movement_heading: i16,
    pub render_offsets: CameraRenderOffsets,
    /// The stage progression subsystem applies the actual object/map writes.
    pub wave_unlocked: bool,
}

impl StageCameraState {
    /// Stage-index-seven callback 00407fa0. The source camera focus is
    /// selected before this stage callback; 004043d0 supplies the common
    /// target and 00404200 smooths once after the state-specific X ceiling.
    pub fn tick_stage31(
        &mut self,
        exe: &[u8],
        frame: &StageCameraFrame,
    ) -> Result<StageCameraStep, String> {
        if !(1..=2).contains(&frame.player_count) {
            return Err("PC player count must be one or two".into());
        }
        let movement_heading = self.smooth.heading;
        let [p0, p1] = frame.players;
        self.focus = select_focus(
            self.focus,
            p0.health > 0,
            frame.player_count == 2 && p1.health > 0,
            p0.x,
            p0.z,
            p1.x,
            p1.z,
        );
        self.targets.heading = if frame.stage_state >= 5 {
            0x4000_i16.wrapping_sub(
                (self.focus.z.wrapping_add(0x0480_0000) >> 14) as i16,
            )
        } else if self.focus.x < 0x0750_0000 && frame.stage_state > 2 {
            0x4000_i16.wrapping_sub(
                (self.focus.z.wrapping_add(0x0480_0000) >> 12) as i16,
            )
        } else {
            let x_offset = self.focus.x.wrapping_sub(0x0f00_0000)
                .clamp(-0x0550_0000, 0x0550_0000);
            let heading = (x_offset.wrapping_neg() >> 12) as i16;
            heading.wrapping_sub(heading >> 2)
        };
        let selected = select_target(
            exe,
            &TargetSelectionInput {
                stage_index: 7,
                player_count: frame.player_count as i32,
                single_player_distance_flag: frame.single_player_distance_flag,
                focus_x: self.focus.x,
                focus_z: self.focus.z,
                focus_spread: self.focus.spread,
                heading: self.smooth.heading,
                first_player_x: p0.x,
                first_player_z: p0.z,
                actors: frame.enemies,
                nearby_mask: self.nearby_mask,
                nearby_hold: self.nearby_hold,
                pitch_override: frame.pitch_override,
                last_angle_distance: self.last_angle_distance,
            },
        )?;
        self.targets.x = match frame.stage_state {
            4 => selected.x.min(0x0643_0000),
            6 => selected.x.min(-0x0db0_0000),
            _ => selected.x,
        };
        self.targets.y = selected.y;
        self.targets.z = selected.z;
        self.targets.pitch = selected.pitch;
        self.nearby_mask = selected.nearby_mask;
        self.nearby_hold = selected.nearby_hold;
        self.last_angle_distance = selected.last_angle_distance;
        let render_offsets = self.smooth.step(self.targets);
        Ok(StageCameraStep {
            movement_heading,
            render_offsets,
            wave_unlocked: false,
        })
    }

    /// Stage-index-six callback 00407f30. Slot 2's positive health selects
    /// the angle from that actor to the focus and invokes the shared camera
    /// integrator twice; otherwise the scripted heading invokes it once.
    pub fn tick_stage22(
        &mut self,
        exe: &[u8],
        frame: &StageCameraFrame,
    ) -> Result<StageCameraStep, String> {
        if !(1..=2).contains(&frame.player_count) {
            return Err("PC player count must be one or two".into());
        }
        let movement_heading = self.smooth.heading;
        let [p0, p1] = frame.players;
        self.focus = select_focus(
            self.focus,
            p0.health > 0,
            frame.player_count == 2 && p1.health > 0,
            p0.x,
            p0.z,
            p1.x,
            p1.z,
        );
        let slot2 = frame.enemies[0];
        self.targets.heading = if slot2.health > 0 {
            enemy_angle_and_distance(
                exe,
                slot2.x >> 16,
                slot2.z >> 16,
                self.focus.x >> 16,
                self.focus.z >> 16,
            )?
            .angle_u16 as i16
        } else {
            (-0x0600_0000_i32).wrapping_sub(self.focus.x).wrapping_shr(14) as i16
        };
        let selected = select_target(
            exe,
            &TargetSelectionInput {
                stage_index: 6,
                player_count: frame.player_count as i32,
                single_player_distance_flag: frame.single_player_distance_flag,
                focus_x: self.focus.x,
                focus_z: self.focus.z,
                focus_spread: self.focus.spread,
                heading: self.smooth.heading,
                first_player_x: p0.x,
                first_player_z: p0.z,
                actors: frame.enemies,
                nearby_mask: self.nearby_mask,
                nearby_hold: self.nearby_hold,
                pitch_override: frame.pitch_override,
                last_angle_distance: self.last_angle_distance,
            },
        )?;
        self.targets.x = selected.x;
        self.targets.y = selected.y;
        self.targets.z = selected.z;
        self.targets.pitch = selected.pitch;
        self.nearby_mask = selected.nearby_mask;
        self.nearby_hold = selected.nearby_hold;
        self.last_angle_distance = selected.last_angle_distance;
        let mut render_offsets = self.smooth.step(self.targets);
        if slot2.health > 0 {
            render_offsets = self.smooth.step(self.targets);
        }
        Ok(StageCameraStep {
            movement_heading,
            render_offsets,
            wave_unlocked: false,
        })
    }

    /// Stage-index-five callback 00407e80. The camera normally turns from
    /// focus X, but aims at 00c7870c while a stage vehicle owns that pointer.
    /// The pointer is installed by 0041ef60/0041f2e0, not by player focus.
    pub fn tick_stage21(
        &mut self,
        exe: &[u8],
        frame: &StageCameraFrame,
        vehicle_target: Option<(i32, i32)>,
    ) -> Result<StageCameraStep, String> {
        if !(1..=2).contains(&frame.player_count) {
            return Err("PC player count must be one or two".into());
        }
        let movement_heading = self.smooth.heading;
        let [p0, p1] = frame.players;
        self.focus = select_focus(
            self.focus,
            p0.health > 0,
            frame.player_count == 2 && p1.health > 0,
            p0.x,
            p0.z,
            p1.x,
            p1.z,
        );
        let mut heading = (-0x0700_0000_i32)
            .wrapping_sub(self.focus.x)
            .wrapping_shr(13)
            .clamp(-0x3800, 0x3800) as i16;
        if let Some((vehicle_x, vehicle_z)) = vehicle_target {
            heading = enemy_angle_and_distance(
                exe,
                vehicle_x >> 16,
                vehicle_z >> 16,
                self.focus.x >> 16,
                self.focus.z >> 16,
            )?
            .angle_u16 as i16;
        }
        self.targets.heading = heading;
        let selected = select_target(
            exe,
            &TargetSelectionInput {
                stage_index: 5,
                player_count: frame.player_count as i32,
                single_player_distance_flag: frame.single_player_distance_flag,
                focus_x: self.focus.x,
                focus_z: self.focus.z,
                focus_spread: self.focus.spread,
                heading: self.smooth.heading,
                first_player_x: p0.x,
                first_player_z: p0.z,
                actors: frame.enemies,
                nearby_mask: self.nearby_mask,
                nearby_hold: self.nearby_hold,
                pitch_override: frame.pitch_override,
                last_angle_distance: self.last_angle_distance,
            },
        )?;
        self.targets.x = selected.x.max(-0x1180_0000);
        self.targets.y = selected.y;
        self.targets.z = selected.z;
        self.targets.pitch = if frame.stage_state == 3 && frame.wave_lock {
            0x400
        } else {
            selected.pitch
        };
        self.nearby_mask = selected.nearby_mask;
        self.nearby_hold = selected.nearby_hold;
        self.last_angle_distance = selected.last_angle_distance;
        let render_offsets = self.smooth.step(self.targets);
        Ok(StageCameraStep {
            movement_heading,
            render_offsets,
            wave_unlocked: false,
        })
    }

    /// Stage-index-four 00407cd0. 00432680 resets the timer and 00440d40
    /// increments it before this callback. The stage boss owns the targets
    /// during its timed camera phases; the common camera integrator still
    /// smooths every phase.
    pub fn tick_stage15(
        &mut self,
        exe: &[u8],
        frame: &StageCameraFrame,
        stage_timer: u64,
    ) -> Result<StageCameraStep, String> {
        if stage_timer == 0 {
            return Err("Stage 15 camera timer starts at one".into());
        }
        if !(1..=2).contains(&frame.player_count) {
            return Err("PC player count must be one or two".into());
        }
        let movement_heading = self.smooth.heading;
        let [p0, p1] = frame.players;
        self.focus = select_focus(
            self.focus,
            p0.health > 0,
            frame.player_count == 2 && p1.health > 0,
            p0.x,
            p0.z,
            p1.x,
            p1.z,
        );
        let selected = select_target(
            exe,
            &TargetSelectionInput {
                stage_index: 4,
                player_count: frame.player_count as i32,
                single_player_distance_flag: frame.single_player_distance_flag,
                focus_x: self.focus.x,
                focus_z: self.focus.z,
                focus_spread: self.focus.spread,
                heading: self.smooth.heading,
                first_player_x: p0.x,
                first_player_z: p0.z,
                actors: frame.enemies,
                nearby_mask: self.nearby_mask,
                nearby_hold: self.nearby_hold,
                pitch_override: frame.pitch_override,
                last_angle_distance: self.last_angle_distance,
            },
        )?;
        self.targets.x = selected.x;
        self.targets.y = selected.y;
        self.targets.z = selected.z;
        self.targets.heading = (self.focus.x.wrapping_neg() >> 12) as i16;
        self.targets.pitch = selected.pitch;
        self.nearby_mask = selected.nearby_mask;
        self.nearby_hold = selected.nearby_hold;
        self.last_angle_distance = selected.last_angle_distance;
        if (61..240).contains(&stage_timer) {
            self.targets.x = 0;
            self.targets.y = 0xff00_0000_u32 as i32;
            self.targets.z = 0x0900_0000;
            self.targets.pitch = -0x400;
        }
        if (240..630).contains(&stage_timer) {
            if stage_timer < 361 {
                self.targets.x = 0;
                self.targets.y = 0xfe00_0000_u32 as i32;
                self.targets.z = 0x0a00_0000;
            } else {
                self.targets.x = -0x0080_0000;
                self.targets.y = 0xfec0_0000_u32 as i32;
                self.targets.z = 0x0c00_0000;
                self.targets.pitch = 0x400;
            }
        }
        if stage_timer <= 659 {
            self.targets.heading = if stage_timer < 240 { 0 } else { 0x800 };
        } else {
            let clipped_z = self.targets.z.clamp(0x0680_0000, 0x09c0_0000);
            if clipped_z != self.targets.z {
                let excess = self.targets.z.wrapping_sub(clipped_z);
                let angle = ((self.targets.heading as u16 >> 5) & 0x7ff) as usize;
                self.targets.x = self
                    .targets
                    .x
                    .wrapping_add(sin(exe, angle)?.wrapping_mul(excess >> 15));
                self.targets.z = clipped_z;
            }
        }
        let render_offsets = self.smooth.step(self.targets);
        Ok(StageCameraStep {
            movement_heading,
            render_offsets,
            wave_unlocked: false,
        })
    }

    /// Stage-index-two callback 00407c70. The common focus selector has
    /// already run. This hall rotates the view from focus X and limits the
    /// target's negative Z before the shared smoothing step.
    pub fn tick_stage13(
        &mut self,
        exe: &[u8],
        frame: &StageCameraFrame,
    ) -> Result<StageCameraStep, String> {
        self.tick_enclosed_room(exe, frame, 2, -0x03c0_0000)
    }

    /// Stage-index-three callback 00407ca0 has the same focus/heading
    /// calculation as 00407c70, with a different negative-Z target floor.
    pub fn tick_stage14(
        &mut self,
        exe: &[u8],
        frame: &StageCameraFrame,
    ) -> Result<StageCameraStep, String> {
        self.tick_enclosed_room(exe, frame, 3, -0x05d0_0000)
    }

    fn tick_enclosed_room(
        &mut self,
        exe: &[u8],
        frame: &StageCameraFrame,
        stage_index: i32,
        target_z_floor: i32,
    ) -> Result<StageCameraStep, String> {
        if !(1..=2).contains(&frame.player_count) {
            return Err("PC player count must be one or two".into());
        }
        let movement_heading = self.smooth.heading;
        let [p0, p1] = frame.players;
        self.focus = select_focus(
            self.focus,
            p0.health > 0,
            frame.player_count == 2 && p1.health > 0,
            p0.x,
            p0.z,
            p1.x,
            p1.z,
        );
        self.targets.heading = self.focus.x.wrapping_neg().wrapping_shr(12) as i16;
        let selected = select_target(
            exe,
            &TargetSelectionInput {
                stage_index,
                player_count: frame.player_count as i32,
                single_player_distance_flag: frame.single_player_distance_flag,
                focus_x: self.focus.x,
                focus_z: self.focus.z,
                focus_spread: self.focus.spread,
                heading: self.smooth.heading,
                first_player_x: p0.x,
                first_player_z: p0.z,
                actors: frame.enemies,
                nearby_mask: self.nearby_mask,
                nearby_hold: self.nearby_hold,
                pitch_override: frame.pitch_override,
                last_angle_distance: self.last_angle_distance,
            },
        )?;
        self.targets.x = selected.x;
        self.targets.y = selected.y;
        self.targets.z = selected.z.max(target_z_floor);
        self.targets.pitch = selected.pitch;
        self.nearby_mask = selected.nearby_mask;
        self.nearby_hold = selected.nearby_hold;
        self.last_angle_distance = selected.last_angle_distance;
        let render_offsets = self.smooth.step(self.targets);
        Ok(StageCameraStep {
            movement_heading,
            render_offsets,
            wave_unlocked: false,
        })
    }

    /// Stage-index-one callback 00407bf0. The common focus selector 004042f0
    /// runs first; 004043d0 chooses height, depth and pitch; 00404200 smooths.
    pub fn tick_stage12(
        &mut self,
        exe: &[u8],
        frame: &StageCameraFrame,
    ) -> Result<StageCameraStep, String> {
        if !(1..=2).contains(&frame.player_count) {
            return Err("PC player count must be one or two".into());
        }
        let movement_heading = self.smooth.heading;
        let [p0, p1] = frame.players;
        self.focus = select_focus(
            self.focus,
            p0.health > 0,
            frame.player_count == 2 && p1.health > 0,
            p0.x,
            p0.z,
            p1.x,
            p1.z,
        );
        let aim_z = if frame.player_count == 2 {
            0x100
        } else {
            0x300
        };
        let angle =
            enemy_angle_and_distance(exe, 0, aim_z, self.focus.x >> 16, self.focus.z >> 16)?;
        self.targets.heading = (angle.angle_u16 as i16).wrapping_sub(i16::MIN);
        self.last_angle_distance = angle.approximate_distance;
        let selected = select_target(
            exe,
            &TargetSelectionInput {
                stage_index: 1,
                player_count: frame.player_count as i32,
                single_player_distance_flag: frame.single_player_distance_flag,
                focus_x: self.focus.x,
                focus_z: self.focus.z,
                focus_spread: self.focus.spread,
                heading: self.smooth.heading,
                first_player_x: p0.x,
                first_player_z: p0.z,
                actors: frame.enemies,
                nearby_mask: self.nearby_mask,
                nearby_hold: self.nearby_hold,
                pitch_override: frame.pitch_override,
                last_angle_distance: self.last_angle_distance,
            },
        )?;
        self.targets.x = selected.x.clamp(-0x0200_0000, 0x0200_0000);
        self.targets.y = selected.y;
        self.targets.z = selected.z;
        self.targets.pitch = selected.pitch;
        self.nearby_mask = selected.nearby_mask;
        self.nearby_hold = selected.nearby_hold;
        self.last_angle_distance = selected.last_angle_distance;
        let render_offsets = self.smooth.step(self.targets);
        Ok(StageCameraStep {
            movement_heading,
            render_offsets,
            wave_unlocked: false,
        })
    }

    pub fn tick_stage11(
        &mut self,
        exe: &[u8],
        frame: &StageCameraFrame,
    ) -> Result<StageCameraStep, String> {
        if !(1..=2).contains(&frame.player_count) {
            return Err("PC player count must be one or two".into());
        }
        let movement_heading = self.smooth.heading;
        let p0 = frame.players[0];
        let p1 = frame.players[1];
        self.focus = select_focus(
            self.focus,
            p0.health > 0,
            frame.player_count == 2 && p1.health > 0,
            p0.x,
            p0.z,
            p1.x,
            p1.z,
        );

        // 00407aa0 chooses its aim from the current stage state before the
        // wave transition. Its first branch uses player zero's Z even when
        // the focus came from player one.
        let (aim_x, aim_z) = match frame.stage_state {
            0 => (
                0x8c0,
                (-0x0a80_0000_i32).wrapping_sub(p0.z).wrapping_mul(2) >> 16,
            ),
            1 => (0x100, 0xd40),
            2 => (0x100, -0x700),
            _ if frame.final_wave => (0x80, 0xd40),
            _ => (0, -0x180),
        };
        let angle =
            enemy_angle_and_distance(exe, aim_x, aim_z, self.focus.x >> 16, self.focus.z >> 16)?;
        self.targets.heading = angle.angle_u16 as i16;
        self.last_angle_distance = angle.approximate_distance;

        let selected = select_target(
            exe,
            &TargetSelectionInput {
                stage_index: 0,
                player_count: frame.player_count as i32,
                single_player_distance_flag: frame.single_player_distance_flag,
                focus_x: self.focus.x,
                focus_z: self.focus.z,
                focus_spread: self.focus.spread,
                heading: self.smooth.heading,
                first_player_x: p0.x,
                first_player_z: p0.z,
                actors: frame.enemies,
                nearby_mask: self.nearby_mask,
                nearby_hold: self.nearby_hold,
                pitch_override: frame.pitch_override,
                last_angle_distance: self.last_angle_distance,
            },
        )?;
        self.targets.x = selected.x;
        self.targets.y = selected.y;
        self.targets.z = selected.z;
        self.targets.pitch = selected.pitch;
        self.nearby_mask = selected.nearby_mask;
        self.nearby_hold = selected.nearby_hold;
        self.last_angle_distance = selected.last_angle_distance;

        // State one selects its target before the progression gate, then
        // reaches the same integrator as every other stage state.
        let wave_unlocked = frame.stage_state == 1 && frame.wave_lock && frame.wave_gate_open;
        let render_offsets = self.smooth.step(self.targets);
        Ok(StageCameraStep {
            movement_heading,
            render_offsets,
            wave_unlocked,
        })
    }
}
