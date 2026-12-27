//! Selection-only live ECS boundary shared by incoming contact callers.
//!Damage, hands, attribution writes and mount overrides stay with the caller.
use super::*;
use bevy::ecs::query::QueryData;

#[derive(Clone,Copy,Debug)]
pub(super) enum Attribution{Actor(Entity),PreserveSourceCredit,Unattributed}
#[derive(QueryData)]#[query_data(mutable)]
struct Owners{
    fighter:&'static mut Fighter,brain:&'static mut EnemyBrain,character:&'static CharacterId,
    reaction:Option<&'static mut EnemyReaction>,startup:Option<&'static EnemyStartupAction>,
    pending:&'static mut npc_action_state::PendingNpcReaction,contacts:&'static mut ActorContactHistory,
    scripted:Option<&'static mut ScriptedActorPlayback>,playback:Option<&'static mut crate::source_action_playback::SourceActionPlayback>,
    vulkan:Option<&'static mut crate::vulkan_runtime::VulkanRuntime>,jet:Option<&'static mut crate::jet_ground_movement::JetActionState>,
}
fn preserved_owner(world:&World,entity:Entity)->Option<Entity>{
    if let Some(reaction)=world.get::<npc_action_state::PendingNpcReaction>(entity).and_then(|p|p.new_reaction.as_ref()){
        return reaction.owner
    }
    if let Some(reaction)=world.get::<EnemyReaction>(entity){return reaction.owner}
    //Source38950 never reads or writes81. Entity is generic reaction metadata,
    //not another source credit owner: unresolved/unowned slots stay unowned.
    let credit=world.get::<Fighter>(entity).and_then(|f|f.last_damage_from);
    credit.and_then(|slot|world.iter_entities().find(|e|e.get::<ActorSlot>().is_some_and(|s|s.0==slot)).map(|e|e.id()))
}
pub(super) fn select(world:&mut World,entity:Entity,slot:u16,attribution:Attribution,tick:u64)->Result<bool,String>{
    if !super::actor_presence::active(world,entity)?{return Ok(false)}
    let owner=match attribution{Attribution::Actor(owner)=>Some(owner),Attribution::PreserveSourceCredit=>preserved_owner(world,entity),Attribution::Unattributed=>None};
    let clip=match slot{0x85..=0x88=>EnemyReactionClip::from_separation_word(u32::from(slot-0x85)),
        0x93=>EnemyReactionClip::FallRear,0x94=>EnemyReactionClip::FallFront,
        0xf9=>EnemyReactionClip::ShotOne,0xfa=>EnemyReactionClip::ShotTwo,0xfb=>EnemyReactionClip::ShotDead,
        _=>return Err(format!("incoming NPC selection{slot:x} is outside checked reaction family"))};
    let result=world.resource_scope(|world,art:Mut<CharacterAssets>|{
        let mut query=world.query::<Owners>();let mut n=query.get_mut(world,entity).map_err(|_|"incoming NPC lacks canonical action owners")?;
        let bound=art.bound_action_clip(*n.character,slot).is_some();
        let action_owner=if let Some(playback)=n.scripted.as_deref_mut(){
            if n.playback.is_some(){return Err("incoming NPC has two playback owners".into())}
            npc_action_selection::NpcActionOwner::Scripted(playback)
        }else if let Some(playback)=n.playback.as_deref_mut(){match(n.vulkan.as_deref_mut(),n.jet.as_deref_mut()){
            (Some(counters),None)=>npc_action_selection::NpcActionOwner::Vulkan{playback,counters},
            (None,Some(counters))=>npc_action_selection::NpcActionOwner::Jet{playback,counters},
            _=>return Err("incoming NPC playback lacks exactly one native controller".into()),
        }}else{npc_action_selection::NpcActionOwner::Generic(npc_action_state::GenericNpcAction{
            reaction:n.reaction.as_deref_mut(),startup:n.startup,pending:&mut n.pending})};
        let accepted=npc_action_selection::select_reaction(action_owner,&art,*n.character,
            EnemyReaction::with_owner(clip,owner,tick,bound),&mut n.contacts)?;
        if accepted{n.fighter.attack=None;n.brain.weapon_phase=None;}
        Ok(accepted)
    });
    //No deferred structural gap: next neighbor/actor/controller reads the same
    //selection, including real null clocks. Publish partial work on error too.
    npc_action_state::PendingNpcReaction::publish(world,entity);
    result
}
