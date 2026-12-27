//! PC front-end options input and settings from `FFORCE.EXE:0042fc30`.
//!
//! This is the state boundary. Menu drawing, control rebind screens, and
//! device playback consume its outputs separately.

use crate::pc_front_menu::MenuSound;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptionTransition {
    MainMenu,
    PlayerOneControls,
    HighScores,
    Back,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptionAudioCommand {
    /// `004427b0(value * 0xff, 0)`; `value` is deliberately not clamped
    /// before this call in the PC code.
    SetCdVolume(u32),
    /// `004426f0(0046c444, 0x80)` adjusts an existing DirectSound handle.
    SetHandleVolume { handle: u32, volume: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptionRow {
    Stage,
    Invulnerability,
    Difficulty,
    CdVolume,
    SoundVolume,
    /// The source contains a stereo toggle, but `0046c4f0` is set to 999
    /// in both executable menu layouts, so no visible row maps to it.
    Stereo,
    PlayerOneControls,
    HighScores,
    TeamMode,
    Back,
    Unresolved(u8),
}

/// The PC writes these sentinel row indices on *every* options callback.
/// `999` disables a row; the retail layout has seven visible rows, and the
/// cheat layout has nine. `0046c510` is the exclusive loop bound.
pub fn row_for(index: usize, cheat_enabled: bool) -> OptionRow {
    if cheat_enabled {
        match index {
            0 => OptionRow::Stage,
            1 => OptionRow::Invulnerability,
            2 => OptionRow::Difficulty,
            3 => OptionRow::CdVolume,
            4 => OptionRow::SoundVolume,
            5 => OptionRow::PlayerOneControls,
            6 => OptionRow::HighScores,
            7 => OptionRow::TeamMode,
            8 => OptionRow::Back,
            _ => OptionRow::Unresolved(index as u8),
        }
    } else {
        match index {
            0 => OptionRow::Difficulty,
            1 => OptionRow::CdVolume,
            2 => OptionRow::SoundVolume,
            3 => OptionRow::PlayerOneControls,
            4 => OptionRow::HighScores,
            5 => OptionRow::TeamMode,
            6 => OptionRow::Back,
            _ => OptionRow::Unresolved(index as u8),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrontOptions {
    pub selected: i32,
    pub previous_input: [u32; 2],
    pub pressed_input: [u32; 2],
    /// PC `0046f004`: CD volume in byte 3, sound in byte 2, stereo in bit 0.
    pub settings_word: u32,
    /// PC `0046f008`, bounded by the callback to 0..=2.
    pub difficulty: u8,
    /// PC `00c5a6c8`, bit 0 invulnerability, bit 1 cheat layout.
    pub cheat_flags: u32,
    pub stage_choice: u32,
    pub team_choice: u32,
    pub transition: Option<OptionTransition>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OptionsTick {
    pub sounds: Vec<MenuSound>,
    pub audio: Vec<OptionAudioCommand>,
    /// The original callback may interleave sound and device calls across
    /// controllers; consumers must replay this order.
    pub events: Vec<OptionEvent>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptionEvent {
    Sound(MenuSound),
    Audio(OptionAudioCommand),
}

impl OptionsTick {
    fn sound(&mut self, sound: MenuSound) {
        self.sounds.push(sound);
        self.events.push(OptionEvent::Sound(sound));
    }

    fn audio_command(&mut self, command: OptionAudioCommand) {
        self.audio.push(command);
        self.events.push(OptionEvent::Audio(command));
    }
}

impl FrontOptions {
    pub fn row_count(&self) -> i32 {
        if self.cheat_flags & 2 != 0 { 9 } else { 7 }
    }

    pub fn tick(&mut self, current: [u32; 2], preview_handle: u32) -> OptionsTick {
        let mut result = OptionsTick::default();
        let count = self.row_count();
        for player in 0..2 {
            let input = current[player];
            let edge = (input ^ self.previous_input[player]) & input;
            self.previous_input[player] = input;
            self.pressed_input[player] = edge;
            if edge & 0x40 != 0 {
                self.transition = Some(OptionTransition::MainMenu);
                result.sound(confirm_sound());
                return result;
            }
            if edge & 1 != 0 {
                result.sound(move_sound());
                self.selected -= 1;
                if self.selected < 0 { self.selected = count - 1; }
            }
            if edge & 2 != 0 {
                result.sound(move_sound());
                self.selected += 1;
                if self.selected >= count { self.selected = 0; }
            }
            match row_for(self.selected as usize, self.cheat_flags & 2 != 0) {
                OptionRow::Stage => {
                    if edge & 4 != 0 && self.stage_choice > 0 { self.stage_choice -= 1; }
                    if edge & 8 != 0 && self.stage_choice < 25 { self.stage_choice += 1; }
                }
                OptionRow::Invulnerability => {
                    if edge & 4 != 0 {
                        self.cheat_flags &= !1;
                        result.sound(confirm_sound());
                    }
                    if edge & 8 != 0 {
                        self.cheat_flags |= 1;
                        result.sound(confirm_sound());
                    }
                }
                OptionRow::Difficulty => {
                    if edge & 4 != 0 && self.difficulty > 0 {
                        self.difficulty -= 1;
                        result.sound(confirm_sound());
                    }
                    if edge & 8 != 0 && self.difficulty < 2 {
                        self.difficulty += 1;
                        result.sound(confirm_sound());
                    }
                }
                OptionRow::CdVolume => {
                    // The callback uses held bits, not edges, for both sliders.
                    // `uVar7` is unsigned, so left at zero underflows before
                    // the final signed clamp. Preserve that call ordering.
                    let mut value = self.settings_word >> 24;
                    if input & 4 != 0 {
                        result.audio_command(OptionAudioCommand::SetCdVolume(value.wrapping_mul(0xff)));
                        value = value.wrapping_sub(2);
                    }
                    if input & 8 != 0 {
                        value = value.wrapping_add(2);
                        result.audio_command(OptionAudioCommand::SetCdVolume(value.wrapping_mul(0xff)));
                    }
                    value = if (value as i32) < 0 { 0 } else { value.min(255) };
                    self.settings_word = (self.settings_word & 0x00ff_ffff) | value << 24;
                }
                OptionRow::SoundVolume => {
                    let mut value = (self.settings_word >> 16) & 0xff;
                    if input & 4 != 0 { value = value.wrapping_sub(2); }
                    if input & 8 != 0 { value = value.wrapping_add(2); }
                    value = if (value as i32) < 0 { 0 } else { value.min(255) };
                    self.settings_word = (self.settings_word & 0xff00_ffff) | value << 16;
                    result.audio_command(OptionAudioCommand::SetHandleVolume { handle: preview_handle, volume: 0x80 });
                }
                OptionRow::Stereo => {
                    if edge & 4 != 0 && self.settings_word & 1 != 0 {
                        self.settings_word &= !1;
                        result.sound(confirm_sound());
                    }
                    if edge & 8 != 0 && self.settings_word & 1 == 0 {
                        self.settings_word |= 1;
                        result.sound(confirm_sound());
                    }
                }
                OptionRow::TeamMode => {
                    if edge & 4 != 0 { self.team_choice = 0; }
                    else if edge & 8 != 0 { self.team_choice = 1; }
                }
                OptionRow::PlayerOneControls if edge & 0x20 != 0 => {
                    result.sound(confirm_sound());
                    self.transition = Some(OptionTransition::PlayerOneControls);
                }
                OptionRow::HighScores if edge & 0x20 != 0 => {
                    result.sound(confirm_sound());
                    self.transition = Some(OptionTransition::HighScores);
                }
                OptionRow::Back if edge & 0x20 != 0 => {
                    result.sound(confirm_sound());
                    self.transition = Some(OptionTransition::Back);
                }
                _ => {}
            }
        }
        result
    }
}

fn move_sound() -> MenuSound { MenuSound { sample: 3, volume: 0xff, pan: 0x1f00 } }
fn confirm_sound() -> MenuSound { MenuSound { sample: 4, volume: 0x7f, pan: 0x1f00 } }
