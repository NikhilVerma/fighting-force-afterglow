//! Motion and deployment decisions from PC0040d2c0/0040d4d0.
//! Audio voices and actor creation are host-owned effects, not hidden state.
use crate::{
    pc_collision_math::{self, enemy_angle_and_distance},
    pc_hover_bike_spawn::HoverBikeSpawn,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightPhase {
    Approaching,
    Departing,
    Removed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoverBikeFlight {
    pub base_model: i32,
    pub phase: FlightPhase,
    pub position: [i32; 3],
    pub heading: i16,
    pub pitch: i16,
    pub bank: i16,
    pub approach_target: [i16; 2],
    pub departure_target: [i16; 2],
    pub bob_phase: u16,
}
impl From<HoverBikeSpawn> for HoverBikeFlight {
    fn from(spawn: HoverBikeSpawn) -> Self {
        Self {
            base_model: spawn.model,
            phase: FlightPhase::Approaching,
            position: spawn.position,
            heading: spawn.heading,
            pitch: 0,
            bank: 0,
            approach_target: spawn.approach_target,
            departure_target: spawn.departure_target,
            bob_phase: spawn.bob_phase,
        }
    }
}
impl HoverBikeFlight {
    pub fn model(&self) -> i32 {
        match self.phase {
            FlightPhase::Approaching => self.base_model,
            FlightPhase::Departing => self.base_model + 1,
            FlightPhase::Removed => -1,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiderPose {
    Deploying { next_frame: i32 },
    OtherAnimation,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiderDeployment {
    pub actor_type: u16,
    pub position: [i32; 2],
    pub heading_index: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlightEffects {
    pub approach_distance: i32,
    pub steering_distance: i32,
    pub deploy: Option<RiderDeployment>,
    pub retired: bool,
    /// A deployed rider releases the scripted-object wave lock.
    pub unlock_script: bool,
    pub rider_position: Option<[i32; 2]>,
}
pub fn advance(
    exe: &[u8],
    flight: &mut HoverBikeFlight,
    tick: i32,
    rider: Option<RiderPose>,
) -> Result<FlightEffects, String> {
    if flight.phase == FlightPhase::Removed {
        return Ok(FlightEffects::default());
    }
    let departing = flight.phase == FlightPhase::Departing;
    let approach = enemy_angle_and_distance(
        exe,
        flight.position[0] >> 16,
        flight.position[2] >> 16,
        i32::from(flight.approach_target[0]),
        i32::from(flight.approach_target[1]),
    )?;
    let phase_index = (i32::from(flight.bob_phase)
        .wrapping_add(tick)
        .wrapping_shl(4) as usize)
        & 0x7ff;
    flight.position[1] = ((pc_collision_math::sin(exe, phase_index)?
        .wrapping_mul(approach.approximate_distance)
        >> 4)
        .wrapping_sub(approach.approximate_distance.wrapping_mul(0x4400)))
    .min(-0xa80000);
    let steering = if departing {
        enemy_angle_and_distance(
            exe,
            flight.position[0] >> 16,
            flight.position[2] >> 16,
            i32::from(flight.departure_target[0]),
            i32::from(flight.departure_target[1]),
        )?
    } else {
        approach
    };
    let delta =
        (steering.angle_u16.wrapping_sub(flight.heading as u16) as i16).clamp(-0x2000, 0x2000);
    flight.bank = flight
        .bank
        .wrapping_sub(((i32::from(delta) + i32::from(flight.bank)) >> 4) as i16);
    flight.heading = flight.heading.wrapping_sub(flight.bank >> 4);
    let acceleration = steering.approximate_distance.wrapping_sub(0x400).min(0x400);
    flight.pitch = flight
        .pitch
        .wrapping_add(((acceleration.wrapping_mul(2) - i32::from(flight.pitch)) >> 5) as i16);
    let speed =
        pc_collision_math::sin(exe, ((i32::from(flight.pitch) >> 2) & 0x7ff) as usize)? >> 8;
    let heading = ((i32::from(flight.heading) >> 5) & 0x7ff) as usize;
    flight.position[0] =
        flight.position[0].wrapping_add(pc_collision_math::sin(exe, heading)?.wrapping_mul(speed));
    flight.position[2] =
        flight.position[2].wrapping_sub(pc_collision_math::cos(exe, heading)?.wrapping_mul(speed));
    let mut effects = FlightEffects {
        approach_distance: approach.approximate_distance,
        steering_distance: steering.approximate_distance,
        ..Default::default()
    };
    if departing {
        if steering.approximate_distance < 0x400 {
            flight.phase = FlightPhase::Removed;
            effects.retired = true;
        }
        // Original performs this attachment even on the retirement callback.
        if matches!(rider, Some(RiderPose::Deploying { next_frame }) if next_frame < 12 && next_frame != -1)
        {
            effects.rider_position = Some([flight.position[0], flight.position[2]]);
        }
    } else if approach.approximate_distance < 0x300 {
        flight.phase = FlightPhase::Departing;
        effects.unlock_script = true;
        effects.deploy = Some(RiderDeployment {
            actor_type: 47,
            position: [flight.position[0], flight.position[2]],
            heading_index: ((i32::from(flight.heading) >> 5).wrapping_sub(0x200) & 0x7ff) as u16,
        });
    }
    Ok(effects)
}
