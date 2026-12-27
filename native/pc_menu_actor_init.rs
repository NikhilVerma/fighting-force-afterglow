//! Player selection binding at PC `0043fe90`, after the stage actor reset.
//!
//! The selected index comes from the menu (`0042ec10`). Character WAD, ACH,
//! and ADT loads are earlier indirect calls in `00440d40`; this function
//! translates the subsequent actor/control-record writes only.

pub const ACTOR_BYTES: usize = 0xf4;
pub const NAME_COUNT: usize = 5;
pub const CONTROL_RECORD_BYTES: usize = 0x28;

/// `0043fe90` stack tables indexed by the menu's selected character number.
pub const STARTING_STAT_A: [u8; NAME_COUNT] = [0x60, 0x58, 0x70, 0x50, 0x60];
pub const STARTING_STAT_B: [u8; NAME_COUNT] = [0x80, 0x88, 0x70, 0x90, 0x80];

/// Player type at actor `+0x34` is the front-end choice index. `0043fe90`
/// copies the corresponding source table bytes to the player control record.
pub fn selected_stat(actor: &[u8; ACTOR_BYTES], table: &[u8; NAME_COUNT]) -> Result<u8, String> {
    let kind = i16::from_le_bytes(actor[0x34..0x36].try_into().unwrap());
    let index: usize = kind.try_into()
        .map_err(|_| format!("PC player kind {kind} is not selected"))?;
    table.get(index).copied()
        .ok_or_else(|| format!("PC player kind {kind} outside character table"))
}

/// `004406d0` runs when the front-end starts a new game, before character
/// selection. It writes the health values which the later stage actor reset
/// deliberately preserves.
pub fn initialize_new_game_health(actors: &mut [[u8; ACTOR_BYTES]; 8]) {
    for actor in actors {
        let selected = i16::from_le_bytes([actor[0x34], actor[0x35]]);
        if selected == -1 {
            continue;
        }
        for at in [0x42, 0x44, 0x46] {
            actor[at..at + 2].copy_from_slice(&(crate::pc_player_life::PC_NEW_GAME_HEALTH as u16).to_le_bytes());
        }
        actor[0x48..0x4a].copy_from_slice(&(crate::pc_player_life::PC_NEW_GAME_MAX_HEALTH as u16).to_le_bytes());
        actor[0x9d] = 0;
        actor[0x9e] = 0;
        actor[0x9f] = 0;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedPlayers {
    pub actors: [[u8; ACTOR_BYTES]; 8],
    /// Records at PC addresses `00c74430` and `00c74458`.
    pub control: [[u8; CONTROL_RECORD_BYTES]; 2],
}

fn write_u32(record: &mut [u8], at: usize, value: u32) {
    record[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Bind the menu's chosen characters to an already reset PC actor array.
/// `name_pointers` are `00c777c0 + selected_index * 4`, populated by the
/// original global table initializer. The model mesh itself is in the ACH
/// table and is not stored in this actor field.
pub fn bind_selected_players(
    mut actors: [[u8; ACTOR_BYTES]; 8],
    selected: [i16; 2],
    player_count: usize,
    name_pointers: [u32; NAME_COUNT],
) -> Result<SelectedPlayers, String> {
    if !(1..=2).contains(&player_count) {
        return Err("PC player count must be one or two".into());
    }
    let mut control = [[0; CONTROL_RECORD_BYTES]; 2];
    for player in 0..player_count {
        let index = selected[player];
        if index == -1 {
            continue;
        }
        let index: usize = index
            .try_into()
            .map_err(|_| "negative character selection")?;
        if index >= NAME_COUNT {
            return Err(format!("character selection {index} outside PC table"));
        }
        actors[player][0x34..0x36].copy_from_slice(&(index as i16).to_le_bytes());
        write_u32(
            &mut actors[player],
            0xb4,
            if player == 0 {
                0x00c7_4430
            } else {
                0x00c7_4458
            },
        );
        write_u32(&mut actors[player], 0xb8, 0);
        write_u32(&mut actors[player], 0xf0, name_pointers[index]);
        control[player][5] = STARTING_STAT_A[index];
        control[player][7] = STARTING_STAT_B[index];
    }
    Ok(SelectedPlayers { actors, control })
}

/// Entries of the indirect character loader table at PC `0046e618`.
pub const CHARACTER_LOADERS: [u32; NAME_COUNT] = [
    0x0044_0030, // Hawk WAD, ACH slot 0, ADT slot 0
    0x0044_00d0, // Mace, slot 1
    0x0044_0120, // Smasher, slot 2
    0x0044_0170, // Alana, slot 3
    0x0044_0080, // Hawk2, slot 4
];
