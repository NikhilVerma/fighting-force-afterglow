//! State boundary of PC `0042f730`, after the front menu chooses player count.

use crate::pc_front_menu::{FrontMenu, MenuSound};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionTransition { FrontMenu }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CharacterSelection {
    pub player_count: u8,
    pub character: [i32; 2],
    pub previous_input: [u32; 2],
    pub pressed_input: [u32; 2],
    pub locked_players: u32,
    pub selection_complete: bool,
    pub transition: Option<SelectionTransition>,
}

impl CharacterSelection {
    pub fn new(player_count: u8) -> Self {
        // `0046c460/64` are initialized to 1/2 in the supplied PC image.
        Self::with_characters(player_count, [1, 2])
    }

    /// `0042ec10` preserves these global selections across menu returns.
    pub fn with_characters(player_count: u8, character: [i32; 2]) -> Self {
        Self { player_count, character, previous_input: [0; 2],
            pressed_input: [0; 2], locked_players: 0,
            selection_complete: false, transition: None }
    }

    /// Both callbacks use the same PC `009522e0/e4` input-history words.
    pub fn after_front_menu(front: &FrontMenu, character: [i32; 2]) -> Self {
        let mut state = Self::with_characters(front.player_count, character);
        state.previous_input = front.previous_input;
        state.pressed_input = front.pressed_input;
        state
    }

    /// Input bits 4/8 shift among the four PC actors, 0x20 locks, 0x40 returns.
    /// This state machine does not perform the camera interpolation or draw text.
    pub fn tick(&mut self, current: [u32; 2]) -> Vec<MenuSound> {
        let mut sounds = Vec::new();
        if self.character[1] == self.character[0] {
            self.character[1] = (self.character[1] + 1) & 3;
        }
        for player in 0..2 {
            let edges = (current[player] ^ self.previous_input[player]) & current[player];
            self.previous_input[player] = current[player];
            self.pressed_input[player] = edges;
            if edges & 0x40 != 0 {
                self.transition = Some(SelectionTransition::FrontMenu);
                self.locked_players = 0;
                sounds.push(MenuSound { sample: 4, volume: 127, pan: 0x1f00 });
            }
            let bit = 1 << player;
            if self.locked_players & bit == 0 {
                if edges & 4 != 0 && self.character[player] > 0 {
                    let mut candidate = self.character[player] - 1;
                    while candidate >= 0 && self.character[..self.player_count as usize].contains(&candidate) {
                        candidate -= 1;
                    }
                    if candidate >= 0 {
                        self.character[player] = candidate;
                        sounds.push(MenuSound { sample: 3, volume: 255, pan: 0x1f00 });
                    } else {
                        sounds.push(MenuSound { sample: 5, volume: 223, pan: 0x1f00 });
                    }
                }
                if edges & 8 != 0 && self.character[player] < 3 {
                    let mut candidate = self.character[player] + 1;
                    while candidate < 4 && self.character[..self.player_count as usize].contains(&candidate) {
                        candidate += 1;
                    }
                    if candidate < 4 {
                        self.character[player] = candidate;
                        sounds.push(MenuSound { sample: 3, volume: 255, pan: 0x1f00 });
                    } else {
                        sounds.push(MenuSound { sample: 5, volume: 223, pan: 0x1f00 });
                    }
                }
                if edges & 0x20 != 0 {
                    sounds.push(MenuSound { sample: 4, volume: 127, pan: 0x1f00 });
                    self.locked_players |= bit;
                }
            }
        }
        if self.player_count == 1 && matches!(self.locked_players, 1 | 2)
            || self.player_count == 2 && self.locked_players == 3 {
            self.selection_complete = true;
        }
        sounds
    }
}
