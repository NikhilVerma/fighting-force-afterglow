//!One typed actor-component installer shared by staging and live publication.
//!Exhaustive destructuring makes additions to SavedActor a compile-time review.
use super::*;
#[deny(unused_variables)]
pub(super) fn insert_actor(
    mut entity: bevy::ecs::world::EntityWorldMut<'_>,
    actor: &SavedActor,
) -> Result<(), String> {
    let SavedActor {
        original: _,
        slot,
        contacts,
        region,
        elevation,
        character,
        simulation_pose,
        fighter,
        body,
        player,
        contact_grace,
        action_completion,
        action_audio,
        enemy,
        startup,
        source_playback,
        scripted_playback,
        scripted_swing,
        carry_state,
        turn_intent,
        ordinary_drop,
        vulkan_planning,
        vulkan_runtime,
        jet_runtime,
        npc_hit_feedback,
        pending_npc_reaction,
        jet_flight,
        jet_actions,
        jet_movement,
        close_attack,
        electrical_contact,
        player_contact_counter,
        vehicle,
        reaction,
        death,
        drop,
        guard_hit,
        hud_name,
        displayed_health,
        mounted,
    } = actor;
    if player.is_some() == enemy.is_some() {
        return Err("saved actor role mismatch".into());
    }
    if player.is_some() != contact_grace.is_some() {
        return Err("saved actor contact grace/role mismatch".into());
    }
    if player.is_some()!=action_completion.is_some(){return Err("saved actor action completion/role mismatch".into());}
    entity.insert(*slot);
    if let Some((stride, heading, equipment)) = player {
        entity.insert((
            Player,
            *contacts,
            *region,
            *elevation,
            *character,
            *fighter,
            *body,
            *stride,
            *heading,
            equipment.clone(),
        ));
    } else if let Some((brain, combo, equipment)) = enemy {
        entity.insert((
            Enemy, *contacts, *region, *elevation, *character, *fighter, *body, *brain, *combo,
            *equipment,
        ));
    } else {
        return Err("saved actor role missing".into());
    }
    if let Some(pose) = simulation_pose {
        entity.insert(pose.clone());
    }
    if let Some(audio) = *action_audio {
        entity.insert(audio);
    }
    if let Some(startup) = *startup {
        entity.insert(startup);
    }
    if let Some(playback) = source_playback {
        entity.insert(playback.clone());
    }
    if let Some(playback) = scripted_playback {
        entity.insert(playback.clone());
    }
    if let Some(marker) = *scripted_swing {
        entity.insert(marker);
    }
    if let Some(state) = *carry_state {
        entity.insert(state);
    }
    if let Some(state) = *turn_intent {
        entity.insert(state);
    }
    if let Some(state) = *ordinary_drop {
        entity.insert(state);
    }
    if let Some(planning) = vulkan_planning {
        entity.insert(planning.clone());
    }
    if let Some(runtime) = vulkan_runtime {
        entity.insert(runtime.clone());
    }
    if let Some(runtime) = *jet_runtime {
        entity.insert(runtime);
    }
    if let Some(feedback) = *npc_hit_feedback {
        entity.insert(feedback);
    }
    if let Some(pending) = pending_npc_reaction {
        let pending = pending.clone();
        entity.insert(pending);
    }
    if let Some(flight) = *jet_flight {
        entity.insert(flight);
    }
    if let Some(actions) = *jet_actions {
        entity.insert(actions);
    }
    if let Some(movement) = *jet_movement {
        entity.insert(movement);
    }
    if let Some(close) = *close_attack {
        entity.insert(close);
    }
    if let Some(contact) = *electrical_contact {
        entity.insert(contact);
    }
    if let Some(counter) = *player_contact_counter {
        entity.insert(counter);
    }
    if let Some(vehicle) = *vehicle {
        entity.insert(vehicle);
    }
    if let Some(reaction) = *reaction {
        entity.insert(reaction);
    }
    if let Some(death) = *death {
        entity.insert(death);
    }
    if let Some(drop) = *drop {
        entity.insert(drop);
    }
    if let Some(name) = hud_name {
        entity.insert(name.clone());
    }
    if let Some(displayed) = *displayed_health {
        entity.insert(displayed);
    }
    if *guard_hit {
        entity.insert(GuardHit);
    }
    if let Some(mounted) = *mounted {
        entity.insert(mounted);
    }
    if let Some(completion)=*action_completion{entity.insert(completion);}
    if let Some(grace) = *contact_grace {
        entity.insert(grace);
    }
    Ok(())
}
