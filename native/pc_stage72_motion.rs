//! Stage72's shared vertical environment motion, PC0043b0fc..0043b194.
//! Call once after the slot-ordered actor motion/separation pass and before
//! dynamic-map callbacks (00440d40 ->0043b000 ->0043c0d0). These are integer
//! world units, NOT actor16.16 coordinates. Reset is00432680.
use crate::{pc_audio::SoundRequest, pc_rng::PcRng};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stage72Motion {
    /// Shared00c5a6d4; also consumed by scripted descent00433ea0.
    pub speed: i32,
    /// Shared00c5a6d0; repeated environment bands0044bd80 and sky00447840.
    pub environment_offset: i32,
    /// Shared00c5a6e0. No reader established in the current function export;
    /// preserve the independent saturated accumulation without inventing one.
    pub accumulated_travel: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stage72MotionStep {
    pub sound: Option<SoundRequest>,
    /// Set global signed-short952370 to30 on the ambient sound frame.
    /// This is a write request, not a separately decremented shadow timer.
    pub impact_countdown: Option<i16>,
}

impl Stage72Motion {
    /// `tick` is the source signed32-bit frame word00c5b560; phase is the
    /// existing script phase00c5a6c0, owned by the scheduler rather than here.
    /// The caller admits Stage72 only; no other stage aliases this state.
    pub fn advance(&mut self, tick: i32, phase: i32, rng: &mut PcRng) -> Stage72MotionStep {
        self.advance_with(tick, phase, || rng.next_word())
    }

    /// Native hosts supply the one shared gameplay random stream; no RNG clone.
    pub fn advance_with(&mut self, tick: i32, phase: i32, mut random_word: impl FnMut() -> u32) -> Stage72MotionStep {
        if tick > 32 && self.speed < 16 {
            self.speed = self.speed.wrapping_add(1);
        }
        self.accumulated_travel = self.accumulated_travel.wrapping_add(self.speed).min(0x13e00);
        self.environment_offset = self.environment_offset.wrapping_add(self.speed).min(0x9f00);
        if phase == 0 && self.environment_offset > 0x8bc0 {
            self.environment_offset = self.environment_offset.wrapping_sub(0x1b00);
        }
        if tick as u8 == 0 {
            Stage72MotionStep {
                sound: Some(SoundRequest { id: 0xf3, volume: 0x7f,
                    pitch: (random_word() & 0x3ff) + 0x1300 }),
                impact_countdown: Some(30),
            }
        } else {
            Stage72MotionStep::default()
        }
    }

    ///0042cce0 action11F initializes altitude before select/decode. The
    /// result belongs to the actor's worldY owner; it is not local pose rootY.
    pub fn descending_actor_initial_y(&self) -> i32 {
        let distance = if self.environment_offset < 0x2480 {
            0x2480i32.wrapping_sub(self.environment_offset)
        } else {
            0xd80 - self.environment_offset.wrapping_sub(0x2480) % 0xd80
        };
        distance.wrapping_mul(-0x10000).wrapping_add(0x7b0)
    }
}

///00440d40 after0042cce0: Stage72 phase transition starts completion even
/// with live actor slots. Caller admits the actual stageindex23.
pub fn source_completion_requested(phase: i32, completion_counter: i32) -> bool {
    phase != 0 && completion_counter == 0
}
