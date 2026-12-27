//!Live32A/33A static callbacks. Every nested service sees the actual owner;
//!the physical car's model/pose/health remain on Prop, not Sequence copies.
use super::*;
use crate::scripted_object_runtime::SequenceObjects;
use fighting_force_pc_core::{
    pc_ambient_scene_callbacks as core,
    pc_collision::RuntimeGeometry,
    pc_item_update_registry::callback_address,
    pc_object_collision::ObjectGeometry,
    pc_vehicle_audio::{ListenerPose, VehicleAudioCommand},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PimpcarMotion {
    acceleration_frames: i16,
}
impl PimpcarMotion {
    pub(crate) fn acceleration_frames(&self) -> i16 {
        self.acceleration_frames
    }
}
///Called after actual Prop/scene bindings on a new attempt. Restore retains
///the existing typed component state; this never reseeds a running callback.
pub(crate) fn install(world: &mut World) -> Result<(), String> {
    let Some(objects) = world.get_resource::<SequenceObjects>() else {
        for entity in world.iter_entities() {
            if let Some(prop) = entity.get::<Prop>() {
                if callback_address(prop.model_id)? == Some(0x41dce0) {
                    return Err("PIMPCAR source initializer owner absent".into());
                }
            }
        }
        return Ok(());
    };
    let mut profiles = Vec::new();
    for (slot, row) in objects.initial().objects.iter().enumerate() {
        if callback_address(row.model_id)? == Some(0x41dce0) {
            profiles.push((slot, objects.initial().origins[slot], row.initializer.at_1a));
        }
    }
    if profiles.is_empty() {
        return Ok(());
    }
    let order = world
        .get_resource::<scene_update_order::SceneUpdateOrder>()
        .ok_or("PIMPCAR source order absent")?;
    let mut bindings = Vec::new();
    for (slot, origin, acceleration_frames) in profiles {
        if order.initialized_origin(order.slot(slot)?)? != origin {
            return Err("PIMPCAR source provenance differs".into());
        }
        let Some(scene_update_order::SceneOwner::Prop(entity)) = order.binding(slot)?.owner else {
            return Err("PIMPCAR requires its actual physical Prop owner".into());
        };
        let prop = world
            .get::<Prop>(entity)
            .ok_or("PIMPCAR Prop reference absent")?;
        if prop.source_mpd_offset != origin.mpd_offset {
            return Err("PIMPCAR Prop origin differs".into());
        }
        if prop.pimpcar_motion.is_none() {
            if callback_address(prop.model_id)? != Some(0x41dce0) {
                return Err("PIMPCAR changed before typed motion installation".into());
            }
            bindings.push((entity, acceleration_frames));
        }
    }
    for (entity, acceleration_frames) in bindings {
        world.get_mut::<Prop>(entity).unwrap().pimpcar_motion = Some(PimpcarMotion {
            acceleration_frames,
        });
    }
    Ok(())
}
pub(crate) fn supports(callback: u32) -> bool {
    matches!(
        callback,
        0x41d090 | 0x41dce0 | 0x41e030 | 0x41e1a0 | 0x41e280
    )
}
fn entity_for(world: &World, slot: usize) -> Result<Option<Entity>, String> {
    let order = world
        .get_resource::<scene_update_order::SceneUpdateOrder>()
        .ok_or("street scene order absent")?;
    match order.binding(slot)?.owner {
        Some(scene_update_order::SceneOwner::Prop(entity)) => Ok(Some(entity)),
        Some(scene_update_order::SceneOwner::CanonicalRow { row }) if row.index() == slot => {
            Ok(None)
        }
        _ => Err("street callback has no exact source-slot owner".into()),
    }
}
fn model(world: &World, slot: usize, entity: Option<Entity>) -> Result<i32, String> {
    if let Some(entity) = entity {
        Ok(world
            .get::<Prop>(entity)
            .ok_or("street Prop reference absent")?
            .model_id)
    } else {
        Ok(world
            .get_resource::<SequenceObjects>()
            .and_then(|o| o.ordered_row(slot))
            .ok_or("street canonical row absent")?
            .model_id)
    }
}
pub(crate) fn validate_world_slot(world: &World, slot: usize) -> Result<(), String> {
    let entity = entity_for(world, slot)?;
    let callback =
        callback_address(model(world, slot, entity)?)?.ok_or("street callback is null")?;
    if !supports(callback) {
        return Err(format!("unjoined street callback{callback:08x}"));
    }
    if matches!(callback, 0x41dce0 | 0x41e030) {
        let prop = entity
            .and_then(|e| world.get::<Prop>(e))
            .ok_or("PIMPCAR callback requires actual Prop")?;
        if prop.pimpcar_motion.is_none() {
            return Err("PIMPCAR typed acceleration owner absent".into());
        }
        if !world.contains_resource::<WorldCollision>() {
            return Err("PIMPCAR real collision owner absent".into());
        }
        if world
            .get_resource::<SequenceObjects>()
            .and_then(|o| o.shared_scene_assets())
            .is_none()
        {
            return Err("PIMPCAR loaded collision model bundle absent".into());
        }
    } else if entity.is_some() {
        return Err("nonphysical street callback cannot use a Prop proxy".into());
    }
    if !world.contains_resource::<StageRun>() {
        return Err("street actual stage clock absent".into());
    }
    if !world.contains_resource::<SequenceObjects>() {
        return Err("street actual executable owner absent".into());
    }
    if !world.contains_resource::<SoundCueQueue>() || !world.contains_resource::<CameraHeading>() {
        return Err("street actual audio/camera services absent".into());
    }
    if matches!(callback, 0x41d090 | 0x41dce0 | 0x41e280)
        && (!world.contains_resource::<CombatDirector>()
            || !world.contains_resource::<WorldEffects>())
    {
        return Err("street actual RNG/effect pool services absent".into());
    }
    if matches!(callback, 0x41dce0 | 0x41e030 | 0x41e1a0)
        && !world.contains_resource::<vulkan_bootstrap::SharedStageAudio>()
    {
        return Err("street canonical stage audio absent".into());
    }
    if callback == 0x41e280
        && (!world.contains_resource::<WorldItems>() || !world.contains_resource::<StageRun>())
    {
        return Err("training car actual item/script owner absent".into());
    }
    Ok(())
}
struct Node<'a> {
    world: &'a mut World,
    slot: usize,
    entity: Option<Entity>,
}
impl Node<'_> {
    fn row(&self) -> &fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject {
        self.world
            .resource::<SequenceObjects>()
            .ordered_row(self.slot)
            .expect("validated canonical source slot")
    }
    fn channel_plus_one(&self) -> i16 {
        self.row().initializer.at_1e
    }
    fn set_channel_plus_one(&mut self, v: i16) {
        self.world
            .resource_mut::<SequenceObjects>()
            .ordered_rows_mut()[self.slot]
            .initializer
            .at_1e = v;
    }
    fn random(&mut self) -> u32 {
        self.world
            .resource_mut::<CombatDirector>()
            .shared_random_word()
    }
    fn mist(&mut self, p: [i32; 3]) -> Result<(), String> {
        self.world
            .resource_scope(|world, mut combat: Mut<CombatDirector>| {
                world
                    .resource_mut::<WorldEffects>()
                    .vehicle_dust(p, &mut combat);
            });
        Ok(())
    }
    fn players(&self) -> Result<fighting_force_pc_core::pc_stage_control::PlayerGate, String> {
        let mut players = self
            .world
            .iter_entities()
            .filter(|e| e.contains::<Player>())
            .map(|e| {
                let slot = e
                    .get::<ActorSlot>()
                    .ok_or("street player source slot absent")?
                    .0;
                let body = e.get::<Body>().ok_or("street player Body absent")?;
                let fighter = e.get::<Fighter>().ok_or("street player vitality absent")?;
                Ok((
                    slot,
                    (body.source_position.x, body.source_position.z),
                    i16::try_from(fighter.health)
                        .map_err(|_| "street player health exceeds source word")?,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        players.sort_by_key(|v| v.0);
        if players.is_empty()
            || players.len() > 2
            || players
                .iter()
                .enumerate()
                .any(|(i, p)| usize::from(p.0) != i)
        {
            return Err("street source gate requires actual contiguous player0/1".into());
        }
        let mut out = fighting_force_pc_core::pc_stage_control::PlayerGate {
            player_count: players.len() as i32,
            positions: [(0, 0); 2],
            health: [0; 2],
        };
        for (i, p) in players.into_iter().enumerate() {
            out.positions[i] = p.1;
            out.health[i] = p.2;
        }
        Ok(out)
    }
    fn control(&self) -> Result<usize, String> {
        let collision = self.world.resource::<WorldCollision>();
        Ok((0..collision.source_collision_count())
            .find(|&r| collision.linked_scene_slot(r) == Some(self.slot))
            .unwrap_or(collision.source_collision_count()))
    }
    fn contact(&mut self, record: usize) -> Result<(), String> {
        let geometry = self
            .world
            .resource::<WorldCollision>()
            .region_geometry(record)?;
        if record
            >= self
                .world
                .resource::<WorldCollision>()
                .source_collision_count()
        {
            return Err(
                "street source end-record contact needs a separate safe compatibility policy"
                    .into(),
            );
        }
        let RuntimeGeometry::OrientedRectangle {
            half_width_x,
            half_length_z,
            ..
        } = geometry
        else {
            return Err("PIMPCAR control lacks source code13 oriented geometry".into());
        };
        let p = core::Scene::position(self);
        let heading = self
            .world
            .get::<Prop>(self.entity.unwrap())
            .unwrap()
            .source_heading;
        let vehicle = fighting_force_pc_core::pc_vehicle_contact::VehicleFootprint {
            position: [p[0], p[2]],
            heading,
            half_extent: [
                i16::try_from(half_width_x).map_err(|_| "PIMPCAR width exceeds source word")?,
                i16::try_from(half_length_z).map_err(|_| "PIMPCAR depth exceeds source word")?,
            ],
        };
        let stage = self
            .world
            .resource::<StageBlueprint>()
            .stage_id
            .campaign_index()
            .ok_or("street stage index absent")? as i32;
        let tick = self.world.resource::<StageRun>().ticks.wrapping_add(1);
        self.world
            .resource_scope(|world, mut combat: Mut<CombatDirector>| {
                crate::vehicle_actor_contact::dispatch(world, &mut combat, vehicle, stage, tick)
            })
            .map(|_| ())
    }
}
impl core::Scene for Node<'_> {
    fn position(&self) -> [i32; 3] {
        if let Some(entity) = self.entity {
            let p = self.world.get::<Prop>(entity).unwrap();
            [p.source_position.x, p.bounce_y_fixed, p.source_position.z]
        } else {
            let p = self.row().position;
            [p.x, p.y, p.z]
        }
    }
    fn set_position(&mut self, v: [i32; 3]) {
        if let Some(entity) = self.entity {
            let mut p = self.world.get_mut::<Prop>(entity).unwrap();
            p.source_position = FixedPoint { x: v[0], z: v[2] };
            p.bounce_y_fixed = v[1];
        } else {
            self.world
                .resource_mut::<SequenceObjects>()
                .ordered_rows_mut()[self.slot]
                .position = fighting_force_pc_core::pc_scene_static_initializer::SourcePosition {
                x: v[0],
                y: v[1],
                z: v[2],
            };
        }
    }
    fn set_model(&mut self, v: i32) {
        if let Some(entity) = self.entity {
            self.world.get_mut::<Prop>(entity).unwrap().model_id = v;
        } else {
            self.world
                .resource_mut::<SequenceObjects>()
                .ordered_rows_mut()[self.slot]
                .model_id = v;
        }
    }
    fn tick(&self) -> i32 {
        self.world.resource::<StageRun>().ticks.wrapping_add(1) as i32
    }
}
impl core::Audio for Node<'_> {
    fn play(&mut self, s: i32, v: i32, p: i32) -> Result<i32, String> {
        Ok(self.world.resource_mut::<SoundCueQueue>().play(s, v, p))
    }
    fn spatial(&mut self, p: [i32; 3]) -> Result<(i32, i32), String> {
        let pose = self.world.resource::<CameraHeading>().pose();
        let (v, pan) = fighting_force_pc_core::pc_vehicle_audio::spatialize_vehicle_loop(
            self.world
                .resource::<SequenceObjects>()
                .executable_arc()
                .as_ref(),
            ListenerPose {
                x: pose.offset[0],
                z: pose.offset[2],
                heading: pose.yaw as u16,
            },
            p[0],
            p[2],
        )?;
        Ok((v as i32, pan as i32))
    }
    fn volume(&mut self, c: i32, v: i32, p: i32) -> Result<(), String> {
        self.world
            .resource_mut::<SoundCueQueue>()
            .push_vehicle_command(VehicleAudioCommand::UpdateChannel {
                handle: c,
                volume: v as u32,
                pan: p as u32,
            });
        Ok(())
    }
    fn stop(&mut self, c: i32) -> Result<(), String> {
        self.world.resource_mut::<SoundCueQueue>().stop(c);
        Ok(())
    }
}
impl core::SharedAudio for Node<'_> {
    fn channel(&self, k: core::SharedChannel) -> i32 {
        self.world
            .resource::<vulkan_bootstrap::SharedStageAudio>()
            .scene_channel(k)
    }
    fn set_channel(&mut self, k: core::SharedChannel, v: i32) {
        self.world
            .resource_mut::<vulkan_bootstrap::SharedStageAudio>()
            .set_scene_channel(k, v)
    }
}
impl core::Fountain for Node<'_> {
    fn channel_plus_one(&self) -> i16 {
        Node::channel_plus_one(self)
    }
    fn set_channel_plus_one(&mut self, v: i16) {
        Node::set_channel_plus_one(self, v)
    }
    fn random_word(&mut self) -> u32 {
        self.random()
    }
    fn trail(&mut self, p: [i32; 3], d: [i32; 3]) -> Result<(), String> {
        self.world
            .resource_scope(|world, mut combat: Mut<CombatDirector>| {
                world.resource_mut::<WorldEffects>().source_charge_trail(
                    fighting_force_pc_core::pc_charge_trail::Trail {
                        model: 0x36c,
                        position: p,
                        delta: d,
                    },
                    &mut combat,
                )
            })
            .map(|_| ())
    }
    fn mist(&mut self, p: [i32; 3]) -> Result<(), String> {
        Node::mist(self, p)
    }
}
impl core::Pimpcar for Node<'_> {
    fn acceleration_frames(&self) -> i16 {
        self.world
            .get::<Prop>(self.entity.unwrap())
            .unwrap()
            .pimpcar_motion
            .unwrap()
            .acceleration_frames
    }
    fn set_acceleration_frames(&mut self, v: i16) {
        self.world
            .get_mut::<Prop>(self.entity.unwrap())
            .unwrap()
            .pimpcar_motion
            .as_mut()
            .unwrap()
            .acceleration_frames = v;
    }
    fn random_word(&mut self) -> u32 {
        self.random()
    }
    fn mist(&mut self, p: [i32; 3]) -> Result<(), String> {
        Node::mist(self, p)
    }
    fn first_control(&self) -> Result<usize, String> {
        self.control()
    }
    fn vehicle_contact(&mut self, r: usize) -> Result<(), String> {
        self.contact(r)
    }
    fn rebuild_police_car(&mut self, record: usize) -> Result<(), String> {
        let entity = self.entity.unwrap();
        let p = self.world.get::<Prop>(entity).unwrap();
        let position = p.source_position;
        let heading = p.source_heading as u16;
        let origin = p.source_mpd_offset;
        let assets = self
            .world
            .resource::<SequenceObjects>()
            .shared_scene_assets()
            .ok_or("PIMPCAR actual rebuild bundle absent")?;
        let profile = assets.collision_at(0x2ed, origin, position, heading)?;
        let ObjectGeometry::OrientedRectangle {
            half_width_x,
            half_length_z,
            ..
        } = profile.geometry
        else {
            return Err("PIMPCAR actual2ED rebuild isn't source-oriented".into());
        };
        let order = self
            .world
            .resource::<WorldCollision>()
            .object_order_for_record(record)
            .ok_or("PIMPCAR rebuild requires its actual physical record")?;
        self.world
            .resource_mut::<WorldCollision>()
            .update_traffic_record(
                order,
                position,
                heading,
                [half_width_x, half_length_z],
                profile.collision_code,
            )?;
        let attack_shape = crate::object_contact::ContactShape::from_pc(
            profile.geometry,
            heading,
            self.world
                .resource::<SequenceObjects>()
                .executable_arc()
                .as_ref(),
        )?;
        let mut p = self.world.get_mut::<Prop>(entity).unwrap();
        p.health = i32::from(profile.initial_hits);
        p.collision_code = profile.collision_code;
        p.attack_shape = attack_shape;
        Ok(())
    }
}
impl core::DepartingTruck for Node<'_> {
    fn departed(&self) -> bool {
        self.row().initializer.at_1a != 0
    }
    fn set_departed(&mut self) {
        self.world
            .resource_mut::<SequenceObjects>()
            .ordered_rows_mut()[self.slot]
            .initializer
            .at_1a = 1;
    }
    fn speed(&self) -> i16 {
        self.row().initializer.at_18
    }
    fn set_speed(&mut self, v: i16) {
        self.world
            .resource_mut::<SequenceObjects>()
            .ordered_rows_mut()[self.slot]
            .initializer
            .at_18 = v;
    }
    fn gate_blocked(&mut self, z: i32) -> Result<bool, String> {
        Ok(core::gate_blocked_z(&self.players()?, z))
    }
}
impl core::TrainingCar for Node<'_> {
    fn heading(&self) -> u16 {
        self.row().orientation.yaw
    }
    fn base(&self) -> [i16; 2] {
        [self.row().initializer.at_16, self.row().initializer.at_18]
    }
    fn channel_plus_one(&self) -> i16 {
        Node::channel_plus_one(self)
    }
    fn set_channel_plus_one(&mut self, v: i16) {
        Node::set_channel_plus_one(self, v)
    }
    fn enabled(&self) -> bool {
        self.world.resource::<StageRun>().hover_bike_tracking.timer != 0
    }
    fn random_word(&mut self) -> u32 {
        self.random()
    }
    fn grenade(&mut self, p: [i32; 3], heading: i16) -> Result<(), String> {
        self.world
            .resource_scope(|world, mut combat: Mut<CombatDirector>| {
                let mut items = world.resource_mut::<WorldItems>();
                if let Some(slot) =
                    items.spawn_bike_wreck_pickup(0x1f1, p, heading, true, &mut combat)
                {
                    let vertical = items.slots[slot]
                        .source_spawn
                        .as_ref()
                        .and_then(|s| s.field_20)
                        .ok_or("training grenade actual random launch absent")?;
                    items.slots[slot].use_count = 90;
                    items.set_pickup_launch(slot, 190, vertical);
                }
                //As elsewhere, preserve allocator RNG on full pool, omit only the
                //source's unsafe writes to memory preceding item slot0.
                Ok(())
            })
    }
}
pub(crate) fn advance_world_slot(world: &mut World, slot: usize) -> Result<(), String> {
    validate_world_slot(world, slot)?;
    let entity = entity_for(world, slot)?;
    let model = model(world, slot, entity)?;
    let callback = callback_address(model)?.ok_or("street callback disappeared")?;
    let exe = world.resource::<SequenceObjects>().executable_arc();
    let mut node = Node {
        world,
        slot,
        entity,
    };
    match callback {
        0x41d090 => core::fountain(
            &exe,
            core::FountainParameters::from_executable(&exe)?,
            &mut node,
        ),
        0x41dce0 => core::pimpcar(core::CarParameters::from_executable(&exe)?, &mut node),
        0x41e030 => core::police_car(&mut node),
        0x41e1a0 => core::departing_truck(&mut node),
        0x41e280 => core::training_car(&exe, &mut node),
        _ => Err("unjoined street callback".into()),
    }
}

impl core::PoliceCar for Node<'_> {
    fn first_control(&self) -> Result<usize, String> {
        self.control()
    }
    fn vehicle_contact(&mut self, r: usize) -> Result<(), String> {
        self.contact(r)
    }
    fn pitch(&mut self, channel: i32, frequency: i32) -> Result<(), String> {
        self.world
            .resource_mut::<SoundCueQueue>()
            .push_vehicle_command(VehicleAudioCommand::SetChannelFrequency {
                handle: channel,
                frequency: frequency as u32,
            });
        Ok(())
    }
}
