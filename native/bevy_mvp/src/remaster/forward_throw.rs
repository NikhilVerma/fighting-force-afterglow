//! Released player-throw victims. Forward and overhead use their own authored
//! clips/callbacks, sharing root movement and NPC recovery ownership.

use super::*;
#[path = "throw_recovery.rs"]
mod recovery;
use fighting_force_pc_core::{
    pc_damage::DamageInput,
    pc_thrown_actor_callback::{ThrownActorEvent, resolve_thrown_damage},
};

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ReleasedThrowParams<'w, 's> {
    commands: Commands<'w, 's>,
    run: Res<'w, StageRun>,
    motion: Res<'w, MotionProfile>,
    motion_math: Res<'w, MotionMath>,
    collision: Res<'w, WorldCollision>,
    content: (Res<'w, CharacterAssets>, Res<'w, crate::damage::DamageRules>),
    camera: Res<'w, CameraHeading>,
    time: Res<'w, Time<Fixed>>,
    grapple: ResMut<'w, PlayerGrapple>,
    effects: ResMut<'w, WorldEffects>,
    combat: ResMut<'w, CombatDirector>,
    sounds: ResMut<'w, SoundCueQueue>,
    telemetry: ResMut<'w, Telemetry>,
    selected: ResMut<'w, crate::game::PlayerTargetSelections>,
    player: Query<'w, 's, (Entity, &'static ActorSlot, &'static Fighter), With<Player>>,
    enemies: Query<'w, 's,
        (
            Entity,
            &'static ActorSlot,
            &'static CharacterId,
            &'static mut Fighter,
            &'static mut Body,
            &'static mut EnemyBrain,
            &'static mut ComboState,
        ),
        (With<Enemy>, Without<Player>, Without<crate::source_action_playback::SourceActionPlayback>),
    >,
}
pub(crate) fn advance_forward_throw(params:ReleasedThrowParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    released_for(subject,params);
}

pub(crate) fn released_for(subject:Option<Entity>, params:ReleasedThrowParams<'_, '_>) {
    released_impl(subject,false,params);
}
pub(crate) fn released_for_pair(params:ReleasedThrowParams<'_,'_>){released_impl(None,true,params);}
fn released_impl(subject:Option<Entity>,paired:bool,params:ReleasedThrowParams<'_,'_>){
    let ReleasedThrowParams { mut commands, run, motion, motion_math, collision, content, camera, time, mut grapple, mut effects, mut combat, mut sounds, mut telemetry, mut selected, player, mut enemies } = params;
    let (characters, rules) = content;
    if !paired&&subject.is_none(){return}

    // Stable slot order matches original NPC callbacks. A new player grab
    // cannot overwrite another actor's released animation or recovery.
    let released = grapple.released.values().copied().collect::<Vec<_>>();
    for mut pair in released {
        let selected_subject=if paired{player.iter().find(|(_,slot,_)|usize::from(slot.0)==pair.holder.index()).map(|(e,_,_)|e)}else{subject};
        let Some(subject)=selected_subject else{error!("released victim has no admitted holder");continue};
        let Ok((player_entity,owner_slot,owner))=player.get(subject)else{continue};
        if pair.holder.index()!=usize::from(owner_slot.0){continue}
        let selected=selected.get_mut(pair.holder);
        let overhead = pair.kind == player_grapple::ThrowKind::Overhead;
        let mut callback_timer = pair.callback_timer;
        let mut recovery_at = pair.recovery_at;
        let victim_clip = pair.kind.victim_clip();
        let Some((entity, _, character, mut target, mut body, mut brain, mut combo)) = enemies
            .iter_mut()
            .find(|(_, slot, _, _, _, _, _)| **slot == pair.slot)
        else {
            grapple.released.remove(&pair.slot.0);
            continue;
        };
        let enemy_motion = motion.for_enemy(*character);
        let steps = if overhead {
            &enemy_motion.suit_overhead_thrown_steps
        } else {
            &enemy_motion.suit_thrown_steps
        };
        let Some(steps) = steps.as_ref() else {
            error!("actor slot {} lost its {victim_clip} binding", pair.slot.0);
            grapple.released.remove(&pair.slot.0);
            continue;
        };
        let tick = run.ticks + 1;
        let elapsed = tick.saturating_sub(pair.selected_tick) as usize;

        // 00433780 reads the preceding decoded event before 00438670 applies
        // its root and decodes the next frame. Each victim clip owns its events.
        if elapsed > 0
            && elapsed <= steps.len()
            && enemy_motion.suit_event_once(victim_clip, elapsed - 1) & 0x1000 != 0
        {
            if overhead {
                // 00410510: blast, damage/owner-hit, reaction audio, damage/owner-hit.
                effects
                    .prop_break_effect(0x25e, [body.source_position.x, 0, body.source_position.z]);
                let Ok(strength) = characters.action_strength(0xb4) else {
                    error!("THROWN1 has no damage metadata");
                    grapple.released.remove(&pair.slot.0);
                    continue;
                };
                for hit in 0..2 {
                    let outcome = fighting_force_pc_core::pc_damage::apply_damage(DamageInput {
                        attacker_index: i32::from(owner_slot.0),
                        victim_index: i32::from(pair.slot.0),
                        base_damage: strength,
                        difficulty: rules.difficulty().source_level(),
                        game_mode: 0,
                        game_flags: 0,
                        attacker_attack_stat: Some(owner.stats.attack),
                        victim_defense_stat: Some(target.stats.defense),
                        victim_health: target.health as i16,
                        victim_hit_total: target.hit_total,
                    });
                    target.health = i32::from(outcome.health);
                    target.hit_total = outcome.hit_total;
                    target.last_damage_from = Some(owner_slot.0);
                    selected.show(pair.slot);
                    telemetry.record_event(
                        tick,
                        "throw_impact",
                        &format!(
                            "slot={} action=THROWN1 call={} damage={} hp={}",
                            pair.slot.0,
                            hit + 1,
                            outcome.applied,
                            target.health
                        ),
                    );
                    if hit == 0 {
                        if let Some(sound) = pc_combat_audio::actor_reaction_sound(
                            brain.source_type,
                            combat.shared_random_word(),
                        ) {
                            sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                        }
                    }
                }
            } else {
                let joint_one = match characters.thrown_joint_one(
                    *character,
                    elapsed - 1,
                    body.position,
                    brain.heading_index,
                    camera.pose(),
                ) {
                    Ok(point) => point,
                    Err(error) => {
                        error!("THROWN9 joint 1 at tick {tick}: {error}");
                        continue;
                    }
                };
                // 00410ed0 calls 00408be0 before allocating its 24 fragments.
                // First-level suit types take its fallback variant/pitch/volume path.
                let impact_voice = (callback_timer == 0).then(|| {
                    pc_combat_audio::suit_impact(
                        combat.shared_random_word(),
                        combat.shared_random_word(),
                        combat.shared_random_word(),
                    )
                });
                let event = ThrownActorEvent {
                    actor_slot: usize::from(pair.slot.0),
                    actor_type: brain.source_type,
                    action: 0xBB,
                    callback_timer,
                    owner_slot: owner_slot.0 as i8,
                    position: [body.source_position.x, body.source_position.z],
                    joint_one,
                    heading: brain.heading_index,
                };
                let outcome = match effects.thrown_actor_event(event, &mut combat) {
                    Ok(outcome) => outcome,
                    Err(error) => {
                        error!("THROWN9 callback at tick {tick}: {error}");
                        continue;
                    }
                };
                if let Some(sound) = outcome.impact_sound {
                    sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                }
                if let Some(sound) = impact_voice {
                    sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                }
                if outcome.reaction_audio {
                    let word = combat.shared_random_word();
                    if let Some(sound) =
                        pc_combat_audio::actor_reaction_sound(brain.source_type, word)
                    {
                        sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                    }
                }
                if let Some(request) = outcome.damage {
                    let Ok(owner_health) = i16::try_from(owner.health) else {
                        error!("THROWN9 owner health outside PC signed short range");
                        continue;
                    };
                    let Ok(victim_health) = i16::try_from(target.health) else {
                        error!("THROWN9 victim health outside PC signed short range");
                        continue;
                    };
                    let input = DamageInput {
                        attacker_index: i32::from(owner_slot.0),
                        victim_index: i32::from(pair.slot.0),
                        base_damage: 0,
                        difficulty: rules.difficulty().source_level(),
                        game_mode: 0,
                        game_flags: 0,
                        attacker_attack_stat: Some(owner.stats.attack),
                        victim_defense_stat: Some(target.stats.defense),
                        victim_health,
                        victim_hit_total: target.hit_total,
                    };
                    match resolve_thrown_damage(
                        collision.executable(),
                        request,
                        owner_health,
                        input,
                    ) {
                        Ok(result) => {
                            target.health = i32::from(result.damage.health);
                            target.hit_total = result.damage.hit_total;
                            telemetry.record_event(
                                tick,
                                "throw_impact",
                                &format!(
                                    "slot={} timer={} damage={} hp={} particles={}",
                                    pair.slot.0,
                                    callback_timer,
                                    result.damage.applied,
                                    target.health,
                                    outcome.fragment_slots.len(),
                                ),
                            );
                        }
                        Err(error) => error!("THROWN9 damage at tick {tick}: {error}"),
                    }
                }
                telemetry.record_event(
                    tick,
                    "throw_effects",
                    &format!(
                        "slot={} particles={} rng={}",
                        pair.slot.0,
                        outcome.fragment_slots.len(),
                        outcome.random_words
                    ),
                );
            }
            callback_timer = callback_timer.wrapping_add(1);
            telemetry.record_event(
                tick,
                "throw_event",
                &format!(
                    "slot={} action={} frame={} timer={}",
                    pair.slot.0,
                    victim_clip,
                    elapsed - 1,
                    callback_timer - 1
                ),
            );
        }

        if elapsed <= steps.len() {
            let root = if elapsed == 0 {
                let entry = if overhead {
                    enemy_motion.suit_overhead_thrown_entry
                } else {
                    enemy_motion.suit_thrown_entry
                }
                .expect("validated thrown entry root");
                RootStep {
                    lateral: brain.last_root.lateral,
                    forward: entry.forward,
                }
            } else {
                steps[elapsed - 1]
            };
            body.velocity = motion_math.displacement(root, brain.heading_index) / time.delta_secs();
            brain.last_root = steps[elapsed.min(steps.len() - 1)];
        } else {
            body.velocity = Vec2::ZERO;
            match recovery::advance(tick, target.health, target.maximum_health,
                brain.dizzy_recovery[brain.melee_selector], combo.ready_at) {
                recovery::Recovery::SetDeadline(deadline) => {
                    combo.ready_at = deadline;
                    recovery_at = Some(deadline);
                    telemetry.record_event(tick, "throw_recovery", &format!(
                        "slot={} factor={} deadline={deadline}", pair.slot.0,
                        brain.dizzy_recovery[brain.melee_selector]));
                }
                recovery::Recovery::Grounded(deadline) => {
                    recovery_at = Some(deadline);
                    // Slot 0xbb completion handler 00434990 requests 0xfc FSTBY.
                    let mut reaction =
                        EnemyReaction::new(EnemyReactionClip::GroundRear, player_entity, run.ticks,
                            characters.bound_action_clip(*character,0xfc).is_some());
                    reaction.recovery_at = recovery_at;
                    commands.entity(entity).insert(reaction);
                    grapple.released.remove(&pair.slot.0);
                    telemetry.record_event(
                        tick,
                        "throw_complete",
                        &format!(
                            "slot={} action=FSTBY recovery_at={recovery_at:?}",
                            pair.slot.0,
                        ),
                    );
                    continue;
                }
                recovery::Recovery::Inactive => {}
            }
        }
        pair.callback_timer = callback_timer;
        pair.recovery_at = recovery_at;
        grapple.released.insert(pair.slot.0, pair);
    }

}
