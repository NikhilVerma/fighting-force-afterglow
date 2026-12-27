//! Exhausted THROWN1/THROWN9 decisions from PC 00434990.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovery {
    Inactive,
    SetDeadline(u64),
    Grounded(u64),
}
pub fn advance(tick: u64, health: i32, maximum: i32, factor: u8, deadline: u64) -> Recovery {
    if health <= 0 { return Recovery::Inactive; }
    if deadline >= tick { return Recovery::Grounded(deadline); }
    assert!(maximum > 0 && health <= maximum, "invalid source throw health range");
    let delay = i64::from(factor) * i64::from(maximum - health) / i64::from(maximum) + 1;
    Recovery::SetDeadline(tick + delay as u64)
}
