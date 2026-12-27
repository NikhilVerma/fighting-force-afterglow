//! Subway TOKEN202 use from40E890. Scene model299→300 is decimal, not hex.
//! Borrow the canonical scene owner shared with rendering/object callbacks.
use super::{Prop,StageRun,world_items::{PlayerEquipment,EnemyEquipment,WorldItems,ItemLocation}};
use crate::game_audio::SoundCueQueue;

///Borrowed canonical scene projection; never copies mutable model state.
pub(super) trait TurnstileScene{
    fn model(&self)->i32;
    fn set_model(&mut self,model:i32);
    fn position_xz(&self)->[i32;2];
    fn mpd_offset(&self)->usize;
}
impl TurnstileScene for Prop{
    fn model(&self)->i32{self.model_id}fn set_model(&mut self,m:i32){self.model_id=m;}
    fn position_xz(&self)->[i32;2]{[self.source_position.x,self.source_position.z]}
    fn mpd_offset(&self)->usize{self.source_mpd_offset}
}
///Use this when SequenceObjects owns the real scene row. Its origin metadata
///supplies MPD identity; the row's model/position remain the only live values.
pub(super) struct CanonicalTurnstile<'a>{pub row:&'a mut fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject,pub mpd:usize}
impl TurnstileScene for CanonicalTurnstile<'_>{
    fn model(&self)->i32{self.row.model_id}fn set_model(&mut self,m:i32){self.row.model_id=m;}
    fn position_xz(&self)->[i32;2]{[self.row.position.x,self.row.position.z]}
    fn mpd_offset(&self)->usize{self.mpd}
}
pub(super) trait TokenHand{
    fn right_alias(&self)->Option<usize>;
    fn clear_right_alias(&mut self);
}
impl TokenHand for PlayerEquipment{
    fn right_alias(&self)->Option<usize>{self.right}
    fn clear_right_alias(&mut self){self.right=None;self.right_model=None;}
}
impl TokenHand for EnemyEquipment{
    fn right_alias(&self)->Option<usize>{self.right}
    fn clear_right_alias(&mut self){self.right=None;}
}
///Map metadata/geometry remain their live WorldCollision owners. Rebuilding
///must select the FIRST OTHER record linked to this exact canonical scene row.
pub(super) trait TurnstileMap{
    ///Source current record gate+C=0 and region type+8=17.
    fn disable_trigger(&mut self,record:usize)->Result<(),String>;
    ///Source origin words use signed short truncation of integer(sceneX)+32
    ///and integer(sceneZ). Rebuild actual model300 through its source profile;
    ///same-record/no-other is not permission to rebuild a different object.
    fn rebuild_first_other_linked(&mut self,trigger:usize,scene_mpd:usize,origin:[i16;2],model:i32)->Result<(),String>;
}
///Returns false only for source's ordinary nonmatching alias/model/scene gates.
///Once entered, every write is synchronous and retained if a later service fails.
pub(super) fn use_token(trigger:usize,scene:&mut impl TurnstileScene,hand:&mut impl TokenHand,items:&mut WorldItems,
    run:&mut StageRun,sounds:&mut SoundCueQueue,map:&mut impl TurnstileMap)->Result<bool,String>{
    let Some(alias)=hand.right_alias()else{return Ok(false)};
    let item=items.slots.get(alias).ok_or("turnstile right alias outside source item pool")?;
    if item.model_id!=0x202||scene.model()!=299{return Ok(false)}
    sounds.push(0x98,0xc0,0x1800);run.prop_shake=4;scene.set_model(300);
    hand.clear_right_alias();
    //Only source model and alias are changed. Location is its native index;
    //other item bytes remain intact until the first-free allocator overwrites.
    let item=&mut items.slots[alias];item.model_id=-1;item.location=ItemLocation::Removed;
    map.disable_trigger(trigger)?;
    let x=((scene.position_xz()[0]>>16)as i16).wrapping_add(32);
    let z=(scene.position_xz()[1]>>16)as i16;
    map.rebuild_first_other_linked(trigger,scene.mpd_offset(),[x,z],300)?;
    Ok(true)
}


