//! Persistent ACH identity for the drawing layer. A sleeve touching a cheek
//! must never become a shared edge, even for a single animation frame.
use super::{CharacterAssets, CharacterId, WORLD_SCALE, pc_assets};
use crate::modern_texture_atlas::texture_pack::Finish;
use bevy::prelude::*;
use std::collections::HashMap;

/// One value per source triangle, sent in UV1.x to actor_draw_rgb.wesl.
/// No actor, texture slot, stage or costume IDs are part of the shader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Region {
    #[default]
    Body,
    Head,
    Hand,
    Foot,
    Plaid,
    Denim,
    Suit,
    Leather,
}

#[derive(Clone)]
pub(crate) struct Panel {
    pub vertices: [usize; 3],
    pub reference: [Vec3; 3],
    pub joint: Option<usize>,
    pub limb_axis: Vec3,
    pub hinge: Option<Vec3>,
    pub tip_uv: Option<Vec2>,
    pub two_sided: bool,
    pub region: Region,
}

pub(super) struct Rig {
    panels: Vec<Panel>,
    joints: Vec<Joint>,
    draw_count: usize,
}

/// This is the same change of axes as mesh_with_skeleton. The root translation
/// is common to every vertex and cancels when locating a joint in its own frame.
fn point([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, -y, z) * WORLD_SCALE
}

impl Rig {
    pub(super) fn new(
        model: &pc_assets::CharacterModel,
        posed: &[[f32; 3]],
        matrices: &[[[f32; 4]; 3]],
    ) -> Self {
        let mut identity = vec![0; posed.len()];
        let mut owner = vec![0; posed.len()];
        let mut axes = vec![Vec3::ZERO; model.joints.len()];
        let mut hinges = vec![None; model.joints.len()];
        let mut regions = vec![Region::Body; model.joints.len()];
        for (index, joint) in model.joints.iter().enumerate() {
            // The head turn may own only a neck ring (Mace, Alana) or no
            // vertices at all (Smasher). Its child carries the face.
            regions[index] = match joint.output {
                0 => joint.parent.map_or(Region::Body, |parent| regions[parent]),
                1 => Region::Head,
                2 | 3 => Region::Hand,
                4 | 5 => Region::Foot,
                _ => Region::Body,
            };
            // Some shins duplicate the seam vertices. Merge only identical
            // positions *within* a matrix group, never across a moving joint.
            let mut seams = HashMap::new();
            let pivot = point(matrices[index].map(|row| row[3]));
            // 00427180 records the elbow and knee points in outputs 6–9.
            // A biker's thigh and shin both write the same output. The
            // child overwrites its parent, leaving the knee as the hinge.
            if matches!(joint.output, 6..=9) {
                if let Some(parent) = joint
                    .parent
                    .filter(|&p| model.joints[p].output == joint.output)
                {
                    hinges[parent] = None;
                }
                hinges[index] = Some(pivot);
            }
            let mut mean = Vec3::ZERO;
            for v in joint.vertices.clone() {
                owner[v] = index;
                identity[v] = *seams.entry(posed[v].map(f32::to_bits)).or_insert(v);
                mean += point(posed[v]) - pivot;
            }
            // Only round the lengthwise seams on elongated parts. A
            // square heel, a face and a thin jacket flap keep their corners.
            if !joint.vertices.is_empty() && regions[index] == Region::Body {
                let axis = mean.normalize_or_zero();
                let radial = joint
                    .vertices
                    .clone()
                    .map(|v| (point(posed[v]) - pivot).cross(axis).length_squared())
                    .sum::<f32>();
                if mean.length_squared() > radial * joint.vertices.len() as f32 {
                    axes[index] = axis;
                }
            }
        }

        let mut panels = Vec::with_capacity(model.surfaces.len());
        let mut corners = vec![Vec::new(); model.joints.len()];
        let mut positions = Vec::with_capacity(model.surfaces.len() * 3);
        for (&tri, face) in model.model.triangles.iter().zip(&model.surfaces) {
            let joint = owner[tri[0]];
            let rigid = tri.iter().all(|&v| owner[v] == joint);
            let region = if tri.iter().all(|&v| regions[owner[v]] == regions[joint]) {
                regions[joint]
            } else {
                Region::Body
            };
            let two_sided = face.orientation & 1 != 0;
            panels.push(Panel {
                vertices: tri.map(|v| identity[v]),
                reference: tri.map(|v| point(posed[v])),
                joint: rigid.then_some(joint),
                limb_axis: if rigid { axes[joint] } else { Vec3::ZERO },
                hinge: if rigid { hinges[joint] } else { None },
                tip_uv: None,
                two_sided,
                region,
            });
            // Mirror the exact front/back stream emitted by mesh_with_skeleton.
            for v in tri.into_iter().chain(
                two_sided
                    .then_some([tri[0], tri[2], tri[1]])
                    .into_iter()
                    .flatten(),
            ) {
                corners[owner[v]].push(positions.len());
                positions.push(point(posed[v]).to_array());
            }
        }
        let joints = corners
            .into_iter()
            .zip(matrices)
            .filter_map(|(corners, matrix)| {
                Joint::new(corners, &positions, point(matrix.map(|row| row[3])))
            })
            .collect();
        Self {
            panels,
            joints,
            draw_count: positions.len(),
        }
    }

    /// Preserve rigid limb lengths during a blend. Vertices with too few
    /// independent points to establish a rotation retain the linear blend.
    pub(super) fn round_motion(
        &self,
        from: &[[f32; 3]],
        to: &[[f32; 3]],
        alpha: f32,
        output: &mut [[f32; 3]],
    ) {
        if from.len() != self.draw_count
            || to.len() != self.draw_count
            || output.len() != self.draw_count
        {
            return;
        }
        for joint in &self.joints {
            joint.interpolate(from, to, alpha, output);
        }
    }
}

impl CharacterAssets {
    pub(crate) fn blend_limb_rotations(
        &self,
        id: CharacterId,
        from: &[[f32; 3]],
        to: &[[f32; 3]],
        alpha: f32,
        displayed: &mut [[f32; 3]],
    ) {
        if let Some(source) = self.sources.get(&id) {
            source.rig.round_motion(from, to, alpha, displayed);
        }
    }

    /// Map the original PDT material selection through both orientations and
    /// the real bank allocation. Unknown/modded tiles retain the body finish.
    pub(crate) fn fighter_panels(&self, id: CharacterId) -> Option<Vec<Panel>> {
        let source = self.sources.get(&id)?;
        let mut result = source.rig.panels.clone();
        let (atlas, base, bank) = self.body_texture(id).ok()?;
        anchor_attachments(&mut result, &source.model.surfaces, atlas, base);
        if let Some(patches) = self.wardrobe.get(&bank) {
            for (panel, face) in result.iter_mut().zip(&source.model.surfaces) {
                let corners = atlas
                    .uv_corners(base + face.texture, face.orientation & 2 != 0)
                    .ok()?;
                let x = (corners[0][0] * atlas.sheet.width as f32) as usize;
                let y = (corners[0][1] * atlas.sheet.height as f32) as usize;
                if let Some(patch) = patches.iter().find(|patch| {
                    let [u, v] = patch.origin;
                    (u..u + patch.cell).contains(&x) && (v..v + patch.cell).contains(&y)
                }) {
                    panel.region = match patch.finish {
                        Finish::Plaid => Region::Plaid,
                        Finish::Denim => Region::Denim,
                        Finish::Suit => Region::Suit,
                        Finish::Leather => Region::Leather,
                        _ => panel.region,
                    };
                }
            }
        }
        Some(result)
    }
}

/// Mace's ponytail starts with a closed fan. Each quad collapses its
/// top edge to the same point on the head. Both UV corners are transparent,
/// leaving a gap when the triangle inherits just the first corner.
fn anchor_attachments(
    panels: &mut [Panel],
    faces: &[pc_assets::CharacterSurface],
    atlas: &pc_assets::CharacterTextureAtlas,
    base: usize,
) {
    let mut fans: HashMap<_, Vec<usize>> = HashMap::new();
    for (i, (panel, face)) in panels.iter().zip(faces).enumerate() {
        if panel.two_sided && panel.joint.is_none() && face.corners == [0, 2, 3] {
            fans.entry((panel.vertices[0], face.texture))
                .or_default()
                .push(i);
        }
    }
    for ((_, texture), fan) in fans {
        // Every base edge must continue around the tip. An ordinary
        // split quad or an open clothing flap must keep its original UVs.
        if fan.len() < 3
            || !fan.iter().all(|&i| {
                fan.iter()
                    .any(|&j| panels[i].vertices[2] == panels[j].vertices[1])
            })
        {
            continue;
        }
        // Both texture orientations share the same midpoint.
        let Ok([a, b, ..]) = atlas.uv_corners(base + texture, false) else {
            continue;
        };
        let tip = masked_tip(&atlas.sheet, a.into(), b.into());
        for i in fan {
            panels[i].tip_uv = tip;
        }
    }
}

fn masked_tip(sheet: &pc_assets::RgbaSheet, a: Vec2, b: Vec2) -> Option<Vec2> {
    let visible = |p: Vec2| {
        let x = (p.x * sheet.width as f32) as usize;
        let y = (p.y * sheet.height as f32) as usize;
        if x >= sheet.width as usize || y >= sheet.height as usize {
            return None;
        }
        let start = (y * sheet.width as usize + x) * 4;
        let mut pixel: [u8; 4] = sheet.pixels.get(start..start + 4)?.try_into().ok()?;
        super::preserve_source_color_key(&mut pixel);
        Some(pixel[3] >= 128)
    };
    let mid = (a + b) * 0.5;
    (!visible(a)? && !visible(b)? && visible(mid)?).then_some(mid)
}

/// Three well-separated points define a stable right-handed frame on the
/// rigid group, even when no triangle consists of just that group's vertices.
struct Joint {
    corners: Vec<usize>,
    anchors: [usize; 3],
    local_pivot: Vec3,
}

fn frame([a, b, c]: [usize; 3], p: &[[f32; 3]]) -> Option<Quat> {
    let origin = Vec3::from_array(p[a]);
    let u = (Vec3::from_array(p[b]) - origin).try_normalize()?;
    let w = u.cross(Vec3::from_array(p[c]) - origin).try_normalize()?;
    Some(Quat::from_mat3(&Mat3::from_cols(u, w.cross(u), w)).normalize())
}

impl Joint {
    fn new(corners: Vec<usize>, p: &[[f32; 3]], pivot: Vec3) -> Option<Self> {
        let &a = corners.first()?;
        let origin = Vec3::from_array(p[a]);
        let delta = |index| Vec3::from_array(p[index]) - origin;
        let &b = corners
            .iter()
            .max_by_key(|&&i| delta(i).length_squared().to_bits())?;
        let span = delta(b);
        let &c = corners
            .iter()
            .max_by_key(|&&i| span.cross(delta(i)).length_squared().to_bits())?;
        let anchors = [a, b, c];
        let local_pivot = frame(anchors, p)?.inverse() * (pivot - origin);
        Some(Self {
            corners,
            anchors,
            local_pivot,
        })
    }

    fn interpolate(&self, from: &[[f32; 3]], to: &[[f32; 3]], alpha: f32, output: &mut [[f32; 3]]) {
        let (Some(a), Some(b)) = (frame(self.anchors, from), frame(self.anchors, to)) else {
            return;
        };
        let rotation = a.slerp(b, alpha);
        let origin = self.anchors[0];
        let start = Vec3::from_array(from[origin]) + a * self.local_pivot;
        let end = Vec3::from_array(to[origin]) + b * self.local_pivot;
        let pivot = start.lerp(end, alpha);
        // Reconcile tiny length differences in the PC fixed-angle matrices
        // symmetrically so neither boundary jumps.
        let ra = rotation * a.inverse();
        let rb = rotation * b.inverse();
        for &index in &self.corners {
            let p = ra * (Vec3::from_array(from[index]) - start);
            let q = rb * (Vec3::from_array(to[index]) - end);
            output[index] = (pivot + p.lerp(q, alpha)).to_array();
        }
    }
}


