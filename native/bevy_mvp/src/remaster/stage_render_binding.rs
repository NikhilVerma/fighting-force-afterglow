//! Disposable stage projections. CPU content and canonical gameplay owners are
//! installed by the entry transaction; this module owns only render allocations.
use bevy::{prelude::*, ecs::system::RunSystemOnce};
use crate::{stage_visual::StageVisualAssets,stage_scene_visual::StageSceneAssets};

#[derive(Component)]
pub(crate) struct StageRenderEntity;
///Mesh/material attachment on a gameplay entity; the entity is never retired here.
#[derive(Component)]
pub(crate) struct StageRenderAttachment;

#[derive(Resource,Default)]
pub(crate) struct StageRenderAllocations{
    meshes:Vec<Handle<Mesh>>,materials:Vec<Handle<StandardMaterial>>,images:Vec<Handle<Image>>,
    art: crate::modern_texture_atlas::Bindings,
}
impl StageRenderAllocations{
    pub(crate) fn art(&mut self,handle:&Handle<Image>,patches:&[crate::modern_texture_atlas::texture_pack::Patch]){
        self.art.register(handle, patches);
    }
    pub(crate) fn mesh(&mut self,assets:&mut Assets<Mesh>,value:Mesh)->Handle<Mesh>{let h=assets.add(value);self.meshes.push(h.clone());h}
    pub(crate) fn material(&mut self,assets:&mut Assets<StandardMaterial>,value:StandardMaterial)->Handle<StandardMaterial>{let h=assets.add(value);self.materials.push(h.clone());h}
    pub(crate) fn image(&mut self,assets:&mut Assets<Image>,value:Image)->Handle<Image>{let h=assets.add(value);self.images.push(h.clone());h}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Family{Stage11,Scene}
#[derive(Resource,Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct StageRenderBinding{pub revision:[u8;32],pub topology:[u8;32]}
///Prepared against the incoming CPU scene, rather than the outgoing World scene.
///No GPU handles or copied gameplay owners are captured in this plan.
pub(crate) struct PreparedStageRender{family:Option<Family>,revision:[u8;32],topology:[u8;32],headless:bool}
impl PreparedStageRender{
    pub(crate) fn prepare(world:&World,revision:[u8;32],stage11:Option<&StageVisualAssets>,scene:Option<&StageSceneAssets>)->Result<Self,String>{
        let(family,topology)=match(stage11,scene){
            (Some(art),None)=>{art.validate_render_data()?;(Some(Family::Stage11),art.render_topology())},
            (None,Some(art))=>{art.validate_render_data()?;(Some(Family::Scene),art.render_topology())},
            (None,None)=>(None,[0;32]),
            (Some(_),Some(_))=>return Err("stage render entry has two scenery owners".into()),
        };
        let stores=[world.contains_resource::<Assets<Mesh>>(),world.contains_resource::<Assets<StandardMaterial>>(),world.contains_resource::<Assets<Image>>()];
        let headless=stores.iter().all(|v|!*v);
        if !headless&&(!stores.iter().all(|v|*v)||!world.contains_resource::<crate::remaster_rendering::RemasterSurfaceRegistry>()){
            return Err("stage renderer requires Mesh, StandardMaterial, Image stores and surface registry together".into());
        }
        Ok(Self{family,revision,topology,headless})
    }
    pub(crate) fn prepare_for_entry(world:&World,revision:[u8;32],stage11:Option<&StageVisualAssets>,scene:Option<&StageSceneAssets>,collision:&crate::world_collision::WorldCollision,subway:Option<&crate::stage41_host::Stage41Host>)->Result<Self,String>{
        let plan=Self::prepare(world,revision,stage11,scene)?;
        if !plan.headless{if let Some(scene)=scene{scene.validate_runtime_bindings(collision,subway)?;}}
        Ok(plan)
    }
    ///Call after the incoming canonical scene/Prop owners have been installed or
    ///restored. Always rebuild: identical source bytes can have a different recipe.
    pub(crate) fn apply(self,world:&mut World)->Result<(),String>{
        self.admit(world,world)?.publish(world); Ok(())
    }
    ///Final canonical-domain validation, using only the live backend's stores.
    ///The caller must publish this exact staged domain before publishing views.
    pub(crate) fn admit(self,backend:&World,domain:&World)->Result<AdmittedStageRender,String>{
        let current=Self::prepare(backend,self.revision,domain.get_resource::<StageVisualAssets>(),domain.get_resource::<StageSceneAssets>())?;
        if(current.family,current.topology,current.headless)!=(self.family,self.topology,self.headless){return Err("prepared stage render content differs from final saved domain".into())}
        if !self.headless{
            match self.family{
                Some(Family::Stage11)=>crate::stage_visual::validate_render_world(domain)?,
                Some(Family::Scene)=>crate::stage_scene_visual::validate_render_world(domain)?,
                None=>{},
            }
            //All nonoptional SystemParams of setup/attachment functions:
            //scenery+blueprint+collision above; stores+registry in prepare.
            //Stage21MeshHandles and StageRenderAllocations are initialized by
            //publish itself. All remaining domain resources are Option<Res>.
        }
        Ok(AdmittedStageRender(self))
    }
}
pub(crate) type BorrowedStageModels=std::collections::HashMap<i32,(Handle<Mesh>,Handle<StandardMaterial>)>;
pub(crate) struct AdmittedStageRender(PreparedStageRender);
impl AdmittedStageRender{
    pub(crate) fn supports_effect_borrowing(&self)->bool{self.0.headless||self.0.family.is_some()}
    pub(crate) fn publish(self,world:&mut World)->BorrowedStageModels{
        let plan=self.0;
        let borrowed=if !plan.headless{
            release(world);
            world.init_resource::<StageRenderAllocations>();
            match plan.family{
                Some(Family::Stage11)=>{
                    world.run_system_once(crate::stage_visual::setup_static_models).expect("admitted stage11 render SystemParams retained during exclusive commit");
                    crate::stage_visual::rebuild_live_attachments(world).expect("stage11 setup publishes attachment cache before admitted attachment systems");
                },
                Some(Family::Scene)=>{
                    crate::stage_scene_visual::init_render_cache(world);
                    world.run_system_once(crate::stage_scene_visual::setup_stage_scene).expect("admitted scene render SystemParams retained during exclusive commit");
                    world.run_system_once(crate::stage72_environment_visual::spawn).expect("lift projection only has query/optional-resource SystemParams");
                },
                None=>{},
            }
            world.flush();
            if plan.family.is_some(){world.resource::<crate::stage_visual::item_visual::ItemMeshHandles>().0.clone()}else{BorrowedStageModels::new()}
        }else{BorrowedStageModels::new()};
        world.insert_resource(StageRenderBinding{revision:plan.revision,topology:plan.topology});
        borrowed
    }
}

fn release(world:&mut World){
    world.flush();
    //Explicit view ownership, not all Mesh3d entities. Actor/effect views survive.
    let views:Vec<_>=world.query_filtered::<Entity,With<StageRenderEntity>>().iter(world).collect();
    for entity in views{if let Ok(entity)=world.get_entity_mut(entity){entity.despawn();}}
    let attachments:Vec<_>=world.query_filtered::<Entity,With<StageRenderAttachment>>().iter(world).collect();
    for entity in attachments{if let Ok(mut entity)=world.get_entity_mut(entity){entity.remove::<(StageRenderAttachment,Mesh3d,MeshMaterial3d<StandardMaterial>)>();}}
    crate::stage_visual::release_render_cache(world);
    crate::stage_scene_visual::release_render_cache(world);
    world.remove_resource::<crate::stage_visual::item_visual::ItemMeshHandles>();
    if let Some(old)=world.remove_resource::<StageRenderAllocations>(){
        for material in &old.materials{world.resource_mut::<crate::remaster_rendering::RemasterSurfaceRegistry>().unregister(material);}
        for mesh in old.meshes{world.resource_mut::<Assets<Mesh>>().remove(mesh.id());}
        for material in old.materials{world.resource_mut::<Assets<StandardMaterial>>().remove(material.id());}
        for image in old.images{world.resource_mut::<Assets<Image>>().remove(image.id());}
    }
    world.flush();
}


///One shared presentation registration for both scenery families. Function-type
///ordering (character smoothing -> held items) must identify exactly one system.
#[derive(SystemSet,Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub(crate) struct StageSurfaceProjection;
fn apply_scene_finish(
    settings: Option<Res<crate::remaster_rendering::RemasterRenderingSettings>>,
    owned: Option<ResMut<StageRenderAllocations>>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let (Some(settings), Some(mut owned), Some(mut images)) = (settings, owned, images) else { return };
    owned.art.apply(&mut images, &settings, "scene");
}

pub(crate) struct SharedStageViewsPlugin;
impl Plugin for SharedStageViewsPlugin{
    fn build(&self,app:&mut App){
        app.add_systems(PostUpdate, (apply_scene_finish, crate::terrain_binding::terrain_finish::apply)
            .in_set(crate::remaster_rendering::SurfacePass::Albedo));
        app.add_systems(Update,(
            (crate::stage_visual::item_visual::attach_ground_items,
                crate::stage_visual::item_visual::sync_ground_items).chain(),
            crate::stage_visual::held_visual::sync_held_models.after(crate::character_visual::animate_characters),
            crate::game::parked_wheels::visual::sync.after(StageSurfaceProjection),
            crate::game::vehicle_body_pair::visual::sync.after(StageSurfaceProjection),
        ).run_if(ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<crate::stage_visual::item_visual::ItemMeshHandles>));
    }
}

///Ordinary projection is dormant while a native finale owns the output.
///Includes pending publication before FinaleHost exists; never gates canonical
///simulation or the terminal score UI.
pub(crate) fn ordinary_projection_active(world:&World)->bool{
    if crate::finale_host::active(world)||crate::finale_host::checkpoint_capture_ready(world).is_err(){return false;}
    //Read-only scene preparation has no live ownership. An accepted campaign
    //scene suspends every ordinary variable-update projection until the final
    //baseline is committed; its incoming RenderCommit may then bind normally.
    if crate::campaign_scene_host::owns_projection(world)||crate::stage_entry::checkpoint_capture_ready(world).is_err(){return false;}
    //Cancellation alone cannot reactivate a retained outgoing generation over
    //different restored simulation. Only a matching admitted ordinary rebind can.
    match(world.get_resource::<StageRenderBinding>(),world.get_resource::<crate::stage_entry::LoadedStageEntry>()){
        (Some(binding),Some(loaded))=>binding.revision==loaded.presentation_revision(),
        _=>true, //CPU-only/no-stage diagnostic consumers have no GPU generation.
    }
}
