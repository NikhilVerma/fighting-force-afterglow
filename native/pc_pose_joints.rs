//! PC ACH/ADT pose construction, translated from FFORCE.EXE 00427850.
//!
//! Input is the raw ACH record and the bone triples decoded by 004488f0.
//! The output keeps the PC actor's 0x238-byte pose layout so the original
//! attack-point function can read its joint coordinates directly.

use crate::pc_collision_math::{cos, sin};

pub const POSE_BYTES: usize = 0x238;

fn word(data: &[u8], at: usize) -> Result<i32, String> {
    let bytes: [u8; 4] = data
        .get(at..at + 4)
        .ok_or("short ACH command")?
        .try_into()
        .map_err(|_| "short ACH command")?;
    Ok(i32::from_le_bytes(bytes))
}

fn fixed(value: f32) -> i32 {
    // __ftol operates on the x87 stack after a float load and multiply.
    ((value as f64) * 65536.0).trunc() as i32
}

fn store(out: &mut [u8; POSE_BYTES], at: usize, value: i32) -> Result<(), String> {
    out.get_mut(at..at + 4)
        .ok_or("pose output outside actor record")?
        .copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn table_pair(exe: &[u8], angle_units: i32) -> Result<(f32, f32), String> {
    // Each PC rotation helper divides its raw 16-bit-turn argument by 32
    // and truncates toward zero before the 2048-entry lookup.
    let index = (angle_units / 32) as usize & 0x7ff;
    Ok((
        sin(exe, index)? as f32 / 32768.0,
        cos(exe, index)? as f32 / 32768.0,
    ))
}

fn pair_sum(a: f32, b: f32, c: f32, d: f32, single: bool) -> f32 {
    if single { (a * b) + (c * d) }
    else { ((a as f64 * b as f64) + (c as f64 * d as f64)) as f32 }
}

fn rotate_units_precision(
    exe: &[u8],
    matrix: &mut [[f32; 4]; 3],
    axis: usize,
    angle_units: i32,
    single: bool,
) -> Result<(), String> {
    let (s, c) = table_pair(exe, angle_units)?;
    for row in matrix {
        match axis {
            0 => {
                let x = row[0];
                let y = row[1];
                row[1] = pair_sum(y, c, x, -s, single);
                row[0] = pair_sum(y, s, x, c, single);
            }
            1 => {
                let x = row[0];
                let z = row[2];
                row[0] = pair_sum(x, c, z, -s, single);
                row[2] = pair_sum(x, s, z, c, single);
            }
            2 => {
                let y = row[1];
                let z = row[2];
                row[2] = pair_sum(y, -s, z, c, single);
                row[1] = pair_sum(y, c, z, s, single);
            }
            _ => return Err("invalid rotation axis".into()),
        }
    }
    Ok(())
}

fn rotate_precision(exe: &[u8], matrix: &mut [[f32; 4]; 3], axis: usize,
                    angle: i32, single: bool) -> Result<(), String> {
    if angle == 0 {
        return Ok(());
    }
    rotate_units_precision(exe, matrix, axis, angle.wrapping_mul(16), single)
}

fn translate_precision(matrix: &mut [[f32; 4]; 3], position: [i32; 3], single: bool) {
    // PC 004015f0 uses FILD on each signed 32-bit coordinate, then FMUL by
    // its binary32 1/65536 constant on the x87 stack. Converting to f32
    // before scaling loses low bits that remain observable after __ftol.
    let local = position.map(|v| v as f64 / 65536.0);
    for (axis, row) in matrix.iter_mut().enumerate() {
        // 004015f0 uses the x87 stack for a chain of multiply-adds and
        // stores each result to a 32-bit matrix cell. Under the gameplay
        // control word, row X sums Y+Z before X (0040162d/00401631),
        // while rows Y/Z sum X+Y before Z (00401655/00401659 and
        // 0040167b/0040167f). The different order is observable in poses.
        row[3] = if single {
            let local = position.map(|v| v as f32 / 65536.0);
            if axis == 0 {
                let yz = (row[1] * local[1]) + (row[2] * local[2]);
                (yz + (row[0] * local[0])) + row[3]
            } else {
                let xy = (row[0] * local[0]) + (row[1] * local[1]);
                (xy + (row[2] * local[2])) + row[3]
            }
        } else {
            ((row[1] as f64 * local[1])
                + (row[2] as f64 * local[2])
                + (row[0] as f64 * local[0])
                + row[3] as f64) as f32
        };
    }
}

fn translate(matrix: &mut [[f32; 4]; 3], position: [i32; 3]) {
    translate_precision(matrix, position, false)
}

/// Equivalent to 00427850 after the caller has initialized its matrix to
/// identity. `angles` are the signed 16-bit ADT triples at pose+0x118.
pub fn pose(
    exe: &[u8],
    ach: &[u8],
    root_word: i32,
    angles: &[[i16; 3]],
) -> Result<[u8; POSE_BYTES], String> {
    pose_with_initial_matrix(
        exe,
        ach,
        root_word,
        angles,
        [
            [1.0_f32, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
        &mut Vec::new(),
    )
}

/// Matrices after each ACH joint command, before its post rotations. This
/// corresponds to the matrices consumed per vertex group by PC 00427180.
pub fn joint_matrices(
    exe: &[u8],
    ach: &[u8],
    root_word: i32,
    angles: &[[i16; 3]],
) -> Result<Vec<[[f32; 4]; 3]>, String> {
    joint_matrices_translated(exe, ach, root_word, angles, [0, 0, 0])
}

/// The same render-joint sequence after a PC 004015f0 world translation.
pub fn joint_matrices_translated(
    exe: &[u8],
    ach: &[u8],
    root_word: i32,
    angles: &[[i16; 3]],
    translation: [i32; 3],
) -> Result<Vec<[[f32; 4]; 3]>, String> {
    let mut matrices = Vec::new();
    let mut initial = [
        [1.0_f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    translate(&mut initial, translation);
    pose_with_initial_matrix(exe, ach, root_word, angles, initial, &mut matrices)?;
    Ok(matrices)
}

/// PC 00427180 starts its ACH joint traversal from the current 00460040
/// render matrix. Keeping that matrix explicit also permits direct comparison
/// with the executable at the character call boundary.
pub fn joint_matrices_from_render_matrix(
    exe: &[u8], ach: &[u8], root_word: i32, angles: &[[i16; 3]],
    initial_matrix: [[f32; 4]; 3],
) -> Result<Vec<[[f32; 4]; 3]>, String> {
    let mut matrices = Vec::new();
    pose_with_initial_matrix(exe, ach, root_word, angles, initial_matrix, &mut matrices)?;
    Ok(matrices)
}

/// PC 00427850 with the active 00460040 matrix supplied by 00427bc0.
pub fn pose_from_render_matrix(
    exe: &[u8], ach: &[u8], root_word: i32, angles: &[[i16; 3]],
    initial_matrix: [[f32; 4]; 3],
) -> Result<[u8; POSE_BYTES], String> {
    pose_with_initial_matrix(exe, ach, root_word, angles,
                             initial_matrix, &mut Vec::new())
}

pub fn pose_from_render_matrix_game(
    exe: &[u8], ach: &[u8], root_word: i32, angles: &[[i16; 3]],
    initial_matrix: [[f32; 4]; 3],
) -> Result<[u8; POSE_BYTES], String> {
    pose_with_initial_matrix_precision(exe, ach, root_word, angles,
        initial_matrix, &mut Vec::new(), true)
}

/// PC 004018e0 and the transform setup in 00427bc0 before 00427850.
/// Coordinates are signed 16.16; camera angles and actor heading are the
/// signed 16-bit words held by the original actor/camera records.
pub fn view_matrix(
    exe: &[u8],
    camera_angles: [i16; 2],
    actor_position: [i32; 3],
    camera_position: [i32; 3],
    actor_height: i32,
    heading: i16,
    local_y: i32,
    local_z: i32,
) -> Result<[[f32; 4]; 3], String> {
    Ok(view_matrix_stages(exe, camera_angles, actor_position, camera_position,
        actor_height, heading, local_y, local_z)?[3])
}

pub fn view_matrix_game(
    exe: &[u8], camera_angles: [i16; 2], actor_position: [i32; 3],
    camera_position: [i32; 3], actor_height: i32, heading: i16,
    local_y: i32, local_z: i32,
) -> Result<[[f32; 4]; 3], String> {
    Ok(view_matrix_stages_precision(exe, camera_angles, actor_position, camera_position,
        actor_height, heading, local_y, local_z, true)?[3])
}

pub fn view_matrix_stages_game(
    exe: &[u8], camera_angles: [i16; 2], actor_position: [i32; 3],
    camera_position: [i32; 3], actor_height: i32, heading: i16,
    local_y: i32, local_z: i32,
) -> Result<[[[f32; 4]; 3]; 4], String> {
    view_matrix_stages_precision(exe, camera_angles, actor_position, camera_position,
        actor_height, heading, local_y, local_z, true)
}

/// Matrix snapshots after view setup, world translation, heading, and local offset.
pub fn view_matrix_stages(
    exe: &[u8], camera_angles: [i16; 2], actor_position: [i32; 3],
    camera_position: [i32; 3], actor_height: i32, heading: i16,
    local_y: i32, local_z: i32,
) -> Result<[[[f32; 4]; 3]; 4], String> {
    view_matrix_stages_precision(exe, camera_angles, actor_position, camera_position,
        actor_height, heading, local_y, local_z, false)
}

fn view_matrix_stages_precision(
    exe: &[u8], camera_angles: [i16; 2], actor_position: [i32; 3],
    camera_position: [i32; 3], actor_height: i32, heading: i16,
    local_y: i32, local_z: i32, single: bool,
) -> Result<[[[f32; 4]; 3]; 4], String> {
    let mut matrix = [
        [1.0_f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    rotate_units_precision(exe, &mut matrix, 2, camera_angles[1] as i32, single)?;
    rotate_units_precision(exe, &mut matrix, 1, camera_angles[0] as i32, single)?;
    let view = matrix;
    translate_precision(
        &mut matrix,
        [
            actor_position[0].wrapping_sub(camera_position[0]),
            actor_position[1]
                .wrapping_add(actor_height)
                .wrapping_sub(camera_position[1]),
            actor_position[2].wrapping_sub(camera_position[2]),
        ],
        single,
    );
    let world = matrix;
    rotate_units_precision(
        exe,
        &mut matrix,
        1,
        (heading as i32).wrapping_mul(-32).wrapping_add(0x8000), single,
    )?;
    let turned = matrix;
    translate_precision(&mut matrix, [0, local_y, local_z], single);
    Ok([view, world, turned, matrix])
}

pub fn pose_in_view(
    exe: &[u8], ach: &[u8], root_word: i32, angles: &[[i16; 3]],
    camera_angles: [i16; 2], actor_position: [i32; 3],
    camera_position: [i32; 3], actor_height: i32, heading: i16,
    local_y: i32, local_z: i32,
) -> Result<[u8; POSE_BYTES], String> {
    let matrix = view_matrix(exe, camera_angles, actor_position, camera_position,
        actor_height, heading, local_y, local_z)?;
    pose_with_initial_matrix(exe, ach, root_word, angles, matrix, &mut Vec::new())
}

/// The connected-frame Unicorn oracle enters `00427bc0` with FPCW 0x0000
/// (24-bit precision). The isolated CRT-startup fixture uses 0x023f instead.
pub fn pose_in_game_view(
    exe: &[u8], ach: &[u8], root_word: i32, angles: &[[i16; 3]],
    camera_angles: [i16; 2], actor_position: [i32; 3],
    camera_position: [i32; 3], actor_height: i32, heading: i16,
    local_y: i32, local_z: i32,
) -> Result<[u8; POSE_BYTES], String> {
    let matrix = view_matrix_game(exe, camera_angles, actor_position,
        camera_position, actor_height, heading, local_y, local_z)?;
    pose_with_initial_matrix_precision(exe, ach, root_word, angles,
        matrix, &mut Vec::new(), true)
}

///00427BC0 actor-local pre-yaw, applied as a separate matrix operation
///between world translation and ordinary heading. Bike type51 uses8000hex.
///Combining this with heading changes source lookup scaling/rounding.
pub fn pose_in_game_view_with_actor_pre_yaw(
    exe: &[u8], ach: &[u8], root_word: i32, angles: &[[i16; 3]],
    camera_angles: [i16; 2], actor_position: [i32; 3],
    camera_position: [i32; 3], actor_height: i32, heading: i16,
    actor_pre_yaw: Option<i32>, local_y: i32, local_z: i32,
) -> Result<[u8; POSE_BYTES], String> {
    //Reuse the checked camera/world stages. Discard its later heading/local
    //snapshots; perform these actual source operations in their correct order.
    let mut matrix = view_matrix_stages_game(exe, camera_angles, actor_position,
        camera_position, actor_height, heading, local_y, local_z)?[1];
    //27BC0 skips this operation for non-Bike actors; Some(0) still rotates.
    if let Some(actor_pre_yaw)=actor_pre_yaw {
        rotate_units_precision(exe, &mut matrix, 1, actor_pre_yaw, true)?;
    }
    rotate_units_precision(exe, &mut matrix, 1,
        (heading as i32).wrapping_mul(-32).wrapping_add(0x8000), true)?;
    translate_precision(&mut matrix, [0, local_y, local_z], true);
    pose_with_initial_matrix_precision(exe, ach, root_word, angles, matrix,
        &mut Vec::new(), true)
}

/// Render matrices consumed by 00427180 for the same camera/actor setup as
/// `pose_in_view`. The matrix sequence is aligned with ACH vertex groups.
pub fn joint_matrices_in_view(
    exe: &[u8], ach: &[u8], root_word: i32, angles: &[[i16; 3]],
    camera_angles: [i16; 2], actor_position: [i32; 3],
    camera_position: [i32; 3], actor_height: i32, heading: i16,
    local_y: i32, local_z: i32,
) -> Result<Vec<[[f32; 4]; 3]>, String> {
    let matrix = view_matrix(exe, camera_angles, actor_position, camera_position,
        actor_height, heading, local_y, local_z)?;
    let mut matrices = Vec::new();
    pose_with_initial_matrix(exe, ach, root_word, angles, matrix, &mut matrices)?;
    Ok(matrices)
}

fn pose_with_initial_matrix(
    exe: &[u8],
    ach: &[u8],
    root_word: i32,
    angles: &[[i16; 3]],
    initial_matrix: [[f32; 4]; 3],
    matrices: &mut Vec<[[f32; 4]; 3]>,
) -> Result<[u8; POSE_BYTES], String> {
    pose_with_initial_matrix_precision(exe, ach, root_word, angles,
        initial_matrix, matrices, false)
}

fn pose_with_initial_matrix_precision(
    exe: &[u8], ach: &[u8], root_word: i32, angles: &[[i16; 3]],
    initial_matrix: [[f32; 4]; 3], matrices: &mut Vec<[[f32; 4]; 3]>,
    single: bool,
) -> Result<[u8; POSE_BYTES], String> {
    if ach.len() < 32 {
        return Err("short ACH record".into());
    }
    let bone_count = word(ach, 24)? as usize;
    if bone_count != angles.len() || 0x118 + bone_count * 6 > POSE_BYTES {
        return Err("ADT angle count does not fit ACH pose".into());
    }
    let command_offset = word(ach, 28)? as usize;
    let payload = ach.get(4..).ok_or("short ACH payload")?;
    if command_offset >= payload.len() {
        return Err("ACH command offset outside record".into());
    }
    let mut out = [0u8; POSE_BYTES];
    store(&mut out, 0, root_word)?;
    for (bone, triple) in angles.iter().enumerate() {
        for (axis, angle) in triple.iter().enumerate() {
            let at = 0x118 + bone * 6 + axis * 2;
            out[at..at + 2].copy_from_slice(&angle.to_le_bytes());
        }
    }
    let mut matrix = initial_matrix;
    let mut stack = vec![matrix]; // 00401170 on entry.
    if angles.is_empty() {
        return Err("ACH has no root bone".into());
    }
    rotate_precision(exe, &mut matrix, 2, -(angles[0][2] as i32), single)?;
    rotate_precision(exe, &mut matrix, 1, -(angles[0][1] as i32), single)?;
    rotate_precision(exe, &mut matrix, 0, angles[0][0] as i32, single)?;
    let mut at = command_offset;
    loop {
        let command = word(payload, at)?;
        if command == 0 {
            break;
        }
        if command == 1 {
            stack.push(matrix);
            at += 4;
            continue;
        }
        if command == 2 {
            matrix = stack.pop().ok_or("ACH matrix stack underflow")?;
            at += 4;
            continue;
        }
        if at + 48 > payload.len() {
            return Err("short ACH joint command".into());
        }
        let output = word(payload, at + 4)?;
        translate_precision(
            &mut matrix,
            [
                word(payload, at + 8)?,
                word(payload, at + 12)?,
                word(payload, at + 16)?,
            ], single,
        );
        for axis in 0..3 {
            rotate_precision(exe, &mut matrix, axis,
                word(payload, at + 20 + axis * 4)?, single)?;
        }
        let bone = word(payload, at + 32)?;
        let triple = *angles
            .get(bone as usize)
            .ok_or("ACH bone index outside ADT pose")?;
        for axis in 0..3 {
            rotate_precision(exe, &mut matrix, axis, triple[axis] as i32, single)?;
        }
        match output {
            1 => {
                // 00427850/00427180 call the Y helper even for zero. Its
                // cosine table entry is 32767, so skipping changes the
                // render matrix by one 1/32768 factor.
                rotate_units_precision(exe, &mut matrix, 1,
                    root_word.wrapping_mul(16), single)?;
                for axis in 0..3 {
                    store(&mut out, 0x10c + axis * 4, fixed(matrix[axis][3]))?;
                }
            }
            2 | 3 | 10 | 11 => {
                let start = match output {
                    2 => 4,
                    3 => 0x34,
                    10 => 0x64,
                    _ => 0x94,
                };
                for axis in 0..3 {
                    for component in 0..4 {
                        store(
                            &mut out,
                            start + (axis * 4 + component) * 4,
                            fixed(matrix[axis][component]),
                        )?;
                    }
                }
            }
            4..=9 => {
                let start = 0xc4 + (output as usize - 4) * 12;
                for axis in 0..3 {
                    store(&mut out, start + axis * 4, fixed(matrix[axis][3]))?;
                }
            }
            _ => {}
        }
        matrices.push(matrix);
        for axis in 0..3 {
            rotate_precision(exe, &mut matrix, axis,
                word(payload, at + 36 + axis * 4)?, single)?;
        }
        at += 48;
    }
    if stack.len() != 1 {
        return Err("unbalanced ACH matrix stack".into());
    }
    Ok(out)
}
