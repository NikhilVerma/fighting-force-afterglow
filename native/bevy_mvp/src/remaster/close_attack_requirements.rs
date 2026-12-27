//! Immutable content requirements for the source434040/42AA50 service.
//! A loaded actor can appear later through a scene/script callback, so the
//! requirement uses loaded identities plus authored/overridden spawns.
use crate::{content::StageBlueprint,stage_catalog::StageId,vulkan_close_attack::CloseAttackTables};
use fighting_force_pc_core::{pc_asset_repository::AssetRepository,pc_campaign_character_registry::StageCharacterConfig,pc_ordinary_actor_family::{family,OrdinaryActorFamily}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum CloseAttackController{Common,Mounted,Jet,Vulkan,VampDelegate,ZengDelegate}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct ActorRequirement{pub kind:i16,pub controller:CloseAttackController}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub(crate) struct CloseAttackRequirements{actors:Vec<ActorRequirement>}
impl CloseAttackRequirements{
 fn include(&mut self,kind:i16,stage_index:i32){
  let controller=match kind{12 if fighting_force_pc_core::pc_actor_controller_wrappers::requires_close_attack(kind,stage_index)=>Some(CloseAttackController::VampDelegate),14 if fighting_force_pc_core::pc_actor_controller_wrappers::requires_close_attack(kind,stage_index)=>Some(CloseAttackController::ZengDelegate),48=>Some(CloseAttackController::Jet),50=>Some(CloseAttackController::Vulkan),_=>match family(kind){Some(OrdinaryActorFamily::Common)=>Some(CloseAttackController::Common),Some(OrdinaryActorFamily::Mounted)=>Some(CloseAttackController::Mounted),None=>None}};
  if let Some(controller)=controller{if !self.actors.iter().any(|row|row.kind==kind){self.actors.push(ActorRequirement{kind,controller});self.actors.sort_by_key(|row|row.kind);}}
 }
 pub(crate) fn from_config(config:&StageCharacterConfig)->Result<Self,String>{
  let stage=StageId::parse(config.stage)?;let stage_index=stage.campaign_index().ok_or("close-attack source stage index absent")?as i32;
  let mut out=Self::default();for actor in &config.actors{out.include(i16::try_from(actor.actor_type).map_err(|_|format!("stage{} actor{} exceeds source signed kind",config.stage,actor.actor_type))?,stage_index);}Ok(out)
 }
 pub(crate) fn from_content(config:&StageCharacterConfig,blueprint:&StageBlueprint)->Result<Self,String>{
  if config.stage!=blueprint.stage_id.as_str(){return Err(format!("close-attack requirements stage{} roster does not match stage{} blueprint",config.stage,blueprint.stage_id.as_str()))}
  let mut out=Self::from_config(config)?;for spawn in blueprint.waves.iter().flat_map(|wave|&wave.spawns){out.include(spawn.enemy.source_type,blueprint.stage_id.campaign_index().ok_or("close-attack source stage index absent")?as i32);}Ok(out)
 }
 pub(crate) fn actors(&self)->&[ActorRequirement]{&self.actors}
 pub(crate) fn is_required(&self)->bool{!self.actors.is_empty()}
 ///No profile fallback: absent/corrupt source MVS is a factory error when
 ///any actual controller needs this service. No resource is needed otherwise.
 pub(crate) fn load(&self,repo:&AssetRepository,stage:&StageId,exe:&[u8])->Result<Option<CloseAttackTables>,String>{
  if !self.is_required(){return Ok(None)}
  CloseAttackTables::from_stage(repo,stage,exe).map(Some).map_err(|error|format!("stage{} source close-attack tables {} required by {:?}: {error}",stage.as_str(),stage.level_mvs(),self.actors))
 }
}

