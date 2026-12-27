//! Flight and truck retirement in00409750; audio and actor contacts are
//! caller-owned boundaries. Response state is shared by the scripted sequence.
use crate::{
    pc_collision_math::{cos, enemy_angle_and_distance, sin},
    pc_scene_static_initializer::SourceSceneObject,
    pc_scripted_sequence::ScriptedSequenceState,
};
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FlightResponse {
    pub altitude: i32,
    pub yaw: i16,
}

/// The source collision array's object association, represented without pointers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScriptObjectCollision {
    pub object_index: usize,
    pub collision_gate: i16,
}

///00409750's prelude runs before loop audio and flight. Retire the retained
///truck and its first collision entry when the shared timer reaches one.
pub fn retire_army_truck(
    objects: &mut [SourceSceneObject],
    collisions: &mut [ScriptObjectCollision],
    truck: Option<usize>,
    sequence: &ScriptedSequenceState,
    stage_index: i32,
) -> Result<Option<usize>, String> {
    if stage_index != 15 || sequence.stage_phase != 2 || sequence.timer != 1 {
        return Ok(None);
    }
    let truck = truck.ok_or("sequence truck retirement requires a registered object")?;
    if truck >= objects.len() {
        return Err("sequence truck index is outside object collection".into());
    }
    let collision = collisions
        .iter()
        .position(|row| row.object_index == truck)
        .ok_or("sequence truck has no registered collision")?;
    objects[truck].model_id = 55;
    collisions[collision].collision_gate = 0;
    Ok(Some(collision))
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlightCollisionRequest {
    pub enabled: bool,
    /// Source collision/contact callback runs at this pre-movement pose.
    pub pose: SourceSceneObject,
}
impl FlightCollisionRequest {
    /// Bind the pre-movement pose and loaded collision extents to the shared
    ///00409210 owner. The native caller dispatches this before committing flight.
    pub fn actor_footprint(
        &self,
        half_extent: [i16; 2],
    ) -> Option<crate::pc_vehicle_contact::VehicleFootprint> {
        self.enabled
            .then_some(crate::pc_vehicle_contact::VehicleFootprint {
                position: [self.pose.position.x, self.pose.position.z],
                heading: self.pose.orientation.yaw as i16,
                half_extent,
            })
    }
}
pub fn advance(
    exe: &[u8],
    object: &mut SourceSceneObject,
    sequence: &mut ScriptedSequenceState,
    response: &mut FlightResponse,
    stage_index: i32,
) -> Result<Option<FlightCollisionRequest>, String> {
    if object.initializer.at_1c == 0 && sequence.flight_parameter == 0 {
        return Ok(None);
    }
    let collision = FlightCollisionRequest {
        enabled: object.position.y > -0x00c0_0000,
        pose: *object,
    };
    let angle = enemy_angle_and_distance(
        exe,
        object.position.x >> 16,
        object.position.z >> 16,
        i32::from(sequence.flight_target[0]),
        i32::from(sequence.flight_target[1]),
    )?;
    let mut yaw = object.orientation.yaw as i16;
    let mut pitch = object.orientation.pitch as i16;
    let mut roll = object.orientation.roll as i16;
    let coarse = pitch >> 8;
    let coarse = if coarse == -1 { 0 } else { coarse };
    let aligned = 0x3800 < yaw && yaw < 0x4800;
    let altitude_target: i32 = if angle.approximate_distance < 0x900 && coarse == 0 {
        if aligned {
            0
        } else {
            -0x0180_0000
        }
    } else {
        -0x0300_0000
    };
    response.altitude = response.altitude.wrapping_add(
        altitude_target
            .wrapping_sub(response.altitude)
            .wrapping_sub(object.position.y)
            >> 4,
    );
    object.position.y = object
        .position
        .y
        .wrapping_add(response.altitude.wrapping_add(16) >> 5);
    if object.position.y <= -0x0280_0000 {
        let delta = (angle.angle_u16 as i16)
            .wrapping_sub(yaw)
            .clamp(-0x2000, 0x2000);
        roll = roll.wrapping_sub(((i32::from(delta) + i32::from(roll)) >> 4) as i16);
        yaw = yaw.wrapping_sub(roll >> 4);
        let desired = angle.approximate_distance.wrapping_sub(0x800).min(0x800);
        pitch = pitch.wrapping_add(((desired - i32::from(pitch)) >> 5) as i16);
        let speed = sin(exe, ((i32::from(pitch) >> 2) & 0x7ff) as usize)? >> 8;
        let direction = ((i32::from(yaw) >> 5) & 0x7ff) as usize;
        object.position.x = object
            .position
            .x
            .wrapping_add(sin(exe, direction)?.wrapping_mul(speed));
        object.position.z = object
            .position
            .z
            .wrapping_sub(cos(exe, direction)?.wrapping_mul(speed));
    } else {
        if angle.approximate_distance < 0x900 && aligned {
            if object.position.y >> 16 == -1 {
                sequence.pitch_override = 0;
                object.initializer.at_1c = 0;
                if stage_index != 18 || object.position.x > -0x1900_0000 {
                    sequence.script_locked = false;
                }
                if sequence.flight_parameter > 0 {
                    sequence.flight_parameter -= 1;
                    if sequence.flight_parameter == 0 && stage_index == 18 {
                        sequence.flight_target = [-0x1f38, 0x640];
                        sequence.active = false;
                        object.initializer.at_1c = 1;
                    }
                }
            }
        } else {
            roll = roll.wrapping_sub(roll >> 4);
            pitch = pitch.wrapping_sub(pitch >> 4);
        }
        response.yaw = response
            .yaw
            .wrapping_add(((0x4000 - i32::from(response.yaw) - i32::from(yaw)) >> 4) as i16);
        yaw = yaw.wrapping_add(((i32::from(response.yaw) + 16) >> 5) as i16);
    }
    sequence.camera_point = [object.position.x >> 16, object.position.z >> 16];
    object.orientation.yaw = yaw as u16;
    object.orientation.pitch = pitch as u16;
    object.orientation.roll = roll as u16;
    Ok(Some(collision))
}
