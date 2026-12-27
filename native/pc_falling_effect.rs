//! Shared falling-effect callback recovered from PC `0040a200`.
//!
//! Item smoke and scene fragments use the same 36-byte PC record callback.
//! This typed state keeps its age, phase, and fixed-point height independent
//! of either pool's storage layout.

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub enum FallingKind{SmallSmoke,LargeSmoke}
impl FallingKind {
 pub fn for_callback(callback:u32)->Option<Self>{match callback{0x40a200=>Some(Self::SmallSmoke),0x409fb0=>Some(Self::LargeSmoke),_=>None}}
 pub fn model(self)->i32{match self{Self::SmallSmoke=>0x23f,Self::LargeSmoke=>0x240}}
 pub fn lifetime(self)->i16{match self{Self::SmallSmoke=>16,Self::LargeSmoke=>64}}
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FallingEffect {
    pub age: i16,
    pub phase: i16,
    pub y_fixed: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FallingEffectStep {
    pub state: FallingEffect,
    pub expired: bool,
}

impl FallingEffect {
    /// The caller draws one word from the shared PC RNG only when `age == 0`.
    /// It must supply that word on the first update so pool dispatch order
    /// remains responsible for RNG order.
    pub fn step(self, first_random_word: Option<u32>) -> Result<FallingEffectStep, &'static str> {
        self.step_for_kind(FallingKind::SmallSmoke,first_random_word)
    }
    pub fn step_for_kind(self,kind:FallingKind,first_random_word:Option<u32>)->Result<FallingEffectStep,&'static str>{
        let phase = if self.age == 0 {
            (first_random_word.ok_or("first falling-effect update needs RNG")? & 3) as i16
        } else {
            self.phase
        };
        let age = self.age.wrapping_add(1);
        let phase = phase.wrapping_add(1);
        Ok(FallingEffectStep {
            state: FallingEffect {
                age,
                phase,
                y_fixed: self
                    .y_fixed
                    .wrapping_sub(i32::from(phase).wrapping_mul(0x8000)),
            },
            expired: age == kind.lifetime(),
        })
    }
}
