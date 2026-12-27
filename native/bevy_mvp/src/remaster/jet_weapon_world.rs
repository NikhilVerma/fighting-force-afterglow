//!Concrete40DE60 join for Jet equipped fire. Every actual NPC slot remains in
//!the separate selector and impact scans, including the current shooter.
use crate::actor_contact_history::ActorContactHistory;
use super::*;
use super::{jet_world::JetWorld,jet_native_controller::{JetGroundActor,JetFrameServices},
    vulkan_outgoing::{self,OutgoingNpc,OutgoingPlayer,OutgoingServices,DedicatedNpcState}};
use fighting_force_pc_core::pc_item_projectile::Projectile;

pub(super) fn trace_ray(world:&mut JetWorld<'_,'_,'_,'_>,a:&mut JetGroundActor<'_>,
    s:&mut JetFrameServices<'_,'_>,projectile:Projectile)->Result<crate::vulkan_close_attack::RayResult,String>{
    let mut players=world.players.outgoing(world.life.grapple,world.life.enemy_grab,s.art,s.items)?;
    let active=world.collision.active_shapes(world.life.run.exit_barrier_open(),world.life.run.section==StageSection::GateOpened,
        world.props.iter().map(|p|(p.collision_order,p.collision_code)))?;
    let map_records=world.collision.projectile_records(&active);
    let owner=OutgoingNpc{elevation:world.owner_elevation,contacts:a.contacts,entity:a.entity,slot:a.slot,body:a.body,fighter:a.fighter,brain:a.brain,
        character:CharacterId::Jet,equipment:a.equipment,pose:Some(a.pose),reaction:None,startup:None,pending_reaction:None,
        dedicated:Some(DedicatedNpcState::Jet{playback:a.playback,counters:a.counters,runtime:a.runtime}),mounted:None,
        death:None,hit_feedback:Some(world.hit_feedback),pending_death:None};
    let mut victims:Vec<_>=world.npcs.iter_mut().map(|npc|OutgoingNpc{elevation:&mut *npc.elevation,contacts:&mut *npc.contacts,entity:npc.entity,slot:npc.slot,
        body:npc.body,fighter:&mut *npc.fighter,brain:&mut *npc.brain,character:npc.character,
        equipment:&mut *npc.equipment,pose:npc.pose,reaction:npc.reaction.as_deref_mut(),startup:npc.startup,pending_reaction:npc.pending_reaction.as_deref_mut(),
        dedicated:npc.dedicated.as_mut().map(DedicatedNpcState::reborrow),mounted:npc.mounted,
        death:npc.death.as_deref_mut(),hit_feedback:npc.hit_feedback.as_deref_mut(),
        pending_death:npc.pending_death.as_deref_mut()}).collect();
    let mut ray_world=vulkan_outgoing::OutgoingWorld{owner,npcs:&mut victims,players:&mut players,
        services:OutgoingServices{grapple:Some(world.life.grapple),frame_geometry:world.frame_geometry,art:s.art,exe:s.executable,rules:world.rules,camera:world.life.camera,
            items:s.items,effects:s.effects,combat:s.combat,sounds:s.sounds,god_mode:world.god_mode},
        camera:world.camera_heading,map_records,ray_candidates:world.ray_candidates,impact_candidates:world.impact_candidates,
        commands:world.life.commands,enemy_grab:world.life.enemy_grab,bikes:world.bikes,
        map:vulkan_outgoing::NativeMap{collision:world.collision,stage:world.stage,run:world.life.run,
            props:world.props,sequence_objects:world.sequence_objects.as_deref_mut()},tick:s.tick as u64};
    ray_world.trace_ray(projectile)
}

///434580 already selectedC0 before this40E290 call; ammunition was consumed
///by434040 when10E was selected. A miss retries -180 then+180 full-turn units.
pub(super) fn fire_pistol(world:&mut JetWorld<'_,'_,'_,'_>,a:&mut JetGroundActor<'_>,
    s:&mut JetFrameServices<'_,'_>)->Result<Vec<crate::vulkan_close_attack::RayResult>,String>{
    let slot=a.equipment.right.or(a.equipment.left).ok_or("Jet40E290 has no source hand alias")?;
    let model=s.items.slots.get(slot).ok_or("Jet pistol hand alias outside pool")?.model_id;
    if model<0{return Err("Jet pistol alias points at a free item".into())}
    if model==0x1f8{s.sounds.push(0x1c,255,0x1500);}else{s.sounds.push(0x19,255,0x1800);}
    s.sounds.push(0x13,0x80,0x2000);
    let point=world.cached_joint(a,s.art,3)?;
    let model=if(0x1f3..=0x1f9).contains(&model){model}else{499};
    let heading=a.brain.heading_index.wrapping_shl(5);let mut attempts=Vec::with_capacity(3);
    for offset in [0u16,0xfe80,0x180]{
        //Source rereads live actor X/Z before each miss continuation.
        let p=Projectile{model,x:a.body.source_position.x,y:point[1],z:a.body.source_position.z,
            heading:heading.wrapping_add(offset),owner:i16::from(a.slot.0)};
        let result=trace_ray(world,a,s,p)?;let hit=result.hit;attempts.push(result);if hit{break}
    }Ok(attempts)
}
