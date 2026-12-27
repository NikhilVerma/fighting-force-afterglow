//! Stage and object collision geometry in world units.
use crate::stage_catalog::StageId;
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_collision, pc_collision_math, pc_level_data,
    pc_object_collision, pc_point_probe, pc_stage12_scene_catalog::Stage12SceneCatalog,
    pc_stage13_scene_catalog::Stage13SceneCatalog,
    pc_stage14_scene_catalog::Stage14SceneCatalog,
    pc_stage15_scene_catalog::Stage15SceneCatalog,
    pc_stage21_scene_catalog::{Stage21SceneCatalog, initial_object_pose},
    pc_stage22_collision_gates::Stage22CollisionGates,
    pc_stage31_scene_catalog::Stage31SceneCatalog,
    pc_stage41_scene_catalog::Stage41SceneCatalog,
};
use std::path::Path;

const FIXED_PER_METRE: f64 = 256.0 * 65536.0;

/// Quantized world position used inside source-derived contact rules. Bevy
/// systems and rendering continue to use ordinary metre coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedPoint {
    pub x: i32,
    pub z: i32,
}

impl FixedPoint {
    pub fn height_world(y_fixed: i32) -> f32 {
        (-f64::from(y_fixed) / FIXED_PER_METRE) as f32
    }

    pub fn from_world(position: Vec2) -> Self {
        let fixed = |value: f32| (f64::from(value) * FIXED_PER_METRE).round() as i32;
        Self {
            x: fixed(position.x),
            z: fixed(position.y),
        }
    }

    pub fn world(self) -> Vec2 {
        Vec2::new(
            (f64::from(self.x) / FIXED_PER_METRE) as f32,
            (f64::from(self.z) / FIXED_PER_METRE) as f32,
        )
    }
}

/// Stage geometry and the source collision rule, kept behind world-space
/// positions so ordinary gameplay systems do not handle PC record layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PointProbeSelector(i16);

impl PointProbeSelector {
    fn selects_low_attack(self) -> bool {
        self.0 != 0
    }
}

/// Stage geometry and the source collision rule behind world-space positions.
#[derive(Resource)]
pub struct WorldCollision {
    stage: StageId,
    executable: std::sync::Arc<[u8]>,
    shapes: Vec<pc_collision::RuntimeShape>,
    extraction_regions: Vec<crate::game::rail_weapon::ExtractionRegion>,
    map_callback_targets: Vec<Option<CollisionCallbackTarget>>,
    source_collision_count: usize,
    initial_shape_count: usize,
    map_shape_count: usize,
    initial_map_controls: Vec<i16>,
    //Only MPD+10 counters. Physical collider counters stay on canonicalProps.
    map_counters:Vec<i16>,
    initial_object_counters:Vec<Option<i16>>,
    unrepresented_object_counters:Vec<Option<i16>>,
    region_types: Vec<i16>,
    initial_region_types: Vec<i16>,
    initial_point_probe_selectors: Vec<PointProbeSelector>,
    point_probe_selectors: Vec<PointProbeSelector>,
    object_scene_slots:Vec<Option<usize>>,
    turnstile_open:Option<pc_object_collision::ObjectCollision>,
    exit_shape: Option<usize>,
    ///A source scene callback, rather than completion alone, opens this gate.
    scene_door_exit_gate: bool,
    floor_shape: Option<usize>,
    crossing_shape: Option<usize>,
    stage22_gates: Option<Stage22CollisionGates>,
}

/// Callback identity is separate from the collider whose gate is read.
/// MPD map records can point at scene objects without owning their colliders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CollisionCallbackTarget {
    AppendedObject { order: usize },
    MapObject { mpd_offset: usize, model: i32, position: FixedPoint, prop_order: Option<usize>, scene_slot:Option<usize> },
}
impl CollisionCallbackTarget {
    pub(crate) fn matches_prop(self, prop: &crate::game::Prop) -> bool {
        match self {
            Self::AppendedObject { order } => prop.collision_order == order,
            Self::MapObject { prop_order, .. } => prop_order == Some(prop.collision_order),
        }
    }
}

#[derive(Clone)]
pub struct CollisionSaveState {
    unrepresented_object_counters:Vec<Option<i16>>,
    initial_object_counters:Vec<Option<i16>>,
    map_counters:Vec<i16>,
    shapes: Vec<pc_collision::RuntimeShape>,
    source_collision_count: usize,
    stage22_gates: Option<Stage22CollisionGates>,
    region_types:Vec<i16>,
    point_probe_selectors: Option<Vec<PointProbeSelector>>,
    object_scene_slots:Vec<Option<usize>>,
}

pub struct ActiveCollision {
    shapes: Vec<pc_collision::RuntimeShape>,
}

impl ActiveCollision {
    pub(crate) fn runtime_shapes(&self) -> &[pc_collision::RuntimeShape] {
        &self.shapes
    }
}

#[derive(Clone, Copy)]
pub enum SidestepSide {
    Left,
    Right,
}

impl WorldCollision {
    pub fn save_state(&self) -> CollisionSaveState {
        CollisionSaveState {
            map_counters:self.map_counters.clone(),
            initial_object_counters:self.initial_object_counters.clone(),
            unrepresented_object_counters:self.unrepresented_object_counters.clone(),
            shapes: self.shapes.clone(),
            source_collision_count: self.source_collision_count,
            stage22_gates: self.stage22_gates.clone(),
            region_types:self.region_types.clone(),
            point_probe_selectors:Some(self.point_probe_selectors.clone()),
            object_scene_slots:self.object_scene_slots.clone(),
        }
    }

    pub fn load_state(&mut self, saved: &CollisionSaveState) {
        self.map_counters.clone_from(&saved.map_counters);
        self.initial_object_counters.clone_from(&saved.initial_object_counters);
        self.unrepresented_object_counters.clone_from(&saved.unrepresented_object_counters);
        self.shapes.clone_from(&saved.shapes);
        self.source_collision_count = saved.source_collision_count;
        self.stage22_gates.clone_from(&saved.stage22_gates);
        self.region_types.clone_from(&saved.region_types);
        if let Some(selectors) = &saved.point_probe_selectors {
            self.point_probe_selectors.clone_from(selectors);
        } else {
            self.point_probe_selectors.clone_from(&self.initial_point_probe_selectors);
            self.point_probe_selectors.resize(self.shapes.len(), PointProbeSelector::default());
        }
        self.object_scene_slots.clone_from(&saved.object_scene_slots);
    }

    /// Active prefix of the PC collision-record array at 00c689e8. Records
    /// remain allocated beyond this count so map pointer writes still work.
    pub fn source_collision_count(&self) -> usize {
        self.source_collision_count
    }

    pub fn set_source_collision_count(&mut self, count: usize) -> Result<(), String> {
        if count > self.shapes.len() {
            return Err(format!(
                "stage {} collision count {count} exceeds {} allocated records",
                self.stage.as_str(), self.shapes.len()
            ));
        }
        self.source_collision_count = count;
        Ok(())
    }

    ///4378B0 callback type at source record+8, independent of collision gate.
    pub(crate) fn region_type(&self,record:usize)->Result<i16,String>{
        self.region_types.get(record).copied()
            .ok_or_else(||format!("actor-region record{record} absent"))
    }
    ///4378B0 captures count once; callbacks may change the live prefix while
    ///later allocated records remain readable for that same scan.
    pub(crate) fn region_geometry(&self,record:usize)->Result<pc_collision::RuntimeGeometry,String>{
        self.shapes.get(record).map(|shape|shape.geometry).ok_or("allocated region geometry absent".into())
    }
    pub(crate) fn set_region_type(&mut self,record:usize,value:i16)->Result<(),String>{
        if record>=self.source_collision_count{return Err("actor-region record outside live prefix".into())}
        *self.region_types.get_mut(record).ok_or("actor-region metadata absent")?=value;Ok(())
    }

    ///The exact source static-row identity installed by431BA0/4321E0.
    ///42BD70 publishes the real body scene pointer on its appended collider.
    ///The separate inactive MAP row is NOT the following41 scene object.
    pub(crate) fn bind_object_scene_slot(&mut self,order:usize,slot:usize)->Result<(),String>{
        let record=self.map_shape_count.checked_add(order).ok_or("object collision index overflow")?;
        if record>=self.source_collision_count{return Err("dynamic scene link has no live collider".into())}
        let actual=self.object_scene_slots.get_mut(order).ok_or("dynamic scene link metadata absent")?;
        if actual.is_some_and(|value|value!=slot){return Err("dynamic collider already has a different scene identity".into())}
        *actual=Some(slot);Ok(())
    }
    pub(crate) fn linked_scene_slot(&self,record:usize)->Option<usize>{
        if record>=self.source_collision_count{return None}
        self.allocated_scene_slot(record)
    }
    pub(crate) fn allocated_scene_slot(&self,record:usize)->Option<usize>{
        if record<self.map_shape_count{
            match self.map_callback_targets.get(record).copied().flatten(){Some(CollisionCallbackTarget::MapObject{scene_slot,..})=>scene_slot,_=>None}
        }else{self.object_scene_slots.get(record-self.map_shape_count).copied().flatten()}
    }
    ///431BA0 zeroes the entire collision slab before MPD writes. The source
    ///does not set MPD+10 again until a callback;432680 alone leaves it stale.
    pub(crate) fn map_counter(&self,record:usize)->Option<i16>{
        self.map_counters.get(record).copied()
    }
    pub(crate) fn set_map_counter(&mut self,record:usize,value:i16)->Result<(),String>{
        *self.map_counters.get_mut(record).ok_or("MPD collision counter absent")?=value;Ok(())
    }
    ///Only used after the caller resolves the real appended identity and
    ///finds no Prop owner. Initial definitions are immutable source data;
    ///mutable overrides exist ONLY for such unrepresented collision records.
    pub(crate) fn unrepresented_object_counter(&self,record:usize)->Result<i16,String>{
        let order=self.object_order_for_record(record).ok_or("unrepresented counter requires a live physical record")?;
        self.unrepresented_object_counters.get(order).copied().flatten()
            .or_else(||self.initial_object_counters.get(order).copied().flatten()).ok_or_else(||"physical record lacks initialized counter data".into())
    }
    pub(crate) fn has_unrepresented_object_counter(&self,record:usize)->bool{
        self.object_order_for_record(record).and_then(|order|self.unrepresented_object_counters.get(order)).is_some_and(Option::is_some)
    }
    pub(crate) fn set_unrepresented_object_counter(&mut self,record:usize,value:i16)->Result<(),String>{
        let order=self.object_order_for_record(record).ok_or("unrepresented counter requires a live physical record")?;
        *self.unrepresented_object_counters.get_mut(order).ok_or("physical record lacks initialized counter owner")?=Some(value);Ok(())
    }
    pub(crate) fn with_record_gate<R>(&mut self,record:usize,f:impl FnOnce(&mut i16)->R)->Result<R,String>{
        let shape=self.shapes.get_mut(record).filter(|_|record<self.source_collision_count).ok_or("live collision record absent")?;
        Ok(f(&mut shape.collision_gate))
    }
    pub(crate) fn turnstile_open_profile(&self)->Result<&pc_object_collision::ObjectCollision,String>{
        self.turnstile_open.as_ref().ok_or("stage has no authored open-turnstile collision profile".into())
    }
    pub(crate) fn replace_record_rectangle(&mut self,record:usize,bounds:[i16;4],gate:i16)->Result<(),String>{
        let shape=self.shapes.get_mut(record).filter(|_|record<self.source_collision_count).ok_or("live collision record absent")?;
        let[x0,x1,z0,z1]=bounds;shape.geometry=pc_collision::RuntimeGeometry::Rectangle{min_x:i32::from(x0),max_x:i32::from(x1),min_z:i32::from(z0),max_z:i32::from(z1)};
        shape.collision_gate=gate;Ok(())
    }

    pub fn extraction_regions(&self) -> &[crate::game::rail_weapon::ExtractionRegion] {
        &self.extraction_regions
    }

    pub fn executable(&self) -> &[u8] {
        &self.executable
    }

    /// Cheap immutable table handle for a live collision provider that must
    /// mutably borrow the world while the solver holds the executable bytes.
    pub(crate) fn executable_handle(&self) -> std::sync::Arc<[u8]> {
        self.executable.clone()
    }

    /// Source-ordered object identity for one currently active record.
    pub(crate) fn object_order_for_record(&self, record: usize) -> Option<usize> {
        (record < self.source_collision_count && record >= self.map_shape_count)
            .then(|| record - self.map_shape_count)
    }

    pub(crate) fn callback_target(&self, record: usize) -> Option<CollisionCallbackTarget> {
        if record >= self.source_collision_count { return None; }
        self.allocated_callback_target(record)
    }
    pub(crate) fn allocated_callback_target(&self,record:usize)->Option<CollisionCallbackTarget>{
        if record>=self.shapes.len(){return None}
        if record < self.map_shape_count {
            self.map_callback_targets.get(record).copied().flatten()
        } else {
            Some(CollisionCallbackTarget::AppendedObject { order: record - self.map_shape_count })
        }
    }

    /// Read one current record with the same overlays as `active_shapes`.
    /// Callers obtain the prop gate from its actual owner at this read, not
    /// from a map cloned before an earlier callback changed the world.
    pub(crate) fn runtime_record(
        &self, record: usize, exit_open: bool, stage12_crossing_complete: bool,
        prop_gate: Option<i8>,
    ) -> Result<pc_collision::RuntimeShape, String> {
        let mut shape = self.shapes.get(record)
            .filter(|_| record < self.source_collision_count).copied()
            .ok_or_else(|| format!("live collision record {record} is absent"))?;
        if self.stage.as_str() == "12" && stage12_crossing_complete
            && record < self.map_shape_count && shape.collision_gate == 0 {
            shape.collision_gate = 3;
        }
        if exit_open && !self.scene_door_exit_gate && self.exit_shape == Some(record) {
            shape.collision_gate = 0;
        }
        if let Some(gate) = prop_gate {
            if self.object_order_for_record(record).is_none() {
                return Err(format!("map record {record} cannot have a prop gate override"));
            }
            shape.collision_gate = i16::from(gate);
        }
        Ok(shape)
    }

    pub fn stage_id(&self) -> &StageId {
        &self.stage
    }

    /// PC 00431ba0's map records precede dynamic-object collision records.
    /// Stage callbacks write the map record's +0x0c control word directly.
    pub fn has_map_control_record(&self, record_index: usize) -> bool {
        record_index < self.map_shape_count
    }

    pub fn floor_control_record(&self) -> Option<usize> { self.floor_shape }
    ///Retained source C6F980 identity; no new control record is allocated.
    pub(crate) fn exit_control_record(&self) -> Option<usize> { self.exit_shape }
    pub(crate) fn scene_door_owns_exit_gate(&self)->bool{self.scene_door_exit_gate}
    pub fn crossing_control_record(&self) -> Option<usize> { self.crossing_shape }
    pub fn set_crossing_control(&mut self,value:i16)->Result<(),String> {
        let record=self.crossing_shape.ok_or("stage has no retained crossing control")?;
        self.set_map_control(record,value)
    }

    /// Shared retained-floor mutation used by the source command/camera pair.
    /// Ordinary collision snapshots already retain this record's control word.
    pub fn map_control(&self, record: usize) -> Option<i16> {
        self.shapes.get(record).filter(|_|record < self.map_shape_count).map(|shape|shape.collision_gate)
    }

    pub fn set_floor_control(&mut self, value: i16) -> Result<(), String> {
        let record = self.floor_shape.ok_or("stage has no retained floor control")?;
        self.set_map_control(record,value)
    }

    pub fn set_map_control(&mut self, record_index: usize, value: i16) -> Result<(), String> {
        if !self.has_map_control_record(record_index) {
            return Err(format!(
                "stage {} map control record {record_index} is absent",
                self.stage.as_str()
            ));
        }
        self.shapes[record_index].collision_gate = value;
        Ok(())
    }

    /// Feed the same ordered, currently active collision records to the PC
    /// 00437690 projectile selector. Stage object gates are updated by ECS.
    pub fn projectile_records(
        &self,
        active: &ActiveCollision,
    ) -> Vec<fighting_force_pc_core::pc_item_projectile_selectors::MapHitRecord> {
        use fighting_force_pc_core::pc_item_projectile_selectors::{MapHitGeometry, MapHitRecord};
        active
            .shapes
            .iter()
            .map(|shape| MapHitRecord {
                geometry: match shape.geometry {
                    pc_collision::RuntimeGeometry::Rectangle {
                        min_x,
                        max_x,
                        min_z,
                        max_z,
                    } => MapHitGeometry::Rectangle {
                        min_x,
                        max_x,
                        min_z,
                        max_z,
                    },
                    pc_collision::RuntimeGeometry::Circle {
                        center_x,
                        center_z,
                        radius,
                    } => MapHitGeometry::Circle {
                        center_x,
                        center_z,
                        radius,
                    },
                    pc_collision::RuntimeGeometry::OrientedRectangle {
                        center_x,
                        center_z,
                        half_width_x,
                        half_length_z,
                        heading_u16,
                    } => MapHitGeometry::OrientedRectangle {
                        center_x,
                        center_z,
                        half_width_x,
                        half_length_z,
                        heading: heading_u16,
                        has_object: true,
                    },
                },
                gate: shape.collision_gate,
            })
            .collect()
    }

    /// The PC map records precede object records in the projectile selector.
    /// Return the stage object's creation order for a selected record.
    pub fn object_order_for_projectile_record(&self, record: usize) -> Option<usize> {
        let order = record.checked_sub(self.map_shape_count)?;
        (record < self.source_collision_count).then_some(order)
    }
    /// Add a persistent stage object's collision shape in object creation
    /// order. Callers pass dimensions already decoded from the PC asset.
    pub fn add_oriented_object(
        &mut self,
        center_fixed: [i32; 2],
        half_extent: [i32; 2],
        heading: u16,
        collision_code: i8,
    ) -> usize {
        let order = self.shapes.len() - self.map_shape_count;
        // A source count reset must not reactivate old records just because
        // Bevy allocates another dynamic slot after them.
        let was_fully_active = self.source_collision_count == self.shapes.len();
        self.shapes.push(pc_collision::RuntimeShape {
            geometry: pc_collision::RuntimeGeometry::OrientedRectangle {
                center_x: center_fixed[0] >> 16,
                center_z: center_fixed[1] >> 16,
                half_width_x: half_extent[0],
                half_length_z: half_extent[1],
                heading_u16: heading.wrapping_mul(32),
            },
            collision_gate: i16::from(collision_code),
        });
        self.region_types.push(0);
        self.point_probe_selectors.push(PointProbeSelector::default());
        self.object_scene_slots.push(None);
        //The new represented row's counter is owned by its real Prop.
        self.initial_object_counters.push(None);
        self.unrepresented_object_counters.push(None);
        if was_fully_active {
            self.source_collision_count += 1;
        }
        order
    }

    pub fn add_inactive_object_record(&mut self) {
        let was_fully_active = self.source_collision_count == self.shapes.len();
        self.shapes.push(pc_collision::RuntimeShape {
            geometry: pc_collision::RuntimeGeometry::Rectangle {
                min_x: 0,
                max_x: 0,
                min_z: 0,
                max_z: 0,
            },
            collision_gate: 0,
        });
        self.region_types.push(0);
        self.point_probe_selectors.push(PointProbeSelector::default());
        self.object_scene_slots.push(None);
        //42BD70's second collision row keeps the zeroed431BA0+10 word.
        self.initial_object_counters.push(Some(0));
        self.unrepresented_object_counters.push(None);
        if was_fully_active {
            self.source_collision_count += 1;
        }
    }

    pub fn from_pc(repository: &AssetRepository, game_root: &Path) -> Result<Self, String> {
        Self::from_stage(repository, game_root, &StageId::parse("11")?)
    }

    pub fn from_stage(
        repository: &AssetRepository,
        game_root: &Path,
        stage: &StageId,
    ) -> Result<Self, String> {
        let initial = stage.initial_world_plan(repository, game_root, 1, 0)?;
        Self::from_initialized_stage(repository, game_root, stage, initial.as_ref())
    }

    pub fn from_initialized_stage(
        repository: &AssetRepository, game_root: &Path, stage: &StageId,
        initial: Option<&fighting_force_pc_core::pc_ordered_stage_map::OrderedMapInit>,
    ) -> Result<Self, String> {
        let executable = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
        let mpd = repository.read_record(&stage.stage_wad(), &stage.terrain_record("MPD"))?;
        let table = stage
            .model_table_va()
            .ok_or_else(|| format!("stage {} has no verified model table", stage.as_str()))?;
        let map = pc_level_data::stage_map_with_model_table(
            &executable,
            &mpd.region[..mpd.declared_len],
            table,
        )?;
        let stage22_gates = (stage.as_str() == "22")
            .then(|| Stage22CollisionGates::from_map(&map))
            .transpose()?;
        let (models, _) = repository.read_wad(&stage.models_wad())?;
        let objects = match stage.as_str() {
            "11" => pc_object_collision::stage11_object_collisions(&executable, &models, &map)?,
            "12" => pc_object_collision::stage_object_collisions(
                &executable,
                &models,
                &map,
                Stage12SceneCatalog::opening_model_record,
            )?,
            "13" => pc_object_collision::stage_object_collisions(
                &executable,
                &models,
                &map,
                Stage13SceneCatalog::model_record,
            )?,
            "14" => pc_object_collision::stage_object_collisions(
                &executable,
                &models,
                &map,
                Stage14SceneCatalog::model_record,
            )?,
            "15" => pc_object_collision::stage_object_collisions(
                &executable,
                &models,
                &map,
                Stage15SceneCatalog::model_record,
            )?,
            "21" => pc_object_collision::stage_object_collisions_with_pose(
                &executable,
                &models,
                &map,
                Stage21SceneCatalog::model_record,
                initial_object_pose,
            )?,
            // Original `004321e0` finds no Stage 22 model in the PC
            // object-collision table: its eight MPD rows are the geometry.
            "22" => Vec::new(),
            "31" => fighting_force_pc_core::pc_ordered_object_collision::ordered_object_collisions(
                &executable, &models, initial.ok_or("Stage31 ordered collision initialization missing")?,
                Stage31SceneCatalog::model_record,
            )?,
            "41" | "42" => fighting_force_pc_core::pc_ordered_object_collision::ordered_object_collisions(
                &executable, &models, initial.ok_or("Stage41 ordered collision initialization missing")?,
                Stage41SceneCatalog::model_record,
            )?,
            "32A" | "32B" | "33" | "33A" | "51" | "61" | "62" | "63" | "64" | "65" | "66" | "67" | "71" | "72" | "73" => {
                let registry=fighting_force_pc_core::pc_registered_model_lookup::RegisteredModels::from_stage(stage.as_str())?;
                fighting_force_pc_core::pc_ordered_object_collision::ordered_object_collisions(
                    &executable,&models,initial.ok_or("ordered collision initialization missing")?,
                    |id|registry.record(id),
                )?
            }
            other => {
                return Err(format!(
                    "stage {other} object collision callbacks are unverified"
                ));
            }
        };
        let map_shape_count = map.collision_records.len();
        let exit_shape = map
            .collision_records
            .iter()
            .position(|record| record.type_code == 14);
        //Actual72/73 MPDs have no type14 barrier.40D40 completion uses
        //phase!=0 for72 and final script-1/inactive actor slots for73.
        if exit_shape.is_none() && !matches!(stage.as_str(), "15" | "22" | "41" | "42" | "51" | "61" | "62" | "63" | "64" | "65" | "66" | "67" | "72" | "73") {
            return Err(format!("stage {} exit collision is missing", stage.as_str()));
        }
        // 00431ba0 associates each rectangular region with the first
        // initialized scene object inside its inclusive bounds. Directional
        // map callbacks (7..10) then expose wrenchable rails to the player.
        let placements: Vec<_> = if let Some(initial)=initial {
            initial.objects.iter().zip(&initial.origins).enumerate().map(|(slot,(o,origin))|
                (origin.mpd_offset,o.model_id,o.position.x,o.position.z,Some(slot))).collect()
        } else if stage.as_str()=="11" {
            //Use the same expanded431BA0 identities as the source-order index.
            //Raw MPD placements alone have no scene slot and omit spawned rows.
            let rows=fighting_force_pc_core::pc_stage11_scene_origins::initialized_rows(&executable,&mpd.region[..mpd.declared_len])?;
            let origins=fighting_force_pc_core::pc_stage11_scene_origins::load(&executable,&mpd.region[..mpd.declared_len])?;
            if rows.len()!=origins.len(){return Err("Stage11 MAP row/provenance count differs".into())}
            rows.iter().zip(origins).enumerate().map(|(slot,(o,origin))|
                (origin.mpd_offset,o.model_id,o.position.x,o.position.z,Some(slot))).collect()
        } else {
            map.objects.iter().filter(|o|!fighting_force_pc_core::pc_stage_initial_state::is_initial_free_item_model(o.model_id))
                .map(|o|(o.mpd_offset,i32::from(o.model_id),o.x_fixed_16_16,o.z_fixed_16_16,None)).collect()
        };
        let map_callback_targets = map.collision_records.iter().map(|record| {
            let pc_level_data::CollisionGeometry::Rectangle { min_x, max_x, min_z, max_z } = record.geometry else { return None; };
            placements.iter().find(|(_,_,x,z,_)| min_x <= *x >> 16 && *x >> 16 <= max_x
                && min_z <= *z >> 16 && *z >> 16 <= max_z)
                .map(|&(mpd_offset,model,x,z,scene_slot)| CollisionCallbackTarget::MapObject {
                    mpd_offset,model,position:FixedPoint{x,z},scene_slot,
                    prop_order: objects.iter().position(|object| object.source_mpd_offset == mpd_offset && i32::from(object.model_id) == model),
                })
        }).collect();
        let extraction_regions = map.collision_records.iter().enumerate().filter_map(|(index,record)| {
            let heading=match record.runtime_type {7=>0x200,8=>0x600,9=>0,10=>0x400,_=>return None};
            let [max_x,max_z,min_x,min_z]=record.bounds;
            let &(offset,model,x,z,source_scene_slot)=placements.iter().find(|(_,_,x,z,_)|
                min_x<=*x>>16 && *x>>16<=max_x && min_z<=*z>>16 && *z>>16<=max_z)?;
            matches!(model,0x273|0x297|0x32d).then_some(crate::game::rail_weapon::ExtractionRegion {
                map_record:index,bounds:[min_x,min_z,max_x,max_z],heading,source_mpd_offset:offset,
                model,source_scene_slot:source_scene_slot.expect("initialized extractable scene cell must have actual SceneSlot"),object_position:FixedPoint{x,z},
            })
        }).collect();
        let shapes = pc_collision::stage11_runtime_shapes(&map, &objects);
        let initial_map_controls = shapes.iter().take(map_shape_count)
            .map(|shape| shape.collision_gate).collect();
        let initial_shape_count = shapes.len();
        //4321E0's appended records retain source-reset type0; their physical
        //gate/callback-index fields are separate from4378B0's type at+8.
        let object_scene_slots=if stage.as_str()=="11"{
            let models=fighting_force_pc_core::pc_stage11_scene_origins::models(&executable,&mpd.region[..mpd.declared_len])?;
            let slots=pc_object_collision::initial_scene_collision_slots(&executable,models)?;
            if slots.len()!=objects.len(){return Err("Stage11 initialized scene/collider identity counts differ".into())}
            slots.into_iter().map(Some).collect()
        }else{objects.iter().map(|object|{
            let Some(initial)=initial else{return Ok(None)};
            let matches=initial.objects.iter().zip(&initial.origins).enumerate().filter(|(_, (row,origin))|
                origin.mpd_offset==object.source_mpd_offset&&row.model_id==i32::from(object.model_id)).map(|(slot,_)|slot).collect::<Vec<_>>();
            match matches.as_slice(){[slot]=>Ok(Some(*slot)),[]=>Err(format!("object collider{:x} has no source static identity",object.model_id)),
                _=>Err(format!("object collider{:x} source static identity is ambiguous",object.model_id))}
        }).collect::<Result<Vec<_>,String>>()?};
        let turnstile_open=if matches!(stage.as_str(),"41"|"42"){
            let mut profiles=pc_object_collision::initialized_object_collisions(&executable,&models,
                [pc_object_collision::InitializedCollisionPlacement{source_mpd_offset:0,model_id:300,x_fixed:0,z_fixed:0,heading_u16:0}],Stage41SceneCatalog::model_record)?;
            if profiles.len()!=1{return Err("open-turnstile collision definition is not unique".into())}Some(profiles.remove(0))
        }else{None};
        let mut region_types=map.collision_records.iter().map(|r|i16::from(r.runtime_type)).collect::<Vec<_>>();
        region_types.resize(shapes.len(),0);
        // 431BA0 zeroes MPD fields. 418CC0 copies object definition byte 5
        // into the independent signed selector at collision record +0x12.
        let mut point_probe_selectors = vec![PointProbeSelector::default(); map_shape_count];
        point_probe_selectors.extend(objects.iter().map(|row| PointProbeSelector(i16::from(row.callback_index))));
        //40E010 opens the actual type14 gate only after its paired leaves
        //overshoot4000. Completion requests animation; it is not gate0 itself.
        let mut scene_door_exit_gate=false;
        for row in &map.objects{scene_door_exit_gate|=fighting_force_pc_core::pc_item_update_registry::callback_address(i32::from(row.model_id))?==Some(0x40e010);}
        Ok(Self {
            stage: stage.clone(),
            executable: executable.into(),
            shapes,
            extraction_regions,
            map_callback_targets,
            source_collision_count: initial_shape_count,
            initial_shape_count,
            map_shape_count,
            initial_map_controls,
            map_counters:vec![0;map_shape_count],
            initial_object_counters:objects.iter().map(|row|Some(i16::from(row.initial_hits)-1)).collect(),
            unrepresented_object_counters:vec![None;objects.len()],
            initial_region_types:region_types.clone(),region_types,
            initial_point_probe_selectors:point_probe_selectors.clone(),point_probe_selectors,
            object_scene_slots,turnstile_open,
            exit_shape,scene_door_exit_gate,
            floor_shape: pc_level_data::CollisionControls::from_records(&map.collision_records).floor,
            crossing_shape: pc_level_data::CollisionControls::from_records(&map.collision_records).crossing,
            stage22_gates,
        })
    }

    /// Source presentation `00449ad0` updates these MPD rows before the
    /// actor and object collision passes of the same frame.
    pub fn advance_stage22_presentation(&mut self, stage_state: i32, completion_flag: i32) {
        if let Some(gates) = &mut self.stage22_gates {
            gates.advance_presentation(stage_state, completion_flag);
            for (shape, &gate) in self.shapes.iter_mut().zip(gates.gates()) {
                shape.collision_gate = gate;
            }
        }
    }

    pub fn stage22_special_gate_values(&self) -> Option<[i16; 3]> {
        self.stage22_gates.as_ref().map(|gates| {
            gates.special_rows().map(|index| gates.gates()[index])
        })
    }

    pub fn reset_dynamic_objects(&mut self) {
        self.map_counters.fill(0);
        self.unrepresented_object_counters.fill(None);
        self.initial_object_counters.truncate(self.initial_shape_count-self.map_shape_count);
        self.unrepresented_object_counters.truncate(self.initial_shape_count-self.map_shape_count);
        self.shapes.truncate(self.initial_shape_count);
        self.region_types.clone_from(&self.initial_region_types);
        self.point_probe_selectors.clone_from(&self.initial_point_probe_selectors);
        self.object_scene_slots.truncate(self.initial_shape_count-self.map_shape_count);
        self.source_collision_count = self.initial_shape_count;
        for (shape, &control) in self.shapes.iter_mut()
            .zip(&self.initial_map_controls) {
            shape.collision_gate = control;
        }
        if let Some(gates) = &mut self.stage22_gates {
            gates.reset();
            for (shape, &gate) in self.shapes.iter_mut().zip(gates.gates()) {
                shape.collision_gate = gate;
            }
        }
    }

    /// Keep the moving object's active source collision record in sync with
    /// its Bevy prop. The extents come from the selected original MOD model.
    pub fn update_traffic_record(
        &mut self,
        order: usize,
        position: FixedPoint,
        heading: u16,
        extent: [i32; 2],
        code: i8,
    ) -> Result<(), String> {
        let shape = self.shapes.get_mut(self.map_shape_count + order)
            .ok_or_else(|| format!("traffic collision record {order} is missing"))?;
        shape.geometry = pc_collision::RuntimeGeometry::OrientedRectangle {
            center_x: position.x >> 16,
            center_z: position.z >> 16,
            half_width_x: extent[0],
            half_length_z: extent[1],
            heading_u16: heading,
        };
        shape.collision_gate = i16::from(code);
        Ok(())
    }

    /// Publish a source callback's in-place rectangular rebuild. Pointer/slot
    /// identity and active record count survive the replacement.
    pub fn replace_object_rectangle(&mut self,order:usize,bounds:[i16;4],code:i16) -> Result<(),String> {
        let record=self.shapes.get_mut(self.map_shape_count+order).ok_or("fixture collision slot absent")?;
        let [min_x,max_x,min_z,max_z]=bounds;
        record.geometry=pc_collision::RuntimeGeometry::Rectangle {
            min_x:i32::from(min_x),max_x:i32::from(max_x),min_z:i32::from(min_z),max_z:i32::from(max_z) };
        record.collision_gate=code;
        Ok(())
    }

    pub(crate) fn object_point_probe_selector(&self, order: usize) -> Result<i16, String> {
        let selector = self.point_probe_selectors.get(self.map_shape_count + order)
            .ok_or("source object point-probe selector missing")?;
        Ok(selector.0)
    }

    pub(crate) fn set_object_point_probe_selector(&mut self, order: usize, value: i16) -> Result<(), String> {
        self.set_point_probe_selector(self.map_shape_count + order, value)
    }

    pub(crate) fn set_point_probe_selector(&mut self, record: usize, value: i16) -> Result<(), String> {
        let selector = self.point_probe_selectors.get_mut(record)
            .ok_or("source point-probe selector record missing")?;
        *selector = PointProbeSelector(value);
        Ok(())
    }

    pub(crate) fn ground_attack_probe(
        &self,
        position: FixedPoint,
        heading: u16,
        exit_open: bool,
        crossing_complete: bool,
        props: impl IntoIterator<Item = (usize, i8)>,
    ) -> Result<(bool, Option<u8>), String> {
        use fighting_force_pc_core::pc_point_probe::{ground_attack_point, probe_point};
        let active = self.active_shapes(exit_open, crossing_complete, props)?;
        let [x, z] = ground_attack_point(&self.executable, heading, position.x, position.z)?;
        let hit = probe_point(&self.executable, x, z, active.runtime_shapes())?;
        let selects_low = match hit.hit_index {
            Some(index) => self.point_probe_selectors.get(index)
                .ok_or("selected source point-probe selector missing")?.selects_low_attack(),
            None => false,
        };
        Ok((selects_low, hit.oriented_face))
    }

    pub fn active_shapes(
        &self,
        exit_open: bool,
        stage12_crossing_complete: bool,
        props: impl IntoIterator<Item = (usize, i8)>,
    ) -> Result<ActiveCollision, String> {
        let mut shapes = self.shapes.clone();
        if self.stage.as_str() == "12" && stage12_crossing_complete {
            // 0043b000 activates previously-zero map-control records after
            // the opcode-4 position gate. Only the MPD map records change.
            for shape in shapes.iter_mut().take(self.map_shape_count) {
                if shape.collision_gate == 0 {
                    shape.collision_gate = 3;
                }
            }
        }
        if exit_open && !self.scene_door_exit_gate {
            // 0042cce0 opcode 2 clears the barrier only when the source
            // pointer is non-null. Completion also exists without a barrier.
            if let Some(exit_shape) = self.exit_shape {
                shapes[exit_shape].collision_gate = 0;
            }
        }
        for (order, code) in props {
            let shape = shapes
                .get_mut(self.map_shape_count + order)
                .ok_or_else(|| format!("collision object {order} is missing"))?;
            shape.collision_gate = i16::from(code);
        }
        shapes.truncate(self.source_collision_count);
        Ok(ActiveCollision { shapes })
    }

    pub fn resolve_fixed(
        &self,
        current: FixedPoint,
        proposed: FixedPoint,
        active: &ActiveCollision,
    ) -> Result<FixedPoint, String> {
        let result = pc_collision::resolve_runtime_shapes(
            &self.executable,
            current.x,
            current.z,
            proposed.x,
            proposed.z,
            &active.shapes,
        )?;
        Ok(FixedPoint {
            x: result.x_fixed_16_16,
            z: result.z_fixed_16_16,
        })
    }

    /// Report source `00437ce0` object callback candidates in collision
    /// record order, including its carried collision flag for oriented shapes.
    pub fn resolve_fixed_observed(
        &self,
        current: FixedPoint,
        proposed: FixedPoint,
        active: &ActiveCollision,
        mut on_contact: impl FnMut(usize) -> Result<(), String>,
    ) -> Result<FixedPoint, String> {
        let result = pc_collision::resolve_runtime_shapes_observed(
            &self.executable,
            current.x,
            current.z,
            proposed.x,
            proposed.z,
            &active.shapes,
            |record| on_contact(record),
        )?;
        Ok(FixedPoint {
            x: result.x_fixed_16_16,
            z: result.z_fixed_16_16,
        })
    }

    pub fn probe_ahead(
        &self,
        from: Vec2,
        heading: u16,
        active: &ActiveCollision,
    ) -> Result<(Vec2, bool), String> {
        let fixed = |value: f32| (f64::from(value) * FIXED_PER_METRE).round() as i32;
        let angle = usize::from(heading & 0x7ff);
        let x = fixed(from.x)
            .wrapping_add(pc_collision_math::sin(&self.executable, angle)?.wrapping_mul(0x100));
        let z = fixed(from.y)
            .wrapping_sub(pc_collision_math::cos(&self.executable, angle)?.wrapping_mul(0x100));
        let blocked = pc_point_probe::probe_point(&self.executable, x, z, &active.shapes)?
            .hit_index
            .is_some();
        Ok((
            Vec2::new(
                (f64::from(x) / FIXED_PER_METRE) as f32,
                (f64::from(z) / FIXED_PER_METRE) as f32,
            ),
            blocked,
        ))
    }

    /// `0042a320` tests a point 128 source units to one side of the suit.
    /// Form the probe in the source's fixed coordinates so an obstacle edge
    /// cannot move by a map unit through float trigonometry.
    pub fn sidestep_blocked(
        &self,
        from: Vec2,
        heading: u16,
        side: SidestepSide,
        active: &ActiveCollision,
    ) -> Result<bool, String> {
        let fixed = |value: f32| (f64::from(value) * FIXED_PER_METRE).round() as i32;
        let angle = usize::from(heading.wrapping_add(0x200) & 0x7ff);
        let sine = pc_collision_math::sin(&self.executable, angle)? * 0x100;
        let cosine = pc_collision_math::cos(&self.executable, angle)? * 0x100;
        let (x, z) = match side {
            SidestepSide::Left => (
                fixed(from.x).wrapping_add(sine),
                fixed(from.y).wrapping_sub(cosine),
            ),
            SidestepSide::Right => (
                fixed(from.x).wrapping_sub(sine),
                fixed(from.y).wrapping_add(cosine),
            ),
        };
        Ok(
            pc_point_probe::probe_point(&self.executable, x, z, &active.shapes)?
                .hit_index
                .is_some(),
        )
    }
}







#[path = "collision_checkpoint.rs"]
mod checkpoint;
