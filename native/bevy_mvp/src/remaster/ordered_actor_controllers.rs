//!42C560's live2..7 callback traversal. Prelude/global post-loop work remains
//!outside this boundary. No actor state or callback queue is stored here.
use super::*;
use bevy::ecs::system::RunSystemOnce;
///Explicit capability set supplied by the integrating caller. This function
///is not scheduled until every loaded actor controller is admitted atomically.
///A callback can allocate/retire/change later slots; every next turn rereads ECS.
pub(super) fn try_advance(world: &mut World, ordinary_kinds: &[i16]) -> Result<(), String> {
    for kind in ordinary_kinds {
        if !fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(*kind) {
            return Err(format!(
                "kind{kind} is not an ordinary controller capability"
            ));
        }
    }
    //427BC0 prepared this output before the player controller. Read that
    //same value even when an earlier player hit has moved/turned the bike.
    let mut bike_points = Vec::new();
    for actor in world
        .iter_entities()
        .filter(|actor| actor.contains::<BikeActor>())
    {
        let slot = *actor.get::<ActorSlot>().ok_or("bike cached slot absent")?;
        let [seat, front, smoke] = world
            .resource::<cached_actor_geometry::ActorFrameGeometry>()
            .bike_points(
                world.resource::<CharacterAssets>(),
                actor.id(),
                slot,
                world.resource::<CameraHeading>().pose(),
            )?;
        bike_points.push((slot.0, actor.id(), seat, front, smoke));
    }
    let pulse = actor_controller_prefix::begin(world)?;
    for slot in 2..8u8 {
        let mut owner = None;
        for actor in world.iter_entities() {
            if actor.get::<ActorSlot>().is_some_and(|at| at.0 == slot) {
                if owner.is_some() {
                    return Err(format!("duplicate controller owner for source slot{slot}"));
                }
                owner = Some(actor.id());
            }
        }
        let Some(entity) = owner else { continue };
        let actor = world.entity(entity);
        let kind = actor
            .get::<EnemyBrain>()
            .map(|brain| brain.source_type)
            .or_else(|| {
                actor
                    .get::<ScriptedActorPlayback>()
                    .map(|p| p.source_identity().0)
            })
            .ok_or_else(|| format!("source slot{slot} has no actor identity"))?;
        if kind == -1 {
            continue;
        }
        let _ = actor;
        actor_controller_prefix::before_slot(world, slot, pulse)?;
        let actor = world.entity(entity);
        if kind == 17 {
            if !actor.contains::<VehicleBrain>() {
                return Err("type17 has no actual vehicle controller owner".into());
            }
            world
                .run_system_once_with(drive_vehicle_slot, slot)
                .map_err(|e| format!("vehicle slot{slot}: {e}"))??;
        } else if kind == 51 {
            let (_, cached_entity, seat, front, smoke) = bike_points
                .iter()
                .find(|(at, ..)| *at == slot)
                .copied()
                .ok_or("new bike allocation lacks this phase's actual skeletal cache")?;
            if cached_entity != entity {
                return Err("bike slot was reused after skeletal preparation".into());
            }
            let was_linked = actor
                .get::<BikeActor>()
                .ok_or("type51 has no actual bike motion owner")?
                .motion
                .linked();
            world
                .run_system_once_with(drive_bike_slot, (slot, seat))
                .map_err(|e| format!("bike slot{slot}: {e}"))??;
            if !was_linked {
                bike_controller_tail::destroy_unlinked(world, entity)?;
            } else {
                bike_actor_contact::resolve_after_controller(world, entity, front)?;
                bike_controller_tail::after_contacts(world, entity, front, smoke)?;
            }
        } else if kind == 48 {
            if !actor.contains::<jet_native_controller::JetRuntime>() {
                return Err("type48 has no actual Jet controller owner".into());
            }
            world
                .run_system_once_with(jet_native_schedule::try_advance_native_jet_slot, slot)
                .map_err(|e| format!("Jet slot{slot}: {e}"))??;
        } else if kind == 50 {
            if !actor.contains::<crate::vulkan_runtime::VulkanRuntime>() {
                return Err("type50 has no actual Vulkan controller owner".into());
            }
            world
                .run_system_once_with(vulkan_native_host::try_advance_native_vulkan_slot, slot)
                .map_err(|e| format!("Vulkan slot{slot}: {e}"))??;
        } else if fighting_force_pc_core::pc_actor_controller_wrappers::Wrapper::for_kind(kind)
            .is_some()
        {
            let delegate = world
                .run_system_once_with(actor_controller_wrappers::try_advance_slot, slot)
                .map_err(|e| format!("special wrapper slot{slot}: {e}"))??;
            if delegate {
                scripted_ordinary_schedule::advance_slot_exclusive(world,slot,&[kind])?;
            }
        } else if ordinary_kinds.contains(&kind)
            || fighting_force_pc_core::pc_ordinary_actor_family::family(kind)
                == Some(
                    fighting_force_pc_core::pc_ordinary_actor_family::OrdinaryActorFamily::Mounted,
                )
        {
            if !actor.contains::<ScriptedActorPlayback>() {
                return Err(format!(
                    "ordinary slot{slot}/kind{kind} lacks canonical clock"
                ));
            }
            let kinds=if ordinary_kinds.contains(&kind){ordinary_kinds.to_vec()}else{vec![kind]};
            scripted_ordinary_schedule::advance_slot_exclusive(world,slot,&kinds)?;
        } else {
            return Err(format!(
                "source slot{slot}/kind{kind} controller is outside supplied joined capabilities"
            ));
        }
        //RunSystemOnce applies deferred commands before it returns. Thus a
        //real vehicle allocation is visible at the next source slot, while
        //an allocation into an already visited slot waits until next tick.
    }
    Ok(())
}


