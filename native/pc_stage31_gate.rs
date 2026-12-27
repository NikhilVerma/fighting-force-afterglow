//! Position-gated Stage 31 script locks from PC 0042cce0 and 0043b770.
//!
//! The scheduler owns event timing. This controller owns the three repeated
//! object/position transitions; world objects and audio consume its commands.

use crate::pc_stage_control::PlayerGate;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PositionGate {
    BeyondZ(i32),
    BeforeX(i32),
}

impl PositionGate {
    fn crossed(self, players: &PlayerGate) -> bool {
        match self {
            Self::BeyondZ(value) => players.crossed_z(value << 16),
            Self::BeforeX(value) => players.past_x(value << 16),
        }
    }
}

#[derive(Clone, Copy)]
struct GateStep {
    entry: PositionGate,
    exit: PositionGate,
    entry_object: usize,
    exit_object: usize,
    extra_sound: bool,
}

// Stage content from the campaign-index-seven branch of 0043b770. The
// player-position predicates themselves are shared 00404140/004040e0 rules.
const STEPS: [GateStep; 3] = [
    GateStep {
        entry: PositionGate::BeyondZ(-3800),
        exit: PositionGate::BeyondZ(-2520),
        entry_object: 2,
        exit_object: 1,
        extra_sound: false,
    },
    GateStep {
        entry: PositionGate::BeforeX(1920),
        exit: PositionGate::BeforeX(1056),
        entry_object: 6,
        exit_object: 5,
        extra_sound: false,
    },
    GateStep {
        entry: PositionGate::BeforeX(-3120),
        exit: PositionGate::BeforeX(-3720),
        entry_object: 4,
        exit_object: 3,
        extra_sound: true,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage31GateEffect {
    SetObjectControl { slot: usize, value: i16 },
    PlaySound { id: i32, volume: i32, pitch: i32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stage31Gate {
    /// PC 00c5a6c0: the alternating entry/exit substate, 0 through 6.
    pub phase: u8,
    /// PC 00c63e80: the 32-update pause after an entry gate.
    pub delay: u8,
    /// PC 00c5b56c, installed by opcode 8 in 0042cce0.
    pub script_locked: bool,
}

impl Stage31Gate {
    pub fn install_opcode8_lock(&mut self) -> Result<(), String> {
        if self.script_locked || !matches!(self.phase, 0 | 2 | 4) || self.delay != 0 {
            return Err(format!(
                "Stage 31 opcode 8 cannot lock phase {} with delay {}",
                self.phase, self.delay,
            ));
        }
        self.script_locked = true;
        Ok(())
    }

    /// One PC stage callback, before the script interpreter in 00440d40.
    pub fn advance(&mut self, players: &PlayerGate) -> Vec<Stage31GateEffect> {
        if !self.script_locked {
            return Vec::new();
        }
        let Some(step) = STEPS.get(usize::from(self.phase / 2)) else {
            return Vec::new();
        };
        if self.phase & 1 == 0 {
            if self.delay == 0 {
                if !step.entry.crossed(players) {
                    return Vec::new();
                }
                self.delay = 1;
                let mut effects = vec![
                    Stage31GateEffect::SetObjectControl {
                        slot: step.entry_object,
                        value: 3,
                    },
                    Stage31GateEffect::PlaySound {
                        id: 0x7d,
                        volume: 0xc0,
                        pitch: 0x1600,
                    },
                ];
                if step.extra_sound {
                    effects.push(Stage31GateEffect::PlaySound {
                        id: 0xe8,
                        volume: 0x70,
                        pitch: 0x1800,
                    });
                }
                return effects;
            }
            self.delay += 1;
            if self.delay == 32 {
                self.phase += 1;
                return vec![Stage31GateEffect::SetObjectControl {
                    slot: step.exit_object,
                    value: 0,
                }];
            }
            return Vec::new();
        }
        if !step.exit.crossed(players) {
            return Vec::new();
        }
        self.phase += 1;
        self.delay = 0;
        self.script_locked = false;
        vec![Stage31GateEffect::SetObjectControl {
            slot: step.exit_object,
            value: 3,
        }]
    }
}

///43B770 index7 prefix. Test48 BEFORE adding2; do not clamp odd/modded
///counters or defer opcode2's separate immediate map opening.
///Returns true for the source's repeated exit-record control0 write.
pub fn advance_final_door(counter: &mut i32, final_wave: bool) -> bool {
    if !final_wave { return false; }
    if *counter == 48 { return true; }
    *counter = counter.wrapping_add(2);
    false
}
