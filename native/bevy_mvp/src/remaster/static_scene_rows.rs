//! Sparse mutable static rows. Immutable initializer data may describe all
//! rows, but mutable cells exist ONLY for slots without another actual owner.
use super::scene_update_order::{SceneOwner, SceneSlot, SceneUpdateOrder};
use crate::stage_catalog::StageId;
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_ordered_stage_map::ObjectOrigin,
    pc_scene_static_initializer::SourceSceneObject,
};
use std::{collections::BTreeMap, sync::Arc};
#[derive(Resource, Clone, Debug)]
pub(crate) struct StaticSceneRows {
    stage: StageId,
    initial: Arc<[SourceSceneObject]>,
    origins: Arc<[ObjectOrigin]>,
    rows: BTreeMap<SceneSlot, SourceSceneObject>,
}
impl StaticSceneRows {
    ///Actual immutable ordered initializer input; only unclaimed cells become
    ///mutable sparse owners at the fresh-layout command barrier.
    pub(crate) fn from_initialized(stage:&StageId,initial:&fighting_force_pc_core::pc_ordered_stage_map::OrderedMapInit)->Result<Self,String>{
        if initial.objects.len()!=initial.origins.len(){return Err("sparse ordered initializer/provenance lengths differ".into())}
        Ok(Self{stage:stage.clone(),initial:initial.objects.clone().into(),origins:initial.origins.clone().into(),rows:BTreeMap::new()})
    }
    pub(crate) fn from_stage11(repository: &AssetRepository, exe: &[u8]) -> Result<Self, String> {
        let packet = repository.read_record("STAGE11.WAD", "STG11.MPD")?;
        let mpd = &packet.region[..packet.declared_len];
        let initial = fighting_force_pc_core::pc_stage11_scene_origins::initialized_rows(exe, mpd)?;
        let origins = fighting_force_pc_core::pc_stage11_scene_origins::load(exe, mpd)?;
        if initial.len() != origins.len() {
            return Err("static initializer rows/provenance differ".into());
        }
        Ok(Self {
            stage: StageId::parse("11")?,
            initial: initial.into(),
            origins: origins.into(),
            rows: BTreeMap::new(),
        })
    }
    pub(crate) fn initial_row(&self, slot: usize) -> Option<&SourceSceneObject> {
        self.initial.get(slot)
    }
    pub(crate) fn stage(&self) -> &StageId {
        &self.stage
    }
    pub(crate) fn row(&self, slot: usize) -> Option<&SourceSceneObject> {
        self.rows
            .iter()
            .find(|(key, _)| key.index() == slot)
            .map(|(_, row)| row)
    }
    pub(crate) fn row_mut(&mut self, slot: usize) -> Option<&mut SourceSceneObject> {
        self.rows
            .iter_mut()
            .find(|(key, _)| key.index() == slot)
            .map(|(_, row)| row)
    }
    pub(crate) fn origin(&self, slot: usize) -> Option<ObjectOrigin> {
        self.rows
            .keys()
            .find(|key| key.index() == slot)
            .and_then(|_| self.origins.get(slot).copied())
    }
    pub(crate) fn rows(&self) -> impl Iterator<Item = (usize, &SourceSceneObject)> {
        self.rows.iter().map(|(slot, row)| (slot.index(), row))
    }
    ///Run AFTER all actual Props/following/sequence registrations. Validation
    ///precedes both row installation and index mutation. Never use on quickload.
    pub(crate) fn reset_and_claim(&mut self, order: &mut SceneUpdateOrder) -> Result<(), String> {
        if order.stage() != &self.stage {
            return Err("sparse scene initializer belongs to another stage".into());
        }
        let mut rows = BTreeMap::new();
        let mut bindings = Vec::new();
        for (slot, origin) in self.origins.iter().enumerate() {
            let id = order.slot(slot)?;
            if order.initialized_origin(id)? != *origin {
                return Err("sparse scene source identity differs from actual order".into());
            }
            match order.binding(slot)?.owner {
                None | Some(SceneOwner::StaticRow { .. }) => {
                    rows.insert(id, self.initial[slot]);
                    bindings.push((id, SceneOwner::StaticRow { row: id }));
                }
                Some(_) => {}
            }
        }
        order.bind_batch(bindings)?;
        self.rows = rows;
        Ok(())
    }
    ///Restore validates scalar ownership without remapping or copying Props.
    pub(crate) fn validate(&self, order: &SceneUpdateOrder) -> Result<(), String> {
        if order.stage() != &self.stage {
            return Err("restored sparse scene stage differs".into());
        }
        for binding in order.bindings() {
            if let Some(SceneOwner::StaticRow { row }) = binding.owner {
                if row != binding.slot
                    || !self.rows.contains_key(&row)
                    || self.origins.get(row.index()).copied()
                        != Some(order.initialized_origin(row)?)
                {
                    return Err("restored sparse scene binding differs from actual cells".into());
                }
            }
        }
        for slot in self.rows.keys() {
            if order.owner(*slot)? != (SceneOwner::StaticRow { row: *slot }) {
                return Err("sparse scene cell duplicates another actual owner".into());
            }
        }
        Ok(())
    }
}
///begin_stage queues this once after actual Prop spawn registrations. The
///closure runs at the real command barrier; it never invents Entity mappings.
pub(crate) fn queue_claim_after_props(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        if !world.contains_resource::<StaticSceneRows>() {
            return;
        }
        if let Err(error) = install_after_props(world) {
            error!("cannot install canonical sparse scene rows: {error}");
        }
    });
}
pub(crate) fn install_after_props(world: &mut World) -> Result<(), String> {
    //A rail's existing model map is an actual owner, not decoration reset data.
    let bindings = {
        let collision = world
            .get_resource::<crate::world_collision::WorldCollision>()
            .ok_or("sparse rail collision identities absent")?;
        let order = world
            .get_resource::<SceneUpdateOrder>()
            .ok_or("sparse scene order absent")?;
        let mut bindings = Vec::new();
        for region in collision.extraction_regions() {
            world.get_resource::<super::rail_weapon::ExtractedRails>().ok_or("actual extraction region lacks its existing rail model owner")?;
            let index=region.source_scene_slot;
            if collision.linked_scene_slot(region.map_record)!=Some(index){return Err("rail region/source SceneSlot differs".into())}
            let slot = order.slot(index)?;
            if order.initialized_origin(slot)?.mpd_offset != region.source_mpd_offset {
                return Err("rail region/source scene provenance differs".into());
            }
            bindings.push((
                slot,
                SceneOwner::ExtractedRail {
                    row: slot,
                },
            ));
        }
        bindings
    };
    world.resource_scope(|world, mut rows: Mut<StaticSceneRows>| {
        world.resource_scope(|world,mut order:Mut<SceneUpdateOrder>|{
        //Validate the sparse initializer BEFORE claiming existing rail references.
        if order.stage() != rows.stage() {
            return Err("sparse scene stage identity differs".into());
        }
        for (slot, origin) in rows.origins.iter().enumerate() {
            if order.initialized_origin(order.slot(slot)?)? != *origin {
                return Err("sparse initializer provenance differs".into());
            }
        }
        order.bind_batch(bindings)?;
        if let Some(controls)=world.get_resource::<super::actor_environment_suffix::EnvironmentControls>(){controls.bind_scene_owners(&mut order)?;}
        if let Some(objects)=world.get_resource::<crate::scripted_object_runtime::SequenceObjects>(){objects.bind_remaining_scene_owners(&mut order)?;}
        rows.reset_and_claim(&mut order)
        })
    })
}
///Only actual joined pure callbacks. Unknown live model changes fail rather
///than inherit the initializer's once-null callback classification.
pub(crate) fn validate_callback(model: i32) -> Result<(), String> {
    if model < 0 {
        return Err("negative static scene model is outside source callback table".into());
    }
    if super::background_scene_motion::callback(model)?.is_some(){return Ok(())}
    match fighting_force_pc_core::pc_item_update_registry::callback_address(model)? {
        None | Some(0x44e1b0 | 0x40bd30 | 0x40bab0 | 0x40e010 | 0x40b320 | 0x41d3a0 | 0x41d400) => Ok(()),
        Some(callback) => Err(format!(
            "sparse scene callback{callback:08x} has no joined live row service"
        )),
    }
}
pub(crate) fn advance_world_slot(world: &mut World, slot: usize) -> Result<(), String> {
    let model = world
        .resource::<StaticSceneRows>()
        .row(slot)
        .ok_or("sparse scene slot absent")?
        .model_id;
    validate_callback(model)?;
    if fighting_force_pc_core::pc_item_update_registry::callback_address(model)?==Some(0x40b320){return super::stage15_helicopter::advance(world,slot)}
    if matches!(fighting_force_pc_core::pc_item_update_registry::callback_address(model)?,Some(0x41d3a0|0x41d400)){return super::stage22_demolition_control::advance_emitter(world,slot)}
    if fighting_force_pc_core::pc_item_update_registry::callback_address(model)?==Some(0x40bab0){
        let mut rows=world.resource_mut::<StaticSceneRows>();let row=rows.row_mut(slot).ok_or("panel sparse cell disappeared")?;
        return super::prop_update_service::canonical_panel_shake(row);
    }
    if fighting_force_pc_core::pc_item_update_registry::callback_address(model)?==Some(0x40e010){return super::office_exit_door::advance(world,slot)}
    if super::background_scene_motion::callback(model)?.is_some(){
        let tick=world.resource::<super::StageRun>().ticks.wrapping_add(1)as i32;
        let exe=world.resource::<crate::world_collision::WorldCollision>().executable_handle();
        let mut rows=world.resource_mut::<StaticSceneRows>();let row=rows.row_mut(slot).ok_or("background sparse cell disappeared")?;
        return super::background_scene_motion::advance(row,tick,&exe);
    }
    if fighting_force_pc_core::pc_item_update_registry::callback_address(model)? == Some(0x40bd30) {
        let exe = world
            .resource::<crate::world_collision::WorldCollision>()
            .executable_handle();
        let mut rows = world.resource_mut::<StaticSceneRows>();
        let row = rows.row_mut(slot).ok_or("sparse callback cell vanished")?;
        super::prop_update_service::canonical_sway(row, &exe)?;
    }
    Ok(())
}
#[path = "static_scene_row_visual.rs"]
pub(crate) mod visual;




#[path="static_rows_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::StaticRowsSnapshot;
