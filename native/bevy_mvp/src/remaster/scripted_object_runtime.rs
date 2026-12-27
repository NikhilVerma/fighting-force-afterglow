//! Native services for the shared scripted-object controller. Source identities
//! bind once at load; motion, collision, rendering and snapshots share this owner.
use crate::{
    enemy_combat::CombatDirector,
    game::world_effects::WorldEffects,
    game::Prop,
    game_audio::SoundCueQueue,
    stage_catalog::StageId,
    stage_flow::StageRun,
    world_collision::{FixedPoint, WorldCollision},
};
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_helicopter_flight::ScriptObjectCollision,
    pc_impact_effects::ImpactParticlePool,
    pc_object_collision::ObjectGeometry,
    pc_ordered_stage_map::{GeneratedBy, ObjectOrigin, OrderedMapInit},
    pc_rng_stream::RandomWordSource,
    pc_scene_static_initializer::SourceSceneObject,
    pc_scripted_sequence_host::{ScriptedSequenceHost, SequenceServices},
    pc_vehicle_audio::{ListenerPose, VehicleAudioCommand},
    pc_vehicle_contact::VehicleFootprint,
};

///Source418F00 callback identity, kept at the PC boundary. The renderer
///uses retained scene-slot ownership, including after a model becomes37.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum SharedSceneMotion{MovingHazard,CafeTable,SceneBottle,BackgroundHelicopter,Sway,Fountain,DepartingTruck,TrainingCar}
impl SharedSceneMotion{
    pub(crate) fn for_model(model:i32)->Result<Option<Self>,String>{
        use fighting_force_pc_core::pc_item_update_registry::callback_address;
        Ok(match callback_address(model)?{
            Some(0x0040bd30)=>Some(Self::Sway),
            Some(0x0041d090)=>Some(Self::Fountain),
            Some(0x0041e1a0)=>Some(Self::DepartingTruck),
            Some(0x0041e280)=>Some(Self::TrainingCar),
            Some(0x00407880)=>Some(Self::BackgroundHelicopter),
            Some(0x00420d90)=>Some(Self::MovingHazard),
            Some(0x00421030)=>Some(Self::CafeTable),
            Some(0x00420ef0)=>Some(Self::SceneBottle),
            _=>None,
        })
    }
}

#[derive(Clone)]
struct ColliderBinding {
    object: usize,
    order: usize,
    half_extent: [i16; 2],
}
#[derive(Resource, Clone)]
pub struct SequenceObjects {
    pub tick: u64,
    stage_identity:StageId,
    executable: std::sync::Arc<[u8]>,
    objects: Vec<SourceSceneObject>,
    origins: Vec<ObjectOrigin>,
    collisions: Vec<ScriptObjectCollision>,
    initial_collisions: Vec<ScriptObjectCollision>,
    bindings: Vec<ColliderBinding>,
    initial: OrderedMapInit,
    owned_slots: Vec<usize>,
    shared_motion_slots:Vec<usize>,
    shared_motion_assets:Option<crate::game::scene_hazard_motion::SceneHazardAssets>,
    bus: Option<fighting_force_pc_core::pc_bus_breakup::BusBinding>,
}
impl SequenceObjects {
    ///Canonical source identities retained from the actual ordered initializer.
    pub(crate) fn initial(&self)->&OrderedMapInit{&self.initial}
    pub(crate) fn source_scene_origin(&self,slot:usize)->Option<ObjectOrigin>{self.origins.get(slot).copied()}
    ///Order metadata only. Known canonical update owners bind by exact source
    ///slot; Prop/stage-host owners remain explicitly unclaimed for their factory.
    pub(crate) fn scene_order_foundation(&self)->Result<crate::game::scene_update_order::SceneUpdateOrder,String>{
        let mut order=crate::game::scene_update_order::SceneUpdateOrder::from_initialized(&self.stage_identity,&self.initial)?;
        self.bind_scene_update_owners(&mut order)?;Ok(order)
    }
    pub(crate) fn bind_remaining_scene_owners(&self,order:&mut crate::game::scene_update_order::SceneUpdateOrder)->Result<(),String>{
        use crate::game::scene_update_order::SceneOwner;
        if order.stage()!=&self.stage_identity{return Err("remaining sequence owner stage mismatch".into())}
        let mut bindings=Vec::new();
        for (slot,origin) in self.origins.iter().enumerate(){let id=order.slot(slot)?;
            if order.initialized_origin(id)?!=*origin{return Err("remaining sequence row identity differs".into())}
            if order.binding(slot)?.owner.is_none(){bindings.push((id,SceneOwner::CanonicalRow{row:id}));}
        }order.bind_batch(bindings)
    }
    pub(crate) fn bind_scene_update_owners(&self,order:&mut crate::game::scene_update_order::SceneUpdateOrder)->Result<(),String>{
        use crate::game::scene_update_order::SceneOwner;
        if order.stage()!=&self.stage_identity{return Err("scene update order belongs to a different stage".into())}
        for (slot,origin) in self.initial.origins.iter().enumerate(){
            if order.initialized_origin(order.slot(slot)?)?!=*origin{return Err("scene update order has different expanded source identities".into())}
        }
        let mut slots=self.owned_slots.iter().chain(&self.shared_motion_slots).copied().collect::<Vec<_>>();slots.sort_unstable();slots.dedup();
        let bindings=slots.into_iter().map(|slot|order.slot(slot).map(|slot|(slot,SceneOwner::CanonicalRow{row:slot}))).collect::<Result<Vec<_>,_>>()?;
        order.bind_batch(bindings)
    }
    ///Resolve an actual source placement identity, shared by projectile/map owners.
    pub(crate) fn model310_following_placement(&mut self,offset:usize)->Result<&mut i32,String>{
        let slot=self.initial.origins.iter().enumerate().find_map(|(slot,origin)|
            (origin.mpd_offset==offset&&origin.generated_by==fighting_force_pc_core::pc_ordered_stage_map::GeneratedBy::Placement
                &&self.initial.objects[slot].model_id==0x310).then_some(slot))
            .ok_or("model310 actual initialized placement identity absent")?;
        self.model310_following_model(slot,offset)
    }
    ///411DC0 created the immediate30F child of this actual310 placement.
    ///Validate immutable provenance before exposing the one source model word.
    pub(crate) fn model310_following_model(&mut self,slot:usize,offset:usize)->Result<&mut i32,String>{
        use fighting_force_pc_core::pc_ordered_stage_map::GeneratedBy;
        let origin=self.initial.origins.get(slot).ok_or("model310 parent origin absent")?;
        if self.initial.objects.get(slot).map(|r|r.model_id)!=Some(0x310)
            ||origin.mpd_offset!=offset||origin.generated_by!=GeneratedBy::Placement{
            return Err("model310 parent does not match actual initialized placement".into())
        }
        let next=slot.checked_add(1).ok_or("model310 following slot overflow")?;
        let child=self.initial.origins.get(next).ok_or("model310 following origin absent")?;
        if child.parent_slot!=Some(slot)||child.mpd_offset!=offset
            ||child.generated_by!=GeneratedBy::SimpleChild00411dc0
            ||self.initial.objects.get(next).map(|r|r.model_id)!=Some(0x30f){
            return Err("model310 actual following30F child identity differs".into())
        }
        Ok(&mut self.objects.get_mut(next).ok_or("model310 following live row absent")?.model_id)
    }
    pub(crate) fn ordered_rows_mut(&mut self)->&mut[SourceSceneObject]{&mut self.objects}
    pub(crate) fn ordered_row(&self,slot:usize)->Option<&SourceSceneObject>{self.objects.get(slot)}
    pub(crate) fn shared_motion_slots(&self)->&[usize]{&self.shared_motion_slots}
    pub(crate) fn shared_scene_assets(&self)->Option<crate::game::scene_hazard_motion::SceneHazardAssets>{self.shared_motion_assets.clone()}
    pub(crate) fn shared_motion_row(&self,slot:usize)->Option<&SourceSceneObject>{
        self.shared_motion_slots.binary_search(&slot).ok()?;
        self.objects.get(slot)
    }

    pub(crate) fn executable_arc(&self)->std::sync::Arc<[u8]>{self.executable.clone()}
    pub fn from_initialized(
        repository: &AssetRepository,
        exe: &[u8],
        stage: &StageId,
        initial: &OrderedMapInit,
    ) -> Result<Self, String> {
        //Validate source-generated child relations once before any borrowed
        //canonical-pool view is handed to nested contact services.
        for(slot,_row)in initial.objects.iter().enumerate().filter(|(_,r)|r.model_id==0x310){
            let parent=initial.origins.get(slot).ok_or("310 initial parent origin absent")?;
            let next=slot.checked_add(1).ok_or("310 initial following slot overflow")?;
            let child=initial.origins.get(next).ok_or("310 initial following origin absent")?;
            if parent.generated_by!=GeneratedBy::Placement||child.parent_slot!=Some(slot)
                ||child.generated_by!=GeneratedBy::SimpleChild00411dc0||child.mpd_offset!=parent.mpd_offset
                ||initial.objects.get(next).map(|r|r.model_id)!=Some(0x30f){
                return Err("310 initial following30F provenance differs".into())
            }
        }
        let registry =
            fighting_force_pc_core::pc_registered_model_lookup::RegisteredModels::from_stage(
                stage.as_str(),
            )?;
        let (models, _) = repository.read_wad(&stage.models_wad())?;
        let rows = fighting_force_pc_core::pc_ordered_object_collision::ordered_object_collisions(
            exe,
            &models,
            initial,
            |id| registry.record(id),
        )?;
        let bus = if stage.as_str()=="33" {
            let record=repository.read_record(&stage.stage_wad(),&stage.terrain_record("MPD"))?;
            let map=fighting_force_pc_core::pc_level_data::stage_map_with_model_table(
                exe,&record.region[..record.declared_len],stage.model_table_va().ok_or("bus model table missing")?)?;
            Some(fighting_force_pc_core::pc_bus_breakup::BusBinding::from_map(&map,&initial.objects)?)
        } else {None};
        let mut shared_motion_slots=Vec::new();
        for(slot,row)in initial.objects.iter().enumerate(){
            let kind=SharedSceneMotion::for_model(row.model_id)?;
            //A registered physical object stays on its existing Prop owner.
            //Only source rows with NO object-collision definition need the
            //canonical sway owner; do not fabricate a damageable Prop.
            let registered_object=rows.iter().any(|physical|physical.source_mpd_offset==initial.origins[slot].mpd_offset&&i32::from(physical.model_id)==row.model_id);
            if kind.is_some()&&!(kind==Some(SharedSceneMotion::Sway)&&registered_object){shared_motion_slots.push(slot);}
        }
        let mut owned_slots = initial
            .objects
            .iter()
            .enumerate()
            .filter_map(|(i, o)| matches!(o.model_id, 0x155 | 0x30d | 0x30e).then_some(i))
            .collect::<Vec<_>>();
        if let Some(bus)=bus {owned_slots.push(bus.object_slot);owned_slots.sort_unstable();}
        let mut bindings = Vec::new();
        let mut collisions = Vec::new();
        for (order, row) in rows.iter().enumerate() {
            let slot = initial
                .objects
                .iter()
                .zip(&initial.origins)
                .position(|(o, origin)| {
                    origin.mpd_offset == row.source_mpd_offset
                        && o.model_id == i32::from(row.model_id)
                })
                .ok_or("scripted collision has no source object identity")?;
            collisions.push(ScriptObjectCollision {
                object_index: slot,
                collision_gate: i16::from(row.collision_code),
            });
            if owned_slots.contains(&slot) && !bus.is_some_and(|b|b.object_slot==slot) {
                let ObjectGeometry::OrientedRectangle {
                    half_width_x,
                    half_length_z,
                    ..
                } = row.geometry
                else {
                    return Err("sequence object requires original oriented collider".into());
                };
                bindings.push(ColliderBinding {
                    object: slot,
                    order,
                    half_extent: [
                        i16::try_from(half_width_x).map_err(|_| "sequence extent exceeds short")?,
                        i16::try_from(half_length_z)
                            .map_err(|_| "sequence extent exceeds short")?,
                    ],
                });
            }
        }
        for slot in &owned_slots {
            if !bindings.iter().any(|b| b.object == *slot) && !bus.is_some_and(|b|b.object_slot==*slot) {
                return Err(format!("sequence object {slot} lacks registered collider"));
            }
        }
        let executable:std::sync::Arc<[u8]>=std::sync::Arc::from(exe);
        let mut has_pimpcar=false;
        for row in &initial.objects{has_pimpcar|=fighting_force_pc_core::pc_item_update_registry::callback_address(row.model_id)?==Some(0x41dce0);}
        let shared_motion_assets=if shared_motion_slots.is_empty()&&!has_pimpcar{None}else{
            Some(crate::game::scene_hazard_motion::SceneHazardAssets::from_loaded(executable.clone(),
                std::sync::Arc::from(models),std::sync::Arc::new(registry)))
        };
        Ok(Self {
            tick: 0,
            stage_identity:stage.clone(),
            executable,
            objects: initial.objects.clone(),
            origins: initial.origins.clone(),
            initial_collisions: collisions.clone(),
            collisions,
            bindings,
            initial: initial.clone(),
            owned_slots,shared_motion_slots,shared_motion_assets,
            bus,
        })
    }
    pub fn placement(&self, offset: usize) -> Option<&SourceSceneObject> {
        self.owned_slots
            .iter()
            .copied()
            .find(|&slot| {
                self.origins[slot].mpd_offset == offset
                    && self.origins[slot].generated_by == GeneratedBy::Placement
            })
            .map(|slot| &self.objects[slot])
    }
    pub fn is_retained_truck(&self, offset: usize) -> bool {
        self.initial
            .army_truck_slot
            .is_some_and(|slot| self.origins[slot].mpd_offset == offset)
    }
    pub fn retained_truck_model(&self) -> Option<i32> {
        self.initial
            .army_truck_slot
            .map(|slot| self.objects[slot].model_id)
    }
}

pub fn reset(objects: Option<ResMut<SequenceObjects>>, mut run: ResMut<StageRun>) {
    // begin_stage sets the clock to zero for a new run. Loading an existing
    //snapshot also re-enters Playing, but must preserve its restored objects.
    if run.ticks!=0 {return;}
    if let Some(mut objects) = objects {
        objects.objects = objects.initial.objects.clone();
        objects.tick = 0;
        let retained_scene_clock=run.scripted_sequence.state.timer;
        run.scripted_sequence = ScriptedSequenceHost::from_initialized(&objects.initial)
            .expect("verified sequence identities");
        run.scripted_sequence.state.timer=retained_scene_clock;
        objects.collisions = objects.initial_collisions.clone();
        run.sequence_truck_model = objects.retained_truck_model();
    }
}

#[derive(Default)]
struct QueuedServices(Vec<Service>);
enum Service {
    Retired{slot:usize,collision:usize},
    Audio(VehicleAudioCommand),
    Contact {
        slot: usize,
        pose: SourceSceneObject,
    },
}
impl SequenceServices for QueuedServices {
    fn retired_object(&mut self,slot:usize,collision:usize)->Result<(),String>{self.0.push(Service::Retired{slot,collision});Ok(())}
    fn audio(&mut self, c: VehicleAudioCommand) -> Result<(), String> {
        self.0.push(Service::Audio(c));
        Ok(())
    }
    fn contact(
        &mut self,
        slot: usize,
        pose: SourceSceneObject,
        _: &mut ImpactParticlePool,
        _: &mut dyn RandomWordSource,
    ) -> Result<(), String> {
        self.0.push(Service::Contact { slot, pose });
        Ok(())
    }
}

pub fn advance(world: &mut World) {
    if !world.contains_resource::<SequenceObjects>() {
        return;
    }
    //Factory capability, not stage identity: preserve source slot order when
    //this canonical pool owns shared motion callbacks.
    if !world.resource::<SequenceObjects>().shared_motion_slots().is_empty(){
        if let Err(error)=crate::game::shared_scene_driver::advance(world){error!("PC ordered static scene update: {error}");}
        return;
    }
    if world.contains_resource::<crate::cryo_chamber_host::CryoChamberRuntime>() {
        if let Err(error)=crate::cryo_chamber_host::advance_world(world){error!("PC cryo static update: {error}");}
        return;
    }
    let tick = world.resource::<StageRun>().ticks + 1;
    let camera = world
        .resource::<crate::camera_heading::CameraHeading>()
        .pose();
    let player = world
        .iter_entities()
        .find(|e| e.contains::<crate::game::Player>())
        .and_then(|e| e.get::<crate::game::Body>())
        .expect("sequence player")
        .source_position;
    let listener = ListenerPose {
        x: player.x,
        z: player.z,
        heading: camera.yaw as u16,
    };
    let stage = world
        .resource::<crate::content::StageBlueprint>()
        .stage_id
        .campaign_index()
        .expect("source campaign index") as i32;
    let exe = world.resource::<SequenceObjects>().executable.clone();
    let mut controller = world.resource::<StageRun>().scripted_sequence.clone();
    world.resource_scope(|world, mut objects: Mut<SequenceObjects>| {
        // Prop owns damage responses; the sequence owns ordered motion. Import
        //those writes before this callback, then publish the resulting pose.
        for entity in world.iter_entities() {
            let Some(prop) = entity.get::<Prop>() else {
                continue;
            };
            if let Some(slot) = objects
                .owned_slots
                .iter()
                .copied()
                .find(|&i| objects.origins[i].mpd_offset == prop.source_mpd_offset)
            {
                let o = &mut objects.objects[slot];
                o.model_id = prop.model_id;
                o.initializer.at_16 = prop.impact_ticks;
                o.initializer.at_1a = prop.smoke_ticks;
                if let Some(order) = objects
                    .bindings
                    .iter()
                    .find(|b| b.object == slot)
                    .map(|b| b.order)
                {
                    objects.collisions[order].collision_gate = i16::from(prop.collision_code);
                }
            }
        }
        if std::mem::take(&mut world.resource_mut::<StageRun>().bus_breakup_requested) {
            let binding=objects.bus.expect("bus sequence binding loaded before command9");
            let control=binding.install(&mut objects.objects,&mut controller.state.script_locked)
                .expect("source bus activation");
            world.resource_mut::<WorldCollision>().set_map_control(binding.control_record,control)
                .expect("source bus collision control");
            if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>() {
                telemetry.record_event(tick,"bus_sequence_armed",&format!("control={} object={} collision={} phase=1",
                    binding.control_record,binding.object_slot,control));
            }
        }
        let pending = std::mem::take(&mut world.resource_mut::<StageRun>().sequence_commands);
        for command in pending {
            for sound in controller
                .command(command, &mut objects.objects)
                .expect("source sequence command")
            {
                world
                    .resource_mut::<SoundCueQueue>()
                    .push(sound.id, sound.volume, sound.pitch);
            }
        }
        controller.begin_frame();
        objects.tick = tick;
        world.resource_scope(|world, mut combat: Mut<CombatDirector>| {
            for slot in objects.owned_slots.clone() {
                if objects.bus.is_some_and(|binding|binding.object_slot==slot) {
                    advance_bus(world,&exe,&mut objects.objects[slot],&mut controller.state.script_locked,player,&mut combat);
                    continue;
                }
                let mut services = QueuedServices::default();
                world.resource_scope(|_, mut effects: Mut<WorldEffects>| {
                    let SequenceObjects {
                        objects: pool,
                        collisions,
                        ..
                    } = &mut *objects;
                    effects
                        .sequence_object(
                            &exe,
                            &mut controller,
                            pool,
                            collisions,
                            slot,
                            stage,
                            listener,
                            &mut combat,
                            &mut services,
                        )
                        .expect("source sequence object callback");
                });
                // A callback has no RNG after its contact request. Drain before
                //the next object so actor reactions consume the same stream.
                publish_objects(world, &objects);
                for service in services.0 {
                    match service {
                        Service::Retired{slot,collision}=>publish_retirement(world,&objects,slot,collision).expect("source retired object publication"),
                        Service::Audio(command) => world
                            .resource_mut::<SoundCueQueue>()
                            .push_vehicle_command(command),
                        Service::Contact { slot, pose } => {
                            publish_collision(world, &objects, slot, pose);
                            let binding = objects
                                .bindings
                                .iter()
                                .find(|b| b.object == slot)
                                .expect("sequence contact binding");
                            let result = crate::vehicle_actor_contact::dispatch(
                                world,
                                &mut combat,
                                VehicleFootprint {
                                    position: [pose.position.x, pose.position.z],
                                    heading: pose.orientation.yaw as i16,
                                    half_extent: binding.half_extent,
                                },
                                stage,
                                tick,
                            )
                            .expect("sequence actor contact");
                            if let crate::vehicle_actor_contact::ContactDispatch::Deferred {
                                slot,
                                reason,
                            } = result
                            {
                                world
                                    .resource_mut::<crate::telemetry::Telemetry>()
                                    .record_event(
                                        tick,
                                        "sequence_contact_pending",
                                        &format!("actor={slot} {reason}"),
                                    );
                            }
                        }
                    }
                }
            }
        });
        publish_objects(world, &objects);
    });
    let truck_model = world.resource::<SequenceObjects>().retained_truck_model();
    if tick <= 5 || tick % 30 == 0 {
        let state = &controller.state;
        let objects = world.resource::<SequenceObjects>();
        let detail=format!("phase={} active={} locked={} timer={} target={:?} camera={:?} pitch={} response={:?} objects={:?}",state.stage_phase,state.active,state.script_locked,state.timer,state.flight_target,state.camera_point,state.pitch_override,controller.flight_response,objects.owned_slots.iter().map(|&slot|(slot,objects.objects[slot])).collect::<Vec<_>>());
        world
            .resource_mut::<crate::telemetry::Telemetry>()
            .record_event(tick, "sequence_state", &detail);
    }
    let mut run = world.resource_mut::<StageRun>();
    run.scripted_sequence = controller;
    run.sequence_truck_model = truck_model;
}
fn publish_collision(
    world: &mut World,
    objects: &SequenceObjects,
    slot: usize,
    pose: SourceSceneObject,
) {
    let binding = objects
        .bindings
        .iter()
        .find(|b| b.object == slot)
        .expect("sequence collision binding");
    let code = objects.collisions[binding.order].collision_gate as i8;
    world
        .resource_mut::<WorldCollision>()
        .update_traffic_record(
            binding.order,
            FixedPoint {
                x: pose.position.x,
                z: pose.position.z,
            },
            pose.orientation.yaw,
            [
                i32::from(binding.half_extent[0]),
                i32::from(binding.half_extent[1]),
            ],
            code,
        )
        .expect("sequence live collider");
}

fn publish_objects(world: &mut World, objects: &SequenceObjects) {
    for &slot in &objects.owned_slots {
        if objects.bindings.iter().any(|binding|binding.object==slot) {
            publish_collision(world, objects, slot, objects.objects[slot]);
        }
    }
    let mut query = world.query::<&mut Prop>();
    for mut prop in query.iter_mut(world) {
        if let Some(o) = objects.placement(prop.source_mpd_offset) {
            prop.model_id = o.model_id;
            prop.source_position = FixedPoint {
                x: o.position.x,
                z: o.position.z,
            };
            prop.source_heading = o.orientation.yaw as i16;
            prop.bounce_y_fixed = o.position.y;
            prop.tilt_angle = o.orientation.pitch as i16;
            prop.roll_angle = o.orientation.roll as i16;
            prop.impact_ticks = o.initializer.at_16;
            prop.smoke_ticks = o.initializer.at_1a;
            prop.traffic_speed = Some(o.initializer.at_18);
            if let crate::object_contact::ContactShape::OrientedRectangle {
                center,
                sine,
                cosine,
                ..
            } = &mut prop.attack_shape
            {
                *center = [o.position.x >> 16, o.position.z >> 16];
                let index = (o.orientation.yaw >> 5) as usize;
                *sine = fighting_force_pc_core::pc_collision_math::sin(&objects.executable, index)
                    .expect("sequence sine");
                *cosine =
                    fighting_force_pc_core::pc_collision_math::cos(&objects.executable, index)
                        .expect("sequence cosine");
            }
            if let Some(binding) = objects
                .bindings
                .iter()
                .find(|b| objects.origins[b.object].mpd_offset == prop.source_mpd_offset)
            {
                prop.collision_code = objects.collisions[binding.order].collision_gate as i8;
            }
        }
    }
}

struct BusWords<'a>(&'a mut CombatDirector);
impl RandomWordSource for BusWords<'_> {
    fn draw(&mut self,_source:fighting_force_pc_core::pc_rng_stream::DrawSource)->Result<u32,String> {
        Ok(self.0.shared_random_word())
    }
}
fn advance_bus(world:&mut World,exe:&[u8],object:&mut SourceSceneObject,locked:&mut bool,
    player:FixedPoint,combat:&mut CombatDirector) {
    use fighting_force_pc_core::{pc_bus_breakup::{self,BusEffect},pc_stage_control::PlayerGate};
    let old_phase=object.initializer.at_1a;
    let old_model=object.model_id;
    let rng_before=combat.rng_state();
    let effects=pc_bus_breakup::advance(object,locked,&PlayerGate {
        player_count:1,positions:[(player.x,player.z),(0,0)],health:[1,0],
    });
    let requests=effects.len();
    let mut tire_slots=Vec::new();
    for effect in effects {
        match effect {
            BusEffect::Sound {volume}=>world.resource_mut::<SoundCueQueue>().push(0x13,volume,0x1800),
            BusEffect::Shake {strength,duration}=>{
                let mut run=world.resource_mut::<StageRun>();run.prop_effect_frames=strength;run.prop_shake=duration;
            },
            BusEffect::Tire {position,heading}=>{
                tire_slots.push(world.resource_mut::<crate::game::world_items::WorldItems>()
                    .spawn_scripted_tire(position,heading,&mut BusWords(combat)).expect("source bus tire allocation"));
            },
            other=>{assert!(world.resource_mut::<WorldEffects>().bus_pool_effect(exe,&other,combat)
                .expect("source bus pool effect"));},
        }
    }
    if requests>0 || (old_phase==1 && object.initializer.at_1a==2) {
        let tick=world.resource::<StageRun>().ticks+1;
        if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>() {
            telemetry.record_event(tick,"bus_breakup",&format!(
                "phase={old_phase}->{} model={old_model}->{} locked={} requests={requests} tires={tire_slots:?} rng={rng_before:#010x}->{:#010x}",
                object.initializer.at_1a,object.model_id,*locked,combat.rng_state()));
        }
    }
}



/// Prepare the existing sequence owner once for the common static-pool walk.
/// The real StageRun controller stays in its resource, never clone/writeback.
pub(crate) fn publish_pending_commands(world:&mut World)->Result<(),String>{
    let tick=world.resource::<StageRun>().ticks+1;
    world.resource_scope(|world,mut objects:Mut<SequenceObjects>|{
        objects.tick=tick;
        if std::mem::take(&mut world.resource_mut::<StageRun>().bus_breakup_requested){
            let binding=objects.bus.ok_or("ordered bus command has no actual source binding")?;
            let control={let mut run=world.resource_mut::<StageRun>();binding.install(&mut objects.objects,&mut run.scripted_sequence.state.script_locked)?};
            world.resource_mut::<WorldCollision>().set_map_control(binding.control_record,control)?;
        }
        let pending=std::mem::take(&mut world.resource_mut::<StageRun>().sequence_commands);
        for command in pending{
            let audio={let mut run=world.resource_mut::<StageRun>();run.scripted_sequence.command(command,&mut objects.objects)?};
            for sound in audio{world.resource_mut::<SoundCueQueue>().push(sound.id,sound.volume,sound.pitch);}
        }
            Ok(())
    })
}
///Legacy scoped entry. Canonical publication and43B770 clock are separate.
pub(crate) fn begin_ordered_frame(world:&mut World)->Result<(),String>{
    publish_pending_commands(world)?;
    world.resource_mut::<StageRun>().scripted_sequence.begin_frame();Ok(())
}
pub(crate) fn legacy_motion_slot(world:&World,slot:usize)->bool{
    world.resource::<SequenceObjects>().owned_slots.contains(&slot)
}
/// Actual existing callback, isolated to one source slot so a different owned
/// callback can run between it and the next legacy object. No controller copy.
pub(crate) fn advance_legacy_slot(world:&mut World,slot:usize)->Result<(),String>{
    let tick=world.resource::<StageRun>().ticks+1;
    let camera=world.resource::<crate::camera_heading::CameraHeading>().pose();
    let mut players=fighting_force_pc_core::pc_stage_control::PlayerGate{player_count:1,positions:[(0,0);2],health:[0;2]};
    let mut primary=false;
    for entity in world.iter_entities().filter(|e|e.contains::<crate::game::Player>()){
        let slot=usize::from(entity.get::<crate::game::ActorSlot>().ok_or("ordered sequence player slot absent")?.0);
        if slot>=2{return Err("ordered sequence player outside source0/1".into())}
        let body=entity.get::<crate::game::Body>().ok_or("ordered sequence player position absent")?;
        let health=entity.get::<crate::game::Fighter>().ok_or("ordered sequence player health absent")?.health;
        players.positions[slot]=(body.source_position.x,body.source_position.z);
        players.health[slot]=i16::try_from(health).map_err(|_|"ordered sequence health exceeds source short")?;
        if slot==0{primary=true;}else{players.player_count=2;}
    }
    if !primary{return Err("ordered sequence player0 absent".into())}
    let player=FixedPoint{x:players.positions[0].0,z:players.positions[0].1};
    let listener=ListenerPose{x:player.x,z:player.z,heading:camera.yaw as u16};
    let stage=world.resource::<crate::content::StageBlueprint>().stage_id.campaign_index().ok_or("ordered sequence stage index absent")?as i32;
    world.resource_scope(|world,mut objects:Mut<SequenceObjects>|{
        if !objects.owned_slots.contains(&slot){return Err("legacy callback does not own selected scene slot".into())}
        // Import only this callback's existing Prop damage owner immediately
        // before its turn. Never overwrite damage to a later slot by publishing
        // an untouched copy of the entire legacy pool.
        if let Some(prop)=world.iter_entities().find_map(|e|e.get::<Prop>().filter(|p|p.source_mpd_offset==objects.origins[slot].mpd_offset)){
            let model=prop.model_id;let impact=prop.impact_ticks;let smoke=prop.smoke_ticks;let gate=prop.collision_code;
            let row=&mut objects.objects[slot];row.model_id=model;row.initializer.at_16=impact;row.initializer.at_1a=smoke;
            if let Some(order)=objects.bindings.iter().find(|b|b.object==slot).map(|b|b.order){objects.collisions[order].collision_gate=i16::from(gate);}
        }
        let exe=objects.executable.clone();
        if objects.bus.is_some_and(|b|b.object_slot==slot){
            let old_phase=objects.objects[slot].initializer.at_1a;let old_model=objects.objects[slot].model_id;
            let rng_before=world.resource::<CombatDirector>().rng_state();
            let effects={let mut run=world.resource_mut::<StageRun>();
                fighting_force_pc_core::pc_bus_breakup::advance(&mut objects.objects[slot],&mut run.scripted_sequence.state.script_locked,
                    &players)};
            let requests=effects.len();let mut tire_slots=Vec::new();
            world.resource_scope(|world,mut combat:Mut<CombatDirector>|{
                for effect in effects{use fighting_force_pc_core::pc_bus_breakup::BusEffect;
                    match effect{
                        BusEffect::Sound{volume}=>world.resource_mut::<SoundCueQueue>().push(0x13,volume,0x1800),
                        BusEffect::Shake{strength,duration}=>{let mut run=world.resource_mut::<StageRun>();run.prop_effect_frames=strength;run.prop_shake=duration;},
                        BusEffect::Tire{position,heading}=>{tire_slots.push(world.resource_mut::<crate::game::world_items::WorldItems>().spawn_scripted_tire(position,heading,&mut BusWords(&mut combat))?);},
                        other=>{if !world.resource_mut::<WorldEffects>().bus_pool_effect(&exe,&other,&mut combat)?{return Err("ordered bus pool effect was not handled".to_string())}},
                    }
                }Ok(())
            })?;
            if requests>0||(old_phase==1&&objects.objects[slot].initializer.at_1a==2){
                let locked=world.resource::<StageRun>().scripted_sequence.state.script_locked;
                let rng_after=world.resource::<CombatDirector>().rng_state();
                if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>(){
                    telemetry.record_event(tick,"bus_breakup",&format!(
                        "phase={old_phase}->{} model={old_model}->{} locked={locked} requests={requests} tires={tire_slots:?} rng={rng_before:#010x}->{rng_after:#010x}",
                        objects.objects[slot].initializer.at_1a,objects.objects[slot].model_id));
                }
            }
        }else{
            let mut services=QueuedServices::default();
            let callback_result=world.resource_scope(|world,mut combat:Mut<CombatDirector>|world.resource_scope(|world,mut effects:Mut<WorldEffects>|{
                let mut run=world.resource_mut::<StageRun>();
                let SequenceObjects{objects:pool,collisions,..}=&mut *objects;
                effects.sequence_object(&exe,&mut run.scripted_sequence,pool,collisions,slot,stage,listener,&mut combat,&mut services)
            }));
            publish_legacy_slot(world,&objects,slot)?;
            // Existing source-backed callback has no RNG after requesting
            // contact. Drain now, before any other scene slot can consume RNG.
            for service in services.0{match service{
                Service::Retired{slot,collision}=>publish_retirement(world,&objects,slot,collision)?,
                Service::Audio(command)=>world.resource_mut::<SoundCueQueue>().push_vehicle_command(command),
                Service::Contact{slot,pose}=>{
                    publish_collision(world,&objects,slot,pose);
                    let binding=objects.bindings.iter().find(|b|b.object==slot).ok_or("ordered legacy contact binding absent")?;
                    let result=world.resource_scope(|world,mut combat:Mut<CombatDirector>|crate::vehicle_actor_contact::dispatch(world,&mut combat,
                        VehicleFootprint{position:[pose.position.x,pose.position.z],heading:pose.orientation.yaw as i16,half_extent:binding.half_extent},stage,tick))?;
                    if let crate::vehicle_actor_contact::ContactDispatch::Deferred{slot,reason}=result{
                        if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>(){telemetry.record_event(tick,"sequence_contact_pending",&format!("actor={slot} {reason}"));}
                    }
                }
            }}
            if !callback_result?{return Err("ordered legacy model has no joined callback service".into())}
        }
        publish_legacy_slot(world,&objects,slot)
    })
}
///Only the two source409750 retirement writes. Preserve targetHP/timers/pose;
///the source does not copy or re-run the later object's other fields.
fn publish_retirement(world:&mut World,objects:&SequenceObjects,slot:usize,collision:usize)->Result<(),String>{
    let row=objects.objects.get(slot).ok_or("retired scene row absent")?;
    let logical=objects.collisions.get(collision).ok_or("retired collision identity absent")?;
    if row.model_id!=0x37||logical.object_index!=slot||logical.collision_gate!=0{return Err("retired source object/collision writes differ".into())}
    let record={let live=world.resource::<WorldCollision>();
        (0..live.source_collision_count()).find(|&record|live.object_order_for_record(record)==Some(collision)&&live.linked_scene_slot(record)==Some(slot)).ok_or("retired first live linked collision absent")?};
    world.resource_mut::<WorldCollision>().with_record_gate(record,|gate|*gate=0)?;
    let mut props=world.query::<&mut Prop>();
    for mut prop in props.iter_mut(world).filter(|p|p.collision_order==collision){prop.model_id=0x37;prop.collision_code=0;}
    Ok(())
}
fn publish_legacy_slot(world:&mut World,objects:&SequenceObjects,slot:usize)->Result<(),String>{
    let row=*objects.objects.get(slot).ok_or("ordered legacy publish slot absent")?;
    if objects.bindings.iter().any(|b|b.object==slot){publish_collision(world,objects,slot,row);}
    let offset=objects.origins[slot].mpd_offset;
    let mut query=world.query::<&mut Prop>();
    for mut prop in query.iter_mut(world).filter(|p|p.source_mpd_offset==offset){
        prop.model_id=row.model_id;prop.source_position=FixedPoint{x:row.position.x,z:row.position.z};
        prop.source_heading=row.orientation.yaw as i16;prop.bounce_y_fixed=row.position.y;
        prop.tilt_angle=row.orientation.pitch as i16;prop.roll_angle=row.orientation.roll as i16;
        prop.impact_ticks=row.initializer.at_16;prop.smoke_ticks=row.initializer.at_1a;prop.traffic_speed=Some(row.initializer.at_18);
        if let crate::object_contact::ContactShape::OrientedRectangle{center,sine,cosine,..}=&mut prop.attack_shape{
            *center=[row.position.x>>16,row.position.z>>16];let index=(row.orientation.yaw>>5)as usize;
            *sine=fighting_force_pc_core::pc_collision_math::sin(&objects.executable,index)?;
            *cosine=fighting_force_pc_core::pc_collision_math::cos(&objects.executable,index)?;
        }
    }Ok(())
}
pub(crate) fn finish_ordered_frame(world:&mut World){
    let model=world.resource::<SequenceObjects>().retained_truck_model();
    world.resource_mut::<StageRun>().sequence_truck_model=model;
    let tick=world.resource::<StageRun>().ticks+1;
    if tick<=5||tick%30==0{
        let detail={let run=world.resource::<StageRun>();let state=&run.scripted_sequence.state;let objects=world.resource::<SequenceObjects>();
            format!("phase={} active={} locked={} timer={} target={:?} camera={:?} pitch={} response={:?} objects={:?}",
                state.stage_phase,state.active,state.script_locked,state.timer,state.flight_target,state.camera_point,state.pitch_override,
                run.scripted_sequence.flight_response,objects.owned_slots.iter().map(|&slot|(slot,objects.objects[slot])).collect::<Vec<_>>())};
        if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>(){telemetry.record_event(tick,"sequence_state",&detail);}
    }
}



#[path="sequence_objects_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::SequenceObjectsSnapshot;
