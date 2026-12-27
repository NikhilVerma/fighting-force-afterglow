//! The ground-action gate in 44F35B..44FA21, before item use consumes input.
//! This is a decision value, not another animation cursor. The existing action
//! and locomotion owners apply selections and keep their clocks.
use fighting_force_pc_core::pc_player_animation_choice::{
    base_movement_slot, choose_movement_slot,
};

pub(super) fn allows_pickup(raw: i32) -> bool {
    matches!(base_movement_slot(raw), 0x45 | 0x52)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroundInput {
    Primary,
    Secondary,
    Contextual,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroundRoute {
    HeldPrimary,
    HeldSecondary,
    RunningPrimary,
    Continue,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GroundActionEntry {
    raw: i32,
}
impl GroundActionEntry {
    /// In solo play 437B90 returns zero. Only a standing actor preselects
    /// movement here; a walking/running actor reaches item gates with its
    /// current action even if this input starts/stops sprinting.
    pub(super) fn resolve(
        raw_action: i32,
        has_direction: bool,
        sprint: bool,
        reverse: bool,
        left_model: Option<i32>,
        right_model: Option<i32>,
    ) -> Self {
        Self::resolve_with_requests(raw_action,has_direction,sprint,reverse,|current,requested| {
            choose_movement_slot(current,requested,left_model,right_model,false).1
        })
    }
    /// Ordered44F35B preselection requests. Source directly writes WALK52
    /// before its request; RUN resets toSTAND45 before requestingRUN57.
    /// These transient source inputs are not a persistent animation owner.
    pub(super) fn resolve_with_requests(
        raw_action:i32,has_direction:bool,sprint:bool,reverse:bool,
        mut request:impl FnMut(i32,i32)->Option<i32>,
    )->Self {
        let raw=if has_direction&&base_movement_slot(raw_action)==0x45 {
            if sprint {
                request(0x45,0x57).unwrap_or_else(||
                    request(0x45,0x52).expect("source WALK request cannot be refused"))
            } else {
                request(0x52,if reverse{0x5c}else{0x52})
                    .expect("source WALK/BACK request cannot be refused")
            }
        }else{raw_action};
        Self{raw}
    }
    pub(super) fn raw_action(self) -> i32 {
        self.raw
    }
    pub(super) fn is_walking(self) -> bool {
        base_movement_slot(self.raw) == 0x52
    }
    pub(super) fn is_turning(self) -> bool {
        base_movement_slot(self.raw) == 0x5c
    }
    pub(super) fn is_running(self) -> bool {
        base_movement_slot(self.raw) == 0x57
    }
    pub(super) fn route(self, input: GroundInput, has_left: bool, has_right: bool) -> GroundRoute {
        let base = base_movement_slot(self.raw);
        match input {
            GroundInput::Primary if base == 0x57 => GroundRoute::RunningPrimary,
            GroundInput::Primary if matches!(base, 0x45 | 0x52) && (has_left || has_right) => {
                GroundRoute::HeldPrimary
            }
            GroundInput::Secondary | GroundInput::Contextual
                if base == 0x45 && (has_left || has_right) =>
            {
                GroundRoute::HeldSecondary
            }
            _ => GroundRoute::Continue,
        }
    }
}
