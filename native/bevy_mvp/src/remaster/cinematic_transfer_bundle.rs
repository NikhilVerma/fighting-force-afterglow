//!Named projection-owner bundle extracted after actual saved-frame publication
//!succeeds in a disposable CPU World. No simulation state is transferred here.
use super::*;
use super::transfer_assets::{CachedCinematicAssets,AdmittedCinematicAssets,CinematicEntityMap};
use super::transfer_entities::CachedCinematicEntities;
use std::collections::{HashMap,HashSet};
struct BorrowedOutput {
    live:Entity,order:isize,viewport:Option<(UVec2,UVec2,std::ops::Range<f32>)>,target:Option<bevy::camera::NormalizedRenderTarget>,
}
fn output_viewport(camera:&Camera)->Option<(UVec2,UVec2,std::ops::Range<f32>)>{camera.viewport.as_ref().map(|v|(v.physical_position,v.physical_size,v.depth.clone()))}
fn primary_window(world:&World)->Option<Entity>{let windows=world.iter_entities().filter(|e|e.contains::<bevy::window::PrimaryWindow>()).map(|e|e.id()).collect::<Vec<_>>();match windows.as_slice(){[window]=>Some(*window),_=>None}}
fn output_target(world:&World,entity:Entity,primary:Option<Entity>)->Option<bevy::camera::NormalizedRenderTarget>{world.get::<bevy::camera::RenderTarget>(entity).cloned().unwrap_or_default().normalize(primary)}
pub(crate) struct CachedNativeProjection {
    assets:CachedCinematicAssets,entities:CachedCinematicEntities,
    models:cinematic_visual::DetachedCinematicModels,
    actors:Option<crate::cinematic_actor_visual::DetachedCinematicActors>,
    environment:cinematic_environment::DetachedCinematicEnvironment,
    sprites:Option<cinematic_sprite_visual::DetachedCinematicSprites>,
    newspaper:Option<crate::newspaper_presentation::DetachedNewspaperPresentation>,
    isolation:cinematic_view_isolation::DetachedCinematicIsolation,
    view:NativeViewState,borrowed:HashMap<Entity,Entity>,outputs:Vec<BorrowedOutput>,layers:RenderLayers,
}
pub(crate) struct AdmittedNativeProjection {
    assets:AdmittedCinematicAssets,entities:CachedCinematicEntities,
    models:cinematic_visual::DetachedCinematicModels,
    actors:Option<crate::cinematic_actor_visual::DetachedCinematicActors>,
    environment:cinematic_environment::DetachedCinematicEnvironment,
    sprites:Option<cinematic_sprite_visual::DetachedCinematicSprites>,
    newspaper:Option<crate::newspaper_presentation::DetachedNewspaperPresentation>,
    isolation:cinematic_view_isolation::DetachedCinematicIsolation,
    view:NativeViewState,borrowed:HashMap<Entity,Entity>,
}
impl CachedNativeProjection {
    pub(crate) fn take(scratch:&mut World,view:NativeViewState,borrowed:HashMap<Entity,Entity>,live:&World)->Result<Self,String>{
        if view.camera.is_none()||!view.models||!view.environment||!view.isolation{return Err("scratch native activation incomplete".into());}
        let layers=scratch.get::<RenderLayers>(view.camera.unwrap()).cloned().ok_or("scratch cinematic private layers absent")?;
        let assets=CachedCinematicAssets::capture(scratch)?;
        let models=cinematic_visual::DetachedCinematicModels::take(scratch,&assets)?;
        let actors=crate::cinematic_actor_visual::DetachedCinematicActors::take(scratch,&assets)?;
        let requires_actors=matches!(view.kind,Some(NativeSceneId::Campaign(crate::campaign_scene_assets::CampaignScene::Introduction)));
        if requires_actors!=actors.is_some(){return Err("scratch scene selected-actor GPU ownership mismatch".into());}
        let environment=cinematic_environment::DetachedCinematicEnvironment::take(scratch,&assets)?;
        let sprites=cinematic_sprite_visual::DetachedCinematicSprites::take(scratch,&assets)?;
        let newspaper=crate::newspaper_presentation::DetachedNewspaperPresentation::take(scratch)?;
        let isolation=cinematic_view_isolation::DetachedCinematicIsolation::take(scratch)?;
        if Some(isolation.main())!=view.camera{return Err("scratch isolation/view camera identity mismatch".into());}
        if view.sprites!=sprites.is_some(){return Err("scratch sprite owner/view mismatch".into());}
        let mut owned=models.entities().chain(environment.entities()).collect::<HashSet<_>>();
        owned.insert(view.camera.unwrap());owned.insert(isolation.main());
        if let Some(actors)=&actors{owned.extend(actors.entities());}
        if let Some(s)=&sprites{owned.insert(s.camera());}if let Some(p)=&newspaper{owned.extend(p.entities());}
        if owned.iter().any(|id|borrowed.contains_key(id)){return Err("scratch owned projection aliases a borrowed gameplay owner".into());}
        if isolation.borrowed().any(|id|!borrowed.contains_key(&id)){return Err("scratch isolation has an unmapped borrow".into());}
        if borrowed.values().copied().collect::<HashSet<_>>().len()!=borrowed.len(){return Err("scratch borrows alias live destinations".into());}
        let mut outputs=Vec::new();
        let primary=primary_window(live);
        for (&mirror,&destination) in &borrowed {if let Some(camera)=scratch.get::<Camera>(mirror){outputs.push(BorrowedOutput{live:destination,order:camera.order,viewport:output_viewport(camera),target:output_target(scratch,mirror,primary)});}}
        if outputs.iter().any(|output|output.target.is_none()){return Err("scratch borrowed render output has no valid target".into());}
        let entities=CachedCinematicEntities::capture(scratch,owned,&assets)?;
        if view.terrain_lease.as_ref().is_some_and(|lease|!entities.contains(lease.owned_entity())){return Err("scratch terrain lease has no owned projection entity".into());}
        Ok(Self{assets,entities,models,actors,environment,sprites,newspaper,isolation,view,borrowed,outputs,layers})
    }
    pub(crate) fn admit(self,live:&World)->Result<AdmittedNativeProjection,String>{
        for entity in live.iter_entities(){
            if (entity.contains::<Mesh3d>()||entity.contains::<Mesh2d>())&&entity.get::<RenderLayers>().cloned().unwrap_or_default().intersects(&self.layers)
                &&!cinematic_visual::owns_projection_entity(live,entity.id())&&!cinematic_environment::owns_projection_entity(live,entity.id())&&!crate::cinematic_actor_visual::owns_projection_entity(live,entity.id()) {
                return Err("incoming cinematic private layers contain foreign live geometry".into());
            }
        }
        self.isolation.validate_live_borrows(live,&self.borrowed)?;
        for output in &self.outputs {
            let camera=live.get::<Camera>(output.live).ok_or("cinematic borrowed output camera disappeared")?;
            if let bevy::camera::RenderTarget::Window(window)=live.get::<bevy::camera::RenderTarget>(output.live).cloned().unwrap_or_default(){
                let window=match window{bevy::window::WindowRef::Primary=>primary_window(live),bevy::window::WindowRef::Entity(entity)=>Some(entity)};
                if !window.is_some_and(|entity|live.get::<Window>(entity).is_some()){return Err("borrowed cinematic window output lost its Window owner".into());}
            }
            if let Some(image)=live.get::<bevy::camera::RenderTarget>(output.live).and_then(|target|target.as_image()){if live.get_resource::<Assets<Image>>().and_then(|assets|assets.get(image)).is_none(){return Err("borrowed cinematic image output lost its live asset".into());}}
            if camera.order!=output.order||output_viewport(camera)!=output.viewport||output_target(live,output.live,primary_window(live))!=output.target{return Err("cinematic output target/order/viewport changed since preparation".into());}
        }
        if self.sprites.is_some()&&!live.contains_resource::<crate::impact_visual::encoded_billboards::EncodedBillboardSupport>(){return Err("destination encoded compositor unavailable".into());}
        let assets=self.assets.admit(live)?;
        Ok(AdmittedNativeProjection{assets,entities:self.entities,models:self.models,actors:self.actors,environment:self.environment,sprites:self.sprites,newspaper:self.newspaper,isolation:self.isolation,view:self.view,borrowed:self.borrowed})
    }
}
impl AdmittedNativeProjection {
    ///Enclosing commit first publishes its admitted projection-only outgoing
    ///cancellation. Asset stores and admitted live borrowed IDs remain alive.
    pub(crate) fn publish(mut self,world:&mut World)->NativeViewState{
        let assets=self.assets.publish(world);
        let entities=self.entities.publish(world,&assets,self.borrowed);
        self.models.publish(world,&assets,&entities);self.environment.publish(world,&assets,&entities);
        if let Some(actors)=self.actors{actors.publish(world,&assets,&entities);}
        if let Some(s)=self.sprites{s.publish(world,&assets,&entities);}if let Some(p)=self.newspaper{p.publish(world,&entities);}
        self.isolation.publish(world,&entities);
        self.view.camera=self.view.camera.map(|e|entities.entity(e));
        if let Some(lease)=&mut self.view.terrain_lease{lease.remap_owned(&entities);}
        self.view
    }
}
