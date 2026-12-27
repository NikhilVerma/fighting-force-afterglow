//! Known shared boundaries of HELCOP2's 0041d580 attack tick.
//! Selection and damage dispatch are independent scans; effect continuation
//! requires original stack words that the caller did not initialize.
use crate::pc_impact_effects::ImpactParticlePool;
use crate::pc_item_projectile_impacts::{first_actor_impact, ActorImpactCandidate, DamageCommand};
use crate::pc_item_projectile_selectors::{select_actor, ActorHitCandidate};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModelEffect {
    pub model: i32,
    pub position: [i32; 3],
    pub variant_base: i16,
    pub heading: i16,
    pub auxiliary_angle: i16,
}
/// 0040f090: same 111-slot pool used by impact particles. Allocation failure
/// leaves the pool and RNG untouched. Models36f and370 never consume RNG.
pub fn allocate_model_effect(
    pool: &mut ImpactParticlePool,
    effect: ModelEffect,
    mut rng: impl FnMut() -> u32,
) -> Option<usize> {
    let slot = pool
        .records
        .iter()
        .position(|r| i32::from_le_bytes(r[..4].try_into().unwrap()) == -1)?;
    let row = &mut pool.records[slot];
    *row = [0; 36];
    row[..4].copy_from_slice(&effect.model.to_le_bytes());
    for (axis, value) in effect.position.into_iter().enumerate() {
        row[4 + axis * 4..8 + axis * 4].copy_from_slice(&value.to_le_bytes());
    }
    row[0x10..0x12].copy_from_slice(&effect.heading.to_le_bytes());
    row[0x14..0x16].copy_from_slice(&effect.auxiliary_angle.to_le_bytes());
    let variant = match effect.model {
        0x36f => effect.variant_base,
        0x370 => 0,
        0x366 => effect.variant_base.wrapping_add((rng() & 3) as i16),
        0x367 | 0x368 => effect.variant_base.wrapping_add((rng() & 7) as i16),
        _ => {
            row[0x1a..0x1c].copy_from_slice(&216i16.to_le_bytes());
            effect.variant_base.wrapping_add((rng() & 7) as i16)
        }
    };
    row[0x16..0x18].copy_from_slice(&variant.to_le_bytes());
    Some(slot)
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HelicopterStrikePlan {
    pub effect_slot: Option<usize>,
    /// 00437800's first matching slot; None skips 0040f7f0 entirely.
    pub ray_selected: Option<usize>,
    /// 0040f7f0 independently scans again and can select a different actor.
    pub impact_victim: Option<usize>,
    /// Before damage PC calls 00432250(victim) to release eligible held items;
    /// after damage it calls 00438de0(owner=-1,victim). These remain host calls.
    pub damage: Option<DamageCommand>,
}
/// Exact known prefix: allocate36f, select with owner=-1, then rescan for
/// impact and request fixed damage input -60. This is not a literal HP delta;
/// 0043c380 applies victim defense and game flags. No hit is invented.
pub fn plan_helicopter_strike(
    pool: &mut ImpactParticlePool,
    point: [i32; 2],
    ray_actors: &[ActorHitCandidate; 8],
    impact_actors: &[ActorImpactCandidate; 8],
) -> HelicopterStrikePlan {
    let effect_slot = allocate_model_effect(
        pool,
        ModelEffect {
            model: 0x36f,
            position: [point[0], 0, point[1]],
            variant_base: 0,
            heading: 0,
            auxiliary_angle: 0,
        },
        || unreachable!("36f consumes no RNG"),
    );
    let ray_selected = usize::try_from(select_actor(point[0], point[1], Some(-1), ray_actors)).ok();
    let impact_victim =
        ray_selected.and_then(|_| first_actor_impact(point[0], point[1], impact_actors));
    let damage = impact_victim.map(|victim| DamageCommand::Fixed {
        owner: -1,
        victim,
        amount: -60,
    });
    HelicopterStrikePlan {
        effect_slot,
        ray_selected,
        impact_victim,
        damage,
    }
}
/// Original stack record +8 and +10 are read by 0040f7f0 but never assigned
/// by 0041d580. A runtime snapshot must provide them before effect continuation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedProjectileScratch {
    pub impact_y: i32,
    pub heading: i16,
}
impl ObservedProjectileScratch {
    pub fn from_record(record: &[u8]) -> Result<Self, &'static str> {
        if record.len() < 30 {
            return Err("short original helicopter projectile record");
        }
        if i32::from_le_bytes(record[..4].try_into().unwrap()) != 499
            || i16::from_le_bytes(record[28..30].try_into().unwrap()) != -1
        {
            return Err("record is not the helicopter model499 owner=-1 boundary");
        }
        Ok(Self {
            impact_y: i32::from_le_bytes(record[8..12].try_into().unwrap()),
            heading: i16::from_le_bytes(record[16..18].try_into().unwrap()),
        })
    }
    pub fn reaction_facing(self) -> u16 {
        (((self.heading as u16) ^ 0x801f) >> 5) & 0x7ff
    }
}

/// 0041d070, installed for model36f by 00418f00 at c7865c. Called in
/// source effect-slot order; a new strike is freed on its fourth update.
pub fn tick_ground_strike_effect(record: &mut [u8; 36]) -> bool {
    let age = i16::from_le_bytes(record[0x16..0x18].try_into().unwrap()).wrapping_add(1);
    record[0x16..0x18].copy_from_slice(&age.to_le_bytes());
    if age >= 4 {
        record[..4].copy_from_slice(&(-1i32).to_le_bytes());
        true
    } else {
        false
    }
}
