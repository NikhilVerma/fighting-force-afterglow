//! Source438FB0 per-controller geometry cache, independent of decoder progress.
//! Bytes are a sampled value over the one retained skeleton, never another clock.
use super::scripted_movement_owner::ScriptedActorPlayback;
use super::*;
use fighting_force_pc_core::pc_pose_joints;
#[derive(Clone, Debug)]
pub(crate) struct CachedActorGeometry {
    pose: [u8; 0x118],
}
impl CachedActorGeometry {
    fn zero() -> Self {
        Self { pose: [0; 0x118] }
    }
    fn from_source_pose(pose: [u8; pc_pose_joints::POSE_BYTES]) -> Result<Self, String> {
        Ok(Self {
            pose: pose[..0x118]
                .try_into()
                .map_err(|_| "short source pose output")?,
        })
    }

    pub(super) fn sample(
        art: &CharacterAssets,
        actor: &ScriptedActorPlayback,
        origin: [i32; 3],
        heading: u16,
        camera: crate::camera_heading::CameraPose,
    ) -> Result<Self, String> {
        Self::from_source_pose(art.scripted_skeleton_pose_with_offset(
            actor.character()?,
            actor.skeleton_angles(),
            actor.roots(),
            actor.local_forward_offset(),
            origin,
            heading,
            camera,
        )?)
    }
    pub(crate) fn joint(
        &self,
        art: &CharacterAssets,
        joint: u8,
        camera: crate::camera_heading::CameraPose,
    ) -> Result<[i32; 3], String> {
        art.cached_pose_joint_point(&self.pose, joint, camera)
    }
    pub(crate) fn held(
        &self,
        art: &CharacterAssets,
        model: i32,
        selector: i32,
        camera: crate::camera_heading::CameraPose,
    ) -> Result<[i32; 3], String> {
        art.cached_pose_held_point(&self.pose, model, selector, camera)
    }
}
///Legacy fixtures can use a decoded pose; canonical runtime uses the actual
///retained cache even before the first decode or after exhaustion.
#[derive(Clone, Copy)]
pub(crate) enum GeometryView<'a> {
    Retained(&'a CachedActorGeometry),
    Frame {
        cache: &'a ActorFrameGeometry,
        entity: Entity,
        slot: ActorSlot,
    },
    Decoded {
        character: CharacterId,
        pose: &'a SimulationPose,
        origin: [i32; 3],
        heading: u16,
    },
}
impl GeometryView<'_> {
    pub(crate) fn joint(
        self,
        art: &CharacterAssets,
        joint: u8,
        camera: crate::camera_heading::CameraPose,
    ) -> Result<[i32; 3], String> {
        match self {
            Self::Retained(cache) => cache.joint(art, joint, camera),
            Self::Frame {
                cache,
                entity,
                slot,
            } => cache.get(entity, slot)?.joint(art, joint, camera),
            Self::Decoded {
                character,
                pose,
                origin,
                heading,
            } => art.simulation_joint_point_fixed(character, pose, joint, origin, heading, camera),
        }
    }
    pub(crate) fn held(
        self,
        art: &CharacterAssets,
        model: i32,
        selector: i32,
        camera: crate::camera_heading::CameraPose,
    ) -> Result<[i32; 3], String> {
        match self {
            Self::Retained(cache) => cache.held(art, model, selector, camera),
            Self::Frame {
                cache,
                entity,
                slot,
            } => cache.get(entity, slot)?.held(art, model, selector, camera),
            Self::Decoded {
                character,
                pose,
                origin,
                heading,
            } => art.simulation_held_contact_point_fixed(
                character, pose, model, selector, origin, heading, camera,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub(crate) enum GeometryPhase {
    Unallocated,
    Rebuilt,
    RetainedBlink,
    RetainedCull,
    Vehicle,
}
#[derive(Clone, Debug)]
struct FrameSlot {
    entity: Option<Entity>,
    geometry: CachedActorGeometry,
    reason: GeometryPhase,
    sampled_tick: Option<u64>,
}
#[derive(Resource, Clone, Debug)]
pub(crate) struct ActorFrameGeometry {
    stage: Option<crate::stage_catalog::StageId>,
    prepared_tick: Option<u64>,
    slots: [FrameSlot; 8],
}
impl Default for ActorFrameGeometry {
    fn default() -> Self {
        Self {
            stage: None,
            prepared_tick: None,
            slots: std::array::from_fn(|_| FrameSlot {
                entity: None,
                geometry: CachedActorGeometry::zero(),
                reason: GeometryPhase::Unallocated,
                sampled_tick: None,
            }),
        }
    }
}
impl ActorFrameGeometry {
    ///Explicit raw-slot read for source services without a type admission
    ///(e.g.438DE0 owner hand release). No Entity fallback or new sampling.
    pub(crate) fn retained_slot_view(&self,slot:ActorSlot)->Result<GeometryView<'_>,String>{
        if self.prepared_tick.is_none(){return Err("raw source geometry has not been prepared".into())}
        let row=self.slots.get(usize::from(slot.0)).ok_or("raw geometry source slot outside0..7")?;
        Ok(GeometryView::Retained(&row.geometry))
    }

    pub(crate) fn stage(&self) -> Option<&crate::stage_catalog::StageId> {
        self.stage.as_ref()
    }
    pub(crate) fn prepared_tick(&self) -> Option<u64> {
        self.prepared_tick
    }
    pub(crate) fn bindings(
        &self,
    ) -> impl Iterator<Item = (ActorSlot, Option<Entity>, GeometryPhase, Option<u64>)> + '_ {
        self.slots.iter().enumerate().map(|(slot, row)| {
            (
                ActorSlot(slot as u8),
                row.entity,
                row.reason,
                row.sampled_tick,
            )
        })
    }
    ///Source35CC0/35B30/35A40 consume the same pre-player root matrix.
    pub(crate) fn bike_points(
        &self,
        art: &CharacterAssets,
        entity: Entity,
        slot: ActorSlot,
        camera: crate::camera_heading::CameraPose,
    ) -> Result<[[i32; 3]; 3], String> {
        let geometry = self.get(entity, slot)?;
        let local = |point| {
            fighting_force_pc_core::pc_special_joint_point::actor_local_world_point(
                art.executable(),
                &geometry.pose,
                point,
                camera.yaw,
                camera.pitch,
                camera.offset,
            )
        };
        Ok([
            geometry.joint(art, 1, camera)?,
            local([0, 0x10_0000, 0x100_0000])?,
            local([0, 0x400000, -0x880000])?,
        ])
    }
    pub(crate) fn charge_transform<'a>(
        &self,
        art: &'a CharacterAssets,
        entity: Entity,
        slot: ActorSlot,
        camera: crate::camera_heading::CameraPose,
    ) -> Result<crate::character_visual::ChargePointTransform<'a>, String> {
        art.cached_charge_point_transform(&self.get(entity, slot)?.pose, camera)
    }
    pub(crate) fn thruster_transform<'a>(
        &self,
        art: &'a CharacterAssets,
        entity: Entity,
        slot: ActorSlot,
        camera: crate::camera_heading::CameraPose,
    ) -> Result<crate::character_visual::JetThrusterTransform<'a>, String> {
        art.cached_jet_thruster_transform(&self.get(entity, slot)?.pose, camera)
    }
    pub(crate) fn get(
        &self,
        entity: Entity,
        slot: ActorSlot,
    ) -> Result<&CachedActorGeometry, String> {
        let row = self
            .slots
            .get(usize::from(slot.0))
            .ok_or("geometry source slot outside0..7")?;
        if self.prepared_tick.is_none() || row.entity != Some(entity) {
            return Err("actor has no matching pre-player frame geometry; new arrivals must return through source grace before cached-point reads".into());
        }
        Ok(&row.geometry)
    }
    pub(crate) fn bound_hands(
        &self,
        slot: ActorSlot,
        art: &CharacterAssets,
        camera: crate::camera_heading::CameraPose,
    ) -> Result<[[i32; 3]; 2], String> {
        let view = self.bound_view(slot)?;
        Ok([view.joint(art, 3, camera)?, view.joint(art, 2, camera)?])
    }
    pub(crate) fn bound_view(&self, slot: ActorSlot) -> Result<GeometryView<'_>, String> {
        let entity = self
            .slots
            .get(usize::from(slot.0))
            .and_then(|r| r.entity)
            .ok_or("frame geometry slot has no allocated identity")?;
        self.get(entity, slot)?;
        Ok(self.view(entity, slot))
    }
    pub(crate) fn view(&self, entity: Entity, slot: ActorSlot) -> GeometryView<'_> {
        GeometryView::Frame {
            cache: self,
            entity,
            slot,
        }
    }
    pub(crate) fn remapped(&self, map: &std::collections::HashMap<Entity, Entity>) -> Self {
        let mut restored = self.clone();
        for row in &mut restored.slots {
            row.entity = row.entity.and_then(|e| map.get(&e).copied());
            if row.entity.is_none() {
                row.reason = GeometryPhase::Unallocated;
            }
        }
        restored
    }
}
///427BC0 executes before44E970, not once at each later NPC callback. A hit
///can change body/heading/selection while this read-only output remains fixed.
pub(crate) fn prepare_frame(
    art: Res<CharacterAssets>,
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    camera: Res<CameraHeading>,
    lives: Res<PlayerLives>,
    mut cache: ResMut<ActorFrameGeometry>,
    mut exit: MessageWriter<AppExit>,
    actors: Query<(
        Entity,
        &ActorSlot,
        &CharacterId,
        &Body,
        &crate::actor_elevation::ActorElevation,
        Option<&PlayerHeading>,
        Option<&EnemyBrain>,
        Option<&ScriptedActorPlayback>,
        Option<&crate::source_action_playback::SourceActionPlayback>,
        Option<&SimulationPose>,
        Option<&EnemyDeath>,
        Option<&crate::vulkan_runtime::VulkanRuntime>,
        Option<&super::jet_native_controller::JetRuntime>,
        (Has<Player>, Has<VehicleBrain>, Option<&BikeActor>),
    )>,
) {
    if let Err(error) = try_prepare_frame(art, stage, run, camera, lives, cache, actors) {
        error!("source pre-player geometry: {error}");
        exit.write(AppExit::error());
    }
}
pub(crate) fn try_prepare_frame(
    art: Res<CharacterAssets>,
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    camera: Res<CameraHeading>,
    lives: Res<PlayerLives>,
    mut cache: ResMut<ActorFrameGeometry>,
    actors: Query<(
        Entity,
        &ActorSlot,
        &CharacterId,
        &Body,
        &crate::actor_elevation::ActorElevation,
        Option<&PlayerHeading>,
        Option<&EnemyBrain>,
        Option<&ScriptedActorPlayback>,
        Option<&crate::source_action_playback::SourceActionPlayback>,
        Option<&SimulationPose>,
        Option<&EnemyDeath>,
        Option<&crate::vulkan_runtime::VulkanRuntime>,
        Option<&super::jet_native_controller::JetRuntime>,
        (Has<Player>, Has<VehicleBrain>, Option<&BikeActor>),
    )>,
) -> Result<(), String> {
    prepare_inner(&art, &stage, &run, &camera, &lives, &mut cache, &actors)
}

fn prepare_inner(
    art: &CharacterAssets,
    stage: &StageBlueprint,
    run: &StageRun,
    camera: &CameraHeading,
    lives: &PlayerLives,
    cache: &mut ActorFrameGeometry,
    actors: &Query<(
        Entity,
        &ActorSlot,
        &CharacterId,
        &Body,
        &crate::actor_elevation::ActorElevation,
        Option<&PlayerHeading>,
        Option<&EnemyBrain>,
        Option<&ScriptedActorPlayback>,
        Option<&crate::source_action_playback::SourceActionPlayback>,
        Option<&SimulationPose>,
        Option<&EnemyDeath>,
        Option<&crate::vulkan_runtime::VulkanRuntime>,
        Option<&super::jet_native_controller::JetRuntime>,
        (Has<Player>, Has<VehicleBrain>, Option<&BikeActor>),
    )>,
) -> Result<(), String> {
    let tick = run
        .ticks
        .checked_add(1)
        .ok_or("source frame geometry tick overflow")?;
    if cache.stage.as_ref().is_some_and(|id| id != &stage.stage_id) {
        *cache = ActorFrameGeometry::default();
    }
    cache.stage = Some(stage.stage_id.clone());
    cache.prepared_tick = Some(tick);
    for row in &mut cache.slots {
        row.entity = None;
        row.reason = GeometryPhase::Unallocated;
    }
    let mut ordered: Vec<_> = actors.iter().collect();
    ordered.sort_by_key(|(_, slot, ..)| if slot.0 < 2 { slot.0 + 6 } else { slot.0 - 2 });
    for (
        entity,
        slot,
        character,
        body,
        elevation,
        player_heading,
        brain,
        scripted,
        playback,
        pose,
        death,
        vulkan,
        jet,
        (player, vehicle, bike),
    ) in ordered
    {
        let kind=super::actor_presence::kind_from_owners(player,Some(*character),brain,scripted,vehicle,bike.is_some())?;
        if super::actor_presence::project(*slot,player,kind,Some(lives))?.is_none(){continue}
        let row=cache.slots.get_mut(usize::from(slot.0)).ok_or("prepared actor outside source slot pool")?;
        if row.entity.replace(entity).is_some(){return Err("duplicate actor in frame geometry preparation".into())}
        if vehicle || kind == 17 {
            row.reason = GeometryPhase::Vehicle;
            continue;
        }
        let age = if player {
            lives.get(crate::game::PlayerSlot::new(slot.0)?).source_death_age()
        } else if let Some(v) = vulkan {
            v.death_age as u8
        } else if let Some(j) = jet {
            j.death_age as u8
        } else {
            death.map_or(0, |d| d.counter)
        };
        if age & 2 != 0 {
            row.reason = GeometryPhase::RetainedBlink;
            continue;
        }
        let origin = [
            body.source_position.x,
            elevation.source_fixed(),
            body.source_position.z,
        ];
        if kind != 51 && !art.source_geometry_visible(*character, origin, camera.pose())? {
            row.reason = GeometryPhase::RetainedCull;
            continue;
        }
        let heading = player_heading
            .map(|h| h.index)
            .or_else(|| brain.map(|b| b.heading_index))
            .or_else(|| bike.map(|b| b.motion.heading()));
        let heading = heading.ok_or("source geometry heading owner absent")?;
        row.geometry = if let Some(actor) = scripted {
            CachedActorGeometry::sample(art, actor, origin, heading, camera.pose())?
        } else {
            let pose = playback
                .and_then(|p| p.pose())
                .or(pose)
                .ok_or("source geometry actor lacks actual retained/decoded pose")?;
            CachedActorGeometry::from_source_pose(art.simulation_cached_pose(
                *character,
                pose,
                origin,
                heading,
                camera.pose(),
            )?)?
        };
        row.reason = GeometryPhase::Rebuilt;
        row.sampled_tick = Some(tick);
    }
    Ok(())
}

///The enclosing save assigns one stable ID namespace across every mutable object.
///No Entity bits or slot numbers are persisted as object identity here.
#[derive(serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrameGeometrySnapshot<Id> {
    #[serde(deserialize_with="required_checkpoint_option")]
    stage:Option<String>,
    #[serde(deserialize_with="required_checkpoint_option")]
    prepared_tick:Option<u64>,
    slots:[FrameGeometrySlotSnapshot<Id>;8],
}
#[derive(serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(bound(deserialize="Id: serde::Deserialize<'de>"))]
struct FrameGeometrySlotSnapshot<Id> {
    #[serde(deserialize_with="required_checkpoint_option")]
    object:Option<Id>,
    pose:Vec<u8>,
    reason:GeometryPhase,
    #[serde(deserialize_with="required_checkpoint_option")]
    sampled_tick:Option<u64>,
}
impl ActorFrameGeometry {
    pub(crate) fn snapshot_with_ids<Id>(
        &self,mut identify:impl FnMut(Entity)->Result<Id,String>,
    )->Result<FrameGeometrySnapshot<Id>,String> {
        let mut slots=Vec::with_capacity(8);
        for row in &self.slots {
            slots.push(FrameGeometrySlotSnapshot {
                object:row.entity.map(&mut identify).transpose()?,
                pose:row.geometry.pose.to_vec(),reason:row.reason,sampled_tick:row.sampled_tick,
            });
        }
        Ok(FrameGeometrySnapshot {
            stage:self.stage.as_ref().map(|stage|stage.as_str().to_owned()),
            prepared_tick:self.prepared_tick,
            slots:slots.try_into().map_err(|_|"frame geometry slot count changed")?,
        })
    }
    ///Resolve against a fully prepared save-local object table, before replacing
    ///the live world. Missing references are errors, never old Entity fallbacks.
    pub(crate) fn from_snapshot_with_ids<Id>(
        snapshot:FrameGeometrySnapshot<Id>,mut resolve:impl FnMut(Id)->Result<Entity,String>,
    )->Result<Self,String> {
        let stage=snapshot.stage.as_deref().map(crate::stage_catalog::StageId::parse).transpose()?;
        if stage.is_some()!=snapshot.prepared_tick.is_some() {
            return Err("saved frame geometry has an incomplete preparation boundary".into());
        }
        let mut bound=std::collections::HashSet::new();
        let mut slots=Vec::with_capacity(8);
        for (slot,row) in snapshot.slots.into_iter().enumerate() {
            let entity=row.object.map(&mut resolve).transpose()?;
            if entity.is_some()!=(row.reason!=GeometryPhase::Unallocated) {
                return Err(format!("saved frame geometry slot{slot} allocation reason disagrees with its binding"));
            }
            if let Some(entity)=entity {
                if snapshot.prepared_tick.is_none() || !bound.insert(entity) {
                    return Err("saved frame geometry has an unprepared or duplicate object binding".into());
                }
            }
            if let Some(sampled)=row.sampled_tick {
                if !snapshot.prepared_tick.is_some_and(|prepared|sampled<=prepared) {
                    return Err("saved frame geometry sampling lies outside its preparation boundary".into());
                }
            }
            let pose=row.pose.try_into().map_err(|pose:Vec<u8>|
                format!("saved frame geometry slot{slot} has {} bytes, expected0x118",pose.len()))?;
            slots.push(FrameSlot {entity,geometry:CachedActorGeometry {pose},reason:row.reason,sampled_tick:row.sampled_tick});
        }
        Ok(Self {stage,prepared_tick:snapshot.prepared_tick,
            slots:slots.try_into().map_err(|_|"saved frame geometry slot count changed")?})
    }
}


fn required_checkpoint_option<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de>>(d:D)->Result<Option<T>,D::Error>{
    <Option<T> as serde::Deserialize>::deserialize(d)
}
