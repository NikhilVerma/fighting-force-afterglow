//! PC `0042ec10 -> 0042f3b0` main-menu input/state boundary.
//!
//! The renderer, camera transition, and later character menu are separate.

use crate::pc_level_data::pe_offset;

pub const MENU_PLAYERS: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrontTransition {
    CharacterSelection { player_count: u8 },
    Options,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MenuSound {
    pub sample: u8,
    pub volume: u8,
    pub pan: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrontMenu {
    pub option: i32,
    pub player_count: u8,
    pub solo_score_mode: bool,
    pub previous_input: [u32; MENU_PLAYERS],
    pub pressed_input: [u32; MENU_PLAYERS],
    pub transition: Option<FrontTransition>,
    pub locked_players: u32,
    option_count: i32,
}

impl FrontMenu {
    /// The normal two-controller menu uses `0046c49c` for its option count.
    pub fn from_exe(exe: &[u8]) -> Result<Self, String> {
        let at = pe_offset(exe, 0x0046_c49c)?;
        let option_count = i32::from_le_bytes(exe.get(at..at + 4)
            .ok_or("short PC menu option count")?.try_into().unwrap());
        if !(1..=32).contains(&option_count) {
            return Err(format!("PC menu option count {option_count} is invalid"));
        }
        Ok(Self {
            option: 0,
            player_count: 0,
            solo_score_mode: true,
            // `0042ec10` seeds both words to -1 before the first menu tick.
            previous_input: [u32::MAX; MENU_PLAYERS],
            pressed_input: [0; MENU_PLAYERS],
            transition: None,
            locked_players: 0,
            option_count,
        })
    }

    pub fn option_count(&self) -> i32 { self.option_count }

    /// `0042f3b0` polls both configured controls and detects rising bits.
    /// Bits 1/2 move, and bit 0x20 confirms the currently selected option.
    pub fn tick(&mut self, current: [u32; MENU_PLAYERS]) -> Vec<MenuSound> {
        let mut sounds = Vec::new();
        // `0042f3b0` clears the active-player count before option handling.
        self.player_count = 0;
        // `00449570` makes the menu's active control count two on each tick.
        for player in 0..MENU_PLAYERS {
            let edge = (current[player] ^ self.previous_input[player]) & current[player];
            self.previous_input[player] = current[player];
            self.pressed_input[player] = edge;
            if edge & 1 != 0 {
                sounds.push(MenuSound { sample: 3, volume: 255, pan: 0x1f00 });
                self.option -= 1;
                if self.option < 0 { self.option = self.option_count - 1; }
            }
            if edge & 2 != 0 {
                sounds.push(MenuSound { sample: 3, volume: 255, pan: 0x1f00 });
                self.option += 1;
                if self.option >= self.option_count { self.option = 0; }
            }
            if edge & 0x20 != 0 {
                sounds.push(MenuSound { sample: 4, volume: 127, pan: 0x1f00 });
                match self.option {
                    0 => {
                        self.player_count = 1;
                        self.solo_score_mode = true;
                        self.locked_players = 0;
                        self.transition = Some(FrontTransition::CharacterSelection { player_count: 1 });
                    }
                    1 => {
                        self.player_count = 2;
                        self.solo_score_mode = false;
                        self.locked_players = 0;
                        self.transition = Some(FrontTransition::CharacterSelection { player_count: 2 });
                    }
                    _ => self.transition = Some(FrontTransition::Options),
                }
            }
        }
        sounds
    }
}
