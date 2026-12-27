use super::{PlayerSlot, TargetSelection};
use bevy::prelude::Resource;

/// Player-local remembered victim (+74) and HUD lifetime (+76).
/// The plain value remains the strict Solo checkpoint wire representation.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct PlayerTargetSelections([TargetSelection; 2]);
impl PlayerTargetSelections {
    pub(crate) fn get(&self, owner: PlayerSlot) -> &TargetSelection { &self.0[owner.index()] }
    pub(crate) fn get_mut(&mut self, owner: PlayerSlot) -> &mut TargetSelection { &mut self.0[owner.index()] }
    pub(crate) fn from_solo(value: TargetSelection) -> Self {
        let mut bank = Self::default();
        *bank.get_mut(PlayerSlot::FIRST) = value;
        bank
    }
}
