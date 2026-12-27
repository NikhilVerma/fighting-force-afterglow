//!Remaining435CC0 tail over canonical live bike/rider/item/effect owners.
use super::*;
use bevy::ecs::system::SystemState;
#[derive(bevy::ecs::system::SystemParam)]
struct DestructionServices<'w> {
    sounds: ResMut<'w, SoundCueQueue>,
    items: ResMut<'w, WorldItems>,
    effects: ResMut<'w, WorldEffects>,
    combat: ResMut<'w, CombatDirector>,
    run: ResMut<'w, StageRun>,
    slots: ResMut<'w, ActorSlots>,
}
pub(super) fn destroy_unlinked(world: &mut World, entity: Entity) -> Result<(), String> {
    let actor = world.entity(entity);
    let bike = actor
        .get::<BikeActor>()
        .ok_or("destroyed bike owner absent")?;
    if bike.motion.linked() {
        return Err("bike destruction requires cleared source58".into());
    }
    let heading = bike.motion.heading();
    let body = actor.get::<Body>().ok_or("destroyed bike Body absent")?;
    let height = actor
        .get::<crate::actor_elevation::ActorElevation>()
        .ok_or("destroyed bike elevation absent")?
        .source_fixed();
    let point = [body.source_position.x, height, body.source_position.z];
    let slot = *actor
        .get::<ActorSlot>()
        .ok_or("destroyed bike slot absent")?;
    let audio = *actor
        .get::<bike_audio::BikeAudioState>()
        .ok_or("destroyed bike audio owner absent")?;
    let exe = world.resource::<WorldCollision>().executable_handle();
    let mut state = SystemState::<DestructionServices>::new(world);
    let mut s = state
        .get_mut(world)
        .map_err(|error| format!("bike destruction services: {error}"))?;
    audio.stop_all(&mut s.sounds);
    s.sounds.push(0x13, 255, 0x1800);
    s.effects.prop_break_effect(0x37d, point);
    for _ in 0..2 {
        let z = point[2]
            .wrapping_add((s.combat.shared_random_word() as i32 - 0x400).wrapping_mul(0x100));
        let x = point[0]
            .wrapping_add((s.combat.shared_random_word() as i32 - 0x400).wrapping_mul(0x100));
        s.effects.prop_break_effect(0x37d, [x, point[1], z]);
    }
    let angle = heading.wrapping_shl(5) as i16;
    s.items
        .spawn_loose_part(0x244, [point[0], 0, point[2]], angle)?;
    {
        let DestructionServices { items, combat, .. } = &mut s;
        items.spawn_bike_wreck_pickup(
            0x214,
            [point[0], -0x500000, point[2]],
            angle.wrapping_add(0x4000),
            false,
            combat,
        );
        for (model, offset) in [(0x208, 0x8000u16), (0x213, 0), (0x213, 0x8000)] {
            items.spawn_bike_wreck_pickup(
                model,
                [point[0], -0x500000, point[2]],
                angle.wrapping_add(offset as i16),
                true,
                combat,
            );
        }
    }
    for _ in 0..16 {
        let model = 0x386 + (s.combat.shared_random_word() & 3) as i32;
        let DestructionServices {
            effects, combat, ..
        } = &mut s;
        effects.prop_fragment(&exe, model, point, combat)?;
    }
    s.run.prop_shake = 16;
    s.run.prop_effect_frames = 4;
    s.slots.release(slot);
    drop(s);
    state.apply(world);
    world.despawn(entity);
    Ok(())
}

///After435B30, source115 scans the LIVE64 item pool. The first unused,
///unheld oversized item within strict64units forces rider119 and unlinks58.
pub(super) fn after_contacts(
    world: &mut World,
    entity: Entity,
    front: [i32; 3],
    smoke: [i32; 3],
) -> Result<(), String> {
    let Ok(actor) = world.get_entity(entity) else {
        return Ok(());
    };
    let action = actor
        .get::<ScriptedActorPlayback>()
        .ok_or("bike tail clock absent")?
        .action();
    if action == 0x116 {
        world.resource_scope(|world, mut effects: Mut<WorldEffects>| {
            effects.bike_turn_smoke(smoke, &mut world.resource_mut::<CombatDirector>());
        });
        return Ok(());
    }
    if action != 0x115 {
        return Ok(());
    }
    let found = world
        .resource::<WorldItems>()
        .slots
        .iter()
        .take(64)
        .any(|item| {
            (0x20a..0x233).contains(&item.model_id)
                && item.use_count == 0
                && item.source_state() != 1
                && fighting_force_pc_core::pc_collision_math::approximate_distance(
                    front[0] >> 16,
                    front[2] >> 16,
                    item.position.x >> 16,
                    item.position.z >> 16,
                ) < 64
        });
    if !found {
        return Ok(());
    }
    let rider = world
        .get::<BikeActor>(entity)
        .ok_or("bike tail owner disappeared")?
        .rider;
    world.resource_scope(|world, art: Mut<CharacterAssets>| {
        let mut query = world.query::<(&mut ScriptedActorPlayback, &mut ActorContactHistory)>();
        let (mut animation, mut contacts) = query
            .get_mut(world, rider)
            .map_err(|_| "oversized-item dismount rider owners absent")?;
        animation.select_source_action(&art, &mut contacts, 0x119)?;
        Ok::<(), String>(())
    })?;
    //Source links clear even when the protected live119 selection rejects.
    world
        .get_mut::<BikeActor>(entity)
        .ok_or("bike tail owner disappeared")?
        .motion
        .unlink();
    world.entity_mut(rider).remove::<MountedRider>();
    Ok(())
}


