//! 431BA0 item-heading portion for the two legacy static-map factories.
//! Actual Stage11/21 full-initializer probes establish that these maps consume
//! exactly one453610 draw per authored ground item and no static-helper draws.
use crate::game::world_items::GroundItemSpawn;
use fighting_force_pc_core::pc_rng::PcRng;
pub(super) fn initialize(items: &mut [GroundItemSpawn], incoming: u32) -> u32 {
    let mut random = PcRng::new(incoming);
    for item in items {
        item.heading = (random.next_word() as u16).wrapping_mul(2) as i16;
    }
    random.state()
}
