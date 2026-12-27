//! Typed input boundary for the PC enemy target scorer, `0042ad90`.
//! Stage file offsets and the 64-record pool stay here; AI callers receive
//! a player, item, or no target.

use super::world_items::{ItemLocation, WorldItems};
use crate::enemy_claims::ClaimMode;
use crate::stage_catalog::StageId;
use bevy::prelude::Resource;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_enemy_target::{
        best_target, item_target_scores, player_target_scores, ActorClaim, ItemTarget,
        PlayerTarget, ITEM_TARGETS, TARGET_SCORES,
    },
    pc_spawn_item,
};

const LEV_INT_RUNTIME_BASE: u32 = 0x00c7_3d00;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnemyTarget {
    Player(u8),
    Item(usize),
}

/// PC 0042cce0 assigns a target independently of the attack claim.
/// Only a primary or secondary claim is redirected to the last active
/// player when a script authored for two players runs in solo mode.
pub(super) fn spawn_assignment(
    mode: i16,
    index: i16,
    players: i32,
) -> Result<(Option<EnemyTarget>, ClaimMode), String> {
    if !(1..=2).contains(&players) {
        return Err("Enemy assignment requires one or two active players".into());
    }
    let claim = match mode {
        0 | 4 => ClaimMode::Unassigned,
        1 => ClaimMode::Primary,
        2 => ClaimMode::Secondary,
        _ => return Err(format!("Unsupported enemy target mode {mode}")),
    };
    let target = match index {
        -1 => None,
        n if n < 0 => return Err(format!("Invalid enemy target {n}")),
        n if mode == 4 => Some(EnemyTarget::Item(n as usize)),
        n if claim != ClaimMode::Unassigned && i32::from(n) >= players => {
            return Ok((Some(EnemyTarget::Player((players - 1) as u8)), ClaimMode::Secondary));
        }
        0 | 1 => Some(EnemyTarget::Player(index as u8)),
        _ => return Err(format!("Unclaimed target {index} outside player slots")),
    };
    Ok((target, claim))
}

#[derive(Resource)]
pub struct EnemyTargetCatalog {
    lev_int: Vec<u8>,
    profile_masks: Vec<u32>,
    pub trace_every_tick: bool,
}

impl EnemyTargetCatalog {
    pub fn from_stage(
        repository: &AssetRepository,
        stage: &StageId,
        executable: &[u8],
    ) -> Result<Self, String> {
        let (lev_int, _) = repository.read_wad(&stage.level_int())?;
        let (lev_mvs, _) = repository.read_wad(&stage.level_mvs())?;
        Ok(Self {
            lev_int,
            profile_masks: pc_spawn_item::load_profile_masks(executable, &lev_mvs)?,
            trace_every_tick: std::env::var_os("FF_REM_TRACE_ENEMY_TARGETS").is_some(),
        })
    }

    /// Actor INT byte0 at the current eight-byte selector:0042aa50's MVS profile.
    pub(crate) fn melee_profile_index(&self, executable: &[u8], actor_type: i16,
        selector: usize) -> Result<usize, String> {
        let actor_type=u16::try_from(actor_type).map_err(|_| "negative melee actor type")?;
        pc_spawn_item::actor_profile_index(executable,&self.lev_int,actor_type,selector)
    }

    fn profile(&self, executable: &[u8], actor_type: i16, selector: usize) -> Result<(u32, u8), String> {
        if actor_type < 0 {
            return Err("enemy target profile has a negative actor type".into());
        }
        let actor_type = actor_type as u16;
        let (pointer, _) = pc_spawn_item::actor_descriptor_header(executable, &self.lev_int, actor_type)?;
        let base = pointer.checked_sub(LEV_INT_RUNTIME_BASE)
            .ok_or("enemy target profile precedes LEV.INT")? as usize;
        let offset = base.checked_add(selector.checked_mul(8).ok_or("enemy target selector overflow")?)
            .ok_or("enemy target profile offset overflow")?;
        let bonus = *self.lev_int.get(offset + 4).ok_or("enemy target profile is short")?;
        let mask_index = pc_spawn_item::actor_profile_index(executable, &self.lev_int, actor_type, selector)?;
        let mask = *self.profile_masks.get(mask_index).ok_or("enemy target MVS mask is absent")?;
        Ok((mask, bonus))
    }

    pub fn choose(
        &self,
        executable: &[u8],
        actor_type: i16,
        selector: usize,
        actor_slot: u8,
        position: [i32; 2],
        heading: u16,
        hands: [Option<usize>; 2],
        players: &[PlayerTarget],
        claims: &[ActorClaim; 6],
        items: &WorldItems,
    ) -> Result<Option<EnemyTarget>, String> {
        let (mask, bonus) = self.profile(executable, actor_type, selector)?;
        let mut scores = [-1; TARGET_SCORES];
        for (index, score) in player_target_scores(executable, position[0], position[1], players)?
            .into_iter().enumerate()
        {
            scores[index] = score;
        }
        let rows: [ItemTarget; ITEM_TARGETS] = std::array::from_fn(|slot| {
            let Some(item) = items.slots.get(slot) else {
                return ItemTarget {
                    item_id: -1, x_fixed_16_16: 0, z_fixed_16_16: 0,
                    state: 0, field_16: -1, field_18: 0,
                };
            };
            let available = matches!(item.location, ItemLocation::Ground | ItemLocation::Dropped);
            ItemTarget {
                item_id: if available { item.model_id } else { -1 },
                x_fixed_16_16: item.position.x,
                z_fixed_16_16: item.position.z,
                state: item.source_state(),
                field_16: item.use_count,
                field_18: item.free_motion.map_or(0, |motion| motion.speed()),
            }
        });
        scores[2..].copy_from_slice(&item_target_scores(
            executable, i32::from(actor_slot), position[0], position[1], heading as i16,
            hands[0].map_or(-1, |slot| slot as i8),
            hands[1].map_or(-1, |slot| slot as i8),
            mask, bonus, &rows, claims,
        )?);
        let best = best_target(&scores);
        Ok(match best {
            -1 => None,
            0..=1 => Some(EnemyTarget::Player(best as u8)),
            index => Some(EnemyTarget::Item((index - 2) as usize)),
        })
    }
}


