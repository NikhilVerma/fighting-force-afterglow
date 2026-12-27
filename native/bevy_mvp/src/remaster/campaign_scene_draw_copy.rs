//!Fixed source draw-boundary copy preparation. Canonical rows never mutate.
use crate::{
    campaign_scene_draw_bindings, cinematic_render_resources::SceneRenderResources,
    cinematic_track::CameraSample,
};
use fighting_force_pc_core::{
    pc_cinematic_model_draw::CampaignCallback, pc_scene_callback_inputs,
    pc_scene_matrix::SceneMatrix, pc_scene_static_initializer::SourceSceneObject,
    pc_scene_visibility,
};
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_draw_copy(
    exe: &[u8],
    resources: SceneRenderResources<'_>,
    canonical: &[SourceSceneObject],
    active_count: usize,
    draw_frame: i32,
    camera: CameraSample,
    matrix_mode: i32,
    player0_xz: [i32; 2],
    mut next_word: impl FnMut() -> Result<u32, String>,
) -> Result<Vec<SourceSceneObject>, String> {
    resources.validate_identity()?;
    if draw_frame < 1 {
        return Err("source campaign draw frame must be incremented".into());
    }
    let mut rows = canonical
        .get(..active_count)
        .ok_or("campaign active row count exceeds capacity")?
        .to_vec();
    let mut random_slots = Vec::new();
    //All source address/geometry/angle preflight precedes RNG consumption.
    for (slot, row) in rows.iter_mut().enumerate() {
        if row.model_id < 0x37 {
            break;
        }
        if resources.models.geometry(row.model_id).is_none() {
            continue;
        }
        let callback = campaign_scene_draw_bindings::binding(row.model_id)?;
        if callback == CampaignCallback::Animated && draw_frame < 2 {
            random_slots.push(slot);
        }
        if callback == CampaignCallback::PlayerFacing {
            let base = SceneMatrix::stage_object(
                exe,
                [camera.yaw, camera.pitch],
                camera.position,
                [row.position.x, row.position.y, row.position.z],
                None,
            )?;
            if pc_scene_visibility::visible(exe, base.0, matrix_mode)? {
                row.orientation.yaw = pc_scene_callback_inputs::facing_player_y_angle(
                    exe,
                    row.position.x,
                    row.position.z,
                    player0_xz[0],
                    player0_xz[1],
                )? as u16;
            }
        }
    }
    //409E9F CALL453610 (return409EA4), one per loaded callback even if offscreen.
    //Only the copied+1A changes; source canonical+1A remains available nextframe.
    for slot in random_slots {
        let word = next_word()?;
        if word > 0x7fff {
            return Err("source cop RNG word exceeds15 bits".into());
        }
        rows[slot].initializer.at_1a = word as i16;
    }
    Ok(rows)
}
///Admission for a persisted draw-copy receipt. No random source and no rerun.
///Only source43990 callback-local phase/yaw edits may differ from canonical rows.
#[allow(clippy::too_many_arguments)]
pub(crate) fn validate_draw_copy(
    exe: &[u8],
    resources: SceneRenderResources<'_>,
    canonical: &[SourceSceneObject],
    active_count: usize,
    draw_frame: i32,
    camera: CameraSample,
    matrix_mode: i32,
    player0_xz: [i32; 2],
    receipt: &[SourceSceneObject],
) -> Result<(), String> {
    resources.validate_identity()?;
    if draw_frame < 1 {
        return Err("source campaign draw frame must be incremented".into());
    }
    let canonical = canonical
        .get(..active_count)
        .ok_or("campaign active row count exceeds capacity")?;
    if receipt.len() != canonical.len() {
        return Err("campaign draw-copy length differs from active source count".into());
    }
    let mut ended = false;
    for (source, saved) in canonical.iter().zip(receipt) {
        let mut expected = *source;
        if source.model_id < 0x37 {
            ended = true;
        }
        if !ended && resources.models.geometry(source.model_id).is_some() {
            let callback = campaign_scene_draw_bindings::binding(source.model_id)?;
            if callback == CampaignCallback::Animated && draw_frame < 2 {
                //453610 yields15 bits. This value was captured at the original
                //fixed draw boundary; decoder does not spend another word.
                if saved.initializer.at_1a < 0 {
                    return Err("saved cop phase is outside source RNG word range".into());
                }
                expected.initializer.at_1a = saved.initializer.at_1a;
            }
            if callback == CampaignCallback::PlayerFacing {
                let base = SceneMatrix::stage_object(
                    exe,
                    [camera.yaw, camera.pitch],
                    camera.position,
                    [source.position.x, source.position.y, source.position.z],
                    None,
                )?;
                if pc_scene_visibility::visible(exe, base.0, matrix_mode)? {
                    expected.orientation.yaw = pc_scene_callback_inputs::facing_player_y_angle(
                        exe,
                        source.position.x,
                        source.position.z,
                        player0_xz[0],
                        player0_xz[1],
                    )? as u16;
                }
            }
        }
        if expected != *saved {
            return Err("saved draw-copy contains a non-source row mutation".into());
        }
    }
    Ok(())
}
