//! Controlled joint-to-world point transform from FFORCE.EXE 00438fb0.
//!
//! The input joint triple is read by the PC from the actor's 0x238-byte
//! transformed-pose record. Pose construction itself is a separate step.

use crate::pc_collision_math::{cos, sin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackPointInput {
    pub joint: i32,
    pub joint_position: [i32; 3],
    pub camera_yaw: i16,
    pub camera_pitch: i16,
    pub stage_offset: [i32; 3],
}

fn rotate_y(matrix: &mut [[f32; 4]; 3], sine: f32, cosine: f32, single: bool) {
    for row in matrix {
        let x = row[0];
        let z = row[2];
        row[0] = if single { x * cosine - z * sine }
            else { ((x as f64 * cosine as f64) - (z as f64 * sine as f64)) as f32 };
        row[2] = if single { x * sine + z * cosine }
            else { ((x as f64 * sine as f64) + (z as f64 * cosine as f64)) as f32 };
    }
}

fn rotate_x(matrix: &mut [[f32; 4]; 3], sine: f32, cosine: f32, single: bool) {
    for row in matrix {
        let y = row[1];
        let z = row[2];
        row[2] = if single { y * -sine + z * cosine }
            else { ((y as f64 * -(sine as f64)) + (z as f64 * cosine as f64)) as f32 };
        row[1] = if single { y * cosine + z * sine }
            else { ((y as f64 * cosine as f64) + (z as f64 * sine as f64)) as f32 };
    }
}

pub fn point(exe: &[u8], input: AttackPointInput) -> Result<[i32; 3], String> {
    point_precision(exe, input, false)
}

/// 00438fb0 under the 24-bit x87 control word captured in the connected
/// Unicorn oracle. Normal CRT startup sets a different precision word.
pub fn point_game(exe: &[u8], input: AttackPointInput) -> Result<[i32; 3], String> {
    point_precision(exe, input, true)
}

fn point_precision(exe: &[u8], input: AttackPointInput, single: bool) -> Result<[i32; 3], String> {
    if !matches!(input.joint, 1..=9 | 11) {
        return Err("00438fb0 does not define this joint selector".into());
    }
    // 004013f0/004014f0 multiply the 16-bit angle by 1/32 as an x87
    // double, truncate toward zero, then mask the resulting table index.
    let yaw = (-(i32::from(input.camera_yaw)) / 32) as usize & 0x7ff;
    let pitch = (-(i32::from(input.camera_pitch)) / 32) as usize & 0x7ff;
    let mut matrix = [
        [1.0_f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    rotate_y(
        &mut matrix,
        sin(exe, yaw)? as f32 / 32768.0,
        cos(exe, yaw)? as f32 / 32768.0,
        single,
    );
    rotate_x(
        &mut matrix,
        sin(exe, pitch)? as f32 / 32768.0,
        cos(exe, pitch)? as f32 / 32768.0,
        single,
    );
    if matches!(input.joint, 2 | 3 | 11) {
        let local_x = if input.joint == 11 { -32.0_f32 } else { 0.0 };
        let local_y = -12.0_f32;
        for row in &mut matrix {
            row[3] = if single {
                (row[0] * local_x + row[1] * local_y) + row[3]
            } else { ((row[0] as f64 * local_x as f64)
                + (row[1] as f64 * local_y as f64)
                + row[3] as f64) as f32 };
        }
    }
    let local = input
        .joint_position
        .map(|value| (value as f32 / 65536.0) as f64);
    let mut output = [0; 3];
    for (axis, row) in matrix.iter().enumerate() {
        let result = if single {
            let x = row[0] * local[0] as f32;
            let y = row[1] * local[1] as f32;
            let z = row[2] * local[2] as f32;
            // 00401220's FADDP stack order is X+Z, then Y.
            (((x + z) + y + row[3]) * 65536.0) as i32
        } else { (((row[0] as f64 * local[0])
            + (row[1] as f64 * local[1])
            + (row[2] as f64 * local[2])
            + row[3] as f64)
            * 65536.0) as i32 };
        output[axis] = result.wrapping_add(input.stage_offset[axis]);
    }
    Ok(output)
}
