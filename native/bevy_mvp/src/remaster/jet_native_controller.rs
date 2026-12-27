//! Direct native4031C0/433780 composition. Ground and flight owners are
//! separate ECS references so synchronous selection/planning cannot overwrite
//! live counters through an ActorState copy.
use crate::actor_contact_history::ActorContactHistory;
use super::*;
use crate::{character_visual::JetThrusterTransform,source_action_playback::SourceActionPlayback,
    jet_ground_movement::{self,JetActionState,JetMovementState}};
use fighting_force_pc_core::{pc_jet_flight::{self,FlightHost,ThrustHost,FlightTarget,JetMotion},
    pc_vehicle_audio::{self,ListenerPose,VehicleAudioCommand},pc_combat_audio};

#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct JetFlightState {#[serde(with="checkpoint::FlightValue")] pub flight:pc_jet_flight::JetFlight}
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JetRuntime {pub flags:u32,pub joint_mask:u32,pub death_age:i8,pub defense_ready_at:i32,pub double_swing_requested:bool}

pub(super) struct JetGroundActor<'a> {
    pub entity:Entity,pub slot:ActorSlot,pub fighter:&'a mut Fighter,pub body:&'a mut Body,
    pub brain:&'a mut EnemyBrain,pub equipment:&'a mut EnemyEquipment,
    pub playback:&'a mut SourceActionPlayback,pub counters:&'a mut JetActionState,pub contacts:&'a mut ActorContactHistory,
    pub planning:&'a mut JetMovementState,pub runtime:&'a mut JetRuntime,pub pose:&'a SimulationPose,
}
pub(super) struct JetActor<'a> {pub ground:JetGroundActor<'a>,pub flight:&'a mut JetFlightState}
pub(super) struct JetFrameServices<'a,'pose> {
    pub art:&'a CharacterAssets,pub executable:&'a [u8],pub items:&'a mut WorldItems,
    pub effects:&'a mut WorldEffects,pub combat:&'a mut CombatDirector,pub sounds:&'a mut SoundCueQueue,
    pub audio:&'a mut super::vulkan_bootstrap::SharedStageAudio,
    pub cached_thrusters:&'a JetThrusterTransform<'pose>,pub listener:ListenerPose,pub tick:i32,
}
/// Shared ordinary services are mandatory real native joins. Type48's MVS
/// includes grabs and strikes; Vulkan's unreachable-grab exemption cannot be
/// used here. No successful no-op/default exists for an unjoined callback.
pub(super) trait OrdinaryWorld {
    fn begin_death(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn retire(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn grace(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn held_victim(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn joint_hit(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,joint:u8)->Result<bool,String>;
    fn secondary_hit(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<bool,String>;
    fn animation_event(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn defend(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<bool,String>;
    fn ground_plan(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn shared_action(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn flight_target(&mut self,a:&JetGroundActor<'_>,s:&JetFrameServices<'_,'_>)->Result<FlightTarget,String>;
}
struct FlightServices<'a,'actor,'resource,'pose,W> {
    actor:&'a mut JetGroundActor<'actor>,services:&'a mut JetFrameServices<'resource,'pose>,
    world:&'a mut W,thruster_length:i32,
}
impl<W:OrdinaryWorld> FlightHost for FlightServices<'_,'_,'_,'_,W> {
    type Error=String;
    fn action(&self)->i32{self.actor.playback.action()}
    fn finished(&self)->bool{self.actor.playback.finished()}
    fn select(&mut self,slot:u16)->Result<(),String>{
        jet_ground_movement::request_action(self.services.art,self.services.items,self.actor.equipment,
            self.actor.planning,self.actor.playback,self.actor.counters,self.actor.contacts,self.services.tick,i32::from(slot))?;Ok(())
    }
    fn ground_plan(&mut self)->Result<(),String>{self.world.ground_plan(self.actor,self.services)}
}
impl<W:OrdinaryWorld> ThrustHost for FlightServices<'_,'_,'_,'_,W> {
    fn events(&self)->u32{self.actor.playback.events().into()}
    fn flags(&self)->u32{self.actor.runtime.flags}
    fn sample_thrusters(&mut self,span:i32)->Result<[pc_jet_flight::JetTrail;2],String>{
        self.services.cached_thrusters.points(span,self.thruster_length)
    }
    fn trail(&mut self,model:i32,trail:pc_jet_flight::JetTrail)->Result<(),String>{
        self.services.effects.source_charge_trail(fighting_force_pc_core::pc_charge_trail::Trail{
            model,position:trail.position,delta:trail.delta},self.services.combat)?;Ok(())
    }
    fn sound(&mut self,id:i32,volume:i32,pitch:i32){self.services.sounds.push(id,volume,pitch)}
    fn jump_event(&mut self)->Result<(),String>{
        //410200 only forwards to408FD0; type48 consumes one pitch word.
        let word=self.services.combat.shared_random_word();
        self.services.sounds.push(0xc6,255,0x1800-(word&255) as i32);Ok(())
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum JetTickStep { Dead, Grace, DefensiveResponse, Action }

pub(super) fn advance(a:&mut JetActor<'_>,s:&mut JetFrameServices<'_,'_>,world:&mut impl OrdinaryWorld)
    ->Result<JetTickStep,String>{
    if a.ground.brain.source_type!=48{return Err("Jet controller received another actor type".into())}
    //4031C0 stores shared intensity before spatial gain/pan and issues
    //channel update before pitch, then calls ordinary433780.
    let mix=pc_jet_flight::engine_mix(&mut s.audio.audio.intensity,a.ground.playback.action(),||{
        pc_vehicle_audio::spatialize_vehicle_loop(s.executable,s.listener,
            a.ground.body.source_position.x,a.ground.body.source_position.z).map(|(gain,pan)|(gain as i32,pan as i32))
    })?;
    s.sounds.push_vehicle_command(VehicleAudioCommand::UpdateChannel{handle:s.audio.audio.engine,
        volume:mix.gain as u32,pan:mix.pan as u32});
    s.sounds.set_frequency(s.audio.audio.engine,mix.frequency);
    //Type48 idle trails precede every death/grace/paired/ordinary branch.
    if a.ground.runtime.flags&2==0 {
        for point in s.cached_thrusters.points(0,a.flight.flight.thruster_length)? {
            s.effects.source_charge_trail(fighting_force_pc_core::pc_charge_trail::Trail{
                model:0x36b,position:point.position,delta:point.delta},s.combat)?;
        }
    }
    if a.ground.runtime.death_age!=0 {
        a.ground.runtime.death_age=a.ground.runtime.death_age.wrapping_add(1);
        if a.ground.runtime.death_age>60 {world.retire(&mut a.ground,s)?;}
        //Unlike Vulkan, ordinary corpses still dispatch their1000 event,
        //including after removal/drop and their live action/counter writes.
        if a.ground.playback.events()&0x1000!=0 {
            world.animation_event(&mut a.ground,s)?;
            a.ground.counters.event_count=a.ground.counters.event_count.wrapping_add(1);
        }
        return Ok(JetTickStep::Dead);
    }
    if a.ground.fighter.health<=0 {world.begin_death(&mut a.ground,s)?;return Ok(JetTickStep::Dead)}
    if a.ground.brain.spawn_grace_remaining>0 {world.grace(&mut a.ground,s)?;return Ok(JetTickStep::Grace)}
    world.held_victim(&mut a.ground,s)?;
    let events=u32::from(a.ground.playback.events());
    if events&0x800!=0 {a.ground.contacts.clear();}
    for joint in 1..=9 {
        if events&(1<<(joint-1))!=0 && world.joint_hit(&mut a.ground,s,joint)? {
            let request=pc_combat_audio::actor_contact_voice(a.ground.brain.source_type,||s.combat.shared_random_word());
            s.sounds.push(request.id as i32,request.volume as i32,request.pitch as i32);
        }
    }
    if events&0x400!=0 && world.secondary_hit(&mut a.ground,s)? {
        let word=s.combat.shared_random_word();s.sounds.push((word&1) as i32+0x22,255,0x1800);
    }
    if events&0x1000!=0 {
        world.animation_event(&mut a.ground,s)?;
        a.ground.counters.event_count=a.ground.counters.event_count.wrapping_add(1);
    }
    if events&0x4000!=0 {
        let request=pc_combat_audio::enemy_step_sound(48,s.combat.shared_random_word());
        s.sounds.push(request.id as i32,request.volume as i32,request.pitch as i32);
    }
    if world.defend(&mut a.ground,s)? {return Ok(JetTickStep::DefensiveResponse)}
    dispatch_action(a,s,world)?;
    Ok(JetTickStep::Action)
}
fn dispatch_action(a:&mut JetActor<'_>,s:&mut JetFrameServices<'_,'_>,world:&mut impl OrdinaryWorld)->Result<(),String>{
    let slot=a.ground.playback.action();
    if !(0..=0x120).contains(&slot){return Err("Jet action outside initialized source table".into())}
    let target=if matches!(slot,0xfe..=0x103|0x10a){
        let accepted=matches!(a.ground.brain.target,Some(EnemyTarget::Item(_)))
            || (matches!(a.ground.brain.target,Some(EnemyTarget::Player(_)))
                && a.ground.brain.claim==ClaimMode::Primary);
        Some(if accepted{world.flight_target(&a.ground,s)?}else{FlightTarget::None})
    }else{None};
    if let Some(target)=target {
        let mut motion=JetMotion{position:[a.ground.body.source_position.x,a.ground.body.source_position.z],heading:a.ground.brain.heading_index};
        let distance=pc_jet_flight::steer(s.executable,&mut a.flight.flight,&mut motion,target)?;
        a.ground.body.source_position=FixedPoint{x:motion.position[0],z:motion.position[1]};
        a.ground.body.position=a.ground.body.source_position.world();a.ground.brain.heading_index=motion.heading;
        a.ground.fighter.facing=enemy_steering::facing(motion.heading);
        let mut host=FlightServices{actor:&mut a.ground,services:s,world,thruster_length:a.flight.flight.thruster_length};
        return pc_jet_flight::flight_action(&mut a.flight.flight,host.services.tick,distance,&mut host);
    }
    let mut host=FlightServices{actor:&mut a.ground,services:s,world,thruster_length:a.flight.flight.thruster_length};
    match slot {
        0x10b=>pc_jet_flight::takeoff(&mut a.flight.flight,host.services.tick,&mut host),
        //Burst only asks for fixed spans28000/18000, so the host's captured
        //length is not a stale zero-span read after flight changes its length.
        0x1f=>pc_jet_flight::burst(&mut a.flight.flight,&mut host),
        _=>host.world.shared_action(host.actor,host.services),
    }
}



#[path="jet_checkpoint.rs"]
mod checkpoint;
