//! Jet's direct native ordinary-world composition. All borrowed owners are
//! live ECS state; target snapshots are rebuilt after synchronous contacts.
use crate::actor_contact_history::ActorContactHistory;
use super::*;
use super::jet_native_controller::{JetGroundActor,JetFrameServices,OrdinaryWorld};
use super::jet_native_host::{self,JetLifecycle,JetTargets};
use super::jet_shared_actions::{self,SharedActionWorld,PairedAction};
use crate::{vulkan_close_attack::{CloseAttackState,CloseAttackTables},
    vulkan_runtime::PlayerContactCounter};
use fighting_force_pc_core::{pc_enemy_target::{PlayerTarget,ActorClaim},
    pc_collision::RuntimeShape,pc_enemy_movement::NearbyActor,pc_jet_flight::FlightTarget};

pub(super) struct JetWorld<'a,'actors,'w,'s>{
    pub other_target_bodies:&'a super::missile_target_lifetime::OtherActorBodies<'w,'s>,
    pub frame_geometry:Option<&'a super::cached_actor_geometry::ActorFrameGeometry>,
    pub owner_elevation:&'a mut crate::actor_elevation::ActorElevation,
    pub owner_carry:&'a super::actor_carry_state::ActorCarryState,
    pub life:JetLifecycle<'a,'w,'s>,pub players:super::npc_player_roster::NpcPlayerRoster<'a>,
    pub npcs:&'a mut [super::vulkan_outgoing::OutgoingNpc<'actors>],
    pub collision:&'a mut WorldCollision,pub stage:&'a StageBlueprint,
    pub props:&'a mut Query<'w,'s,&'static mut Prop>,
    pub bikes:&'a mut Query<'w,'s,&'static mut BikeActor,Without<Enemy>>,
    pub sequence_objects:Option<&'a mut crate::scripted_object_runtime::SequenceObjects>,
    pub camera_heading:&'a CameraHeading,pub target_selection:&'a mut PlayerTargetSelections,
    pub hit_feedback:&'a mut super::npc_hit_feedback::NpcHitFeedback,
    pub ray_candidates:[fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate;8],
    pub impact_candidates:[fighting_force_pc_core::pc_item_projectile_impacts::ActorImpactCandidate;8],
    pub catalog:&'a EnemyTargetCatalog,pub tables:&'a CloseAttackTables,
    pub claims:&'a [ActorClaim;6],pub neighbors:&'a [NearbyActor;6],pub shapes:&'a [RuntimeShape],
    pub motion:&'a MotionMath,pub dt:f32,
    pub cached_origin:[i32;3],pub cached_heading:u16,pub rocket_lock:Option<i16>,
    pub close:&'a mut CloseAttackState,pub rules:&'a DamageRules,pub god_mode:bool,pub global_flags:u8,
}
impl JetWorld<'_,'_,'_,'_>{
    pub(super) fn cached_joint(&self,a:&JetGroundActor<'_>,art:&CharacterAssets,joint:u8)->Result<[i32;3],String>{
        if let Some(cache)=self.frame_geometry{return cache.view(a.entity,a.slot).joint(art,joint,self.life.camera)}
        art.simulation_joint_point_fixed(CharacterId::Jet,a.pose,joint,self.cached_origin,self.cached_heading,self.life.camera)
    }

    pub(super) fn player_action(&self,slot:u8,s:&JetFrameServices<'_,'_>)->Result<i32,String>{self.players.action(slot,self.life.grapple,self.life.enemy_grab,s.art,s.items)}
    fn player_targets(&self)->Result<Vec<PlayerTarget>,String>{self.players.targets()}
    fn plan(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,grace:bool)->Result<(),String>{
        let players=self.player_targets()?;
        let targets=JetTargets{catalog:self.catalog,players:&players,claims:self.claims,neighbors:self.neighbors,
            shapes:self.shapes,claim_limit:i32::try_from(s.combat.claim_capacity()).map_err(|_|"Jet claim quota exceeds source")?};
        let out=if grace{targets.grace(a,s)?}else{targets.plan(a,s)?};
        if let Some(face)=out.oriented_face{self.life.run.last_object_contact_side=i32::from(face);}
        if out.close_combat{self.close_attack(a,s)?;}Ok(())
    }
}
impl OrdinaryWorld for JetWorld<'_,'_,'_,'_>{
    fn begin_death(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{self.life.begin_death(a,s)}
    fn retire(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{self.life.retire(a,s)}
    fn grace(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{self.plan(a,s,true)}
    fn held_victim(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        if !self.life.grapple.still_linked(a.slot){return Ok(())}
        let holder=self.life.grapple.links(a.slot).held_by.ok_or("Jet held continuation lacks actual holder")?;
        let player=self.players.get(holder.0)?;
        super::jet_held_victim::advance(a,s,self.life.grapple,super::jet_held_victim::PlayerHolder{
            character:player.character,position:player.body.source_position,heading:player.heading.index,carry_mode:player.carry.mode},self.owner_carry,
            self.life.camera,self.shapes)
    }
    fn joint_hit(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,joint:u8)->Result<bool,String>{
        let mut players=self.players.outgoing(self.life.grapple,self.life.enemy_grab,s.art,s.items)?;
        jet_native_host::joint_hit(a,s,joint,&mut players,self.life.grapple,self.rules,self.life.camera,self.god_mode,self.frame_geometry)
    }
    fn secondary_hit(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<bool,String>{
        let item_slot=a.equipment.right.ok_or("Jet held event400 has no right alias")?;
        let model=s.items.slots.get(item_slot).ok_or("Jet held alias outside pool")?.model_id;
        let point=if let Some(cache)=self.frame_geometry{cache.view(a.entity,a.slot).held(s.art,model,0,self.life.camera)?}else{s.art.simulation_held_contact_point_fixed(CharacterId::Jet,a.pose,model,0,
            self.cached_origin,self.cached_heading,self.life.camera)?};
        let mut players=self.players.outgoing(self.life.grapple,self.life.enemy_grab,s.art,s.items)?;
        super::ordinary_enemy_events::secondary_hit(super::vulkan_outgoing::ContactAttacker{slot:a.slot.0,stats:a.fighter.stats,
            position:[a.body.source_position.x,self.owner_elevation.source_fixed(),a.body.source_position.z],heading:a.brain.heading_index,
            action:a.playback.action(),character:CharacterId::Jet,actor_type:48},a.contacts,item_slot,point,&mut players,
            super::vulkan_outgoing::OutgoingServices{grapple:Some(self.life.grapple),frame_geometry:self.frame_geometry,art:s.art,exe:s.executable,rules:self.rules,camera:self.life.camera,
                items:s.items,effects:s.effects,combat:s.combat,sounds:s.sounds,god_mode:self.god_mode},s.tick as u64)
    }
    fn animation_event(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{super::jet_animation_events::dispatch_with_world(a,s,self.life.camera,self)}
    fn defend(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<bool,String>{
        let target=if let Some(EnemyTarget::Player(slot))=a.brain.target{let action=self.player_action(slot,s)?;let p=self.players.get(slot)?;
            Some(crate::vulkan_defense::DefenseTarget::from_player_history(slot,action,p.body.source_position,p.heading.index as i16,&p.stride.attack_history))}else{None};
        let input=crate::vulkan_defense::DefenseInputs{geometry:self.frame_geometry.map(|c|c.view(a.entity,a.slot)),executable:s.executable,
            position:a.body.source_position,heading:a.brain.heading_index as i16,pose:a.pose,camera:self.life.camera,
            global_flags:self.global_flags,chance:a.brain.attack_chance,tick:s.tick as u64,
            target};
        jet_native_host::defend(a,s,input)
    }
    fn ground_plan(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{self.plan(a,s,false)}
    fn shared_action(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{jet_shared_actions::advance(a,s,self)}
    fn flight_target(&mut self,a:&JetGroundActor<'_>,s:&JetFrameServices<'_,'_>)->Result<FlightTarget,String>{
        let players=self.player_targets()?;
        JetTargets{catalog:self.catalog,players:&players,claims:self.claims,neighbors:self.neighbors,
            shapes:self.shapes,claim_limit:0}.flight_target(a,s)
    }
}

struct MeleeWords<'a>{combat:&'a mut CombatDirector,has_choice:bool}
impl fighting_force_pc_core::pc_rng_stream::RandomWordSource for MeleeWords<'_>{
    fn draw(&mut self,source:fighting_force_pc_core::pc_rng_stream::DrawSource)->Result<u32,String>{
        if source==fighting_force_pc_core::pc_rng_stream::DrawSource::MeleeFollowupChoice&&!self.has_choice{
            return Err("Jet MVS has no compatible action; original choice would never finish".into())
        }Ok(self.combat.shared_random_word())
    }
}
impl SharedActionWorld for JetWorld<'_,'_,'_,'_>{
    fn throw_left_item(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        let Some(slot)=a.equipment.left.take()else{return Ok(())};
        let point=self.cached_joint(a,s.art,2)?;
        //Intentional native repair: same explicit-slot throw writer, but the
        //actual LEFT slot instead of4358B0's source reread of clearedright-1.
        s.items.throw_right_item(slot,point,a.brain.heading_index as i16,64,i16::from(a.slot.0))
    }
    fn fire_pistol(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        super::jet_weapon_world::fire_pistol(self,a,s).map(|_|())
    }
    fn throw_right_item(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        let Some(slot)=a.equipment.right.take()else{return Ok(())};
        //4358B0 has already selectedA0. Sample the pre-controller cached
        //pose/origin/heading, while projectile direction uses live heading.
        let point=self.cached_joint(a,s.art,3)?;
        s.items.throw_right_item(slot,point,a.brain.heading_index as i16,64,i16::from(a.slot.0))
    }
    fn release_held_victim(&mut self,a:&mut JetGroundActor<'_>,_:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        //434870/434990 clear holder+7A and victim+78, retaining actions.
        if let Some(pair)=self.life.enemy_grab.pair_for_holder_mut(a.slot){
            if pair.holder==a.slot&&pair.attachment.holder_holds_victim(){pair.attachment.clear_both();pair.holder_action=None;}
        }Ok(())
    }
    fn release_actor_hands(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        if a.equipment.right.is_some()||a.equipment.left.is_some(){
            let[right,left]=dedicated_hand_release_points(s.art,CharacterId::Jet,a.pose,a.body,a.brain.heading_index,self.life.camera)?;
            a.equipment.release_hands(s.items,right,left)?;
        }Ok(())
    }
    fn is_held(&self,a:&JetGroundActor<'_>)->bool{self.life.grapple.still_linked(a.slot)}
    fn ground_plan(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{self.plan(a,s,false)}
    fn close_attack(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        use fighting_force_pc_core::{pc_enemy_target::turn_toward_target,pc_enemy_weapon::{self,HandWeapon,WeaponAction},
            pc_melee_sequence::{self,UnarmedSequenceInput}};
        let Some(EnemyTarget::Player(target))=a.brain.target else{return Err("Jet close lacks actual player target".into())};
        let target_action=self.player_action(target,s)?;
        let player=self.players.get_mut(target)?;
        let turned=turn_toward_target(s.executable,a.body.source_position.x,a.body.source_position.z,
            a.brain.heading_index as i16,player.body.source_position.x,player.body.source_position.z)?;
        a.brain.heading_index=turned.heading_index as u16;
        let held=|slot:Option<usize>|->Result<Option<HandWeapon>,String>{let Some(slot)=slot else{return Ok(None)};
            let item=s.items.slots.get(slot).ok_or("Jet held alias outside pool")?;
            if item.model_id<0{return Err("Jet held alias points at free item".into())}
            Ok(Some(HandWeapon{model:item.model_id,uses:item.use_count}))};
        let right=held(a.equipment.right)?;let left=held(a.equipment.left)?;
        let weapon=pc_enemy_weapon::choose(s.tick,a.planning.next_attack_at,turned.angular_error,right,left);
        match weapon.action{
            WeaponAction::PistolWindup=>{
                let slot=a.equipment.right.ok_or("Jet pistol alias absent")?;
                s.items.slots[slot].use_count=weapon.right.ok_or("Jet pistol result absent")?.uses;
                crate::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,a.playback,a.counters,a.contacts,s.tick,0x10e)?;
                a.planning.next_attack_at=weapon.cooldown_until;return Ok(())
            }
            WeaponAction::Exhausted=>{
                a.planning.next_attack_at=weapon.cooldown_until;
                crate::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,a.playback,a.counters,a.contacts,s.tick,0x9f)?;
                return Ok(())
            }
            WeaponAction::RocketLaunch|WeaponAction::LeftHandLaunch=>{
                let point=self.cached_joint(a,s.art,3)?;
                let rocket_target_position=super::missile_target_lifetime::launch_position(self.rocket_lock,
                    std::iter::once((a.slot.0,a.body.source_position))
                        .chain(self.players.rows.iter().map(|p|(p.slot,p.body.source_position)))
                        .chain(self.npcs.iter().map(|npc|(npc.slot.0,npc.body.source_position)))
                        .chain(self.other_target_bodies.iter().map(|(slot,body)|(slot.0,body.source_position))))?;
                let call=super::jet_weapon_fire::prepare(a,s,self.close,weapon,
                    super::jet_weapon_fire::FireInputs{cached_joint3:point,rocket_lock:self.rocket_lock,rocket_target_position})?;
                match call{
                    super::jet_weapon_fire::FireContinuation::Complete{..}=>return Ok(()),
                    super::jet_weapon_fire::FireContinuation::LeftRay{projectile,cooldown_until}=>{
                        super::jet_weapon_world::trace_ray(self,a,s,projectile)?;
                        super::jet_weapon_fire::finish_left_ray(a,cooldown_until);return Ok(())
                    }
                }
            },
            WeaponAction::Melee=>a.planning.next_attack_at=weapon.cooldown_until,
        }
        let target_links=super::pair_link_projection::player_target(ActorSlot(target),self.life.grapple,self.life.enemy_grab);
        let eligible=!target_links.is_linked()
            &&pc_melee_sequence::target_action_allows_melee(target_action);
        if s.tick<a.planning.next_attack_at||!eligible{
            if a.playback.action()!=a.planning.default_action||a.playback.finished(){
                crate::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,a.playback,
                    a.counters,a.contacts,s.tick,a.planning.default_action)?;
            }return Ok(())
        }
        let index=self.catalog.melee_profile_index(s.executable,48,a.brain.melee_selector)?;
        let sequence=self.tables.profile(index)?;
        let mask=right.or(left).map(|hand|u16::try_from(hand.model).map_err(|_|"Jet held model outside class table")
            .and_then(|model|fighting_force_pc_core::pc_spawn_item::item_permission_mask(s.executable,model)
                .map_err(|_|"Jet held class mask unavailable"))).transpose()?;
        let compatible=|choice:u32|{let equipped=if choice&0x80000000!=0{
            mask.is_some_and(|m|m&((choice>>16)&0x3fff)!=0)}else{mask.is_none()};
            equipped&&sequence.actions.get((choice&0xffff) as usize).is_some()};
        let has_choice=sequence.choices.iter().any(|&c|compatible(c));
        let input=UnarmedSequenceInput{current_slot:a.playback.action(),current_frame:if a.playback.finished(){-1}else{0},
            idle_slot:a.planning.default_action,timer:a.planning.next_attack_at,cursor:self.close.sequence_cursor,
            tick:s.tick,target_eligible:true};
        let holder=fighting_force_pc_core::pc_collision_math::enemy_angle_and_distance(s.executable,
            a.body.source_position.x>>16,a.body.source_position.z>>16,
            player.body.source_position.x>>16,player.body.source_position.z>>16)?;
        let victim=fighting_force_pc_core::pc_collision_math::enemy_angle_and_distance(s.executable,
            player.body.source_position.x>>16,player.body.source_position.z>>16,
            a.body.source_position.x>>16,a.body.source_position.z>>16)?;
        let candidate=fighting_force_pc_core::pc_enemy_grab::GrabCandidate{
            holder_angle_error:(holder.angle_u16 as i16).wrapping_sub((a.brain.heading_index as i16).wrapping_mul(32)),
            victim_angle_error:(victim.angle_u16 as i16).wrapping_sub((player.heading.index as i16).wrapping_mul(32)),
            distance:victim.approximate_distance,victim_health:player.fighter.health,
            victim_held:target_links.held_by.is_some(),victim_action:target_action};
        let only_grabs=has_choice&&sequence.choices.iter().filter(|&&c|compatible(c))
            .all(|c|sequence.actions[(c&0xffff) as usize]==0xa6);
        let decision=pc_melee_sequence::advance_with_grab_adapter(sequence,input,
            &mut MeleeWords{combat:s.combat,has_choice},mask,||{
                let accepted=self.life.enemy_grab.try_begin_for_player(PlayerSlot::new(target)?, candidate,a.slot,CharacterId::Jet,48,s.tick as u64,s.art,player.character)?;
                if !accepted {
                    if only_grabs{return Err("Jet only compatible choice is rejected grab; original would loop".into())}
                    return Ok(false)
                }
                player.carry.mode=0; //42A180 clears actual victim79 before voice/selections
                let sound=fighting_force_pc_core::pc_combat_audio::actor_grab_voice(48);
                s.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
                crate::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,
                    a.playback,a.counters,a.contacts,s.tick,0xa6)?;
                let pair=self.life.enemy_grab.pair_for_holder_mut(a.slot).ok_or("Jet accepted pair vanished")?;
                pair.holder_action=None;
                enemy_grab::apply_victim_selection_to_character(pair,s.art,self.motion,self.dt,player.character,player.fighter,
                    player.body,player.stride,player.heading,player.equipment,player.contacts)?;
                player_action_completion::selection_accepted(player.completion);
                Ok(true)
            })?;
        self.close.sequence_cursor=decision.cursor.wrapping_sub(1);
        if let Some(slot)=decision.requested_slot{
            crate::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,a.playback,a.counters,a.contacts,s.tick,slot)?;
        }
        a.planning.next_attack_at=decision.timer;self.close.sequence_cursor=decision.cursor;Ok(())
    }
    fn target_action(&mut self,_:&JetGroundActor<'_>,s:&JetFrameServices<'_,'_>,player:u8)->Result<i32,String>{self.player_action(player,s)}
    fn paired_action(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,_:PairedAction)->Result<(),String>{
        use super::jet_pair_actions::{self,PairPlayer,PairCompletion};
        let slot=self.life.enemy_grab.pair_for_holder(a.slot).map(|pair|pair.victim.index()as u8)
            .or_else(||if let Some(EnemyTarget::Player(slot))=a.brain.target{Some(slot)}else{None}).ok_or("Jet paired continuation lacks actual victim/target")?;
        let player=self.players.get_mut(slot)?;
        let result=jet_pair_actions::complete(a,s,self.life.enemy_grab,PairPlayer{slot:PlayerSlot::new(slot)?,character:player.character,completion:player.completion,fighter:player.fighter,
            body:player.body,stride:player.stride,heading:player.heading,equipment:player.equipment,contacts:player.contacts},self.motion,self.dt)?;
        if result==PairCompletion::CloseAttack{self.close_attack(a,s)?;}Ok(())
    }
    fn track_primary_target(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        let Some(EnemyTarget::Player(slot))=a.brain.target else{return Err("Jet tracking lacks player target".into())};
        let player=self.players.get(slot)?;
        let turn=fighting_force_pc_core::pc_enemy_target::turn_toward_target(s.executable,a.body.source_position.x,a.body.source_position.z,
            a.brain.heading_index as i16,player.body.source_position.x,player.body.source_position.z)?;
        a.brain.heading_index=turn.heading_index as u16;Ok(())
    }
    fn mark_double_swing(&mut self,a:&mut JetGroundActor<'_>,_:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        //435060 writes9Cbit8 before its close continuation. No proven writer
        //clears it during this actor's life; allocation/retirement own reset.
        a.runtime.double_swing_requested=true;Ok(())
    }
}
