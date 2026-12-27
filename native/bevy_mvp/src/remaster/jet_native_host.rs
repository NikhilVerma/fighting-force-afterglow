//! Concrete ordinary433780 services over the existing ECS owners. This module
//! does not schedule Jet: close combat/paired/action joins must be installed
//! before the complete OrdinaryWorld can be registered.
use super::*;
use super::jet_native_controller::{JetGroundActor,JetFrameServices};
use super::ordinary_enemy_events::event_callback;
use fighting_force_pc_core::{pc_enemy_ai::{self,TargetPlanInput},
    pc_enemy_target::{PlayerTarget,ActorClaim,occupied_target,turn_toward_target},
    pc_collision::RuntimeShape,pc_enemy_movement::NearbyActor,pc_jet_flight::FlightTarget};

/// Resource references not already owned by JetFrameServices. In particular,
/// combat/items/sounds have exactly one mutable owner during nested callbacks.
pub(super) struct JetLifecycle<'a,'w,'s> {
    pub frame_geometry:Option<&'a super::cached_actor_geometry::ActorFrameGeometry>,
    pub commands:&'a mut Commands<'w,'s>,pub run:&'a mut StageRun,
    pub lives:&'a mut PlayerLives,pub slots:&'a mut ActorSlots,
    pub grapple:&'a mut PlayerGrapple,pub enemy_grab:&'a mut enemy_grab::EnemyGrab,
    pub drops:&'a mut CorpseDrops,
    pub camera:super::super::camera_heading::CameraPose,
}
impl JetLifecycle<'_,'_,'_> {
    ///438ef0 is guarded by the persistent signed age, not an added death
    ///animation. Preparing hand transforms cannot consume RNG or select action.
    pub(super) fn begin_death(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)
        ->Result<(),String>{
        a.fighter.health=0;
        if a.runtime.death_age!=0{return Ok(())}
        let points=if a.equipment.right.is_some()||a.equipment.left.is_some(){
            Some(if let Some(cache)=self.frame_geometry{let view=cache.view(a.entity,a.slot);[view.joint(s.art,3,self.camera)?,view.joint(s.art,2,self.camera)?]}else{dedicated_hand_release_points(s.art,CharacterId::Jet,a.pose,
                a.body,a.brain.heading_index,self.camera)?})
        }else{None};
        //433780 clears the dying actor's outgoing7A and its victim's78.
        //438EF0 separately clears this dying actor's incoming78 below.
        if self.enemy_grab.pair_for_holder(a.slot).is_some(){self.enemy_grab.forget_holder(a.slot);}
        let sound=s.combat.actor_death_sound(48);
        s.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
        if let Some([right,left])=points {a.equipment.release_hands(s.items,right,left)?;}
        if a.slot.0>1 {
            super::npc_death::credit_last_player(self.lives,48,a.fighter.last_damage_from);
            //438EF0 reads this victim's78 even after44EC9F retained it,
            //then clears its holder's CURRENT7A without clearing another78.
            self.grapple.clear_pair_containing_victim(a.slot);
            self.run.kills=self.run.kills.wrapping_add(1);a.runtime.death_age=1;
        }
        //438EF0 does not clear+A8/+A4. Registered dead actors remain
        //visible to source claim rebalance until actual retirement.
        a.fighter.attack=None;Ok(())
    }
    ///433780 clears active/type before the ordinary corpse-drop callback. The
    ///controller still dispatches a captured1000 event after this returns.
    pub(super) fn retire(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)
        ->Result<(),String>{
        self.grapple.forget_actor(a.slot);self.slots.release(a.slot);
        self.commands.entity(a.entity).despawn();
        self.drops.retire(s.combat,s.items,a.body.source_position,self.camera.yaw)?;Ok(())
    }
}

pub(super) struct JetTargets<'a> {
    pub catalog:&'a EnemyTargetCatalog,pub players:&'a [PlayerTarget],
    pub claims:&'a [ActorClaim;6],pub neighbors:&'a [NearbyActor;6],
    pub shapes:&'a [RuntimeShape],pub claim_limit:i32,
}
///The return requires the caller to synchronously invoke434040 when true;
///it is a continuation of this call, not a queued event or a successful stub.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct PlanContinuation {pub close_combat:bool,pub oriented_face:Option<u8>}
impl JetTargets<'_> {
    fn position(&self,a:&JetGroundActor<'_>,s:&JetFrameServices<'_,'_>)
        ->Result<Option<FixedPoint>,String>{
        match a.brain.target {
            None=>Ok(None),
            Some(EnemyTarget::Player(slot))=>self.players.get(usize::from(slot))
                .map(|p|Some(FixedPoint{x:p.x_fixed_16_16,z:p.z_fixed_16_16}))
                .ok_or("Jet target player absent".into()),
            Some(EnemyTarget::Item(slot))=>s.items.slots.get(slot).map(|i|Some(i.position))
                .ok_or("Jet target item outside pool".into()),
        }
    }
    pub(super) fn flight_target(&self,a:&JetGroundActor<'_>,s:&JetFrameServices<'_,'_>)
        ->Result<FlightTarget,String>{
        let Some(p)=self.position(a,s)? else{return Ok(FlightTarget::None)};
        Ok(match a.brain.target {
            Some(EnemyTarget::Item(_))=>FlightTarget::Item([p.x,p.z]),
            Some(EnemyTarget::Player(_)) if a.brain.claim==ClaimMode::Primary=>FlightTarget::Player([p.x,p.z]),
            _=>FlightTarget::None,
        })
    }
    ///434220 preserves entry effective action while nested42a320 may replace
    ///the live frame/action with10b. Both facts are needed by its final branch.
    pub(super) fn plan(&self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)
        ->Result<PlanContinuation,String>{
        let entry_slot=a.playback.action();
        a.brain.target=self.catalog.choose(s.executable,48,a.brain.melee_selector,a.slot.0,
            [a.body.source_position.x,a.body.source_position.z],a.brain.heading_index,
            [a.equipment.left,a.equipment.right],self.players,self.claims,s.items)?;
        let (best,claim)=match a.brain.target {
            Some(EnemyTarget::Player(slot))=>(i32::from(slot),occupied_target(i32::from(a.slot.0),
                i32::from(slot),self.claim_limit,self.claims)),
            Some(EnemyTarget::Item(slot))=>(i32::try_from(slot).map_err(|_|"Jet item target overflow")?+2,-1),
            None=>(-1,-1),
        };
        a.brain.claim=match a.brain.target {
            Some(EnemyTarget::Player(_)) if claim!=-1=>ClaimMode::Secondary,
            Some(EnemyTarget::Player(_))=>ClaimMode::Primary,
            //434220 only replaces mode after a successful player/item score.
            None=>a.brain.claim,Some(EnemyTarget::Item(_))=>ClaimMode::Unassigned,
        };
        let model=|slot:Option<usize>|->Result<i32,String>{match slot {
            None=>Ok(-1),Some(slot)=>s.items.slots.get(slot).map(|i|i.model_id)
                .ok_or("Jet held alias outside pool".into()),
        }};
        let mut input=TargetPlanInput{slot:entry_slot,slot_variant:a.planning.default_action,
            slot_variant_cc:a.planning.approach_action,frame:if a.playback.finished(){-1}else{0},
            previous_target_mode:if a.brain.claim==ClaimMode::Secondary{2}else{1},
            best_score_index:best,claim_index:claim,movement_return:0,turn_error:0,
            held_right_item_id:model(a.equipment.right)?,held_left_item_id:model(a.equipment.left)?,
            target_item_id:match a.brain.target{Some(EnemyTarget::Item(slot))=>s.items.slots[slot].model_id,_=>-1}};
        let mut face=None;
        let preliminary=pc_enemy_ai::plan_target(input);
        if let Some(flags)=preliminary.movement_flags {
            let target=self.position(a,s)?.ok_or("Jet movement lost selected target")?;
            let decision=crate::jet_ground_movement::advance(a.body,a.brain,a.planning,a.playback,a.counters,a.contacts,
                crate::jet_ground_movement::MovementServices{art:s.art,executable:s.executable,items:s.items,
                    equipment:a.equipment,shapes:self.shapes,actors:self.neighbors,slot:a.slot.0,target,
                    target_mode:preliminary.target_mode,target_index:preliminary.target_index,
                    flags:flags as u32,tick:s.tick})?;
            input.movement_return=decision.return_code;face=decision.oriented_face;
            input.frame=if a.playback.finished(){-1}else{0};
            if pc_enemy_ai::plan_target(input).turn_to_target {
                let turn=turn_toward_target(s.executable,a.body.source_position.x,a.body.source_position.z,
                    a.brain.heading_index as i16,target.x,target.z)?;
                a.brain.heading_index=turn.heading_index as u16;input.turn_error=turn.angular_error;
            }
        }
        let result=pc_enemy_ai::plan_target(input);
        if let Some(slot)=result.requested_slot {
            crate::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,
                a.playback,a.counters,a.contacts,s.tick,slot)?;
        }
        Ok(PlanContinuation{close_combat:result.call_close_combat,oriented_face:face})
    }
}

impl JetTargets<'_> {
    ///433ea0 grace uses the same real planner when the countdown reaches0.
    ///11F requires its world-height/global-step owner; fail before writes until
    ///that source path is represented, rather than substituting local ADT rootY.
    pub(super) fn grace(&self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)
        ->Result<PlanContinuation,String>{
        if a.playback.action()==0x11f {
            return Err("Jet11F grace requires source world-height/entry-step ownership".into());
        }
        let out=pc_enemy_ai::advance(s.executable,pc_enemy_ai::RecoveryInput{
            slot:a.playback.action(),frame:if a.playback.finished(){-1}else{0},
            counter:a.brain.spawn_grace_remaining as i16,y:0,y_step:0,x:a.body.source_position.x,
            z:a.body.source_position.z,heading:a.brain.heading_index as i16,
            configured_idle_slot:a.planning.default_action})?;
        a.brain.spawn_grace_remaining=out.counter as u16;
        a.body.source_position=FixedPoint{x:out.x,z:out.z};
        a.body.position=a.body.source_position.world();
        if let Some(slot)=out.requested_slot {
            crate::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,
                a.playback,a.counters,a.contacts,s.tick,slot)?;
        }
        if out.call_target_planner {self.plan(a,s)}
        else {Ok(PlanContinuation{close_combat:false,oriented_face:None})}
    }
}

///Actor-typed42b060 join. Source geometry, victim action selection and strong
///voice all remain synchronous in the shared service (Jet48 uses C3, not A4).
pub(super) fn joint_hit(a:&JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,joint:u8,
    players:&mut [super::vulkan_outgoing::OutgoingPlayer<'_>],grapple:&mut PlayerGrapple,rules:&DamageRules,
    camera:super::super::camera_heading::CameraPose,god_mode:bool,frame_geometry:Option<&super::cached_actor_geometry::ActorFrameGeometry>)->Result<bool,String>{
    super::vulkan_outgoing::joint_hit_typed(super::vulkan_outgoing::OutgoingAttacker{
        slot:a.slot.0,stats:a.fighter.stats,position:[a.body.source_position.x,0,a.body.source_position.z],
        pose:a.pose,heading:a.brain.heading_index,action:a.playback.action(),
        character:CharacterId::Jet,actor_type:48},joint,players,
        super::vulkan_outgoing::OutgoingServices{grapple:Some(grapple),frame_geometry,art:s.art,exe:s.executable,rules,camera,
            items:s.items,effects:s.effects,combat:s.combat,sounds:s.sounds,god_mode},s.tick as u64)
        .map(|hit|hit.is_some())
}

///435270 uses +EC independently from the offensive +B0 deadline. Target data
///must be sampled after earlier same-tick contact/event callbacks have run.
pub(super) fn defend(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,
    input:crate::vulkan_defense::DefenseInputs<'_>)->Result<bool,String>{
    use fighting_force_pc_core::pc_enemy_attack::{self,AttackInput};
    let target=match(a.brain.target,input.target){
        (Some(EnemyTarget::Player(slot)),Some(target)) if slot==target.slot=>target,
        (Some(EnemyTarget::Player(_)),Some(_))=>return Err("Jet defense target mismatch".into()),
        _=>return Ok(false),
    };
    let tick=i32::try_from(input.tick).map_err(|_|"Jet defense tick outside source clock")?;
    let(active_attacks,attack_limit,attack_budget)=s.combat.defense_budget()?;
    let mut source=AttackInput{global_flags:input.global_flags,tick,cooldown:a.runtime.defense_ready_at,
        slot:a.playback.action(),slot_variant:a.planning.default_action,
        slot_variant_cc:a.planning.approach_action,event_flags:u32::from(a.playback.events()),
        frame:if a.playback.finished(){-1}else{0},target_index:i32::from(target.slot),
        mode:a.brain.claim.player_mode(),x:a.body.source_position.x,
        z:a.body.source_position.z,heading:a.brain.heading_index as i16,target_slot:target.action,
        target_x:target.position.x,target_z:target.position.z,target_heading:target.heading,
        target_enabled:target.prediction_enabled(),chance:input.chance,random_chance:0,random_variant:0,
        active_attacks,attack_limit,attack_budget};
    if !pc_enemy_attack::attack_preconditions(s.executable,source)?{return Ok(false)}
    source.random_chance=s.combat.attack_chance_word();
    let holding=pc_enemy_attack::effective_slot(source.slot,source.slot_variant,source.slot_variant_cc)==0x3c;
    if u32::from(input.chance)>=source.random_chance&255 && !holding && source.mode==1
        && matches!(pc_enemy_attack::target_category(target.action),1|4){
        source.random_variant=s.combat.attack_variant_word();
    }
    let decision=pc_enemy_attack::decide(s.executable,source,
        a.equipment.right.is_some()||a.equipment.left.is_some())?;
    a.runtime.defense_ready_at=decision.cooldown;
    if decision.drop_held_items {
        let[right,left]=if let Some(view)=input.geometry{[view.joint(s.art,3,input.camera)?,view.joint(s.art,2,input.camera)?]}else{dedicated_hand_release_points(s.art,CharacterId::Jet,input.pose,
            a.body,a.brain.heading_index,input.camera)?};
        a.equipment.release_hands(s.items,right,left)?;
    }
    if let Some(slot)=decision.selected_slot {
        crate::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,
            a.playback,a.counters,a.contacts,tick,slot)?;
    }
    if decision.attacked&&!holding{s.combat.attack_started(input.tick);}
    Ok(decision.attacked)
}

///Concrete NPC event joins for proven empty and sound-only callbacks. Other
///callbacks are reported by actual source address, never treated as completed.
pub(super) fn animation_event(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)
    ->Result<(),String>{
    if let Some((id,pitched))=event_voice(a.playback.action(),a.playback.events())? {
        let pitch=if pitched {0x1800-(s.combat.shared_random_word()&255) as i32}else{0x1800};
        s.sounds.push(id,255,pitch);
    }
    Ok(())
}
///Some voices consume a pitch word; silence and fixed-pitch voices consume0.
fn event_voice(action:i32,events:u16)->Result<Option<(i32,bool)>,String>{
    Ok(match event_callback(action)? {
        0x0044e1b0|0x00410210=>None,
        0x00410350=>(events&0x8000==0).then_some((0x16,false)),
        0x00410310=>Some(if events&0x800!=0{(0xc6,true)}else{(0xbc,false)}),
        0x004102e0=>Some(if events&0x800!=0{(0xc6,true)}else{(0xbe,true)}),
        0x004103b0=>if events&0x8000!=0{None}else if events&0x800!=0{Some((0xc6,true))}
            else if action!=0x21{Some((0xbe,true))}else{None},
        address=>return Err(format!("Jet action{action:x} needs concrete event callback{address:08x}")),
    })
}


