//!One live World bridge for Stage21 source static callbacks. Component/resource
//!borrows end at each named read/write, before an external source service.
use super::*;
use crate::{
    camera_heading::CameraHeading,
    game::{ActorSlot, Prop},
    game_audio::SoundCueQueue,
};
use fighting_force_pc_core::{
    pc_cross_traffic as cross,
    pc_item_update_registry::callback_address,
    pc_stage21_streaming_helicopter as heli, pc_stage21_streaming_traffic as car,
    pc_vehicle_audio::{ListenerPose, VehicleAudioCommand, spatialize_vehicle_loop},
};

struct Node<'a> {
    world: &'a mut World,
    slot: usize,
    prop: Option<Entity>,
    tick: i32,
    player: Option<[i32; 2]>,
    last_distance: i32,
}
impl<'a> Node<'a> {
    fn new(world: &'a mut World, slot: usize) -> Result<Self, String> {
        let host = world
            .get_resource::<Stage21ObjectHost>()
            .ok_or("Stage21 actual owner resource absent")?;
        if slot >= host.initial.len() {
            return Err("Stage21 source slot outside actual pool".into());
        }
        let prop = host.prop_owner(slot);
        let property = prop
            .map(|entity| {
                world
                    .get::<Prop>(entity)
                    .ok_or("Stage21 Prop reference missing")
            })
            .transpose()?;
        host.view(slot, property)?;
        if property.is_some_and(|prop| prop.stage21_motion.is_none()) {
            return Err("Stage21 Prop motion scratch absent".into());
        }
        //Only41D580 captures player0 X/Z. Vehicle callbacks use live gate/contact
        //services and must not acquire an unrelated humanoid owner here.
        let player = if host.helicopter(slot).is_some() {
            let mut query = world.query_filtered::<(&ActorSlot, &Body), With<Player>>();
            let mut players = query.iter(world).filter(|(slot, _)| slot.0 == 0);
            let (_, body) = players.next().ok_or("Stage21 actual player0 absent")?;
            let position = [body.source_position.x, body.source_position.z];
            if players.next().is_some() {
                return Err("Stage21 duplicate player0".into());
            }
            Some(position)
        } else {
            None
        };
        let tick = world.resource::<StageRun>().ticks.wrapping_add(1) as i32;
        Ok(Self {
            world,
            slot,
            prop,
            tick,
            player,
            //Every source distance read is dominated by aim in the same call.
            //Unknown phases never read it;499 query/hit do not write C7504C.
            last_distance: 0,
        })
    }
    fn view(&self) -> StaticObjectView {
        //The entry preflight validates these owners. This callback's source services
        //never despawn a static Prop or remove its motion scratch; retire means model37.
        self.world
            .resource::<Stage21ObjectHost>()
            .view(
                self.slot,
                self.prop.and_then(|entity| self.world.get::<Prop>(entity)),
            )
            .expect("validated Stage21 static owner remains allocated during callback")
    }
    fn motion(&self) -> &crate::game::stage21_vehicle_owner::Stage21VehicleMotion {
        self.world
            .get::<Prop>(
                self.prop
                    .expect("vehicle callback requires its validated Prop"),
            )
            .unwrap()
            .stage21_motion
            .as_ref()
            .unwrap()
    }
    fn motion_mut(&mut self) -> &mut crate::game::stage21_vehicle_owner::Stage21VehicleMotion {
        self.world
            .get_mut::<Prop>(
                self.prop
                    .expect("vehicle callback requires its validated Prop"),
            )
            .unwrap()
            .into_inner()
            .stage21_motion
            .as_mut()
            .unwrap()
    }
    fn set_position(&mut self, position: [i32; 3]) {
        if let Some(entity) = self.prop {
            let mut prop = self.world.get_mut::<Prop>(entity).unwrap();
            prop.source_position = FixedPoint {
                x: position[0],
                z: position[2],
            };
            prop.bounce_y_fixed = position[1];
        } else {
            let mut host = self.world.resource_mut::<Stage21ObjectHost>();
            if let Some(heli) = host.helicopter_mut(self.slot) {
                heli.position = position
            } else {
                host.local_mut(self.slot).unwrap().position = position
            }
        }
    }
    fn set_heading(&mut self, value: i16) {
        if let Some(entity) = self.prop {
            self.world.get_mut::<Prop>(entity).unwrap().source_heading = value;
        } else {
            let mut host = self.world.resource_mut::<Stage21ObjectHost>();
            if let Some(heli) = host.helicopter_mut(self.slot) {
                heli.heading = value
            } else {
                host.local_mut(self.slot).unwrap().heading = value
            }
        }
    }
    fn set_pitch(&mut self, value: i16) {
        if let Some(entity) = self.prop {
            self.world.get_mut::<Prop>(entity).unwrap().tilt_angle = value;
        } else {
            let mut host = self.world.resource_mut::<Stage21ObjectHost>();
            if let Some(heli) = host.helicopter_mut(self.slot) {
                heli.pitch = value
            } else {
                host.local_mut(self.slot).unwrap().pitch = value
            }
        }
    }
    fn set_model(&mut self, value: i32) {
        if let Some(entity) = self.prop {
            self.world.get_mut::<Prop>(entity).unwrap().model_id = value;
        } else {
            let mut host = self.world.resource_mut::<Stage21ObjectHost>();
            if let Some(heli) = host.helicopter_mut(self.slot) {
                heli.model = value
            } else {
                //Only source constantsA3/AE are written to local non-helicopter rows here.
                host.local_mut(self.slot).unwrap().model = i16::try_from(value)
                    .expect("source Stage21 static constant fits original model catalog");
            }
        }
    }
    fn spatial(&mut self) -> Result<(i32, i32), String> {
        let pose = self.world.resource::<CameraHeading>().pose();
        let position = self.view().position;
        let exe = self.world.resource::<WorldCollision>().executable_handle();
        let (volume, pan) = spatialize_vehicle_loop(
            &exe,
            ListenerPose {
                x: pose.offset[0],
                z: pose.offset[2],
                heading: pose.yaw as u16,
            },
            position[0],
            position[2],
        )?;
        Ok((volume as i32, pan as i32))
    }
    fn play(&mut self, id: i32, volume: i32, pitch: i32) -> Result<i32, String> {
        Ok(self
            .world
            .resource_mut::<SoundCueQueue>()
            .play(id, volume, pitch))
    }
    fn stop(&mut self, channel: i32) -> Result<(), String> {
        self.world.resource_mut::<SoundCueQueue>().stop(channel);
        Ok(())
    }
    fn volume(&mut self, channel: i32, value: i32, pan: i32) -> Result<(), String> {
        self.world
            .resource_mut::<SoundCueQueue>()
            .push_vehicle_command(VehicleAudioCommand::UpdateChannel {
                handle: channel,
                volume: value as u32,
                pan: pan as u32,
            });
        Ok(())
    }
    fn rng(&mut self) -> u32 {
        self.world
            .resource_mut::<CombatDirector>()
            .shared_random_word()
    }
    fn unlock(&mut self) -> Result<(), String> {
        let mut host = self.world.resource_mut::<Stage21ObjectHost>();
        host.script_locked = false;
        host.active_car_slot = None;
        host.camera_slot = None;
        Ok(())
    }
    fn dust(&mut self, position: [i32; 3]) {
        self.world
            .resource_scope(|world, mut combat: Mut<CombatDirector>| {
                world
                    .resource_mut::<crate::game::world_effects::WorldEffects>()
                    .vehicle_dust(position, &mut combat);
            });
    }
    fn wheel_dust(&mut self, backward: bool) -> Result<(), String> {
        let exe = self.world.resource::<WorldCollision>().executable_handle();
        let pose = self.view();
        let points = if backward {
            fighting_force_pc_core::pc_vehicle_wheel_dust::points_with_depth(
                &exe,
                pose.position,
                pose.heading,
                -256,
            )?
        } else {
            fighting_force_pc_core::pc_vehicle_wheel_dust::points(
                &exe,
                pose.position,
                pose.heading,
            )?
        };
        for point in points {
            self.dust(point);
        }
        Ok(())
    }
    fn record_links(&self, index: usize) -> bool {
        self.world
            .resource::<WorldCollision>()
            .allocated_scene_slot(index)
            == Some(self.slot)
    }
    fn first_record(&self, oriented_only: bool) -> Result<Option<usize>, String> {
        let collision = self.world.resource::<WorldCollision>();
        let run = self.world.resource::<StageRun>();
        for record in 0..collision.source_collision_count() {
            if self.record_links(record) {
                if !oriented_only
                    || matches!(
                        collision
                            .runtime_record(
                                record,
                                run.exit_barrier_open(),
                                run.section == crate::stage_flow::StageSection::GateOpened,
                                None
                            )?
                            .geometry,
                        fighting_force_pc_core::pc_collision::RuntimeGeometry::OrientedRectangle { .. }
                    )
                {
                    return Ok(Some(record));
                }
            }
        }
        Ok(None)
    }
    fn contact_record(&mut self, record: usize) -> Result<(), String> {
        let collision = self.world.resource::<WorldCollision>();
        let run = self.world.resource::<StageRun>();
        if record >= collision.source_collision_count() {
            return Err(
                "Stage21 source end-record409210 needs an explicit safe compatibility policy"
                    .into(),
            );
        }
        let shape = collision.runtime_record(
            record,
            run.exit_barrier_open(),
            run.section == crate::stage_flow::StageSection::GateOpened,
            None,
        )?;
        let fighting_force_pc_core::pc_collision::RuntimeGeometry::OrientedRectangle {
            half_width_x,
            half_length_z,
            ..
        } = shape.geometry
        else {
            return Err("Stage21 vehicle control is not its source oriented rectangle".into());
        };
        let extent = [half_width_x, half_length_z];
        let pose = self.view();
        if let Some(order) = collision.object_order_for_record(record) {
            let code = self
                .prop
                .and_then(|entity| self.world.get::<Prop>(entity))
                .map_or(shape.collision_gate as i8, |prop| prop.collision_code);
            self.world
                .resource_mut::<WorldCollision>()
                .update_traffic_record(
                    order,
                    FixedPoint {
                        x: pose.position[0],
                        z: pose.position[2],
                    },
                    pose.heading as u16,
                    extent,
                    code,
                )?;
        }
        let footprint = fighting_force_pc_core::pc_vehicle_contact::VehicleFootprint {
            position: [pose.position[0], pose.position[2]],
            heading: pose.heading,
            half_extent: [
                i16::try_from(extent[0]).map_err(|_| "vehicle width outside source short")?,
                i16::try_from(extent[1]).map_err(|_| "vehicle depth outside source short")?,
            ],
        };
        let tick = self.tick as u64;
        self.world
            .resource_scope(|world, mut combat: Mut<CombatDirector>| {
                crate::vehicle_actor_contact::dispatch(world, &mut combat, footprint, 5, tick)
            })
            .map(|_| ())
    }
}
impl car::World for Node<'_> {
    fn position(&self) -> [i32; 3] {
        self.view().position
    }
    fn set_position(&mut self, v: [i32; 3]) {
        Node::set_position(self, v)
    }
    fn heading(&self) -> i16 {
        self.view().heading
    }
    fn set_heading(&mut self, v: i16) {
        Node::set_heading(self, v)
    }
    fn set_pitch(&mut self, v: i16) {
        Node::set_pitch(self, v)
    }
    fn start_tick(&self) -> i16 {
        self.motion().start_tick
    }
    fn set_start_tick(&mut self, v: i16) {
        self.motion_mut().start_tick = v
    }
    fn speed(&self) -> i16 {
        self.motion().speed
    }
    fn set_speed(&mut self, v: i16) {
        self.motion_mut().speed = v
    }
    fn skid_channel(&self) -> i16 {
        self.motion().movement_channel_plus_one
    }
    fn set_skid_channel(&mut self, v: i16) {
        self.motion_mut().movement_channel_plus_one = v
    }
    fn engine_channel(&self) -> i16 {
        self.motion().engine_channel_plus_one
    }
    fn set_engine_channel(&mut self, v: i16) {
        self.motion_mut().engine_channel_plus_one = v
    }
    fn tick(&self) -> i32 {
        self.tick
    }
    fn stage_state(&self) -> i32 {
        self.world.resource::<Stage21ObjectHost>().stage_state
    }
    fn script_locked(&self) -> bool {
        self.world.resource::<Stage21ObjectHost>().script_locked
    }
    fn gate_blocked(&mut self, z: i32) -> Result<bool, String> {
        let mut players = self
            .world
            .iter_entities()
            .filter(|actor| actor.contains::<Player>())
            .map(|actor| {
                let slot = actor
                    .get::<ActorSlot>()
                    .ok_or("Stage21 player slot missing")?
                    .0;
                let body = actor.get::<Body>().ok_or("Stage21 player Body missing")?;
                let fighter = actor
                    .get::<crate::game::Fighter>()
                    .ok_or("Stage21 player vitality missing")?;
                Ok((slot, body.source_position.z, fighter.health))
            })
            .collect::<Result<Vec<_>, &str>>()?;
        players.sort_unstable_by_key(|p| p.0);
        if players.is_empty()
            || players.len() > 2
            || players
                .iter()
                .enumerate()
                .any(|(i, p)| usize::from(p.0) != i)
        {
            return Err("Stage21 PC gate needs actual contiguous player0/1".into());
        }
        Ok(if players.len() == 1 {
            players[0].1 < z
        } else {
            !players.iter().any(|p| p.2 > 0 && z < p.1)
        })
    }
    fn spatial(&mut self) -> Result<(i32, i32), String> {
        Node::spatial(self)
    }
    fn play(&mut self, s: i32, v: i32, p: i32) -> Result<i32, String> {
        Node::play(self, s, v, p)
    }
    fn stop(&mut self, c: i32) -> Result<(), String> {
        Node::stop(self, c)
    }
    fn pitch(&mut self, c: i32, v: i32) -> Result<(), String> {
        self.world
            .resource_mut::<SoundCueQueue>()
            .set_frequency(c, v);
        Ok(())
    }
    fn volume(&mut self, c: i32, v: i32, p: i32) -> Result<(), String> {
        Node::volume(self, c, v, p)
    }
    fn set_stage_state(&mut self, v: i32) -> Result<(), String> {
        self.world.resource_mut::<Stage21ObjectHost>().stage_state = v;
        Ok(())
    }
    fn set_active_car(&mut self) -> Result<(), String> {
        let mut host = self.world.resource_mut::<Stage21ObjectHost>();
        host.active_car_slot = Some(self.slot);
        host.camera_slot = Some(self.slot);
        Ok(())
    }
    fn unlock(&mut self) -> Result<(), String> {
        Node::unlock(self)
    }
    fn first_break_target(&self) -> Result<Option<usize>, String> {
        let host = self.world.resource::<Stage21ObjectHost>();
        for slot in 0..host.initial.len() {
            let view = host.view(
                slot,
                host.prop_owner(slot)
                    .and_then(|entity| self.world.get::<Prop>(entity)),
            )?;
            if view.model == 0xa2 {
                return Ok(Some(slot));
            }
        }
        Ok(None)
    }
    fn break_target(&mut self, index: usize) -> Result<(), String> {
        let point = {
            let host = self.world.resource::<Stage21ObjectHost>();
            host.view(
                index,
                host.prop_owner(index)
                    .and_then(|entity| self.world.get::<Prop>(entity)),
            )?
            .position
        };
        {
            let mut run = self.world.resource_mut::<StageRun>();
            run.prop_effect_frames = 16;
            run.prop_shake = 4;
        }
        for offset in (-64i32..=64).step_by(16) {
            let height = (self.rng() & 0x17f) as i32;
            self.dust([
                point[0].wrapping_add(offset << 16),
                point[1].wrapping_sub(height << 16),
                point[2].wrapping_sub(383 << 16),
            ]);
        }
        self.world
            .resource_mut::<Stage21ObjectHost>()
            .local_mut(index)?
            .model = 0xa3;
        Ok(())
    }
    fn wheel_dust(&mut self) -> Result<(), String> {
        Node::wheel_dust(self, false)
    }
    fn settled_dust(&mut self) -> Result<(), String> {
        for _ in 0..2 {
            let p = self.view().position;
            let z = p[2].wrapping_add(((self.rng() & 31) as i32) << 16);
            let x = p[0].wrapping_add(((self.rng() & 31) as i32) << 16);
            self.dust([x, p[1].wrapping_sub(0x600000), z]);
        }
        Ok(())
    }
    fn crash_models(&mut self) -> Result<(), String> {
        for row in self
            .world
            .resource_mut::<Stage21ObjectHost>()
            .objects
            .iter_mut()
            .flatten()
        {
            if row.model == 0xad {
                row.model = 0xae
            }
        }
        Ok(())
    }
    fn crash_feedback(&mut self) -> Result<(), String> {
        let mut run = self.world.resource_mut::<StageRun>();
        run.prop_effect_frames = 16;
        run.prop_shake = 4;
        Ok(())
    }
    fn taxi_contact(&mut self) -> Result<(), String> {
        let record = self.first_record(true)?.unwrap_or(
            self.world
                .resource::<WorldCollision>()
                .source_collision_count(),
        );
        self.contact_record(record)
    }
    fn daycar_contact(&mut self) -> Result<(), String> {
        if let Some(record) = self.first_record(false)? {
            self.contact_record(record)?;
        }
        Ok(())
    }
}
impl cross::Row for Node<'_> {
    fn x(&self) -> i32 {
        self.view().position[0]
    }
    fn z(&self) -> i32 {
        self.view().position[2]
    }
    fn yaw(&self) -> u16 {
        self.view().heading as u16
    }
    fn set_x(&mut self, v: i32) {
        let mut p = self.view().position;
        p[0] = v;
        self.set_position(p)
    }
    fn set_z(&mut self, v: i32) {
        let mut p = self.view().position;
        p[2] = v;
        self.set_position(p)
    }
    fn set_yaw(&mut self, v: u16) {
        self.set_heading(v as i16)
    }
    fn set_model(&mut self, v: i32) {
        Node::set_model(self, v)
    }
}
impl cross::LiveWorld for Node<'_> {
    fn random_word(&mut self) -> u32 {
        self.rng()
    }
    fn record_count(&self) -> i32 {
        self.world
            .resource::<WorldCollision>()
            .source_collision_count() as i32
    }
    fn record_links_scene(&self, index: usize) -> Result<bool, String> {
        Ok(self.record_links(index))
    }
    fn vehicle_contact(&mut self, index: usize) -> Result<(), String> {
        self.contact_record(index)
    }
}
impl heli::World for Node<'_> {
    fn position(&self) -> [i32; 3] {
        self.view().position
    }
    fn set_position(&mut self, v: [i32; 3]) {
        Node::set_position(self, v)
    }
    fn set_model(&mut self, v: i32) {
        Node::set_model(self, v)
    }
    fn field(&self, field: heli::Field) -> i16 {
        let host = self.world.resource::<Stage21ObjectHost>();
        let h = host
            .helicopter(self.slot)
            .expect("validated helicopter owner");
        match field {
            heli::Field::Heading => h.heading,
            heli::Field::Pitch => h.pitch,
            heli::Field::Bank => h.bank,
            heli::Field::Bob => h.bob_angle,
            heli::Field::Radius => h.attack_radius,
            heli::Field::Phase => h.phase,
            heli::Field::EngineChannel => h.engine_channel,
            heli::Field::AttackChannel => h.attack_channel,
            heli::Field::BaseHeight => h.base_height,
            heli::Field::Passes => h.passes,
        }
    }
    fn set_field(&mut self, field: heli::Field, v: i16) {
        let mut host = self.world.resource_mut::<Stage21ObjectHost>();
        let h = host
            .helicopter_mut(self.slot)
            .expect("validated helicopter owner");
        *match field {
            heli::Field::Heading => &mut h.heading,
            heli::Field::Pitch => &mut h.pitch,
            heli::Field::Bank => &mut h.bank,
            heli::Field::Bob => &mut h.bob_angle,
            heli::Field::Radius => &mut h.attack_radius,
            heli::Field::Phase => &mut h.phase,
            heli::Field::EngineChannel => &mut h.engine_channel,
            heli::Field::AttackChannel => &mut h.attack_channel,
            heli::Field::BaseHeight => &mut h.base_height,
            heli::Field::Passes => &mut h.passes,
        } = v;
    }
    fn stage_state(&self) -> i32 {
        self.world.resource::<Stage21ObjectHost>().stage_state
    }
    fn tick(&self) -> i32 {
        self.tick
    }
    fn player_position(&self) -> [i32; 2] {
        //41D580 captures this once before audio and preserves it through hits.
        self.player
            .expect("helicopter entry captured its actual player0")
    }
    fn aim(&mut self, target: [i32; 2]) -> Result<i16, String> {
        let p = self.view().position;
        let result = fighting_force_pc_core::pc_collision_math::enemy_angle_and_distance(
            self.world.resource::<WorldCollision>().executable(),
            p[0] >> 16,
            p[2] >> 16,
            target[0],
            target[1],
        )?;
        self.last_distance = result.approximate_distance;
        Ok(result.angle_u16 as i16)
    }
    fn distance(&self) -> i32 {
        self.last_distance
    }
    fn random_word(&mut self) -> u32 {
        self.rng()
    }
    fn spatial(&mut self) -> Result<(i32, i32), String> {
        Node::spatial(self)
    }
    fn play(&mut self, s: i32, v: i32, p: i32) -> Result<i32, String> {
        Node::play(self, s, v, p)
    }
    fn volume(&mut self, c: i32, v: i32, p: i32) -> Result<(), String> {
        Node::volume(self, c, v, p)
    }
    fn stop(&mut self, c: i32) -> Result<(), String> {
        Node::stop(self, c)
    }
    fn camera_target(&mut self, active: bool) -> Result<(), String> {
        self.world.resource_mut::<Stage21ObjectHost>().camera_slot = active.then_some(self.slot);
        Ok(())
    }
    fn unlock(&mut self) -> Result<(), String> {
        //41D580 clears only C5B56C here; phase4 clears its camera separately.
        self.world.resource_mut::<Stage21ObjectHost>().script_locked = false;
        Ok(())
    }
    fn projectile_effect(&mut self, x: i32, z: i32) -> Result<(), String> {
        self.world
            .resource_mut::<crate::game::world_effects::WorldEffects>()
            .helicopter_ground_flash([x, z]);
        Ok(())
    }
    fn projectile_query(&mut self, shot: heli::ShotData) -> Result<i32, String> {
        crate::game::helicopter_projectile_world::query(self.world, shot)
    }
    fn projectile_hit(&mut self, shot: heli::ShotData) -> Result<(), String> {
        crate::game::helicopter_projectile_world::hit(self.world, shot)
    }
}
impl fighting_force_pc_core::pc_stage21_streaming_truck::World for Node<'_> {
    fn position(&self) -> [i32; 3] {
        self.view().position
    }
    fn set_position(&mut self, v: [i32; 3]) {
        Node::set_position(self, v)
    }
    fn heading(&self) -> i16 {
        self.view().heading
    }
    fn set_heading(&mut self, v: i16) {
        Node::set_heading(self, v)
    }
    fn start_tick(&self) -> i16 {
        self.motion().start_tick
    }
    fn set_start_tick(&mut self, v: i16) {
        self.motion_mut().start_tick = v
    }
    fn channel_plus_one(&self) -> i16 {
        self.motion().movement_channel_plus_one
    }
    fn tick(&self) -> i32 {
        self.tick
    }
    fn stage_state(&self) -> i32 {
        self.world.resource::<Stage21ObjectHost>().stage_state
    }
    fn select_camera(&mut self) -> Result<(), String> {
        self.world.resource_mut::<Stage21ObjectHost>().camera_slot = Some(self.slot);
        Ok(())
    }
    fn play(&mut self, s: i32, v: i32, p: i32) -> Result<(), String> {
        Node::play(self, s, v, p).map(|_| ())
    }
    fn stop(&mut self, c: i32) -> Result<(), String> {
        Node::stop(self, c)
    }
    fn wheel_dust(&mut self) -> Result<(), String> {
        Node::wheel_dust(self, true)
    }
    fn unlock(&mut self) -> Result<(), String> {
        self.world.resource_mut::<Stage21ObjectHost>().script_locked = false;
        Ok(())
    }
    fn contact_if_linked(&mut self) -> Result<(), String> {
        car::World::daycar_contact(self)
    }
}
pub(super) fn validate_world_slot(world: &World, slot: usize) -> Result<(), String> {
    let host = world
        .get_resource::<Stage21ObjectHost>()
        .ok_or("Stage21 actual owner absent")?;
    let prop = host
        .prop_owner(slot)
        .map(|entity| {
            world
                .get::<Prop>(entity)
                .ok_or("Stage21 Prop reference missing")
        })
        .transpose()?;
    let model = host.view(slot, prop)?.model;
    let callback = callback_address(model)?;
    match callback {
        None | Some(0x44e1b0 | 0x41d350) => Ok(()),
        Some(0x41e770 | 0x41f2e0 | 0x41ef60 | 0x41f240) => {
            if prop.is_none_or(|prop| prop.stage21_motion.is_none()) {
                return Err(
                    "Stage21 vehicle callback lacks its actual Prop and motion scratch".into(),
                );
            }
            Ok(())
        }
        Some(0x41d580) if host.helicopter(slot).is_some() => Ok(()),
        Some(callback) => Err(format!(
            "Stage21 actual owner has unjoined callback {callback:08x}"
        )),
    }
}
pub(super) fn advance_world_slot(world: &mut World, slot: usize) -> Result<(), String> {
    validate_world_slot(world, slot)?;
    let view = {
        let host = world
            .get_resource::<Stage21ObjectHost>()
            .ok_or("Stage21 actual owner absent")?;
        host.view(
            slot,
            host.prop_owner(slot)
                .and_then(|entity| world.get::<Prop>(entity)),
        )?
    };
    let model = view.model;
    if model < 0 {
        return Err("negative static Stage21 model outside source callback table".into());
    }
    let callback = callback_address(model)?;
    if callback == Some(0x41d350) {
        world.resource_scope(|world, mut combat: Mut<CombatDirector>| {
            world.resource_mut::<crate::game::world_effects::WorldEffects>()
                .hydrant_spray(view.position, &mut combat);
        });
        return Ok(());
    }
    if matches!(callback, None | Some(0x44e1b0)) {
        return Ok(());
    }
    {
        let host = world.resource::<Stage21ObjectHost>();
        if matches!(callback, Some(0x41e770 | 0x41f2e0 | 0x41ef60 | 0x41f240))
            && host.prop_owner(slot).is_none()
        {
            return Err(
                "Stage21 vehicle callback has not transferred to its actual Prop owner".into(),
            );
        }
        if callback == Some(0x41d580) && host.helicopter(slot).is_none() {
            return Err("Stage21 helicopter callback lacks its sole canonical state".into());
        }
    }
    let exe = world.resource::<WorldCollision>().executable_handle();
    let mut node = Node::new(world, slot)?;
    match callback {
        None | Some(0x44e1b0) => Ok(()),
        Some(0x41e770) => car::advance_taxi(&exe, &mut node),
        Some(0x41f2e0) => car::advance_daycar(&exe, &mut node),
        Some(0x41ef60) => {
            fighting_force_pc_core::pc_stage21_streaming_truck::advance(&exe, &mut node)
        }
        Some(0x41f240) => cross::advance_live(&exe, &mut node),
        Some(0x41d580) => heli::advance(&exe, &mut node),
        Some(callback) => Err(format!(
            "Stage21 actual owner has unjoined callback{callback:08x}"
        )),
    }
}
pub(super) fn advance(world: &mut World) -> Result<(), String> {
    let tick = world.resource::<StageRun>().ticks.wrapping_add(1) as i32;
    world.resource_mut::<Stage21ObjectHost>().tick = tick;
    let mut slot = 0;
    while slot < world.resource::<Stage21ObjectHost>().initial.len() {
        advance_world_slot(world, slot)?;
        slot += 1;
    }
    Ok(())
}
