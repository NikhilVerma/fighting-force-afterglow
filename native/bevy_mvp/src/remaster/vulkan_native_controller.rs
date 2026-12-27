//! Native004032a0 orchestration. These references are the ECS owners; no
//! ActorState snapshot is copied back over synchronous service mutations.
use crate::actor_contact_history::ActorContactHistory;
use super::*;
use super::vulkan_life::LifeStep;
use crate::{source_action_playback::SourceActionPlayback,
    vulkan_planning::VulkanPlanningState,vulkan_runtime::VulkanRuntime};
use fighting_force_pc_core::{pc_vulkan_actions::{self,ActionHandler,Completion,TargetGeometry},
    pc_vulkan_controller::{AudioHost,update_engine_audio}};

pub(super) struct NativeActor<'a> {
    pub entity:Entity,
    pub slot:ActorSlot,
    pub character:CharacterId,
    pub fighter:&'a mut Fighter,
    pub body:&'a mut Body,
    pub brain:&'a mut EnemyBrain,
    pub playback:&'a mut SourceActionPlayback,
    pub runtime:&'a mut VulkanRuntime,
    pub contacts:&'a mut ActorContactHistory,
    pub planning:&'a mut VulkanPlanningState,
    pub equipment:&'a mut EnemyEquipment,
    /// Cached00427bc0 pose, before this callback's selections and end motion.
    pub pose:&'a SimulationPose,
}
pub(super) struct ControllerInputs<'a> {
    pub art:&'a CharacterAssets,
    pub executable:&'a [u8],
    pub tick:i32,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum TickStep { Life(LifeStep), Grace, DefensiveResponse, Action }

/// All world callbacks are synchronous and fallible. There are deliberately
/// no successful defaults for missing joint/ray/animation/action services.
/// A host owns one set of mutable resources (including LifeServices), not a
/// second ResMut combat/items/sounds alongside the lifecycle's copies.
/// Event callbacks must dispatch against the actor's CURRENT action; the
/// controller only snapshots event BITS, exactly like004032a0's local uVar2.
pub(super) trait NativeServices:AudioHost {
    fn close_contact(&mut self,actor:&mut NativeActor<'_>)->Result<(),String>;
    fn electrical_effect(&mut self,actor:&mut NativeActor<'_>)->Result<(),String>;
    fn life(&mut self,actor:&mut NativeActor<'_>)->Result<LifeStep,String>;
    fn plan(&mut self,actor:&mut NativeActor<'_>)->Result<(),String>;
    /// Source0042d970 wrapper, including aliases/sidestep locking. Must call
    /// central runtime selection and consume pending close attack immediately.
    fn request_action(&mut self,actor:&mut NativeActor<'_>,slot:u16)->Result<(),String>;
    fn joint_hit(&mut self,actor:&mut NativeActor<'_>,selector:u8)->Result<bool,String>;
    fn hit_feedback(&mut self,actor:&mut NativeActor<'_>)->Result<(),String>;
    fn secondary_hit(&mut self,actor:&mut NativeActor<'_>)->Result<bool,String>;
    fn random(&mut self)->u32;
    fn animation_event(&mut self,actor:&mut NativeActor<'_>)->Result<(),String>;
    fn defensive_response(&mut self,actor:&mut NativeActor<'_>)->Result<bool,String>;
    fn target_geometry(&mut self,actor:&mut NativeActor<'_>)->Result<TargetGeometry,String>;
    fn charge_target(&mut self,actor:&NativeActor<'_>)->Result<Option<(FixedPoint,ClaimMode)>,String>;
    fn volley(&mut self,actor:&mut NativeActor<'_>)->Result<(),String>;
}

pub(super) fn advance(
    actor:&mut NativeActor<'_>,input:ControllerInputs<'_>,host:&mut impl NativeServices,
)->Result<TickStep,String> {
    if actor.character!=CharacterId::Vulkan || actor.brain.source_type!=50 {
        return Err("dedicated Vulkan controller received another actor".into());
    }
    if actor.fighter.health>0 {host.close_contact(actor)?;}
    update_engine_audio(actor.playback.action(),&mut actor.runtime.audio,host);
    let contact_volume=if actor.runtime.flags&1!=0 {
        host.electrical_effect(actor)?;
        actor.runtime.flags&=!1;
        255
    } else {0};
    host.volume(actor.runtime.audio.contact,contact_volume);
    let life=host.life(actor)?;
    if life!=LifeStep::Alive {return Ok(TickStep::Life(life))}
    if actor.brain.spawn_grace_remaining>0 {
        if actor.playback.finished() {
            let slot=u16::try_from(actor.playback.action()).map_err(|_|"invalid Vulkan restart action")?;
            //Source grace calls0042d970 only after exhaustion; restarting the
            //same source slot then reaches00437a60 and resets both counters.
            host.request_action(actor,slot)?;
        }
        actor.brain.spawn_grace_remaining-=1;
        if actor.brain.spawn_grace_remaining==0 {host.plan(actor)?;}
        return Ok(TickStep::Grace);
    }
    //Selections during contact/grace precede this snapshot. Later selections
    //must not erase the remaining bits already captured for this callback.
    let events=u32::from(actor.playback.events());
    if events&0x800!=0 {actor.contacts.clear();}
    for selector in 1..=9 {
        if events&(1<<(selector-1))!=0 && host.joint_hit(actor,selector)? {
            host.hit_feedback(actor)?;
        }
    }
    if events&0x400!=0 && host.secondary_hit(actor)? {
        let sound=(host.random()&1) as i32+0x22;
        host.play(sound,255,0x1800);
    }
    if events&0x1000!=0 {
        host.animation_event(actor)?;
        //The callback may select an action, resetting this counter; source
        //increments that NEW counter afterwards, rather than a saved value.
        actor.runtime.event_count=actor.runtime.event_count.wrapping_add(1);
    }
    if host.defensive_response(actor)? {return Ok(TickStep::DefensiveResponse)}
    dispatch_action(actor,input,host)?;
    Ok(TickStep::Action)
}

fn dispatch_action(actor:&mut NativeActor<'_>,input:ControllerInputs<'_>,host:&mut impl NativeServices)->Result<(),String> {
    let slot=u16::try_from(actor.playback.action()).map_err(|_|"invalid Vulkan action")?;
    let handler=pc_vulkan_actions::handler_for_slot(slot)
        .ok_or_else(||format!("Vulkan action outside verified dispatch table: {slot:#x}"))?;
    match handler {
        ActionHandler::NoOp=>{},
        ActionHandler::Volley=>host.volley(actor)?,
        ActionHandler::MovingCharge=>{
            let target=host.charge_target(actor)?;
            if crate::vulkan_charge::advance(input.art,input.executable,actor.body,
                &mut actor.brain.heading_index,actor.playback,actor.runtime,actor.contacts,target)? {
                host.volume(actor.runtime.audio.charge,0);
            }
        },
        ActionHandler::HitRecovery=>if actor.playback.finished() {
            let effective=fighting_force_pc_core::pc_enemy_attack::effective_slot(
                actor.playback.action(),actor.planning.default_action,actor.planning.approach_action);
            match effective {
                0x39|0x3b=>host.request_action(actor,0x3c)?,
                0x3c=>host.request_action(actor,0x3a)?,
                0x3a=>host.plan(actor)?,
                _=>{},
            }
        },
        ActionHandler::Completion(behavior)=>match behavior {
            Completion::PlanWhenFinished=>if actor.playback.finished(){host.plan(actor)?;},
            Completion::ClearContactWhenFinished=>if actor.playback.finished(){actor.runtime.flags&=!1;},
            Completion::PlanNow=>host.plan(actor)?,
            Completion::AimBeforeVolley=>{
                let primary=matches!(actor.planning.target,Some(EnemyTarget::Player(_)))
                    && !actor.planning.secondary_claim;
                let aligned=if actor.planning.next_attack_at<=input.tick && primary {
                    let geometry=host.target_geometry(actor)?;
                    geometry.turn> -0x800 && geometry.turn<0x800 && geometry.distance<0x501
                } else {false};
                if actor.playback.finished(){host.request_action(actor,if aligned{0x10f}else{0x110})?;}
            },
            Completion::StartCharge=>if actor.playback.finished(){
                host.request_action(actor,0x112)?;host.play(0xbc,255,0x1000);
            },
            Completion::ContinueCharge=>if actor.playback.finished(){host.request_action(actor,0x113)?;},
        },
    }
    Ok(())
}


