//! PC stage wave unlock and one-player exit decisions.
//!
//! Sources: FFORCE.EXE 00407aa0, 00404140, 00432990, 00440d40, 00441c60.

pub const WAVE_GATE_Z: i32 = -0x0600_0000; // -1536 in 16.16
pub const PRUNE_ITEM_Z: i32 = -0x0700_0000; // -1792 in 16.16
pub const PRUNE_OBJECT_Z: i32 = PRUNE_ITEM_Z; // legacy probe constant
pub const EXIT_GATE_Z: i32 = 0x0a00_0000; // +2560 in 16.16
pub const COMPLETION_FRAME: i32 = 0xf0;

/// Route selection shown by the Stage 22 presentation callback `00449ad0`.
/// Its `00430f60` angle is signed, and the central interval is inclusive.
pub fn stage22_route_for_view_angle(angle: i16) -> u8 {
    if angle < -0x2000 {
        0
    } else if angle <= 0x2000 {
        2
    } else {
        1
    }
}

/// `00441c60` uses the byte at `00c5b578` after a successful stage return.
/// Stage 22 (index six) selects one of three maps. Stage 51 (index fourteen)
/// selects by zero versus nonzero. Invalid Stage 22 values leave the PC at
/// index six; reject them at the native boundary rather than looping there.
pub fn routed_campaign_successor(stage_index: usize, route: u8) -> Result<usize, String> {
    match stage_index {
        6 => match route {
            0 => Ok(10), // Stage 33
            1 => Ok(8),  // Stage 32A
            2 => Ok(7),  // Stage 31
            other => Err(format!("Stage 22 has unsupported PC route byte {other}")),
        },
        14 => Ok(if route == 0 { 15 } else { 19 }), // Stage 61 or 65
        other => Err(format!("campaign index {other} has no 00c5b578 branch")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage42RoutePlayer {
    /// Actor `+0x28`, in the original 16.16 world X units.
    pub x_fixed: i32,
    pub health: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage42RouteStep {
    pub route: u8,
    pub completion_timer: i32,
    pub exit_crossed: bool,
}

/// Stage-index-thirteen branch of `00432990`. The first active player's X
/// writes the route before the second, so a second living player can override
/// it. In solo play the PC checks player one even when health is zero.
/// Another callback advances a nonzero completion timer; this function only
/// starts it at one and tests whether it already exceeds 0xd2.
pub fn stage42_route_step(
    first: Stage42RoutePlayer,
    second: Option<Stage42RoutePlayer>,
    current_route: u8,
    completion_timer: i32,
) -> Stage42RouteStep {
    let active = if let Some(second) = second {
        [Some(first).filter(|player| player.health > 0),
         Some(second).filter(|player| player.health > 0)]
    } else {
        [Some(first), None]
    };
    let mut route = current_route;
    let mut outside_corridor = true;
    let mut any_active = false;
    for player in active.into_iter().flatten() {
        any_active = true;
        let x = player.x_fixed >> 16;
        if x >= 0x1c00 {
            route = 1;
        } else if x <= 0xc00 {
            route = 0;
        } else {
            outside_corridor = false;
        }
    }
    if !any_active {
        return Stage42RouteStep {
            route,
            completion_timer,
            exit_crossed: false,
        };
    }
    let completion_timer = if completion_timer == 0 && outside_corridor {
        1
    } else {
        completion_timer
    };
    Stage42RouteStep {
        route,
        completion_timer,
        exit_crossed: completion_timer > 0xd2,
    }
}



/// Stage-index-six branch of `00432990`. The three comparisons define the
/// area that keeps the level active after its opcode-3 timer resets Hawk.
/// Leaving that area requests the common completion sequence even while the
/// script lock remains set.
pub fn stage22_exit_crossed(x_fixed: i32, z_fixed: i32) -> bool {
    !(x_fixed > -0x0c50_0000 && x_fixed < -0x0028_0000 && z_fixed < 0x04a8_0000)
}

/// One-player branches of PC `00432990` for the campaign stages currently
/// hosted by Bevy. An unknown index is deliberately not treated as an exit.
/// The arguments are the original actor `+0x28` and `+0x30` fixed coordinates.
pub fn solo_stage_exit_crossed(stage_index: usize, x_fixed: i32, z_fixed: i32) -> Option<bool> {
    Some(match stage_index {
        0 => z_fixed >= 0x0a00_0000,
        1 => z_fixed <= -0x0700_0000,
        2 => z_fixed >= 0x0320_0000,
        3 => z_fixed >= 0x07c0_0000,
        4 => false,
        5 => z_fixed >= 0x0910_0000,
        6 => stage22_exit_crossed(x_fixed, z_fixed),
        // 00432990 campaign-index-seven branch: inclusive negative-X exit.
        7 => x_fixed <= -0x1d10_0000,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerProgress {
    pub z_fixed: i32,
    pub health: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StagePlayers {
    pub player_count: i32,
    pub players: [PlayerProgress; 2],
}

impl StagePlayers {
    /// 00404140, with the first level's fixed threshold.
    pub fn crossed_wave_gate(self) -> bool {
        if self.player_count == 1 {
            WAVE_GATE_Z < self.players[0].z_fixed
        } else {
            !(self.players[0].health > 0 && self.players[0].z_fixed < WAVE_GATE_Z)
                && !(self.players[1].health > 0 && self.players[1].z_fixed < WAVE_GATE_Z)
        }
    }

    /// Stage-zero branch of 00432990. In one-player mode the position is
    /// checked even when player health is zero; the PC does this directly.
    pub fn crossed_exit_gate(self) -> bool {
        if self.player_count == 1 {
            self.players[0].z_fixed >= EXIT_GATE_Z
        } else {
            let first_alive = self.players[0].health > 0;
            let second_alive = self.players[1].health > 0;
            (first_alive || second_alive)
                && (!first_alive || self.players[0].z_fixed >= EXIT_GATE_Z)
                && (!second_alive || self.players[1].z_fixed >= EXIT_GATE_Z)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageItem {
    /// First dword of a 0x24-byte item record at 00c70620.
    pub id: i32,
    /// Dword at record +0x0c.
    pub z_fixed: i32,
}

/// Legacy name used by bounded stage-start probes. The wave transition
/// operates on 00c70620 item records, not map objects.
pub type StageObject = StageItem;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveState {
    /// 00c5a6c0.
    pub stage_state: i32,
    /// 00c5b56c.
    pub lock: u8,
    /// Short at object pointed to by 00c6f984, offset +0x0c.
    pub map_control: i16,
}

/// State-one branch of 00407aa0, excluding camera-matrix updates. The PC
/// walks exactly 64 item records when the gate opens.
pub fn update_stage11_wave(
    state: &mut WaveState,
    players: StagePlayers,
    items: &mut [StageItem; 64],
) -> bool {
    if state.stage_state != 1 || state.lock != 1 || !players.crossed_wave_gate() {
        return false;
    }
    state.lock = 0;
    state.stage_state += 1;
    for item in items {
        if item.id != -1 && item.z_fixed < PRUNE_ITEM_Z {
            item.id = -1;
        }
    }
    state.map_control = 3;
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompletionState {
    /// 00c6bf18: zero while playing, one when the completion sequence starts.
    pub frame: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionStep {
    Playing,
    Starting,
    Fading,
    AdvanceToStage12,
}

/// First-level branches in 00440d40 and 00441c60. `script_ended` is the
/// return value -1 from 0042cce0; `enemy_types` are actor slots 2..7.
/// Sound, health-award, and screen-fade side effects are handled elsewhere.
pub fn tick_stage11_completion(
    state: &mut CompletionState,
    players: StagePlayers,
    script_ended: bool,
    enemy_types: [i16; 6],
) -> CompletionStep {
    if state.frame == 0 {
        let only_sentinel_remains = enemy_types.iter().all(|kind| *kind == -1 || *kind == 0x11);
        if (script_ended && only_sentinel_remains) || players.crossed_exit_gate() {
            state.frame = 1;
            return CompletionStep::Starting;
        }
        return CompletionStep::Playing;
    }
    state.frame += 1;
    if state.frame == COMPLETION_FRAME || players.crossed_exit_gate() {
        CompletionStep::AdvanceToStage12
    } else {
        CompletionStep::Fading
    }
}
