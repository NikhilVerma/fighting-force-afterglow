//! PC character vertex grouping and matrix transform from 00427180.

use crate::pc_pose_joints::joint_matrices_translated;

fn word(data: &[u8], at: usize) -> Result<usize, String> {
    let bytes: [u8; 4] = data.get(at..at + 4).ok_or("short ACH record")?
        .try_into().map_err(|_| "short ACH record")?;
    Ok(u32::from_le_bytes(bytes) as usize)
}

/// Returns the character's view-space vertices in the exact original ACH
/// vertex order. Projection, clipping, shading and rasterization follow in
/// separate PC renderer functions.
pub fn skin_vertices(exe: &[u8], ach: &[u8], root_word: i32,
                     angles: &[[i16; 3]], translation: [i32; 3])
                     -> Result<Vec<[f32; 3]>, String> {
    let joint_count = word(ach, 32)?;
    let vertex_count = word(ach, 8)?;
    let vertex_start = 4usize.checked_add(word(ach, 4)?)
        .ok_or("ACH vertex offset overflow")?;
    let matrices = joint_matrices_translated(exe, ach, root_word, angles, translation)?;
    if joint_count != matrices.len() { return Err("ACH joint count mismatch".into()); }
    let counts: Vec<usize> = (0..joint_count)
        .map(|i| word(ach, 36 + i * 4)).collect::<Result<_, _>>()?;
    if counts.iter().sum::<usize>() > vertex_count {
        return Err("ACH vertex groups exceed vertex count".into());
    }
    let vertex_end = vertex_count.checked_mul(8)
        .and_then(|bytes| vertex_start.checked_add(bytes))
        .ok_or("ACH vertex array size overflow")?;
    if ach.get(vertex_start..vertex_end).is_none() {
        return Err("short ACH vertex array".into());
    }
    let mut output = Vec::with_capacity(vertex_count);
    for (matrix, count) in matrices.iter().zip(counts) {
        for _ in 0..count {
            let at = vertex_start + output.len() * 8;
            let component = |index: usize| i16::from_le_bytes(ach[at + index * 2..at + index * 2 + 2]
                .try_into().unwrap()) as f32;
            let point = [component(0), component(1), component(2)];
            output.push(matrix.map(|row| {
                ((row[0] as f64 * point[0] as f64)
                    + (row[1] as f64 * point[1] as f64)
                    + (row[2] as f64 * point[2] as f64)
                    + row[3] as f64) as f32
            }));
        }
    }
    Ok(output)
}
