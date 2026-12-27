//! Implemented common/mounted controller identity, separate from stage admission.
//!418F00 membership is supplied by core; actual bank identity must also exist.
use super::*;
use fighting_force_pc_core::pc_ordinary_actor_family::{self,OrdinaryActorFamily};
pub(super) fn supports(kind:i16)->bool{
 fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(kind)
  &&u16::try_from(kind).ok().and_then(CharacterId::from_pc_actor_type).is_some()
}
pub(super) fn controller_kinds()->Vec<i16>{(0i16..64).filter(|kind|supports(*kind)).collect()}
pub(super) fn primary_common(kind:i16)->bool{
 fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(kind)
  &&pc_ordinary_actor_family::family(kind)!=Some(OrdinaryActorFamily::Mounted)
}
///42CCE0 primary entry. Dynamic42BD70/42BCE0 and mounted pair allocation
///have different decode phases and never use this helper.
pub(crate) fn install_primary(commands:&mut Commands,entity:Entity,spawn:&EnemySpawn,behavior:crate::content::SpawnBehavior,stage_index:usize){
 if primary_common(spawn.source_type){
  //The initializer validates actual art/bank, descriptor and canonical owners.
  super::scripted_movement_owner::queue_install_ordinary(commands,entity,behavior,stage_index);
 }
}


///A validated content transaction, not another user-facing stage allowlist.
///Presence enables the source controller schedule; absence keeps legacy
///research systems separate until the factory can provide every real owner.
#[derive(Resource,Clone,Debug)]
pub(crate) struct ActorControllerPlan{stage:crate::stage_catalog::StageId,ordinary_kinds:Vec<i16>}
impl ActorControllerPlan{
 pub(crate) fn from_content(config:&fighting_force_pc_core::pc_campaign_character_registry::StageCharacterConfig,
    stage:&StageBlueprint,art:&CharacterAssets,tables:Option<&crate::vulkan_close_attack::CloseAttackTables>)->Result<Self,String>{
  if config.stage!=stage.stage_id.as_str(){return Err("controller plan loaded roster/stage mismatch".into())}
  let mut required=std::collections::BTreeSet::new();
  for actor in &config.actors{if actor.actor_type>=4{required.insert(i16::try_from(actor.actor_type).map_err(|_|"controller kind exceeds source short")?);}}
  for spawn in stage.waves.iter().flat_map(|wave|&wave.spawns){required.insert(spawn.enemy.source_type);if let Some(linked)=spawn.enemy.linked_actor_type{required.insert(linked);}}
  for kind in required{
   if kind==17{continue}
   let character=u16::try_from(kind).ok().and_then(CharacterId::from_pc_actor_type).ok_or_else(||format!("controller{kind} has no actual native model identity"))?;
   if !(supports(kind)||matches!(kind,48|50|51)){return Err(format!("controller{kind} has no joined source callback"))}
   if !art.source_bank_loaded(character){return Err(format!("controller{kind}/{character:?} lacks actual loaded source bank"))}

  }
  if crate::close_attack_requirements::CloseAttackRequirements::from_content(config,stage)?.is_required()&&tables.is_none(){
   return Err("source controller plan requires actual loaded MVS tables".into())
  }
  //Capabilities follow actual loaded banks, including dynamic vehicle and
  //hover identities that need not appear in the initial actor records.
  let ordinary_kinds=controller_kinds().into_iter().filter(|kind|u16::try_from(*kind).ok().and_then(CharacterId::from_pc_actor_type).is_some_and(|id|art.source_bank_loaded(id))).collect();
  Ok(Self{stage:stage.stage_id.clone(),ordinary_kinds})
 }
 pub(crate) fn stage(&self)->&crate::stage_catalog::StageId{&self.stage}
 pub(crate) fn ordinary_kinds(&self)->&[i16]{&self.ordinary_kinds}
}
