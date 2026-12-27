//! First-level spawn bridge: PC 0042cce0 request to PC 0042cab0 actor data.
//!
//! This covers item-free records and stops before animation selection and
//! callback initialization. The original stage script supplies the request;
//! LEV11.INT supplies the live health stat.

use crate::pc_actor_spawn::{
    allocate_prefix, apply_item_free_stage_tail, Allocation, CharacterDescriptor, PostSpawnResult,
    PostSpawnWords, SpawnArguments, ACTOR_BYTES, ENEMY_SLOTS,
};
use crate::pc_spawn_item::actor_descriptor_header;
use crate::pc_stage_control::SpawnRequest;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnedActor {
    pub allocation: Allocation,
    pub tail: PostSpawnResult,
    pub initial_health: i16,
}

pub fn spawn_item_free(
    exe: &[u8],
    lev_int: &[u8],
    actors: &mut [[u8; ACTOR_BYTES]; ENEMY_SLOTS],
    request: SpawnRequest,
    player_count: i32,
    animation_table: u32,
) -> Result<SpawnedActor, String> {
    if request.post_allocation[3] != -1 || request.post_allocation[4] != -1 {
        return Err("item-bearing spawn requires item allocation".into());
    }
    let (pointer, stat_byte_6) = actor_descriptor_header(exe, lev_int, request.actor_type as u16)?;
    let allocation = allocate_prefix(
        actors,
        SpawnArguments {
            character_type: i32::from(request.actor_type),
            x_fixed: request.x_fixed,
            z_fixed: request.z_fixed,
            heading: request.heading,
            byte_75: request.actor_arg_1 as u8,
            short_50: request.actor_arg_2,
            field_08: 0,
        },
        CharacterDescriptor {
            pointer,
            stat_byte_6,
            animation_table,
        },
    )
    .ok_or("all six enemy slots occupied")?;
    let actor = &mut actors[allocation.actor_index - 2];
    let tail =
        apply_item_free_stage_tail(actor, PostSpawnWords(request.post_allocation), player_count)?;
    let initial_health = i16::from_le_bytes([actor[0x42], actor[0x43]]);
    Ok(SpawnedActor {
        allocation,
        tail,
        initial_health,
    })
}
