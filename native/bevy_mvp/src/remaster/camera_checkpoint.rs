//!Complete mutable camera value, separate from stage policy and EXE tables.
use super::*;
use serde::{Deserialize, Serialize};
use fighting_force_pc_core::pc_camera::CameraFocus;
use fighting_force_pc_core::pc_stage33a_camera::CameraEffects;

#[derive(Serialize, Deserialize)]
#[serde(remote = "CameraFocus", deny_unknown_fields)]
struct Focus { x: i32, z: i32, spread: i32 }
#[derive(Serialize, Deserialize)]
#[serde(remote = "CameraSmoothingState", deny_unknown_fields)]
struct Smoothing {
    x_response: i32, x: i32, y_response: i32, y: i32,
    z_response: i32, z: i32, heading: i16, pitch: i16,
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "CameraTargets", deny_unknown_fields)]
struct Targets { x: i32, y: i32, z: i32, heading: i16, pitch: i16 }
#[derive(Serialize, Deserialize)]
#[serde(remote = "StageCameraState", deny_unknown_fields)]
pub(super) struct StageState {
    #[serde(with = "Focus")] focus: CameraFocus,
    #[serde(with = "Smoothing")] smooth: CameraSmoothingState,
    #[serde(with = "Targets")] targets: CameraTargets,
    nearby_mask: i32, nearby_hold: i32, last_angle_distance: i32,
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "CameraEffects", deny_unknown_fields)]
pub(super) struct Effects { pitch_override: i32 }
#[derive(Serialize, Deserialize)]
#[serde(remote = "FixedPoint", deny_unknown_fields)]
pub(super) struct Anchor { x: i32, z: i32 }


