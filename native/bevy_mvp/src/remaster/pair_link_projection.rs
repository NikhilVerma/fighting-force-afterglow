//!One read-only directed-link view over the existing pair owners.
//!AA50 tests both78/7A; A180 tests incoming78 only. No new pair state.
use super::{ActorSlot,enemy_grab::EnemyGrab,player_grapple::{PlayerGrapple,ActorPairLinks}};
pub(crate) fn player_target(slot:ActorSlot,player:&PlayerGrapple,enemy:&EnemyGrab)->ActorPairLinks{
    let outgoing=player.links(slot);let incoming=enemy.links(slot);
    ActorPairLinks{held_by:outgoing.held_by.or(incoming.held_by),holding:outgoing.holding.or(incoming.holding)}
}

