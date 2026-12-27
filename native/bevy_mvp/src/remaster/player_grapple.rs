//! Stable actor-pair state for the PC grab, hold, and neutral release route.
//! Source guards and held placement live in `fighting_force_pc_core`.

use super::enemy_navigation::EnemyMotion;
use super::enemy_reaction::{EnemyReaction, EnemyReactionClip};
use super::{ActorSlot, EnemyBrain, Fighter};
use bevy::prelude::*;
use std::collections::BTreeMap;
use crate::game::PlayerSlot;

///A pair's two directed attachments are independent source facts. Damage can
///detach the victim while the holder still remembers whom it is holding.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum PairAttachment{
    Linked,
    HolderOnly,
    VictimOnly,
    #[default]
    Unlinked,
}
impl PairAttachment{
    pub fn holder_holds_victim(self)->bool{matches!(self,Self::Linked|Self::HolderOnly)}
    pub fn victim_is_held(self)->bool{matches!(self,Self::Linked|Self::VictimOnly)}
    pub fn clear_holder_link(&mut self){*self=if self.victim_is_held(){Self::VictimOnly}else{Self::Unlinked};}
    pub fn clear_victim_link(&mut self){*self=if self.holder_holds_victim(){Self::HolderOnly}else{Self::Unlinked};}
    pub fn clear_both(&mut self){*self=Self::Unlinked;}
}

#[derive(Clone, Copy, Debug, Eq, PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum GrapplePhase {
    Reaching,
    Holding,
    NeutralRelease { recovery_at: u64 },
    RearRelease { until_tick: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrappledEnemy {
    pub holder: crate::game::PlayerSlot,
    pub slot: ActorSlot,
    pub phase: GrapplePhase,
    pub attachment:PairAttachment,
    /// Last PC GRAB-1 selection for the held actor.
    pub selected_tick: u64,
    /// Last holder action transition (GRAB1 to STBY7).
    pub phase_tick: u64,
    /// Completed PUNCH4C loops in the currently linked player combo.
    pub completed_repeats: i16,
    /// PC held victim +0x7b, initialized by 0044e7f0.
    pub escape_remaining: i8,
    pub escaping: bool,
    /// Escape selection skips only this callback's holder-follow operation.
    pub skip_follow_tick: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ThrowKind {
    Forward,
    Overhead,
}
impl ThrowKind {
    pub fn victim_slot(self) -> u16 {
        match self {
            Self::Forward => 0xbb,
            Self::Overhead => 0xb4,
        }
    }
    pub fn victim_clip(self) -> &'static str {
        match self {
            Self::Forward => "THROWN9",
            Self::Overhead => "THROWN1",
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReleasedThrow {
    pub holder: crate::game::PlayerSlot,
    pub slot: ActorSlot,
    pub kind: ThrowKind,
    pub selected_tick: u64,
    pub callback_timer: u16,
    pub recovery_at: Option<u64>,
}

/// Typed links consumed by source collision/projectile adapters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorPairLinks {
    pub held_by: Option<ActorSlot>,
    pub holding: Option<ActorSlot>,
}
impl ActorPairLinks {
    pub fn is_linked(self) -> bool { self.held_by.is_some() || self.holding.is_some() }
    pub fn for_pair(actor: ActorSlot, holder: ActorSlot, victim: ActorSlot) -> Self {
        Self::for_attachment(actor,holder,victim,PairAttachment::Linked)
    }
    pub fn for_attachment(actor:ActorSlot,holder:ActorSlot,victim:ActorSlot,attachment:PairAttachment)->Self{
        Self{held_by:(actor==victim&&attachment.victim_is_held()).then_some(holder),
            holding:(actor==holder&&attachment.holder_holds_victim()).then_some(victim)}
    }
}

#[derive(Resource, Clone, Debug, Default,serde::Deserialize)]
#[serde(try_from="checkpoint::GrappleValue")]
pub struct PlayerGrapple {
    active: [Option<GrappledEnemy>;2],
    /// Victims whose78 still names a player after its outgoing7A was cleared
    /// or replaced. These are real directed links, not released throw clocks.
    pub retained_victims: BTreeMap<u8,GrappledEnemy>,
    /// Once unlinked, each victim advances independently of Hawk's next grab.
    pub released: BTreeMap<u8, ReleasedThrow>,
}

impl PlayerGrapple {
    pub fn active_for(&self, holder:PlayerSlot)->Option<GrappledEnemy>{self.active[holder.index()]}
    pub fn active_for_mut(&mut self, holder:PlayerSlot)->Option<&mut GrappledEnemy>{self.active[holder.index()].as_mut()}
    pub fn clear_active_for(&mut self, holder:PlayerSlot){self.active[holder.index()]=None;}
    pub fn replace_active_for(&mut self, holder:PlayerSlot, pair:Option<GrappledEnemy>)->Result<(),String>{
        //Validate BEFORE replacing/detaching any live incoming or outgoing link.
        if pair.is_some_and(|pair|pair.slot.0>=8||usize::from(pair.slot.0)==holder.index()||pair.holder!=holder
            ||self.victim_pair(pair.slot).is_some_and(|existing|existing.holder!=holder)){
            return Err("active holder identity or victim ownership mismatch".into())
        }
        if let Some(next)=pair {
            if self.active_for(holder).is_some_and(|old|old.slot!=next.slot){self.detach_holder_to_retained_for(holder);}
            if next.attachment.victim_is_held(){self.retained_victims.remove(&next.slot.0);}
        }
        self.active[holder.index()]=pair;Ok(())
    }

    pub fn start_for(&mut self, holder:PlayerSlot, slot: ActorSlot, tick: u64) -> Result<(),String> {
        if slot.0>=8||usize::from(slot.0)==holder.index(){return Err("invalid player-held victim endpoint".into())}
        //44E7F0 checks this victim's78, not another player's unrelated7A.
        if self.victim_pair(slot).is_some_and(|pair|pair.holder!=holder){
            return Err("player-held victim already has another holder".into());
        }
        self.detach_holder_to_retained_for(holder);
        self.retained_victims.remove(&slot.0);
        self.active[holder.index()] = Some(GrappledEnemy {
            holder,slot,phase:GrapplePhase::Reaching,attachment:PairAttachment::Linked,
            selected_tick:tick,phase_tick:tick,completed_repeats:0,
            escape_remaining:127,escaping:false,skip_follow_tick:None,
        });
        Ok(())
    }
    pub fn hold_for(&mut self, holder:PlayerSlot, tick: u64) {
        if let Some(pair)=self.active_for_mut(holder){pair.phase=GrapplePhase::Holding;pair.phase_tick=tick;}
    }
    pub fn neutral_release_for(&mut self, holder:PlayerSlot, tick: u64) {
        if let Some(pair)=self.active_for_mut(holder){
            pair.attachment.clear_both();
            pair.phase=GrapplePhase::NeutralRelease{recovery_at:tick+0xf};
            pair.selected_tick=tick;pair.escaping=false;pair.skip_follow_tick=None;
        }
    }
    ///Only the matching victim's metadata timer is consumed.
    pub fn take_neutral_release(&mut self, slot: ActorSlot) -> Option<u64> {
        let index=self.active.iter().position(|pair|pair.is_some_and(|pair|pair.slot==slot
            &&matches!(pair.phase,GrapplePhase::NeutralRelease{..})))?;
        let pair=self.active[index]?;
        let GrapplePhase::NeutralRelease{recovery_at}=pair.phase else{return None};
        self.active[index]=None;Some(recovery_at)
    }
    pub fn rear_release_for(&mut self, holder:PlayerSlot, tick: u64) {
        if let Some(pair)=self.active_for_mut(holder){
            pair.attachment.clear_both();pair.phase=GrapplePhase::RearRelease{until_tick:tick+1};
            pair.selected_tick=tick;pair.phase_tick=tick;
        }
    }
    pub fn forward_throw_for(&mut self, holder:PlayerSlot, tick: u64){self.release_throw(holder,ThrowKind::Forward,tick);}
    pub fn overhead_throw_for(&mut self, holder:PlayerSlot, tick: u64){self.release_throw(holder,ThrowKind::Overhead,tick);}
    fn release_throw(&mut self, holder:PlayerSlot, kind:ThrowKind, tick:u64){
        if let Some(pair)=self.active[holder.index()].take(){
            self.released.insert(pair.slot.0,ReleasedThrow{holder,slot:pair.slot,kind,
                selected_tick:tick,callback_timer:0,recovery_at:None});
        }
    }
    pub fn interrupt_holder_damage_for(&mut self, holder:PlayerSlot)->Option<ActorSlot>{
        let pair=self.active_for(holder)?;
        if !pair.attachment.holder_holds_victim(){return None}
        self.clear_victim_link(pair.slot);self.detach_holder_to_retained_for(holder);Some(pair.slot)
    }
    pub fn victim_pair(&self,slot:ActorSlot)->Option<&GrappledEnemy>{
        self.active.iter().flatten().find(|pair|pair.slot==slot&&pair.attachment.victim_is_held())
            .or_else(||self.retained_victims.get(&slot.0))
    }
    pub fn victim_pair_mut(&mut self,slot:ActorSlot)->Option<&mut GrappledEnemy>{
        if let Some(index)=self.active.iter().position(|pair|pair.is_some_and(|pair|pair.slot==slot&&pair.attachment.victim_is_held())){
            self.active[index].as_mut()
        }else{self.retained_victims.get_mut(&slot.0)}
    }
    ///44EC9F clears only this holder7A; preserve old victim78 and its timer.
    pub fn detach_holder_to_retained_for(&mut self, holder:PlayerSlot){
        if let Some(mut pair)=self.active[holder.index()].take(){
            pair.attachment.clear_holder_link();
            if pair.attachment.victim_is_held(){self.retained_victims.insert(pair.slot.0,pair);}
        }
    }
    pub fn links(&self,slot:ActorSlot)->ActorPairLinks{
        ActorPairLinks{held_by:self.victim_pair(slot).map(|pair|ActorSlot(pair.holder.index()as u8)),
            holding:PlayerSlot::new(slot.0).ok().and_then(|holder|self.active_for(holder))
                .filter(|pair|pair.attachment.holder_holds_victim()).map(|pair|pair.slot)}
    }
    pub fn still_linked(&self,slot:ActorSlot)->bool{self.victim_pair(slot).is_some()}
    pub fn clear_victim_link(&mut self,slot:ActorSlot){
        //One victim78 can have one incoming owner; stale holder-only7A aliases
        //may also name it and must keep their outgoing attachments intact.
        for pair in self.active.iter_mut().flatten().filter(|pair|pair.slot==slot){pair.attachment.clear_victim_link();}
        self.retained_victims.remove(&slot.0);
    }
    ///42C9D0/438EF0 use victim78 to clear its holder's CURRENT7A.
    pub fn clear_pair_containing_victim(&mut self,slot:ActorSlot){
        if let Some(pair)=self.active.iter_mut().flatten().find(|pair|pair.slot==slot&&pair.attachment.victim_is_held()){
            pair.attachment.clear_both();
        }else if let Some(old)=self.retained_victims.remove(&slot.0){self.detach_holder_to_retained_for(old.holder);}
    }
    pub fn damage_holder_link(&mut self,holder:ActorSlot){
        let Ok(owner)=PlayerSlot::new(holder.0)else{return};
        if let Some(pair)=self.active_for(owner)
            &&pair.attachment.holder_holds_victim()&&pair.slot.0!=0{
            self.clear_victim_link(pair.slot);
            if let Some(pair)=self.active_for_mut(owner){pair.attachment.clear_both();}
        }
    }
    ///Retirement/allocation of a VICTIM. Other holders/victims remain live.
    pub fn forget_actor(&mut self,slot:ActorSlot){
        for pair in &mut self.active {if pair.is_some_and(|pair|pair.slot==slot){*pair=None;}}
        self.retained_victims.remove(&slot.0);self.released.remove(&slot.0);
    }
    pub fn controls_enemy(&self,slot:ActorSlot)->bool{self.still_linked(slot)||self.released.contains_key(&slot.0)}
    pub fn releases_to_world_motion(&self,slot:ActorSlot)->bool{self.released.contains_key(&slot.0)}
    pub fn finish_release_for(&mut self,holder:PlayerSlot,tick:u64){
        if self.active_for(holder).is_some_and(|pair|matches!(pair.phase,GrapplePhase::RearRelease{until_tick}if tick>=until_tick)){
            self.active[holder.index()]=None;
        }
    }
}

/// `0042dd40` maps a suit's current action to the effective action inspected
/// by `0044e7f0`. These are the source slots for Bevy's current suit states.
pub fn effective_enemy_action(
    fighter: &Fighter,
    brain: &EnemyBrain,
    reaction: Option<&EnemyReaction>,
) -> Option<i32> {
    if fighter.health <= 0 || brain.birth_frame.is_some() || brain.weapon_phase.is_some() {
        return None;
    }
    if let Some(reaction) = reaction {
        return (reaction.clip == EnemyReactionClip::Dizzy).then_some(0xec);
    }
    if let Some(attack) = fighter.attack {
        return attack.suit_strike.map(i32::from);
    }
    Some(match brain.motion {
        EnemyMotion::Stand => brain.idle_clip.slot(),
        EnemyMotion::Walk => 0x52,
        EnemyMotion::Run => 0x57,
        EnemyMotion::StepBack => 0x67,
        EnemyMotion::StepRight => 0x6c,
        EnemyMotion::StepLeft => 0x71,
        EnemyMotion::BlockIn => 0x39,
        EnemyMotion::BlockOut => 0x3a,
        EnemyMotion::BlockHit => 0x3b,
        EnemyMotion::BlockHold => 0x3c,
        EnemyMotion::CounterAttack => 0xe6,
        EnemyMotion::CounterGrab => 0xe7,
        EnemyMotion::CounterKick => 0xe8,
    })
}



#[path="grapple_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::SavedGrapples;






