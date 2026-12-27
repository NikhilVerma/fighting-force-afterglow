//! Build a linear normal and a cavity/roughness map per *painted atlas*.
//! Game data supplies albedo, UVs and cutouts. The micro-relief here is a
//! reconstruction for the remaster, never a new collision or displacement map.
use super::{RemasterRenderingSettings, RemasterSurfaceRegistry, Surface, SurfacePass};
use bevy::{
    asset::{AssetEventSystems, AssetId, RenderAssetUsages},
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::collections::HashMap;

pub(super) fn install(app: &mut App) {
    app.configure_sets(
        PostUpdate,
        (
            SurfacePass::Albedo,
            SurfacePass::Response,
            SurfacePass::Project,
        )
            .chain()
            .before(AssetEventSystems),
    )
    .add_systems(PostUpdate, finish.in_set(SurfacePass::Response));
}

#[derive(Clone)]
struct Maps {
    normal: Handle<Image>,
    response: Handle<Image>,
}

#[derive(Default)]
struct Cache {
    pack: Option<(bool, bool)>,
    maps: HashMap<(AssetId<Image>, Surface), Maps>,
    applied: Option<RemasterRenderingSettings>,
}

// IDs rather than strong albedo handles let replaced stage generations retire.
fn finish(
    settings: Res<RemasterRenderingSettings>,
    surfaces: Res<RemasterSurfaceRegistry>,
    mut cache: Local<Cache>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !settings.stylized() {
        if cache.applied.take().is_some() {
            cache.maps.clear();
        }
        return;
    }
    if cache.applied == Some(*settings) && !surfaces.is_changed() {
        return;
    }
    let pack = (settings.hd_textures, settings.anisotropic_atlases);
    if cache.pack.replace(pack) != Some(pack) {
        cache.maps.clear();
    }
    let mut old = std::mem::take(&mut cache.maps);
    let mut built = 0;
    let mut bytes = 0;
    let mut ready = true;
    for handle in &surfaces.lit {
        let Some(base) = materials.get(handle) else {
            continue;
        };
        if base.unlit {
            // A generation can arrive late in Update. Let the raster owner
            // establish/snapshot the original material before touching it.
            ready = false;
            continue;
        }
        let Some(image) = base.base_color_texture.as_ref() else {
            continue;
        };
        let kind = surfaces
            .kinds
            .get(&handle.id())
            .copied()
            .unwrap_or_default();
        let key = (image.id(), kind);
        let maps = if let Some(pair) = cache.maps.get(&key) {
            pair.clone()
        } else {
            let maps = if let Some(maps) = old.remove(&key) {
                maps
            } else {
                let Some(source) = images.get(image) else {
                    ready = false;
                    continue;
                };
                let Some((normal, response)) = derive_maps(source, kind, pack.1) else {
                    warn!(
                        "Afterglow: unsupported surface atlas {:?} {:?}",
                        kind, source.texture_descriptor.format
                    );
                    continue;
                };
                built += 1;
                bytes += normal.data.as_ref().map_or(0, Vec::len) * 2;
                Maps {
                    normal: images.add(normal),
                    response: images.add(response),
                }
            };
            cache.maps.insert(key, maps.clone());
            maps
        };
        let mut material = materials.get_mut(handle).unwrap();
        material.normal_map_texture = Some(maps.normal);
        material.occlusion_texture = Some(maps.response.clone());
        material.metallic_roughness_texture = Some(maps.response);
    }
    cache.applied = ready.then_some(*settings);
    if built > 0 {
        info!(
            "Afterglow material maps: {} shared pairs ({} new, {} KiB) for {} materials",
            cache.maps.len(),
            built,
            bytes / 1024,
            surfaces.lit.len()
        );
    }
}

fn packed(width: usize, height: usize, levels: u32, bytes: Vec<u8>, anisotropic: bool) -> Image {
    let mut image = Image::new_uninit(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rg8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(bytes);
    image.sampler = ImageSampler::linear();
    crate::modern_texture_atlas::filter(&mut image, anisotropic);
    image
}

fn derive_maps(source: &Image, kind: Surface, anisotropic: bool) -> Option<(Image, Image)> {
    if !matches!(
        source.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
    ) || source.texture_descriptor.size.depth_or_array_layers != 1
    {
        return None;
    }
    let mut width = source.width() as usize;
    let mut height = source.height() as usize;
    let mut data = source.data.as_deref()?;
    let mut levels = source.texture_descriptor.mip_level_count;
    // Keep the padded cell boundaries of the source mips. A full pyramid
    // down to 1x1 would average unrelated clothes, cutouts and wall panels.
    while width.max(height) > 2048 && levels > 1 {
        data = data.get(4 * width * height..)?;
        width = (width / 2).max(1);
        height = (height / 2).max(1);
        levels -= 1;
    }
    let mut normal = Vec::with_capacity(data.len() / 2);
    let mut response = Vec::with_capacity(data.len() / 2);
    let (slope, roughness) = match kind {
        Surface::Wardrobe => (0.38, 0.90), // cloth/skin/hide select their finish in the actor shader
        Surface::Scenery => (0.83, 0.63),
        Surface::Ground => (1.25, 0.57),
    };
    for mip in 0..levels {
        let w = (width >> mip).max(1);
        let h = (height >> mip).max(1);
        let count = w * h * 4;
        let pixels: &[[u8; 4]] = bytemuck::cast_slice(data.get(..count)?);
        // Gamma-encoded luma is a better signal for a shallow local change
        // than linear energy. A lamp painted on a wall isn't a deep ridge.
        let luma =
            |p: [u8; 4]| (p[0] as f32 * 0.25 + p[1] as f32 * 0.625 + p[2] as f32 * 0.125) / 255.;
        let strength = slope / (1u32 << mip) as f32;
        for y in 0..h {
            let row = y * w;
            let above = y.saturating_sub(1) * w;
            let below = (y + 1).min(h - 1) * w;
            for x in 0..w {
                let p = pixels[row + x];
                if p[3] < 128 {
                    normal.extend_from_slice(&[128, 128]);
                    response.extend_from_slice(&[255, 255]);
                    continue;
                }
                let center = luma(p);
                let height_at = |i: usize| {
                    let tap = pixels[i];
                    if tap[3] < 128 { center } else { luma(tap) }
                };
                let left = height_at(row + x.saturating_sub(1));
                let right = height_at(row + (x + 1).min(w - 1));
                let up = height_at(above + x);
                let down = height_at(below + x);
                // Limit relief on strong changes of paint. Store the two
                // signed slopes as XY of a unit tangent-space normal.
                let dx = (left - right).clamp(-0.29, 0.29) * strength;
                let dy = (up - down).clamp(-0.29, 0.29) * strength;
                let scale = 127.5 / (1. + dx * dx + dy * dy).sqrt();
                normal.extend_from_slice(&[(128. + dx * scale) as u8, (128. + dy * scale) as u8]);
                let cavity = ((left + right + up + down) * 0.25 - center).clamp(0., 0.24);
                let contrast = ((left - right).abs() + (up - down).abs()).min(0.5);
                let chroma = (p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2])) as f32 / 255.;
                let grit = 0.20 * contrast + 0.24 * cavity + 0.083 * chroma;
                let finish = (roughness + (0.38 - center) * 0.24 + grit + 0.035 * mip as f32)
                    .clamp(0.27, 1.);
                // R cavity, G perceptual roughness. RG sampling returns B=0
                // (dielectric). Metal comes from the authored prop/axle pass.
                response.extend_from_slice(&[
                    ((1. - cavity * 0.83) * 255.) as u8,
                    (finish * 255. + 0.5) as u8,
                ]);
            }
        }
        data = &data[count..];
    }
    Some((
        packed(width, height, levels, normal, anisotropic),
        packed(width, height, levels, response, anisotropic),
    ))
}


