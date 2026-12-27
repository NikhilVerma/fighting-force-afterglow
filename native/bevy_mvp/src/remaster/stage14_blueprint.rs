//! Stage 14 source event content for the shared Bevy actor systems.

use super::{
    content::{StageBlueprint, VehicleRemains, VehicleSequence},
    damage::FighterStats,
    stage_encounter_content,
};
use crate::{
    stage_catalog::StageId,
    stage_script::{EncounterKind, StageScript},
};
use bevy::prelude::Vec2;
use fighting_force_pc_core::{pc_asset_repository::AssetRepository, pc_menu_actor_init};
use std::path::Path;

fn content(repository: &AssetRepository, game_root: &Path) -> Result<StageBlueprint, String> {
    let stage_id = StageId::parse("14")?;
    let script = StageScript::load(game_root, stage_id.clone())?;
    let expected = [
        (0x0046_4030, EncounterKind::Regular, 2, 2),
        (0x0046_406c, EncounterKind::Regular, 4, 3),
        (0x0046_40dc, EncounterKind::Regular, 4, 4),
        (0x0046_414c, EncounterKind::LockedCrossing, 2, 2),
        (0x0046_4188, EncounterKind::Completion, 0, 1),
    ];
    if script.encounters.len() != expected.len() {
        return Err("Stage 14 source event count differs from PC script".into());
    }
    for (index, (address, kind, spawns, threshold)) in expected.into_iter().enumerate() {
        let event = &script.encounters[index];
        if event.source_address != address
            || event.kind != kind
            || event.spawns.len() != spawns
            || event.active_actor_threshold != threshold
            || event.claim_limit != 1
        {
            return Err(format!(
                "Stage 14 source event {index} differs from PC script: address={:#x} kind={:?} spawns={} threshold={} claims={}",
                event.source_address,
                event.kind,
                event.spawns.len(),
                event.active_actor_threshold,
                event.claim_limit
            ));
        }
    }
    let waves = (0..4)
        .map(|index| {
            stage_encounter_content::scripted_encounter(repository, game_root, &stage_id, index)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let start = stage_id.source_start_pose()?;
    Ok(StageBlueprint {
        script_ending: script.ending(),
        stage_id,
        player_start: Vec2::new(f32::from(start.x_units), f32::from(start.z_units)) / 256.0,
        player_initial_heading: start.heading_index,
        starting_camera_heading: start.camera_heading,
        player_health: 380,
        player_stats: FighterStats {
            attack: pc_menu_actor_init::STARTING_STAT_A[0],
            defense: pc_menu_actor_init::STARTING_STAT_B[0],
        },
        base_enemy_claims: 1,
        exit: None,
        waves,
        props: vec![],
        ground_items: vec![],
        vehicle: VehicleSequence {
            releases: vec![],
            remains: VehicleRemains {
                model_ids: [0, 0],
                half_extent: [0, 0],
                collision_code: 0,
            },
        },
    })
}

///Actual geometry/physical owners from the source ordered initializer. The
///normal caller supplies its retained session RNG/heading initialization.
pub fn opening_with_initial(
    repository: &AssetRepository,
    game_root: &Path,
    initial: &fighting_force_pc_core::pc_ordered_stage_map::OrderedMapInit,
) -> Result<StageBlueprint, String> {
    let mut stage = content(repository, game_root)?;
    stage.props = super::scripted_stage_blueprint::from_pc(
        repository,
        game_root,
        stage.stage_id.clone(),
        initial,
    )?
    .props;
    Ok(stage)
}
///Compatibility factory used by existing asset checks. Actual14 has no item
///or RNG initializer; modified content that does must use the retained-input API.
pub fn opening(repository: &AssetRepository, game_root: &Path) -> Result<StageBlueprint, String> {
    let id = StageId::parse("14")?;
    let initial = id
        .initial_world_plan(
            repository,
            game_root,
            0,
            id.source_start_pose()?.camera_heading,
        )?
        .ok_or("Stage14 actual ordered initializer absent")?;
    if !initial.items.is_empty() || initial.post_load_rng_state != 0 {
        return Err("Stage14 modified random/item initialization requires opening_with_initial retained inputs".into());
    }
    opening_with_initial(repository, game_root, &initial)
}
