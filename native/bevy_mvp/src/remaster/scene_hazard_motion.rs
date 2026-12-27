//! 00420D90 on the canonical scene pool (shared by chairs in multiple stages).
//! No Hazard copy is committed after a nested callback: every post-contact
//! field read comes back from the original row.
use fighting_force_pc_core::{pc_collision::{RuntimeGeometry,RuntimeShape},pc_collision_math,pc_object_collision::{self,InitializedCollisionPlacement,ObjectGeometry},pc_scene_static_initializer::SourceSceneObject};
use crate::{world_collision::WorldCollision,stage_flow::StageRun};

/// Must execute the real synchronous 00439440/004391C0 chain using actual
/// actors, histories, pair/mount owners, and this same scene/map pool.
/// Returning an error retains all earlier real writes; no rollback is done.
pub(crate) trait HazardContacts {
    fn damage(&mut self,rows:&mut[SourceSceneObject],collision:&mut WorldCollision,run:&mut StageRun,
        owner:i16,point:[i32;4],model:i32)->Result<(),String>;
    /// Current Prop-owned gate override, if this physical record has a Prop.
    /// Canonical scene-only rows use the actual WorldCollision gate instead.
    fn prop_gate(&self,order:usize)->Option<i8>;
    fn runtime_shape(&self,rows:&[SourceSceneObject],collision:&WorldCollision,run:&StageRun,record:usize)->Result<RuntimeShape,String>;
}

/// Loaded stage models and actual initialized registry. Rebuilds use MOD
/// vertices plus executable definitions, never guessed chair dimensions.
pub(crate) struct HazardModels<'a>{
    pub executable:&'a[u8],pub models_wad:&'a[u8],
    pub registry:&'a fighting_force_pc_core::pc_registered_model_lookup::RegisteredModels,
}

pub(crate) fn advance(rows:&mut[SourceSceneObject],slot:usize,collision:&mut WorldCollision,
    run:&mut StageRun,models:&HazardModels<'_>,contacts:&mut impl HazardContacts)->Result<(),String>{
    let row=rows.get(slot).ok_or("moving scene object slot absent")?;
    // Original searches the FIRST exact object identity, not a model/origin match.
    let Some(record)=(0..collision.source_collision_count()).find(|&r|collision.linked_scene_slot(r)==Some(slot)) else{return Ok(())};
    if row.initializer.at_18<=0{return Ok(())}
    let (x0,z0)=match collision.region_geometry(record)?{
        RuntimeGeometry::Rectangle{min_x,min_z,..}=>(min_x as i16,min_z as i16),
        _=>return Err("420D90 linked row is not an original axis-aligned rectangle".into()),
    };
    let dx=(row.position.x>>16).wrapping_sub(i32::from(x0));let dz=(row.position.z>>16).wrapping_sub(i32::from(z0));
    let square=dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz));
    if square<0{return Err("420D90 negative radius square has no established native conversion".into())}
    let diameter=((square as f64).sqrt() as i32).wrapping_mul(2);
    let heading=travel_heading(row)?;
    let point=[row.position.x.wrapping_add(pc_collision_math::sin(models.executable,heading)?.wrapping_mul(diameter)),row.position.y,
        row.position.z.wrapping_sub(pc_collision_math::cos(models.executable,heading)?.wrapping_mul(diameter)),1];
    let (owner,model)=(row.initializer.at_1c,row.model_id);
    contacts.damage(rows,collision,run,owner,point,model)?;
    // Fresh live shapes AFTER nested damage/object callbacks. No callbacks occur
    // inside 437480, so this one scan does not retain a stale cross-callback set.
    let mut shapes=Vec::<RuntimeShape>::with_capacity(collision.source_collision_count());
    for r in 0..collision.source_collision_count(){
        shapes.push(contacts.runtime_shape(rows,collision,run,r)?);
    }
    let probe=fighting_force_pc_core::pc_point_probe::probe_point(models.executable,point[0],point[2],&shapes)?;
    if let Some(face)=probe.oriented_face{run.last_object_contact_side=i32::from(face);}
    if probe.hit_index.is_some_and(|other|other!=record){rows[slot].initializer.at_18=0;return Ok(())}
    let row=&mut rows[slot];let heading=travel_heading(row)?;let speed=row.initializer.at_18;
    row.orientation.yaw=row.orientation.yaw.wrapping_add(row.initializer.at_16 as u16);
    row.position.x=row.position.x.wrapping_add(pc_collision_math::sin(models.executable,heading)?.wrapping_mul(i32::from(speed)));
    row.position.z=row.position.z.wrapping_sub(pc_collision_math::cos(models.executable,heading)?.wrapping_mul(i32::from(speed)));
    row.initializer.at_18=speed.wrapping_sub(1);
    let (x,z)=((row.position.x>>16)as i16,(row.position.z>>16)as i16);
    // 418CC0 may select a different definition after a synchronous callback.
    let profiles=pc_object_collision::initialized_object_collisions(models.executable,models.models_wad,
        [InitializedCollisionPlacement{source_mpd_offset:slot,model_id:i16::try_from(row.model_id).map_err(|_|"moving scene model exceeds PC short")?,
            x_fixed:i32::from(x)<<16,z_fixed:i32::from(z)<<16,heading_u16:row.orientation.yaw}],|id|models.registry.record(id))?;
    if profiles.len()!=1{return Err("420D90 requires one proven in-place collision definition".into())}
    let profile=&profiles[0];let ObjectGeometry::Rectangle{min_x,max_x,min_z,max_z}=profile.geometry else{return Err("420D90 rebuild changed to an unsupported oriented definition".into())};
    collision.replace_record_rectangle(record,[min_x as i16,max_x as i16,min_z as i16,max_z as i16],i16::from(profile.collision_code))?;
    collision.set_point_probe_selector(record,i16::from(profile.callback_index))?;
    if let Some(order)=collision.object_order_for_record(record){
        if contacts.prop_gate(order).is_some(){return Err("moving canonical scene collider has a competing Prop counter owner".into())}
        collision.set_unrepresented_object_counter(record,i16::from(profile.initial_hits)-1)?;
    }else{collision.set_map_counter(record,i16::from(profile.initial_hits)-1)?;}
    Ok(())
}
fn travel_heading(row:&SourceSceneObject)->Result<usize,String>{
    usize::try_from(row.initializer.at_20 as i16).ok().filter(|i|*i<2048).ok_or("420D90 travel heading outside actual 11-bit table".into())
}

#[derive(Clone)]
pub(crate) struct SceneHazardAssets{
    executable:std::sync::Arc<[u8]>,models:std::sync::Arc<[u8]>,
    registry:std::sync::Arc<fighting_force_pc_core::pc_registered_model_lookup::RegisteredModels>,
}
impl SceneHazardAssets{
    pub(crate) fn from_loaded(executable:std::sync::Arc<[u8]>,models:std::sync::Arc<[u8]>,
        registry:std::sync::Arc<fighting_force_pc_core::pc_registered_model_lookup::RegisteredModels>)->Self{
        Self{executable,models,registry}
    }
    pub(crate) fn collision_at(&self,model:i32,origin:usize,position:crate::world_collision::FixedPoint,heading:u16)->Result<pc_object_collision::ObjectCollision,String>{
        pc_object_collision::initialized_object_collisions(&self.executable,&self.models,
            [InitializedCollisionPlacement{source_mpd_offset:origin,model_id:i16::try_from(model).map_err(|_|"scene model exceeds source short")?,
                x_fixed:position.x,z_fixed:position.z,heading_u16:heading}],|id|self.registry.record(id))?
            .into_iter().next().ok_or("scene rebuild has no actual collision definition".into())
    }
}
/// Concrete ordered-driver entry for ONE real scene slot. This is deliberately
/// not a separately scheduled whole-pool system: caller43B000 owns row order.
/// All deferred structural updates publish before the next slot, even on error.
pub(crate) fn advance_world_slot(world:&mut bevy::prelude::World,slot:usize)->Result<(),String>{
    use bevy::{prelude::*,ecs::system::SystemState};
    use super::{scene_area_contact::{SceneAreaContact,Services,HazardActorServices},*};
    use crate::scripted_object_runtime::SequenceObjects;
    let scene = world.get_resource::<SequenceObjects>().ok_or("missing active scene")?;
    let row = scene.ordered_row(slot).ok_or("scene hazard slot absent")?;
    if fighting_force_pc_core::pc_item_update_registry::callback_address(row.model_id)?!=Some(0x420d90){return Err("scene hazard entry requires actual420D90 registry binding".into())}
    // Source performs no services for nonpositive speed. Preserve this real
    // authored path without requiring irrelevant actor or renderer resources.
    if row.initializer.at_18<=0{return Ok(())}
    // 0043B194 dispatches from the live pool. Keep the collision data attached
    // to that same stage, even when a hit activates a previously idle chair.
    let assets = scene.shared_scene_assets().ok_or("scene motion model data missing")?;
    let mut state:SystemState<(SceneAreaContact,ResMut<WorldCollision>,ResMut<StageRun>,
        Res<CharacterAssets>,Res<CameraHeading>,Res<StageBlueprint>,Res<DevStart>,ResMut<WorldItems>,
        ResMut<WorldEffects>,ResMut<CombatDirector>,ResMut<SoundCueQueue>,Commands)>=SystemState::new(world);
    let result=world.resource_scope(|world,mut objects:Mut<SequenceObjects>|{
        let(mut actors,mut collision,mut run,art,camera,stage,dev,mut items,mut effects,mut combat,mut sounds,mut commands)=
            state.get_mut(world).map_err(|e|format!("scene hazard actual services unavailable: {e}"))?;
        let mut pending_deaths=std::collections::HashMap::new();
        let retained_truck_slot=objects.initial().army_truck_slot;
        let mut services=Services{art:&art,camera:&camera,stage:&stage,items:&mut items,effects:&mut effects,
            combat:&mut combat,sounds:&mut sounds,commands:&mut commands,god_mode:dev.god_mode,retained_truck_slot,pending_deaths:&mut pending_deaths};
        let mut host=HazardActorServices{actors:&mut actors,services:&mut services};
        advance(objects.ordered_rows_mut(),slot,&mut collision,&mut run,
            &HazardModels{executable:&assets.executable,models_wad:&assets.models,registry:&assets.registry},&mut host)
    });
    state.apply(world);
    result
}


