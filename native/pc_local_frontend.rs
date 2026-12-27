//! Front-end resource loads from PC 0041c5d0, read as data out of the
//! player's authenticated FFORCE.EXE. Nothing from that file runs.

use super::{FrontendLoads, MenuFighterLoad, ModelLoad};
use crate::pc_level_data::pe_offset;
use std::collections::BTreeSet;

const BODY: u32 = 0x41c5f4; // after the MODELSFE.WAD preamble
const END: u32 = 0x41c7f0;
const MODEL_COUNT: u32 = 0x399;

fn bytes(exe: &'static [u8], va: u32) -> Result<&'static [u8], String> {
    exe.get(pe_offset(exe, va)?..).ok_or_else(|| format!("short front-end field at {va:#x}"))
}

fn word(bytes: &[u8]) -> Result<u32, String> {
    Ok(u32::from_le_bytes(*bytes.first_chunk().ok_or("truncated front-end operand")?))
}

fn record(exe: &'static [u8], va: u32, extension: &str) -> Result<&'static str, String> {
    let bytes = bytes(exe, va)?;
    bytes.iter().take(13).position(|&b| b == 0)
        .and_then(|end| std::str::from_utf8(&bytes[..end]).ok())
        .filter(|name| name.strip_suffix(extension).is_some_and(|stem| {
            !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        }))
        .ok_or_else(|| format!("invalid {extension} record at {va:#x}"))
}

/// Model IDs that STGFE.MPD can place. 0041fcf0 installs this table for
/// stage slot 26. It can name a model that the front end never loads.
fn map_ids(exe: &'static [u8]) -> Result<BTreeSet<i32>, String> {
    let write = bytes(exe, 0x4200d8)?;
    if !write.starts_with(&[0xc7, 0x05]) || word(&write[2..])? != 0xc67788 {
        return Err("unexpected front-end map table initializer".into());
    }
    let mut ids = BTreeSet::new();
    for pair in bytes(exe, word(&write[6..])?)?.chunks_exact(2).take(256) {
        match i16::from_le_bytes([pair[0], pair[1]]) {
            -1 => return Ok(ids),
            id => ids.insert(id.into()),
        };
    }
    Err("front-end map table has no terminator".into())
}

pub(super) fn read(exe: &'static [u8]) -> Result<FrontendLoads, String> {
    let mut models: Vec<ModelLoad> = Vec::new();
    let mut animations = Vec::new();
    let mut characters = Vec::new();
    let mut args = Vec::with_capacity(3);
    let mut pc = BODY;
    while pc < END {
        match bytes(exe, pc)? {
            [0x6a, value, ..] if *value < 128 && args.len() < 3 => {
                args.push(u32::from(*value));
                pc += 2;
            }
            [0x68, rest @ ..] if args.len() < 3 => {
                args.push(word(rest)?);
                pc += 5;
            }
            [0xe8, rest @ ..] => {
                let target = (pc + 5).wrapping_add(word(rest)?);
                match (target, args.as_slice()) {
                    // 00443820 only forwards its arguments to 00443580.
                    (0x443580 | 0x443820, &[group, id, name])
                        if id < MODEL_COUNT && models.iter().all(|row| row.0 != id as i32) =>
                    {
                        models.push((id as i32, record(exe, name, ".MOD")?, group as u8));
                    }
                    (0x431ad0, &[slot, name]) if slot as usize == animations.len() => {
                        animations.push(record(exe, name, ".ADT")?);
                    }
                    (0x443680, &[group, slot, name]) if slot as usize == characters.len() => {
                        characters.push((record(exe, name, ".ACH")?, group as u8));
                    }
                    _ => return Err(format!("invalid front-end load at {pc:#x}")),
                }
                // Each call is followed by ADD ESP for its own arguments.
                if !bytes(exe, pc + 5)?.starts_with(&[0x83, 0xc4, args.len() as u8 * 4]) {
                    return Err(format!("unexpected front-end call cleanup at {pc:#x}"));
                }
                args.clear();
                pc += 8;
            }
            _ => return Err(format!("unexpected front-end loader data at {pc:#x}")),
        }
    }
    if pc != END || !args.is_empty() || bytes(exe, END)?.first() != Some(&0xc3) {
        return Err("unterminated front-end loader".into());
    }
    if animations.len() != characters.len() {
        return Err("front-end fighters lack matching animation records".into());
    }
    let fighters = characters.into_iter().zip(animations)
        .map(|((ach, group), adt)| MenuFighterLoad { ach, adt, group })
        .collect::<Vec<_>>().try_into()
        .map_err(|_| "expected four front-end fighters")?;
    let placed = map_ids(exe)?;
    let map_models: Vec<_> =
        models.iter().copied().filter(|row| placed.contains(&row.0)).collect();
    if map_models.is_empty() {
        return Err("front-end map table matches no loaded model".into());
    }
    Ok(FrontendLoads { models, map_models, fighters })
}
