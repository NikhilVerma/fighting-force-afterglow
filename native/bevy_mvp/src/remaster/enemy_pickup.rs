//! Shared enemy pickup state. PC action slots and nullable animation bindings
//! are resolved here; the planner owns targets and the inventory owns claims.
use crate::{
    content::{MotionProfile, RootStep},
    game::world_items::{EnemyEquipment, WorldItems},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupKind {
    OneHanded,
    Bulky,
    Launcher,
    HeavyGun,
}
impl PickupKind {
    pub fn for_model(model: i32) -> Self {
        if model >= 0x20a {
            Self::Bulky
        } else if (0x1fa..=0x1fd).contains(&model) {
            Self::Launcher
        } else if matches!(model, 0x203 | 0x1f8) {
            Self::HeavyGun
        } else {
            Self::OneHanded
        }
    }
    fn source_slot(self) -> u16 {
        match self {
            Self::OneHanded => 0x76,
            Self::Bulky => 0x79,
            Self::Launcher => 0x7b,
            Self::HeavyGun => 0x7e,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupPhase {
    Reach(PickupKind),
    Lift(PickupKind),
    CockFirst,
    CockSecond,
}
impl PickupPhase {
    pub fn source_slot(self) -> u16 {
        match self {
            Self::Reach(kind) => kind.source_slot(),
            Self::Lift(kind) => kind.source_slot() + 1,
            Self::CockFirst => 0xf7,
            Self::CockSecond => 0xf8,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct EnemyPickupAction {
    pub phase: PickupPhase,
    pub item_slot: usize,
    pub frame: usize,
}
#[derive(Clone, Copy, Debug)]
pub enum PickupStep {
    /// A null clip keeps the decoded pose/root but applies no displacement.
    Continue {
        applied_root: Option<RootStep>,
        next_root: Option<RootStep>,
        phase_changed: bool,
    },
    ResumePlanning,
}
impl EnemyPickupAction {
    pub fn begin(model: i32, item_slot: usize) -> Self {
        Self {
            phase: PickupPhase::Reach(PickupKind::for_model(model)),
            item_slot,
            frame: 0,
        }
    }
    pub fn source_slot(self) -> u16 {
        self.phase.source_slot()
    }
    pub fn has_pose(self, motion: &MotionProfile) -> bool {
        motion.enemy_pickup(self.source_slot()).is_some()
    }
    pub fn event(self, motion: &MotionProfile) -> u16 {
        motion
            .enemy_pickup(self.source_slot())
            .map_or(0, |clip| motion.suit_event(&clip.name, self.frame))
    }
    pub fn entry(self, motion: &MotionProfile, previous: RootStep) -> PickupStep {
        let clip = motion.enemy_pickup(self.source_slot());
        PickupStep::Continue {
            applied_root: clip.map(|clip| RootStep {
                lateral: previous.lateral,
                forward: clip.entry.forward,
            }),
            next_root: clip.and_then(|clip| clip.steps.first().copied()),
            phase_changed: true,
        }
    }
    /// Called on the next actor callback, after the selected action's first
    /// animation pass. Null clips therefore complete one callback later; a
    /// null follow-up is still entered instead of skipping to the planner.
    pub fn advance(
        &mut self,
        motion: &MotionProfile,
        previous: RootStep,
        target_item: Option<usize>,
        equipment: &mut EnemyEquipment,
        items: &mut WorldItems,
        mut random: impl FnMut() -> u32,
    ) -> Result<PickupStep, String> {
        if let Some(clip) = motion.enemy_pickup(self.source_slot())
            && self.frame + 1 < clip.steps.len()
        {
            self.frame += 1;
            return Ok(PickupStep::Continue {
                applied_root: Some(previous),
                next_root: Some(clip.steps[self.frame]),
                phase_changed: false,
            });
        }
        self.phase = match self.phase {
            PickupPhase::Reach(kind) => {
                // Source callbacks always select the lift, including when a
                // competing actor already took the item during the reach.
                equipment.complete_pickup(items, target_item, i32::from(self.source_slot()))?;
                PickupPhase::Lift(kind)
            }
            PickupPhase::Lift(PickupKind::OneHanded)
                if equipment
                    .right
                    .and_then(|slot| items.slots.get(slot))
                    .is_some_and(|item| (0x1f3..=0x1f7).contains(&item.model_id)) =>
            {
                if random() & 1 == 0 {
                    PickupPhase::CockFirst
                } else {
                    PickupPhase::CockSecond
                }
            }
            PickupPhase::Lift(_) | PickupPhase::CockFirst | PickupPhase::CockSecond => {
                return Ok(PickupStep::ResumePlanning);
            }
        };
        self.frame = 0;
        Ok(self.entry(motion, previous))
    }
}


