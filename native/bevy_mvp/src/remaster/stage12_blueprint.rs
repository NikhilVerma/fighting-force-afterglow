//! Source-bound Stage 12 event content for the shared Bevy game systems.

use super::{
    content::{PropKind, StageBlueprint, StageProp, VehicleRemains, VehicleSequence},
    damage::FighterStats,
    object_contact::ContactShape,
    stage_encounter_content,
};
use crate::{stage_catalog::StageId, stage_script::StageScript};
use bevy::prelude::Vec2;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_level_data, pc_menu_actor_init,
    pc_object_collision, pc_stage12_scene_catalog::Stage12SceneCatalog,
};
use super::world_collision::FixedPoint;
use std::path::Path;

pub fn opening(repository: &AssetRepository, game_root: &Path) -> Result<StageBlueprint, String> {
    let stage_id = StageId::parse("12")?;
    let script = StageScript::load(game_root, stage_id.clone())?;
    let first = script
        .encounters
        .first()
        .ok_or("Stage 12 opening event missing")?;
    if first.spawns.len() != 4 || first.claim_limit != 2 {
        return Err("Stage 12 opening script differs from the checked PC event".into());
    }
    if script.encounters.len() != 8 {
        return Err("Stage 12 must have seven spawn events and a final completion event".into());
    }
    let waves = (0..7)
        .map(|index| {
            stage_encounter_content::scripted_encounter(repository, game_root, &stage_id, index)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let exe = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
    let mpd = repository.read_record(&stage_id.stage_wad(), &stage_id.terrain_record("MPD"))?;
    let map = pc_level_data::stage_map_with_model_table(
        &exe, &mpd.region[..mpd.declared_len],
        stage_id.model_table_va().ok_or("Stage 12 model table missing")?,
    )?;
    let (models, _) = repository.read_wad(&stage_id.models_wad())?;
    let props = pc_object_collision::stage_object_collisions(
        &exe, &models, &map, Stage12SceneCatalog::opening_model_record,
    )?
    .into_iter()
    .enumerate()
    .filter(|(_, object)| matches!(object.collision_code, 8 | 15 | 16 | 17 | 18 | 19))
    .map(|(collision_order, object)| {
        let placement = map.objects.iter().find(|placed| placed.mpd_offset == object.source_mpd_offset)
            .ok_or("Stage 12 collision has no placed object")?;
        Ok(StageProp {
            fixture: None,
            kind: if matches!(object.collision_code,8 | 17 | 18 | 19) { PropKind::Fixture } else { PropKind::BreakablePanel },
            model_id: i32::from(object.model_id),
            source_mpd_offset: object.source_mpd_offset,
            source_position: FixedPoint {
                x: placement.x_fixed_16_16,
                z: placement.z_fixed_16_16,
            },
            source_heading: object.heading_u16 as i16,
            collision_order,
            collision_code: object.collision_code,
            attack_shape: ContactShape::from_pc(object.geometry, object.heading_u16, &exe)?,
            health: i32::from(object.initial_hits),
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
        // 004406d0 new-game health and the original Stage 12 actor snapshot.
        player_health: 380,
        player_stats: FighterStats {
            attack: pc_menu_actor_init::STARTING_STAT_A[0],
            defense: pc_menu_actor_init::STARTING_STAT_B[0],
        },
        base_enemy_claims: first.claim_limit as usize,
        // The final event opens the map barrier and starts a counter; a
        // spatial exit target is not used for Stage 12 here.
        exit: None,
        waves,
        props,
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
