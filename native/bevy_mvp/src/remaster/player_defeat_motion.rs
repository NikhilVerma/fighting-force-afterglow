//!Player438670 boundaries borrowed from existing reaction/paired owners.
//!Controllers own events/completion; this later pass owns one frame decode.
use super::*;

pub(super) fn prepare(art:&CharacterAssets,character:CharacterId,heading:u16,current:FixedPoint,stride:&mut PlayerStride)->Result<Option<FixedPoint>,String>{
 let Some(mut reaction)=stride.reaction else{return Ok(None)};
 let slot=u16::try_from(reaction.clip.source_slot()).map_err(|_|"negative player reaction slot")?;
 let clip=art.bound_action_clip(character,slot).ok_or("dying player reaction has no actual bound clip")?;
 if reaction.frame>=clip.frames.len(){return Ok(None)}
 let previous=reaction.frame.checked_sub(1).ok_or("player reaction has not decoded its selection frame")?;
 let carried=clip.frames[previous].root;let decoded=&clip.frames[reaction.frame];
 let proposal=fighting_force_pc_core::pc_movement::propose_root_motion(art.executable(),art.action_metadata(slot)?,heading as i16,carried[1],carried[2],current.x,current.z)?.ok_or("dying player reaction requires unjoined local-forward motion")?;
 reaction.frame+=1;stride.reaction=Some(reaction);stride.last_root=RootStep{lateral:decoded.root[1]>>15,forward:decoded.root[2]>>15};
 Ok(Some(FixedPoint{x:proposal.x_fixed_16_16,z:proposal.z_fixed_16_16}))
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct PairedMotion{pub proposal:Option<FixedPoint>,pub needs_separation:bool}
impl PairedMotion{fn stopped()->Self{Self{proposal:None,needs_separation:false}}}
pub(super) fn selected_this_tick(action:&enemy_grab::PairedAction,tick:u64)->bool{action.frame==1&&action.selected_tick==tick}

pub(super) fn prepare_pair(
 art:&CharacterAssets,character:CharacterId,heading:u16,current:FixedPoint,
 action:&mut enemy_grab::PairedAction,last_root:&mut RootStep,
 tick:u64,prior_lateral:i32,held:bool,
)->Result<PairedMotion,String>{
 let clip=art.bound_action_clip(character,action.slot).ok_or("paired player action has no actual bound clip")?;
 let entered=selected_this_tick(action,tick);
 if !entered&&action.frame>=clip.frames.len(){return Ok(PairedMotion::stopped())}
 let decoded_index=if entered{0}else{action.frame};
 let carried=if entered{[0,prior_lateral.wrapping_shl(15),clip.selection_preload[1]]}else{
  let previous=action.frame.checked_sub(1).ok_or("paired player selection has not published frame zero")?;
  clip.frames[previous].root
 };
 let decoded=clip.frames.get(decoded_index).ok_or("paired player decode index outside actual clip")?;
 if !entered{action.frame+=1;}
 *last_root=RootStep{lateral:decoded.root[1]>>15,forward:decoded.root[2]>>15};
 let canonical=fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(i32::from(action.slot));
 //438670 decodes BEFORE the carried-victim gate. The three source exceptions
 //continue through movement; do not turn holding into a second pose clock.
 if held&&!matches!(canonical,0x8b|0xac|0x4d){return Ok(PairedMotion::stopped())}
 let flags=art.action_metadata(u16::try_from(canonical).map_err(|_|"invalid canonical paired action")?)?;
 let proposal=if flags&1!=0{
  action.local_forward_offset=action.local_forward_offset.wrapping_add(carried[2]);
  return Ok(PairedMotion{proposal:Some(current),needs_separation:true})
 }else{
  fighting_force_pc_core::pc_movement::propose_root_motion(art.executable(),flags,heading as i16,carried[1],carried[2],current.x,current.z)?.ok_or("normal paired root motion absent")?
 };
 Ok(PairedMotion{proposal:Some(FixedPoint{x:proposal.x_fixed_16_16,z:proposal.z_fixed_16_16}),needs_separation:!held})
}
