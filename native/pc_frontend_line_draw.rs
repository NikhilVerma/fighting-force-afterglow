//! MOD two-vertex line packet boundary in PC `00425c00` / `00426880`.
//!
//! TARGET.MOD, TARGETG.MOD, and HALL12.MOD use two-vertex line faces. These functions
//! write only position, reciprocal depth, diffuse and specular for each
//! vertex; texture coordinates remain untouched in the original scratch.

use crate::pc_mod_faces::ModFace;
use crate::pc_screen_clip::ProjectedVertex;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuLineVertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub reciprocal_depth: f32,
    pub diffuse: u32,
    pub specular: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuLinePacket {
    pub vertices: [MenuLineVertex; 2],
    /// PC packet type word at `+0x108`.
    pub primitive_type: u32,
    /// PC fields explicitly written at `+0x110` and `+0x114`.
    pub state_words: [u32; 2],
}

/// The x86 path also reads projected slot -1 for a line face's unused third
/// and fourth corners, so its outcode must be supplied by the caller.
pub fn model_line_packet(
    face: &ModFace,
    projected: &[ProjectedVertex],
    negative_scratch_outcode: u32,
    stage_id: i32,
) -> Result<Option<MenuLinePacket>, &'static str> {
    if !face.line {
        return Err("PC model line packet requires a line face");
    }
    if face.descriptor_index < 0 {
        return Ok(None);
    }
    let first = projected
        .get(face.indices[0] as usize)
        .ok_or("first line vertex outside projection")?;
    let second = projected
        .get(face.indices[1] as usize)
        .ok_or("second line vertex outside projection")?;
    if (first.outcode | second.outcode | negative_scratch_outcode) & 0x10 != 0 {
        return Ok(None);
    }
    let diffuse = if stage_id == 0x1a { 0x00ff_0000 } else { 0 };
    let vertex = |source: &ProjectedVertex| MenuLineVertex {
        x: source.x,
        y: source.y,
        z: source.z,
        reciprocal_depth: source.reciprocal_depth,
        diffuse,
        specular: 0xff00_0000,
    };
    Ok(Some(MenuLinePacket {
        vertices: [vertex(first), vertex(second)],
        primitive_type: 2,
        state_words: [0, 0],
    }))
}

/// Compatibility entry for the Stage FE selection renderer.
pub fn menu_line_packet(
    face: &ModFace,
    projected: &[ProjectedVertex],
    negative_scratch_outcode: u32,
    stage_id: i32,
) -> Result<Option<MenuLinePacket>, &'static str> {
    model_line_packet(face, projected, negative_scratch_outcode, stage_id)
}

/// PC `004048d0` clips a queued type-0 line to the viewport immediately
/// before `00424ed0` submits it. Only position and depth are interpolated;
/// the packet's color, reciprocal depth and inherited UV fields stay put.
pub fn clip_model_line_to_viewport(
    mut packet: MenuLinePacket,
    right: f32,
    bottom: f32,
) -> Option<MenuLinePacket> {
    fn clip_axis(
        vertices: &mut [MenuLineVertex; 2],
        bound: f32,
        horizontal: bool,
        keep_above: bool,
    ) -> bool {
        let coordinate = |vertex: &MenuLineVertex| if horizontal { vertex.x } else { vertex.y };
        let inside = |value: f32| if keep_above { value >= bound } else { value <= bound };
        let first = inside(coordinate(&vertices[0]));
        let second = inside(coordinate(&vertices[1]));
        if !first && !second { return false; }
        if first == second { return true; }
        let outside = if first { 1 } else { 0 };
        let inside_index = 1 - outside;
        let from = vertices[inside_index];
        let to = vertices[outside];
        // The PC's x87 arithmetic keeps the interpolation intermediate wider
        // than the f32 fields stored back into the packet.
        let t = (f64::from(bound) - f64::from(coordinate(&from)))
            / (f64::from(coordinate(&to)) - f64::from(coordinate(&from)));
        vertices[outside].x = (f64::from(from.x) +
            (f64::from(to.x) - f64::from(from.x)) * t) as f32;
        vertices[outside].y = (f64::from(from.y) +
            (f64::from(to.y) - f64::from(from.y)) * t) as f32;
        vertices[outside].z = (f64::from(from.z) +
            (f64::from(to.z) - f64::from(from.z)) * t) as f32;
        if horizontal { vertices[outside].x = bound; }
        else { vertices[outside].y = bound; }
        true
    }
    if !clip_axis(&mut packet.vertices, 0.0, false, true)
        || !clip_axis(&mut packet.vertices, bottom, false, false)
        || !clip_axis(&mut packet.vertices, 0.0, true, true)
        || !clip_axis(&mut packet.vertices, right, true, false)
    {
        return None;
    }
    Some(packet)
}
