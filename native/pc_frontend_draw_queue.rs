//! Shared PC `00424aa0 -> 00424bc0` depth queue for Stage FE models and type-6 sprites.
//!
//! Submission order is significant within one bin: `00424aa0` inserts at its
//! head. The opaque triangle buffer survives immediate sprite submissions.

use crate::pc_actor_packets::{ActorDrawBatch, ActorPolygon};
use crate::pc_frontend_line_draw::{clip_model_line_to_viewport, MenuLinePacket};
use crate::pc_hud_font::{submit_queued_glyphs, GlyphIndexedDraw, GlyphPacket};

#[derive(Clone, Debug)]
pub enum FrontQueueDraw {
    Primitive(ActorDrawBatch),
    Indexed {
        draw: GlyphIndexedDraw,
        source: FrontSpriteSource,
    },
    Line(MenuLinePacket),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrontSpriteSource {
    /// `0044b1c0` builds a type-6 logo packet.
    LogoType6,
    /// `00444a20` builds type-8 gradient font packets.
    GradientType8,
    /// `00449a70` builds ordinary character-selection type-6 glyph packets.
    OrdinaryType6,
    SliderFillType7,
    SliderTrackType5,
}

/// Original submission order before `00424aa0` inserts at a depth-bin head.
pub enum FrontQueueInput<'a> {
    Polygon(&'a ActorPolygon),
    Glyph(&'a GlyphPacket, FrontSpriteSource),
    Line(&'a MenuLinePacket),
}

pub fn flush_ordered_front_queue(
    submitted: &[FrontQueueInput<'_>],
    depth_bins: &[i16],
    scale: [f32; 2],
    bounds: [f32; 2],
) -> Result<Vec<FrontQueueDraw>, &'static str> {
    let mut bins: Vec<Vec<&FrontQueueInput<'_>>> = (0..1024).map(|_| Vec::new()).collect();
    let depth_bin = |maximum: f32| -> Result<usize, &'static str> {
        if !maximum.is_finite() || maximum < 0.0 {
            return Err("invalid PC queue depth");
        }
        let index = (f64::from(maximum) * 65535.0).trunc() as usize;
        let bin = *depth_bins
            .get(index)
            .ok_or("depth lookup exceeds PC table")?;
        if !(0..1024).contains(&bin) {
            return Err("PC depth bin outside draw-list heads");
        }
        Ok(bin as usize)
    };
    for input in submitted {
        let maximum = match input {
            FrontQueueInput::Polygon(polygon) => polygon.vertices.iter().fold(0.0_f32, |a, v| a.max(v.z)),
            FrontQueueInput::Glyph(glyph, _) => glyph.vertices.iter().fold(0.0_f32, |a, v| a.max(v.z)),
            FrontQueueInput::Line(line) => line.vertices.iter().fold(0.0_f32, |a, v| a.max(v.z)),
        };
        bins[depth_bin(maximum)?].push(input);
    }
    let mut draws = Vec::new();
    let mut page = -1;
    let mut buffered = Vec::new();
    for bin in bins {
        for item in bin.into_iter().rev() {
            match item {
                FrontQueueInput::Glyph(glyph, source) => {
                    let mut submitted = submit_queued_glyphs(
                        std::slice::from_ref(glyph),
                        scale[0],
                        scale[1],
                        bounds[0],
                        bounds[1],
                    )?;
                    draws.push(FrontQueueDraw::Indexed {
                        draw: submitted.remove(0),
                        source: *source,
                    });
                }
                FrontQueueInput::Line(line) => {
                    if let Some(clipped) = clip_model_line_to_viewport(**line, bounds[0], bounds[1]) {
                        draws.push(FrontQueueDraw::Line(clipped));
                    }
                }
                FrontQueueInput::Polygon(polygon) => {
                    if polygon.vertices.len() != 3 {
                        return Err("front map packet is not a fan triangle");
                    }
                    if polygon.flags != 0 {
                        let mut vertices = polygon.vertices.clone();
                        if polygon.flags & 8 != 0 {
                            for vertex in &mut vertices {
                                vertex.diffuse |= 0xff00_0000;
                            }
                        }
                        draws.push(FrontQueueDraw::Primitive(ActorDrawBatch {
                            page: polygon.page,
                            flags: polygon.flags,
                            vertices,
                        }));
                    } else {
                        if page != polygon.page {
                            if !buffered.is_empty() {
                                draws.push(FrontQueueDraw::Primitive(ActorDrawBatch {
                                    page,
                                    flags: 0,
                                    vertices: std::mem::take(&mut buffered),
                                }));
                            }
                            page = polygon.page;
                        }
                        buffered.extend_from_slice(&polygon.vertices);
                        if buffered.len() > 183 {
                            draws.push(FrontQueueDraw::Primitive(ActorDrawBatch {
                                page,
                                flags: 0,
                                vertices: std::mem::take(&mut buffered),
                            }));
                        }
                    }
                }
            }
        }
    }
    // `00424bc0` drains the pending opaque buffer after walking all bins.
    draws.push(FrontQueueDraw::Primitive(ActorDrawBatch {
        page,
        flags: 0,
        vertices: buffered,
    }));
    Ok(draws)
}

/// Opening `0042f3b0` submits logo and gradient glyphs before Stage FE map
/// polygons; keep this compatibility boundary for the six checked frames.
pub fn flush_front_queue(
    glyphs: &[GlyphPacket],
    polygons: &[ActorPolygon],
    depth_bins: &[i16],
    scale: [f32; 2],
    bounds: [f32; 2],
) -> Result<Vec<FrontQueueDraw>, &'static str> {
    let mut submitted = Vec::with_capacity(glyphs.len() + polygons.len());
    for (index, glyph) in glyphs.iter().enumerate() {
        submitted.push(FrontQueueInput::Glyph(glyph,
            if index == 0 { FrontSpriteSource::LogoType6 }
            else { FrontSpriteSource::GradientType8 }));
    }
    submitted.extend(polygons.iter().map(FrontQueueInput::Polygon));
    flush_ordered_front_queue(&submitted, depth_bins, scale, bounds)
}
