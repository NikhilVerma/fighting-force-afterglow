//!Ordered43C180/43C100 C9 draw callbacks over immutable canonical snapshots.
use crate::{
    cinematic_assets::NativeCinematicAssets,
    cinematic_effect_mesh,
    cinematic_frame_composition::{ProjectionPolicy, ResolvedModel},
    cinematic_pools::PoolSnapshot,
    cinematic_render_offsets::RenderOffsets,
    cinematic_track::CameraSample,
};
use fighting_force_pc_core::{
    pc_effect_registry,
    pc_effect_sprite::{EffectSpriteStyle, effect_sprite_style},
    pc_model_vertices::PolygonPath,
    pc_model_vertices_mode1::{convert_model_hardware_fog, convert_model_with_color_mode},
    pc_projection::{ProjectedPoint, ProjectionViewport, project_point},
    pc_scene_matrix::SceneMatrix,
    pc_scene_visibility::visible,
};
pub(crate) struct SourceSpriteDraw {
    pub slot: usize,
    pub model: i32,
    pub point: ProjectedPoint,
    pub style: EffectSpriteStyle,
}
pub(crate) enum PoolDraw {
    Mesh { slot: usize, draw: ResolvedModel },
    Sprite(SourceSpriteDraw),
}
pub(crate) struct PreparedPoolDraws {
    pub draws: Vec<PoolDraw>,
    pub light_after: u32,
}
enum EffectDispatch {
    Mesh,
    Sprite,
}
fn effect_dispatch(model: i32, callback: u32) -> Result<EffectDispatch, String> {
    let spec = crate::cinematic_callback_closure::effect_spec(model)?;
    if callback != spec.callback {
        return Err("cinematic effect callback differs from actual registry".into());
    }
    Ok(match spec.draw {
        crate::cinematic_callback_closure::Draw::Mesh => EffectDispatch::Mesh,
        crate::cinematic_callback_closure::Draw::Sprite => EffectDispatch::Sprite,
    })
}
///Derived by exercising implemented dispatcher, not accepting a caller's list
///of unsupported callback identities as proof of a draw implementation.
pub(crate) fn implemented_capabilities() -> Result<(Vec<u32>, Vec<i32>), String> {
    let mut effects = Vec::new();
    let closure = crate::cinematic_callback_closure::closure()?;
    for spec in &closure.effects {
        let cb = spec.callback;
        effect_dispatch(spec.model, cb)?;
        if !effects.contains(&cb) {
            effects.push(cb);
        }
    }
    Ok((effects, closure.items.clone()))
}
fn matrices(
    exe: &[u8],
    camera: CameraSample,
    position: [i32; 3],
    angles: [i16; 3],
) -> Result<(SceneMatrix, SceneMatrix), String> {
    let mut source = SceneMatrix::stage_object(
        exe,
        [camera.yaw, camera.pitch],
        camera.position,
        position,
        None,
    )
    .map_err(str::to_owned)?;
    let mut world = SceneMatrix::identity();
    world.translate(position);
    world.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    for matrix in [&mut source, &mut world] {
        if angles[0] != 0 {
            matrix
                .rotate_y(exe, i32::from(angles[0]))
                .map_err(str::to_owned)?;
        }
        if angles[1] != 0 {
            matrix
                .rotate_x(exe, i32::from(angles[1]))
                .map_err(str::to_owned)?;
        }
        if angles[2] != 0 {
            matrix
                .rotate_z(exe, i32::from(angles[2]))
                .map_err(str::to_owned)?;
        }
    }
    Ok((source, world))
}
fn point(matrix: SceneMatrix, policy: &ProjectionPolicy) -> ProjectedPoint {
    let v = policy.viewport;
    project_point(
        matrix.0,
        [0; 3],
        ProjectionViewport {
            scale_x: v.scale[0],
            scale_y: v.scale[1],
            center_x: v.center[0],
            center_y: v.center[1],
            right: v.bounds[0],
            bottom: v.bounds[1],
        },
    )
}
fn sprite(
    slot: usize,
    model: i32,
    age: i16,
    source: SceneMatrix,
    policy: &ProjectionPolicy,
    light: &mut u32,
) -> Result<Option<SourceSpriteDraw>, String> {
    let point = point(source, policy);
    if point.outside {
        return Ok(None);
    }
    let style = if model == 0x25d {
        crate::cinematic_callback_closure::rising_smoke_style(age)?
    } else if matches!(model, 0x37b | 0x37c | 0x37d | 0x37e) {
        let s = pc_effect_registry::explosion_style(model, age)?;
        EffectSpriteStyle {
            ordinal: s.ordinal,
            size: f64::from(s.size),
            light: s.light,
        }
    } else {
        effect_sprite_style(model, age)?
    };
    *light = style.light;
    //445060 always constructs/enqueues its quad then resets source light100.
    let draw = SourceSpriteDraw {
        slot,
        model,
        point,
        style,
    };
    *light = 100;
    Ok(Some(draw))
}
fn item_mesh(
    exe: &[u8],
    assets: crate::cinematic_render_resources::SceneRenderResources<'_>,
    model: i32,
    source: SceneMatrix,
    world: SceneMatrix,
    policy: &ProjectionPolicy,
    light: &mut u32,
) -> Result<Option<ResolvedModel>, String> {
    let geometry = assets
        .models
        .geometry(model)
        .ok_or("actual ISLFRAG1 geometry absent")?;
    let mut view = policy.viewport;
    view.matrix = source.0;
    view.light = *light as i32;
    let converted = if policy.hardware_fog {
        convert_model_hardware_fog(
            &geometry.vertices,
            view,
            policy.shade_start,
            policy.shade_shift,
            0,
        )
    } else {
        convert_model_with_color_mode(
            &geometry.vertices,
            view,
            policy.shade_start,
            policy.shade_shift,
            0,
            policy.color_mode,
        )
    };
    if converted.polygon_path == PolygonPath::Culled {
        return Ok(None);
    }
    *light = 100;
    Ok(Some(ResolvedModel {
        model,
        world_matrix: world,
        source_depth_bias: 0,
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
    }))
}
///source_parent is the actual current camera matrix at449870 entry, before
///item callback translation. Do not replace its source visibility gate with
///an invented posttranslation frustum test. Input snapshots remain unchanged.
pub(crate) fn prepare(
    exe: &[u8],
    assets: &NativeCinematicAssets,
    camera: CameraSample,
    snapshot: &PoolSnapshot,
    offsets: &RenderOffsets,
    policy: &ProjectionPolicy,
    source_parent: SceneMatrix,
    initial_light: u32,
) -> Result<PreparedPoolDraws, String> {
    prepare_resources(
        exe,
        crate::cinematic_render_resources::SceneRenderResources::from_ending(assets),
        camera,
        snapshot,
        offsets,
        policy,
        source_parent,
        initial_light,
    )
}
pub(crate) fn prepare_resources(
    exe: &[u8],
    assets: crate::cinematic_render_resources::SceneRenderResources<'_>,
    camera: CameraSample,
    snapshot: &PoolSnapshot,
    offsets: &RenderOffsets,
    policy: &ProjectionPolicy,
    source_parent: SceneMatrix,
    initial_light: u32,
) -> Result<PreparedPoolDraws, String> {
    assets.validate_identity()?;
    let mut draws = Vec::new();
    let mut light = initial_light;
    for effect in &snapshot.effects {
        match effect_dispatch(effect.model, effect.draw_callback)? {
            EffectDispatch::Mesh => {
                if let Some(draw) = cinematic_effect_mesh::resolve_mesh_resources(
                    exe,
                    assets,
                    camera,
                    effect,
                    offsets.get(effect.model)?,
                    policy,
                    &mut light,
                )? {
                    draws.push(PoolDraw::Mesh {
                        slot: effect.slot,
                        draw,
                    });
                }
            }
            EffectDispatch::Sprite => {
                let mut position = effect.position;
                position[1] = position[1].wrapping_add(offsets.get(effect.model)?);
                let (source, _) = matrices(exe, camera, position, effect.angles)?;
                if let Some(draw) = sprite(
                    effect.slot,
                    effect.model,
                    effect.age,
                    source,
                    policy,
                    &mut light,
                )? {
                    draws.push(PoolDraw::Sprite(draw));
                }
            }
        }
    }
    for &(slot, item) in &snapshot.items {
        let model = item.model_id;
        if !matches!(model, 0x23f | 0x240 | 0x1c0) {
            return Err(format!("unsupported C9 item draw{model:x}"));
        }
        if model == 0x1c0 {
            if !visible(exe, source_parent.0, 0)? {
                continue;
            }
            //449620's use-count blink guard; it never changes the item age.
            if item.use_count < 0 && (item.use_count & 2) != 0 {
                continue;
            }
        }
        let position = [
            item.position.x,
            item.y_fixed.wrapping_add(offsets.get(model)?),
            item.position.z,
        ];
        let (source, world) = matrices(
            exe,
            camera,
            position,
            [
                item.heading,
                item.presentation_pitch(),
                item.presentation_roll(),
            ],
        )?;
        if model == 0x1c0 {
            if let Some(draw) = item_mesh(exe, assets, model, source, world, policy, &mut light)? {
                draws.push(PoolDraw::Mesh { slot, draw });
            }
        } else if let Some(draw) = sprite(slot, model, item.use_count, source, policy, &mut light)?
        {
            draws.push(PoolDraw::Sprite(draw));
        }
    }
    Ok(PreparedPoolDraws {
        draws,
        light_after: light,
    })
}

