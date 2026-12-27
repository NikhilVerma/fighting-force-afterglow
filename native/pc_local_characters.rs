//! Static reader for the supplied PC image. The caller authenticates and retains
//! the file. Addresses here describe its layout, never host pointers.
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct CharacterCatalog {
    pub stages: BTreeMap<&'static str, Stage>,
    /// Source actor type to ACH record and texture group.
    pub ach: BTreeMap<u16, (&'static str, u16)>,
    pub actor_tables: BTreeMap<u16, u32>,
}

#[derive(Debug, Default)]
pub struct Stage {
    /// Zero-based campaign index shared by the filename and callback stores.
    pub slot: usize,
    pub callback_va: u32,
    /// Sorted, including model aliases.
    pub actors: Vec<u16>,
    /// Selector and record in load order, preserving repeated selectors.
    pub banks: Vec<(u32, &'static str)>,
}

struct Image {
    text: &'static [u8],
    data: &'static [u8],
}

fn word(bytes: &[u8]) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        *bytes.first_chunk().ok_or("short character operand")?,
    ))
}

impl Image {
    fn code(&self, va: u32) -> Result<&[u8], String> {
        va.checked_sub(0x401000)
            .and_then(|i| self.text.get(i as usize..))
            .ok_or_else(|| format!("invalid character loader address {va:#x}"))
    }

    fn name(&self, va: u32, suffix: &str) -> Result<&'static str, String> {
        let bytes = va
            .checked_sub(0x460000)
            .and_then(|i| self.data.get(i as usize..))
            .ok_or_else(|| format!("invalid character name address {va:#x}"))?;
        let end = bytes
            .iter()
            .take(32)
            .position(|&b| b == 0)
            .ok_or("unterminated character name")?;
        let name = std::str::from_utf8(&bytes[..end]).map_err(|e| e.to_string())?;
        if !name.ends_with(suffix) || !name.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(format!("invalid {suffix} name at {va:#x}"));
        }
        Ok(name)
    }

    // 00418f00 stores either a literal or a shared pointer previously loaded
    // into EAX, ECX or EDX. The two runs straddle unrelated initialization.
    fn tables(&self) -> Result<BTreeMap<u16, u32>, String> {
        let immediate = |va, opcode| match self.code(va)? {
            [op, rest @ ..] if *op == opcode => word(rest),
            _ => Err(format!("missing table pointer at {va:#x}")),
        };
        let eax = immediate(0x419934, 0xb8)?;
        let ecx = immediate(0x419a55, 0xb9)?;
        let edx = immediate(0x419b28, 0xba)?;
        let mut tables = BTreeMap::new();
        for (mut va, end) in [(0x419a19, 0x419b12), (0x419b3e, 0x419b8c)] {
            while va < end {
                let (dest, ptr, size) = match self.code(va)? {
                    [0xc7, 0x05, rest @ ..] => (word(rest)?, word(&rest[4..])?, 10),
                    [0xa3, rest @ ..] => (word(rest)?, eax, 5),
                    [0x89, 0x0d, rest @ ..] => (word(rest)?, ecx, 6),
                    [0x89, 0x15, rest @ ..] => (word(rest)?, edx, 6),
                    [0xb9, ..] if va == 0x419a55 => {
                        va += 5;
                        continue;
                    }
                    _ => return Err(format!("unexpected table store at {va:#x}")),
                };
                if !(0xc79780..0xc79780 + 54 * 4).contains(&dest)
                    || dest % 4 != 0
                    || !(0x460000..0xc7bf54).contains(&ptr)
                    || ptr % 4 != 0
                {
                    return Err(format!("invalid actor table store at {va:#x}"));
                }
                let kind = ((dest - 0xc79780) / 4) as u16;
                if tables.insert(kind, ptr).is_some() {
                    return Err(format!("duplicate actor table {kind}"));
                }
                va += size;
            }
            if va != end {
                return Err("misaligned actor table stores".into());
            }
        }
        if tables.len() != 52 {
            return Err("incomplete actor tables".into());
        }
        Ok(tables)
    }

    // Campaign callbacks call straight-line helpers or end with a tail jump.
    // Helpers never call other helpers. Decode only immediate argument groups
    // and direct links, with a fixed bound on each listing.
    fn loader(
        &self,
        start: u32,
        stage: &mut Stage,
        ach: &mut BTreeMap<u16, (&'static str, u16)>,
    ) -> Result<(), String> {
        let helper = start >= 0x440030;
        let mut va = start;
        let mut args = Vec::new();
        while va - start < 256 {
            let size = match self.code(va)? {
                [0x6a, n, ..] => {
                    args.push(*n as i8 as u32);
                    2
                }
                [0x68, rest @ ..] => {
                    args.push(word(rest)?);
                    5
                }
                [op @ (0xe8 | 0xe9), rest @ ..] => {
                    let tail = *op == 0xe9;
                    let target = (va + 5)
                        .checked_add_signed(word(rest)? as i32)
                        .ok_or("invalid character loader link")?;
                    match (target, args.as_slice()) {
                        (0x4434c0 | 0x443390, [_]) if !tail => {} // resource setup
                        (0x431ad0, &[selector, name]) if !tail => {
                            stage.banks.push((selector, self.name(name, ".ADT")?));
                        }
                        (0x443680, &[group, kind, name]) if !tail && kind < 54 => {
                            let kind = kind as u16;
                            let binding = (
                                self.name(name, ".ACH")?,
                                u16::try_from(group).map_err(|_| "invalid ACH group")?,
                            );
                            if ach.insert(kind, binding).is_some_and(|old| old != binding) {
                                return Err(format!("conflicting actor binding {kind}"));
                            }
                            stage.actors.push(kind);
                        }
                        (0x440030..=0x4406b0, []) if !helper && target % 16 == 0 => {
                            self.loader(target, stage, ach)?;
                            if tail {
                                return Ok(());
                            }
                        }
                        _ => {
                            return Err(format!(
                                "unexpected character call at {va:#x} to {target:#x}"
                            ))
                        }
                    }
                    args.clear();
                    5
                }
                [0xc3, ..] if args.is_empty() => return Ok(()),
                [0xa1 | 0xa3, ..] if args.is_empty() => 5,
                [0x50, ..] if args.is_empty() => 1,
                [0x83, 0xc4, 4 | 8 | 12, ..] if args.is_empty() => 3,
                // 004401c0 copies the three loaded model pointers to the
                // following three slots. Read the alias IDs from the stores.
                [0x8b, 0x0d | 0x15, ..] if start == 0x4401c0 => 6,
                [0x89, 0x0d | 0x15, rest @ ..] if start == 0x4401c0 => {
                    let dest = word(rest)?;
                    if !(0xc5a718..=0xc5a720).contains(&dest) || dest % 4 != 0 {
                        return Err("invalid character alias store".into());
                    }
                    stage.actors.push(((dest - 0xc5a6f8) / 4) as u16);
                    6
                }
                _ => {
                    return Err(format!(
                        "unexpected character loader instruction at {va:#x}"
                    ))
                }
            };
            va += size;
        }
        Err(format!("unterminated character loader at {start:#x}"))
    }
}

pub fn read(exe: &'static [u8]) -> Result<CharacterCatalog, String> {
    let image = Image {
        text: exe.get(0x400..0x5c808).ok_or("missing character code")?,
        data: exe.get(0x5dc00..0x70000).ok_or("missing character data")?,
    };
    let actor_tables = image.tables()?;
    let mut ach = BTreeMap::new();
    // The five player loaders precede the campaign helpers.
    for va in (0x440030..0x4401c0).step_by(0x50) {
        image.loader(va, &mut Stage::default(), &mut ach)?;
    }
    let mut stages = BTreeMap::new();
    // Join the filename stores in 0041fcf0 to callback stores in 0041a590
    // by slot. Only the suffix of the filename stem is retained.
    let stores = &image.code(0x41b914)?[..0x41c107 - 0x41b914];
    for slot in 0..25 {
        let [0xc7, 0x05, operands @ ..] = image.code(0x41fd68 + slot * 10)? else {
            return Err("missing character filename store".into());
        };
        if word(operands)? != 0xc74e54 + slot * 4 {
            return Err("wrong character filename slot".into());
        }
        let path = image.name(word(&operands[4..])?, ".wad")?;
        let stage = path
            .strip_suffix(".wad")
            .and_then(|s| s.rsplit_once("CHARS"))
            .map(|(_, id)| id)
            .filter(|id| {
                matches!(
                    id.as_bytes(),
                    [b'0'..=b'9', b'0'..=b'9'] | [b'0'..=b'9', b'0'..=b'9', b'A'..=b'Z']
                )
            })
            .ok_or("invalid character stage ID")?;
        let dest = (0xc66180 + slot * 4).to_le_bytes();
        let mut matches = stores
            .windows(10)
            .filter(|w| w[..2] == [0xc7, 0x05] && w[2..6] == dest);
        let callback_va = word(&matches.next().ok_or("missing character callback")?[6..])?;
        if matches.next().is_some() || !(0x4120d0..=0x416650).contains(&callback_va) {
            return Err(format!("invalid callback for stage {stage}"));
        }
        let mut entry = Stage {
            slot: slot as usize,
            callback_va,
            ..Stage::default()
        };
        image.loader(callback_va, &mut entry, &mut ach)?;
        entry.actors.sort_unstable();
        entry.actors.dedup();
        for &(selector, _) in &entry.banks {
            if selector < 0xffff_fffd
                && !u16::try_from(selector).is_ok_and(|kind| actor_tables.contains_key(&kind))
            {
                return Err(format!("invalid animation selector for stage {stage}"));
            }
        }
        for &kind in &entry.actors {
            if (8..=10).contains(&kind) && !entry.actors.contains(&(kind - 3)) {
                return Err(format!("missing alias source for stage {stage}"));
            }
        }
        if entry.actors.is_empty()
            || entry.banks.is_empty()
            || stages.insert(stage, entry).is_some()
        {
            return Err(format!("empty or duplicate character stage {stage}"));
        }
    }
    if ach.len() != 46 {
        return Err("incomplete character bindings".into());
    }
    Ok(CharacterCatalog {
        stages,
        ach,
        actor_tables,
    })
}
