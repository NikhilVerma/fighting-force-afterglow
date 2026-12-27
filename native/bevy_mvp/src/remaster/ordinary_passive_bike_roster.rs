//!42CAB0's passive51 target fields remain allocation-zero under435CC0.
//!42ACD0/42A320 still read that real row; this is not a fake EnemyBrain.
use super::*;
use bevy::prelude::*;
use fighting_force_pc_core::{pc_enemy_movement::NearbyActor, pc_enemy_target::ActorClaim};
pub(super) type BikeRows<'w, 's> = Query<
    'w,
    's,
    (
        &'static ActorSlot,
        &'static Body,
        &'static scripted_movement_owner::ScriptedActorPlayback,
        &'static crate::actor_elevation::ActorElevation,
        &'static bike_integrity::BikeIntegrity,
    ),
    (With<BikeActor>, Without<Enemy>, Without<Player>),
>;
///Read the current Body/Integrity at planner entry. No ray/camera snapshot.
pub(super) fn append(
    rows: &BikeRows<'_, '_>,
    claims: &mut [ActorClaim; 6],
    neighbors: &mut [NearbyActor; 6],
) -> Result<(), String> {
    for (slot, body, playback, _, integrity) in rows.iter() {
        if playback.source_identity().0 != 51 {
            return Err("passive bike crowd owner has non51 identity".into());
        }
        let index = usize::from(slot.0)
            .checked_sub(2)
            .filter(|&at| at < 6)
            .ok_or("bike crowd slot outside2..7")?;
        if claims[index].character_type != -1 {
            return Err("bike crowd slot overlaps another live NPC".into());
        }
        claims[index] = ActorClaim {
            character_type: 51,
            health: integrity.current_integrity(),
            target_mode: 0,
            target_index: 0,
            held_item: -1,
        };
        neighbors[index] = NearbyActor {
            character_type: 51,
            health: integrity.current_integrity(),
            x_fixed_16_16: body.source_position.x,
            z_fixed_16_16: body.source_position.z,
            target_mode: 0,
            target_index: 0,
        };
    }
    Ok(())
}
