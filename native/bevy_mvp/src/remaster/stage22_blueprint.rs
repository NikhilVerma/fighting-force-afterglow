//! Stage 22 content from its PC script and asset records.

use super::{
    content::{StageBlueprint, VehicleRemains, VehicleSequence},
    damage::FighterStats,
    game::world_items::GroundItemSpawn,
    stage_encounter_content,
    world_collision::FixedPoint,
};
use crate::{
    stage_catalog::StageId,
    stage_script::{ActorSource, EncounterKind, StageScript},
};
use bevy::prelude::Vec2;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_menu_actor_init, pc_rng::PcRng, pc_stage_initial_state,
};
use std::path::Path;

pub fn opening(repository: &AssetRepository, game_root: &Path) -> Result<StageBlueprint, String> {
    let stage_id = StageId::parse("22")?;
    let script = StageScript::load(game_root, stage_id.clone())?;
    let [opening, timed_reset] = script.encounters.as_slice() else {
        return Err("Stage 22 PC script must have its opening and timed reset".into());
    };
    if opening.source_address != 0x0046_47d0
        || opening.kind != EncounterKind::Regular
        || opening.spawns.len() != 1
        || opening.spawns[0].source != ActorSource::PcType(32)
        || timed_reset.source_address != 0x0046_47f2
        || timed_reset.kind != EncounterKind::LockedCrossing
        || timed_reset.pc_header_spawn_count != -1
        || !timed_reset.spawns.is_empty()
    {
        return Err("Stage 22 PC script differs from the checked DRIVER opening".into());
    }
    let waves = (0..script.encounters.len())
        .map(|index| {
            stage_encounter_content::scripted_encounter(repository, game_root, &stage_id, index)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut random = PcRng::new(1);
    let ground_items = stage_id
        .initial_item_placements(repository, game_root)?
        .into_iter()
        .map(|placement| GroundItemSpawn {
            model_id: i32::from(placement.model_id),
            position: FixedPoint {
                x: placement.source.x_fixed,
                z: placement.source.z_fixed,
            },
            use_count: i16::from(pc_stage_initial_state::item_default_use_count(
                placement.model_id,
            )),
            heading: (random.next_word() as u16).wrapping_mul(2) as i16,
        })
        .collect();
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
        ground_items,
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
