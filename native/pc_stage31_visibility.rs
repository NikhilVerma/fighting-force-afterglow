//! Stage-section visibility from PC draw callbacks 0040fd40 and 004210c0.
//! Model bindings come from 0041a590's 00c72780 callback table.

#[derive(Clone, Copy, Debug)]
pub enum SectionDrawRule { Ordinary, Alternate }

pub fn model_rule(model: i32) -> Option<SectionDrawRule> {
    match model {
        208 | 209 | 210 | 211 | 214 | 231 | 239 | 233 | 227 | 229 | 235
        | 237 | 241 | 221 | 225 | 215 | 217 | 223 | 718 | 719 | 694 | 698
        | 699 | 700 | 701 | 704 | 705 | 706 | 707 | 711 | 712 | 713 | 703
        | 714 | 715 | 247 | 248 => Some(SectionDrawRule::Ordinary),
        696 => Some(SectionDrawRule::Alternate),
        _ => None,
    }
}

pub fn visible(rule: SectionDrawRule, phase: i32, counter: u8, x: i32, z: i32) -> bool {
    if phase == 0 && z <= -0x0d70_0000 { return true; }
    let first = (phase == 0 && counter != 0) || phase == 1 || phase == 2
        || (matches!(rule, SectionDrawRule::Ordinary) && phase == 3);
    if first && z > -0x0d70_0000 && x > 0x0600_0000 { return true; }
    let second = (phase == 2 && counter != 0) || matches!(phase, 3 | 4 | 5);
    if second && x < 0x0600_0000 && x > -0x0e00_0000 { return true; }
    let third = (phase == 4 && counter != 0) || matches!(phase, 5 | 6);
    third && x <= -0x0e00_0001
}
