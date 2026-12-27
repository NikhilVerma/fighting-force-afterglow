//! Connected first-level stage state translated from the PC scheduler,
//! actor/item allocators, death bookkeeping, and wave callback.
//!
//! The caller owns player updates, animation callbacks, sound, and input.
//! The PC frame invokes enemy callbacks before the stage camera callback and
//! scheduler; a corpse freed by its callback is reusable by that scheduler
//! in the same frame. The caller supplies animation tables and item-use bytes.

use crate::pc_actor_spawn::{character_type, finish_first_wave_slots, ACTOR_BYTES, ENEMY_SLOTS};
use crate::pc_corpse_lifecycle::{tick_corpse, CorpseEvents, CorpseGlobals, CorpseState};
use crate::pc_enemy_death::{enter_death, ActorDeathState, DeathBookkeeping, DeathEvent};
use crate::pc_level_data::pe_offset;
use crate::pc_spawn_item::{load_profile_masks, ItemPool};
use crate::pc_stage_control::{tick_stage11, ScriptState, ScriptStep, STAGE11_SCRIPT_VA};
use crate::pc_stage_progression::{update_stage11_wave, StageItem, StageObject, StagePlayers, WaveState};

pub const ACTOR_SLOTS: usize = 8;
const STAGE11_END_VA: u32 = 0x0046_3abe;

/// Values produced by the PC stage loader and player initialization. Keeping
/// them explicit prevents an empty item pool or actor array from becoming an
/// assumed first-level startup state.
pub struct StageInitialState {
    pub script_state: ScriptState,
    pub actors: [[u8; ACTOR_BYTES]; ACTOR_SLOTS],
    pub items: ItemPool,
    pub objects: [StageObject; 64],
    /// None until the PC object callback installs 00c6f984.
    pub map_control: Option<i16>,
    pub player_scores: [i32; 2],
}

pub struct StageRuntime<'a> {
    exe: &'a [u8],
    lev_int: &'a [u8],
    pub profile_masks: Vec<u32>,
    script: Vec<i16>,
    pub state: ScriptState,
    pub actors: [[u8; ACTOR_BYTES]; ACTOR_SLOTS],
    pub items: ItemPool,
    pub objects: [StageObject; 64],
    pub map_control: Option<i16>,
    pub player_scores: [i32; 2],
}

impl<'a> StageRuntime<'a> {
    pub fn profile_masks(&self) -> &[u32] {
        &self.profile_masks
    }

    pub fn new(
        exe: &'a [u8],
        lev_int: &'a [u8],
        mvs: &[u8],
        initial: StageInitialState,
    ) -> Result<Self, String> {
        let start = pe_offset(exe, STAGE11_SCRIPT_VA)?;
        let bytes = (STAGE11_END_VA - STAGE11_SCRIPT_VA + 2) as usize;
        let source = exe
            .get(start..start + bytes)
            .ok_or("short PC first-level script")?;
        let script: Vec<i16> = source
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        if script.last() != Some(&-1) {
            return Err("PC first-level script terminator missing".into());
        }
        let profile_masks = load_profile_masks(exe, mvs)?;
        Ok(Self {
            exe,
            lev_int,
            profile_masks,
            script,
            state: initial.script_state,
            actors: initial.actors,
            items: initial.items,
            objects: initial.objects,
            map_control: initial.map_control,
            player_scores: initial.player_scores,
        })
    }

    pub fn live_enemy_count(&self) -> i32 {
        self.actors[2..]
            .iter()
            .filter(|actor| {
                let kind = character_type(actor);
                kind != -1 && kind != 0x33 && i16::from_le_bytes([actor[0x42], actor[0x43]]) > 0
            })
            .count() as i32
    }

    /// One original `0042cce0` call. Animation tables and use-count bytes
    /// are supplied from the caller's PC-loaded runtime resource tables.
    pub fn tick_scheduler<A, C>(
        &mut self,
        animation_table: A,
        item_default_count: C,
        player_count: i32,
    ) -> Result<ScriptStep, String>
    where
        A: Fn(i16) -> u32,
        C: Fn(i16) -> i8,
    {
        let live = self.live_enemy_count();
        let step = tick_stage11(&mut self.state, &self.script, live)?;
        if let ScriptStep::Spawn(request) = step {
            let enemies: &mut [[u8; ACTOR_BYTES]; ENEMY_SLOTS] = (&mut self.actors[2..])
                .try_into()
                .map_err(|_| "wrong PC enemy array length")?;
            let table = animation_table(request.actor_type);
            let actor_index =
                if request.post_allocation[3] == -1 && request.post_allocation[4] == -1 {
                    crate::pc_stage_spawn::spawn_item_free(
                        self.exe,
                        self.lev_int,
                        enemies,
                        request,
                        player_count,
                        table,
                    )?
                    .allocation
                    .actor_index
                } else {
                    let counts = [
                        item_default_count(request.post_allocation[3]),
                        item_default_count(request.post_allocation[4]),
                    ];
                    crate::pc_stage_spawn_items::spawn_item_bearing(
                        self.exe,
                        self.lev_int,
                        &self.profile_masks,
                        enemies,
                        &mut self.items,
                        request,
                        player_count,
                        table,
                        counts,
                    )?
                    .allocation
                    .actor_index
                };
            if matches!(request.actor_type, 5..=7 | 31) {
                finish_first_wave_slots(self.exe, &mut self.actors[actor_index])?;
            }
            crate::pc_stage_actor_color::apply_spawn_rgb(
                &mut self.actors[actor_index],
                crate::pc_stage_actor_color::initial_rgb_for_stage_variant(self.state.stage_index),
            );
        }
        Ok(step)
    }

    /// Original `00438ef0` bookkeeping. External inventory/score calls are
    /// returned as events for their owning subsystems.
    pub fn enter_enemy_death(
        &mut self,
        slot: usize,
        score_value: i32,
    ) -> Result<Vec<DeathEvent>, String> {
        if !(2..ACTOR_SLOTS).contains(&slot) {
            return Err("enemy slot outside PC active array".into());
        }
        let mut death = DeathBookkeeping::default();
        death.remaining_enemies = self.state.remaining_enemies;
        death.player_scores = self.player_scores;
        for (index, actor) in self.actors.iter().enumerate() {
            death.actors[index] = ActorDeathState {
                health: i16::from_le_bytes([actor[0x42], actor[0x43]]),
                death_ticks: actor[0x77] as i8,
                carried_actor: actor[0x78] as i8,
                carrying_actor: actor[0x7a] as i8,
                action_7d: actor[0x7d] as i8,
                action_7e: actor[0x7e] as i8,
                score_owner: actor[0x81] as i8,
                character_type: character_type(actor),
            };
        }
        let events = enter_death(&mut death, slot, score_value).map_err(str::to_owned)?;
        self.state.remaining_enemies = death.remaining_enemies;
        self.player_scores = death.player_scores;
        for (actor, row) in self.actors.iter_mut().zip(death.actors) {
            actor[0x42..0x44].copy_from_slice(&row.health.to_le_bytes());
            actor[0x77] = row.death_ticks as u8;
            actor[0x78] = row.carried_actor as u8;
            actor[0x7a] = row.carrying_actor as u8;
            actor[0x7d] = row.action_7d as u8;
            actor[0x7e] = row.action_7e as u8;
        }
        Ok(events)
    }

    /// One dead enemy callback after death entry. The caller decides whether
    /// this actor's PC callback is `00433780`, and consumes drop/animation
    /// events with the corresponding subsystems.
    pub fn tick_corpse(
        &mut self,
        slot: usize,
        globals: &mut CorpseGlobals,
        random_value: i32,
    ) -> Result<CorpseEvents, String> {
        if !(2..ACTOR_SLOTS).contains(&slot) {
            return Err("corpse slot outside PC enemy array".into());
        }
        let actor = &mut self.actors[slot];
        if character_type(actor) == -1 || actor[0x77] == 0 {
            return Ok(CorpseEvents::default());
        }
        let mut corpse = CorpseState {
            first_word: i32::from_le_bytes(actor[0..4].try_into().unwrap()),
            character_type: character_type(actor),
            death_ticks: actor[0x77] as i8,
            animation_flags: u32::from_le_bytes(actor[0x1c..0x20].try_into().unwrap()),
            animation_frame: i16::from_le_bytes(actor[0x54..0x56].try_into().unwrap()),
        };
        let events = tick_corpse(&mut corpse, globals, random_value);
        actor[0..4].copy_from_slice(&corpse.first_word.to_le_bytes());
        actor[0x34..0x36].copy_from_slice(&corpse.character_type.to_le_bytes());
        actor[0x77] = corpse.death_ticks as u8;
        actor[0x54..0x56].copy_from_slice(&corpse.animation_frame.to_le_bytes());
        Ok(events)
    }

    /// Stage-zero wave transition from original `00407aa0`.
    pub fn update_wave(&mut self, players: StagePlayers) -> Result<bool, String> {
        if self.state.stage_state == 1
            && self.state.wave_lock == 1
            && players.crossed_wave_gate()
            && self.map_control.is_none()
        {
            return Err("PC wave gate reached before 00c6f984 map control was installed".into());
        }
        let mut wave = WaveState {
            stage_state: self.state.stage_state,
            lock: self.state.wave_lock,
            map_control: self.map_control.unwrap_or_default(),
        };
        // 00407aa0 walks the 64 rows at 00c70620 (the item pool), not the
        // 36-byte stage object array. It writes only each pruned item's ID.
        let mut item_view = std::array::from_fn(|slot| {
            let row = &self.items.records[slot];
            StageItem {
                id: i32::from_le_bytes(row[0..4].try_into().unwrap()),
                z_fixed: i32::from_le_bytes(row[12..16].try_into().unwrap()),
            }
        });
        let changed = update_stage11_wave(&mut wave, players, &mut item_view);
        if changed {
            for (item, row) in self.items.records.iter_mut().zip(item_view.iter()) {
                item[0..4].copy_from_slice(&row.id.to_le_bytes());
            }
        }
        self.state.stage_state = wave.stage_state;
        self.state.wave_lock = wave.lock;
        if self.map_control.is_some() {
            self.map_control = Some(wave.map_control);
        }
        Ok(changed)
    }
}
