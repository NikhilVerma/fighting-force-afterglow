//! Input requests which44E970 issues on the two sides of the event barrier.
//! These helpers commit existing semantic owners once. They neither advance
//! a frame nor dispatch contacts/callbacks; production phase placement is a
//! separate concern while the controller is being repartitioned.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RequestSide {
    BeforeFrameEvents,
    AfterFrameEvents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RunningRequest {
    pub clip: &'static str,
    pub input: AttackKind,
    pub action: i32,
    pub side: RequestSide,
}

///44FA08 selects primary SLIDE before44FF69;450B73 selects secondary
///JUMPS2 after the event block and only with retained RUN request history.
pub(super) fn running_request(input: Option<AttackKind>, secondary_allowed: bool) -> Option<RunningRequest> {
    match input {
        Some(AttackKind::Punch) => Some(RunningRequest {
            clip: "SLIDE1", input: AttackKind::Punch, action: 0x43, side: RequestSide::BeforeFrameEvents,
        }),
        Some(AttackKind::Kick) if secondary_allowed => Some(RunningRequest {
            clip: "JUMPS2", input: AttackKind::Kick, action: 0x42, side: RequestSide::AfterFrameEvents,
        }),
        _ => None,
    }
}

///All borrows end with this helper invocation. This is not retained actor,
///input, event or callback state; the supplied owners remain authoritative.
pub(super) struct RequestContext<'a> {
    pub owner: PlayerSlot,
    pub character: CharacterId,
    pub fighter: &'a mut Fighter,
    pub stride: &'a mut PlayerStride,
    pub equipment: &'a mut PlayerEquipment,
    pub intent: &'a mut PlayerIntent,
    pub contacts: &'a mut ActorContactHistory,
    pub carry: &'a mut actor_carry_state::ActorCarryState,
    pub completion:&'a mut player_action_completion::PlayerActionCompletion,
    pub selection: &'a mut player_action_selection::PlayerActionSelection,
    pub art: &'a CharacterAssets,
    pub motion: &'a MotionProfile,
    pub items: &'a WorldItems,
    pub telemetry: &'a mut crate::telemetry::Telemetry,
    pub tick: u64,
}
impl RequestContext<'_> {
    fn request_named(&mut self, clip: &'static str) -> Result<(), String> {
        let slot = self.art.held_victim_action_slot_for(self.character, clip)?;
        self.selection.request_with_completion(self.carry,self.completion, slot, self.equipment, self.items, self.motion);
        Ok(())
    }
    fn select_attack(&mut self, clip: &'static str, kind: AttackKind, duration: usize) {
        self.contacts.clear();
        self.fighter.attack = Some(Attack {
            event_count: 0, kind, suit_strike: None, clip: AttackClip::Named(clip),
            duration: duration as u16, frame: 0,
        });
        self.stride.attack_history.select_category(self.motion.player_attack_category(clip));
    }
}

///44FE.. held combo request. The accepted frame0 must eventually be read
///by the source event barrier; this helper deliberately does not dispatch it.
pub(super) fn chain_held(mut context: RequestContext<'_>) -> Result<bool, String> {
    let Some(action) = context.equipment.held_action else { return Ok(false); };
    let flags = context.motion.player_event(action.clip, action.frame);
    if context.tick >= context.intent.primary_buffer_expires_at && !context.intent.chain_on_hold() { return Ok(false); }
    let Some(next) = held_item_actions::melee_continuation(action.clip, flags,
        context.equipment.right.is_some()) else { return Ok(false); };
    context.request_named(next)?;
    context.intent.consume_strike();
    context.contacts.clear();
    context.equipment.held_action = Some(held_item_actions::HeldAnimation {
        clip: next, frame: 0, selected_tick: context.tick,
        shot_pending: false, event_count: 0,
    });
    info!("player held combo {} -> {next} tick {}", action.clip, context.tick);
    context.telemetry.record_event(context.tick, "held_combo", &format!("from={} to={next}", action.clip));
    Ok(true)
}

///44F9F6/44FE.. PUNCH and KICK combo requests. Returns the selected root
///entry to the existing movement owner; it does not consume a root itself.
pub(super) fn chain_unarmed(mut context: RequestContext<'_>) -> Result<Option<RootStep>, String> {
    let Some(attack) = context.fighter.attack else { return Ok(None); };
    let primary = context.intent.queued_attack == Some(AttackKind::Punch)
        || context.intent.primary_buffer_expires_at > context.tick || context.intent.chain_on_hold();
    let secondary = context.intent.queued_attack == Some(AttackKind::Kick);
    let next = match attack.clip.name(context.motion) {
        "PUNCH1" if primary => Some(("PUNCH2", AttackKind::Punch)),
        "PUNCH2" if primary => Some(("PUNCH3", AttackKind::Punch)),
        "KICK1" if secondary => Some(("KICK2", AttackKind::Kick)),
        _ => None,
    };
    let Some((clip, kind)) = next else { return Ok(None); };
    if context.motion.player_event(attack.clip.name(context.motion),
        usize::from(attack.frame.saturating_sub(1))) & 0x200 == 0 { return Ok(None); }
    let duration = context.motion.player_combo_steps(clip).len();
    let entry = context.motion.player_combo_entry(clip);
    context.request_named(clip)?;
    context.select_attack(clip, kind, duration);
    context.intent.consume_strike();
    context.intent.applied_attack = Some(kind);
    context.telemetry.record_event(context.tick, "player_combo", clip);
    Ok(Some(entry))
}

///Commit one previously selected RUN request at its caller-owned phase.
///The caller admits RUN/no-active-attack; phase classification stays visible
///in RunningRequest so primary and secondary can be relocated separately.
pub(super) fn begin_running(mut context: RequestContext<'_>, request: RunningRequest) -> RootStep {
    let action = &context.motion.running_attacks[request.clip];
    let duration = action.steps.len();
    let entry = action.entry;
    context.selection.request_with_completion(context.carry,context.completion, request.action, context.equipment, context.items, context.motion);
    context.select_attack(request.clip, AttackKind::Kick, duration);
    if request.side == RequestSide::AfterFrameEvents {
        clear_held_action_input(context.intent);
    } else {
        context.intent.queued_attack = None;
    }
    context.intent.applied_attack = Some(request.input);
    context.intent.camera_distance_active = false;
    context.telemetry.record_event(context.tick, "running_attack", request.clip);
    entry
}

///44FF1F standing/repeated rear-strike request. The caller still owns the
///source-facing/ground entry and movement-root consumption.
pub(super) fn select_backfist(mut context: RequestContext<'_>, ground: player_ground_action::GroundActionEntry,
    movement: Vec2, grapple: &PlayerGrapple) -> Result<Option<RootStep>, String> {
    if !matches!(context.intent.queued_attack,Some(AttackKind::Backfist|AttackKind::Grab)) {return Ok(None)}
    let action=player_held_victim_action_for_owner(context.owner,context.character,context.fighter,context.stride,
        context.equipment,grapple,context.art,context.items)
        .expect("rear strike action provenance");
    let normalized=if context.fighter.attack.is_none()&&context.intent.queued_attack==Some(AttackKind::Grab){
        fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(ground.raw_action())
    }else{fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(action)};
    let events=context.fighter.attack.map_or(0,|attack|context.motion.player_event(
        attack.clip.name(context.motion),usize::from(attack.frame.saturating_sub(1))));
    let eligible=movement==Vec2::ZERO||normalized==0x18;
    let Some(phase)=eligible.then(||crate::backfist::select(normalized as u16,events,true)).flatten()else{return Ok(None)};
    let clip=phase.clip();let profile=&context.motion.backfist_attacks[clip];
    let entry=profile.entry;let duration=profile.steps.len();
    context.request_named(clip)?;
    context.select_attack(clip,AttackKind::Backfist,duration);
    context.intent.queued_attack=None;context.intent.queued_jump=false;
    context.intent.primary_buffer_expires_at=0;context.intent.queued_attack_expires_at=0;
    context.intent.queued_jump_expires_at=0;context.intent.applied_attack=Some(AttackKind::Backfist);
    context.intent.camera_distance_active=false;
    context.telemetry.record_event(context.tick,"backfist_start",clip);
    Ok(Some(entry))
}

///Commit the standing primary/secondary request after the caller's actual
///ground collider/selected-victim low-target decision. Physical low kick and
///the input which selected it remain separate, as with running attacks.
pub(super) fn select_standing(mut context: RequestContext<'_>,low_target:bool,is_running:bool)
    ->Result<Option<RootStep>,String>{
    if context.fighter.attack.is_some(){return Ok(None)}
    match context.intent.queued_attack {
        Some(AttackKind::Punch)=>{
            let clip=if low_target{"KICK3"}else{"PUNCH1"};
            let duration=if low_target{context.motion.low_kick_steps.len()}else{context.motion.punch_steps.len()};
            let entry=if low_target{context.motion.low_kick_entry}else{context.motion.player_punch_entry(clip)};
            context.request_named(clip)?;
            context.select_attack(clip,if low_target{AttackKind::Kick}else{AttackKind::Punch},duration);
            if low_target{info!("Hawk selects KICK3 from its contextual ground-attack probe at tick {}",context.tick);}
            context.intent.consume_strike();
            context.intent.applied_attack=Some(AttackKind::Punch);
            context.intent.camera_distance_active=false;
            Ok(Some(entry))
        }
        Some(AttackKind::Kick) if !is_running=>{
            let clip=if low_target{"KICK3"}else{"KICK1"};
            let duration=if low_target{context.motion.low_kick_steps.len()}else{context.motion.kick_steps.len()};
            let entry=if low_target{context.motion.low_kick_entry}else{context.motion.kick_entry};
            context.selection.request_with_completion(context.carry,context.completion,if low_target{0x1c}else{0x1a},context.equipment,context.items,context.motion);
            context.select_attack(clip,AttackKind::Kick,duration);
            clear_held_action_input(context.intent);context.intent.applied_attack=Some(AttackKind::Kick);
            context.intent.camera_distance_active=false;
            Ok(Some(entry))
        }
        _=>Ok(None),
    }
}




