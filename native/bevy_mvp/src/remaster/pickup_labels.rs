//! Short prompt names for the PC model IDs registered by 00431510 and the
//! stage loaders. The stand/walk selector at 00432430 owns eligibility.
pub(super) fn name(model: i32) -> Option<&'static str> {
    Some(match model {
        0x1dd => "BAT",
        0x1de | 0x1e0 | 0x1e2 => "BOTTLE",
        0x1df | 0x1e1 | 0x1e3 => "BROKEN BOTTLE",
        0x1e4 => "BASEBALL BAT",
        0x1e5 => "PIPE",
        0x1e6..=0x1e9 => "KNIFE",
        0x1eb => "IRON BAR",
        0x1ec => "FIRE AXE",
        0x1ed | 0x1ee | 0x1ff => "RAIL",
        0x1ef => "WOODEN BAT",
        0x1f0 => "GRENADE",
        0x1f1 => "DYNAMITE",
        0x1f2 => "MINE",
        0x1f3..=0x1f7 => "PISTOL",
        0x1f8 => "SHOTGUN",
        0x1f9 => "FLARE GUN",
        0x1fa => "ROCKET LAUNCHER",
        0x1fe | 0x21a | 0x21b => "ROCK",
        0x200 => "SODA CAN",
        0x201 => "EMPTY CAN",
        0x202 => "TOKEN",
        0x203 => "HEAVY GUN",
        0x204..=0x207 => "DEBRIS",
        0x208 | 0x213 | 0x214 => "BIKE PART",
        0x20a | 0x20b => "FIRE EXTINGUISHER",
        0x20c | 0x20d => "ASHTRAY",
        0x20e => "METAL BOX",
        0x20f => "SCREEN",
        0x210..=0x212 => "TIRE",
        0x215 | 0x216 => "ENGINE",
        0x217 => "WASTE BIN",
        0x218 | 0x219 | 0x21d | 0x21e | 0x232 => "CRATE",
        0x21c => "GIRDER",
        0x21f | 0x220 | 0x229..=0x22c => "FUEL DRUM",
        0x221..=0x228 => "LUGGAGE",
        0x22d..=0x230 => "SLAB",
        0x231 => "TRAFFIC CONE",
        // No MOD registration in the supplied files for these five IDs.
        0x1ea | 0x1fb..=0x1fd | 0x209 => "ITEM",
        _ => return None,
    })
}


