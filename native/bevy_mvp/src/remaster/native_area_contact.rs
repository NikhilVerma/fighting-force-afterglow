//! Native00439440 first-contact continuation. This is NOT40F400 splash or
//!40F7F0 firearm damage. Callers borrow real actors and persistent map flags.
use super::*;
use crate::hit_reaction::ReactionClip;
use super::vulkan_outgoing::{OutgoingNpc,OutgoingPlayer,OutgoingServices,DedicatedNpcState};
use fighting_force_pc_core::pc_free_item_actor_contact::{self,FreeItemActor};

///Only immutable source motion gates not otherwise owned by OutgoingPlayer.
///Populate from the actual actor pose/counter, never a health-based heuristic.
#[derive(Clone,Copy,Debug)]
pub(crate) struct AreaMotion {pub grace:i16,pub vertical_sum:i32,pub loaded:bool}
///Same callback's real scene/map dispatcher. It receives a persistent actor+52
///word and point fourth-word0. Return true ONLY for a NONZERO391C0 callback
///result. A geometric dispatch may return0 while still setting owner8000;
///then39440 continues to actor selection. Commit the bit before nested dispatch.
pub(crate) trait AreaMap {
    fn object_contact(&mut self,owner:i16,point:[i32;4],contacts:&mut crate::actor_contact_history::ActorContactHistory,
        services:&mut OutgoingServices<'_>)->Result<bool,String>;
}

///The real reciprocal58 link owner. Selection stays on the victim's one
///playback; this service mutates only the actually linked bike.
pub(crate) trait AreaMounts{
    fn unlink_bike(&mut self,rider:Entity,mount:&MountedRider)->Result<(),String>;
}
pub(crate) struct BikeMounts<'a,'w,'s,F:bevy::ecs::query::QueryFilter>{
    pub bikes:&'a mut Query<'w,'s,&'static mut BikeActor,F>,
}
impl<F:bevy::ecs::query::QueryFilter> AreaMounts for BikeMounts<'_,'_,'_,F>{
    fn unlink_bike(&mut self,rider:Entity,mount:&MountedRider)->Result<(),String>{
        let mut bike=self.bikes.get_mut(mount.bike).map_err(|_|"39440 mounted victim lacks its actual bike owner")?;
        if bike.rider!=rider{return Err("39440 mounted victim/bike reciprocal identity mismatch".into())}
        bike.motion.unlink();Ok(())
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum AreaPairEvent{DamageHolder,AliveHeavyVictim,DeadNpcVictim}
pub(crate) trait AreaPairs{
    fn transition(&mut self,event:AreaPairEvent,victim:ActorSlot)->Result<(),String>;
}
///The one real pair-resource borrow, shared across all item callbacks.
pub(crate) struct PairOwners<'a>{
    pub player:&'a mut PlayerGrapple,
    pub enemy:&'a mut enemy_grab::EnemyGrab,
}
impl AreaPairs for PairOwners<'_>{
    fn transition(&mut self,event:AreaPairEvent,victim:ActorSlot)->Result<(),String>{
        match event{
            AreaPairEvent::DamageHolder=>{
                self.player.damage_holder_link(victim);
                self.enemy.damage_holder_link(victim);
                //43C380 tests holding target for NONZERO. EnemyGrab's real
                //victim is player0, so that valid source branch retains it.
            }
            AreaPairEvent::AliveHeavyVictim=>{self.player.clear_victim_link(victim);self.enemy.clear_victim_link(victim);}
            AreaPairEvent::DeadNpcVictim=>{self.player.clear_pair_containing_victim(victim);self.enemy.clear_pair_containing_victim(victim);}
        }
        Ok(())
    }
}

///First object scan and actor selection, preserving source slot order. The
///motion arrays are indexed by actual actor slot, not roster-vector position.
///This function holds no copied HP/reaction state across calls.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum AreaSelection {None,Object,Actor(u8)}

pub(crate) fn select(
    owner:i16,point:[i32;3],contacts:&mut crate::actor_contact_history::ActorContactHistory,game_mode:i32,
    players:&[OutgoingPlayer<'_>],npcs:&[OutgoingNpc<'_>],motion:&[Option<AreaMotion>;8],
    services:&mut OutgoingServices<'_>,map:&mut impl AreaMap,
)->Result<AreaSelection,String>{
    if map.object_contact(owner,[point[0],point[1],point[2],0],contacts,services)? {return Ok(AreaSelection::Object)}
    select_actors(owner,point,game_mode,players,npcs,motion,services.art)
}
fn select_actors(owner:i16,point:[i32;3],game_mode:i32,players:&[OutgoingPlayer<'_>],
    npcs:&[OutgoingNpc<'_>],motion:&[Option<AreaMotion>;8],art:&CharacterAssets)->Result<AreaSelection,String>{
    let mut actors=Vec::new();
    for p in players.iter().filter(|p|p.present){
        let slot=usize::from(p.slot);let gates=motion.get(slot).copied().flatten().ok_or("39440 player has no actual motion gates")?;
        actors.push(FreeItemActor{slot:p.slot,kind:p.actor_type,action:p.action,grace:gates.grace,
            health:i16::try_from(p.fighter.health).map_err(|_|"39440 player health exceeds source short")?,
            position:[p.position[0],p.position[2]],vertical_sum:gates.vertical_sum,loaded:gates.loaded});
    }
    for npc in npcs{
        let slot=usize::from(npc.slot.0);let gates=motion.get(slot).copied().flatten().ok_or("39440 NPC has no actual motion gates")?;
        let action=match npc.dedicated.as_ref(){
            Some(state)=>state.playback().action(),
            None=>{
                if npc.pending_reaction.as_deref().is_some_and(|p|p.new_reaction.is_some())||npc.reaction.is_some()
                    ||(npc.startup.is_some()&&!npc.pending_reaction.as_deref().is_some_and(|p|p.startup_cleared)){
                    super::npc_action_state::action_slot(npc.brain,npc.reaction.as_deref(),npc.startup,npc.pending_reaction.as_deref())
                }else if let Some(enemy_fire::WeaponPhase::Immediate{slot,..})=npc.brain.weapon_phase{i32::from(slot)}
                else if let Some(attack)=npc.fighter.attack{match attack.clip{
                    AttackClip::SourceSlot(slot)|AttackClip::SelectedHold(slot)=>i32::from(slot),AttackClip::Named(name)=>art.contact_clip_slot(npc.character,name)?,
                }}else{super::npc_action_state::action_slot(npc.brain,None,None,None)}
            },
        };
        actors.push(FreeItemActor{slot:npc.slot.0,kind:npc.brain.source_type,action,grace:gates.grace,
            health:i16::try_from(npc.fighter.health).map_err(|_|"39440 NPC health exceeds source short")?,
            position:[npc.body.source_position.x,npc.body.source_position.z],vertical_sum:gates.vertical_sum,loaded:gates.loaded});
    }
    Ok(pc_free_item_actor_contact::first_actor_contact(owner,point,game_mode,&actors).map_or(AreaSelection::None,AreaSelection::Actor))
}

fn hands(npc:&OutgoingNpc<'_>,services:&OutgoingServices<'_>)->Result<[[i32;3];2],String>{
    if let Some(cache)=services.frame_geometry{let view=cache.view(npc.entity,npc.slot);return Ok([view.joint(services.art,3,services.camera)?,view.joint(services.art,2,services.camera)?])}
    let pose=npc.pose.ok_or("39440 held NPC has no authoritative sampled pose")?;
    let origin=[npc.body.source_position.x,npc.elevation.source_fixed(),npc.body.source_position.z];
    Ok([services.art.simulation_joint_point_fixed(npc.character,pose,3,origin,npc.brain.heading_index,services.camera)?,
        services.art.simulation_joint_point_fixed(npc.character,pose,2,origin,npc.brain.heading_index,services.camera)?])
}
fn age(npc:&OutgoingNpc<'_>)->i8{match npc.dedicated.as_ref(){
    Some(DedicatedNpcState::Jet{runtime,..})=>runtime.death_age,
    Some(DedicatedNpcState::Vulkan{runtime,..})=>runtime.death_age,
    Some(DedicatedNpcState::Scripted{..})|None=>npc.death.as_ref().map(|d|d.counter as i8).or_else(||npc.pending_death.as_ref()
        .and_then(|cell|cell.as_ref().map(|d|d.counter as i8))).unwrap_or(0),
}}
///Shared432330 receiver using retained pre-controller hands, even after a
///new action selection. No actor reaction/effect policy belongs in this helper.
pub(crate) fn release_npc_hands(npc:&mut OutgoingNpc<'_>,services:&mut OutgoingServices<'_>)->Result<(),String>{
    if npc.equipment.right.is_some()||npc.equipment.left.is_some(){
        let [right,left]=hands(npc,services)?;
        npc.equipment.release_hands(services.items,right,left)?;
    }
    Ok(())
}
pub(crate) fn account_npc_death(npc:&mut OutgoingNpc<'_>,services:&mut OutgoingServices<'_>,
    run:&mut StageRun,lives:&mut PlayerLives,tick:u64,pairs:&mut impl AreaPairs)->Result<(),String>{
    let retained=if age(npc)==0&&(npc.equipment.right.is_some()||npc.equipment.left.is_some()){
        Some(hands(npc,services)?)
    }else{None};
    let death_age=match npc.dedicated.as_mut(){
        Some(DedicatedNpcState::Jet{runtime,..})=>super::npc_death::Age::Counter(&mut runtime.death_age),
        Some(DedicatedNpcState::Vulkan{runtime,..})=>super::npc_death::Age::Counter(&mut runtime.death_age),
        Some(DedicatedNpcState::Scripted{..})|None=>super::npc_death::Age::Ordinary{
            current:npc.death.as_deref_mut(),pending:npc.pending_death.as_deref_mut()},
    };
    super::npc_death::enter(super::npc_death::Receiver{slot:npc.slot,kind:npc.brain.source_type,
        fighter:npc.fighter,equipment:npc.equipment,age:death_age},retained,tick,
        super::npc_death::Services{items:services.items,combat:services.combat,sounds:services.sounds,run,lives},
        |slot|pairs.transition(AreaPairEvent::DeadNpcVictim,slot))

}
pub(crate) fn select_npc(npc:&mut OutgoingNpc<'_>,slot:u16,owner:impl Into<Option<Entity>> + Copy,tick:u64,art:&CharacterAssets)->Result<bool,String>{
    match npc.dedicated.as_mut(){
        Some(DedicatedNpcState::Scripted{playback})=>playback.select_source_action(art,npc.contacts,slot),
        Some(DedicatedNpcState::Jet{playback,counters,..})=>counters.select_action(art,playback,npc.contacts,slot),
        Some(DedicatedNpcState::Vulkan{playback,runtime})=>runtime.select_action(art,playback,npc.contacts,slot),
        None=>{
            let reaction=match slot{0x93=>EnemyReactionClip::FallRear,0xea=>EnemyReactionClip::DizzyHitFront,
                0x85=>EnemyReactionClip::HitRear,0x94|0x9a=>EnemyReactionClip::FallFront,
                0x98=>EnemyReactionClip::HitFront,0x99=>EnemyReactionClip::NullHitFrontAlternate99,
                0x119=>EnemyReactionClip::MountedHit,_=>return Err("shared contact reaction outside checked family".into())};
            let mut action=super::npc_action_state::GenericNpcAction{reaction:npc.reaction.as_deref_mut(),startup:npc.startup,
                pending:npc.pending_reaction.as_deref_mut().ok_or("39440 NPC missing persistent pending reaction")?};
            action.select(EnemyReaction::with_owner(reaction,owner.into(),tick,art.bound_action_clip(npc.character,reaction.source_slot() as u16).is_some()),art,npc.character,npc.contacts)
        }
    }
}

///Concrete ordinary/dedicated NPC response. The outer host must perform
///source owner-accounting AFTER this victim response and publish pending
///components at its existing callback barrier, not between repeated contacts.
pub(crate) fn hit_npc(
    npc:&mut OutgoingNpc<'_>,owner:impl Into<Option<Entity>> + Copy,owner_slot:u8,owner_stats:FighterStats,
    model:i32,point:[i32;3],services:&mut OutgoingServices<'_>,run:&mut StageRun,
    lives:&mut PlayerLives,tick:u64,mounts:&mut impl AreaMounts,pairs:&mut impl AreaPairs,
)->Result<(),String>{
    if npc.mounted.is_some()&&matches!(npc.brain.source_type,44..=46)
        &&!matches!(npc.dedicated,Some(DedicatedNpcState::Scripted{..})){
        return Err("39440 mounted rider lacks its authoritative scripted playback".into())
    }
    let plan=pc_free_item_actor_contact::hit_plan(services.exe,model,
        services.art.bound_action_clip(npc.character,0x93).is_some(),
        services.art.bound_action_clip(npc.character,0xea).is_some())?;
    services.sounds.push(0x4d,0xff,0x1800);
    let voice=services.effects.free_item_voice(npc.brain.source_type,services.combat);
    services.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
    if npc.equipment.has_special_hand(services.items){let [right,left]=hands(npc,services)?;npc.equipment.release_special_hands(services.items,right,left)?;}
    npc.fighter.last_damage_from=Some(owner_slot);
    services.items.spawn_impact_flash(0x361,point,services.camera.yaw)?;
    services.effects.free_item_particles(npc.brain.source_type,point,npc.brain.heading_index.wrapping_shl(5),services.combat)?;
    if let Some(base)=plan.base_damage{
        let damage=services.rules.enemy_strength(base,owner_slot,npc.slot.0,owner_stats,npc.fighter.stats,npc.fighter.health,npc.fighter.hit_total)?;
        npc.fighter.health=i32::from(damage.health);npc.fighter.hit_total=damage.hit_total;
        pairs.transition(AreaPairEvent::DamageHolder,npc.slot)?;
    }
    let slot=if npc.fighter.health<1{
        account_npc_death(npc,services,run,lives,tick,pairs)?;0x93
    }else{if plan.release_victim_item {
        pairs.transition(AreaPairEvent::AliveHeavyVictim,npc.slot)?;
        npc.fighter.hit_total=0; //Source heavy nonlethal branch clears actor+4A.
        if npc.equipment.right.is_some()||npc.equipment.left.is_some(){
            let [right,left]=hands(npc,services)?;npc.equipment.release_hands(services.items,right,left)?;
        }
    }plan.nonlethal_reaction_slot as u16};
    select_npc_then_dismount(npc,slot,owner,tick,services.art,mounts)?;
    Ok(())
}

///Shared437A60→43A6A0 receiver tail used by39440 and40F400.
///Does not perform damage or enter victim death: those callers differ there.
pub(crate) fn select_npc_then_dismount(npc:&mut OutgoingNpc<'_>,slot:u16,owner:impl Into<Option<Entity>> + Copy,
    tick:u64,art:&CharacterAssets,mounts:&mut impl AreaMounts)->Result<(),String>{
    //Source performs the normal selection first, including93 on death.
    let accepted=select_npc(npc,slot,owner,tick,art)?;
    if accepted{npc.fighter.attack=None;npc.brain.weapon_phase=None;}
    dismount_npc_after_contact(npc,owner,tick,art,mounts)
}

///43A6A0's reciprocal mount clear followed by119 selection. Callers with
///other intervening work (43A8F0) run this only at their actual final boundary.
pub(crate) fn dismount_npc_after_contact(npc:&mut OutgoingNpc<'_>,owner:impl Into<Option<Entity>> + Copy,
    tick:u64,art:&CharacterAssets,mounts:&mut impl AreaMounts)->Result<(),String>{
    if !matches!(npc.brain.source_type,44..=46)||npc.mounted.is_none(){return Ok(())}
    let pending=npc.pending_reaction.as_deref_mut().ok_or("mounted contact lacks its structural pending owner")?;
    if clear_contact_mount(npc.brain.source_type,npc.entity,npc.mounted,pending,mounts)?{
        if select_npc(npc,0x119,owner,tick,art)?{npc.fighter.attack=None;npc.brain.weapon_phase=None;}
    }
    Ok(())
}

///Only reciprocal link mutation. The caller selects119 at its source tail.
pub(crate) fn clear_contact_mount(kind:i16,entity:Entity,mount:Option<&MountedRider>,
    pending:&mut super::npc_action_state::PendingNpcReaction,mounts:&mut impl AreaMounts)->Result<bool,String>{
    let Some(mount)=mount.filter(|_|matches!(kind,44..=46)&&!pending.mounted_cleared)else{return Ok(false)};
    mounts.unlink_bike(entity,mount)?;
    pending.mounted_cleared=true;
    Ok(true)
}

///39440 tail's unusual OWNER accounting (not victim accounting).
///The owner is a real borrowed actor; repeated same-stack calls see death_age.
pub(crate) fn account_npc_owner(owner:&mut OutgoingNpc<'_>,victim:ActorSlot,
    services:&mut OutgoingServices<'_>,run:&mut StageRun,lives:&mut PlayerLives,tick:u64,pairs:&mut impl AreaPairs)->Result<(),String>{
    if victim.0<2{return Ok(())}
    if owner.fighter.health<1{account_npc_death(owner,services,run,lives,tick,pairs)?;}
    owner.hit_feedback.as_deref_mut().ok_or("39440 NPC owner lacks persistent feedback")?.record_contact(victim);
    Ok(())
}

///432330 reads the shared pre-player geometry, including retained slot data
///after source retirement. Legacy no-cache callers still use their real selected
///SimulationPose; no other player's clip/bones are substituted.
pub(crate) fn player_contact_hands(cache:Option<&cached_actor_geometry::ActorFrameGeometry>,entity:Entity,slot:ActorSlot,
    character:CharacterId,source_kind:i16,pose:Option<&SimulationPose>,position:[i32;3],heading:u16,
    art:&CharacterAssets,camera:crate::camera_heading::CameraPose)->Result<[[i32;3];2],String>{
    if character.player_source_kind().is_none(){return Err("player release has no selected bank".into())}
    if let Some(cache)=cache {let view=if source_kind==-1{cache.retained_slot_view(slot)?}else{cache.view(entity,slot)};
        return Ok([view.joint(art,3,camera)?,view.joint(art,2,camera)?]);}
    let pose=pose.ok_or("player release lacks its actual cached pose")?;
    Ok([art.simulation_joint_point_fixed(character,pose,3,position,heading,camera)?,
        art.simulation_joint_point_fixed(character,pose,2,position,heading,camera)?])
}
///Only the real player fields read/written by39440. The live item loop and
///scene receiver share this response without fabricating unused actor owners.
pub(crate) struct PlayerAreaVictim<'a>{
    pub character:CharacterId,pub slot:u8,pub action:i32,
    pub attacker_feedback:Option<&'a mut npc_hit_feedback::NpcHitFeedback>,
    pub player_feedback:Option<&'a mut TargetSelection>,
    pub fighter:&'a mut Fighter,pub stride:&'a mut PlayerStride,
    pub heading:&'a mut PlayerHeading,pub equipment:&'a mut PlayerEquipment,
    pub grapple:&'a mut player_grapple::PlayerGrapple,
    pub contacts:&'a mut ActorContactHistory,pub cached_hands:[[i32;3];2],
}
pub(crate) fn hit_player(victim:&mut OutgoingPlayer<'_>,owner_slot:u8,owner_stats:FighterStats,
    model:i32,point:[i32;3],services:&mut OutgoingServices<'_>,tick:u64,enemy_pairs:&mut enemy_grab::EnemyGrab)->Result<(),String>{
    hit_player_with_feedback(victim,owner_slot,owner_stats,model,point,services,tick,enemy_pairs,None)
}
fn hit_player_with_feedback(victim:&mut OutgoingPlayer<'_>,owner_slot:u8,owner_stats:FighterStats,
    model:i32,point:[i32;3],services:&mut OutgoingServices<'_>,tick:u64,enemy_pairs:&mut enemy_grab::EnemyGrab,
    attacker_feedback:Option<&mut npc_hit_feedback::NpcHitFeedback>)->Result<(),String>{
    let character=u16::try_from(victim.actor_type).ok().and_then(CharacterId::from_pc_actor_type)
        .filter(|id|id.player_source_kind()==Some(victim.actor_type)).ok_or("39440 player has no actual selected source bank")?;
    let shared=services.grapple.take().ok_or("39440 player response lacks shared relations")?;
    let result=hit_player_parts(&mut PlayerAreaVictim{character,slot:victim.slot,action:victim.action,attacker_feedback,player_feedback:None,
        fighter:victim.fighter,stride:victim.stride,heading:victim.heading,equipment:victim.equipment,
        grapple:&mut *shared,contacts:victim.contacts,cached_hands:victim.cached_hands},owner_slot,owner_stats,model,point,services,tick,enemy_pairs);
    services.grapple=Some(shared);
    let selected=result?;
    if let Some(slot)=selected{victim.action=slot;}Ok(())
}
pub(crate) fn hit_player_parts(victim:&mut PlayerAreaVictim<'_>,owner_slot:u8,owner_stats:FighterStats,
    model:i32,point:[i32;3],services:&mut OutgoingServices<'_>,tick:u64,enemy_pairs:&mut enemy_grab::EnemyGrab)->Result<Option<i32>,String>{
    let actor_type=victim.character.player_source_kind().ok_or("39440 receiver is not a supported player identity")?;
    let plan=pc_free_item_actor_contact::hit_plan(services.exe,model,
        services.art.bound_action_clip(victim.character,0x93).is_some(),
        services.art.bound_action_clip(victim.character,0xea).is_some())?;
    services.sounds.push(0x4d,0xff,0x1800);
    let voice=services.effects.free_item_voice(actor_type,services.combat);
    services.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
    let [right,left]=victim.cached_hands;
    victim.equipment.release_special_hands(services.items,right,left)?;
    victim.fighter.last_damage_from=Some(owner_slot);
    services.items.spawn_impact_flash(0x361,point,services.camera.yaw)?;
    services.effects.free_item_particles(actor_type,point,victim.heading.index.wrapping_shl(5),services.combat)?;
    if !services.god_mode&&let Some(base)=plan.base_damage{
        let damage=services.rules.enemy_strength(base,owner_slot,victim.slot,owner_stats,victim.fighter.stats,victim.fighter.health,victim.fighter.hit_total)?;
        //43C380 sets attacker+74 for positive ORIGINAL strength before the
        //victim hit-total/HP stores, independently of scaling or HP immunity.
        if base > 0 {
            if let Some(feedback) = victim.attacker_feedback.as_deref_mut() {
                feedback.record_damage(ActorSlot(victim.slot));
            }
            if let Some(target) = victim.player_feedback.as_deref_mut() {
                target.slot = Some(ActorSlot(victim.slot));
            }
        }
        victim.fighter.health=i32::from(damage.health);victim.fighter.hit_total=damage.hit_total;
    }
    if plan.base_damage.is_some(){victim.grapple.damage_holder_link(ActorSlot(victim.slot));}
    let slot=if victim.fighter.health<1{
        victim.fighter.health=0;
        //Player age+77 is not incremented here; repeated contacts may repeat
        //this source death voice/drop, unlike an NPC's age-once branch.
        let request=services.combat.actor_death_sound(actor_type);
        services.sounds.push(request.id as i32,request.volume as i32,request.pitch as i32);
        victim.equipment.release_hands(services.items,right,left)?;
        0x93
    }else{
        if plan.release_victim_item{enemy_pairs.clear_victim_link(ActorSlot(victim.slot));victim.fighter.hit_total=0;victim.equipment.release_hands(services.items,right,left)?;}
        plan.nonlethal_reaction_slot
    };
    let clip=match slot{0x93=>ReactionClip::FallRear,0x85=>ReactionClip::RearA,
        _=>return Err("39440 player reaction outside actual selected player binding".into())};
    if super::vulkan_outgoing::player_selection_accepted_for(victim.action,victim.stride,services.art,victim.character)? {
    victim.fighter.attack=None;victim.stride.moving=false;victim.stride.turn_frame=None;
    victim.stride.completed_attack=None;victim.contacts.clear();
    victim.equipment.held_action=None;victim.equipment.animation=None;victim.equipment.pending=None;
    victim.stride.reaction=Some(HitReaction{clip,owner_slot:Some(owner_slot),frame:1,entered_tick:tick});
    return Ok(Some(slot));
    }
    Ok(None)
}

pub(crate) fn account_player_owner(owner:&mut OutgoingPlayer<'_>,victim:ActorSlot,
    services:&mut OutgoingServices<'_>,target:&mut TargetSelection)->Result<(),String>{
    account_player_owner_parts(owner.actor_type,owner.fighter,owner.equipment,Some(owner.cached_hands),victim,services,target)
}
///Narrow shared owner tail for item callbacks which do not borrow player
///movement, grab clocks or counters. Hands are required only when held items
///actually need release; there is no fabricated actor/pose view.
pub(crate) fn account_player_owner_parts(kind:i16,fighter:&mut Fighter,equipment:&mut PlayerEquipment,
    hands:Option<[[i32;3];2]>,victim:ActorSlot,services:&mut OutgoingServices<'_>,target:&mut TargetSelection)->Result<(),String>{
    if victim.0<2{return Ok(())}
    if fighter.health<1{
        fighter.health=0;
        let request=services.combat.actor_death_sound(kind);
        services.sounds.push(request.id as i32,request.volume as i32,request.pitch as i32);
        if equipment.right.is_some()||equipment.left.is_some(){
            let [right,left]=hands.ok_or("39440 dead player owner lacks actual held-item release points")?;
            equipment.release_hands(services.items,right,left)?;
        }
        equipment.pending=None;
    }
    target.show(victim);Ok(())
}


///Composes real391C0 map contact, first-slot selection, immediate victim
///response, then source owner-accounting. Return0/1/2 matches39440. No
///reaction/death publication barrier is inserted inside this callback.
///The real owner is split out of the victim roster, so its contact history
///is borrowed once and nested selection can clear it without stale writeback.
pub(crate) enum AreaOwner<'a,'actor>{
    Player{entity:Entity,player:&'a mut OutgoingPlayer<'actor>},
    Npc(&'a mut OutgoingNpc<'actor>),
    Retired(ActorSlot, &'a mut RetiredStriker),
}
impl AreaOwner<'_, '_> {
    fn slot(&self) -> ActorSlot {
        match self {
            Self::Player { player, .. } => ActorSlot(player.slot),
            Self::Npc(npc) => npc.slot,
            Self::Retired(slot, _) => *slot,
        }
    }

    fn entity(&self) -> Option<Entity> {
        match self {
            Self::Player { entity, .. } => Some(*entity),
            Self::Npc(npc) => Some(npc.entity),
            Self::Retired(..) => None,
        }
    }

    fn stats(&self) -> FighterStats {
        match self {
            Self::Player { player, .. } => player.fighter.stats,
            Self::Npc(npc) => npc.fighter.stats,
            Self::Retired(_, striker) => striker.stats,
        }
    }

    fn contacts(&mut self) -> &mut ActorContactHistory {
        match self {
            Self::Player { player, .. } => player.contacts,
            Self::Npc(npc) => npc.contacts,
            Self::Retired(_, striker) => &mut striker.contacts,
        }
    }
}
pub(crate) fn resolve(
    mut owner:AreaOwner<'_,'_>,point:[i32;3],model:i32,
    players:&mut[OutgoingPlayer<'_>],npcs:&mut[OutgoingNpc<'_>],motion:&[Option<AreaMotion>;8],
    services:&mut OutgoingServices<'_>,map:&mut impl AreaMap,run:&mut StageRun,
    lives:&mut PlayerLives,target:&mut TargetSelection,tick:u64,mounts:&mut impl AreaMounts,enemy_pairs:&mut enemy_grab::EnemyGrab,
)->Result<i32,String>{
    let slot=owner.slot();
    if players.iter().any(|p|p.slot==slot.0)||npcs.iter().any(|n|n.slot==slot){return Err("39440 owner must be split out of victim roster".into())}
    let victim=match select(i16::from(slot.0),point,owner.contacts(),0,players,npcs,motion,services,map)?{
        AreaSelection::Object=>return Ok(2),AreaSelection::None=>return Ok(0),AreaSelection::Actor(slot)=>slot,
    };
    respond(owner,point,model,players,npcs,services,run,lives,target,tick,mounts,enemy_pairs,victim)
}
/// The concrete scene host already executed391C0, including its real owner
/// bonus/history writes, BEFORE constructing mutable actor views. Never run a
/// dummy map callback here: this is precisely the remaining source continuation.
pub(crate) fn resolve_after_object_scan(
    owner:AreaOwner<'_,'_>,point:[i32;3],model:i32,
    players:&mut[OutgoingPlayer<'_>],npcs:&mut[OutgoingNpc<'_>],motion:&[Option<AreaMotion>;8],
    services:&mut OutgoingServices<'_>,run:&mut StageRun,lives:&mut PlayerLives,target:&mut TargetSelection,
    tick:u64,mounts:&mut impl AreaMounts,enemy_pairs:&mut enemy_grab::EnemyGrab,
)->Result<i32,String>{
    let slot=owner.slot();
    if players.iter().any(|p|p.slot==slot.0)||npcs.iter().any(|n|n.slot==slot){return Err("39440 owner must be split out of victim roster".into())}
    let victim=match select_actors(i16::from(slot.0),point,0,players,npcs,motion,services.art)?{
        AreaSelection::None=>return Ok(0),AreaSelection::Actor(slot)=>slot,
        AreaSelection::Object=>unreachable!("actor-only selection cannot choose map object"),
    };
    respond(owner,point,model,players,npcs,services,run,lives,target,tick,mounts,enemy_pairs,victim)
}
//Temporarily lend the single shared relation owner separately from hit services.
//Restore it on both success and error; never duplicate or swap World resources.
fn with_pair_owner<T>(services:&mut OutgoingServices<'_>,enemy:&mut enemy_grab::EnemyGrab,
    f:impl FnOnce(&mut OutgoingServices<'_>,&mut PairOwners<'_>)->Result<T,String>)->Result<T,String>{
    let player=services.grapple.take().ok_or("39440 response lacks shared relations")?;
    let result=f(services,&mut PairOwners{player:&mut *player,enemy});
    services.grapple=Some(player);result
}
fn respond(mut owner:AreaOwner<'_,'_>,point:[i32;3],model:i32,players:&mut[OutgoingPlayer<'_>],npcs:&mut[OutgoingNpc<'_>],
    services:&mut OutgoingServices<'_>,run:&mut StageRun,lives:&mut PlayerLives,target:&mut TargetSelection,tick:u64,
    mounts:&mut impl AreaMounts,enemy_pairs:&mut enemy_grab::EnemyGrab,victim:u8)->Result<i32,String>{
    let slot=owner.slot();let entity=owner.entity();let stats=owner.stats();
    if victim<2{
        let player=players.iter_mut().find(|p|p.slot==victim&&p.present).ok_or("39440 selected player absent")?;
        let feedback = match &mut owner {
            AreaOwner::Npc(npc) => Some(npc.hit_feedback.as_deref_mut()
                .ok_or("39440 NPC owner lacks damage feedback")?),
            AreaOwner::Retired(_, striker) => Some(&mut striker.feedback),
            AreaOwner::Player { .. } => None,
        };
        hit_player_with_feedback(player,slot.0,stats,model,point,services,tick,enemy_pairs,feedback)?;
    }else{
        let npc=npcs.iter_mut().find(|p|p.slot.0==victim).ok_or("39440 selected NPC absent")?;
        match &mut owner{
            AreaOwner::Player{player,..}=>{
                with_pair_owner(services,enemy_pairs,|services,pairs|hit_npc(npc,entity,slot.0,stats,model,point,services,run,lives,tick,mounts,pairs))?;
                account_player_owner(player,ActorSlot(victim),services,target)?;
            }
            AreaOwner::Retired(_, striker) => {
                with_pair_owner(services, enemy_pairs, |services, pairs| {
                    hit_npc(npc, entity, slot.0, stats, model, point, services, run,
                        lives, tick, mounts, pairs)
                })?;
                // 00439440 still records the contact. 00433780 already
                // finished the attacker's death, items and rewards.
                striker.feedback.record_contact(ActorSlot(victim));
            }
            AreaOwner::Npc(owner)=>{
                with_pair_owner(services,enemy_pairs,|services,pairs|{
                    hit_npc(npc,entity,slot.0,stats,model,point,services,run,lives,tick,mounts,pairs)?;
                    account_npc_owner(owner,ActorSlot(victim),services,run,lives,tick,pairs)
                })?;
            }
        }
    }
    Ok(1)
}






