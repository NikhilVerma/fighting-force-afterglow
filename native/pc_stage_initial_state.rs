//! First-stage map records and ground items at the PC stage-loader boundary.
//!
//! Sources: FFORCE.EXE 0041a590 (stage tables and item-use defaults),
//! 00432680 (pool reset), 00431ba0 (MPD loader), 00411dc0 (special object
//! expansion). The four rotation inputs are successive returns from the PC
//! random function 00453610, whose global state is owned by game startup.

use crate::pc_actor_spawn::ACTOR_BYTES;
use crate::pc_level_data::stage11_map;
use crate::pc_spawn_item::{ItemPool, ITEM_SLOTS};
use crate::pc_stage_control::ScriptState;
use crate::pc_stage_progression::StageObject;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitialMapObject {
    /// MPD placement that caused 00431ba0/00411dc0 to create this object.
    /// Metadata for joining collision records; absent from the PC 36 bytes.
    pub source_mpd_offset: usize,
    pub id: i32,
    pub x_fixed: i32,
    pub y_fixed: i32,
    pub z_fixed: i32,
    /// Signed short at PC object record +0x10.
    pub heading: i16,
}

impl InitialMapObject {
    /// Complete 36-byte object record at the fresh `00431ba0` boundary.
    pub fn pc_record(self) -> [u8; 36] {
        let mut record = [0; 36];
        record[0..4].copy_from_slice(&self.id.to_le_bytes());
        record[4..8].copy_from_slice(&self.x_fixed.to_le_bytes());
        record[8..12].copy_from_slice(&self.y_fixed.to_le_bytes());
        record[12..16].copy_from_slice(&self.z_fixed.to_le_bytes());
        record[16..18].copy_from_slice(&self.heading.to_le_bytes());
        record
    }
}

pub struct InitialStageMap {
    /// The PC loader creates 69 records. The wave callback visits the first 64.
    pub objects: Vec<InitialMapObject>,
    pub items: ItemPool,
}

impl InitialStageMap {
    pub fn wave_objects(&self) -> Result<[StageObject; 64], String> {
        if self.objects.len() < 64 {
            return Err("short PC stage object array".into());
        }
        Ok(std::array::from_fn(|index| StageObject {
            id: self.objects[index].id,
            z_fixed: self.objects[index].z_fixed,
        }))
    }
}

/// Actor array after 00432680 and 0043fe90 on a freshly zeroed process,
/// before player selection and the player-specific 00440a40 positioning.
/// The PC applies the same reset to all eight slots; player slots still need
/// the menu's actor data and health before a playable stage starts.
pub fn reset_actor_slots_from_zeroed_process() -> [[u8; ACTOR_BYTES]; 8] {
    let mut records = [[0; ACTOR_BYTES]; 8];
    for record in &mut records {
        record[4..8].copy_from_slice(&(-1i32).to_le_bytes());
        record[0x0c..0x10].copy_from_slice(&0x45i32.to_le_bytes());
        record[0x34..0x36].copy_from_slice(&(-1i16).to_le_bytes());
        record[0x58..0x5a].copy_from_slice(&(-1i16).to_le_bytes());
        record[0x74] = 0xff;
        record[0x77] = 0x3e;
        record[0x78] = 0xff;
        record[0x7d] = 0xff;
        record[0x7e] = 0xff;
        record[0x9d..0xa0].copy_from_slice(&[0xd0; 3]);
    }
    records
}

/// The stage-zero script cursor and counters after 00432680.
pub fn reset_scheduler_state() -> ScriptState {
    ScriptState {
        active_actor_threshold: -1,
        header_word_2: 1,
        ..ScriptState::default()
    }
}

/// PC `0041a590` initializes the byte at `00c6d0e4 + model_id` read by
/// item allocator `00431290`. Its 87-byte item-use region starts at model
/// 476 (`00c6d2c0`); all entries omitted below are zero after startup.
/// The values were also read directly from the initialized PC runtime.
pub fn item_default_use_count(model_id: i16) -> i8 {
    match model_id {
        477..=491 | 493..=495 | 511 | 520 => 8,
        492 | 499..=503 => 5,
        504 => 3,
        505 => 1,
        506..=509 | 515 => 4,
        512 | 514 => 99,
        522..=562 => 2,
        _ => 0,
    }
}

/// PC 00431ba0 routes these placements into the live free-item pool.
/// Renderers must not also leave an immutable copy in the static scene.
pub fn is_initial_free_item_model(model: i16) -> bool {
    (0x1dd..=0x232).contains(&model) || (0x24b..=0x254).contains(&model)
}

/// Translate 00431ba0 for the original first-stage MPD. `random_words` are
/// the four 00453610 values consumed for its four ground-item rotations.
pub fn load_stage11_initial_map(
    exe: &[u8],
    mpd: &[u8],
    random_words: [u16; 4],
) -> Result<InitialStageMap, String> {
    let source = stage11_map(exe, mpd)?;
    let mut objects = Vec::with_capacity(69);
    let mut items = ItemPool::empty();
    let mut random_index = 0;
    for placement in source.objects {
        let id = placement.model_id;
        let x = placement.x_fixed_16_16;
        let z = placement.z_fixed_16_16;
        if is_initial_free_item_model(id) {
            let random = *random_words
                .get(random_index)
                .ok_or("more than four PC ground items")?;
            random_index += 1;
            let slot = items
                .allocate(i32::from(id), x, 0, z, 0, item_default_use_count(id))
                .ok_or("PC ground-item pool exhausted")?;
            items.records[slot][0x10..0x12].copy_from_slice(&random.wrapping_mul(2).to_le_bytes());
            continue;
        }
        append_stage11_static(&mut objects,placement.mpd_offset,id,x,z);
    }
    if objects.len() != 69
        || random_index != 4
        || items
            .records
            .iter()
            .filter(|record| record[0..4] != (-1i32).to_le_bytes())
            .count()
            != 4
        || ITEM_SLOTS != 64
    {
        return Err("unexpected first-stage startup layout".into());
    }
    Ok(InitialStageMap { objects, items })
}

///Static half of431BA0. It neither constructs an item pool nor consumes RNG.
///The full loader and sparse native scene owner share this placement builder.
pub fn load_stage11_static_objects(exe:&[u8],mpd:&[u8])->Result<Vec<InitialMapObject>,String>{
    let mut objects=Vec::new();
    for placement in stage11_map(exe,mpd)?.objects{
        if !is_initial_free_item_model(placement.model_id){append_stage11_static(&mut objects,placement.mpd_offset,placement.model_id,placement.x_fixed_16_16,placement.z_fixed_16_16);}
    }
    Ok(objects)
}
fn append_stage11_static(objects:&mut Vec<InitialMapObject>,source_mpd_offset:usize,id:i16,x:i32,z:i32){
        if id == 0x398 {
            // 00411dc0 rewrites the base STG1AIRL placement and appends two
            // further fixed airliner pieces in consecutive object slots.
            for height in [0xe9a0_0000u32, 0xe720_0000, 0xe490_0000] {
                objects.push(InitialMapObject {
                    source_mpd_offset: source_mpd_offset,
                    id: 0x4f,
                    x_fixed: 0x5000_0000,
                    y_fixed: 0,
                    z_fixed: height as i32,
                    heading: 0xc000u16 as i16,
                });
            }
            return;
        }
        objects.push(InitialMapObject {
            source_mpd_offset: source_mpd_offset,
            id: i32::from(id),
            x_fixed: x,
            y_fixed: 0,
            z_fixed: z,
            heading: match id {
                0x5e | 0x5f => 0x4900,
                0x6c | 0x6d => 0xa000u16 as i16,
                _ => 0,
            },
        });
        if matches!(id, 0x5e | 0x5f | 0x6c | 0x6d) {
            // 00411dc0 adds CAR1WHLS.MOD as the following36-byte scene row.
            // 0043ceb0 later clears that row when it emits detached wheels.
            objects.push(InitialMapObject {
                source_mpd_offset: source_mpd_offset,
                id: 0x5d,
                x_fixed: x,
                y_fixed: 0,
                z_fixed: z,
                heading: if matches!(id, 0x5e | 0x5f) {
                    0x4900
                } else {
                    0xa000u16 as i16
                },
            });
        }
}
