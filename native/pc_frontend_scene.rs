//! Stage FE map object records read by PC `00431ba0` and submitted by `00443990`.
//!
//! The first 0x2000 bytes of STGFE.MPD are terrain data. The following
//! five-byte records are decoded against the PC front-end model table at
//! 00463878. The caller keeps object models, positions and later frame state
//! separate; this loader does not invent model callbacks or visibility.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_level_data::pe_offset;
use crate::pc_scene_draw_list::StageObject;

const MODEL_TABLE: u32 = 0x0046_3878;
const MAP_TERRAIN_BYTES: usize = 0x2000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrontendMapObject {
    pub mpd_offset: usize,
    pub code: u8,
    pub object: StageObject,
}

pub fn map_objects(exe: &[u8], mpd: &[u8]) -> Result<Vec<FrontendMapObject>, String> {
    let mut at = MAP_TERRAIN_BYTES;
    let mut objects = Vec::new();
    loop {
        let code = *mpd
            .get(at)
            .ok_or("STGFE.MPD object list lacks terminator")?;
        if code == 0xff {
            return Ok(objects);
        }
        let row = mpd.get(at..at + 5).ok_or("short Stage FE object record")?;
        let model_at = pe_offset(exe, MODEL_TABLE - 2 + u32::from(code) * 2)?;
        let model_id = i16::from_le_bytes(
            exe.get(model_at..model_at + 2)
                .ok_or("short Stage FE executable model table")?
                .try_into()
                .unwrap(),
        ) as i32;
        let x = i32::from(i16::from_be_bytes([row[1], row[2]])).wrapping_mul(-0x80000);
        let z = i32::from(i16::from_be_bytes([row[3], row[4]])).wrapping_mul(-0x80000);
        // 00431ba0 calls 0041c330 after copying each map row. These models
        // get absolute X/Z positions there. Its final height-table pass sets
        // their Y to zero for the supplied Stage FE model table.
        let position_fixed = match model_id {
            0x340 => [0xf000_0000_u32 as i32, 0, 0x1000_0000],
            0x341 => [0x0100_0000, 0, 0],
            _ => [x, 0, z],
        };
        objects.push(FrontendMapObject {
            mpd_offset: at,
            code,
            object: StageObject {
                model_id,
                position_fixed,
            },
        });
        at += 5;
    }
}

pub fn load_map_objects(
    repository: &AssetRepository,
    exe: &[u8],
) -> Result<Vec<FrontendMapObject>, String> {
    let record = repository.read_record("STAGEFE.WAD", "STGFE.MPD")?;
    map_objects(exe, &record.region[..record.declared_len])
}
