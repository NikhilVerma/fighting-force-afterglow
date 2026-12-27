//! Isolate each source PDT image before making mipmaps for anisotropic sampling.
//! The original atlas and its descriptors remain available to the source mode.
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::{Assets, Handle, Image},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
};
use fighting_force_pc_core::{pc_assets::RgbaSheet, pc_character_texture_pages::Descriptor};
use std::collections::HashMap;

#[path = "texture_pack.rs"]
pub(crate) mod texture_pack;
use texture_pack::Patch;
const SOURCE_PAGE: usize = 256;
const SOURCE_SHEET: usize = 1024;
const GUTTER: usize = 16;
const MIN_ATLAS_WIDTH: usize = 2048;
const MIP_LEVELS: u32 = 2;

/// 004292b0 marks zero-word texels as cutouts. 00428f60 mode 2
/// stores visible black (0x8000) with blue 8 so it survives this key.
/// Restore the mask on texture inputs before replacement art and mips.
/// Framebuffer and backdrop pixels keep their normal opaque alpha.
pub(crate) fn preserve_source_color_key(pixels: &mut [u8]) {
    for pixel in pixels.chunks_exact_mut(4) {
        if pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0 {
            pixel[3] = 0;
        }
    }
}

pub(crate) fn repack(
    source: &RgbaSheet,
    descriptors: &[Descriptor],
) -> Result<(RgbaSheet, Vec<Descriptor>), String> {
    pack(source, descriptors, None)
}

pub(crate) fn painted(
    source: &RgbaSheet,
    descriptors: &[Descriptor],
) -> Result<(RgbaSheet, Vec<Descriptor>, Vec<Patch>), String> {
    let mut art = Vec::new();
    let (sheet, descriptors) = pack(source, descriptors, Some(&mut art))?;
    Ok((sheet, descriptors, art))
}

fn pack(
    source: &RgbaSheet,
    descriptors: &[Descriptor],
    mut patches: Option<&mut Vec<Patch>>,
) -> Result<(RgbaSheet, Vec<Descriptor>), String> {
    if source.width as usize != SOURCE_SHEET
        || source.height as usize != SOURCE_SHEET
        || source.pixels.len() != SOURCE_SHEET * SOURCE_SHEET * 4
        || descriptors.len() % 2 != 0
    {
        return Err(
            "modern atlas requires a complete 1024-square PC page sheet and descriptor pairs"
                .into(),
        );
    }
    struct Tile {
        ordinals: Vec<usize>,
        cell: usize,
        width: usize,
        height: usize,
        page: usize,
        source_x: usize,
        source_y: usize,
        dest_x: usize,
        dest_y: usize,
        patch: Option<Patch>,
    }
    let mut tiles: Vec<Tile> = Vec::with_capacity(descriptors.len() / 2);
    let mut unique: HashMap<(usize, usize, usize, usize, usize), usize> = HashMap::new();
    for (ordinal, pair) in descriptors.chunks_exact(2).enumerate() {
        let width = usize::from(pair[0].size[0]);
        let height = usize::from(pair[0].size[1]);
        let page = usize::from(pair[0].page);
        if width == 0
            || height == 0
            || pair[1].size != pair[0].size
            || pair[1].page != pair[0].page
            || page >= 14
        {
            return Err(format!("invalid PDT descriptor pair {ordinal}"));
        }
        // 004292b0 stores bounds one pixel inside the uploaded rectangle.
        let source_x =
            ((pair[0].bounds[0].min(pair[0].bounds[1]) * SOURCE_PAGE as f32).round() as isize - 1)
                .try_into()
                .map_err(|_| format!("negative PDT U at ordinal {ordinal}"))?;
        let source_y =
            ((pair[0].bounds[2].min(pair[0].bounds[3]) * SOURCE_PAGE as f32).round() as isize - 1)
                .try_into()
                .map_err(|_| format!("negative PDT V at ordinal {ordinal}"))?;
        if source_x + width > SOURCE_PAGE || source_y + height > SOURCE_PAGE {
            return Err(format!("PDT image {ordinal} crosses its source page"));
        }
        let cell = (width.max(height) + 2 * GUTTER).next_power_of_two();
        if cell > MIN_ATLAS_WIDTH {
            return Err(format!("PDT image {ordinal} exceeds modern atlas cell"));
        }
        let key = (page, source_x, source_y, width, height);
        if let Some(&index) = unique.get(&key) {
            tiles[index].ordinals.push(ordinal);
            continue;
        }
        let patch = if patches.is_some() && width.max(height) <= 64 {
            let x = (page % 4) * SOURCE_PAGE + source_x;
            let y = (page / 4) * SOURCE_PAGE + source_y;
            let mut pixels = Vec::with_capacity(width * height * 4);
            for row in y..y + height {
                let at = (row * SOURCE_SHEET + x) * 4;
                pixels.extend_from_slice(&source.pixels[at..at + width * 4]);
            }
            texture_pack::scenery([width, height], &pixels).map(|finish| {
                let scale = finish.scale(width, height);
                let cell = (scale * width.max(height) + 2 * GUTTER).next_power_of_two();
                Patch {
                    origin: [0; 2],
                    cell,
                    size: [width, height],
                    scale,
                    finish,
                    source: pixels,
                }
            })
        } else {
            None
        };
        let cell = patch.as_ref().map_or(cell, |p| p.cell);
        unique.insert(key, tiles.len());
        tiles.push(Tile {
            ordinals: vec![ordinal],
            cell,
            width,
            height,
            page,
            source_x,
            source_y,
            dest_x: 0,
            dest_y: 0,
            patch,
        });
    }
    // Descending shelves keep the many 16/32-pixel PC images compact while
    // aligning cell edges at every mip level. Descriptor order is retained.
    tiles.sort_by_key(|tile| std::cmp::Reverse(tile.cell));
    let area: usize = tiles.iter().map(|tile| tile.cell * tile.cell).sum();
    let atlas_width = if area > MIN_ATLAS_WIDTH * MIN_ATLAS_WIDTH {
        MIN_ATLAS_WIDTH * 2
    } else {
        MIN_ATLAS_WIDTH
    };
    let (mut x, mut y, mut row_height) = (0usize, 0usize, 0usize);
    for tile in &mut tiles {
        if x + tile.cell > atlas_width {
            y += row_height;
            x = 0;
            row_height = 0;
        }
        tile.dest_x = x;
        tile.dest_y = y;
        x += tile.cell;
        row_height = row_height.max(tile.cell);
    }
    let height = (y + row_height).max(1).next_power_of_two();
    if height > 4096 {
        // Preserve the PC route when a custom source pack has no room to
        // enlarge these cells. No patch has been published at this point.
        if patches.is_some() {
            bevy::log::warn!("Scenery texture budget exceeded. Keeping PC atlas.");
            return repack(source, descriptors);
        }
        return Err(format!(
            "modern PDT atlas would require {atlas_width}x{height} from {} unique tiles ({} source descriptor pairs)",
            tiles.len(),
            descriptors.len() / 2,
        ));
    }
    bevy::log::info!(
        "modern PDT atlas: {} descriptor pairs share {} unique cells; {}x{} base={} MiB",
        descriptors.len() / 2,
        tiles.len(),
        atlas_width,
        height,
        atlas_width * height * 4 / (1024 * 1024),
    );
    let mut pixels = vec![0u8; atlas_width * height * 4];
    let mut output = descriptors.to_vec();
    for tile in tiles {
        let scale = tile.patch.as_ref().map_or(1, |p| p.scale) as f32;
        if let (Some(mut patch), Some(list)) = (tile.patch, patches.as_deref_mut()) {
            patch.origin = [tile.dest_x, tile.dest_y];
            patch.apply(&mut pixels, atlas_width, GUTTER, false);
            list.push(patch);
        } else {
            let src_base_x = (tile.page % 4) * SOURCE_PAGE + tile.source_x;
            let src_base_y = (tile.page / 4) * SOURCE_PAGE + tile.source_y;
            for cy in 0..tile.cell {
                let sy = cy.saturating_sub(GUTTER).min(tile.height - 1);
                for cx in 0..tile.cell {
                    let sx = cx.saturating_sub(GUTTER).min(tile.width - 1);
                    let src = ((src_base_y + sy) * SOURCE_SHEET + src_base_x + sx) * 4;
                    let dst = ((tile.dest_y + cy) * atlas_width + tile.dest_x + cx) * 4;
                    pixels[dst..dst + 4].copy_from_slice(&source.pixels[src..src + 4]);
                }
            }
        }
        for &ordinal in &tile.ordinals {
            for (index, descriptor) in output[ordinal * 2..ordinal * 2 + 2].iter_mut().enumerate() {
                let old = descriptors[ordinal * 2 + index];
                for side in 0..2 {
                    let local = old.bounds[side] * SOURCE_PAGE as f32 - tile.source_x as f32;
                    // Existing mesh loaders divide (page + bound) by four.
                    // Store four times sheet-normalized UVs with page zero.
                    descriptor.bounds[side] = 4.0
                        * ((tile.dest_x + GUTTER) as f32 / atlas_width as f32
                            + local * scale / atlas_width as f32);
                }
                for side in 2..4 {
                    let local = old.bounds[side] * SOURCE_PAGE as f32 - tile.source_y as f32;
                    descriptor.bounds[side] = 4.0
                        * ((tile.dest_y + GUTTER) as f32 / height as f32
                            + local * scale / height as f32);
                }
                descriptor.page = 0;
            }
        }
    }
    Ok((
        RgbaSheet {
            width: atlas_width as u32,
            height: height as u32,
            pixels,
        },
        output,
    ))
}

/// GPU bindings belong to one scene or actor generation. The first
/// attachment already contains the original art, so it only needs filtering
/// if the pack is off. Changes to filtering alone don't repaint the image.
#[derive(Default)]
pub(crate) struct Bindings {
    cells: Vec<(Handle<Image>, Vec<Patch>)>,
    applied: Option<(bool, bool)>,
}

impl Bindings {
    pub(crate) fn register(&mut self, image: &Handle<Image>, patches: &[Patch]) {
        if !self.cells.iter().any(|(other, _)| other == image) {
            self.cells.push((image.clone(), patches.to_vec()));
            self.applied = None;
        }
    }

    pub(crate) fn apply(
        &mut self,
        images: &mut Assets<Image>,
        settings: &crate::remaster_rendering::RemasterRenderingSettings,
        kind: &'static str,
    ) {
        let hd = settings.modern_raster && settings.hd_textures;
        let filter_on = settings.anisotropic_atlases;
        if self.applied == Some((hd, filter_on)) {
            return;
        }
        let repaint = self.applied.map_or(hd, |(before, _)| hd != before);
        let mut count = 0;
        for (handle, patches) in &self.cells {
            if let Some(mut image) = images.get_mut(handle) {
                filter(&mut image, filter_on);
                if !patches.is_empty() && repaint {
                    switch(&mut image, patches, hd);
                }
                count += patches.len();
            }
        }
        self.applied = Some((hd, filter_on));
        bevy::log::info!("Afterglow {kind} texture pack enabled={hd} cells={count}");
    }
}

pub(crate) fn filter(image: &mut Image, anisotropic: bool) {
    if let ImageSampler::Descriptor(sampler) = &mut image.sampler {
        sampler.set_anisotropic_filter(if anisotropic { 8 } else { 1 });
    }
}

/// Update only cells with known replacement art. The Bevy handle, every
/// material that shares it and all PC descriptor references stay the same.
pub(crate) fn switch(image: &mut Image, patches: &[Patch], hd: bool) {
    let width = image.width() as usize;
    let height = image.height() as usize;
    let Some(data) = image.data.as_mut() else {
        return;
    };
    let (base, mip) = data.split_at_mut(width * height * 4);
    for patch in patches {
        patch.apply(base, width, GUTTER, hd);
        for y in patch.origin[1] / 2..(patch.origin[1] + patch.cell) / 2 {
            for x in patch.origin[0] / 2..(patch.origin[0] + patch.cell) / 2 {
                let at = 4 * (y * (width / 2) + x);
                mip[at..at + 4].copy_from_slice(&mip_texel(base, width, x, y));
            }
        }
    }
}

fn mip_texel(current: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let mut result = [0u8; 4];
    let mut alpha = 0.0;
    let mut premultiplied = [0.0f32; 3];
    for dy in 0..2 {
        for dx in 0..2 {
            let at = ((2 * y + dy) * width + 2 * x + dx) * 4;
            let a = current[at + 3] as f32 / 255.;
            alpha += a;
            for channel in 0..3 {
                premultiplied[channel] += (current[at + channel] as f32 / 255.).powf(2.2) * a;
            }
        }
    }
    if alpha > 0. {
        for channel in 0..3 {
            result[channel] =
                ((premultiplied[channel] / alpha).powf(1. / 2.2) * 255.).round() as u8;
        }
    }
    result[3] = ((alpha / 4.) * 255.).round() as u8;
    result
}

/// Build only the base and first mip. The 16-pixel base gutter remains eight
/// texels at mip one, where this sampler caps the level of detail.
pub(crate) fn image(sheet: &RgbaSheet) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: sheet.width,
            height: sheet.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        sheet.pixels.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let mut width = sheet.width as usize;
    let mut height = sheet.height as usize;
    let mut current = sheet.pixels.clone();
    let mut data = current.clone();
    for _ in 1..MIP_LEVELS {
        let next_width = (width / 2).max(1);
        let next_height = (height / 2).max(1);
        let mut next = vec![0u8; next_width * next_height * 4];
        for y in 0..next_height {
            for x in 0..next_width {
                let at = (y * next_width + x) * 4;
                next[at..at + 4].copy_from_slice(&mip_texel(&current, width, x, y));
            }
        }
        data.extend_from_slice(&next);
        current = next;
        width = next_width;
        height = next_height;
    }
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = MIP_LEVELS;
    // Bevy 0.20's update of an existing COPY_DST texture writes only mip 0.
    // Recreate switchable atlases on change so wgpu uploads the whole chain.
    // create_texture_with_data adds its own COPY_DST for that first upload.
    image.texture_descriptor.usage.remove(TextureUsages::COPY_DST);
    let mut sampler = ImageSamplerDescriptor::linear();
    sampler.set_anisotropic_filter(8);
    sampler.lod_max_clamp = (MIP_LEVELS - 1) as f32;
    image.sampler = ImageSampler::Descriptor(sampler);
    image
}


