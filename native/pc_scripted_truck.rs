//! Scripted truck motion from PC 00406730 and 00406980.
//! Particle generation and actor contacts are ordered requests for the host.
use crate::{
    pc_collision_math::{cos, sin},
    pc_scene_static_initializer::SourceSceneObject,
    pc_scripted_sequence::ScriptedSequenceState,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TruckStep {
    /// Emit the source's eight pairs of braking particles at the updated pose.
    /// The consumer must retain the original RNG order before actor contacts.
    pub braking_dust: bool,
    pub stopped: bool,
    /// 00409210 runs after movement, braking and dust, using this pose.
    pub contact_pose: Option<SourceSceneObject>,
}

pub fn advance_departure(
    exe: &[u8],
    object: &mut SourceSceneObject,
    sequence: &mut ScriptedSequenceState,
) -> Result<TruckStep, String> {
    let mut result = TruckStep::default();
    if object.initializer.at_1a != 0 {
        let turn_rate = object.initializer.at_1c;
        let mut heading = (object.orientation.yaw as i16).wrapping_add(turn_rate);
        if turn_rate < 100 {
            object.initializer.at_1c = turn_rate.wrapping_add(25);
        }
        let speed = object.initializer.at_18;
        move_forward(exe, object, heading, speed)?;
        if object.position.z <= -0x1220_0000 {
            let braking_speed = speed.wrapping_sub(5);
            object.initializer.at_18 = braking_speed.max(0);
            if braking_speed < 0 {
                object.initializer.at_1a = 0;
                sequence.script_locked = false;
                result.stopped = true;
            }
            heading = heading.wrapping_add(0x17c);
            result.braking_dust = true;
        } else if speed < 120 {
            object.initializer.at_18 = speed.wrapping_add(4);
        }
        object.orientation.yaw = heading as u16;
        sequence.camera_point = [object.position.x >> 16, object.position.z >> 16];
    }
    if object.initializer.at_18 != 0 {
        result.contact_pose = Some(*object);
    }
    Ok(result)
}

pub fn advance_wreck(exe: &[u8], object: &mut SourceSceneObject) -> Result<(), String> {
    let speed = object.initializer.at_18;
    move_forward(exe, object, object.orientation.yaw as i16, speed)?;
    object.initializer.at_18 = speed.wrapping_sub(8).max(0);
    Ok(())
}

fn move_forward(
    exe: &[u8],
    object: &mut SourceSceneObject,
    heading: i16,
    speed: i16,
) -> Result<(), String> {
    let direction = ((i32::from(heading) >> 5) & 0x7ff) as usize;
    let dx = sin(exe, direction)?.wrapping_mul(i32::from(speed));
    let dz = cos(exe, direction)?.wrapping_mul(i32::from(speed));
    object.position.x = object.position.x.wrapping_add(dx);
    object.position.z = object.position.z.wrapping_sub(dz);
    Ok(())
}

/// Consume the shared stream and pool at the braking request boundary, before
/// actor contacts. Even a full pool consumes the two point draws per request.
pub fn spawn_braking_dust(
    exe: &[u8],
    object: &SourceSceneObject,
    pool: &mut [[u8; crate::pc_vehicle_body_transition::EFFECT_BYTES];
             crate::pc_vehicle_body_transition::EFFECT_SLOTS],
    source: &mut dyn crate::pc_rng_stream::RandomWordSource,
) -> Result<Vec<Option<usize>>, String> {
    use crate::{
        pc_car_transition_effects::transformed_point,
        pc_rng_stream::DrawSource,
        pc_scene_matrix::SceneMatrix,
        pc_vehicle_body_transition::{first_free_model_effect, write_model_367_effect},
    };
    let mut matrix = SceneMatrix::identity();
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    matrix
        .rotate_y(exe, i32::from(object.orientation.yaw as i16))
        .map_err(str::to_owned)?;
    let mut slots = Vec::with_capacity(16);
    for _ in 0..8 {
        for right in [false, true] {
            let local_x = if right { -0x00c8_0000 } else { 0x00c8_0000 };
            let point = transformed_point(&matrix, [local_x, 0, -0x0145_0000]);
            let base = source.draw(if right {
                DrawSource::TruckDustRightVariantBase
            } else {
                DrawSource::TruckDustLeftVariantBase
            })?;
            let height = source.draw(if right {
                DrawSource::TruckDustRightHeight
            } else {
                DrawSource::TruckDustLeftHeight
            })?;
            let slot = first_free_model_effect(pool);
            if let Some(slot) = slot {
                let variant = source.draw(DrawSource::VehicleFirstEffectVariant)?;
                write_model_367_effect(
                    pool,
                    slot,
                    [
                        object.position.x.wrapping_add(point[0]),
                        -((height & 63) as i32) * 65536,
                        object.position.z.wrapping_add(point[2]),
                    ],
                    ((base & 3) + (variant & 7)) as i16,
                );
            }
            slots.push(slot);
        }
    }
    Ok(slots)
}
