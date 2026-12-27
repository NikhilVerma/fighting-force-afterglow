//! Art direction is keyed to the decoded PC image. A new page allocation,
//! alias or reversed descriptor cannot change which surface gets the art.
//! Only the presentation layer uses this table. Unknown tiles stay untouched.
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
};
use std::{collections::HashMap, sync::OnceLock};

const INDEX: &str = include_str!("../../art/afterglow/textures.index");
const SHEETS: [&[u8]; 4] = [
    include_bytes!("../../art/afterglow/paving.png"),
    include_bytes!("../../art/afterglow/fixtures.png"),
    include_bytes!("../../art/afterglow/city.png"),
    include_bytes!("../../art/afterglow/wardrobe.png"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Finish {
    Asphalt,
    Ivory,
    Marble,
    Concrete,
    Brass,
    Fire,
    Crate,
    Glass,
    Terminal,
    Offices,
    Metal,
    Grass,
    Carpet,
    Plaid,
    Denim,
    Suit,
    Leather,
}

impl Finish {
    fn from_name(name: &str) -> Option<Self> {
        use Finish::*;
        Some(match name {
            "asphalt" => Asphalt,
            "ivory" => Ivory,
            "marble" => Marble,
            "concrete" => Concrete,
            "brass" => Brass,
            "fire" => Fire,
            "crate" => Crate,
            "glass" => Glass,
            "terminal" => Terminal,
            "offices" => Offices,
            "metal" => Metal,
            "grass" => Grass,
            "carpet" => Carpet,
            "plaid" => Plaid,
            "denim" => Denim,
            "suit" => Suit,
            "leather" => Leather,
            _ => return None,
        })
    }

    fn quadrant(self) -> (usize, usize) {
        use Finish::*;
        match self {
            Asphalt => (0, 0),
            Ivory => (0, 1),
            Marble => (0, 2),
            Concrete => (0, 3),
            Fire => (1, 0),
            Crate => (1, 1),
            Glass => (1, 2),
            Terminal => (1, 3),
            Offices => (2, 0),
            Metal | Brass => (2, 1),
            Grass => (2, 2),
            Carpet => (2, 3),
            Plaid => (3, 0),
            Denim => (3, 1),
            Suit => (3, 2),
            Leather => (3, 3),
        }
    }

    /// A replacement for painted signage has its own colors. On large repeating
    /// materials the low frequency light and markings belong to the PC tile.
    fn paint(self, original: Vec3, texel: Vec3, uv: Vec2) -> Vec3 {
        use Finish::*;
        match self {
            Fire => return texel * 0.94,
            Crate => return texel * 0.65,
            Glass => return texel * 0.65 + original * 0.19,
            Terminal => return texel * 0.84,
            Offices => return texel * 0.79 + original * 0.17,
            Grass => return texel * 0.71 + original * 0.21,
            _ => (),
        }
        // Vary material response, not the illumination already baked into
        // these surfaces. Preserve reflective paint on road stripes.
        let luma = texel.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let (mid, contrast, tint) = match self {
            Asphalt => (48., 0.92, 0.28),
            Marble => (42., 0.84, 0.14),
            Ivory => (213., 1.7, 0.08),
            Concrete => (134., 1.25, 0.13),
            Metal => (41., 1.1, 0.25),
            Brass => (41., 0.85, 0.0),
            Carpet => (46., 0.90, 0.16),
            Plaid => (130., 0.70, 0.03),
            Denim => (72., 0.38, 0.08),
            Suit => (30., 0.48, 0.04),
            Leather => (60., 0.50, 0.02),
            _ => unreachable!(),
        };
        let relief = ((luma - mid) / mid * contrast).clamp(-0.53, 1.25);
        let edge = uv.min(Vec2::ONE - uv).min_element();
        let coverage = match self {
            Carpet => 1.0,
            // Meet the uninterrupted source gradient at the first and last
            // source texel centers, where the terrain uses shared filtering.
            Asphalt => ((edge - 0.5 / 32.) * 26.).clamp(0., 1.),
            _ => (edge * 25.).min(1.),
        };
        let pigment = texel - Vec3::splat(luma);
        let light = if self == Asphalt {
            1. - (original.max_element() / 275.).powi(3)
        } else {
            1.
        };
        let change = (original + Vec3::splat(10.)) * relief + pigment * tint;
        original + change * coverage * light
    }

    pub(super) fn scale(self, width: usize, height: usize) -> usize {
        // Odd factors align all source texel centers. Leave extruded gutters
        // inside power-of-two cells, even for an oblique view.
        let max_side = match self {
            Self::Fire
            | Self::Crate
            | Self::Offices
            | Self::Terminal
            | Self::Marble
            | Self::Glass
            | Self::Grass => 224,
            _ => 96,
        };
        let n = (max_side / width.max(height)).max(1);
        n - usize::from(n % 2 == 0)
    }
}

type Table = HashMap<blake3::Hash, Finish>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Relief {
    /// Clockwise quarter turns in the original image, before MPD mirroring.
    Flagstone(u8),
    Aggregate,
}

#[derive(Default)]
struct Catalog {
    floor: Table,
    scene: Table,
    relief: HashMap<blake3::Hash, Relief>,
}

fn catalog() -> &'static Catalog {
    static TABLE: OnceLock<Catalog> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut catalog = Catalog::default();
        for line in INDEX.lines() {
            let mut fields = line.split_whitespace();
            let group = fields.next();
            let Some(hash) = fields.next().and_then(|s| blake3::Hash::from_hex(s).ok()) else {
                continue;
            };
            let Some(name) = fields.next() else { continue };
            if group == Some("relief") {
                let relief = match name {
                    "stone-0" => Relief::Flagstone(0),
                    "stone-90" => Relief::Flagstone(1),
                    "stone-180" => Relief::Flagstone(2),
                    "stone-270" => Relief::Flagstone(3),
                    "aggregate" => Relief::Aggregate,
                    _ => continue,
                };
                catalog.relief.insert(hash, relief);
                continue;
            }
            let Some(finish) = Finish::from_name(name) else {
                continue;
            };
            match group {
                Some("scene") => catalog.scene.insert(hash, finish),
                Some("floor") => catalog.floor.insert(hash, finish),
                _ => continue,
            };
        }
        catalog
    })
}

pub(crate) fn fingerprint(dim: [usize; 2], pixels: &[u8]) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new();
    for n in dim {
        hasher.update(&(n as u16).to_le_bytes());
    }
    // Alpha may be keyed by the caller after packing.
    let mut row = [0; 256 * 3];
    for line in pixels.chunks_exact(dim[0] * 4) {
        for (rgb, rgba) in row.chunks_exact_mut(3).zip(line.chunks_exact(4)) {
            rgb.copy_from_slice(&rgba[..3]);
        }
        hasher.update(&row[..dim[0] * 3]);
    }
    hasher.finalize()
}

pub(crate) fn floor(hash: &blake3::Hash) -> Option<Finish> {
    catalog().floor.get(hash).copied()
}

pub(crate) fn relief(hash: &blake3::Hash) -> Option<Relief> {
    catalog().relief.get(hash).copied()
}

pub(super) fn scenery(dim: [usize; 2], pixels: &[u8]) -> Option<Finish> {
    catalog().scene.get(&fingerprint(dim, pixels)).copied()
}

/// Immutable, shared PNGs. The GPU only receives the cells used by this scene.
fn sheets() -> &'static [Image; SHEETS.len()] {
    static ART: OnceLock<[Image; SHEETS.len()]> = OnceLock::new();
    ART.get_or_init(|| {
        SHEETS.map(|bytes| {
            Image::from_buffer(
                bytes,
                ImageType::Extension("png"),
                CompressedImageFormats::NONE,
                true,
                ImageSampler::default(),
                RenderAssetUsages::MAIN_WORLD,
            )
            .expect("packaged Afterglow art must be a valid PNG")
        })
    })
}

fn rgb(data: &[u8], width: usize, x: usize, y: usize) -> Vec3 {
    let i = 4 * (y * width + x);
    Vec3::new(data[i] as f32, data[i + 1] as f32, data[i + 2] as f32)
}

fn material_sample(finish: Finish, uv: Vec2) -> Vec3 {
    let (sheet, cell) = finish.quadrant();
    let image = &sheets()[sheet];
    let size = image.width() as usize;
    let half = size / 2;
    let start = UVec2::new((cell & 1) as u32, (cell >> 1) as u32) * half as u32;
    // Stay clear of the painted seams and integrate four samples per texel.
    let p = start.as_vec2() + Vec2::splat(5.) + uv * (half - 12) as f32;
    let data = image.data.as_deref().unwrap();
    let [x, y] = p.as_uvec2().to_array().map(|v| v as usize);
    let t = p.fract();
    let a = rgb(data, size, x, y).lerp(rgb(data, size, x + 1, y), t.x);
    let b = rgb(data, size, x, y + 1).lerp(rgb(data, size, x + 1, y + 1), t.x);
    a.lerp(b, t.y)
}

#[derive(Clone, Debug)]
pub(crate) struct Patch {
    pub origin: [usize; 2],
    pub cell: usize,
    pub size: [usize; 2],
    pub scale: usize,
    pub finish: Finish,
    pub source: Vec<u8>,
}

impl Patch {
    /// Blend the underlying lighting in approximately linear light. The PC
    /// cutout mask stays binary and follows the original texel boundaries.
    fn sample(&self, uv: Vec2, art: Vec2) -> [u8; 4] {
        let [w, h] = self.size;
        let dim = Vec2::new(w as f32, h as f32);
        let p = (uv * dim - Vec2::splat(0.5)).clamp(Vec2::ZERO, dim - Vec2::ONE);
        let [x, y] = p.as_uvec2().to_array().map(|v| v as usize);
        let t = p.fract();
        let color = |x, y| {
            let c = rgb(&self.source, w, x, y);
            c * c
        };
        let (x1, y1) = ((x + 1).min(w - 1), (y + 1).min(h - 1));
        let top = color(x, y).lerp(color(x1, y), t.x);
        let bottom = color(x, y1).lerp(color(x1, y1), t.x);
        let source = top.lerp(bottom, t.y).map(f32::sqrt);
        let original = (uv * dim).as_uvec2();
        let alpha = self.source
            [4 * ((original.y as usize).min(h - 1) * w + (original.x as usize).min(w - 1)) + 3];
        let result = self
            .finish
            .paint(source, material_sample(self.finish, art), art);
        let [r, g, b] = result.round().to_array().map(|v| v as u8);
        [r, g, b, alpha]
    }

    /// The full-color symbols cover the UV interior; PDT insets one source
    /// texel from each edge. Never paint on another surface's padding.
    pub(crate) fn apply(&self, dst: &mut [u8], stride: usize, gutter: usize, enabled: bool) {
        let [w, h] = self.size.map(|v| v * self.scale);
        let dim = Vec2::new(w as f32, h as f32);
        let inset = match self.finish {
            Finish::Crate | Finish::Terminal | Finish::Fire | Finish::Offices => self.scale as f32,
            _ => 0.,
        };
        for y in 0..self.cell {
            let dy = self.origin[1] + y;
            let sy = y.saturating_sub(gutter).min(h - 1);
            for x in 0..self.cell {
                let sx = x.saturating_sub(gutter).min(w - 1);
                let at = (stride * dy + self.origin[0] + x) * 4;
                if !enabled {
                    // Replicate the exact source RGBA. Interpolating here a second
                    // time washed out edges and changed even unmodified PC texels.
                    let from = 4 * (sy / self.scale * self.size[0] + sx / self.scale);
                    dst[at..at + 4].copy_from_slice(&self.source[from..from + 4]);
                    continue;
                }
                let pos = Vec2::new(sx as f32 + 0.5, sy as f32 + 0.5);
                let st = ((pos - inset) / (dim - 2. * inset)).clamp(Vec2::ZERO, Vec2::ONE);
                let color = self.sample(pos / dim, st);
                dst[at..at + 4].copy_from_slice(&color);
            }
        }
    }
}


