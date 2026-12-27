//!435790 world-height continuation; no decoder or parallel Y owner.
use super::*;
use super::scripted_recovery::{RecoveryActor,RecoveryServices};
#[derive(Component,Clone,Copy,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OrdinaryDropState{pub velocity:i8,#[serde(serialize_with="checkpoint_linked_index::serialize",deserialize_with="checkpoint_linked_index::deserialize")]pub linked_item:Option<usize>}
impl OrdinaryDropState{
    ///42CAB0 clears the actor and explicitly initializesAC to−1.
    pub(super) fn allocated()->Self{Self{velocity:0,linked_item:None}}
}
struct Host<'a>{brain:&'a mut EnemyBrain,animation:&'a mut super::scripted_movement_owner::ScriptedActorPlayback,
    equipment:&'a EnemyEquipment,contacts:&'a mut ActorContactHistory,art:&'a CharacterAssets,exe:&'a[u8],
    items:&'a mut WorldItems,sounds:&'a mut SoundCueQueue,tick:i32,linked_item:Option<usize>}
impl fighting_force_pc_core::pc_airborne_actor_drop::Host for Host<'_>{
 type Error=String;
 fn action(&self)->i32{self.animation.action()}
 fn next_frame(&self)->i32{self.animation.next_frame()}
 fn linked_item(&self)->Option<usize>{self.linked_item}
 fn mark_item_landed(&mut self,slot:usize)->Result<(),String>{
  //Source writes the allocated row even if its model has since retired.
  let item=self.items.slots.get_mut(slot).ok_or("ordinary drop linked item outside64-row pool")?;
  item.bounce_count=1;if let Some(motion)=item.free_motion.as_mut(){motion.set_bounce_count(1);}Ok(())
 }
 fn select(&mut self,requested:i32)->Result<(),String>{
  super::scripted_npc_planner::request_owned(self.brain,self.animation,self.equipment,self.contacts,
   &super::scripted_npc_planner::SelectionInputs{art:self.art,executable:self.exe,items:self.items,tick:self.tick},requested)?;Ok(())
 }
 fn sound(&mut self,id:i32,volume:i32,pitch:i32)->Result<(),String>{self.sounds.push(id,volume,pitch);Ok(())}
}
pub(super) fn advance(a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,state:&mut OrdinaryDropState,sounds:&mut SoundCueQueue)->Result<(),String>{
 let terminal=fighting_force_pc_core::pc_actor_motion_constants::airborne_terminal_speed(s.executable)?;
 let stage=a.animation.source_identity().1;let tick=i32::try_from(s.tick).map_err(|_|"ordinary drop tick outside signed clock")?;
 let mut host=Host{brain:a.brain,animation:a.animation,equipment:a.equipment,contacts:a.contacts,art:s.art,exe:s.executable,items:s.items,sounds,tick,linked_item:state.linked_item};
 fighting_force_pc_core::pc_airborne_actor_drop::advance(a.elevation.source_fixed_mut(),&mut state.velocity,stage,terminal,&mut host)
}

mod checkpoint_linked_index {
 use serde::{Serialize,Deserialize,Serializer,Deserializer};
 pub(super) fn serialize<S:Serializer>(v:&Option<usize>,s:S)->Result<S::Ok,S::Error>{v.map(u64::try_from).transpose().map_err(serde::ser::Error::custom)?.serialize(s)}
 pub(super) fn deserialize<'de,D:Deserializer<'de>>(d:D)->Result<Option<usize>,D::Error>{Option::<u64>::deserialize(d)?.map(usize::try_from).transpose().map_err(serde::de::Error::custom)}
}


