//! Scripted hover-bike launch requests from PC0042cce0 commands17/18.
//! Allocation and motion belong to the host; source row layouts stop here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WavePattern {
    Standard,
    Alternating,
}
impl WavePattern {
    pub fn from_opcode(opcode: i16) -> Result<Self, String> {
        match opcode {
            17 => Ok(Self::Standard),
            18 => Ok(Self::Alternating),
            _ => Err(format!("not a hover-bike wave opcode: {opcode}")),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoverBikeSpawn {
    pub model: i32,
    pub position: [i32; 3],
    pub heading: i16,
    ///0040d2c0 steers toward this point before deploying its rider.
    pub approach_target: [i16; 2],
    ///0040d4d0 steers toward this point after deployment.
    pub departure_target: [i16; 2],
    ///Source item+0x20 phases the authored vertical oscillation.
    pub bob_phase: u16,
}
///Call after successful first-free-slot allocation; the original draws its
///one RNG word after that allocation. `remaining` includes the current row.
pub fn launch_request(
    pattern: WavePattern,
    remaining: usize,
    row: [i16; 6],
    random_word: u16,
) -> Result<HoverBikeSpawn, String> {
    if remaining == 0 {
        return Err("hover-bike row has no remaining wave entry".into());
    }
    Ok(HoverBikeSpawn {
        model: if pattern == WavePattern::Alternating && remaining & 1 != 0 {
            0x1ce
        } else {
            0x1cc
        },
        position: [i32::from(row[0]) << 16, 0, i32::from(row[1]) << 16],
        heading: i16::MIN,
        approach_target: [row[2], row[3]],
        departure_target: [row[4], row[5]],
        bob_phase: random_word,
    })
}

/// Requests applied by the script host; an empty wave still locks the script
/// but leaves the existing tracking timer untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveEffects {
    pub lock_script: bool,
    pub start_tracking: bool,
}
pub fn wave_effects(row_count: usize) -> WaveEffects {
    WaveEffects {
        lock_script: true,
        start_tracking: row_count != 0,
    }
}
