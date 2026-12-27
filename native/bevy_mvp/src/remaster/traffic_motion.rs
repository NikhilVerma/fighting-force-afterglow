//! Moving Stage 11 traffic. PC layouts stay at construction; the per-tick
//! state lives on the ordinary stage props so quick saves restore it.
use super::{
    enemy_combat::CombatDirector,
    game::{Prop, StageRun},
    world_collision::WorldCollision,
};
use crate::stage_catalog::StageId;
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_object_collision,
    pc_stage_object_updates::{self, BouncingObject, JeepUpdate, TrafficTables},
};
use std::collections::HashMap;

#[derive(Resource)]
pub struct TrafficProfiles {
    tables: TrafficTables,
    extents: HashMap<i16, [i32; 2]>,
}

impl TrafficProfiles {
    pub fn from_stage(
        repository: &AssetRepository,
        exe: &[u8],
        stage: &StageId,
    ) -> Result<Option<Self>, String> {
        if stage.as_str() != "11" {
            return Ok(None);
        }
        let tables = TrafficTables::from_pc(exe)?;
        let (models, _) = repository.read_wad(&stage.models_wad())?;
        let mut extents = HashMap::new();
        for (model, _) in &tables.profiles {
            let geometry =
                pc_object_collision::updated_traffic_collision(exe, &models, *model, 0, 0)?;
            let pc_object_collision::ObjectGeometry::OrientedRectangle {
                half_width_x,
                half_length_z,
                ..
            } = geometry
            else {
                return Err(format!("PC traffic model {model} lacks oriented collision"));
            };
            extents.insert(*model, [half_width_x, half_length_z]);
        }
        Ok(Some(Self { tables, extents }))
    }
}

/// Source static-object pass: update and contact each prop before the next.
pub fn advance_traffic(world: &mut World) {
    if !world.contains_resource::<TrafficProfiles>() {
        return;
    }
    let mut traffic = world
        .iter_entities()
        .filter_map(|entity| {
            entity
                .get::<Prop>()
                .filter(|p| p.traffic_speed.is_some() && p.vehicle_body.is_none())
                .map(|p| (p.collision_order, entity.id()))
        })
        .collect::<Vec<_>>();
    traffic.sort_by_key(|row| row.0);
    for (_, entity) in traffic {
        if let Err(error) = advance_world_entity(world, entity) {
            error!("traffic single-slot callback: {error}");
        }
    }
}

///Read-only admission for the same actual state used by the synchronous callback.
pub(crate) fn validate_world_entity(world: &World, entity: Entity) -> Result<(), String> {
    let prop = world
        .get::<Prop>(entity)
        .ok_or("traffic actual Prop absent")?;
    let callback =
        fighting_force_pc_core::pc_item_update_registry::callback_address(prop.model_id)?;
    if !matches!(callback, Some(0x40d6b0 | 0x40c430)) || prop.vehicle_body.is_some() {
        return Err("unsupported traffic callback/owner".into());
    }
    if prop.traffic_speed.is_none() {
        return Err("traffic speed absent".into());
    }
    if callback == Some(0x40c430) {
        if prop.jeep_body.is_none() {
            return Err("broken traffic body state absent".into());
        }
        return Ok(()); //40C430 never reads a profile, collider, RNG or actor.
    }
    let profiles = world
        .get_resource::<TrafficProfiles>()
        .ok_or("traffic loaded profiles absent")?;
    if !profiles.extents.contains_key(&(prop.model_id as i16)) {
        return Err("traffic footprint absent".into());
    }
    Ok(())
}

///One actual traffic owner. Release its mutable borrow before synchronous
///actor contacts; callbacks then observe its already committed current state.
pub(crate) fn advance_world_entity(
    world: &mut World,
    entity: bevy::prelude::Entity,
) -> Result<(), String> {
    validate_world_entity(world, entity)?;
    if fighting_force_pc_core::pc_item_update_registry::callback_address(
        world.get::<Prop>(entity).unwrap().model_id,
    )? == Some(0x40c430)
    {
        let mut prop=world.get_mut::<Prop>(entity).ok_or("broken traffic actual owner vanished")?;
        return advance_broken(&mut prop);
    }
    let tick = world.resource::<StageRun>().ticks + 1;
    let stage_index = world
        .resource::<crate::content::StageBlueprint>()
        .stage_id
        .campaign_index()
        .ok_or("traffic stage index absent")? as i32;
    world.resource_scope(|world, profiles: Mut<TrafficProfiles>| {
        world.resource_scope(|world, mut combat: Mut<CombatDirector>| {
            let contact = world.resource_scope(|world, mut collision: Mut<WorldCollision>| {
                let mut prop = world
                    .get_mut::<Prop>(entity)
                    .ok_or("traffic actual Prop absent")?;
                let callback = fighting_force_pc_core::pc_item_update_registry::callback_address(
                    prop.model_id,
                )?;
                if !matches!(callback, Some(0x40d6b0 | 0x40c430)) || prop.vehicle_body.is_some() {
                    return Err(format!(
                        "unsupported traffic callback/owner for model{:x}",
                        prop.model_id
                    ));
                }
                if prop.traffic_speed.is_none() {
                    return Err("traffic actual speed owner absent".into());
                }
                if !advance_prop(&mut prop, &profiles, &mut combat, &mut collision, tick)? {
                    return Ok(None);
                }
                let extent = profiles
                    .extents
                    .get(&(prop.model_id as i16))
                    .ok_or("traffic model footprint missing")?;
                Ok(Some((
                    prop.collision_order,
                    fighting_force_pc_core::pc_vehicle_contact::VehicleFootprint {
                        position: [prop.source_position.x, prop.source_position.z],
                        heading: prop.source_heading,
                        half_extent: [extent[0] as i16, extent[1] as i16],
                    },
                )))
            })?;
            if let Some((order, footprint)) = contact {
                if let crate::vehicle_actor_contact::ContactDispatch::Deferred { slot, reason } =
                    crate::vehicle_actor_contact::dispatch(
                        world,
                        &mut combat,
                        footprint,
                        stage_index,
                        tick,
                    )?
                {
                    world
                        .resource_mut::<crate::telemetry::Telemetry>()
                        .record_event(
                            tick,
                            "vehicle_contact_pending",
                            &format!("traffic={order} victim={slot} {reason}"),
                        );
                }
            }
            Ok(())
        })
    })
}

fn advance_prop(
    prop: &mut Prop,
    profiles: &TrafficProfiles,
    combat: &mut CombatDirector,
    collision: &mut WorldCollision,
    tick: u64,
) -> Result<bool, String> {
    if matches!(prop.model_id, 0x55..=0x58) {
        advance_broken(prop)?;
        return Ok(false);
    }
    let mut jeep = JeepUpdate {
        model: prop.model_id,
        x: prop.source_position.x,
        heading: prop.source_heading,
        speed: prop.traffic_speed.unwrap(),
    };
    let mut words = [0; 3];
    if pc_stage_object_updates::jeep_wraps_next(&jeep) {
        for word in &mut words {
            *word = combat.shared_random_word();
        }
        info!(
            "PC traffic wrap at tick {} order {} model {:#x} words {:?}",
            tick, prop.collision_order, jeep.model, words
        );
    }
    let tick = pc_stage_object_updates::tick_jeep(
        &mut jeep,
        &profiles.tables.choices,
        &profiles.tables.profiles,
        &words,
    )?;
    prop.model_id = jeep.model;
    prop.source_position.x = jeep.x;
    prop.traffic_speed = Some(jeep.speed);
    if let Some(profile) = tick.rebind {
        prop.collision_code = profile.collision_code;
        prop.health = i32::from(profile.variant);
        let selector = pc_object_collision::definition_point_probe_selector(
            collision.executable(), jeep.model as i16,
        )?;
        collision.set_object_point_probe_selector(prop.collision_order, i16::from(selector))?;
    }
    let extent = *profiles
        .extents
        .get(&(jeep.model as i16))
        .ok_or("traffic rebound footprint missing")?;
    collision.update_traffic_record(
        prop.collision_order,
        prop.source_position,
        jeep.heading as u16,
        extent,
        prop.collision_code,
    )?;
    Ok(true)
}

fn advance_broken(prop: &mut Prop) -> Result<(), String> {
    let Some(body) = prop.jeep_body else {
        return Err(format!(
            "broken traffic model {:#x} lacks PC jeep state",
            prop.model_id
        ));
    };
    let mut motion = BouncingObject {
        x_fixed: prop.source_position.x,
        y_fixed: prop.bounce_y_fixed,
        heading: prop.source_heading,
        y_angle: prop.bounce_angle,
        bounces_left: body.object_field_16,
        horizontal_speed: prop.traffic_speed.unwrap(),
        vertical_speed: body.object_field_20,
    };
    pc_stage_object_updates::tick_bouncing_object(&mut motion);
    prop.source_position.x = motion.x_fixed;
    prop.bounce_y_fixed = motion.y_fixed;
    prop.bounce_angle = motion.y_angle;
    prop.traffic_speed = Some(motion.horizontal_speed);
    let body = prop.jeep_body.as_mut().unwrap();
    body.object_field_16 = motion.bounces_left;
    body.object_field_20 = motion.vertical_speed;
    Ok(())
}
