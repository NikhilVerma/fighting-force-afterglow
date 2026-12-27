//! Ordered screen-space draw calls at the PC `00440bc0 -> 00447f00` boundary.
//!
//! The game simulation supplies the packet-producing state. A native GPU
//! backend consumes this stream; Direct3D handles never enter game rules.

use crate::pc_actor_packets::{ActorDrawBatch, INDEXED_PARTICLE_QUAD, INDEXED_SCENE_SPRITE};
use crate::pc_background_packet::{
    stage_zero_background, stage_zero_sky, BackgroundVertex, BACKGROUND_INDICES,
};
use crate::pc_hud_font::GlyphIndexedDraw;
use crate::pc_hud_health::HealthDraw;
use crate::pc_screen_clip::ClipVertex;
use crate::pc_terrain_draws::TerrainDrawBatch;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawSource {
    Background,
    Terrain,
    Scene,
    SceneSprite,
    SceneParticle,
    HudText,
    HudHealth,
}

#[derive(Clone, Debug)]
pub struct TlDraw {
    pub source: DrawSource,
    /// `None` selects the PC untextured draw; otherwise a 256x256 PDT page.
    pub texture_page: Option<u16>,
    pub material_flags: u16,
    pub vertices: Vec<ClipVertex>,
    /// Empty for the PC triangle-list path; six fan indices for quads.
    pub indices: Vec<u16>,
}

impl TlDraw {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.indices.is_empty() {
            if self.vertices.len() % 3 != 0 {
                return Err("triangle list has partial triangle");
            }
        } else if self
            .indices
            .iter()
            .any(|&index| usize::from(index) >= self.vertices.len())
        {
            return Err("indexed draw references an absent TL vertex");
        }
        if self.vertices.iter().any(|v| {
            !v.x.is_finite()
                || !v.y.is_finite()
                || !v.z.is_finite()
                || !v.reciprocal_depth.is_finite()
                || !v.u.is_finite()
                || !v.v.is_finite()
        }) {
            return Err("nonfinite TL vertex");
        }
        Ok(())
    }
}

fn page(value: i16) -> Option<u16> {
    u16::try_from(value).ok()
}

fn quad_vertices(vertices: [BackgroundVertex; 4]) -> Vec<ClipVertex> {
    vertices
        .into_iter()
        .map(|v| ClipVertex {
            x: v.x,
            y: v.y,
            z: v.z,
            reciprocal_depth: v.reciprocal_depth,
            diffuse: v.diffuse,
            specular: v.specular,
            u: v.u,
            v: v.v,
        })
        .collect()
}

/// A neutral draw queue: original order is preserved, including immediate
/// HUD calls after the scene depth-list flush.
#[derive(Clone, Debug, Default)]
pub struct TlDrawStream {
    pub draws: Vec<TlDraw>,
}

impl TlDrawStream {
    pub fn stage_zero_background(&mut self, right: f32, bottom: f32, color: u32) {
        self.draws.push(TlDraw {
            source: DrawSource::Background,
            texture_page: None,
            material_flags: 0,
            vertices: quad_vertices(stage_zero_background(right, bottom, color)),
            indices: BACKGROUND_INDICES.to_vec(),
        });
    }

    pub fn stage_zero_sky(
        &mut self,
        horizon: i32,
        heading: i16,
        fill_color: u32,
        scale: [f32; 2],
        bounds: [f32; 2],
    ) {
        self.draws.extend(
            stage_zero_sky(horizon, heading, fill_color, scale, bounds)
                .into_iter()
                .map(|sky| TlDraw {
                    source: DrawSource::Background,
                    texture_page: sky.texture_page,
                    material_flags: 0,
                    vertices: quad_vertices(sky.vertices),
                    indices: BACKGROUND_INDICES.to_vec(),
                }),
        );
    }

    pub fn terrain(&mut self, batches: impl IntoIterator<Item = TerrainDrawBatch>) {
        self.draws.extend(batches.into_iter().map(|batch| TlDraw {
            source: DrawSource::Terrain,
            texture_page: page(batch.page),
            material_flags: 0,
            vertices: batch.vertices,
            indices: Vec::new(),
        }));
    }

    pub fn scene(&mut self, batches: impl IntoIterator<Item = ActorDrawBatch>) {
        self.draws.extend(
            batches
                .into_iter()
                .filter(|batch| !batch.vertices.is_empty())
                .map(|batch| TlDraw {
                    source: if batch.flags & INDEXED_PARTICLE_QUAD != 0 {
                        DrawSource::SceneParticle
                    } else if batch.flags & INDEXED_SCENE_SPRITE != 0 {
                        DrawSource::SceneSprite
                    } else {
                        DrawSource::Scene
                    },
                    texture_page: page(batch.page),
                    material_flags: batch.flags & !(INDEXED_SCENE_SPRITE | INDEXED_PARTICLE_QUAD),
                    vertices: batch.vertices,
                    indices: if batch.flags & (INDEXED_SCENE_SPRITE | INDEXED_PARTICLE_QUAD) != 0 {
                        BACKGROUND_INDICES.to_vec()
                    } else {
                        Vec::new()
                    },
                }),
        );
    }

    pub fn hud_text(&mut self, glyphs: impl IntoIterator<Item = GlyphIndexedDraw>) {
        self.draws.extend(glyphs.into_iter().map(|glyph| TlDraw {
            source: DrawSource::HudText,
            texture_page: page(glyph.page),
            material_flags: glyph.flags as u16,
            vertices: quad_vertices(glyph.vertices),
            indices: glyph.indices.to_vec(),
        }));
    }

    pub fn hud_health(&mut self, quads: impl IntoIterator<Item = HealthDraw>) {
        self.draws.extend(quads.into_iter().map(|quad| TlDraw {
            source: DrawSource::HudHealth,
            texture_page: page(quad.page),
            material_flags: quad.flags,
            vertices: quad_vertices(quad.vertices),
            indices: quad.indices.to_vec(),
        }));
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        for draw in &self.draws {
            draw.validate()?;
        }
        Ok(())
    }
}
