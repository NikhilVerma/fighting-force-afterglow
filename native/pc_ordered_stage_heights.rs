//! Final static-object height pass of PC `00431ba0`.
//! This runs after all three ordered object initializer helpers.

use crate::pc_model_initial_height::ModelInitialHeights;
use crate::pc_scene_static_initializer::SourceSceneObject;

/// Read signed source model-height units, then assign 16.16 Y. Models
/// `0x1d9..0x1db` retain their initializer Y, as the PC height pass skips them.
/// The table is supplied by the caller after `0041a590`/`004206c0` setup.
pub fn apply_model_heights(
    objects: &mut [SourceSceneObject],
    heights: &ModelInitialHeights,
) -> Result<(), String> {
    for object in objects {
        if matches!(object.model_id, 0x1d9..=0x1db) {
            continue;
        }
        let model = i16::try_from(object.model_id).map_err(|_| {
            format!(
                "source model {} outside signed table index",
                object.model_id
            )
        })?;
        let height = heights.height(model).ok_or_else(|| {
            format!(
                "source model {} outside model-height table",
                object.model_id
            )
        })?;
        object.position.y = height.fixed_16_16();
    }
    Ok(())
}
