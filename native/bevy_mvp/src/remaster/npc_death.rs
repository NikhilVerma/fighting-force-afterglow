//!Immediate NPC death admission shared by contact receivers. The caller
//!keeps its own hit effects, action selection and mounted-tail order.
use super::*;
pub(crate) enum Age<'a>{
    Counter(&'a mut i8),
    Ordinary{current:Option<&'a mut EnemyDeath>,pending:Option<&'a mut Option<EnemyDeath>>},
}
impl Age<'_>{
    pub(crate) fn value(&self)->i8{match self{
        Self::Counter(value)=>**value,
        Self::Ordinary{current,pending}=>current.as_ref().map(|d|d.counter as i8)
            .or_else(||pending.as_ref().and_then(|p|p.as_ref().map(|d|d.counter as i8))).unwrap_or(0),
    }}
    fn enter(&mut self,tick:u64)->Result<(),String>{match self{
        Self::Counter(value)=>**value=1,
        Self::Ordinary{current,pending}=>if let Some(current)=current.as_deref_mut(){current.counter=1;}
            else{**pending.as_mut().ok_or("NPC death has no same-callback lifecycle owner")?=Some(EnemyDeath::new(tick));},
    }Ok(())}
}
pub(crate) struct Receiver<'a>{pub slot:ActorSlot,pub kind:i16,pub fighter:&'a mut Fighter,
    pub equipment:&'a mut EnemyEquipment,pub age:Age<'a>}
pub(crate) struct Services<'a>{pub items:&'a mut WorldItems,pub combat:&'a mut CombatDirector,
    pub sounds:&'a mut SoundCueQueue,pub run:&'a mut StageRun,pub lives:&'a mut PlayerLives}
///Hands are the retained pre-controller snapshot, supplied only when needed.
///No reaction policy, pose rebuilding or corpse retirement belongs here.
///438EF0/439440 credit actor+81 only when it identifies player0 or1.
///No absent/NPC attribution falls back to the primary player.
pub(crate) fn credit_last_player(lives:&mut PlayerLives,kind:i16,last:Option<u8>)->Option<(PlayerSlot,i32)>{
    let owner=last.and_then(|slot|PlayerSlot::new(slot).ok())?;
    let points=credited_kill_points(kind,last)?;
    lives.get_mut(owner).score=lives.get(owner).score.wrapping_add(points);
    Some((owner,points))
}
pub(crate) fn enter(mut receiver:Receiver<'_>,hands:Option<[[i32;3];2]>,tick:u64,
    s:Services<'_>,clear_incoming:impl FnOnce(ActorSlot)->Result<(),String>)->Result<(),String>{
    receiver.fighter.health=0;
    if receiver.age.value()!=0{return Ok(())}
    let voice=s.combat.actor_death_sound(receiver.kind);
    s.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
    if receiver.equipment.right.is_some()||receiver.equipment.left.is_some(){
        let[right,left]=hands.ok_or("NPC death lacks retained hand geometry")?;
        receiver.equipment.release_hands(s.items,right,left)?;
    }
    credit_last_player(s.lives,receiver.kind,receiver.fighter.last_damage_from);
    s.run.kills=s.run.kills.wrapping_add(1);
    clear_incoming(receiver.slot)?;
    receiver.age.enter(tick)
}
