//! Synchronous moving-vehicle contact against the actual ECS state owners.
use bevy::prelude::World;
use crate::enemy_combat::CombatDirector;
use fighting_force_pc_core::pc_vehicle_contact::VehicleFootprint;

#[derive(Clone, Debug)]
pub enum ContactDispatch {
    NoContact,
    Applied { slot: usize, push_steps: usize },
    Deferred { slot: usize, reason: String },
}
/// Executes each original callee immediately; subsequent reads see its writes.
pub fn dispatch(world:&mut World,combat:&mut CombatDirector,vehicle:VehicleFootprint,stage_index:i32,tick:u64)->Result<ContactDispatch,String>{
    crate::game::vehicle_contact_world::dispatch(world,combat,vehicle,stage_index,tick)
}


