//! Bonus text lifetime from PC 00409f70; authored FXSPRITE art is rendered separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScorePopupMotion { pub height_fixed: i32, pub age: i16 }
impl ScorePopupMotion {
    /// The first callback has zero displacement. Retirement is strict below -8192.
    pub fn advance(&mut self) -> bool {
        self.height_fixed = self.height_fixed.wrapping_sub(i32::from(self.age).wrapping_mul(65536));
        self.age = self.age.wrapping_add(1);
        self.height_fixed >= -0x20000000
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecialBonus { pub points: i32, pub model: i32 }
pub fn special_bonus(contact_count: u32) -> Option<SpecialBonus> {
    match contact_count {
        2 => Some(SpecialBonus { points: 50, model: 0x35e }),
        3 => Some(SpecialBonus { points: 100, model: 0x35f }),
        4 => Some(SpecialBonus { points: 250, model: 0x360 }),
        _ => None,
    }
}

