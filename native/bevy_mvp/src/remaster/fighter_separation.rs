//! Ordered fighter movement and contact from PC `00438670 -> 00438950`.
//!
//! Actors are sorted by their allocated game slot. Each actor moves and then
//! pushes its neighbors before the next actor moves. The PC's integer contact
//! calculation stays here; the public positions remain Bevy world metres.

use super::world_collision::{ActiveCollision, FixedPoint, WorldCollision};
use bevy::prelude::*;
use fighting_force_pc_core::pc_collision::RuntimeGeometry;

#[derive(Clone, Copy)]
pub struct MovingFighter {
    pub entity: Entity,
    pub slot: u8,
    pub position: FixedPoint,
    pub velocity: Vec2,
    pub radius: i32,
    /// PC 00438670 skips its map pass while actor +0x50 is nonzero.
    pub bypass_map_collision: bool,
    /// Whether PC 00438950 permits another actor to push this pose.
    pub receives_push: bool,
    /// Current ADT action can knock a nearby actor into a hit clip on overlap.
    pub falling_impact: bool,
    /// Current actor can receive the PC 00438950 overlap reaction.
    pub receives_falling_impact: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum SeparationEvent {
    ObjectContact {
        slot: u8,
        record: usize,
        /// PC `00437ce0` writes this neighboring stack word for oriented
        /// callbacks; body sounds select zero versus nonzero from it.
        oriented_point_tail: Option<i32>,
    },
    FallingImpact {
        source: Entity,
        target: Entity,
        source_slot: u8,
        target_slot: u8,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct SeparationTrace {
    pub mover: u8,
    pub other: u8,
    pub depth: usize,
    pub distance: i32,
    pub spacing: i32,
    pub origin: FixedPoint,
    pub neighbor: FixedPoint,
    pub proposal: Option<FixedPoint>,
    pub resolved_neighbor: Option<FixedPoint>,
    pub remaining_distance: Option<i32>,
    pub resolved_mover: Option<FixedPoint>,
}

fn object_contact(
    slot: u8,
    record: usize,
    current: FixedPoint,
    proposed: FixedPoint,
    active: &ActiveCollision,
) -> SeparationEvent {
    let oriented_point_tail = active.runtime_shapes().get(record).and_then(|shape| {
        matches!(shape.geometry, RuntimeGeometry::OrientedRectangle { .. })
            .then_some(proposed.z.wrapping_sub(current.x >> 16))
    });
    SeparationEvent::ObjectContact { slot, record, oriented_point_tail }
}

/// The current native attack set whose PC animation slots appear in
/// 00438950's excluded-action table: PUNCH4=3, PUNCH5=4, GRAB1=0xa6.
pub fn receives_push(actor_type: Option<i16>, active_clip: Option<&str>) -> bool {
    //00438950 rejects absent actors and type50 before inspecting action or
    //spacing. Vulkan can push neighbours, but cannot be their pushed target.
    !matches!(actor_type, Some(-1 | 50))
        && !matches!(active_clip, Some("PUNCH4" | "PUNCH5" | "GRAB1"))
}

fn distance(a: FixedPoint, b: FixedPoint) -> Result<i32, String> {
    let x = b.x.wrapping_sub(a.x) >> 16;
    let z = b.z.wrapping_sub(a.z) >> 16;
    let square = x.wrapping_mul(x).wrapping_add(z.wrapping_mul(z));
    if square < 0 {
        return Err("fighter separation distance overflow".into());
    }
    Ok(((square as f64).sqrt() as i32).max(1))
}

fn separated_position(
    origin: FixedPoint,
    other: FixedPoint,
    spacing: i32,
    distance: i32,
) -> FixedPoint {
    FixedPoint {
        x: other
            .x
            .wrapping_sub(origin.x)
            .wrapping_div(distance)
            .wrapping_mul(spacing)
            .wrapping_add(origin.x),
        z: other
            .z
            .wrapping_sub(origin.z)
            .wrapping_div(distance)
            .wrapping_mul(spacing)
            .wrapping_add(origin.z),
    }
}

fn separate(
    actors: &mut [MovingFighter],
    mover: usize,
    depth: &mut usize,
    collision: &WorldCollision,
    active: &ActiveCollision,
    events: &mut Vec<SeparationEvent>,
    trace: &mut Option<&mut Vec<SeparationTrace>>,
) -> Result<(), String> {
    // 00438950 returns before incrementing recursion depth for +0x50.
    // This also applies when a locked actor is reached recursively.
    if actors[mover].bypass_map_collision {
        return Ok(());
    }
    *depth += 1;
    if *depth >= 6 {
        return Ok(());
    }
    for other in 0..actors.len() {
        if mover == other || !actors[other].receives_push {
            continue;
        }
        let origin = actors[mover].position;
        let neighbor = actors[other].position;
        let spacing = actors[mover].radius.max(actors[other].radius);
        let first_distance = distance(origin, neighbor)?;
        if first_distance < spacing {
            let proposal = separated_position(origin, neighbor, spacing, first_distance);
            let slot = actors[other].slot;
            // 00438950 still tests the overlap while the other actor's
            // +0x50 spawn counter is active, but leaves that actor in place.
            // The remaining overlap can push the current mover instead.
            let moved_neighbor = if actors[other].bypass_map_collision {
                neighbor
            } else {
                collision.resolve_fixed_observed(neighbor, proposal, active, |record| {
                    events.push(object_contact(slot, record, neighbor, proposal, active));
                    Ok(())
                })?
            };
            // PC 00438950 draws a reaction choice after the first map
            // proposal, before its second distance test and recursive pass.
            if actors[mover].falling_impact && actors[other].receives_falling_impact {
                events.push(SeparationEvent::FallingImpact {
                    source: actors[mover].entity,
                    target: actors[other].entity,
                    source_slot: actors[mover].slot,
                    target_slot: actors[other].slot,
                });
                actors[other].receives_falling_impact = false;
            }
            // 00438950 forms self minus the moved neighbor for its second
            // integer root. Reversing this subtraction changes a negative
            // fractional coordinate when it is arithmetically shifted.
            let remaining_distance = distance(moved_neighbor, origin)?;
            let mut moved_mover = None;
            if remaining_distance < spacing {
                actors[other].position = moved_neighbor;
                let proposal =
                    separated_position(moved_neighbor, origin, spacing, remaining_distance);
                let slot = actors[mover].slot;
                actors[mover].position = collision.resolve_fixed_observed(origin, proposal, active, |record| {
                    events.push(object_contact(slot, record, origin, proposal, active));
                    Ok(())
                })?;
                moved_mover = Some(actors[mover].position);
            }
            if let Some(trace) = trace.as_deref_mut() {
                trace.push(SeparationTrace {
                    mover: actors[mover].slot,
                    other: actors[other].slot,
                    depth: *depth,
                    distance: first_distance,
                    spacing,
                    origin,
                    neighbor,
                    proposal: Some(proposal),
                    resolved_neighbor: Some(moved_neighbor),
                    remaining_distance: Some(remaining_distance),
                    resolved_mover: moved_mover,
                });
            }
            // The PC recurses only after it finds an overlapping actor.
            separate(actors, other, depth, collision, active, events, trace)?;
        } else if let Some(trace) = trace.as_deref_mut() {
            trace.push(SeparationTrace {
                mover: actors[mover].slot,
                other: actors[other].slot,
                depth: *depth,
                distance: first_distance,
                spacing,
                origin,
                neighbor,
                proposal: None,
                resolved_neighbor: None,
                remaining_distance: None,
                resolved_mover: None,
            });
        }
    }
    Ok(())
}



pub fn advance(
    actors: &mut [MovingFighter],
    dt: f32,
    collision: &WorldCollision,
    active: &ActiveCollision,
    trace: Option<&mut Vec<SeparationTrace>>,
) -> Result<Vec<SeparationEvent>, String> {
    advance_with_actor_motion(actors, dt, collision, active, trace, |_| {
        Ok(ActorMotion::Common)
    })
}

/// A dedicated controller's carried-root/decode/map pass replaces the common
/// velocity/map pass at this actor's turn, after earlier actors have pushed it.
/// Running dedicated movement before or after the whole batch changes those
/// inputs and can collide twice. The caller writes its resolved position into
/// the borrowed fighter and requests the source-required separation pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActorMotion {
    Common,
    Resolved { needs_separation: bool },
}

pub(crate) fn advance_with_actor_motion(
    actors: &mut [MovingFighter],
    dt: f32,
    collision: &WorldCollision,
    active: &ActiveCollision,
    mut trace: Option<&mut Vec<SeparationTrace>>,
    mut motion: impl FnMut(&mut MovingFighter) -> Result<ActorMotion, String>,
) -> Result<Vec<SeparationEvent>, String> {
    advance_with_actor_phases(actors,dt,collision,active,trace,|actor,admission| {
        if admission { Ok(ActorMotion::Common) } else { motion(actor) }
    })
}

/// The original null-binding prepass happens at the actor's turn, before
/// entry clamping. A skipped turn remains present for neighbour scans.
pub(crate) fn advance_with_actor_phases(
    actors:&mut [MovingFighter],dt:f32,collision:&WorldCollision,active:&ActiveCollision,
    mut trace:Option<&mut Vec<SeparationTrace>>,
    mut motion:impl FnMut(&mut MovingFighter,bool)->Result<ActorMotion,String>,
)->Result<Vec<SeparationEvent>,String>{
    actors.sort_by_key(|actor| actor.slot);
    let mut events = Vec::new();
    let stage_index=collision.stage_id().campaign_index().ok_or("motion collision world has no source campaign index")? as i32;
    for index in 0..actors.len() {
        if let ActorMotion::Resolved { needs_separation:false } = motion(&mut actors[index],true)? { continue; }
        //00438670's stage-specific CURRENT-X boundary precedes decode,
        //including a dedicated callback. Never clamp proposed X or any Z.
        actors[index].position.x=fighting_force_pc_core::pc_movement::source_entry_x(stage_index,actors[index].position.x);
        if let ActorMotion::Resolved { needs_separation } = motion(&mut actors[index],false)? {
            if needs_separation {
                let mut depth = 0;
                separate(actors, index, &mut depth, collision, active, &mut events, &mut trace)?;
            }
            continue;
        }
        let current = actors[index].position;
        let step = FixedPoint::from_world(actors[index].velocity * dt);
        let proposed = FixedPoint {
            x: current.x.wrapping_add(step.x),
            z: current.z.wrapping_add(step.z),
        };
        actors[index].position = if actors[index].bypass_map_collision {
            proposed
        } else {
            let slot = actors[index].slot;
            collision.resolve_fixed_observed(current, proposed, active, |record| {
                events.push(object_contact(slot, record, current, proposed, active));
                Ok(())
            })?
        };
        let mut depth = 0;
        separate(actors, index, &mut depth, collision, active, &mut events, &mut trace)?;
    }
    Ok(events)
}



///Ephemeral source reads, not another actor owner. Refresh at the source's
///read boundaries after each synchronous callback.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct SeparationActorState {
    pub kind:i16,
    pub action:i32,
    pub next_frame:i32,
    pub linked_slot:Option<u8>,
    pub death_age:i8,
    pub movement_blocked:bool,
    pub bank_loaded:bool,
    pub fall_binding_present:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum MovementStep {Separate,Done}
///One borrowed native service owner. Proposals remain local until an exact
///source write calls set_position; callbacks run synchronously over live ECS.
pub(crate) trait MovementHost {
    fn actor_state(&mut self,slot:u8)->Result<Option<SeparationActorState>,String>;
    fn position(&mut self,slot:u8)->Result<FixedPoint,String>;
    fn set_position(&mut self,slot:u8,position:FixedPoint)->Result<(),String>;
    ///Execute ordinary/dedicated root decode+map using authoritative owners.
    ///Commit its source position before returning Separate, as38670 does.
    fn move_actor(&mut self,slot:u8)->Result<MovementStep,String>;
    ///37CE0 over live record/count reads and synchronous object callbacks.
    ///Do not commit this returned proposal on behalf of the caller.
    fn resolve_map(&mut self,slot:u8,proposal:FixedPoint)->Result<FixedPoint,String>;
    ///Draw source RNG and select85+(word&3) immediately, preserving accepted
    ///selection/contact-history and pending-new-component ownership.
    fn falling_contact(&mut self,source:u8,target:u8)->Result<(),String>;
    ///43B000 clears66 and runs4378B0 AFTER this allocated actor's late
    ///motion, even when38670 was skipped. Not called for recursive38950.
    fn post_actor(&mut self,slot:u8)->Result<(),String>;
}

///Production ordered path. The identity worklist owns no mutable actor data;
///all reads, source position commits and nested callbacks use one live host.
pub(crate) fn advance_ordered(slots:&[u8],host:&mut impl MovementHost)->Result<(),String>{
    let mut order=slots.to_vec();order.sort_unstable();
    if order.iter().any(|slot|*slot>=8)||order.windows(2).any(|pair|pair[0]==pair[1]){
        return Err("ordered movement requires distinct source slots0..7".into());
    }
    for slot in order{
        let Some(entry)=host.actor_state(slot)? else{continue};
        if entry.kind== -1{continue}
        //43B000 admission/null handling precedes38670's entry clamp.
        //Only the concrete move_actor service knows those actual owners.
        if host.move_actor(slot)?==MovementStep::Separate{
            let mut calls=0;
            separate_live(slot,&mut calls,host)?;
        }
        host.post_actor(slot)?;
    }
    Ok(())
}
///Direct38670 caller, without43B000's later66/4378B0 phase. Used by
///40D2C0 immediately after its dynamic47 allocation.
pub(crate) fn advance_actor_motion(slot:u8,host:&mut impl MovementHost)->Result<(),String>{
    if slot>=8{return Err("direct actor motion slot outside0..7".into())}
    if host.move_actor(slot)?==MovementStep::Separate{
        let mut calls=0;separate_live(slot,&mut calls,host)?;
    }
    Ok(())
}

/// Direct38950 boundary used by moving-vehicle contact AFTER its own4488F0.
/// No38670 decode/root/entry clamp and no43B000 post-actor trigger scan.
pub(crate) fn separate_actor_now(slot:u8,host:&mut impl MovementHost)->Result<(),String>{
    if slot>=8{return Err("direct actor separation slot outside0..7".into())}
    let mut calls=0;
    separate_live(slot,&mut calls,host)
}

fn separate_live(slot:u8,calls:&mut u8,host:&mut impl MovementHost)->Result<(),String>{
    use fighting_force_pc_core::pc_actor_separation::{self,NeighborEligibility,FallingEligibility};
    let Some(entry)=host.actor_state(slot)? else{return Ok(())};
    if entry.movement_blocked{return Ok(())}
    *calls=calls.wrapping_add(1);
    if *calls>5{return Ok(())}
    let mover_falling=pc_actor_separation::falling_contact_active(entry.action,entry.next_frame);
    for other in 0..8{
        //Source re-reads the mover's link on every neighbor iteration.
        let mover=host.actor_state(slot)?.ok_or("separation mover vanished during synchronous callback")?;
        let Some(neighbor)=host.actor_state(other)? else{continue};
        if !pc_actor_separation::neighbor_eligible(NeighborEligibility{mover_slot:slot,neighbor_slot:other,
            mover_link:mover.linked_slot,neighbor_kind:neighbor.kind,neighbor_death_age:neighbor.death_age,
            neighbor_action:neighbor.action}){continue}
        let spacing=pc_actor_separation::radius(mover.kind)?.max(pc_actor_separation::radius(neighbor.kind)?);
        let origin=host.position(slot)?;let current_neighbor=host.position(other)?;
        let first_distance=distance(origin,current_neighbor)?;
        if first_distance>=spacing{continue}
        let resolved_neighbor=if neighbor.movement_blocked{current_neighbor}else{
            host.resolve_map(other,separated_position(origin,current_neighbor,spacing,first_distance))?
        };
        //438C7F reloads kind after37CE0, but ESI still holds the entry action.
        let after_map=host.actor_state(other)?.ok_or("separation neighbor vanished during map callback")?;
        if !matches!(after_map.kind,17|51){
            //438CA2 null-bank branch skips correction AND recursion.
            if !after_map.bank_loaded{continue}
            if pc_actor_separation::falling_reaction_eligible(FallingEligibility{
                neighbor_slot:other,neighbor_kind:after_map.kind,cached_action:neighbor.action,
                current_action:after_map.action,linked_slot:after_map.linked_slot,
                bank_loaded:after_map.bank_loaded,fall_binding_present:after_map.fall_binding_present,mover_falling,
            }){
                host.falling_contact(slot,other)?;
            }
            //The callback may change canonical mover coordinates. The neighbor
            //proposal is still LOCAL here, not published before437A60.
            let current_mover=host.position(slot)?;
            let remaining=distance(resolved_neighbor,current_mover)?;
            if remaining<spacing{
                host.set_position(other,resolved_neighbor)?;
                let proposal=separated_position(resolved_neighbor,current_mover,spacing,remaining);
                let resolved=host.resolve_map(slot,proposal)?;
                host.set_position(slot,resolved)?;
            }
        }
        separate_live(other,calls,host)?;
    }
    Ok(())
}


