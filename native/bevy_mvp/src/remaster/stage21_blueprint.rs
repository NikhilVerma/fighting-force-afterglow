//! Stage 21 PC script records; object callbacks own lock release.

use super::{
    content::{PropKind, StageBlueprint, StageProp, VehicleRemains, VehicleSequence},
    damage::FighterStats,
    game::world_items::GroundItemSpawn,
    stage_encounter_content,
    world_collision::FixedPoint,
};
use crate::{
    stage_catalog::{StageId, StageMap},
    stage_script::{EncounterKind, StageScript},
};
use bevy::prelude::Vec2;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_menu_actor_init, pc_rng::PcRng, pc_stage_initial_state,
};
use std::path::Path;

pub fn opening(repository: &AssetRepository, game_root: &Path) -> Result<StageBlueprint, String> {
    let stage_id = StageId::parse("21")?;
    let script = StageScript::load(game_root, stage_id.clone())?;
    let expected = [
        (0x0046_4310, EncounterKind::Regular, 2, 2, 1),
        (0x0046_434c, EncounterKind::Regular, 10, 3, 2),
        (0x0046_4458, EncounterKind::LockedCrossing, 7, 2, 1),
        (0x0046_4516, EncounterKind::PcCommand(20), 14, 3, 2),
        (0x0046_468a, EncounterKind::PcCommand(20), 12, 3, 2),
        (0x0046_47ca, EncounterKind::Completion, 0, 0, 1),
    ];
    if script.encounters.len() != expected.len() {
        return Err("Stage 21 PC script event count changed".into());
    }
    for (index, (address, kind, spawns, threshold, claims)) in expected.into_iter().enumerate() {
        let event = &script.encounters[index];
        if event.source_address != address
            || event.kind != kind
            || event.spawns.len() != spawns
            || event.active_actor_threshold != threshold
            || event.claim_limit != claims
        {
            return Err(format!(
                "Stage 21 source event {index} differs from the checked PC script"
            ));
        }
    }
    // All five spawn records are source-bound. The third installs opcode3;
    // the final two install opcode20. Object callbacks own each lock release.
    let waves = (0..5)
        .map(|index| {
            stage_encounter_content::scripted_encounter(repository, game_root, &stage_id, index)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let placements = stage_id.initial_item_placements(repository, game_root)?;
    let mut item_random = PcRng::new(1);
    let ground_items = placements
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
            heading: (item_random.next_word() as u16).wrapping_mul(2) as i16,
        })
        .collect();
    //The four physical vehicles must have the same actual owner as409210
    //motion and43D8C0 damage. Derive profiles from the real4321E0 definitions
    //and MOD bounds, with exactly the initialized pose used by WorldCollision.
    let exe = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
    let mpd = repository.read_record(&stage_id.stage_wad(), &stage_id.terrain_record("MPD"))?;
    let bytes = &mpd.region[..mpd.declared_len];
    let table = stage_id
        .model_table_va()
        .ok_or("Stage21 model table absent")?;
    let placements = StageMap::parse(bytes)?.bind_models(&exe, table)?;
    let map =
        fighting_force_pc_core::pc_level_data::stage_map_with_model_table(&exe, bytes, table)?;
    let (models, _) = repository.read_wad(&stage_id.models_wad())?;
    let collisions =
        fighting_force_pc_core::pc_object_collision::stage_object_collisions_with_pose(
            &exe,
            &models,
            &map,
            fighting_force_pc_core::pc_stage21_scene_catalog::Stage21SceneCatalog::model_record,
            fighting_force_pc_core::pc_stage21_scene_catalog::initial_object_pose,
        )?;
    let props = collisions
        .into_iter()
        .enumerate()
        .map(|(collision_order, row)| {
            if row.collision_code != 13 {
                return Err(format!(
                    "Stage21 initialized model{:x} requires unjoined physical response{}",
                    row.model_id, row.collision_code
                ));
            }
            let placement = placements
                .iter()
                .find(|p| p.source.source_offset == row.source_mpd_offset)
                .ok_or("Stage21 physical collision lacks exact MPD placement")?;
            let (_, z) = fighting_force_pc_core::pc_stage21_scene_catalog::initial_object_pose(
                row.model_id,
                placement.source.z_fixed,
            );
            Ok(StageProp {
                fixture: None,
                kind: PropKind::HeavyBreakable,
                model_id: i32::from(row.model_id),
                source_mpd_offset: row.source_mpd_offset,
                source_position: FixedPoint {
                    x: placement.source.x_fixed,
                    z,
                },
                source_heading: row.heading_u16 as i16,
                collision_order,
                collision_code: row.collision_code,
                attack_shape: super::object_contact::ContactShape::from_pc(
                    row.geometry,
                    row.heading_u16,
                    &exe,
                )?,
                health: i32::from(row.initial_hits),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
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
        props,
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


