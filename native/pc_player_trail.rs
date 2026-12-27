//!Player ribbon choice:41A590's three start callbacks and44F5CB's joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailMode {
    BodyJoint,
    HeldTip,
    JointPoint,
}
impl TrailMode {
    pub const fn source_index(self) -> u16 {
        match self {
            Self::BodyJoint => 1,
            Self::HeldTip => 2,
            Self::JointPoint => 3,
        }
    }
}
///The callback table is shared; actual binding/admission belongs to the bank.
pub fn start_mode(kind: i16, action: u16) -> Result<Option<TrailMode>, String> {
    if !(0..=3).contains(&kind) {
        return Err("ribbon requires an actual selectable fighter".into());
    }
    Ok(match action {
        0 | 1 | 2 | 0xb | 0x18..=0x1c | 0x22 | 0x9f | 0xa1 | 0x23 | 0x25 | 0x26 | 0x2b | 0x2c => {
            Some(TrailMode::HeldTip)
        }
        0x21 if kind != 2 => Some(TrailMode::BodyJoint),
        0x27 if kind == 3 => Some(TrailMode::JointPoint),
        0x21 | 0x27 => Some(TrailMode::HeldTip),
        _ => None,
    })
}
///438FB0 argument selected before4A6F0; mode2 ignores it and uses43A750.
pub fn sampled_joint(kind: i16, action: i32) -> Result<u8, String> {
    match kind {
        0 => Ok(4),
        1 => Ok(5),
        2 => Ok(3),
        3 => Ok(if action == 0x27 { 4 } else { 5 }),
        _ => Err("ribbon joint requires an actual selectable fighter".into()),
    }
}
