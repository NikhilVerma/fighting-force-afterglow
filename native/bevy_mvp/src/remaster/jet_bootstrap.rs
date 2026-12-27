//! Build-only source Jet bootstrap. Actor allocation/content retain physical
//! state and health; this installs dedicated rules without admitting a stage.
use crate::actor_contact_history::ActorContactHistory;
use super::{EnemyBrain,EnemyEquipment,WorldItems,enemy_targeting::EnemyTarget,
    jet_native_controller::{JetRuntime,JetFlightState},vulkan_bootstrap::SharedStageAudio};
use crate::{character_visual::CharacterAssets,character_pose::SimulationPose,
    content::{CharacterId,SpawnBehavior},source_action_playback::SourceActionPlayback,
    jet_ground_movement::{self,JetActionState,JetMovementState},enemy_claims::ClaimMode};
use bevy::prelude::*;
use fighting_force_pc_core::pc_actor_spawn;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct JetSpawnSpec {
    pub behavior:SpawnBehavior,
    pub stage_index:usize,
    pub player_count:i32,
}
/// EnemyBrain is the single owner of target, claim, selector and grace.
/// Applying these values is separate from building the component bundle so
/// failed asset validation cannot partly alter an already allocated actor.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct JetBrainInitial {
    pub target:Option<EnemyTarget>,pub claim:ClaimMode,pub selector:usize,pub grace:u16,
}
impl JetBrainInitial {
    pub(crate) fn apply(self,brain:&mut EnemyBrain)->Result<(),String>{
        if brain.source_type!=48 {return Err("Jet bootstrap requires allocated source actor48".into())}
        brain.target=self.target;brain.claim=self.claim;brain.melee_selector=self.selector;
        brain.spawn_grace_remaining=self.grace;Ok(())
    }
}
#[derive(Bundle)]
pub(crate) struct JetComponents {
    pub playback:SourceActionPlayback,
    pub counters:JetActionState,
    pub contacts:ActorContactHistory,
    pub movement:JetMovementState,
    pub flight:JetFlightState,
    pub runtime:JetRuntime,
    pub pose:SimulationPose,
    pub close:crate::vulkan_close_attack::CloseAttackState,
}
pub(crate) struct JetBootstrap {
    pub components:JetComponents,
    pub brain:JetBrainInitial,
}
impl JetSpawnSpec {
    pub(crate) fn build(self,art:&CharacterAssets,exe:&[u8],equipment:&EnemyEquipment,
        items:&WorldItems,audio:&SharedStageAudio)->Result<JetBootstrap,String>{
        if audio.started_for!=Some(self.stage_index){return Err("Jet spawn precedes real stage audio startup".into())}
        if !(1..=2).contains(&self.player_count){return Err("Jet source spawn requires one or two players".into())}
        let selector=usize::try_from(self.behavior.profile_selector).map_err(|_|"negative Jet profile selector")?;
        if selector>=5 {return Err("Jet profile selector outside source descriptor five-way table".into())}
        let (target, claim) = super::enemy_targeting::spawn_assignment(
            self.behavior.mode, self.behavior.target, self.player_count,
        )?;
        let [default_action,approach_action]=pc_actor_spawn::default_action_slots(exe,48)?;
        let mut playback=SourceActionPlayback::new(art,CharacterId::Jet,48,
            i32::try_from(self.stage_index).map_err(|_|"Jet stage index exceeds source integer")?,0x45)?;
        let mut counters=JetActionState::default();
        let mut contacts=ActorContactHistory::default();
        let mut movement=JetMovementState{default_action,approach_action,next_attack_at:0,
            avoidance_until:0,avoidance_marker:0};
        let action=u16::try_from(self.behavior.action)
            .map_err(|_|"inactive Jet spawn requires an inactive actor owner")?;
        jet_ground_movement::request_action(art,items,equipment,&mut movement,&mut playback,
            &mut counters,&mut contacts,0,i32::from(action))?;
        playback.advance(art,CharacterId::Jet)?;
        let pose=playback.pose().cloned().ok_or("Jet spawn has no decoded source pose")?;
        //0042cab0 clears the actor before initial45; no Jet-specific flight,
        //flag or death initialization is added by0042cce0. Map-region callbacks
        //004378b0 remain a separate spawn/motion owner, not invented flags.
        let components=JetComponents{playback,counters,contacts,movement,flight:JetFlightState::default(),
            runtime:JetRuntime::default(),pose,close:crate::vulkan_close_attack::CloseAttackState::default()};
        Ok(JetBootstrap{components,brain:JetBrainInitial{target,claim,selector,
            grace:self.behavior.stop_counter as u16}})
    }
}

///Install only after the original allocator/content path has created this
///actor. Nothing here admits a stage or changes its script spawn records.
pub(crate) fn queue_install(commands:&mut Commands,entity:Entity,behavior:SpawnBehavior,stage_index:usize){
    commands.queue(move |world:&mut World|{
        //An already removed queued allocation has no remaining actor state to
        //install or roll back. Do not panic by calling entity_mut on it.
        if world.get_entity(entity).is_err(){return}
        let result=(||->Result<JetBootstrap,String>{
            let brain=world.get::<EnemyBrain>(entity).ok_or("Jet spawn lacks allocated EnemyBrain")?;
            if brain.source_type!=48{return Err("Jet bootstrap requires allocated source actor48".into())}
            let player_count=i32::try_from(world.query_filtered::<Entity,With<super::Player>>().iter(world).count())
                .map_err(|_|"Jet player count exceeds source integer")?;
            let art=world.get_resource::<CharacterAssets>().ok_or("Jet spawn lacks CharacterAssets")?;
            let collision=world.get_resource::<crate::world_collision::WorldCollision>()
                .ok_or("Jet spawn lacks executable/collision boundary")?;
            if collision.stage_id().campaign_index()!=Some(stage_index){return Err("Jet spawn stage differs from loaded collision content".into())}
            let items=world.get_resource::<WorldItems>().ok_or("Jet spawn lacks shared items")?;
            let equipment=world.get::<EnemyEquipment>(entity).ok_or("Jet spawn lacks allocated equipment")?;
            let audio=world.get_resource::<SharedStageAudio>().ok_or("Jet spawn lacks shared stage audio")?;
            let tables=world.get_resource::<crate::vulkan_close_attack::CloseAttackTables>()
                .ok_or("Jet spawn lacks actual stage melee tables")?;
            let catalog=world.get_resource::<super::EnemyTargetCatalog>()
                .ok_or("Jet spawn lacks actual stage target profiles")?;
            if world.get_resource::<super::DamageRules>().is_none(){return Err("Jet spawn lacks source damage rules".into())}
            if world.get_resource::<super::MotionMath>().is_none(){return Err("Jet spawn lacks source movement tables".into())}
            let spec=JetSpawnSpec{behavior,stage_index,player_count};
            let parts=spec.build(art,collision.executable(),equipment,items,audio)?;
            let profile=catalog.melee_profile_index(collision.executable(),48,parts.brain.selector)?;
            tables.profile(profile)?;
            Ok(parts)
        })();
        match result {
            Ok(parts)=>{
                //Exclusive queued command: validation above and these writes
                //cannot be interleaved with another actor update.
                let applied=world.get_mut::<EnemyBrain>(entity)
                    .ok_or_else(||"Jet allocated brain disappeared before installation".to_string())
                    .and_then(|mut brain|parts.brain.apply(&mut brain));
                if let Err(error)=applied{error!("native Jet bootstrap failed: {error}");rollback(world,entity);return}
                world.entity_mut(entity).insert(parts.components).remove::<super::EnemyStartupAction>();
            }
            Err(error)=>{error!("native Jet bootstrap failed: {error}");rollback(world,entity);}
        }
    });
}
///Undo only the original allocation owned by this failed bootstrap. Held
///aliases are removed before despawning, so neither the item nor actor pool leaks.
fn rollback(world:&mut World,entity:Entity){
    if let Some(slot)=world.get::<super::ActorSlot>(entity).copied(){
        if let Some(mut slots)=world.get_resource_mut::<super::ActorSlots>(){slots.release(slot);}
    }
    if let Some(equipment)=world.get::<EnemyEquipment>(entity).copied(){
        if let Some(mut items)=world.get_resource_mut::<WorldItems>(){
            for slot in [equipment.right,equipment.left].into_iter().flatten(){
                if let Some(item)=items.slots.get_mut(slot){
                    item.model_id=-1;item.location=super::world_items::ItemLocation::Removed;
                    item.free_motion=None;item.missile=None;item.smoke=None;
                }
            }
        }
    }
    if world.get_entity(entity).is_ok(){world.entity_mut(entity).despawn();}
}




