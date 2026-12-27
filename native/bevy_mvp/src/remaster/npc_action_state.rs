//! Same-callback ordinary NPC selection; structural insertions wait for Bevy's
//! barrier, but their typed pending cell is authoritative immediately.
use super::*;
#[derive(Component,Clone,Debug,Default)]
pub(crate) struct PendingNpcReaction{
    pub new_reaction:Option<EnemyReaction>,
    pub startup_cleared:bool,
    pub mounted_cleared:bool,
}
pub(crate) fn current_reaction<'a>(reaction:Option<&'a EnemyReaction>,pending:Option<&'a PendingNpcReaction>)->Option<&'a EnemyReaction>{
    pending.and_then(|p|p.new_reaction.as_ref()).or(reaction)
}
pub(crate) fn action_slot(brain:&EnemyBrain,reaction:Option<&EnemyReaction>,startup:Option<&EnemyStartupAction>,pending:Option<&PendingNpcReaction>)->i32{
    if let Some(new)=pending.and_then(|p|p.new_reaction.as_ref()){return new.clip.source_slot()}
    if !pending.is_some_and(|p|p.startup_cleared)&&let Some(startup)=startup{return i32::from(startup.slot)}
    held_item_actions::projectile_animation_slot(brain,reaction)
}
pub(crate) struct GenericNpcAction<'a>{
    pub reaction:Option<&'a mut EnemyReaction>,
    pub startup:Option<&'a EnemyStartupAction>,
    pub pending:&'a mut PendingNpcReaction,
}
impl GenericNpcAction<'_>{
    pub(crate) fn action_slot(&self,brain:&EnemyBrain)->i32{
        action_slot(brain,self.reaction.as_deref(),self.startup,Some(self.pending))
    }
    pub(crate) fn reaction(&self)->Option<&EnemyReaction>{current_reaction(self.reaction.as_deref(),Some(self.pending))}
    pub(crate) fn select(&mut self,mut state:EnemyReaction,art:&CharacterAssets,character:CharacterId,contacts:&mut crate::actor_contact_history::ActorContactHistory)->Result<bool,String>{
        //437A60 refuses replacement while RHIT119's source frame is live.
        let startup_live=self.startup.filter(|_|!self.pending.startup_cleared);
        let pending=self.pending.new_reaction.as_ref();
        let current_slot=pending.map(|p|p.clip.source_slot()).or_else(||startup_live.map(|p|i32::from(p.slot)))
            .or_else(||self.reaction.as_deref().map(|p|p.clip.source_slot()));
        if current_slot==Some(0x119){
            let length=art.bound_action_clip(character,0x119).map(|clip|clip.frames.len());
            let next=if let Some(reaction)=pending{reaction.progress.source_next_frame(length)?}
                else if let Some(startup)=startup_live{
                    let length=length.ok_or("startup119 lacks a typed null next-frame owner")?;
                    if startup.next_frame>=length{-1}else{i32::try_from(startup.next_frame).map_err(|_|"startup119 cursor exceeds source integer")?}
                }else{self.reaction.as_deref().ok_or("RHIT owner disappeared")?.progress.source_next_frame(length)?};
            if !crate::actor_contact_history::ActorContactHistory::selection_accepted(0x119,next){return Ok(false)}
        }
        state.resolve_selection_binding(art.bound_action_clip(character,state.clip.source_slot() as u16).is_some());
        if let Some(existing)=self.reaction.as_deref_mut(){*existing=state;}
        else{self.pending.new_reaction=Some(state);}
        self.pending.startup_cleared=true;contacts.clear();Ok(true)
    }
    pub(crate) fn flush(&mut self,commands:&mut Commands,entity:Entity){self.pending.flush(commands,entity)}
}
///43B000 null prepass for this one actor slot. Selection/pending ownership is
///read at the actual turn, not copied at frame start or applied as a batch.
///True means null action owns the turn, including already-exhausted nulls.
pub(crate) fn late_null_prepass(
    reaction:Option<&mut EnemyReaction>,startup:Option<&EnemyStartupAction>,
    pending:&mut PendingNpcReaction,
)->Result<bool,String>{
    let current=if let Some(reaction)=pending.new_reaction.as_mut(){Some(reaction)}
        else if startup.is_some()&&!pending.startup_cleared{return Ok(false)}else{reaction};
    let Some(current)=current else{return Ok(false)};
    if current.progress.animated_frame().is_some(){return Ok(false)}
    current.progress.mark_null_exhausted_at_prepass();Ok(true)
}

impl PendingNpcReaction{
    pub(crate) fn flush(&mut self,commands:&mut Commands,entity:Entity){
        if self.new_reaction.is_none()&&!self.startup_cleared&&!self.mounted_cleared{return}
        //Retain overlay visibility until the actual barrier. The first queued
        //flush publishes the latest cell, so repeated contacts cannot replay
        //a stale first selection or revive startup in the intervening calls.
        commands.queue(move|world:&mut World|Self::publish(world,entity));
    }
    pub(crate) fn publish(world:&mut World,entity:Entity){
            let Some(mut pending)=world.get_mut::<PendingNpcReaction>(entity) else{return};
            let new=pending.new_reaction.take();let startup=pending.startup_cleared;
            let mounted=pending.mounted_cleared;pending.startup_cleared=false;pending.mounted_cleared=false;
            drop(pending);
            let mut actor=world.entity_mut(entity);
            if let Some(new)=new{actor.insert(new);}
            if startup{actor.remove::<EnemyStartupAction>();}
            if mounted{actor.remove::<MountedRider>();}
    }
}
