//!445060 preprojected cinematic sprites over shared encoded compositing.
//! Independent camera-local rows; never replaces gameplay's Billboards resource.
use crate::{
    cinematic_pool_draws::SourceSpriteDraw,
    impact_visual::{
        ImpactArt,
        encoded_billboards::{
            EncodedBillboardCamera, EncodedBillboardSupport, SourceBillboard,
            SourceBillboardVertex, SourceBillboards,
        },
    },
};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{
    pc_actor_packets::{ActorDescriptor, INDEXED_SCENE_SPRITE},
    pc_asset_repository::AssetRepository,
    pc_effect_sprite::{effect_sprite_depth_bias, effect_sprite_with_style},
    pc_screen_clip::ClipViewport,
};
pub(crate) struct SpriteView {
    pub source_size: [f32; 2],
    pub screen_scale: [f32; 2],
    pub clip: ClipViewport,
}
pub(crate) struct PreparedCinematicSprites {
    image: Image,
    descriptors: Vec<ActorDescriptor>,
    sizes: Vec<[u16; 2]>,
}
#[derive(Resource)]
struct CinematicSprites {
    camera: Entity,
    image: Handle<Image>,
    descriptors: Vec<ActorDescriptor>,
    sizes: Vec<[u16; 2]>,
    added_marker: bool,
    original_msaa: Option<Msaa>,
    original_depth_usages: bevy::render::render_resource::TextureUsages,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpriteMeshOrdering {
    PostMeshesDepthTestOnly,
}
///No424AA0 sorting is implied. Host must resolve original raster queue first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpriteInputOrder {
    AsProvided,
}
pub(crate) struct Publication {
    pub submitted_rows: usize,
    pub input_order: SpriteInputOrder,
    pub mesh_ordering: SpriteMeshOrdering,
}
fn stores(world: &World) -> Result<(), String> {
    if !world.contains_resource::<Assets<Image>>()
        || !world.contains_resource::<EncodedBillboardSupport>()
    {
        return Err(
            "cinematic sprites require image store and shared encoded compositor plugin".into(),
        );
    }
    Ok(())
}
impl PreparedCinematicSprites {
    pub(crate) fn prepare(repo: &AssetRepository, archive: &str) -> Result<Self, String> {
        let art = ImpactArt::from_archive(repo, archive)?;
        let descriptors = art
            .descriptors()
            .iter()
            .map(|d| {
                if d.page >= 14 || d.flags & !0x1b != 0 {
                    return Err(format!(
                        "unsupported actual FXSPRITE descriptor page/flags {}/0x{:x}",
                        d.page, d.flags
                    ));
                }
                let [l, r, t, b] = d.bounds;
                let px = f32::from(d.page % 4);
                let py = f32::from(d.page / 4);
                Ok(ActorDescriptor {
                    uv_bounds: [(px + l) / 4., (px + r) / 4., (py + t) / 4., (py + b) / 4.],
                    flags: d.flags,
                    page: d.page as i16,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let sizes = art.descriptors().iter().map(|d| d.size).collect();
        let mut image = Image::new(
            Extent3d {
                width: 1024,
                height: 1024,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            art.pixels().to_vec(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.sampler = ImageSampler::linear();
        Ok(Self {
            image,
            descriptors,
            sizes,
        })
    }
    pub(crate) fn apply(
        self,
        world: &mut World,
        camera: Entity,
        rows: &[SourceSpriteDraw],
        view: &SpriteView,
    ) -> Result<Publication, String> {
        stores(world)?;
        if world.contains_resource::<CinematicSprites>()
            || world.get::<SourceBillboards>(camera).is_some()
        {
            return Err("source sprite camera already has a publication owner".into());
        }
        if world.get::<bevy::camera::Hdr>(camera).is_some() {
            return Err("source sprite compositor does not support HDR camera targets".into());
        }
        let camera3d = world
            .get::<Camera3d>(camera)
            .ok_or("source sprites need actual Camera3d")?;
        if world.get::<Camera>(camera).is_none() {
            return Err("source sprite camera missing".into());
        }
        let original_depth_usages =
            bevy::render::render_resource::TextureUsages::from(camera3d.depth_texture_usages);
        let original_msaa = world.get::<Msaa>(camera).copied();
        let added_marker = world.get::<EncodedBillboardCamera>(camera).is_none();
        let prepared = resolve(&self.descriptors, &self.sizes, rows, view)?;
        let count = prepared.len();
        let image = world.resource_mut::<Assets<Image>>().add(self.image);
        world.entity_mut(camera).insert((
            EncodedBillboardCamera,
            SourceBillboards {
                texture: image.clone(),
                source_size: Vec2::from_array(view.source_size),
                rows: prepared,
            },
        ));
        world.insert_resource(CinematicSprites {
            camera,
            image,
            descriptors: self.descriptors,
            sizes: self.sizes,
            added_marker,
            original_msaa,
            original_depth_usages,
        });
        Ok(Publication {
            submitted_rows: count,
            input_order: SpriteInputOrder::AsProvided,
            mesh_ordering: SpriteMeshOrdering::PostMeshesDepthTestOnly,
        })
    }
}
fn resolve(
    descriptors: &[ActorDescriptor],
    sizes: &[[u16; 2]],
    rows: &[SourceSpriteDraw],
    view: &SpriteView,
) -> Result<Vec<SourceBillboard>, String> {
    resolve_packets(
        descriptors,
        sizes,
        rows.iter().map(|r| (r.model, r.point, r.style)),
        view,
    )
}
fn resolve_packets(
    descriptors: &[ActorDescriptor],
    sizes: &[[u16; 2]],
    rows: impl IntoIterator<
        Item = (
            i32,
            fighting_force_pc_core::pc_projection::ProjectedPoint,
            fighting_force_pc_core::pc_effect_sprite::EffectSpriteStyle,
        ),
    >,
    view: &SpriteView,
) -> Result<Vec<SourceBillboard>, String> {
    if !view
        .source_size
        .iter()
        .chain(view.screen_scale.iter())
        .all(|x| x.is_finite() && *x > 0.)
        || !view.clip.right.is_finite()
        || !view.clip.bottom.is_finite()
        || view.clip.right <= 0.
        || view.clip.bottom <= 0.
        || !view.clip.depth_scale.is_finite()
        || view.clip.depth_scale <= 0.
    {
        return Err("source sprite viewport/scales invalid".into());
    }
    let mut output = Vec::new();
    for (model, point, style) in rows {
        if point.outside {
            continue;
        }
        if !style.size.is_finite() || style.size <= 0. || style.light > 255 {
            return Err("source sprite size/light invalid".into());
        }
        //Extra445060 caller pushes0x98/200 are NOT used parameters. Material
        //flags, original UVs and sizes come only from the actual PDT descriptor.
        let Some(packet) = effect_sprite_with_style(
            style,
            effect_sprite_depth_bias(model),
            point,
            0,
            descriptors,
            sizes,
            view.screen_scale,
            view.clip,
        )?
        else {
            continue;
        };
        let flags = packet.flags & !INDEXED_SCENE_SPRITE;
        if flags & !0x1b != 0 {
            return Err(format!("unsupported source sprite PDT flags0x{flags:x}"));
        }
        let v = &packet.vertices;
        //Sutherland-Hodgman clipping may rotate the starting corner. Select
        //actual extrema instead of assuming vertex0 is top-left afterwards.
        let left = v.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
        let right = v.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
        let top = v.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        let bottom = v.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
        let a = *v
            .iter()
            .find(|p| p.x == left && p.y == top)
            .ok_or("source clipped sprite has no top-left corner")?;
        let b = *v
            .iter()
            .find(|p| p.x == right && p.y == bottom)
            .ok_or("source clipped sprite has no bottom-right corner")?;
        let rect = Vec4::new(left, top, right - left, bottom - top);
        let uv = Vec4::new(a.u, a.v, b.u, b.v);
        let reverse_depth = 1. - a.z;
        if !rect.is_finite()
            || rect.z <= 0.
            || rect.w <= 0.
            || !uv.is_finite()
            || !reverse_depth.is_finite()
            || !(0.0..=1.0).contains(&reverse_depth)
        {
            return Err("source sprite packet cannot be composited".into());
        }
        let source_vertices: [fighting_force_pc_core::pc_screen_clip::ClipVertex; 4] = v
            .as_slice()
            .try_into()
            .map_err(|_| "source axis-aligned sprite clipping must yield four ordered vertices")?;
        let vertices = source_vertices.map(|p| SourceBillboardVertex {
            position: Vec2::new(p.x, p.y),
            depth: p.z,
            reciprocal_depth: p.reciprocal_depth,
            uv: Vec2::new(p.u, p.v),
            color: Vec4::new(
                ((p.diffuse >> 16) & 255) as f32 / 255.,
                ((p.diffuse >> 8) & 255) as f32 / 255.,
                (p.diffuse & 255) as f32 / 255.,
                if flags & 3 == 0 {
                    1.
                } else {
                    (p.diffuse >> 24) as f32 / 255.
                },
            ),
        });
        if vertices.iter().any(|p| {
            !p.position.is_finite()
                || !p.uv.is_finite()
                || !p.depth.is_finite()
                || !(0.0..=1.0).contains(&p.depth)
                || !p.reciprocal_depth.is_finite()
                || p.reciprocal_depth <= 0.
        }) {
            return Err("source clipped sprite has invalid per-vertex projection".into());
        }
        let alpha = if flags & 3 == 0 {
            1.
        } else {
            (a.diffuse >> 24) as f32 / 255.
        };
        output.push(SourceBillboard {
            rect,
            uv,
            reverse_depth,
            alpha,
            vertices: Some(vertices),
        });
    }
    Ok(output)
}
pub(crate) fn publish(
    world: &mut World,
    rows: &[SourceSpriteDraw],
    view: &SpriteView,
) -> Result<Publication, String> {
    stores(world)?;
    let owner = world
        .get_resource::<CinematicSprites>()
        .ok_or("cinematic source sprite owner absent")?;
    if world
        .resource::<Assets<Image>>()
        .get(&owner.image)
        .is_none()
    {
        return Err("cinematic sprite atlas owner lost".into());
    }
    if world.get::<bevy::camera::Hdr>(owner.camera).is_some() {
        return Err("source sprite camera switched to unsupported HDR".into());
    }
    let old = world
        .get::<SourceBillboards>(owner.camera)
        .ok_or("cinematic source sprite camera rows removed")?;
    if old.texture != owner.image {
        return Err("cinematic source sprite camera owner changed".into());
    }
    let rows = resolve(&owner.descriptors, &owner.sizes, rows, view)?;
    let count = rows.len();
    let camera = owner.camera;
    let texture = owner.image.clone();
    world.entity_mut(camera).insert(SourceBillboards {
        texture,
        source_size: Vec2::from_array(view.source_size),
        rows,
    });
    Ok(Publication {
        submitted_rows: count,
        input_order: SpriteInputOrder::AsProvided,
        mesh_ordering: SpriteMeshOrdering::PostMeshesDepthTestOnly,
    })
}
pub(crate) fn validate_release(world:&World)->Result<(),String>{
    if !world.contains_resource::<CinematicSprites>(){return Ok(())}
    stores(world)?;
    let owner=world.resource::<CinematicSprites>();
    if world.resource::<Assets<Image>>().get(&owner.image).is_none(){return Err("cinematic sprite owned image missing before release".into());}
    if let Ok(camera)=world.get_entity(owner.camera){
        if camera.get::<SourceBillboards>().is_some_and(|b|b.texture!=owner.image){return Err("cinematic sprite camera contains a foreign billboard owner".into());}
        if owner.added_marker && (!camera.contains::<EncodedBillboardCamera>()||!camera.contains::<Camera3d>()){return Err("cinematic sprite borrowed camera fields missing before release".into());}
    }
    Ok(())
}
pub(crate) fn publish_release(world:&mut World){
    if !world.contains_resource::<CinematicSprites>(){return}

    let owner = world.remove_resource::<CinematicSprites>().unwrap();
    if let Ok(mut camera) = world.get_entity_mut(owner.camera) {
        if camera
            .get::<SourceBillboards>()
            .is_some_and(|b| b.texture == owner.image)
        {
            camera.remove::<SourceBillboards>();
        }
        if owner.added_marker {
            camera.remove::<EncodedBillboardCamera>();
            if let Some(mut c) = camera.get_mut::<Camera3d>() {
                c.depth_texture_usages = owner.original_depth_usages.into();
            }
            if let Some(msaa) = owner.original_msaa {
                camera.insert(msaa);
            } else {
                camera.remove::<Msaa>();
            }
        }
    }
    world
        .resource_mut::<Assets<Image>>()
        .remove(owner.image.id());
}
pub(crate) fn release(world:&mut World)->Result<(),String>{validate_release(world)?;publish_release(world);Ok(())}


///Read-only ownership guard for atomic cinematic entry.
pub(crate) fn installed(world: &World) -> bool {
    world.contains_resource::<CinematicSprites>()
}

///Read-only preflight for the native backend's supported hardware-alpha list.
///Reject immediate/opaque PDT packets instead of pretending one alpha queue
///can reproduce their source ordering. Also validates every packet before
///other scene publishers mutate their view projections.
pub(crate) fn preflight_hardware_alpha_queue(
    world: &World,
    rows: &[SourceSpriteDraw],
    view: &SpriteView,
) -> Result<(), String> {
    stores(world)?;
    let owner = world
        .get_resource::<CinematicSprites>()
        .ok_or("cinematic sprite owner absent")?;
    if world
        .resource::<Assets<Image>>()
        .get(&owner.image)
        .is_none()
    {
        return Err("cinematic sprite atlas owner lost".into());
    }
    let camera_rows = world
        .get::<SourceBillboards>(owner.camera)
        .ok_or("cinematic sprite camera rows absent")?;
    if camera_rows.texture != owner.image {
        return Err("cinematic sprite camera lease changed".into());
    }
    for row in rows {
        let i = usize::try_from(row.style.ordinal)
            .ok()
            .and_then(|i| i.checked_mul(2))
            .ok_or("invalid source sprite descriptor ordinal")?;
        let d = owner
            .descriptors
            .get(i)
            .ok_or("source sprite descriptor not loaded")?;
        if d.flags & 3 == 0 {
            return Err(
                "native source sprite ordering does not support immediate opaque packets".into(),
            );
        }
    }
    resolve(&owner.descriptors, &owner.sizes, rows, view)?;
    Ok(())
}

pub(crate) struct DetachedCinematicSprites(CinematicSprites);
impl DetachedCinematicSprites {
    pub(crate) fn take(scratch:&mut World,assets:&crate::cinematic_native_backend::transfer_assets::CachedCinematicAssets)->Result<Option<Self>,String>{
        let Some(owner)=scratch.get_resource::<CinematicSprites>() else{return Ok(None)};
        assets.require_image(&owner.image)?;
        if scratch.get::<Camera>(owner.camera).is_none(){return Err("scratch cinematic sprite camera missing".into());}
        Ok(Some(Self(scratch.remove_resource::<CinematicSprites>().unwrap())))
    }
    pub(crate) fn camera(&self)->Entity{self.0.camera}
    pub(crate) fn publish(mut self,world:&mut World,assets:&crate::cinematic_native_backend::transfer_assets::CinematicAssetMap,entities:&crate::cinematic_native_backend::transfer_assets::CinematicEntityMap){self.0.camera=entities.entity(self.0.camera);self.0.image=assets.image(&self.0.image);world.insert_resource(self.0);}
}
