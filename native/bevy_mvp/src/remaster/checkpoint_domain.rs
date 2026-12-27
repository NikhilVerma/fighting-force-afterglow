//!Decode into a disposable simulation domain. No live World writes or view publication.
use crate::game::PlayerPosesBeforeUpdate;
use crate::game::{PlayerIntents, PlayerSlot};
use super::checkpoint_wire::GameSnapshotWire;
use super::*;
use crate::game::checkpoint_objects::ObjectKind;
use std::collections::{BTreeMap, BTreeSet};

///The domain and every Entity reference belong to THIS World. Moving individual
///entities to another World would invalidate it; publication must replace the
///whole domain or perform one separately validated complete graph remap.
pub(super) struct StagedCheckpointDomain {
    pub(super) world: World,
    // The normal stage path must not reserve inline storage for two
    // cinematic banks (over 70 KiB together) plus a full actor snapshot.
    pub(super) snapshot: Box<GameSnapshot>,
    pub(super) assets: crate::stage_entry::PreparedStageAssets,
    pub(super) finale: Option<Box<crate::finale_host::PreparedRestore>>,
    pub(super) campaign_scene:Option<Box<crate::campaign_scene_host::PreparedRestore>>,
    pub(super) services: super::super::restored_stage_services::PreparedRestoredStageServices,
    pub(super) audio_without_device: Option<crate::game_audio::AudioSaveState>,
}
fn required_owner<T: Resource + Clone>(world: &World) -> Result<T, String> {
    world.get_resource::<T>().cloned().ok_or_else(|| {
        format!(
            "saved owner absent from prepared source: {}",
            std::any::type_name::<T>()
        )
    })
}
fn optional<T: Resource>(world: &mut World, value: Option<T>) {
    if let Some(value) = value {
        world.insert_resource(value);
    } else {
        world.remove_resource::<T>();
    }
}
impl GameSnapshotWire {
    ///Read-only access to the accepted source configuration. All allocations,
    ///owner restoration and derived-plan construction happen in a new World.
    pub(super) fn stage_domain(
        self,
        source_world: &World,
    ) -> Result<StagedCheckpointDomain, String> {
        //Exhaustive wire shape admission: no future field may be silently ignored.
        let Self {
            schema_version: _,
            object_ids: _,
            audio_without_device: _,
            phase: _,
            pending_phase: _,
            terminal_session: _,
            finale: _,
            campaign_scene: _,
            render_offsets: _,
            player_content: _,
            stage_entry: _,
            static_pipeline_active: _,
            environment_controls: _,
            static_scene_rows: _,
            frame_geometry: _,
            pose_pool: _,
            action_metadata: _,
            campaign_route: _,
            script_gates: _,
            run: _,
            stage21: _,
            stage72_motion: _,
            subway: _,
            sequence_objects: _,
            scene_update_order: _,
            cryo_chambers: _,
            subway_carry: _,
            slots: _,
            items: _,
            audio: _,
            shared_stage_audio: _,
            rails: _,
            lives: _,
            partner: _,
            difficulty: _,
            intent: _,
            modern_input: _,
            grapple: _,
            enemy_grab: _,
            target_selection: _,
            player_aim: _,
            action_trails: _,
            actor_names: _,
            player_hud_displayed: _,
            pose: _,
            effects: _,
            world_effects: _,
            corpse_drops: _,
            camera: _,
            sky_presentation: _,
            collision: _,
            combat: _,
            god_mode: _,
            actors: _,
            bikes: _,
            props: _,
            objects: _,
        } = &self;
        self.validate_format_and_ids()?;
        let paired = self.partner.is_some();
        let devices = paired.then(|| super::coop::devices(source_world)).transpose()?;
        let grapple = self.grapple.restore(paired)?;
        let enemy_grab = self.enemy_grab.restore(paired)?;
        let descriptor = self
            .stage_entry
            .as_ref()
            .ok_or("native disk restore requires a validated stage source descriptor")?;
        let source = source_world
            .get_resource::<crate::stage_entry::StageEntrySource>()
            .ok_or("checkpoint has no configured stage source")?;
        // Pin the exception to the two affected formats, even after a future version bump.
        let allow_legacy_menu = matches!(self.schema_version, 4 | 5)
            && source_world.contains_resource::<crate::modern_menu::MenuState>();
        let (prepared, legacy_menu) = source.prepare_checkpoint_descriptor(
            descriptor, allow_legacy_menu,
        )?;
        let (mut world, assets) = prepared.into_checkpoint_domain()?;
        let metadata = self
            .action_metadata
            .ok_or("native disk restore requires player action metadata")?;
        let player_descriptor = self
            .player_content
            .as_ref()
            .ok_or("native disk restore requires a validated player source descriptor")?;
        // The stage transaction has already prepared the combined actor bank
        // and validated both selections and their content receipts. Replacing
        // it with the solo P1 bundle here would silently discard P2's bank.
        super::coop::validate_players(world.get_resource(), paired, self.actors.iter()
            .filter(|a| a.player.is_some()).map(|a| (a.slot, a.character)))?;
        if let Some(devices) = devices {
            if world.resource::<crate::player_content::LoadedPlayerContent>()
                .checkpoint_descriptor() != *player_descriptor {
                return Err("Saved co-op content differs from the selected fighters".into());
            }
            world.resource_mut::<crate::character_visual::CharacterAssets>()
                .restore_action_metadata(metadata);
            world.insert_resource(devices);
        } else {
            source
                .player_source()
                .prepare_checkpoint_descriptor(player_descriptor, metadata, legacy_menu)?
                .install(&mut world);
        }
        if world
            .resource::<crate::player_content::LoadedPlayerContent>()
            .stage()
            != world
                .resource::<crate::stage_entry::LoadedStageEntry>()
                .stage()
        {
            return Err("saved player content belongs to a different stage".into());
        }
        let target_phase = self.pending_phase.unwrap_or(self.phase);
        crate::post_game_host::validate_checkpoint_session(
            source_world,
            target_phase,
            self.terminal_session.as_ref(),
        )?;
        //Validate all live payloads against the typed table BEFORE allocation.
        let kinds: BTreeMap<_, _> = self.object_ids.records().collect();
        let mut payloads = BTreeSet::new();
        for actor in &self.actors {
            if !payloads.insert(actor.original)
                || kinds.get(&actor.original) != Some(&ObjectKind::Actor { slot: actor.slot })
            {
                return Err("actor payload ID/kind/slot mismatch or duplicate".into());
            }
            if actor.player.is_some() == actor.enemy.is_some() {
                return Err("actor must have exactly one player/enemy role".into());
            }
        }
        for bike in &self.bikes {
            if !payloads.insert(bike.original)
                || kinds.get(&bike.original) != Some(&ObjectKind::Actor { slot: bike.slot })
            {
                return Err("bike payload ID/kind/slot mismatch or duplicate".into());
            }
        }
        for (id, _) in &self.props {
            if !payloads.insert(*id) || kinds.get(id) != Some(&ObjectKind::Prop) {
                return Err("prop payload ID/kind mismatch or duplicate".into());
            }
        }
        if kinds
            .iter()
            .any(|(id, kind)| *kind != ObjectKind::Retired && !payloads.contains(id))
        {
            return Err("object table has a live object without a payload".into());
        }
        let mut allocations = Vec::new();
        for actor in &self.actors {
            allocations.push((actor.original, world.spawn(actor.slot).id()));
        }
        for bike in &self.bikes {
            allocations.push((bike.original, world.spawn(bike.slot).id()));
        }
        for (id, prop) in &self.props {
            allocations.push((*id, world.spawn(prop.clone()).id()));
        }
        let bindings = self.object_ids.bind_allocations(&mut world, allocations)?;
        let actors = self
            .actors
            .into_iter()
            .map(|a| a.into_saved(&mut |id| bindings.resolve(id)))
            .collect::<Result<Vec<_>, _>>()?;
        let bikes = self
            .bikes
            .into_iter()
            .map(|a| a.into_saved(&mut |id| bindings.resolve(id)))
            .collect::<Result<Vec<_>, _>>()?;
        let props = self
            .props
            .into_iter()
            .map(|(id, p)| Ok((bindings.resolve_live(id)?, p)))
            .collect::<Result<Vec<_>, String>>()?;
        //Coupled live ownership differs from attribution: neither end may be
        //retired, and the referenced role AND explicit slot must agree.
        for a in &actors {
            if let Some(m) = a.mounted {
                let b = bikes
                    .iter()
                    .find(|b| b.original == m.bike && b.slot == m.bike_slot)
                    .ok_or("mounted rider has no matching live bike")?;
                if b.bike.rider != a.original || b.bike.rider_slot != a.slot {
                    return Err("mounted rider/bike ownership is not reciprocal".into());
                }
            }
        }
        for b in &bikes {
            let a = actors
                .iter()
                .find(|a| a.original == b.bike.rider && a.slot == b.bike.rider_slot)
                .ok_or("bike has no matching live rider")?;
            if !a
                .mounted
                .is_some_and(|m| m.bike == b.original && m.bike_slot == b.slot)
            {
                return Err("bike/rider ownership is not reciprocal".into());
            }
        }
        let scene_update_order = self
            .scene_update_order
            .map(|s| {
                required_owner::<super::super::scene_update_order::SceneUpdateOrder>(&world)?
                    .with_snapshot_ids(s, |id| {
                        let entity = bindings.resolve_live(id)?;
                        if world.get::<Prop>(entity).is_none() {
                            Err("scene owner reference is not a live Prop".into())
                        } else {
                            Ok(entity)
                        }
                    })
            })
            .transpose()?;
        let static_scene_rows = self
            .static_scene_rows
            .map(|s| {
                required_owner::<super::super::static_scene_rows::StaticSceneRows>(&world)?
                    .with_checkpoint_value(
                        s,
                        scene_update_order
                            .as_ref()
                            .ok_or("sparse rows require saved scene order")?,
                    )
            })
            .transpose()?;
        let environment_controls = self
            .environment_controls
            .map(|s| {
                required_owner::<super::super::actor_environment_suffix::EnvironmentControls>(
                    &world,
                )?
                .with_checkpoint_value(s)
            })
            .transpose()?;
        let script_gates = self
            .script_gates
            .map(|s| {
                required_owner::<crate::script_gate_runtime::ScriptGateRuntime>(&world)?
                    .with_checkpoint_value(s)
            })
            .transpose()?;
        let stage21 = self
            .stage21
            .map(|s| {
                required_owner::<crate::stage21_object_host::Stage21ObjectHost>(&world)?
                    .with_snapshot_ids(s, |id| {
                        let entity = bindings.resolve_live(id)?;
                        if world.get::<Prop>(entity).is_none() {
                            Err("scene owner reference is not a live Prop".into())
                        } else {
                            Ok(entity)
                        }
                    })
            })
            .transpose()?;
        let subway = self
            .subway
            .map(|s| {
                required_owner::<crate::stage41_host::Stage41Host>(&world)?.with_checkpoint_value(s)
            })
            .transpose()?;
        let sequence_objects = self
            .sequence_objects
            .map(|s| {
                required_owner::<crate::scripted_object_runtime::SequenceObjects>(&world)?
                    .with_checkpoint_value(s)
            })
            .transpose()?;
        let cryo_chambers = self
            .cryo_chambers
            .map(|s| {
                required_owner::<crate::cryo_chamber_host::CryoChamberRuntime>(&world)?
                    .with_checkpoint_value(s)
            })
            .transpose()?;
        let frame_geometry = self
            .frame_geometry
            .map(|s| {
                super::super::cached_actor_geometry::ActorFrameGeometry::from_snapshot_with_ids(
                    s,
                    |id| bindings.resolve(id),
                )
            })
            .transpose()?;
        if let Some(cache) = &frame_geometry {
            if cache.stage().is_some_and(|stage| {
                stage != &world.resource::<crate::content::StageBlueprint>().stage_id
            }) {
                return Err("saved geometry belongs to a different stage".into());
            }
            if cache
                .prepared_tick()
                .is_some_and(|tick| tick > self.run.ticks)
            {
                return Err("saved geometry prepared in the future".into());
            }
            for (slot, entity, _, _) in cache.bindings() {
                if let Some(entity) = entity {
                    if let Some(actual) = world.get::<ActorSlot>(entity) {
                        if *actual != slot {
                            return Err(
                                "geometry cache references the wrong live actor slot".into()
                            );
                        }
                    }
                }
            }
        }
        let actor_names =
            required_owner::<ActorNameRegistry>(&world)?.with_checkpoint_value(self.actor_names)?;
        let mut fresh_effects = WorldEffects::default();
        fresh_effects.reset(world.resource::<WorldCollision>().executable())?;
        let world_effects = fresh_effects.with_checkpoint_value(self.world_effects)?;
        let mut fresh_drops = CorpseDrops::default();
        fresh_drops.reset(world.resource::<WorldCollision>().executable())?;
        let corpse_drops = fresh_drops.with_checkpoint_value(self.corpse_drops)?;
        let collision = world
            .resource::<WorldCollision>()
            .prepare_checkpoint_state(self.collision)?;
        let stage_entry = world
            .get_resource::<crate::stage_entry::LoadedStageEntry>()
            .cloned();
        let player_content = world
            .get_resource::<crate::player_content::LoadedPlayerContent>()
            .cloned();
        let mut campaign_scene = self.campaign_scene.into_value();
        if legacy_menu && let Some(scene) = campaign_scene.as_mut() {
            scene.upgrade_menu_background(descriptor, world.resource::<crate::stage_entry::LoadedStageEntry>())?;
        }
        let snapshot = Box::new(GameSnapshot {
            phase: self.phase,
            pending_phase: self.pending_phase,
            terminal_session: self.terminal_session,
            finale: self.finale,
            campaign_scene,
            render_offsets: self.render_offsets,
            player_content: player_content,
            stage_entry: stage_entry,
            static_pipeline_active: self.static_pipeline_active,
            environment_controls: environment_controls,
            static_scene_rows: static_scene_rows,
            frame_geometry: frame_geometry,
            pose_pool: self.pose_pool,
            action_metadata: Some(metadata),
            campaign_route: self.campaign_route,
            script_gates: script_gates,
            run: self.run,
            stage21: stage21,
            stage72_motion: self.stage72_motion,
            subway: subway,
            sequence_objects: sequence_objects,
            scene_update_order: scene_update_order,
            cryo_chambers: cryo_chambers,
            subway_carry: self.subway_carry,
            slots: self.slots,
            items: self.items,
            audio: self.audio,
            shared_stage_audio: self.shared_stage_audio,
            rails: self.rails,
            lives: self.lives,
            partner: self.partner,
            difficulty: self.difficulty,
            intent: self.intent,
            modern_input: self.modern_input,
            grapple,
            enemy_grab,
            target_selection: self.target_selection,
            player_aim: self.player_aim,
            action_trails: self.action_trails,
            actor_names: actor_names,
            player_hud_displayed: self.player_hud_displayed,
            pose: self.pose,
            effects: self.effects,
            world_effects: world_effects,
            corpse_drops: corpse_drops,
            camera: self.camera,
            sky_presentation: self.sky_presentation,
            collision: collision,
            combat: self.combat,
            god_mode: self.god_mode,
            actors: actors,
            bikes: bikes,
            props: props,
            objects: self.objects,
        });
        install_domain(&mut world, &snapshot)?;
        //Absent owners remove prepared baseline owners; never inherit a fresh
        //stage owner when the saved domain explicitly recorded its absence.
        let finale = snapshot
            .finale
            .as_ref()
            .map(|saved| {
                crate::finale_host::prepare_restore(
                    source_world,
                    saved,
                    &snapshot.items,
                    &snapshot.world_effects,
                    snapshot.combat,
                    snapshot
                        .render_offsets
                        .as_ref()
                        .ok_or("finale checkpoint lacks saved render offsets")?,
                ).map(Box::new)
            })
            .transpose()?;
        let campaign_scene=snapshot.campaign_scene.as_ref().map(|saved|crate::campaign_scene_host::prepare_restore(
            source_world,saved,&snapshot.items,&snapshot.world_effects,snapshot.combat,
            snapshot.render_offsets.as_ref().ok_or("campaign checkpoint lacks saved render offsets")?,
            snapshot.stage_entry.as_ref().ok_or("campaign checkpoint lacks background stage recipe")?
        ).map(Box::new)).transpose()?;
        let services = if finale.is_some() || campaign_scene.is_some() {
            super::super::restored_stage_services::PreparedRestoredStageServices::prepare_finale(
                &world,
                snapshot.static_pipeline_active,
            )?
        } else {
            super::super::restored_stage_services::PreparedRestoredStageServices::prepare(
                &mut world,
                snapshot.static_pipeline_active,
            )?
        };
        if let Some(audio) = &snapshot.audio {
            let mut mixer = crate::game_audio::GameAudio::empty(false);
            mixer.restore_state(audio);
            world.insert_resource(mixer);
            world.insert_resource(crate::game_audio::SoundCueQueue::default());
        } else {
            world.remove_resource::<crate::game_audio::GameAudio>();
            world.insert_resource(
                self.audio_without_device
                    .as_ref()
                    .map(crate::game_audio::AudioSaveState::checkpoint_pending_queue)
                    .transpose()?
                    .unwrap_or_default(),
            );
        }
        Ok(StagedCheckpointDomain {
            world,
            snapshot,
            assets,
            services,
            audio_without_device: self.audio_without_device,
            finale,
            campaign_scene,
        })
    }
}
fn install_domain(world: &mut World, s: &GameSnapshot) -> Result<(), String> {
    world.resource_mut::<crate::damage::DamageRules>().set_difficulty(s.difficulty);
    optional(world, s.render_offsets.clone());
    optional(world, s.environment_controls.clone());
    optional(world, s.static_scene_rows.clone());
    optional(world, s.frame_geometry.clone());
    optional(world, s.stage72_motion.clone());
    optional(world, s.subway.clone());
    optional(world, s.sequence_objects.clone());
    optional(world, s.scene_update_order.clone());
    optional(world, s.cryo_chambers.clone());
    optional(world, s.subway_carry.clone());
    optional(world, s.shared_stage_audio.clone());
    optional(world, s.script_gates.clone());
    optional(world, s.stage21.clone());
    optional(world, s.sky_presentation.clone());
    //Snapshot playback already owns its retained cache. Allocation hooks
    //must not reinterpret a saved vacant-slot cache as a new spawn handoff.
    world.insert_resource(super::super::actor_pose_pool::ActorPosePool::default());
    world.insert_resource(s.campaign_route.clone());
    world.insert_resource(s.run.clone());
    world.insert_resource(s.slots.clone());
    world.insert_resource(s.items.clone());
    world.insert_resource(s.rails.clone());
    let (lives,terminal)=s.lives.restore_solo();
    world.insert_resource(lives);
    world.insert_resource(terminal);
    world.insert_resource(PlayerIntents::from_solo(s.intent));
    world.insert_resource(PlayerModernInputMemories::from_solo(s.modern_input));
    world.insert_resource(s.grapple.clone());
    world.insert_resource(s.enemy_grab.clone());
    world.insert_resource(crate::game::PlayerTargetSelections::from_solo(s.target_selection));
    world.insert_resource(s.player_aim.clone());
    world.insert_resource(s.action_trails.clone());
    world.insert_resource(s.actor_names.clone());
    world.insert_resource(PlayerPosesBeforeUpdate::from_solo(s.pose));
    world.insert_resource(s.effects.clone());
    world.insert_resource(s.world_effects.clone());
    world.insert_resource(s.corpse_drops.clone());
    world.insert_resource(State::new(s.phase));
    world.insert_resource(
        s.pending_phase
            .map_or(NextState::Unchanged, NextState::Pending),
    );
    world.insert_resource(SourceHudState::new(s.player_hud_displayed));
    if let Some(partner) = &s.partner {
        partner.install(world, s.player_hud_displayed);
    }
    world.insert_resource(DevStart {
        god_mode: s.god_mode,
        ..Default::default()
    });
    world.resource_mut::<CameraHeading>().load_state(s.camera);
    world
        .resource_mut::<WorldCollision>()
        .load_state(&s.collision);
    world.resource_mut::<CombatDirector>().load_state(s.combat);
    for actor in &s.actors {
        super::checkpoint_actor_materialization::insert_actor(world.entity_mut(actor.original),actor)?;
    }
    world.insert_resource(s.roster(|e| e));
    for saved in &s.bikes {
        let mut entity = world.entity_mut(saved.original);
        entity.insert((
            saved.contacts,
            saved.region,
            saved.elevation,
            CharacterId::Bike,
            saved.body,
            saved.bike,
            saved.playback.clone(),
            saved.swing,
            saved.integrity,
            saved.feedback,
        ));
        if let Some(v) = saved.audio {
            entity.insert(v);
        }
        if let Some(v) = saved.profile {
            entity.insert(v);
        }
        if let Some(v) = saved.turn_intent {
            entity.insert(v);
        }
        if let Some(v) = saved.contact_credit {
            entity.insert(v);
        }
        if let Some(v) = saved.carry_state {
            entity.insert(v);
        }
    }
    for object in &s.objects {
        world.spawn(*object);
    }
    //Restore exact unbound cache ownership only after every playback on_insert.
    world.insert_resource(s.pose_pool.clone());
    Ok(())
}




