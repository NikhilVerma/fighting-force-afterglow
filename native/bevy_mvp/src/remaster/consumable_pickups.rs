//! Automatic health and score pickups shared by every stage.

use bevy::prelude::*;
use fighting_force_pc_core::pc_item_consumables::PlayerConsumableState;

use super::super::{
    player_heading::PlayerHeading, player_life::PlayerLives,
    telemetry::Telemetry, world_collision::WorldCollision,
};
use super::{
    Body, Fighter, Player, StageRun,
    super::content::CharacterId,
    world_items::{PlayerEquipment, WorldItems},
};
use crate::game_audio::SoundCueQueue;

/// PC 0044e970 calls 00432430 and applies 0044ecbe..0044ee2c before
/// reading the controller. Ordinary weapons remain for the action system.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ConsumableParams<'w, 's> {
    collision: Res<'w, WorldCollision>,
    run: Res<'w, StageRun>,
    incoming_pair: Res<'w, super::enemy_grab::EnemyGrab>,
    items: ResMut<'w, WorldItems>,
    lives: ResMut<'w, PlayerLives>,
    sounds: ResMut<'w, SoundCueQueue>,
    telemetry: ResMut<'w, Telemetry>,
    player: Query<'w, 's, (Entity,&'static mut Fighter, &'static Body, &'static PlayerHeading, &'static PlayerEquipment, &'static CharacterId), With<Player>>,
}
pub(crate) fn apply(params:ConsumableParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    consumable_for(subject,crate::game::PlayerSlot::FIRST,params);
}

pub(crate) fn consumable_for(subject:Option<Entity>, owner:crate::game::PlayerSlot,params:ConsumableParams<'_, '_>) {
    let ConsumableParams { collision, run, incoming_pair, mut items, mut lives, mut sounds, mut telemetry, mut player } = params;
    let Some(subject)=subject else{return};
    let Ok((_entity,mut fighter, body, heading, equipment, character)) = player.get_mut(subject) else {
        return;
    };
    // 0044eaf0 branches around immediate pickups while actor +78 is linked.
    // Read the directed victim link, not the holder’s retained counterpart.
    if fighter.health <= 0 || incoming_pair.links(super::ActorSlot(owner.index() as u8)).held_by.is_some() {
        return;
    }
    let slot = match items.nearby_for_character(
        collision.executable(),
        body.source_position,
        heading.index,
        equipment.left,
        equipment.right,
        *character,
    ) {
        Ok(Some(slot)) if (0x24b..=0x254).contains(&items.slots[slot].model_id) => slot,
        Ok(_) => return,
        Err(error) => {
            error!("PC immediate item selector failed: {error}");
            return;
        }
    };
    let model = items.slots[slot].model_id;
    let mut state = PlayerConsumableState {
        health: fighter.health as i16,
        maximum_health: fighter.maximum_health as i16,
        right_item: equipment.right.map_or(-1, |slot| slot as i8),
        score: lives.get(owner).score,
    };
    match items.consume_selected(slot, &mut state) {
        Ok(effect) if effect.consumed => {
            fighter.health = i32::from(state.health);
            lives.get_mut(owner).score = state.score;
            if let Some(id) = effect.sound_id {
                let pitch = if id == 0x2f { 0x1c00 } else { 0x1800 };
                sounds.push(id as i32, 0xff, pitch);
            }
            let detail = format!(
                "slot={slot} model={model:#x} health={} score={}",
                fighter.health, lives.get(owner).score
            );
            telemetry.record_event(run.ticks + 1, "consumable_pickup", &detail);
            info!("PC immediate pickup at tick {}: {detail}", run.ticks + 1);
        }
        Ok(_) => {}
        Err(error) => error!("PC immediate item effect failed: {error}"),
    }

}




