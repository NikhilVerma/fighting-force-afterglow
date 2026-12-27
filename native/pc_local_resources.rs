//! Resource directories installed by the supported PC build at startup.
//! Read bounded fields from the player's file, in the same order as the
//! original table writers. No Ghidra exports are needed on the player's PC.

use crate::pc_level_data::pe_offset;
use std::collections::BTreeMap;

pub(crate) struct ResourceNames {
    pub textures: BTreeMap<u8, &'static str>,
    pub samples: [String; 25],
}

struct Image(&'static [u8]);

impl Image {
    fn bytes(&self, va: u32, count: usize) -> Result<&'static [u8], String> {
        let start = pe_offset(self.0, va)?;
        self.0
            .get(start..start + count)
            .ok_or_else(|| format!("Short directory field at {va:#x}"))
    }

    fn name(&self, va: u32) -> Result<&'static str, String> {
        let bytes = self.bytes(va, 32)?;
        let end = bytes
            .iter()
            .position(|&b| b == 0)
            .ok_or("Unterminated resource name")?;
        std::str::from_utf8(&bytes[..end]).map_err(|e| e.to_string())
    }

    fn operand(&self, va: u32, prefix: &[u8]) -> Result<u32, String> {
        let field = self.bytes(va, prefix.len() + 4)?;
        let bytes = field
            .strip_prefix(prefix)
            .ok_or_else(|| format!("Unexpected resource initializer at {va:#x}"))?;
        Ok(u32::from_le_bytes(
            bytes
                .try_into()
                .map_err(|_| "Invalid resource field size")?,
        ))
    }

    fn slot(&self, va: u32, prefix: &[u8], base: u32, count: usize) -> Result<usize, String> {
        let destination = self.operand(va, prefix)?;
        let offset = destination
            .checked_sub(base)
            .ok_or("Resource slot below table")? as usize;
        if offset % 4 != 0 || offset / 4 >= count {
            return Err(format!("Invalid resource slot at {va:#x}"));
        }
        Ok(offset / 4)
    }

    fn textures(&self) -> Result<BTreeMap<u8, &'static str>, String> {
        let mut groups = BTreeMap::new();
        // 00418f00 loads sparse groups. 004292b0 later visits them in
        // ascending group order regardless of the order of the writes.
        // 0041fcf0 runs later in startup and adds groups 14, 34 and 78:
        // Stage 22, the front end and the logo.
        for va in (0x418f03..0x4191c9).step_by(10).chain([0x41fcf5, 0x41fd36, 0x4200b2]) {
            let group = self.slot(va, &[0xc7, 0x05], 0xc78740, 79)? as u8;
            let name = self.name(self.operand(va + 6, &[])?)?;
            if name.len() > 12
                || !name.ends_with(".PDT")
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                || groups.insert(group, name).is_some()
            {
                return Err(format!("Invalid texture directory entry for group {group}"));
            }
        }
        Ok(groups)
    }

    fn samples(&self) -> Result<[String; 25], String> {
        let mut slots: [String; 25] = Default::default();
        let mut insert = |va, prefix: &[u8], pointer| -> Result<(), String> {
            let slot = self.slot(va, prefix, 0xc74fac, slots.len())?;
            let path = self.name(pointer)?;
            let stem = path
                .strip_prefix("wads\\SAMPS")
                .and_then(|s| s.strip_suffix(".wad"))
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
                .ok_or("Invalid sample archive path")?;
            if !slots[slot].is_empty() {
                return Err(format!("Duplicate sample archive at slot {slot}"));
            }
            slots[slot] = format!("SAMPS{stem}.WAD");
            Ok(())
        };
        // 00418f00 shares one bank across a pair of stages twice. These
        // five assignments use register values. All others store pointers
        // directly, including the deferred assignment in 0041fcf0.
        insert(0x4197c0, &[0xa3], self.operand(0x41953e, &[0xb8])?)?;
        for (load, stores) in [
            (0x419539, [0x419543, 0x419549]),
            (0x41954f, [0x4197ed, 0x4197f3]),
        ] {
            let pointer = self.operand(load, &[0xb9])?;
            for store in stores {
                insert(store, &[0x89, 0x0d], pointer)?;
            }
        }
        for va in (0x4197c5..0x4197ed)
            .step_by(10)
            .chain((0x4197f9..0x41983f).step_by(10))
            .chain((0x419939..0x419989).step_by(10))
            .chain([0x41fd2c])
        {
            insert(va, &[0xc7, 0x05], self.operand(va + 6, &[])?)?;
        }
        if slots.iter().any(String::is_empty) {
            return Err("Incomplete sample archive directory".into());
        }
        Ok(slots)
    }
}



pub(super) fn read(exe: &'static [u8]) -> Result<ResourceNames, String> {
    let image = Image(exe);
    Ok(ResourceNames {
        textures: image.textures()?,
        samples: image.samples()?,
    })
}
