//! Fill the open ends of forearms and shins at the joint. The original
//! rigid parts can separate when their outer edges turn away from each
//! other. Use the artist's boundary and texture on each side of the seam.
use super::{Buffers, Edge, Panel, SAMPLES, STEPS, Vec3};

pub(super) struct JointCap {
    sides: Vec<[usize; STEPS + 1]>,
    depth: f32,
}

/// Index in Buffers::patch's triangular grid, following the face winding.
fn boundary(edge: usize, step: usize) -> usize {
    let (row, col) = match edge {
        0 => (0, step),
        1 => (step, STEPS - step),
        _ => (STEPS - step, 0),
    };
    row * (2 * STEPS + 3 - row) / 2 + col
}

impl JointCap {
    // One halfway ring and a tip per face keep UV islands independent.
    pub(super) const VERTICES: usize = STEPS + 2;
    pub(super) const TRIANGLES: usize = STEPS * 3;

    pub(super) fn edges(&self) -> usize {
        self.sides.len()
    }

    pub(super) fn discover(panels: &[Panel], edges: &[Edge]) -> Vec<Self> {
        let mut offset = 0;
        let starts: Vec<_> = panels
            .iter()
            .map(|panel| {
                let start = offset;
                offset += SAMPLES * (1 + usize::from(panel.two_sided));
                start
            })
            .collect();

        // Use directed source edges. A rim must be a closed cycle on a
        // single rigid group. Leave connected fabric and open slits alone.
        let mut open = Vec::new();
        for edge in edges {
            let &[[a, b]] = edge.sides.as_slice() else {
                continue;
            };
            if panels[a / 3].hinge.is_some() {
                open.push(if (a + 1) % 3 == b % 3 { a } else { b });
            }
        }
        let id =
            |corner: usize, advance: usize| panels[corner / 3].vertices[(corner + advance) % 3];
        let mut caps = Vec::new();
        'rim: while let Some(first) = open.pop() {
            let group = panels[first / 3].joint;
            let mut ring = vec![first];
            let mut end = id(first, 1);
            while end != id(first, 0) {
                let mut next = open
                    .iter()
                    .enumerate()
                    .filter(|&(_, &c)| panels[c / 3].joint == group && id(c, 0) == end);
                let Some((i, _)) = next.next() else {
                    continue 'rim;
                };
                if next.next().is_some() {
                    continue 'rim;
                }
                let corner = open.swap_remove(i);
                ring.push(corner);
                end = id(corner, 1);
            }
            if ring.len() < 3 {
                continue;
            }
            let point = |&c: &usize| panels[c / 3].reference[c % 3];
            let count = ring.len() as f32;
            let center = ring.iter().map(point).sum::<Vec3>() / count;
            let radius = ring.iter().map(|c| center.distance(point(c))).sum::<f32>() / count;
            // The other end of this same tube belongs to the wrist or ankle.
            // Only close the hole close to the recorded pivot.
            let Some(pivot) = panels[first / 3].hinge else {
                continue;
            };
            if radius <= f32::EPSILON || center.distance(pivot) > 1.5 * radius {
                continue;
            }
            // Bent armor and open jacket hems can also surround a pivot.
            // A cap only fits if every slice faces within 45 degrees of
            // the mean direction. Skip folded or degenerate rims.
            let mut wedges = ring.iter().map(|&c| {
                let end = panels[c / 3].reference[(c + 1) % 3];
                (end - center).cross(point(&c) - center)
            });
            let axis = wedges.clone().sum::<Vec3>().normalize_or_zero();
            if wedges.any(|w| w.normalize_or_zero().dot(axis) < std::f32::consts::FRAC_1_SQRT_2) {
                continue;
            }
            let sides = ring
                .into_iter()
                .map(|corner| {
                    std::array::from_fn(|step| starts[corner / 3] + boundary(corner % 3, step))
                })
                .collect();
            caps.push(Self {
                sides,
                depth: 0.85 * radius,
            });
        }
        caps
    }

    pub(super) fn close(&self, out: &mut Buffers) {
        let point = |i: usize| Vec3::from_array(out.points[i]);
        let center = self.sides.iter().map(|s| point(s[0])).sum::<Vec3>() / self.sides.len() as f32;
        // The cap closes the boundary in the opposite winding. Recompute
        // its axis from the displayed pose, including in-between poses.
        let Some(axis) = self
            .sides
            .iter()
            .map(|s| (point(s[STEPS]) - center).cross(point(s[0]) - center))
            .sum::<Vec3>()
            .try_normalize()
        else {
            return;
        };
        let tip = center + axis * self.depth;
        for side in &self.sides {
            let start = out.points.len() as u32;
            // The second sample of a quarter ellipse lies at 45 degrees.
            // Keep all new UVs inside the same original face's texture.
            for &i in side {
                const K: f32 = std::f32::consts::FRAC_1_SQRT_2;
                let p = Vec3::from_array(out.points[i]);
                let n = Vec3::from_array(out.normals[i]);
                out.points
                    .push((center + (p - center + axis * self.depth) * K).to_array());
                out.normals
                    .push((n + axis).try_normalize().unwrap_or(axis).to_array());
                out.uv.push(out.uv[i]);
                out.finish.push(out.finish[i]);
            }
            let apex = out.points.len() as u32;
            out.points.push(tip.to_array());
            out.normals.push(axis.to_array());
            out.uv.push(out.uv[side[STEPS / 2]]);
            out.finish.push(out.finish[side[STEPS / 2]]);
            for (step, pair) in side.windows(2).enumerate() {
                let (a, b) = (pair[0] as u32, pair[1] as u32);
                let m = start + step as u32;
                out.indices.extend([b, a, m, b, m, m + 1, m + 1, m, apex]);
            }
        }
    }
}
