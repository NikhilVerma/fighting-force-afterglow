//! Item-bearing first-level actor tail from PC 0042cce0.
//!
//! This starts after 0042cab0 allocated the actor. The PC reads the profile
//! selected by the stage record, tests each requested item against its MVS
//! permission mask, then calls 00431290 for permitted items in hand order.

use crate::pc_actor_spawn::{
    allocate_prefix, apply_item_free_stage_tail, Allocation, CharacterDescriptor, PostSpawnResult,
    PostSpawnWords, SpawnArguments, ACTOR_BYTES, ENEMY_SLOTS,
};
use crate::pc_spawn_item::{
    actor_descriptor_header, actor_profile_index, allocate_actor_spawn_item, ItemPool,
};
use crate::pc_stage_control::SpawnRequest;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemStageTail {
    pub animation: PostSpawnResult,
    pub profile_index: usize,
    pub right_item_slot: Option<usize>,
    pub left_item_slot: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemBearingSpawn {
    pub allocation: Allocation,
    pub tail: ItemStageTail,
}

/// Joins the scheduler's real first-level request to the descriptor-driven
/// actor allocator and both carried-item fields.
pub fn spawn_item_bearing(
    exe: &[u8],
    lev_int: &[u8],
    profile_masks: &[u32],
    actors: &mut [[u8; ACTOR_BYTES]; ENEMY_SLOTS],
    pool: &mut ItemPool,
    request: SpawnRequest,
    player_count: i32,
    animation_table: u32,
    default_use_counts: [i8; 2],
) -> Result<ItemBearingSpawn, String> {
    if request.post_allocation[3] == -1 && request.post_allocation[4] == -1 {
        return Err("item-free actor belongs to the ordinary spawn path".into());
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
    let tail = apply_item_stage_tail(
        exe,
        lev_int,
        profile_masks,
        request.actor_type as u16,
        actor,
        pool,
        PostSpawnWords(request.post_allocation),
        player_count,
        default_use_counts,
    )?;
    Ok(ItemBearingSpawn { allocation, tail })
}

/// The first-level item-bearing records have ordinary animation requests.
/// `default_use_counts` are runtime bytes at 00c6d0e4 + item model ID.
pub fn apply_item_stage_tail(
    exe: &[u8],
    lev_int: &[u8],
    profile_masks: &[u32],
    actor_type: u16,
    actor: &mut [u8; ACTOR_BYTES],
    pool: &mut ItemPool,
    words: PostSpawnWords,
    player_count: i32,
    default_use_counts: [i8; 2],
) -> Result<ItemStageTail, String> {
    let [_, _, profile, right_id, left_id, animation] = words.0;
    if profile < 0 || animation < 0 {
        return Err("expected first-level item-bearing actor profile and animation".into());
    }
    if right_id == -1 && left_id == -1 {
        return Err("item-free actor belongs to the ordinary spawn path".into());
    }
    let profile_index = actor_profile_index(exe, lev_int, actor_type, profile as usize)?;
    let profile_mask = *profile_masks
        .get(profile_index)
        .ok_or("actor selected a missing MVS profile")?;

    // The existing translation covers the preceding actor fields; its
    // item-free guard is satisfied by suppressing only the two item words.
    let animation = apply_item_free_stage_tail(
        actor,
        PostSpawnWords([words.0[0], words.0[1], profile, -1, -1, animation]),
        player_count,
    )?;
    let x_fixed = i32::from_le_bytes(actor[0x28..0x2c].try_into().unwrap());
    let z_fixed = i32::from_le_bytes(actor[0x30..0x34].try_into().unwrap());
    let right_item_slot = allocate_actor_spawn_item(
        exe,
        pool,
        profile_mask,
        right_id,
        x_fixed,
        z_fixed,
        default_use_counts[0],
    )?;
    actor[0x7e] = right_item_slot.map_or(0xff, |slot| slot as u8);
    let left_item_slot = allocate_actor_spawn_item(
        exe,
        pool,
        profile_mask,
        left_id,
        x_fixed,
        z_fixed,
        default_use_counts[1],
    )?;
    actor[0x7d] = left_item_slot.map_or(0xff, |slot| slot as u8);
    Ok(ItemStageTail {
        animation,
        profile_index,
        right_item_slot,
        left_item_slot,
    })
}
