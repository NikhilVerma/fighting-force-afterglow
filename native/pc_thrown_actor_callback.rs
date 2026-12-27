//! PC `00410ed0`: thrown actor animation callback for slots `0xba..=0xbc`.
//!
//! The source's 36-byte particle rows remain at this boundary. Gameplay gets
//! typed audio, damage, and effect-timer requests instead of raw actor fields.

use crate::pc_audio::SoundRequest;
use crate::pc_damage::{apply_damage, DamageInput, DamageResult};
use crate::pc_impact_effects::{ImpactParticlePool, PARTICLE_RECORD_BYTES};
use crate::pc_live_player_suit_contact::base_damage;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ThrownActorEvent {
    pub actor_slot: usize,
    pub actor_type: i16,
    pub action: u32,
    /// Actor `+0x54` on entry, before `00433780` increments it.
    pub callback_timer: u16,
    pub owner_slot: i8,
    pub position: [i32; 2],
    pub joint_one: [i32; 3],
    pub heading: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ThrownDamageRequest {
    pub owner_slot: i8,
    pub target_slot: usize,
    pub action: u32,
}

/// The bounded living-owner, enemy-target continuation through `0043c4e0`,
/// `0043c380`, and `00438de0` after the first impact event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ThrownDamageResolution {
    pub damage: DamageResult,
    pub owner_last_victim: u8,
    pub owner_hit_timer: u8,
}

pub fn resolve_thrown_damage(
    exe: &[u8],
    request: ThrownDamageRequest,
    owner_health: i16,
    profile: DamageInput,
) -> Result<ThrownDamageResolution, String> {
    if !(0..=1).contains(&request.owner_slot)
        || !(2..=7).contains(&request.target_slot)
        || !(0xba..=0xbc).contains(&request.action)
        || owner_health <= 0
    {
        return Err("thrown damage needs a living player owner and enemy target".into());
    }
    let base_damage = base_damage(exe, request.action as i32)?;
    let damage = apply_damage(DamageInput {
        attacker_index: i32::from(request.owner_slot),
        victim_index: request.target_slot as i32,
        base_damage,
        ..profile
    });
    Ok(ThrownDamageResolution {
        damage,
        owner_last_victim: request.target_slot as u8,
        owner_hit_timer: 0x3c,
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThrownActorOutcome {
    pub blast_slot: Option<usize>,
    pub fragment_slots: Vec<usize>,
    /// Direct `00442600` request before the 24 fragments.
    pub impact_sound: Option<SoundRequest>,
    /// `00408be0` after the direct sound request.
    pub impact_audio: bool,
    /// `00408e30` after particle allocation and before damage.
    pub reaction_audio: bool,
    pub damage: Option<ThrownDamageRequest>,
    pub owner_death_check: bool,
    /// `00c6d2ac`, `00c6bea0` writes on the initial THROWN9 impact.
    pub effect_timers: Option<[i32; 2]>,
    pub random_words: usize,
}

fn put_i32(row: &mut [u8; PARTICLE_RECORD_BYTES], at: usize, value: i32) {
    row[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_u16(row: &mut [u8; PARTICLE_RECORD_BYTES], at: usize, value: u16) {
    row[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn free_row(pool: &mut ImpactParticlePool) -> Option<(usize, &mut [u8; PARTICLE_RECORD_BYTES])> {
    let (slot, row) = pool
        .records
        .iter_mut()
        .enumerate()
        .find(|(_, row)| i32::from_le_bytes(row[..4].try_into().unwrap()) == -1)?;
    *row = [0; PARTICLE_RECORD_BYTES];
    Some((slot, row))
}

fn fragment(
    pool: &mut ImpactParticlePool,
    event: ThrownActorEvent,
    broad: bool,
    mut draw: impl FnMut() -> u32,
) -> Option<usize> {
    let (slot, row) = free_row(pool)?;
    put_i32(row, 0, i32::from(event.actor_type == 0x35));
    for (axis, value) in event.joint_one.into_iter().enumerate() {
        put_i32(row, 4 + 4 * axis, value);
    }
    let heading_word = draw();
    let lifetime_word = draw();
    let velocity_word = draw();
    let heading = if broad {
        (heading_word & 0x1ff)
            .wrapping_add(u32::from(event.heading))
            .wrapping_add(0x300)
    } else {
        (heading_word & 0xff)
            .wrapping_sub(0x80)
            .wrapping_add(u32::from(event.heading))
    };
    put_u16(row, 16, (heading & 0x7ff) as u16);
    put_u16(
        row,
        32,
        if broad {
            ((lifetime_word & 0xf) + 0xc) as u16
        } else {
            ((lifetime_word & 0x1f) + 0x10) as u16
        },
    );
    put_u16(row, 26, 0);
    put_u16(
        row,
        24,
        if broad {
            ((velocity_word & 0xf) + 0x20) as u16
        } else {
            ((velocity_word & 0x1f) + 0x40) as u16
        },
    );
    Some(slot)
}

/// Translate only the direct `00410ed0` effects. The host dispatches the
/// returned audio and damage requests in source order at the event frame.
pub fn thrown_actor_callback(
    pool: &mut ImpactParticlePool,
    event: ThrownActorEvent,
    mut random_word: impl FnMut() -> u32,
) -> Result<ThrownActorOutcome, String> {
    if event.actor_slot >= 8 || !(0xba..=0xbc).contains(&event.action) {
        return Err("00410ed0 requires a valid thrown-actor slot and action".into());
    }
    let mut outcome = ThrownActorOutcome {
        blast_slot: None,
        fragment_slots: Vec::new(),
        impact_sound: None,
        impact_audio: false,
        reaction_audio: false,
        damage: None,
        owner_death_check: false,
        effect_timers: None,
        random_words: 0,
    };
    if event.callback_timer != 0 {
        if let Some((slot, row)) = free_row(pool) {
            put_i32(row, 0, i32::from(event.actor_type == 0x35));
            for (axis, value) in event.joint_one.into_iter().enumerate() {
                put_i32(row, 4 + 4 * axis, value);
            }
            put_u16(row, 16, event.heading & 0x7ff);
            let word = random_word();
            outcome.random_words = 1;
            put_u16(row, 32, ((word & 0xf) + 0xc) as u16);
            outcome.fragment_slots.push(slot);
        }
        return Ok(outcome);
    }

    if let Some((slot, row)) = free_row(pool) {
        put_i32(row, 0, 0x25e);
        put_i32(row, 4, event.position[0]);
        put_i32(row, 12, event.position[1]);
        outcome.blast_slot = Some(slot);
    }
    if event.action == 0xbb {
        outcome.impact_sound = Some(SoundRequest {
            id: 0x24,
            volume: 0xff,
            pitch: 0x1800,
        });
        outcome.impact_audio = true;
        outcome.effect_timers = Some([0x10, 4]);
        for broad in [true, false] {
            for _ in 0..12 {
                let mut count = 0;
                if let Some(slot) = fragment(pool, event, broad, || {
                    count += 1;
                    random_word()
                }) {
                    outcome.fragment_slots.push(slot);
                    outcome.random_words += count;
                }
            }
        }
    }
    outcome.reaction_audio = true;
    outcome.damage = Some(ThrownDamageRequest {
        owner_slot: event.owner_slot,
        target_slot: event.actor_slot,
        action: event.action,
    });
    outcome.owner_death_check = event.actor_slot >= 2;
    Ok(outcome)
}
