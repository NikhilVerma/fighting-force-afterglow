//! Values crossing the normal callback's source44FF69 event boundary.
//! A value is short-lived in one invocation and owns no action or clock.
use super::*;

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) struct RequestFrameCandidate {
    pub action: i32,
    pub flags: u16,
}

///Resolve first-frame DATA for an alias-permitted request. This is NOT
///37A60 admission or published source flags: the caller must first check the
///actual protected119/decoder admission and commit its semantic action owner.
///That distinction matters even when from==to. A later alias refusal retains
///the preceding candidate; this helper creates no live gameplay mutation.
pub(super) fn request_frame_candidate(selection:&player_action_selection::PlayerActionSelection,
    character:CharacterId,art:&CharacterAssets)->Result<Option<RequestFrameCandidate>,String>{
    let Some(action)=selection.resolved_request().map(|request|request.to)else{return Ok(None)};
    let slot=u16::try_from(action).map_err(|_|format!("requested player action{action} is outside the animation bank"))?;
    let clip=art.action_clip(character,slot)?;
    let frame=clip.frames.first().ok_or_else(||format!("requested player action{action:x} has no decoded first frame"))?;
    Ok(Some(RequestFrameCandidate{action,flags:frame.events}))
}

///44E970 retained4000 tail, shared by normal and rail callbacks. The event
///owns exactly one source RNG draw, independent of the selected action name.
pub(super) fn emit_step_event(events:u16,kind:i16,combat:&mut CombatDirector,sounds:&mut SoundCueQueue) {
    if events&0x4000==0{return;}
    let word=combat.step_sound_word();
    let sound=fighting_force_pc_core::pc_combat_audio::player_step_sound(kind,word).expect("playable player step");
    sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
}


