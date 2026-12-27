//! Read the PC rule and callback tables from the owner's FFORCE.EXE as data. The caller
//! authenticates the file. Nothing from it runs and no address is followed
//! outside it.
//!
//! The tables live in zero-filled memory. Startup code stores them one value
//! at a time, so this reads the constants out of those stores. A routine with
//! any other kind of instruction is an error, never a guess.

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleCatalog {
    /// Ordinary enemy callback per action slot. PC addresses, used as labels.
    pub actions: [u32; 289],
    /// Animation event callback per action slot, shared by every actor type.
    pub events: [u32; 289],
    /// Draw callback per scene model ID.
    pub scenes: [u32; 0x399],
    /// Kill points per actor type.
    pub scores: [i32; 54],
    /// Held actor spacing per holder type.
    pub distances: [i16; 54],
    /// Hand adjustment for models 0x1dc to 0x232: three turns, then X, Y, Z.
    pub held: [[i16; 6]; HELD_ROWS],
    /// Signed starting height per model ID, in whole PC units.
    pub heights: [i16; 0x399],
    /// Model ID and update callback for static and free items. Sorted by model.
    /// The PC treats a zero slot as no callback, so those are left out.
    pub items: Vec<(u16, u32)>,
    /// Model ID, update callback and draw callback for effects. Sorted by
    /// model. One of the two may be zero, which means the PC default.
    pub effects: Vec<(u16, u32, u32)>,
}

const TEXT: u32 = 0x401000;
const TEXT_END: u32 = 0x45d408;
const DATA: u32 = 0x460000;
const DATA_END: u32 = 0xc7bf54;
// Virtual address minus file offset in this PE's .text section.
const TEXT_BIAS: u32 = 0x400c00;

/// 00441c60 clears 0x105 words at 00c61fc0 before the initializers run.
/// 0041a590 fills most rows. 004206c0 runs later, adds seven and replaces two.
const HELD_ROWS: usize = 87;

/// First byte and the byte after RET, in the order 00441c60 reaches them.
const INITIALIZERS: [(u32, u32); 7] = [
    (0x418f00, 0x41a590),
    (0x41a590, 0x41c179),
    (0x41c180, 0x41c315),
    (0x406690, 0x4066d6),
    (0x41fcf0, 0x42010b),
    (0x420110, 0x4206c0),
    (0x4206c0, 0x420c89),
];

struct Table<const N: usize> {
    base: u32,
    width: u32,
    cells: [Option<u32>; N],
}

impl<const N: usize> Table<N> {
    fn new(base: u32, width: u32) -> Self {
        Self {
            base,
            width,
            cells: [None; N],
        }
    }

    fn store(&mut self, address: u32, width: u32, value: Option<u32>) -> Result<(), String> {
        let end = self.base + self.width * N as u32;
        if address >= end || address + width <= self.base {
            return Ok(());
        }
        let offset = address.wrapping_sub(self.base);
        if width != self.width || offset % width != 0 {
            return Err(format!("misaligned rule store at {address:#x}"));
        }
        let value = value.ok_or_else(|| format!("unknown rule value at {address:#x}"))?;
        self.cells[(offset / width) as usize] = Some(value);
        Ok(())
    }

    /// Cells without a store keep the zero that the PE loader gives them.
    fn finish<T: Copy>(
        &self,
        name: &str,
        stored: usize,
        convert: impl Fn(u32) -> T,
    ) -> Result<[T; N], String> {
        let found = self.cells.iter().flatten().count();
        if found != stored {
            return Err(format!("{name} has {found} of {stored} stored values"));
        }
        Ok(self.cells.map(|cell| convert(cell.unwrap_or(0))))
    }
}

struct Tables {
    actions: Table<289>,
    events: Table<289>,
    scenes: Table<0x399>,
    scores: Table<54>,
    distances: Table<54>,
    held: Table<{ HELD_ROWS * 6 }>,
    heights: Table<0x399>,
    items: Table<0x399>,
    updates: Table<0x399>,
    draws: Table<0x399>,
}

impl Tables {
    fn store(&mut self, address: u32, width: u32, value: Option<u32>) -> Result<(), String> {
        if !(DATA..=DATA_END - width).contains(&address) {
            return Err(format!("store outside PC data at {address:#x}"));
        }
        self.actions.store(address, width, value)?;
        self.events.store(address, width, value)?;
        self.scenes.store(address, width, value)?;
        self.scores.store(address, width, value)?;
        self.distances.store(address, width, value)?;
        self.held.store(address, width, value)?;
        self.heights.store(address, width, value)?;
        self.items.store(address, width, value)?;
        self.updates.store(address, width, value)?;
        self.draws.store(address, width, value)
    }
}

const EAX: usize = 0;
const ECX: usize = 1;
const ESP: usize = 4;
const ESI: usize = 6;
const EDI: usize = 7;

fn word(bytes: &[u8]) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        *bytes.first_chunk().ok_or("truncated rule operand")?,
    ))
}

fn half(bytes: &[u8]) -> Result<u32, String> {
    Ok(u32::from(u16::from_le_bytes(
        *bytes.first_chunk().ok_or("truncated rule operand")?,
    )))
}

/// Register in a `mod=00 rm=101` operand, which names an absolute address.
fn absolute(modrm: u8) -> Option<usize> {
    (modrm & 0xc7 == 5).then_some(usize::from(modrm >> 3))
}

/// Follow constants through one routine. It has no branches or calls.
fn initializer(exe: &[u8], start: u32, end: u32, tables: &mut Tables) -> Result<(), String> {
    let code = exe
        .get((start - TEXT_BIAS) as usize..(end - TEXT_BIAS) as usize)
        .ok_or("truncated rule initializer")?;
    let mut regs = [None::<u32>; 8];
    let mut at = 0;
    while at < code.len() {
        let bytes = &code[at..];
        let fail = || format!("unexpected rule data at {:#x}", start + at as u32);
        // A 66 prefix selects the 16-bit form of the same store.
        let (wide, op) = match bytes {
            [0x66, rest @ ..] => (false, rest),
            _ => (true, bytes),
        };
        let width = if wide { 4 } else { 2 };
        let size = match op {
            [0xc3] if wide => return Ok(()),
            // PUSH, then POP. Callers' registers are unknown here.
            [r @ 0x50..=0x57, ..] if wide && usize::from(r & 7) != ESP => 1,
            [r @ 0x58..=0x5f, ..] if wide && usize::from(r & 7) != ESP => {
                regs[usize::from(r & 7)] = None;
                1
            }
            // MOV r32, imm32.
            [r @ 0xb8..=0xbf, rest @ ..] if wide && usize::from(r & 7) != ESP => {
                regs[usize::from(r & 7)] = Some(word(rest)?);
                5
            }
            // MOV AL/CL/DL/BL, imm8.
            [r @ 0xb0..=0xb3, value, ..] if wide => {
                let reg = &mut regs[usize::from(r & 7)];
                *reg = reg.map(|old| old & !0xff | u32::from(*value));
                2
            }
            // XOR of a register with itself.
            [0x33 | 0x31, modrm @ 0xc0..=0xff, ..]
                if wide && modrm >> 3 & 7 == modrm & 7 && usize::from(modrm & 7) != ESP =>
            {
                regs[usize::from(modrm & 7)] = Some(0);
                2
            }
            // MOV [address], EAX or AX, then AL.
            [0xa3, rest @ ..] => {
                tables.store(word(rest)?, width, regs[EAX])?;
                5
            }
            [0xa2, rest @ ..] if wide => {
                tables.store(word(rest)?, 1, regs[EAX])?;
                5
            }
            // MOV [address], register.
            [0x89, modrm, rest @ ..] => {
                let reg = absolute(*modrm).ok_or_else(fail)?;
                tables.store(word(rest)?, width, regs[reg])?;
                6
            }
            [0x88, modrm, rest @ ..] if wide => {
                let reg = absolute(*modrm).filter(|&r| r < 4).ok_or_else(fail)?;
                tables.store(word(rest)?, 1, regs[reg])?;
                6
            }
            // MOV [address], immediate.
            [0xc7, 0x05, rest @ ..] => {
                let value = rest.get(4..).ok_or("truncated rule operand")?;
                let value = if wide { word(value)? } else { half(value)? };
                tables.store(word(rest)?, width, Some(value))?;
                6 + width as usize
            }
            [0xc6, 0x05, rest @ ..] if wide => {
                let value = rest.get(4).ok_or("truncated rule operand")?;
                tables.store(word(rest)?, 1, Some(u32::from(*value)))?;
                7
            }
            // REP STOSD and REP MOVSD. The copies read tables, never write one.
            [0xf3, kind @ (0xab | 0xa5), ..] if wide => {
                let count = regs[ECX].filter(|&n| n <= 0x1000).ok_or_else(fail)?;
                let target = regs[EDI].ok_or_else(fail)?;
                let value = regs[EAX].filter(|_| *kind == 0xab);
                for i in 0..count {
                    tables.store(target.wrapping_add(i * 4), 4, value)?;
                }
                regs[EDI] = Some(target.wrapping_add(count * 4));
                if *kind == 0xa5 {
                    regs[ESI] = regs[ESI].map(|v| v.wrapping_add(count * 4));
                }
                regs[ECX] = Some(0);
                2
            }
            // A lone STOSW or STOSB finishes an odd-sized fill.
            [0xab, ..] if !wide => {
                let target = regs[EDI].ok_or_else(fail)?;
                tables.store(target, 2, regs[EAX])?;
                regs[EDI] = Some(target.wrapping_add(2));
                1
            }
            [0xaa, ..] if wide => {
                let target = regs[EDI].ok_or_else(fail)?;
                tables.store(target, 1, regs[EAX])?;
                regs[EDI] = Some(target.wrapping_add(1));
                1
            }
            _ => return Err(fail()),
        };
        at += size + usize::from(!wide);
    }
    Err(format!("unterminated rule initializer at {start:#x}"))
}

/// The installed animation event callbacks, indexed by action slot.
pub fn enemy_event_handlers() -> Result<&'static [u32; 289], String> {
    Ok(&super::get()?.rules.events)
}

/// The installed scene draw callbacks, indexed by model ID. The table covers
/// every model, so callers must check that a scene really loads theirs.
pub fn scene_draw_handlers() -> Result<&'static [u32; 0x399], String> {
    Ok(&super::get()?.rules.scenes)
}

pub fn read(exe: &[u8]) -> Result<RuleCatalog, String> {
    if exe.len() != 0x72800 || !exe.starts_with(b"MZ") {
        return Err("unsupported PC executable layout".into());
    }
    let mut tables = Tables {
        actions: Table::new(0xc713c0, 4),
        events: Table::new(0xc61ae0, 4),
        scenes: Table::new(0xc72780, 4),
        scores: Table::new(0xc744c0, 4),
        distances: Table::new(0xc6f460, 2),
        held: Table::new(0xc61fc0, 2),
        heights: Table::new(0xc745c0, 2),
        items: Table::new(0xc71900, 4),
        updates: Table::new(0xc778a0, 4),
        draws: Table::new(0xc64340, 4),
    };
    for (start, end) in INITIALIZERS {
        initializer(exe, start, end, &mut tables)?;
    }
    let signed = |value: u32| value as u16 as i16;
    let held = tables.held.finish("held model table", 261, signed)?;
    // 00418f00 clears every item slot first. The effect tables start clear.
    let items = tables.items.finish("item table", 0x399, |v| v)?;
    let updates = tables.updates.finish("effect update table", 56, |v| v)?;
    let draws = tables.draws.finish("effect draw table", 47, |v| v)?;
    let rules = RuleCatalog {
        actions: tables.actions.finish("action table", 289, |v| v)?,
        // 0041a590 fills every slot with 0044e1b0, then replaces 51 of them.
        events: tables.events.finish("event table", 289, |v| v)?,
        // 0041a590 fills every slot with 004096e0 before the special cases.
        // 00406690 and 004206c0 run later and replace some of them.
        scenes: tables.scenes.finish("scene draw table", 0x399, |v| v)?,
        scores: tables.scores.finish("score table", 50, |v| v as i32)?,
        distances: tables.distances.finish("spacing table", 52, signed)?,
        held: std::array::from_fn(|row| std::array::from_fn(|word| held[row * 6 + word])),
        heights: tables.heights.finish("height table", 30, signed)?,
        items: (0u16..)
            .zip(items)
            .filter(|&(_, update)| update != 0)
            .collect(),
        effects: (0u16..)
            .zip(updates.into_iter().zip(draws))
            .filter(|&(_, callbacks)| callbacks != (0, 0))
            .map(|(model, (update, draw))| (model, update, draw))
            .collect(),
    };
    if rules.items.len() != 247 || rules.effects.len() != 56 {
        return Err("incomplete PC callback registry".into());
    }
    let effects = rules.effects.iter().flat_map(|row| [row.1, row.2]);
    let mut callbacks = rules
        .actions
        .iter()
        .copied()
        .chain(rules.events)
        .chain(rules.scenes)
        .chain(rules.items.iter().map(|row| row.1))
        .chain(effects.filter(|&address| address != 0));
    if !callbacks.all(|address| (TEXT..TEXT_END).contains(&address)) {
        return Err("callback outside PC code".into());
    }
    Ok(rules)
}








