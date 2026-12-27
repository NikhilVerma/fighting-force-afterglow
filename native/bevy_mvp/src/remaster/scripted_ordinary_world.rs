//! Borrowed ordinary-world continuations. Each operation touches the actual
//! retained actor, item pool and player before returning; no event queue.
use super::*;
use super::{ordinary_enemy_actions::{World as ActionWorld,PairAction},scripted_recovery::{RecoveryActor,RecoveryServices},
    scripted_npc_planner::{self,ClosePlayer,CloseInputs,CloseServices,CloseWorld,PlannerInputs,SelectionInputs},
    scripted_weapon_world::ScriptedRayWorld};
use fighting_force_pc_core::{pc_enemy_target::{PlayerTarget,ActorClaim},pc_enemy_movement::NearbyActor};

pub(super) struct OrdinaryWorld<'a,'actors,'w,'s>{
    pub diagnostics:Option<&'a mut crate::telemetry::Telemetry>,
    pub bike_rows:&'a super::ordinary_passive_bike_roster::BikeRows<'w,'s>,
    pub other_target_bodies:&'a super::missile_target_lifetime::OtherActorBodies<'w,'s>,
    pub rays:ScriptedRayWorld<'a,'actors,'w,'s>,pub players:super::ordinary_players::OrdinaryPlayers<'a>,pub grapple:&'a mut PlayerGrapple,
    pub sounds:&'a mut SoundCueQueue,pub effects:&'a mut WorldEffects,
    pub catalog:&'a EnemyTargetCatalog,pub tables:&'a crate::vulkan_close_attack::CloseAttackTables,
    pub motion:&'a MotionMath,pub dt:f32,pub cached_heading:u16,pub cached_origin:[i32;3],
    pub rocket_lock:Option<i16>,pub swing_marker:&'a mut crate::actor_swing_marker::ActorSwingMarker,
    pub drop_state:Option<&'a mut super::ordinary_airborne_drop::OrdinaryDropState>,
    pub carry_state:Option<&'a mut super::actor_carry_state::ActorCarryState>,
    pub target_selection:&'a mut PlayerTargetSelections,
}
impl OrdinaryWorld<'_,'_,'_,'_>{
    pub(super) fn observe(&mut self,a:&RecoveryActor<'_>,s:&RecoveryServices<'_>,phase:&str,reason:&str,mut detail:serde_json::Value) {
        let Some(telemetry)=self.diagnostics.as_deref_mut() else{return};
        detail["session_entity"]=serde_json::json!(self.rays.owner_entity.to_bits());
        detail["player_attack_prediction"]=serde_json::json!(format!("{:?}",self.players.rows.iter().map(|p|&p.stride.attack_history).collect::<Vec<_>>()));
        detail["action_after"]=serde_json::json!(a.animation.action());
        detail["next_frame"]=serde_json::json!(a.animation.next_frame());
        detail["finished"]=serde_json::json!(a.animation.finished());
        detail["event_count"]=serde_json::json!(a.animation.source_playback().action_event_count());
        detail["kind"]=serde_json::json!(a.brain.source_type);
        detail["source_identity"]=serde_json::json!(a.animation.source_identity());
        detail["target"]=serde_json::json!(format!("{:?}",a.brain.target));
        detail["claim"]=serde_json::json!(format!("{:?}",a.brain.claim));
        detail["ready_at"]=serde_json::json!(a.combo.ready_at);
        detail["mvs_cursor"]=serde_json::json!(a.combo.cursor);
        detail["defense_ready_at"]=serde_json::json!(a.brain.attack_retry_at);
        detail["grace"]=serde_json::json!(a.brain.spawn_grace_remaining);
        detail["position"]=serde_json::json!([a.body.source_position.x,a.body.source_position.z]);
        detail["heading"]=serde_json::json!(a.brain.heading_index);
        detail["rng_after"]=serde_json::json!(s.combat.rng_state());
        telemetry.record_ordinary_decision(s.tick,a.slot.0,phase,reason,detail);
    }
    fn tick(s:&RecoveryServices<'_>)->Result<i32,String>{i32::try_from(s.tick).map_err(|_|"ordinary source tick exceeds signed clock".into())}
    fn player_action(&self,slot:u8,s:&RecoveryServices<'_>)->Result<i32,String>{
        self.players.action(slot,self.grapple,s.enemy_grab,s.art,s.items)
    }
    fn rocket_target_position(&self,a:&RecoveryActor<'_>)->Result<Option<[i32;2]>,String>{
        super::missile_target_lifetime::launch_position(self.rocket_lock,
            std::iter::once((a.slot.0,a.body.source_position))
                .chain(self.players.rows.iter().map(|p|(p.slot,p.body.source_position)))
                .chain(self.rays.npcs.iter().map(|npc|(npc.slot.0,npc.body.source_position)))
                .chain(self.other_target_bodies.iter().map(|(slot,body)|(slot.0,body.source_position))))
    }
    fn source_joint(&self,a:&RecoveryActor<'_>,s:&RecoveryServices<'_>,joint:u8)->Result<[i32;3],String>{
        self.rays.geometry.joint(s.art,joint,s.camera)
    }
    fn trace(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,p:fighting_force_pc_core::pc_item_projectile::Projectile)
        ->Result<crate::vulkan_close_attack::RayResult,String>{
        let input=CloseInputs{art:s.art,executable:s.executable,catalog:self.catalog,tables:self.tables,tick:Self::tick(s)?,
            camera:s.camera,motion:self.motion,dt:self.dt,cached_joint3:None,rocket_lock:self.rocket_lock,rocket_target_position:self.rocket_target_position(a)?};
        let mut services=CloseServices{items:s.items,combat:s.combat,sounds:self.sounds,effects:self.effects,
            grab:s.enemy_grab,grapple:self.grapple};
        self.rays.trace_ray(a,&mut self.players,&input,&mut services,p)
    }
}
impl ActionWorld for OrdinaryWorld<'_,'_,'_,'_>{
    fn driver_pair(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,action:fighting_force_pc_core::pc_driver_pair_actions::Action)->Result<(),String>{
        super::ordinary_driver_pair::advance(self,a,s,action)
    }
    fn airborne_drop(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>{
        super::ordinary_airborne_drop::advance(a,s,self.drop_state.as_deref_mut().ok_or("435790 actor lacks canonical drop velocity/item link")?,self.sounds)
    }

    fn plan(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>{
        let rng_before=s.combat.rng_state();
        let action_before=a.animation.action();
        let result=(|| -> Result<(),String> {
        let players=self.players.targets()?;
        let mut claims=[ActorClaim{character_type:-1,health:0,target_mode:0,target_index:-1,held_item:-1};6];
        let mut neighbors=[NearbyActor::absent();6];
        let mut put=|slot:ActorSlot,kind:i16,health:i32,body:&Body,brain:&EnemyBrain,equipment:&EnemyEquipment|->Result<(),String>{
            let at=usize::from(slot.0).checked_sub(2).filter(|&index|index<6).ok_or("ordinary planner slot outside NPC pool")?;
            let(mode,target)=match brain.target{Some(EnemyTarget::Player(p))=>(brain.claim.player_mode(),i32::from(p)),
                Some(EnemyTarget::Item(item))=>(4,i32::try_from(item).map_err(|_|"ordinary target item overflow")?),None=>(0,-1)};
            let health=i16::try_from(health).map_err(|_|"ordinary roster health outside source short")?;
            claims[at]=ActorClaim{character_type:kind,health,target_mode:mode,target_index:target,
                held_item:equipment.right.map_or(-1,|item|item as i8)};
            neighbors[at]=NearbyActor{character_type:kind,health,x_fixed_16_16:body.source_position.x,z_fixed_16_16:body.source_position.z,
                target_mode:mode,target_index:target};Ok(())
        };
        for npc in self.rays.npcs.iter(){put(npc.slot,npc.brain.source_type,npc.fighter.health,npc.body,npc.brain,npc.equipment)?;}
        put(a.slot,a.brain.source_type,a.fighter.health,a.body,a.brain,a.equipment)?;
        drop(put);
        super::ordinary_passive_bike_roster::append(self.bike_rows,&mut claims,&mut neighbors)?;
        let active=self.rays.collision.active_shapes(self.rays.run.exit_barrier_open(),self.rays.run.section==StageSection::GateOpened,
            self.rays.props.iter().map(|prop|(prop.collision_order,prop.collision_code)))?;
        let out=scripted_npc_planner::plan(a,&PlannerInputs{art:s.art,executable:s.executable,items:s.items,
            catalog:self.catalog,players:&players,claims:&claims,neighbors:&neighbors,shapes:active.runtime_shapes(),
            claim_limit:i32::try_from(s.combat.claim_capacity()).map_err(|_|"ordinary claim capacity exceeds source integer")?,tick:Self::tick(s)?})?;
        if let Some(face)=out.oriented_face{self.rays.run.last_object_contact_side=i32::from(face);}
        self.observe(a,s,"plan",if out.close_combat{"close_requested"}else if out.accepted_slot.is_some(){"selected"}else{"no_selection"},
            serde_json::json!({"rng_before":rng_before,"action_before":action_before,"accepted_slot":out.accepted_slot,
                "movement_flags":out.movement_flags,"movement_return":out.movement_return,"turn_error":out.turn_error,
                "requested_slot":out.requested_slot,"close_combat":out.close_combat}));
        if out.close_combat{self.close(a,s)?;}Ok(())

        })();
        if let Err(error)=&result {
            self.observe(a,s,"plan","error",serde_json::json!({"rng_before":rng_before,"action_before":action_before,"error":error.chars().take(512).collect::<String>()}));
        }
        result
    }
    fn close(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>{
        let rng_before=s.combat.rng_state();
        let action_before=a.animation.action();
        let result=(|| -> Result<(),String> {
        let cached_joint3=Some(self.source_joint(a,s,3)?);
        let input=CloseInputs{art:s.art,executable:s.executable,catalog:self.catalog,tables:self.tables,tick:Self::tick(s)?,
            camera:s.camera,motion:self.motion,dt:self.dt,cached_joint3,rocket_lock:self.rocket_lock,rocket_target_position:self.rocket_target_position(a)?};
        let mut services=CloseServices{items:s.items,combat:s.combat,sounds:self.sounds,effects:self.effects,
            grab:s.enemy_grab,grapple:self.grapple};
        let outcome=scripted_npc_planner::close(a,&mut self.players,&input,&mut services,&mut self.rays)?;
        drop(services);
        self.observe(a,s,"close",outcome.reason,serde_json::json!({"rng_before":rng_before,"action_before":action_before,
            "accepted_slot":outcome.accepted_slot,"target_action":outcome.target_action,"target_eligible":outcome.target_eligible,
            "profile_index":outcome.profile_index,"missile_slot":outcome.missile_slot,"ray":format!("{:?}",outcome.ray)}));
        Ok(())

        })();
        if let Err(error)=&result {
            self.observe(a,s,"close","error",serde_json::json!({"rng_before":rng_before,"action_before":action_before,"error":error.chars().take(512).collect::<String>()}));
        }
        result
    }
    fn pickup(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<i32,String>{
        //4345E0/4347E0/4346E0/434760 recheck only source item state0.
        let action=a.animation.action();let next=match action{0x76=>0x77,0x79=>0x7a,0x7b=>0x7c,0x7e=>0x7f,
            _=>return Err("ordinary pickup received another action".into())};
        if let Some(EnemyTarget::Item(slot))=a.brain.target{
            let item=s.items.slots.get_mut(slot).ok_or("ordinary pickup target outside pool")?;
            if item.source_state()==0{
                if action==0x7e{a.equipment.left=Some(slot);}else{a.equipment.right=Some(slot);}
                if action==0x79{item.change_model(match item.model_id{0x20a=>0x20b,0x20c=>0x20d,model=>model});}
                item.mark_acquired();
            }
        }
        Ok(next)
    }
    fn pair(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,kind:PairAction)->Result<(),String>{
        use fighting_force_pc_core::pc_enemy_grab::{self,NextAction};
        let action=u16::try_from(a.animation.action()).map_err(|_|"ordinary paired action is inactive")?;
        let callback=fighting_force_pc_core::pc_enemy_action_table::handler_for_slot(i32::from(action));
        let expected=match kind{PairAction::Decision=>0x434dc0,PairAction::StrikeChoice=>0x434f40,PairAction::StrikeFollowup=>0x434fb0};
        if callback!=Some(expected){return Err("ordinary pair continuation mismatches live source callback".into())}
        if !a.animation.finished(){return Ok(())}
        let linked=s.enemy_grab.pair_for_holder(a.slot).is_some_and(|pair|pair.attachment.holder_holds_victim());
        let style=pc_enemy_grab::style(a.brain.source_type as u16)?;
        let word=if pc_enemy_grab::needs_random(action,linked,style){s.combat.shared_random_word()}else{0};
        match pc_enemy_grab::completed(action,linked,style,word){
            NextAction::CloseCombat=>self.close(a,s),
            NextAction::HoldAttack(slot)=>{
                scripted_npc_planner::request(a,&SelectionInputs{art:s.art,executable:s.executable,items:s.items,tick:Self::tick(s)?},i32::from(slot))?;
                s.enemy_grab.pair_for_holder_mut(a.slot).ok_or("ordinary paired selection lost holder link")?.holder_action=None;Ok(())
            }
            NextAction::Throw{holder,victim}=>{
                //Source unlink+81→victim44E320→holder42D970, all before return.
                let victim_owner=s.enemy_grab.pair_for_holder(a.slot).ok_or("ordinary throw lost actual holder")?.victim;
                let player=self.players.get_mut(victim_owner.index() as u8)?;
                s.art.action_clip(player.character,victim)?;
                let pair=s.enemy_grab.pair_for_holder_mut(a.slot).ok_or("ordinary throw lost actual victim link")?;
                if pair.holder!=a.slot||!pair.attachment.holder_holds_victim(){return Err("ordinary throw has no matching source holder link".into())}
                pair.attachment.clear_both();pair.holder_action=None;
                player.fighter.last_damage_from=Some(a.slot.0);
                pair.victim_action=Some(enemy_grab::PairedAction{slot:victim,frame:1,callback_timer:0,local_forward_offset:0,selected_tick:s.tick});
                enemy_grab::apply_victim_selection_to_character(pair,s.art,self.motion,self.dt,player.character,player.fighter,player.body,
                    player.stride,player.heading,player.equipment,player.contacts)?;
                player_action_completion::selection_accepted(player.completion);
                scripted_npc_planner::request(a,&SelectionInputs{art:s.art,executable:s.executable,items:s.items,tick:Self::tick(s)?},i32::from(holder))?;
                Ok(())
            }
        }
    }
    fn fire_pistol(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>{
        let slot=a.equipment.right.or(a.equipment.left).ok_or("ordinary pistol has no source hand alias")?;
        let model=s.items.slots.get(slot).ok_or("ordinary pistol alias outside pool")?.model_id;
        if model<0{return Err("ordinary pistol alias refers to free item".into())}
        if model==0x1f8{self.sounds.push(0x1c,255,0x1500);}else{self.sounds.push(0x19,255,0x1800);}
        self.sounds.push(0x13,0x80,0x2000);
        let point=self.source_joint(a,s,3)?;let model=if(0x1f3..=0x1f9).contains(&model){model}else{499};
        let heading=a.brain.heading_index.wrapping_shl(5);
        for offset in [0u16,0xfe80,0x180]{
            let p=fighting_force_pc_core::pc_item_projectile::Projectile{model,x:a.body.source_position.x,y:point[1],z:a.body.source_position.z,
                heading:heading.wrapping_add(offset),owner:i16::from(a.slot.0)};
            if self.trace(a,s,p)?.hit{break}
        }
        Ok(())
    }
    fn throw_right(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>{
        let slot=a.equipment.right.ok_or("ordinary throw lost right alias")?;let point=self.source_joint(a,s,3)?;
        a.equipment.right=None;s.items.throw_right_item(slot,point,a.brain.heading_index as i16,64,i16::from(a.slot.0))
    }
    fn throw_left(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>{
        //Same documented safe repair as Jet4358B0: actual left alias/joint2,
        //rather than source's invalid cleared-right[-1] access.
        let slot=a.equipment.left.ok_or("ordinary throw lost left alias")?;let point=self.source_joint(a,s,2)?;
        a.equipment.left=None;s.items.throw_right_item(slot,point,a.brain.heading_index as i16,64,i16::from(a.slot.0))
    }
    fn track_primary(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>{
        let Some(EnemyTarget::Player(slot))=a.brain.target else{return Ok(())};
        if a.brain.claim!=ClaimMode::Primary{return Ok(())}
        let player=self.players.get(slot)?;
        let turn=fighting_force_pc_core::pc_enemy_target::turn_toward_target(s.executable,a.body.source_position.x,a.body.source_position.z,
            a.brain.heading_index as i16,player.body.source_position.x,player.body.source_position.z)?;
        a.brain.heading_index=turn.heading_index as u16;a.fighter.facing=enemy_steering::facing(a.brain.heading_index);Ok(())
    }
    fn target_action(&mut self,slot:u8,s:&RecoveryServices<'_>)->Result<i32,String>{self.player_action(slot,s)}
    fn mark_double_swing(&mut self,_:&mut RecoveryActor<'_>)->Result<(),String>{
        self.swing_marker.double_swing_requested=true;Ok(())
    }
    fn is_held(&self,a:&RecoveryActor<'_>)->bool{self.grapple.still_linked(a.slot)}
}
