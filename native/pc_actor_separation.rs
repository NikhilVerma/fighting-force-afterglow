//! Bounded PC `00438950` actor separation after `00438670` root motion.
//!
//! The first-wave path uses living player/suit actors, ordinary locomotion
//! slots, and the radius table written by PC `00418f00`. It deliberately
//! reports unsupported hit-reaction branches instead of inventing them.

use crate::pc_actor_spawn::ACTOR_BYTES;
use crate::pc_collision::{resolve_runtime_shapes_observed, RuntimeGeometry, RuntimeShape};

fn int(row: &[u8; ACTOR_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}
fn short(row: &[u8; ACTOR_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}
fn put_int(row: &mut [u8; ACTOR_BYTES], at: usize, value: i32) {
    row[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

pub fn radius(kind: i16) -> Result<i32, String> {
    // `00418f00` fills 54 shorts at `00c77740` with 0x78, then replaces
    // entries 16 and 17 with 0x1a0.
    match kind {
        0..=53 => Ok(if matches!(kind, 16 | 17) { 0x1a0 } else { 0x78 }),
        _ => Err(format!("separation type {kind} outside PC radius table")),
    }
}

pub fn excluded_action(slot: i32) -> bool {
    matches!(slot,
        0xb1..=0xbd | 10..=23 | 0xfd | 0xfc | 0x9b | 0x9c | 0x8c |
        0x8d | 0x8e | 0x94 | 0x91 | 0x92 | 0x8b | 0xab | 0x4a |
        0xa6 | 0x4d | 0xa9 | 0xae | 0xa8 | 0xac | 0xa7 | 0xad |
        0xaa | 0x41 | 4 | 3 | 0xcd | 0xcb | 0x119 | 0x10d)
}

///004389F5..438BB0, before any proposed displacement or RNG.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct NeighborEligibility {
    pub mover_slot:u8,pub neighbor_slot:u8,pub mover_link:Option<u8>,
    pub neighbor_kind:i16,pub neighbor_death_age:i8,pub neighbor_action:i32,
}
pub fn neighbor_eligible(input:NeighborEligibility)->bool{
    input.mover_link!=Some(input.neighbor_slot)&&input.mover_slot!=input.neighbor_slot
        &&input.neighbor_kind!= -1&&input.neighbor_death_age<=0&&input.neighbor_kind!=50
        &&!excluded_action(input.neighbor_action)
}
///00438990..4389D8 captures this ONCE at recursive entry.
pub fn falling_contact_active(action:i32,next_frame:i32)->bool{
    next_frame!= -1&&((action==0xb4&&next_frame<0x14)||(action==0x93&&next_frame<0xc)||action==0x94)
}
///438C7F..438D04 uses cached entry action32..35, but re-reads the
///post-map neighbor kind/link/current action and actual animation bank.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct FallingEligibility{
    pub neighbor_slot:u8,pub neighbor_kind:i16,pub cached_action:i32,pub current_action:i32,
    pub linked_slot:Option<u8>,pub bank_loaded:bool,pub fall_binding_present:bool,pub mover_falling:bool,
}
pub fn falling_reaction_eligible(input:FallingEligibility)->bool{
    !matches!(input.neighbor_kind,17|51)&&input.bank_loaded
        &&!matches!(input.cached_action,0x32..=0x35)&&input.fall_binding_present
        &&input.neighbor_slot>=2&&input.linked_slot.is_none()&&input.mover_falling
        &&!matches!(input.current_action,0x85..=0x88)
}

fn sqrt_distance(dx: i32, dz: i32) -> Result<i32, String> {
    let x = dx >> 16;
    let z = dz >> 16;
    let square = x.wrapping_mul(x).wrapping_add(z.wrapping_mul(z));
    if square < 0 {
        return Err("PC separation square overflow outside checked range".into());
    }
    Ok(((square as f64).sqrt() as i32).max(1))
}

/// PC `00438950`'s sole random branch requests `00437a60` for this nearby
/// actor. The host draws at return site `00438cf6` and selects
/// `0x85 + (word & 3)` from that actor's own animation resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeparationReactionRequest {
    pub actor_slot: usize,
    pub actor_kind: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeparationEvent {
    Reaction(SeparationReactionRequest),
    ObjectContact {
        actor_slot: usize,
        record_index: usize,
        /// `00437ce0` local-0x20 point[3] for an oriented callback.
        oriented_point_tail: Option<i32>,
    },
}

/// Run the PC separation callback for one actor after its `00438670` motion.
/// `depth` is the PC global `00c5a6b4`; the caller resets it before each
/// top-level actor call. The return value is its final value.
pub fn separate_actor(
    exe: &[u8],
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    slot: usize,
    shapes: &[RuntimeShape],
    depth: &mut i32,
) -> Result<(), String> {
    separate_actor_with_reaction(exe, actors, slot, shapes, depth, &mut |_, request| {
        Err(format!("PC separation hit reaction and RNG branch needs adapter: actor {} kind {}",
            request.actor_slot, request.actor_kind))
    })
}

/// Same PC callback with its `00453610`/`00437a60` branch supplied by the
/// actor/animation host. The callback runs before the remaining separation
/// position writes, matching the original call order.
pub fn separate_actor_with_reaction(
    exe: &[u8],
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    slot: usize,
    shapes: &[RuntimeShape],
    depth: &mut i32,
    reaction: &mut dyn FnMut(&mut [[u8; ACTOR_BYTES]; 8], SeparationReactionRequest) -> Result<(), String>,
) -> Result<(), String> {
    separate_actor_with_events(exe, actors, slot, shapes, depth,
        &mut |actors, event| match event {
            SeparationEvent::Reaction(request) => reaction(actors, request),
            SeparationEvent::ObjectContact { .. } => Ok(()),
        })
}

/// `00438950` can call `00437ce0` recursively while moving another actor.
/// Its object callback runs before later separation reaction RNG requests.
pub fn separate_actor_with_events(
    exe: &[u8],
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    slot: usize,
    shapes: &[RuntimeShape],
    depth: &mut i32,
    on_event: &mut dyn FnMut(&mut [[u8; ACTOR_BYTES]; 8], SeparationEvent) -> Result<(), String>,
) -> Result<(), String> {
    if slot >= actors.len() {
        return Err("separation actor outside PC array".into());
    }
    if short(&actors[slot], 0x50) != 0 {
        return Ok(());
    }
    *depth = depth.wrapping_add(1);
    if *depth >= 6 {
        return Ok(());
    }
    let self_action = int(&actors[slot], 0x0c);
    let self_frame = int(&actors[slot], 0x04);
    let special_reaction = (self_action == 0xb4 && self_frame <= 0x13)
        || (self_action == 0x93 && self_frame <= 0xb)
        || self_action == 0x94;
    for other in 0..8 {
        let own_link = short(&actors[slot], 0x58);
        let theirs = actors[other];
        let kind = short(&theirs, 0x34);
        let action = int(&theirs, 0x0c);
        if own_link == other as i16
            || other == slot
            || kind == -1
            || theirs[0x77] as i8 > 0
            || kind == 0x32
            || excluded_action(action)
        {
            continue;
        }
        let separation = radius(kind)?.max(radius(short(&actors[slot], 0x34))?);
        let sx = int(&actors[slot], 0x28);
        let sz = int(&actors[slot], 0x30);
        let ox = int(&theirs, 0x28);
        let oz = int(&theirs, 0x30);
        let distance = sqrt_distance(ox.wrapping_sub(sx), oz.wrapping_sub(sz))?;
        if distance >= separation {
            continue;
        }
        let (new_ox, new_oz) = if short(&theirs, 0x50) == 0 {
            let proposal_x = (ox.wrapping_sub(sx) / distance)
                .wrapping_mul(separation)
                .wrapping_add(sx);
            let proposal_z = (oz.wrapping_sub(sz) / distance)
                .wrapping_mul(separation)
                .wrapping_add(sz);
            let result = resolve_runtime_shapes_observed(exe, ox, oz, proposal_x, proposal_z, shapes,
                |record| on_event(actors, SeparationEvent::ObjectContact {
                    actor_slot: other, record_index: record,
                    oriented_point_tail: matches!(&shapes[record].geometry,
                        RuntimeGeometry::OrientedRectangle { .. })
                        .then_some(proposal_z.wrapping_sub(ox >> 16)),
                }))?;
            (result.x_fixed_16_16, result.z_fixed_16_16)
        } else {
            (ox, oz)
        };
        if kind != 0x11 && kind != 0x33 {
            // 00438950's random reaction branch also requires the other
            // actor to be an enemy slot (>1), unlinked, and outside its
            // ordinary 0x85..0x88 hit-reaction clips. Player slot 0 cannot
            // enter it even when a dying suit pushes Hawk.
            if special_reaction && other > 1 && short(&theirs, 0x58) == -1
                && !matches!(action, 0x85..=0x88)
            {
                on_event(actors, SeparationEvent::Reaction(SeparationReactionRequest {
                    actor_slot: other,
                    actor_kind: kind,
                }))?;
            }
            let delta_x = sx.wrapping_sub(new_ox);
            let delta_z = sz.wrapping_sub(new_oz);
            let updated_distance = sqrt_distance(delta_x, delta_z)?;
            if updated_distance < separation {
                put_int(&mut actors[other], 0x28, new_ox);
                put_int(&mut actors[other], 0x30, new_oz);
                let proposal_x = (delta_x / updated_distance)
                    .wrapping_mul(separation)
                    .wrapping_add(new_ox);
                let proposal_z = (delta_z / updated_distance)
                    .wrapping_mul(separation)
                    .wrapping_add(new_oz);
                let result = resolve_runtime_shapes_observed(exe, sx, sz, proposal_x, proposal_z, shapes,
                    |record| on_event(actors, SeparationEvent::ObjectContact {
                        actor_slot: slot, record_index: record,
                        oriented_point_tail: matches!(&shapes[record].geometry,
                            RuntimeGeometry::OrientedRectangle { .. })
                            .then_some(proposal_z.wrapping_sub(sx >> 16)),
                    }))?;
                put_int(&mut actors[slot], 0x28, result.x_fixed_16_16);
                put_int(&mut actors[slot], 0x30, result.z_fixed_16_16);
            }
        }
        separate_actor_with_events(exe, actors, other, shapes, depth, on_event)?;
    }
    Ok(())
}
