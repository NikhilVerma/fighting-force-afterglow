//!Live selected-player hold increments over existing Fighter.attack clock.
//!No PairedAction/pose timer is allocated for the holder alongside that clock.
use super::*;
use fighting_force_pc_core::pc_mace_held_combo::{self as source, Op};

fn select_mace(
    slot: u16,
    motion: &MotionProfile,
    fighter: &mut Fighter,
    body: &mut Body,
    stride: &mut PlayerStride,
    heading: u16,
    math: &MotionMath,
    dt: f32,
    contacts: &mut ActorContactHistory,
    carry: &mut actor_carry_state::ActorCarryState,
    completion:&mut player_action_completion::PlayerActionCompletion,
    current: u16,
) -> Result<(), String> {
    super::player_action_selection::request(carry,i32::from(current),i32::from(slot),None,None,false);
    if !motion.has_player_slot(slot) {
        return Err(format!("Mace holder action{slot:x} is unbound"));
    }
    player_action_completion::selection_accepted(completion);
    contacts.clear();
    stride.completed_attack = None;
    stride.moving = false;
    stride.turn_frame = None;
    stride.stand_frame = None;
    if slot == 0x45 || slot == 0x4a {
        fighter.attack = None;
        body.velocity = Vec2::ZERO;
        if slot == 0x45 {
            stride.frame = 12;
            stride.stand_frame = Some(1);
            stride.last_root = motion.player_stand_steps[0];
        }
        return Ok(());
    }
    let name = match slot {
        0x13 => "SLAP1A",
        0x14 => "SLAP1B",
        0x15 => "SLAP1C",
        0x16 => "SLAP1D",
        0x17 => "SLAP1E",
        _ => return Err("not a Mace slap selection".into()),
    };
    let action = motion
        .bound_player_motion(name)
        .ok_or("Mace slap motion absent")?;
    if action.steps.is_empty() {
        return Err("Mace slap has no actual decoded frames".into());
    }
    fighter.attack = Some(Attack {
        kind: AttackKind::Grab,
        clip: AttackClip::SelectedHold(slot),
        suit_strike: None,
        duration: u16::try_from(action.steps.len())
            .map_err(|_| "Mace action exceeds player frame range")?,
        frame: 0,
        event_count: 0,
    });
    body.velocity = math.displacement(
        RootStep {
            lateral: stride.last_root.lateral,
            forward: action.entry.forward,
        },
        heading,
    ) / dt;
    stride.last_root = action.steps[0];
    Ok(())
}
fn mace_slot(clip: AttackClip, _motion: &MotionProfile) -> Option<u16> {
    match clip { AttackClip::SelectedHold(slot @ 0x13..=0x17)=>Some(slot),_=>None }
}
///True: this callback belongs to the live Mace combo and consumed its own work.
///False leaves the existing player path untouched. Unsupported alternate plans
///remain explicit capability errors; this increment does not expose a fighter UI.
#[allow(clippy::too_many_arguments)]
pub(super) fn mace_combo(
    owner:PlayerSlot,
    character: CharacterId,
    intent: &mut PlayerIntent,
    motion: &MotionProfile,
    fighter: &mut Fighter,
    body: &mut Body,
    stride: &mut PlayerStride,
    heading: u16,
    rear: bool,
    math: &MotionMath,
    dt: f32,
    contacts: &mut ActorContactHistory,
    carry: &mut actor_carry_state::ActorCarryState,
    completion:&mut player_action_completion::PlayerActionCompletion,
    grapple: &mut PlayerGrapple,
    tick: u64,
) -> Result<bool, String> {
    if character != CharacterId::Mace {
        return Ok(false);
    }
    if stride.reaction.is_some() {
        return Ok(false);
    }
    if motion.player_character()
        != fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Mace
    {
        return Err("Mace held action has another player's motion profile".into());
    }
    let active = fighter.attack.and_then(|a| mace_slot(a.clip, motion));
    let completed = stride.completed_attack.and_then(|c| mace_slot(c, motion));
    let linked = grapple.active_for(owner)
        .is_some_and(|p| p.attachment.holder_holds_victim());
    if let Some(slot) = completed {
        let repeats = grapple.active_for(owner).map_or(0, |p| p.completed_repeats);
        for op in source::completion(
            slot,
            linked,
            intent.queued_attack == Some(AttackKind::Punch) || intent.primary_buffer_expires_at > tick,
            repeats,
        )? {
            match op {
                Op::Select(next) => {
                    select_mace(
                        next, motion, fighter, body, stride, heading, math, dt, contacts, carry,completion,
                        slot,
                    )?;
                    if next == 0x4a {
                        grapple.hold_for(owner, tick);
                    }
                }
                Op::ResetInputs => clear_held_action_input(intent),
                Op::SetRepeats(n) => {
                    grapple.active_for_mut(owner)
                        .ok_or("Mace repeat lost linked victim")?
                        .completed_repeats = n;
                }
                Op::ClearVictimLink => {
                    let pair = grapple.active_for_mut(owner).ok_or("Mace unlink lost victim")?;
                    pair.attachment.clear_victim_link();
                }
                Op::ClearHolderLink => {
                    grapple.active_for_mut(owner)
                        .ok_or("Mace unlink lost holder")?
                        .attachment
                        .clear_holder_link();
                }
            }
        }
        return Ok(true);
    }
    if let Some(slot) = active {
        let attack = fighter
            .attack
            .ok_or("active Mace combo lost its sole attack clock")?;
        let profile = motion
            .bound_player_motion(attack.clip.name(motion))
            .ok_or("active Mace clip motion absent")?;
        let last = usize::from(attack.frame.saturating_sub(1)).min(profile.steps.len() - 1);
        let next = usize::from(attack.frame).min(profile.steps.len() - 1);
        body.velocity = math.displacement(profile.steps[last], heading) / dt;
        stride.last_root = profile.steps[next];
        stride.moving = false;
        let _ = slot;
        return Ok(true);
    }
    let holding = grapple.active_for(owner)
        .is_some_and(|p| p.attachment.holder_holds_victim() && p.phase == GrapplePhase::Holding);
    if holding && stride.reaction.is_none() {
        //Facing is supplied by the caller in the complete multi-kind adapter. Mace
        //punch is direction-independent, but rear/release/jump retain higher priority.
        if !rear && intent.queued_attack == Some(AttackKind::Punch) && !intent.queued_jump {
            let operations = fighting_force_pc_core::pc_player_hold_choice::holding(
                1,
                fighting_force_pc_core::pc_player_hold_choice::Input {
                    punch: true,
                    ..default()
                },
                true,
            )?;
            for op in operations {
                use fighting_force_pc_core::pc_player_hold_choice::{Operation as O, Participant};
                match op {
                    O::ResetInputs => clear_held_action_input(intent),
                    O::ResetRepeats => {
                        grapple.active_for_mut(owner)
                            .ok_or("Mace entry lost pair")?
                            .completed_repeats = 0
                    }
                    O::Select(Participant::Holder, slot) => select_mace(
                        slot, motion, fighter, body, stride, heading, math, dt, contacts, carry, completion,
                        0x4a,
                    )?,
                    _ => {
                        return Err("Mace punch entry emitted an unexpected source operation".into());
                    }
                }
            }
            return Ok(true);
        }
        if rear || intent.queued_attack.is_some() || intent.queued_jump {
            return Err(
                "selected Mace release/kick/jump needs the synchronous victim-selection adapter"
                    .into(),
            );
        }
        body.velocity = Vec2::ZERO;
        stride.moving = false;
        return Ok(true);
    }
    Ok(false)
}


