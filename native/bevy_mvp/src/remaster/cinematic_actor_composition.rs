//!44C950 character and separate ground-shadow output, after source actor stepping.
use crate::{
    cinematic_frame_composition::{self, ProjectionPolicy, ResolvedModel},
    cinematic_render_resources::SceneRenderResources,
    intro_c1_actor_assets::IntroActorAssets,
    intro_c1_actors::IntroActorRenderSnapshot,
};
use fighting_force_pc_core::{
    pc_character_projection, pc_character_skinning, pc_model_vertices::PolygonPath,
    pc_scene_matrix::SceneMatrix,
};
pub(crate) struct ResolvedIntroBody {
    pub kind: u8,
    pub texture_group: u8,
    ///Original ACH vertex order, before world transform; immutable bank owns surfaces.
    pub vertices: Vec<[f32; 3]>,
    pub world_matrix: SceneMatrix,
    pub vertex_colors: Vec<u32>,
    pub vertex_specular: Vec<u32>,
}
pub(crate) struct ResolvedIntroPlayer {
    pub body: Option<ResolvedIntroBody>,
    pub shadow: Option<ResolvedModel>,
}
pub(crate) struct ResolvedIntroActors {
    pub players: Vec<ResolvedIntroPlayer>,
    pub light_after: u32,
}
///Snapshots are in actual selected-player slot order. Do not advance pose here.
pub(crate) fn resolve(
    exe: &[u8],
    resources: SceneRenderResources<'_>,
    assets: &IntroActorAssets,
    snapshots: &[IntroActorRenderSnapshot],
    projection: &ProjectionPolicy,
    initial_light: u32,
) -> Result<ResolvedIntroActors, String> {
    if snapshots.len() > 2 {
        return Err("C1 selected actor render count exceeds2".into());
    }
    let mut players = Vec::new();
    let mut light = initial_light;
    for snapshot in snapshots {
        let bank = assets.bank(snapshot.kind)?;
        let frame = bank
            .idle
            .frames
            .get(usize::from(snapshot.frame))
            .ok_or("C1 displayed actor frame outside immutable clip")?;
        let mut view = projection.viewport;
        view.matrix = snapshot.character_matrix.0;
        let converted = pc_character_projection::project_character(
            exe,
            &bank.ach,
            snapshot.root_word,
            &frame.angles,
            view,
            projection.shade_start,
            projection.shade_shift,
            snapshot.color.map(i32::from),
        )?;
        let body = if converted.polygon_path == PolygonPath::Culled {
            None
        } else {
            let vertices = pc_character_skinning::skin_vertices(
                exe,
                &bank.ach,
                snapshot.root_word,
                &frame.angles,
                [0; 3],
            )?;
            if vertices.len() != bank.model.model.vertices.len() {
                return Err("C1 posed actor geometry vertex mapping differs".into());
            }
            //44C950 forces heading512 before this snapshot. Actor world basis
            //does not use43990's MOD rotateX8000; its ACH stream owns geometry.
            let mut world = SceneMatrix::identity();
            let height = fighting_force_pc_core::pc_character_model_origin::origin_y_fixed(
                u16::from(snapshot.kind),
            );
            world.translate([
                snapshot.position[0],
                height.wrapping_add(snapshot.position[1]),
                snapshot.position[2],
            ]);
            world.rotate_y(exe, 0x8000 - 0x200 * 32)?;
            world.translate([0, snapshot.roots[0], snapshot.local_forward]);
            Some(ResolvedIntroBody {
                kind: snapshot.kind,
                texture_group: 36 + snapshot.kind,
                vertices,
                world_matrix: world,
                vertex_colors: converted
                    .vertices
                    .iter()
                    .map(|v| v.words[5] as u32)
                    .collect(),
                vertex_specular: converted
                    .vertices
                    .iter()
                    .map(|v| v.words[6] as u32)
                    .collect(),
            })
        };
        let mut world_shadow = SceneMatrix::identity();
        world_shadow.translate([snapshot.position[0], 0, snapshot.position[2]]);
        world_shadow.rotate_x(exe, 0x8000)?;
        world_shadow.rotate_y(exe, 0x200 * 32)?;
        //Source writes light100 BEFORE shadow submission, regardless of culling.
        light = 100;
        let shadow = cinematic_frame_composition::resolve_pretransformed_model(
            exe,
            resources,
            projection,
            0x35c,
            snapshot.shadow_matrix,
            world_shadow,
            0,
            light,
        )?;
        players.push(ResolvedIntroPlayer { body, shadow });
    }
    Ok(ResolvedIntroActors {
        players,
        light_after: light,
    })
}
