//! Draw-time Stage FE pose writes from `00444540 -> 00427180`.
//!
//! The scheduler first copies eight live `0x238` pose rows to its render
//! array. `00444540` then renders the first four ACH fighters and writes
//! their joint coordinates into those copied rows. This boundary takes the
//! live actor/pose state and current camera, and returns that render copy.

use crate::pc_frontend_actor_runtime::{MENU_ACTOR_BYTES, MENU_ACTORS,
    MENU_POSE_BYTES, PC_ACTOR_ROWS};
use crate::pc_player_character::PcPlayerCharacter;
use crate::pc_pose_joints::{pose_from_render_matrix, view_matrix};

fn i32_at(row: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}
fn i16_at(row: &[u8], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}

/// Execute the four original body-pose writes on copied render rows. `achs`
/// are the raw `MODELSFE.WAD` ACH records indexed by fighter kind 0..3.
pub fn copy_and_build_menu_render_poses(
    exe: &[u8],
    achs: [&[u8]; MENU_ACTORS],
    actors: &[[u8; MENU_ACTOR_BYTES]; PC_ACTOR_ROWS],
    live_poses: &[[u8; MENU_POSE_BYTES]; PC_ACTOR_ROWS],
    camera_fixed: [i32; 3],
    camera_angles: [i16; 2],
) -> Result<[[u8; MENU_POSE_BYTES]; PC_ACTOR_ROWS], String> {
    let mut render = *live_poses;
    for slot in 0..MENU_ACTORS {
        let actor = &actors[slot];
        let kind = usize::try_from(i16_at(actor, 0x34))
            .map_err(|_| "negative Stage FE fighter kind")?;
        let ach = achs.get(kind).ok_or("Stage FE fighter kind outside ACH table")?;
        let bones = u32::from_le_bytes(ach.get(24..28)
            .ok_or("short Stage FE ACH bone count")?.try_into().unwrap()) as usize;
        if bones == 0 || 0x118 + bones * 6 > MENU_POSE_BYTES {
            return Err("Stage FE ACH bone count outside PC pose row".into());
        }
        let angles = (0..bones).map(|bone| [0, 1, 2].map(|axis|
            i16_at(&render[slot], 0x118 + bone * 6 + axis * 2)))
            .collect::<Vec<[i16; 3]>>();
        let actor_fixed = [i32_at(actor, 0x28), i32_at(actor, 0x2c), i32_at(actor, 0x30)];
        let height = PcPlayerCharacter::from_index(kind)?.render_height_fixed();
        // The original `00444540` normal render path delegates to
        // `004018e0`, `004015f0`, and `004013f0`. The shared gameplay pose
        // matrix uses the same x87 precision and source operation order;
        // SceneMatrix's f32 rotations lose one ULP at selection camera angles.
        let matrix = view_matrix(exe, camera_angles, actor_fixed,
            camera_fixed, height, i16_at(actor, 0x38),
            i32_at(actor, 0x10), i32_at(actor, 0x20))?;
        let root_word = i32_at(&render[slot], 0);
        render[slot] = pose_from_render_matrix(exe, ach, root_word,
            &angles, matrix)?;
    }
    Ok(render)
}
