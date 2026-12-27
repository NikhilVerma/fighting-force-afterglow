//! One selected player callback and its immediate shared-world effects.
//! 0044e970 runs once per admitted player, in source slot order.
use super::*;
use fighting_force_pc_core::pc_two_player_tether::{self, Travel};

#[derive(Clone, Copy, Debug)]
pub(super) struct PlayerControllerIdentity {
    pub owner: PlayerSlot,
    pub actor: ActorSlot,
    pub entity: Entity,
    pub character: CharacterId,
    pub living_partner: Option<FixedPoint>,
}

impl PlayerControllerIdentity {
    fn travel_blocked(self, collision: &WorldCollision, from: FixedPoint, heading: u16, travel: Travel) -> bool {
        let Some(other) = self.living_partner else { return false; };
        pc_two_player_tether::blocks_movement(collision.executable(), [from.x, from.z],
            [other.x, other.z], heading, travel).unwrap_or_else(|err| {
                error!("Co-op camera projection failed: {err}");
                true
            })
    }
}

pub(super) struct PlayerControllerActor<'a> {
    pub fighter: &'a mut Fighter,
    pub body: &'a mut Body,
    pub stride: &'a mut PlayerStride,
    pub heading: &'a mut PlayerHeading,
    pub equipment: &'a mut PlayerEquipment,
    pub visual: Option<&'a SimulationPose>,
    pub contacts: &'a mut ActorContactHistory,
    pub electrical: &'a mut crate::actor_contact_effect::ActorContactEffect,
    pub elevation: &'a crate::actor_elevation::ActorElevation,
    pub carry_state: &'a mut actor_carry_state::ActorCarryState,
    pub completion:&'a mut player_action_completion::PlayerActionCompletion,
    pub action_audio: &'a mut player_action_audio::PlayerActionAudio,
}

pub(super) struct PlayerControllerServices<'a, 'ew, 'es, 'gw, 'gs, 'bw, 'bs> {
    pub dev: &'a DevStart,
    pub run: &'a mut StageRun,
    pub motion: &'a MotionProfile,
    pub damage: &'a DamageRules,
    pub motion_math: &'a MotionMath,
    pub collision: &'a mut WorldCollision,
    pub jump_motion: &'a mut PlayerEventInputs<'ew, 'es>,
    pub items: &'a mut WorldItems,
    pub combat: &'a mut CombatDirector,
    pub grapple: &'a mut PlayerGrapple,
    pub shared_aim: &'a mut crate::player_aim::PlayerAim,
    pub bike_aim_candidates: &'a Query<'bw, 'bs,
        (&'static ActorSlot, &'static Body, &'static bike_integrity::BikeIntegrity,
         &'static crate::actor_elevation::ActorElevation),
        (With<BikeActor>, Without<Enemy>, Without<Player>)>,
    pub camera: &'a CameraHeading,
    pub delta_secs: f32,
    pub grapple_enemies: &'a mut GrappleEnemyInputs<'gw, 'gs>,
    pub lives: &'a mut PlayerLives,
    pub terminal: &'a mut PlayerRunTerminal,
    pub cooperative: bool,
    pub dead_fall_completed: &'a mut bool,
    pub frame_geometry: &'a cached_actor_geometry::ActorFrameGeometry,
}

/// A single invocation's source decisions. Never stored in ECS or serialized.
/// The captured event word survives synchronous contacts; action/counter do not.
pub(super) struct PreparedPlayer {
    pub(super) events: u16,
    pub(super) contact_action: i32,
    completion_frame:Option<SimulationPose>,
    effective_movement: Vec2,
    final_proximity_locked: bool,
    physical_hold_facing: Option<fighting_force_pc_core::pc_player_carried_action::CarriedFacing>,
    prepared_ground_facing: Option<(PlayerHeading,bool,i32,player_proximity::ProximityDirection)>,
    action_selection: player_action_selection::PlayerActionSelection,
    post: PlayerPost,
}
enum PlayerPost {
    Selected,
    Exclusive,
    Ground { ground_entry: player_ground_action::GroundActionEntry,
        preselected_movement: bool, reverse_facing: bool,
        source_direction: player_proximity::ProximityDirection,
        chained_entry: Option<RootStep>, selected_entry: Option<RootStep> },
}
impl PlayerControllerActor<'_> {
    fn reborrow(&mut self)->PlayerControllerActor<'_> {PlayerControllerActor {
        fighter:self.fighter,body:self.body,stride:self.stride,heading:self.heading,
        equipment:self.equipment,visual:self.visual,contacts:self.contacts,electrical:self.electrical,
        elevation:self.elevation,carry_state:self.carry_state,completion:self.completion,action_audio:self.action_audio,
    }}
}
impl<'a,'ew,'es,'gw,'gs,'bw,'bs> PlayerControllerServices<'a,'ew,'es,'gw,'gs,'bw,'bs> {
    fn reborrow(&mut self)->PlayerControllerServices<'_,'ew,'es,'gw,'gs,'bw,'bs> {PlayerControllerServices {
        dev:self.dev,run:self.run,motion:self.motion,damage:self.damage,motion_math:self.motion_math,
        collision:self.collision,jump_motion:self.jump_motion,items:self.items,combat:self.combat,
        grapple:self.grapple,shared_aim:self.shared_aim,bike_aim_candidates:self.bike_aim_candidates,
        camera:self.camera,delta_secs:self.delta_secs,grapple_enemies:self.grapple_enemies,
        lives:self.lives,terminal:self.terminal,cooperative:self.cooperative,dead_fall_completed:self.dead_fall_completed,frame_geometry:self.frame_geometry,
    }}
}
/// Isolated controller adapter: it composes controller phases only. Production
/// inserts actual-entity contacts between them in player_callback.
pub(super) fn advance_actor(
    id: PlayerControllerIdentity,
    actor: PlayerControllerActor<'_>,
    intent: &mut PlayerIntent,
    prior_pose: PlayerPoseBeforeUpdate,
    services: PlayerControllerServices<'_, '_, '_, '_, '_, '_, '_>,
) {
    let mut actor=actor;let mut services=services;
    if let Some(prepared)=prepare_actor(id,actor.reborrow(),intent,prior_pose,services.reborrow()) {
        resume_actor(id,actor,intent,prior_pose,services,prepared);
    }
}
pub(super) fn prepare_actor(
    id: PlayerControllerIdentity,
    actor: PlayerControllerActor<'_>,
    intent: &mut PlayerIntent,
    prior_pose: PlayerPoseBeforeUpdate,
    services: PlayerControllerServices<'_, '_, '_, '_, '_, '_, '_>,
) -> Option<PreparedPlayer> {
    let mut actor=actor;let mut services=services;
    let prefix=prepare_prefix(id,actor.reborrow(),intent,prior_pose,services.reborrow())?;
    prepare_after_prefix(id,actor,intent,prior_pose,services,prefix)
}

pub(super) struct PreparedPrefix {
    first_final_callback:bool,
    final_proximity_locked:bool,
    effective_movement:Vec2,
    physical_hold_facing:Option<fighting_force_pc_core::pc_player_carried_action::CarriedFacing>,
    prepared_ground_facing:Option<(PlayerHeading,bool,i32,player_proximity::ProximityDirection)>,
}

pub(super) fn prepare_prefix(
    id: PlayerControllerIdentity,
    actor: PlayerControllerActor<'_>,
    intent: &mut PlayerIntent,
    prior_pose: PlayerPoseBeforeUpdate,
    services: PlayerControllerServices<'_, '_, '_, '_, '_, '_, '_>,
) -> Option<PreparedPrefix> {
    let PlayerControllerActor {mut fighter, mut body, mut stride, mut heading,
        mut equipment, visual, mut contacts, mut electrical, elevation,
        mut carry_state, mut completion, mut action_audio} = actor;
    let PlayerControllerServices {dev, mut run, motion, damage, motion_math,
        mut collision, mut jump_motion, mut items, mut combat, mut grapple,
        mut shared_aim, bike_aim_candidates, camera, delta_secs,
        mut grapple_enemies, mut lives, mut terminal, cooperative, dead_fall_completed, frame_geometry} = services;
    let mut intent = intent;
    let entity = id.entity;
    let character = &id.character;
    let Some(player_kind)=character.player_source_kind() else {
        error!("player controller has no playable character identity: {character:?}");
        return None;
    };

    let first_final_callback=lives.get(id.owner).first_final_callback_at(run.ticks+1);
    //The source keeps entry7A for post-scan flag clearing even if44EC73
    //clears the actual outgoing link and changes the current action.
    let held_victim_at_entry=grapple.links(id.actor).holding.is_some();
    if (!lives.get(id.owner).is_dying()||first_final_callback)
        && jump_motion.enemy_grab.links(id.actor).held_by.is_none() {
        //44EC73..44ECA3 clears ONLY the holder's7A when its current victim is dead.
        //A live victim remains linked through a player hit/fall; the reaction
        //controller takes precedence over hold input without erasing78/7A.
        let held_victim_dead=grapple.active_for(id.owner).filter(|pair|pair.attachment.holder_holds_victim())
            .is_some_and(|pair|grapple_enemies.nearby.iter().any(|(slot,_,target,_,..)|*slot==pair.slot&&target.health<1));
        if held_victim_dead {
            let current=player_action_selection::current_for_request_for_owner(id.owner,*character,&fighter,&stride,&equipment,
                &grapple,&jump_motion.assets,&items);
            grapple.detach_holder_to_retained_for(id.owner);
            let accepted=current.and_then(|raw|{
                //44EC9F clears7A, then44E320 records40 even if37A60 refuses.
                player_action_selection::PlayerActionSelection::new(raw)
                    .request_with_completion(&mut carry_state,&mut completion,0x45,&equipment,&items,&motion);
                player_action_completion::selection_admitted(&completion,raw,||vulkan_outgoing::player_selection_accepted_for(raw,&stride,&jump_motion.assets,*character))
            });
            match accepted {
                Ok(true)=>{
                    player_action_completion::selection_accepted(&mut completion);
                    fighter.attack=None;equipment.held_action=None;equipment.animation=None;
                    stride.reaction=None;stride.jump=None;stride.completed_attack=None;stride.turn_frame=None;
                    contacts.clear();stride.moving=false;stride.frame=12;
                    let idle=match motion.equipped_idle_steps(&equipment,&items){Ok(idle)=>idle,Err(error)=>{error!("player equipped idle roots: {error}");return None;}};
                    stride.last_root=idle[0];
                    stride.stand_frame=Some(1);body.velocity=Vec2::ZERO;
                }
                Ok(false)=>{},
                Err(error)=>{error!("dead held victim idle selection: {error}");return None;}
            }
        }
    }
    let physical_movement=intent.movement;
    let first_source_action=if first_final_callback {
        Some(match player_action_selection::current_for_request_for_owner(id.owner,*character,&fighter,&stride,&equipment,
            &grapple,&jump_motion.assets,&items){Ok(action)=>action,Err(error)=>{error!("player control admission: {error}");return None;}})
    } else {None};
    let final_direction_locked=first_source_action.is_some_and(|source_action|
        crate::player_aim::action_disables_aim(source_action,fighter.health,
            grapple.links(id.actor).holding.is_some()));
    let final_proximity_locked=first_final_callback&&(final_direction_locked||held_victim_at_entry);
    let effective_movement=if final_direction_locked{Vec2::ZERO}else{physical_movement};
    //Front/rear flags are source pre-mask decisions, not locomotion permission.
    let physical_hold_facing=first_final_callback.then(||heading.carried_facing(physical_movement,camera.current));
    // 0044e970 publishes a single shared proximity scan before its action
    // dispatch. Compute that source boundary from a copied heading: later
    // native branches may return early or apply their own facing updates, but
    // NPC weapons must consume the original scan, not a post-action rescan.
    // A held/departed player bypasses 0042b9a0 entirely, retaining the preceding
    // player's globals. The solo native host has only actor slot zero.
    //One local facing preparation belongs to this controller call. Exclusive
    //cohorts below retain their own callbacks; ground survivors consume this
    //exact source scan once rather than rescan a different actor collection.
    let mut prepared_ground_facing=None;
    if (!lives.get(id.owner).is_dying()||first_final_callback) && !jump_motion.enemy_grab.pair_for_victim(id.owner).copied().is_some_and(|pair|pair.attachment.victim_is_held()) {
        let source_slot = if let Some(action)=first_source_action {
            Ok(action)
        } else if let Some(reaction)=stride.reaction {
            Ok(reaction.clip.source_slot())
        } else if let Some(action)=equipment.held_action {
            action.source_slot().ok_or_else(||format!("held clip {} has no PC slot",action.clip))
        } else if let Some(visual)=visual {
            jump_motion.assets.held_victim_action_slot_for(*character,&visual.clip)
        } else {
            Err("player has no pre-input simulation pose".into())
        };
        match source_slot {
            Ok(raw_slot) => {
                let holds_victim=grapple.links(id.actor).holding.is_some();
                let disabled=crate::player_aim::action_disables_aim(raw_slot,fighter.health,holds_victim);
                let mut scan_heading=*heading;
                let mut scan_reverse=false;
                if !disabled && effective_movement!=Vec2::ZERO {
                    if raw_slot==0x9e && stride.jump.is_some_and(|jump|jump.frame<7) {
                        scan_heading.advance_early_jump();
                    } else {
                        scan_reverse=scan_heading.advance(effective_movement,camera.current,
                            fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(raw_slot));
                    }
                }
                let right_model=equipment.right.and_then(|slot|items.slots.get(slot)).map(|item|item.model_id);
                let direction=shared_aim.publish_scan(run.ticks+1,id.actor,body.source_position,
                    scan_heading.index,crate::player_aim::extended_reach(equipment.left.is_some(),right_model),
                    0,disabled || held_victim_at_entry,grapple_enemies.nearby.iter().map(|(slot,body,fighter,brain,drop,elevation,reaction)| {
                        let height=drop.map(|drop|drop.y_fixed)
                            .or_else(||elevation.map(|height|height.source_fixed()))
                            .or_else(||reaction.map(EnemyReaction::source_height)).unwrap_or(0);
                        crate::player_aim::AimCandidate {slot:*slot,source_type:brain.source_type,
                            health:fighter.health,height_fixed:height,position:body.source_position}
                    }).chain(bike_aim_candidates.iter().map(|(slot,body,integrity,elevation)|{
                        crate::player_aim::AimCandidate{slot:*slot,source_type:51,
                            health:i32::from(integrity.current_integrity()),height_fixed:elevation.source_fixed(),position:body.source_position}
                    })));
                prepared_ground_facing=Some((scan_heading,scan_reverse,raw_slot,direction));
            }
            Err(error) => {
                // Missing action provenance is visible in telemetry; never
                // turn a guessed STBY slot into a homing target.
                shared_aim.invalidate(run.ticks+1);
                jump_motion.telemetry.record_event(run.ticks+1,"player_aim_unresolved",&error);
            }
        }
    }
    // 0044E970 passes rising edges to 00449580. Physical hold for the
    // grabbed-player escape remains independent of combo assistance.
    intent.expire_commands(run.ticks + 1);
    //44E9E2 rejects a removed actor; for a present incoming78 link,
    //44EB0C clears62 BEFORE carry/held callbacks and every held early exit.
    //Do not sample/age the old ribbon or dispatch common events here.
    if !lives.get(id.owner).actor_removed()
        && jump_motion.enemy_grab.links(id.actor).held_by.is_some()
    {
        jump_motion.trails.reset(id.actor.0);
    }
    if !lives.get(id.owner).is_dying() {
    match enemy_grab::advance_player_with_geometry_and_completion_for_character(
        &mut jump_motion.enemy_grab,id.owner, &mut intent, &mut fighter, &mut body,
        &mut stride, &mut heading, &mut equipment, &grapple_enemies,
        &collision, &jump_motion.props.p0(), &run, &jump_motion.assets, &camera,
        &motion_math, delta_secs, &mut items, &mut jump_motion.effects,
        &mut combat, &mut jump_motion.sounds, &damage, dev.god_mode,&mut contacts,carry_state.mode,Some(frame_geometry.view(entity,id.actor)),*character,Some(&mut completion),
    ) {
        Ok(true) => return None,
        Ok(false) => {},
        Err(error) => { error!("enemy-held player callback: {error}"); return None; }
    }
    }
    Some(PreparedPrefix{first_final_callback,final_proximity_locked,effective_movement,
        physical_hold_facing,prepared_ground_facing})
}

pub(super) fn prepare_after_prefix(
    id: PlayerControllerIdentity,
    actor: PlayerControllerActor<'_>,
    intent: &mut PlayerIntent,
    prior_pose: PlayerPoseBeforeUpdate,
    services: PlayerControllerServices<'_, '_, '_, '_, '_, '_, '_>,
    prefix:PreparedPrefix,
) -> Option<PreparedPlayer> {
    let PlayerControllerActor {mut fighter, mut body, mut stride, mut heading,
        mut equipment, visual, mut contacts, mut electrical, elevation,
        mut carry_state, mut completion, mut action_audio} = actor;
    let PlayerControllerServices {dev, mut run, motion, damage, motion_math,
        mut collision, mut jump_motion, mut items, mut combat, mut grapple,
        mut shared_aim, bike_aim_candidates, camera, delta_secs,
        mut grapple_enemies, mut lives, mut terminal, cooperative, dead_fall_completed, frame_geometry} = services;
    let mut intent = intent;
    let entity = id.entity;
    let character = &id.character;
    let PreparedPrefix{first_final_callback,final_proximity_locked,mut effective_movement,
        physical_hold_facing,prepared_ground_facing}=prefix;
    if equipment.wrench.is_some() {return None;}
    if lives.get(id.owner).is_dying() && !first_final_callback {
        //Entered-dying44EBE3 skips this controller; it does not erase pair,
        //input or decoded action. Late motion owns the retained death pose.
        return None;
    }
    let current_clip = if let Some(reaction) = stride.reaction {
        Some((reaction.clip.name(), reaction.frame.saturating_sub(1)))
    } else if let Some(pickup) = equipment.animation {
        Some((pickup.clip, pickup.frame))
    } else if let Some(action) = equipment.held_action {
        Some((action.clip, action.frame))
    } else if let Some(attack) = fighter.attack {
        Some((attack.clip.name(&motion), attack.frame.saturating_sub(1) as usize))
    } else if let Some(jump) = stride.jump {
        Some(("JUMP1", jump.frame))
    } else if let Some(frame) = stride.turn_frame {
        Some((equipment.held_turn_clip(&items), frame.saturating_sub(1)))
    } else if stride.moving {
        Some((
            if stride.running { equipment.held_run_clip(&items) } else { equipment.held_walk_clip(&items) },
            stride.frame.saturating_sub(1),
        ))
    } else {
        None
    };
    let current_clip=if completion.pending.is_some(){visual.map(|pose|(pose.clip.as_str(),pose.frame)).or(current_clip)}else{current_clip};
    let current_clip=current_clip.or_else(||visual.map(|pose|(pose.clip.as_str(),pose.frame)));
    //44F5CB samples the old trail from427BC0 before this event may reset it.
    //Use the actual selected fighter and retained cache, not a Hawk ADT sample.
    if jump_motion.trails.actors.get(&id.actor.0).is_some_and(|trail|trail.active){
        let action=match player_action_slot_for_owner(id.owner,&fighter,&stride,&equipment,&grapple,
            |name|jump_motion.assets.held_victim_action_slot_for(*character,name),&items,&*motion){
            Ok(action)=>action,Err(error)=>{error!("player trail action: {error}");return None;}
        };
        let center=FixedPoint::from_world(prior_pose.position);
        let result=jump_motion.assets.sample_player_action_trail_for(&mut jump_motion.trails,*character,action,
            frame_geometry.view(entity,id.actor),[center.x,elevation.source_fixed(),center.z],camera.pose(),
            equipment.right.and_then(|slot|items.slots.get(slot)).map_or(-1,|item|item.model_id));
        if let Err(error)=result{error!("player cached trail sample: {error}");return None;}
    }
    //The exhausted selected action survives in completed_attack until its
    //follow-up request. Treating it as idle admits a new ground request early.
    let raw_action=if let Some(pending)=completion.pending{pending.source_slot()}else{match player_action_selection::current_for_request_for_owner(id.owner,*character,&fighter,&stride,&equipment,
        &grapple,&jump_motion.assets,&items){Ok(raw)=>raw,Err(error)=>{error!("player request provenance: {error}");return None;}}};
    // Capture437A60 protected119 admission before any semantic commit.
    let entry_selection_admitted=match player_action_completion::selection_admitted(&completion,raw_action,||vulkan_outgoing::player_selection_accepted_for(raw_action,&stride,&jump_motion.assets,*character)){
        Ok(admitted)=>admitted,Err(error)=>{error!("player entry selection admission: {error}");return None;}
    };
    let base_action = fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(raw_action);
    let mut action_selection=player_action_selection::PlayerActionSelection::admitted(raw_action,entry_selection_admitted);
    //Issue only at actual44E320 request sites. A same-tick selection observes
    //the preceding request, while frame advancement never writes+40.
    macro_rules! player_request {
        ($slot:expr) => { action_selection.request_with_completion(&mut carry_state,&mut completion,$slot,&equipment,&items,&motion) };
    }
    macro_rules! player_request_named {
        ($name:expr) => {{
            let slot=match jump_motion.assets.held_victim_action_slot_for(*character,$name){
                Ok(slot)=>slot,Err(error)=>{error!("player request identity: {error}");return None;}
            };
            player_request!(slot)
        }};
    }

    //Exclusive callbacks consume the entry digital/42B9A0 projection, not a
    //new scan after item release, combo selection or action advancement.
    macro_rules! consume_exclusive_facing {
        () => {{
            let Some((mut projected,_,_,mut direction))=prepared_ground_facing else {
                jump_motion.telemetry.record_event(run.ticks+1,"exclusive_facing_unresolved","current player callback has no source facing preparation");
                error!("exclusive facing requires current source player scan");return None;
            };
            if shared_aim.sampled_tick!=Some(run.ticks+1)||shared_aim.scanning_player!=Some(id.actor)||!shared_aim.source_action_known {
                jump_motion.telemetry.record_event(run.ticks+1,"exclusive_facing_unresolved","source scan provenance differs from current callback");
                error!("exclusive facing source scan provenance differs");return None;
            }
            if final_proximity_locked {direction.front=false;direction.rear=false;}
            projected.index=player_proximity::aim_heading(projected.index,direction);
            *heading=projected;
            fighter.facing=enemy_steering::facing(heading.index);
        }};
    }
    //Preserve modern input-result lifetime: Hawk's live hold branch owns
    //its own applied input; other entry actions clear the previous result.
    if !(*character==CharacterId::Hawk&&stride.reaction.is_none()
        &&grapple.active_for(id.owner).is_some_and(|pair|pair.attachment.holder_holds_victim()&&pair.phase==GrapplePhase::Holding)) {
        intent.applied_attack=None;
    }
    let mut post=PlayerPost::Selected;
    'selection: {
        if stride.reaction.is_some() || fighter.stagger>0.0 || equipment.animation.is_some()
            || grapple.active_for(id.owner).is_some_and(|pair|pair.attachment.holder_holds_victim()) {
            post=PlayerPost::Exclusive;break 'selection;
        }
    let window = if player_action_completion::requested(&completion,0x9e){crate::player_special::SpecialWindow::Unavailable}else if let Some(jump) = stride.jump {
        crate::player_special::SpecialWindow::EarlyJump { next_frame: Some(jump.frame + 1) }
    } else if matches!(base_action, 0x45 | 0x52 | 0x57) {
        crate::player_special::SpecialWindow::GroundLocomotion
    } else { crate::player_special::SpecialWindow::Unavailable };
    let blocks_jump = |slot: Option<usize>| slot.and_then(|slot| items.slots.get(slot))
        .is_some_and(|item| item.model_id >= 0x20a);
    let special_input = crate::player_special::SpecialInput {
        window, health: if dev.god_mode { fighter.health.max(33) } else { fighter.health },
        punch_buffered: intent.primary_buffer_expires_at > run.ticks + 1,
        jump_buffered: intent.queued_jump,
        right_hand_blocks_jump: blocks_jump(equipment.right),
        left_hand_blocks_jump: blocks_jump(equipment.left),
    };
    // 44F35B..44F550 checks the requested WALK/RUN before even the
    // armed-action gates. A turn in place must remain available at the edge.
    if base_action == 0x45 && effective_movement != Vec2::ZERO
        && let Some((projected, reverse, _, mut direction)) = prepared_ground_facing
        && (intent.sprint || !reverse)
    {
        if final_proximity_locked { direction.front = false; direction.rear = false; }
        let facing = player_proximity::aim_heading(projected.index, direction);
        let travel = if intent.sprint { Travel::Run } else { Travel::Walk };
        if id.travel_blocked(collision, body.source_position, facing, travel) {
            effective_movement = Vec2::ZERO;
        }
    }
    // The earlier 44F550 equipped secondary/context branch requires
    // standing *after* movement preselection. A directional standing input
    // requests a movement action before that boundary.
    let armed_ground_entry = (equipment.left.is_some() || equipment.right.is_some())
        .then(|| prepared_ground_facing.map(|(_, reverse, _, _)| {
            let model = |alias: Option<usize>| alias.and_then(|slot| items.slots.get(slot))
                .map(|item| item.model_id);
            player_ground_action::GroundActionEntry::resolve(
                raw_action, effective_movement != Vec2::ZERO, intent.sprint, reverse,
                model(equipment.left), model(equipment.right),
            )
        })).flatten();
    let armed_turn = armed_ground_entry.is_some_and(|entry| entry.is_turning());
    let equipped_secondary = armed_ground_entry.is_some_and(|entry|
        entry.route(player_ground_action::GroundInput::Secondary,
            equipment.left.is_some(), equipment.right.is_some())
        == player_ground_action::GroundRoute::HeldSecondary)
        && (intent.secondary_buffered(run.ticks + 1) || intent.contextual_buffered(run.ticks + 1));
    let special_blocks_jump = crate::player_special::blocks_ordinary_jump(special_input);
    if !equipped_secondary && !armed_turn
        && let Some(start) = crate::player_special::decide_special(special_input)
    {
        consume_exclusive_facing!();
        let (clip, frame) = visual.map_or(("STBY1", 0), |pose| (pose.clip.as_str(), pose.frame));
        let points = (if let Some(cache)=jump_motion.frame_geometry.as_deref(){cache.bound_hands(id.actor,&jump_motion.assets,camera.pose())}else{jump_motion.assets.player_held_release_points(clip, frame,
            prior_pose.position, prior_pose.heading, camera.pose())})
            .expect("special cached hand release pose");
        equipment.release_hands(&mut items, points[0], points[1])
            .expect("special hand release");
        if !dev.god_mode { fighter.health = start.health_after_cost; }
        player_request_named!("360SPIN");
        contacts.clear();
                fighter.attack = Some(Attack { event_count: 0, kind: AttackKind::Special,
            clip: AttackClip::Named("360SPIN"), suit_strike: None,
            duration: motion.special_attack.steps.len() as u16, frame: 0, });
        clear_held_action_input(&mut intent);
        intent.applied_attack = Some(AttackKind::Special);
        intent.camera_distance_active = false;
        stride.jump = None;
        stride.turn_frame = None;
        stride.moving = false;
        stride.stand_frame = None;
        let entry = RootStep { lateral: stride.last_root.lateral,
            forward: motion.special_attack.entry.forward };
        body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
        stride.last_root = motion.special_attack.steps[0];
        jump_motion.sounds.push(0x2f, 255, 0x1800);
        jump_motion.telemetry.record_event(run.ticks + 1, "player_special_start",
            &format!("clip=360SPIN health={} god={}", fighter.health, dev.god_mode));
        break 'selection;
    }
    //Source held combo selection precedes capture of current first-frame events.
    if let Err(error) = player_attack_requests::chain_held(player_attack_requests::RequestContext {owner:id.owner,
            character: *character, fighter: &mut fighter, stride: &mut stride,
            equipment: &mut equipment, intent: &mut intent, contacts: &mut contacts,
            carry: &mut carry_state, completion:&mut completion, selection: &mut action_selection,
            art: &jump_motion.assets, motion: &motion, items: &items,
            telemetry: &mut jump_motion.telemetry, tick: run.ticks + 1,
        }) {
        error!("player request identity: {error}");return None;
    }
        if equipment.held_action.is_some() {consume_exclusive_facing!();post=PlayerPost::Exclusive;break 'selection;}
    //44F35B..44F550 preselects movement only for a standing actor. Keep
    //this decision separate from input consumption: a refused held action
    //continues through WALK/grab and RUN/slide in the same controller call.
    let Some((mut ground_heading,action_reverse,facing_source_action,mut source_direction))=prepared_ground_facing else{
        jump_motion.telemetry.record_event(run.ticks+1,"ground_facing_unresolved","no source-aligned facing preparation for current player callback");
        error!("ground facing requires the current source player scan");return None;
    };
    if shared_aim.sampled_tick!=Some(run.ticks+1)||shared_aim.scanning_player!=Some(id.actor)||!shared_aim.source_action_known{
        jump_motion.telemetry.record_event(run.ticks+1,"ground_facing_unresolved","source scan provenance differs from current player callback");
        error!("ground facing source scan provenance differs");return None;
    }
    //44F2F9/2FF suppress flags after the scan. Preserve its selected actor,
    //angles and distance; raw action identity remains with GroundActionEntry.
    if final_proximity_locked{source_direction.front=false;source_direction.rear=false;}
    ground_heading.index=player_proximity::aim_heading(ground_heading.index,source_direction);
    *heading=ground_heading;
    fighter.facing=enemy_steering::facing(heading.index);
    let preselected_movement=effective_movement!=Vec2::ZERO && base_action==0x45;
    let ground_entry = player_ground_action::GroundActionEntry::resolve_with_requests(
        raw_action, effective_movement != Vec2::ZERO, intent.sprint, action_reverse,
        |current,requested|action_selection.request_from_with_completion(&mut carry_state,&mut completion,current,requested,&equipment,&items,&motion),
    );
    if equipped_secondary {
        // Feed the original first equipped branch before either primary
        // weapon use or Space. Both secondary/context choose the same held action.
        intent.queued_attack = Some(if intent.secondary_buffered(run.ticks + 1) {
            AttackKind::Kick
        } else {
            AttackKind::Grab
        });
    }
    let ground_route = intent.queued_attack.map(|kind| ground_entry.route(match kind {
        AttackKind::Punch => player_ground_action::GroundInput::Primary,
        AttackKind::Kick => player_ground_action::GroundInput::Secondary,
        _ => player_ground_action::GroundInput::Contextual,
    }, equipment.left.is_some(), equipment.right.is_some()));
    macro_rules! start_jump_kick {
        () => {{
            player_request!(0x27);
            clear_held_action_input(&mut intent);
            intent.applied_attack = Some(AttackKind::Kick);
            stride.jump = None;
            stride.moving = false;
            stride.stand_frame = None;
            contacts.clear();
            fighter.attack = Some(Attack {
                event_count: 0, kind: AttackKind::Kick,
                clip: AttackClip::Named("KICK4"), suit_strike: None,
                duration: motion.jump_kick_steps.len() as u16, frame: 0,
            });
            stride.attack_history.select_category(motion.player_attack_category("KICK4"));
            let entry = RootStep {
                lateral: stride.last_root.lateral,
                forward: motion.jump_kick_entry.forward,
            };
            body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
            stride.last_root = motion.jump_kick_steps[0];
            jump_motion.telemetry.record_event(run.ticks + 1, "jump_kick_start", "KICK4");
        }};
    }
    // 44F823 and 451F5C..452044 consume the jump counter after the
    // ground movement request and ahead of ordinary held/attack dispatch.
    let ground_jump = fighter.attack.is_none() && stride.jump.is_none()
        && stride.turn_frame.is_none() && intent.queued_jump && !special_blocks_jump
        && ground_route != Some(player_ground_action::GroundRoute::HeldSecondary)
        && matches!(fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(
            ground_entry.raw_action()), 0x45 | 0x52 | 0x57);
    if ground_jump {
        if blocks_jump(equipment.right) {
            clear_held_action_input(&mut intent);
            player_request!(0xa1);
            equipment.held_action = Some(held_item_actions::HeldAnimation {
                clip: "THROW3A", frame: 0, selected_tick: run.ticks + 1,
                shot_pending: false, event_count: 0,
            });
            contacts.clear();
            stride.moving = false;
            stride.stand_frame = None;
            let mut entry = motion.held_throw_entry("THROW3A");
            entry.lateral = stride.last_root.lateral;
            body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
            stride.last_root = motion.held_throw_steps("THROW3A")
                .expect("selected source THROW3A clip")[0];
            break 'selection;
        }
        if blocks_jump(equipment.left) {
            clear_held_action_input(&mut intent);
            let [right, left] = frame_geometry.bound_hands(
                id.actor, &jump_motion.assets, camera.pose(),
            ).expect("source jump release hand geometry");
            equipment.release_hands(&mut items, right, left)
                .expect("source jump release aliases");
        } else if intent.secondary_buffered(run.ticks + 1) {
            // Source looks up 27 in the actual selected player's bank.
            if motion.has_player_slot(0x27) {
                start_jump_kick!();
                break 'selection;
            }
        } else {
            clear_held_action_input(&mut intent);
            if !ground_entry.is_running() && action_selection.raw() != 0x57 {
                player_request!(0x9e);
                contacts.clear();
                stride.jump = Some(JumpState { frame: 0 });
                intent.camera_distance_active = false;
                stride.moving = false;
                stride.stand_frame = None;
                stride.special_speed = 0;
                let entry = RootStep {
                    lateral: stride.last_root.lateral,
                    forward: motion.jump_entry.forward,
                };
                body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
                stride.last_root = motion.jump_steps[0];
                info!("Hawk JUMP1 selected at tick {}", run.ticks + 1);
                break 'selection;
            }
        }
    }
    // 44F921 checks both retained counters after the jump branch. The
    // grounded chord uses the normal secondary owner and skips target/map
    // probes, primary pickup, and the later walking contextual choice.
    let grounded_kick_chord = fighter.attack.is_none()
        && stride.jump.is_none() && stride.turn_frame.is_none()
        && !equipped_secondary
        && player_ground_action::allows_pickup(ground_entry.raw_action())
        && intent.linked_primary(run.ticks + 1) && intent.secondary_buffered(run.ticks + 1);
    let ground_route = if grounded_kick_chord {
        // Walking with an item skips the earlier standing throw/release gate.
        intent.queued_attack = Some(AttackKind::Kick);
        None
    } else {
        ground_route
    };
    //44FB30 rail primary follows earlier jump/special selection, but wins
    //over ordinary held-primary use and ground pickup. Ground facing above
    //has already consumed this callback's original42B9A0 result.
    let shared_pickup = !jump_motion.controls.as_ref().is_some_and(|s| s.enabled && s.separate_interact)
        && intent.queued_attack == Some(AttackKind::Punch);
    let explicit_target = intent.interaction_target();
    if !grounded_kick_chord && fighter.attack.is_none() && stride.jump.is_none()
        && stride.turn_frame.is_none() && (shared_pickup || matches!(explicit_target, Some(pickup_prompt::InteractionTarget::Rail(_))))
        && player_ground_action::allows_pickup(ground_entry.raw_action())
        && rail_weapon::try_begin(rail_weapon::Admission{
            actor_slot:id.actor,tick:run.ticks+1,body:&mut body,fighter:&fighter,
            stride:&mut stride,heading:&heading,equipment:&mut equipment,contacts:&mut contacts,
            character,carry:&mut carry_state,completion:&mut completion,intent:&mut intent,collision:&collision,
            frame_geometry,rails:&jump_motion.rails,motion:&motion,art:&jump_motion.assets,
            camera:&camera,grapple:&grapple,items:&mut items,telemetry:&mut jump_motion.telemetry,
            selection:Some(&mut action_selection),
        }) {
        post=PlayerPost::Selected;
        break 'selection;
    }
    if fighter.attack.is_none() && (equipment.right.is_some() ||
        (equipment.left.is_some() && stride.turn_frame.is_none() && stride.jump.is_none()))
        && matches!(ground_route, Some(player_ground_action::GroundRoute::HeldPrimary | player_ground_action::GroundRoute::HeldSecondary)) {
        if let Some(kind) = intent.queued_attack.take() {
            //The common ground phase already committed digital/proximity
            //facing before this action and the empty-hand pickup selector.
            if equipment.right.is_none() {
                if matches!(kind,AttackKind::Kick|AttackKind::Grab) {
                    let raw_slot=ground_entry.raw_action();
                    match begin_left_hand_action(&mut equipment, &items, raw_slot, run.ticks + 1) {
                        LeftHandStart::Throw5A => {
                            clear_held_action_input(&mut intent);
                            player_request!(0xa3);
                            contacts.clear();
                            intent.camera_distance_active = false;
                            stride.moving = false;
                            let entry = motion.held_throw_entry("THROW5A");
                            body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
                            stride.last_root = motion.held_throw_steps("THROW5A").expect("loaded PC left throw clip")[0];
                            info!("Hawk THROW5A selected at tick {}", run.ticks + 1);
                            jump_motion.telemetry.record_event(
                                run.ticks + 1, "left_throw_start",
                                &format!("item_slot={:?} clip=THROW5A", equipment.left),
                            );
                        }
                        LeftHandStart::ReleaseBoth => {
                            clear_held_action_input(&mut intent);
                            let points = (if let Some(cache)=jump_motion.frame_geometry.as_deref(){
                                cache.bound_hands(id.actor,&jump_motion.assets,camera.pose())
                            }else{
                                let pose=visual.expect("left-hand release requires the actual cached logical pose");
                                jump_motion.assets.enemy_held_release_points(*character,&pose.clip,pose.frame,
                                    prior_pose.position,prior_pose.heading,camera.pose())
                            }).unwrap_or_else(|error| panic!("PC left-hand release pose: {error}"));
                            equipment.release_hands(&mut items, points[0], points[1])
                                .unwrap_or_else(|error| panic!("PC left-hand release: {error}"));
                            player_request!(0x45);
                            stride.moving = false;
                            contacts.clear();
                stride.stand_frame = Some(0);
                            stride.last_root = motion.player_idle_steps("STBY1")[0];
                            body.velocity = Vec2::ZERO;
                            info!("Hawk released left-hand item at tick {}", run.ticks + 1);
                            jump_motion.telemetry.record_event(
                                run.ticks + 1, "left_release",
                                &format!("point={:?}", points[1]),
                            );
                        }
                        other => warn!("left-hand secondary action skipped: {other:?}"),
                    }
                } else if kind == AttackKind::Punch {
                    let raw_slot = ground_entry.raw_action();
                    match begin_left_hand_use(&mut equipment, &mut items, raw_slot, run.ticks + 1) {
                        ActionStart::Started => {
                        player_request_named!(equipment.held_action.expect("selected left action").clip);
                        contacts.clear();
                            intent.camera_distance_active = false;
                            clear_held_action_input(&mut intent);
                            stride.moving = false;
                            let action = equipment.held_action.expect("left-hand shooting action selected");
                            let entry = motion.held_shoot_entry(action.clip);
                            body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
                            stride.last_root = motion.held_shoot_steps(action.clip)[0];
                            jump_motion.telemetry.record_event(
                                run.ticks + 1, "left_shot_start",
                                &format!("clip={} item_slot={:?} remaining_uses={:?}",
                                    action.clip, equipment.left,
                                    equipment.left.and_then(|slot| items.slots.get(slot)).map(|item| item.use_count)),
                            );
                        }
                        ActionStart::Exhausted { sound_id } => {
                            clear_held_action_input(&mut intent);
                            body.velocity = Vec2::ZERO;
                            jump_motion.sounds.push(sound_id as i32, 0xff, 0x1800);
                        }
                        ActionStart::MovementGate => {
                            jump_motion.telemetry.record_event(
                                run.ticks + 1, "left_shot_movement_gate",
                                &format!("slot={raw_slot:#x}"),
                            );
                        }
                        other => warn!("left-hand primary action skipped: {other:?}"),
                    }
                } else {
                    warn!("left-hand {kind:?} has no connected source action");
                }
                break 'selection;
            }
            if kind == AttackKind::Punch {
                match begin_right_hand_use(&mut equipment, &mut items, run.ticks + 1) {
                    ActionStart::Started => {
                        player_request_named!(equipment.held_action.expect("selected right action").clip);
                        //44FD7D selects9F before arming the same held alias.
                        //40EFD0 reads the cached skeletal pose; no new throw
                        //pose is decoded until the later animation pass.
                        if let Some((slot,arm))=held_item_actions::right_hand_grenade_arming(&equipment,&items){
                            let kind=character.player_source_kind().expect("player character has source kind");
                            let joint=if kind==2{3}else{2};
                            let point=if let Some(cache)=jump_motion.frame_geometry.as_deref(){cache.bound_view(id.actor).and_then(|v|v.joint(&jump_motion.assets,joint,camera.pose()))}else{jump_motion.assets.simulation_joint_point_fixed(*character,
                                visual.expect("grenade throw requires cached player pose"),joint,
                                [body.source_position.x,0,body.source_position.z],heading.index,camera.pose())}
                                .expect("source grenade fuse joint");
                            items.arm_grenade(slot,arm.fuse_ticks).expect("source held grenade arming");
                            jump_motion.effects.grenade_arming_effect(i32::from(kind),heading.index as i16,point,&mut combat);
                            jump_motion.telemetry.record_event(run.ticks+1,"grenade_armed",
                                &format!("item_slot={slot} fuse={} joint={joint} point={point:?}",arm.fuse_ticks));
                        }
                        contacts.clear();
                            intent.camera_distance_active = false;
                        let action = equipment.held_action.unwrap();
                        if matches!(action.clip, "BAT1" | "BAT2" | "KNIFE2") {
                            intent.consume_strike();
                        } else {
                            clear_held_action_input(&mut intent);
                        }
                        stride.moving = false;
                        let entry = match action.clip {
                            "SHOOT1" => motion.shoot_entry,
                            "SHOOT2" => motion.held_shoot_entry("SHOOT2"),
                            "SHOOT3" => motion.rocket_entry,
                            "THROW2A" | "THROW3A" => motion.held_throw_entry(action.clip),
                            _ => motion.held_melee_entry(action.clip),
                        };
                        body.velocity =
                            motion_math.displacement(entry, heading.index) / delta_secs;
                        stride.last_root = match action.clip {
                            "SHOOT1" => motion.shoot_steps[0],
                            "SHOOT2" => motion.held_shoot_steps("SHOOT2")[0],
                            "SHOOT3" => motion.rocket_steps[0],
                            "THROW2A" | "THROW3A" => motion
                                .held_throw_steps(action.clip)
                                .expect("loaded PC throw clip")[0],
                            _ => motion.held_melee_steps(action.clip)[0],
                        };
                        info!("Hawk {} selected at tick {}", action.clip, run.ticks + 1);
                    }
                    ActionStart::Unsupported(model) => {
                        body.velocity = Vec2::ZERO;
                        warn!("held model {model:#x} has no connected Bevy use effect");
                    }
                    ActionStart::Exhausted { sound_id } => {
                        clear_held_action_input(&mut intent);
                        body.velocity = Vec2::ZERO;
                        jump_motion.sounds.push(sound_id as i32, 0xff, 0x1800);
                        info!("exhausted pistol requested PC sound {sound_id:#x} at tick {}", run.ticks + 1);
                    }
                    ActionStart::EmptyHand => unreachable!("checked right hand"),
                    ActionStart::MovementGate => unreachable!("right-hand use has no source movement gate yet"),
                }
            } else if matches!(kind,AttackKind::Kick|AttackKind::Grab) {
                match begin_right_hand_throw(&mut equipment, &items, ground_entry.raw_action(), run.ticks + 1) {
                    ActionStart::Started => {
                        clear_held_action_input(&mut intent);
                        player_request_named!(equipment.held_action.expect("selected throw action").clip);
                        contacts.clear();
                            intent.camera_distance_active = false;
                        stride.moving = false;
                        let action = equipment.held_action.expect("throw action selected");
                        let entry = motion.held_throw_entry(action.clip);
                        body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
                        stride.last_root = motion.held_throw_steps(action.clip).expect("loaded throw clip")[0];
                        info!("Hawk {} selected at tick {}", action.clip, run.ticks + 1);
                    }
                    other => warn!("held-item throw failed to start: {other:?}"),
                }
            } else {
                body.velocity = Vec2::ZERO;
                warn!("held-item {kind:?} action has no connected Bevy effect");
            }
            break 'selection;
        }
    }
    if shared_pickup && (fighter.attack.is_some()
        || !player_ground_action::allows_pickup(ground_entry.raw_action())) {
        jump_motion.telemetry.record_pickup_admission(run.ticks+1,&format!("character={character:?} raw_action={} candidate=not_scanned result=source_action_gate attack_active={} left={:?} right={:?}",ground_entry.raw_action(),fighter.attack.is_some(),equipment.left,equipment.right));
    }
    let explicit_item = matches!(explicit_target, Some(pickup_prompt::InteractionTarget::Item { .. }));
    if fighter.attack.is_none() && ((shared_pickup && intent.queued_attack == Some(AttackKind::Punch)) || explicit_item)
        && player_ground_action::allows_pickup(ground_entry.raw_action())
    {
        let selected = items.nearby_for_character(
            collision.executable(),
            body.source_position,
            heading.index,
            equipment.left,
            equipment.right,
            *character,
        );
        // Once the PC selector runs, never transfer the press to a different
        // item if the prompt went stale (including a co-op partner taking it).
        if explicit_item { intent.action_buffers.interaction = None; }
        match selected {
            Ok(Some(slot)) if explicit_item && !items.slots.get(slot).is_some_and(|item|
                explicit_target == Some(pickup_prompt::InteractionTarget::Item { slot, model: item.model_id })) => {
                jump_motion.telemetry.record_event(run.ticks+1, "interact_unavailable",
                    &format!("player={} expected={explicit_target:?} selected={slot}", id.owner.index()+1));
            }
            Ok(Some(slot)) => {
                let candidate = items.slots.get(slot).map_or_else(
                    || "model=missing location=missing y=missing uses=missing".to_owned(),
                    |item| format!("model={:#x} location={:?} xyz=[{},{},{}] uses={}",
                        item.model_id,item.location,item.position.x,item.y_fixed,item.position.z,item.use_count));
                let detail=format!("character={character:?} raw_action={} facing_action={facing_source_action} heading={} desired={} movement={effective_movement:?} primary_held={} candidate={slot} {candidate} left={:?} right={:?} pending_before={:?}",
                    ground_entry.raw_action(),heading.index,heading.contact_state().1,intent.primary_held,equipment.left,equipment.right,equipment.pending);
                let admission=equipment.begin_pickup_outcome(&items,slot,run.ticks+1);
                let result=match admission{Ok(())=>"accepted",Err(reason)=>reason};
                jump_motion.telemetry.record_pickup_admission(run.ticks+1,&format!("{detail} result={result} pending_after={:?} selected_action={:?}",equipment.pending,equipment.animation.map(|a|a.slot)));
                if admission.is_ok() {

                player_request!(i32::from(equipment.animation.expect("selected pickup").slot));
                contacts.clear();
                let animation = equipment.animation.unwrap();
                //Pickup selection and animation use the same committed facing.
                stride.moving = false;
                clear_held_action_input(&mut intent);
                body.velocity = motion_math
                    .displacement(motion.pickup_entry(animation.clip), heading.index)
                    / delta_secs;
                info!(
                    "picked item candidate slot={slot} model={} at tick {}",
                    items.slots[slot].model_id,
                    run.ticks + 1
                );
                break 'selection;
            }
                }
            Ok(None) => jump_motion.telemetry.record_pickup_admission(run.ticks+1,
                &format!("character={character:?} raw_action={} candidate=none result=source_selector_no_candidate left={:?} right={:?}",ground_entry.raw_action(),equipment.left,equipment.right)),
            Err(error) => {jump_motion.telemetry.record_pickup_admission(run.ticks+1,&format!("candidate=error result=source_selector_error detail={error}"));error!("item selector failed: {error}");},
        }
    }
        if stride.turn_frame.is_some() {post=PlayerPost::Exclusive;break 'selection;}
    let mut reverse_facing = false;
    if effective_movement != Vec2::ZERO {
        let base_slot = if fighter.attack.is_some() {
            0
        } else if stride.jump.is_some() {
            0x9e
        } else if stride.moving {
            if stride.running { 0x57 } else { 0x52 }
        } else {
            0x45
        };
        // 00440d40 snapshots the camera produced after the prior motion pass
        // for 0044e970's current-frame control update.
        let reverse=action_reverse;
        reverse_facing=reverse;
        //44F3FD handles sprint before the reverse-WALK turn request.
        //Facing still uses the old action above; ROT is selected only when
        //the intervening ground entry actually chose that turn.
        if reverse && base_slot == 0x45 && fighter.attack.is_none() && ground_entry.is_turning() {
            // 00437a60 preloads ROT1's selection root for this 00438670 pass.
            // The decoded frame-zero root starts on the following update.
            player_request_named!("ROT1");
            contacts.clear();
            stride.turn_frame = Some(0);
            stride.stand_frame = None;
            body.velocity =
                motion_math.displacement(motion.turn_entry, heading.index) / delta_secs;
            stride.last_root = motion.turn_steps[0];
            break 'selection;
        }
    }
        if stride.jump.is_some() {post=PlayerPost::Exclusive;break 'selection;}
    let mut chained_entry = match player_attack_requests::chain_unarmed(player_attack_requests::RequestContext {owner:id.owner,
            character: *character, fighter: &mut fighter, stride: &mut stride,
            equipment: &mut equipment, intent: &mut intent, contacts: &mut contacts,
            carry: &mut carry_state, completion:&mut completion, selection: &mut action_selection,
            art: &jump_motion.assets, motion: &motion, items: &items,
            telemetry: &mut jump_motion.telemetry, tick: run.ticks + 1,
        }) {
        Ok(entry) => entry,
        Err(error) => { error!("player request identity: {error}");return None; }
    };
    //ConfiguredY is contextual: standing18/19, walking44E7F0. KeyI
    //remains the modern explicit rear-strike shortcut to the same selector.
    match player_attack_requests::select_backfist(player_attack_requests::RequestContext {owner:id.owner,
            character: *character, fighter: &mut fighter, stride: &mut stride,
            equipment: &mut equipment, intent: &mut intent, contacts: &mut contacts,
            carry: &mut carry_state, completion:&mut completion, selection: &mut action_selection,
            art: &jump_motion.assets, motion: &motion, items: &items,
            telemetry: &mut jump_motion.telemetry, tick: run.ticks + 1,
        },ground_entry,effective_movement,&grapple) {
        Ok(Some(entry))=>chained_entry=Some(entry), Ok(None)=>{},
        Err(error)=>{error!("player request identity: {error}");return None;}
    }
    let mut selected_entry=None;
    if fighter.attack.is_none() && ground_entry.is_running() {
        if let Some(request) = player_attack_requests::running_request(intent.queued_attack,
            player_action_selection::running_secondary_allowed(&carry_state)).filter(|request|request.side==player_attack_requests::RequestSide::BeforeFrameEvents) {
            selected_entry = Some(player_attack_requests::begin_running(player_attack_requests::RequestContext {owner:id.owner,
            character: *character, fighter: &mut fighter, stride: &mut stride,
            equipment: &mut equipment, intent: &mut intent, contacts: &mut contacts,
            carry: &mut carry_state, completion:&mut completion, selection: &mut action_selection,
            art: &jump_motion.assets, motion: &motion, items: &items,
            telemetry: &mut jump_motion.telemetry, tick: run.ticks + 1,
        }, request));
        }
    }
    // 44F97A/44FEDx select the first live collider before consulting the
    // selected actor's canonical action (44F9B6/44FEDB).
    let standing_attack = !grounded_kick_chord && fighter.attack.is_none()
        && (intent.queued_attack == Some(AttackKind::Punch)
            || (!ground_entry.is_running() && intent.queued_attack == Some(AttackKind::Kick)));
    let collider_low = if standing_attack {
        let props = jump_motion.props.p0();
        match collision.ground_attack_probe(
            body.source_position,
            heading.index,
            run.exit_barrier_open(),
            run.section == StageSection::GateOpened,
            props.iter().map(|prop| (prop.collision_order, prop.collision_code)),
        ) {
            Ok((selects_low, face)) => {
                if let Some(side) = face {
                    run.last_object_contact_side = i32::from(side);
                }
                selects_low
            }
            Err(error) => {
                error!("ground attack collision probe: {error}");
                return None;
            }
        }
    } else {
        false
    };
    let low_target = grounded_kick_chord || collider_low || (standing_attack &&
        source_direction.front
        && source_direction.front_error > -0x4000
        && source_direction.front_error < 0x4000
        && {
            let selected = grapple_enemies.entities.iter()
                .find(|(_,slot)|slot.0==source_direction.target_slot);
            let owned = if let Some((entity,_))=selected {
                match owned_npc_action(&grapple_enemies.dedicated_actions,entity) {
                    Ok(action)=>action.map(|(raw,_)|raw),
                    Err(error)=>{error!("low-target action owner: {error}");return None;}
                }
            } else {None};
            let raw = owned.or_else(||grapple_enemies.reactions.iter()
                .find(|(slot,_)|slot.0==source_direction.target_slot)
                .map(|(_,reaction)|reaction.clip.source_slot()));
            matches!(raw,Some(0xfc|0xfd|0xed|0xee|0xef))
        });
    match player_attack_requests::select_standing(player_attack_requests::RequestContext {owner:id.owner,
            character: *character, fighter: &mut fighter, stride: &mut stride,
            equipment: &mut equipment, intent: &mut intent, contacts: &mut contacts,
            carry: &mut carry_state, completion:&mut completion, selection: &mut action_selection,
            art: &jump_motion.assets, motion: &motion, items: &items,
            telemetry: &mut jump_motion.telemetry, tick: run.ticks + 1,
        },low_target,ground_entry.is_running()) {
        Ok(Some(entry))=>selected_entry=Some(entry), Ok(None)=>{},
        Err(error)=>{error!("player request identity: {error}");return None;}
    }
        post=PlayerPost::Ground{ground_entry,preselected_movement,reverse_facing,
            source_direction,chained_entry,selected_entry};
    }
    //37A60 admission belongs to the semantic action owner, not alias lookup.
    let selected_frame=if entry_selection_admitted {
        match player_frame_events::request_frame_candidate(&action_selection,*character,&jump_motion.assets){
            Ok(candidate)=>candidate,Err(error)=>{error!("player selection frame: {error}");return None;}
        }
    }else{None};
    let events=selected_frame.map(|frame|frame.flags)
        .unwrap_or_else(||current_clip.map_or(0,|(clip,frame)|motion.player_event(clip,frame)));
    //44FF78 follows current first-frame decode and precedes every43A720.
    if events&0x800!=0 {contacts.clear();}
    let contact_action=selected_frame.map(|frame|frame.action).unwrap_or(raw_action);
    Some(PreparedPlayer{events,contact_action,completion_frame:completion.pending.and_then(|_|visual.cloned()),effective_movement,final_proximity_locked,physical_hold_facing,
        prepared_ground_facing,action_selection,post})
}
pub(super) fn resume_actor(
    id: PlayerControllerIdentity,
    actor: PlayerControllerActor<'_>,
    intent: &mut PlayerIntent,
    prior_pose: PlayerPoseBeforeUpdate,
    services: PlayerControllerServices<'_, '_, '_, '_, '_, '_, '_>,
    prepared: PreparedPlayer,
) {
    let PlayerControllerActor {mut fighter, mut body, mut stride, mut heading,
        mut equipment, visual, mut contacts, mut electrical, elevation,
        mut carry_state, mut completion, mut action_audio} = actor;
    let PlayerControllerServices {dev, mut run, motion, damage, motion_math,
        mut collision, mut jump_motion, mut items, mut combat, mut grapple,
        mut shared_aim, bike_aim_candidates, camera, delta_secs,
        mut grapple_enemies, mut lives, mut terminal, cooperative, dead_fall_completed, frame_geometry} = services;
    let mut intent = intent;
    let entity = id.entity;
    let character = &id.character;
    let PreparedPlayer{events:retained_events,contact_action:_,completion_frame,effective_movement,final_proximity_locked,
        physical_hold_facing,prepared_ground_facing,mut action_selection,post}=prepared;
    let Some(player_kind)=character.player_source_kind() else{return;};


    let current_clip = if let Some(reaction) = stride.reaction {
        Some((reaction.clip.name(), reaction.frame.saturating_sub(1)))
    } else if let Some(pickup) = equipment.animation {
        Some((pickup.clip, pickup.frame))
    } else if let Some(action) = equipment.held_action {
        Some((action.clip, action.frame))
    } else if let Some(attack) = fighter.attack {
        Some((attack.clip.name(&motion), attack.frame.saturating_sub(1) as usize))
    } else if let Some(jump) = stride.jump {
        Some(("JUMP1", jump.frame))
    } else if let Some(frame) = stride.turn_frame {
        Some((equipment.held_turn_clip(&items), frame.saturating_sub(1)))
    } else if stride.moving {
        Some((
            if stride.running { equipment.held_run_clip(&items) } else { equipment.held_walk_clip(&items) },
            stride.frame.saturating_sub(1),
        ))
    } else {
        None
    };
    let current_clip=if completion.pending.is_some(){completion_frame.as_ref().map(|pose|(pose.clip.as_str(),pose.frame)).or(current_clip)}else{current_clip};
    let current_clip=current_clip.or_else(||visual.map(|pose|(pose.clip.as_str(),pose.frame)));
    if let Some((clip, frame))=current_clip {
    if retained_events&0x1000!=0 && motion.player_event(clip,frame)&0x8000!=0 && equipment.held_action.is_none()
        && !fighter.attack.is_some_and(|attack|attack.clip.name(motion)=="360SPIN") {
        let action=match player_action_slot_for_owner(id.owner,&fighter,&stride,&equipment,&grapple,
            |name|jump_motion.assets.held_victim_action_slot_for(*character,name),&items,motion){
            Ok(action)=>action,Err(error)=>{error!("player ribbon event action: {error}");return;}
        };
        match jump_motion.assets.player_trail_style_for(*character,action){
            Ok(Some(style))=>jump_motion.trails.start(id.actor.0,style),Ok(None)=>{},
            Err(error)=>{error!("player ribbon event: {error}");return;}
        }
    }
        if clip == "THROW1" && retained_events & 0x1000!=0 {
            let Some(count)=fighter.attack.map(|a|a.event_count)else{error!("THROW1 event has no canonical attack count");return};
            if let Err(error)=selected_hold_events::overhead(id.owner,player_kind,count,heading.index,
                frame_geometry.view(entity,id.actor),&grapple_enemies,&jump_motion.assets,camera.pose(),
                &mut items,&mut jump_motion.effects,&mut combat,&mut jump_motion.sounds){
                error!("selected overhead throw event: {error}");return;
            }
        }
        if clip == "KNEE2" && retained_events & 0x1000!=0 {
            if let Err(error)=selected_hold_events::knee(player_kind,motion.player_event(clip,frame),heading.index,
                frame_geometry.view(entity,id.actor),&jump_motion.assets,camera.pose(),
                &mut items,&mut jump_motion.effects,&mut combat,&mut jump_motion.sounds){
                error!("selected knee event: {error}");return;
            }
        }
        if clip == "360SPIN" && retained_events & 0x1000!=0 {
            let flags = motion.player_event(clip, frame);
            if flags & 0x8000 != 0 {
                match jump_motion.assets.player_trail_style_for(*character,0x21){
                    Ok(Some(style))=>jump_motion.trails.start(id.actor.0,style),Ok(None)=>{},
                    Err(error)=>{error!("selected special trail: {error}");return;}
                }
            } else if flags & 0x800 != 0 {
                let voice=pc_combat_audio::actor_attack_voice(player_kind,true,combat.shared_random_word());
                jump_motion.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
            } else if player_kind==2 {
                let point=[body.source_position.x,0,body.source_position.z];
                if jump_motion.effects.source_owned_blast(0x25c,point,i16::from(id.actor.0)).is_some(){
                    jump_motion.sounds.push(0x13,0x80,0x1800);
                    run.prop_effect_frames=16;
                    if let Err(error)=player_special_slam::splash(player_special_slam::Owner{entity,kind:player_kind,
                        fighter:&mut fighter,equipment:&mut equipment,position:point},&mut grapple_enemies,
                        player_special_slam::Services{art:&jump_motion.assets,camera:&camera,rules:&damage,geometry:&frame_geometry,
                            exe:collision.executable(),items:&mut items,effects:&mut jump_motion.effects,
                            combat:&mut combat,sounds:&mut jump_motion.sounds,god_mode:dev.god_mode}){
                        error!("selected special slam: {error}");return;
                    }
                }
            }
        }

        let throw_slot = HeldStrike::from_clip(clip)
            .map(|strike| i32::from(strike.source_slot()))
            .or_else(|| match clip {
            "PUNCH1" => Some(0), "PUNCH2" => Some(1), "PUNCH3" => Some(2),
            "KICK1" => Some(0x1a), "KICK2" => Some(0x1b), "KICK3" => Some(0x1c),
            "BFIST1" => Some(0x18), "BFIST2" => Some(0x19),
            "HEAD1" => Some(0x22),
            "THROW2A" => Some(0x9f),
            "THROW3A" => Some(0xa1),
            _ => None,
        });
        if let Some(sound) = (retained_events & 0x1000 != 0).then_some(throw_slot).flatten().and_then(|slot| {
            pc_audio::unarmed_player_frame_sound(slot, (motion.player_event(clip, frame)|0x1000) as i32, player_kind)
        }) {
            jump_motion.sounds.push_request(sound);
        }
        if clip=="SLIDE1" && retained_events & 0x1000!=0 {
            let Some(count)=fighter.attack.map(|attack|attack.event_count)else{
                error!("slide event has no canonical attack counter");return;
            };
            action_audio.slide_frame(player_kind,count,motion.player_event(clip,frame),&mut jump_motion.sounds);
            jump_motion.effects.player_slide_dust([body.source_position.x,body.source_position.z],&mut combat);
        }
        if clip=="JUMPS1" && retained_events & 0x1000!=0 {
            let event=motion.player_event(clip,frame);
            let request=pc_combat_audio::actor_attack_voice(player_kind,event&0x800!=0,combat.shared_random_word());
            jump_motion.sounds.push(request.id as i32,request.volume as i32,request.pitch as i32);
        }
        //4103B0 returns from8000 trail before either408F00/408FD0 voice.
        if matches!(clip, "JUMP1" | "KICK4" | "JUMPS2") && retained_events & 0x1000 != 0
            && (clip != "KICK4" || motion.player_event(clip, frame) & 0x8000 == 0) {
            let event = motion.player_event(clip, frame);
            let word = combat.shared_random_word();
            let request = if event & 0x800 != 0 {
                pc_audio::player_jump_flagged_callback_sound(player_kind, word)
            } else {
                pc_audio::player_jump_callback_sound(player_kind, word)
            };
            jump_motion.sounds.push_request(request);
            info!("Hawk JUMP1 sound at tick {}: rng={word} id={:#x}", run.ticks + 1, request.id);
        }
        if clip == "DRINK" && retained_events & 0x1000 != 0 {
            let event = motion.player_event(clip, frame);
            let right_model = equipment.right.and_then(|slot| items.slots.get(slot))
                .map(|item| item.model_id);
            match drink_frame_effect(event, right_model) {
                DrinkFrameEffect::None => {}
                DrinkFrameEffect::Sound(request) => jump_motion.sounds.push_request(request),
                DrinkFrameEffect::SpendAndRelease { right_model_after } => {
                    let points = (if let Some(cache)=jump_motion.frame_geometry.as_deref(){cache.bound_hands(id.actor,&jump_motion.assets,camera.pose())}else{jump_motion.assets.player_held_release_points(
                        clip, frame, prior_pose.position, prior_pose.heading,
                        camera.pose(),
                    )});
                    match points {
                        Ok([right, left]) => {
                            if let Some(slot) = equipment.right {
                                items.slots[slot].change_model(right_model_after);
                            }
                            if let Err(error) = equipment.release_hands(&mut items, right, left) {
                                error!("PC DRINK item release: {error}");
                            } else {
                                jump_motion.telemetry.record_event(
                                    run.ticks + 1, "drink_release",
                                    &format!("model={right_model_after:#x} right={right:?} left={left:?}"),
                                );
                            }
                        }
                        Err(error) => error!("PC DRINK hand points: {error}"),
                    }
                }
            }
        }
        if clip == "SHOOT1" && retained_events & 0x1000 != 0
            && equipment.held_action.is_some_and(held_item_actions::HeldAnimation::should_eject_casing) {
            // The player and enemies dispatch the same 00411750 callback
            // into the same 16-record action-effect ring.
            let casing_joint=if player_kind==2 {3}else{2};
            match if let Some(cache)=jump_motion.frame_geometry.as_deref(){cache.bound_view(id.actor).and_then(|v|v.joint(&jump_motion.assets,casing_joint,camera.pose()))}else{jump_motion.assets.player_attack_point_fixed(
                clip, frame, casing_joint, body.position, heading.index, camera.pose(),
            )} {
                Ok(point) => {
                    if let Err(error) = jump_motion.effects.shot_action_effect(
                        i32::from(player_kind), heading.index, point, &mut combat,
                    ) {
                        error!("selected player SHOOT1 effect: {error}");
                    }
                }
                Err(error) => error!("selected player SHOOT1 joint: {error}"),
            }
        }
        if retained_events & 0x1000!=0 {
            if clip=="SHOOT2" && equipment.held_action.is_some() {
                //C1→411850 emits every event, independently of field54.
                let actor_kind=character.player_source_kind().expect("player firearm identity");
                let joint=if actor_kind==2 {3}else{2};
                let point=jump_motion.frame_geometry.as_deref()
                    .ok_or_else(||"SHOOT2 requires prepared frame geometry".to_string())
                    .and_then(|cache|cache.bound_view(id.actor))
                    .and_then(|view|view.joint(&jump_motion.assets,joint,camera.pose()));
                match point.and_then(|point|jump_motion.effects.shotgun_action_effect(actor_kind,heading.index,point,&mut combat)) {
                    Ok(_)=>{},Err(error)=>error!("player SHOOT2 action effect: {error}"),
                }
            } else if clip=="SHOOT5" && equipment.held_action.is_some_and(|action|action.event_count==0) {
                //C4→411820 is an event-time pump sound, not another shot.
                jump_motion.sounds.push(0x1d,0xff,0x1800);
            }
        }
        if clip == "FALL1" && retained_events & 0x1000 != 0 {
            jump_motion.effects.reaction_ground([body.source_position.x,body.source_position.z]);
            // PC 0044e970 dispatches 00410510 from HAWK.ADT frame 13.
            // 00410510 applies the owner's FALL1 strength twice, with
            // 00408e30's sound pitch draw between those damage calls.
            let owner = stride.reaction.and_then(|reaction| reaction.owner_slot);
            for hit in 0..2 {
                if !dev.god_mode
                    && let Some((attacker_slot, _, attacker, _,..)) = grapple_enemies.nearby
                        .iter()
                        .find(|(slot, ..)| Some(slot.0) == owner)
                {
                    match damage.fall_impact(
                        attacker_slot.0,
                        id.actor.0,
                        attacker.stats,
                        fighter.stats,
                        fighter.health,
                        fighter.hit_total,
                    ) {
                        Ok(outcome) => {
                            fighter.health = i32::from(outcome.health);
                            fighter.last_damage_from = owner;
                            fighter.hit_total = outcome.hit_total;
                            info!("Hawk FALL1 event hit {} at tick {}: hp={} total={}",
                                hit + 1, run.ticks, fighter.health, fighter.hit_total);
                        }
                        Err(error) => error!("cannot apply PC Hawk FALL1 event: {error}"),
                    }
                }
                if hit == 0 {
                    let word = combat.shared_random_word();
                    if let Some(sound) = pc_combat_audio::actor_reaction_sound(player_kind, word) {
                        jump_motion.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
                        info!("Hawk FALL1 event sound at tick {}: rng={word} {sound:?}", run.ticks);
                    }
                }
            }
        }
        if retained_events&0x1000!=0 && equipment.held_action.is_some_and(|action|
            action.source_slot().is_some_and(fighting_force_pc_core::pc_attack_frame_callback::generic_swoosh_callback_slot)) {
            if let Some(sound)=pc_audio::generic_swoosh_sound(u32::from(motion.player_event(clip,frame))) {
                jump_motion.sounds.push_request(sound);
            }else{jump_motion.trails.start(id.actor.0,crate::action_trails::TrailStyle::HeldWeapon);}
        }
        //450729 increments the CURRENT action count after its1000 callback.
        //Selection resets the same held owner;1F9 explicitly starts at1.
        if retained_events & 0x1000!=0 {
            if let Some(action)=equipment.held_action.as_mut(){action.count_event();}else if let Some(attack)=fighter.attack.as_mut(){attack.event_count=attack.event_count.wrapping_add(1);}
        }
        //45084E is the common cached-event2000 branch, not a clip-name list.
        if retained_events & 0x2000 != 0 {
            let prepared=player_jump::prepare_special(collision.executable(),body.source_position,
                effective_movement,camera.current,&mut stride.special_speed);
            let resolved=prepared.and_then(|proposal|proposal.map(|proposal|{
                let mut props=jump_motion.props.p1();
                player_special_map::resolve(player_special_map::PlayerMap{owner:id.owner,character:*character,
                    props:&mut props,collision:&mut collision,run:&mut run,stage:&jump_motion.stage,
                    sequence:jump_motion.sequence.as_deref_mut(),fighter:&mut fighter,body:&body,stride:&stride,
                    equipment:&equipment,grapple:&grapple,art:&jump_motion.assets,contacts:&mut contacts,
                    items:&mut items,effects:&mut jump_motion.effects,combat:&mut combat,sounds:&mut jump_motion.sounds,
                    heading:heading.index,camera:camera.current,
                },proposal)
            }).transpose());
            match resolved{
                // 45084E..450930 resolves map callbacks before checking
                // the JUMP1 projection. A refusal discards only the position.
                Ok(Some(_)) if stride.jump.is_some() && id.travel_blocked(collision,
                    body.source_position, heading.index, Travel::Jump { speed: stride.special_speed }) => {}
                Ok(Some(position))=>{body.source_position=position;body.position=position.world();}
                Ok(None)=>{},
                Err(error)=>{error!("player inline special motion at tick{}: {error}",run.ticks+1);return;}
            }
        }
    }
    player_frame_events::emit_step_event(retained_events,player_kind,&mut combat,&mut jump_motion.sounds);
    //450A76 checks the LIVE action after nested43A720/1000/step callbacks.
    //43C240 uses the pre-input cached joint; it precedes45119C completion.
    if retained_events&0x2000!=0{
        let live_action=match player_action_slot_for_owner(id.owner,&fighter,&stride,&equipment,&grapple,
            |name|jump_motion.assets.held_victim_action_slot_for(*character,name),&items,motion){
            Ok(action)=>action,Err(error)=>{error!("screen impact action identity: {error}");return;}};
        if let Some(joint)=fighting_force_pc_core::pc_kick_object_effect::requested_joint(player_kind,live_action,retained_events){
            let scene_possible=match jump_motion.screens.may_have_screen(&jump_motion.stage.stage_id){
                Ok(possible)=>possible,Err(error)=>{error!("screen source content: {error}");return;}};
            if scene_possible{
            let point=match frame_geometry.view(entity,id.actor).joint(&jump_motion.assets,joint,camera.pose()){
                Ok(point)=>point,Err(error)=>{error!("screen impact cached joint: {error}");return;}};
            if let Err(error)=jump_motion.screens.hit(&jump_motion.stage.stage_id,point,&mut run,&mut items,
                &mut jump_motion.effects,&mut combat,&mut jump_motion.sounds){error!("screen impact: {error}");return;}
            }
        }
    }
    if matches!(post,PlayerPost::Selected){return;}
    if let Some(attack)=fighter.attack{
        let raw=match attack.clip{AttackClip::Named(name)=>jump_motion.assets.held_victim_action_slot_for(*character,name).ok(),AttackClip::SourceSlot(slot)|AttackClip::SelectedHold(slot)=>Some(i32::from(slot))};
        if raw.is_some_and(|raw|player_action_completion::requested(&completion,raw)){
            fighter.attack=None;stride.completed_attack=Some(attack.clip);
        }
    }

    //Issue only at actual44E320 request sites. A same-tick selection observes
    //the preceding request, while frame advancement never writes+40.
    macro_rules! player_request {
        ($slot:expr) => { action_selection.request_with_completion(&mut carry_state,&mut completion,$slot,&equipment,&items,&motion) };
    }
    macro_rules! player_request_named {
        ($name:expr) => {{
            let slot=match jump_motion.assets.held_victim_action_slot_for(*character,$name){
                Ok(slot)=>slot,Err(error)=>{error!("player request identity: {error}");return;}
            };
            player_request!(slot)
        }};
    }

    //Exclusive callbacks consume the entry digital/42B9A0 projection, not a
    //new scan after item release, combo selection or action advancement.
    macro_rules! consume_exclusive_facing {
        () => {{
            let Some((mut projected,_,_,mut direction))=prepared_ground_facing else {
                jump_motion.telemetry.record_event(run.ticks+1,"exclusive_facing_unresolved","current player callback has no source facing preparation");
                error!("exclusive facing requires current source player scan");return;
            };
            if shared_aim.sampled_tick!=Some(run.ticks+1)||shared_aim.scanning_player!=Some(id.actor)||!shared_aim.source_action_known {
                jump_motion.telemetry.record_event(run.ticks+1,"exclusive_facing_unresolved","source scan provenance differs from current callback");
                error!("exclusive facing source scan provenance differs");return;
            }
            if final_proximity_locked {direction.front=false;direction.rear=false;}
            projected.index=player_proximity::aim_heading(projected.index,direction);
            *heading=projected;
            fighter.facing=enemy_steering::facing(heading.index);
        }};
    }
    if stride.reaction.is_none()&&grapple.active_for(id.owner).is_some_and(|pair|pair.attachment.holder_holds_victim()&&pair.phase==GrapplePhase::Reaching)
        && fighter.attack.is_none()
    {
        let raw=match player_action_selection::current_for_request_for_owner(id.owner,*character,&fighter,&stride,&equipment,
            &grapple,&jump_motion.assets,&items){Ok(raw)=>raw,Err(error)=>{error!("hold entry request: {error}");return;}};
        player_action_selection::PlayerActionSelection::admitted(raw,true)
            .request_with_completion(&mut carry_state,&mut completion,0x4a,&equipment,&items,&motion);
        stride.completed_attack=None;
        grapple.hold_for(id.owner, run.ticks + 1);
    }
    // Source44F5CB sampling and45070E callbacks precede every holding
    // continuation too. Newly selected follow-up frame0 waits for the next tick.
    if *character==CharacterId::Hawk&&stride.reaction.is_none()&&grapple.active_for(id.owner).is_some_and(|pair|pair.attachment.holder_holds_victim()&&pair.phase==GrapplePhase::Holding) {
        let hold_raw=match player_action_selection::current_for_request_for_owner(id.owner,*character,&fighter,&stride,&equipment,
            &grapple,&jump_motion.assets,&items){Ok(raw)=>raw,Err(error)=>{error!("holder request provenance: {error}");return;}};
        let mut hold_selection=player_action_selection::PlayerActionSelection::admitted(hold_raw,true);
        let mut completion_release = false;
        if let Some(phase) = stride.completed_attack.and_then(|clip| HeldStrike::from_clip(clip.name(&motion))) {
            stride.completed_attack = None;
            let repeats = grapple.active_for(id.owner).expect("holding pair").completed_repeats;
            let result = player_hold_actions::complete(phase, true,
                intent.linked_primary(run.ticks + 1), repeats);
            grapple.active_for_mut(id.owner).expect("holding pair").completed_repeats = result.completed_repeats;
            if result.reset_inputs { clear_held_action_input(&mut intent); }
            match result.next {
                AfterStrike::Hold => {
                    hold_selection.request_with_completion(&mut carry_state,&mut completion,0x4a,&equipment,&items,&motion);
                    grapple.hold_for(id.owner, run.ticks + 1);
                    body.velocity = Vec2::ZERO;
                    return;
                }
                AfterStrike::Strike(next) => {
                    hold_selection.request_with_completion(&mut carry_state,&mut completion,i32::from(next.source_slot()),&equipment,&items,&motion);
                    start_held_strike(next, &motion, &mut fighter, &mut body,
                        &mut stride, heading.index, &motion_math, delta_secs,&mut contacts);
                    jump_motion.telemetry.record_event(run.ticks+1, "grapple_strike",
                        &format!("hawk=0 action={} linked=true repeats={}", next.clip(), result.completed_repeats));
                }
                AfterStrike::HeadbuttRelease => completion_release = true,
                AfterStrike::Stand => unreachable!("completion is evaluated with a live holding pair"),
            }
        }
        if let Some(attack) = fighter.attack.filter(|attack| HeldStrike::from_clip(attack.clip.name(&motion)).is_some()) {
            let name = attack.clip.name(&motion);
            let clip = &motion.held_strikes[name];
            if attack.frame > 0 {
                let previous = attack.frame.saturating_sub(1) as usize;
                body.velocity = motion_math.displacement(clip.steps[previous.min(clip.steps.len()-1)], heading.index) / delta_secs;
                stride.last_root = clip.steps[(attack.frame as usize).min(clip.steps.len()-1)];
            }
            stride.moving = false;
            return;
        }
        body.velocity = Vec2::ZERO;
        stride.moving = false;
        let facing = physical_hold_facing.unwrap_or_else(||heading.carried_facing(effective_movement,camera.current));
        match if completion_release { Some(HoldAction::Headbutt) } else { player_hold_actions::select_hawk(HoldInput {
            front: facing.front, rear: facing.rear,
            release_or_throw: intent.contextual_buffered(run.ticks + 1),
            jump: intent.queued_jump,
            punch: intent.linked_primary(run.ticks + 1),
            kick: intent.secondary_buffered(run.ticks + 1),
        }) } {
            Some(HoldAction::RearRelease) => {
                let released_slot=grapple.active_for(id.owner).expect("holding pair").slot;
                            hold_selection.request_with_completion(&mut carry_state,&mut completion,0x45,&equipment,&items,&motion);
                grapple.rear_release_for(id.owner, run.ticks + 1);
                intent.camera_distance_active = false;
                stride.completed_attack = None;
                contacts.clear();
                stride.stand_frame = Some(0);
                fighter.attack = None;
                if let Some((entity,_))=grapple_enemies.entities.iter().find(|(_,s)|**s==released_slot)
                    && let Err(error)=dedicated_grab_release::apply(&mut grapple_enemies.dedicated_actions,
                        &mut grapple_enemies.dedicated_planning,entity,released_slot,dedicated_grab_release::Release::Rear,
                        run.ticks+1,&mut grapple,&jump_motion.assets,&mut grapple_enemies.commands,&mut grapple_enemies.histories.get_mut(entity).expect("release victim contact owner")) {
                    error!("dedicated player release: {error}");return;
                }

                jump_motion.telemetry.record_event(
                    run.ticks + 1,
                    "grapple_release",
                    "hawk=0 action=STBY1 target_action=STBY1 direction=rear",
                );
            }
            Some(HoldAction::Headbutt) => {
                let released_slot=grapple.active_for(id.owner).expect("holding pair").slot;
                if !completion_release { clear_held_action_input(&mut intent); }
                intent.applied_attack = Some(AttackKind::Grab);
                intent.camera_distance_active = false;
                grapple.neutral_release_for(id.owner, run.ticks + 1);
                jump_motion.telemetry.record_event(
                    run.ticks + 1,
                    "grapple_release",
                    "hawk=0 action=HEAD1 target_action=GRAB-1",
                );
                if let Some((entity,_))=grapple_enemies.entities.iter().find(|(_,s)|**s==released_slot)
                    && let Err(error)=dedicated_grab_release::apply(&mut grapple_enemies.dedicated_actions,
                        &mut grapple_enemies.dedicated_planning,entity,released_slot,dedicated_grab_release::Release::Neutral,
                        run.ticks+1,&mut grapple,&jump_motion.assets,&mut grapple_enemies.commands,&mut grapple_enemies.histories.get_mut(entity).expect("release victim contact owner")) {
                    error!("dedicated player release: {error}");return;
                }
                hold_selection.request_with_completion(&mut carry_state,&mut completion,0x22,&equipment,&items,&motion);
                contacts.clear();
                fighter.attack = Some(Attack { event_count: 0,
                    kind: AttackKind::Grab, suit_strike: None, clip: AttackClip::Named("HEAD1"),
                    duration: motion.head_steps.len() as u16,frame:0,
                });
                let entry = RootStep {
                    lateral: stride.last_root.lateral,
                    forward: motion.head_entry.forward,
                };
                body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
                stride.last_root = motion.head_steps[0];
                info!("Hawk released actor with HEAD1 at tick {}", run.ticks + 1);
            }
            Some(HoldAction::ForwardThrow) => {
                let target = grapple.active_for(id.owner).expect("holding player has a target").slot;
                let supported = grapple_enemies.characters.iter().any(|(slot, character)| {
                    *slot == target && motion.for_enemy(*character).suit_thrown_steps.is_some()
                });
                if !supported {
                    warn!("target slot {} has no verified THROWN9 binding", target.0);
                    intent.queued_attack = None;
                    return;
                }
                clear_held_action_input(&mut intent);
                intent.applied_attack = Some(AttackKind::Grab);
                intent.camera_distance_active = false;
                grapple.forward_throw_for(id.owner, run.ticks + 1);
                if let Some((entity,_))=grapple_enemies.entities.iter().find(|(_,s)|**s==target)
                    && let Err(error)=dedicated_grab_release::apply(&mut grapple_enemies.dedicated_actions,
                        &mut grapple_enemies.dedicated_planning,entity,target,dedicated_grab_release::Release::Forward,
                        run.ticks+1,&mut grapple,&jump_motion.assets,&mut grapple_enemies.commands,&mut grapple_enemies.histories.get_mut(entity).expect("release victim contact owner")) {
                    error!("dedicated player release: {error}");return;
                }

                stride.completed_attack = None;
                stride.stand_frame = None;
                hold_selection.request_with_completion(&mut carry_state,&mut completion,0xb3,&equipment,&items,&motion);
                contacts.clear();
                fighter.attack = Some(Attack { event_count: 0,
                    kind: AttackKind::Grab, suit_strike: None, clip: AttackClip::Named("THROW4"),
                    duration: motion.throw_steps.len() as u16,
                    frame: 0,
                });
                let entry = RootStep {
                    lateral: stride.last_root.lateral,
                    forward: motion.throw_entry.forward,
                };
                body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
                stride.last_root = motion.throw_steps[0];
                jump_motion.telemetry.record_event(
                    run.ticks + 1, "grapple_release", "hawk=0 action=THROW4 target_action=THROWN9",
                );
            }
            Some(action @ (HoldAction::Knee | HoldAction::Punch)) => {
                let phase = if action == HoldAction::Punch { HeldStrike::Windup } else { HeldStrike::Knee };
                clear_held_action_input(&mut intent);
                intent.applied_attack = Some(if action == HoldAction::Punch { AttackKind::Punch } else { AttackKind::Kick });
                intent.camera_distance_active = false;
                grapple.active_for_mut(id.owner).expect("holding pair").completed_repeats = 0;
                hold_selection.request_with_completion(&mut carry_state,&mut completion,i32::from(phase.source_slot()),&equipment,&items,&motion);
                start_held_strike(phase, &motion, &mut fighter, &mut body,
                    &mut stride, heading.index, &motion_math, delta_secs,&mut contacts);
                jump_motion.telemetry.record_event(run.ticks+1, "grapple_strike",
                    &format!("hawk=0 action={} target_action=GRAB-1 linked=true", phase.clip()));
            }
            Some(HoldAction::OverheadThrow) => {
                let target = grapple.active_for(id.owner).expect("holding pair").slot;
                let supported = grapple_enemies.characters.iter().any(|(slot, character)|
                    *slot == target && motion.for_enemy(*character).suit_overhead_thrown_steps.is_some());
                if !supported || jump_motion.assets.action_strength(0xb4).is_err() {
                    warn!("target slot {} has no verified THROWN1 binding/strength", target.0);
                    clear_held_action_input(&mut intent);
                    return;
                }
                clear_held_action_input(&mut intent);
                intent.applied_attack = Some(AttackKind::Grab);
                intent.camera_distance_active = false;
                grapple.overhead_throw_for(id.owner, run.ticks+1);
                if let Some((entity,_))=grapple_enemies.entities.iter().find(|(_,s)|**s==target)
                    && let Err(error)=dedicated_grab_release::apply(&mut grapple_enemies.dedicated_actions,
                        &mut grapple_enemies.dedicated_planning,entity,target,dedicated_grab_release::Release::Overhead,
                        run.ticks+1,&mut grapple,&jump_motion.assets,&mut grapple_enemies.commands,&mut grapple_enemies.histories.get_mut(entity).expect("release victim contact owner")) {
                    error!("dedicated player release: {error}");return;
                }

                let clip = &motion.held_strikes["THROW1"];
                hold_selection.request_with_completion(&mut carry_state,&mut completion,0xb1,&equipment,&items,&motion);
                contacts.clear();
                fighter.attack = Some(Attack { event_count: 0,kind:AttackKind::Grab,clip:AttackClip::Named("THROW1"),
                    suit_strike:None,duration:clip.steps.len() as u16,frame:0,});
                stride.completed_attack = None;
                stride.stand_frame = None;
                body.velocity = motion_math.displacement(RootStep {
                    lateral:stride.last_root.lateral,forward:clip.entry.forward,
                },heading.index)/delta_secs;
                stride.last_root=clip.steps[0];
                jump_motion.telemetry.record_event(run.ticks+1,"grapple_release",
                    "hawk=0 action=THROW1 target_action=THROWN1");
            }
            None => {}
        }
        return;
    }
    match selected_hold_world::advance(selected_hold_world::Actor{owner:id.owner,character:*character,intent:&mut intent,
        fighter:&mut fighter,body:&mut body,stride:&mut stride,heading:&mut heading,contacts:&mut contacts,
        carry:&mut carry_state,completion:&mut completion,equipment:&equipment},selected_hold_world::Services{art:&jump_motion.assets,
        motion:&motion,math:&motion_math,items:&items,tick:run.ticks+1,dt:delta_secs,camera:camera.current},
        &mut grapple_enemies,&mut grapple){
        Ok(true)=>return,Ok(false)=>{},Err(error)=>{error!("selected held action: {error}");return;}
    }
    if let Some(reaction) = stride.reaction {
        stride.jump = None;
        stride.stand_frame = None;
        match reaction.clip {
            hit_reaction::ReactionClip::FallRear
            | hit_reaction::ReactionClip::GetUpRear
            | hit_reaction::ReactionClip::GetUpFront => {}
            _ => consume_exclusive_facing!(),
        }
        fighter.facing = enemy_steering::facing(heading.index);
        let steps = motion.reaction_steps(reaction.clip);
        if let Some(step) = hit_reaction::movement_step(reaction, steps).filter(|_|!player_action_completion::requested(&completion,reaction.clip.source_slot())) {
            body.velocity = motion_math.displacement(step, heading.index) / delta_secs;
            stride.reaction = Some(HitReaction {
                frame: reaction.frame + 1,
                ..reaction
            });
        } else {
            if fighter.health<=0 && matches!(reaction.clip,hit_reaction::ReactionClip::FallRear|hit_reaction::ReactionClip::FallFront) {
                //451DD8 keeps the exhausted fall; dead actors do not GETUP.
                fighter.hit_total=0;
                if cooperative{*dead_fall_completed=true;}else{terminal.note_dead_fall_completion();}
                body.velocity=Vec2::ZERO;
                return;
            }
            if fighter.health>0&&matches!(reaction.clip,hit_reaction::ReactionClip::FallRear|hit_reaction::ReactionClip::FallFront){
                let tick=i32::try_from(run.ticks+1).expect("player source callback clock");
                fighting_force_pc_core::pc_actor_contact_status::living_fall_getup(&mut electrical.until_tick,tick);
            }
            if reaction.clip == hit_reaction::ReactionClip::GetUpFront {
                // PC 0044e970 turns the player half a revolution when
                // GETUP2 ends, before requesting STBY1.
                heading.finish_reverse_turn();
                fighter.facing = enemy_steering::facing(heading.index);
            }
            if player_action_completion::requested(&completion,reaction.clip.source_slot()){
                player_request!(reaction.clip.recovery().map_or(0x45,|clip|clip.source_slot()));
            }
            stride.reaction = reaction.clip.recovery().map(|clip| HitReaction {
                clip,
                owner_slot: reaction.owner_slot,
                frame: 1,
                entered_tick: run.ticks,
            });
            if stride.reaction.is_none() {
                // 0044e970 selects STBY1 when an ordinary hit or get-up
                // finishes. The next WALK/RUN request starts a new stride
                // instead of reusing a root from before the reaction.
                stride.moving = false;
                stride.frame = 12;
                let idle=match motion.equipped_idle_steps(&equipment,&items){Ok(idle)=>idle,Err(error)=>{error!("player equipped idle roots: {error}");return;}};
                stride.last_root=idle[0];
                stride.stand_frame = Some(1);
            }
            body.velocity = Vec2::ZERO;
        }
        return;
    }
    if fighter.stagger > 0.0 {
        body.velocity = Vec2::ZERO;
        return;
    }
    if equipment.animation.is_some() {
        let pickup = equipment.animation.unwrap();
        // 0044e970 suppresses nearby-actor aim for PICK1/PICK4A. Its
        // PICK2C follow-up permits it: original frame 2451 turns 552 -> 551.
        if !matches!(pickup.slot, 0x76 | 0x79) {
            consume_exclusive_facing!();
        }
        fighter.facing = enemy_steering::facing(heading.index);
        let old_clip = pickup.clip;
        let length = motion.pickup_steps(old_clip).map_or(0, |steps| steps.len());
        let pickup_complete=player_action_completion::requested(&completion,i32::from(pickup.slot));
        let pick2_finishing = pickup.slot == 0x77 && (pickup_complete || (pickup.selected_tick != run.ticks + 1 && pickup.frame + 1 >= length));
        let pickup_links_before=(equipment.left,equipment.right,equipment.pending);
        if let Err(error) = equipment.advance_for_character_completed(&mut items, run.ticks + 1, length, *character,pickup_complete) {
            error!("player pickup completion: {error}");
            return;
        }
        if equipment.animation.map(|action|action.slot)!=Some(pickup.slot){player_action_completion::selection_accepted(&mut completion);}
        let pickup_links_after=(equipment.left,equipment.right,equipment.pending);
        if pickup_links_after!=pickup_links_before || equipment.animation.map(|a|a.slot)!=Some(pickup.slot) {
            jump_motion.telemetry.record_event(run.ticks+1,"pickup_transition",&format!("character={character:?} from_action={} from_clip={} from_frame={} to_action={:?} to_clip={:?} links_before={pickup_links_before:?} links_after={pickup_links_after:?}",pickup.slot,pickup.clip,pickup.frame,equipment.animation.map(|a|a.slot),equipment.animation.map(|a|a.clip)));
        }
        let mut drink_started = false;
        if pick2_finishing && equipment.animation.is_none() {
            let right_model = equipment.right.and_then(|slot| items.slots.get(slot))
                .map(|item| item.model_id);
            if let Some(effect) = pick2_drink_completion(
                right_model, fighter.health as i16, fighter.maximum_health as i16,
            ) {
                //4519FB requests idle before451A47 requests DRINK, even
                //though no idle frame is rendered between those requests.
                player_request!(0x45);
                jump_motion.sounds.push_request(effect.sound);
                if let Some(slot) = equipment.right {
                    items.slots[slot].set_bounce_count(effect.bounce_after);
                }
                player_request_named!("DRINK");
                contacts.clear();
                equipment.held_action = Some(held_item_actions::HeldAnimation {
                    clip: "DRINK", frame: 0, selected_tick: run.ticks + 1, shot_pending: false, event_count:0,
                });
                fighter.health = i32::from(effect.health_after);
                drink_started = true;
                jump_motion.telemetry.record_event(
                    run.ticks + 1, "drink_start",
                    &format!("hp={} model={right_model:?} sound={:#x}", fighter.health, effect.sound.id),
                );
            }
        }
        if let Some(animation) = equipment.animation {
            if animation.clip!=old_clip {
                player_request!(i32::from(animation.slot));
                contacts.clear();
            }
            let step = if animation.selected_tick == run.ticks + 1 {
                motion.pickup_entry(animation.clip)
            } else {
                motion
                    .pickup_steps(animation.clip)
                    .and_then(|steps| steps.get(animation.frame.saturating_sub(1)))
                    .copied()
                    .unwrap_or(RootStep::ZERO)
            };
            body.velocity = motion_math.displacement(step, heading.index) / delta_secs;
        } else if drink_started {
            let entry = RootStep {
                lateral: stride.last_root.lateral,
                forward: motion.drink_entry.forward,
            };
            body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
            stride.last_root = motion.drink_steps[0];
            stride.moving = false;
            stride.frame = 12;
        } else {
            player_request!(0x45);
            body.velocity = Vec2::ZERO;
            stride.moving = false;
            stride.frame = 12;
        }
        return;
    }
    if let Some(mut action) = equipment.held_action {
        // 0044e970's common facing pass runs before every held-item
        // callback, including THROW2B after the item has left Hawk's hand.
        if action.source_slot().is_some() {
            consume_exclusive_facing!();
        } else if action.frame == 0 {
            warn!("held animation {} has no PC facing slot", action.clip);
        }
        if action.selected_tick != run.ticks + 1 {
            action.frame += 1;
        }
        if let Some(steps) = motion.held_throw_steps(action.clip) {
            if player_action_completion::requested(&completion,i32::from(action.source_slot().unwrap_or(0xffff))) || action.frame >= steps.len() {
                if matches!(action.clip, "THROW2A" | "THROW3A" | "THROW5A") {
                    let (next, speed, joint) = match action.clip {
                        "THROW2A" => ("THROW2B", 0x40, 3),
                        "THROW3A" => ("THROW3B", 0x20, 3),
                        "THROW5A" => ("THROW5B", 0x20, 2),
                        _ => unreachable!(),
                    };
                    //This controller already requires the pre-player cache.
                    //438FB0 reads that actor, not a newly decoded Hawk clip.
                    let point = frame_geometry.view(entity,id.actor)
                        .joint(&jump_motion.assets,joint,camera.pose())
                        .unwrap_or_else(|error| panic!("PC held throw joint: {error}"));
                    let slot = if joint == 2 {
                        equipment.throw_left_hand(&mut items, point, heading.index as i16,id.owner)
                    } else {
                        equipment.throw_right_hand(&mut items, point, heading.index as i16, speed,id.owner)
                    }.unwrap_or_else(|error| panic!("PC held throw release: {error}"));
                    player_request_named!(next);
                    contacts.clear();
                equipment.held_action = Some(held_item_actions::HeldAnimation {
                        clip: next, frame: 0, selected_tick: run.ticks + 1, shot_pending: false, event_count:0,
                    });
                    // 00437a60 selects the follow-up clip during this
                    // callback, but 00438670 still carries the prior pose's
                    // lateral root into its first movement proposal.
                    let mut entry = motion.held_throw_entry(next);
                    entry.lateral = stride.last_root.lateral;
                    body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
                    stride.last_root = motion.held_throw_steps(next).expect("loaded throw follow-up")[0];
                    info!("Hawk released thrown item slot {slot} at tick {} point {:?} speed {speed}", run.ticks + 1, point);
                    if joint == 2 {
                        jump_motion.telemetry.record_event(
                            run.ticks + 1, "left_throw_release",
                            &format!("item_slot={slot} point={point:?} speed={speed} next={next}"),
                        );
                    }
                } else {
                    player_request!(0x45);
                    equipment.held_action = None;
                    stride.moving = false;
                    body.velocity = Vec2::ZERO;
                }
            } else {
                equipment.held_action = Some(action);
                let step = if action.selected_tick == run.ticks + 1 {
                    motion.held_throw_entry(action.clip)
                } else {
                    steps[action.frame.saturating_sub(1)]
                };
                body.velocity = motion_math.displacement(step, heading.index) / delta_secs;
                stride.last_root = steps[action.frame];
            }
            return;
        }
        let (steps, entry) = match action.clip {
            "DRINK" => (motion.drink_steps.as_slice(), motion.drink_entry),
            "SHOOT1" => (motion.shoot_steps.as_slice(), motion.shoot_entry),
            "SHOOT2" | "SHOOT5" => (motion.held_shoot_steps(action.clip), motion.held_shoot_entry(action.clip)),
            "SHOOT3" => (motion.rocket_steps.as_slice(), motion.rocket_entry),
            _ => (motion.held_melee_steps(action.clip), motion.held_melee_entry(action.clip)),
        };
        if player_action_completion::requested(&completion,i32::from(action.source_slot().unwrap_or(0xffff))) || action.frame >= steps.len() {
            player_request!(0x45);
            equipment.held_action = None;
            stride.moving = false;
            body.velocity = Vec2::ZERO;
        } else {
            equipment.held_action = Some(action);
            let step = if action.selected_tick == run.ticks + 1 {
                // 00437a60 keeps the prior lateral root on this selection
                // callback; the new ADT entry supplies the forward root.
                RootStep { lateral: stride.last_root.lateral, forward: entry.forward }
            } else {
                steps[action.frame.saturating_sub(1)]
            };
            body.velocity = motion_math.displacement(step, heading.index) / delta_secs;
            stride.last_root = steps[action.frame];
        }
        return;
    }
    if let Some(frame) = stride.turn_frame {
        stride.stand_frame = None;
        // PC 0044e970 reports ROT1 exhausted after frame 15. At source
        // frame 926 it selects STBY1, then frame 927 can enter RUN; the
        // last decoded slot must not add another fixed tick to the turn.
        if completion.pending.is_some() || frame >= motion.turn_steps.len() - 1 {
            if completion.pending.is_some(){
                player_request!(0x45);stride.stand_frame=Some(1);stride.moving=false;stride.frame=12;
                match motion.equipped_idle_steps(&equipment,&items){Ok(idle)=>stride.last_root=idle[0],Err(error)=>{error!("completed turn idle: {error}");return;}}
            }
            heading.finish_reverse_turn();
            fighter.facing = enemy_steering::facing(heading.index);
            stride.turn_frame = None;
            body.velocity = Vec2::ZERO;
        } else {
            body.velocity = motion_math.displacement(motion.turn_steps[frame], heading.index)
                / delta_secs;
            // 00438670 decodes the next ADT frame after consuming the
            // current root. A hit selected before the following motion pass
            // retains that decoded lateral root (00437a60 only changes its
            // forward word).
            stride.last_root = motion
                .turn_steps
                .get(frame + 1)
                .copied()
                .unwrap_or(motion.turn_steps[frame]);
            stride.turn_frame = Some(frame + 1);
        }
        return;
    }
    macro_rules! start_jump_kick {
        () => {{
            player_request!(0x27);
            clear_held_action_input(&mut intent);
            intent.applied_attack = Some(AttackKind::Kick);
            stride.jump = None;
            stride.moving = false;
            stride.stand_frame = None;
            contacts.clear();
            fighter.attack = Some(Attack {
                event_count: 0, kind: AttackKind::Kick,
                clip: AttackClip::Named("KICK4"), suit_strike: None,
                duration: motion.jump_kick_steps.len() as u16, frame: 0,
            });
            stride.attack_history.select_category(motion.player_attack_category("KICK4"));
            let entry = RootStep {
                lateral: stride.last_root.lateral,
                forward: motion.jump_kick_entry.forward,
            };
            body.velocity = motion_math.displacement(entry, heading.index) / delta_secs;
            stride.last_root = motion.jump_kick_steps[0];
            jump_motion.telemetry.record_event(run.ticks + 1, "jump_kick_start", "KICK4");
        }};
    }
    //No-input aim was also consumed by the common ground facing phase.
    if let Some(jump) = stride.jump {
        //450AD0: current JUMP1 cached event200 + context input calls44E5B0.
        //Its own roster scan deliberately differs from PlayerAim eligibility.
        if motion.player_event("JUMP1",jump.frame)&0x200!=0
            && intent.queued_attack==Some(AttackKind::Grab) {
            let selected=(||->Result<_,String>{
                let mut candidates=Vec::new();
                for (slot,target_body,target,brain,..) in grapple_enemies.nearby.iter(){
                    let entity=grapple_enemies.entities.iter().find(|(_,other)|**other==*slot)
                        .map(|(entity,_)|entity).ok_or("JUMPS1 actor identity absent")?;
                    let action=if let Some((raw,_))=owned_npc_action(&grapple_enemies.dedicated_actions,entity)?{raw}
                        else{
                            let (startup,pending)=grapple_enemies.jump_actions.get(entity)
                                .map_err(|_|"JUMPS1 ordinary action owner absent")?;
                            npc_action_state::action_slot(brain,
                                grapple_enemies.reactions.iter().find(|(other,_)|**other==*slot).map(|(_,r)|r),
                                startup,pending)
                        };
                    candidates.push(fighting_force_pc_core::pc_player_ground_jump::Candidate{
                        slot:slot.0,action,health:target.health,
                        position:[target_body.source_position.x,target_body.source_position.z]});
                }
                fighting_force_pc_core::pc_player_ground_jump::select(collision.executable(),
                    u8::try_from(player_kind).map_err(|_|"JUMPS1 selected kind outside byte")?,
                    [body.source_position.x,body.source_position.z],heading.index,candidates)
            })();
            //449600 executes even when44E5B0 finds no eligible victim.
            clear_held_action_input(&mut intent);
            match selected {
                Err(error)=>{error!("player JUMPS1 target: {error}");return;}
                Ok(None)=>{},
                Ok(Some(selected))=>{
                    let Some(clip)=motion.bound_player_motion("JUMPS1")else{
                        error!("selected player JUMPS1 binding absent");return;};
                    if clip.steps.is_empty(){error!("selected player JUMPS1 has no decoded frames");return;}
                    if player_request!(0x41)!=Some(0x41){error!("selected player JUMPS1 request refused");return;}
                    carry_state.ground_jump=Some(selected.arc);
                    stride.attack_history.select_category(motion.player_attack_category("JUMPS1"));
                    heading.index=selected.heading;fighter.facing=enemy_steering::facing(heading.index);
                    stride.jump=None;stride.moving=false;stride.stand_frame=None;stride.completed_attack=None;
                    contacts.clear();
                    fighter.attack=Some(Attack{event_count:0,kind:AttackKind::Kick,clip:AttackClip::Named("JUMPS1"),
                        suit_strike:None,duration:clip.steps.len() as u16,frame:0});
                    //Source44E320 preloads forward but retains the old lateral root.
                    body.velocity=motion_math.displacement(RootStep{lateral:stride.last_root.lateral,
                        forward:clip.entry.forward},heading.index)/delta_secs;
                    stride.last_root=clip.steps[0];
                    jump_motion.telemetry.record_event(run.ticks+1,"player_jumps1",&format!(
                        "target={} heading={} midpoint={:?} distance={} duration={}",selected.target_slot,
                        selected.heading,selected.arc.midpoint,selected.arc.distance,selected.arc.duration));
                    return;
                }
            }
        }
        if !player_action_completion::requested(&completion,0x9e) && jump.frame < 7 && intent.queued_attack == Some(AttackKind::Kick) {
            start_jump_kick!();
            return;
        }
        let next = jump.frame + 1;
        if player_action_completion::requested(&completion,0x9e) || next >= motion.jump_steps.len() {
            stride.jump = None;
            stride.moving = false;
            player_request!(0x45);
            contacts.clear();
                stride.stand_frame = Some(0);
            let idle=match motion.equipped_idle_steps(&equipment,&items){Ok(idle)=>idle,Err(error)=>{error!("player equipped idle roots: {error}");return;}};
                stride.last_root=idle[0];
            body.velocity = Vec2::ZERO;
        } else {
            body.velocity = motion_math.displacement(stride.last_root, heading.index) / delta_secs;
            stride.last_root = motion.jump_steps[next];
            stride.jump = Some(JumpState { frame: next });
        }
        return;
    }
    let PlayerPost::Ground{ground_entry,preselected_movement,reverse_facing,source_direction,
        chained_entry,mut selected_entry}=post else {return;};
    // Already moving owners still get their attacks, hand actions and
    // grab eligibility before 450960 / 450A14 checks the continuing stride.
    let effective_movement = if effective_movement != Vec2::ZERO
        && (ground_entry.is_running() || ground_entry.is_walking())
        && id.travel_blocked(collision, body.source_position, heading.index,
            if ground_entry.is_running() { Travel::Run } else { Travel::Walk })
    { Vec2::ZERO } else { effective_movement };
    //450A14 retains the RUN branch after a same-callback STAND request.
    //Primary has already selected SLIDE at44FA08 and skips this continuation.
    let running_stop_request=ground_entry.is_running()&&effective_movement==Vec2::ZERO
        && intent.queued_attack!=Some(AttackKind::Punch);
    if running_stop_request {
        action_selection.request_with_completion(&mut carry_state,&mut completion,0x45,&equipment,&items,&motion);
    }
    //450960 retains its WALK branch while applying stop/sprint, then
    //4509BE can continue into44E7F0. J/K selected earlier must not acquire
    //this movement request: e.g. WALK+J shoots/punches before this boundary.
    let walking_continuation_request=ground_entry.is_walking()&&fighter.attack.is_none()
        && matches!(intent.queued_attack,None|Some(AttackKind::Grab))
        && (effective_movement==Vec2::ZERO||intent.sprint);
    if walking_continuation_request {
        player_request!(if effective_movement==Vec2::ZERO{0x45}else{0x57});
    }
    // 0044e970 reaches 0044e7f0 only from WALK. Keep the failed-input
    // reason from before locomotion changes `stride.moving` below.
    let grab_gate = if fighter.attack.is_some() {
        Some("action_in_progress")
    } else if grapple.links(id.actor).holding.is_some() {
        Some("already_grappling")
    } else if ground_entry.is_running() {
        Some("running")
    } else if !ground_entry.is_walking() {
        Some("requires_walk")
    } else if reverse_facing {
        Some("facing_away")
    } else {
        None
    };
    let mut grapple_entry = None;
    if intent.queued_attack == Some(AttackKind::Grab) && grab_gate.is_none()
    {
        //44E970 and44E7F0 consume the existing42B9A0 globals. Do not
        //rescan after proximity facing or admit actors excluded by WORLD Y.
        let direction = source_direction;
        if direction.front && direction.front_distance < 0xc0
            && let Some((slot, target_body, target, brain,..)) = grapple_enemies.nearby.iter()
                .find(|(slot, _, _, _,..)| slot.0 == direction.target_slot)
            && let Some((target_entity,_))=grapple_enemies.entities.iter()
                .find(|(_,enemy_slot)|enemy_slot.0==slot.0)
        {
            let legacy_action=grapple.released.get(&slot.0)
                .map(|released|i32::from(released.kind.victim_slot()))
                .or_else(||player_grapple::effective_enemy_action(target,brain,
                    grapple_enemies.reactions.iter().find(|(enemy_slot,_)|enemy_slot.0==slot.0)
                        .map(|(_,reaction)|reaction)));
            let admitted=(||->Result<bool,String>{
                let [default_action,_]=pc_actor_spawn::default_action_slots(collision.executable(),brain.source_type)?;
                player_grab_entry::can_grab(&grapple_enemies.dedicated_actions,
                    &grapple_enemies.dedicated_planning,target_entity,legacy_action,
                    brain.source_type,target.health as i16,default_action,direction.front_error,
                    grapple_enemies.mounted.get(target_entity).is_ok(),
                    grapple.links(*slot).held_by.is_some()
                        || jump_motion.enemy_grab.links(*slot).held_by.is_some(),&jump_motion.assets)
            })();
            match admitted {
                Ok(true) => {
                    // PC 0044e7f0 calls 00432330 on the target and then Hawk,
                    // before linking the pair or selecting either grab action.
                    let release_result = (|| -> Result<(), String> {
                        let (_, mut target_equipment, target_visual) = grapple_enemies.equipment.iter_mut()
                            .find(|(enemy_slot, _, _)| enemy_slot.0 == slot.0)
                            .ok_or_else(|| format!("enemy slot {} has no equipment", slot.0))?;
                        let target_points = if target_equipment.left.is_some() || target_equipment.right.is_some() {
                            if let Some(cache)=jump_motion.frame_geometry.as_deref(){
                                cache.bound_hands(*slot,&jump_motion.assets,camera.pose())?
                            }else{
                            let visual = target_visual.ok_or_else(|| format!("enemy slot {} has no held-item pose", slot.0))?;
                            let (_, character) = grapple_enemies.characters.iter()
                                .find(|(enemy_slot, _)| enemy_slot.0 == slot.0)
                                .ok_or_else(|| format!("enemy slot {} has no character", slot.0))?;
                            if grapple_enemies.dedicated_actions.get(target_entity).is_ok() {
                                dedicated_hand_release_points(&jump_motion.assets,*character,visual,
                                    target_body,brain.heading_index,camera.pose())?
                            }else{
                                jump_motion.assets.enemy_held_release_points(
                                    *character,&visual.clip,visual.frame,target_body.position,
                                    brain.heading_index,camera.pose())?
                            }
                            }
                        } else {
                            [[0; 3]; 2]
                        };
                        let player_points = if equipment.left.is_some() || equipment.right.is_some(){
                            if let Some(cache)=jump_motion.frame_geometry.as_deref(){
                                cache.bound_hands(id.actor,&jump_motion.assets,camera.pose())?
                            }else{
                                let pose=visual.ok_or("player grab release requires the cached logical pose")?;
                                jump_motion.assets.enemy_held_release_points(*character,&pose.clip,pose.frame,
                                    prior_pose.position,prior_pose.heading,camera.pose())?
                            }
                        }else{[[0;3];2]};
                        // Validate both actors before either release. release_hands takes
                        // the hand links, so an invalid pool slot must not lose one.
                        for held_slot in [target_equipment.right, target_equipment.left, equipment.right, equipment.left]
                            .into_iter().flatten()
                        {
                            if items.slots.get(held_slot).is_none() {
                                return Err(format!("grapple held item slot {held_slot} outside PC pool"));
                            }
                        }
                        target_equipment.release_hands(&mut items, target_points[0], target_points[1])?;
                        equipment.release_hands(&mut items, player_points[0], player_points[1])?;
                        Ok(())
                    })();
                    if let Err(error) = release_result {
                        error!("PC grapple hand release: {error}");
                    } else {
                        //44E7F0 at44E8C7/44E8CE clears both actual carry-mode
                        //owners after hand release and before pair selection.
                        carry_state.mode=0;
                        grapple_enemies.carry.get_mut(target_entity).expect("grab victim carry owner").mode=0;
                        grapple.start_for(id.owner, *slot, run.ticks + 1).expect("validated player-holder lifecycle");
                        // 0044e7f0 submits Hawk's grab sound before requesting
                        // GRAB1 and the target's GRAB-1 animation.
                        let voice=fighting_force_pc_core::pc_combat_audio::actor_grab_voice(
                            character.player_source_kind().expect("player source identity"));
                        jump_motion.sounds.push(voice.id as i32, voice.volume as i32, voice.pitch as i32);
                        jump_motion.telemetry.record_event(
                            run.ticks + 1,
                            "grapple_start",
                            &format!("hawk=0 target={} action=GRAB1 target_action=GRAB-1", slot.0),
                        );
                        player_request!(0xa6);
                        contacts.clear();
                fighter.attack = Some(Attack { event_count: 0,
                            kind: AttackKind::Grab, suit_strike: None, clip: AttackClip::Named("GRAB1"),
                            duration: motion.grab_steps.len() as u16,
                            frame: 0,
                        });
                        // PC 00437a60 records GRAB1's metadata category 3 on
                        // selection, before suits call 00435270 this tick.
                        stride
                            .attack_history
                            .select_category(motion.player_attack_category("GRAB1"));
                        //44E7F0 requests holderA6 first, then victimAB. Commit
                        //the dedicated victim before its controller runs.
                        if let Err(error)=select_dedicated_npc_action(
                            &mut grapple_enemies.dedicated_actions,target_entity,0xab,
                            &jump_motion.assets,&mut grapple_enemies.commands,&mut grapple_enemies.histories.get_mut(target_entity).expect("grab victim contact owner")) {
                            grapple.clear_active_for(id.owner);fighter.attack=None;
                            error!("dedicated grapple entry: {error}");
                            return;
                        }
                        grapple_entry = Some(motion.grab_entry);
                        clear_held_action_input(&mut intent);
                        intent.applied_attack = Some(AttackKind::Grab);
                        intent.camera_distance_active = false;
                        info!("Hawk grabbed enemy slot {} at tick {}", slot.0, run.ticks + 1);
                    }
                }
                Ok(_) => {}
                Err(error) => error!("PC grapple admission: {error}"),
            }
        }
    }
    if let Some(completed) = stride.completed_attack.take() {
        if matches!(completed, AttackClip::Named("BFIST2" | "THROW1")) {
            heading.finish_reverse_turn();
            fighter.facing = enemy_steering::facing(heading.index);
        }
        //451EF7 requests idle through44E320 after the finishing callback.
        player_request!(0x45);
        contacts.clear();
        stride.moving = false;
        stride.frame = 12;
        let idle=match motion.equipped_idle_steps(&equipment,&items){Ok(idle)=>idle,Err(error)=>{error!("player equipped idle roots: {error}");return;}};
                stride.last_root=idle[0];
        stride.stand_frame = Some(1);
        body.velocity = Vec2::ZERO;
        return;
    }
    if grapple_entry.is_some(){selected_entry=grapple_entry;}
    if fighter.attack.is_none() && ground_entry.is_running() {
        if let Some(request) = player_attack_requests::running_request(intent.queued_attack,
            player_action_selection::running_secondary_allowed(&carry_state)).filter(|request|request.side==player_attack_requests::RequestSide::AfterFrameEvents) {
            selected_entry = Some(player_attack_requests::begin_running(player_attack_requests::RequestContext {owner:id.owner,
            character: *character, fighter: &mut fighter, stride: &mut stride,
            equipment: &mut equipment, intent: &mut intent, contacts: &mut contacts,
            carry: &mut carry_state, completion:&mut completion, selection: &mut action_selection,
            art: &jump_motion.assets, motion: &motion, items: &items,
            telemetry: &mut jump_motion.telemetry, tick: run.ticks + 1,
        }, request));
        }
    }
    if let Some(attack) = fighter.attack {
        stride.moving = false;
        stride.stand_frame = None;
        let steps = match attack.kind {
            AttackKind::Kick if attack.clip.name(&motion)=="JUMPS1" =>
                &motion.bound_player_motion("JUMPS1").expect("selected JUMPS1 motion").steps,
            AttackKind::Kick if matches!(attack.clip.name(&motion), "JUMPS2" | "SLIDE1") =>
                &motion.running_attacks[attack.clip.name(&motion)].steps,
            AttackKind::Punch => motion.player_punch_steps(attack.clip.name(&motion)),
            AttackKind::Special => &motion.special_attack.steps,
            AttackKind::Backfist => &motion.backfist_attacks[attack.clip.name(&motion)].steps,
            AttackKind::Kick if attack.clip.name(&motion) == "KICK3" => &motion.low_kick_steps,
            AttackKind::Kick if attack.clip.name(&motion) == "KICK4" => &motion.jump_kick_steps,
            AttackKind::Kick if attack.clip.name(&motion) == "KICK2" => &motion.kick2_steps,
            AttackKind::Kick => &motion.kick_steps,
            AttackKind::Grab if motion.held_strikes.contains_key(attack.clip.name(&motion)) => &motion.held_strikes[attack.clip.name(&motion)].steps,
            AttackKind::Grab if attack.clip.name(&motion) == "HEAD1" => &motion.head_steps,
            AttackKind::Grab if attack.clip.name(&motion) == "THROW4" => &motion.throw_steps,
            AttackKind::Grab => &motion.grab_steps,
        };
        // 00438670 applies the previous ADT frame's lateral/forward roots.
        let entry = chained_entry.or(selected_entry).map(|entry| RootStep {
            lateral: stride.last_root.lateral,
            forward: entry.forward,
        });
        let step = entry.unwrap_or_else(|| {
            steps[(attack.frame.saturating_sub(1) as usize).min(steps.len() - 1)]
        });
        body.velocity = motion_math.displacement(step, heading.index) / delta_secs;
        stride.last_root = steps[(attack.frame as usize).min(steps.len() - 1)];
    } else if effective_movement == Vec2::ZERO {
        body.velocity = Vec2::ZERO;
        let idle=match motion.equipped_idle_steps(&equipment,&items){Ok(idle)=>idle,Err(error)=>{error!("player equipped idle roots: {error}");return;}};
        let cursor = if completion.pending.is_some(){None}else{stride.stand_frame};
        //44E970 selects45 when stopping or when the idle decoder exhausts.
        //Keep len as an exhaustion sentinel: zero is also a valid fresh entry.
        if completion.pending.is_some() || stride.moving || cursor.is_none_or(|frame| frame >= idle.len()) {
            if !running_stop_request && !walking_continuation_request {action_selection.request_with_completion(&mut carry_state,&mut completion,0x45,&equipment,&items,&motion);}
            contacts.clear();
        }
        stride.frame = 12;
        stride.moving = false;
        let frame = cursor.unwrap_or(0) % idle.len();
        stride.last_root = idle[frame];
        stride.stand_frame = Some(frame + 1);
    } else {
        let starting = !stride.moving;
        let previous_running = stride.running;
        let previous_len = if previous_running { motion.run_steps.len() } else { motion.walk_steps.len() };
        let exhausted = completion.pending.is_some() || stride.frame >= previous_len;
        let requested = if intent.sprint { 0x57 } else { 0x52 };
        let left_type = equipment.left.and_then(|slot| items.slots.get(slot)).map(|item| item.model_id);
        let right_type = equipment.right.and_then(|slot| items.slots.get(slot)).map(|item| item.model_id);
        //44E320 can refuse RUN while carrying an oversized object. A refused
        //request must neither change the locomotion owner nor clear history.
        let (_, selected) = fighting_force_pc_core::pc_player_animation_choice::choose_movement_slot(
            if starting { 0x45 } else if previous_running { 0x57 } else { 0x52 },
            requested, left_type, right_type, false,
        );
        let running = selected.is_some_and(|slot|
            fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(slot) == 0x57);
        if starting || previous_running != running || exhausted {
            if !preselected_movement && !walking_continuation_request {
                //This is an issued request, including a refused oversizedRUN;
                //the pure per-frame choice above must not publish history.
                action_selection.request_with_completion(&mut carry_state,&mut completion,requested,&equipment,&items,&motion);
            }
            //The native responsive sprint-release policy selects WALK here;
            //the PC waits until RUN exhaustion. Both accepted selections use
            //the same canonical37A60 reset, never a per-frame reset.
            contacts.clear();
            let (next_frame,retained_root)=match motion.player_locomotion_entry(running,starting,stride.last_root){
                Ok(entry)=>entry,Err(error)=>{error!("player locomotion entry: {error}");return;}
            };
            stride.frame=next_frame;
            stride.last_root=retained_root;
        }
        stride.running = running;
        stride.moving = true;
        stride.stand_frame = None;
        let steps = if running { &motion.run_steps } else { &motion.walk_steps };
        let frame = stride.frame % steps.len();
        let step = steps[frame];
        let previous_root = stride.last_root;
        stride.last_root = step;
        stride.frame = frame + 1;
        body.velocity = motion_math.displacement(previous_root, heading.index) / delta_secs;
    }
    if fighter.attack.is_none() && intent.queued_attack == Some(AttackKind::Grab) {
        // A failed 0044e7f0 gate does not start GRAB1.
        let reason = if let Some(reason) = grab_gate {
            reason.to_string()
        } else {
            let direction = source_direction;
            let gate = if !direction.front {
                "not_in_front"
            } else if direction.front_distance >= 0xc0 {
                "out_of_reach"
            } else {
                "target_not_grabbable"
            };
            format!(
                "{gate} slot={} distance={} error={}",
                direction.target_slot,
                direction.front_distance, direction.front_error,
            )
        };
        if let Some(feedback) = jump_motion.feedback.as_deref_mut() {
            feedback.missed_grab(id.owner, run.ticks + 1, &reason);
        }
        jump_motion.telemetry.record_event(run.ticks + 1, "grapple_rejected", &reason);
        info!("Hawk grab rejected at tick {}: {reason}", run.ticks + 1);
        intent.queued_attack = None;
    }}
