//! Stage 15 source encounter data for the shared Bevy actor systems.

use super::{
    content::{StageBlueprint, VehicleRemains, VehicleSequence},
    damage::FighterStats,
    stage_encounter_content,
};
use crate::{stage_catalog::StageId, stage_script::{EncounterKind, StageScript}};
use bevy::prelude::Vec2;
use fighting_force_pc_core::{pc_asset_repository::AssetRepository, pc_menu_actor_init};
use std::path::Path;

pub fn opening(repository: &AssetRepository, game_root: &Path) -> Result<StageBlueprint, String> {
    let stage_id = StageId::parse("15")?;
    let script = StageScript::load(game_root, stage_id.clone())?;
    let expected = [
        (0x0046_4198, 3, 3, 1),
        (0x0046_41ee, 3, 3, 2),
        (0x0046_4244, 4, 3, 1),
        (0x0046_42b4, 3, 3, 1),
    ];
    if script.encounters.len() != expected.len() {
        return Err("Stage 15 source event count differs from PC script".into());
    }
    for (index, (address, spawns, threshold, claims)) in expected.into_iter().enumerate() {
        let event = &script.encounters[index];
        if event.source_address != address || event.kind != EncounterKind::Regular
            || event.spawns.len() != spawns
            || event.active_actor_threshold != threshold
            || event.claim_limit != claims
        {
            return Err(format!(
                "Stage 15 event {index} differs from PC script: address={:#x} kind={:?} spawns={} threshold={} claims={}",
                event.source_address, event.kind, event.spawns.len(),
                event.active_actor_threshold, event.claim_limit,
            ));
        }
    }
    let waves = (0..expected.len())
        .map(|index| stage_encounter_content::scripted_encounter(repository, game_root, &stage_id, index))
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
        // The source map has no code-14 exit record. 00440d40 starts the
        // common completion counter after the script and enemy slots empty.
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
