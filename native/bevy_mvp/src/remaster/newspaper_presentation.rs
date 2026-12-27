//! Required44CC20 native view over the existing cinematic model/material owner.
//! No timeline, music, input or finale completion is acknowledged here.
use crate::{
    camera_heading::CameraPose,
    cinematic_assets::{Cinematic, NativeCinematicAssets},
    cinematic_frame_composition::ProjectionPolicy,
    cinematic_visual::{self, CinematicSourceModelDraw},
    newspaper::{NEWSPAPER_MODEL, NEWSPAPER_RECORD, NewspaperFrame},
    source_camera_projection::SourcePerspectiveProjection,
};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_model_vertices::PolygonPath,
    pc_model_vertices_mode1::{convert_model_hardware_fog, convert_model_with_color_mode},
};
pub(crate) struct PreparedNewspaperPresentation {
    vertices: Vec<[i16; 3]>,
}
#[derive(Resource)]
struct NewspaperPresentation {
    vertices: Vec<[i16; 3]>,
    camera: Entity,
    sky: Entity,
    backdrop: Entity,
    original_transform: Transform,
    original_projection: Projection,
    original_clear: ClearColorConfig,
    original_order: isize,
}
struct ResolvedNewspaper {
    projection: SourcePerspectiveProjection,
    colors: Vec<u32>,
    specular: Vec<u32>,
    visible: bool,
}
fn resolve(
    vertices: &[[i16; 3]],
    frame: &NewspaperFrame,
    policy: &ProjectionPolicy,
) -> Result<ResolvedNewspaper, String> {
    if frame.model != NEWSPAPER_MODEL
        || frame.ordinal >= 210
        || frame.black_backdrop_source_extent != [320, 256]
        || frame.black_backdrop_raster_bottom != 258
        || !frame.camera_space.0.iter().flatten().all(|x| x.is_finite())
        || !policy.shade_start.is_finite()
    {
        return Err("invalid source newspaper render snapshot".into());
    }
    let projection = SourcePerspectiveProjection::from_view(policy.viewport)?;
    let mut view = policy.viewport;
    view.matrix = frame.camera_space.0;
    let converted = if policy.hardware_fog {
        convert_model_hardware_fog(vertices, view, policy.shade_start, policy.shade_shift, 0)
    } else {
        convert_model_with_color_mode(
            vertices,
            view,
            policy.shade_start,
            policy.shade_shift,
            0,
            policy.color_mode,
        )
    };
    Ok(ResolvedNewspaper {
        projection,
        colors: converted
            .vertices
            .iter()
            .map(|v| v.words[5] as u32)
            .collect(),
        specular: converted
            .vertices
            .iter()
            .map(|v| v.words[6] as u32)
            .collect(),
        visible: converted.polygon_path != PolygonPath::Culled,
    })
}
impl PreparedNewspaperPresentation {
    /// Only CPU geometry is borrowed/copied. All GPU templates/textures remain
    /// owned by PreparedCinematicModels/CinematicModels, loaded before44CC20.
    pub(crate) fn prepare(assets: &NativeCinematicAssets) -> Result<Self, String> {
        if assets.cinematic != Cinematic::Prison {
            return Err("newspaper requires prepared Prison assets".into());
        }
        if !assets
            .cinematic
            .models()?
            .iter()
            .any(|m| m.id == NEWSPAPER_MODEL && m.record == NEWSPAPER_RECORD)
        {
            return Err("source newspaper binding missing".into());
        }
        let model = assets
            .models
            .geometry(NEWSPAPER_MODEL)
            .ok_or("actual NEWSPAPR.MOD not loaded")?;
        if model.vertices.is_empty() || model.faces.is_empty() {
            return Err("actual NEWSPAPR.MOD has no render geometry".into());
        }
        Ok(Self {
            vertices: model.vertices.clone(),
        })
    }
    /// Actual existing sky camera is mandatory. It runs first, opaque black
    /// clear next, model camera last. Black packet covers the full source view.
    pub(crate) fn apply(
        self,
        world: &mut World,
        camera: Entity,
        sky: Entity,
        frame: &NewspaperFrame,
        policy: &ProjectionPolicy,
        fog_rgb: Option<u32>,
    ) -> Result<Option<u32>, String> {
        if world.contains_resource::<NewspaperPresentation>() {
            return Err("release active newspaper view before replacement".into());
        }
        validate_fog(policy, fog_rgb)?;
        let resolved = resolve(&self.vertices, frame, policy)?;
        cinematic_visual::preflight_source_model(
            world,
            camera,
            NEWSPAPER_MODEL,
            self.vertices.len(),
        )?;
        let c = world
            .get::<Camera>(camera)
            .ok_or("newspaper camera missing")?;
        let s = world
            .get::<Camera>(sky)
            .ok_or("required cinematic sky camera missing")?;
        if camera == sky || !s.is_active || s.order >= c.order {
            return Err("newspaper needs active sky below actual model camera".into());
        }
        let original_order = c.order;
        let raised = original_order
            .checked_add(1)
            .ok_or("newspaper camera order overflow")?;
        let original_clear = c.clear_color.clone();
        let viewport = c.viewport.clone();
        let target = world
            .get::<bevy::camera::RenderTarget>(camera)
            .cloned()
            .unwrap_or_default();
        let hdr = world.get::<bevy::camera::Hdr>(camera).is_some();
        let original_transform = *world.get::<Transform>(camera).unwrap();
        let original_projection = world.get::<Projection>(camera).unwrap().clone();
        world
            .entity_mut(camera)
            .insert(Projection::custom(resolved.projection.clone()));
        // Shared publisher is transactional. Roll back camera if its deeper
        // owner checks fail; no background allocation has occurred yet.
        if let Err(e) = publish_resolved(world, camera, frame, policy, fog_rgb, &resolved) {
            world
                .entity_mut(camera)
                .insert((original_transform, original_projection));
            return Err(e);
        }
        let mut main = world.get_mut::<Camera>(camera).unwrap();
        main.order = raised;
        main.clear_color = ClearColorConfig::None;
        let backdrop = world
            .spawn((
                Camera2d,
                Camera {
                    order: original_order,
                    viewport,
                    clear_color: ClearColorConfig::Custom(Color::BLACK),
                    ..default()
                },
                target,
                RenderLayers::none(),
                Msaa::Off,
                bevy::core_pipeline::tonemapping::Tonemapping::None,
                bevy::core_pipeline::tonemapping::DebandDither::Disabled,
            ))
            .id();
        if hdr {
            world.entity_mut(backdrop).insert(bevy::camera::Hdr);
        }
        world.insert_resource(NewspaperPresentation {
            vertices: self.vertices,
            camera,
            sky,
            backdrop,
            original_transform,
            original_projection,
            original_clear,
            original_order,
        });
        Ok(resolved.visible.then_some(100))
    }
}
fn validate_fog(policy: &ProjectionPolicy, fog_rgb: Option<u32>) -> Result<(), String> {
    if policy.hardware_fog != fog_rgb.is_some() {
        return Err("newspaper hardware fog policy/color disagree".into());
    }
    Ok(())
}
fn publish_resolved(
    world: &mut World,
    camera: Entity,
    frame: &NewspaperFrame,
    _policy: &ProjectionPolicy,
    fog_rgb: Option<u32>,
    resolved: &ResolvedNewspaper,
) -> Result<(), String> {
    let draw = CinematicSourceModelDraw {
        model: NEWSPAPER_MODEL,
        world_matrix: frame.camera_space,
        vertex_colors: &resolved.colors,
        source_depth_bias: 0,
    };
    let draws = if resolved.visible {
        std::slice::from_ref(&draw)
    } else {
        &[]
    };
    let specular = if resolved.visible {
        vec![Some(resolved.specular.as_slice())]
    } else {
        vec![]
    };
    cinematic_visual::publish_source_fog(
        world,
        camera,
        CameraPose {
            offset: [0; 3],
            yaw: 0,
            pitch: 0,
        },
        draws,
        &specular,
        fog_rgb,
    )
}
/// Returns source26DE0's accepted-draw light write. No clock is advanced.
pub(crate) fn publish(
    world: &mut World,
    frame: &NewspaperFrame,
    policy: &ProjectionPolicy,
    fog_rgb: Option<u32>,
) -> Result<Option<u32>, String> {
    validate_fog(policy, fog_rgb)?;
    let owner = world
        .get_resource::<NewspaperPresentation>()
        .ok_or("newspaper presentation not installed")?;
    let resolved = resolve(&owner.vertices, frame, policy)?;
    let camera = owner.camera;
    cinematic_visual::preflight_source_model(world, camera, NEWSPAPER_MODEL, owner.vertices.len())?;
    let sky = world
        .get::<Camera>(owner.sky)
        .ok_or("newspaper sky owner removed")?;
    let backdrop = world
        .get::<Camera>(owner.backdrop)
        .ok_or("newspaper black backdrop removed")?;
    let main = world
        .get::<Camera>(camera)
        .ok_or("newspaper model camera removed")?;
    if !sky.is_active
        || !backdrop.is_active
        || !(sky.order < backdrop.order && backdrop.order < main.order)
    {
        return Err("newspaper sky/black/model camera order changed".into());
    }
    let old = world.get::<Projection>(camera).unwrap().clone();
    world
        .entity_mut(camera)
        .insert(Projection::custom(resolved.projection.clone()));
    if let Err(e) = publish_resolved(world, camera, frame, policy, fog_rgb, &resolved) {
        world.entity_mut(camera).insert(old);
        return Err(e);
    }
    Ok(resolved.visible.then_some(100))
}
pub(crate) fn validate_release(world:&World)->Result<(),String>{
    if !world.contains_resource::<NewspaperPresentation>(){return Ok(())}
    cinematic_visual::validate_clear_published(world)
}
pub(crate) fn publish_release(world:&mut World){
    if !world.contains_resource::<NewspaperPresentation>(){return}
    cinematic_visual::publish_clear_published(world);

    let old = world.remove_resource::<NewspaperPresentation>().unwrap();
    if let Ok(e) = world.get_entity_mut(old.backdrop) {
        e.despawn();
    }
    if let Ok(mut e) = world.get_entity_mut(old.camera) {
        e.insert((old.original_transform, old.original_projection));
        if let Some(mut c) = e.get_mut::<Camera>() {
            c.clear_color = old.original_clear;
            c.order = old.original_order;
        }
    }
}
pub(crate) fn release(world:&mut World)->Result<(),String>{validate_release(world)?;publish_release(world);Ok(())}


pub(crate) struct DetachedNewspaperPresentation(NewspaperPresentation);
impl DetachedNewspaperPresentation {
    pub(crate) fn take(scratch:&mut World)->Result<Option<Self>,String>{
        let Some(owner)=scratch.get_resource::<NewspaperPresentation>()else{return Ok(None)};
        if [owner.camera,owner.sky,owner.backdrop].iter().any(|&e|scratch.get::<Camera>(e).is_none()){return Err("scratch newspaper camera owner missing".into());}
        Ok(Some(Self(scratch.remove_resource::<NewspaperPresentation>().unwrap())))
    }
    pub(crate) fn entities(&self)->[Entity;3]{[self.0.camera,self.0.sky,self.0.backdrop]}
    pub(crate) fn publish(mut self,world:&mut World,entities:&crate::cinematic_native_backend::transfer_assets::CinematicEntityMap){self.0.camera=entities.entity(self.0.camera);self.0.sky=entities.entity(self.0.sky);self.0.backdrop=entities.entity(self.0.backdrop);world.insert_resource(self.0);}
}
