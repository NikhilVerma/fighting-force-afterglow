//! Suit melee choices from the PC stage's MVS data, expressed as game actions.
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_combat_audio::CombatSoundRequest,
    pc_melee_sequence::MeleeSequences,
    pc_rng::PcRng,
};
use std::path::Path;
use crate::stage_catalog::StageId;

#[path = "player_hit_grace.rs"]
mod player_hit_grace;
use player_hit_grace::PlayerHitGrace;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeleeAction {
    Rest,
    Grab,
    Strike(u16),
    Unhandled(i32),
}

impl MeleeAction {
    pub fn strike_slot(self) -> Option<u16> {
        match self {
            Self::Strike(slot) => Some(slot),
            _ => None,
        }
    }
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ComboState {
    pub cursor: usize,
    pub ready_at: u64,
}

#[derive(Clone, Copy, Debug)]
struct ComboMove {
    action: MeleeAction,
    delay: u64,
}

#[derive(Clone, Copy, Debug)]
struct ComboStage {
    continue_threshold: u32,
    next: Option<ComboMove>,
}

#[derive(Clone, Debug)]
struct ComboChoice {
    stage: usize,
    requires_item: bool,
    item_classes: u32,
}

#[derive(Clone, Debug)]
struct ComboProfile {
    choices: Vec<ComboChoice>,
    stages: Vec<ComboStage>,
}

/// The PC allows more suits to claim one target after sustained attacks.
/// 00435270 raises the capacity; 0042c560 expires that temporary pressure.
#[derive(Clone, Copy, Debug)]
pub struct ClaimBudget {
    active_attacks: u8,
    capacity: usize,
    base_capacity: usize,
    expires_at: Option<u64>,
}

impl ClaimBudget {
    pub fn new(base_capacity: usize) -> Self {
        Self {
            active_attacks: 0,
            capacity: base_capacity,
            base_capacity,
            expires_at: None,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    fn set_source_limit(&mut self, limit: usize) {
        // 0042cce0 writes the event header's claim count at event entry.
        self.capacity = limit;
        self.base_capacity = limit;
        self.active_attacks = 0;
        self.expires_at = None;
    }

    /// A selected attack increments the source counter. Its third success
    /// promotes one more claimant, up to the stage's base plus one.
    pub fn attack_started(&mut self, tick: u64) {
        self.active_attacks += 1;
        if self.active_attacks > 2 {
            // 00435270 writes the old count minus one after its third
            // success: old 2 -> new 1. Keeping 2 promotes every later
            // success and postpones the claim-budget expiry.
            self.active_attacks -= 2;
            self.capacity = (self.capacity + 1).min(self.base_capacity + 1);
            self.expires_at = Some(tick + 100);
        }
    }

    /// 0042c560 performs this decay before claim rebalance and actor callbacks.
    pub fn finish_tick(&mut self, tick: u64) {
        if self.expires_at == Some(tick) && self.capacity > self.base_capacity {
            self.capacity -= 1;
            self.expires_at = Some(tick + 30);
            self.active_attacks = 0;
        }
    }
}

#[derive(Resource)]
pub struct CombatDirector {
    profiles: Vec<ComboProfile>,
    random: PcRng,
    claims: ClaimBudget,
    profile_cycle_counter: i32,
    hit_grace: PlayerHitGrace,
}

#[derive(Clone, Copy)]
pub struct CombatSaveState {
    random: PcRng,
    claims: ClaimBudget,
    profile_cycle_counter: i32,
    hit_grace: PlayerHitGrace,
}

impl CombatDirector {
    pub fn save_state(&self) -> CombatSaveState {
        CombatSaveState {
            random: self.random,
            claims: self.claims,
            profile_cycle_counter: self.profile_cycle_counter,
            hit_grace: self.hit_grace,
        }
    }

    pub fn load_state(&mut self, saved: CombatSaveState) {
        self.random = saved.random;
        self.claims = saved.claims;
        self.profile_cycle_counter = saved.profile_cycle_counter;
        self.hit_grace = saved.hit_grace;
    }

    pub fn set_source_claim_limit(&mut self, limit: usize) {
        self.claims.set_source_limit(limit);
    }

    /// Scene callbacks and combat use the same PC `00453610` stream. The
    /// caller supplies the number of animated objects rendered this frame.
    pub fn consume_scene_animation_words(&mut self, count: usize) {
        for _ in 0..count {
            self.random.next_word();
        }
    }
    pub fn from_pc(
        repository: &AssetRepository,
        root: &Path,
        base_claims: usize,
    ) -> Result<Self, String> {
        Self::from_stage(repository, root, base_claims, &StageId::parse("11")?)
    }

    pub fn from_stage(
        repository: &AssetRepository,
        root: &Path,
        base_claims: usize,
        stage: &StageId,
    ) -> Result<Self, String> {
        Self::from_stage_with_initialized_rng(repository, root, base_claims, stage, None)
    }

    /// A completed world initializer supplies the shared stream after every
    /// object/item draw. The fallback preserves older stage loading paths.
    pub fn from_stage_with_initialized_rng(
        repository: &AssetRepository, root: &Path, base_claims: usize,
        stage: &StageId, post_load_rng: Option<u32>,
    ) -> Result<Self, String> {
        let exe = fighting_force_pc_core::pc_assets::installed_image(root)?;
        let (mvs, _) = repository.read_wad(&stage.level_mvs())?;
        let loaded = MeleeSequences::from_mvs(&exe, &mvs)?;
        let profiles = loaded
            .profiles
            .iter()
            .map(|profile| -> Result<ComboProfile, String> {
                let stages = profile
                    .actions
                    .chunks(3)
                    .map(|words| {
                        let threshold = u32::try_from(words[0])
                            .map_err(|_| "negative melee continuation threshold")?;
                        let next = if words.len() == 3 {
                            Some(ComboMove {
                                action: match words[1] {
                                    0x45 => MeleeAction::Rest,
                                    0xa6 => MeleeAction::Grab,
                                    0..=0xffff =>
                                        MeleeAction::Strike(words[1] as u16),
                                    slot => MeleeAction::Unhandled(slot),
                                },
                                delay: u64::try_from(words[2])
                                    .map_err(|_| "negative melee delay")?,
                            })
                        } else if words.len() == 1 {
                            None
                        } else {
                            return Err("incomplete PC melee stage".into());
                        };
                        Ok(ComboStage {
                            continue_threshold: threshold,
                            next,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                let choices = profile
                    .choices
                    .iter()
                    .map(|word| {
                        let action_word = (word & 0xffff) as usize;
                        if action_word == 0 || (action_word - 1) % 3 != 0 {
                            return Err("PC melee choice is not an action index".into());
                        }
                        Ok(ComboChoice {
                            stage: (action_word - 1) / 3,
                            requires_item: word & 0x8000_0000 != 0,
                            item_classes: (word >> 16) & 0x3fff,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Ok(ComboProfile { choices, stages })
            })
            .collect::<Result<Vec<_>, String>>()?;
        // Recovered ordered loaders include static-object draws as well as
        // pickup headings. Older stage paths retain their item-only fallback
        // until their complete initialization boundaries have been joined.
        let random = if let Some(state) = post_load_rng {
            PcRng::new(state)
        } else {
            let initial_item_draws = stage.initial_item_placements(repository, root)?.len();
            let mut random = PcRng::new(1);
            for _ in 0..initial_item_draws { random.next_word(); }
            random
        };
        Ok(Self {
            profiles,
            random,
            claims: ClaimBudget::new(base_claims),
            profile_cycle_counter: 0,
            hit_grace: PlayerHitGrace::default(),
        })
    }

    /// PC 0042c560 advances the shared profile clock before actor callbacks.
    /// Its 48-count pulse changes each active actor's LEV11.INT selector.
    pub fn begin_enemy_tick(&mut self, tick: u64, recovering_actors: usize) -> bool {
        if (tick + 1) & 0xf == 0 {
            self.profile_cycle_counter += 1;
        }
        let pulse = if self.profile_cycle_counter > 0x30 {
            self.profile_cycle_counter -= 0x30;
            true
        } else {
            false
        };
        // 0042c560 tests the pulse before its actor loop, then adds one
        // for each occupied actor whose +0x77 recovery counter is active.
        self.profile_cycle_counter += recovering_actors as i32;
        pulse
    }

    pub fn claim_capacity(&self) -> usize {
        self.claims.capacity()
    }

    /// Current source00435270 crowd counters for dedicated actor controllers.
    pub(crate) fn defense_budget(&self) -> Result<(i32, i32, i32), String> {
        Ok((i32::from(self.claims.active_attacks),
            i32::try_from(self.claims.base_capacity).map_err(|_| "claim base exceeds source integer")?,
            i32::try_from(self.claims.capacity).map_err(|_| "claim capacity exceeds source integer")?))
    }

    pub fn attack_started(&mut self, tick: u64) {
        self.claims.attack_started(tick);
    }

    pub fn finish_enemy_tick(&mut self, tick: u64) {
        self.claims.finish_tick(tick);
    }

    /// PC 00434990 advances the shared profile clock while a living suit
    /// remains in a strong fall reaction. The next dispatcher pass tests it.
    pub fn strong_fall_callback(&mut self) {
        self.profile_cycle_counter += 1;
    }
    ///42C560 adds this at each live slot turn BEFORE its controller.
    pub(crate) fn record_recovering_actor(&mut self){self.profile_cycle_counter+=1;}
    pub(crate) fn profile_cycle_counter(&self)->i32{self.profile_cycle_counter}
    ///432680 fresh stage/attempt reset; snapshot restore deliberately does not call this.
    pub(crate) fn reset_source_controller_clock(&mut self) {
        self.profile_cycle_counter = 0;
        self.hit_grace = PlayerHitGrace::default();
    }

    pub fn choose(
        &mut self,
        profile_index: usize,
        state: &mut ComboState,
        tick: u64,
        target_allows_melee: bool,
        item_mask: Option<u32>,
    ) -> Result<Option<MeleeAction>, String> {
        self.choose_with_grab(profile_index, state, tick, target_allows_melee, item_mask,
            || Err("enemy grab needs its paired actor adapter".into()))
    }

    pub fn choose_with_grab(
        &mut self,
        profile_index: usize,
        state: &mut ComboState,
        tick: u64,
        target_allows_melee: bool,
        item_mask: Option<u32>,
        mut try_grab: impl FnMut() -> Result<bool, String>,
    ) -> Result<Option<MeleeAction>, String> {
        if !target_allows_melee || tick < state.ready_at {
            return Ok(None);
        }
        let profile = self
            .profiles
            .get(profile_index)
            .ok_or("enemy melee profile outside MVS")?;
        let current = profile
            .stages
            .get(state.cursor)
            .ok_or("enemy melee cursor outside profile")?;
        let first = self.random.next_word();
        let selected = if first & 3 < current.continue_threshold {
            state.cursor
        } else {
            let usable = |choice: &ComboChoice| {
                if choice.requires_item {
                    item_mask.is_some_and(|mask| mask & choice.item_classes != 0)
                } else {
                    item_mask.is_none()
                }
            };
            if !profile.choices.iter().any(usable) {
                return Err("enemy has no usable melee choice for held item".into());
            }
            loop {
                let word = self.random.next_word();
                let choice = &profile.choices[word as usize % profile.choices.len()];
                if usable(choice) {
                    // 0042abfe..0042ac2b rejects an invalid random GRAB1
                    // in this callback, without consuming its delay/cursor.
                    if profile.stages[choice.stage].next.is_some_and(|entry|
                        entry.action == MeleeAction::Grab) && !try_grab()? {
                        continue;
                    }
                    break choice.stage;
                }
            }
        };
        let chosen = profile
            .stages
            .get(selected)
            .and_then(|stage| stage.next)
            .ok_or("enemy melee choice has no action")?;
        state.cursor = selected + 1;
        state.ready_at = tick.saturating_add(chosen.delay);
        info!(
            "suit melee choice at tick {tick}: profile={profile_index} cursor={} entry_word={first} action={:?} ready_at={}",
            state.cursor, chosen.action, state.ready_at
        );
        Ok(Some(chosen.action))
    }

    /// PC 0044e970 and 00433780 consume this shared word at an ADT step event.
    pub fn step_sound_word(&mut self) -> u32 {
        self.random.next_word()
    }

    /// The suit defense gate at PC 00435270 shares the stage RNG stream.
    pub fn attack_chance_word(&mut self) -> u32 {
        self.random.next_word()
    }

    pub fn attack_variant_word(&mut self) -> u32 {
        self.random.next_word()
    }

    /// Impact feedback and reaction choices use the same PC stage stream as
    /// combat and footsteps. The effect subsystem owns when it draws.
    pub fn shared_random_word(&mut self) -> u32 {
        self.random.next_word()
    }

    ///Commit the already-consumed map factory stream at the content boundary.
    pub(crate) fn commit_map_rng(&mut self, state: u32) { self.random = PcRng::new(state); }

    pub fn rng_state(&self) -> u32 {
        self.random.state()
    }

    /// 00438ef0 -> 00408d10 draws the death voice during the actor callback.
    /// Fixed-ID types consume volume and pitch; other types consume a
    /// variant between them. Type 23 (security) takes the fallback branch.
    pub fn actor_death_sound(&mut self, kind: i16) -> CombatSoundRequest {
        let volume = self.random.next_word();
        let id = match kind {
            0 => 0x2b,
            1 => 0x46,
            2 => 0x53,
            3 => 0x69,
            0x0c | 0x1d | 0x1e | 0x26 => 0x0e,
            0x30 => 0xc2,
            0x31 | 0x32 | 0x0e => 0xaf,
            0x20 => 0xa1,
            _ => 0x0c + (self.random.next_word() & 1),
        };
        let pitch = self.random.next_word();
        CombatSoundRequest {
            id,
            volume: if matches!(kind, 0x31 | 0x32 | 0x20 | 0x0e) {
                0xff
            } else {
                0xc0 - (volume & 0x3f)
            },
            pitch: if kind == 0x0e { 0x1640 } else { 0x1740 } + (pitch & 0xff),
        }
    }
}





impl CombatSaveState {pub(crate) fn rng_state(&self)->u32{self.random.state()}}

#[path = "enemy_combat_checkpoint.rs"]
mod checkpoint;
