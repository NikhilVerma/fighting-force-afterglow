//! PC `0042ec10` completion counter and selected actor/stage handoff.
//! Presentation and the stage loader consume these values at separate edges.

use crate::pc_level_data::pe_offset;

pub const SELECTION_END_FRAME: i32 = 0x30;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompletionTick {
    pub counter: i32,
    /// Argument passed to PC `0044e1b0` (a one-byte return stub in this EXE).
    pub fade_request: i32,
    pub ready: bool,
}

/// `0042f162..0042f197`: 48 iterations including the locking display frame.
pub fn completion_tick(counter: i32) -> CompletionTick {
    let next = counter + 1;
    let fade_request = (0x20 - (next - 0x10).max(0)).max(0) * 8;
    CompletionTick { counter: next, fade_request, ready: next == SELECTION_END_FRAME }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrontendHandoff {
    pub player_count: usize,
    /// PC actor type written at `00c6a534 + player * 0xf4`.
    pub actor_type: [Option<i16>; 2],
    /// PC campaign index written to `00c5a6b8`.
    pub stage_index: i32,
}

/// `0042f1eb..0042f257`, with menu actor IDs read from the supplied PE.
pub fn selected_handoff(
    exe: &[u8], selection: [usize; 2], player_count: usize,
    mode: u32, alternate_stage: i32,
) -> Result<FrontendHandoff, String> {
    if !(1..=2).contains(&player_count) {
        return Err("PC menu needs one or two selected players".into());
    }
    let mut actor_type = [None; 2];
    for player in 0..player_count {
        if selection[player] >= 4 { return Err("PC menu selection outside four actors".into()); }
        let at = pe_offset(exe, 0x0046_c468 + (selection[player] as u32) * 4)?;
        let bytes: [u8; 2] = exe.get(at..at + 2)
            .ok_or("short PC menu actor table")?.try_into().unwrap();
        actor_type[player] = Some(i16::from_le_bytes(bytes));
    }
    Ok(FrontendHandoff {
        player_count,
        actor_type,
        stage_index: if mode & 2 != 0 { alternate_stage } else { 0 },
    })
}
