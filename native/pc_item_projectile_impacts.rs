//! Projectile impact dispatch from PC 0043c1c0 and 0040f7f0.
//! This module exposes mutable PC boundaries as explicit commands so game
//! state, item pools, animation, and audio can be joined independently.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapImpactRecord {
    pub object_present: bool,
    pub collision_code: i16,
    pub hits_minus_one: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectCallback {
    pub collision_code: i16,
    pub point: [i32; 3],
}

/// PC 0043c1c0. `None` means the original did not call the object callback.
pub fn map_impact(
    record: &mut MapImpactRecord,
    projectile_model: Option<i32>,
    point: [i32; 3],
) -> Option<ObjectCallback> {
    let model = projectile_model?;
    if !record.object_present || model == 0x11 || model == 0x33 {
        return None;
    }
    if !(499..=503).contains(&model) && model != 0x1f8 {
        record.hits_minus_one = -1;
    }
    Some(ObjectCallback { collision_code: record.collision_code, point })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorImpactCandidate {
    pub kind: i16,
    pub action: i32,
    pub health: i16,
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub projectile_immunity: i16,
}

/// The first eligible actor in PC 0040f7f0's impact scan, independent of
/// 00437800's earlier ray selector. The two PC functions use different gates.
pub fn first_actor_impact(
    x_fixed: i32, z_fixed: i32, actors: &[ActorImpactCandidate; 8],
) -> Option<usize> {
    use crate::pc_collision_math::approximate_distance;
    let x = x_fixed >> 16;
    let z = z_fixed >> 16;
    actors.iter().position(|actor| {
        actor.projectile_immunity == 0
            && actor.kind != -1 && actor.kind != 0x11 && actor.kind != 0x33
            && actor.action != 0xcd && actor.action != 0xcb
            && actor.health > 0
            && approximate_distance(x, z, actor.x_fixed >> 16, actor.z_fixed >> 16) < 0x40
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageCommand {
    Fixed { owner: i16, victim: usize, amount: i32 },
    Model { owner: i16, victim: usize, model: i32 },
}

/// Damage callee and amount chosen by PC 0040f7f0 before 00438de0.
pub fn actor_damage_command(model: i32, owner: i16, victim: usize) -> DamageCommand {
    if (499..=503).contains(&model) {
        DamageCommand::Fixed { owner, victim, amount: -60 }
    } else if matches!(model, 0x1f8 | 0x1f9 | 0x203) {
        DamageCommand::Fixed { owner, victim, amount: -100 }
    } else {
        DamageCommand::Model { owner, victim, model }
    }
}

use crate::{
    pc_audio::SoundRequest,
    pc_impact_effects::{actor_impact_sound, ImpactParticleKind, ImpactParticlePool},
    pc_rng::PcRng,
    pc_spawn_item::ItemPool,
};

/// Non-projectile-family 0040de60 impact: reserve the first free 36-byte
/// record for model 0x37e. The original allocates no record when full.
pub fn allocate_impact_spark(
    pool: &mut ImpactParticlePool, position: [i32; 3],
) -> Option<usize> {
    let slot = pool.records.iter().position(|row|
        i32::from_le_bytes(row[..4].try_into().unwrap()) == -1)?;
    let row = &mut pool.records[slot];
    *row = [0; 36];
    row[..4].copy_from_slice(&0x37ei32.to_le_bytes());
    for (index, value) in position.into_iter().enumerate() {
        let at = 4 + index * 4;
        row[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    Some(slot)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorImpactAfterDamage {
    pub kind: i16,
    pub action: i32,
    pub health: i16,
    pub hit_timer: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorImpactEffects {
    pub facing: Option<u16>,
    pub item_slot: Option<usize>,
    pub particle_slots: Vec<usize>,
    pub sound: Option<SoundRequest>,
    pub hit_timer: i16,
    pub drop_held: bool,
    pub reaction_slot: Option<i32>,
    pub finalize_pair: bool,
    /// The non-projectile reaction 0x93 calls 00430ff0 to choose its facing;
    /// its angle needs the selected actor's X/Z at the adapter boundary.
    pub non_projectile_facing: bool,
}

/// PC 0040f7f0 after its 0043c380/0043c520 and 00438de0 calls. The caller
/// applies the returned actor animation/facing and preserves the shared RNG.
pub fn actor_effects_after_damage(
    model: i32,
    impact_position: [i32; 3],
    projectile_heading: u16,
    victim: ActorImpactAfterDamage,
    item_heading: i16,
    items: &mut ItemPool,
    particles: &mut ImpactParticlePool,
    rng: &mut PcRng,
) -> ActorImpactEffects {
    let mut out = ActorImpactEffects {
        facing: None, item_slot: None, particle_slots: Vec::new(), sound: None,
        hit_timer: victim.hit_timer, drop_held: false, reaction_slot: None,
        finalize_pair: true, non_projectile_facing: false,
    };
    if (0x1f3..=0x1f9).contains(&model) || model == 0x203 {
        if victim.action == 0xfb { return out; }
        out.facing = Some(((projectile_heading ^ 0x801f) >> 5) & 0x7ff);
        out.item_slot = items.allocate(0x361, impact_position[0], impact_position[1],
                                       impact_position[2], item_heading, 0);
        for _ in 0..4 {
            if let Some(slot) = particles.spawn_actor(ImpactParticleKind::Narrow,
                    victim.kind, impact_position, projectile_heading as i16, rng) {
                out.particle_slots.push(slot);
            }
        }
        for _ in 0..12 {
            if let Some(slot) = particles.spawn_actor(ImpactParticleKind::Wide,
                    victim.kind, impact_position, projectile_heading as i16, rng) {
                out.particle_slots.push(slot);
            }
        }
        out.sound = Some(actor_impact_sound(victim.kind, rng));
        out.hit_timer = victim.hit_timer.wrapping_add(0x20);
        if model == 0x1f8 { out.hit_timer = 0x7f; }
        if out.hit_timer < 0x31 && victim.health > 0 {
            out.reaction_slot = Some(0xf9 + (rng.next_word() & 1) as i32);
        } else {
            out.drop_held = true;
            out.reaction_slot = Some(0xfb);
        }
    } else {
        out.drop_held = true;
        out.reaction_slot = Some(0x93);
        out.non_projectile_facing = true;
    }
    out
}

/// The other-model branch of 0040f7f0 writes 00430ff0's bearing XOR 0x400
/// before dropping held items and requesting reaction slot 0x93.
pub fn non_projectile_reaction_facing(
    exe: &[u8], impact_x: i32, impact_z: i32, actor_x: i32, actor_z: i32,
) -> Result<u16, String> {
    Ok((crate::pc_collision_math::angle_and_distance(
        exe, impact_x >> 16, impact_z >> 16, actor_x >> 16, actor_z >> 16,
    )?.angle_index as u16) ^ 0x400)
}
