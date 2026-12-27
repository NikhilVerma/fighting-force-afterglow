//! Join the PC stage camera's 16.16 position to the scene traversal boundary.
//!
//! PC `00440bc0` snapshots `00c66220/24/28` into `00c677b0/b4/b8`
//! immediately before `00443990`. The supplied `objects` must likewise be a
//! snapshot of live stage objects at that render boundary. Callback writes to
//! the render snapshot do not update `StageWorld`'s live objects.

use crate::pc_scene_callback_inputs::{animated_z_offset_fixed, effective_animation_phase};
use crate::pc_scene_draw_list::{scene_dispatches, SceneDispatch, StageObject};
use crate::pc_stage_camera::StageCameraState;
use crate::pc_stage_world::StageWorld;

#[derive(Clone, Debug)]
pub struct StageSceneFrame {
    pub objects: Vec<StageObject>,
    pub camera_fixed: [i32; 3],
    /// Object record +0x1a, copied from live state; callbacks mutate this copy.
    pub snapshot_phase: Vec<u16>,
    /// Object record +0x10, copied from live state; callbacks mutate this copy.
    pub snapshot_heading: Vec<i16>,
    /// Object +0x12/+0x14 rotations, including the live metal-box wobble.
    pub snapshot_angle: Vec<i16>,
    pub snapshot_alternate_angle: Vec<i16>,
}

impl StageSceneFrame {
    /// Capture the live first-stage world at the PC `00440bc0` render entry.
    /// Object and camera changes after this call cannot alter this frame.
    pub fn capture(world: &StageWorld, camera: &StageCameraState) -> Self {
        let objects = world
            .objects
            .iter()
            .map(|object| StageObject {
                model_id: object.placement.id,
                position_fixed: [
                    object.placement.x_fixed,
                    object.placement.y_fixed,
                    object.placement.z_fixed,
                ],
            })
            .collect();
        let mut snapshot = Self::from_scene_objects(objects, camera);
        snapshot.snapshot_phase = world
            .objects
            .iter()
            .map(|object| object.extra_timer as u16)
            .collect();
        snapshot.snapshot_heading = world
            .objects
            .iter()
            .map(|object| object.placement.heading)
            .collect();
        snapshot.snapshot_angle = world.objects.iter().map(|object| object.angle).collect();
        snapshot.snapshot_alternate_angle = world
            .objects
            .iter()
            .map(|object| object.alternate_angle)
            .collect();
        snapshot
    }

    /// Exact copy boundary when a caller has already translated PC 36-byte
    /// object records. This also keeps the x86 snapshot comparison focused.
    pub fn from_scene_objects(objects: Vec<StageObject>, camera: &StageCameraState) -> Self {
        Self {
            snapshot_phase: vec![0; objects.len()],
            snapshot_heading: vec![0; objects.len()],
            snapshot_angle: vec![0; objects.len()],
            snapshot_alternate_angle: vec![0; objects.len()],
            objects,
            camera_fixed: [camera.smooth.x, camera.smooth.y, camera.smooth.z],
        }
    }

    /// PC `00409e90` writes the render copy only. A new `capture` replaces it.
    pub fn apply_animated_phase(
        &mut self,
        exe: &[u8],
        slot: usize,
        frame: i32,
        rng_phase: u16,
    ) -> Result<i32, String> {
        let phase = self
            .snapshot_phase
            .get_mut(slot)
            .ok_or("animated scene slot outside render snapshot")?;
        *phase = effective_animation_phase(*phase, frame, rng_phase);
        animated_z_offset_fixed(exe, *phase, frame)
    }

    /// PC `00445d70` also writes only the render copy's +0x10 heading.
    pub fn apply_player_facing_heading(&mut self, slot: usize, heading: i16) -> Result<(), String> {
        let target = self
            .snapshot_heading
            .get_mut(slot)
            .ok_or("facing scene slot outside render snapshot")?;
        *target = heading;
        Ok(())
    }

    pub fn dispatches(&self, model_loaded: impl FnMut(i32) -> bool) -> Vec<SceneDispatch> {
        scene_dispatches(&self.objects, self.camera_fixed, model_loaded)
    }
}
