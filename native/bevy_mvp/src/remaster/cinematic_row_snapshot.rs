//!Shared exact typed canonical/render-copy scene-row serde boundary.
use fighting_force_pc_core::pc_scene_static_initializer::{
    InitializerFields, ObjectOrientation, SourcePosition, SourceSceneObject,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Row {
    pub(crate) model: i32,
    pub(crate) position: [i32; 3],
    pub(crate) angles: [u16; 3],
    pub(crate) initializer_shorts: [i16; 5],
    pub(crate) initializer_word: i32,
}
impl Row {
    pub(crate) fn of(r: &SourceSceneObject) -> Self {
        let SourceSceneObject {
            model_id: _,
            position: _,
            orientation: _,
            initializer: _,
        } = r;
        let SourcePosition { x: _, y: _, z: _ } = &r.position;
        let ObjectOrientation {
            yaw: _,
            pitch: _,
            roll: _,
        } = &r.orientation;
        let InitializerFields {
            at_16: _,
            at_18: _,
            at_1a: _,
            at_1c: _,
            at_1e: _,
            at_20: _,
        } = &r.initializer;
        Self {
            model: r.model_id,
            position: [r.position.x, r.position.y, r.position.z],
            angles: [r.orientation.yaw, r.orientation.pitch, r.orientation.roll],
            initializer_shorts: [
                r.initializer.at_16,
                r.initializer.at_18,
                r.initializer.at_1a,
                r.initializer.at_1c,
                r.initializer.at_1e,
            ],
            initializer_word: r.initializer.at_20,
        }
    }
    pub(crate) fn source(&self) -> SourceSceneObject {
        SourceSceneObject {
            model_id: self.model,
            position: SourcePosition {
                x: self.position[0],
                y: self.position[1],
                z: self.position[2],
            },
            orientation: ObjectOrientation {
                yaw: self.angles[0],
                pitch: self.angles[1],
                roll: self.angles[2],
            },
            initializer: InitializerFields {
                at_16: self.initializer_shorts[0],
                at_18: self.initializer_shorts[1],
                at_1a: self.initializer_shorts[2],
                at_1c: self.initializer_shorts[3],
                at_1e: self.initializer_shorts[4],
                at_20: self.initializer_word,
            },
        }
    }
}
