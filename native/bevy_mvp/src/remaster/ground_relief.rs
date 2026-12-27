//! Static, recessed ground geometry. Asphalt uses our own height map. Stone
//! seams are found on load in the player's PC tiles and get our own bevel.
//! A PC map square is one metre. Keep the exact four outer edges of every
//! source quad so flat neighbours never meet a T-junction. The reference
//! plane is the top of the surface, including the original prop supports.

use crate::modern_texture_atlas::texture_pack::Relief;
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    mesh::Indices,
    prelude::*,
    render::render_resource::PrimitiveTopology,
};
use std::sync::OnceLock;



const PAVING: &[u8] = include_bytes!("../../art/afterglow/paving-height.png");

fn road() -> &'static Image {
    static ROAD: OnceLock<Image> = OnceLock::new();
    ROAD.get_or_init(|| {
        Image::from_buffer(
            PAVING,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            false,
            ImageSampler::default(),
            RenderAssetUsages::MAIN_WORLD,
        )
        .expect("packaged ground heights must be a valid PNG")
    })
}

const TILE: usize = 32;
const CELLS: usize = 4;
const CELL: usize = TILE / CELLS;
/// Interior quarter-metre lattice edges: three lines of four, on two axes.
const EDGES: usize = 2 * (CELLS - 1) * CELLS;

/// Lattice edge as (runs along X, line 1..=3, cell along the line).
fn edge(index: usize) -> (bool, usize, usize) {
    let line = index / CELLS;
    (line >= CELLS - 1, line % (CELLS - 1) + 1, index % CELLS)
}

/// Evidence for painted seams, pooled over all the stone tiles of a stage.
/// Every tile shares one layout at a known turn, but has its own baked light.
/// Nothing about the layout is stored here or in the build.
#[derive(Default)]
pub(super) struct SeamEvidence {
    score: [f32; EDGES],
    tiles: usize,
}

impl SeamEvidence {
    /// A seam is a dark texel followed by a lit one, across a lattice line.
    /// Smooth light and stains do not have both. `pixels` is the RGBA tile
    /// in the orientation that `turns` describes.
    pub(super) fn add(&mut self, pixels: &[u8], turns: u8) {
        if pixels.len() != TILE * TILE * 4 {
            return;
        }
        let luma = |mut x: usize, mut y: usize| {
            for _ in 0..turns % 4 {
                (x, y) = (TILE - 1 - y, x);
            }
            let at = 4 * (y * TILE + x);
            let [r, g, b] = [0, 1, 2].map(|i| pixels[at + i] as f32);
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        for (index, total) in self.score.iter_mut().enumerate() {
            let (along_x, line, cell) = edge(index);
            // Skip the corner texels, where another seam can cross.
            for step in 1..CELL - 1 {
                let q: [f32; 6] = std::array::from_fn(|i| {
                    let across = line * CELL + i - 3;
                    let along = cell * CELL + step;
                    if along_x {
                        luma(along, across)
                    } else {
                        luma(across, along)
                    }
                });
                let level = (q.iter().sum::<f32>() / 6.).max(1.);
                let wide = (q[0] + q[1]) / 2. - q[2] + q[3] - (q[4] + q[5]) / 2.;
                let near = q[1] - 3. * q[2] + 3. * q[3] - q[4];
                *total += (wide + 0.5 * near) / level / (CELL - 2) as f32;
            }
        }
        self.tiles += 1;
    }

    /// One tile alone is too noisy to trust, so it keeps a level face.
    pub(super) fn seams(&self) -> Seams {
        const VISIBLE: f32 = 0.10;
        Seams(
            self.score
                .map(|sum| self.tiles >= 2 && sum / self.tiles as f32 > VISIBLE),
        )
    }
}

/// Which lattice edges are open, before any turn or mirror.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Seams([bool; EDGES]);

impl Seams {
    fn height(&self, p: Vec2) -> f32 {
        let mut distance = f32::MAX;
        for (index, _) in self.0.iter().enumerate().filter(|&(_, &open)| open) {
            let (along_x, line, cell) = edge(index);
            let q = if along_x { Vec2::new(p.y, p.x) } else { p };
            let start = cell as f32 / CELLS as f32;
            let end = (cell + 1) as f32 / CELLS as f32;
            let nearest = Vec2::new(line as f32 / CELLS as f32, q.y.clamp(start, end));
            distance = distance.min(q.distance(nearest));
        }
        // A rounded groove, 14 mm wide. The mesh samples it 4 mm from the
        // centre, about as deep as the mortar shared between two tiles.
        let t = (distance / 0.007).min(1.);
        -0.0035 * (1. - t * t * (3. - 2. * t))
    }
}

fn elevation(surface: Relief, seams: &Seams, mut p: Vec2, mirror: [bool; 2]) -> f32 {
    match surface {
        Relief::Flagstone(turns) => {
            if mirror[0] {
                p.x = 1. - p.x;
            }
            if mirror[1] {
                p.y = 1. - p.y;
            }
            for _ in 0..turns {
                p = Vec2::new(p.y, 1. - p.x);
            }
            seams.height(p)
        }
        Relief::Aggregate => aggregate(p),
    }
}

/// Average a small footprint in the data texture, in linear height units.
/// Never use the PC colour tile as height. It contains paint and baked light.
fn aggregate(p: Vec2) -> f32 {
    let image = road();
    let width = image.width() as usize;
    let bytes = image.data.as_deref().unwrap();
    // Follow the same atlas inset as texture_pack::material_sample.
    // The continuous outer half texel is rendered by adjacent strips.
    let margin = 0.5 / 32.;
    let p = Vec2::splat(margin) + p * (1. - 2. * margin);
    let texel = Vec2::splat(5.) + p * (width / 2 - 12) as f32;
    let [x, y] = texel.as_uvec2().to_array().map(|v| v as usize);
    let mut sum = 0u32;
    for sy in y - 2..=y + 2 {
        for sx in x - 2..=x + 2 {
            sum += bytes[4 * (sy * width + sx)] as u32;
        }
    }
    -0.0025 * (1. - sum as f32 / 25. / 140.).clamp(0., 1.)
}

struct Sample {
    y: f32,
    normal: Vec3,
}

pub(super) struct Patch {
    pub(super) stone: bool,
    axis: Vec<f32>,
    samples: Vec<Sample>,
}

impl Patch {
    /// Build once per distinct tile, never on the animation clock.
    pub(super) fn new(surface: Relief, seams: &Seams, mirror: [bool; 2]) -> Self {
        let mut axis = match surface {
            Relief::Flagstone(_) => {
                // Spend vertices on the two shoulders of each 1/4 m joint.
                let mut axis = vec![0.004, 0.011, 0.989, 0.996];
                // Between joints the face is level, so keep one sample at
                // each stone centre and spend the rest along the bevels.
                axis.extend((1..8).map(|i| i as f32 / 8.));
                for joint in [0.25, 0.50, 0.75] {
                    for d in [0.004, 0.011, 0.022] {
                        axis.extend([joint - d, joint + d]);
                    }
                }
                axis
            }
            Relief::Aggregate => (1..20).map(|i| i as f32 / 20.).collect(),
        };
        axis.sort_by(f32::total_cmp);
        let n = axis.len();
        let mut samples = Vec::with_capacity(n * n);
        for (j, &v) in axis.iter().enumerate() {
            for (i, &u) in axis.iter().enumerate() {
                // A flat border also protects the asphalt's source half-texel joins.
                let y = if i == 0 || j == 0 || i + 1 == n || j + 1 == n {
                    0.
                } else {
                    elevation(surface, seams, Vec2::new(u, v), mirror)
                };
                samples.push(Sample { y, normal: Vec3::Y });
            }
        }
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let k = j * n + i;
                let (sx, sz) = match surface {
                    Relief::Aggregate => {
                        // Five centimetres between vertices is enough for
                        // the road profile. Sample the individual grains over
                        // a centimetre for the normal of the rain film.
                        let p = Vec2::new(axis[i], axis[j]);
                        let slope = |axis: Vec2| {
                            let dp = axis * 0.005;
                            let low = elevation(surface, seams, p - dp, mirror);
                            let high = elevation(surface, seams, p + dp, mirror);
                            (high - low) / (0.01 * (1. - 1. / 32.))
                        };
                        (slope(Vec2::X), slope(Vec2::Y))
                    }
                    Relief::Flagstone(_) => (
                        (samples[k + 1].y - samples[k - 1].y) / (axis[i + 1] - axis[i - 1]),
                        (samples[k + n].y - samples[k - n].y) / (axis[j + 1] - axis[j - 1]),
                    ),
                };
                samples[k].normal = Vec3::new(-sx, 1., -sz).normalize();
            }
        }
        Self {
            stone: matches!(surface, Relief::Flagstone(_)),
            axis,
            samples,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Tile<'a> {
    pub patch: &'a Patch,
    pub flip: [bool; 2],
    /// One decision per shared corner, in map order. Both neighbours
    /// interpolate between the exact same endpoint heights.
    pub joints: [bool; 4],
}

#[derive(Default)]
pub(super) struct GroundMesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    finish: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl GroundMesh {
    pub(super) fn quad(
        &mut self,
        start: Vec2,
        end: Vec2,
        uv0: Vec2,
        uv1: Vec2,
        finish: [f32; 2],
        relief: Option<Tile<'_>>,
    ) {
        let base = self.positions.len() as u32;
        let mut emit = |p: Vec2, y: f32, normal: Vec3| {
            let position = start + p * (end - start) - Vec2::splat(32.);
            self.positions.push([position.x, y, position.y]);
            self.normals.push(normal.to_array());
            self.uv.push((uv0 + p * (uv1 - uv0)).to_array());
            self.finish.push(finish);
        };
        let corners = relief.map_or([0.; 4], |t| {
            t.joints.map(|join| if join { -0.0024 } else { 0. })
        });
        for (p, h) in [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE]
            .into_iter()
            .zip(corners)
        {
            emit(p, h, Vec3::Y);
        }
        let Some(Tile {
            patch: tile, flip, ..
        }) = relief
        else {
            self.indices.extend([3, 1, 2, 0, 2, 1].map(|i| base + i));
            return;
        };
        let n = tile.axis.len();
        let index = |i, backwards| if backwards { n - 1 - i } else { i };
        let first = base + 4;
        let vertex = |x: usize, z: usize| first + (z * n + x) as u32;
        for (z, &v) in tile.axis.iter().enumerate() {
            for (x, &u) in tile.axis.iter().enumerate() {
                let s = &tile.samples[index(z, flip[1]) * n + index(x, flip[0])];
                let mut normal = s.normal;
                if flip[0] {
                    normal.x = -normal.x;
                }
                if flip[1] {
                    normal.z = -normal.z;
                }
                let mut height = s.y;
                if tile.stone && (x == 0 || x == n - 1 || z == 0 || z == n - 1) {
                    let [a, b, c, d] = corners;
                    let edge = (a + (b - a) * u) * (1. - v) + (c + (d - c) * u) * v;
                    height = edge * 0.5;
                    let slope = edge / tile.axis[1];
                    normal = Vec3::new(
                        if x == 0 {
                            slope
                        } else if x == n - 1 {
                            -slope
                        } else {
                            0.
                        },
                        1.,
                        if z == 0 {
                            slope
                        } else if z == n - 1 {
                            -slope
                        } else {
                            0.
                        },
                    )
                    .normalize();
                }
                emit(Vec2::new(u, v), height, normal);
                if x > 0 && z > 0 {
                    let [a, b, c, d] = [
                        vertex(x - 1, z - 1),
                        vertex(x, z - 1),
                        vertex(x - 1, z),
                        vertex(x, z),
                    ];
                    self.indices.extend([d, b, c, a, c, b]);
                }
            }
        }
        // Join each unsplit outer edge to its row of interior samples.
        // The two fans meet at the centre of the row.
        let m = n - 1;
        for (side, a, b) in [(0, 0, 2), (1, 2, 3), (2, 3, 1), (3, 1, 0)] {
            let inside = |i| match side {
                0 => vertex(0, i),
                1 => vertex(i, m),
                2 => vertex(m, m - i),
                _ => vertex(m - i, 0),
            };
            self.indices.extend([base + a, base + b, inside(m / 2)]);
            for i in 0..m {
                let anchor = if i < m / 2 { a } else { b };
                self.indices
                    .extend([base + anchor, inside(i + 1), inside(i)]);
            }
        }
    }

    pub(super) fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_indices(Indices::U32(self.indices))
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.finish)
    }
}
