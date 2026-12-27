//! Stateful action ribbons. Source coordinates stop at the sampling boundary;
//! presentation uses ordinary Bevy GPU meshes and the original MOD topology.
use std::collections::BTreeMap;
use bevy::prelude::*;
use fighting_force_pc_core::pc_collision_math::{cos, enemy_angle_and_distance, sin};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrailStyle { BodySweep, HeldWeapon, JointSweep }

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionTrail {
    pub style: TrailStyle,
    pub age: i16,
    /// Eighteen world-oriented displacement vertices, in original integer units.
    pub vertices: [[i16; 3]; 18],
    pub actor_center_fixed: [i32; 3],
    pub active: bool,
}

/// Stable actor slots survive entity reconstruction during save/load.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ActionTrails { pub actors: BTreeMap<u8, ActionTrail> }

impl ActionTrails {
    /// Call from the current ADT event's 0x8000 branch, after this tick's
    /// existing trail was sampled. PC 004103b0/00410210/00410350.
    pub fn start(&mut self, actor: u8, style: TrailStyle) {
        self.actors.insert(actor, ActionTrail { style, age: 1,
            vertices: [[0; 3]; 18], actor_center_fixed: [0; 3], active: true });
    }
    pub fn reset(&mut self, actor: u8) { self.actors.remove(&actor); }

    /// Sample cached *pre-input* source joint position once per simulation
    /// update, before dispatching this tick's animation events. BodySweep uses
    /// joint 4 for Hawk. HeldWeapon expects 0043a750's weapon-tip point;
    /// JointSweep expects 00438fb0's character-selected joint.
    /// center_height_fixed is the character table 00c651c0 (not actor height).
    /// age_step is the i16 at 0046efd0 + trail_style * 4.
    pub fn sample(&mut self, exe: &[u8], actor: u8, center: [i32; 3],
        point: [i32; 3], center_height_fixed: i32, age_step: i16) -> Result<(), String> {
        let Some(trail) = self.actors.get_mut(&actor).filter(|t| t.active) else { return Ok(()); };
        let delta: [i32; 3] = std::array::from_fn(|axis| point[axis].wrapping_sub(center[axis]) >> 16);
        let (leading, trailing) = match trail.style {
            TrailStyle::BodySweep => {
                let bearing = enemy_angle_and_distance(exe, 0, 0, delta[0], delta[2])?.angle_u16;
                let index = (usize::from(bearing) >> 5) & 0x7ff;
                let (s, c) = (sin(exe, index)?, cos(exe, index)?);
                let a = [delta[0].wrapping_add(s >> 9) as i16, delta[1] as i16,
                    delta[2].wrapping_sub(c >> 9) as i16];
                let b = [a[0].wrapping_sub((s.wrapping_mul(192) >> 16) as i16), a[1],
                    a[2].wrapping_add((c.wrapping_mul(192) >> 16) as i16)];
                (a, b)
            }
            TrailStyle::HeldWeapon | TrailStyle::JointSweep => {
                let h = center_height_fixed >> 16;
                (delta.map(|v| v as i16), [(delta[0].wrapping_mul(5) >> 3) as i16,
                    h.wrapping_add(delta[1].wrapping_sub(h).wrapping_mul(5) >> 3) as i16,
                    (delta[2].wrapping_mul(5) >> 3) as i16])
            }
        };
        if trail.age == 1 {
            for pair in trail.vertices.chunks_exact_mut(2) { pair.copy_from_slice(&[leading, trailing]); }
        } else {
            trail.vertices.copy_within(2..18, 0);
            trail.vertices[16] = leading;
            trail.vertices[17] = trailing;
        }
        trail.actor_center_fixed = center;
        // 0044a6f0 clears style before 0044f634 reads the timing table.
        // The cleared style's entry is zero, so expiry leaves age zero too.
        if trail.age >> 2 > 7 {
            trail.active = false;
            trail.age = 0;
        } else {
            trail.age = trail.age.wrapping_add(age_step);
        }
        Ok(())
    }
}

/// Supply the original SPECIAL0.MOD mesh, its flattened corner-to-row map,
/// and the existing FXSPRITE material (white, alpha80/255, unlit alpha blend).
/// No guessed ribbon topology, UVs or texture is generated here.
#[derive(Resource)]
pub struct ActionTrailRenderAssets {
    pub template: Mesh,
    pub vertex_rows: Vec<usize>,
    pub material: Handle<StandardMaterial>,
}
#[derive(Component)]
pub(crate) struct ActionTrailVisual(u8);

pub struct ActionTrailPlugin;
impl Plugin for ActionTrailPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActionTrails>().add_systems(Update, present_action_trails.run_if(crate::stage_render_binding::ordinary_projection_active));
    }
}
pub(crate) fn present_action_trails(mut commands: Commands, state: Res<ActionTrails>,
    art: Option<Res<ActionTrailRenderAssets>>, mut meshes: ResMut<Assets<Mesh>>,
    mut visuals: Query<(Entity, &ActionTrailVisual, &Mesh3d, &mut MeshMaterial3d<StandardMaterial>, &mut Transform)>) {
    let Some(art) = art else { return; };
    for (entity, slot, handle, mut material, mut transform) in &mut visuals {
        let Some(trail) = state.actors.get(&slot.0).filter(|t| t.active) else {
            commands.entity(entity).despawn(); meshes.remove(handle.0.id()); continue;
        };
        transform.translation = source_position(trail.actor_center_fixed);
        if art.is_changed() {
            if let Some(mut mesh)=meshes.get_mut(&handle.0) {
                let mut replacement=art.template.clone();
                update_mesh(&mut replacement,trail,&art.vertex_rows);*mesh=replacement;
            }
            material.0=art.material.clone();
        } else if state.is_changed() { if let Some(mut mesh) = meshes.get_mut(&handle.0) { update_mesh(&mut mesh, trail, &art.vertex_rows); } }
    }
    for (&slot, trail) in state.actors.iter().filter(|(_, t)| t.active) {
        if visuals.iter().any(|(_, visual, _, _, _)| visual.0 == slot) { continue; }
        let mut mesh = art.template.clone(); update_mesh(&mut mesh, trail, &art.vertex_rows);
        commands.spawn((ActionTrailVisual(slot), Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(art.material.clone()), Transform::from_translation(source_position(trail.actor_center_fixed))));
    }
}
fn source_position(point: [i32; 3]) -> Vec3 {
    Vec3::new(point[0] as f32, -(point[1] as f32), point[2] as f32) / (65536.0 * 256.0)
}
fn source_offset([x, y, z]: [i16; 3]) -> Vec3 {
    Vec3::new(f32::from(x), -f32::from(y), f32::from(z)) / 256.
}

impl ActionTrail {
    /// The same two edges as SPECIAL0/1, oldest sample first (0044a6f0).
    /// 00443a20 translates these vertices without rotating them again.
    pub(crate) fn world_edges(&self) -> [[Vec3; 2]; 9] {
        let origin = source_position(self.actor_center_fixed);
        std::array::from_fn(|i| {
            std::array::from_fn(|j| origin + source_offset(self.vertices[2 * i + j]))
        })
    }
}

fn update_mesh(mesh: &mut Mesh, trail: &ActionTrail, rows: &[usize]) {
    let positions: Vec<[f32; 3]> = rows.iter()
        .map(|&row| source_offset(trail.vertices[row]).to_array())
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
}



pub fn reset(run: Res<crate::game::StageRun>, mut trails: ResMut<ActionTrails>) {
    // Snapshot restore re-enters Playing with a populated stage. Its trail
    // history is simulation state and must survive that transition.
    if !run.started { trails.actors.clear(); }
}

#[path = "action_trails_checkpoint.rs"]
mod checkpoint;
