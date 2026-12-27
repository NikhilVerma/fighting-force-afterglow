//! Hawk's PC JUMP1 action and its event-driven movement boundary.
use super::world_collision::{ActiveCollision, FixedPoint, WorldCollision};
use bevy::prelude::*;
use fighting_force_pc_core::pc_player_special_motion::commit_solo_digital;

#[derive(Clone, Copy, Debug)]
pub struct JumpState {
    /// Current decoded HAWK.ADT frame, zero based.
    pub frame: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct SpecialMotionContact {
    pub record: usize,
    pub oriented_point_tail: Option<i32>,
}

#[derive(Resource, Default)]
pub struct SpecialMotionContacts(pub Vec<SpecialMotionContact>);

/// PC 0044e970's low controller nibble, in screen directions.
pub fn digital_direction(movement: Vec2) -> u8 {
    let horizontal = if movement.x > 0.0 { 8 } else if movement.x < 0.0 { 4 } else { 0 };
    let vertical = if movement.y > 0.0 { 1 } else if movement.y < 0.0 { 2 } else { 0 };
    horizontal | vertical
}

/// The PC processes ADT event 0x2000 before the ordinary animation root pass.
/// This calls the already compared 0044e970 proposal and 00437ce0 resolver.
pub fn advance_special(
    collision: &WorldCollision,
    active: &ActiveCollision,
    current: FixedPoint,
    movement: Vec2,
    camera_heading: i16,
    speed: &mut i32,
    contacts: &mut SpecialMotionContacts,
) -> Result<Option<FixedPoint>, String> {
    let committed = commit_solo_digital(
        collision.executable(),
        digital_direction(movement),
        camera_heading,
        *speed,
        current.x,
        current.z,
        active.runtime_shapes(),
        |record, oriented_point_tail| {
            contacts.0.push(SpecialMotionContact { record, oriented_point_tail });
            Ok(())
        },
    )?;
    Ok(committed.map(|motion| {
        *speed = motion.speed;
        FixedPoint { x: motion.x_fixed_16_16, z: motion.z_fixed_16_16 }
    }))
}

///Source4507xx publishes incremented speed BEFORE entering37CE0. The map
///service must not restore an entry-speed snapshot after its callbacks.
pub fn prepare_special(exe:&[u8],current:FixedPoint,movement:Vec2,camera:i16,speed:&mut i32)
    ->Result<Option<FixedPoint>,String>{
    let proposal=fighting_force_pc_core::pc_movement::propose_special(exe,digital_direction(movement),
        i32::from(camera),*speed,current.x,current.z)?;
    Ok(proposal.map(|proposal|{
        *speed=proposal.speed;
        FixedPoint{x:proposal.x_fixed_16_16,z:proposal.z_fixed_16_16}
    }))
}

/// Actor +0x24 decrements at451F1D, only after an admitted normal44E970 row.
pub fn decay_speed(speed: &mut i32) {
    if *speed > 0 {
        *speed -= 1;
    }
}


