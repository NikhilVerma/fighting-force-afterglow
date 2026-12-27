//! Check the prepared GPU layout and maps for each observed surface.
//! Only registered by the opt-in calibration host. No interactive scene scan.
use bevy::{
    asset::AssetId,
    camera::visibility::RenderLayers,
    light::NotShadowCaster,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems, mesh::RenderMesh,
        render_asset::RenderAssets, texture::GpuImage,
    },
};
use std::collections::HashSet;

type DrawId<M> = (Entity, AssetId<M>, AssetId<Mesh>);

struct Sample<M: Material> {
    key: DrawId<M>,
    casts: bool,
    coated: bool,
    blended: bool,
    lit: bool,
    normal: Option<AssetId<Image>>,
    response: Option<AssetId<Image>>,
}

#[derive(Resource, Default)]
struct Coverage<M: Material> {
    seen: HashSet<DrawId<M>>,
    pending: Vec<Sample<M>>,
    uploading: usize,
    counters: Totals,
}

#[derive(Default)]
struct Totals {
    solid: usize,
    mapped: usize,
    coated: usize,
    casts: usize,
    transparent: usize,
    unlit: usize,
    lit_blend: usize,
    mapped_blend: usize,
    with_frame: usize,
}

impl Totals {
    fn record<M: Material>(&mut self, sample: &Sample<M>, mesh: &RenderMesh) -> bool {
        self.transparent += usize::from(sample.blended);
        if !sample.lit {
            self.unlit += usize::from(!sample.blended);
            return true;
        }
        // finish_fighters builds the tangent basis on the extracted copy.
        // Looking at the main-world mesh here would reject valid GPU data.
        let frame = [
            Mesh::ATTRIBUTE_NORMAL,
            Mesh::ATTRIBUTE_UV_0,
            Mesh::ATTRIBUTE_TANGENT,
        ]
        .into_iter()
        .all(|attr| mesh.layout.0.contains(attr));
        let maps = sample.normal.is_some() && sample.response.is_some();
        self.with_frame += usize::from(frame);
        if sample.blended {
            self.lit_blend += 1;
            self.mapped_blend += usize::from(maps);
        } else {
            self.solid += 1;
            self.casts += usize::from(sample.casts);
            self.coated += usize::from(sample.coated);
            self.mapped += usize::from(maps);
        }
        maps && frame
    }
}

type Draw<M> = (
    Entity,
    &'static Mesh3d,
    &'static MeshMaterial3d<M>,
    &'static ViewVisibility,
    Option<&'static RenderLayers>,
    Has<NotShadowCaster>,
);

pub(crate) fn watch<M: Material + Default>(
    app: &mut App,
    name: &'static str,
    base: fn(&M) -> &StandardMaterial,
) {
    if std::env::var_os("FF_RENDER_COVERAGE").is_none() {
        return;
    }
    let collect = move |draw: Extract<Query<Draw<M>>>,
                        materials: Extract<Res<Assets<M>>>,
                        mut coverage: ResMut<Coverage<M>>| {
        coverage.pending.clear();
        for (entity, mesh, handle, visible, layers, no_shadow) in &draw {
            if !visible.get() || layers.is_some_and(|l| !l.intersects(&RenderLayers::default())) {
                continue;
            }
            let key = (entity, handle.0.id(), mesh.0.id());
            if coverage.seen.contains(&key) {
                continue;
            }
            let Some(material) = materials.get(&handle.0) else {
                continue;
            };
            let surface = base(material);
            coverage.pending.push(Sample {
                key,
                casts: !no_shadow,
                coated: surface.clearcoat > 0.,
                blended: !matches!(surface.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_)),
                lit: !surface.unlit,
                normal: surface.normal_map_texture.as_ref().map(|h| h.id()),
                response: surface.metallic_roughness_texture.as_ref().map(|h| h.id()),
            });
        }
    };
    let verify = move |meshes: Res<RenderAssets<RenderMesh>>,
                       images: Res<RenderAssets<GpuImage>>,
                       mut coverage: ResMut<Coverage<M>>| {
        let Coverage {
            pending,
            seen,
            counters,
            uploading,
        } = &mut *coverage;
        let previous = (seen.len(), *uploading);
        *uploading = 0;
        for sample in pending.drain(..) {
            let Some(mesh) = meshes.get(sample.key.2) else {
                *uploading += 1;
                continue;
            };
            if mesh.vertex_count == 0 {
                continue;
            }
            if [sample.normal, sample.response]
                .into_iter()
                .flatten()
                .any(|id| images.get(id).is_none())
            {
                *uploading += 1;
                continue;
            }
            seen.insert(sample.key);
            if !counters.record(&sample, mesh) {
                warn!(
                    "Surface audit: {name} missing maps or tangent frame on {:?} mesh {:?}",
                    sample.key.0, sample.key.2
                );
            }
        }
        if previous != (seen.len(), *uploading) {
            let Totals {
                solid,
                mapped,
                coated,
                casts,
                transparent,
                unlit,
                lit_blend,
                mapped_blend,
                with_frame,
            } = &*counters;
            info!(
                "Surface audit: {name} solid={solid} mapped={mapped} coated={coated} casts={casts} transparent={transparent} unlit={unlit} lit_blend={lit_blend} mapped_blend={mapped_blend} with_frame={with_frame} uploading={uploading}"
            );
        }
    };
    app.sub_app_mut(RenderApp)
        .init_resource::<Coverage<M>>()
        .add_systems(ExtractSchedule, collect)
        .add_systems(Render, verify.after(RenderSystems::PrepareAssets));
}
