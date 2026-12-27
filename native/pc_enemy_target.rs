//! Enemy target selection helpers from FFORCE.EXE 0042ad50 and 0042acd0.
//!
//! 0042ad90 fills the scores; 0042ad50 picks the largest positive score.
//! 0042acd0 scans other active actors for claims on a player or item.

use crate::pc_collision_math::enemy_angle_and_distance;
use crate::pc_level_data::pe_offset;

pub const TARGET_SCORES: usize = 66;
pub const ITEM_TARGETS: usize = 64;
const ITEM_MASK_TABLE_VA: u32 = 0x0046_e8f0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorClaim {
    pub character_type: i16,
    pub health: i16,
    pub target_mode: i32,
    pub target_index: i32,
    pub held_item: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerTarget {
    pub character_type: i16,
    pub health: i16,
    pub x_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemTarget {
    pub item_id: i32,
    pub x_fixed_16_16: i32,
    pub state: i32,
    pub z_fixed_16_16: i32,
    /// Runtime item record +0x16.
    pub field_16: i16,
    /// Runtime item record +0x18.
    pub field_18: i16,
}

/// The 64-item pass of 0042ad90. The profile mask and bonus byte come from
/// actor+0xb4's selected eight-byte row; held items come from actor+0x7d/7e.
pub fn item_target_scores(
    exe: &[u8],
    asking_actor: i32,
    enemy_x_fixed_16_16: i32,
    enemy_z_fixed_16_16: i32,
    heading_index: i16,
    held_left: i8,
    held_right: i8,
    profile_mask: u32,
    profile_bonus: u8,
    items: &[ItemTarget; ITEM_TARGETS],
    actors: &[ActorClaim; 6],
) -> Result<[i32; ITEM_TARGETS], String> {
    let mut scores = [-1; ITEM_TARGETS];
    if held_left != -1 || held_right != -1 {
        return Ok(scores);
    }
    let enemy_x = enemy_x_fixed_16_16 >> 16;
    let enemy_z = enemy_z_fixed_16_16 >> 16;
    for (index, item) in items.iter().enumerate() {
        if !(0x1dd..0x233).contains(&item.item_id)
            || item.field_18 != 0
            || item.state == 1
            || item.field_16 < 0
        {
            continue;
        }
        let mask_va = ITEM_MASK_TABLE_VA + (item.item_id as u32) * 4;
        let offset = pe_offset(exe, mask_va)?;
        let bytes = exe
            .get(offset..offset + 4)
            .ok_or("short PC item mask table")?;
        let item_mask = u32::from_le_bytes(bytes.try_into().unwrap());
        if profile_mask & item_mask != item_mask & 0xffff
            || occupied_target(asking_actor, index as i32 + 2, 0, actors) != -1
        {
            continue;
        }
        let direction = enemy_angle_and_distance(
            exe,
            enemy_x,
            enemy_z,
            item.x_fixed_16_16 >> 16,
            item.z_fixed_16_16 >> 16,
        )?;
        let mut angular_error =
            (direction.angle_u16 as i16).wrapping_sub(heading_index.wrapping_mul(0x20));
        if angular_error < 0 {
            angular_error = angular_error.wrapping_neg();
        }
        let numerator = 0x7fff_i32
            .wrapping_sub(direction.approximate_distance)
            .wrapping_mul(0x2000);
        let denominator = (i32::from(angular_error) >> 4) + 0x2000;
        let score = numerator
            .wrapping_div(denominator)
            .wrapping_add(u32::from(profile_bonus) as i32 * 8)
            .wrapping_sub(0x400);
        if direction.approximate_distance < 0x301 {
            scores[index] = score;
        }
    }
    Ok(scores)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnResult {
    pub heading_index: i16,
    pub angular_error: i16,
}

/// FUN_0042a9b0 turns an enemy toward a 16.16 target at most 0x20 of its
/// 11-bit heading index per update. Small errors are divided by 32.
pub fn turn_toward_target(
    exe: &[u8],
    x_fixed_16_16: i32,
    z_fixed_16_16: i32,
    heading_index: i16,
    target_x_fixed_16_16: i32,
    target_z_fixed_16_16: i32,
) -> Result<TurnResult, String> {
    let direction = enemy_angle_and_distance(
        exe,
        x_fixed_16_16 >> 16,
        z_fixed_16_16 >> 16,
        target_x_fixed_16_16 >> 16,
        target_z_fixed_16_16 >> 16,
    )?;
    let error = (direction.angle_u16 as i16).wrapping_sub(heading_index.wrapping_mul(0x20));
    let next = if error < -0x400 {
        heading_index.wrapping_sub(0x20)
    } else if error > 0x400 {
        heading_index.wrapping_add(0x20)
    } else {
        heading_index.wrapping_add(error >> 5)
    };
    Ok(TurnResult {
        heading_index: next & 0x7ff,
        angular_error: error,
    })
}

/// The first loop of 0042ad90 scores each player from the enemy's integer
/// X/Z position. Its remaining 64 entries score items separately.
pub fn player_target_scores(
    exe: &[u8],
    enemy_x_fixed_16_16: i32,
    enemy_z_fixed_16_16: i32,
    players: &[PlayerTarget],
) -> Result<Vec<i32>, String> {
    if players.len() > 2 {
        return Err("PC supports at most two player target scores".into());
    }
    let enemy_x = enemy_x_fixed_16_16 >> 16;
    let enemy_z = enemy_z_fixed_16_16 >> 16;
    players
        .iter()
        .map(|player| {
            if player.character_type == -1 || player.health < 1 {
                return Ok(-1);
            }
            let result = enemy_angle_and_distance(
                exe,
                enemy_x,
                enemy_z,
                player.x_fixed_16_16 >> 16,
                player.z_fixed_16_16 >> 16,
            )?;
            Ok(0x7fff_i32.wrapping_sub(result.approximate_distance))
        })
        .collect()
}

/// 0042ad50 uses a strict comparison, so the first highest positive score wins.
pub fn best_target(scores: &[i32; TARGET_SCORES]) -> i32 {
    let mut best = 0;
    let mut index = -1;
    for (candidate, score) in scores.iter().enumerate() {
        if *score > best {
            best = *score;
            index = candidate as i32;
        }
    }
    index
}

/// 0042acd0 scans slots 2..7, skipping the querying enemy. A player claim
/// counts modes 1 and 3; an item claim matches held item or mode 4 target.
/// The PC tests the player quota even when the current actor did not add a
/// claim, which matters when the quota is zero or negative.
pub fn occupied_target(
    asking_actor: i32,
    target: i32,
    player_claim_limit: i32,
    actors: &[ActorClaim; 6],
) -> i32 {
    let mut claims = 0;
    for (offset, actor) in actors.iter().enumerate() {
        let actor_index = offset as i32 + 2;
        if actor_index == asking_actor || actor.character_type == -1 || actor.health <= 0 {
            continue;
        }
        if target < 2 {
            if (actor.target_mode == 1 || actor.target_mode == 3) && actor.target_index == target {
                claims += 1;
            }
            if player_claim_limit <= claims {
                return actor_index;
            }
        } else if i32::from(actor.held_item) == target - 2
            || (actor.target_mode == 4 && actor.target_index == target - 2)
        {
            return actor_index;
        }
    }
    -1
}
