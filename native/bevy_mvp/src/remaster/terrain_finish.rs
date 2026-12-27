//! Keep the source plane and the PC MPD's palette, holes and orientations.
//! Repeating high-resolution images by UV avoids duplicating an 80+ megapixel
//! sheet for every stage. Only a surface with an explicit material is replaced.
use super::{GameArt, TerrainRenderAssets, ground_relief};
use crate::{
    modern_texture_atlas::{
        self,
        texture_pack::{self, Patch},
    },
    remaster_rendering::RemasterRenderingSettings,
};
use bevy::prelude::*;
use fighting_force_pc_core::pc_assets::RgbaSheet;
use std::collections::HashMap;

const MAP: usize = 64;
const TILE: usize = 32;
const SIDE: usize = MAP * TILE;
const CELL: usize = 256;
const COLUMNS: usize = 8;
const PAD: usize = 16;
const SCALE: usize = (CELL - 2 * PAD) / TILE;

#[derive(Clone, Copy)]
struct Placement {
    index: usize,
    flip: [bool; 2],
}

pub(super) fn mirror(tile: &[u8], flip: [bool; 2]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(tile.len());
    for y in 0..TILE {
        let sy = if flip[1] { TILE - 1 - y } else { y };
        for x in 0..TILE {
            let sx = if flip[0] { TILE - 1 - x } else { x };
            let at = (sy * TILE + sx) * 4;
            pixels.extend_from_slice(&tile[at..at + 4]);
        }
    }
    pixels
}

// world_aligned_terrain negates both pixel indices around the midpoint.
// In that representation the *last* pixel of the previous tile lies at
// each 32-pixel boundary. Include the +1 offset here and in mesh positions.
pub(super) fn tile_from_plane(art: &RgbaSheet, x: usize, y: usize, tile: &mut [u8]) {
    for row in 0..TILE {
        let sy = (y * TILE + 1 + row) % SIDE;
        let start = sy * SIDE * 4;
        let sx = x * TILE + 1;
        let count = (SIDE - sx).min(TILE) * 4;
        let out = &mut tile[row * TILE * 4..(row + 1) * TILE * 4];
        out[..count].copy_from_slice(&art.pixels[start + sx * 4..start + sx * 4 + count]);
        if count < out.len() {
            out[count..].copy_from_slice(&art.pixels[start..start + 4]);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Options {
    hd: bool,
    relief: bool,
    anisotropic: bool,
}

/// Nominal perceptual roughness and rain retention for the decoded tile.
/// The material shader adds local variation from the roughness atlas.
/// UV1 is constant within a tile, including the narrow shared borders.
fn optical_finish(kind: Option<texture_pack::Finish>) -> [f32; 2] {
    use texture_pack::Finish::*;
    match kind {
        Some(Marble) => [0.31, 0.],
        Some(Ivory) => [0.39, 0.],
        Some(Carpet) => [0.91, 0.],
        Some(Asphalt) => [0.72, 1.],
        Some(Grass) => [0.94, 0.],
        _ => [0.45, 1.],
    }
}

fn build(art: &RgbaSheet, relief: bool) -> Option<(Mesh, Image, usize, usize)> {
    if art.width as usize != SIDE
        || art.height as usize != SIDE
        || art.pixels.len() != SIDE * SIDE * 4
    {
        return None;
    }
    let mut seen = HashMap::new();
    let mut cells = Vec::new();
    let mut shapes = Vec::new();
    let mut evidence = ground_relief::SeamEvidence::default();
    let mut map = Vec::with_capacity(MAP * MAP);
    let mut tile = vec![0; TILE * TILE * 4];
    let mut painted = 0;
    for row in 0..MAP {
        for col in 0..MAP {
            tile_from_plane(art, col, row, &mut tile);
            let key = texture_pack::fingerprint([TILE, TILE], &tile);
            if let Some(&placement) = seen.get(&key) {
                map.push(placement);
                continue;
            }
            if cells.len() > MAP {
                return None;
            }
            let index = cells.len();
            let mut finish = None;
            let mut shape = None;
            // Cache all MPD mirror variants the first time a tile appears.
            for flip in [[false, false], [true, false], [false, true], [true, true]] {
                let variant = mirror(&tile, flip);
                let hash = texture_pack::fingerprint([TILE, TILE], &variant);
                seen.entry(hash).or_insert(Placement { index, flip });
                finish = finish.or_else(|| texture_pack::floor(&hash));
                if relief && shape.is_none() {
                    shape = texture_pack::relief(&hash).map(|surface| (surface, flip));
                    if let Some((texture_pack::Relief::Flagstone(turns), _)) = shape {
                        evidence.add(&variant, turns);
                    }
                }
            }
            map.push(seen[&key]);
            painted += usize::from(finish.is_some());
            shapes.push(shape);
            cells.push((tile.clone(), finish));
        }
    }
    let seams = evidence.seams();
    let patches: Vec<_> = shapes
        .into_iter()
        .map(|shape| shape.map(|(surface, flip)| ground_relief::Patch::new(surface, &seams, flip)))
        .collect();
    let recessed = patches.iter().flatten().count();
    if painted == 0 && recessed == 0 {
        return None;
    }
    let width = COLUMNS * CELL;
    let packed_height = (cells.len().div_ceil(COLUMNS) * CELL).next_power_of_two();
    // The original asphalt has painted light gradients that cross cell edges.
    // Clamping each new tile separately would turn those gradients into a
    // straight cut. Retain the original continuous half-texel on either side
    // of such joins. It fits below the packed cells and shares their material.
    let continuous: Vec<_> = cells
        .iter()
        .map(|(_, surface)| matches!(surface, Some(texture_pack::Finish::Asphalt)))
        .collect();
    let join = continuous.iter().any(|&enabled| enabled);
    let height = packed_height + if join { SIDE } else { 0 };
    let sizes = cells
        .iter()
        .map(|(_, art)| if art.is_some() { SCALE * TILE } else { TILE })
        .collect::<Vec<_>>();
    let finishes: Vec<_> = cells
        .iter()
        .map(|(_, tile)| optical_finish(*tile))
        .collect();
    let image = if painted == 0 {
        // Relief-only materials keep the original continuous colour sheet.
        super::pc_surface(art).image
    } else {
        let mut pixels = vec![0u8; width * height * 4];
        if join {
            debug_assert_eq!(width, SIDE);
            pixels[packed_height * width * 4..].copy_from_slice(&art.pixels);
        }
        for (i, (source, finish)) in cells.into_iter().enumerate() {
            let origin = [i % COLUMNS * CELL, i / COLUMNS * CELL];
            if let Some(finish) = finish {
                let patch = Patch {
                    origin,
                    cell: CELL,
                    size: [TILE, TILE],
                    scale: SCALE,
                    finish,
                    source,
                };
                patch.apply(&mut pixels, width, PAD, true);
            } else {
                // Respect mods and color keys, including out-of-map transparent cells.
                for y in 0..TILE + 2 * PAD {
                    for x in 0..TILE + 2 * PAD {
                        let dest = 4 * ((origin[1] + y) * width + origin[0] + x);
                        let at = 4
                            * (y.saturating_sub(PAD).min(TILE - 1) * TILE
                                + x.saturating_sub(PAD).min(TILE - 1));
                        pixels[dest..dest + 4].copy_from_slice(&source[at..at + 4]);
                    }
                }
            }
        }
        modern_texture_atlas::image(&RgbaSheet {
            width: width as u32,
            height: height as u32,
            pixels,
        })
    };
    let mut mesh = ground_relief::GroundMesh::default();
    // Sink a shared mortar seam only where every cell meeting its endpoint
    // has the same paving. At a material transition the height returns to zero.
    let stone_joint = |x: usize, y: usize| {
        !join
            && x > 0
            && y > 0
            && x < MAP - 1
            && y < MAP - 1
            && [y - 1, y].into_iter().all(|row| {
                [x - 1, x].into_iter().all(|col| {
                    let cell = map[row * MAP + col];
                    patches[cell.index]
                        .as_ref()
                        .is_some_and(|patch| patch.stone)
                })
            })
    };
    // The two slivers at the map edges share the wrapping tile.
    for row in 0..=MAP {
        for col in 0..=MAP {
            let Placement { index, flip } =
                map[((row + MAP - 1) % MAP) * MAP + (col + MAP - 1) % MAP];
            let lo = Vec2::new(col as f32, row as f32) - Vec2::splat(1. - 1. / TILE as f32);
            let origin = Vec2::new(
                (index % COLUMNS * CELL + PAD) as f32,
                (index / COLUMNS * CELL + PAD) as f32,
            );
            let extent = Vec2::new(width as f32, height as f32);
            let mut quad = |start: Vec2, end: Vec2, shared: bool| {
                let start = start.clamp(Vec2::ZERO, Vec2::splat(MAP as f32));
                let end = end.clamp(Vec2::ZERO, Vec2::splat(MAP as f32));
                if start.cmpge(end).any() {
                    return;
                }
                let uv = |p: Vec2| {
                    if painted == 0 {
                        return p / MAP as f32;
                    }
                    let texel = if shared {
                        p * TILE as f32 + Vec2::Y * packed_height as f32
                    } else {
                        let mut local = p - lo;
                        if flip[0] {
                            local.x = 1. - local.x;
                        }
                        if flip[1] {
                            local.y = 1. - local.y;
                        }
                        origin + local * sizes[index] as f32
                    };
                    texel / extent
                };
                // Never stretch a whole displacement map onto an edge strip
                // or onto the two slivers of a wrapping tile.
                let patch = patches[index]
                    .as_ref()
                    .filter(|_| {
                        !shared
                            && (end - start).min_element() >= 1. - 1. / TILE as f32
                            && col > 0
                            && col < MAP
                            && row > 0
                            && row < MAP
                    })
                    .map(|patch| ground_relief::Tile {
                        patch,
                        flip,
                        joints: if patch.stone {
                            [
                                stone_joint(col - 1, row - 1),
                                stone_joint(col, row - 1),
                                stone_joint(col - 1, row),
                                stone_joint(col, row),
                            ]
                        } else {
                            [false; 4]
                        },
                    });
                mesh.quad(start, end, uv(start), uv(end), finishes[index], patch);
            };
            let hi = lo + Vec2::ONE;
            if !join {
                quad(lo, hi, false);
                continue;
            }
            // Split at identical coordinates on both sides of every edge.
            // Long edges against two shorter ones left pinholes in motion.
            let margin = 0.5 / TILE as f32;
            let cuts = [0., margin, 1. - margin, 1.];
            for (y, v) in cuts.windows(2).enumerate() {
                for (x, u) in cuts.windows(2).enumerate() {
                    quad(
                        lo + Vec2::new(u[0], v[0]),
                        lo + Vec2::new(u[1], v[1]),
                        continuous[index] && (x != 1 || y != 1),
                    );
                }
            }
        }
    }
    Some((mesh.finish(), image, painted, recessed))
}

pub(crate) fn apply(
    settings: Option<Res<RemasterRenderingSettings>>,
    art: Option<Res<GameArt>>,
    owned: Option<ResMut<TerrainRenderAssets>>,
    images: Option<ResMut<Assets<Image>>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
) {
    let (Some(settings), Some(art), Some(mut owned), Some(mut images), Some(mut meshes)) =
        (settings, art, owned, images, meshes)
    else {
        return;
    };
    let hd = settings.modern_raster && settings.hd_textures;
    let options = Options {
        hd,
        relief: settings.displaced_ground(),
        anisotropic: hd && settings.anisotropic_atlases,
    };
    if owned.finish == options {
        return;
    }
    let (Some(mut mesh), Some(mut image)) =
        (meshes.get_mut(&owned.mesh), images.get_mut(&owned.image))
    else {
        return;
    };
    if hd && owned.finish.hd && options.relief == owned.finish.relief {
        // Changing the filter alone must not regenerate the ground mesh.
        modern_texture_atlas::filter(&mut image, options.anisotropic);
        owned.finish = options;
        return;
    }
    owned.finish = options;
    if hd && let Some((surface, mut atlas, count, recessed)) = build(&art.terrain, options.relief) {
        if count > 0 {
            modern_texture_atlas::filter(&mut atlas, settings.anisotropic_atlases);
        }
        *image = atlas;
        *mesh = surface;
        info!(
            "Afterglow ground texture pack enabled cells={count} relief={recessed} vertices={}",
            mesh.count_vertices()
        );
    } else {
        let source = super::pc_surface(&art.terrain);
        *image = source.image;
        *mesh = source.mesh;
        info!("PC ground restored");
    }
}
