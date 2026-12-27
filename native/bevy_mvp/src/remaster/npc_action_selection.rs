//! One incoming NPC selection boundary. A scripted rider keeps its actual
//! bank/clock through119 and its source-proven continuation; a generic proxy
//! reaction must never be installed beside that authoritative clock.
use super::*;
use super::{scripted_movement_owner::ScriptedActorPlayback,npc_action_state::GenericNpcAction};
use crate::{source_action_playback::SourceActionPlayback,jet_ground_movement::JetActionState,
    vulkan_runtime::VulkanRuntime};

pub(super) enum NpcActionOwner<'a>{
    Scripted(&'a mut ScriptedActorPlayback),
    Jet{playback:&'a mut SourceActionPlayback,counters:&'a mut JetActionState},
    Vulkan{playback:&'a mut SourceActionPlayback,counters:&'a mut VulkanRuntime},
    Generic(GenericNpcAction<'a>),
}
///Result is actual37A60 acceptance, never an owner-presence/fallback flag.
///The caller has already selected ONE canonical owner; a rejected119 request
///must not fall through into Generic or perform structural cleanup.
pub(super) fn select_reaction(owner:NpcActionOwner<'_>,art:&CharacterAssets,
    character:CharacterId,reaction:EnemyReaction,contacts:&mut ActorContactHistory,
)->Result<bool,String>{
    let slot=u16::try_from(reaction.clip.source_slot()).map_err(|_|"NPC reaction slot outside source table")?;
    match owner{
        NpcActionOwner::Scripted(playback)=>{
            if playback.character()?!=character{return Err("scripted reaction character/bank mismatch".into())}
            playback.select_source_action(art,contacts,slot)
        }
        NpcActionOwner::Jet{playback,counters}=>{
            if character!=CharacterId::Jet||playback.source_identity()!=(48,20){return Err("Jet reaction owner identity mismatch".into())}
            counters.select_action(art,playback,contacts,slot)
        }
        NpcActionOwner::Vulkan{playback,counters}=>{
            if character!=CharacterId::Vulkan||playback.source_identity()!=(50,21){return Err("Vulkan reaction owner identity mismatch".into())}
            counters.select_action(art,playback,contacts,slot)
        }
        NpcActionOwner::Generic(mut action)=>action.select(reaction,art,character,contacts),
    }
}


