//! Camera-relative digital movement and source-derived actor turning.
use bevy::prelude::*;
use super::player_proximity::{self, NearbyActor};
use super::world_collision::FixedPoint;
use fighting_force_pc_core::pc_player_carried_action::{self, CarriedFacing};
use fighting_force_pc_core::pc_player_facing::{digital_input_angle, face_target_angle};

/// Match the PC controller's low-nibble direction bits for WASD.
fn digital_word(direction: Vec2) -> u32 {
    u32::from(direction.y > 0.0)
        | (u32::from(direction.y < 0.0) << 1)
        | (u32::from(direction.x < 0.0) << 2)
        | (u32::from(direction.x > 0.0) << 3)
}

#[derive(Component, Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerHeading {
    pub index: u16,
    desired: i16,
}

impl PlayerHeading {
    pub fn contact_state(&self) -> (i16, i16) { (self.index as i16, self.desired) }

    /// Direct heading writes from shared PC contact boundaries.
    pub fn apply_contact(&mut self, heading: i16, desired: i16) {
        self.index = heading as u16;
        self.desired = desired;
    }

    pub fn new(index: u16) -> Self {
        // The original Stage 11 frame-one actor has heading 512 and
        // desired angle 0x4000 at +0x3e; retain that relationship.
        Self { index, desired: index.wrapping_mul(32) as i16 }
    }

    /// WASD is in screen directions. The PC's digital facing angles are
    /// camera-relative; this converts those eight directions to its signed
    /// angle before applying the verified bounded turn.
    pub fn advance(&mut self, direction: Vec2, camera_yaw: i16, base_slot: i32) -> bool {
        if direction == Vec2::ZERO {
            return false;
        }
        let input_angle = digital_input_angle(digital_word(direction))
            .expect("nonzero WASD direction has a PC digital angle");
        let facing = face_target_angle(
            base_slot,
            input_angle.wrapping_add(camera_yaw),
            self.index,
            self.desired,
        );
        self.index = facing.heading;
        self.desired = facing.desired_heading;
        facing.reverse
    }

    /// Optional remaster control: face the pressed camera-relative direction
    /// immediately instead of waiting for the PC's bounded turn animation.
    pub fn snap_camera_relative(&mut self, direction: Vec2, camera_yaw: i16) {
        if direction == Vec2::ZERO { return; }
        let input_angle = digital_input_angle(digital_word(direction))
            .expect("nonzero WASD direction has a PC digital angle");
        self.desired = input_angle.wrapping_add(camera_yaw);
        self.index = ((self.desired as u16) >> 5) & 0x7ff;
    }

    /// The pre-turn input flags used by Hawk's carried-actor branch.
    pub fn carried_facing(&self, direction: Vec2, camera_yaw: i16) -> CarriedFacing {
        pc_player_carried_action::carried_facing(
            digital_word(direction), camera_yaw, self.index,
        )
    }

    /// Early JUMP1 frames retain the previous desired heading in 0044e970.
    pub fn advance_early_jump(&mut self) {
        let facing = face_target_angle(0x9e, self.desired, self.index, self.desired);
        self.index = facing.heading;
    }

    /// PC 0044f273 writes the digital turn before 0042b9a0 measures the
    /// nearby actor and 0044f357 applies the resulting aim correction.
    pub fn advance_with_proximity(
        &mut self,
        direction: Vec2,
        camera_yaw: i16,
        base_slot: i32,
        position: FixedPoint,
        actors: impl IntoIterator<Item = NearbyActor>,
    ) {
        self.advance(direction, camera_yaw, base_slot);
        let nearby = player_proximity::direction_to_nearby_actor(
            position,
            self.index,
            actors,
            false,
        );
        self.index = player_proximity::aim_heading(self.index, nearby);
    }

    pub fn finish_reverse_turn(&mut self) {
        self.index ^= 0x400;
        self.desired = self.index.wrapping_shl(5) as i16;
    }
}


