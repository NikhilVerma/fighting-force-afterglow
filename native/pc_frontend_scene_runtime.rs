//! Live Stage FE map rows from `00431ba0`, advanced through `0042ec10`.
//!
//! The executable's `00420110` sets the Stage FE height table before the
//! map loader uses it. `0041e480` updates HELCOP on every front-end tick.

use crate::pc_frontend_runtime::{FRONT_SCENE_ROW_BYTES, FRONT_SCENE_ROWS};
use crate::pc_frontend_scene::FrontendMapObject;
use crate::pc_level_data::pe_offset;

const SINE_TABLE: u32 = 0x0046_7f50;

#[derive(Clone, Debug)]
pub struct FrontendSceneRuntime {
    pub rows: [[u8; FRONT_SCENE_ROW_BYTES]; FRONT_SCENE_ROWS],
    pub count: usize,
}

fn put_i32(row: &mut [u8; FRONT_SCENE_ROW_BYTES], at: usize, value: i32) {
    row[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn get_i32(row: &[u8; FRONT_SCENE_ROW_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}

fn put_i16(row: &mut [u8; FRONT_SCENE_ROW_BYTES], at: usize, value: i16) {
    row[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn get_i16(row: &[u8; FRONT_SCENE_ROW_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}

fn sine(exe: &[u8], index: i32) -> Result<i32, String> {
    let at = pe_offset(exe, SINE_TABLE + (((index as u32) & 0x7ff) << 1))?;
    let bytes: [u8; 2] = exe.get(at..at + 2).ok_or("short Stage FE sine table")?
        .try_into().unwrap();
    Ok(i16::from_le_bytes(bytes) as i32)
}

impl FrontendSceneRuntime {
    /// Build the 0x24-byte live rows in the order of STGFE.MPD. The map
    /// parser supplies the source `00431ba0` X/Z values and `0041c330`
    /// special positions; this applies its subsequent height-table pass.
    pub fn from_map_objects(objects: &[FrontendMapObject]) -> Result<Self, String> {
        if objects.len() > FRONT_SCENE_ROWS {
            return Err(format!("Stage FE has {} scene rows, capacity is {FRONT_SCENE_ROWS}", objects.len()));
        }
        let mut rows = [[0u8; FRONT_SCENE_ROW_BYTES]; FRONT_SCENE_ROWS];
        for (index, object) in objects.iter().enumerate() {
            let row = &mut rows[index];
            let model = object.object.model_id;
            put_i32(row, 0, model);
            let [x, _, z] = object.object.position_fixed;
            put_i32(row, 4, x);
            put_i32(row, 12, z);
            // `00420110` sets c74c40=ce00 and c74c42=fd00. The final
            // `00431ba0` pass sign-extends those height-table words << 16.
            let height_word: i16 = match model {
                0x340 => 0xce00u16 as i16,
                0x341 => 0xfd00u16 as i16,
                _ => 0,
            };
            put_i32(row, 8, (height_word as i32) << 16);
            // `0041c330` installs the two police car headings.
            let heading = match model { 0x343 => 0x2000u16 as i16,
                0x344 => 0xd000u16 as i16, _ => 0 };
            put_i16(row, 0x10, heading);
        }
        Ok(Self { rows, count: objects.len() })
    }

    /// Advance scene callbacks before `0042ec10` copies live rows to the
    /// render rows. Other FE map IDs have no registered update callback.
    pub fn advance(&mut self, exe: &[u8]) -> Result<(), String> {
        for row in &mut self.rows[..self.count] {
            match get_i32(row, 0) {
                0x340 => {
                    // `0041e420`: AIRLINER path, retained for a modded map.
                    let angle = get_i16(row, 0x10) as i32;
                    let index = angle >> 5;
                    put_i32(row, 4, get_i32(row, 4).wrapping_add(
                        sine(exe, index)?.wrapping_mul(0x100)));
                    put_i32(row, 12, get_i32(row, 12).wrapping_sub(
                        sine(exe, index + 0x200)?.wrapping_mul(0x100)));
                    put_i16(row, 0x10, (angle as i16).wrapping_add(0x20));
                }
                0x341 => {
                    // `0041e480`: lookup uses the *old* X angle, then
                    // the callback advances it by -0x80 and fixes Z angle.
                    let angle = get_i16(row, 0x12) as i32;
                    let index = angle >> 5;
                    let sin = sine(exe, index)?;
                    let cos = sine(exe, index + 0x200)?;
                    put_i32(row, 8, get_i32(row, 8).wrapping_add(
                        sin.wrapping_mul(0x100)));
                    put_i32(row, 12, get_i32(row, 12).wrapping_sub(
                        cos.wrapping_mul(0x100)));
                    put_i32(row, 4, get_i32(row, 4).wrapping_add(
                        sin.wrapping_mul(0x40)));
                    put_i16(row, 0x12, (angle as i16).wrapping_sub(0x80));
                    put_i16(row, 0x14, 0x800);
                }
                _ => {}
            }
        }
        Ok(())
    }
}
