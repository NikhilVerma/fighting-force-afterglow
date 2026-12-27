//! Stage vehicle callback from PC `FFORCE.EXE` at 0042bd70.
//!
//! This module owns the vehicle's integer motion and phase state. Collision
//! resolution, audio channel allocation, and enemy creation remain explicit
//! requests to the host rather than hidden game-world mutations.

use crate::pc_collision_math::{cos, sin};

pub const ACTOR_BYTES: usize = 0xf4;
pub const VEHICLE_KIND: i16 = 0x11;
pub const COLLISION_MODEL: u16 = 0x42;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehiclePhase {
    Driving,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleState {
    pub kind: i16,
    pub state_word: i32,
    pub counter: i32,
    pub animation_slot: i32,
    pub x: i32,
    pub z: i32,
    pub heading: i16,
    pub orientation_delta: i16,
    pub spring: i16,
    pub roll: i16,
    pub speed: i16,
    pub steering: i16,
    pub sound_channel_plus_one: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleCollisionProbe {
    pub model: u16,
    pub x: i32,
    pub z: i32,
    pub steering: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleSoundUpdate {
    pub channel: i32,
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleActions {
    /// Host must run original 00418cc0 + 00409210 before applying the next state.
    pub collision: VehicleCollisionProbe,
    /// Original 00442600(0x85, 0, 0x1900), at speed zero.
    pub start_loop: bool,
    /// Original 00442600(0x6f, 0xff, 0x1700), at speed 0xf0.
    pub passing_sound: bool,
    /// Host computes pan/volume with 00420ca0 and calls 00442740.
    pub update_loop: VehicleSoundUpdate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildRelease {
    pub kind: i16,
    pub local_x: i32,
    pub local_z: i32,
    pub heading_offset: i16,
    pub field_08: i32,
    pub mode: i32,
    pub increments_enemy_count: bool,
}

impl ChildRelease {
    const fn new(
        kind: i16,
        local_x: i32,
        local_z: i32,
        heading_offset: i16,
        field_08: i32,
        mode: i32,
        increments_enemy_count: bool,
    ) -> Self {
        Self {
            kind,
            local_x,
            local_z,
            heading_offset,
            field_08,
            mode,
            increments_enemy_count,
        }
    }

    /// Passenger release data authored by PC 0042bd70. Kept here so native
    /// content and the executable-boundary model share one release schedule.
    pub fn stopped_releases() -> impl Iterator<Item = (u16, Self)> {
        [13_u16, 16, 28, 31].into_iter().map(|counter| {
            (
                counter,
                Self::at_stopped_counter(i32::from(counter)).expect("source release counter"),
            )
        })
    }

    pub fn at_stopped_counter(counter: i32) -> Option<Self> {
        match counter {
            0x0d => Some(Self::new(5, 0x0050_0000, 0x0008_0000, 0x200, 1, 1, false)),
            0x10 => Some(Self::new(6, -0x0050_0000, 0x0008_0000, -0x200, 0, 2, true)),
            0x1c => Some(Self::new(7, 0x0050_0000, -0x0068_0000, 0x200, 1, 2, true)),
            0x1f => Some(Self::new(5, -0x0050_0000, -0x0068_0000, -0x200, 0, 2, true)),
            _ => None,
        }
    }

    /// Tail writes made by 0042bd70 after 0042cab0 and the 0x10d
    /// animation request. Target comes from 0042bbb0's nearest-player result.
    pub fn apply_child_tail(self, child: &mut [u8; ACTOR_BYTES], nearest_player: i32) {
        child[0x50..0x52].copy_from_slice(&25_i16.to_le_bytes());
        child[0xa0..0xa4].copy_from_slice(&0x00c7_13c0_u32.to_le_bytes());
        child[0xa4..0xa8].copy_from_slice(&self.mode.to_le_bytes());
        child[0xa8..0xac].copy_from_slice(&nearest_player.to_le_bytes());
        child[0xb8..0xbc].fill(0);
        child[0xbc..0xc0].fill(0);
    }

    /// Recover the seven arguments passed to original allocator 0042cab0.
    /// 00401170/004010f0/004014f0/004013f0/00401220 build a float matrix:
    /// yaw uses EXE sine/cosine table entries, and the 0x8000 pitch scales
    /// the transformed Z axis by 32767/32768. The final 00401220 uses x87
    /// float-to-int truncation; Rust's finite f32-to-i32 cast has that result.
    pub fn spawn_arguments(
        self,
        exe: &[u8],
        vehicle: VehicleState,
    ) -> Result<crate::pc_actor_spawn::SpawnArguments, String> {
        let angle = vehicle.heading as usize;
        let sine = sin(exe, angle)? as f32 * (1.0 / 32768.0);
        let cosine = cos(exe, angle)? as f32 * (1.0 / 32768.0);
        let pitch_scale = -(cos(exe, 1024)? as f32) * (1.0 / 32768.0);
        let local_x = self.local_x as f32;
        let local_z = self.local_z as f32;
        let x = (local_x * cosine + local_z * sine) as i32;
        let z = ((local_x * sine - local_z * cosine) * pitch_scale) as i32;
        Ok(crate::pc_actor_spawn::SpawnArguments {
            character_type: self.kind as i32,
            x_fixed: vehicle.x.wrapping_add(x),
            z_fixed: vehicle.z.wrapping_add(z),
            heading: ((vehicle.heading as i32 + self.heading_offset as i32) & 0x7ff) as i16,
            byte_75: 0,
            short_50: 0,
            field_08: self.field_08,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoppedActions {
    pub collision: VehicleCollisionProbe,
    pub ambient_sound_level: i32,
    /// Host rotates the local offset with original matrix functions and
    /// allocates/initializes the child with 0042cab0/0042d970/0042bbb0.
    pub release: Option<ChildRelease>,
    pub handoff: Option<VehicleHandoff>,
    /// On the fourth release, original 0042bd70 clears vehicle actor +0x75.
    pub clear_vehicle_byte_75: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageObjectRequest {
    pub model: u16,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Original 36-byte object offset +0x10; 16-bit turn units.
    pub rotation: i16,
    /// Original object offset +0x1e; used by model 0x42 only.
    pub sound_channel_plus_one: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleHandoff {
    /// Append both 36-byte object records at the current stage-object count.
    pub objects: [StageObjectRequest; 2],
    /// Original 0042bd70 appends two collision records; the first is built
    /// for model 0x42, while the second remains zero on this PC route.
    pub collision_record_count_delta: usize,
    pub stage_state_delta: i32,
}

fn i16_at(actor: &[u8], offset: usize) -> Result<i16, String> {
    let row = actor
        .get(offset..offset + 2)
        .ok_or("short vehicle actor row")?;
    Ok(i16::from_le_bytes([row[0], row[1]]))
}

fn i32_at(actor: &[u8], offset: usize) -> Result<i32, String> {
    let row = actor
        .get(offset..offset + 4)
        .ok_or("short vehicle actor row")?;
    Ok(i32::from_le_bytes([row[0], row[1], row[2], row[3]]))
}

impl VehicleState {
    pub fn from_actor(actor: &[u8]) -> Result<Self, String> {
        if i16_at(actor, 0x34)? != VEHICLE_KIND {
            return Err("actor is not PC type-17 stage vehicle".into());
        }
        Ok(Self {
            kind: i16_at(actor, 0x34)?,
            state_word: i32_at(actor, 0)?,
            counter: i32_at(actor, 4)?,
            animation_slot: i32_at(actor, 0x0c)?,
            x: i32_at(actor, 0x28)?,
            z: i32_at(actor, 0x30)?,
            heading: i16_at(actor, 0x38)?,
            orientation_delta: i16_at(actor, 0x36)?,
            spring: i16_at(actor, 0x3a)?,
            roll: i16_at(actor, 0x3c)?,
            speed: i16_at(actor, 0x4c)?,
            steering: i16_at(actor, 0x4e)?,
            sound_channel_plus_one: i32_at(actor, 0xd8)?,
        })
    }

    /// 0042bd70 writes X/Z before the transient 00409210 contact call.
    /// The host must expose this position to collision before writing the
    /// remaining callback state and handling any resulting contact.
    pub fn write_position(&self, actor: &mut [u8; ACTOR_BYTES]) {
        actor[0x28..0x2c].copy_from_slice(&self.x.to_le_bytes());
        actor[0x30..0x34].copy_from_slice(&self.z.to_le_bytes());
    }

    /// Write only the actor fields owned by 0042bd70, preserving unrelated
    /// animation, AI, collision, and rendering bytes in the 0xf4-byte row.
    pub fn write_actor(&self, actor: &mut [u8; ACTOR_BYTES]) {
        fn put_i16(actor: &mut [u8; ACTOR_BYTES], offset: usize, value: i16) {
            actor[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
        }
        fn put_i32(actor: &mut [u8; ACTOR_BYTES], offset: usize, value: i32) {
            actor[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        put_i16(actor, 0x34, self.kind);
        put_i32(actor, 0, self.state_word);
        put_i32(actor, 4, self.counter);
        put_i32(actor, 0x0c, self.animation_slot);
        put_i32(actor, 0x28, self.x);
        put_i32(actor, 0x30, self.z);
        put_i16(actor, 0x36, self.orientation_delta);
        put_i16(actor, 0x38, self.heading);
        put_i16(actor, 0x3a, self.spring);
        put_i16(actor, 0x3c, self.roll);
        put_i16(actor, 0x4c, self.speed);
        put_i16(actor, 0x4e, self.steering);
        put_i32(actor, 0xd8, self.sound_channel_plus_one);
    }

    pub fn phase(&self) -> VehiclePhase {
        if self.animation_slot == 0 {
            VehiclePhase::Stopped
        } else {
            VehiclePhase::Driving
        }
    }

    /// Stopped-phase tick through child releases and the counter-47 handoff.
    /// Collision, child allocation, and object insertion are host requests.
    pub fn tick_stopped(
        self,
        exe: &[u8],
        ambient_sound_level: i32,
    ) -> Result<(Self, StoppedActions), String> {
        if self.phase() != VehiclePhase::Stopped {
            return Err("vehicle is not in stopped phase".into());
        }
        if self.counter >= 47 {
            return Err("vehicle handoff already completed".into());
        }
        let mut next = self;
        let current_steer = 0x400usize;
        next.x = self
            .x
            .wrapping_add(sin(exe, current_steer)?.wrapping_mul(self.speed as i32) >> 1);
        next.z = self
            .z
            .wrapping_sub(cos(exe, current_steer)?.wrapping_mul(self.speed as i32) >> 1);
        let collision = VehicleCollisionProbe {
            model: COLLISION_MODEL,
            x: next.x,
            z: next.z,
            steering: 0x400,
        };
        let mut steering = 0x400i16;
        if steering != self.heading {
            steering -= 16;
        }
        if self.heading < 0x181 {
            if self.orientation_delta < 0 {
                next.orientation_delta = self.orientation_delta.wrapping_add(4);
            }
        } else {
            if self.orientation_delta > -0x20 {
                next.orientation_delta = self.orientation_delta.wrapping_sub(2);
            }
            next.spring = 0x600;
        }
        next.heading = self.heading.wrapping_add(next.orientation_delta);
        next.spring = next
            .spring
            .wrapping_add((-(next.spring as i32 + self.roll as i32) >> 3) as i16);
        next.roll = self.roll.wrapping_add(next.spring >> 2);
        if next.roll > 0x600 {
            next.roll = 0x600;
        }
        if next.roll < -0x600 {
            next.roll = -0x600;
        }
        next.speed = (self.speed as i32 - 8).max(0) as i16;
        let mut sound_level = ambient_sound_level;
        if next.speed == 0 {
            next.counter = self.counter.wrapping_add(1);
            if next.counter < 0x27 {
                if sound_level < 0x1c {
                    sound_level = sound_level.wrapping_add(1);
                }
            } else if sound_level > 0 {
                sound_level = sound_level.wrapping_sub(4);
            }
        }
        let release = if next.counter > 1 {
            ChildRelease::at_stopped_counter(next.counter)
        } else {
            None
        };
        let handoff = if next.counter == 47 {
            next.kind = -1;
            let object = |model, sound_channel_plus_one| StageObjectRequest {
                model,
                x: next.x,
                y: 0,
                z: next.z,
                rotation: next.heading.wrapping_mul(32),
                sound_channel_plus_one,
            };
            Some(VehicleHandoff {
                objects: [
                    object(0x42, next.sound_channel_plus_one as i16),
                    object(0x41, 0),
                ],
                collision_record_count_delta: 2,
                stage_state_delta: 1,
            })
        } else {
            None
        };
        next.steering = steering & 0x7ff;
        Ok((
            next,
            StoppedActions {
                collision,
                ambient_sound_level: sound_level,
                release,
                handoff,
                clear_vehicle_byte_75: next.counter == 31,
            },
        ))
    }

    /// One source-derived driving-phase tick. Original 00442600 returns its
    /// sound ID, so the first 0x85 call stores 0x86 at actor +0xd8. Contacts
    /// reported by the collision request require 00409210 translation.
    pub fn tick_driving(self, exe: &[u8]) -> Result<(Self, VehicleActions), String> {
        if self.phase() != VehiclePhase::Driving {
            return Err("vehicle stopped phase requires 0042bd70 spawn translation".into());
        }
        let mut next = self;
        let current_steer = self.steering as usize;
        let dx = sin(exe, current_steer)?.wrapping_mul(self.speed as i32) >> 1;
        let dz = cos(exe, current_steer)?.wrapping_mul(self.speed as i32) >> 1;
        next.x = self.x.wrapping_add(dx);
        next.z = self.z.wrapping_sub(dz);
        let collision = VehicleCollisionProbe {
            model: COLLISION_MODEL,
            x: next.x,
            z: next.z,
            steering: self.steering,
        };
        let mut next_steer = self.steering;
        if self.steering != self.heading {
            next_steer = next_steer.wrapping_sub(16);
        }
        if self.speed == 0 {
            next.sound_channel_plus_one = 0x86;
        }
        let actions = VehicleActions {
            collision,
            start_loop: self.speed == 0,
            passing_sound: self.speed == 0xf0,
            update_loop: VehicleSoundUpdate {
                channel: next.sound_channel_plus_one.wrapping_sub(1),
                x: next.x,
                z: next.z,
            },
        };
        if self.speed < 0x100 {
            next.speed = self.speed.wrapping_add(16);
        }
        if next.x < 0x0600_0000 {
            if self.heading == 0x400 {
                if next.z > -0x0600_0000 {
                    next.state_word = 1;
                    next.animation_slot = 0;
                    next.counter = 0;
                }
            } else {
                next.heading = ((self.heading as i32 - 0x20) & 0x7ff) as i16;
            }
        }
        next.steering = ((next_steer as i32) & 0x7ff) as i16;
        Ok((next, actions))
    }
}

/// Input fields read by original target selection `0042bbb0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetActor {
    pub kind: i16,
    pub health: i16,
    pub x: i32,
    pub z: i32,
    pub heading: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleTargets {
    /// Global 00c7871c, or -1 when no living player is available.
    pub nearest_player: i32,
    /// Global 00c6d120.
    pub player_distance: i32,
    /// Global 00c68a20. This has no corresponding actor index in the PC code.
    pub nearest_actor_distance: i32,
}

/// Source translation of `0042bbb0`, called after each child allocation.
/// `actors` are PC actor slots 0–7; `player_count` is global 00c745a0.
pub fn choose_vehicle_child_targets(
    exe: &[u8],
    actors: &[TargetActor; 8],
    player_count: usize,
    child_slot: usize,
) -> Result<VehicleTargets, String> {
    use crate::pc_collision_math::approximate_distance;
    if player_count > 2 || !(2..8).contains(&child_slot) {
        return Err("invalid PC actor slot or player count for 0042bbb0".into());
    }
    let child = actors[child_slot];
    let mut nearest_player = -1;
    let mut player_distance = i32::MAX;
    for (slot, player) in actors.iter().take(player_count).enumerate() {
        if player.health <= 0 {
            continue;
        }
        let distance = approximate_distance(child.x, child.z, player.x, player.z);
        if distance < player_distance {
            player_distance = distance;
            nearest_player = slot as i32;
        }
    }
    let forward_x = child
        .x
        .wrapping_add(sin(exe, child.heading as usize)?.wrapping_mul(0x100));
    let forward_z = child
        .z
        .wrapping_sub(cos(exe, child.heading as usize)?.wrapping_mul(0x100));
    let mut nearest_actor_distance = i32::MAX;
    for (slot, other) in actors.iter().enumerate().skip(2) {
        if slot == child_slot || other.kind == -1 || other.health <= 0 {
            continue;
        }
        let distance = approximate_distance(forward_x, forward_z, other.x, other.z);
        if distance < nearest_actor_distance {
            nearest_actor_distance = distance;
        }
    }
    Ok(VehicleTargets {
        nearest_player,
        player_distance,
        nearest_actor_distance,
    })
}
