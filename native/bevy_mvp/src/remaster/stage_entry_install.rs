//! Baseline owner replacement, used only after a complete entry and its render
//! transition have been prepared. Actor teardown/spawn remains begin_stage's job.
use super::{LoadedStageEntry, PreparedStageEntry};
use bevy::prelude::*;
fn optional<T: Resource>(world: &mut World, value: Option<T>) {
    if let Some(value) = value {
        world.insert_resource(value);
    } else {
        world.remove_resource::<T>();
    }
}
/// Validation is completed before the first resource write. This is not itself
/// a fresh-attempt commit: it must be composed with disposable-view rebind and
/// begin_stage, or with the subsequent mutable snapshot application.
pub(super) fn replace_baseline(
    world: &mut World,
    prepared: Box<PreparedStageEntry>,
    loaded: LoadedStageEntry,
) -> Result<(), String> {
    let player = prepared.entry.player()?;
    let campaign = prepared.entry.campaign_state();
    let route =
        crate::campaign_route::CampaignRoute::from_source_byte(campaign.map_or(0, |s| s.route))?;
    if prepared.stage.stage_id != *loaded.stage() || prepared.entry != loaded.recipe() {
        return Err("prepared stage baseline does not match its saved recipe".into());
    }
    let PreparedStageEntry {
        entry: _,
        pair,
        stage,
        initial_world: _,
        collision,
        enemy_targets,
        close_attack_tables,
        bike_spawn_profile,
        cryo_runtime,
        script_gates,
        subway_carry,
        subway,
        stage21_objects,
        sequence_objects,
        scene_update_order,
        static_scene_rows,
        environment_controls,
        car_frames,
        traffic,
        camera_heading,
        motion_math,
        combat,
        actor_names,
        characters,
        motion,
        mut damage,
        loaded_player_content,
        actor_controller_plan,
        hover_bike_rider_content,
    } = *prepared;
    // This exact set comes from the startup bundle/install, not a scan of live
    // resources. In particular absent optional owners remove the old recipe's owner.
    world.insert_resource(stage);
    world.insert_resource(collision);
    world.insert_resource(enemy_targets);
    optional(world, close_attack_tables);
    optional(world, bike_spawn_profile);
    optional(world, cryo_runtime);
    optional(world, script_gates);
    optional(world, stage21_objects);
    optional(world, sequence_objects);
    optional(world, scene_update_order);
    optional(world, static_scene_rows);
    optional(world, environment_controls);
    optional(world, traffic);
    optional(world, hover_bike_rider_content);
    if let Some(subway) = subway {
        world.insert_resource(subway);
        world.remove_resource::<crate::stage41_host::SubwayCarry>();
    } else {
        world.remove_resource::<crate::stage41_host::Stage41Host>();
        world.insert_resource(subway_carry);
    }
    world.insert_resource(car_frames);
    world.insert_resource(camera_heading);
    world.insert_resource(motion_math);
    world.insert_resource(combat);
    world.insert_resource(actor_names);
    world.insert_resource(characters);
    world.remove_resource::<crate::player_motion::SecondaryPlayerMotion>();
    world.remove_resource::<crate::game::InputAssignments>();
    world.remove_resource::<crate::local_coop::ReadyPlayers>();
    world.remove_resource::<crate::game::player_combat_owner::SourceUnarmedPlayerPolicy>();
    world.insert_resource(motion);
    // Fresh content takes the live setting at commit. A recorded recipe
    // has already supplied its explicit setting during preparation.
    if campaign.is_none() {
        if let Some(active) = world.get_resource::<crate::damage::DamageRules>() {
            damage.set_difficulty(active.difficulty());
        }
    }
    world.insert_resource(damage);
    world.insert_resource(loaded_player_content);
    world.insert_resource(crate::content::SelectedPlayer(player));
    world.insert_resource(actor_controller_plan);
    world.insert_resource(route);
    world.insert_resource(
        campaign.map_or_else(crate::player_life::PlayerLives::default, |s| {
            crate::player_life::PlayerLives::solo_continued(s.lives, s.score, s.next_life_score)
        }),
    );
    if let Some(pair) = pair {
        world.insert_resource(pair.secondary);
        world.insert_resource(pair.lives);
        world.insert_resource(pair.spawn);
        // Original Team Attack disabled. This guards unarmed teammate hits.
        world.insert_resource(crate::game::player_combat_owner::SourceUnarmedPlayerPolicy::from_original_flag(0));
    }
    world.insert_resource(crate::player_life::PlayerRunTerminal::default());
    optional(
        world,
        campaign.map(|s| crate::player_life::CampaignPlayerState { contact_grace:s.contact_grace,
            health: s.health,
            //432680 resets actor+8A on every new area, including carried entry.
            //Keep the immutable recipe intact for retry; this is live actor state.
            bonus_tokens: 0,
            entry_weapon_reward: s.entry_weapon_reward,
        }),
    );
    let mut run = crate::stage_flow::StageRun::default();
    crate::game::scene_clock::seed_new_run(&mut run, &subway_carry);
    world.insert_resource(run);
    world.insert_resource(loaded);
    Ok(())
}
