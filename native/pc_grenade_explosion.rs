//! PC 0044e970 and 0040ac60 grenade/dynamite fuse and explosion boundary.
//! The host owns the generic 0040a2e0 motion, object callbacks, held-item
//! release and reaction dispatch; this module supplies their source rules.

use crate::pc_audio::SoundRequest;
use crate::pc_car_final_effects::{EffectPool, spawn_scene_model};
use crate::pc_collision::{RuntimeGeometry, RuntimeShape};
use crate::pc_collision_math::{angle_and_distance, approximate_distance};
use crate::pc_attack_object_scan::AttackRecord;
use crate::pc_free_item_physics::tick_generic_callback_row;
use crate::pc_player_action_effect::PlayerActionEffects;
use crate::pc_spawn_item::ITEM_BYTES;

pub const GRENADE: i32 = 0x1f0;
pub const DYNAMITE: i32 = 0x1f1;
pub const FUSE_TICKS: i16 = 0x10e;
pub const BLAST_RADIUS: i32 = 0x400;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmOnThrow {
    pub fuse_ticks: i16,
    pub effect_model: i32,
}

/// 0044e970 always chooses THROW2A for either model. Only a zero use/fuse
/// count is armed and requests the 0040efd0 model-0x241 fuse effect.
pub fn arm_on_throw(model: i32, uses: i16) -> Option<ArmOnThrow> {
    (matches!(model, GRENADE | DYNAMITE) && uses == 0).then_some(ArmOnThrow {
        fuse_ticks: FUSE_TICKS,
        effect_model: 0x241,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FuseEffectSpawn {
    pub ring_slot: usize,
    pub posed_joint: u8,
}

/// `0040efd0` writes a model-0x241 fuse puff into the 16-slot action-effect
/// ring. The caller obtains the current posed joint (3 for type 2, else 2)
/// and consumes three shared RNG words in this order at the source call site.
pub fn spawn_arming_effect(
    ring: &mut PlayerActionEffects,
    actor_kind: i32,
    heading: i16,
    posed_joint_point: [i32; 3],
    words: [u32; 3],
) -> FuseEffectSpawn {
    let joint = if actor_kind == 2 { 3 } else { 2 };
    ring.next_index = (ring.next_index + 1) & 0xf;
    let row = &mut ring.records[ring.next_index];
    *row = [0; 36];
    row[..4].copy_from_slice(&0x241_i32.to_le_bytes());
    for (axis, value) in posed_joint_point.into_iter().enumerate() {
        let value = if axis == 1 { value.wrapping_sub(0x100000) } else { value };
        row[4 + axis * 4..8 + axis * 4].copy_from_slice(&value.to_le_bytes());
    }
    let angle = (i32::from(heading)
        .wrapping_sub((words[0] & 0x7f) as i32)
        .wrapping_add(if actor_kind == 2 { -0x240 } else { 0x240 }))
        .wrapping_mul(0x20) as i16;
    row[0x10..0x12].copy_from_slice(&angle.to_le_bytes());
    row[0x20..0x22].copy_from_slice(&((words[1] & 7) as i16 + 0x20).to_le_bytes());
    row[0x18..0x1a].copy_from_slice(&((words[2] & 7) as i16 + 0x40).to_le_bytes());
    FuseEffectSpawn { ring_slot: ring.next_index, posed_joint: joint }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlastEffect {
    pub slot: Option<usize>,
    pub model: i32,
    pub position: [i32; 3],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Burst {
    pub sound: SoundRequest,
    pub effects: [BlastEffect; 2],
    pub object_radius: i32,
    pub actor_radius: i32,
    pub timer_global: i32,
    pub effect_global: i32,
    pub position: [i32; 3],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GrenadeStep {
    pub motion_sounds: Vec<SoundRequest>,
    pub burst: Option<Burst>,
}

fn short(row: &[u8; ITEM_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}
fn int(row: &[u8; ITEM_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}

/// Call after ordinary free-item motion. Return `Some` only on the 1->0
/// transition. The caller queues the returned sound, allocates its effects,
/// invokes object then actor callbacks, and calls `finish_burst` last.
pub fn tick_fuse_after_motion(row: &mut [u8; ITEM_BYTES]) -> Result<Option<Burst>, String> {
    let remaining = short(row, 22);
    if remaining <= 0 { return Ok(None); }
    let model = int(row, 0);
    if !matches!(model, GRENADE | DYNAMITE) {
        return Err(format!("0040ac60 is not registered for item model {model:#x}"));
    }
    let remaining = remaining.wrapping_sub(1);
    row[22..24].copy_from_slice(&remaining.to_le_bytes());
    if remaining != 0 { return Ok(None); }
    let position = [int(row, 4), int(row, 8), int(row, 12)];
    let floor = [position[0], 0, position[2]];
    let effects = [
        BlastEffect { slot: None, model: 0x37c, position },
        BlastEffect { slot: None, model: 0x25b, position: floor },
    ];
    Ok(Some(Burst {
        sound: SoundRequest { id: 0x13, volume: 0xff, pitch: 0x1800 },
        effects,
        object_radius: BLAST_RADIUS,
        actor_radius: BLAST_RADIUS,
        timer_global: 0x10,
        effect_global: 4,
        position,
    }))
}

/// Call after queuing `Burst::sound`, before object callbacks. Each spawn
/// scans the live effect pool independently, so a full pool may omit either.
pub fn spawn_blast_effects(burst: &mut Burst, pool: &mut EffectPool) {
    for effect in &mut burst.effects {
        effect.slot = spawn_scene_model(pool, effect.model, effect.position);
    }
}

/// Source callback prefix through generic motion and fuse. Queue the returned
/// burst sound, call `spawn_blast_effects`, visit live object records and then
/// actor slots, and call `finish_burst` last.
pub fn tick_grenade(
    exe: &[u8], row: &mut [u8; ITEM_BYTES], shapes: &[RuntimeShape],
    actor_contact: impl FnMut(i16, [i32; 3], i32, &mut [u8; ITEM_BYTES]) -> Result<i32, String>,
) -> Result<GrenadeStep, String> {
    let model = int(row, 0);
    if !matches!(model, GRENADE | DYNAMITE) {
        return Err(format!("0040ac60 is not registered for item model {model:#x}"));
    }
    let motion = tick_generic_callback_row(exe, row, shapes, actor_contact)?;
    let burst = tick_fuse_after_motion(row)?;
    Ok(GrenadeStep { motion_sounds: motion.sounds, burst })
}

/// 0040ab20 scans collision records in order and invokes each eligible
/// callback immediately. The caller must re-evaluate each live record after
/// prior callbacks rather than selecting all from an immutable snapshot.
pub fn reaches_object(position: [i32; 3], radius: i32, record: &AttackRecord) -> bool {
    let code = record.collision_code;
    if !((code > 2 || code == 1) && !matches!(code, 0x17 | 0x18)
        && record.hits_minus_one >= 0) {
        return false;
    }
    let (x, z) = match record.geometry {
        RuntimeGeometry::Rectangle { min_x, max_x, min_z, max_z } => (
            min_x.wrapping_add(max_x) >> 1,
            min_z.wrapping_add(max_z) >> 1,
        ),
        RuntimeGeometry::Circle { center_x, center_z, .. }
        | RuntimeGeometry::OrientedRectangle { center_x, center_z, .. } => (center_x, center_z),
    };
    approximate_distance(position[0] >> 16, position[2] >> 16, x, z) < radius
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlastActor {
    pub slot: u8,
    pub kind: i16,
    pub action: i32,
    pub grace: i16,
    pub health: i16,
    pub x_fixed: i32,
    pub z_fixed: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActorBurstHit {
    pub slot: u8,
    pub distance: i32,
    pub health_after: i16,
    pub heading: u16,
    pub release_hands: bool,
    pub reaction_slot: i32,
}

/// One slot of the 8-actor loop after object callbacks. 0040ac60 has no
/// owner exclusion: the thrower can be hurt if still within blast radius.
pub fn actor_hit(
    exe: &[u8], position: [i32; 3], actor: BlastActor,
) -> Result<Option<ActorBurstHit>, String> {
    if actor.slot >= 8 || matches!(actor.kind, -1 | 0x11)
        || actor.grace != 0 || matches!(actor.action, 0xcd | 0xcb)
        || actor.health <= 0 {
        return Ok(None);
    }
    let [x, z, target_x, target_z] = [
        position[0] >> 16, position[2] >> 16,
        actor.x_fixed >> 16, actor.z_fixed >> 16,
    ];
    let distance = approximate_distance(x, z, target_x, target_z);
    if distance >= BLAST_RADIUS { return Ok(None); }
    let health_after = actor.health.wrapping_add((distance >> 4) as i16).wrapping_sub(0x80);
    let heading = (angle_and_distance(exe, x, z, target_x, target_z)?.angle_index as u16) ^ 0x400;
    Ok(Some(ActorBurstHit {
        slot: actor.slot,
        distance,
        health_after,
        heading,
        release_hands: true,
        reaction_slot: 0x93,
    }))
}

pub fn finish_burst(row: &mut [u8; ITEM_BYTES]) {
    row[..4].copy_from_slice(&(-1i32).to_le_bytes());
}
