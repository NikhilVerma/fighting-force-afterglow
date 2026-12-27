//! PC stage data formats traced from the original executable.
//!
//! `FUN_00431ba0` parses STG11.MPD after the terrain tiles, using the
//! stage-zero model table at VA 0x004600a0. `FUN_0042cce0` interprets the
//! wave stream at VA 0x00463890. Other stage streams use the same decoder,
//! with opcode-specific prefixes and object rows retained at this boundary.

use std::convert::TryInto;

const MODEL_TABLE_VA: u32 = 0x0046_00a0;
const SCRIPT_VA: u32 = 0x0046_3890;
const TERRAIN_BYTES: usize = 0x2000;

/// Stage-zero values written by FFORCE.EXE FUN_0041a590 and read by FUN_00440a40.
pub const STAGE11_PLAYER_START_X_FIXED: i32 = -1944 * 0x10000;
pub const STAGE11_PLAYER_START_Z_FIXED: i32 = -3600 * 0x10000;
pub const STAGE11_PLAYER_START_HEADING: i16 = 0x200;

#[derive(Debug, PartialEq, Eq)]
pub struct StageObject {
    pub mpd_offset: usize,
    pub code: u8,
    pub model_id: i16,
    pub x_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CollisionRecord {
    pub mpd_offset: usize,
    pub type_code: u8,
    /// Type selected by PC 00431ba0 before geometry and gate table reads.
    pub runtime_type: u8,
    /// Initial runtime short at record +0x0c; FUN_00437ce0 handles only >1.
    pub initial_collision_gate: i16,
    pub bounds: [i32; 4],
    pub geometry: CollisionGeometry,
}

/// Retained MPD controls selected by00431ba0's ordered collision walk.
/// Indices identify source map records, not pointers or generated prop colliders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CollisionControls {
    pub exit: Option<usize>,
    /// Secondary control at00c6f984, used by shared floor/script callbacks.
    pub floor: Option<usize>,
    /// Distinct crossing barrier at00c6f988.
    pub crossing: Option<usize>,
}
impl CollisionControls {
    pub fn from_records(records: &[CollisionRecord]) -> Self {
        let mut controls = Self::default();
        for (index,record) in records.iter().enumerate() {
            //00431ba0 retains these independently of exit/secondary control.
            if matches!(record.type_code,16 | 20 | 29 | 30)
                || (record.type_code==37 && controls.floor.is_some()) {
                controls.crossing=Some(index);
            }
            match record.type_code {
                15 | 19 | 23 | 26 => controls.floor = Some(index),
                14 => {
                    if controls.exit.is_none() { controls.exit = Some(index); }
                    else { controls.floor = Some(index); }
                }
                37 if controls.floor.is_none() => {
                    if controls.exit.is_none() { controls.exit = Some(index); }
                    else { controls.floor = Some(index); }
                }
                _ => {},
            }
        }
        controls
    }
}

/// PC 00431ba0's source-code dispatch. The groups below cover every code
/// present in the supplied numbered campaign MPDs; unobserved codes stay
/// explicit until their source branch and table entries are checked.
fn runtime_collision_type(source: u8) -> Result<u8, String> {
    match source {
        0 | 14 | 16 | 19 | 21 | 23 | 26 | 27 | 33 | 34 | 35 | 37 | 40 | 41 | 42 => Ok(0),
        15 | 17 | 18 | 20 | 22 | 28 | 29 | 30 | 31 | 32 => Ok(17),
        2 | 3 | 4 | 7 | 8 | 9 | 10 | 11 | 12 | 25 | 38 | 39 => Ok(source),
        _ => Err(format!("untraced MPD collision type {source}")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionGeometry {
    Rectangle {
        min_x: i32,
        max_x: i32,
        min_z: i32,
        max_z: i32,
    },
    Circle {
        center_x: i32,
        center_z: i32,
        radius: i32,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct StageMap {
    pub objects: Vec<StageObject>,
    pub collision_records: Vec<CollisionRecord>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SpawnRecord {
    pub virtual_address: u32,
    pub delay: i16,
    pub fields: [i16; 12],
}

#[derive(Debug, PartialEq, Eq)]
pub struct StageEvent {
    pub virtual_address: u32,
    pub opcode: i16,
    /// Opcode-specific words before the common spawn header.
    pub prefix: Vec<i16>,
    pub header: [i16; 3],
    pub spawns: Vec<SpawnRecord>,
    /// Opcodes 17/18 use six-word object rows in place of a spawn header.
    pub scripted_objects: Vec<[i16; 6]>,
}

fn le16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or("short little-endian word")?
            .try_into()
            .unwrap(),
    ))
}

fn le32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or("short little-endian dword")?
            .try_into()
            .unwrap(),
    ))
}

fn signed_be16(bytes: &[u8]) -> Result<i16, String> {
    Ok(i16::from_be_bytes(
        bytes
            .get(..2)
            .ok_or("short big-endian word")?
            .try_into()
            .unwrap(),
    ))
}

fn next_word(bytes: &[u8], cursor: &mut usize) -> Result<i16, String> {
    let value = le16(bytes, *cursor)? as i16;
    *cursor += 2;
    Ok(value)
}

/// Resolve a source executable address at the checked asset-loading boundary.
pub fn pe_offset(exe: &[u8], va: u32) -> Result<usize, String> {
    if exe.get(..2) != Some(b"MZ") {
        return Err("not a PE executable".into());
    }
    let pe = le32(exe, 0x3c)? as usize;
    if exe.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("invalid PE signature".into());
    }
    let section_count = le16(exe, pe + 6)? as usize;
    let optional_size = le16(exe, pe + 20)? as usize;
    let image_base = le32(exe, pe + 24 + 28)?;
    let rva = va.checked_sub(image_base).ok_or("VA below image base")?;
    for index in 0..section_count {
        let entry = pe + 24 + optional_size + index * 40;
        let virtual_size = le32(exe, entry + 8)?;
        let section_rva = le32(exe, entry + 12)?;
        let raw_size = le32(exe, entry + 16)?;
        let raw_offset = le32(exe, entry + 20)?;
        if rva >= section_rva && rva - section_rva < virtual_size.min(raw_size) {
            return Ok((raw_offset + rva - section_rva) as usize);
        }
    }
    Err(format!("VA {va:#x} outside file-backed PE sections"))
}

pub fn stage11_map(exe: &[u8], mpd: &[u8]) -> Result<StageMap, String> {
    stage_map_with_model_table(exe, mpd, MODEL_TABLE_VA)
}

/// `00431ba0` reads the model lookup table selected by the stage loader.
/// The record envelope and collision decoding are shared across stages;
/// callers provide the table VA installed for the chosen stage.
pub fn stage_map_with_model_table(
    exe: &[u8],
    mpd: &[u8],
    model_table_va: u32,
) -> Result<StageMap, String> {
    if mpd.len() < TERRAIN_BYTES + 2 {
        return Err("short stage MPD".into());
    }
    let mut cursor = TERRAIN_BYTES;
    let mut objects = Vec::new();
    while mpd.get(cursor) != Some(&0xff) {
        let row = mpd.get(cursor..cursor + 5).ok_or("short MPD object")?;
        let code = row[0];
        if code == 0 {
            return Err("zero MPD object code".into());
        }
        let lookup_va = model_table_va - 2 + u32::from(code) * 2;
        let model_id = le16(exe, pe_offset(exe, lookup_va)?)? as i16;
        let raw_x = i32::from(signed_be16(&row[1..3])?);
        let raw_z = i32::from(signed_be16(&row[3..5])?);
        objects.push(StageObject {
            mpd_offset: cursor,
            code,
            model_id,
            x_fixed_16_16: raw_x.checked_mul(-0x80000).ok_or("object X overflow")?,
            z_fixed_16_16: raw_z.checked_mul(-0x80000).ok_or("object Z overflow")?,
        });
        cursor += 5;
    }
    cursor += 1;
    let mut collision_records = Vec::new();
    while mpd.get(cursor) != Some(&0xff) {
        let row = mpd.get(cursor..cursor + 9).ok_or("short MPD collision")?;
        let mut bounds = [0; 4];
        for (index, value) in bounds.iter_mut().enumerate() {
            *value = -8 * i32::from(signed_be16(&row[1 + 2 * index..3 + 2 * index])?);
        }
        let runtime_type =
            runtime_collision_type(row[0]).map_err(|error| format!("{error} at {cursor:#x}"))?;
        let geometry = match runtime_type {
            // 0041a590's DAT_00c77700 entries select circle class two.
            2 | 3 | 4 | 12 | 38 | 39 => {
                let center_x = (bounds[0] + bounds[2]) >> 1;
                let center_z = (bounds[1] + bounds[3]) >> 1;
                CollisionGeometry::Circle {
                    center_x,
                    center_z,
                    radius: (bounds[0] - center_x).max(bounds[1] - center_z),
                }
            }
            // All other observed runtime types select class-zero rectangles.
            0 | 7 | 8 | 9 | 10 | 11 | 17 | 25 => CollisionGeometry::Rectangle {
                min_x: bounds[2],
                max_x: bounds[0],
                min_z: bounds[3],
                max_z: bounds[1],
            },
            code => {
                return Err(format!(
                    "untraced runtime collision type {code} at {cursor:#x}"
                ));
            }
        };
        collision_records.push(CollisionRecord {
            mpd_offset: cursor,
            type_code: row[0],
            runtime_type,
            // 0041a590 initializes DAT_00c6bee0[0] to gate two; all
            // other runtime types seen in campaign MPDs have gate zero.
            initial_collision_gate: if runtime_type == 0 { 2 } else { 0 },
            bounds,
            geometry,
        });
        cursor += 9;
    }
    if cursor != mpd.len() - 1 {
        return Err(format!("unexpected MPD end at {cursor:#x}"));
    }
    Ok(StageMap {
        objects,
        collision_records,
    })
}

pub fn stage11_events(exe: &[u8]) -> Result<Vec<StageEvent>, String> {
    let events = stage_events_with_va(exe, SCRIPT_VA)?;
    if events.last().is_none_or(|event| {
        event.virtual_address + 8 + event.spawns.len() as u32 * 26 != 0x0046_3abe
    }) {
        return Err("unexpected Stage 11 event terminator".into());
    }
    Ok(events)
}

/// Parse a PC 0041a590 event stream using the cursor advances in 0042cce0.
/// Opcode 14 calls 004066e0, which does not advance the stream cursor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StageEventTermination {
    MarkerMinusOne,
    CompletionHeader,
    EmptyHeader,
    NegativeSpawnHeader,
}
#[derive(Debug)]
pub struct StageEventStream {
    pub events: Vec<StageEvent>,
    pub termination: StageEventTermination,
    /// Address of the consumed -1 marker, or cursor after a terminal header.
    pub end_address: u32,
}

pub fn stage_events_with_va(exe: &[u8], script_va: u32) -> Result<Vec<StageEvent>, String> {
    Ok(stage_event_stream_with_va(exe, script_va)?.events)
}

pub fn stage_event_stream_with_va(exe: &[u8], script_va: u32) -> Result<StageEventStream, String> {
    let origin = pe_offset(exe, script_va)?;
    let mut cursor = origin;
    let mut events = Vec::new();
    for _ in 0..128 {
        let event_va = script_va + (cursor - origin) as u32;
        let opcode = next_word(exe, &mut cursor)?;
        if opcode == -1 {
            return Ok(StageEventStream {
                events,
                termination: StageEventTermination::MarkerMinusOne,
                end_address: event_va,
            });
        }
        if !matches!(opcode, 1..=4 | 6..=12 | 14..=20) {
            return Err(format!("untraced stage opcode {opcode} at {event_va:#x}"));
        }
        if matches!(opcode, 17 | 18) {
            let count = next_word(exe, &mut cursor)?;
            if !(0..=64).contains(&count) {
                return Err(format!("invalid scripted object count at {event_va:#x}"));
            }
            let mut scripted_objects = Vec::with_capacity(count as usize);
            for _ in 0..count {
                let mut row = [0; 6];
                for word in &mut row {
                    *word = next_word(exe, &mut cursor)?;
                }
                scripted_objects.push(row);
            }
            events.push(StageEvent {
                virtual_address: event_va,
                opcode,
                prefix: Vec::new(),
                header: [count, 0, 0],
                spawns: Vec::new(),
                scripted_objects,
            });
            continue;
        }
        let prefix_len = match opcode {
            11 | 12 => 2,
            16 => 3,
            _ => 0,
        };
        let mut prefix = Vec::with_capacity(prefix_len);
        for _ in 0..prefix_len {
            prefix.push(next_word(exe, &mut cursor)?);
        }
        let header = [
            next_word(exe, &mut cursor)?,
            next_word(exe, &mut cursor)?,
            next_word(exe, &mut cursor)?,
        ];
        if !(-1..=64).contains(&header[0]) {
            return Err(format!("invalid spawn count at {event_va:#x}"));
        }
        let mut spawns = Vec::with_capacity(header[0].max(0) as usize);
        for _ in 0..header[0].max(0) {
            let spawn_va = script_va + (cursor - origin) as u32;
            let delay = next_word(exe, &mut cursor)?;
            let mut fields = [0; 12];
            for field in &mut fields {
                *field = next_word(exe, &mut cursor)?;
            }
            spawns.push(SpawnRecord {
                virtual_address: spawn_va,
                delay,
                fields,
            });
        }
        events.push(StageEvent {
            virtual_address: event_va,
            opcode,
            prefix,
            header,
            spawns,
            scripted_objects: Vec::new(),
        });
        // These terminal envelopes end the observed PC stage streams. Some
        // arrays share their final header word with the next stage's first
        // opcode instead of storing a separate -1 marker.
        if (opcode == 2 && header[0] == 0) || (header[0] == 0 && header[1] == 0) || header[0] == -1
        {
            let termination = if opcode == 2 && header[0] == 0 {
                StageEventTermination::CompletionHeader
            } else if header[0] == -1 {
                StageEventTermination::NegativeSpawnHeader
            } else {
                StageEventTermination::EmptyHeader
            };
            return Ok(StageEventStream {
                events,
                termination,
                end_address: script_va + (cursor - origin) as u32,
            });
        }
    }
    Err("stage event stream did not terminate".into())
}
