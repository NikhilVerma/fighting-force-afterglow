//! Read the original PC model registrations as data. The caller retains and
//! authenticates the supported FFORCE.EXE image. No address is dereferenced
//! outside that file and no code from it runs.

use std::collections::{BTreeMap, BTreeSet};

pub type Load = (i32, &'static str, u8);
pub type Alias = (i32, i32);

#[derive(Debug, Default)]
struct Registry {
    loads: Vec<Load>,
    aliases: Vec<Alias>,
}

#[derive(Debug)]
pub struct ModelCatalog {
    pub common_loads: Vec<Load>,
    pub common_aliases: Vec<Alias>,
    /// Stage 11 and common rows with aliases expanded, sorted by model ID.
    pub model_loads: Vec<Load>,
    scenes: BTreeMap<&'static str, Vec<Load>>,
    stages: BTreeMap<&'static str, Registry>,
}

impl ModelCatalog {
    pub fn scene_loads(&self, stage: &str) -> Result<&[Load], String> {
        self.scenes
            .get(stage)
            .map(Vec::as_slice)
            .ok_or_else(|| format!("Unknown scene registration for {stage}"))
    }

    pub fn stage_loads(&self, stage: &str) -> Option<&[Load]> {
        Some(&self.stages.get(stage)?.loads)
    }

    pub fn stage_aliases(&self, stage: &str) -> Option<&[Alias]> {
        Some(&self.stages.get(stage)?.aliases)
    }
}

// Virtual address minus file offset in this PE's .text and .data sections.
const TEXT_BIAS: usize = 0x400c00;
const DATA_BIAS: usize = 0x402400;
const SLOT_BASE: u32 = 0xc5a6f8;
const MODEL_COUNT: u32 = 0x399;
const STAGES: usize = 25;

fn word(bytes: &[u8]) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        *bytes.first_chunk().ok_or("truncated model operand")?,
    ))
}

fn record(exe: &'static [u8], address: u32) -> Result<&'static str, String> {
    if !(0x460000..0x472400).contains(&address) {
        return Err(format!("invalid MOD address {address:#x}"));
    }
    let data = &exe[address as usize - DATA_BIAS..0x472400 - DATA_BIAS];
    let end = data
        .iter()
        .take(13)
        .position(|&b| b == 0)
        .ok_or("unterminated MOD record")?;
    let name = std::str::from_utf8(&data[..end]).map_err(|_| "invalid MOD encoding")?;
    let stem = name.strip_suffix(".MOD").ok_or("expected MOD extension")?;
    if stem.is_empty()
        || !stem
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(format!("invalid MOD name at {address:#x}"));
    }
    Ok(name)
}

// 0041a590 initializes the callback table used by 00431510. Two slots
// share a value held in ECX. Index the writes by destination, not proximity.
fn callbacks(exe: &[u8]) -> Result<[usize; STAGES], String> {
    let mut result = [0; STAGES];
    let dispatch = &exe[0x41b90a - TEXT_BIAS..0x41c0fd - TEXT_BIAS];
    let shared = &exe[0x41ba9c - TEXT_BIAS..];
    if shared[0] != 0xb9 {
        return Err("missing shared stage callback".into());
    }
    for bytes in dispatch.windows(10) {
        let address = match bytes[..2] {
            [0xc7, 0x05] => word(&bytes[6..])?,
            [0x89, 0x0d] => word(&shared[1..])?,
            _ => continue,
        };
        let offset = word(&bytes[2..])?.wrapping_sub(0xc73c20) as usize;
        if offset >= STAGES * 4 {
            continue;
        }
        let slot = &mut result[offset / 4];
        if offset % 4 != 0 || *slot != 0 || !(0x412120..=0x416680).contains(&address) {
            return Err(format!("invalid stage callback at slot {}", offset / 4));
        }
        *slot = address as usize;
    }
    if result.contains(&0) {
        return Err("incomplete stage callback table".into());
    }
    Ok(result)
}

fn stage_body(exe: &[u8], address: usize) -> Result<usize, String> {
    // The WAD preamble ends in a store through EAX or EDX. Stages 61
    // and 66 then share a registration body via a single relative jump.
    let bytes = &exe[address - TEXT_BIAS..];
    let start = match bytes[0x1d..] {
        [0xa3, ..] => 0x22,
        [0xd1, 0x89, 0x15, ..] => 0x24,
        _ => return Err(format!("invalid stage preamble at {address:#x}")),
    };
    if word(&bytes[start - 4..])? != 0xc6d874 {
        return Err("invalid WAD cursor".into());
    }
    if bytes[start] == 0xe9 {
        let jump = word(&bytes[start + 1..])?;
        if (address as u32 + start as u32 + 5).wrapping_add(jump) != 0x414fb0 {
            return Err("unexpected shared model loader".into());
        }
        return Ok(0x414fb0);
    }
    Ok(address + start)
}

// 00443580 maintains a second table of record headers. 004316eb copies
// a header alongside a model pointer. Only pointer copies are aliases.
fn slot(bytes: &[u8]) -> Result<(u32, i32), String> {
    let address = word(bytes)?;
    let base = if address >= 0xc651c0 {
        0xc651c0
    } else {
        SLOT_BASE
    };
    let offset = address.wrapping_sub(base);
    if offset % 4 != 0 || offset / 4 >= MODEL_COUNT {
        return Err("invalid model pointer slot".into());
    }
    Ok((base, (offset / 4) as i32))
}

// Parse just the straight-line registration format from the Ghidra exports.
// A pointer write can occur between the final argument and 00443580
// (00431818). One source can also supply several writes (004166c9).
fn registry(exe: &'static [u8], start: usize) -> Result<Registry, String> {
    let mut result = Registry::default();
    let mut sources = [None; 3]; // EAX, ECX, EDX
    let mut args = Vec::with_capacity(3);
    let mut cleanup = false;
    let mut pc = start;
    let end = if start == 0x43151c {
        0x431ac2
    } else {
        0x4166eb
    };
    while pc < end {
        let bytes = &exe[pc - TEXT_BIAS..end - TEXT_BIAS];
        pc += match bytes {
            [0x6a, value, ..] if *value < 128 && args.len() < 3 => {
                args.push(u32::from(*value));
                2
            }
            [0x68, rest @ ..] if args.len() < 3 => {
                args.push(word(rest)?);
                5
            }
            [0xe8, rest @ ..] if !cleanup => {
                let target = (pc as u32 + 5).wrapping_add(word(rest)?);
                let &[group, id, address] = args.as_slice() else {
                    return Err(format!("incomplete model arguments at {pc:#x}"));
                };
                if target != 0x443580 || id >= MODEL_COUNT || group > 71 {
                    return Err(format!("invalid model registration at {pc:#x}"));
                }
                result
                    .loads
                    .push((id as i32, record(exe, address)?, group as u8));
                args.clear();
                sources.fill(None);
                cleanup = true;
                5
            }
            [0x83, 0xc4, 12, ..] if cleanup => {
                cleanup = false;
                3
            }
            [0xa1 | 0xa3, ..] | [0x8b | 0x89, 0x0d | 0x15, ..] => {
                let (reg, prefix) = match bytes[0] {
                    0xa1 | 0xa3 => (0, 1),
                    _ => (usize::from(bytes[1] >> 3), 2),
                };
                let (table, id) = slot(&bytes[prefix..]).map_err(|e| format!("{e} at {pc:#x}"))?;
                if matches!(bytes[0], 0xa1 | 0x8b) {
                    sources[reg] = Some((table, id));
                } else {
                    let (base, source) = sources[reg].ok_or("alias without source slot")?;
                    if base != table {
                        return Err("cross-table model alias".into());
                    }
                    if base == SLOT_BASE {
                        result.aliases.push((id, source));
                    }
                }
                prefix + 4
            }
            [0xc3, ..] if args.is_empty() && !cleanup && !result.loads.is_empty() => {
                return Ok(result)
            }
            _ => return Err(format!("unexpected model loader data at {pc:#x}")),
        };
    }
    Err(format!("unterminated model loader at {start:#x}"))
}

fn validate_stage(stage: &str, rows: &Registry, common: &Registry) -> Result<(), String> {
    let mut ids: BTreeSet<_> = rows.loads.iter().map(|row| row.0).collect();
    if ids.len() != rows.loads.len() {
        return Err(format!("duplicate model in stage {stage}"));
    }
    // 00431510 writes common models after the stage. Overlaps are valid.
    ids.extend(common.loads.iter().map(|row| row.0));
    for &(target, source) in &rows.aliases {
        if !ids.contains(&source) || !ids.insert(target) {
            return Err(format!("invalid model alias in stage {stage}"));
        }
    }
    Ok(())
}

fn expand(common: &Registry, first: &Registry) -> Result<Vec<Load>, String> {
    let mut rows = BTreeMap::new();
    for &(id, name, group) in first.loads.iter().chain(&common.loads) {
        if rows.insert(id, (name, group)).is_some() {
            return Err("duplicate stage 11 model".into());
        }
    }
    for &(target, source) in common.aliases.iter().chain(&first.aliases) {
        let row = *rows.get(&source).ok_or("missing stage 11 alias source")?;
        if rows.insert(target, row).is_some() {
            return Err("duplicate stage 11 alias".into());
        }
    }
    Ok(rows
        .into_iter()
        .map(|(id, (name, group))| (id, name, group))
        .collect())
}

// 00431ba0 resolves MPD codes with the table installed at 0041a590.
// These two opening catalogs include only local registrations referenced
// by that table. Shared props and the empty door draw use other paths.
fn opening_models(
    exe: &[u8],
    table: usize,
    rows: &[Load],
    skip: Option<i32>,
) -> Result<Vec<Load>, String> {
    let mut ids = BTreeSet::new();
    for pair in exe[table - DATA_BIAS..].chunks_exact(2).take(256) {
        let id = i16::from_le_bytes([pair[0], pair[1]]) as i32;
        if id == -1 {
            let mut result: Vec<_> = rows
                .iter()
                .copied()
                .filter(|(id, _, _)| ids.contains(id) && Some(*id) != skip)
                .collect();
            result.sort_unstable_by_key(|row| row.0);
            return Ok(result);
        }
        ids.insert(id);
    }
    Err(format!("Missing MPD table terminator at {table:#x}"))
}

pub fn read(exe: &'static [u8]) -> Result<ModelCatalog, String> {
    if exe.len() != 0x72800 || !exe.starts_with(b"MZ") {
        return Err("unsupported PC executable layout".into());
    }
    // Campaign MPD labels are in dispatch order in the PC string pool.
    let mut labels = exe[0x6c778..0x6cafc].chunks_exact(12).filter_map(|field| {
        let name = std::str::from_utf8(field.split(|&b| b == 0).next()?).ok()?;
        let key = name.strip_prefix("STG")?.strip_suffix(".MPD")?;
        match key.as_bytes() {
            [b'1'..=b'7', b'1'..=b'9'] | [b'1'..=b'7', b'1'..=b'9', b'A' | b'B'] => Some(key),
            _ => None,
        }
    });
    let mut stages = BTreeMap::new();
    let mut common = registry(exe, 0x43151c)?;
    common.loads.sort_unstable_by_key(|row| row.0);
    let mut scenes = BTreeMap::new();
    for callback in callbacks(exe)? {
        let stage = labels.next().ok_or("missing stage label")?;
        let mut rows = registry(exe, stage_body(exe, callback)?)?;
        let scene = match stage {
            "12" => Some(opening_models(exe, 0x460110, &rows.loads, Some(466))?),
            "13" => Some(opening_models(exe, 0x460138, &rows.loads, None)?),
            "14" | "15" | "21" | "31" | "41" => Some(rows.loads.clone()),
            _ => None,
        };
        if let Some(loads) = scene {
            scenes.insert(stage, loads);
        }
        rows.loads.sort_unstable_by_key(|row| row.0);
        validate_stage(stage, &rows, &common)?;
        if stages.insert(stage, rows).is_some() {
            return Err(format!("duplicate stage {stage}"));
        }
    }
    let model_loads = expand(&common, stages.get("11").ok_or("missing first stage")?)?;
    // Aggregate counts also catch an early return at a valid record boundary.
    if labels.next().is_some()
        || common.loads.len() != 69
        || common.aliases.len() != 5
        || stages.values().map(|r| r.loads.len()).sum::<usize>() != 873
        || stages.values().map(|r| r.aliases.len()).sum::<usize>() != 47
        || model_loads.len() != 156
        || scenes.len() != 7
    {
        return Err("incomplete PC model catalog".into());
    }
    Ok(ModelCatalog {
        common_loads: common.loads,
        common_aliases: common.aliases,
        model_loads,
        scenes,
        stages,
    })
}
