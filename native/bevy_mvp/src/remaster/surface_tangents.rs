//! Build tangent frames on the render copy, after fighter subdivision. Preserve
//! the game's vertex order, UV seams, hard edges and mirrored descriptor axes.
use bevy::{
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};

pub(super) fn add(mesh: &mut Mesh) {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList
        || mesh.contains_attribute(Mesh::ATTRIBUTE_TANGENT)
    {
        return;
    }
    let (
        Some(VertexAttributeValues::Float32x3(positions)),
        Some(VertexAttributeValues::Float32x3(normals)),
        Some(VertexAttributeValues::Float32x2(uv)),
    ) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
        mesh.attribute(Mesh::ATTRIBUTE_UV_0),
    )
    else {
        return;
    };
    let count = positions.len();
    if count == 0 || count != uv.len() || count != normals.len() {
        return;
    }
    let mut frames = vec![(Vec3::ZERO, Vec3::ZERO); count];
    // PC corner streams split UV seams. Accumulate the connected triangles
    // on each side in proportion to their world area.
    let mut triangle = |i: usize, j: usize, k: usize| {
        if i.max(j).max(k) >= count {
            return;
        }
        let [a, b, c] = [i, j, k].map(|index| Vec3::from_array(positions[index]));
        let [u, v, w] = [i, j, k].map(|index| Vec2::from_array(uv[index]));
        let (x, y) = (v - u, w - u);
        let det = x.perp_dot(y);
        if det.abs() < 1e-13 {
            return;
        }
        let (ab, ac) = (b - a, c - a);
        let area = ab.cross(ac).length();
        let s = (ab * y.y - ac * x.y).normalize_or_zero() * area.copysign(det);
        let t = (ac * x.x - ab * y.x).normalize_or_zero() * area.copysign(det);
        for index in [i, j, k] {
            frames[index].0 += s;
            frames[index].1 += t;
        }
    };
    match mesh.indices() {
        Some(Indices::U32(indices)) => {
            for p in indices.chunks_exact(3) {
                triangle(p[0] as usize, p[1] as usize, p[2] as usize);
            }
        }
        Some(Indices::U16(indices)) => {
            for p in indices.chunks_exact(3) {
                triangle(p[0] as usize, p[1] as usize, p[2] as usize);
            }
        }
        None => {
            for i in (0..count.saturating_sub(2)).step_by(3) {
                triangle(i, i + 1, i + 2);
            }
        }
    }
    let tangents: Vec<_> = normals
        .iter()
        .zip(frames)
        .map(|(&normal, (s, t))| {
            let n = Vec3::from_array(normal).try_normalize().unwrap_or(Vec3::Y);
            let tangent = (s - n * n.dot(s))
                .try_normalize()
                .unwrap_or_else(|| n.any_orthonormal_vector());
            let sign = if n.cross(tangent).dot(t) < 0. {
                -1.
            } else {
                1.
            };
            tangent.extend(sign).to_array()
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
}


