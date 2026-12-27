//! Curved render patches for the PC fighter topology. Keep the ACH graph and
//! crease policy across frames. Recompute the actual surface from the pose.
use crate::character_visual::fighter_rig::{Panel, Region};
use bevy::{
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};
use std::collections::HashMap;
#[path = "fighter_joint_caps.rs"]
mod joint_caps;
use joint_caps::JointCap;

const STEPS: usize = 4;
const SAMPLES: usize = (STEPS + 1) * (STEPS + 2) / 2;

pub(super) struct Surface {
    panels: Vec<Panel>,
    edges: Vec<Edge>,
    links: Vec<Vec<(usize, usize)>>,
    caps: Vec<JointCap>,
    cap_edges: usize,
    draws: usize,
}

impl Surface {
    pub(super) fn new(panels: Vec<Panel>) -> Self {
        let rest = panels
            .iter()
            .map(|panel| Face::new(panel.reference))
            .collect::<Vec<_>>();
        let edges = join_edges(&rest, &panels);
        // Store only connected fan neighbors. The maximum degree of a
        // triangle corner is two, independent of the valence of a vertex.
        let mut links = vec![Vec::new(); panels.len() * 3];
        for (index, edge) in edges.iter().enumerate() {
            if let [left, right] = edge.sides.as_slice() {
                for j in 0..2 {
                    links[left[j]].push((right[j], index));
                    links[right[j]].push((left[j], index));
                }
            }
        }
        let draws = panels.iter().map(|p| 1 + usize::from(p.two_sided)).sum();
        let caps = JointCap::discover(&panels, &edges);
        let cap_edges = caps.iter().map(JointCap::edges).sum();
        Self {
            panels,
            edges,
            links,
            caps,
            cap_edges,
            draws,
        }
    }

    pub(super) fn finish(&self, mesh: &mut Mesh) {
        // Only CharacterAssets::mesh_with_skeleton's plain triangle stream.
        // Leave replacement meshes with custom attributes or indexing alone.
        if mesh.indices().is_some()
            || mesh.primitive_topology() != PrimitiveTopology::TriangleList
            || mesh.attributes().count() != 3
            || !mesh.contains_attribute(Mesh::ATTRIBUTE_NORMAL)
        {
            return;
        }
        let (
            Some(VertexAttributeValues::Float32x3(positions)),
            Some(VertexAttributeValues::Float32x2(uvs)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_UV_0),
        )
        else {
            return;
        };
        if positions.is_empty() || positions.len() != self.draws * 3 || positions.len() != uvs.len()
        {
            return;
        }
        let out = self.patches(positions, uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, out.points);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, out.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, out.uv);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, out.finish);
        mesh.insert_indices(Indices::U32(out.indices));
    }

    fn patches(&self, positions: &[[f32; 3]], uvs: &[[f32; 2]]) -> Buffers {
        let mut i = 0;
        let mut faces = Vec::with_capacity(self.panels.len());
        for panel in &self.panels {
            let mut f = Face::new([0, 1, 2].map(|j| Vec3::from_array(positions[i + j])));
            f.uv = [0, 1, 2].map(|j| Vec2::from_array(uvs[i + j]));
            if let Some(tip) = panel.tip_uv {
                f.uv[0] = tip;
            }
            faces.push(f);
            i += if panel.two_sided { 6 } else { 3 };
        }
        let normals = corner_normals(&faces, &self.edges, &self.links);
        for edge in &self.edges {
            edge.curve(&mut faces, &normals);
        }
        let vertices = self.draws * SAMPLES + self.cap_edges * JointCap::VERTICES;
        let triangles = self.draws * STEPS * STEPS + self.cap_edges * JointCap::TRIANGLES;
        let mut out = Buffers {
            points: Vec::with_capacity(vertices),
            normals: Vec::with_capacity(vertices),
            uv: Vec::with_capacity(vertices),
            finish: Vec::with_capacity(vertices),
            indices: Vec::with_capacity(triangles * 3),
        };
        for ((face, panel), normals) in faces.iter().zip(&self.panels).zip(normals.chunks_exact(3))
        {
            out.patch(face, normals, panel.region, false);
            if panel.two_sided {
                out.patch(face, normals, panel.region, true);
            }
        }
        for cap in &self.caps {
            cap.close(&mut out);
        }
        out
    }
}

struct Face {
    p: [Vec3; 3],
    uv: [Vec2; 3],
    plane: Vec3,
    area2: f32,
    altitude: f32,
    // Midpoint displacement of edges AB, BC, CA.
    bend: [Vec3; 3],
}

impl Face {
    fn new(p: [Vec3; 3]) -> Self {
        let [a, b, c] = p;
        let normal = (b - a).cross(c - a);
        let area2 = normal.length();
        let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
        Self {
            p,
            uv: [Vec2::ZERO; 3],
            plane: normal.normalize_or_zero(),
            area2,
            altitude: area2 / longest.max(f32::EPSILON),
            bend: [Vec3::ZERO; 3],
        }
    }
}

fn ease(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

struct Edge {
    // Global corner indices, always in the same endpoint order across UVs.
    sides: Vec<[usize; 2]>,
    freedom: f32,
    // Fixed on rigid parts. Only cross-joint fabric changes its bend policy.
    crease: Option<f32>,
    rounding: f32,
}

fn join_edges(faces: &[Face], panels: &[Panel]) -> Vec<Edge> {
    let mut spokes: HashMap<usize, Vec<(usize, Vec3)>> = HashMap::new();
    let mut lookup = HashMap::new();
    let mut edges: Vec<Edge> = Vec::new();
    for (i, face) in faces.iter().enumerate() {
        let ids = panels[i].vertices;
        for j in 0..3 {
            let k = (j + 1) % 3;
            let (a, b) = if ids[j] < ids[k] { (j, k) } else { (k, j) };
            let ends = [ids[a], ids[b]];
            let slot = *lookup.entry(ends).or_insert_with(|| {
                let index = edges.len();
                edges.push(Edge {
                    sides: Vec::with_capacity(2),
                    freedom: 1.,
                    crease: None,
                    rounding: 0.,
                });
                let ray = (face.p[b] - face.p[a]).normalize_or_zero();
                for (vertex, dir) in [(ids[a], ray), (ids[b], -ray)] {
                    // Both Hawk and Suit have a T-junction across the brow.
                    // Collinear short and long edges must all stay straight.
                    let radial = spokes.entry(vertex).or_default();
                    for &(other, d) in radial.iter() {
                        let free = 1. - ease(0.998, 0.99998, dir.dot(d));
                        edges[other].freedom = edges[other].freedom.min(free);
                        edges[index].freedom = edges[index].freedom.min(free);
                    }
                    radial.push((index, dir));
                }
                index
            });
            edges[slot].sides.push([3 * i + a, 3 * i + b]);
        }
    }
    for edge in &mut edges {
        let [a, _] = edge.sides[0];
        let first = &panels[a / 3];
        if first.joint.is_some()
            && edge
                .sides
                .iter()
                .all(|[c, _]| panels[*c / 3].joint == first.joint)
        {
            // Broad shoulders and square calves have short as well as long
            // panels. Distinguish a seam down the limb from one across it.
            let along = first
                .limb_axis
                .dot(edge.chord(faces).normalize_or_zero())
                .abs();
            let axial = edge
                .sides
                .iter()
                .map(|[c, _]| faces[*c / 3].plane.dot(first.limb_axis).abs())
                .fold(0.0, f32::max);
            edge.rounding = ease(0.48, 0.88, along) * (1. - ease(0.34, 0.76, axial));
            edge.crease = Some(edge.softness(faces));
        }
    }
    edges
}

impl Edge {
    fn chord(&self, faces: &[Face]) -> Vec3 {
        let [a, b] = self.sides[0];
        let p = faces[a / 3].p;
        p[b % 3] - p[a % 3]
    }

    fn softness(&self, faces: &[Face]) -> f32 {
        if let Some(fixed) = self.crease {
            return fixed;
        }
        let [left, right] = self.sides.as_slice() else {
            return if self.sides.len() == 1 { 1. } else { 0. };
        };
        let a = &faces[left[0] / 3];
        let b = &faces[right[0] / 3];
        // Forearms and enemy shins have four long panels. Round those
        // lengthwise seams more than a comparable turn at a cuff or sole.
        let aspect = self.chord(faces).length_squared() / a.area2.max(b.area2).max(f32::EPSILON);
        let crease = 0.04 - 0.5 * ease(1., 1.65, aspect).max(self.rounding);
        ease(crease, crease + 0.34, a.plane.dot(b.plane))
    }

    fn curve(&self, faces: &mut [Face], normals: &[Corner]) {
        let freedom = self.freedom * self.softness(faces);
        if freedom == 0. {
            return;
        }
        let chord = self.chord(faces);
        let project = |n: Vec3| n * n.dot(chord);
        let mut bend = Vec3::ZERO;
        for &[a, b] in &self.sides {
            // For a circular arc the projected difference is 4c(1+c)
            // times the midpoint lift, where c = cos(half the turn).
            // Ease back on broad panels and cap the four-sided limb case.
            let (a, b) = (normals[a].normal, normals[b].normal);
            let c = (0.5 * (1. + a.dot(b))).max(0.5).sqrt();
            let strength = (1.0 / (4. * c * (1. + c))).min(0.19);
            bend += strength * (project(b) - project(a));
        }
        // A quadratic patch fitted to the endpoint tangent planes. Remove
        // tangential motion so the painted surface can't slide along an edge.
        let axis = chord.normalize_or_zero();
        bend = (bend - axis * bend.dot(axis)) * (freedom / self.sides.len() as f32);
        let mut scale = 1.0_f32;
        for &[a, _] in &self.sides {
            let face = &faces[a / 3];
            // Limit lift on thin triangles. The in-plane derivative at any
            // corner has two terms bounded by 4 * shift / minimum altitude.
            // Keeping their sum below one prevents a folded patch.
            let in_plane = bend.cross(face.plane).length();
            scale = scale
                .min(0.10 * face.altitude / in_plane.max(f32::EPSILON))
                .min(0.28 * face.altitude / bend.length().max(f32::EPSILON));
        }
        for &[a, b] in &self.sides {
            let edge = if (a + 1) % 3 == b % 3 { a % 3 } else { b % 3 };
            faces[a / 3].bend[edge] = scale * bend;
        }
    }
}

struct Corner {
    normal: Vec3,
    cavity: f32,
}

// Follow the connected fan at each corner. Angle weights prevent a split
// quad from getting twice the influence on one diagonal. A smooth falloff
// at the crease keeps a bending elbow from switching abruptly to flat.
fn corner_normals(faces: &[Face], edges: &[Edge], links: &[Vec<(usize, usize)>]) -> Vec<Corner> {
    let mut recess = vec![0.0_f32; links.len()];
    for edge in edges {
        let [left, right] = edge.sides.as_slice() else {
            continue;
        };
        // Signed dihedral: shade folds under the jaw and in clothing.
        // Outside corners (especially the nose and shoulders) stay lit.
        let [a, b] = *left;
        let outward = if (a + 1) % 3 == b % 3 { 1. } else { -1. };
        let turn = faces[a / 3]
            .plane
            .cross(faces[right[0] / 3].plane)
            .dot(edge.chord(faces).normalize_or_zero())
            * outward;
        let cavity = ease(0.12, 0.86, -turn);
        for &corner in left.iter().chain(right) {
            recess[corner] = recess[corner].max(cavity);
        }
    }
    let mut terms = Vec::with_capacity(links.len());
    for f in faces {
        for i in 0..3 {
            let a = f.p[(i + 1) % 3] - f.p[i];
            let b = f.p[(i + 2) % 3] - f.p[i];
            terms.push(f.plane * f.area2.atan2(a.dot(b)));
        }
    }
    let mut normals = Vec::with_capacity(links.len());
    let mut weights = vec![0.0_f32; links.len()];
    let mut stack = Vec::new();
    let mut seen = Vec::new();
    for start in 0..links.len() {
        let plane = faces[start / 3].plane;
        stack.push((start, 1.0_f32));
        while let Some((corner, weight)) = stack.pop() {
            if weight <= weights[corner] {
                continue;
            }
            if weights[corner] == 0. {
                seen.push(corner);
            }
            weights[corner] = weight;
            for &(next, edge) in &links[corner] {
                stack.push((next, weight.min(edges[edge].softness(faces))));
            }
        }
        let mut sum = Vec3::ZERO;
        let mut cavity = 0.0_f32;
        for corner in seen.drain(..) {
            let facing = plane.dot(faces[corner / 3].plane);
            sum += terms[corner] * (weights[corner] * ease(-0.55, -0.10, facing));
            cavity = cavity.max(weights[corner] * recess[corner]);
            weights[corner] = 0.;
        }
        // A fan wrapping around a folded joint can otherwise light a
        // triangle from behind. Keep the result on its visible side.
        let n = sum.try_normalize().unwrap_or(plane);
        let lift = (0.15 - plane.dot(n)).max(0.);
        normals.push(Corner {
            normal: (n + lift * plane).try_normalize().unwrap_or(Vec3::Y),
            cavity,
        });
    }
    normals
}

struct Buffers {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    finish: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Buffers {
    fn patch(&mut self, face: &Face, normals: &[Corner], region: Region, back: bool) {
        // At a curved edge's midpoint its tangent is the chord. Project
        // the average normal off that chord to avoid a diagonal specular
        // ridge across a split quad. Taper the correction at a hard crease.
        let correction = [0, 1, 2].map(|i| {
            let j = (i + 1) % 3;
            let axis = (face.p[j] - face.p[i]).normalize_or_zero();
            let mean = (normals[i].normal + normals[j].normal) * 0.5;
            let change = axis * -axis.dot(mean);
            change * (0.14 / change.length().max(0.14))
        });
        // Dyadic barycentric coordinates give the same samples in both
        // directions along an edge. UVs stay local to each original triangle.
        for row in 0..=STEPS {
            let end = STEPS - row;
            for col in 0..=end {
                let [a, b, c] = [end - col, col, row].map(|n| n as f32 / STEPS as f32);
                let base = a * face.p[0] + b * face.p[1] + c * face.p[2];
                let lift = a * b * face.bend[0] + b * c * face.bend[1] + c * a * face.bend[2];
                let smooth = a * normals[0].normal + b * normals[1].normal + c * normals[2].normal;
                let n = (smooth
                    + 4. * (a * b * correction[0] + b * c * correction[1] + c * a * correction[2]))
                    .try_normalize()
                    .filter(|n| n.dot(face.plane) > 0.)
                    .unwrap_or_else(|| smooth.try_normalize().unwrap_or(normals[0].normal));
                let cavity = a * normals[0].cavity + b * normals[1].cavity + c * normals[2].cavity;
                let uv = a * face.uv[0] + b * face.uv[1] + c * face.uv[2];
                let index = self.points.len() as u32;
                self.points.push((base + 4. * lift).to_array());
                self.normals.push(if back { -n } else { n }.to_array());
                self.uv.push(uv.to_array());
                self.finish.push([region as u8 as f32, cavity]);
                if col < end {
                    let next = index + end as u32 + 1;
                    self.triangle([index, index + 1, next], back);
                    if col + 1 < end {
                        self.triangle([index + 1, next + 1, next], back);
                    }
                }
            }
        }
    }

    fn triangle(&mut self, mut indices: [u32; 3], back: bool) {
        if back {
            indices.swap(1, 2);
        }
        self.indices.extend(indices);
    }
}


