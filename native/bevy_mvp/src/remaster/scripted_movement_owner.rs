//! Animation ownership for source51 bikes and44..46 mounted riders.
//! Controller translation is separate; this component owns the actual raw
//! action/next-frame/pose once, without an extra render-frame counter.
use super::*;
use crate::{actor_contact_history::ActorContactHistory,source_action_playback::SourceActionPlayback};
#[derive(Component,Clone,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[require(crate::actor_swing_marker::ActorSwingMarker)]
#[component(on_insert=super::actor_pose_pool::on_insert,on_discard=super::actor_pose_pool::on_discard)]
pub(crate) struct ScriptedActorPlayback{playback:SourceActionPlayback, skeleton:crate::retained_skeleton_cache::RetainedSkeletonCache}
impl ScriptedActorPlayback{
    pub(crate) fn new_bike(art:&CharacterAssets,stage_index:i32)->Result<Self,String>{
        Self::new(art,CharacterId::Bike,51,stage_index,0x115)
    }
    pub(crate) fn new_rider(art:&CharacterAssets,character:CharacterId,kind:i16,stage_index:i32)->Result<Self,String>{
        if !matches!(kind,44..=46){return Err("mounted animation requires actual biker44..46 identity".into())}
        let mut actor=Self::new(art,character,kind,stage_index,0x117)?;
        //42CCE0 decodes the primary scripted rider once, unlike paired BIKE.
        actor.playback.advance(art,character)?;actor.publish_decoded_pose(art)?;Ok(actor)
    }
    ///42CCE0 primary ordinary actor bootstrap: one actual initial decode.
    ///The same owner continues through dormant11E and later combat.
    pub(crate) fn new_ordinary(art:&CharacterAssets,character:CharacterId,kind:i16,stage_index:i32,slot:u16)->Result<Self,String>{
        if !fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(kind){return Err("ordinary source allocation requires actual433780 family".into())}
        let mut actor=Self::new(art,character,kind,stage_index,slot)?;
        actor.playback.decode_for_late_motion(art,character)?;actor.playback.apply_primary_stage_height();actor.publish_decoded_pose(art)?;Ok(actor)
    }
    ///Dynamic42BD70/42BCE0 arrival selects10D but does not perform42CCE0's
    ///primary-script decode. The fresh skeleton remains its actual zero cache.
    pub(crate) fn new_arrival(art:&CharacterAssets,character:CharacterId,kind:i16,stage_index:i32)->Result<Self,String>{
        if fighting_force_pc_core::pc_ordinary_actor_family::family(kind)!=Some(fighting_force_pc_core::pc_ordinary_actor_family::OrdinaryActorFamily::Common){return Err("arrival allocation requires actual433780 family".into())}
        Self::new(art,character,kind,stage_index,0x10d)
    }
    fn new(art:&CharacterAssets,character:CharacterId,kind:i16,stage_index:i32,slot:u16)->Result<Self,String>{
        if CharacterId::from_pc_actor_type(kind as u16)!=Some(character){return Err("scripted actor bank/kind identity mismatch".into())}
        let ordinary_entry=[slot];
        let slots:&[u16]=if kind==51{&[0x115,0x116]}else if matches!(kind,44..=46){&[0x117,0x118,0x119]}else{&ordinary_entry};
        for slot in slots{if art.bound_action_clip(character,*slot).is_none(){return Err(format!("{character:?} source{slot:x} animation binding absent"))}}
        let clip=art.bound_action_clip(character,slot).ok_or("scripted entry clip absent")?;
        Ok(Self{playback:SourceActionPlayback::new(art,character,kind,stage_index,slot)?,
            skeleton:crate::retained_skeleton_cache::RetainedSkeletonCache::try_new(clip.frames[0].angles.len())?})
    }
    pub(crate) fn skeleton_angles(&self)->&[[i16;3]]{self.skeleton.angles()}
    pub(crate) fn retained_skeleton(&self)->&crate::retained_skeleton_cache::RetainedSkeletonCache{&self.skeleton}
    pub(crate) fn inherit_retained_skeleton(&mut self,previous:&crate::retained_skeleton_cache::RetainedSkeletonCache){
        self.skeleton.inherit_slot(previous,self.playback.pose().is_some());
    }
    fn publish_decoded_pose(&mut self,art:&CharacterAssets)->Result<(),String>{
        let Some(pose)=self.playback.pose() else{return Ok(())};
        let frame=art.clip(self.character()?,&pose.clip)?.frames.get(pose.frame).ok_or("scripted decoded skeleton frame absent")?;
        self.skeleton.publish_decoded(&frame.angles)
    }
    pub(crate) fn source_playback(&self)->&SourceActionPlayback{&self.playback}
    ///4488F0-only boundary: no38670 root displacement, height rule or map pass.
    pub(crate) fn decode_raw_pose(&mut self,art:&CharacterAssets)->Result<(),String>{
        let character=self.character()?;self.playback.decode_for_late_motion(art,character)?;
        self.publish_decoded_pose(art)
    }
    pub(crate) fn source_identity(&self)->(i16,i32){self.playback.source_identity()}
    pub(crate) fn character(&self)->Result<CharacterId,String>{CharacterId::from_pc_actor_type(self.source_identity().0 as u16).ok_or("scripted actor character identity absent".into())}
    pub(crate) fn restart_finished_loop_without_reset(&mut self)->Result<(),String>{self.playback.restart_finished_loop_without_reset()}
    pub(crate) fn action_event_count(&self)->i16{self.playback.action_event_count()}
    pub(crate) fn increment_action_event_count(&mut self)->i16{self.playback.increment_action_event_count()}
    pub(crate) fn action(&self)->i32{self.playback.action()}
    pub(crate) fn next_frame(&self)->i32{self.playback.next_frame()}
    pub(crate) fn finished(&self)->bool{self.playback.finished()}
    pub(crate) fn pose(&self)->Option<&SimulationPose>{self.playback.pose()}
    pub(crate) fn roots(&self)->[i32;3]{self.playback.roots()}
    pub(crate) fn local_forward_offset(&self)->i32{self.playback.local_forward_offset()}
    ///437A60 acceptance is the only reset boundary here. Controller callers
    ///must call this on a real source selection, including exhausted restart.
    pub(crate) fn select(&mut self,art:&CharacterAssets,contacts:&mut ActorContactHistory,slot:u16)->Result<bool,String>{
        let allowed=if self.source_identity().0==51{matches!(slot,0x115|0x116)}else{matches!(slot,0x117..=0x119)};
        if !allowed{return Err(format!("scripted actor source selection{slot:x} requires ordinary handoff"))}
        self.select_source_action(art,contacts,slot)
    }
    ///Shared incoming/recovery selection uses this actor's actual complete
    ///resolved bank. The same cursor survives dismount and source119→FC.
    pub(crate) fn select_source_action(&mut self,art:&CharacterAssets,contacts:&mut ActorContactHistory,slot:u16)->Result<bool,String>{
        let character=self.character()?;
        let selected=self.playback.select(art,character,slot)?;contacts.clear_on_selection(selected);Ok(selected)
    }
    ///43B000 marks a null current pointer exhausted before38670 admission.
    ///Non-null clips are untouched here: decoding belongs after entry clamp.
    pub(crate) fn finish_null_binding(&mut self,art:&CharacterAssets)->Result<bool,String>{
        let character=self.character()?;let slot=u16::try_from(self.action()).map_err(|_|"scripted current action is negative")?;
        if art.bound_action_clip(character,slot).is_some(){return Ok(false)}
        self.playback.advance(art,character)?;Ok(true)
    }
    pub(crate) fn bike_action(&self)->Result<BikeAction,String>{match self.action(){0x115=>Ok(BikeAction::Riding),0x116=>Ok(BikeAction::Turning),_=>Err("bike raw action outside115/116".into())}}
}


///Install both real owners after their allocation commands, using the loaded
///stage bank. Validate the complete pair before mutating either actor.
pub(crate) fn queue_install_pair(commands:&mut Commands,rider:Entity,bike:Entity,initial_slot:u16){
    commands.queue(move|world:&mut World|{
        world.init_resource::<super::actor_pose_pool::ActorPosePool>();
        let result=(||->Result<_,String>{
            let stage=world.get_resource::<StageBlueprint>().ok_or("bike bootstrap lacks stage")?;
            let stage_index=stage.stage_id.campaign_index().ok_or("bike bootstrap lacks source stage index")? as i32;
            let art=world.get_resource::<CharacterAssets>().ok_or("bike bootstrap lacks actual assets")?;
            let integrity=world.get_resource::<super::bike_integrity::BikeSpawnProfile>().ok_or("bike bootstrap lacks actual stage51 allocation profile")?.make_source_instance();
            let character=*world.get::<CharacterId>(rider).ok_or("rider character absent")?;
            let brain=world.get::<EnemyBrain>(rider).ok_or("rider brain absent")?;
            let mount=world.get::<MountedRider>(rider).ok_or("rider mount absent")?;
            let bike_actor=world.get::<BikeActor>(bike).ok_or("bike actor absent")?;
            if mount.bike!=bike||bike_actor.rider!=rider{return Err("bike bootstrap reciprocal owner mismatch".into())}
            let mut rider_playback=ScriptedActorPlayback::new(art,character,brain.source_type,stage_index,initial_slot)?;
            //42D517/520: primary script actor receives exactly one decode.
            rider_playback.playback.advance(art,character)?;rider_playback.publish_decoded_pose(art)?;
            let bike_playback=ScriptedActorPlayback::new_bike(art,stage_index)?;
            let audio=super::bike_audio::BikeAudioState::allocate(&mut *world.get_resource_mut::<SoundCueQueue>().ok_or("bike allocation SoundCueQueue absent")?);
            Ok((rider_playback,bike_playback,integrity,audio))
        })();
        match result{
            Ok((rider_playback,bike_playback,integrity,audio))=>{
                let pose=rider_playback.pose().cloned();
                world.entity_mut(rider).insert(rider_playback).remove::<(EnemyStartupAction,EnemyReaction)>();
                if let Some(pose)=pose{world.entity_mut(rider).insert(pose);}
                world.entity_mut(bike).insert((bike_playback,integrity,audio,super::bike_profile::BikeProfileState::default()));
            }
            Err(error)=>{
                error!("scripted bike pair bootstrap failed: {error}");
                for entity in [rider,bike]{
                    if let Some(slot)=world.get::<ActorSlot>(entity).copied(){world.resource_mut::<ActorSlots>().release(slot);}
                    if let Some(equipment)=world.get::<EnemyEquipment>(entity).copied(){
                        let mut items=world.resource_mut::<WorldItems>();
                        for slot in [equipment.right,equipment.left].into_iter().flatten(){if let Some(item)=items.slots.get_mut(slot){item.model_id=-1;item.location=super::world_items::ItemLocation::Removed;item.free_motion=None;item.missile=None;item.smoke=None;}}
                    }
                    if let Ok(entity)=world.get_entity_mut(entity){entity.despawn();}
                }
            }
        }
    });
}


///Late43B000→38670 portion only. The earlier435CC0 controller must already
///have committed its speed/heading translation to canonical Body position.
pub(crate) fn prepare_late_motion(art:&CharacterAssets,exe:&[u8],current:FixedPoint,
    animation:&mut ScriptedActorPlayback,input:crate::dedicated_actor_motion::MotionInputs,
)->Result<(crate::dedicated_actor_motion::MotionStep,Option<FixedPoint>),String>{
    let character=animation.character()?;
    let result=crate::dedicated_actor_motion::prepare_for_identity(art,exe,current,&mut animation.playback,input,character)?;
    if result.0.decoded_frame.is_some(){animation.publish_decoded_pose(art)?;}
    Ok(result)
}




///The two source dynamic arrival sites have different clock boundaries.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum ArrivalEntry {VehiclePassenger,HoverDeployment}

///Install the one authoritative dynamic actor clock before later queued
///observers.42BD70 leaves next0;40D2C0 invokes38670 immediately after42BCE0.
pub(crate) fn install_arrival(world:&mut World,entity:Entity,entry:ArrivalEntry,
    position:FixedPoint,target:Option<EnemyTarget>,claim:ClaimMode)->Result<(),String>{
    world.init_resource::<super::actor_pose_pool::ActorPosePool>();
    let stage_index=world.get_resource::<StageBlueprint>().ok_or("arrival stage absent")?.stage_id.campaign_index().ok_or("arrival source stage index absent")?;
    let character=*world.get::<CharacterId>(entity).ok_or("arrival character absent")?;
    let kind=world.get::<EnemyBrain>(entity).ok_or("arrival Brain absent")?.source_type;
    match entry {
        ArrivalEntry::VehiclePassenger if !matches!(kind,5..=7)=>return Err("42BD70 passenger requires actualtype5/6/7".into()),
        ArrivalEntry::HoverDeployment if kind!=47=>return Err("40D2C0 deployment requires actualtype47".into()),
        _=>{}
    }
    if !matches!(claim,ClaimMode::Primary|ClaimMode::Secondary){return Err("dynamic arrival requires source mode1/2".into())}
    let art=world.get_resource::<CharacterAssets>().ok_or("arrival actual bank absent")?;
    let animation=ScriptedActorPlayback::new_arrival(art,character,kind,stage_index as i32)?;
    let mut actor=world.entity_mut(entity);
    {let mut body=actor.get_mut::<Body>().ok_or("arrival Body absent")?;body.source_position=position;body.position=position.world();}
    {let mut brain=actor.get_mut::<EnemyBrain>().ok_or("arrival Brain absent")?;
        brain.target=target;brain.claim=claim;brain.melee_selector=0;brain.spawn_grace_remaining=25;}
    actor.get_mut::<ActorContactHistory>().ok_or("arrival contact history absent")?.clear();
    actor.insert((animation,super::ordinary_airborne_drop::OrdinaryDropState::allocated()))
        .remove::<(EnemyStartupAction,EnemyReaction,SimulationPose)>();
    drop(actor);
    if entry==ArrivalEntry::HoverDeployment{
        super::ordered_movement_host::try_move_actor_now(world,entity)?;
        if let Some(pose)=world.get::<ScriptedActorPlayback>(entity).and_then(|p|p.pose()).cloned(){world.entity_mut(entity).insert(pose);}
    }
    Ok(())
}

///Install a primary scripted ordinary allocation once. The actor's existing
///Brain/equipment/contact owners remain authoritative; no generic action proxy.
pub(crate) fn queue_install_ordinary(commands:&mut Commands,entity:Entity,behavior:crate::content::SpawnBehavior,stage_index:usize){
    commands.queue(move|world:&mut World|{
        if world.get_entity(entity).is_err(){return}
        world.init_resource::<super::actor_pose_pool::ActorPosePool>();
        let result=(||->Result<_,String>{
            let kind=world.get::<EnemyBrain>(entity).ok_or("ordinary spawn lacks Brain")?.source_type;
            let legacy_drop_audio=world.get::<Stage13Drop>(entity).is_some();
            if behavior.action<0{return Err("ordinary inactive allocation requires an inactive actor owner".into())}
            if !super::ordinary_actor_capability::primary_common(kind){return Err("ordinary allocation requires actual primary shared-clock callback".into())}
            let stage=world.get_resource::<StageBlueprint>().ok_or("ordinary allocation lacks actual stage")?;
            if stage.stage_id.campaign_index()!=Some(stage_index){return Err("ordinary allocation stage mismatch".into())}
            let player_count=i32::try_from(world.query_filtered::<Entity,With<Player>>().iter(world).count()).map_err(|_|"ordinary player count overflow")?;
            if !(1..=2).contains(&player_count){return Err("ordinary allocation requires actual one/two players".into())}
            let art=world.get_resource::<CharacterAssets>().ok_or("ordinary allocation lacks actual art")?;
            let character=*world.get::<CharacterId>(entity).ok_or("ordinary allocation lacks model identity")?;
            let equipment=world.get::<EnemyEquipment>(entity).ok_or("ordinary allocation lacks hands")?;
            let items=world.get_resource::<WorldItems>().ok_or("ordinary allocation lacks item pool")?;
            let model=|alias:Option<usize>|->Result<Option<i32>,String>{alias.map(|alias|items.slots.get(alias).filter(|i|i.model_id>=0)
                .map(|i|i.model_id).ok_or_else(||"ordinary allocation held alias is not live".to_owned())).transpose()};
            let[base,alternate]=fighting_force_pc_core::pc_actor_spawn::default_action_slots(art.executable(),kind)?;
            let decision=fighting_force_pc_core::pc_actor_spawn::decide_animation(fighting_force_pc_core::pc_actor_spawn::AnimationRequest{
                character_type:kind,primary_item_id:model(equipment.left)?,secondary_item_id:model(equipment.right)?,
                current_slot:0x45,current_frame:0,base_slot:base,alternate_slot:alternate,turn_lock_kind:0,turn_lock_expiry:0},
                i32::from(behavior.action),0,|slot|u16::try_from(slot).ok().is_some_and(|slot|art.bound_action_clip(character,slot).is_some()));
            if decision.turn_lock_kind!=0||decision.turn_lock_expiry!=0{return Err("ordinary allocation requires unsupported initial sidestep lock".into())}
            let action=u16::try_from(decision.selected_slot.unwrap_or(0x45)).map_err(|_|"ordinary initial action outside source table")?;
            //42CCE0 also starts a shared rope simulation for CF. Its global
            //4677F8 owner is separate from actor Y; do not silently omit it.
            if behavior.action==0xcf{return Err("ordinary CF bootstrap requires canonical rope-start service".into())}
            let animation=ScriptedActorPlayback::new_ordinary(art,character,kind,stage_index as i32,action)?;
            let selector=usize::try_from(behavior.profile_selector).map_err(|_|"ordinary negative profile selector")?;
            if selector>=5{return Err("ordinary initial selector outside descriptor".into())}
            let (target, claim) = enemy_targeting::spawn_assignment(
                behavior.mode, behavior.target, player_count,
            )?;
            Ok((animation,target,claim,selector,legacy_drop_audio))
        })();
        match result{
            Ok((animation,target,claim,selector,legacy_drop_audio))=>{
                let pose=animation.pose().cloned().expect("ordinary primary decode produced pose");
                let mut actor=world.entity_mut(entity);let mut brain=actor.get_mut::<EnemyBrain>().expect("validated Brain");
                brain.target=target;brain.claim=claim;brain.melee_selector=selector;drop(brain);
                actor.insert((animation,pose,super::ordinary_airborne_drop::OrdinaryDropState::allocated()))
                    .remove::<(EnemyStartupAction,EnemyReaction,Stage13Drop)>();
                if matches!(behavior.action,0xcb|0xcd){
                    actor.get_mut::<crate::actor_elevation::ActorElevation>().expect("ordinary canonical elevation").set_source_fixed(-0x0280_0000);
                }
                if let Some(mut contacts)=actor.get_mut::<ActorContactHistory>(){contacts.clear();}
                drop(actor);
                if behavior.action==0xcb&&stage_index==8&&!legacy_drop_audio{world.resource_mut::<SoundCueQueue>().push(0xe5,0xa0,0x1800);}
            }
            Err(error)=>{
                error!("ordinary allocation failed: {error}");
                if let Some(slot)=world.get::<ActorSlot>(entity).copied(){world.resource_mut::<ActorSlots>().release(slot);}
                if let Some(equipment)=world.get::<EnemyEquipment>(entity).copied(){let mut items=world.resource_mut::<WorldItems>();
                    for alias in[equipment.right,equipment.left].into_iter().flatten(){if let Some(item)=items.slots.get_mut(alias){item.model_id=-1;item.location=super::world_items::ItemLocation::Removed;item.free_motion=None;item.missile=None;item.smoke=None;}}}
                world.despawn(entity);
            }
        }
    });
}


