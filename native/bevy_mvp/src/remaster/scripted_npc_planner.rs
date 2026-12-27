//! Source434220 over an actual retained NPC playback, with actual accepted
//! selection results. Target scoring/movement/equipment rules reuse the same
//! source-checked core as Jet; this is not a legacy idle-clock handoff.
use super::*;
use super::scripted_recovery::RecoveryActor;
use fighting_force_pc_core::{pc_enemy_ai::{self,TargetPlanInput},pc_enemy_target::{PlayerTarget,ActorClaim,
    occupied_target,turn_toward_target},pc_enemy_movement::{self,NearbyActor,MovementInput},pc_collision::RuntimeShape,
    pc_actor_spawn::{self,AnimationRequest}};

pub(super) struct PlannerInputs<'a>{
    pub art:&'a CharacterAssets,pub executable:&'a [u8],pub items:&'a WorldItems,
    pub catalog:&'a EnemyTargetCatalog,pub players:&'a [PlayerTarget],pub claims:&'a [ActorClaim;6],
    pub neighbors:&'a [NearbyActor;6],pub shapes:&'a [RuntimeShape],pub claim_limit:i32,pub tick:i32,
}
pub(super) struct SelectionInputs<'a>{pub art:&'a CharacterAssets,pub executable:&'a [u8],pub items:&'a WorldItems,pub tick:i32}
impl PlannerInputs<'_>{fn selection(&self)->SelectionInputs<'_>{SelectionInputs{art:self.art,executable:self.executable,items:self.items,tick:self.tick}}}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) struct PlanOutcome{
    ///Actual source37A60 acceptance, not a desired motion or a guessed idle.
    pub accepted_slot:Option<u16>,
    pub close_combat:bool,
    pub oriented_face:Option<u8>,
    pub movement_flags:Option<i32>,
    pub movement_return:i32,
    pub turn_error:i16,
    pub requested_slot:Option<i32>,
}
fn avoidance(brain:&EnemyBrain)->Result<(i32,i32),String>{
    let marker=match brain.last_sidestep{None=>0,Some(EnemyMotion::StepLeft)=>0x71,
        Some(EnemyMotion::StepRight)=>0x6c,Some(_)=>return Err("NPC sidestep marker has a non-side-step owner".into())};
    Ok((marker,i32::try_from(brain.reverse_step_until).map_err(|_|"NPC avoidance clock exceeds signed source integer")?))
}
pub(super) fn request(a:&mut RecoveryActor<'_>,s:&SelectionInputs<'_>,slot:i32)->Result<Option<u16>,String>{
    request_owned(a.brain,a.animation,a.equipment,a.contacts,s,slot)
}
///Borrow only selection owners so callers can separately lend canonical
///world elevation to an immediate source movement continuation.
pub(super) fn request_owned(brain:&mut EnemyBrain,animation:&mut super::scripted_movement_owner::ScriptedActorPlayback,
    equipment:&EnemyEquipment,contacts:&mut ActorContactHistory,s:&SelectionInputs<'_>,slot:i32)->Result<Option<u16>,String>{
    let[base,alternate]=pc_actor_spawn::default_action_slots(s.executable,brain.source_type)?;
    let model=|slot:Option<usize>|->Result<Option<i32>,String>{slot.map(|slot|
        s.items.slots.get(slot).filter(|item|item.model_id>=0).map(|item|item.model_id)
            .ok_or_else(||"NPC held alias has no live source item".to_owned())).transpose()};
    let(marker,expiry)=avoidance(brain)?;let character=animation.character()?;
    let decision=pc_actor_spawn::decide_animation(AnimationRequest{character_type:brain.source_type,
        primary_item_id:model(equipment.left)?,secondary_item_id:model(equipment.right)?,
        current_slot:animation.action(),current_frame:animation.next_frame(),base_slot:base,alternate_slot:alternate,
        turn_lock_kind:marker,turn_lock_expiry:expiry},slot,s.tick,
        |slot|u16::try_from(slot).ok().is_some_and(|slot|s.art.bound_action_clip(character,slot).is_some()));
    brain.last_sidestep=match decision.turn_lock_kind{0=>None,0x71=>Some(EnemyMotion::StepLeft),0x6c=>Some(EnemyMotion::StepRight),
        _=>return Err("NPC selector produced an unowned sidestep marker".into())};
    brain.reverse_step_until=u64::try_from(decision.turn_lock_expiry).map_err(|_|"NPC avoidance deadline is negative")?;
    if let Some(slot)=decision.selected_slot{
        let slot=u16::try_from(slot).map_err(|_|"NPC selector produced an invalid action")?;
        if animation.select_source_action(s.art,contacts,slot)?{return Ok(Some(slot))}
    }
    Ok(None)
}
fn target_position(a:&RecoveryActor<'_>,s:&PlannerInputs<'_>)->Result<Option<FixedPoint>,String>{
    match a.brain.target{
        None=>Ok(None),Some(EnemyTarget::Player(slot))=>s.players.get(usize::from(slot))
            .map(|p|Some(FixedPoint{x:p.x_fixed_16_16,z:p.z_fixed_16_16})).ok_or("NPC selected an absent player".into()),
        Some(EnemyTarget::Item(slot))=>s.items.slots.get(slot).map(|item|Some(item.position)).ok_or("NPC target item outside pool".into()),
    }
}
///The close-combat result is a mandatory same-stack434040 continuation, not a
///completed planner or permission to hand off before its actual selection.
pub(super) fn plan(a:&mut RecoveryActor<'_>,s:&PlannerInputs<'_>)->Result<PlanOutcome,String>{
    let kind=a.animation.source_identity().0;
    if !fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(kind)||a.brain.source_type!=kind{return Err("ordinary planner requires matching supported source clock".into())}
    let entry=a.animation.action();let[base,alternate]=pc_actor_spawn::default_action_slots(s.executable,kind)?;
    a.brain.target=s.catalog.choose(s.executable,kind,a.brain.melee_selector,a.slot.0,
        [a.body.source_position.x,a.body.source_position.z],a.brain.heading_index,[a.equipment.left,a.equipment.right],
        s.players,s.claims,s.items)?;
    let(best,claim)=match a.brain.target{
        Some(EnemyTarget::Player(slot))=>(i32::from(slot),occupied_target(i32::from(a.slot.0),i32::from(slot),s.claim_limit,s.claims)),
        Some(EnemyTarget::Item(slot))=>(i32::try_from(slot).map_err(|_|"NPC item target exceeds source integer")?+2,-1),None=>(-1,-1),
    };
    a.brain.claim=match a.brain.target{Some(EnemyTarget::Player(_))if claim!=-1=>ClaimMode::Secondary,
        Some(EnemyTarget::Player(_))=>ClaimMode::Primary,Some(EnemyTarget::Item(_))=>ClaimMode::Unassigned,None=>a.brain.claim};
    let model=|slot:Option<usize>|->Result<i32,String>{match slot{None=>Ok(-1),Some(slot)=>s.items.slots.get(slot)
        .filter(|item|item.model_id>=0).map(|item|item.model_id).ok_or("NPC planner held alias invalid".into())}};
    let mut input=TargetPlanInput{slot:entry,slot_variant:base,slot_variant_cc:alternate,frame:a.animation.next_frame(),
        previous_target_mode:if a.brain.claim==ClaimMode::Secondary{2}else{1},best_score_index:best,claim_index:claim,
        movement_return:0,turn_error:0,held_right_item_id:model(a.equipment.right)?,held_left_item_id:model(a.equipment.left)?,
        target_item_id:match a.brain.target{Some(EnemyTarget::Item(slot))=>s.items.slots[slot].model_id,_=>-1}};
    let mut outcome=PlanOutcome::default();let preliminary=pc_enemy_ai::plan_target(input);
    outcome.movement_flags=preliminary.movement_flags;
    if let Some(flags)=preliminary.movement_flags{
        let target=target_position(a,s)?.ok_or("NPC movement lost its actual target")?;
        let(marker,expiry)=avoidance(a.brain)?;
        let movement=MovementInput{character_type:kind,x_fixed_16_16:a.body.source_position.x,z_fixed_16_16:a.body.source_position.z,
            target_x_fixed_16_16:target.x,target_z_fixed_16_16:target.z,heading:a.brain.heading_index as i16,
            current_slot:a.animation.action(),slot_variant:base,frame:a.animation.next_frame(),desired_slot:alternate,
            target_mode:preliminary.target_mode,target_index:preliminary.target_index,flags:flags as u32,tick:s.tick,
            timer_b0:i32::try_from(a.combo.ready_at).map_err(|_|"NPC attack/recovery clock exceeds source integer")?,
            timer_d0:expiry,marker_d4:marker,run_slot_available:s.art.bound_action_clip(a.animation.character()?,0x57).is_some()};
        let decision=pc_enemy_movement::plan_with_actors_select(s.executable,movement,s.shapes,usize::from(a.slot.0),s.neighbors,
            |slot,heading|{a.brain.heading_index=heading as u16;
                if let Some(selected)=request(a,&s.selection(),i32::from(slot))?{outcome.accepted_slot=Some(selected)}
                Ok(a.animation.next_frame())})?;
        a.brain.heading_index=decision.heading as u16;
        if let Some(slot)=decision.requested_slot{if let Some(selected)=request(a,&s.selection(),slot)?{outcome.accepted_slot=Some(selected)}}
        outcome.oriented_face=decision.oriented_face;input.movement_return=decision.return_code;
        input.frame=a.animation.next_frame();
        if pc_enemy_ai::plan_target(input).turn_to_target{
            let turn=turn_toward_target(s.executable,a.body.source_position.x,a.body.source_position.z,a.brain.heading_index as i16,target.x,target.z)?;
            a.brain.heading_index=turn.heading_index as u16;input.turn_error=turn.angular_error;
        }
    }
    let final_plan=pc_enemy_ai::plan_target(input);
    if let Some(slot)=final_plan.requested_slot{if let Some(selected)=request(a,&s.selection(),slot)?{outcome.accepted_slot=Some(selected)}}
    a.fighter.facing=enemy_steering::facing(a.brain.heading_index);
    outcome.close_combat=final_plan.call_close_combat;
    outcome.movement_return=input.movement_return;outcome.turn_error=input.turn_error;outcome.requested_slot=final_plan.requested_slot;Ok(outcome)
}

///Player slot and player kind are different source fields. Only supported
///player identities can be translated here; never borrow Hawk's bank for1..3.
pub(super) fn player_kind(character:CharacterId)->Result<i16,String>{
    character.player_source_kind().ok_or_else(||format!("{character:?} is not a supported PC player identity"))
}
pub(super) fn player_action(player:&ClosePlayer<'_>,grapple:&PlayerGrapple,art:&CharacterAssets,items:&WorldItems)->Result<i32,String>{
    player_kind(player.character)?;
    player_action_slot_for_owner(PlayerSlot::new(player.slot)?,player.fighter,player.stride,player.equipment,grapple,
        |name|art.held_victim_action_slot_for(player.character,name),items,&art.player_idle_bindings(player.character))
}
pub(super) struct ClosePlayer<'a>{
    pub completion:&'a mut super::player_action_completion::PlayerActionCompletion,
    pub present:bool,pub elevation:i32,pub grace:u16,
    pub pose:&'a SimulationPose,
    pub carry:&'a mut super::actor_carry_state::ActorCarryState,
    pub electrical:&'a mut crate::actor_contact_effect::ActorContactEffect,
    pub slot:u8,pub character:CharacterId,pub fighter:&'a mut Fighter,pub body:&'a mut Body,
    pub stride:&'a mut PlayerStride,pub heading:&'a mut PlayerHeading,pub equipment:&'a mut PlayerEquipment,
    pub contact_counter:&'a mut crate::vulkan_runtime::PlayerContactCounter,pub cached_hands:[[i32;3];2],
    pub contacts:&'a mut ActorContactHistory,
}
pub(super) struct CloseInputs<'a>{
    pub art:&'a CharacterAssets,pub executable:&'a [u8],pub catalog:&'a EnemyTargetCatalog,
    pub tables:&'a crate::vulkan_close_attack::CloseAttackTables,pub tick:i32,
    pub camera:crate::camera_heading::CameraPose,pub motion:&'a MotionMath,pub dt:f32,
    ///Source438FB0 pre-controller cache, not a pose rebuilt after target turn.
    pub cached_joint3:Option<[i32;3]>,pub rocket_lock:Option<i16>,pub rocket_target_position:Option<[i32;2]>,
}
pub(super) struct CloseServices<'a>{
    pub items:&'a mut WorldItems,pub combat:&'a mut CombatDirector,pub sounds:&'a mut SoundCueQueue,
    pub effects:&'a mut WorldEffects,pub grab:&'a mut enemy_grab::EnemyGrab,pub grapple:&'a mut PlayerGrapple,
}
pub(super) trait CloseWorld{
    ///Mandatory same-stack40DE60/impact continuation. The host reborrows the
    ///actual owner/player plus every other live NPC; it must not queue a ray.
    fn trace_ray(&mut self,a:&mut RecoveryActor<'_>,players:&mut super::ordinary_players::OrdinaryPlayers<'_>,
        input:&CloseInputs<'_>,services:&mut CloseServices<'_>,projectile:fighting_force_pc_core::pc_item_projectile::Projectile,
    )->Result<crate::vulkan_close_attack::RayResult,String>;
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) struct CloseOutcome{pub reason: &'static str,pub target_action:Option<i32>,pub target_eligible:Option<bool>,pub profile_index:Option<usize>,pub accepted_slot:Option<u16>,pub missile_slot:Option<usize>,
    pub ray:Option<crate::vulkan_close_attack::RayResult>,pub previous_normalized_action:Option<i16>}
struct MeleeWords<'a>{combat:&'a mut CombatDirector,has_choice:bool}
impl fighting_force_pc_core::pc_rng_stream::RandomWordSource for MeleeWords<'_>{
    fn draw(&mut self,site:fighting_force_pc_core::pc_rng_stream::DrawSource)->Result<u32,String>{
        if site==fighting_force_pc_core::pc_rng_stream::DrawSource::MeleeFollowupChoice&&!self.has_choice{
            return Err("NPC MVS has no equipment-compatible choice; original retry would not terminate".into())
        }
        Ok(self.combat.shared_random_word())
    }
}
///Concrete434040/42AA50 close call. Actual accepted raw selections are
///returned; caller may hand off ownership only after this whole call returns.
pub(super) fn close(a:&mut RecoveryActor<'_>,players:&mut super::ordinary_players::OrdinaryPlayers<'_>,i:&CloseInputs<'_>,
    s:&mut CloseServices<'_>,world:&mut impl CloseWorld,
)->Result<CloseOutcome,String>{
    use fighting_force_pc_core::{pc_enemy_weapon::{self,HandWeapon,WeaponAction},pc_melee_sequence::{self,UnarmedSequenceInput},
        pc_item_projectile::Projectile,pc_object_interactions::WORLD_ITEM_SLOTS};
    let Some(EnemyTarget::Player(target))=a.brain.target else{return Err("owned NPC close call lacks its actual native player target".into())};
    let player=players.get_mut(target)?;
    let target_action=player_action(player,s.grapple,i.art,s.items)?;
    let turned=turn_toward_target(i.executable,a.body.source_position.x,a.body.source_position.z,a.brain.heading_index as i16,
        player.body.source_position.x,player.body.source_position.z)?;
    a.brain.heading_index=turned.heading_index as u16;a.fighter.facing=enemy_steering::facing(a.brain.heading_index);
    let held=|slot:Option<usize>|->Result<Option<HandWeapon>,String>{slot.map(|slot|s.items.slots.get(slot)
        .filter(|item|item.model_id>=0).map(|item|HandWeapon{model:item.model_id,uses:item.use_count})
        .ok_or_else(||"NPC close hand alias has no live item".to_owned())).transpose()};
    let right=held(a.equipment.right)?;let left=held(a.equipment.left)?;
    let weapon=pc_enemy_weapon::choose(i.tick,i32::try_from(a.combo.ready_at).map_err(|_|"NPC B0 exceeds source clock")?,
        turned.angular_error,right,left);
    let mut result=CloseOutcome{reason:match weapon.action{WeaponAction::PistolWindup=>"pistol_windup",WeaponAction::Exhausted=>"weapon_exhausted",
        WeaponAction::RocketLaunch=>"rocket_launch",WeaponAction::LeftHandLaunch=>"left_hand_launch",WeaponAction::Melee=>"melee"},target_action:Some(target_action),..Default::default()};
    match weapon.action{
        WeaponAction::PistolWindup=>{
            let slot=a.equipment.right.ok_or("NPC pistol right alias absent")?;
            s.items.slots[slot].set_use_count(weapon.right.ok_or("NPC pistol ammunition result absent")?.uses);
            result.accepted_slot=request(a,&SelectionInputs{art:i.art,executable:i.executable,items:s.items,tick:i.tick},0x10e)?;
            return Ok(result)
        }
        WeaponAction::Exhausted=>{
            result.accepted_slot=request(a,&SelectionInputs{art:i.art,executable:i.executable,items:s.items,tick:i.tick},0x9f)?;
            return Ok(result)
        }
        WeaponAction::RocketLaunch=>{
            let slot=a.equipment.right.ok_or("NPC rocket right alias absent")?;let model=s.items.slots[slot].model_id;
            s.items.slots[slot].set_use_count(weapon.right.ok_or("NPC rocket ammunition result absent")?.uses);
            result.accepted_slot=request(a,&SelectionInputs{art:i.art,executable:i.executable,items:s.items,tick:i.tick},0xc3)?;
            let free=s.items.slots.len()<WORLD_ITEM_SLOTS||s.items.slots.iter().any(|item|item.location==ItemLocation::Removed);
            if free{
                let point=i.cached_joint3.ok_or("NPC rocket requires actual pre-controller cached joint3")?;
                result.missile_slot=s.items.spawn_missile_targeted(fighting_force_pc_core::pc_missile_spawn::launch(model,point,
                    a.brain.heading_index as i16,i16::from(a.slot.0),i.rocket_lock.is_some(),i.rocket_lock.unwrap_or(-1)),i.rocket_target_position)?;
                if result.missile_slot.is_some(){s.sounds.push(0x15,255,0x1800);}
            }
            a.combo.ready_at=u64::try_from(weapon.cooldown_until).map_err(|_|"NPC rocket cooldown negative")?;
            return Ok(result)
        }
        WeaponAction::LeftHandLaunch=>{
            let slot=a.equipment.left.ok_or("NPC left firearm alias absent")?;
            s.items.slots[slot].set_use_count(weapon.left.ok_or("NPC left ammunition result absent")?.uses);
            let(previous,chosen)=fighting_force_pc_core::pc_player_animation_choice::choose_movement_slot(
                a.animation.action(),0xc1,left.map(|h|h.model),right.map(|h|h.model),i.art.bound_action_clip(a.animation.character()?,0x47).is_some());
            result.previous_normalized_action=Some(previous);
            if let Some(slot)=chosen{let slot=u16::try_from(slot).map_err(|_|"NPC left fire action out of range")?;
                if a.animation.select_source_action(i.art,a.contacts,slot)?{result.accepted_slot=Some(slot)}}
            s.sounds.push(0x13,0xa0,0x1c00);
            let point=i.cached_joint3.ok_or("NPC left ray requires actual pre-controller cached joint3")?;
            let projectile=Projectile{model:right.or(left).ok_or("NPC left ray lost hand models")?.model,
                x:a.body.source_position.x,y:point[1],z:a.body.source_position.z,heading:a.brain.heading_index.wrapping_shl(5),owner:i16::from(a.slot.0)};
            result.ray=Some(world.trace_ray(a,players,i,s,projectile)?);
            //40E1C0 may hit/reselect its owner. Only the source B0 write
            //follows; never restore an earlier action/counter snapshot.
            a.combo.ready_at=u64::try_from(weapon.cooldown_until).map_err(|_|"NPC left cooldown negative")?;
            return Ok(result)
        }
        WeaponAction::Melee=>a.combo.ready_at=u64::try_from(weapon.cooldown_until).map_err(|_|"NPC melee cooldown negative")?,
    }
    let[base,_]=pc_actor_spawn::default_action_slots(i.executable,a.brain.source_type)?;
    let target_links=super::pair_link_projection::player_target(ActorSlot(player.slot),s.grapple,s.grab);
    let eligible=!target_links.is_linked()&&pc_melee_sequence::target_action_allows_melee(target_action);
    result.target_eligible=Some(eligible);
    let recovery_wait=i.tick<i32::try_from(a.combo.ready_at).map_err(|_|"NPC B0 exceeds source integer")?;
    if recovery_wait||!eligible{
        result.reason=if recovery_wait{"recovery_wait"}else{"target_ineligible"};
        if a.animation.action()!=base||a.animation.finished(){
            result.accepted_slot=request(a,&SelectionInputs{art:i.art,executable:i.executable,items:s.items,tick:i.tick},base)?;
        }
        return Ok(result)
    }
    let index=i.catalog.melee_profile_index(i.executable,a.brain.source_type,a.brain.melee_selector)?;
    result.reason="melee_choice";
    result.profile_index=Some(index);
    let sequence=i.tables.profile(index)?;
    let mask=right.or(left).map(|item|u16::try_from(item.model).map_err(|_|"NPC held model exceeds source class table".to_owned())
        .and_then(|model|fighting_force_pc_core::pc_spawn_item::item_permission_mask(i.executable,model))).transpose()?;
    let compatible=|choice:u32|{let equipped=if choice&0x80000000!=0{mask.is_some_and(|m|m&((choice>>16)&0x3fff)!=0)}else{mask.is_none()};
        equipped&&sequence.actions.get((choice&0xffff) as usize).is_some()};
    let has_choice=sequence.choices.iter().any(|&choice|compatible(choice));
    let only_grabs=has_choice&&sequence.choices.iter().filter(|&&choice|compatible(choice))
        .all(|choice|sequence.actions[(choice&0xffff) as usize]==0xa6);
    let input=UnarmedSequenceInput{current_slot:a.animation.action(),current_frame:a.animation.next_frame(),idle_slot:base,
        timer:i32::try_from(a.combo.ready_at).map_err(|_|"NPC B0 exceeds source integer")?,
        cursor:i32::try_from(a.combo.cursor.checked_mul(3).ok_or("NPC semantic MVS cursor overflow")?).map_err(|_|"NPC word cursor overflow")?,
        tick:i.tick,target_eligible:eligible};
    let h=fighting_force_pc_core::pc_collision_math::enemy_angle_and_distance(i.executable,a.body.source_position.x>>16,a.body.source_position.z>>16,
        player.body.source_position.x>>16,player.body.source_position.z>>16)?;
    let v=fighting_force_pc_core::pc_collision_math::enemy_angle_and_distance(i.executable,player.body.source_position.x>>16,player.body.source_position.z>>16,
        a.body.source_position.x>>16,a.body.source_position.z>>16)?;
    let candidate=fighting_force_pc_core::pc_enemy_grab::GrabCandidate{holder_angle_error:(h.angle_u16 as i16).wrapping_sub((a.brain.heading_index as i16).wrapping_mul(32)),
        victim_angle_error:(v.angle_u16 as i16).wrapping_sub((player.heading.index as i16).wrapping_mul(32)),distance:v.approximate_distance,
        victim_health:player.fighter.health,victim_held:target_links.held_by.is_some(),victim_action:target_action};
    let character=a.animation.character()?;
    let selection=SelectionInputs{art:i.art,executable:i.executable,items:s.items,tick:i.tick};
    let decision=pc_melee_sequence::advance_with_grab_adapter(sequence,input,&mut MeleeWords{combat:s.combat,has_choice},mask,||{
        if !s.grab.try_begin_for_player(crate::game::PlayerSlot::new(player.slot).map_err(str::to_string)?, candidate,a.slot,character,a.brain.source_type,u64::try_from(i.tick).map_err(|_|"negative NPC grab tick")?,i.art,player.character)?{
            if only_grabs{return Err("NPC only compatible melee choice is an ineligible grab; source would retry forever".into())}
            return Ok(false)
        }
        //42A180 clears the actual victim+79 on accepted grab entry.
        player.carry.mode=0;
        let voice=fighting_force_pc_core::pc_combat_audio::actor_grab_voice(a.brain.source_type);
        s.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
        if let Some(slot)=request(a,&selection,0xa6)?{result.accepted_slot=Some(slot)}
        let pair=s.grab.pair_for_holder_mut(a.slot).ok_or("accepted NPC grab lost its actual pair")?;pair.holder_action=None;
        enemy_grab::apply_victim_selection_to_character(pair,i.art,i.motion,i.dt,player.character,player.fighter,player.body,player.stride,player.heading,player.equipment,player.contacts)?;
                player_action_completion::selection_accepted(player.completion);
        Ok(true)
    })?;
    if let Some(slot)=decision.requested_slot{if let Some(slot)=request(a,&selection,slot)?{result.accepted_slot=Some(slot)}}
    if decision.cursor<0||decision.cursor%3!=0{return Err("source MVS cursor cannot map to native semantic stage index".into())}
    result.reason=if result.accepted_slot.is_some(){"melee_selected"}else if decision.requested_slot.is_some(){"melee_selection_rejected"}else{"melee_wait"};
    a.combo.cursor=decision.cursor as usize/3;a.combo.ready_at=u64::try_from(decision.timer).map_err(|_|"NPC melee deadline negative")?;
    Ok(result)
}
