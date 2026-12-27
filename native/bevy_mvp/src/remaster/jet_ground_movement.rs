//! Jet's ordinary0042a320 movement choice, including live10B preselection.
//! Body/heading/playback remain the existing ECS owners; only named planner
//! deadlines/aliases and action counters are retained here.
use crate::actor_contact_history::ActorContactHistory;
use bevy::prelude::*;
use crate::{character_visual::CharacterAssets,content::CharacterId,
    game::{Body,EnemyBrain,world_items::{EnemyEquipment,WorldItems}},
    source_action_playback::SourceActionPlayback,world_collision::FixedPoint};
use fighting_force_pc_core::{pc_enemy_movement::{self,MovementInput,MovementDecision,NearbyActor},
    pc_collision::RuntimeShape,pc_actor_spawn::{AnimationRequest,decide_animation}};
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JetActionState {pub event_count:i16}
impl JetActionState {
    pub(crate) fn select_action(&mut self,art:&CharacterAssets,playback:&mut SourceActionPlayback,contacts:&mut ActorContactHistory,slot:u16)
        ->Result<bool,String>{
        let selected=playback.select(art,CharacterId::Jet,slot)?;
        contacts.clear_on_selection(selected);if selected{self.event_count=0;}Ok(selected)
    }
}
#[derive(Component,Clone,Copy,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JetMovementState {
    pub default_action:i32,pub approach_action:i32,pub next_attack_at:i32,
    pub avoidance_until:i32,pub avoidance_marker:i32,
}
pub(crate) struct MovementServices<'a> {
    pub art:&'a CharacterAssets,pub executable:&'a [u8],pub items:&'a WorldItems,
    pub equipment:&'a EnemyEquipment,pub shapes:&'a [RuntimeShape],pub actors:&'a [NearbyActor;6],
    pub slot:u8,pub target:FixedPoint,pub target_mode:i32,pub target_index:i32,
    pub flags:u32,pub tick:i32,
}
///Shared0042d970 behavior, including sparse bindings, aliases and sidestep
///locks. Selection resets counters only if00437a60 actually accepts it.
pub(crate) fn request_action(art:&CharacterAssets,items:&WorldItems,equipment:&EnemyEquipment,
    state:&mut JetMovementState,playback:&mut SourceActionPlayback,counters:&mut JetActionState,contacts:&mut ActorContactHistory,
    tick:i32,slot:i32)->Result<bool,String> {
    let model=|slot:Option<usize>|->Result<Option<i32>,String>{let Some(slot)=slot else{return Ok(None)};
        let item=items.slots.get(slot).ok_or("Jet held alias outside source pool")?;
        if item.model_id<0{return Err("Jet held alias points at a free item".into())}Ok(Some(item.model_id))};
    let decision=decide_animation(AnimationRequest{character_type:48,primary_item_id:model(equipment.left)?,
        secondary_item_id:model(equipment.right)?,current_slot:playback.action(),
        current_frame:if playback.finished(){-1}else{0},base_slot:state.default_action,
        alternate_slot:state.approach_action,turn_lock_kind:state.avoidance_marker,turn_lock_expiry:state.avoidance_until},
        slot,tick,|slot|u16::try_from(slot).ok().is_some_and(|slot|art.bound_action_clip(CharacterId::Jet,slot).is_some()));
    let selected=if let Some(slot)=decision.selected_slot {
        counters.select_action(art,playback,contacts,u16::try_from(slot).map_err(|_|"invalid Jet action")?)?
    }else{false};
    state.avoidance_marker=decision.turn_lock_kind;state.avoidance_until=decision.turn_lock_expiry;
    Ok(selected)
}
pub(crate) fn advance(body:&Body,brain:&mut EnemyBrain,state:&mut JetMovementState,
    playback:&mut SourceActionPlayback,counters:&mut JetActionState,contacts:&mut ActorContactHistory,services:MovementServices<'_>)
    ->Result<MovementDecision,String> {
    if brain.source_type!=48{return Err("Jet movement received another actor type".into())}
    let input=MovementInput{character_type:48,x_fixed_16_16:body.source_position.x,z_fixed_16_16:body.source_position.z,
        target_x_fixed_16_16:services.target.x,target_z_fixed_16_16:services.target.z,heading:brain.heading_index as i16,
        current_slot:playback.action(),slot_variant:state.default_action,frame:if playback.finished(){-1}else{0},
        desired_slot:state.approach_action,target_mode:services.target_mode,target_index:services.target_index,
        flags:services.flags,tick:services.tick,timer_b0:state.next_attack_at,timer_d0:state.avoidance_until,
        marker_d4:state.avoidance_marker,run_slot_available:services.art.bound_action_clip(CharacterId::Jet,0x57).is_some()};
    let decision=pc_enemy_movement::plan_with_actors_select(services.executable,input,services.shapes,
        usize::from(services.slot),services.actors,|slot,heading|{
            brain.heading_index=heading as u16;
            request_action(services.art,services.items,services.equipment,state,playback,counters,contacts,services.tick,i32::from(slot))?;
            Ok(if playback.finished(){-1}else{0})
        })?;
    brain.heading_index=decision.heading as u16;
    if let Some(slot)=decision.requested_slot {
        request_action(services.art,services.items,services.equipment,state,playback,counters,contacts,services.tick,slot)?;
    }
    Ok(decision)
}




