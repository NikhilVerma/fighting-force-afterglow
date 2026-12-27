//! Shared PC 00439440 -> 004391c0 object contacts for thrown equipment.
//! Contact kind is zero in this route, unlike a held bat or gun projectile.
use super::super::{Prop, StageRun};
use super::super::{world_items::WorldItems, world_effects::WorldEffects};
use crate::{enemy_combat::CombatDirector, game_audio::SoundCueQueue};
use fighting_force_pc_core::{pc_breakable_box::{self, MetalBox, Event as BoxEvent},
    pc_breakable_prop::{PropCollision, PropObject, PropWorld}};

pub(super) fn apply(
    prop: &mut Prop, point: [i32; 3], heading: i16, bonus: &mut i16,
    special_object: bool, run: &mut StageRun, exe: &[u8], camera: i16,
    items: &mut WorldItems, effects: &mut WorldEffects, combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) -> Result<bool, String> {
    let code = prop.collision_code;
    apply_with_code(code, prop, point, heading, bonus, special_object, run, exe,
        camera, items, effects, combat, sounds)
}

/// Source37CE0 selects C6D240 from the LIVE collision record, independently of
/// the scene object's physical collider. Ordinary thrown-item callers retain
/// `apply`; movement passes that already-selected code explicitly. This does
/// not supply the missing independent map-record counter/gate mutation owner.
pub(super) fn apply_with_code(
    code: i8, prop: &mut Prop, point: [i32; 3], heading: i16, bonus: &mut i16,
    special_object: bool, run: &mut StageRun, exe: &[u8], camera: i16,
    items: &mut WorldItems, effects: &mut WorldEffects, combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) -> Result<bool, String> {
    apply_optional_actor(code,prop,point,Some((bonus,heading)),false,special_object,run,exe,camera,items,effects,combat,sounds)
}
///Shared null/real actor callback services. Actor absence does not allocate a
///discarded Fighter/bonus owner; point-kind policy stays with the caller.
pub(super) fn apply_optional_actor(
    code:i8,prop:&mut Prop,point:[i32;3],mut actor:Option<(&mut i16,i16)>,projectile_contact:bool,
    special_object:bool,run:&mut StageRun,exe:&[u8],camera:i16,items:&mut WorldItems,
    effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue,
)->Result<bool,String>{
    apply_optional_actor_with_following(code,prop,point,actor,projectile_contact,special_object,run,exe,camera,items,effects,combat,sounds,None)
}
///The optional reference is the actual following source scene model owner.
///Missing required ownership fails before source effects, damage or RNG.
pub(super) fn apply_optional_actor_with_following(
    code:i8,prop:&mut Prop,point:[i32;3],mut actor:Option<(&mut i16,i16)>,projectile_contact:bool,
    special_object:bool,run:&mut StageRun,exe:&[u8],camera:i16,items:&mut WorldItems,
    effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue,
    mut following_model:Option<&mut i32>,
)->Result<bool,String>{
    if code==9&&prop.model_id==0x310&&following_model.is_none(){return Err("model310 callback requires actual following scene model owner".into())}
    let heading=actor.as_ref().map_or(0,|(_,heading)|*heading);
    match code {
        8 => {
            super::super::bottle_dispenser::hit(prop.source_position,point,projectile_contact,camera,items,effects,combat,sounds)?;
            Ok(true)
        },
        6 => {
            let position = [prop.source_position.x, prop.bounce_y_fixed, prop.source_position.z];
            let mut object = MetalBox { hits_minus_one: (prop.health - 1) as i16,
                collision_code: i16::from(prop.collision_code), model_id: prop.model_id,
                x: position[0], y: position[1], z: position[2], object_flags_16: prop.impact_ticks };
            let mut events = Vec::new();
            pc_breakable_box::hit(&mut object, point, actor.as_mut().map(|(bonus,_)|&mut **bonus), heading, &[0;9], &mut events);
            if let Some((model, point)) = events.iter().find_map(|event| match *event {
                BoxEvent::Impact(model,x,y,z) => Some((model,[x,y,z])), _ => None,
            }) { items.spawn_impact_flash(model, point, camera)?; }
            if let Some(model) = effects.metal_box_events(exe, &mut events, combat, sounds, position)? {
                // Source 00431290 returns -1 when the pool is full. The
                // contact and destroyed collider still take effect.
                let _ = items.spawn_corpse_drop(model, prop.source_position, 0);
            }
            prop.model_id = object.model_id; prop.collision_code = object.collision_code as i8;
            prop.health = i32::from(object.hits_minus_one) + 1; prop.impact_ticks = object.object_flags_16;
            Ok(true)
        }
        9 => {
            let mut collision = PropCollision { hits_minus_one: (prop.health - 1) as i16,
                collision_code: i16::from(prop.collision_code) };
            let mut object = PropObject { model: prop.model_id,
                position: [prop.source_position.x,prop.bounce_y_fixed,prop.source_position.z],
                flags_16: prop.impact_ticks, timer_1a: prop.smoke_ticks, following_model: following_model.as_deref().copied().unwrap_or(0x37) };
            let mut world = PropWorld { effect_flag: run.prop_effect_frames, shake: run.prop_shake,
                special_active: u8::from(run.scripted_sequence.state.script_locked),
                is_special_object: special_object };
            super::super::prop_damage::apply(&mut collision, &mut object, point, actor.as_mut().map(|(bonus,heading)|(&mut **bonus,*heading)),
                &mut world, exe,camera,items,effects,combat,sounds)?;
            if let Some(owner)=following_model.as_deref_mut(){*owner=object.following_model;}
            prop.model_id = object.model; prop.collision_code = collision.collision_code as i8;
            prop.health = i32::from(collision.hits_minus_one) + 1;
            prop.impact_ticks = object.flags_16; prop.smoke_ticks = object.timer_1a;
            run.prop_effect_frames = world.effect_flag; run.prop_shake = world.shake;
            if world.is_special_object { run.scripted_sequence.state.script_locked = world.special_active != 0; }
            Ok(true)
        }
        17 => super::super::vending_damage::hit_optional_actor(prop,point,actor.as_mut().map(|(bonus,heading)|(*heading,&mut **bonus)),projectile_contact,
            exe,camera,items,effects,combat,sounds),
        _ => Ok(false),
    }
}
