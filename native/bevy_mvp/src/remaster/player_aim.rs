//! The player's current proximity scan, shared by source weapon callbacks.
//! This is aim state, not the HUD's last damaged actor. NPC rockets read the
//! last player scan because 00440d40 updates players before NPCs.
use crate::{
    game::ActorSlot,
    player_proximity::{self, NearbyActor, ProximityDirection},
    world_collision::FixedPoint,
};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct AimCandidate {
    pub slot: ActorSlot,
    pub source_type: i16,
    pub health: i32,
    /// Actor world Y (+0x2c), not its decoded animation root (+0x10).
    pub height_fixed: i32,
    pub position: FixedPoint,
}

#[derive(Resource, Clone, Copy, Debug, Default,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayerAim {
    pub front: bool,
    pub rear: bool,
    #[serde(deserialize_with="required_checkpoint_option")]
    pub selected: Option<ActorSlot>,
    pub front_error: i16,
    pub rear_error: i16,
    pub front_distance: i32,
    #[serde(deserialize_with="required_checkpoint_option")]
    pub sampled_tick: Option<u64>,
    #[serde(deserialize_with="required_checkpoint_option")]
    pub scanning_player: Option<ActorSlot>,
    /// False when an active native player clip cannot be mapped to its PC slot.
    pub source_action_known: bool,
}

impl PlayerAim {
    /// Publishes 0042b9a0's scan after digital facing, before proximity facing
    /// and player action dispatch. Call once for each player in source order.
    /// `versus_mode` is source 00c5a6bc: 0/1 excludes players, 2 includes only
    /// players, larger modes include both. The native solo campaign uses 0/1.
    pub fn publish_scan(
        &mut self,
        tick: u64,
        player: ActorSlot,
        position: FixedPoint,
        heading: u16,
        extended_reach: bool,
        versus_mode: i32,
        disabled: bool,
        candidates: impl IntoIterator<Item = AimCandidate>,
    ) -> ProximityDirection {
        let mut candidates: Vec<_> = candidates
            .into_iter()
            .filter(|a| {
                a.slot != player
                    && a.slot.0 < 8
                    && a.source_type != -1
                    && a.source_type != 0x11
                    && a.health > 0
                    && a.height_fixed == 0
                    && (versus_mode > 1 || a.slot.0 > 1)
                    && (versus_mode != 2 || a.slot.0 < 2)
            })
            .map(|a| NearbyActor {
                slot: a.slot.0,
                position: a.position,
            })
            .collect();
        // Ties are decided by the original actor array, not ECS iteration order.
        candidates.sort_by_key(|a| a.slot);
        let direction = player_proximity::direction_to_nearby_actor(
            position,
            heading,
            candidates,
            extended_reach,
        );
        self.front = direction.front;
        self.rear = direction.rear;
        // 0042b9a0 resets flags but leaves the selected index/angles unchanged
        // when no candidate wins. A blocked player clears only the flags after
        // the scan, not the freshly selected index.
        if direction.front || direction.rear {
            self.selected = Some(ActorSlot(direction.target_slot));
        }
        if direction.front {
            self.front_error = direction.front_error;
            self.front_distance = direction.front_distance;
        }
        if direction.rear {
            self.rear_error = direction.rear_error;
        }
        self.sampled_tick = Some(tick);
        self.scanning_player = Some(player);
        self.source_action_known = true;
        if disabled {
            self.clear_flags();
        }
        ProximityDirection {
            front: self.front,
            rear: self.rear,
            front_error: self.front_error,
            rear_error: self.rear_error,
            target_slot: self.selected.map_or(0, |s| s.0),
            front_distance: self.front_distance,
        }
    }

    pub fn target_actor(&self) -> Option<u8> {
        self.front
            .then_some(self.selected)
            .flatten()
            .map(|slot| slot.0)
    }
    pub fn invalidate(&mut self, tick: u64) {
        self.clear_flags();
        self.sampled_tick = Some(tick);
        self.source_action_known = false;
    }
    pub fn clear_flags(&mut self) {
        self.front = false;
        self.rear = false;
    }
    pub fn missile_target(&self) -> i16 {
        if self.front {
            self.selected.map_or(-1, |slot| i16::from(slot.0))
        } else {
            -1
        }
    }
}

/// Original 0042b9a0 range predicate, including the executable's impossible
/// signed pistol range (0042ba04 compares against -503). Do not silently fix it.
pub(crate) fn extended_reach(left_present: bool, right_model: Option<i32>) -> bool {
    left_present || matches!(right_model, Some(0x1f9 | 0x1fa))
}

/// 0044e970 computes this before facing and clears aim flags after the scan.
/// HEAD1 (a9) explicitly overrides the locked-victim/dead-health condition.
pub(crate) fn action_disables_aim(raw_slot: i32, health: i32, holds_victim: bool) -> bool {
    fighting_force_pc_core::pc_player_control_admission::action_disables_direction_and_aim(
        raw_slot, health, holds_victim,
    )
}

pub(crate) fn reset(run: Res<crate::stage_flow::StageRun>, mut aim: ResMut<PlayerAim>) {
    // Quickload re-enters Playing with a started StageRun and restored aim.
    // Preserve retained scan fields until the next scan overwrites them.
    if !run.started { *aim = PlayerAim::default(); }
}



fn required_checkpoint_option<'de,D:serde::Deserializer<'de>,T:serde::Deserialize<'de>>(d:D)->Result<Option<T>,D::Error>{<Option<T> as serde::Deserialize>::deserialize(d)}
