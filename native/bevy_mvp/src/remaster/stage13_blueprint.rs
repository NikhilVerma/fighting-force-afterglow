//! Stage 13 combat events bound to original PC content.
//!
//! The final zero-spawn lock, endpoint, and completion envelope are handled
//! explicitly by stage flow after these six combat events.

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
    let stage_id = StageId::parse("13")?;
    let script = StageScript::load(game_root, stage_id.clone())?;
    let first = script.encounters.first().ok_or("Stage 13 opening event missing")?;
    if first.kind != EncounterKind::PcCommand(6)
        || first.spawns.len() != 6
        || first.active_actor_threshold != 3
        || first.claim_limit != 1
    {
        return Err("Stage 13 opening script differs from the checked PC event".into());
    }
    let expected_counts = [6, 4, 4, 3, 6, 2];
    for (index, count) in expected_counts.into_iter().enumerate() {
        let event = script.encounters.get(index).ok_or("Stage 13 combat event missing")?;
        if event.kind != EncounterKind::PcCommand(6)
            || event.spawns.len() != count
            || event.active_actor_threshold != if index == 5 { 2 } else { 3 }
            || event.claim_limit != 1
        {
            return Err(format!("Stage 13 combat event {index} differs from the checked PC script"));
        }
    }
    for (index, opcode, address, threshold) in [
        (6, 6, 0x0046_4012, -1),
        (7, 7, 0x0046_401a, -1),
        (8, 2, 0x0046_4022, 0),
    ] {
        let event = script.encounters.get(index).ok_or("Stage 13 endpoint event missing")?;
        if event.source_address != address || event.kind != if opcode == 2 { EncounterKind::Completion } else { EncounterKind::PcCommand(opcode) }
            || !event.spawns.is_empty()
            || event.active_actor_threshold != threshold
            || event.claim_limit != 1
        {
            return Err(format!("Stage 13 endpoint event {index} differs from the checked PC script"));
        }
    }
    if script.encounters.len() != 9 {
        return Err("Stage 13 script has unrecognized events after completion".into());
    }
    let waves = (0..expected_counts.len())
        .map(|index| stage_encounter_content::scripted_encounter(repository, game_root, &stage_id, index))
        .collect::<Result<Vec<_>, _>>()?;
    //Actual model245/code1 FIREBOX collider and placement. It is independent
    //of the stage's elevator/endpoint script and owns no progression timer.
    let exe=fighting_force_pc_core::pc_assets::installed_image(game_root)?;
    let mpd=repository.read_record(&stage_id.stage_wad(),&stage_id.terrain_record("MPD"))?;
    let map=fighting_force_pc_core::pc_level_data::stage_map_with_model_table(&exe,
        &mpd.region[..mpd.declared_len],stage_id.model_table_va().ok_or("Stage13 model table absent")?)?;
    let(models,_)=repository.read_wad(&stage_id.models_wad())?;
    let props=fighting_force_pc_core::pc_object_collision::stage_object_collisions(&exe,&models,&map,
        fighting_force_pc_core::pc_stage13_scene_catalog::Stage13SceneCatalog::model_record)?
        .into_iter().enumerate().filter(|(_,row)|row.collision_code==1).map(|(collision_order,row)|{
            let placement=map.objects.iter().find(|p|p.mpd_offset==row.source_mpd_offset).ok_or("Stage13 collider placement absent")?;
            Ok(super::content::StageProp{fixture:None,kind:super::content::PropKind::Fixture,
                model_id:i32::from(row.model_id),source_mpd_offset:row.source_mpd_offset,
                source_position:super::world_collision::FixedPoint{x:placement.x_fixed_16_16,z:placement.z_fixed_16_16},
                source_heading:row.heading_u16 as i16,collision_order,collision_code:row.collision_code,
                attack_shape:super::object_contact::ContactShape::from_pc(row.geometry,row.heading_u16,&exe)?,
                health:i32::from(row.initial_hits)})
        }).collect::<Result<Vec<_>,String>>()?;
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
        base_enemy_claims: first.claim_limit as usize,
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
