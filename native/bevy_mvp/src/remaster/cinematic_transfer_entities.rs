//!Explicit native cinematic projection entity relocation. Derived visibility,
//!global transforms and GPU caches are recreated by Bevy, never serialized.
use super::transfer_assets::{CachedCinematicAssets, CinematicAssetMap, CinematicEntityMap};
use crate::{
    cinematic_projection::CinematicMaterial,
    impact_visual::encoded_billboards::{EncodedBillboardCamera, SourceBillboards},
};
use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    prelude::*,
};
use std::collections::{HashMap, HashSet};
struct ProjectionEntity {
    source: Entity,
    camera: Option<Camera>,
    camera3d: Option<Camera3d>,
    camera2d: bool,
    target: Option<RenderTarget>,
    projection: Option<Projection>,
    transform: Option<Transform>,
    visibility: Option<Visibility>,
    layers: Option<RenderLayers>,
    mesh3d: Option<Mesh3d>,
    mesh2d: Option<Mesh2d>,
    material3d: Option<MeshMaterial3d<CinematicMaterial>>,
    material2d: Option<MeshMaterial2d<ColorMaterial>>,
    msaa: Option<Msaa>,
    tone: Option<bevy::core_pipeline::tonemapping::Tonemapping>,
    deband: Option<bevy::core_pipeline::tonemapping::DebandDither>,
    hdr: bool,
    no_cull: bool,
    encoded: bool,
    billboards: Option<SourceBillboards>,
}
pub(crate) struct CachedCinematicEntities {
    rows: Vec<ProjectionEntity>,
}
impl CachedCinematicEntities {
    ///Only IDs explicitly enumerated by the five named projection owners enter
    ///this bundle; scratch gameplay/HUD borrow mirrors are never published.
    pub(crate) fn capture(
        scratch: &World,
        owned: impl IntoIterator<Item = Entity>,
        assets: &CachedCinematicAssets,
    ) -> Result<Self, String> {
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        for source in owned {
            if !seen.insert(source) {
                continue;
            }
            let e = scratch
                .get_entity(source)
                .map_err(|_| "scratch owned projection entity missing")?;
            let row = ProjectionEntity {
                source,
                camera: e.get::<Camera>().cloned(),
                camera3d: e.get::<Camera3d>().cloned(),
                camera2d: e.contains::<Camera2d>(),
                target: e.get::<RenderTarget>().cloned(),
                projection: e.get::<Projection>().cloned(),
                transform: e.get::<Transform>().copied(),
                visibility: e.get::<Visibility>().copied(),
                layers: e.get::<RenderLayers>().cloned(),
                mesh3d: e.get::<Mesh3d>().cloned(),
                mesh2d: e.get::<Mesh2d>().cloned(),
                material3d: e.get::<MeshMaterial3d<CinematicMaterial>>().cloned(),
                material2d: e.get::<MeshMaterial2d<ColorMaterial>>().cloned(),
                msaa: e.get::<Msaa>().copied(),
                tone: e
                    .get::<bevy::core_pipeline::tonemapping::Tonemapping>()
                    .copied(),
                deband: e
                    .get::<bevy::core_pipeline::tonemapping::DebandDither>()
                    .copied(),
                hdr: e.contains::<bevy::camera::Hdr>(),
                no_cull: e.contains::<bevy::camera::visibility::NoFrustumCulling>(),
                encoded: e.contains::<EncodedBillboardCamera>(),
                billboards: e.get::<SourceBillboards>().cloned(),
            };
            if row.camera.is_some() {
                if row.camera3d.is_some() == row.camera2d
                    || row.projection.is_none()
                    || row.transform.is_none()
                {
                    return Err("scratch cinematic camera component set incomplete".into());
                }
            } else if row.mesh3d.is_none() && row.mesh2d.is_none() {
                return Err("unknown native cinematic projection entity role".into());
            }
            if let Some(mesh) = &row.mesh3d {
                assets.require_mesh(&mesh.0)?;
                if row.material3d.is_none() {
                    return Err("scratch cinematic 3D mesh has no material".into());
                }
            }
            if let Some(mesh) = &row.mesh2d {
                assets.require_mesh(&mesh.0)?;
                if row.material2d.is_none() {
                    return Err("scratch cinematic 2D mesh has no material".into());
                }
            }
            if let Some(material) = &row.material3d {
                assets.require_material(&material.0)?;
            }
            if let Some(material) = &row.material2d {
                assets.require_color(&material.0)?;
            }
            if let Some(billboards) = &row.billboards {
                assets.require_image(&billboards.texture)?;
                if !row.encoded {
                    return Err("scratch source billboards lack encoded camera marker".into());
                }
            }
            rows.push(row);
        }
        Ok(Self { rows })
    }
    pub(crate) fn contains(&self, entity: Entity) -> bool {
        self.rows.iter().any(|r| r.source == entity)
    }
    ///Borrowed IDs must have been mapped/validated by the enclosing isolation
    ///token. All new owned IDs are allocated first, then every handle rebinds.
    pub(crate) fn publish(
        self,
        world: &mut World,
        assets: &CinematicAssetMap,
        borrowed: HashMap<Entity, Entity>,
    ) -> CinematicEntityMap {
        let mut entities = borrowed;
        for row in &self.rows {
            entities.insert(row.source, world.spawn_empty().id());
        }
        let map = CinematicEntityMap(entities);
        for mut row in self.rows {
            let mut e = world.entity_mut(map.entity(row.source));
            //Markers first; explicit saved fields overwrite required defaults.
            if let Some(v) = row.camera3d {
                e.insert(v);
            }
            if row.camera2d {
                e.insert(Camera2d);
            }
            if let Some(v) = row.camera {
                e.insert(v);
            }
            if let Some(v) = row.target {
                e.insert(v);
            }
            if let Some(v) = row.projection {
                e.insert(v);
            }
            if let Some(v) = row.transform {
                e.insert(v);
            }
            if let Some(v) = row.visibility {
                e.insert(v);
            }
            if let Some(v) = row.layers {
                e.insert(v);
            }
            if let Some(v) = row.mesh3d {
                e.insert(Mesh3d(assets.mesh(&v.0)));
            }
            if let Some(v) = row.mesh2d {
                e.insert(Mesh2d(assets.mesh(&v.0)));
            }
            if let Some(v) = row.material3d {
                e.insert(MeshMaterial3d(assets.material(&v.0)));
            }
            if let Some(v) = row.material2d {
                e.insert(MeshMaterial2d(assets.color(&v.0)));
            }
            if let Some(v) = row.msaa {
                e.insert(v);
            }
            if let Some(v) = row.tone {
                e.insert(v);
            }
            if let Some(v) = row.deband {
                e.insert(v);
            }
            if row.hdr {
                e.insert(bevy::camera::Hdr);
            }
            if row.no_cull {
                e.insert(bevy::camera::visibility::NoFrustumCulling);
            }
            if row.encoded {
                e.insert(EncodedBillboardCamera);
            }
            if let Some(mut v) = row.billboards.take() {
                v.texture = assets.image(&v.texture);
                e.insert(v);
            }
        }
        map
    }
}


