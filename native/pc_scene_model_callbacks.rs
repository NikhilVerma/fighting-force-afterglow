//! Model submissions made by first-stage object callbacks in `FFORCE.EXE`.
//!
//! The caller owns the scene matrix push, camera-relative translation, and
//! initial X rotation. These commands are the callback-local additions. They
//! describe submissions to the PC model renderer, not visible polygons.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MatrixCommand {
    RotateX(i32),
    RotateZ(i32),
    RotateY(i32),
    Translate([i32; 3]),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelSubmission {
    pub model_id: i32,
    pub render_flags: i32,
    pub matrix: Vec<MatrixCommand>,
    pub light: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObjectAngles {
    /// Signed short at object record +0x10, passed to PC `00401df0`.
    pub y: i16,
    /// Signed short at object record +0x14, passed to PC `00401ce0`.
    pub z: i16,
    /// Signed short at object record +0x12, passed to PC `00401f00`.
    pub x: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneCallbackContext {
    pub stage_state: i32,
    pub camera_heading: i32,
    /// Result of PC visibility helper `004020e0` with the current matrix.
    pub visible: bool,
    /// PC `00401bf0` output Z as signed 16.16, used by jeep lighting.
    pub camera_depth_fixed: i32,
    pub initial_light: u32,
    /// Derived with `pc_scene_callback_inputs::animated_z_offset_fixed`.
    pub animated_z_offset_fixed: i32,
    /// Derived with `pc_scene_callback_inputs::facing_player_y_angle`.
    pub facing_player_y_angle: i16,
    pub final_car_vertical_fixed: i32,
    pub final_car_turn: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallbackKind {
    Generic,
    /// PC 00409670 submits the current model with 0x100 depth bias.
    DepthBias256,
    /// PC 0040fc20 submits only outside the central camera-yaw interval.
    YawOutside,
    /// PC 0044e1b0 is a one-byte return stub.
    Empty,
    Hq1,
    Jeep,
    HeadingGate,
    Wheel,
    Vehicle,
    VanBody,
    FinalCar,
    Animated,
    PlayerFacing,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CallbackObjectUpdate {
    /// PC render-snapshot object short +0x1a, written by `00409e90` on the
    /// first two global frames. This does not write the live stage object.
    pub animation_phase: Option<u16>,
    /// PC render-snapshot object short +0x10, written by `00445d70` when
    /// visible. The scene callback receives the copied object record.
    pub y_angle: Option<i16>,
}

pub fn object_update(
    callback: CallbackKind,
    context: SceneCallbackContext,
    frame: i32,
    rng_phase: u16,
) -> CallbackObjectUpdate {
    match callback {
        CallbackKind::Animated if frame < 2 => CallbackObjectUpdate {
            animation_phase: Some(rng_phase),
            y_angle: None,
        },
        CallbackKind::PlayerFacing if context.visible => CallbackObjectUpdate {
            animation_phase: None,
            y_angle: Some(context.facing_player_y_angle),
        },
        _ => CallbackObjectUpdate::default(),
    }
}

pub fn submit_models(
    callback: CallbackKind,
    model_id: i32,
    angles: ObjectAngles,
    context: SceneCallbackContext,
) -> Vec<ModelSubmission> {
    let mut result = Vec::new();
    let mut matrix = Vec::new();
    let mut draw = |id, flags, matrix: &Vec<MatrixCommand>, light| {
        result.push(ModelSubmission {
            model_id: id,
            render_flags: flags,
            matrix: matrix.clone(),
            light,
        });
    };
    match callback {
        CallbackKind::Empty => {}
        CallbackKind::DepthBias256 => {
            draw(model_id, 0x100, &matrix, context.initial_light);
        }
        CallbackKind::YawOutside => {
            if context.camera_heading > 0x4000 || context.camera_heading < -0x4000 {
                draw(model_id, 0, &matrix, context.initial_light);
            }
        }
        CallbackKind::Generic => {
            if angles.y != 0 {
                matrix.push(MatrixCommand::RotateY(i32::from(angles.y)));
            }
            if angles.z != 0 {
                matrix.push(MatrixCommand::RotateZ(i32::from(angles.z)));
            }
            if angles.x != 0 {
                matrix.push(MatrixCommand::RotateX(i32::from(angles.x)));
            }
            draw(model_id, 0, &matrix, context.initial_light);
        }
        CallbackKind::Hq1 => {
            if context.stage_state < 3
                || context.camera_heading > 0x3000
                || context.camera_heading < -0x3000
            {
                draw(0x3b, 0, &matrix, context.initial_light);
            }
            let selected = if context.stage_state < 3 {
                0x38
            } else if context.camera_heading > 0x4000 || context.camera_heading < -0x4000 {
                0x3a
            } else {
                0x39
            };
            draw(selected, 0, &matrix, context.initial_light);
        }
        CallbackKind::Jeep => {
            if context.visible {
                matrix.push(MatrixCommand::RotateY(i32::from(angles.y)));
                let depth = context.camera_depth_fixed >> 16;
                let light = if depth > 0x2000 {
                    let fade = ((depth - 0x2000) >> 7).min(0x60);
                    0x2c80_8080u32.wrapping_sub((fade as u32).wrapping_mul(0x10101))
                } else {
                    context.initial_light
                };
                draw(model_id, 0, &matrix, light);
                draw(
                    if model_id == 0x50 { 0x59 } else { 0x6a },
                    0x2000,
                    &matrix,
                    light,
                );
            }
        }
        CallbackKind::HeadingGate => {
            if context.camera_heading < 0x4000 && context.camera_heading > -0x4000 {
                if angles.y != 0 {
                    matrix.push(MatrixCommand::RotateY(i32::from(angles.y)));
                }
                draw(model_id, 0, &matrix, context.initial_light);
            }
        }
        CallbackKind::Wheel => {
            matrix.push(MatrixCommand::RotateY(i32::from(angles.y)));
            if context.visible {
                draw(model_id, 0x80, &matrix, context.initial_light);
            }
        }
        CallbackKind::Vehicle => {
            if context.visible {
                if angles.y != 0 {
                    matrix.push(MatrixCommand::RotateY(i32::from(angles.y)));
                }
                draw(0x6a, 0x80, &matrix, 200);
                matrix.push(MatrixCommand::Translate([0, 0x280000, 0]));
                if angles.z != 0 {
                    matrix.push(MatrixCommand::RotateZ(i32::from(angles.z)));
                }
                if angles.x != 0 {
                    matrix.push(MatrixCommand::RotateX(i32::from(angles.x)));
                }
                draw(model_id, 0, &matrix, 200);
            }
        }
        CallbackKind::VanBody => {
            if angles.y != 0 {
                matrix.push(MatrixCommand::RotateY(i32::from(angles.y)));
            }
            draw(0x44, 0x2000, &matrix, 200);
            matrix.push(MatrixCommand::Translate([0, 0x400000, 0]));
            if angles.z != 0 {
                matrix.push(MatrixCommand::RotateZ(-i32::from(angles.z)));
            }
            if angles.x != 0 {
                matrix.push(MatrixCommand::RotateX(i32::from(angles.x)));
            }
            draw(model_id, 0, &matrix, 200);
        }
        CallbackKind::FinalCar => {
            if angles.y != 0 {
                matrix.push(MatrixCommand::RotateY(i32::from(angles.y)));
            }
            draw(0x6a, 0, &matrix, 200);
            matrix.push(MatrixCommand::Translate([0, context.final_car_vertical_fixed, 0]));
            if angles.z != 0 {
                matrix.push(MatrixCommand::RotateZ(i32::from(angles.z)));
            }
            if angles.x != 0 {
                matrix.push(MatrixCommand::RotateX(i32::from(angles.x)));
            }
            draw(model_id, 0, &matrix, 200);
            let mut first_piece = matrix.clone();
            first_piece.push(MatrixCommand::Translate([0, 0x5b0000, -0x900000]));
            first_piece.push(MatrixCommand::RotateX(context.final_car_turn));
            draw(model_id + 1, 0, &first_piece, 200);
            matrix.push(MatrixCommand::Translate([0, 0x580000, 0xda0000]));
            matrix.push(MatrixCommand::RotateX(-context.final_car_turn));
            draw(model_id + 2, 0, &matrix, 200);
        }
        CallbackKind::Animated => {
            matrix.push(MatrixCommand::Translate([
                0,
                0,
                context.animated_z_offset_fixed,
            ]));
            draw(model_id, 0, &matrix, context.initial_light);
        }
        CallbackKind::PlayerFacing => {
            if context.visible {
                matrix.push(MatrixCommand::RotateY(i32::from(
                    context.facing_player_y_angle,
                )));
                draw(model_id, 0, &matrix, context.initial_light);
            }
        }
    }
    result
}
