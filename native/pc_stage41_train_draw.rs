//! Stage 41/42 train and rail draw plans from PC `00410010`/`004100e0`.
//!
//! `00443990` owns the incoming object matrix. These plans record each
//! callback-local submission with the matrix at that call boundary.

use crate::pc_scene_matrix::SceneMatrix;

pub const TRAIN_SIDE_X_FIXED: i32 = 0x1300_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeshRef {
    Current(i32),
    Train2,
    Train3,
    Rail,
}

impl MeshRef {
    pub fn model_id(self) -> i32 {
        match self {
            Self::Current(model) => model,
            Self::Train2 => 303,
            Self::Train3 => 304,
            Self::Rail => 281,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DrawPart {
    pub mesh: MeshRef,
    /// Third argument to PC `00426de0`; this is depth bias, not translation.
    pub depth_bias: i32,
    pub matrix: SceneMatrix,
}

/// The active matrix is pushed before the optional half turn and restored
/// afterward. The returned matrices are snapshots before each mesh call.
pub fn train_draw(
    exe: &[u8],
    object_model: i32,
    source_x_fixed: i32,
    incoming: SceneMatrix,
) -> Result<[DrawPart; 5], String> {
    let mut matrix = incoming;
    if source_x_fixed > TRAIN_SIDE_X_FIXED {
        matrix.rotate_y(exe, 0x8000).map_err(str::to_owned)?;
    }
    let first = DrawPart {
        mesh: MeshRef::Current(object_model),
        depth_bias: 0,
        matrix,
    };
    matrix.translate([0, 0, -0x0e60_0000]);
    let second = DrawPart {
        mesh: MeshRef::Train2,
        depth_bias: 0,
        matrix,
    };
    matrix.translate([0, 0, 0x0730_0000]);
    let third = DrawPart {
        mesh: MeshRef::Train3,
        depth_bias: 0,
        matrix,
    };
    matrix.translate([0, 0, 0x0e60_0000]);
    let fourth = DrawPart {
        mesh: MeshRef::Train2,
        depth_bias: 0,
        matrix,
    };
    matrix.translate([0, 0, 0x0730_0000]);
    let fifth = DrawPart {
        mesh: MeshRef::Train3,
        depth_bias: 0,
        matrix,
    };
    Ok([first, second, third, fourth, fifth])
}

/// Model 281 `004100e0` submits the globally loaded rail mesh once.
pub fn rail_draw(incoming: SceneMatrix) -> DrawPart {
    DrawPart {
        mesh: MeshRef::Rail,
        depth_bias: 0x400,
        matrix: incoming,
    }
}
