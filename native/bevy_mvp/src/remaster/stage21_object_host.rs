//! Source-ordered Stage 21 static objects. Callback math belongs to the PC core;
//! this host owns persistent identity, script globals, and shared-system joins.
use crate::{
    content::StageBlueprint,
    enemy_combat::CombatDirector,
    game::{Body, Player},
    stage_catalog::{StageId, StageMap},
    stage_flow::StageRun,
    world_collision::{FixedPoint, WorldCollision},
};
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_level_data,
    pc_model_initial_height::PC_INITIAL_HEIGHTS,
    pc_object_collision,
    pc_stage21_daycar::{self, DaycarContext, DaycarObject, DaycarRequest},
    pc_stage21_helicopter::{self, HelicopterContext, HelicopterObject, HelicopterRequest},
    pc_stage21_scene_catalog::{Stage21SceneCatalog, initial_object_pose},
    pc_stage21_taxi::{self, TaxiContext, TaxiObject, TaxiRequest},
    pc_stage21_traffic::{self, TrafficContext, TrafficObject, TrafficRequests},
};
use std::{collections::VecDeque, path::Path, sync::Arc};

#[derive(Clone, Debug)]
pub struct StaticObject {
    pub slot: usize,
    pub placement_index: usize,
    pub source_mpd_offset:usize,
    pub model: i16,
    pub position: [i32; 3],
    pub heading: i16,
    pub pitch: i16,
    pub start_tick: i16,
    pub speed: i16,
    pub skid_channel: i16,
    pub engine_channel: i16,
    pub collision: Option<(usize, [i32; 2], i8)>,
    /// Independent signed scratch layout for callback 0041d580.
    pub helicopter: Option<HelicopterObject>,
}

#[derive(Clone,Copy,Debug)]pub(crate) struct StaticObjectView{pub model:i32,pub position:[i32;3],pub heading:i16,pub pitch:i16}
#[derive(Clone,Copy,Debug)]pub(crate) struct Stage21CameraInput{pub stage_state:i32,pub script_locked:bool,pub target:Option<(i32,i32)>}

/// Requests await real shared mixer/contact/effect implementations. The ring
/// preserves the latest 128 requests, with a cumulative count for older ones.
/// Break/crash model and global writes are applied here; their pending record
/// refers to the remaining shared effects. Channel allocation is unavailable:
/// callbacks receive the PC failure result -1, never an invented voice ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingKind {
    Taxi(TaxiRequest),
    Daycar(DaycarRequest),
    Truck(TrafficRequests),
    Helicopter(HelicopterRequest),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingObjectEvent {
    pub tick: i32,
    pub slot: usize,
    pub kind: PendingKind,
}

/// Runtime joins are synchronous: a pushed player is visible to the next
/// source object's gate and to the camera/script phases in this same tick.
pub trait StaticObjectServices {
    fn player_position(&self) -> [i32; 2];
    fn random_word(&mut self) -> u32;
    fn helicopter_projectile(&mut self, _tick: i32, _slot: usize, _point: [i32; 2]) {}
    /// True means the call completed or found no eligible actor. False keeps
    /// its source request pending without applying a partial reaction.
    fn vehicle_contact(&mut self, object: &StaticObject) -> Result<bool, String>;
}

#[derive(Resource, Clone)]
pub struct Stage21ObjectHost {
    pub objects: Vec<Option<StaticObject>>,
    prop_owners:Vec<Option<Entity>>,
    helicopters:std::collections::BTreeMap<usize,HelicopterObject>,
    initial: Vec<StaticObject>,
    exe: Arc<Vec<u8>>,
    pub tick: i32,
    pub stage_state: i32,
    pub script_locked: bool,
    pub camera_slot: Option<usize>,
    pub active_car_slot: Option<usize>,
    
    
}

impl Stage21ObjectHost {
    pub fn from_stage(
        repository: &AssetRepository,
        root: &Path,
        stage: &StageId,
    ) -> Result<Option<Self>, String> {
        if stage.as_str() != "21" {
            return Ok(None);
        }
        let exe = fighting_force_pc_core::pc_assets::installed_image(root)?;
        let mpd = repository.read_record(&stage.stage_wad(), &stage.terrain_record("MPD"))?;
        let bytes = &mpd.region[..mpd.declared_len];
        let placements = StageMap::parse(bytes)?
            .bind_models(&exe, stage.model_table_va().ok_or("missing model table")?)?;
        let map = pc_level_data::stage_map_with_model_table(
            &exe,
            bytes,
            stage.model_table_va().unwrap(),
        )?;
        let (models, _) = repository.read_wad(&stage.models_wad())?;
        let collisions = pc_object_collision::stage_object_collisions_with_pose(
            &exe,
            &models,
            &map,
            Stage21SceneCatalog::model_record,
            initial_object_pose,
        )?;
        let objects = placements
            .into_iter()
            .enumerate()
            .filter(|(_, p)| !matches!(p.model_id, 0x1dd..=0x232 | 0x24b..=0x254))
            .enumerate()
            .map(|(slot, (placement_index, p))| {
                let (heading, z) = initial_object_pose(p.model_id, p.source.z_fixed);
                let y = PC_INITIAL_HEIGHTS.height(p.model_id)
                    .expect("Placed model ID is inside the PC height table")
                    .fixed_16_16();
                let collision = collisions
                    .iter()
                    .enumerate()
                    .find(|(_, c)| c.source_mpd_offset == p.source.source_offset)
                    .and_then(|(order, c)| {
                        if let pc_object_collision::ObjectGeometry::OrientedRectangle {
                            half_width_x,
                            half_length_z,
                            ..
                        } = c.geometry
                        {
                            Some((order, [half_width_x, half_length_z], c.collision_code))
                        } else {
                            None
                        }
                    });
                StaticObject {
                    slot,
                    placement_index,source_mpd_offset:p.source.source_offset,
                    model: p.model_id,
                    position: [p.source.x_fixed, y, z],
                    heading: heading as i16,
                    pitch: 0,
                    start_tick: if matches!(p.model_id, 0xa8 | 0xa0 | 0xa6) {
                        -1
                    } else {
                        0
                    },
                    speed: 0,
                    skid_channel: 0,
                    engine_channel: if p.model_id == 0xa8 { -1 } else { 0 },
                    helicopter: (p.model_id == 0x2af).then_some(HelicopterObject {
                        model: i32::from(p.model_id),
                        position: [p.source.x_fixed, y, z],
                        heading: heading as i16,
                        pitch: 0,
                        bank: 0,
                        bob_angle: 0,
                        attack_radius: 0,
                        phase: 0,
                        engine_channel: 0,
                        attack_channel: 0,
                        base_height: 0,
                        passes: 0,
                    }),
                    collision,
                }
            })
            .collect::<Vec<_>>();
        let mut host = Self {
            initial: objects.clone(),
            prop_owners:vec![None;objects.len()],helicopters:std::collections::BTreeMap::new(),
            objects:objects.into_iter().map(Some).collect(),
            exe: Arc::new(exe.into_owned()),
            tick: 0,
            stage_state: 0,
            script_locked: false,
            camera_slot: None,
            active_car_slot: None,
            
            
        };
        host.reset();
        warn!(
            "Stage 21 static host: source motion, initial heights and script joins active; vehicle actor contact and helicopter projectile contact are partial; shared mixer and effects remain pending"
        );
        Ok(Some(host))
    }
    pub fn reset(&mut self) {
        self.objects=self.initial.iter().cloned().map(Some).collect();self.prop_owners.fill(None);self.helicopters.clear();
        for(slot,row)in self.initial.iter().enumerate(){if let Some(helicopter)=row.helicopter{self.helicopters.insert(slot,helicopter);self.objects[slot]=None;}}
        self.tick = 0;
        self.stage_state = 0;
        self.script_locked = false;
        self.camera_slot = None;
        self.active_car_slot = None;
        
        
    }
    
    pub fn static_slot_for_placement(&self, index: usize) -> Option<usize> {
        self.initial
            .iter()
            .find(|object| object.placement_index == index)
            .map(|object| object.slot)
    }
    pub(crate) fn local(&self,slot:usize)->Result<&StaticObject,String>{self.objects.get(slot).and_then(Option::as_ref).ok_or("stage21 source row is not locally owned".into())}
    pub(crate) fn local_mut(&mut self,slot:usize)->Result<&mut StaticObject,String>{self.objects.get_mut(slot).and_then(Option::as_mut).ok_or("stage21 source row is not locally owned".into())}
    pub(crate) fn prop_owner(&self,slot:usize)->Option<Entity>{self.prop_owners.get(slot).copied().flatten()}
    pub(crate) fn prop_entities(&self)->impl Iterator<Item=Entity>+'_ {self.prop_owners.iter().filter_map(|owner|*owner)}

    pub(crate) fn helicopter(&self,slot:usize)->Option<&HelicopterObject>{self.helicopters.get(&slot)}
    pub(crate) fn helicopter_mut(&mut self,slot:usize)->Option<&mut HelicopterObject>{self.helicopters.get_mut(&slot)}
    pub fn camera_target(&self)->Result<Option<(i32,i32)>,String>{
        self.camera_slot.map(|slot|self.view(slot,None).map(|row|(row.position[0],row.position[2]))).transpose()
    }
    pub(crate) fn view(&self,slot:usize,prop:Option<&crate::game::Prop>)->Result<StaticObjectView,String>{
        if self.prop_owner(slot).is_some(){let prop=prop.ok_or("stage21 current Prop owner is missing")?;
            return Ok(StaticObjectView{model:prop.model_id,position:[prop.source_position.x,prop.bounce_y_fixed,prop.source_position.z],heading:prop.source_heading,pitch:prop.tilt_angle});}
        if let Some(row)=self.helicopter(slot){return Ok(StaticObjectView{model:row.model,position:row.position,heading:row.heading,pitch:row.pitch})}
        let row=self.local(slot)?;Ok(StaticObjectView{model:i32::from(row.model),position:row.position,heading:row.heading,pitch:row.pitch})
    }
    pub(crate) fn camera_input(&self,prop:Option<&crate::game::Prop>)->Result<Stage21CameraInput,String>{
        let target=self.camera_slot.map(|slot|self.view(slot,prop).map(|row|(row.position[0],row.position[2]))).transpose()?;
        Ok(Stage21CameraInput{stage_state:self.stage_state,script_locked:self.script_locked,target})
    }
    pub(crate) fn camera_prop_owner(&self)->Option<Entity>{self.camera_slot.and_then(|slot|self.prop_owner(slot))}
    pub(crate) fn validate_prop_profiles(&self,props:&[crate::content::StageProp])->Result<(),String>{
        for row in &self.initial{let Some((order,_,_))=row.collision else{continue};
            let matches=props.iter().filter(|prop|prop.collision_order==order).collect::<Vec<_>>();
            let [prop]=matches.as_slice()else{return Err(format!("stage21 source slot{} collision order{order} has {} Prop profiles",row.slot,matches.len()))};
            if prop.source_mpd_offset!=row.source_mpd_offset||prop.model_id!=i32::from(row.model){return Err(format!("stage21 source slot{} collision order{order}: model/MPD {:?} differs from Prop {:?}",row.slot,(row.model,row.source_mpd_offset),(prop.model_id,prop.source_mpd_offset)))}
            if !matches!(fighting_force_pc_core::pc_item_update_registry::callback_address(prop.model_id)?,Some(0x41e770|0x41f2e0|0x41ef60|0x41f240)){return Err("stage21 initialized physical callback requires another source owner".into())}
        }Ok(())
    }
    pub(crate) fn bind_prop(&mut self,prop:&mut crate::game::Prop,entity:Entity)->Result<Option<usize>,String>{
        let slots=self.initial.iter().filter(|row|row.collision.is_some_and(|(order,_,_)|order==prop.collision_order)).map(|row|row.slot).collect::<Vec<_>>();
        let slot=match slots.as_slice(){[]=>return Ok(None),[slot]=>*slot,_=>return Err("stage21 Prop collision identity is ambiguous".into())};
        let row=self.local(slot)?;
        if row.source_mpd_offset!=prop.source_mpd_offset||i32::from(row.model)!=prop.model_id{return Err("stage21 actual Prop differs from initialized source row".into())}
        if !matches!(fighting_force_pc_core::pc_item_update_registry::callback_address(prop.model_id)?,Some(0x41e770|0x41f2e0|0x41ef60|0x41f240)){return Err("stage21 Prop row callback requires another motion owner".into())}
        prop.stage21_motion=Some(crate::game::stage21_vehicle_owner::Stage21VehicleMotion::from_initialized(row.start_tick,row.speed,row.skid_channel,row.engine_channel));
        prop.source_position=FixedPoint{x:row.position[0],z:row.position[2]};prop.bounce_y_fixed=row.position[1];prop.source_heading=row.heading;prop.tilt_angle=row.pitch;
        self.objects[slot]=None;self.prop_owners[slot]=Some(entity);Ok(Some(slot))
    }
    pub(crate) fn remap_prop_entities(&mut self,replacement:&std::collections::HashMap<Entity,Entity>)->Result<(),String>{
        let owners=self.prop_owners.iter().map(|owner|owner.map(|entity|replacement.get(&entity).copied().ok_or("stage21 Prop restore mapping absent")).transpose()).collect::<Result<Vec<_>,_>>()?;
        self.prop_owners=owners;Ok(())
    }
    pub(crate) fn scene_order_foundation(&self)->Result<crate::game::scene_update_order::SceneUpdateOrder,String>{
        use fighting_force_pc_core::pc_ordered_stage_map::{ObjectOrigin,GeneratedBy};
        let origins=self.initial.iter().map(|row|ObjectOrigin{mpd_offset:row.source_mpd_offset,generated_by:GeneratedBy::Placement,parent_slot:None}).collect::<Vec<_>>();
        crate::game::scene_update_order::SceneUpdateOrder::from_provenance(&StageId::parse("21")?,&origins)
    }
    pub(crate) fn bind_scene_update_owners(&self,order:&mut crate::game::scene_update_order::SceneUpdateOrder)->Result<(),String>{
        use crate::game::scene_update_order::SceneOwner;
        if order.stage().as_str()!="21"{return Err("stage21 object index belongs to another stage".into())}
        let mut bindings=Vec::new();
        for row in &self.initial{let slot=order.slot(row.slot)?;if order.initialized_origin(slot)?.mpd_offset!=row.source_mpd_offset{return Err("stage21 source origin differs".into())}
            let owner=if let Some(entity)=self.prop_owner(row.slot){SceneOwner::Prop(entity)}else{SceneOwner::Stage21Object{object:row.slot}};
            bindings.push((slot,owner));}
        order.bind_batch(bindings)
    }
    pub(crate) fn install_collision_identities(&self,collision:&mut WorldCollision)->Result<(),String>{
        let expected=fighting_force_pc_core::pc_object_collision::initial_scene_collision_slots(&self.exe,self.initial.iter().map(|row|i32::from(row.model)))?;
        let mut actual=self.initial.iter().filter_map(|row|row.collision.map(|(order,_,_)|(order,row.slot))).collect::<Vec<_>>();actual.sort_unstable();
        if actual.iter().map(|(_,slot)|*slot).collect::<Vec<_>>()!=expected{return Err("stage21 collision/source slot expansion differs".into())}
        for(order,slot)in actual{collision.bind_object_scene_slot(order,slot)?;}Ok(())
    }
    /// 0042cce0 opcode 3/20. Called after this tick's static-object pass.
    pub fn install_lock(&mut self, command: super::content::ScriptLock) -> Result<(), String> {
        use fighting_force_pc_core::{pc_script_command20::ScriptCommandState, pc_script_lock::ScriptLock};
        if !matches!(command, ScriptLock::Crossing | ScriptLock::AdvanceStageState) {
            return Err(format!("Stage 21 has no callback for {command:?}"));
        }
        let mut state = ScriptCommandState {
            stage_state: self.stage_state, script_locked: self.script_locked,
        };
        command.install(&mut state);
        self.stage_state = state.stage_state;
        self.script_locked = state.script_locked;
        Ok(())
    }
    
    
    
    
}

pub fn reset(
    mut host: Option<ResMut<Stage21ObjectHost>>,
    run: Res<StageRun>,
    mut collision: ResMut<WorldCollision>,
) {
    if !run.started {
        if let Some(host) = host.as_mut() {
            host.reset();
            for object in host.objects.iter().flatten() {
                if let Some((order, extent, code)) = object.collision {
                    collision
                        .update_traffic_record(
                            order,
                            FixedPoint {
                                x: object.position[0],
                                z: object.position[2],
                            },
                            object.heading as u16,
                            extent,
                            code,
                        )
                        .expect("Stage 21 initial collision record");
                }
            }
        }
    }
}

pub fn advance(world:&mut World){
    if !world.contains_resource::<Stage21ObjectHost>()||!world.resource::<StageRun>().started{return}
    if let Err(error)=native::advance(world){error!("cannot advance Stage21 static callbacks: {error}");}
}
pub(crate) fn validate_world_slot(world:&World,slot:usize)->Result<(),String>{native::validate_world_slot(world,slot)}
pub(crate) fn advance_world_slot(world:&mut World,slot:usize)->Result<(),String>{native::advance_world_slot(world,slot)}
#[path="stage21_static_world.rs"]mod native;



#[path="stage21_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::Stage21Snapshot;
