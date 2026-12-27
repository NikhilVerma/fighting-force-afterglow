//! Actor allocation fields used by the PC carry callbacks. No animation clock.
use bevy::prelude::Component;
use fighting_force_pc_core::pc_driver_pair_actions::CarryOffset;
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct ActorCarryState {
    ///Actor+79; 402440 writes global player0 to1, grab entry clears it.
    pub mode:u8,
    ///Holder+5A/+5C, captured by44E1C0 and consumed by44E230.
    pub offset:CarryOffset,
    ///Actor+40 written by44E320 before requesting the next animation.
    pub previous_player_action:i16,
    /// Selected JUMPS1 horizontal context; Fighter.attack owns its only clock.
    pub ground_jump:Option<fighting_force_pc_core::pc_player_ground_jump::JumpArc>,
}

#[path="actor_carry_checkpoint.rs"]
mod checkpoint;
