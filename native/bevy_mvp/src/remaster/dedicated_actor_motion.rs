//! Dedicated actors' per-actor portion of0043b000→00438670, after its controller.
//! This deliberately does not replace the ordered all-actor dispatcher,
//! separation or004378b0 trigger callbacks. SeeDEDICATED_ACTOR_MOTION_EVIDENCE.
use crate::{
    character_visual::CharacterAssets,
    content::CharacterId,
    game::{ActorSlot, Body},
    source_action_playback::SourceActionPlayback,
    world_collision::{ActiveCollision, FixedPoint, WorldCollision},
};
use fighting_force_pc_core::{
    pc_movement::propose_root_motion, pc_player_animation_choice::base_movement_slot,
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct MotionInputs {
    pub heading: i16,
    pub spawn_grace_remaining: u16,
    /// Actor+78; Jet may be held, while type50 is ungrabbable (0044e7f0).
    pub held_by: Option<ActorSlot>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MotionStep {
    pub decoded_frame: Option<usize>,
    pub carried_root: [i32; 3],
    pub map_pass: bool,
    /// Caller must run00438950-equivalent immediately, before advancing
    /// another actor. A later all-actor batch changes the source ordering.
    pub needs_separation: bool,
}

/// Advance exactly once in the later actor pass, after the controller's
/// charge addition. It does not advance a world clock. Controllers consume
/// the old events/pose; this replaces them for the *following* callback tick.
///
/// `active` must be the current source-ordered stage map. Object callbacks
/// run synchronously and can reselect playback before collision continues.
/// The caller must exclude this actor from generic root/map motion to avoid
/// applying either displacement or stationary collision twice.
pub(crate) fn advance_vulkan(
    art: &CharacterAssets,
    collision: &WorldCollision,
    active: &ActiveCollision,
    body: &mut Body,
    playback: &mut SourceActionPlayback,
    input: MotionInputs,
    on_contact: impl FnMut(usize, &mut SourceActionPlayback) -> Result<(), String>,
) -> Result<MotionStep, String> {
    advance_actor(art, collision, active, body, playback, input,
        CharacterId::Vulkan, (50, 21), "67", on_contact)
}

/// Jet's actual type48 / stage20 bank. Flight-controller displacement must
/// already be in Body, before this shared later decode/root/map pass.
pub(crate) fn advance_jet(
    art: &CharacterAssets,
    collision: &WorldCollision,
    active: &ActiveCollision,
    body: &mut Body,
    playback: &mut SourceActionPlayback,
    input: MotionInputs,
    on_contact: impl FnMut(usize, &mut SourceActionPlayback) -> Result<(), String>,
) -> Result<MotionStep, String> {
    advance_actor(art, collision, active, body, playback, input,
        CharacterId::Jet, (48, 20), "66", on_contact)
}

fn advance_actor(
    art: &CharacterAssets,
    collision: &WorldCollision,
    active: &ActiveCollision,
    body: &mut Body,
    playback: &mut SourceActionPlayback,
    input: MotionInputs,
    character: CharacterId,
    identity: (i16, i32),
    stage: &str,
    mut on_contact: impl FnMut(usize, &mut SourceActionPlayback) -> Result<(), String>,
) -> Result<MotionStep, String> {
    if collision.stage_id().as_str() != stage || playback.source_identity() != identity {
        return Err(format!("{character:?} later motion requires its source actor/stage and Stage{stage} collision world"));
    }
    advance_with_map(art, collision.executable(), body, playback, input,
        |current, proposed, playback| {
            collision.resolve_fixed_observed(current, proposed, active, |record| {
                on_contact(record, playback)
            })
        })
}

fn advance_with_map(
    art:&CharacterAssets, executable:&[u8], body:&mut Body,
    playback:&mut SourceActionPlayback,input:MotionInputs,
    mut map:impl FnMut(FixedPoint,FixedPoint,&mut SourceActionPlayback)->Result<FixedPoint,String>,
)->Result<MotionStep,String>{
    let current=body.source_position;
    let (step,proposal)=prepare_motion(art,executable,current,playback,input)?;
    if let Some(proposal)=proposal{
        let resolved=if step.map_pass{map(current,proposal,playback)?}else{proposal};
        body.source_position=resolved;body.position=resolved.world();
    }
    Ok(step)
}

///Decode/root writes precede the synchronous map call; world position remains
///canonical until its caller commits the returned proposal. This split lets
///the live ECS host release component borrows before nested object callbacks.
pub(crate) fn prepare_motion(
    art:&CharacterAssets,executable:&[u8],current:FixedPoint,
    playback:&mut SourceActionPlayback,input:MotionInputs,
)->Result<(MotionStep,Option<FixedPoint>),String>{
    let character = match playback.source_identity() {
        (50, 21) => CharacterId::Vulkan,
        (48, 20) => CharacterId::Jet,
        _ => return Err("dedicated motion requires Vulkan50/stage21 or Jet48/stage20".into()),
    };
    prepare_for_identity(art,executable,current,playback,input,character)
}

///Shared38670 decoder/root boundary. Scripted51/riders use their verified
///bank identity without becoming Jet/Vulkan or copying this motion pipeline.
pub(crate) fn prepare_for_identity(
    art:&CharacterAssets,executable:&[u8],current:FixedPoint,
    playback:&mut SourceActionPlayback,input:MotionInputs,character:CharacterId,
)->Result<(MotionStep,Option<FixedPoint>),String>{
    let kind=playback.source_identity().0;
    if (!fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(kind)&&!matches!(kind,48|50|51))||CharacterId::from_pc_actor_type(kind as u16)!=Some(character){
        return Err("later motion has no verified actor/bank identity".into())
    }
    let carried_root = playback.roots();
    let mut step = MotionStep {
        decoded_frame: None,
        carried_root,
        map_pass: false,
        needs_separation: false,
    };
    let action = u16::try_from(playback.action()).map_err(|_| "invalid dedicated motion action")?;
    if art.bound_action_clip(character, action).is_none() {
        //0043b000 marks a null clip exhausted before deciding whether to
        // call00438670. Keep its old visible pose and carried roots intact.
        playback.advance(art, character)?;
        return Ok((step,None));
    }
    if playback.finished() {
        return Ok((step,None));
    }
    if action == 0x41 {
        return Err("dedicated motion action requires an unjoined source special branch".into());
    }
    playback.decode_for_late_motion(art, character)?;
    step.decoded_frame = playback.pose().map(|pose| pose.frame);

    let canonical = base_movement_slot(playback.action());
    if input.held_by.is_some() && !matches!(canonical, 0x8b | 0xac | 0x4d) {
        // Source still decodes the next frame before this held-actor return.
        return Ok((step,None));
    }
    let flags = art.action_metadata(
        u16::try_from(canonical).map_err(|_| "invalid canonical motion action")?,
    )?;
    let proposed = if flags & 1 != 0 {
        // The source accumulates local-Z and still collides at stationary
        // world X/Z, even while spawn grace would bypass ordinary motion.
        playback.accumulate_local_forward_root(carried_root[2]);
        step.map_pass = true;
        step.needs_separation = true;
        current
    } else {
        let proposal = propose_root_motion(
            executable,
            flags,
            input.heading,
            carried_root[1],
            carried_root[2],
            current.x,
            current.z,
        )?
        .ok_or("normal dedicated motion returned no root proposal")?;
        let proposed = FixedPoint {
            x: proposal.x_fixed_16_16,
            z: proposal.z_fixed_16_16,
        };
        playback.apply_normal_motion_stage_height();
        step.map_pass = input.spawn_grace_remaining == 0 && kind != 51 && playback.action() != 0x82;
        step.needs_separation = input.held_by.is_none();
        proposed
    };
    Ok((step,Some(proposed)))
}




