//! Prior player pose captured before the current controller phase.

use super::{ActorSlot, Body, Player, PlayerSlot, PlayerStride};
use crate::player_heading::PlayerHeading;
use bevy::prelude::{Entity, Query, ResMut, Resource, Vec2, With, error};

#[derive(Default, Clone, Copy)]
pub struct PlayerPoseBeforeUpdate {
    pub position: Vec2,
    pub heading: u16,
    /// ADT lateral root left by the previous actor-motion pass.
    pub carried_lateral: i32,
}
#[derive(Resource, Default)]
pub(crate) struct PlayerPosesBeforeUpdate([PlayerPoseBeforeUpdate; 2]);

impl PlayerPosesBeforeUpdate {
    pub(crate) fn get(&self, slot: PlayerSlot) -> &PlayerPoseBeforeUpdate {
        &self.0[slot.index()]
    }

    pub(crate) fn get_mut(&mut self, slot: PlayerSlot) -> &mut PlayerPoseBeforeUpdate {
        &mut self.0[slot.index()]
    }

    pub(crate) fn for_actor(
        &self,
        slot: ActorSlot,
    ) -> Result<&PlayerPoseBeforeUpdate, &'static str> {
        PlayerSlot::new(slot.0).map(|slot| self.get(slot))
    }

    pub(crate) fn from_solo(pose: PlayerPoseBeforeUpdate) -> Self {
        let mut poses = Self::default();
        *poses.get_mut(PlayerSlot::FIRST) = pose;
        poses
    }
}

pub(super) fn capture_player_pose(
    players: Query<
        (
            Entity,
            Option<&ActorSlot>,
            Option<(&Body, &PlayerHeading, &PlayerStride)>,
        ),
        With<Player>,
    >,
    mut poses: ResMut<PlayerPosesBeforeUpdate>,
) {
    let mut seen = [false; 2];
    let mut captured = [None; 2];
    for (entity, actor_slot, pose) in &players {
        let Ok(slot) = actor_slot
            .ok_or("missing actor slot")
            .and_then(|slot| PlayerSlot::new(slot.0))
        else {
            error!("invalid player pose identity for {entity:?}: {actor_slot:?}");
            return;
        };
        let index = slot.index();
        if seen[index] {
            error!("duplicate player actor slot {index} during pose capture");
            return;
        }
        seen[index] = true;
        captured[index] = pose.map(|(body, heading, stride)| PlayerPoseBeforeUpdate {
            position: body.position,
            heading: heading.index,
            carried_lateral: stride.last_root.lateral,
        });
    }
    for (index, pending) in captured.into_iter().enumerate() {
        if let Some(pose) = pending {
            poses.0[index] = pose;
        }
    }
}


