//!44EE8B..44F35B digital control admission. Original PC layout/input words
//!stop here; a native caller keeps physical and admitted directions separate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DigitalControlProjection {
    ///Pre-mask direction feeds front/rear decisions at44F056..44F20A.
    pub physical_direction: u8,
    ///Filtered word feeds49580/495D0 and subsequent source digital choices.
    pub effective_word: u32,
    pub steering_disabled: bool,
    pub proximity_correction_disabled: bool,
}
pub fn digital_controls(raw_slot: i32, health: i32, holds_victim: bool,
    raw_word: u32) -> DigitalControlProjection {
    let disabled=action_disables_direction_and_aim(raw_slot,health,holds_victim);
    DigitalControlProjection {
        physical_direction: (raw_word & 15) as u8,
        effective_word: if disabled {raw_word & !15} else {raw_word},
        steering_disabled: disabled,
        proximity_correction_disabled: disabled || holds_victim,
    }
}
///Same source predicate gates digital heading and post-scan aim flags.
///A9 overrides the predicate but the outgoing link still clears aim flags.
pub fn action_disables_direction_and_aim(raw_slot:i32, health:i32, holds_victim:bool)->bool {
    let slot = crate::pc_player_animation_choice::base_movement_slot(raw_slot);
    if slot == 0xa9 {
        return false;
    }
    holds_victim
        || health < 1
        || matches!(
            slot,
            0x93 | 0x95
                | 0x96
                | 0xb1
                | 0xb2
                | 0xb3
                | 0x76
                | 0x79
                | 0x7b
                | 0x7c
                | 0x7e
                | 0x42
                | 0x43
                | 0x41
                | 0x5c
                | 0x22
                | 0x29
                | 3
                | 4
                | 0x21
                | 0xab
                | 0xaa
                | 0xad
                | 0xb4
                | 0xb5
                | 0xb6
                | 0xb7
                | 0xb8
                | 0xb9
                | 0xba
                | 0x82
                | 0x83
        )
}
