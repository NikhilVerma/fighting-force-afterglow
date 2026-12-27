//! Detached actor links resolved through the enclosing save-local object table.
use super::{EnemyReaction, EnemyReactionClip};
use crate::{
    bike_motion::BikeKinematics,
    game::{ActorSlot, BikeActor, MountedRider, npc_action_state::PendingNpcReaction},
    reaction_progress::ReactionProgress,
};
use bevy::prelude::Entity;
use serde::{Deserialize, Serialize};

fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "Id:Deserialize<'de>"))]
pub(crate) struct EnemyReactionSnapshot<Id> {
    clip_slot: i32,
    #[serde(deserialize_with = "required_option")]
    owner: Option<Id>,
    progress: ProgressValue,
    entered_tick: u64,
    #[serde(deserialize_with = "required_option")]
    recovery_at: Option<u64>,
    //Lossless f32 bits. The complete graph validator decides finiteness.
    #[serde(deserialize_with = "required_option")]
    dismounted_height_bits: Option<u32>,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ProgressValue {
    Animated { decoded_frame: u64 },
    NullSelected,
    NullExhausted,
}
impl TryFrom<ReactionProgress> for ProgressValue {
    type Error = String;
    fn try_from(value: ReactionProgress) -> Result<Self, String> {
        Ok(match value {
            ReactionProgress::Animated { decoded_frame } => {
                if decoded_frame == 0 {
                    return Err("saved animated reaction must be one-based".into());
                }
                Self::Animated {
                    decoded_frame: u64::try_from(decoded_frame)
                        .map_err(|_| "reaction cursor exceeds disk index")?,
                }
            }
            ReactionProgress::NullSelected => Self::NullSelected,
            ReactionProgress::NullExhausted => Self::NullExhausted,
        })
    }
}
impl TryFrom<ProgressValue> for ReactionProgress {
    type Error = String;
    fn try_from(value: ProgressValue) -> Result<Self, String> {
        Ok(match value {
            ProgressValue::Animated { decoded_frame } => {
                let decoded_frame = usize::try_from(decoded_frame)
                    .map_err(|_| "reaction cursor exceeds host index")?;
                if decoded_frame == 0 {
                    return Err("saved animated reaction must be one-based".into());
                }
                Self::Animated { decoded_frame }
            }
            ProgressValue::NullSelected => Self::NullSelected,
            ProgressValue::NullExhausted => Self::NullExhausted,
        })
    }
}
impl EnemyReaction {
    pub(crate) fn snapshot_with_ids<Id>(
        &self,
        mut identify: impl FnMut(Entity) -> Result<Id, String>,
    ) -> Result<EnemyReactionSnapshot<Id>, String> {
        Ok(EnemyReactionSnapshot {
            clip_slot: self.clip.source_slot(),
            owner: self.owner.map(&mut identify).transpose()?,
            progress: self.progress.try_into()?,
            entered_tick: self.entered_tick,
            recovery_at: self.recovery_at,
            dismounted_height_bits: self.dismounted_height.map(f32::to_bits),
        })
    }
    pub(crate) fn from_snapshot_with_ids<Id>(
        saved: EnemyReactionSnapshot<Id>,
        mut resolve: impl FnMut(Id) -> Result<Entity, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            clip: EnemyReactionClip::from_contact_slot(saved.clip_slot)?,
            progress: saved.progress.try_into()?,
            owner: saved.owner.map(&mut resolve).transpose()?,
            entered_tick: saved.entered_tick,
            recovery_at: saved.recovery_at,
            dismounted_height: saved.dismounted_height_bits.map(f32::from_bits),
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "Id:Deserialize<'de>"))]
pub(crate) struct PendingNpcReactionSnapshot<Id> {
    #[serde(deserialize_with = "required_option")]
    new_reaction: Option<EnemyReactionSnapshot<Id>>,
    startup_cleared: bool,
    mounted_cleared: bool,
}
impl PendingNpcReaction {
    pub(crate) fn snapshot_with_ids<Id>(
        &self,
        mut identify: impl FnMut(Entity) -> Result<Id, String>,
    ) -> Result<PendingNpcReactionSnapshot<Id>, String> {
        Ok(PendingNpcReactionSnapshot {
            new_reaction: self
                .new_reaction
                .as_ref()
                .map(|reaction| reaction.snapshot_with_ids(&mut identify))
                .transpose()?,
            startup_cleared: self.startup_cleared,
            mounted_cleared: self.mounted_cleared,
        })
    }
    pub(crate) fn from_snapshot_with_ids<Id>(
        saved: PendingNpcReactionSnapshot<Id>,
        mut resolve: impl FnMut(Id) -> Result<Entity, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            new_reaction: saved
                .new_reaction
                .map(|reaction| EnemyReaction::from_snapshot_with_ids(reaction, &mut resolve))
                .transpose()?,
            startup_cleared: saved.startup_cleared,
            mounted_cleared: saved.mounted_cleared,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MountedRiderSnapshot<Id> {
    bike: Id,
    bike_slot: ActorSlot,
}
impl MountedRider {
    pub(crate) fn snapshot_with_ids<Id>(
        &self,
        mut identify: impl FnMut(Entity) -> Result<Id, String>,
    ) -> Result<MountedRiderSnapshot<Id>, String> {
        Ok(MountedRiderSnapshot {
            bike: identify(self.bike)?,
            bike_slot: self.bike_slot,
        })
    }
    pub(crate) fn from_snapshot_with_ids<Id>(
        saved: MountedRiderSnapshot<Id>,
        mut resolve: impl FnMut(Id) -> Result<Entity, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            bike: resolve(saved.bike)?,
            bike_slot: saved.bike_slot,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BikeActorSnapshot<Id> {
    rider: Id,
    rider_slot: ActorSlot,
    motion: BikeKinematics,
}
impl BikeActor {
    pub(crate) fn snapshot_with_ids<Id>(
        &self,
        mut identify: impl FnMut(Entity) -> Result<Id, String>,
    ) -> Result<BikeActorSnapshot<Id>, String> {
        Ok(BikeActorSnapshot {
            rider: identify(self.rider)?,
            rider_slot: self.rider_slot,
            motion: self.motion,
        })
    }
    pub(crate) fn from_snapshot_with_ids<Id>(
        saved: BikeActorSnapshot<Id>,
        mut resolve: impl FnMut(Id) -> Result<Entity, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            rider: resolve(saved.rider)?,
            rider_slot: saved.rider_slot,
            motion: saved.motion,
        })
    }
}


