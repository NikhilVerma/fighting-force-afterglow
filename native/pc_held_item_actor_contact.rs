//! Bounded actor selector and hit plan for PC `0043a8f0`.
//!
//! The caller runs the stage-object scan first. When that returns zero, this
//! path tests actor slots 2..7 and plans the side effects through the call to
//! `0043c380`. The plan is deliberately separate from the damage/reaction
//! continuation, which has a different state and effect boundary.

use crate::pc_actor_spawn::ACTOR_BYTES;
use crate::pc_collision_math::approximate_distance;
use crate::pc_collision_math::enemy_angle_and_distance;
use crate::pc_damage::{apply_damage, DamageInput, DamageResult};
use crate::pc_audio::SoundRequest;
use crate::pc_combat_audio::{suit_death, suit_impact};
use crate::pc_impact_effects::{ImpactParticleKind, ImpactParticlePool};
use crate::pc_rng_stream::{DrawSource, RandomWordSource};
use crate::pc_spawn_item::ItemPool;
use crate::pc_stage_suit_playback::StageSuitPlayback;
use crate::pc_level_data::pe_offset;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldActorHitPlan {
    pub target: usize,
    pub base_damage: i32,
    pub item_uses_after: i16,
    pub item_model_after: i32,
    pub releases_item: bool,
    pub break_particle_model: Option<i32>,
    pub break_particle_count: usize,
    pub narrow_particle_count: usize,
    pub wide_particle_count: usize,
    pub effect_model: i32,
    pub hit_sound: u32,
    pub break_sound: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldActorContinuation {
    pub damage: DamageResult,
    pub reaction_slot: u16,
    pub reaction_uses_random_word: bool,
    pub hit_mask_after: u16,
    pub enemy_count_delta: i32,
    pub score_owner: Option<usize>,
    pub drops_victim_items: bool,
    pub hit_total_after_reaction: i16,
    pub attacker_last_victim: Option<u8>,
    pub attacker_last_victim_timer: Option<u8>,
}

pub struct FirstWaveHeldHitRuntime<'a> {
    pub actors: &'a mut [[u8; ACTOR_BYTES]; 8],
    pub playback: &'a mut StageSuitPlayback,
    pub items: &'a mut ItemPool,
    pub particles: &'a mut ImpactParticlePool,
    pub random: &'a mut dyn RandomWordSource,
    pub remaining_enemies: &'a mut i32,
    pub player_scores: &'a mut [i32; 2],
}

#[derive(Clone, Copy)]
pub struct FirstWaveHeldHitInput<'a> {
    pub exe: &'a [u8],
    pub attacker: usize,
    pub point: [i32; 3],
    pub radii: &'a [i16],
    pub item_heading: i16,
    /// Current 00438fb0 bone-3 and bone-2 world points for 00432330.
    pub release_hands: Option<([i32; 3], [i32; 3])>,
    pub difficulty: i32,
    pub game_mode: i32,
    pub game_flags: u8,
    pub attacker_attack_stat: u8,
    pub victim_defense_stats: &'a [u8; 8],
    pub victim_score_values: &'a [i32; 8],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedHeldActorHit {
    pub target: usize,
    pub response: i32,
    pub reaction_slot: u16,
    pub slain_suit: Option<usize>,
    pub score_refresh: Option<usize>,
    pub audio: Vec<SoundRequest>,
    pub draw_sources: Vec<DrawSource>,
    pub effect_models: Vec<i32>,
}

fn short(row: &[u8; ACTOR_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}
fn int(row: &[u8; ACTOR_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}

pub fn base_damage(exe: &[u8], model: i32) -> Result<i32, String> {
    if matches!(model, 0x23c | 0x23e | 0x25c) { return Ok(0x40); }
    if matches!(model, 0x2b7 | 0x2c4 | 0x2c5 | 0x2c6 | 0x198) {
        return Ok(0x20);
    }
    if !(0x1dc..=0x233).contains(&model) {
        return Err(format!("PC 0043a8f0 has no damage call for held model {model:#x}"));
    }
    let address = 0x0046_e8f0u32 + (model as u32) * 4;
    let at = pe_offset(exe, address)?;
    let row = exe.get(at..at + 4).ok_or("short PC held-item damage table")?;
    Ok((i32::from_le_bytes(row.try_into().unwrap()) >> 16).max(0))
}

///43A9C9..43AA2A admission, independent of range and victimHP policy.
///Canonical worldY is separate from a local animation root.
pub fn target_action_admitted(kind:i16,action:i32,spawn_grace:u16,world_y:i32)->bool{
    kind!= -1&&!matches!(kind,17|51)&&spawn_grace==0&&world_y>=0
        &&!matches!(action,0xcd|0xcb|0x93|0x94)
}



/// Returns the first eligible actor exactly as the original loop does.
/// `radii` is the runtime `00c77740` character-radius table, not a guessed
/// radius based on model geometry. Stage-object contact has already returned
/// zero, so its callback cannot have consumed the attack.
pub fn plan_actor_hit(
    exe: &[u8], actors: &[[u8; ACTOR_BYTES]; 8], attacker: usize,
    point: [i32; 3], hit_mask: u16, radii: &[i16],
    held_model: i32, held_uses: i16,
) -> Result<Option<HeldActorHitPlan>, String> {
    actors.get(attacker).ok_or("PC held-hit attacker outside actor pool")?;
    for target in 2..8 {
        if target == attacker || hit_mask & (1 << target) != 0 { continue; }
        let actor = &actors[target];
        let kind = short(actor, 0x34);
        let action = int(actor, 0x0c);
        if !target_action_admitted(kind,action,short(actor,0x50) as u16,int(actor,0x2c)){continue}
        let radius = *radii.get(kind as usize)
            .ok_or_else(|| format!("missing PC runtime radius for actor type {kind}"))?;
        let distance = approximate_distance(
            point[0] >> 16, point[2] >> 16,
            int(actor, 0x28) >> 16, int(actor, 0x30) >> 16,
        );
        if distance >= i32::from(radius) { continue; }
        let uses_after = held_uses.wrapping_sub(1);
        let (item_model_after, break_particle_model) = breakable_held_model(held_model)
            .map_or((held_model, None), |(after, fragment)| (after, Some(fragment)));
        return Ok(Some(HeldActorHitPlan {
            target, base_damage: base_damage(exe, held_model)?,
            item_uses_after: if uses_after < 1 { -1 } else { uses_after },
            item_model_after, releases_item: uses_after < 1,
            break_particle_model, break_particle_count: usize::from(break_particle_model.is_some()) * 12,
            narrow_particle_count: 8, wide_particle_count: 32,
            effect_model: 0x361, hit_sound: 0x17,
            break_sound: break_particle_model.map(|_| 0x72),
        }));
    }
    Ok(None)
}

/// Both `0042b4d0` (enemy attacker) and `0043a8f0` (player attacker)
/// change the held bottle model before the landed hit's damage call.
pub fn breakable_held_model(model: i32) -> Option<(i32, i32)> {
    match model {
        0x1de => Some((0x1df, 0x257)),
        0x1e0 => Some((0x1e1, 0x258)),
        0x1e2 => Some((0x1e3, 0x259)),
        _ => None,
    }
}

/// `0043c380` through the `00437a60` reaction choice in `0043a8f0`.
///
/// `reaction_word` is the next `00453610` result only when the nonlethal
/// target is hit from its front and has accumulated fewer than 49 hit points.
/// A caller should obtain it at this exact branch, after sound/particle draws.
/// Inventory release, score refresh and animation selection are emitted as
/// decisions here and must be applied by their own checked subsystems.
pub fn plan_continuation(
    exe: &[u8], actors: &[[u8; ACTOR_BYTES]; 8],
    attacker: usize, target: usize, base_damage: i32,
    hit_mask_before: u16, difficulty: i32, game_mode: i32, game_flags: u8,
    attacker_attack_stat: Option<u8>, victim_defense_stat: Option<u8>,
    reaction_word: Option<u32>,
) -> Result<HeldActorContinuation, String> {
    let source = actors.get(attacker).ok_or("PC held-hit attacker outside actor pool")?;
    let victim = actors.get(target).ok_or("PC held-hit victim outside actor pool")?;
    let damage = apply_damage(DamageInput {
        attacker_index: attacker as i32,
        victim_index: target as i32,
        base_damage, difficulty, game_mode, game_flags,
        attacker_attack_stat, victim_defense_stat,
        victim_health: short(victim, 0x42),
        victim_hit_total: short(victim, 0x4a),
    });
    let alive = damage.health > 0;
    let front = if alive {
        let bearing = enemy_angle_and_distance(exe,
            int(victim, 0x28) >> 16, int(victim, 0x30) >> 16,
            int(source, 0x28) >> 16, int(source, 0x30) >> 16)?.angle_u16;
        let relative = ((i32::from(short(victim, 0x38)) - 0x200) * 0x20)
            .wrapping_sub(i32::from(bearing)) as i16;
        relative >= 0
    } else { false };
    let threshold_reaction = alive && damage.hit_total >= 0x31;
    let uses_random = alive && !threshold_reaction && front;
    let reaction_slot = if !alive { 0x93 }
        else if threshold_reaction { if front { 0x9a } else { 0x93 } }
        else if !front { 0x85 }
        else { 0x98 + (reaction_word.ok_or("PC held-hit reaction RNG word missing")? & 1) as u16 };
    Ok(HeldActorContinuation {
        damage, reaction_slot,
        reaction_uses_random_word: uses_random,
        hit_mask_after: if alive { hit_mask_before | (1 << target) } else { hit_mask_before },
        enemy_count_delta: if !alive && target > 1 && victim[0x77] == 0 { -1 } else { 0 },
        score_owner: if !alive && target > 1 && victim[0x77] == 0 {
            (attacker < 2).then_some(attacker)
        } else { None },
        drops_victim_items: !alive || threshold_reaction,
        hit_total_after_reaction: if threshold_reaction { 0 } else { damage.hit_total },
        attacker_last_victim: (target > 1).then_some(target as u8),
        attacker_last_victim_timer: (target > 1).then_some(0x3c),
    })
}

/// Apply the live Stage-11 type-5/6/7 and model-`0x1dd` branch. The order is
/// `00431370`, `00408be0`, `00432250`, `00442600`, item use decrement,
/// 8+32 particles, `0043c380`, then reaction/death bookkeeping.
///
/// The caller has already checked that the stage-object callback returned
/// zero for this joint. Other held models and actors with held inventory are
/// explicit boundaries until their separate PC callbacks are joined.
pub fn apply_first_wave_hit(
    input: FirstWaveHeldHitInput<'_>, runtime: &mut FirstWaveHeldHitRuntime<'_>,
) -> Result<Option<AppliedHeldActorHit>, String> {
    let actors = &mut runtime.actors;
    let source = actors.get(input.attacker).ok_or("PC held-hit attacker outside actor pool")?;
    let held_slot = source[0x7e] as i8;
    let slot = usize::try_from(held_slot).map_err(|_| "PC held-hit has no right item")?;
    let item = runtime.items.records.get(slot).ok_or("PC held-hit item slot outside pool")?;
    let model = i32::from_le_bytes(item[0..4].try_into().unwrap());
    let uses = i16::from_le_bytes(item[0x16..0x18].try_into().unwrap());
    let mask = short(source, 0x52) as u16;
    let Some(plan) = plan_actor_hit(input.exe, actors, input.attacker,
        input.point, mask, input.radii, model, uses)? else { return Ok(None); };
    if model != 0x1dd || !matches!(short(&actors[plan.target], 0x34), 5..=7) {
        return Err(format!("PC held-hit apply needs model 0x1dd and suit type 5/6/7; got model {model:#x}, item slot {slot}, target {}, type {}",
                           plan.target, short(&actors[plan.target], 0x34)));
    }
    // `00432250` leaves ordinary held weapons in place. It releases the
    // right item only for model > 0x209 or == 0x200, and the left item only
    // for model > 0x209. The final-group suit holds model 500 here.
    for (hand, right) in [(0x7e, true), (0x7d, false)] {
        let held = actors[plan.target][hand];
        if held == 0xff { continue; }
        let record = runtime.items.records.get(held as usize)
            .ok_or("PC held-hit victim item slot outside pool")?;
        let model = i32::from_le_bytes(record[0..4].try_into().unwrap());
        if model > 0x209 || (right && model == 0x200) {
            return Err("PC held-hit victim equipment release needs posed 00432250".into());
        }
    }
    let target = plan.target;
    let kind = short(&actors[target], 0x34);
    let heading = short(&actors[target], 0x38) ^ 0x400;
    let mut audio = Vec::new();
    let mut draw_sources = Vec::new();
    let mut effect_models = Vec::new();
    runtime.items.allocate_effect(0x361, input.point[0], input.point[1],
                                  input.point[2], input.item_heading);
    effect_models.push(0x361);
    let variant = runtime.random.draw(DrawSource::ImpactSoundVariant)?;
    let pitch = runtime.random.draw(DrawSource::ImpactSoundPitch)?;
    let volume = runtime.random.draw(DrawSource::ImpactSoundVolume)?;
    draw_sources.extend([DrawSource::ImpactSoundVariant,
                         DrawSource::ImpactSoundPitch, DrawSource::ImpactSoundVolume]);
    let impact = suit_impact(variant, pitch, volume);
    audio.push(SoundRequest { id: impact.id, volume: impact.volume, pitch: impact.pitch });
    audio.push(SoundRequest { id: 0x17, volume: 0xff, pitch: 0x1800 });
    if plan.releases_item {
        let (right, left) = input.release_hands
            .ok_or("PC held-hit exhausted item needs 00438fb0 hand points")?;
        runtime.items.records[slot][0x16..0x18].copy_from_slice(&0i16.to_le_bytes());
        crate::pc_stage_held_item_action::drop_at_hands(
            &mut actors[input.attacker], runtime.items, right, left,
        )?;
    }
    runtime.items.records[slot][0x16..0x18]
        .copy_from_slice(&plan.item_uses_after.to_le_bytes());
    actors[target][0x81] = input.attacker as u8;
    for (particle_kind, count) in [(ImpactParticleKind::Narrow, 8),
                                    (ImpactParticleKind::Wide, 32)] {
        for _ in 0..count {
            let allocated = runtime.particles.spawn_actor_with_source(
                particle_kind, kind, input.point, heading, runtime.random)?;
            if allocated.is_some() {
                draw_sources.extend(match particle_kind {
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
        }
    }
    // Plan once with a dummy word to discover whether this path asks for
    // `00453610`; the actual word is consumed only at that branch.
    let preview = plan_continuation(input.exe, actors, input.attacker, target,
        plan.base_damage, mask, input.difficulty, input.game_mode,
        input.game_flags, Some(input.attacker_attack_stat),
        Some(input.victim_defense_stats[target]), Some(0))?;
    let reaction_word = if preview.reaction_uses_random_word {
        draw_sources.push(DrawSource::HeldActorReactionChoice);
        Some(runtime.random.draw(DrawSource::HeldActorReactionChoice)?)
    } else { None };
    let continuation = plan_continuation(input.exe, actors, input.attacker, target,
        plan.base_damage, mask, input.difficulty, input.game_mode,
        input.game_flags, Some(input.attacker_attack_stat),
        Some(input.victim_defense_stats[target]), reaction_word)?;
    let damage = continuation.damage;
    actors[target][0x42..0x44].copy_from_slice(&damage.health.to_le_bytes());
    actors[target][0x4a..0x4c].copy_from_slice(&continuation.hit_total_after_reaction.to_le_bytes());
    if let Some(last) = damage.attacker_last_victim { actors[input.attacker][0x74] = last; }
    actors[target][0x81] = damage.last_attacker;
    let slain = if damage.health == 0 {
        let volume = runtime.random.draw(DrawSource::DeathSoundVolume)?;
        let variant = runtime.random.draw(DrawSource::DeathSoundVariant)?;
        let pitch = runtime.random.draw(DrawSource::DeathSoundPitch)?;
        draw_sources.extend([DrawSource::DeathSoundVolume,
                             DrawSource::DeathSoundVariant, DrawSource::DeathSoundPitch]);
        let death = suit_death(volume, variant, pitch);
        audio.push(SoundRequest { id: death.id, volume: death.volume, pitch: death.pitch });
        if actors[target][0x77] == 0 {
            actors[target][0x7d] = 0xff;
            actors[target][0x7e] = 0xff;
            *runtime.remaining_enemies = runtime.remaining_enemies.wrapping_sub(1);
            if let Some(owner) = continuation.score_owner {
                runtime.player_scores[owner] = runtime.player_scores[owner]
                    .wrapping_add(input.victim_score_values[target]);
            }
            let linked = actors[target][0x78] as i8;
            actors[target][0x78] = 0xff;
            actors[target][0x77] = actors[target][0x77].wrapping_add(1);
            if linked >= 0 {
                let linked = linked as usize;
                if linked >= actors.len() { return Err("PC held-hit linked actor outside pool".into()); }
                actors[linked][0x7a] = 0xff;
            }
        }
        Some(target)
    } else {
        actors[input.attacker][0x52..0x54]
            .copy_from_slice(&continuation.hit_mask_after.to_le_bytes());
        None
    };
    runtime.playback.select_hit_reaction(actors, target, continuation.reaction_slot)?;
    if let Some(last) = continuation.attacker_last_victim { actors[input.attacker][0x74] = last; }
    if let Some(timer) = continuation.attacker_last_victim_timer { actors[input.attacker][0x76] = timer; }
    Ok(Some(AppliedHeldActorHit {
        target, response: 3, reaction_slot: continuation.reaction_slot,
        slain_suit: slain, score_refresh: if slain.is_some() {
            continuation.score_owner
        } else { None },
        audio, draw_sources, effect_models,
    }))
}
