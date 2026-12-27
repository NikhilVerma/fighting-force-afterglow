//! Converts PC stage records into game content. Executable layouts end here.
use super::damage::FighterStats;
use super::enemy_reaction::EnemyReactionClip;
use super::game::world_items::{GroundItemSpawn, PLAYER_PICKUP_CLIPS};
use super::hit_reaction::ReactionClip;
use super::object_contact::ContactShape;
use super::world_collision::FixedPoint;
use crate::stage_catalog::StageId;
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_actor_animation, pc_asset_repository::AssetRepository, pc_assets, pc_level_data, pc_menu_actor_init,
    pc_enemy_attack, pc_melee_sequence::MeleeSequences, pc_object_collision, pc_rng::PcRng,
    pc_spawn_item, pc_stage_initial_state, pc_vehicle_contact,
};
use std::{collections::{HashMap, HashSet}, path::Path};

/// World units are metres. PC stage coordinates use 256 units per metre here.
const WORLD_SCALE: f32 = 1.0 / 256.0;

/// PC 0044e970's equipped Hawk melee chain, bound to the supplied HAWK.ADT.
pub const HELD_MELEE_CLIPS: [(&str, u16); 5] = [
    ("BAT1", 0x23), ("BAT2", 0x25), ("BAT3", 0x26),
    ("KNIFE2", 0x2b), ("KNIFE3", 0x2c),
];

///One content identity for an eventual coherent art/stats/profile installation.
///Normal gameplay remains Hawk until all selected-action capabilities are joined.
#[derive(Resource,Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct SelectedPlayer(pub fighting_force_pc_core::pc_player_character::PcPlayerCharacter);

#[derive(Resource, Clone, Debug)]
pub struct MotionProfile {
    player_actions: std::sync::Arc<HashMap<String,PlayerActionData>>,
    player_character: fighting_force_pc_core::pc_player_character::PcPlayerCharacter,
    player_action_names: HashMap<String,String>,
    /// Loaded actors select their own source animation-table profile.
    enemy_profiles: HashMap<CharacterId, std::sync::Arc<MotionProfile>>,
    /// PC 00431ad0 bindings for this enemy ADT, including absent slots.
    loaded_enemy_slots: HashSet<u16>,
    /// Stage/script selected actions outside the melee and navigation tables.
    startup_actions: HashMap<u16, StartupActionClip>,
    loaded_player_slots: HashSet<u16>,
    pub player_stand_steps: Vec<RootStep>,
    player_held_stand_steps: HashMap<&'static str, Vec<RootStep>>,
    pub walk_steps: Vec<RootStep>,
    pub run_steps: Vec<RootStep>,
    pub turn_steps: Vec<RootStep>,
    pub turn_entry: RootStep,
    pub jump_steps: Vec<RootStep>,
    pub jump_entry: RootStep,
    pub wrench_steps: Vec<RootStep>,
    pub wrench_entry: RootStep,
    pub jump_kick_steps: Vec<RootStep>,
    pub jump_kick_entry: RootStep,
    pub jump_kick_contacts: Vec<(u16, u8)>,
    /// PC RUN attacks: slot 0x42 JUMPS2 and slot 0x43 SLIDE1.
    pub running_attacks: HashMap<&'static str, PlayerAttackMotion>,
    pub special_attack: PlayerAttackMotion,
    pub held_strikes: HashMap<&'static str, PlayerAttackMotion>,
    pub backfist_attacks: HashMap<&'static str, PlayerAttackMotion>,
    pub punch_steps: Vec<RootStep>,
    pub punch2_steps: Vec<RootStep>,
    pub punch3_steps: Vec<RootStep>,
    pub punch2_entry: RootStep,
    pub punch3_entry: RootStep,
    pub kick_steps: Vec<RootStep>,
    pub kick_entry: RootStep,
    pub kick2_steps: Vec<RootStep>,
    pub kick2_entry: RootStep,
    pub low_kick_steps: Vec<RootStep>,
    pub low_kick_entry: RootStep,
    pub low_kick_contacts: Vec<(u16, u8)>,
    pub grab_steps: Vec<RootStep>,
    pub grab_entry: RootStep,
    ///Legacy Hawk compatibility storage. Absence is authoritative in
    ///has_player_slot/head_motion; callers must never select unbound22.
    pub head_steps: Vec<RootStep>,
    pub head_contacts: Vec<(u16, u8)>,
    pub head_entry: RootStep,
    /// PC slot 0xb3 from HAWK.ADT. Its paired target uses the actor's own ADT.
    pub throw_steps: Vec<RootStep>,
    pub throw_entry: RootStep,
    pub pickup_steps: HashMap<&'static str, Vec<RootStep>>,
    pub pickup_entries: HashMap<&'static str, RootStep>,
    pub drink_steps: Vec<RootStep>,
    pub drink_entry: RootStep,
    pub bat_steps: Vec<RootStep>,
    pub bat_entry: RootStep,
    held_melee_steps: HashMap<&'static str, Vec<RootStep>>,
    held_melee_entries: HashMap<&'static str, RootStep>,
    pub shoot_steps: Vec<RootStep>,
    pub shoot_entry: RootStep,
    pub held_shoot_steps: HashMap<&'static str, Vec<RootStep>>,
    pub held_shoot_entries: HashMap<&'static str, RootStep>,
    pub rocket_steps: Vec<RootStep>,
    pub rocket_entry: RootStep,
    /// PC slots 0x9f/0xa0 and 0xa1/0xa2: right-hand item throw and follow-up.
    pub held_throw_steps: HashMap<&'static str, Vec<RootStep>>,
    pub held_throw_entries: HashMap<&'static str, RootStep>,
    pub reaction_steps: [Vec<RootStep>; 12],
    pub reaction_entries: [RootStep; 12],
    pub enemy_reaction_steps: [Option<Vec<RootStep>>; EnemyReactionClip::ALL.len()],
    pub enemy_reaction_entries: [Option<RootStep>; EnemyReactionClip::ALL.len()],
    enemy_reaction_names: [Option<String>; EnemyReactionClip::ALL.len()],
    enemy_reaction_events: [Option<Vec<u16>>; EnemyReactionClip::ALL.len()],
    pub player_contacts: [Vec<(u16, u8)>; 6],
    pub suit_birth_frames: Option<u16>,
    pub suit_stand_steps: Vec<RootStep>,
    pub suit_idle_variants: HashMap<&'static str, Vec<RootStep>>,
    pub suit_run_steps: Vec<RootStep>,
    pub suit_run_entry: RootStep,
    pub suit_walk_steps: Vec<RootStep>,
    pub suit_walk_entry: RootStep,
    pub suit_step_left: Vec<RootStep>,
    pub suit_step_right: Vec<RootStep>,
    pub suit_step_back: Vec<RootStep>,
    pub suit_step_left_entry: RootStep,
    pub suit_step_right_entry: RootStep,
    pub suit_step_back_entry: RootStep,
    pub suit_block_in: Vec<RootStep>,
    pub suit_block_hit: Vec<RootStep>,
    pub suit_block_hold: Vec<RootStep>,
    pub suit_block_out: Vec<RootStep>,
    pub suit_block_in_entry: RootStep,
    pub suit_block_hit_entry: RootStep,
    pub suit_block_hold_entry: RootStep,
    pub suit_block_out_entry: RootStep,
    pub suit_counter_attack: Vec<RootStep>,
    pub suit_counter_attack_entry: RootStep,
    pub suit_counter_contacts: Vec<(u16, u8)>,
    pub suit_counter_grab: Vec<RootStep>,
    pub suit_counter_grab_entry: RootStep,
    pub suit_counter_grab_contacts: Vec<(u16, u8)>,
    pub suit_counter_kick: Vec<RootStep>,
    pub suit_counter_kick_entry: RootStep,
    pub suit_counter_kick_contacts: Vec<(u16, u8)>,
    pub suit_gun_in: Option<Vec<RootStep>>,
    pub suit_gun_in_entry: Option<RootStep>,
    pub suit_shoot: Option<Vec<RootStep>>,
    pub suit_shoot_entry: Option<RootStep>,
    pub suit_throw_empty: Option<Vec<RootStep>>,
    pub suit_throw_empty_entry: Option<RootStep>,
    pub suit_throw_followup: Option<Vec<RootStep>>,
    pub suit_throw_followup_entry: Option<RootStep>,
    /// PC slot 0xbb where the loaded enemy ADT binds THROWN9.
    pub suit_thrown_steps: Option<Vec<RootStep>>,
    pub suit_thrown_entry: Option<RootStep>,
    pub suit_overhead_thrown_steps: Option<Vec<RootStep>>,
    pub suit_overhead_thrown_entry: Option<RootStep>,
    pub suit_strikes: HashMap<u16, SuitStrike>,
    /// PC 00420110 pickup callbacks bind these source slots to enemy ADT clips.
    suit_pickups: HashMap<u16, EnemyPickupClip>,
    suit_weapon_shots: HashMap<u16, EnemyPickupClip>,
    player_attack_categories: HashMap<String, u8>,
    player_attack_strengths: HashMap<String, i32>,
    enemy_target_categories: HashMap<String, u8>,
    player_events: HashMap<&'static str, Vec<u16>>,
    suit_events: HashMap<String, Vec<u16>>,
}

#[derive(Clone,Debug)]
struct PlayerActionData{motion:PlayerAttackMotion,events:Vec<u16>,slots:Vec<u16>}
#[derive(Clone, Debug)]
pub struct PlayerAttackMotion {
    pub steps: Vec<RootStep>,
    pub entry: RootStep,
    pub contacts: Vec<(u16, u8)>,
}

#[derive(Clone, Debug)]
pub struct SuitStrike {
    pub clip: String,
    pub steps: Vec<RootStep>,
    pub entry: RootStep,
    /// ADT event frame and the joint selected by its event bit.
    pub contacts: Vec<(u16, u8)>,
}

#[derive(Clone, Debug)]
pub struct EnemyPickupClip {
    pub name: String,
    pub steps: Vec<RootStep>,
    pub entry: RootStep,
}

#[derive(Clone, Copy, Debug)]
pub struct RootStep {
    pub lateral: i32,
    pub forward: i32,
}

#[derive(Clone, Debug)]
pub struct StartupActionClip {
    pub name: String,
    pub steps: Vec<RootStep>,
    pub vertical_roots: Vec<i32>,
    pub events: Vec<u16>,
    pub entry: RootStep,
    pub entry_vertical_root: i32,
}

impl RootStep {
    pub const ZERO: Self = Self {
        lateral: 0,
        forward: 0,
    };
}

impl MotionProfile {
    /// Name from the actual selected bank's resolved PC action bindings.
    pub fn bound_player_action_name(&self,slot:u16)->Option<&str>{
        self.player_actions.iter().find_map(|(name,data)|data.slots.contains(&slot).then_some(name.as_str()))
    }
    pub fn bound_player_motion(&self,name:&str)->Option<&PlayerAttackMotion>{
        let name=self.player_clip_name(name).unwrap_or(name);
        self.player_actions.get(name).map(|a|&a.motion)
    }

    ///44F4CC..44F550: entry roots and next-frame cursor after an accepted
    ///ordinary WALK/RUN selection. Only idle->WALK for kinds0/2 decodes12.
    pub fn player_locomotion_entry(&self,running:bool,from_idle:bool,retained:RootStep)
        ->Result<(usize,RootStep),String>{
        let action=self.bound_player_motion(if running{"RUN"}else{"WALK"})
            .ok_or("selected locomotion action is not bound")?;
        let decoded=if !running&&from_idle{
            fighting_force_pc_core::pc_player_animation_choice::idle_walk_predecode_count(self.player_character.index()as i16)
        }else{0};
        let previous=if decoded==0{RootStep{lateral:retained.lateral,forward:action.entry.forward}}
            else{*action.steps.get(decoded-1).ok_or("selected walk predecode exceeds actual clip")?};
        Ok((decoded,previous))
    }

    pub fn player_character(&self)->fighting_force_pc_core::pc_player_character::PcPlayerCharacter{self.player_character}
    ///Actual bank name for a logical source action, including HIT1A->HIT1 aliases.
    pub fn player_clip_name(&self,name:&str)->Option<&str>{self.player_action_names.get(name).map(String::as_str)}

    pub fn head_motion(&self)->Option<PlayerAttackMotion>{
        self.has_player_slot(0x22).then(||PlayerAttackMotion{steps:self.head_steps.clone(),entry:self.head_entry,contacts:self.head_contacts.clone()})
    }
    pub fn startup_action(&self, slot: u16) -> Option<&StartupActionClip> {
        self.startup_actions.get(&slot)
    }
    pub fn enemy_weapon_shot(&self, slot: u16) -> Option<&EnemyPickupClip> { self.suit_weapon_shots.get(&slot) }

    pub fn enemy_pickup(&self, slot: u16) -> Option<&EnemyPickupClip> {
        self.suit_pickups.get(&slot)
    }

    pub fn has_enemy_slot(&self, slot: u16) -> bool {
        self.loaded_enemy_slots.contains(&slot)
    }

    pub fn suit_action_name(&self, slot: u16) -> Option<&str> {
        self.suit_strikes.get(&slot).map(|action| action.clip.as_str())
    }

    pub fn has_player_slot(&self, slot: u16) -> bool {
        self.loaded_player_slots.contains(&slot)
    }

    pub fn equipped_idle_steps(&self,equipment:&super::game::world_items::PlayerEquipment,
        items:&super::game::world_items::WorldItems)->Result<&[RootStep],String>{
        let action=equipment.idle_action(items,self)?;
        self.bound_player_motion(action.clip).map(|a|a.steps.as_slice())
            .ok_or_else(||format!("selected equipment idle{} has no decoded roots",action.clip))
    }
    pub fn player_idle_steps(&self, clip: &str) -> &[RootStep] {
        if clip == "STBY1" {
            &self.player_stand_steps
        } else {
            self.player_held_stand_steps
                .get(clip)
                .expect("equipped PC idle clip must be loaded")
        }
    }

    pub fn for_enemy(&self, character: CharacterId) -> &Self {
        self.enemy_profiles.get(&character).map(std::sync::Arc::as_ref)
            .unwrap_or(self)
    }

    pub fn player_punch_steps(&self, clip: &str) -> &[RootStep] {
        match clip {
            "PUNCH2" => &self.punch2_steps,
            "PUNCH3" => &self.punch3_steps,
            _ => &self.punch_steps,
        }
    }

    pub fn player_punch_entry(&self, clip: &str) -> RootStep {
        match clip {
            "PUNCH2" => self.punch2_entry,
            "PUNCH3" => self.punch3_entry,
            _ => RootStep::ZERO,
        }
    }

    pub fn player_combo_steps(&self, clip: &str) -> &[RootStep] {
        if clip == "KICK2" { &self.kick2_steps } else { self.player_punch_steps(clip) }
    }

    pub fn player_combo_entry(&self, clip: &str) -> RootStep {
        if clip == "KICK2" { self.kick2_entry } else { self.player_punch_entry(clip) }
    }

    pub fn pickup_steps(&self, clip: &str) -> Option<&[RootStep]> {
        self.pickup_steps.get(clip).map(Vec::as_slice)
    }

    pub fn pickup_entry(&self, clip: &str) -> RootStep {
        self.pickup_entries
            .get(clip)
            .copied()
            .unwrap_or(RootStep::ZERO)
    }

    pub fn held_throw_steps(&self, clip: &str) -> Option<&[RootStep]> {
        self.held_throw_steps.get(clip).map(Vec::as_slice)
    }

    pub fn held_shoot_steps(&self, clip: &str) -> &[RootStep] {
        self.held_shoot_steps.get(clip).expect("loaded PC left-hand shooting clip")
    }

    pub fn held_melee_steps(&self, clip: &str) -> &[RootStep] {
        self.held_melee_steps.get(clip).expect("loaded PC held-melee clip")
    }

    pub fn held_melee_entry(&self, clip: &str) -> RootStep {
        *self.held_melee_entries.get(clip).expect("loaded PC held-melee entry")
    }

    pub fn held_shoot_entry(&self, clip: &str) -> RootStep {
        *self.held_shoot_entries.get(clip).expect("loaded PC left-hand shooting entry")
    }

    pub fn held_throw_entry(&self, clip: &str) -> RootStep {
        self.held_throw_entries.get(clip).copied().unwrap_or(RootStep::ZERO)
    }

    pub fn reaction_steps(&self, clip: ReactionClip) -> &[RootStep] {
        &self.reaction_steps[clip.index()]
    }

    pub fn reaction_entry(&self, clip: ReactionClip) -> RootStep {
        self.reaction_entries[clip.index()]
    }

    pub fn enemy_reaction_steps(&self, clip: EnemyReactionClip) -> Option<&[RootStep]> {
        self.enemy_reaction_steps[clip.index()].as_deref()
    }

    pub fn enemy_reaction_entry(&self, clip: EnemyReactionClip) -> Option<RootStep> {
        self.enemy_reaction_entries[clip.index()]
    }

    pub fn enemy_reaction_name(&self, clip: EnemyReactionClip) -> Option<&str> {
        self.enemy_reaction_names[clip.index()].as_deref()
    }

    pub fn enemy_reaction_event(&self, clip: EnemyReactionClip, frame: usize) -> u16 {
        self.enemy_reaction_events[clip.index()].as_ref()
            .and_then(|events| events.get(frame % events.len()))
            .copied().unwrap_or(0)
    }

    pub fn enemy_reaction_event_once(&self, clip: EnemyReactionClip, frame: usize) -> u16 {
        self.enemy_reaction_events[clip.index()].as_ref()
            .and_then(|events| events.get(frame))
            .copied().unwrap_or(0)
    }

    pub fn player_event(&self, clip: &str, frame: usize) -> u16 {
        self.player_events
            .get(clip)
            .or_else(||if self.player_character!=fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Hawk{self.player_actions.get(clip).map(|a|&a.events)}else{None})
            .and_then(|events| events.get(frame % events.len()))
            .copied()
            .unwrap_or(0)
    }

    pub fn player_attack_strength(&self, clip: &str) -> Option<i32> {
        self.player_attack_strengths.get(clip).copied()
    }

    pub fn player_attack_category(&self, clip: &str) -> u8 {
        self.player_attack_categories.get(clip).copied().unwrap_or(0)
    }

    pub fn enemy_target_category(&self, clip: &str) -> u8 {
        self.enemy_target_categories.get(clip).copied().unwrap_or(0)
    }

    pub fn suit_event(&self, clip: &str, frame: usize) -> u16 {
        self.suit_events
            .get(clip)
            .and_then(|events| events.get(frame % events.len()))
            .copied()
            .unwrap_or(0)
    }

    /// Death clips hold their final pose; they do not repeat event flags.
    pub fn suit_event_once(&self, clip: &str, frame: usize) -> u16 {
        self.suit_events
            .get(clip)
            .and_then(|events| events.get(frame))
            .copied()
            .unwrap_or(0)
    }

    pub fn from_pc(repository: &AssetRepository, exe: &[u8]) -> Result<Self, String> {
        Self::from_stage(repository, &StageId::parse("11")?, exe)
    }

    pub fn from_stage(repository: &AssetRepository, stage: &StageId, exe: &[u8]) -> Result<Self, String> {
        Self::from_stage_for_player(repository,stage,exe,fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Hawk)
    }

    ///Explicit content identity. Default/research callers retain Hawk through from_stage.
    pub fn from_stage_for_player(repository:&AssetRepository,stage:&StageId,exe:&[u8],player:fighting_force_pc_core::pc_player_character::PcPlayerCharacter)->Result<Self,String>{
        let names=player.resources();
        let ach=repository.read_record(names.wad_name,names.ach_name)?;
        let bones=u32::from_le_bytes(ach.region.get(24..28).ok_or("short selected player ACH")?.try_into().unwrap())as usize;
        let adt=repository.read_record(names.wad_name,names.adt_name)?;
        let player_clips=pc_assets::animation_clips_region(&adt.region,adt.declared_len,bones)?;
        let selected_bindings=fighting_force_pc_core::pc_actor_animation::bind_pc_slots(exe,&player_clips)?;
        let player_actions=std::sync::Arc::new(player_clips.iter().enumerate().map(|(index,clip)|{
            let steps=clip.frames.iter().map(|f|RootStep{lateral:f.root[1]>>15,forward:f.root[2]>>15}).collect();
            let contacts=clip.frames.iter().enumerate().flat_map(|(i,f)|(1u8..=9).filter_map(move|joint|(f.events&(1u16<<(joint-1))!=0).then_some((i as u16+1,joint)))).collect();
            (clip.name.clone(),PlayerActionData{slots:selected_bindings.iter().filter(|b|b.clip_index==index).map(|b|b.slot).collect(),motion:PlayerAttackMotion{steps,entry:RootStep{lateral:0,forward:clip.selection_preload[1]>>15},contacts},events:clip.frames.iter().map(|f|f.events).collect()})
        }).collect::<HashMap<_,_>>());
        let config = fighting_force_pc_core::pc_campaign_character_registry::StageCharacterConfig::from_stage(stage.as_str())?;
        let actor = match stage.as_str() {
            "15" => 12,
            "22" => 32,
            "42" => 49,
            _ => {
                let male = fighting_force_pc_core::pc_animation_bank_registry::actor_table(5)?;
                config.actors.iter().find(|row|
                    fighting_force_pc_core::pc_animation_bank_registry::actor_table(row.actor_type).ok() == Some(male))
                    .or_else(|| config.actors.first())
                    .ok_or("stage has no character animation profiles")?.actor_type
            }
        };
        let mut ordinary = Self::from_stage_enemy_adt(
            repository,
            stage,
            actor,
            exe,
            player,
            &player_clips,
            &player_actions,
        )?;
        let clips=&player_clips;
        let player_bindings = pc_actor_animation::bind_pc_slots(exe, &clips)?;
        for (name, slot) in HELD_MELEE_CLIPS {
            if !player_bindings.iter().any(|binding|
                binding.slot == slot && clips[binding.clip_index].name == name
            ) {
                return Err(format!("Hawk held-melee {name} is not bound to PC slot {slot:#x}"));
            }
        }
        ordinary.loaded_player_slots = player_bindings.iter().map(|binding| binding.slot).collect();
        for binding in player_bindings {
            let clip = &clips[binding.clip_index];
            let category = ((binding.metadata_flags & 0x78) >> 3) as u8;
            ordinary.player_attack_strengths.insert(clip.name.clone(),i32::from(binding.metadata_flags >> 8));
            if matches!(
                clip.name.as_str(),
                "PUNCH1" | "PUNCH2" | "PUNCH3" | "KICK1" | "KICK2" | "KICK3" | "KICK4" | "JUMPS1" | "JUMPS2" | "SLIDE1" | "GRAB1"
            ) {
                let target_category = pc_enemy_attack::target_category(i32::from(binding.slot));
                if let Some(previous) = ordinary.enemy_target_categories.insert(clip.name.clone(), target_category) {
                    if previous != target_category {
                        return Err(format!("PC {name} target category differs across slots", name = clip.name));
                    }
                }
            }
            if let Some(previous) = ordinary.player_attack_categories.insert(clip.name.clone(), category) {
                if previous != category {
                    return Err(format!("PC {name} attack category differs across slots", name = clip.name));
                }
            }
        }
        // Root motion and event timing depend on the source table, not the
        // displayed outfit. All actors sharing a table share this profile.
        let primary_table = fighting_force_pc_core::pc_animation_bank_registry::actor_table(actor)?;
        let mut profiles = std::collections::BTreeMap::new();
        profiles.insert(primary_table, std::sync::Arc::new(ordinary.clone()));
        for binding in &config.actors {
            let character = CharacterId::from_pc_actor_type(binding.actor_type)
                .ok_or_else(|| format!("actor {} has no native character owner", binding.actor_type))?;
            let table = fighting_force_pc_core::pc_animation_bank_registry::actor_table(binding.actor_type)?;
            if !profiles.contains_key(&table) {
                profiles.insert(table, std::sync::Arc::new(Self::from_stage_enemy_adt(
                    repository, stage, binding.actor_type, exe, player, &player_clips, &player_actions,
                )?));
            }
            ordinary.enemy_profiles.insert(character, std::sync::Arc::clone(&profiles[&table]));
        }
        Ok(ordinary)
    }

    fn from_stage_enemy_adt(
        repository: &AssetRepository,
        stage: &StageId,
        actor_type: u16,
        exe: &[u8],
        player:fighting_force_pc_core::pc_player_character::PcPlayerCharacter,
        clips:&[pc_assets::AnimationClip],
        player_actions:&std::sync::Arc<HashMap<String,PlayerActionData>>,
    ) -> Result<Self, String> {
        //Resolve compatibility names through actual source slots, e.g. Mace
        //HIT1 binds both85/86 instead of Hawk's separate HIT1A/HIT1B clips.
        let player_bindings=pc_actor_animation::bind_pc_slots(exe,clips)?;
        let definitions=pc_actor_animation::slot_definitions(exe)?;
        let find_player_clip=|name:&str|->Option<&pc_assets::AnimationClip>{
            let slot=definitions.iter().find(|d|d.name==name.as_bytes())?.slot;
            let binding=player_bindings.iter().find(|b|b.slot==slot)?;
            clips.get(binding.clip_index)
        };
        let steps = |name: &str| -> Result<Vec<RootStep>, String> {
            let clip = find_player_clip(name)
                .ok_or_else(|| format!("missing Hawk {name} animation"))?;
            Ok(clip
                .frames
                .iter()
                .map(|frame| RootStep {
                    lateral: frame.root[1] >> 15,
                    forward: frame.root[2] >> 15,
                })
                .collect())
        };
        let player_entry = |name: &str| -> Result<RootStep, String> {
            let clip = find_player_clip(name)
                .ok_or_else(|| format!("missing Hawk {name} animation"))?;
            Ok(RootStep {
                lateral: 0,
                forward: clip.selection_preload[1] >> 15,
            })
        };
        let player_contacts = ["PUNCH1", "PUNCH2", "PUNCH3", "KICK1", "GRAB1", "KICK2"]
            .map(|name| -> Result<Vec<(u16, u8)>, String> {
                let clip = find_player_clip(name)
                    .ok_or_else(|| format!("missing Hawk {name} animation"))?;
                Ok(clip
                    .frames
                    .iter()
                    .enumerate()
                    .flat_map(|(index, frame)| {
                        (1u8..=5).filter_map(move |joint| {
                            (frame.events & (1u16 << (joint - 1)) != 0)
                                .then_some((index as u16 + 1, joint))
                        })
                    })
                    .collect())
            })
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|_| "Hawk contact clip count mismatch")?;
        let low_kick_contacts = find_player_clip("KICK3")
            .ok_or("missing Hawk KICK3 animation")?
            .frames
            .iter()
            .enumerate()
            .flat_map(|(index, frame)| {
                (1u8..=5).filter_map(move |joint| {
                    (frame.events & (1u16 << (joint - 1)) != 0)
                        .then_some((index as u16 + 1, joint))
                })
            })
            .collect();
        let jump_kick_contacts = find_player_clip("KICK4")
            .ok_or("missing Hawk KICK4 animation")?
            .frames
            .iter()
            .enumerate()
            .flat_map(|(index, frame)| {
                (1u8..=5).filter_map(move |joint| {
                    (frame.events & (1u16 << (joint - 1)) != 0)
                        .then_some((index as u16 + 1, joint))
                })
            })
            .collect();
        let player_events = [
            "STBY1", "STBY6", "STBY15", "STBY10", "WALK", "WALK2", "WALK3", "WALK4", "WALK5", "RUN", "RUN2", "RUN3", "RUN5", "ROT1", "ROT3", "ROT6", "ROT10", "ROT15", "JUMP1", "KICK4", "JUMPS1", "JUMPS2", "SLIDE1", "WRENCH1", "PUNCH1", "PUNCH2", "PUNCH3", "KICK1", "KICK2", "GRAB1", "HEAD1", "THROW1", "KNEE1", "PUNCH4A", "PUNCH4B", "PUNCH4C", "PUNCH4D", "BAT1", "BAT2", "BAT3", "KNIFE2", "KNIFE3",
            "BFIST1", "BFIST2", "360SPIN", "SHOOT1", "SHOOT2", "SHOOT3", "SHOOT5", "KICK3", "THROW4", "THROW2A", "THROW3A", "THROW5A", "THROW5B", "DRINK", "HIT1A", "HIT1B", "HIT2A", "HIT2B", "FALL1", "FALL2", "GETUP1", "GETUP2",
        ]
        .into_iter()
        .filter(|name|find_player_clip(name).is_some())
        .map(|name| {
            Ok((
                name,
                find_player_clip(name)
                    .ok_or_else(|| format!("missing Hawk {name} animation"))?
                    .frames
                    .iter()
                    .map(|frame| frame.events)
                    .collect(),
            ))
        })
        .collect::<Result<HashMap<_, _>, String>>()?;
        let config = fighting_force_pc_core::pc_campaign_character_registry::StageCharacterConfig::from_stage(stage.as_str())?;
        let model = config.actors.iter().find(|row|row.actor_type == actor_type)
            .ok_or("motion profile actor is not loaded by this stage")?;
        let ach = repository.read_record(&stage.characters_wad(), model.ach_record)?;
        let banks = config.load_animation_banks(repository)?;
        let resolved = fighting_force_pc_core::pc_animation_bank_registry::ColdAnimationBindings::resolve(exe, &banks)?;
        let decoded = resolved.decode_actor(actor_type, &ach.region[..ach.declared_len], &banks)?;
        let mut male_clips = Vec::new();
        let mut enemy_bindings = Vec::new();
        for (slot, clip) in decoded {
            enemy_bindings.push(pc_actor_animation::AnimationBinding {
                slot, metadata_flags: resolved.metadata_flags(slot), clip_index: male_clips.len(),
            });
            male_clips.push(clip);
        }
        let enemy_adt_name = model.ach_record;
        let loaded_enemy_slots: HashSet<u16> = enemy_bindings.iter().map(|binding| binding.slot).collect();
        let enemy_reaction_clip = |slot: u16| -> Option<&pc_assets::AnimationClip> {
            enemy_bindings.iter().find(|binding| binding.slot == slot)
                .map(|binding| male_clips[binding.clip_index].as_ref())
        };
        let startup_actions = [0x10d, 0xef, 0x11a, 0x11b, 0x11c, 0x45, 0x4f, 0x50, 0x51].into_iter().filter_map(|slot| {
            let clip = enemy_reaction_clip(slot)?;
            if clip.frames.is_empty() { return None; }
            Some((slot, StartupActionClip {
                name: clip.name.clone(),
                steps: clip.frames.iter().map(|frame| RootStep {
                    lateral: frame.root[1] >> 15,
                    forward: frame.root[2] >> 15,
                }).collect(),
                vertical_roots: clip.frames.iter().map(|frame| frame.root[0]).collect(),
                events: clip.frames.iter().map(|frame| frame.events).collect(),
                entry: RootStep {
                    lateral: 0,
                    forward: clip.selection_preload[1] >> 15,
                },
                entry_vertical_root: clip.selection_preload[0],
            }))
        }).collect::<HashMap<_, _>>();
        let male_clip = |name: &str| -> Result<&pc_assets::AnimationClip, String> {
            male_clips
                .iter()
                .find(|clip| clip.name == name)
                .map(std::sync::Arc::as_ref)
                .ok_or_else(|| format!("missing {enemy_adt_name} {name} animation"))
        };
        let suit_birth_frames = male_clips.iter().find(|clip| clip.name == "BSBRTH")
            .map(|clip| u16::try_from(clip.frames.len())
                .map_err(|_| format!("{enemy_adt_name} BSBRTH exceeds u16 frames")))
            .transpose()?;
        let male_steps = |name| -> Result<Vec<RootStep>, String> {
            Ok(male_clip(name)?
                .frames
                .iter()
                .map(|frame| RootStep {
                    lateral: frame.root[1] >> 15,
                    forward: frame.root[2] >> 15,
                })
                .collect())
        };
        let step_entry = |name| -> Result<RootStep, String> {
            let clip = male_clip(name)?;
            // PC 00437a60 preloads +0x18 from 004488c0 for clips whose
            // metadata lacks bit 2. Motion uses that root before frame 0 is
            // decoded on the entry tick.
            Ok(RootStep {
                lateral: 0,
                forward: clip.selection_preload[1] >> 15,
            })
        };
        let suit_contacts = |name| -> Result<Vec<(u16, u8)>, String> {
            Ok(male_clip(name)?
                .frames
                .iter()
                .enumerate()
                .flat_map(|(frame, pose)| {
                    (1u8..=9).filter_map(move |joint| {
                        (pose.events & (1u16 << (joint - 1)) != 0)
                            .then_some((frame as u16 + 1, joint))
                    })
                })
                .collect())
        };
        // Capability data: a sparse bank has no sidestep/guard/counter
        // animation. Preserve absence instead of borrowing another actor's.
        let available_steps = |name| -> Result<Vec<RootStep>, String> {
            if male_clips.iter().any(|clip| clip.name == name) { male_steps(name) }
            else { Ok(Vec::new()) }
        };
        let available_entry = |name| -> Result<RootStep, String> {
            if male_clips.iter().any(|clip| clip.name == name) { step_entry(name) }
            else { Ok(RootStep::ZERO) }
        };
        let available_contacts = |name| -> Result<Vec<(u16, u8)>, String> {
            if male_clips.iter().any(|clip| clip.name == name) { suit_contacts(name) }
            else { Ok(Vec::new()) }
        };
        // The executable maps MVS action slots to this ADT's named clips.
        // Keep the source binding, including duplicate names at distinct
        // slots, rather than declaring one set of unarmed actions in Bevy.
        let (mvs, _) = repository.read_wad(&stage.level_mvs())?;
        let melee = MeleeSequences::from_mvs(exe, &mvs)?;
        let action_slots: HashSet<u16> = melee.profiles.iter()
            .flat_map(|profile| profile.actions.chunks(3))
            .filter_map(|triple| triple.get(1).copied())
            .filter_map(|slot| u16::try_from(slot).ok())
            .filter(|slot| *slot != 0x45)
            .collect();
        let suit_strikes = enemy_bindings.iter()
        .filter(|binding| action_slots.contains(&binding.slot)
            || matches!(binding.slot, 0x0a..=0x0d | 0x24 | 0x28 | 0x31 | 0x9f..=0xa2))
        .map(|binding| -> Result<(u16, SuitStrike), String> {
            let name = male_clips[binding.clip_index].name.as_str();
            let contacts = suit_contacts(name)?;
            Ok((
                binding.slot,
                SuitStrike {
                    clip: name.to_owned(),
                    steps: male_steps(name)?,
                    entry: step_entry(name)?,
                    contacts,
                },
            ))
        })
        .collect::<Result<HashMap<_, _>, _>>()?;
        let suit_weapon_shots = enemy_bindings.iter()
            .filter(|binding| matches!(binding.slot, 0xc1 | 0xc3))
            .map(|binding| -> Result<_, String> {
                let name = &male_clips[binding.clip_index].name;
                Ok((binding.slot, EnemyPickupClip { name:name.clone(), steps:male_steps(name)?, entry:step_entry(name)? }))
            }).collect::<Result<HashMap<_,_>,_>>()?;
        let suit_events = male_clips.iter().map(|clip| (
            clip.name.clone(), clip.frames.iter().map(|frame| frame.events).collect(),
        )).collect::<HashMap<String, Vec<u16>>>();
        let suit_pickups = enemy_bindings.iter()
            .filter(|binding| (0x76..=0x7f).contains(&binding.slot)
                || matches!(binding.slot, 0xf7 | 0xf8))
            .map(|binding| -> Result<(u16, EnemyPickupClip), String> {
                let name = male_clips[binding.clip_index].name.as_str();
                Ok((binding.slot, EnemyPickupClip {
                    name: name.to_owned(),
                    steps: male_steps(name)?,
                    entry: step_entry(name)?,
                }))
            })
            .collect::<Result<HashMap<_, _>, _>>()?;
        Ok(Self {
            player_character:player,
            player_actions:std::sync::Arc::clone(player_actions),
            player_action_names:definitions.iter().filter_map(|d|{
                let name=std::str::from_utf8(&d.name).ok()?;
                let clip=find_player_clip(name)?;Some((name.to_owned(),clip.name.clone()))
            }).collect(),
            enemy_profiles: HashMap::new(),
            loaded_enemy_slots: loaded_enemy_slots.clone(),
            startup_actions,
            loaded_player_slots: HashSet::new(),
            player_stand_steps: steps("STBY1")?,
            player_held_stand_steps: ["STBY3", "STBY4", "STBY5", "STBY6", "STBY10", "STBY15"]
                .into_iter().filter(|name|find_player_clip(name).is_some())
                .map(|name| Ok((name, steps(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            walk_steps: steps("WALK")?,
            run_steps: steps("RUN")?,
            turn_steps: steps("ROT1")?,
            turn_entry: player_entry("ROT1")?,
            jump_steps: steps("JUMP1")?,
            jump_entry: player_entry("JUMP1")?,
            wrench_steps: steps("WRENCH1")?,
            wrench_entry: player_entry("WRENCH1")?,
            jump_kick_steps: steps("KICK4")?,
            jump_kick_entry: player_entry("KICK4")?,
            jump_kick_contacts,
            special_attack: {
                let clip=find_player_clip("360SPIN").ok_or("missing Hawk360SPIN")?;
                let contacts=clip.frames.iter().enumerate().flat_map(|(frame,pose)|
                    (1u8..=5).filter_map(move|joint|(pose.events&(1<<(joint-1))!=0).then_some((frame as u16+1,joint)))).collect();
                PlayerAttackMotion{steps:steps("360SPIN")?,entry:player_entry("360SPIN")?,contacts}
            },
            held_strikes: ["THROW1", "KNEE1", "PUNCH4A", "PUNCH4B", "PUNCH4C", "PUNCH4D"].into_iter().filter(|name|find_player_clip(name).is_some()).map(|name| {
                let clip = find_player_clip(name)
                    .ok_or_else(|| format!("missing Hawk {name} animation"))?;
                let contacts = clip.frames.iter().enumerate().flat_map(|(index, frame)| {
                    (1u8..=9).filter_map(move |joint| {
                        (frame.events & (1u16 << (joint - 1)) != 0)
                            .then_some((index as u16 + 1, joint))
                    })
                }).collect();
                Ok((name, PlayerAttackMotion { steps: steps(name)?, entry: player_entry(name)?, contacts }))
            }).collect::<Result<HashMap<_, _>, String>>()?,
            backfist_attacks: ["BFIST1", "BFIST2"].into_iter().map(|name| {
                let clip = find_player_clip(name)
                    .ok_or_else(|| format!("missing Hawk {name} animation"))?;
                let contacts = clip.frames.iter().enumerate().flat_map(|(index, frame)| {
                    (1u8..=9).filter_map(move |joint| {
                        (frame.events & (1u16 << (joint - 1)) != 0)
                            .then_some((index as u16 + 1, joint))
                    })
                }).collect();
                Ok((name, PlayerAttackMotion { steps: steps(name)?, entry: player_entry(name)?, contacts }))
            }).collect::<Result<HashMap<_, _>, String>>()?,
            running_attacks: ["JUMPS2", "SLIDE1"].into_iter().map(|name| {
                let clip = find_player_clip(name)
                    .ok_or_else(|| format!("missing Hawk {name} animation"))?;
                let contacts = clip.frames.iter().enumerate().flat_map(|(index, frame)| {
                    (1u8..=5).filter_map(move |joint| {
                        (frame.events & (1u16 << (joint - 1)) != 0)
                            .then_some((index as u16 + 1, joint))
                    })
                }).collect();
                Ok((name, PlayerAttackMotion { steps: steps(name)?, entry: player_entry(name)?, contacts }))
            }).collect::<Result<HashMap<_, _>, String>>()?,
            punch_steps: steps("PUNCH1")?,
            punch2_steps: steps("PUNCH2")?,
            punch3_steps: steps("PUNCH3")?,
            punch2_entry: player_entry("PUNCH2")?,
            punch3_entry: player_entry("PUNCH3")?,
            kick_steps: steps("KICK1")?,
            kick_entry: player_entry("KICK1")?,
            kick2_steps: steps("KICK2")?,
            kick2_entry: player_entry("KICK2")?,
            low_kick_steps: steps("KICK3")?,
            low_kick_entry: player_entry("KICK3")?,
            low_kick_contacts,
            grab_steps: steps("GRAB1")?,
            grab_entry: player_entry("GRAB1")?,
            head_steps: if find_player_clip("HEAD1").is_some(){steps("HEAD1")?}else{Vec::new()},
            head_contacts: find_player_clip("HEAD1").into_iter().flat_map(|clip|clip.frames.iter().enumerate())
                .flat_map(|(frame, pose)| (1u8..=9).filter_map(move |joint|
                    (pose.events & (1 << (joint - 1)) != 0).then_some((frame as u16 + 1, joint))))
                .collect(),
            head_entry: if find_player_clip("HEAD1").is_some(){player_entry("HEAD1")?}else{RootStep::ZERO},
            throw_steps: steps("THROW4")?,
            throw_entry: player_entry("THROW4")?,
            pickup_steps: PLAYER_PICKUP_CLIPS
                .into_iter()
                .map(|(_, name)| Ok((name, steps(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            pickup_entries: PLAYER_PICKUP_CLIPS
                .into_iter()
                .map(|(_, name)| Ok((name, player_entry(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            drink_steps: steps("DRINK")?,
            drink_entry: player_entry("DRINK")?,
            bat_steps: steps("BAT1")?,
            bat_entry: player_entry("BAT1")?,
            held_melee_steps: HELD_MELEE_CLIPS.into_iter()
                .map(|(name, _)| Ok((name, steps(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            held_melee_entries: HELD_MELEE_CLIPS.into_iter()
                .map(|(name, _)| Ok((name, player_entry(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            shoot_steps: steps("SHOOT1")?,
            shoot_entry: player_entry("SHOOT1")?,
            held_shoot_steps: ["SHOOT2", "SHOOT5"].into_iter()
                .map(|name| Ok((name, steps(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            held_shoot_entries: ["SHOOT2", "SHOOT5"].into_iter()
                .map(|name| Ok((name, player_entry(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            rocket_steps: steps("SHOOT3")?,
            rocket_entry: player_entry("SHOOT3")?,
            held_throw_steps: ["THROW2A", "THROW2B", "THROW3A", "THROW3B", "THROW5A", "THROW5B"]
                .into_iter()
                .map(|name| Ok((name, steps(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            held_throw_entries: ["THROW2A", "THROW2B", "THROW3A", "THROW3B", "THROW5A", "THROW5B"]
                .into_iter()
                .map(|name| Ok((name, player_entry(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            reaction_steps: [
                "HIT1A", "HIT1B", "HIT2A", "HIT2B", "FALL1", "FALL2", "GETUP1", "GETUP2",
                "SHOT1", "SHOT2", "SHTDEAD", "HIT4",
            ]
            .map(steps)
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|_| "Hawk reaction clip count mismatch")?,
            reaction_entries: [
                "HIT1A", "HIT1B", "HIT2A", "HIT2B", "FALL1", "FALL2", "GETUP1", "GETUP2",
                "SHOT1", "SHOT2", "SHTDEAD", "HIT4",
            ]
            .map(player_entry)
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|_| "Hawk reaction entry count mismatch")?,
            enemy_reaction_steps: EnemyReactionClip::ALL.map(|reaction| {
                enemy_reaction_clip(reaction.source_slot() as u16).map(|clip| clip.frames.iter()
                    .map(|frame| RootStep {
                        lateral: frame.root[1] >> 15,
                        forward: frame.root[2] >> 15,
                    }).collect())
            }),
            enemy_reaction_entries: EnemyReactionClip::ALL.map(|reaction| {
                enemy_reaction_clip(reaction.source_slot() as u16).map(|clip| RootStep {
                    lateral: 0,
                    forward: clip.selection_preload[1] >> 15,
                })
            }),
            enemy_reaction_names: EnemyReactionClip::ALL.map(|reaction| {
                enemy_reaction_clip(reaction.source_slot() as u16).map(|clip| clip.name.clone())
            }),
            enemy_reaction_events: EnemyReactionClip::ALL.map(|reaction| {
                enemy_reaction_clip(reaction.source_slot() as u16)
                    .map(|clip| clip.frames.iter().map(|frame| frame.events).collect())
            }),
            player_contacts,
            suit_birth_frames,
            suit_stand_steps: male_steps("STBY1")?,
            suit_idle_variants: ["GUNSBY", "BATSBY", "SWDSBY"]
                .into_iter()
                .filter(|name| male_clips.iter().any(|clip| clip.name == *name))
                .map(|name| Ok((name, male_steps(name)?)))
                .collect::<Result<HashMap<_, _>, String>>()?,
            suit_run_steps: available_steps("RUN")?,
            suit_run_entry: available_entry("RUN")?,
            suit_walk_steps: available_steps("WALK")?,
            suit_walk_entry: available_entry("WALK")?,
            suit_step_left: available_steps("STEPL")?,
            suit_step_right: available_steps("STEPR")?,
            suit_step_back: available_steps("STEPB")?,
            suit_step_left_entry: available_entry("STEPL")?,
            suit_step_right_entry: available_entry("STEPR")?,
            suit_step_back_entry: available_entry("STEPB")?,
            suit_block_in: available_steps("BLOCKIN1")?,
            suit_block_hit: available_steps("BLOCKHT1")?,
            suit_block_hold: available_steps("BLOCKSB1")?,
            suit_block_out: available_steps("BLOCKOT1")?,
            suit_block_in_entry: available_entry("BLOCKIN1")?,
            suit_block_hit_entry: available_entry("BLOCKHT1")?,
            suit_block_hold_entry: available_entry("BLOCKSB1")?,
            suit_block_out_entry: available_entry("BLOCKOT1")?,
            suit_counter_attack: available_steps("ATTACK1")?,
            suit_counter_attack_entry: available_entry("ATTACK1")?,
            suit_counter_contacts: available_contacts("ATTACK1")?,
            suit_counter_grab: available_steps("ATTACK2")?,
            suit_counter_grab_entry: available_entry("ATTACK2")?,
            suit_counter_grab_contacts: available_contacts("ATTACK2")?,
            suit_counter_kick: available_steps("ATTACK3")?,
            suit_counter_kick_entry: available_entry("ATTACK3")?,
            suit_counter_kick_contacts: available_contacts("ATTACK3")?,
            suit_gun_in: male_clips.iter().any(|clip| clip.name == "GUNIN")
                .then(|| male_steps("GUNIN"))
                .transpose()?,
            suit_gun_in_entry: male_clips.iter().any(|clip| clip.name == "GUNIN")
                .then(|| step_entry("GUNIN"))
                .transpose()?,
            suit_shoot: male_clips.iter().any(|clip| clip.name == "SHOOT1")
                .then(|| male_steps("SHOOT1"))
                .transpose()?,
            suit_shoot_entry: male_clips.iter().any(|clip| clip.name == "SHOOT1")
                .then(|| step_entry("SHOOT1"))
                .transpose()?,
            suit_throw_empty: male_clips.iter().any(|clip| clip.name == "THROW2A")
                .then(|| male_steps("THROW2A"))
                .transpose()?,
            suit_throw_empty_entry: male_clips.iter().any(|clip| clip.name == "THROW2A")
                .then(|| step_entry("THROW2A"))
                .transpose()?,
            suit_throw_followup: male_clips.iter().any(|clip| clip.name == "THROW2B")
                .then(|| male_steps("THROW2B"))
                .transpose()?,
            suit_throw_followup_entry: male_clips.iter().any(|clip| clip.name == "THROW2B")
                .then(|| step_entry("THROW2B"))
                .transpose()?,
            suit_thrown_steps: male_clips.iter().any(|clip| clip.name == "THROWN9")
                .then(|| male_steps("THROWN9"))
                .transpose()?,
            suit_thrown_entry: male_clips.iter().any(|clip| clip.name == "THROWN9")
                .then(|| step_entry("THROWN9"))
                .transpose()?,
            suit_overhead_thrown_steps: male_clips.iter().any(|clip| clip.name == "THROWN1")
                .then(|| male_steps("THROWN1")).transpose()?,
            suit_overhead_thrown_entry: male_clips.iter().any(|clip| clip.name == "THROWN1")
                .then(|| step_entry("THROWN1")).transpose()?,
            suit_strikes,
            suit_pickups,
            suit_weapon_shots,
            player_attack_categories: HashMap::new(),
            player_attack_strengths: HashMap::new(),
            enemy_target_categories: HashMap::new(),
            player_events,
            suit_events,
        })
    }
}

#[derive(Clone, Debug)]
pub struct EnemySpawn {
    pub position: Vec2,
    /// Character type from the PC spawn record, not an animation-bank guess.
    pub source_type: i16,
    /// PC 0042cce0 allocates this second actor at the same spawn pose and
    /// writes reciprocal +0x58 links before the rider is updated.
    pub linked_actor_type: Option<i16>,
    pub kind: EnemyKind,
    pub character: CharacterId,
    pub health: i32,
    pub maximum_health: i32,
    pub stats: FighterStats,
    pub heading_index: u16,
    /// PC actor +0x50, initialized by 0042cab0 from the stage spawn record.
    pub spawn_grace_ticks: u16,
    pub melee_profiles: [usize; 5],
    pub attack_chance: u8,
    pub contact_recovery: [u8; 5],
    pub dizzy_recovery: [u8; 5],
    pub opening: SpawnOpening,
    /// Script-requested hand items after the PC MVS permission check.
    pub carried_items: [Option<CarriedItemSpawn>; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct CarriedItemSpawn {
    pub model_id: i32,
    pub use_count: i16,
}

pub fn permitted_carried_items(
    exe: &[u8], lev_int: &[u8], profile_masks: &[u32], actor_type: u16,
    profile_selector: i16, requested: [i16; 2],
) -> Result<[Option<CarriedItemSpawn>; 2], String> {
    let profile = usize::try_from(profile_selector)
        .map_err(|_| "negative PC enemy profile selector")?;
    let profile_index = pc_spawn_item::actor_profile_index(exe, lev_int, actor_type, profile)?;
    let mask = *profile_masks.get(profile_index)
        .ok_or("PC enemy MVS profile outside loaded masks")?;
    let mut carried = [None, None];
    for (hand, model_id) in requested.into_iter().enumerate() {
        if model_id == -1 { continue; }
        if model_id < -1 { return Err("invalid negative PC carried-item ID".into()); }
        let item_mask = pc_spawn_item::item_permission_mask(exe, model_id as u16)?;
        carried[hand] = pc_spawn_item::spawn_item_allowed(mask, item_mask).then_some(CarriedItemSpawn {
            model_id: i32::from(model_id),
            use_count: i16::from(pc_stage_initial_state::item_default_use_count(model_id)),
        });
    }
    Ok(carried)
}

#[derive(Clone, Copy, Debug)]
pub enum SpawnOpening {
    Active,
    Birth { turn_frame: u16 },
    Motion(SpawnMotion),
    Stage13Drop,
    SourceAction { slot: u16 },
    Untranslated { source_slot: i16 },
}

#[derive(Clone, Copy, Debug)]
pub enum SpawnMotion {
    Stand,
    Walk,
    Run,
}

impl SpawnOpening {
    /// The last short of a PC stage spawn is the clip requested after allocation.
    pub fn from_stage_clip(slot: i16, turn_frame: u16) -> Self {
        match slot {
            -1 => Self::Active,
            0x45 => Self::Motion(SpawnMotion::Stand),
            0x52 => Self::Motion(SpawnMotion::Walk),
            0x57 => Self::Motion(SpawnMotion::Run),
            0xcb => Self::Stage13Drop,
            0xe9 => Self::Birth { turn_frame },
            0xef | 0x10d | 0x11a..=0x11c => Self::SourceAction { slot: slot as u16 },
            _ => Self::Untranslated { source_slot: slot },
        }
    }
}

/// PC loader-selected primary bank. Motion, damage metadata and visual pose
/// decoding must read the same resource; per-actor overlays remain separate.
pub(crate) fn primary_enemy_animation_bank(stage: &StageId) -> (&'static str, usize) {
    match stage.as_str() {
        "15" => ("GENFMALE.ADT",30),
        "22" => ("DRIVER.ADT",27),
        "42" => ("EXC.ADT",27),
        _ => ("GENMALE.ADT",20),
    }
}

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterId {
    Hawk,
    Mace,
    Smasher,
    Alana,
    Radio,
    Exo1,
    Exo2,
    Exo3,
    Exo4,
    Cryo,
    Suit,
    AfroSuit,
    BaldSuit,
    Orange,
    Security,
    Thug1,
    ThugA,
    ThugB,
    BadBabe,
    FemaleSoldier,
    Soldier,
    Soldier2,
    Sas,
    Wetsuit,
    Tramp,
    Monkey,
    Thug2,
    AfroThug,
    AfroThug2,
    Thug3,
    AfroThug3,
    Biker1,
    Biker2,
    Biker3,
    AirBiker,
    Jet,
    Vulkan,
    Bike,
    Driver,
    Exc,
    Xom1,
    Xom2,
    BigBlack,
    Vamp,
    Zeng,
    Vehicle,
}

impl CharacterId {
    pub fn player_source_kind(self)->Option<i16>{match self{Self::Hawk=>Some(0),Self::Mace=>Some(1),Self::Smasher=>Some(2),Self::Alana=>Some(3),_=>None}}
    /// Source identity is a content boundary, shared by motion and visuals.
    pub fn from_pc_actor_type(kind: u16) -> Option<Self> {
        Some(match kind {
            0 => Self::Hawk,
            1 => Self::Mace,
            2 => Self::Smasher,
            3 => Self::Alana,
            5 | 8 => Self::Suit,
            6 | 9 => Self::AfroSuit,
            7 | 10 => Self::BaldSuit,
            11 => Self::Orange,
            12 => Self::Vamp,
            14 => Self::Zeng,
            18 => Self::Thug1,
            19 => Self::Thug2,
            20 => Self::Thug3,
            21 => Self::ThugA,
            22 => Self::ThugB,
            29 => Self::BadBabe,
            30 => Self::FemaleSoldier,
            35 => Self::Soldier,
            36 => Self::Soldier2,
            37 => Self::Sas,
            38 => Self::Wetsuit,
            39 => Self::Radio,
            40 => Self::Exo1,
            41 => Self::Exo2,
            42 => Self::Exo3,
            43 => Self::Exo4,
            53 => Self::Cryo,
            52 => Self::Tramp,
            26 => Self::Monkey,
            23 => Self::AfroThug,
            24 => Self::AfroThug2,
            25 => Self::AfroThug3,
            27 => Self::Security,
            31 => Self::BigBlack,
            32 => Self::Driver,
            //00440360 loads distinct XOM models sharing texture group0x38.
            33 => Self::Xom1,
            34 => Self::Xom2,
            44 => Self::Biker1,
            45 => Self::Biker2,
            46 => Self::Biker3,
            // 004405e0 loads AIRBIKER.ACH as actor 0x2f, texture group 0x3f.
            47 => Self::AirBiker,
            // PC 00440600 and 00440660 load the boss-specific ACH/ADT banks.
            48 => Self::Jet,
            50 => Self::Vulkan,
            49 => Self::Exc,
            51 => Self::Bike,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnemyKind {
    Street,
    Vehicle,
    Boss,
}

impl EnemyKind {
    /// PC type 31 and ordinary enemies share the 00433780 actor callback.
    pub fn uses_suit_rules(self) -> bool {
        matches!(self, Self::Street | Self::Boss)
    }
}

#[derive(Clone, Debug)]
pub struct VehicleRelease {
    pub initial_claim: crate::enemy_claims::ClaimMode,
    pub stopped_counter: u16,
    pub source_type: i16,
    pub local_fixed: [i32; 2],
    pub heading_offset: i16,
    pub character: CharacterId,
    pub health: i32,
    pub maximum_health: i32,
    pub stats: FighterStats,
    pub attack_chance: u8,
    pub contact_recovery: [u8; 5],
    pub dizzy_recovery: [u8; 5],
    pub melee_profiles: [usize; 5],
}

impl VehicleRelease {
    pub fn spawn(&self, position: Vec2, heading_index: u16) -> EnemySpawn {
        EnemySpawn {
            position,
            source_type: self.source_type,
            linked_actor_type: None,
            kind: EnemyKind::Street,
            character: self.character,
            health: self.health,
            maximum_health: self.maximum_health,
            stats: self.stats,
            attack_chance: self.attack_chance,
            contact_recovery: self.contact_recovery,
            dizzy_recovery: self.dizzy_recovery,
            heading_index,
            spawn_grace_ticks: 25, // 0042bd70 writes actor +0x50 = 0x19.
            melee_profiles: self.melee_profiles,
            opening: SpawnOpening::SourceAction { slot: 0x10d },
            carried_items: [None, None],
        }
    }
}

#[derive(Clone, Debug)]
pub struct VehicleSequence {
    pub releases: Vec<VehicleRelease>,
    pub remains: VehicleRemains,
}

#[derive(Clone, Copy, Debug)]
pub struct VehicleRemains {
    pub model_ids: [i32; 2],
    pub half_extent: [i32; 2],
    pub collision_code: i8,
}

#[derive(Clone, Debug)]
pub struct Wave {
    pub kind: WaveKind,
    pub active_actor_threshold: usize,
    pub claim_limit: usize,
    pub spawns: Vec<WaveSpawn>,
}

pub use fighting_force_pc_core::pc_script_lock::ScriptLock;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HoverBikePath {
    pub start: [i16; 2],
    pub approach: [i16; 2],
    pub departure: [i16; 2],
}
impl HoverBikePath {
    pub fn source_row(self) -> [i16; 6] {
        [self.start[0],self.start[1],self.approach[0],self.approach[1],self.departure[0],self.departure[1]]
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WaveKind {
    Regular,
    HoverBikeWave { pattern: fighting_force_pc_core::pc_hover_bike_spawn::WavePattern,
        paths: Vec<HoverBikePath> },
    EndHoverBikeTracking,
    BusBreakup,
    FloorBoundary,
    Sequence(fighting_force_pc_core::pc_scripted_sequence::SequenceCommand),
    Locked(ScriptLock),
    /// PC 0042cce0 stage-index-six opcode 3. The negative header count is
    /// a sentinel, not a spawn, and the lock survives the timed reset.
    StageStartTimer { header_spawn_count: i16 },
}

/// Named fields retained from0042cce0 after actor allocation. This is
/// content, not an inferred behavior default from character or position.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SpawnBehavior {
    pub mode:i16,pub target:i16,pub profile_selector:i16,pub action:i16,
    pub spawn_group:u8,pub stop_counter:i16,
}
impl SpawnBehavior {
    pub fn from_pc_fields(words:[i16;12])->Self{
        Self{mode:words[6],target:words[7],profile_selector:words[8],action:words[11],
            spawn_group:words[4] as u8,stop_counter:words[5]}
    }
}

#[derive(Clone, Debug)]
pub struct WaveSpawn {
    pub behavior: SpawnBehavior,
    pub delay_ticks: u16,
    pub enemy: EnemySpawn,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum PropKind {
    Gate,
    BreakablePanel,
    BreakableGlass,
    BreakableFurniture,
    HeavyBreakable,
    Explosive,
    Fixture,
    Crate,
    Car,
    VehicleRemains,
}

#[derive(Clone, Debug)]
pub struct FixtureDefinition {
    pub initial: fighting_force_pc_core::pc_fixture_damage::FixtureCollision,
    pub replacement: Option<([i16;2], fighting_force_pc_core::pc_fixture_damage::FixtureCollision)>,
}

#[derive(Clone, Debug)]
pub struct StageProp {
    pub fixture: Option<FixtureDefinition>,
    pub kind: PropKind,
    pub model_id: i32,
    pub source_mpd_offset: usize,
    /// Original 36-byte object placement; code-10 breakup uses this pose.
    pub source_position: FixedPoint,
    pub source_heading: i16,
    pub collision_order: usize,
    pub collision_code: i8,
    pub attack_shape: ContactShape,
    pub health: i32,
}

#[derive(Resource, Clone, Debug)]
pub struct StageBlueprint {
    pub script_ending: crate::stage_script::ScriptEnding,
    pub stage_id: StageId,
    pub player_start: Vec2,
    pub player_initial_heading: u16,
    pub starting_camera_heading: i16,
    pub player_health: i32,
    pub player_stats: FighterStats,
    /// PC Stage 11 begins with `DAT_00c6beac = 1` claim per target.
    pub base_enemy_claims: usize,
    pub exit: Option<Vec2>,
    pub waves: Vec<Wave>,
    pub props: Vec<StageProp>,
    pub ground_items: Vec<GroundItemSpawn>,
    pub vehicle: VehicleSequence,
}

impl StageBlueprint {
    pub fn from_pc(repository: &AssetRepository, game_root: &Path) -> Result<Self, String> {
        let exe = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
        let mpd = repository.read_record("STAGE11.WAD", "STG11.MPD")?;
        let map = pc_level_data::stage11_map(&exe, &mpd.region[..mpd.declared_len])?;
        let initial_objects = pc_stage_initial_state::load_stage11_initial_map(
            &exe,
            &mpd.region[..mpd.declared_len],
            [0; 4],
        )?.objects;
        let (lev_int, _) = repository.read_wad("LEV11.INT")?;
        let (lev_mvs, _) = repository.read_wad("LEV11.MVS")?;
        let profile_masks = pc_spawn_item::load_profile_masks(&exe, &lev_mvs)?;
        let actor_stats =
            |actor_type: i32| -> Result<(i32, i32, FighterStats, u8, [u8; 5], [u8; 5]), String> {
                let (pointer, health_unit) =
                    pc_spawn_item::actor_descriptor_header(&exe, &lev_int, actor_type as u16)?;
                let offset = pointer
                    .checked_sub(0x00c7_3d00)
                    .ok_or("PC actor descriptor before LEV11.INT")?
                    as usize;
                let attack = *lev_int
                    .get(offset + 5)
                    .ok_or("short PC actor attack stat")?;
                let attack_chance = *lev_int
                    .get(offset + 3)
                    .ok_or("short PC actor attack chance")?;
                let defense = *lev_int
                    .get(offset + 7)
                    .ok_or("short PC actor defense stat")?;
                let contact_recovery = if matches!(actor_type, 5..=7 | 31) {
                    (0..5)
                        .map(|selector| {
                            lev_int
                                .get(offset + selector * 8 + 1)
                                .copied()
                                .ok_or("short PC actor contact recovery".to_string())
                        })
                        .collect::<Result<Vec<_>, _>>()?
                        .try_into()
                        .map_err(|_| "PC contact recovery count mismatch")?
                } else {
                    [0; 5]
                };
                let dizzy_recovery = if matches!(actor_type, 5..=7 | 31) {
                    (0..5)
                        .map(|selector| {
                            lev_int
                                .get(offset + selector * 8 + 2)
                                .copied()
                                .ok_or("short PC actor dizzy recovery".to_string())
                        })
                        .collect::<Result<Vec<_>, _>>()?
                        .try_into()
                        .map_err(|_| "PC dizzy recovery count mismatch")?
                } else {
                    [0; 5]
                };
                Ok((
                    i32::from(health_unit) * 8 - 4,
                    i32::from(health_unit) * 8,
                    FighterStats { attack, defense },
                    attack_chance,
                    contact_recovery,
                    dizzy_recovery,
                ))
            };
        let melee_profiles = |actor_type: i32| -> Result<[usize; 5], String> {
            if matches!(actor_type, 5..=7 | 31) {
                (0..5)
                    .map(|selector| {
                        pc_spawn_item::actor_profile_index(
                            &exe,
                            &lev_int,
                            actor_type as u16,
                            selector,
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()?
                    .try_into()
                    .map_err(|_| "PC actor profile selector count is not five".into())
            } else {
                Ok([0; 5])
            }
        };
        let events = pc_level_data::stage11_events(&exe)?;
        if events
            .last()
            .is_none_or(|event| event.opcode != 2 || !event.spawns.is_empty())
        {
            return Err("Stage 11 must end with the PC zero-spawn completion event".into());
        }
        let waves = events
            .into_iter()
            .take_while(|event| event.opcode != 2)
            .map(|event| -> Result<Wave, String> {
                Ok(Wave {
                    kind: match event.opcode {
                        1 => WaveKind::Regular,
                        3 => WaveKind::Locked(ScriptLock::Crossing),
                        other => return Err(format!("unexpected Stage 11 wave opcode {other}")),
                    },
                    active_actor_threshold: event.header[1] as usize,
                    claim_limit: event.header[2] as usize,
                    spawns: event
                        .spawns
                        .into_iter()
                        .map(|spawn| {
                            let kind = match spawn.fields[0] {
                                31 => EnemyKind::Boss,
                                17 => EnemyKind::Vehicle,
                                _ => EnemyKind::Street,
                            };
                            let (
                                health,
                                maximum_health,
                                stats,
                                attack_chance,
                                contact_recovery,
                                dizzy_recovery,
                            ) = actor_stats(spawn.fields[0].into())?;
                            Ok(WaveSpawn {
                                behavior: SpawnBehavior::from_pc_fields(spawn.fields),
                                delay_ticks: spawn.delay.max(1) as u16,
                                enemy: EnemySpawn {
                                    position: Vec2::new(
                                        spawn.fields[1] as f32,
                                        spawn.fields[2] as f32,
                                    ) * WORLD_SCALE,
                                    source_type: spawn.fields[0],
                                    linked_actor_type: None,
                                    kind,
                                    character: match spawn.fields[0] {
                                        5 => CharacterId::Suit,
                                        6 => CharacterId::AfroSuit,
                                        7 => CharacterId::BaldSuit,
                                        17 => CharacterId::Vehicle,
                                        31 => CharacterId::BigBlack,
                                        _ => {
                                            return Err(format!(
                                                "unsupported Stage 11 character type {}",
                                                spawn.fields[0]
                                            ));
                                        }
                                    },
                                    health,
                                    maximum_health,
                                    stats,
                                    attack_chance,
                                    contact_recovery,
                                    dizzy_recovery,
                                    heading_index: spawn.fields[3] as u16,
                                    spawn_grace_ticks: spawn.fields[5].max(0) as u16,
                                    melee_profiles: melee_profiles(spawn.fields[0].into())?,
                                    opening: SpawnOpening::from_stage_clip(
                                        spawn.fields[11],
                                        spawn.fields[5].max(0) as u16,
                                    ),
                                    carried_items: permitted_carried_items(
                                        &exe, &lev_int, &profile_masks, spawn.fields[0] as u16,
                                        spawn.fields[8], [spawn.fields[9], spawn.fields[10]],
                                    )?,
                                },
                            })
                        })
                        .collect::<Result<Vec<_>, String>>()?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let (models_wad, _) = repository.read_wad("MODELS11.WAD")?;
        let vehicle_collision = pc_vehicle_contact::build_vehicle_collision_record(
            &exe,
            &models_wad,
            [0; pc_vehicle_contact::COLLISION_RECORD_BYTES],
        )?;
        let collision_short = |offset: usize| {
            i16::from_le_bytes([vehicle_collision[offset], vehicle_collision[offset + 1]])
        };
        let props = pc_object_collision::stage11_object_collisions(&exe, &models_wad, &map)?
            .into_iter()
            .enumerate()
            .filter_map(|(collision_order, object)| {
                let kind = match object.model_id {
                    0x46 => PropKind::Gate,
                    0x260 => PropKind::Crate,
                    0x5e | 0x6c | 0x4f | 0x51 | 0x52 | 0x53 | 0x54 => PropKind::Car,
                    _ => return None,
                };
                let attack_shape =
                    match ContactShape::from_pc(object.geometry, object.heading_u16, &exe) {
                        Ok(shape) => shape,
                        Err(error) => return Some(Err(error)),
                    };
                let Some(source) = initial_objects.iter().find(|source| {
                    source.source_mpd_offset == object.source_mpd_offset
                        && source.id == i32::from(object.model_id)
                }) else {
                    return Some(Err(format!(
                        "missing source pose for object {:#x} at MPD {:#x}",
                        object.model_id, object.source_mpd_offset
                    )));
                };
                Some(Ok(StageProp {
                    fixture: None,
                    kind,
                    model_id: i32::from(object.model_id),
                    source_mpd_offset: object.source_mpd_offset,
                    source_position: FixedPoint { x: source.x_fixed, z: source.z_fixed },
                    source_heading: source.heading,
                    collision_order,
                    collision_code: object.collision_code,
                    attack_shape,
                    health: match kind {
                        PropKind::Crate => 2,
                        PropKind::Gate => 4,
                        PropKind::BreakablePanel | PropKind::BreakableGlass | PropKind::BreakableFurniture | PropKind::Fixture | PropKind::HeavyBreakable | PropKind::Explosive => i32::from(object.initial_hits),
                        // Source loader 004313c0 starts the car at variant 4.
                        // Its response is a distinct callback, still pending here.
                        PropKind::Car => 4,
                        PropKind::VehicleRemains => 4,
                    },
                }))
            })
            .collect::<Result<Vec<_>, String>>()?;
        // 00431ba0 consumes the first four shared seed-one words while
        // creating Stage 11 ground items. CombatDirector starts after them.
        let mut item_random = PcRng::new(1);
        let ground_items = map
            .objects
            .iter()
            .filter(|object| {
                (0x1dd..=0x232).contains(&object.model_id)
                    || (0x24b..=0x254).contains(&object.model_id)
            })
            .map(|object| GroundItemSpawn {
                model_id: i32::from(object.model_id),
                position: FixedPoint {
                    x: object.x_fixed_16_16,
                    z: object.z_fixed_16_16,
                },
                use_count: i16::from(pc_stage_initial_state::item_default_use_count(
                    object.model_id,
                )),
                heading: (item_random.next_word() as u16).wrapping_mul(2) as i16,
            })
            .collect::<Vec<_>>();
        if map
            .collision_records
            .iter()
            .filter(|record| record.type_code == 14 && record.initial_collision_gate > 1)
            .count()
            != 1
        {
            return Err("Stage 11 requires one PC opcode-2 exit barrier".into());
        }
        let stage_id = StageId::parse("11")?;
        let start = stage_id.source_start_pose()?;
        Ok(Self {
            script_ending: crate::stage_script::ScriptEnding::CompletionCommand,
            stage_id,
            player_start: Vec2::new(f32::from(start.x_units), f32::from(start.z_units)) * WORLD_SCALE,
            player_initial_heading: start.heading_index,
            starting_camera_heading: start.camera_heading,
            player_health: 380,
            player_stats: FighterStats {
                attack: pc_menu_actor_init::STARTING_STAT_A[0],
                defense: pc_menu_actor_init::STARTING_STAT_B[0],
            },
            base_enemy_claims: 1,
            exit: Some(Vec2::new(0.0, 2560.0) * WORLD_SCALE),
            waves,
            props,
            ground_items,
            // 0042bd70's stopped counters and local child positions. The
            // vehicle subsystem rotates these offsets at release time.
            vehicle: VehicleSequence {
                remains: VehicleRemains {
                    model_ids: [0x42, 0x41],
                    half_extent: [i32::from(collision_short(0)), i32::from(collision_short(2))],
                    collision_code: collision_short(12) as i8,
                },
                releases: fighting_force_pc_core::pc_stage_vehicle::ChildRelease::stopped_releases()
                .map(
                    |(stopped_counter, source)| {
                        let pc_type = i32::from(source.kind);
                        let initial_claim = match source.mode {
                            1 => crate::enemy_claims::ClaimMode::Primary,
                            2 => crate::enemy_claims::ClaimMode::Secondary,
                            other => return Err(format!("unbound vehicle passenger claim {other}")),
                        };
                        let (
                            health,
                            maximum_health,
                            stats,
                            attack_chance,
                            contact_recovery,
                            dizzy_recovery,
                        ) = actor_stats(pc_type)?;
                        Ok(VehicleRelease {
                            stopped_counter,
                            initial_claim,
                            source_type: pc_type as i16,
                            local_fixed: [source.local_x, source.local_z],
                            heading_offset: source.heading_offset,
                            character: match pc_type {
                                5 => CharacterId::Suit,
                                6 => CharacterId::AfroSuit,
                                7 => CharacterId::BaldSuit,
                                _ => unreachable!("vehicle release has only suit types"),
                            },
                            health,
                            maximum_health,
                            stats,
                            attack_chance,
                            contact_recovery,
                            dizzy_recovery,
                            melee_profiles: melee_profiles(pc_type)?,
                        })
                    },
                )
                .collect::<Result<Vec<_>, String>>()?,
            },
        })
    }
}



impl super::game::world_items::PlayerIdleBank for MotionProfile {
    fn idle_action_name(&self,slot:u16)->Option<&str>{self.bound_player_action_name(slot)}
}
