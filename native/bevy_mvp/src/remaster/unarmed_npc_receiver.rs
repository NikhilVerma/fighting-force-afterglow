//!Borrow only receiver ownership missing from the common unarmed contact
//!host. Response decisions remain in pc_unarmed_contact_response.
use super::*;
use bevy::ecs::system::SystemParam;
use super::native_area_contact::{self,AreaPairs};
pub(super) type Reactions<'w,'s>=Query<'w,'s,(Option<&'static mut EnemyReaction>,
    Option<&'static EnemyStartupAction>,&'static mut npc_action_state::PendingNpcReaction,&'static CharacterId),With<Enemy>>;
#[derive(SystemParam)]
pub(super) struct Owners<'w,'s>{
    deaths:Query<'w,'s,Option<&'static mut EnemyDeath>,With<Enemy>>,
    jets:Query<'w,'s,&'static mut jet_native_controller::JetRuntime,With<Enemy>>,
    heights:Query<'w,'s,&'static crate::actor_elevation::ActorElevation,With<Enemy>>,
    mounts:Query<'w,'s,&'static MountedRider,With<Enemy>>,
    bikes:Query<'w,'s,&'static mut BikeActor,Without<Enemy>>,
}
impl Owners<'_,'_>{
    pub(super) fn hands(&self,entity:Entity,slot:ActorSlot,body:&Body,heading:u16,
        character:CharacterId,pose:Option<&SimulationPose>,art:&CharacterAssets,
        cache:Option<&cached_actor_geometry::ActorFrameGeometry>,camera:crate::camera_heading::CameraPose,
    )->Result<[[i32;3];2],String>{
        let view=if let Some(cache)=cache{cache.view(entity,slot)}else{
            let height=self.heights.get(entity).map_err(|_|"unarmed receiver lacks canonical elevation")?;
            cached_actor_geometry::GeometryView::Decoded{character,pose:pose.ok_or("unarmed receiver lacks retained pose")?,
                origin:[body.source_position.x,height.source_fixed(),body.source_position.z],heading}
        };
        Ok([view.joint(art,3,camera)?,view.joint(art,2,camera)?])
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn death(&mut self,entity:Entity,slot:ActorSlot,kind:i16,fighter:&mut Fighter,
        equipment:&mut EnemyEquipment,body:&Body,heading:u16,character:CharacterId,pose:Option<&SimulationPose>,
        art:&CharacterAssets,cache:Option<&cached_actor_geometry::ActorFrameGeometry>,camera:crate::camera_heading::CameraPose,
        actions:&mut DedicatedNpcActions<'_,'_>,commands:&mut Commands,items:&mut WorldItems,
        combat:&mut CombatDirector,sounds:&mut SoundCueQueue,run:&mut StageRun,lives:&mut PlayerLives,
        pairs:&mut impl AreaPairs,
    )->Result<(),String>{
        let old_age=if let Ok((_,Some(runtime),_,_))=actions.get(entity){runtime.death_age}
            else if let Ok(runtime)=self.jets.get(entity){runtime.death_age}
            else{self.deaths.get(entity).map_err(|_|"unarmed receiver lifecycle absent")?.map_or(0,|death|death.counter as i8)};
        let hands=if old_age==0&&(equipment.right.is_some()||equipment.left.is_some()){
            Some(self.hands(entity,slot,body,heading,character,pose,art,cache,camera)?)
        }else{None};
        let mut dedicated=actions.get_mut(entity).ok();let mut jet=self.jets.get_mut(entity).ok();
        let mut death=self.deaths.get_mut(entity).map_err(|_|"unarmed receiver lifecycle absent")?;
        let mut pending=None;
        let age=if let Some((_,Some(runtime),_,_))=dedicated.as_mut(){npc_death::Age::Counter(&mut runtime.death_age)}
            else if let Some(runtime)=jet.as_deref_mut(){npc_death::Age::Counter(&mut runtime.death_age)}
            else{npc_death::Age::Ordinary{current:death.as_deref_mut(),pending:Some(&mut pending)}};
        let tick=run.ticks+1;
        npc_death::enter(npc_death::Receiver{slot,kind,fighter,equipment,age},hands,tick,
            npc_death::Services{items,combat,sounds,run,lives},
            |slot|pairs.transition(native_area_contact::AreaPairEvent::DeadNpcVictim,slot))?;
        if let Some(death)=pending{commands.entity(entity).insert(death);}
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mounted_tail(&mut self,entity:Entity,kind:i16,owner:Entity,tick:u64,
        actions:&mut DedicatedNpcActions<'_,'_>,reactions:&mut Reactions<'_,'_>,
        history:&mut ActorContactHistory,art:&CharacterAssets,commands:&mut Commands,
    )->Result<bool,String>{
        let mount=self.mounts.get(entity).ok();
        let(_,_,mut pending,_)=reactions.get_mut(entity).map_err(|_|"mounted contact pending owner absent")?;
        let mut mounts=native_area_contact::BikeMounts{bikes:&mut self.bikes};
        let clear=native_area_contact::clear_contact_mount(kind,entity,mount,&mut pending,&mut mounts)?;
        if clear{pending.flush(commands,entity);}
        drop(pending);
        if clear{select(entity,0x119,owner,tick,actions,reactions,history,art,commands)}else{Ok(false)}
    }
}
///Return acceptance, not merely whether a dedicated owner handled a request.
#[allow(clippy::too_many_arguments)]
pub(super) fn select(entity:Entity,slot:i32,owner:Entity,tick:u64,actions:&mut DedicatedNpcActions<'_,'_>,
    reactions:&mut Reactions<'_,'_>,history:&mut ActorContactHistory,art:&CharacterAssets,commands:&mut Commands,
)->Result<bool,String>{
    if let Some((raw,next))=owned_npc_action(actions,entity)?{
        let accepted=ActorContactHistory::selection_accepted(raw,next);
        if !select_dedicated_npc_action(actions,entity,slot,art,commands,history)?{return Err("unarmed dedicated owner vanished".into())}
        return Ok(accepted);
    }
    let clip=EnemyReactionClip::from_contact_slot(slot)?;
    let(mut reaction,startup,mut pending,character)=reactions.get_mut(entity).map_err(|_|"unarmed generic reaction owner absent")?;
    let mut action=npc_action_state::GenericNpcAction{reaction:reaction.as_deref_mut(),startup,pending:&mut pending};
    let accepted=action.select(EnemyReaction::new(clip,owner,tick,art.bound_action_clip(*character,slot as u16).is_some()),art,*character,history)?;
    if accepted{commands.entity(entity).remove::<GuardHit>();}action.flush(commands,entity);Ok(accepted)
}
