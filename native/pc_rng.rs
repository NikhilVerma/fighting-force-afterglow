//! Original PC random stream: FFORCE.EXE `00453600` and `00453610`.
//!
//! Startup `00448480` seeds this stream from its second incoming word.
//! Callers own when a draw occurs so combat, drops, and effects share one
//! ordered stream rather than separate subsystem-local generators.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PcRng {
    state: u32,
}

impl PcRng {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn state(self) -> u32 {
        self.state
    }

    pub fn reseed(&mut self, seed: u32) {
        self.state = seed;
    }

    pub fn next_word(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(0x343fd).wrapping_add(0x269ec3);
        (self.state >> 16) & 0x7fff
    }
}
