//! Actor damage rules and strengths recovered from the PC combat tables.
use crate::stage_catalog::StageId;
use bevy::prelude::*;
use fighting_force_pc_core::{pc_actor_animation, pc_asset_repository::AssetRepository, pc_assets};
use fighting_force_pc_core::pc_damage::{DamageInput, apply_damage};
use fighting_force_pc_core::pc_held_item_actor_contact::base_damage;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FighterStats {
    pub attack: u8,
    pub defense: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HitAction {
    PlayerPunch(u8),
    PlayerKick,
    PlayerGrab,
    PlayerSpecial,
    PlayerBackfist(u8),
    HeldBat,
    SuitStrike(u16),
    SuitCounter,
}

/// PC 00439a60 uses strength 16 for a target in a guard response and
/// skips the ordinary hit reaction after 0043c380 applies that damage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContactResponse {
    Normal,
    Guarded,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DamageOutcome {
    pub applied: i32,
    pub health: i16,
    pub hit_total: i16,
}

/// Source0046F008; only positive cross-side damage reads this selection.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}
impl Difficulty {
    pub(crate) const fn source_level(self) -> i32 {
        match self { Self::Easy => 0, Self::Normal => 1, Self::Hard => 2 }
    }
}

#[derive(Resource)]
pub struct DamageRules {
    player: [i32; 8],
    suit_strike: HashMap<u16, i32>,
    suit_counter: i32,
    fall_reaction: i32,
    held_bat_strength: i32,
    difficulty: Difficulty,
}

fn strength_for(
    clips: &[pc_assets::AnimationClip],
    bindings: &[pc_actor_animation::AnimationBinding],
    name: &str,
) -> Result<i32, String> {
    let clip_index = clips
        .iter()
        .position(|clip| clip.name == name)
        .ok_or_else(|| format!("PC attack animation {name} is missing"))?;
    let binding = bindings
        .iter()
        .find(|binding| binding.clip_index == clip_index)
        .ok_or_else(|| format!("PC attack animation {name} has no slot binding"))?;
    Ok(i32::from(binding.metadata_flags >> 8))
}

impl DamageRules {
    pub(crate) fn difficulty(&self) -> Difficulty { self.difficulty }
    pub(crate) fn set_difficulty(&mut self, difficulty: Difficulty) { self.difficulty = difficulty; }

    ///Derive immutable legacy category tables from the SAME final shared
    ///metadata owner used by actual contact callbacks. Call after all NPC and
    ///selected-player loads (including a retained warm-stage overlay).
    ///This does not choose clips or make an unbound action selectable.
    pub(crate) fn from_character_assets(art:&crate::character_visual::CharacterAssets)->Result<Self,String>{
        let definitions=pc_actor_animation::slot_definitions(art.executable())?;
        let strength=|name:&str|->Result<i32,String>{
            let row=definitions.iter().find(|row|row.name==name.as_bytes())
                .ok_or_else(||format!("PC damage action {name} has no source slot"))?;
            art.action_strength(row.slot)
        };
        let player=["PUNCH1","PUNCH2","PUNCH3","KICK1","GRAB1","360SPIN","BFIST1","BFIST2"]
            .map(strength).into_iter().collect::<Result<Vec<_>,_>>()?.try_into()
            .map_err(|_|"source player damage category count mismatch")?;
        let mut suit_strike=HashMap::new();
        for row in &definitions{
            if row.name.starts_with(b"PUNCH")||row.name.starts_with(b"KICK")
                ||matches!(row.slot,0x0a..=0x0d|0x24|0x28|0x31){
                suit_strike.insert(row.slot,art.action_strength(row.slot)?);
            }
        }
        suit_strike.insert(0xe7,strength("ATTACK2")?);
        suit_strike.insert(0xe8,strength("ATTACK3")?);
        Ok(Self{player,suit_strike,suit_counter:strength("ATTACK1")?,
            fall_reaction:strength("FALL1")?,held_bat_strength:base_damage(art.executable(),0x1dd)?,difficulty:Difficulty::Normal})
    }
    /// PC 0043a8f0 uses the item model cached at contact entry, even when
    /// the pool item later becomes a broken bottle. Apply 0043c380 with
    /// the player attacker and enemy victim profiles.
    pub fn player_held_model(
        &self,
        executable: &[u8],
        model_id: i32,
        victim_slot: u8,
        attacker_stats: FighterStats,
        victim_stats: FighterStats,
        victim_health: i32,
        victim_hit_total: i16,
    ) -> Result<DamageOutcome, String> {
        let health = i16::try_from(victim_health)
            .map_err(|_| "fighter health outside PC signed short range")?;
        let result = apply_damage(DamageInput {
            attacker_index: 0,
            victim_index: i32::from(victim_slot),
            base_damage: base_damage(executable, model_id)?,
            difficulty: self.difficulty.source_level(),
            game_mode: 0,
            game_flags: 0,
            attacker_attack_stat: Some(attacker_stats.attack),
            victim_defense_stat: Some(victim_stats.defense),
            victim_health: health,
            victim_hit_total,
        });
        Ok(DamageOutcome {
            applied: result.applied,
            health: result.health,
            hit_total: result.hit_total,
        })
    }

    /// PC 0042b4d0 passes the equipped model to 0043c520. The model table
    /// chooses strength; 0043c380 applies the selected actor stats.
    pub fn enemy_held_model(
        &self,
        executable: &[u8],
        model_id: i32,
        attacker_slot: u8,
        attacker_stats: FighterStats,
        victim_stats: FighterStats,
        victim_health: i32,
        victim_hit_total: i16,
    ) -> Result<Option<DamageOutcome>, String> {
        // 0043c520 still returns to its caller for models outside these
        // ranges; the contact can produce effects without direct damage.
        let has_damage = matches!(model_id,
            0x23c | 0x23e | 0x25c | 0x2b7 | 0x2c4..=0x2c6 | 0x198
        ) || (0x1dc..=0x233).contains(&model_id);
        if !has_damage {
            return Ok(None);
        }
        self.enemy_strength(
            base_damage(executable, model_id)?, attacker_slot, 0, attacker_stats,
            victim_stats, victim_health, victim_hit_total,
        ).map(Some)
    }

    /// Direct-strength enemy contacts, including Vulkan 00402fc0 (strength 20),
    /// use 0043c380 without selecting an ordinary melee animation profile.
    /// Reaction selection and actor links remain the contact caller's job.
    pub fn enemy_strength(
        &self,
        strength: i32,
        attacker_slot: u8,
        victim_slot: u8,
        attacker_stats: FighterStats,
        victim_stats: FighterStats,
        victim_health: i32,
        victim_hit_total: i16,
    ) -> Result<DamageOutcome, String> {
        self.actor_strength(strength,attacker_slot,victim_slot,attacker_stats,
            victim_stats,victim_health,victim_hit_total)
    }

    ///43C380 decides difficulty direction from the actual actor indices.
    ///Animation category is deliberately absent from this shared boundary.
    pub fn actor_strength(
        &self,
        strength: i32,
        attacker_slot: u8,
        victim_slot: u8,
        attacker_stats: FighterStats,
        victim_stats: FighterStats,
        victim_health: i32,
        victim_hit_total: i16,
    ) -> Result<DamageOutcome, String> {
        let health = i16::try_from(victim_health)
            .map_err(|_| "fighter health outside PC signed short range")?;
        let result = apply_damage(DamageInput {
            attacker_index: i32::from(attacker_slot),
            victim_index: i32::from(victim_slot),
            base_damage: strength,
            difficulty: self.difficulty.source_level(),
            game_mode: 0,
            game_flags: 0,
            attacker_attack_stat: Some(attacker_stats.attack),
            victim_defense_stat: Some(victim_stats.defense),
            victim_health: health,
            victim_hit_total,
        });
        Ok(DamageOutcome {
            applied: result.applied,
            health: result.health,
            hit_total: result.hit_total,
        })
    }

    ///410510 calls43C4E0 twice using the stored attack owner, this actor,
    ///and FALL1 metadata strength. Neither actor direction nor difficulty
    ///can be inferred from the falling animation's name.
    pub fn fall_impact(
        &self, attacker_slot:u8, victim_slot:u8,
        attacker_stats:FighterStats, victim_stats:FighterStats,
        victim_health:i32, victim_hit_total:i16,
    )->Result<DamageOutcome,String>{
        self.actor_strength(self.fall_reaction,attacker_slot,victim_slot,
            attacker_stats,victim_stats,victim_health,victim_hit_total)
    }

    /// PC 00435b30 calls 0043c380 with attacker slot -1 and strength 100.
    /// An unowned impact uses the same bookkeeping without inventing a
    /// fighter stat for the bike or another stage object.
    pub fn unowned_impact(
        &self, victim_slot: u8, victim_stats: FighterStats,
        victim_health: i32, victim_hit_total: i16, strength: i32,
    ) -> Result<DamageOutcome, String> {
        let health = i16::try_from(victim_health)
            .map_err(|_| "fighter health outside PC signed short range")?;
        let outcome = apply_damage(DamageInput {
            attacker_index: -1,
            victim_index: i32::from(victim_slot),
            base_damage: strength,
            difficulty: self.difficulty.source_level(),
            game_mode: 1,
            game_flags: 0,
            attacker_attack_stat: None,
            victim_defense_stat: Some(victim_stats.defense),
            victim_health: health,
            victim_hit_total,
        });
        Ok(DamageOutcome {
            applied: outcome.applied,
            health: outcome.health,
            hit_total: outcome.hit_total,
        })
    }

    pub fn from_pc(repository: &AssetRepository, root: &Path) -> Result<Self, String> {
        Self::from_stage(repository, root, &StageId::parse("11")?)
    }

    pub fn from_stage(
        repository: &AssetRepository,
        root: &Path,
        stage: &StageId,
    ) -> Result<Self, String> {
        let exe = fighting_force_pc_core::pc_assets::installed_image(root)?;
        let hawk = repository.read_record("HAWK.WAD", "HAWK.ADT")?;
        let player_clips = pc_assets::animation_clips_region(&hawk.region, hawk.declared_len, 20)?;
        let config = fighting_force_pc_core::pc_campaign_character_registry::StageCharacterConfig::from_stage(stage.as_str())?;
        let banks = config.load_animation_banks(repository)?;
        let resolved = fighting_force_pc_core::pc_animation_bank_registry::ColdAnimationBindings::resolve(&exe, &banks)?;
        let player_bindings = pc_actor_animation::bind_pc_slots(&exe, &player_clips)?;
        let player = ["PUNCH1", "PUNCH2", "PUNCH3", "KICK1", "GRAB1", "360SPIN", "BFIST1", "BFIST2"]
            .map(|name| strength_for(&player_clips, &player_bindings, name))
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|_| "Hawk attack strength count mismatch")?;
        // 00439a60 reads strength from the shared slot metadata at
        // 00c674c0. 00431ad0 updates it in bank load order, independently
        // of which actor owns the clip pointer. Use that same resolved table.
        let definitions = pc_actor_animation::slot_definitions(&exe)?;
        let strength = |name: &str| -> Result<i32, String> {
            let row = definitions.iter().find(|row| row.name == name.as_bytes())
                .ok_or_else(|| format!("PC attack slot {name} is missing"))?;
            Ok(i32::from(resolved.metadata_flags(row.slot) >> 8))
        };
        let mut suit_strike = HashMap::new();
        for actor in &config.actors {
            for (slot, binding) in resolved.bindings(actor.actor_type)? {
                if binding.name.starts_with("PUNCH") || binding.name.starts_with("KICK")
                    || matches!(slot, 0x0a..=0x0d | 0x24 | 0x28 | 0x31) {
                    suit_strike.insert(slot, i32::from(resolved.metadata_flags(slot) >> 8));
                }
            }
        }
        suit_strike.insert(0xe7, strength("ATTACK2")?);
        suit_strike.insert(0xe8, strength("ATTACK3")?);
        let suit_counter = strength("ATTACK1")?;
        let fall_reaction = strength("FALL1")?;
        // PC 0043a8f0's model-0x1dd table word at 0046f064 is 48.
        let held_bat_strength = 48;
        Ok(Self {
            player,
            suit_strike,
            suit_counter,
            fall_reaction,
            held_bat_strength,
            difficulty: Difficulty::Normal,
        })
    }

    pub fn apply(
        &self,
        action: HitAction,
        response: ContactResponse,
        attacker_stats: FighterStats,
        victim_stats: FighterStats,
        victim_health: i32,
        victim_hit_total: i16,
    ) -> Result<DamageOutcome, String> {
        let base_damage = match action {
            HitAction::PlayerPunch(index) => self.player.get(index as usize),
            HitAction::PlayerKick => self.player.get(3),
            HitAction::PlayerGrab => self.player.get(4),
            HitAction::PlayerSpecial => self.player.get(5),
            HitAction::PlayerBackfist(phase) => self.player.get(6 + usize::from(phase)),
            HitAction::HeldBat => Some(&self.held_bat_strength),
            HitAction::SuitStrike(slot) => self.suit_strike.get(&slot),
            HitAction::SuitCounter => Some(&self.suit_counter),
        }
        .copied()
        .ok_or("attack has no PC damage strength")?;
        self.apply_animation_strength(action,base_damage,response,attacker_stats,victim_stats,victim_health,victim_hit_total)
    }

    /// 00439a60 reads the selected action's metadata table strength. A
    /// running, airborne or low kick must not inherit KICK1's table value.
    pub fn apply_animation_strength(
        &self, action: HitAction, base_damage: i32, response: ContactResponse,
        attacker_stats: FighterStats, victim_stats: FighterStats,
        victim_health: i32, victim_hit_total: i16,
    ) -> Result<DamageOutcome,String> {
        let base_damage = if response == ContactResponse::Guarded {
            16
        } else {
            base_damage
        };
        if base_damage == 0 {
            return Err(
                "attack has no direct damage; its special contact needs translation".into(),
            );
        }
        let victim_health = i16::try_from(victim_health)
            .map_err(|_| "fighter health outside PC signed short range")?;
        // PC 0043c380 scales attacker strength by the selected difficulty,
        // then scales the animation strength by the defender's profile.
        let difficulty_scale =
            if matches!(action, HitAction::SuitStrike(_) | HitAction::SuitCounter) {
                self.difficulty.source_level() + 1
            } else {
                3 - self.difficulty.source_level()
            } * 0x80;
        let attack_power = ((i32::from(attacker_stats.attack) * difficulty_scale) >> 8).max(1);
        let scaled_strength = ((attack_power as u32).wrapping_mul(base_damage as u32) >> 8) as i32;
        let applied =
            ((u32::from(victim_stats.defense)).wrapping_mul(scaled_strength as u32) >> 8) as i32;
        let applied = applied.max(1);
        Ok(DamageOutcome {
            applied,
            health: victim_health.wrapping_sub(applied as i16).max(0),
            hit_total: victim_hit_total.wrapping_add(applied as i16),
        })
    }
}




