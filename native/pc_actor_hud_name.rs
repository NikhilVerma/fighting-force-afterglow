//! Actor names assigned by PC startup `00418f00` and allocator `0042cab0`.
//!
//! This is the PC content boundary. Gameplay can keep an actor's chosen name
//! as ordinary state; it does not need to carry executable pointers.

use crate::pc_level_data::pe_offset;

const FIRST_POOL: u32 = 0x0046_f4d0;
const SECOND_POOL: u32 = 0x0046_f510;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActorHudNames {
    first: Vec<String>,
    second: Vec<String>,
    first_next: usize,
    second_next: usize,
    fixed: [Option<String>; 54],
}

impl ActorHudNames {
    pub fn from_executable(exe: &[u8]) -> Result<Self, String> {
        let first = read_name_pool(exe, FIRST_POOL)?;
        let second = read_name_pool(exe, SECOND_POOL)?;
        // `00418f00` installs these direct pointers in `00c777c0[type]`.
        // All remaining named actors use one of the two rotating pools below.
        let mut fixed: [Option<String>; 54] = std::array::from_fn(|_| None);
        for (kind, address) in [
            (0, 0x0046_296c),
            (1, 0x0046_2964),
            (2, 0x0046_295c),
            (3, 0x0046_2954),
            (4, 0x0046_294c),
            (14, 0x0046_2944),
            (32, 0x0046_293c),
            (48, 0x0046_2934),
            (49, 0x0046_2930),
            (50, 0x0046_2928),
            (53, 0x0046_2920),
        ] {
            fixed[kind] = Some(read_name(exe, address)?);
        }
        Ok(Self {
            first,
            second,
            first_next: 0,
            second_next: 0,
            fixed,
        })
    }

    /// `0042cab0` advances a pool only when it allocates an actor of that
    /// class. It resets the index when the following pointer is null.
    pub fn name_for_spawn(&mut self, source_type: i16) -> Option<&str> {
        let kind = usize::try_from(source_type).ok()?;
        if FIRST_POOL_TYPES.contains(&kind) {
            let name = self.first.get(self.first_next)?;
            self.first_next = (self.first_next + 1) % self.first.len();
            return Some(name);
        }
        if SECOND_POOL_TYPES.contains(&kind) {
            let name = self.second.get(self.second_next)?;
            self.second_next = (self.second_next + 1) % self.second.len();
            return Some(name);
        }
        self.fixed.get(kind)?.as_deref()
    }

    pub fn cursors(&self) -> [usize; 2] {
        [self.first_next, self.second_next]
    }

    pub fn restore_cursors(&mut self, cursors: [usize; 2]) -> Result<(), String> {
        if cursors[0] >= self.first.len() || cursors[1] >= self.second.len() {
            return Err(format!("PC actor name cursors {cursors:?} exceed the executable pools"));
        }
        [self.first_next, self.second_next] = cursors;
        Ok(())
    }
}

// Indices of `00c777c0` entries assigned sentinel 1 or 2 by `00418f00`.
const FIRST_POOL_TYPES: &[usize] = &[
    5, 6, 7, 8, 9, 10, 11, 13, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 31, 33, 34,
    35, 36, 37, 39, 40, 41, 42, 43, 44, 45, 46, 47, 52,
];
const SECOND_POOL_TYPES: &[usize] = &[12, 29, 30, 38];

fn read_name_pool(exe: &[u8], table: u32) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for index in 0..64 {
        let offset = pe_offset(exe, table + index * 4)?;
        let bytes: [u8; 4] = exe
            .get(offset..offset + 4)
            .ok_or("truncated PC actor name pool")?
            .try_into()
            .unwrap();
        let pointer = u32::from_le_bytes(bytes);
        if pointer == 0 {
            break;
        }
        names.push(read_name(exe, pointer)?);
    }
    if names.is_empty() || names.len() == 64 {
        return Err(format!("PC actor name pool {table:#x} has no terminator"));
    }
    Ok(names)
}

fn read_name(exe: &[u8], pointer: u32) -> Result<String, String> {
    let offset = pe_offset(exe, pointer)?;
    let bytes = exe
        .get(offset..offset + 64)
        .ok_or("truncated PC actor name")?;
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .ok_or("PC actor name exceeds 63 bytes")?;
    let name = std::str::from_utf8(&bytes[..end])
        .map_err(|error| format!("PC actor name is not UTF-8: {error}"))?;
    Ok(name.to_owned())
}


