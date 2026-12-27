//! Scene-object traversal at PC `00443990`.
//!
//! This stops at the model callback boundary. A dispatch is not a visible
//! polygon: each model callback still applies its own transforms and culling.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageObject {
    pub model_id: i32,
    pub position_fixed: [i32; 3],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneDispatch {
    pub slot: usize,
    pub model_id: i32,
    /// Arguments passed to PC `00402010`, in signed 16.16 coordinates.
    pub camera_relative_fixed: [i32; 3],
    /// The PC calls `00401f00(0x8000)` before every model callback.
    pub initial_x_rotation: i32,
}

/// Return callbacks entered by the original PC scene pass, in their order.
/// `model_loaded` is the result of the resource-table pointer check.
pub fn scene_dispatches(
    objects: &[StageObject],
    camera_fixed: [i32; 3],
    mut model_loaded: impl FnMut(i32) -> bool,
) -> Vec<SceneDispatch> {
    let mut dispatches = Vec::new();
    for (slot, object) in objects.iter().enumerate() {
        if object.model_id < 0x37 {
            break;
        }
        if !model_loaded(object.model_id) {
            continue;
        }
        dispatches.push(SceneDispatch {
            slot,
            model_id: object.model_id,
            camera_relative_fixed: [
                object.position_fixed[0].wrapping_sub(camera_fixed[0]),
                object.position_fixed[1].wrapping_sub(camera_fixed[1]),
                object.position_fixed[2].wrapping_sub(camera_fixed[2]),
            ],
            initial_x_rotation: 0x8000,
        });
    }
    dispatches
}
