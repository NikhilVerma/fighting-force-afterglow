//! Canonical ECS host for0043B000/438670/438950. The worklist stores identities
//! only; every algorithm read reborrows the actual component/resource owners.
use crate::game::PlayerPosesBeforeUpdate;
use super::*;
use super::fighter_separation::{MovementHost,MovementStep,SeparationActorState};
use bevy::ecs::system::{RunSystemOnce,SystemState};
use crate::source_action_playback::SourceActionPlayback;

struct NativeMovementHost<'a>{
    world:&'a mut World,
    combat:Option<&'a mut CombatDirector>,
    identities:Vec<(u8,Entity)>,
    tick:u64,
    dt:f32,
}
impl NativeMovementHost<'_>{
    fn entity(&self,slot:u8)->Result<Entity,String>{
        self.identities.iter().find(|(s,_)|*s==slot).map(|(_,entity)|*entity)
            .filter(|entity|self.world.get_entity(*entity).is_ok())
            .ok_or_else(||format!("ordered motion actor slot{slot} is absent"))
    }
    fn action_clock(&self,entity:Entity)->Result<(i32,i32),String>{read_action_clock(self.world,entity,self.tick)}
}
pub(super) fn read_action_clock(world:&World,entity:Entity,tick:u64)->Result<(i32,i32),String>{
    if let Some(pending)=world.get::<player_action_completion::PlayerActionCompletion>(entity).and_then(|completion|completion.pending){
        return Ok((pending.source_slot(),-1));
    }
    read_natural_action_clock(world,entity,tick)
}
fn read_natural_action_clock(world:&World,entity:Entity,tick:u64)->Result<(i32,i32),String>{
        let actor=world.entity(entity);
        if let Some(vehicle)=actor.get::<VehicleBrain>(){return Ok(vehicle.motion.source_action_clock())}
        let art=world.resource::<CharacterAssets>();
        let character=*actor.get::<CharacterId>().ok_or("ordered motion character absent")?;
        if let Some(playback)=actor.get::<scripted_movement_owner::ScriptedActorPlayback>(){
            return Ok((playback.action(),playback.next_frame()));
        }
        if let Some(playback)=actor.get::<SourceActionPlayback>(){
            return Ok((playback.action(),playback.next_frame()));
        }
        let clock=|action:i32,cursor:usize|->Result<(i32,i32),String>{
            let clip=art.bound_action_clip(character,u16::try_from(action).map_err(|_|"negative motion action")?);
            let Some(clip)=clip else{
                return Err(format!("{character:?} ordinary action{action:x} has no authoritative null-binding next-frame owner; source43B000 prepass is not joined"))
            };
            Ok((action,if cursor>=clip.frames.len(){-1}else{cursor as i32}))
        };
        if let Some(brain)=actor.get::<EnemyBrain>(){
            let pending=actor.get::<npc_action_state::PendingNpcReaction>();
            if let Some(reaction)=pending.and_then(|p|p.new_reaction.as_ref()){
                return Ok((reaction.clip.source_slot(),reaction.progress.source_next_frame(
                    art.bound_action_clip(character,reaction.clip.source_slot() as u16).map(|clip|clip.frames.len()))?));
            }
            if !pending.is_some_and(|p|p.startup_cleared)
                &&let Some(startup)=actor.get::<EnemyStartupAction>(){
                return clock(i32::from(startup.slot),startup.next_frame);
            }
            if let Some(reaction)=actor.get::<EnemyReaction>(){
                return Ok((reaction.clip.source_slot(),reaction.progress.source_next_frame(
                    art.bound_action_clip(character,reaction.clip.source_slot() as u16).map(|clip|clip.frames.len()))?));
            }
            if let Some(pair)=world.resource::<enemy_grab::EnemyGrab>().pair_for_holder(*actor.get::<ActorSlot>().ok_or("pair holder slot absent")?){
                let slot=*actor.get::<ActorSlot>().ok_or("pair slot absent")?;
                if let Some(action)=if slot==pair.holder{pair.holder_action}else{None}{
                    return clock(i32::from(action.slot),action.frame);
                }
            }
            let slot=actor.get::<ActorSlot>().ok_or("NPC motion slot absent")?;
            let grapple=world.resource::<PlayerGrapple>();
            if let Some(pair)=grapple.released.get(&slot.0){
                return clock(i32::from(pair.kind.victim_slot()),tick.saturating_sub(pair.selected_tick) as usize);
            }
            if let Some(pair)=grapple.victim_pair(*slot).filter(|pair|pair.attachment.victim_is_held()){
                //Pair state owns its selected action, not stale brain idle.
                if !matches!(pair.phase,GrapplePhase::RearRelease{..}){
                    return clock(0xab,tick.saturating_sub(pair.selected_tick) as usize);
                }
            }
            if let Some(pickup)=brain.pickup{return clock(i32::from(pickup.source_slot()),pickup.frame)}
            if let Some(attack)=actor.get::<Fighter>().and_then(|f|f.attack){
                let slot=if let Some(slot)=attack.suit_strike{i32::from(slot)}else{match attack.clip{AttackClip::SourceSlot(slot)|AttackClip::SelectedHold(slot)=>i32::from(slot),
                    AttackClip::Named(name)=>art.contact_clip_slot(character,name)?}};
                return clock(slot,usize::from(attack.frame));
            }
            if let Some(phase)=brain.weapon_phase{
                let (name,frame)=phase.clip_and_frame();
                let slot=match phase{enemy_fire::WeaponPhase::Immediate{slot,..}=>i32::from(slot),
                    _=>art.contact_clip_slot(character,name)?};
                return clock(slot,frame)
            }
            if let Some(frame)=brain.birth_frame{return clock(0xe9,usize::from(frame))}
            let slot=match brain.motion{
                EnemyMotion::Stand=>brain.idle_clip.slot(),EnemyMotion::Walk=>0x52,EnemyMotion::Run=>0x57,
                EnemyMotion::StepBack=>0x67,EnemyMotion::StepRight=>0x6c,EnemyMotion::StepLeft=>0x71,
                EnemyMotion::BlockIn=>0x39,EnemyMotion::BlockOut=>0x3a,EnemyMotion::BlockHit=>0x3b,EnemyMotion::BlockHold=>0x3c,
                EnemyMotion::CounterAttack=>0xe6,EnemyMotion::CounterGrab=>0xe7,EnemyMotion::CounterKick=>0xe8,
            };
            return clock(slot,brain.motion_frame);
        }
        let fighter=actor.get::<Fighter>().ok_or("ordered player fighter absent")?;
        let stride=actor.get::<PlayerStride>().ok_or("ordered player stride absent")?;
        let equipment=actor.get::<PlayerEquipment>().ok_or("ordered player equipment absent")?;
        let grapple=world.resource::<PlayerGrapple>();
        let items=world.resource::<WorldItems>();
        let owner=PlayerSlot::new(actor.get::<ActorSlot>().ok_or("ordered player slot absent")?.0)
            .map_err(str::to_string)?;
        let action=player_held_victim_action_for_owner(owner,*actor.get::<CharacterId>().ok_or("ordered player identity absent")?,fighter,stride,equipment,grapple,art,items)?;
        //A newly accepted hit supersedes dormant paired pose state, matching
        //the existing player action and visible-pose readers.
        if let Some(reaction)=stride.reaction{return clock(reaction.clip.source_slot(),reaction.frame)}
        if let Some(pair)=world.resource::<enemy_grab::EnemyGrab>().pair_for_victim(crate::game::PlayerSlot::new(actor.get::<ActorSlot>().ok_or("pair victim slot absent")?.0)?){
            if let Some(action)=pair.victim_action{
                let cursor=if player_defeat_motion::selected_this_tick(&action,tick){0}else{action.frame};
                return clock(i32::from(action.slot),cursor)
            }
        }
        let cursor=if let Some(wrench)=equipment.wrench{wrench.frame}
            else if let Some(reaction)=stride.reaction{reaction.frame}
            else if let Some(pickup)=equipment.animation{pickup.frame}
            else if let Some(held)=equipment.held_action{held.frame}
            else if let Some(attack)=fighter.attack{usize::from(attack.frame)}
            else if let Some(jump)=stride.jump{jump.frame}
            else if let Some(turn)=stride.turn_frame{turn}
            else if stride.moving{stride.frame}else{stride.stand_frame.unwrap_or(0)};
        clock(action,cursor)
    }
fn read_separation_state(world:&World,entity:Entity,tick:u64)->Result<Option<SeparationActorState>,String>{

        let Some(active)=super::actor_presence::entity(world,entity)?else{return Ok(None)};
        let Ok(actor)=world.get_entity(entity)else{return Ok(None)};
        if let Some(vehicle)=actor.get::<VehicleBrain>(){
            let(action,next_frame)=vehicle.motion.source_action_clock();
            return Ok(Some(SeparationActorState{kind:17,action,next_frame,linked_slot:None,
                death_age:actor.get::<EnemyDeath>().map_or(0,|d|d.counter as i8),
                movement_blocked:actor.get::<EnemyBrain>().is_some_and(|b|b.spawn_grace_remaining!=0),bank_loaded:false,fall_binding_present:false}));
        }
        let character=*actor.get::<CharacterId>().ok_or("movement actor has no character")?;
        let blocked=actor.get::<EnemyBrain>().is_some_and(|brain|brain.spawn_grace_remaining!=0)
            ||actor.get::<crate::player_contact_grace::PlayerContactGrace>().is_some_and(|grace|grace.is_active());
        let death_age=actor.get::<EnemyDeath>().map_or(0,|death|death.counter as i8);
        let death_age=actor.get::<crate::vulkan_runtime::VulkanRuntime>().map_or(death_age,|runtime|runtime.death_age);
        let death_age=actor.get::<jet_native_controller::JetRuntime>().map_or(death_age,|runtime|runtime.death_age);
        let death_age=if actor.contains::<Player>(){
            let owner=PlayerSlot::new(active.slot.0)?;
            world.resource::<PlayerLives>().get(owner).source_death_age() as i8
        }else{death_age};
        //38950 reads the reciprocal mount (+58). Grapple held-by/holding
        //(+78/+7A) are different relationships and must not populate it.
        let mut linked_slot=None;
        let mount_cleared=actor.get::<npc_action_state::PendingNpcReaction>().is_some_and(|p|p.mounted_cleared);
        if !mount_cleared&&let Some(rider)=actor.get::<MountedRider>(){linked_slot=Some(rider.bike_slot.0)}
        if let Some(bike)=actor.get::<BikeActor>().filter(|b|b.motion.linked()){linked_slot=Some(bike.rider_slot.0)}
        let (action,next_frame)=read_action_clock(world,entity,tick)?;
        let art=world.resource::<CharacterAssets>();
        Ok(Some(SeparationActorState{kind:active.kind,action,next_frame,linked_slot,death_age,
            movement_blocked:blocked,bank_loaded:art.source_bank_loaded(character),
            fall_binding_present:art.bound_action_clip(character,0x93).is_some()}))
    }
impl MovementHost for NativeMovementHost<'_>{
    fn actor_state(&mut self,slot:u8)->Result<Option<SeparationActorState>,String>{
        let Some(entity)=self.identities.iter().find(|(s,_)|*s==slot).map(|(_,e)|*e)else{return Ok(None)};
        read_separation_state(self.world,entity,self.tick)
    }
    fn position(&mut self,slot:u8)->Result<FixedPoint,String>{
        self.world.get::<Body>(self.entity(slot)?).map(|b|b.source_position).ok_or("motion Body absent".into())
    }
    fn set_position(&mut self,slot:u8,position:FixedPoint)->Result<(),String>{
        let entity=self.entity(slot)?;let mut body=self.world.get_mut::<Body>(entity).ok_or("motion Body absent")?;
        body.source_position=position;body.position=position.world();Ok(())
    }
    fn move_actor(&mut self,slot:u8)->Result<MovementStep,String>{
        if !super::actor_presence::active(self.world,self.entity(slot)?)?{return Ok(MovementStep::Done)}
        let entity=self.entity(slot)?;
        let player_owner=if self.world.get::<Player>(entity).is_some(){
            let owner=PlayerSlot::new(slot)?;
            if self.world.get::<ActorSlot>(entity)!=Some(&ActorSlot(slot)){return Err("late player entity/owner mismatch".into())}
            let character=*self.world.get::<CharacterId>(entity).ok_or("late player character absent")?;
            crate::character_pose::motion_for_pose_actor(self.world.get_resource::<MotionProfile>().ok_or("late player primary bank absent")?,
                self.world.get_resource::<crate::player_motion::SecondaryPlayerMotion>(),self.world.get_resource::<StageBlueprint>().map(|stage|&stage.stage_id),
                true,ActorSlot(slot),character).map_err(|error|format!("late player motion owner: {error:?}"))?;
            Some(owner)
        }else{None};
        if player_owner.is_some()&&self.world.get::<actor_carry_state::ActorCarryState>(entity).is_some_and(|state|state.ground_jump.is_some())
            &&self.action_clock(entity)?.0!=0x41 {
            //Clear superseded context even if reaction/death returns early below.
            self.world.get_mut::<actor_carry_state::ActorCarryState>(entity).unwrap().ground_jump=None;
        }
        if self.world.get::<VehicleBrain>(entity).is_some(){return Ok(MovementStep::Done)}
        let scripted=self.world.get::<scripted_movement_owner::ScriptedActorPlayback>(entity).is_some();
        if self.world.get::<MountedRider>(entity).is_some()&&!scripted{return Err("mounted rider lacks its authoritative scripted playback".into())}
        if self.world.get::<Stage13Drop>(entity).is_some_and(|drop|drop.phase==DropPhase::Falling){return Ok(MovementStep::Done)}
        let held_player=player_owner.is_some_and(|owner|self.world.resource::<enemy_grab::EnemyGrab>().pair_for_victim(owner).is_some_and(|pair|pair.attachment.victim_is_held()));
        let dedicated=self.world.get::<SourceActionPlayback>(entity).is_some();
        if dedicated&&scripted{return Err("actor has two authoritative playback owners".into())}
        let grapple=self.world.resource::<PlayerGrapple>();
        let held_generic=!dedicated&&(held_player||(grapple.controls_enemy(ActorSlot(slot))&&!grapple.releases_to_world_motion(ActorSlot(slot))));
        if !scripted&&!dedicated{
            let mut query=self.world.query::<(Option<&mut EnemyReaction>,Option<&EnemyStartupAction>,&mut npc_action_state::PendingNpcReaction)>();
            if let Ok((reaction,startup,mut pending))=query.get_mut(self.world,entity){
                if npc_action_state::late_null_prepass(reaction.map(|r|r.into_inner()),startup,&mut pending)?{
                    return Ok(MovementStep::Done)
                }
            }
        }
        if scripted{
            let null=self.world.resource_scope(|world,art:Mut<CharacterAssets>|{
                world.get_mut::<scripted_movement_owner::ScriptedActorPlayback>(entity).ok_or("scripted playback absent")?.finish_null_binding(&art)
            })?;
            if null||self.world.get::<scripted_movement_owner::ScriptedActorPlayback>(entity).unwrap().finished(){return Ok(MovementStep::Done)}
        }else if dedicated{
            let action=self.world.get::<SourceActionPlayback>(entity).unwrap().action();
            let character=*self.world.get::<CharacterId>(entity).ok_or("dedicated character absent")?;
            let null=self.world.resource::<CharacterAssets>().bound_action_clip(character,u16::try_from(action).map_err(|_|"negative dedicated action")?).is_none();
            if null{
                self.world.resource_scope(|world,art:Mut<CharacterAssets>|{
                    world.get_mut::<SourceActionPlayback>(entity).ok_or("dedicated playback absent")?.advance(&art,character)
                })?;
                return Ok(MovementStep::Done)
            }
            if self.world.get::<SourceActionPlayback>(entity).unwrap().finished(){return Ok(MovementStep::Done)}
        }else{
            let state=self.actor_state(slot)?.ok_or("ordinary movement owner absent")?;
            if state.kind==17||state.next_frame == -1{return Ok(MovementStep::Done)}
        }
        //38695..386D4 is INSIDE38670, after43B000's null/finished/kind17
        //admission and before decode/carry/+50 movement gates.
        let mut current=self.position(slot)?;
        let stage=self.world.resource::<WorldCollision>().stage_id().campaign_index().ok_or("movement stage absent")? as i32;
        current.x=fighting_force_pc_core::pc_movement::source_entry_x(stage,current.x);
        self.set_position(slot,current)?;
        let paired=player_owner.and_then(|owner|self.world.resource::<enemy_grab::EnemyGrab>().pair_for_victim(owner)).and_then(|p|p.victim_action);
        let local_pair=player_owner.is_some()&&self.world.get::<PlayerStride>(entity).is_some_and(|s|s.reaction.is_none())
            && paired.is_some_and(|a|self.world.resource::<CharacterAssets>().action_metadata(a.slot).is_ok_and(|f|f&1!=0));
        if held_generic&&!scripted&&!local_pair{return Ok(MovementStep::Done)}
        if scripted{
            let actor=self.world.entity(entity);
            let playback=actor.get::<scripted_movement_owner::ScriptedActorPlayback>().unwrap();
            let stage=self.world.resource::<WorldCollision>().stage_id().campaign_index().ok_or("scripted stage absent")? as i32;
            if playback.source_identity().1!=stage{return Err("scripted motion stage identity mismatch".into())}
            let heading=actor.get::<BikeActor>().map(|bike|bike.motion.heading())
                .or_else(||actor.get::<EnemyBrain>().map(|brain|brain.heading_index)).ok_or("scripted source heading absent")?;
            let grace=actor.get::<EnemyBrain>().map_or(0,|brain|brain.spawn_grace_remaining);
            //Mounting is reciprocal+58; it is not a +78 carried/grab gate.
            let held_by=self.world.resource::<PlayerGrapple>().links(ActorSlot(slot)).held_by;
            let exe=self.world.resource::<WorldCollision>().executable_handle();
            let(step,proposal)=self.world.resource_scope(|world,art:Mut<CharacterAssets>|{
                let mut animation=world.get_mut::<scripted_movement_owner::ScriptedActorPlayback>(entity).ok_or("scripted playback absent")?;
                scripted_movement_owner::prepare_late_motion(&art,&exe,current,&mut animation,
                    crate::dedicated_actor_motion::MotionInputs{heading:heading as i16,spawn_grace_remaining:grace,held_by})
            })?;
            if let Some(proposal)=proposal{
                let resolved=if step.map_pass{self.resolve_map(slot,proposal)?}else{proposal};self.set_position(slot,resolved)?;
            }
            return Ok(if step.needs_separation{MovementStep::Separate}else{MovementStep::Done})
        }
        if dedicated{
            let actor=self.world.entity(entity);
            let identity=actor.get::<SourceActionPlayback>().unwrap().source_identity();
            let stage=self.world.resource::<WorldCollision>().stage_id().campaign_index().ok_or("dedicated stage absent")? as i32;
            let character=*actor.get::<CharacterId>().ok_or("dedicated character absent")?;
            if identity.1!=stage || CharacterId::from_pc_actor_type(identity.0 as u16)!=Some(character){
                return Err("dedicated later-motion actor/bank/stage identity mismatch".into())
            }
            let heading=actor.get::<PlayerHeading>().map(|h|h.index).or_else(||actor.get::<EnemyBrain>().map(|b|b.heading_index))
                .ok_or("dedicated source heading absent")?;
            let grace=actor.get::<EnemyBrain>().map_or(0,|b|b.spawn_grace_remaining);
            let held_by=self.world.resource::<PlayerGrapple>().links(ActorSlot(slot)).held_by;
            let executable=self.world.resource::<WorldCollision>().executable_handle();
            let (step,proposal)=self.world.resource_scope(|world,art:Mut<CharacterAssets>|{
                let mut playback=world.get_mut::<SourceActionPlayback>(entity).ok_or("dedicated playback absent")?;
                crate::dedicated_actor_motion::prepare_motion(&art,&executable,current,&mut playback,
                    crate::dedicated_actor_motion::MotionInputs{heading:heading as i16,spawn_grace_remaining:grace,held_by})
            })?;
            if let Some(mut fighter)=self.world.get_mut::<Fighter>(entity){fighter.facing=enemy_steering::facing(heading)}
            if let Some(proposal)=proposal{
                let resolved=if step.map_pass{self.resolve_map(slot,proposal)?}else{proposal};self.set_position(slot,resolved)?;
            }
            return Ok(if step.needs_separation{MovementStep::Separate}else{MovementStep::Done})
        }
        if let Some(owner)=player_owner.filter(|owner|self.world.resource::<PlayerLives>().get(*owner).is_dying()||local_pair) {
            let character=*self.world.get::<CharacterId>(entity).ok_or("paired/dead player character absent")?;
            let heading=self.world.get::<PlayerHeading>(entity).ok_or("paired/dead player heading absent")?.index;
            let prior_lateral=self.world.resource::<PlayerPosesBeforeUpdate>().for_actor(ActorSlot(slot))?.carried_lateral;
            let tick=self.tick;
            let step=self.world.resource_scope(|world,art:Mut<CharacterAssets>|{
                world.resource_scope(|world,mut grab:Mut<enemy_grab::EnemyGrab>|{
                    let mut stride=world.get_mut::<PlayerStride>(entity).ok_or("paired/dead player stride absent")?;
                    if stride.reaction.is_none()&&let Some(pair)=grab.pair_for_victim_mut(owner){
                        let held=pair.attachment.victim_is_held();
                        if let Some(action)=pair.victim_action.as_mut(){return player_defeat_motion::prepare_pair(&art,character,heading,current,action,&mut stride.last_root,tick,prior_lateral,held)}
                    }
                    let proposal=player_defeat_motion::prepare(&art,character,heading,current,&mut stride)?;
                    Ok(player_defeat_motion::PairedMotion{needs_separation:proposal.is_some(),proposal})
                })
            })?;
            if let Some(proposal)=step.proposal {let resolved=self.resolve_map(slot,proposal)?;self.set_position(slot,resolved)?;}
            return Ok(if step.needs_separation{MovementStep::Separate}else{MovementStep::Done})
        }
        if player_owner.is_some() && self.world.get::<PlayerEquipment>(entity).is_some_and(|e|e.wrench.is_some()) {
            let velocity=self.world.get::<Body>(entity).ok_or("rail movement Body absent")?.velocity;
            let dt=self.dt;
            let mut state=SystemState::<(crate::character_pose::PoseMotionParams,
                Query<(&ActorSlot,&CharacterId,Has<Player>,&mut PlayerEquipment,&mut PlayerStride)>)>::new(self.world);
            let step={
                let(motion,mut query)=state.get_mut(self.world).map_err(|error|error.to_string())?;
                let(actor_slot,character,is_player,mut equipment,mut stride)=query.get_mut(entity).map_err(|error|error.to_string())?;
                let selected=motion.for_actor(is_player,*actor_slot,*character)
                    .map_err(|error|format!("rail late player motion: {error:?}"))?;
                rail_weapon::prepare_late_motion(&mut equipment,&mut stride,selected,current,velocity,dt)?
            };
            state.apply(self.world);
            return match step {
                rail_weapon::LateRailMotion::Moved(proposal)=>{self.set_position(slot,proposal)?;Ok(MovementStep::Separate)},
                rail_weapon::LateRailMotion::Finished=>Ok(MovementStep::Done),
                rail_weapon::LateRailMotion::NotRail=>Err("rail late owner disappeared inside exclusive movement".into()),
            };
        }
        let mut velocity=self.world.get::<Body>(entity).ok_or("common motion Body absent")?.velocity;
        if self.world.get::<StartupMotionApplied>(entity).is_some(){
            self.world.entity_mut(entity).remove::<StartupMotionApplied>();velocity=Vec2::ZERO;
        }else if let Some(reaction)=self.world.get::<PlayerStride>(entity).and_then(|s|s.reaction).filter(|r|r.entered_tick==self.tick-1){
            let character=*self.world.get::<CharacterId>(entity).ok_or("player reaction character absent")?;
            let actor_slot=*self.world.get::<ActorSlot>(entity).ok_or("player reaction slot absent")?;
            let is_player=self.world.get::<Player>(entity).is_some();
            let(entry,decoded)={
                let motion=crate::character_pose::motion_for_pose_actor(self.world.resource::<MotionProfile>(),
                    self.world.get_resource::<crate::player_motion::SecondaryPlayerMotion>(),
                    self.world.get_resource::<StageBlueprint>().map(|stage|&stage.stage_id),
                    is_player,actor_slot,character).map_err(|error|format!("reaction late player motion: {error:?}"))?;
                (motion.reaction_entry(reaction.clip),motion.reaction_steps(reaction.clip)[0])
            };
            let root=RootStep{lateral:self.world.resource::<PlayerPosesBeforeUpdate>().for_actor(ActorSlot(slot))?.carried_lateral,forward:entry.forward};
            let heading=self.world.get::<PlayerHeading>(entity).ok_or("player motion heading absent")?.index;
            velocity=self.world.resource::<MotionMath>().displacement(root,heading)/self.dt;
            self.world.get_mut::<PlayerStride>(entity).unwrap().last_root=decoded;
        }
        let delta=FixedPoint::from_world(velocity*self.dt);
        let proposal=FixedPoint{x:current.x.wrapping_add(delta.x),z:current.z.wrapping_add(delta.z)};
        let bypass=self.world.get::<EnemyBrain>(entity).is_some_and(|brain|brain.spawn_grace_remaining>0);
        let mut proposal=proposal;
        if player_owner.is_some() {
            let action=self.action_clock(entity)?.0;
            if action==0x41 {
                let arc=self.world.get::<actor_carry_state::ActorCarryState>(entity)
                    .and_then(|state|state.ground_jump).ok_or("JUMPS1 has no selected arc context")?;
                let frame=self.world.get::<Fighter>(entity).and_then(|fighter|fighter.attack)
                    .filter(|attack|matches!(attack.clip,AttackClip::Named("JUMPS1")))
                    .ok_or("JUMPS1 has no canonical attack clock")?.frame;
                let heading=self.world.get::<PlayerHeading>(entity).ok_or("JUMPS1 heading absent")?.index;
                let exe=self.world.resource::<WorldCollision>().executable_handle();
                //38670 decodes first: native frame0 represents source next1.
                if let Some(point)=arc.position_at(&exe,i32::from(frame)+1,heading)?{
                    proposal=FixedPoint{x:point[0],z:point[1]};
                    //44E750 writes actorXZ before37CE0 reads current coordinates.
                    //Still run ordinary map resolution with that actual source state.
                    self.set_position(slot,proposal)?;
                }
            } else if let Some(mut state)=self.world.get_mut::<actor_carry_state::ActorCarryState>(entity){
                //Incoming reactions/death supersede41 without a player request.
                state.ground_jump=None;
            }
        }
        let resolved=if bypass{proposal}else{self.resolve_map(slot,proposal)?};
        self.set_position(slot,resolved)?;Ok(MovementStep::Separate)
    }
    fn resolve_map(&mut self,slot:u8,proposal:FixedPoint)->Result<FixedPoint,String>{
        let current=self.position(slot)?;let exe=self.world.resource::<WorldCollision>().executable_handle();
        let mut map=LiveMap{host:self,slot};
        let resolved=fighting_force_pc_core::pc_collision::resolve_runtime_world(&exe,current.x,current.z,proposal.x,proposal.z,&mut map)?;
        Ok(FixedPoint{x:resolved.x_fixed_16_16,z:resolved.z_fixed_16_16})
    }
    fn post_actor(&mut self,slot:u8)->Result<(),String>{
        let entity=self.entity(slot)?;actor_region_trigger::post_slot(self.world,entity)
    }
    fn falling_contact(&mut self,source:u8,target:u8)->Result<(),String>{
        self.entity(source)?;let entity=self.entity(target)?;
        //438D04 draws once then selects; it neither reads nor writes81 and
        //does not need a live attacker. Shared selection publishes immediately.
        let word=if let Some(combat)=self.combat.as_deref_mut(){combat.shared_random_word()}else{self.world.resource_mut::<CombatDirector>().shared_random_word()};
        incoming_npc_action::select(self.world,entity,0x85+(word&3) as u16,
            incoming_npc_action::Attribution::PreserveSourceCredit,self.tick).map(|_|())
    }
}
struct LiveMap<'a,'w>{host:&'a mut NativeMovementHost<'w>,slot:u8}
impl fighting_force_pc_core::pc_collision::RuntimeCollisionWorld for LiveMap<'_,'_>{
    fn record_count(&self)->usize{self.host.world.resource::<WorldCollision>().source_collision_count()}
    fn record(&self,index:usize)->Result<fighting_force_pc_core::pc_collision::RuntimeShape,String>{
        let world=&*self.host.world;let collision=world.resource::<WorldCollision>();
        let override_gate=collision.object_order_for_record(index).and_then(|order|
            world.iter_entities().find_map(|e|e.get::<Prop>().filter(|p|p.collision_order==order).map(|p|p.collision_code)));
        let run=world.resource::<StageRun>();
        collision.runtime_record(index,run.exit_barrier_open(),run.section==StageSection::GateOpened,override_gate)
    }
    fn on_contact(&mut self,index:usize)->Result<(),String>{self.host.object_contact(self.slot,index)}
    fn fallback_position(&self)->Result<[i32;2],String>{
        let entity=self.host.entity(self.slot)?;let body=self.host.world.get::<Body>(entity).ok_or("live map fallback Body absent")?;
        Ok([body.source_position.x,body.source_position.z])
    }
}
impl NativeMovementHost<'_>{
    fn object_contact(&mut self,slot:u8,record:usize)->Result<(),String>{
        let entity=self.entity(slot)?;
        if !super::actor_presence::active(self.world,entity)?{return Ok(())}
        let action=self.action_clock(entity)?.0;
        if !matches!(action,0xb4..=0xbd|0x93|0x94|0x9a){return Ok(())}
        let contacts=self.world.get::<ActorContactHistory>(entity).ok_or("map actor contact owner absent")?;
        if contacts.motion_object_contacted(){return Ok(())}
        if self.world.resource::<WorldCollision>().callback_target(record).is_none(){return Ok(())}
        //The actual word is committed before dispatch, including empty map
        //callbacks. Never restore it after a nested accepted selection.
        self.world.get_mut::<ActorContactHistory>(entity).unwrap().mark_motion_object_contact();
        if let Some(combat)=self.combat.as_deref_mut(){
            native_map_contact::dispatch_movement_with_combat(self.world,entity,record,combat)?;
        }else{native_map_contact::dispatch_movement(self.world,entity,record)?;}
        Ok(())
    }
}

///40D2C0's immediate38670 call. Other allocated actors are neighbors only;
///they do not receive a late decode or43B000 post-actor scan here.
pub(super) fn try_move_actor_now(world:&mut World,entity:Entity)->Result<(),String>{
    if !super::actor_presence::active(world,entity)?{return Ok(())}
    let slot=world.get::<ActorSlot>(entity).ok_or("immediate motion ActorSlot absent")?.0;
    let mut identities=Vec::new();
    for actor in world.iter_entities(){
        if let(Some(slot),Some(_))=(actor.get::<ActorSlot>(),actor.get::<Body>()){
            if !super::actor_presence::active(world,actor.id())?{continue}
            identities.push((slot.0,actor.id()));
        }
    }
    let dt=world.get_resource::<Time<Fixed>>().ok_or("immediate motion fixed clock absent")?.delta_secs();
    let tick=world.get_resource::<StageRun>().ok_or("immediate motion stage clock absent")?.ticks+1;
    let mut host=NativeMovementHost{world,combat:None,identities,tick,dt};
    fighter_separation::advance_actor_motion(slot,&mut host)
}

///42C9D0 calls the SAME live37CE0 service, without38670/decode/separation.
pub(super) fn try_resolve_map_now(world:&mut World,entity:Entity,proposal:FixedPoint)->Result<FixedPoint,String>{
    let slot=world.get::<ActorSlot>(entity).ok_or("held map ActorSlot absent")?.0;
    let mut identities=Vec::new();
    for actor in world.iter_entities(){if let(Some(slot),Some(_))=(actor.get::<ActorSlot>(),actor.get::<Body>()){
        if super::actor_presence::active(world,actor.id())?{identities.push((slot.0,actor.id()));}
    }}
    let dt=world.resource::<Time<Fixed>>().delta_secs();let tick=world.resource::<StageRun>().ticks+1;
    NativeMovementHost{world,combat:None,identities,tick,dt}.resolve_map(slot,proposal)
}

///409210 calls38950 directly after its own decode. Borrow the SAME live
///separation/map/callback owner; never run38670 or its root displacement here.
pub(super) fn try_separate_actor_now(world:&mut World,entity:Entity)->Result<(),String>{
    world.resource_scope(|world,mut combat:Mut<CombatDirector>|try_separate_actor_with_combat(world,entity,&mut combat))
}
pub(super) fn try_separate_actor_with_combat(world:&mut World,entity:Entity,combat:&mut CombatDirector)->Result<(),String>{
    if !super::actor_presence::active(world,entity)?{return Ok(())}
    let slot=world.get::<ActorSlot>(entity).ok_or("immediate separation ActorSlot absent")?.0;
    let mut identities=Vec::new();for actor in world.iter_entities(){if let(Some(slot),Some(_))=(actor.get::<ActorSlot>(),actor.get::<Body>()){
        if super::actor_presence::active(world,actor.id())?{identities.push((slot.0,actor.id()));}
    }}
    let dt=world.get_resource::<Time<Fixed>>().ok_or("immediate separation fixed clock absent")?.delta_secs();
    let tick=world.get_resource::<StageRun>().ok_or("immediate separation stage clock absent")?.ticks+1;
    fighter_separation::separate_actor_now(slot,&mut NativeMovementHost{world,combat:Some(combat),identities,tick,dt})
}

///Fallible entry kept independently callable by bounded integration fixtures.
///The scheduled wrapper is installed only after all admitted callback owners
///have been joined; this module never falls back to queued legacy events.
pub(super) fn try_move_bodies(world:&mut World)->Result<(),String>{
    if world.get_resource::<SpecialMotionContacts>().is_some_and(|contacts|!contacts.0.is_empty()){
        return Err("player special motion still has deferred map contacts; join at its source controller phase before ordered motion".into())
    }
    let mut identities=Vec::new();
    for actor in world.iter_entities(){
        if let (Some(slot),Some(_))=(actor.get::<ActorSlot>(),actor.get::<Body>()){
            if !super::actor_presence::active(world,actor.id())?{continue}
            if !actor.contains::<Fighter>()&&!actor.contains::<scripted_movement_owner::ScriptedActorPlayback>()&&!actor.contains::<VehicleBrain>(){
                return Err(format!("allocated source slot{} has Body but no joined ordered actor owner (Bike51/Vehicle17 require typed clock/link/motion services)",slot.0));
            }
            identities.push((slot.0,actor.id()));
        }
    }
    let slots=identities.iter().map(|(slot,_)|*slot).collect::<Vec<_>>();
    let dt=world.resource::<Time<Fixed>>().delta_secs();
    let tick=world.resource::<StageRun>().ticks+1;
    let mut host=NativeMovementHost{world,combat:None,identities,tick,dt};
    fighter_separation::advance_ordered(&slots,&mut host)
}











///Read-only admission for a direct438950 service. Actual map callbacks still
///execute synchronously and can fail after preceding source writes.
pub(super) fn validate_separation_actor_now(world:&World,entity:Entity)->Result<(),String>{
    macro_rules! require{($($ty:ty),+)=>{$(if !world.contains_resource::<$ty>(){return Err(format!("separation owner absent: {}",stringify!($ty)))};)+}}
    require!(CombatDirector,WorldCollision,StageRun,Time<Fixed>,CharacterAssets,PlayerLives,PlayerGrapple,enemy_grab::EnemyGrab,WorldItems);
    let tick=world.resource::<StageRun>().ticks.checked_add(1).ok_or("separation tick overflow")?;
    if !super::actor_presence::active(world,entity)?{return Err("respawn separation actor inactive".into())}
    let mut seen=[false;8];
    for row in world.iter_entities(){
        if let(Some(slot),Some(_))=(row.get::<ActorSlot>(),row.get::<Body>()){
            if !super::actor_presence::active(world,row.id())?{continue}
            let occupied=seen.get_mut(usize::from(slot.0)).ok_or("separation slot outside0..7")?;
            if std::mem::replace(occupied,true){return Err("separation duplicate active slot".into())}
            read_separation_state(world,row.id(),tick)?;
        }
    }
    if world.get::<Body>(entity).is_none(){return Err("respawn separation Body absent".into())}
    Ok(())
}


