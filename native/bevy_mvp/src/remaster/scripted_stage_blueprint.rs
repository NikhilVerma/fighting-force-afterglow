//! Shared stage blueprint from PC encounter and initial-placement data.

use super::{
    content::{PropKind, StageProp, StageBlueprint, VehicleRemains, VehicleSequence},
    damage::FighterStats,
    game::world_items::GroundItemSpawn,
    stage_encounter_content,
    world_collision::FixedPoint,
};
use crate::{
    stage_catalog::StageId,
    stage_script::{StageScript,EncounterKind},
};
use bevy::prelude::Vec2;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_menu_actor_init,
    pc_ordered_stage_map::OrderedMapInit,
};
use std::path::Path;

///Capability is shared with the actual scene controller; it cannot admit a
///code23table or code24hazard merely because another family is implemented.
fn shared_scene_response_capable(code:i8,model:i32)->Result<bool,String>{
    use crate::scripted_object_runtime::SharedSceneMotion;
    Ok(matches!((code,SharedSceneMotion::for_model(model)?),
        (23,Some(SharedSceneMotion::MovingHazard))|(24,Some(SharedSceneMotion::CafeTable))))
}

pub fn from_pc(repository: &AssetRepository, game_root: &Path, stage_id: StageId, initial: &OrderedMapInit) -> Result<StageBlueprint, String> {
    let script = StageScript::load(game_root, stage_id.clone())?;
    let waves = (0..script.encounters.len())
        .take_while(|&index|script.encounters[index].kind != EncounterKind::Completion)
        .map(|index| {
            stage_encounter_content::scripted_encounter(repository, game_root, &stage_id, index)
        })
        .collect::<Result<Vec<_>, _>>()?;
    // The same ordered map pass supplies headings and the combat RNG tail.
    // Static-object initializers may consume words between pickup placements.
    let ground_items = initial.items.iter().map(|item| GroundItemSpawn {
        model_id: i32::from(item.model_id),
        position: FixedPoint { x: item.x_fixed, z: item.z_fixed },
        use_count: item.use_count,
        heading: item.heading,
    }).collect();
    // Source collision definitions select shared response families, not model names.
    let exe = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
    let (models, _) = repository.read_wad(&stage_id.models_wad())?;
    if !matches!(stage_id.as_str(), "14" | "31" | "32A" | "32B" | "33" | "33A" | "41" | "42" | "51" | "61" | "62" | "63" | "64" | "65" | "66" | "67" | "71" | "72" | "73") {
        return Err(format!("stage {} prop resource bindings are not verified",stage_id.as_str()));
    }
    let registry = fighting_force_pc_core::pc_registered_model_lookup::RegisteredModels::from_stage(stage_id.as_str())?;
    let model_record = |id| registry.record(id);
    let objects = fighting_force_pc_core::pc_ordered_object_collision::ordered_object_collisions(
        &exe,&models,initial,model_record)?;
    for object in &objects {
        let shared_scene=if matches!(object.collision_code,23|24){
            let mut candidates=initial.objects.iter().zip(&initial.origins).filter(|(row,origin)|
                origin.mpd_offset==object.source_mpd_offset&&row.model_id==i32::from(object.model_id));
            let (row,_)=candidates.next().ok_or("shared collision has no exact initialized scene identity")?;
            if candidates.next().is_some(){return Err("shared collision has ambiguous initialized scene identity".into())}
            //Actual stage registration plus INITIAL callback identity, not a
            //stage/model allowlist or an assumed generic response owner.
            registry.record(object.model_id).is_some()&&shared_scene_response_capable(object.collision_code,row.model_id)?
        }else{false};
        if !matches!(object.collision_code,0 | 1 | 2 | 3 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 13 | 14 | 15 | 17 | 20 | 21 | 22)
            && !shared_scene {
            return Err(format!("stage {} model {} needs shared collision response {}",stage_id.as_str(),object.model_id,object.collision_code));
        }
    }
    let props = objects.into_iter().enumerate().filter(|(_,object)| matches!(object.collision_code, 5 | 6 | 7 | 8 | 9 | 10 | 11 | 13 | 14 | 15 | 17 | 20 | 21 | 22))
        .map(|(collision_order,object)| {
            let placement = initial.objects.iter().zip(&initial.origins)
                .find(|(_,origin)|origin.mpd_offset == object.source_mpd_offset)
                .map(|(object,_)|object).ok_or("collision object has no initialized placement")?;
            let attack_shape = super::object_contact::ContactShape::from_pc(object.geometry,object.heading_u16,&exe)?;
            if object.collision_code == 7 { attack_shape.window_bounds(7)?; }
            let fixture = if object.collision_code == 5 {
                let make = |row:&fighting_force_pc_core::pc_object_collision::ObjectCollision| -> Result<_,String> {
                    use fighting_force_pc_core::{pc_fixture_damage::FixtureCollision,pc_object_collision::ObjectGeometry};
                    let ObjectGeometry::Rectangle { min_x,max_x,min_z,max_z }=row.geometry else {
                        return Err("fixture source collision must be rectangular".into());
                    };
                    let short=|v|i16::try_from(v).map_err(|_|"fixture bound exceeds source short".to_string());
                    Ok(FixtureCollision { bounds:[short(min_x)?,short(max_x)?,short(min_z)?,short(max_z)?],
                        code:i16::from(row.collision_code),model_reference:row.model_id,
                        hits_minus_one:i16::from(row.initial_hits)-1,callback_index:i16::from(row.callback_index) })
                };
                let replacement=if matches!(object.model_id,299|300) {
                    use fighting_force_pc_core::pc_object_collision::{initialized_object_collisions,InitializedCollisionPlacement};
                    let anchor=[((placement.position.x >> 16) as i16).wrapping_add(32),(placement.position.z >> 16) as i16];
                    let row=initialized_object_collisions(&exe,&models,[InitializedCollisionPlacement {
                        source_mpd_offset:object.source_mpd_offset,model_id:301,
                        x_fixed:i32::from(anchor[0]) << 16,z_fixed:i32::from(anchor[1]) << 16,
                        heading_u16:object.heading_u16 }],model_record)?.into_iter().next()
                        .ok_or("source turnstile replacement definition missing")?;
                    Some((anchor,make(&row)?))
                } else { None };
                Some(super::content::FixtureDefinition { initial:make(&object)?,replacement })
            } else { None };
            Ok(StageProp {
                fixture,
                kind: match object.collision_code { 5 | 8 | 17 | 20 => PropKind::Fixture, 7 => PropKind::BreakableGlass, 9 => PropKind::BreakableFurniture, 10 | 11 => PropKind::Car, 13 => PropKind::HeavyBreakable, 14 => PropKind::Gate, 15 => PropKind::BreakablePanel, 21 => PropKind::Explosive, 22 => PropKind::BreakablePanel, _ => PropKind::Crate }, model_id: i32::from(object.model_id),
                source_mpd_offset: object.source_mpd_offset,
                source_position: FixedPoint { x: placement.position.x, z: placement.position.z },
                source_heading: object.heading_u16 as i16, collision_order,
                collision_code: object.collision_code,
                attack_shape,
                health: i32::from(object.initial_hits),
            })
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




