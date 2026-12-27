//!409210 live receiver. No staged actor copies, RNG rollback or queued hit.
use super::*;
use crate::hit_reaction::ReactionClip;
use crate::source_action_playback::SourceActionPlayback;
use fighting_force_pc_core::pc_vehicle_contact::{
    self, ContactActor, ContactContext, VehicleContactHost, VehicleFootprint, VehicleReactionCall,
};

struct ContactWorld<'a> {
    world: &'a mut World,
    combat: &'a mut CombatDirector,
    tick: u64,
    cached_heading: u16,
    accepted: bool,
}
impl ContactWorld<'_> {
    fn entity(&self, slot: usize) -> Result<Option<Entity>, String> {
        super::actor_presence::slot(self.world,u8::try_from(slot).map_err(|_|"vehicle source slot overflow")?)
}
    fn heading(&self, entity: Entity) -> Result<u16, String> {
        self.world
            .get::<PlayerHeading>(entity)
            .map(|h| h.index)
            .or_else(|| {
                self.world
                    .get::<EnemyBrain>(entity)
                    .map(|b| b.heading_index)
            })
            .or_else(|| {
                self.world
                    .get::<BikeActor>(entity)
                    .map(|b| b.motion.heading())
            })
            .ok_or("vehicle actor heading absent".into())
    }
    fn select(&mut self, entity: Entity) -> Result<(), String> {
        if self.world.get::<ScriptedActorPlayback>(entity).is_some() {
            self.accepted = self
                .world
                .resource_scope(|world, art: Mut<CharacterAssets>| {
                    let mut q =
                        world.query::<(&mut ScriptedActorPlayback, &mut ActorContactHistory)>();
                    let (mut playback, mut history) = q
                        .get_mut(world, entity)
                        .map_err(|_| "vehicle scripted action owners absent")?;
                    playback.select_source_action(&art, &mut history, 0x93)
                })?;
            if self.accepted {
                if let Some(mut f) = self.world.get_mut::<Fighter>(entity) {
                    f.attack = None
                }
                if let Some(mut b) = self.world.get_mut::<EnemyBrain>(entity) {
                    b.weapon_phase = None
                }
            }
        } else if self.world.get::<Player>(entity).is_some() {
            let action = bike_actor_contact::raw_action(self.world, entity)?;
            let tick = self.tick;
            self.accepted = self.world.resource_scope(
                |world, art: Mut<CharacterAssets>| -> Result<bool, String> {
                    let mut q = world.query::<(
                        &mut Fighter,
                        &mut PlayerStride,
                        &mut PlayerEquipment,
                        &mut ActorContactHistory,
                    )>();
                    let (mut fighter, mut stride, mut equipment, mut history) = q
                        .get_mut(world, entity)
                        .map_err(|_| "vehicle player action owners absent")?;
                    if !vulkan_outgoing::player_selection_accepted(action, &stride, &art)? {
                        return Ok(false);
                    }
                    fighter.attack = None;
                    stride.moving = false;
                    stride.turn_frame = None;
                    stride.jump = None;
                    equipment.held_action = None;
                    equipment.animation = None;
                    equipment.pending = None;
                    history.clear();
                    stride.reaction = Some(HitReaction {
                        clip: ReactionClip::FallRear,
                        owner_slot: None,
                        frame: 1,
                        entered_tick: tick,
                    });
                    Ok(true)
                },
            )?;
        } else {
            self.accepted = incoming_npc_action::select(
                self.world,
                entity,
                0x93,
                incoming_npc_action::Attribution::Unattributed,
                self.tick,
            )?;
        }
        Ok(())
    }
    fn decode(&mut self, entity: Entity) -> Result<(), String> {
        let accepted = self.accepted;
        self.world
            .resource_scope(|world, art: Mut<CharacterAssets>| {
                let character = *world
                    .get::<CharacterId>(entity)
                    .ok_or("vehicle decode character absent")?;
                if let Some(mut scripted) = world.get_mut::<ScriptedActorPlayback>(entity) {
                    scripted.decode_raw_pose(&art)?;
                    let pose = scripted.pose().cloned();
                    drop(scripted);
                    if let Some(pose) = pose {
                        world.entity_mut(entity).insert(pose);
                    }
                    return Ok(());
                }
                if let Some(mut playback) = world.get_mut::<SourceActionPlayback>(entity) {
                    playback.decode_for_late_motion(&art, character)?;
                    let pose = playback.pose().cloned();
                    drop(playback);
                    if let Some(pose) = pose {
                        world.entity_mut(entity).insert(pose);
                    }
                    return Ok(());
                }
                //The established generic one-based cursor includes the entry decode.
                //Publish that entry here synchronously; rejected selections decode the
                //retained actual clock instead, preserving119 protection.
                let (action, frame) = if let Some(mut stride) =
                    world.get_mut::<PlayerStride>(entity)
                {
                    let reaction = stride
                        .reaction
                        .as_mut()
                        .ok_or("vehicle player reaction absent after selection")?;
                    let action = reaction.clip.source_slot();
                    let frame = if accepted { 0 } else { reaction.frame };
                    if !accepted {
                        reaction.frame = reaction
                            .frame
                            .checked_add(1)
                            .ok_or("player reaction cursor overflow")?;
                    }
                    (action, frame)
                } else {
                    let mut reaction = world
                        .get_mut::<EnemyReaction>(entity)
                        .ok_or("vehicle generic reaction absent after selection")?;
                    let action = reaction.clip.source_slot();
                    let frame = if accepted {
                        0
                    } else {
                        reaction.progress.animated_frame().ok_or(
                            "vehicle retained generic null reaction requires source null prepass",
                        )?
                    };
                    if !accepted {
                        reaction.progress.advance_animated()?;
                    }
                    (action, frame)
                };
                let clip = art
                    .bound_action_clip(
                        character,
                        u16::try_from(action).map_err(|_| "vehicle negative selected action")?,
                    )
                    .ok_or("vehicle generic reaction binding absent")?;
                let decoded = clip
                    .frames
                    .get(frame)
                    .ok_or("vehicle generic decode cursor exceeds actual bank")?;
                let previous_offset = world
                    .get::<SimulationPose>(entity)
                    .and_then(|pose| pose.local_forward_offset);
                let pose = SimulationPose {
                    clip: clip.name.clone(),
                    frame,
                    vertical_root: Some(decoded.root[0]),
                    local_forward_offset: if accepted { Some(0) } else { previous_offset },
                };
                let root = RootStep {
                    lateral: decoded.root[1] >> 15,
                    forward: decoded.root[2] >> 15,
                };
                if let Some(mut stride) = world.get_mut::<PlayerStride>(entity) {
                    stride.last_root = root;
                }
                if let Some(mut brain) = world.get_mut::<EnemyBrain>(entity) {
                    brain.last_root = root;
                }
                world.entity_mut(entity).insert(pose);
                Ok(())
            })
    }
}
impl VehicleContactHost for ContactWorld<'_> {
    fn actor(&mut self, slot: usize) -> Result<Option<ContactActor>, String> {
        let Some(entity) = self.entity(slot)? else {
            return Ok(None);
        };
        let actor = self.world.entity(entity);
        let kind=super::actor_presence::entity(self.world,entity)?.ok_or("vehicle selected inactive source actor")?.kind;
        if matches!(kind, -1 | 17) {
            return Ok(Some(ContactActor {
                kind,
                ..ContactActor::default()
            }));
        }
        let body = actor
            .get::<Body>()
            .ok_or("vehicle contact actor Body absent")?;
        let (health, total, credit) = if let Some(f) = actor.get::<Fighter>() {
            (
                i16::try_from(f.health).map_err(|_| "vehicle health exceeds source short")?,
                f.hit_total,
                f.last_damage_from,
            )
        } else if let Some(b) = actor.get::<bike_integrity::BikeIntegrity>() {
            (
                b.current_integrity(),
                b.accumulated_hit(),
                b.last_damage_from(),
            )
        } else {
            return Err("vehicle eligible actor has no vitality owner".into());
        };
        // Damage may kill the selected actor before the same callback finishes.
        // 409210 still reads its real heading/position for separation and pushes.
        let position = [body.source_position.x, body.source_position.z];
        let heading = self.heading(entity)? as i16;
        let action = bike_actor_contact::raw_action(self.world, entity)?;
        Ok(Some(ContactActor {
            kind,
            health,
            action,
            movement_lock: self
                .world
                .get::<EnemyBrain>(entity)
                .map_or(0, |b| b.spawn_grace_remaining as i16),
            position,
            heading,
            desired_heading: if let Some(h) = self.world.get::<PlayerHeading>(entity) {
                h.contact_state().1
            } else {
                self.world
                    .get::<crate::actor_turn_intent::ActorTurnIntent>(entity)
                    .ok_or("vehicle NPC turn intent owner absent")?
                    .desired_heading()
            },
            contact_target: -1,
            damage_accumulator: total,
            attacker: credit.map_or(-1, |v| v as i8),
        }))
    }
    fn prepare_reaction(&mut self, slot: usize, heading: i16, desired: i16) -> Result<(), String> {
        let entity = self.entity(slot)?.ok_or("vehicle selected actor absent")?;
        self.cached_heading = self.heading(entity)?;
        if let Some(mut h) = self.world.get_mut::<PlayerHeading>(entity) {
            h.apply_contact(heading, desired);
        } else {
            self.world
                .get_mut::<crate::actor_turn_intent::ActorTurnIntent>(entity)
                .ok_or("vehicle NPC turn intent owner absent")?
                .set_desired_heading(desired);
        }
        if let Some(mut b) = self.world.get_mut::<EnemyBrain>(entity) {
            b.heading_index = heading as u16;
        }
        if let Some(mut b) = self.world.get_mut::<BikeActor>(entity) {
            b.motion.set_source_heading(heading as u16);
        }
        if let Some(mut f) = self.world.get_mut::<Fighter>(entity) {
            f.facing = enemy_steering::facing(heading as u16);
            f.hit_total = 0;
        }
        if let Some(mut b) = self.world.get_mut::<bike_integrity::BikeIntegrity>(entity) {
            b.reset_impact_total();
        }
        self.world
            .resource_mut::<PlayerGrapple>()
            .clear_victim_link(ActorSlot(slot as u8));
        self.world
            .resource_mut::<enemy_grab::EnemyGrab>()
            .clear_victim_link(ActorSlot(slot as u8));
        Ok(())
    }
    fn clear_credit(&mut self, slot: usize) -> Result<(), String> {
        let entity = self.entity(slot)?.ok_or("vehicle credit actor absent")?;
        if let Some(mut f) = self.world.get_mut::<Fighter>(entity) {
            f.last_damage_from = None;
        }
        if let Some(mut b) = self.world.get_mut::<bike_integrity::BikeIntegrity>(entity) {
            b.clear_damage_credit();
        }
        Ok(())
    }
    fn set_position(&mut self, slot: usize, position: [i32; 2]) -> Result<(), String> {
        let entity = self.entity(slot)?.ok_or("vehicle push actor absent")?;
        let mut body = self
            .world
            .get_mut::<Body>(entity)
            .ok_or("vehicle push Body absent")?;
        body.source_position = FixedPoint {
            x: position[0],
            z: position[1],
        };
        body.position = body.source_position.world();
        Ok(())
    }
    fn call(
        &mut self,
        _context: &mut ContactContext,
        slot: usize,
        call: VehicleReactionCall,
    ) -> Result<(), String> {
        let entity = self.entity(slot)?.ok_or("vehicle callee actor absent")?;
        match call {
            VehicleReactionCall::ClearHands => {
                bike_actor_contact::release_hands(self.world, entity, self.cached_heading)
            }
            VehicleReactionCall::Damage {
                attacker: -1,
                base_damage: -100,
            } => {
                if let Some(fighter) = self.world.get::<Fighter>(entity) {
                    let result = self.world.resource::<DamageRules>().unowned_impact(
                        slot as u8,
                        fighter.stats,
                        fighter.health,
                        fighter.hit_total,
                        -100,
                    )?;
                    let god = slot < 2 && self.world.resource::<DevStart>().god_mode;
                    let mut fighter = self.world.get_mut::<Fighter>(entity).unwrap();
                    if !god {
                        fighter.health = i32::from(result.health)
                    }
                    fighter.hit_total = result.hit_total;
                    Ok(())
                } else {
                    let b = self
                        .world
                        .get::<bike_integrity::BikeIntegrity>(entity)
                        .ok_or("vehicle bike vitality absent")?;
                    let result = fighting_force_pc_core::pc_damage::apply_damage(
                        fighting_force_pc_core::pc_damage::DamageInput {
                            attacker_index: -1,
                            victim_index: slot as i32,
                            base_damage: -100,
                            difficulty: 0,
                            game_mode: 1,
                            game_flags: 0,
                            attacker_attack_stat: None,
                            victim_defense_stat: Some(b.defense()),
                            victim_health: b.current_integrity(),
                            victim_hit_total: b.accumulated_hit(),
                        },
                    );
                    self.world
                        .get_mut::<bike_integrity::BikeIntegrity>(entity)
                        .unwrap()
                        .apply_damage_result(result);
                    Ok(())
                }
            }
            VehicleReactionCall::SelectAnimation(0x93) => self.select(entity),
            VehicleReactionCall::RequestImpactSound => {
                let kind = self.actor(slot)?.ok_or("vehicle sound actor absent")?.kind;
                let sound =
                    pc_combat_audio::actor_impact_sound(kind, || self.combat.shared_random_word());
                self.world.resource_mut::<SoundCueQueue>().push(
                    sound.id as i32,
                    sound.volume as i32,
                    sound.pitch as i32,
                );
                Ok(())
            }
            VehicleReactionCall::BuildPose => self.decode(entity),
            VehicleReactionCall::SeparateActor => {
                ordered_movement_host::try_separate_actor_with_combat(
                    self.world,
                    entity,
                    self.combat,
                )
            }
            other => Err(format!("unexpected409210 callee {other:?}")),
        }
    }
}
pub(crate) fn dispatch(
    world: &mut World,
    combat: &mut CombatDirector,
    vehicle: VehicleFootprint,
    stage_index: i32,
    tick: u64,
) -> Result<crate::vehicle_actor_contact::ContactDispatch, String> {
    let exe = world.resource::<WorldCollision>().executable_handle();
    let mut context = ContactContext {
        stage_index,
        separation_depth: 0,
        last_angle_distance: 0,
    };
    let hit = pc_vehicle_contact::contact_vehicle_live(
        &exe,
        vehicle,
        &mut context,
        &mut ContactWorld {
            world,
            combat,
            tick,
            cached_heading: 0,
            accepted: false,
        },
    )?;
    Ok(match hit {
        None => crate::vehicle_actor_contact::ContactDispatch::NoContact,
        Some(hit) => crate::vehicle_actor_contact::ContactDispatch::Applied {
            slot: hit.actor_slot,
            push_steps: hit.push_steps,
        },
    })
}


