//! Stage vehicle motion and child-release timing. The Bevy host owns an
//! ordinary vehicle state; fixed position math stays inside this subsystem.
use super::motion_math::MotionMath;
use bevy::prelude::*;

const FIXED_PER_METRE: f64 = 256.0 * 65536.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VehiclePhase {
    Driving,
    Stopped,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleMotion {
    x_fixed: i32,
    z_fixed: i32,
    pub heading: u16,
    steering: u16,
    speed: i16,
    orientation_delta: i16,
    spring: i16,
    roll: i16,
    stop_counter: u16,
    pub phase: VehiclePhase,
}

#[derive(Clone, Copy, Debug)]
pub struct VehicleTick {
    pub position: Vec2,
    pub release_counter: Option<u16>,
    pub handoff: bool,
}

impl VehicleMotion {
    ///42CAB0/42BD70 type17 uses these words as controller mode/counter,
    ///not as a humanoid animation.43B000 excludes this kind from late decode.
    pub(crate) fn source_action_clock(&self)->(i32,i32){
        match self.phase{VehiclePhase::Driving=>(-1,-1),VehiclePhase::Stopped=>(0,i32::from(self.stop_counter))}
    }

    pub fn new(position: Vec2, heading: u16) -> Self {
        Self {
            x_fixed: (f64::from(position.x) * FIXED_PER_METRE).round() as i32,
            z_fixed: (f64::from(position.y) * FIXED_PER_METRE).round() as i32,
            heading,
            steering: 0,
            speed: 0,
            orientation_delta: 0,
            spring: 0,
            roll: 0,
            stop_counter: 0,
            phase: VehiclePhase::Driving,
        }
    }

    pub fn position(self) -> Vec2 {
        Vec2::new(
            (f64::from(self.x_fixed) / FIXED_PER_METRE) as f32,
            (f64::from(self.z_fixed) / FIXED_PER_METRE) as f32,
        )
    }

    pub fn fixed_position(self) -> [i32; 2] {
        [self.x_fixed, self.z_fixed]
    }

    /// A release is positioned from the moving vehicle, not a saved world
    /// coordinate. The local offsets and heading turn belong to stage data.
    pub fn child_pose(
        self,
        motion: &MotionMath,
        local_fixed: [i32; 2],
        heading_offset: i16,
    ) -> (Vec2, u16) {
        let (sine, cosine) = motion.sine_cosine(self.heading);
        let sine = sine as f32 * (1.0 / 32768.0);
        let cosine = cosine as f32 * (1.0 / 32768.0);
        let pitch_scale = -motion.sine_cosine(1024).1 as f32 / 32768.0;
        let local_x = local_fixed[0] as f32;
        let local_z = local_fixed[1] as f32;
        let dx = (local_x * cosine + local_z * sine) as i32;
        let dz = ((local_x * sine - local_z * cosine) * pitch_scale) as i32;
        let child_x = self.x_fixed.wrapping_add(dx);
        let child_z = self.z_fixed.wrapping_add(dz);
        (
            Vec2::new(
                (f64::from(child_x) / FIXED_PER_METRE) as f32,
                (f64::from(child_z) / FIXED_PER_METRE) as f32,
            ),
            ((i32::from(self.heading) + i32::from(heading_offset)) & 0x7ff) as u16,
        )
    }

    /// One 0042bd70 callback, expressed as game-state transitions. The
    /// returned events let Bevy create actors and stage objects separately.
    pub fn advance(&mut self, motion: &MotionMath) -> VehicleTick {
        match self.phase {
            VehiclePhase::Driving => self.advance_driving(motion),
            VehiclePhase::Stopped => self.advance_stopped(motion),
        }
    }

    fn advance_driving(&mut self, motion: &MotionMath) -> VehicleTick {
        let (sine, cosine) = motion.sine_cosine(self.steering);
        self.x_fixed = self
            .x_fixed
            .wrapping_add(sine.wrapping_mul(i32::from(self.speed)) >> 1);
        self.z_fixed = self
            .z_fixed
            .wrapping_sub(cosine.wrapping_mul(i32::from(self.speed)) >> 1);
        if self.steering != self.heading {
            self.steering = self.steering.wrapping_sub(16) & 0x7ff;
        }
        if self.speed < 0x100 {
            self.speed += 16;
        }
        if self.x_fixed < 0x0600_0000 {
            if self.heading == 0x400 {
                if self.z_fixed > -0x0600_0000 {
                    self.phase = VehiclePhase::Stopped;
                    self.stop_counter = 0;
                }
            } else {
                self.heading = self.heading.wrapping_sub(32) & 0x7ff;
            }
        }
        VehicleTick {
            position: self.position(),
            release_counter: None,
            handoff: false,
        }
    }

    fn advance_stopped(&mut self, motion: &MotionMath) -> VehicleTick {
        let (sine, cosine) = motion.sine_cosine(0x400);
        self.x_fixed = self
            .x_fixed
            .wrapping_add(sine.wrapping_mul(i32::from(self.speed)) >> 1);
        self.z_fixed = self
            .z_fixed
            .wrapping_sub(cosine.wrapping_mul(i32::from(self.speed)) >> 1);
        self.steering = if self.heading == 0x400 { 0x400 } else { 0x3f0 };
        if self.heading < 0x181 {
            if self.orientation_delta < 0 {
                self.orientation_delta = self.orientation_delta.wrapping_add(4);
            }
        } else {
            if self.orientation_delta > -0x20 {
                self.orientation_delta = self.orientation_delta.wrapping_sub(2);
            }
            self.spring = 0x600;
        }
        self.heading = self.heading.wrapping_add_signed(self.orientation_delta) & 0x7ff;
        self.spring = self
            .spring
            .wrapping_add((-(i32::from(self.spring) + i32::from(self.roll)) >> 3) as i16);
        self.roll = self
            .roll
            .wrapping_add(self.spring >> 2)
            .clamp(-0x600, 0x600);
        self.speed = (self.speed - 8).max(0);
        if self.speed == 0 {
            self.stop_counter += 1;
        }
        VehicleTick {
            position: self.position(),
            release_counter: [13, 16, 28, 31]
                .contains(&self.stop_counter)
                .then_some(self.stop_counter),
            handoff: self.stop_counter == 47,
        }
    }
}
