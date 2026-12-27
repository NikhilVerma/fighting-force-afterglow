//! Ground consumables requested when PC `00433780` retires an enemy corpse.
//! The source counter and table remain at this boundary; combat owns RNG.

use super::world_items::WorldItems;
use super::super::{enemy_combat::CombatDirector, world_collision::FixedPoint};
use bevy::prelude::*;
use fighting_force_pc_core::pc_corpse_lifecycle::CorpseGlobals;

#[derive(Resource, Default, Clone)]
pub struct CorpseDrops {
    source: Option<CorpseGlobals>,
}

impl CorpseDrops {
    pub fn reset(&mut self, executable: &[u8]) -> Result<(), String> {
        self.source = Some(CorpseGlobals::from_exe(executable)?);
        Ok(())
    }

    pub fn retire(
        &mut self,
        combat: &mut CombatDirector,
        items: &mut WorldItems,
        position: FixedPoint,
        camera_heading: i16,
    ) -> Result<Option<(usize, i32)>, String> {
        let source = self.source.as_mut().ok_or("corpse drop table not loaded")?;
        let word = (source.removal_count & 1 != 0).then(|| combat.shared_random_word());
        let Some(model) = source.finish_removal(word)? else {
            return Ok(None);
        };
        let slot = items.spawn_corpse_drop(model, position, camera_heading)?;
        Ok(Some((slot, model)))
    }
}

#[path="corpse_drops_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::CorpseDropsSnapshot;
