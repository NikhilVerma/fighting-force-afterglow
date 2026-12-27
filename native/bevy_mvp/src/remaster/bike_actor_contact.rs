//!435B30 incoming contact. Each source callback borrows the live ECS owner;
//!no actor row, alternate animation clock or deferred reaction is constructed.
use super::*;
///One shared live incoming-selection boundary; source435B30 has no mount override.
fn select_npc(world:&mut World,entity:Entity,slot:u16,owner:Entity,tick:u64)->Result<(),String>{
    incoming_npc_action::select(world,entity,slot,incoming_npc_action::Attribution::Actor(owner),tick).map(|_|())
}
fn select_actor(world:&mut World,entity:Entity,slot:u16,owner:Entity,tick:u64)->Result<(),String>{
    if world.get::<Player>(entity).is_none(){return select_npc(world,entity,slot,owner,tick)}
    world.resource_scope(|world,art:Mut<CharacterAssets>|{
        let mut q=world.query::<(&mut Fighter,&mut PlayerStride,&mut PlayerEquipment,&mut ActorContactHistory)>();
        let(mut fighter,mut stride,mut equipment,mut contacts)=q.get_mut(world,entity).map_err(|_|"435B30 player action owners missing")?;
        let action=stride.reaction.map_or(0x45,|r|r.clip.source_slot());
        if !vulkan_outgoing::player_selection_accepted(action,&stride,&art)?{return Ok(())}
        let clip=match slot{0x93=>hit_reaction::ReactionClip::FallRear,0x94=>hit_reaction::ReactionClip::FallFront,
            _=>return Err("435B30 player selection outside93/94".into())};
        fighter.attack=None;stride.moving=false;stride.turn_frame=None;stride.jump=None;
        equipment.held_action=None;equipment.animation=None;equipment.pending=None;contacts.clear();
        stride.reaction=Some(HitReaction{clip,owner_slot:None,frame:1,entered_tick:tick});Ok(())
    })
}
fn links(world:&World,slot:ActorSlot)->player_grapple::ActorPairLinks{
    let a=world.resource::<PlayerGrapple>().links(slot);let b=world.resource::<enemy_grab::EnemyGrab>().links(slot);
    player_grapple::ActorPairLinks{held_by:a.held_by.or(b.held_by),holding:a.holding.or(b.holding)}
}
pub(super) fn raw_action(world:&World,entity:Entity)->Result<i32,String>{
    if let Some(playback)=world.get::<ScriptedActorPlayback>(entity){return Ok(playback.action())}
    if let Some(playback)=world.get::<crate::source_action_playback::SourceActionPlayback>(entity){return Ok(playback.action())}
    if let Some(stride)=world.get::<PlayerStride>(entity){
        let owner = PlayerSlot::new(world.get::<ActorSlot>(entity).ok_or("435B30 player slot missing")?.0)?;
        return player_held_victim_action_for_owner(owner, *world.get::<CharacterId>(entity).ok_or("435B30 player identity missing")?,world.get::<Fighter>(entity).ok_or("435B30 player Fighter missing")?,stride,
            world.get::<PlayerEquipment>(entity).ok_or("435B30 player equipment missing")?,world.resource::<PlayerGrapple>(),
            world.resource::<CharacterAssets>(),world.resource::<WorldItems>());
    }
    Ok(npc_action_state::action_slot(world.get::<EnemyBrain>(entity).ok_or("435B30 NPC brain missing")?,
        world.get::<EnemyReaction>(entity),world.get::<EnemyStartupAction>(entity),world.get::<npc_action_state::PendingNpcReaction>(entity)))
}
pub(super) fn release_hands(world:&mut World,entity:Entity,cached_heading:u16)->Result<(),String>{
    let occupied=world.get::<EnemyEquipment>(entity).is_some_and(|e|e.right.is_some()||e.left.is_some())
        ||world.get::<PlayerEquipment>(entity).is_some_and(|e|e.right.is_some()||e.left.is_some());
    if !occupied{return Ok(())}
    let points = {
        let art = world.resource::<CharacterAssets>();
        let camera = world.resource::<CameraHeading>().pose();
        if let Some(cache) = world.get_resource::<cached_actor_geometry::ActorFrameGeometry>() {
            let slot = *world.get::<ActorSlot>(entity).ok_or("bike hand release victim slot missing")?;
            let view = cache.view(entity, slot);
            [view.joint(art, 3, camera)?, view.joint(art, 2, camera)?]
        } else {
            if world.contains_resource::<ordinary_actor_capability::ActorControllerPlan>() {
                return Err("bike source controller plan requires retained victim hand geometry".into());
            }
            // Legacy callers without the canonical frame pipeline may project
            // their actual decoded pose. Never use this after a planned frame.
            let pose = world.get::<SimulationPose>(entity).ok_or("435B30 held actor lacks cached pose")?;
            let body = world.get::<Body>(entity).ok_or("435B30 actor body missing")?;
            let character = *world.get::<CharacterId>(entity).ok_or("435B30 actor character missing")?;
            let elevation = world.get::<crate::actor_elevation::ActorElevation>(entity)
                .ok_or("bike legacy hand release lacks canonical elevation")?;
            let origin = [body.source_position.x, elevation.source_fixed(), body.source_position.z];
            [art.simulation_joint_point_fixed(character, pose, 3, origin, cached_heading, camera)?,
             art.simulation_joint_point_fixed(character, pose, 2, origin, cached_heading, camera)?]
        }
    };
    world.resource_scope(|world,mut items:Mut<WorldItems>|{
        if let Some(mut equipment)=world.get_mut::<EnemyEquipment>(entity){equipment.release_hands(&mut items,points[0],points[1])?;}
        else if let Some(mut equipment)=world.get_mut::<PlayerEquipment>(entity){equipment.release_hands(&mut items,points[0],points[1])?;}
        Ok(())
    })
}
fn publish(world:&mut World,entity:Entity){npc_action_state::PendingNpcReaction::publish(world,entity);}

fn contact(world:&mut World,bike:Entity,bike_slot:ActorSlot,position:FixedPoint,front:[i32;3],target:Entity,tick:u64)->Result<(),String>{
    let slot=*world.get::<ActorSlot>(target).ok_or("435B30 victim slot missing")?;
    let action=raw_action(world,target)?;
    let body=world.get::<Body>(target).ok_or("435B30 victim body missing")?;
    let fighter=world.get::<Fighter>(target).ok_or("435B30 victim Fighter missing")?;
    let brain=world.get::<EnemyBrain>(target);
    let candidate=BikeContactCandidate{actor_type:brain.map_or(0,|b|b.source_type),action,health:fighter.health as i16,
        pending_hit:brain.map_or(0,|b|b.spawn_grace_remaining as i16),owner_link:links(world,slot).held_by.map_or(-1,|s|s.0 as i8),
        x:body.source_position.x>>16,z:body.source_position.z>>16};
    if !pc_bike_contact::reaches(front[0]>>16,front[2]>>16,candidate){return Ok(())}
    if world.get::<Player>(target).is_some()&&world.resource::<DevStart>().god_mode{return Ok(())}
    let cached_heading=brain.map_or_else(||world.get::<PlayerHeading>(target).map_or(0,|h|h.index),|b|b.heading_index);
    let point=body.source_position;
    let damage=world.resource::<DamageRules>().unowned_impact(slot.0,fighter.stats,fighter.health,fighter.hit_total,100)?;
    {let mut fighter=world.get_mut::<Fighter>(target).unwrap();fighter.health=i32::from(damage.health);fighter.hit_total=damage.hit_total;fighter.last_damage_from=None;}
    world.resource_mut::<PlayerGrapple>().damage_holder_link(slot);
    //438DE0 acts on owner51. Its actual integrity is separate from Fighter.
    if slot.0>1{
        let integrity=world.get::<bike_integrity::BikeIntegrity>(bike).ok_or("435B30 bike owner integrity missing")?;
        if integrity.current_integrity()<1{return Err("435B30 dead bike owner438DE0 lifecycle is not joined".into())}
        world.get_mut::<npc_hit_feedback::NpcHitFeedback>(bike).ok_or("435B30 bike owner feedback missing")?.record_contact(slot);
    }
    let heading=fighting_force_pc_core::pc_collision_math::angle_and_distance(world.resource::<WorldCollision>().executable(),
        position.x>>16,position.z>>16,point.x>>16,point.z>>16)?.angle_index as u16^0x200;
    if let Some(mut h)=world.get_mut::<PlayerHeading>(target){let(_,desired)=h.contact_state();h.apply_contact(heading as i16,desired);}
    if let Some(mut b)=world.get_mut::<EnemyBrain>(target){b.heading_index=heading;}
    world.get_mut::<Fighter>(target).unwrap().facing=enemy_steering::facing(heading);
    release_hands(world,target,cached_heading)?;
    //435B30 clears an actual outgoing7A regardless of victim slot zero.
    if let Some(held)=links(world,slot).holding{
        if let Ok(owner) = PlayerSlot::new(slot.0) {
            if let Some(pair) = world.resource_mut::<PlayerGrapple>().active_for_mut(owner) { pair.attachment.clear_both(); }
        }
        else if let Some(pair)=world.resource_mut::<enemy_grab::EnemyGrab>().pair_for_holder_mut(slot).filter(|p|p.holder==slot){pair.attachment.clear_both();}
        else{return Err("435B30 outgoing pair has no canonical owner".into())}
        if action==0xa9{
            let held_entity={let mut q=world.query::<(Entity,&ActorSlot)>();q.iter(world).find(|(_,s)|**s==held).map(|(e,_)|e).ok_or("435B30 held victim actor missing")?};
            let result=select_actor(world,held_entity,0x94,bike,tick);publish(world,held_entity);result?;
        }
    }
    let result=select_actor(world,target,0x93,bike,tick);publish(world,target);result?;
    world.resource_mut::<Telemetry>().record_event(tick,"bike_contact",&format!("bike_slot={} victim_slot={} damage={} health={}",bike_slot.0,slot.0,damage.applied,damage.health));
    Ok(())
}

/// 42BBB0 compares distance in 16.16 coordinates. Ties keep the first PC
/// actor slot, independently of Bevy's query traversal order.
pub(super) fn target(
    moved: FixedPoint,
    players: impl Iterator<Item = (u8, FixedPoint, i32)>,
) -> Result<FixedPoint, String> {
    use fighting_force_pc_core::pc_collision_math::approximate_distance;
    let mut first = None;
    let mut best = None;
    for (slot, point, health) in players {
        if slot == 0 { first = Some(point); }
        if health <= 0 { continue; }
        let key = (approximate_distance(moved.x, moved.z, point.x, point.z), slot);
        if best.is_none_or(|(other, _)| key < other) { best = Some((key, point)); }
    }
    // With no living target the original writes -1 and dereferences the
    // adjacent row. Keep the previous solo fallback for the death interval.
    best.map(|(_, point)| point).or(first).ok_or_else(|| "Bike target requires player data".into())
}

///435CC0 tail after its live movement/selection/rider-seat writes. The point
///comes from the earlier27BC0 skeletal cache, never a projected motion clone.
pub(super) fn resolve_after_controller(world:&mut World,entity:Entity,front:[i32;3])->Result<(),String>{
    let Ok(actor)=world.get_entity(entity)else{return Ok(())};
    let animation=actor.get::<ScriptedActorPlayback>().ok_or("bike tail playback missing")?;
    if animation.action()!=0x115{return Ok(())}
    let slot=*actor.get::<ActorSlot>().ok_or("bike tail slot missing")?;
    let position=actor.get::<Body>().ok_or("bike tail body missing")?.source_position;
    let tick=world.resource::<StageRun>().ticks;
    let mut query=world.query_filtered::<(Entity,&ActorSlot),With<Fighter>>();
    let mut targets=query.iter(world).map(|(entity,slot)|(slot.0,entity)).collect::<Vec<_>>();targets.sort_unstable();
    for(_,target)in targets{
        if let Err(error)=contact(world,entity,slot,position,front,target,tick){publish(world,target);return Err(error)}
    }
    Ok(())
}

pub(super) fn resolve_bike_contacts(world:&mut World){
    let tick=world.resource::<StageRun>().ticks;
    let mut bike_query=world.query::<(Entity,&ActorSlot,&BikeActor)>();
    let mut bikes=bike_query.iter(world).map(|(e,s,_)|(s.0,e)).collect::<Vec<_>>();bikes.sort_unstable();
    for(_,entity)in bikes{
        let prepared=(||->Result<Option<(ActorSlot,FixedPoint,[i32;3])>,String>{
            let bike=world.get::<BikeActor>(entity).ok_or("bike owner disappeared")?;
            let animation=world.get::<ScriptedActorPlayback>(entity).ok_or("bike playback missing")?;
            if !bike.motion.linked()||animation.action()!=0x115{return Ok(None)}
            let cached_heading=bike.motion.heading();
            let body=world.get::<Body>(entity).unwrap();
            let moved=bike.motion.moved_position(body.source_position,world.resource::<MotionMath>());
            let front=world.resource::<CharacterAssets>().bike_cached_front_point_with_offset(animation.skeleton_angles(),animation.roots(),animation.local_forward_offset(),
                [body.source_position.x,0,body.source_position.z],cached_heading,world.resource::<CameraHeading>().pose())?;
            Ok(Some((*world.get::<ActorSlot>(entity).ok_or("bike slot missing")?,moved,front)))
        })();
        let(slot,position,front)=match prepared{Ok(Some(p))=>p,Ok(None)=>continue,Err(error)=>{error!("435B30 preparation: {error}");return;}};
        let mut q=world.query_filtered::<(Entity,&ActorSlot),With<Fighter>>();let mut targets=q.iter(world).map(|(e,s)|(s.0,e)).collect::<Vec<_>>();targets.sort_unstable();
        for(_,target)in targets{if let Err(error)=contact(world,entity,slot,position,front,target,tick){publish(world,target);error!("435B30 contact: {error}");return;}}
    }
}




