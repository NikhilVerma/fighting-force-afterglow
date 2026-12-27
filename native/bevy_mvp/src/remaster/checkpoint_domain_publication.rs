//!Explicit typed simulation publication into an existing App World.
//!No renderer/store/window/UI/profile/telemetry ownership crosses this boundary.
use crate::game::PlayerPosesBeforeUpdate;
use super::checkpoint_actor_records::{ActorSnapshot, BikeSnapshot};
use super::*;
use crate::game::PlayerIntents;
use bevy::ecs::entity::{EntityHashMap, EntityMapper, SceneEntityMapper};
use std::collections::{HashMap, HashSet};

macro_rules! canonical_owners {
    (required {$($required:ident:$rt:ty),* $(,)?} optional {$($optional:ident:$ot:ty),* $(,)?})=>{
        struct CanonicalOwners {$($required:$rt,)*$($optional:Option<$ot>,)*}
        impl CanonicalOwners {
            fn prepare(world:&mut World)->Result<Self,String>{
                //Complete admission before removing even a staging resource.
                $(if !world.contains_resource::<$rt>(){return Err(format!("prepared canonical owner absent: {}",std::any::type_name::<$rt>()))})*
                Ok(Self{$($required:world.remove_resource::<$rt>().expect("required staging owner admitted"),)*$($optional:world.remove_resource::<$ot>(),)*})
            }
            fn publish(self,world:&mut World){
                $(world.insert_resource(self.$required);)*
                $(if let Some(value)=self.$optional{world.insert_resource(value);}else{world.remove_resource::<$ot>();})*
            }
        }
    }
}
canonical_owners! {
required {
    stage:crate::content::StageBlueprint,
    collision:WorldCollision,
    targets:crate::game::enemy_targeting::EnemyTargetCatalog,
    car_frames:crate::game::car_frame_motion::CarFrameProfiles,
    camera:CameraHeading,
    math:crate::motion_math::MotionMath,
    combat:CombatDirector,
    names:ActorNameRegistry,
    characters:crate::character_visual::CharacterAssets,
    motion:crate::content::MotionProfile,
    damage:crate::damage::DamageRules,
    loaded_player:crate::player_content::LoadedPlayerContent,
    selected_player:crate::content::SelectedPlayer,
    controllers:crate::game::ordinary_actor_capability::ActorControllerPlan,
    route:crate::campaign_route::CampaignRoute,
    lives:PlayerLives,
    terminal:crate::player_life::PlayerRunTerminal,
    loaded_stage:crate::stage_entry::LoadedStageEntry,
    run:StageRun,
    slots:ActorSlots,
    items:WorldItems,
    rails:crate::game::rail_weapon::ExtractedRails,
    intents:PlayerIntents,
    modern:PlayerModernInputMemories,
    grapple:PlayerGrapple,
    enemy_grab:crate::game::enemy_grab::EnemyGrab,
    target_selection:crate::game::PlayerTargetSelections,
    aim:crate::player_aim::PlayerAim,
    trails:crate::action_trails::ActionTrails,
    poses:PlayerPosesBeforeUpdate,
    impacts:ImpactEffects,
    world_effects:WorldEffects,
    drops:CorpseDrops,
    hud:SourceHudState,
}
optional {
    secondary_player_motion:crate::player_motion::SecondaryPlayerMotion,
    assignments:crate::game::InputAssignments,
    team_attack:crate::game::player_combat_owner::SourceUnarmedPlayerPolicy,
    close_tables:crate::vulkan_close_attack::CloseAttackTables,
    bike_spawn:crate::game::bike_integrity::BikeSpawnProfile,
    cryo:crate::cryo_chamber_host::CryoChamberRuntime,
    gates:crate::script_gate_runtime::ScriptGateRuntime,
    stage21:crate::stage21_object_host::Stage21ObjectHost,
    sequence:crate::scripted_object_runtime::SequenceObjects,
    order:crate::game::scene_update_order::SceneUpdateOrder,
    rows:crate::game::static_scene_rows::StaticSceneRows,
    environment:crate::game::actor_environment_suffix::EnvironmentControls,
    traffic:crate::traffic_motion::TrafficProfiles,
    rider_content:crate::stage_encounter_content::HoverBikeRiderContent,
    subway:crate::stage41_host::Stage41Host,
    subway_carry:crate::stage41_host::SubwayCarry,
    campaign_player:crate::player_life::CampaignPlayerState,
    frame_geometry:crate::game::cached_actor_geometry::ActorFrameGeometry,
    stage72:crate::stage72_motion::Stage72MotionHost,
    shared_audio:crate::game::vulkan_bootstrap::SharedStageAudio,
    sky_state:crate::sky_visual::SkyPresentationState,
    offsets:crate::cinematic_render_offsets::RenderOffsets,
}
}

///CPU recipes remain paired with their ordinary GPU generation, not simulation.
struct CpuProjectionOwners {
    art: Option<crate::presentation::GameArt>,
    hud_art: Option<crate::source_hud::SourceHudArt>,
    impact_art: Option<crate::impact_visual::ImpactArt>,
    effect_art: Option<crate::effect_visual::EffectVisualAssets>,
    scenery11: Option<crate::stage_visual::StageVisualAssets>,
    scenery: Option<crate::stage_scene_visual::StageSceneAssets>,
    sky_art: Option<crate::sky_visual::SkyArt>,
}
impl CpuProjectionOwners {
    fn take(world: &mut World) -> Self {
        Self {
            art: world.remove_resource::<crate::presentation::GameArt>(),
            hud_art: world.remove_resource::<crate::source_hud::SourceHudArt>(),
            impact_art: world.remove_resource::<crate::impact_visual::ImpactArt>(),
            effect_art: world.remove_resource::<crate::effect_visual::EffectVisualAssets>(),
            scenery11: world.remove_resource::<crate::stage_visual::StageVisualAssets>(),
            scenery: world.remove_resource::<crate::stage_scene_visual::StageSceneAssets>(),
            sky_art: world.remove_resource::<crate::sky_visual::SkyArt>(),
        }
    }
    fn publish(self, world: &mut World) {
        if let Some(value) = self.art {
            world.insert_resource(value);
        } else {
            world.remove_resource::<crate::presentation::GameArt>();
        }
        if let Some(value) = self.hud_art {
            world.insert_resource(value);
        } else {
            world.remove_resource::<crate::source_hud::SourceHudArt>();
        }
        if let Some(value) = self.impact_art {
            world.insert_resource(value);
        } else {
            world.remove_resource::<crate::impact_visual::ImpactArt>();
        }
        if let Some(value) = self.effect_art {
            world.insert_resource(value);
        } else {
            world.remove_resource::<crate::effect_visual::EffectVisualAssets>();
        }
        if let Some(value) = self.scenery11 {
            world.insert_resource(value);
        } else {
            world.remove_resource::<crate::stage_visual::StageVisualAssets>();
        }
        if let Some(value) = self.scenery {
            world.insert_resource(value);
        } else {
            world.remove_resource::<crate::stage_scene_visual::StageSceneAssets>();
        }
        if let Some(value) = self.sky_art {
            world.insert_resource(value);
        } else {
            world.remove_resource::<crate::sky_visual::SkyArt>();
        }
    }
}
enum CpuProjectionPolicy {
    Replace,
    Retain,
}
enum ProjectionPublication {
    Replace(CpuProjectionOwners),
    Retain,
}
impl ProjectionPublication {
    fn publish(self, world: &mut World) {
        if let Self::Replace(cpu) = self {
            cpu.publish(world);
        }
    }
}

///Only construct after full wire/source/graph and renderer admission. Preparation
///is read-only for the live App; extraction changes only the disposable domain.
pub(super) struct PreparedDomainPublication {
    owners: Box<CanonicalOwners>,
    projection: ProjectionPublication,
    snapshot: Box<GameSnapshot>,
    actors: Vec<ActorSnapshot<Entity>>,
    bikes: Vec<BikeSnapshot<Entity>>,
    retired: Vec<Entity>,
    geometry: Option<crate::game::cached_actor_geometry::FrameGeometrySnapshot<Entity>>,
}
impl PreparedDomainPublication {
    pub(super) fn prepare(staged: &mut World, snapshot: Box<GameSnapshot>) -> Result<Self, String> {
        Self::prepare_with_projection(staged, snapshot, CpuProjectionPolicy::Replace)
    }
    pub(super) fn prepare_retaining_projection(
        staged: &mut World,
        snapshot: Box<GameSnapshot>,
    ) -> Result<Self, String> {
        Self::prepare_with_projection(staged, snapshot, CpuProjectionPolicy::Retain)
    }
    fn prepare_with_projection(
        staged: &mut World,
        mut snapshot: Box<GameSnapshot>,
        policy: CpuProjectionPolicy,
    ) -> Result<Self, String> {
        //Enumerates all payloads and references, rejects unknown living refs and
        //duplicate slots, and prevents future snapshot fields being ignored.
        let _complete = super::checkpoint_wire::GameSnapshotWire::from_snapshot(&snapshot, staged)?;
        let mut live = HashSet::new();
        for actor in &snapshot.actors {
            if actor.player.is_some()!=actor.contact_grace.is_some(){
                return Err("saved actor contact grace/role mismatch".into());
            }
            if actor.player.is_some() == actor.enemy.is_some() {
                return Err("canonical actor role is not exclusive".into());
            }
            if !live.insert(actor.original)
                || staged.get::<ActorSlot>(actor.original) != Some(&actor.slot)
            {
                return Err("canonical actor payload/slot absent or duplicated".into());
            }
        }
        for bike in &snapshot.bikes {
            if !live.insert(bike.original)
                || staged.get::<ActorSlot>(bike.original) != Some(&bike.slot)
            {
                return Err("canonical bike payload/slot absent or duplicated".into());
            }
        }
        for (entity, _) in &snapshot.props {
            if !live.insert(*entity) || staged.get::<Prop>(*entity).is_none() {
                return Err("canonical Prop payload absent or duplicated".into());
            }
        }
        let mut retired = Vec::new();
        let mut seen = live.clone();
        let mut identify = |entity: Entity| -> Result<Entity, String> {
            if !live.contains(&entity) && staged.get_entity(entity).is_ok() {
                return Err("canonical reference targets an uncaptured living entity".into());
            }
            if seen.insert(entity) {
                retired.push(entity);
            }
            Ok(entity)
        };
        let mut actors = Vec::new();
        for actor in &snapshot.actors {
            //Validate immutable decoder/reaction fields now; publication only
            //substitutes a bijective admitted Entity namespace.
            ActorSnapshot::from_saved(actor, &mut identify)?.into_saved(&mut Ok)?;
            actors.push(ActorSnapshot::from_saved(actor, &mut identify)?);
        }
        let mut bikes = Vec::new();
        for bike in &snapshot.bikes {
            BikeSnapshot::from_saved(bike, &mut identify)?.into_saved(&mut Ok)?;
            bikes.push(BikeSnapshot::from_saved(bike, &mut identify)?);
        }
        let geometry = snapshot
            .frame_geometry
            .as_ref()
            .map(|g| g.snapshot_with_ids(&mut identify))
            .transpose()?;
        if let Some(g) = &snapshot.frame_geometry {
            crate::game::cached_actor_geometry::ActorFrameGeometry::from_snapshot_with_ids(
                g.snapshot_with_ids(&mut identify)?,
                Ok,
            )?;
        }
        drop(identify);
        let identity: HashMap<_, _> = live.iter().copied().map(|e| (e, e)).collect();
        if let Some(order) = &snapshot.scene_update_order {
            order.clone().remap_entities(&identity)?;
        }
        if let Some(host) = &snapshot.stage21 {
            host.clone().remap_prop_entities(&identity)?;
        }
        //Complete reciprocal live bike ownership is required, not attribution.
        for actor in &snapshot.actors {
            if let Some(m) = actor.mounted {
                let bike = snapshot
                    .bikes
                    .iter()
                    .find(|b| b.original == m.bike && b.slot == m.bike_slot)
                    .ok_or("canonical mount has no live bike")?;
                if bike.bike.rider != actor.original || bike.bike.rider_slot != actor.slot {
                    return Err("canonical mount is not reciprocal".into());
                }
            }
        }
        for bike in &snapshot.bikes {
            let actor = snapshot
                .actors
                .iter()
                .find(|a| a.original == bike.bike.rider && a.slot == bike.bike.rider_slot)
                .ok_or("canonical bike has no live rider")?;
            if !actor
                .mounted
                .is_some_and(|m| m.bike == bike.original && m.bike_slot == bike.slot)
            {
                return Err("canonical rider is not reciprocal".into());
            }
        }
        let owners = Box::new(CanonicalOwners::prepare(staged)?);
        let projection = match policy {
            CpuProjectionPolicy::Retain => ProjectionPublication::Retain,
            CpuProjectionPolicy::Replace => {
                ProjectionPublication::Replace(CpuProjectionOwners::take(staged))
            }
        };
        Ok(Self {
            owners,
            projection,
            snapshot,
            actors,
            bikes,
            retired,
            geometry,
        })
    }
    ///Call only after audio/finale/terminal/backend admission. No input-driven
    ///Result/IO follows allocation, and no existing live object is used as a
    ///fallback. New empty IDs precede teardown; they have no gameplay components.
    pub(super) fn publish(self, world: &mut World) -> Box<GameSnapshot> {
        let Self {
            mut owners,
            projection,
            mut snapshot,
            actors,
            bikes,
            retired,
            geometry,
        } = self;
        //The enclosing restore controller flushes BEFORE all admission. Running
        //unrelated queued commands here could invalidate accepted view leases.
        let outgoing = world
            .iter_entities()
            .filter(|entity| {
                entity.contains::<Fighter>()
                    || entity.contains::<BikeActor>()
                    || entity.contains::<Prop>()
                    || entity.contains::<WorldObjectVisual>()
                    || entity.contains::<GroundItemVisual>()
                    || entity.contains::<MissileVisual>()
                    || entity.contains::<ModelFragmentVisual>()
            })
            .map(|e| e.id())
            .collect::<Vec<_>>();
        let mut mapping = HashMap::new();
        for actor in &snapshot.actors {
            mapping.insert(actor.original, world.spawn_empty().id());
        }
        for bike in &snapshot.bikes {
            mapping.insert(bike.original, world.spawn_empty().id());
        }
        for (entity, _) in &snapshot.props {
            mapping.insert(*entity, world.spawn_empty().id());
        }
        if !retired.is_empty() {
            //Supported dead-reference allocator, never a live placeholder actor.
            let mut keys = World::new();
            let keys = retired
                .iter()
                .map(|_| keys.spawn_empty().id())
                .collect::<Vec<_>>();
            let mut dead = EntityHashMap::default();
            SceneEntityMapper::world_scope(&mut dead, world, |_, mapper| {
                for (old, key) in retired.into_iter().zip(keys) {
                    mapping.insert(old, mapper.get_mapped(key));
                }
            });
        }
        let mut resolve = |old| {
            Ok(*mapping
                .get(&old)
                .expect("complete canonical reference map admitted before commit"))
        };
        snapshot.actors = actors
            .into_iter()
            .map(|a| {
                a.into_saved(&mut resolve)
                    .expect("validated actor values with bijective Entity substitution")
            })
            .collect();
        snapshot.bikes = bikes
            .into_iter()
            .map(|b| {
                b.into_saved(&mut resolve)
                    .expect("validated bike values with bijective Entity substitution")
            })
            .collect();
        for (entity, _) in &mut snapshot.props {
            *entity = mapping[entity];
        }
        if let Some(host) = &mut owners.stage21 {
            host.remap_prop_entities(&mapping)
                .expect("complete admitted Prop map");
            snapshot.stage21 = Some(host.clone());
        }
        if let Some(order) = &mut owners.order {
            order
                .remap_entities(&mapping)
                .expect("admitted scene owner graph under bijective map");
            snapshot.scene_update_order = Some(order.clone());
        }
        owners.frame_geometry = geometry.map(|g| {
            crate::game::cached_actor_geometry::ActorFrameGeometry::from_snapshot_with_ids(
                g,
                &mut resolve,
            )
            .expect("validated geometry with complete bijective reference map")
        });
        snapshot.frame_geometry = owners.frame_geometry.clone();
        //Old discard hooks can remember old skeleton slabs. Let them finish,
        //then isolate every incoming insertion from those outgoing caches.
        world.init_resource::<crate::game::actor_pose_pool::ActorPosePool>();
        for entity in outgoing {
            world.despawn(entity);
        }
        world.flush();
        world.insert_resource(crate::game::actor_pose_pool::ActorPosePool::default());
        owners.publish(world);
        crate::game::clear_device_state(world);
        projection.publish(world);
        materialize_entities(world, &snapshot);
        // Rebuild both seats from the published namespace. Device entities
        // stay in the host namespace and are never snapshot object references.
        world.remove_resource::<crate::local_coop::ReadyPlayers>();
        world.insert_resource(snapshot.roster(|e| e));
        //Difficulty is already part of the published DamageRules owner.
        //God mode is the only saved developer setting.
        world.resource_mut::<DevStart>().god_mode = snapshot.god_mode;
        snapshot
    }
}
fn materialize_entities(world: &mut World, s: &GameSnapshot) {
    for actor in &s.actors {
        super::checkpoint_actor_materialization::insert_actor(world.entity_mut(actor.original),actor).expect("actor components admitted before publication");
    }
    for saved in &s.bikes {
        let mut entity = world.entity_mut(saved.original);
        entity.insert(saved.slot);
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
    for (entity, prop) in &s.props {
        world.entity_mut(*entity).insert(prop.clone());
    }
    world.insert_resource(s.pose_pool.clone());
    for object in &s.objects {
        world.spawn(*object);
    }
}

