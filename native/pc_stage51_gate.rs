//! Stage51's position gates and proximity doors, PC0043b260.
//! Pointer-slot identities are consumed only by the source-map adapter.
use crate::pc_stage_control::PlayerGate;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage51GateEffect {
    SetMapControl {
        slot: usize,
        value: i16,
    },
    PlayDoorSound,
    /// PC0044cb00 consumes the updated counters before the final map writes.
    UpdateDoorTextures {
        counters: [i32; 2],
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stage51Gate {
    pub phase: i32,
    pub script_locked: bool,
    pub door_counters: [i32; 2],
}

impl Stage51Gate {
    /// Next source Z crossing in whole PC units, exposed for diagnostics.
    pub fn next_crossing_z(&self) -> Option<i32> {
        [-4863i32, -1439, 1985].get(self.phase as usize).copied()
    }
    /// PC0042cce0 opcode8 writes the lock; the callback owns its release.
    pub fn install_opcode8_lock(&mut self) {
        self.script_locked = true;
    }

    /// One stage callback. NPC entries are the six non-player actor slots;
    /// proximity checks include living actors, irrespective of script lock.
    pub fn advance(
        &mut self,
        players: &PlayerGate,
        npcs: &[(i32, i16); 6],
    ) -> Vec<Stage51GateEffect> {
        use Stage51GateEffect::*;
        let mut out = Vec::new();
        if let Some(threshold) = self.next_crossing_z() {
            let phase = self.phase as usize;
            if self.script_locked {
                out.push(SetMapControl {
                    slot: 5 + phase,
                    value: 0,
                });
            }
            if players.crossed_z(threshold.wrapping_shl(16)) {
                self.phase += 1;
                self.script_locked = false;
                out.push(SetMapControl {
                    slot: 2 + phase,
                    value: 3,
                });
            }
        }
        let mut directions = [-2i32; 2];
        let actors = players
            .positions
            .iter()
            .zip(players.health)
            .map(|(p, h)| (p.1, h))
            .chain(npcs.iter().copied());
        for (z, health) in actors {
            if health <= 0 {
                continue;
            }
            let z = z >> 16;
            if (-4863 < z && z < -3968) || (1985 < z && z < 2944) {
                directions[0] = 2;
            }
            if -1439 < z && z < -512 {
                directions[1] = 2;
            }
        }
        let mut sound = false;
        for (counter, direction) in self.door_counters.iter_mut().zip(directions) {
            sound |= (*counter == 0 && direction > 0) || (*counter == 64 && direction < 0);
            *counter = counter.wrapping_add(direction).clamp(0, 64);
        }
        if sound {
            out.push(PlayDoorSound);
        }
        out.push(UpdateDoorTextures {
            counters: self.door_counters,
        });
        let outer = if self.door_counters[0] == 64 { 0 } else { 3 };
        out.push(SetMapControl {
            slot: 10,
            value: outer,
        });
        out.push(SetMapControl {
            slot: 8,
            value: outer,
        });
        out.push(SetMapControl {
            slot: 9,
            value: if self.door_counters[1] == 64 { 0 } else { 3 },
        });
        out
    }
}
