//! PC front-end selection index and its original first-level resource names.
//!
//! `0046e618` selects loaders `00440030`, `004400d0`, `00440120`,
//! `00440170`, and `00440080`. The loaders pass these ACH/ADT names to
//! `00443680`/`00431ad0`. `00418f00` installs the matching WAD/PDT/PPL
//! names at consecutive table entries in that same order.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
pub enum PcPlayerCharacter {
    #[default]
    Hawk = 0,
    Mace = 1,
    Smasher = 2,
    Alana = 3,
    Hawk2 = 4,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayerCharacterResources {
    /// Text pointer installed in the player actor by `0043fe90`.
    pub hud_name: &'static str,
    pub wad_name: &'static str,
    pub adt_name: &'static str,
    pub ach_name: &'static str,
    pub pdt_name: &'static str,
    pub ppl_name: &'static str,
    /// ACH/PDT register index passed by the PC loader to `00443680`.
    pub texture_group: u8,
}

impl PcPlayerCharacter {
    pub const ALL: [Self; 5] = [
        Self::Hawk, Self::Mace, Self::Smasher, Self::Alana, Self::Hawk2,
    ];

    pub fn from_index(index: usize) -> Result<Self, String> {
        Self::ALL.get(index).copied()
            .ok_or_else(|| format!("PC player selection {index} outside 0..5"))
    }

    pub const fn index(self) -> usize { self as usize }

    /// Final `00c651c0[type]` value assigned by PC `00443680` after the
    /// selected character ACH has loaded. `00443a20` uses this for the
    /// actor's visibility point and rendered model origin.
    pub const fn render_height_fixed(self) -> i32 {
        let integer = match self {
            Self::Hawk => -168,
            Self::Mace => -152,
            Self::Smasher => -164,
            Self::Alana => -140,
            Self::Hawk2 => -176,
        };
        integer * 65536
    }

    pub const fn resources(self) -> PlayerCharacterResources {
        match self {
            Self::Hawk => PlayerCharacterResources {
                hud_name: "HAWK",
                wad_name: "HAWK.WAD", adt_name: "HAWK.ADT", ach_name: "HAWK.ACH",
                pdt_name: "HAWK.PDT", ppl_name: "HAWK.PPL", texture_group: 0x24,
            },
            Self::Mace => PlayerCharacterResources {
                hud_name: "MACE",
                wad_name: "MACE.WAD", adt_name: "MACE.ADT", ach_name: "MACE.ACH",
                pdt_name: "MACE.PDT", ppl_name: "MACE.PPL", texture_group: 0x25,
            },
            Self::Smasher => PlayerCharacterResources {
                hud_name: "SMASHER",
                wad_name: "SMASHER.WAD", adt_name: "SMASHER.ADT",
                ach_name: "SMASHER.ACH", pdt_name: "SMASHER.PDT",
                ppl_name: "SMASHER.PPL", texture_group: 0x26,
            },
            Self::Alana => PlayerCharacterResources {
                hud_name: "ALANA",
                wad_name: "ALANA.WAD", adt_name: "ALANA.ADT", ach_name: "ALANA.ACH",
                pdt_name: "ALANA.PDT", ppl_name: "ALANA.PPL", texture_group: 0x27,
            },
            Self::Hawk2 => PlayerCharacterResources {
                hud_name: "BROHAWK",
                wad_name: "HAWK2.WAD", adt_name: "HAWK2.ADT",
                ach_name: "HAWK2.ACH", pdt_name: "HAWK2.PDT",
                ppl_name: "HAWK2.PPL", texture_group: 0x28,
            },
        }
    }
}

/// Solo HUD `00449ad0`: score begins four pixels after `00444830` returns
/// from drawing the selected actor name at x=16. The font advances are the
/// signed bytes at executable VA `0046e950`, shared with the HUD text parser.
pub fn solo_score_x(exe: &[u8], character: PcPlayerCharacter) -> Result<i32, String> {
    let widths = crate::pc_hud_font_widths::original_font_widths(exe)?;
    let mut x = 16 + 4;
    for &ascii in character.resources().hud_name.as_bytes() {
        let glyph = crate::pc_hud_font::glyph_index(ascii);
        x += i32::from(*widths.get(glyph).ok_or("PC HUD glyph outside width table")?) + 1;
    }
    Ok(x)
}

/// `00443680` copies ACH bytes after the leading word into the runtime
/// descriptor. `004488f0` reads its angle count at descriptor `+0x14`,
/// corresponding to source ACH `+0x18`.
pub fn animation_bone_count(ach: &[u8]) -> Result<usize, String> {
    let bytes: [u8; 4] = ach.get(0x18..0x1c)
        .ok_or("selected PC ACH has no animation bone count")?
        .try_into().unwrap();
    let count = u32::from_le_bytes(bytes) as usize;
    if !(1..=64).contains(&count) {
        return Err(format!("selected PC ACH bone count {count} outside decoder range"));
    }
    Ok(count)
}
