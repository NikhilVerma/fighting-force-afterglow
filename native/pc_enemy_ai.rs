//! Bounded suit recovery state transition from PC FFORCE.EXE `00433ea0`.
//!
//! The caller `00433780` invokes this when actor `+0x50` is positive. Animation
//! selection and subsequent target planning remain separate subsystem calls.

use crate::pc_collision_math::{cos, sin};
use crate::pc_enemy_attack::effective_slot;

#[derive(Clone, Copy, Debug)]
pub struct RecoveryInput {
    pub slot: i32,
    pub frame: i32,
    pub counter: i16,
    pub y: i32,
    pub y_step: i32,
    pub x: i32,
    pub z: i32,
    pub heading: i16,
    pub configured_idle_slot: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryDecision {
    pub counter: i16,
    pub y: i32,
    pub x: i32,
    pub z: i32,
    pub requested_slot: Option<i32>,
    pub call_target_planner: bool,
}

pub fn advance(exe: &[u8], input: RecoveryInput) -> Result<RecoveryDecision, String> {
    let mut out = RecoveryDecision {
        counter: input.counter,
        y: input.y,
        x: input.x,
        z: input.z,
        requested_slot: None,
        call_target_planner: false,
    };
    if input.slot == 0x11f {
        out.y = out.y.wrapping_add(input.y_step.wrapping_mul(0x10000));
        if out.y >= 0 {
            out.counter = 0x1c;
            out.y = 0;
            out.requested_slot = Some(0x120);
            return Ok(out);
        }
        out.counter = 2;
    } else if input.slot == 0x120 {
        out.x = out
            .x
            .wrapping_add(sin(exe, input.heading as usize)?.wrapping_mul(0x20));
        out.z = out
            .z
            .wrapping_sub(cos(exe, input.heading as usize)?.wrapping_mul(0x20));
    }
    if out.counter != 0 {
        if input.frame == -1 {
            out.requested_slot = Some(match input.slot {
                0x11a => 0x11b,
                0x11b => 0x11c,
                0x11c => input.configured_idle_slot,
                slot => slot,
            });
        }
        out.counter = out.counter.wrapping_sub(1);
        if out.counter != 0 {
            return Ok(out);
        }
    }
    out.call_target_planner = true;
    Ok(out)
}

/// The decision boundaries in PC `00434220`, after target scores and the
/// movement planner have supplied their outputs. `best_score_index` is the
/// return from `0042ad50`: players 0/1, then item slots plus two.
#[derive(Clone, Copy, Debug)]
pub struct TargetPlanInput {
    pub slot: i32,
    pub slot_variant: i32,
    pub slot_variant_cc: i32,
    pub frame: i32,
    pub previous_target_mode: i32,
    pub best_score_index: i32,
    pub claim_index: i32,
    pub movement_return: i32,
    pub turn_error: i16,
    pub held_right_item_id: i32,
    pub held_left_item_id: i32,
    pub target_item_id: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetPlanDecision {
    pub target_mode: i32,
    pub target_index: i32,
    pub movement_flags: Option<i32>,
    pub turn_to_target: bool,
    pub requested_slot: Option<i32>,
    pub call_close_combat: bool,
}

pub fn plan_target(input: TargetPlanInput) -> TargetPlanDecision {
    let mut out = TargetPlanDecision {
        target_mode: input.previous_target_mode,
        target_index: -1,
        movement_flags: None,
        turn_to_target: false,
        requested_slot: None,
        call_close_combat: false,
    };
    if input.best_score_index >= 0 {
        if input.best_score_index < 2 {
            out.target_index = input.best_score_index;
            out.target_mode = if input.claim_index == -1 { 1 } else { 2 };
        } else {
            out.target_index = input.best_score_index - 2;
            out.target_mode = 4;
        }
    }
    let effective = effective_slot(input.slot, input.slot_variant, input.slot_variant_cc);
    if out.target_index == -1 {
        if effective != input.slot_variant || input.frame == -1 {
            out.requested_slot = Some(input.slot_variant);
        }
        return out;
    }
    match out.target_mode {
        2 => {
            out.movement_flags = Some(6);
            if input.movement_return != 0 {
                return out;
            }
            if effective != input.slot_variant || input.frame == -1 {
                out.requested_slot = Some(input.slot_variant);
            }
        }
        1 => {
            let held = if input.held_right_item_id != -1 {
                input.held_right_item_id
            } else {
                input.held_left_item_id
            };
            if (0x209..0x233).contains(&held) {
                out.movement_flags = Some(6);
                if input.movement_return == 0 {
                    out.turn_to_target = true;
                    if input.turn_error > -0x800 && input.turn_error < 0x800 {
                        out.requested_slot = Some(0x9f);
                    }
                }
                return out;
            }
            out.movement_flags = Some(5);
            if input.movement_return == 0 {
                out.call_close_combat = true;
            }
        }
        4 => {
            out.movement_flags = Some(0);
            if input.movement_return == 0 {
                out.requested_slot = Some(if input.target_item_id >= 0x20a {
                    0x79
                } else if matches!(input.target_item_id, 0x1fa..=0x1fd) {
                    0x7b
                } else if matches!(input.target_item_id, 0x203 | 0x1f8) {
                    0x7e
                } else {
                    0x76
                });
            }
        }
        _ => unreachable!("target modes are selected above"),
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub struct ActionFollowupInput {
    pub slot: i32,
    pub slot_variant: i32,
    pub slot_variant_cc: i32,
    pub frame: i32,
    pub target_index: i32,
    pub target_mode: i32,
    pub target_slot: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionFollowupDecision {
    pub frame: i32,
    pub requested_slot: Option<i32>,
    pub call_target_planner: bool,
}

/// PC action handler `004355d0` for slots `0x39..0x40`.
pub fn unarmed_attack_followup(input: ActionFollowupInput) -> ActionFollowupDecision {
    let mut out = ActionFollowupDecision {
        frame: input.frame,
        requested_slot: None,
        call_target_planner: false,
    };
    if input.frame != -1 {
        return out;
    }
    let effective = effective_slot(input.slot, input.slot_variant, input.slot_variant_cc);
    match effective {
        0x39 => {
            out.frame = -1;
            out.requested_slot = Some(0x3c);
        }
        0x3c | 0x3b => out.requested_slot = Some(if effective == 0x3c { 0x3a } else { 0x3c }),
        0x3a => out.call_target_planner = true,
        _ => {}
    }
    out
}

/// PC action handler `00435670` for slots `0xd0..0xd2`.
pub fn held_item_attack_followup(input: ActionFollowupInput) -> ActionFollowupDecision {
    let mut out = ActionFollowupDecision {
        frame: input.frame,
        requested_slot: None,
        call_target_planner: false,
    };
    if input.frame != -1 {
        return out;
    }
    match effective_slot(input.slot, input.slot_variant, input.slot_variant_cc) {
        0xd0 => out.requested_slot = Some(0xd2),
        0xd2 => {
            out.requested_slot = Some(
                if input.target_index != -1 && input.target_mode != 4 && input.target_slot == 0x43 {
                    0xd2
                } else {
                    0xd1
                },
            );
        }
        0xd1 => out.call_target_planner = true,
        _ => {}
    }
    out
}
