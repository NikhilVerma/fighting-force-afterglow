//! Player hand point used by PC 0043a750 for the SPECIAL0/1 trail.

use crate::pc_collision_math::{cos, sin};
use crate::pc_player_object_pose::X87Precision;

pub struct SpecialJointPointInput<'a> {
    /// PC 00c68a70 + player_slot*0x238, including the four-byte leading word.
    pub pose: &'a [u8],
    /// Item model in actor +0x7e's item-pool slot.
    pub held_model: i32,
    /// `0043a750`'s second argument: zero for joint0, nonzero for joint1.
    pub selector: i32,
    pub camera_yaw: i16,
    pub camera_pitch: i16,
    pub camera_fixed: [i32; 3],
}

fn local_z(model: i32) -> i32 {
    match model {
        0x1dd | 0x1eb | 0x1ed | 0x1ee | 0x1ec | 0x1e4 | 0x1e5 |
        0x207 | 0x1ef | 0x208 | 0x1e7 => 0x600000,
        0x1e6 | 0x1e8 | 0x1de | 0x1df | 0x1e0 | 0x1e1 |
        0x1e2 | 0x1e3 => 0x300000,
        0x1e9 => 0x900000,
        _ => 0,
    }
}

fn trig(exe: &[u8], angle: i32) -> Result<(f32, f32), String> {
    let index = ((angle / 32) & 0x7ff) as usize;
    Ok((sin(exe, index)? as f32 * (1.0 / 32768.0),
        cos(exe, index)? as f32 * (1.0 / 32768.0)))
}

fn rotate_y(matrix: &mut [[f32; 4]; 3], sine: f32, cosine: f32, single: bool) {
    for row in matrix {
        let x = row[0];
        let z = row[2];
        row[0] = if single { (x * cosine) + (z * -sine) }
            else { ((x as f64 * cosine as f64) - (z as f64 * sine as f64)) as f32 };
        row[2] = if single { (x * sine) + (z * cosine) }
            else { ((x as f64 * sine as f64) + (z as f64 * cosine as f64)) as f32 };
    }
}

fn rotate_x(matrix: &mut [[f32; 4]; 3], sine: f32, cosine: f32, single: bool) {
    for row in matrix {
        let y = row[1];
        let z = row[2];
        row[2] = if single { (y * -sine) + (z * cosine) }
            else { ((y as f64 * -(sine as f64)) + (z as f64 * cosine as f64)) as f32 };
        row[1] = if single { (y * cosine) + (z * sine) }
            else { ((y as f64 * cosine as f64) + (z as f64 * sine as f64)) as f32 };
    }
}

fn transform_point(matrix: [[f32; 4]; 3], fixed: [i32; 3], single: bool) -> [i32; 3] {
    let [x, y, z] = fixed.map(|word| word as f64 / 65536.0);
    std::array::from_fn(|axis| {
        let row = matrix[axis];
        // 00401220 evaluates X, Z, Y, translation in that order.
        if single {
            let (x, y, z) = (x as f32, y as f32, z as f32);
            let sum = ((x * row[0]) + (z * row[2])) + (y * row[1]);
            ((sum + row[3]) * 65536.0) as i32
        } else {
            let sum = ((x * row[0] as f64) + (z * row[2] as f64))
                + (y * row[1] as f64);
            ((sum + row[3] as f64) * 65536.0) as i32
        }
    })
}

/// PC 0043fde0 transforms an actor-local point through the pose's root
/// matrix, removes the current camera rotation, then restores stage offset.
/// BIKE's 00435cc0 callback uses this for its front collision point.
pub fn actor_local_world_point(
    exe: &[u8],
    pose: &[u8],
    local: [i32; 3],
    camera_yaw: i16,
    camera_pitch: i16,
    camera_fixed: [i32; 3],
) -> Result<[i32; 3], String> {
    let source = pose.get(4..52).ok_or("short PC actor pose matrix")?;
    let mut matrix = [[0.0f32; 4]; 3];
    for (index, cell) in matrix.iter_mut().flatten().enumerate() {
        let word = i32::from_le_bytes(source[index * 4..index * 4 + 4].try_into().unwrap());
        *cell = word as f32 * (1.0 / 65536.0);
    }
    let local = transform_point(matrix, local, true);
    let mut camera = [
        [1.0_f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let (sine, cosine) = trig(exe, -(camera_yaw as i32))?;
    rotate_y(&mut camera, sine, cosine, true);
    let (sine, cosine) = trig(exe, -(camera_pitch as i32))?;
    rotate_x(&mut camera, sine, cosine, true);
    let world = transform_point(camera, local, true);
    Ok(std::array::from_fn(|axis| world[axis].wrapping_add(camera_fixed[axis])))
}

pub fn special_joint_world_point(exe: &[u8], input: SpecialJointPointInput<'_>)
    -> Result<[i32; 3], String>
{
    special_joint_world_point_precision(exe, input, X87Precision::ConnectedOracle24)
}

pub fn special_joint_world_point_precision(
    exe: &[u8], input: SpecialJointPointInput<'_>, precision: X87Precision,
) -> Result<[i32; 3], String> {
    let single = precision == X87Precision::ConnectedOracle24;
    // 00401010 receives 00c68a74: four bytes after the base captured at
    // 00c68a70. Each of its twelve 16.16 words becomes one f32 matrix cell.
    let source = input.pose.get(4..52).ok_or("short PC SPECIAL pose matrix")?;
    let mut matrix = [[0.0f32; 4]; 3];
    for (index, cell) in matrix.iter_mut().flatten().enumerate() {
        let word = i32::from_le_bytes(source[index * 4..index * 4 + 4]
            .try_into().unwrap());
        *cell = if single { word as f32 * (1.0 / 65536.0) }
            else { (word as f64 / 65536.0) as f32 };
    }
    // 004013f0 stores f32 matrix cells. Its x87 arithmetic follows the
    // selected control word; the connected oracle uses 24-bit precision.
    let (sine, cosine) = trig(exe, 0x1800)?;
    rotate_y(&mut matrix, sine, cosine, single);
    let offset = if input.selector == 0 { local_z(input.held_model) }
        else { local_z(input.held_model) >> 1 };
    let local = transform_point(matrix, [0, 0, offset], single);
    // 004010f0 discards the hand matrix; negative camera Y then X rotations
    // transform the first local point, and camera XYZ is added afterward.
    let mut camera = [[1.0_f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
    let (sine, cosine) = trig(exe, -(input.camera_yaw as i32))?;
    rotate_y(&mut camera, sine, cosine, single);
    let (sine, cosine) = trig(exe, -(input.camera_pitch as i32))?;
    rotate_x(&mut camera, sine, cosine, single);
    let relative = transform_point(camera, local, single);
    Ok(std::array::from_fn(|axis|
        relative[axis].wrapping_add(input.camera_fixed[axis])))
}
