//! A physical walkout can award a weapon at the following stage's entry.
//! This runs after ordered map initialization, using its continued RNG/pool.
use crate::{enemy_combat::CombatDirector, game::world_items::{PlayerEquipment, WorldItems}, world_collision::FixedPoint};
use fighting_force_pc_core::pc_entry_weapon_reward::{EntryWeaponChoices, RewardHand};

pub(crate) fn apply(
    entitled: bool, alive: bool, position: FixedPoint, exe: &[u8],
    combat: &mut CombatDirector, items: &mut WorldItems, equipment: &mut PlayerEquipment,
) -> Result<(), String> {
    if !entitled { return Ok(()); }
    let choices = EntryWeaponChoices::from_executable(exe)?;
    //00441053 draws before the health test, including a dead configured player.
    let reward = choices.choose(combat.shared_random_word());
    if !alive { return Ok(()); }
    let slot = items.spawn_actor_held_item(reward.model, reward.uses, position);
    equipment.left = None;
    equipment.right = None;
    equipment.right_model = None;
    match reward.hand {
        RewardHand::Left => equipment.left = slot,
        RewardHand::Right => { equipment.right = slot; equipment.right_model = slot.map(|_| reward.model); }
    }
    bevy::log::info!("walkout entry reward model={:#x} uses={} hand={:?} slot={slot:?}", reward.model, reward.uses, reward.hand);
    Ok(())
}


