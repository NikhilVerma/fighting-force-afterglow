//! Source44E7F0 admission over existing typed action and pair owners.
use super::*;
use fighting_force_pc_core::pc_player_grapple::{self,GrappleCandidate};

#[allow(clippy::too_many_arguments)]
pub(super) fn can_grab(
    actions:&DedicatedNpcActions<'_,'_>,planning:&DedicatedNpcPlanning<'_,'_>,
    target:Entity,legacy_action:Option<i32>,actor_type:i16,health:i16,
    default_action:i32,angle_error:i16,locked:bool,held:bool,characters:&CharacterAssets,
)->Result<bool,String>{
    let dedicated=dedicated_npc_effective_action(actions,planning,target,characters)?;
    let(action,default_action)=if let Some(action)=dedicated{
        let(playback,_,_,scripted)=actions.get(target).map_err(|_|"owned grab lost playback")?;
        if let Some(scripted)=scripted{
            if playback.is_some()||scripted.source_identity().0!=actor_type{return Err("scripted grab has mismatched/multiple action owners".into())}
            let[default,_]=fighting_force_pc_core::pc_actor_spawn::default_action_slots(characters.executable(),actor_type)?;
            (action,default)
        }else{
            let playback=playback.ok_or("dedicated grab lost actual playback")?;
            if playback.source_identity().0!=actor_type{return Err("dedicated grab actor type differs from playback".into())}
            let(vulkan,jet,_)=planning.get(target).map_err(|_|"dedicated grab lost planning")?;
            let default=match(vulkan,jet){(Some(p),None)=>p.default_action,(None,Some(p))=>p.default_action,
                _=>return Err("dedicated grab has mismatched planning owner".into())};
            (action,default)
        }
    }else{
        let Some(action)=legacy_action else{return Ok(false)};(action,default_action)
    };
    Ok(pc_player_grapple::can_grapple(GrappleCandidate{angle_error,target_type:actor_type,
        target_locked:locked,target_health:health,target_held:held,effective_action:action,default_action}))
}
