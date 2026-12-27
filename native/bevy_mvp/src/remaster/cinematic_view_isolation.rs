//! Reversible ownership of display fields only; no scene/gameplay simulation.
use bevy::{camera::visibility::RenderLayers, prelude::*};
#[derive(Component)]
pub(crate) struct GameplayHudRoot;
struct CameraField {
    entity: Entity,
    active: bool,
}
struct HudField {
    entity: Entity,
    visibility: Visibility,
}
pub(crate) struct PreparedCinematicViewIsolation {
    main: Entity,
    main_active: bool,
    main_layers: Option<RenderLayers>,
    private_layers: RenderLayers,
    cameras: Vec<CameraField>,
    hud: Vec<HudField>,
}
#[derive(Resource)]
struct CinematicViewIsolation(PreparedCinematicViewIsolation);
pub(crate) fn active(world: &World) -> bool {
    world.contains_resource::<CinematicViewIsolation>()
}
///HUD paint runs in Update. Suppress only leased roots before native
///visibility propagation; camera fields are borrowed once, never overridden.
pub(crate) struct CinematicViewIsolationPlugin;
impl Plugin for CinematicViewIsolationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            enforce_hud_suppression
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );
    }
}
fn enforce_hud_suppression(
    lease: Option<Res<CinematicViewIsolation>>,
    mut hud: Query<&mut Visibility, With<GameplayHudRoot>>,
) {
    if let Some(lease) = lease {
        for saved in &lease.0.hud {
            if let Ok(mut visibility) = hud.get_mut(saved.entity) {
                *visibility = Visibility::Hidden;
            }
        }
    }
}
impl PreparedCinematicViewIsolation {
    pub(crate) fn prepare(
        world: &World,
        main: Entity,
        private_layers: RenderLayers,
    ) -> Result<Self, String> {
        if world.contains_resource::<CinematicViewIsolation>() {
            return Err("cinematic view isolation already leased".into());
        }
        if private_layers.iter().next().is_none()
            || private_layers.intersects(&RenderLayers::default())
        {
            return Err("cinematic view requires caller-owned nondefault private layers".into());
        }
        let camera = world
            .get::<Camera>(main)
            .ok_or("cinematic view camera missing")?;
        if world
            .get::<crate::presentation::FollowCamera>(main)
            .is_some()
            || world
                .get::<crate::sky_visual::ScreenSpaceSkyCamera>(main)
                .is_some()
        {
            return Err("cinematic view must not borrow the gameplay camera as its own".into());
        }
        let mut cameras = vec![];
        let mut hud = vec![];
        for entity in world.iter_entities() {
            if entity.id() == main {
                continue;
            }
            let layers = entity.get::<RenderLayers>().cloned().unwrap_or_default();
            if (entity.contains::<Mesh3d>() || entity.contains::<Mesh2d>())
                && layers.intersects(&private_layers)
            {
                return Err(format!(
                    "cinematic private layers already contain foreign geometry {:?}",
                    entity.id()
                ));
            }
            if entity.contains::<crate::presentation::FollowCamera>()
                || entity.contains::<crate::sky_visual::ScreenSpaceSkyCamera>()
            {
                let camera = entity
                    .get::<Camera>()
                    .ok_or("gameplay camera marker lacks Camera")?;
                cameras.push(CameraField {
                    entity: entity.id(),
                    active: camera.is_active,
                });
            }
            if entity.contains::<GameplayHudRoot>() {
                hud.push(HudField {
                    entity: entity.id(),
                    visibility: *entity
                        .get::<Visibility>()
                        .ok_or("gameplay HUD root lacks visibility")?,
                });
            }
        }
        Ok(Self {
            main,
            main_active: camera.is_active,
            main_layers: world.get::<RenderLayers>(main).cloned(),
            private_layers,
            cameras,
            hud,
        })
    }
    pub(crate) fn apply(self, world: &mut World) -> Result<(), String> {
        if world.contains_resource::<CinematicViewIsolation>() {
            return Err("cinematic view lease changed after preparation".into());
        }
        if world
            .get::<Camera>(self.main)
            .is_none_or(|c| c.is_active != self.main_active)
            || world.get::<RenderLayers>(self.main) != self.main_layers.as_ref()
        {
            return Err("cinematic camera changed after lease preparation".into());
        }
        for saved in &self.cameras {
            if world
                .get::<Camera>(saved.entity)
                .is_none_or(|c| c.is_active != saved.active)
            {
                return Err("gameplay camera changed after lease preparation".into());
            }
        }
        for saved in &self.hud {
            if world.get::<Visibility>(saved.entity) != Some(&saved.visibility) {
                return Err("gameplay HUD changed after lease preparation".into());
            }
        }
        for saved in &self.cameras {
            world.get_mut::<Camera>(saved.entity).unwrap().is_active = false;
        }
        for saved in &self.hud {
            *world.get_mut::<Visibility>(saved.entity).unwrap() = Visibility::Hidden;
        }
        world.get_mut::<Camera>(self.main).unwrap().is_active = true;
        world
            .entity_mut(self.main)
            .insert(self.private_layers.clone());
        world.insert_resource(CinematicViewIsolation(self));
        Ok(())
    }
}
///Root calls before destroying the cinematic camera or starting score/menu UI.
///Missing borrowed entities are harmless; live fields changed by another owner
///are rejected before any restore rather than overwritten blindly.
pub(crate) fn validate_release(world:&World)->Result<(),String>{
    let Some(lease) = world.get_resource::<CinematicViewIsolation>() else {
        return Ok(());
    };
    let saved = &lease.0;
    if world
        .get::<Camera>(saved.main)
        .is_some_and(|c| !c.is_active)
        || world.get_entity(saved.main).is_ok()
            && world.get::<RenderLayers>(saved.main) != Some(&saved.private_layers)
    {
        return Err("cinematic camera lease fields changed externally".into());
    }
    for field in &saved.cameras {
        if world
            .get::<Camera>(field.entity)
            .is_some_and(|c| c.is_active)
        {
            return Err("borrowed gameplay camera reactivated externally".into());
        }
    }
    for field in &saved.hud {
        if world
            .get::<Visibility>(field.entity)
            .is_some_and(|v| *v != Visibility::Hidden)
        {
            return Err("borrowed gameplay HUD visibility changed externally".into());
        }
    }
    Ok(())
}
pub(crate) fn publish_release(world:&mut World){
    if !world.contains_resource::<CinematicViewIsolation>(){return}
    let saved = world.remove_resource::<CinematicViewIsolation>().unwrap().0;
    for field in saved.cameras {
        if let Some(mut camera) = world.get_mut::<Camera>(field.entity) {
            camera.is_active = field.active;
        }
    }
    for field in saved.hud {
        if let Some(mut visibility) = world.get_mut::<Visibility>(field.entity) {
            *visibility = field.visibility;
        }
    }
    if let Some(mut camera) = world.get_mut::<Camera>(saved.main) {
        camera.is_active = saved.main_active;
    }
    if let Ok(mut main) = world.get_entity_mut(saved.main) {
        if let Some(layers) = saved.main_layers {
            main.insert(layers);
        } else {
            main.remove::<RenderLayers>();
        }
    }
}
pub(crate) fn release(world:&mut World)->Result<(),String>{validate_release(world)?;publish_release(world);Ok(())}


pub(crate) struct DetachedCinematicIsolation(PreparedCinematicViewIsolation);
impl DetachedCinematicIsolation {
    pub(crate) fn take(scratch:&mut World)->Result<Self,String>{
        validate_release(scratch)?;
        Ok(Self(scratch.remove_resource::<CinematicViewIsolation>().ok_or("scratch cinematic isolation missing")?.0))
    }
    pub(crate) fn main(&self)->Entity{self.0.main}
    pub(crate) fn borrowed(&self)->impl Iterator<Item=Entity>+'_ {self.0.cameras.iter().map(|r|r.entity).chain(self.0.hud.iter().map(|r|r.entity))}
    pub(crate) fn publish(mut self,world:&mut World,entities:&crate::cinematic_native_backend::transfer_assets::CinematicEntityMap){
        self.0.main=entities.entity(self.0.main);
        for field in &mut self.0.cameras{field.entity=entities.entity(field.entity);world.get_mut::<Camera>(field.entity).expect("admitted borrowed camera").is_active=false;}
        for field in &mut self.0.hud{field.entity=entities.entity(field.entity);*world.get_mut::<Visibility>(field.entity).expect("admitted borrowed HUD")=Visibility::Hidden;}
        world.get_mut::<Camera>(self.0.main).expect("admitted cinematic camera").is_active=true;
        world.entity_mut(self.0.main).insert(self.0.private_layers.clone());
        world.insert_resource(CinematicViewIsolation(self.0));
    }
}

///Build scratch mirrors of exactly the display fields isolation borrows. Existing
///cinematic leases contribute their original values, as outgoing release will.
pub(crate) fn mirror_after_release(live:&World,scratch:&mut World)->Result<std::collections::HashMap<Entity,Entity>,String>{
    let previous=live.get_resource::<CinematicViewIsolation>();
    let mut mapping=std::collections::HashMap::new();
    for e in live.iter_entities(){
        let follow=e.contains::<crate::presentation::FollowCamera>();let sky=e.contains::<crate::sky_visual::ScreenSpaceSkyCamera>();let hud=e.contains::<GameplayHudRoot>();
        if !follow&&!sky&&!hud{continue;}
        let id=scratch.spawn_empty().id();
        if follow||sky {
            let mut camera=e.get::<Camera>().cloned().ok_or("borrowed gameplay camera missing")?;
            if let Some(saved)=previous.and_then(|p|p.0.cameras.iter().find(|v|v.entity==e.id())){camera.is_active=saved.active;}
            scratch.entity_mut(id).insert(camera);
            if follow{scratch.entity_mut(id).insert(crate::presentation::FollowCamera);}if sky{scratch.entity_mut(id).insert(crate::sky_visual::ScreenSpaceSkyCamera);}
            if let Some(v)=e.get::<bevy::camera::RenderTarget>(){scratch.entity_mut(id).insert(v.clone());}
        }
        if hud {
            let visibility=previous.and_then(|p|p.0.hud.iter().find(|v|v.entity==e.id())).map(|v|v.visibility).or_else(||e.get::<Visibility>().copied()).ok_or("borrowed gameplay HUD visibility missing")?;
            scratch.entity_mut(id).insert((GameplayHudRoot,visibility));
        }
        mapping.insert(id,e.id());
    }
    Ok(mapping)
}
impl DetachedCinematicIsolation {
    pub(crate) fn validate_live_borrows(&self,live:&World,mapping:&std::collections::HashMap<Entity,Entity>)->Result<(),String>{
        let previous=live.get_resource::<CinematicViewIsolation>();
        for field in &self.0.cameras {
            let &entity=mapping.get(&field.entity).ok_or("scratch camera borrow has no live mapping")?;
            let current=live.get::<Camera>(entity).ok_or("admitted camera borrow disappeared")?;
            let restored=previous.and_then(|p|p.0.cameras.iter().find(|v|v.entity==entity)).map_or(current.is_active,|v|v.active);
            if restored!=field.active{return Err("camera borrow changed since scratch preparation".into());}
        }
        for field in &self.0.hud {
            let &entity=mapping.get(&field.entity).ok_or("scratch HUD borrow has no live mapping")?;
            let current=live.get::<Visibility>(entity).ok_or("admitted HUD borrow disappeared")?;
            let restored=previous.and_then(|p|p.0.hud.iter().find(|v|v.entity==entity)).map_or(*current,|v|v.visibility);
            if restored!=field.visibility{return Err("HUD borrow changed since scratch preparation".into());}
        }
        Ok(())
    }
}
