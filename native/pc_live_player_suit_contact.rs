//! Live Hawk attack-event contact with first-wave, unarmed PC suits.
//!
//! The bounded path composes 00438fb0, 00439a60, and 0043c380. It is called
//! after the player input slice but uses the pose built before that slice.

use crate::pc_actor_spawn::ACTOR_BYTES;
use crate::pc_attack_point::{point, point_game, AttackPointInput};
use crate::pc_collision_math::enemy_angle_and_distance;
use crate::pc_contact::{hits_candidate, ContactCandidate};
use crate::pc_damage::{apply_damage, DamageInput};
use crate::pc_level_data::pe_offset;
use crate::pc_impact_effects::{ImpactParticleKind, ImpactParticlePool};
use crate::pc_menu_actor_init::{selected_stat, STARTING_STAT_A};
use crate::pc_player_object_contact::ObjectContact;
use crate::pc_player_object_pose::AttackJoints;
use crate::pc_rng_stream::{DrawSource, ObservedDrawWords, RandomWordSource};
use crate::pc_stage_suit_playback::StageSuitPlayback;
use crate::pc_stage_held_item_action::drop_at_hands;
use crate::pc_spawn_item::ItemPool;

fn int(actor: &[u8; ACTOR_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(actor[at..at + 4].try_into().unwrap())
}
fn short(actor: &[u8; ACTOR_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(actor[at..at + 2].try_into().unwrap())
}
fn put_short(actor: &mut [u8; ACTOR_BYTES], at: usize, value: i16) {
    actor[at..at + 2].copy_from_slice(&value.to_le_bytes());
}
fn put_int(actor: &mut [u8; ACTOR_BYTES], at: usize, value: i32) {
    actor[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

pub(crate) fn base_damage(exe: &[u8], slot: i32) -> Result<i32, String> {
    for index in 0..1024u32 {
        let at = pe_offset(exe, 0x0046_c8b0 + index * 12)?;
        let row = exe.get(at..at + 12).ok_or("short PC animation flags row")?;
        let row_slot = u32::from_le_bytes(row[8..12].try_into().unwrap());
        if row_slot == u32::MAX { break; }
        if row_slot == slot as u32 {
            let flags = u32::from_le_bytes(row[4..8].try_into().unwrap());
            return Ok(((flags & 0xffff) >> 8) as i32);
        }
    }
    Err(format!("PC attack slot {slot:#x} absent from animation table"))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerSuitContactOutcome {
    /// `00439a60` found and processed an actor contact for this attack.
    pub contact_succeeded: bool,
    pub random_consumed: usize,
    pub draw_sources: Vec<DrawSource>,
    pub slain_suit: Option<usize>,
}

/// PC 00432330 releases a suit's right item at joint 3, then left at joint 2.
/// Both points use the transformed pre-input pose through PC 00438fb0.
pub(crate) fn release_suit_items(
    exe: &[u8], actors: &mut [[u8; ACTOR_BYTES]; 8],
    victim: usize, playback: &StageSuitPlayback,
    camera_angles: [i16; 2], camera_position: [i32; 3],
    items: &mut ItemPool, pre_impact_pose_actor: Option<&[u8; ACTOR_BYTES]>,
) -> Result<(), String> {
    let actor = &actors[victim];
    let pose_actor = pre_impact_pose_actor.unwrap_or(actor);
    if actor[0x7d] == 0xff && actor[0x7e] == 0xff { return Ok(()); }
    let hand = |joint| -> Result<[i32; 3], String> {
        let local = playback.attack_joint_in_view(
            exe, pose_actor, victim, joint, camera_angles, camera_position,
        )?;
        let input = AttackPointInput {
            joint, joint_position: local,
            camera_yaw: camera_angles[0], camera_pitch: camera_angles[1],
            stage_offset: camera_position,
        };
        if short(actor, 0x34) == 31 { point_game(exe, input) }
        else { point(exe, input) }
    };
    let right = if actor[0x7e] != 0xff { hand(3)? } else { [0; 3] };
    let left = if actor[0x7d] != 0xff { hand(2)? } else { [0; 3] };
    drop_at_hands(&mut actors[victim], items, right, left)?;
    Ok(())
}

/// Resolve actor contacts after the stage-object scan. A consuming object
/// callback prevents the actor scan for that same joint in PC 00439a60.
pub fn resolve(
    exe: &[u8],
    lev_int: &[u8],
    game_tick: i32,
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    playback: &mut StageSuitPlayback,
    slot: i32,
    events: i32,
    joints: AttackJoints,
    camera_angles: [i16; 2],
    camera_position: [i32; 3],
    contacts: &[ObjectContact],
    hit_mask: &mut u16,
    random_words: Option<&[u32]>,
    mut particles: Option<&mut ImpactParticlePool>,
    items: &mut ItemPool,
) -> Result<PlayerSuitContactOutcome, String> {
    let mut observed = random_words.map(ObservedDrawWords::new);
    resolve_with_source(
        exe, lev_int, game_tick, actors, playback, slot, events, joints,
        camera_angles, camera_position, contacts, hit_mask,
        observed.as_mut().map(|source| source as &mut dyn RandomWordSource),
        particles.as_deref_mut(), items,
    )
}

/// PC contact branch with an ordered source, including the shared native
/// generator once the frame runner owns every draw.
pub fn resolve_with_source(
    exe: &[u8],
    lev_int: &[u8],
    game_tick: i32,
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    playback: &mut StageSuitPlayback,
    slot: i32,
    events: i32,
    joints: AttackJoints,
    camera_angles: [i16; 2],
    camera_position: [i32; 3],
    contacts: &[ObjectContact],
    hit_mask: &mut u16,
    mut random_source: Option<&mut dyn RandomWordSource>,
    mut particles: Option<&mut ImpactParticlePool>,
    items: &mut ItemPool,
) -> Result<PlayerSuitContactOutcome, String> {
    let attacker_x = int(&actors[0], 0x28);
    let attacker_z = int(&actors[0], 0x30);
    let attack_stat = selected_stat(&actors[0], &STARTING_STAT_A)?;
    let base = base_damage(exe, slot)?;
    for (event_bit, joint, local) in [
        (2, 2, joints.joint2), (4, 3, joints.joint3),
        (8, 4, joints.joint4), (0x10, 5, joints.joint5),
    ] {
        if events & event_bit == 0 { continue; }
        if contacts.iter().any(|contact| contact.joint == joint && contact.response.is_some()) {
            continue;
        }
        let world_point = point_game(exe, AttackPointInput {
            joint,
            joint_position: local,
            camera_yaw: camera_angles[0],
            camera_pitch: camera_angles[1],
            stage_offset: camera_position,
        })?;
        for victim in 2..8 {
            let actor = &actors[victim];
            let kind = short(actor, 0x34);
            if kind == -1 { continue; }
            // Original 00439a60 excludes type 0x11 before radius/profile
            // lookup; the vehicle uses its object collision callback instead.
            if kind == 0x11 { continue; }
            if !matches!(kind, 5..=7 | 31) {
                return Err(format!("live PC actor contact type {kind} needs its radius/profile"));
            }
            let hit = hits_candidate(ContactCandidate {
                attacker_index: 0,
                target_index: victim as i32,
                extra_player_enabled: false,
                target_type: kind,
                target_health: short(actor, 0x42),
                target_slot: int(actor, 0x0c),
                target_y_fixed_16_16: int(actor, 0x2c),
                target_lock: short(actor, 0x50),
                prior_hit_mask: *hit_mask,
                target_animation_loaded: true,
                point_x_fixed_16_16: world_point[0],
                point_z_fixed_16_16: world_point[2],
                target_x_fixed_16_16: int(actor, 0x28),
                target_z_fixed_16_16: int(actor, 0x30),
                // `00418f00` fills 54 type radii with 120, overriding
                // only indices 16 and 17; type 31 retains 120.
                target_radius: 120,
            });
            if !hit { continue; }
            *hit_mask |= 1 << victim;
            let profile_at = (int(actor, 0xb4) as u32)
                .checked_sub(0x00c7_3d00)
                .ok_or("PC suit profile pointer before LEV11.INT")?
                as usize;
            let selector: usize = int(actor, 0xb8)
                .try_into().map_err(|_| "negative PC suit profile selector")?;
            let defense = *lev_int.get(profile_at + selector * 8 + 7)
                .ok_or("PC suit defense outside LEV11.INT")?;
            let contact_recovery = *lev_int.get(profile_at + selector * 8 + 1)
                .ok_or("PC suit contact recovery outside LEV11.INT")?;
            // 00439a60 sends these target actions through fixed damage 16
            // and model 0x362, skipping ordinary sound/particle effects.
            // Only 0x39/0x3b/0x3c request reaction 0x3b first. Original
            // 0042dd40 normalizes enemy actions before this branch; the
            // observed first/second-wave slots here already use these IDs.
            let target_action = int(actor, 0x0c);
            let forces_reaction_3b = matches!(target_action, 0x39 | 0x3b | 0x3c);
            let guarded_action = forces_reaction_3b
                || matches!(target_action, 0x95 | 0x97 | 0xe6 | 0xe7 | 0xe8)
                || (short(actor, 0x34) == 0x43
                    && matches!(target_action, 0xd0 | 0xd1 | 0xd2));
            // 00439dc0 writes this before 0043c380 applies damage. Retain
            // the deadline through the lethal reaction as well. The guarded
            // 0x362 impact path skips the write in 00439a60.
            let recovery_deadline = (!guarded_action)
                .then(|| i32::from(contact_recovery).wrapping_add(game_tick));
            // 00439a60 calls 00431370 once for a valid contact, including
            // its special 0x39 path. The global camera heading is 00c7888c.
            items.allocate_effect(
                if guarded_action { 0x362 } else { 0x361 },
                world_point[0], world_point[1], world_point[2], camera_angles[0],
            );
            let damage = apply_damage(DamageInput {
                attacker_index: 0,
                victim_index: victim as i32,
                base_damage: if guarded_action { 16 } else { base },
                difficulty: 1, // 0046f008 in the connected original PC run.
                game_mode: 0, // 00c5a6bc in the connected original PC run.
                game_flags: 0,
                attacker_attack_stat: Some(attack_stat),
                victim_defense_stat: Some(defense),
                victim_health: short(actor, 0x42),
                victim_hit_total: short(actor, 0x4a),
            });
            let bearing = enemy_angle_and_distance(exe,
                int(actor, 0x28) >> 16, int(actor, 0x30) >> 16,
                attacker_x >> 16, attacker_z >> 16)?.angle_u16;
            let relative = ((i32::from(short(actor, 0x38)) - 0x200) * 0x20)
                .wrapping_sub(i32::from(bearing)) as i16;
            // PC 00439a60 emits sound first, then four 0040ebe0 narrow
            // particles and twelve 0040eb30 wide particles. Each allocator
            // scans the shared pool and consumes three words only if free.
            let mut draw_sources = Vec::new();
            let effect_draws = if guarded_action { 0 } else if let Some(source) = random_source.as_deref_mut() {
                let pool = particles.as_deref_mut()
                    .ok_or("live PC player contact needs the impact particle pool")?;
                // Stage actor type 31 is 0x1f, which takes `00408be0`'s
                // ordinary fallback variant/pitch/volume path. The special
                // `0x31` branch in Ghidra refers to decimal 49.
                source.draw(DrawSource::ImpactSoundVariant)?;
                source.draw(DrawSource::ImpactSoundPitch)?;
                source.draw(DrawSource::ImpactSoundVolume)?;
                draw_sources.extend([
                    DrawSource::ImpactSoundVariant,
                    DrawSource::ImpactSoundPitch,
                    DrawSource::ImpactSoundVolume,
                ]);
                let mut used = 3;
                for (kind, count) in [(ImpactParticleKind::Narrow, 4),
                                      (ImpactParticleKind::Wide, 12)] {
                    for _ in 0..count {
                        let spawned = pool.spawn_actor_with_source(
                            kind, short(actor, 0x34),
                            [world_point[0], world_point[1], world_point[2]],
                            bearing as i16, source,
                        )?;
                        let consumed = if spawned.is_some() { 3 } else { 0 };
                        if consumed != 0 {
                            draw_sources.extend(match kind {
                                ImpactParticleKind::Narrow => [
                                    DrawSource::ActorNarrowParticleAngle,
                                    DrawSource::ActorNarrowParticleLifetime,
                                    DrawSource::ActorNarrowParticleMagnitude,
                                ],
                                ImpactParticleKind::Wide => [
                                    DrawSource::ActorWideParticleAngle,
                                    DrawSource::ActorWideParticleLifetime,
                                    DrawSource::ActorWideParticleMagnitude,
                                ],
                            });
                        }
                        used += consumed;
                    }
                }
                used
            } else { 0 };
            // 00439a60 first branches on the normalized target action.
            // A grounded 0xfc/0xfd actor enters 0x9b/0x9c and clears its
            // accumulated hit total. Otherwise >=49 can enter 0x93/0x9a.
            let grounded_reaction = match int(actor, 0x0c) {
                0xfc | 0x9b => Some(0x9b),
                0xfd | 0x9c => Some(0x9c),
                _ => None,
            };
            let low_health_reaction = actor[0x78] == 0xff
                && damage.health < 0x20
                && damage.hit_total > 1
                && playback.has_low_health_reaction_pair();
            let reaction = if let Some(reaction) = grounded_reaction {
                reaction
            } else if damage.hit_total >= 0x31 && actor[0x78] == 0xff {
                if relative < 0 { 0x93 } else { 0x9a }
            } else if low_health_reaction {
                if relative < 0 { 0xea } else { 0xeb }
            } else if relative < 0 { 0x85 } else { 0x98 };
            let actor = &mut actors[victim];
            if let Some(deadline) = recovery_deadline {
                put_int(actor, 0xb0, deadline);
            }
            put_short(actor, 0x42, damage.health);
            if guarded_action {
                if forces_reaction_3b && (int(actor, 0x0c) != 0x3b || int(actor, 0x04) == -1) {
                    playback.select_hit_reaction(actors, victim, 0x3b)?;
                }
                if damage.health > 0 {
                    put_short(&mut actors[victim], 0x4a, damage.hit_total);
                    actors[0][0x74] = victim as u8;
                    actors[0][0x76] = 0x3c;
                    return Ok(PlayerSuitContactOutcome {
                        contact_succeeded: true,
                        random_consumed: 0,
                        draw_sources,
                        slain_suit: None,
                    });
                }
            }
            if damage.health <= 0 {
                // 00439a60 invokes 00408d10 after the 51 impact draws.
                // Stage actor type 31 (0x1f) takes `00408d10`'s ordinary
                // fallback volume/variant/pitch sequence.
                let death_draws = if let Some(source) = random_source.as_deref_mut() {
                    source.draw(DrawSource::DeathSoundVolume)?;
                    source.draw(DrawSource::DeathSoundVariant)?;
                    source.draw(DrawSource::DeathSoundPitch)?;
                    3
                } else { 0 };
                if death_draws != 0 {
                    draw_sources.extend([
                        DrawSource::DeathSoundVolume,
                        DrawSource::DeathSoundVariant,
                        DrawSource::DeathSoundPitch,
                    ]);
                }
                release_suit_items(exe, actors, victim, playback,
                    camera_angles, camera_position, items, None)?;
                let actor = &mut actors[victim];
                // 00439a60 performs this once on the first lethal contact.
                // 00433780 advances +0x77 later in this frame's actor pass.
                put_short(actor, 0x50, 0);
                actor[0x7e] = 0xff;
                actor[0x7d] = 0xff;
                actor[0x78] = 0xff;
                actor[0x77] = actor[0x77].wrapping_add(1);
                put_short(actor, 0x4a, damage.hit_total);
                actor[0x81] = 0;
                let death_reaction = match int(actor, 0x0c) {
                    0xfc | 0x9b => 0x9b,
                    0xfd | 0x9c => 0x9c,
                    _ if relative < 0 => 0x93,
                    _ => 0x9a,
                };
                playback.select_hit_reaction(actors, victim, death_reaction)?;
                return Ok(PlayerSuitContactOutcome {
                    contact_succeeded: true,
                    random_consumed: effect_draws + death_draws,
                    draw_sources,
                    slain_suit: Some(victim),
                });
            }
            if grounded_reaction.is_none()
                && actors[victim][0x78] == 0xff
                && (low_health_reaction || damage.hit_total >= 0x31)
            {
                release_suit_items(exe, actors, victim, playback,
                    camera_angles, camera_position, items, None)?;
            }
            let actor = &mut actors[victim];
            put_short(actor, 0x4a, if grounded_reaction.is_some()
                || (damage.hit_total >= 0x31 && actor[0x78] == 0xff) {
                0
            } else { damage.hit_total });
            actor[0x81] = 0;
            playback.select_hit_reaction(actors, victim, reaction)?;
            return Ok(PlayerSuitContactOutcome {
                contact_succeeded: true,
                random_consumed: effect_draws,
                draw_sources,
                slain_suit: None,
            }); // 00439a60 returns after first eligible victim.
        }
    }
    Ok(PlayerSuitContactOutcome::default())
}
