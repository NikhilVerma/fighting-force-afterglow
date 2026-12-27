//! Shared PC projectile-to-stage-object dispatch for firearms and missiles.
//! 0040de60 selects a map record; 0043c1c0 forwards its impact point.

use super::super::{
    content::StageBlueprint,
    enemy_combat::CombatDirector,
    object_contact::CarBodyHit,
    world_collision::WorldCollision,
};
use super::{Prop, world_effects::WorldEffects, world_items::WorldItems};
use crate::game_audio::SoundCueQueue;
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_breakable_box::{self, Event as BoxEvent, MetalBox},
    pc_item_projectile_impacts::{MapImpactRecord, map_impact},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectileMapOutcome {
    Terrain,
    ///43C1C0 dispatched an actual non-Prop record. Null23/24 are valid
    ///no-effect callbacks; their source counter remains on WorldCollision.
    SceneRecord {record:usize,scene_slot:Option<usize>,collision_code:i16,callback_result:i32},
    Car {
        mpd_offset: usize,
        hit: CarBodyHit,
        model: i32,
        health: i32,
        pickup_slot: Option<usize>,
    },
    MetalBox {
        mpd_offset: usize,
        model: i32,
        health: i32,
        impact_slot: Option<usize>,
        pickup_slot: Option<usize>,
    },
    Explosive {mpd_offset:usize,model:i32,health:i32,cleared_script_lock:bool},
    Fixture { mpd_offset: usize, model: i32, health: i32, collision_code: i8 },
    CallbackPending { code: i16, mpd_offset: usize },
}

pub fn apply_projectile_map_hit(
    collision: &mut WorldCollision,
    stage: &StageBlueprint,
    run: &mut crate::stage_flow::StageRun,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    props: &mut Query<&mut Prop>,
    record: i32,
    model: i32,
    point: [i32; 3],
    camera_heading: i16,
    mut sequence_objects: Option<&mut crate::scripted_object_runtime::SequenceObjects>,
) -> Result<ProjectileMapOutcome, String> {
    let Some(index)=usize::try_from(record).ok().filter(|&at|at<collision.source_collision_count())else{
        return Ok(ProjectileMapOutcome::Terrain);
    };
    let Some(target)=collision.callback_target(index)else{return Ok(ProjectileMapOutcome::Terrain)};
    let physical_order=if let crate::world_collision::CollisionCallbackTarget::AppendedObject{order}=target{Some(order)}else{None};
    let represented=physical_order.is_some_and(|order|props.iter().any(|prop|prop.collision_order==order));
    if !represented {
        //43C1C0's record counter/gate and linked object are distinct owners.
        //Scene-only records never borrow a nearby Prop's normalized health.
        let raw=collision.runtime_record(index,run.exit_barrier_open(),
            run.section==crate::stage_flow::StageSection::GateOpened,None)?;
        let counter=if physical_order.is_some(){collision.unrepresented_object_counter(index)?}
            else{collision.map_counter(index).ok_or("projectile independent map counter absent")?};
        let mut source=MapImpactRecord{object_present:true,collision_code:raw.collision_gate,hits_minus_one:counter};
        let Some(callback)=map_impact(&mut source,Some(model),point)else{return Ok(ProjectileMapOutcome::Terrain)};
        //Publish source FFFF BEFORE the callback, including the null-actor
        //guarded scene callbacks. Firearm499..503/1F8 preserve their counter.
        if physical_order.is_some(){collision.set_unrepresented_object_counter(index,source.hits_minus_one)?;}
        else{collision.set_map_counter(index,source.hits_minus_one)?;}
        let scene_slot=collision.linked_scene_slot(index);
        let result=match callback.collision_code{
            0|2|3=>0,
            23|24=>{
                //43F900 and43FA00 return0 when param4 isNULL. Resolve the
                //actual initialized row but do not activate/move it or its child.
                let slot=scene_slot.ok_or("null projectile scene record lacks exact linked slot")?;
                sequence_objects.as_deref().ok_or("null projectile scene record lacks canonical ordered rows")?
                    .ordered_row(slot).ok_or("null projectile scene record linked row absent")?;
                0
            }
            code=>return Err(format!("projectile record{index} callback{code} requires its actual non-Prop owner service")),
        };
        return Ok(ProjectileMapOutcome::SceneRecord{record:index,scene_slot,collision_code:callback.collision_code,callback_result:result});
    }
    let order=physical_order.ok_or("represented projectile target lacks physical record identity")?;
    let Some(mut prop) = props.iter_mut().find(|prop| prop.collision_order == order) else {
        return Err(format!("projectile map record {record} lost its canonical Prop"));
    };
    let mut source = MapImpactRecord {
        object_present: true,
        collision_code: i16::from(prop.collision_code),
        hits_minus_one: (prop.health - 1) as i16,
    };
    let Some(callback) = map_impact(&mut source, Some(model), point) else {
        return Ok(ProjectileMapOutcome::Terrain);
    };
    //43C1C0 commits its optionalFFFF counter BEFORE invoking the callback.
    prop.health=i32::from(source.hits_minus_one)+1;
    //43C5B0 is a successful source no-effect callback even when this
    //record is represented by a Prop. Keep43C1C0's preceding counter write.
    if matches!(callback.collision_code,0|2|3){
        return Ok(ProjectileMapOutcome::Fixture{mpd_offset:prop.source_mpd_offset,
            model:prop.model_id,health:prop.health,collision_code:prop.collision_code});
    }
    if matches!(callback.collision_code,1|7|11|12|13|14|15|16|18|19)
        ||(callback.collision_code==10&&source.hits_minus_one<0){
        dispatch_null_actor_prop(collision,stage,run,items,effects,combat,sounds,&mut prop,
            callback.collision_code,[point[0],point[1],point[2],0],camera_heading,sequence_objects)?;
        return Ok(ProjectileMapOutcome::Fixture{mpd_offset:prop.source_mpd_offset,model:prop.model_id,
            health:prop.health,collision_code:prop.collision_code});
    }
    if callback.collision_code == 20 {
        super::wall_gate_damage::hit(&mut prop, source.hits_minus_one, point,
            None, run, collision.executable(), camera_heading, items, effects, combat, sounds)?;
        return Ok(ProjectileMapOutcome::Fixture { mpd_offset: prop.source_mpd_offset,
            model: prop.model_id, health: prop.health, collision_code: prop.collision_code });
    }
    if callback.collision_code == 8 {
        prop.health=i32::from(source.hits_minus_one)+1;
        super::bottle_dispenser::hit(prop.source_position,point,true,camera_heading,
            items,effects,combat,sounds)?;
        return Ok(ProjectileMapOutcome::Fixture {mpd_offset:prop.source_mpd_offset,
            model:prop.model_id,health:prop.health,collision_code:prop.collision_code});
    }
    if callback.collision_code == 5 {
        // 0043c1c0 dispatches the same 0043c5c0 fixture callback as melee,
        // with a null attacker. Keep the projectile's counter override and
        // publish replacement collision geometry as well as the visible model.
        let definition=stage.props.iter().find(|source|source.collision_order==prop.collision_order)
            .and_then(|source|source.fixture.as_ref()).ok_or("projectile fixture profile not loaded")?;
        super::fixture_damage::apply_to_prop(&mut prop,source.hits_minus_one,point,
            None,run,definition,collision,camera_heading,items,effects,combat,sounds)?;
        return Ok(ProjectileMapOutcome::Fixture {mpd_offset:prop.source_mpd_offset,
            model:prop.model_id,health:prop.health,collision_code:prop.collision_code});
    }
    if callback.collision_code == 17 {
        prop.health = i32::from(source.hits_minus_one) + 1;
        let mut discarded_bonus = 0;
        // Source0043c1c0 passes no attacker and only three point words.
        // The fourth word is undefined stack contents; the native firearm
        // route explicitly uses the nonzero contact-sound branch. This is
        // an audio choice, not a recovered source projectile flag.
        if super::vending_damage::hit(&mut prop,point,0,true,&mut discarded_bonus,
            collision.executable(),camera_heading,items,effects,combat,sounds)? {
            return Ok(ProjectileMapOutcome::Fixture {mpd_offset:prop.source_mpd_offset,
                model:prop.model_id,health:prop.health,collision_code:prop.collision_code});
        }
        return Ok(ProjectileMapOutcome::CallbackPending {code:17,mpd_offset:prop.source_mpd_offset});
    }
    if callback.collision_code == 9 {
        let special=sequence_objects.as_deref().is_some_and(|objects|objects.is_retained_truck(prop.source_mpd_offset));
        let mut following=if prop.model_id==0x310{Some(sequence_objects.as_deref_mut().ok_or("projectile310 canonical scene owner absent")?
            .model310_following_placement(prop.source_mpd_offset)?)}else{None};
        use fighting_force_pc_core::pc_breakable_prop::{PropCollision,PropObject,PropWorld};
        let mut source_collision = PropCollision { hits_minus_one:source.hits_minus_one,
            collision_code:callback.collision_code };
        let mut object = PropObject { model:prop.model_id,
            position:[prop.source_position.x,prop.bounce_y_fixed,prop.source_position.z],
            flags_16:prop.impact_ticks,timer_1a:prop.smoke_ticks,following_model:following.as_deref().copied().unwrap_or(0x37) };
        let mut world = PropWorld {effect_flag:run.prop_effect_frames,shake:run.prop_shake,
            special_active:u8::from(run.scripted_sequence.state.script_locked),
            is_special_object:special};
        super::prop_damage::apply(&mut source_collision,&mut object,point,None,&mut world,
            collision.executable(),camera_heading,items,effects,combat,sounds)?;
        if let Some(owner)=following.as_deref_mut(){*owner=object.following_model;}
        prop.model_id=object.model;prop.health=i32::from(source_collision.hits_minus_one)+1;
        prop.collision_code=source_collision.collision_code as i8;
        prop.impact_ticks=object.flags_16;prop.smoke_ticks=object.timer_1a;
        run.prop_effect_frames=world.effect_flag;run.prop_shake=world.shake;
        if world.is_special_object {run.scripted_sequence.state.script_locked=world.special_active!=0;}
        return Ok(ProjectileMapOutcome::Fixture {mpd_offset:prop.source_mpd_offset,
            model:prop.model_id,health:prop.health,collision_code:prop.collision_code});
    }
    if callback.collision_code == 22 {
        dispatch_null_actor_prop(collision,stage,run,items,effects,combat,sounds,&mut prop,
            22,[point[0],point[1],point[2],0],camera_heading,sequence_objects)?;
        return Ok(ProjectileMapOutcome::Fixture{mpd_offset:prop.source_mpd_offset,
            model:prop.model_id,health:prop.health,collision_code:prop.collision_code});
    }
    if callback.collision_code == 21 {
        //0043c1c0 supplies no attacker; its fourth point word is stale stack
        //data. Retain the existing explicit zero-stack native audio branch.
        prop.health=i32::from(source.hits_minus_one)+1;
        let result=super::explosive_prop_damage::apply_to_prop(&mut prop,
            [point[0],point[1],point[2],0],None,run,collision.executable(),
            camera_heading,items,effects,combat,sounds)?;
        return Ok(ProjectileMapOutcome::Explosive {mpd_offset:prop.source_mpd_offset,
            model:prop.model_id,health:prop.health,cleared_script_lock:result.cleared_script_lock});
    }
    if callback.collision_code == 6 {
        let position = [prop.source_position.x, prop.bounce_y_fixed, prop.source_position.z];
        let mut metal = MetalBox {
            hits_minus_one: source.hits_minus_one,
            collision_code: callback.collision_code,
            model_id: prop.model_id,
            x: position[0],
            y: position[1],
            z: position[2],
            object_flags_16: prop.impact_ticks,
        };
        let mut events = Vec::new();
        pc_breakable_box::hit(&mut metal, point, None, 0, &[0; 9], &mut events);
        let impact = events.iter().find_map(|event| match event {
            BoxEvent::Impact(model, x, y, z) => Some((*model, [*x, *y, *z])),
            _ => None,
        }).ok_or("PC metal box callback omitted impact item")?;
        let impact_slot = items.spawn_impact_flash(impact.0, impact.1, camera_heading)?;
        let pickup_model = effects.metal_box_events(
            collision.executable(), &mut events, combat, sounds, position,
        )?;
        let pickup_slot = pickup_model.and_then(|model| {
            items.spawn_corpse_drop(model, prop.source_position, 0).ok()
        });
        prop.model_id = metal.model_id;
        prop.collision_code = metal.collision_code as i8;
        prop.health = i32::from(metal.hits_minus_one) + 1;
        prop.impact_ticks = metal.object_flags_16;
        return Ok(ProjectileMapOutcome::MetalBox {
            mpd_offset: prop.source_mpd_offset,
            model: prop.model_id,
            health: prop.health,
            impact_slot,
            pickup_slot,
        });
    }
    if callback.collision_code != 10 {
        return Ok(ProjectileMapOutcome::CallbackPending {
            code: callback.collision_code,
            mpd_offset: prop.source_mpd_offset,
        });
    }
    if source.hits_minus_one < 0 {
        return Err("code-10 negative-counter projectile breakup is not joined to Bevy".into());
    }
    let stage_state = stage.stage_id.campaign_index()
        .ok_or("active stage has no PC campaign index")? as i32;
    let prop = &mut *prop;
    // 0043c1c0 passes a null attacker and initializes only three point
    // words. Its fourth word is stale stack data; use zero as the explicit
    // native value (the directly checked zero-stack PC branch).
    let (hit, pickup_slot) = prop.contact_car(
        point, 0, 0, camera_heading, stage_state, collision.executable(),
        items, effects, combat, sounds,
    )?;
    Ok(ProjectileMapOutcome::Car {
        mpd_offset: prop.source_mpd_offset,
        hit,
        model: prop.model_id,
        health: prop.health,
        pickup_slot,
    })
}

///Callback ONLY for40AB20's already-forced record. No counter is overridden
///here, and no attacker/Fighter/bonus field is invented for a null parameter4.
pub(crate) fn apply_null_actor_record(
    collision:&mut WorldCollision,stage:&StageBlueprint,run:&mut crate::stage_flow::StageRun,
    items:&mut WorldItems,effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue,
    props:&mut Query<&mut Prop>,record:usize,point:[i32;3],camera_heading:i16,
    mut sequence_objects:Option<&mut crate::scripted_object_runtime::SequenceObjects>,
)->Result<i32,String>{
    apply_null_actor_record_with_kind(collision,stage,run,items,effects,combat,sounds,props,record,
        [point[0],point[1],point[2],0],camera_heading,sequence_objects)
}
fn apply_null_actor_record_with_kind(
    collision:&mut WorldCollision,stage:&StageBlueprint,run:&mut crate::stage_flow::StageRun,
    items:&mut WorldItems,effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue,
    props:&mut Query<&mut Prop>,record:usize,point:[i32;4],camera_heading:i16,
    mut sequence_objects:Option<&mut crate::scripted_object_runtime::SequenceObjects>,
)->Result<i32,String>{
    let target=collision.callback_target(record);
    let raw_gate=collision.runtime_record(record,run.exit_barrier_open(),run.section==crate::stage_flow::StageSection::GateOpened,None)?.collision_gate;
    let physical=collision.object_order_for_record(record);
    let code=if let Some(order)=physical{
        props.iter().find(|p|p.collision_order==order).map_or(raw_gate,|p|i16::from(p.collision_code))
    }else{raw_gate};
    //43F900 tests param4 FIRST; a literalNULL actor is a proven return0,
    //including canonical chairs which deliberately have no Prop owner.
    if matches!(code,0|2|3|23){return Ok(0)}
    let Some(target)=target else{return Ok(0)};
    let mut prop=props.iter_mut().find(|p|target.matches_prop(p)).ok_or_else(||format!("null-actor callback{code} record{record} lacks its canonical scene owner"))?;
    if physical.is_none(){return Err(format!("null-actor callback{code} MPD record{record} requires its independent map counter/gate services"))}
    dispatch_null_actor_prop(collision,stage,run,items,effects,combat,sounds,&mut prop,code,point,camera_heading,sequence_objects)
}
fn dispatch_null_actor_prop(
    collision:&mut WorldCollision,stage:&StageBlueprint,run:&mut crate::stage_flow::StageRun,
    items:&mut WorldItems,effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue,
    prop:&mut Prop,code:i16,point:[i32;4],camera_heading:i16,
    mut sequence_objects:Option<&mut crate::scripted_object_runtime::SequenceObjects>,
)->Result<i32,String>{
    use super::native_map_contact::{self,RecordBinding,MapContactServices};
    let fixture=stage.props.iter().find(|source|source.collision_order==prop.collision_order).and_then(|source|source.fixture.as_ref());
    let special=sequence_objects.as_deref().is_some_and(|objects|objects.is_retained_truck(prop.source_mpd_offset));
    let exe=collision.executable_handle();let stage_index=stage.stage_id.campaign_index().ok_or("null-actor callback stage index absent")? as i32;
    if code==9&&prop.model_id==0x310{
        let following=sequence_objects.as_deref_mut().ok_or("null-actor310 actual scene owner absent")?
            .model310_following_placement(prop.source_mpd_offset)?;
        return native_map_contact::dispatch_model310_contact(prop,None,point,following,MapContactServices{
            collision,run,items,effects,combat,sounds,exe:&exe,camera:camera_heading,heading:0,stage_index,sequence:true,special,fixture,scene_rows:None});
    }
    native_map_contact::dispatch_without_actor(i8::try_from(code).map_err(|_|"null-actor callback code exceeds source byte")?,
        RecordBinding::PhysicalProp,prop,point,MapContactServices{collision,run,items,effects,combat,sounds,exe:&exe,
            camera:camera_heading,heading:0,stage_index,sequence:sequence_objects.is_some(),special,fixture,
            scene_rows:if code==22{sequence_objects.as_deref_mut().map(|rows|rows.ordered_rows_mut())}else{None}})
}






