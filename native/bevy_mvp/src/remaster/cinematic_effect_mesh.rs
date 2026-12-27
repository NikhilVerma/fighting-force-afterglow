//!44B840 /445BB0 /449070 cinematic effect mesh submissions, no age updates.
use crate::{
    cinematic_assets::NativeCinematicAssets,
    cinematic_frame_composition::{ProjectionPolicy, ResolvedModel},
    cinematic_pools::EffectSnapshot,
    cinematic_track::CameraSample,
};
use fighting_force_pc_core::{
    pc_level_data::pe_offset,
    pc_model_vertices::PolygonPath,
    pc_model_vertices_mode1::{convert_model_hardware_fog, convert_model_with_color_mode},
    pc_scene_matrix::SceneMatrix,
};
fn scale_constant(exe: &[u8], va: u32) -> Result<f64, String> {
    let at = pe_offset(exe, va)?;
    let b = exe
        .get(at..at + 8)
        .ok_or("effect scale EXE constant truncated")?;
    Ok(f64::from_le_bytes(b.try_into().unwrap()))
}
fn uniform(matrix: &mut SceneMatrix, argument: i32, factor: f64) {
    for row in &mut matrix.0 {
        for v in &mut row[..3] {
            *v = (f64::from(*v) * f64::from(argument as f32) * factor) as f32;
        }
    }
}
///Caller walks immutable effect slots in original order. Billboard callbacks
///must run synchronously between these calls to retain their light feedback.
///render_y_offset is the actual C651C0[effect.model] value in fixed PC units.
pub(crate) fn resolve_mesh(
    exe: &[u8],
    assets: &NativeCinematicAssets,
    camera: CameraSample,
    effect: &EffectSnapshot,
    render_y_offset: i32,
    policy: &ProjectionPolicy,
    light: &mut u32,
) -> Result<Option<ResolvedModel>, String> {
    resolve_mesh_resources(
        exe,
        crate::cinematic_render_resources::SceneRenderResources::from_ending(assets),
        camera,
        effect,
        render_y_offset,
        policy,
        light,
    )
}
pub(crate) fn resolve_mesh_resources(
    exe: &[u8],
    assets: crate::cinematic_render_resources::SceneRenderResources<'_>,
    camera: CameraSample,
    effect: &EffectSnapshot,
    render_y_offset: i32,
    policy: &ProjectionPolicy,
    light: &mut u32,
) -> Result<Option<ResolvedModel>, String> {
    assets.validate_identity()?;
    let (geometry_model, alpha, bias, scale_va) = match (effect.model, effect.draw_callback) {
        //4172B0 captures free model pointerC5B064 intoC5B060 immediately
        //before loading BLAST1 as25B:25A deliberately shares that geometry.
        (0x25a, 0x44b840) => (0x25b, 0x50, 0, Some(0x45e028)),
        (0x25b, 0x445bb0) => (0x25b, 0x80, 0x2000, Some(0x45e020)),
        (0x382..=0x385, 0x449070) => (effect.model, 0x50, 0, None),
        _ => {
            return Err(format!(
                "effect{:x} callback{:08x} is not a supported C9 mesh",
                effect.model, effect.draw_callback
            ));
        }
    };
    let geometry = assets
        .models
        .geometry(geometry_model)
        .ok_or_else(|| format!("missing actual C9 mesh{geometry_model:x}"))?;
    let mut position = effect.position;
    position[1] = position[1].wrapping_add(render_y_offset);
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
    //Effect callback order isY,X,Z, unlike4096E0 ordinary scene'sY,Z,X.
    for matrix in [&mut source, &mut world] {
        let generic = scale_va.is_none();
        if generic || effect.angles[0] != 0 {
            matrix
                .rotate_y(exe, i32::from(effect.angles[0]))
                .map_err(str::to_owned)?;
        }
        if generic || effect.angles[1] != 0 {
            matrix
                .rotate_x(exe, i32::from(effect.angles[1]))
                .map_err(str::to_owned)?;
        }
        if generic || effect.angles[2] != 0 {
            matrix
                .rotate_z(exe, i32::from(effect.angles[2]))
                .map_err(str::to_owned)?;
        }
    }
    if let Some(va) = scale_va {
        let factor = scale_constant(exe, va)?;
        let argument = i32::from(effect.age).wrapping_shl(12);
        uniform(&mut source, argument, factor);
        uniform(&mut world, argument, factor);
    }
    //Source forces alpha even when subsequent model conversion culls it.
    *light = alpha;
    let mut view = policy.viewport;
    view.matrix = source.0;
    view.light = alpha as i32;
    let converted = if policy.hardware_fog {
        convert_model_hardware_fog(
            &geometry.vertices,
            view,
            policy.shade_start,
            policy.shade_shift,
            bias,
        )
    } else {
        convert_model_with_color_mode(
            &geometry.vertices,
            view,
            policy.shade_start,
            policy.shade_shift,
            bias,
            policy.color_mode,
        )
    };
    if converted.polygon_path == PolygonPath::Culled {
        return Ok(None);
    }
    *light = 100;
    Ok(Some(ResolvedModel {
        model: geometry_model,
        world_matrix: world,
        source_depth_bias: bias,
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



