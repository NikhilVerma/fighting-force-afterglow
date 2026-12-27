//! Shared PC 111-record effect pool for stage object effects. The binary
//! layout stays in the source core; Bevy sees typed fragment and blast views.

use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_breakable_box::Event as BoxEvent,
    pc_car_body_update_debris,
    pc_car_final_break::CarFinalBreakInput,
    pc_car_final_effects::{self, ModelFragmentView, spawn_fragment, spawn_scene_model},
    pc_car_transition_effects::{self, spawn_model_366},
    pc_combat_audio::{self, CombatSoundRequest},
    pc_impact_effects::{ImpactParticleKind, ImpactParticlePool, ImpactParticleTables},
    pc_player_action_effect::PlayerActionEffects,
    pc_prop_motion::{self, MotionCallback, MotionDraw, PropMotionRuntime, PropMotionState, SmokeEffect},
    pc_rng_stream::{DrawSource, RandomWordSource},
    pc_thrown_actor_callback::{self, ThrownActorEvent, ThrownActorOutcome},
    pc_vehicle_body_transition::{EFFECT_BYTES, EFFECT_SLOTS},
    pc_vehicle_shell_motion::{self, ShellMotionRuntime, ShellMotionState, ShellMotionWorld, UpdateKind},
    pc_window_break::{self, WindowBounds, WindowDebris, WindowDraw, WindowObject, WindowRuntime},
};

use crate::enemy_combat::CombatDirector;
use crate::game_audio::SoundCueQueue;
use crate::jeep_impact::JeepBreakup;
use super::super::world_collision::FixedPoint;
use fighting_force_pc_core::pc_collision_math;

#[derive(Resource, Clone)]
pub struct WorldEffects {
    pool: ImpactParticlePool,
    action_effects: PlayerActionEffects,
    tables: Option<ImpactParticleTables>,
    line_presentations: Vec<fighting_force_pc_core::pc_line_effect::LineView>,
    jet_presentations: Vec<fighting_force_pc_core::pc_jet_trail::JetTrailView>,
}

///Read-only source243 presentation input; live allocation/lifecycle stays shared.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct CryoSteamView{pub slot:usize,pub position:[i32;3],pub age:i16,pub speed:i16}

///Source448F90 draws model241 as an untextured two-pixel square.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct ActionCasingView{pub slot:usize,pub position:[i32;3]}
///449000 consumes this real mesh shell, independently of241 point sprites.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct ShotgunCasingView{pub slot:usize,pub position:[i32;3],pub heading:u16}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlastView {
    pub slot: usize,
    pub model_id: i32,
    pub angles: [i16;3],
    pub position: [i32; 3],
    pub age: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExplosionSpriteView {
    pub slot: usize,
    pub model_id: i32,
    pub position: [i32; 3],
    pub age: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebrisSpriteView {
    pub slot: usize,
    pub model_id: i32,
    pub position: [i32; 3],
    pub age: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImpactPointView {
    pub slot: usize,
    pub kind: i32,
    pub position: [i32; 3],
    pub age: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReactionBlastView {
    pub slot: usize,
    pub position: [i32; 3],
    pub angles: [i16; 3],
    pub age: i16,
}

/// Audio requests from PC `0040bff0`/`0040c0c0`. Handles are original
/// zero-based channel indices; the audio host owns their voice mapping.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellMotionAudioCommand {
    Stop { zero_based_handle: i32 },
    Frequency { zero_based_handle: i32, frequency: u32 },
}

impl Default for WorldEffects {
    fn default() -> Self {
        Self { pool: ImpactParticlePool::empty(), action_effects: PlayerActionEffects::default(), tables: None, line_presentations: Vec::new(),jet_presentations:Vec::new() }
    }
}

struct CombatWords<'a>(&'a mut CombatDirector);

struct ShellMotionHost<'a> {
    exe: &'a [u8],
    pool: &'a mut [[u8; EFFECT_BYTES]; EFFECT_SLOTS],
    combat: &'a mut CombatDirector,
    audio: Vec<ShellMotionAudioCommand>,
}

impl ShellMotionRuntime for ShellMotionHost<'_> {
    type Error = String;

    fn stop_channel(&mut self, zero_based_handle: i32) -> Result<(), String> {
        self.audio.push(ShellMotionAudioCommand::Stop { zero_based_handle });
        Ok(())
    }

    fn set_frequency(&mut self, zero_based_handle: i32, frequency: u32) -> Result<(), String> {
        self.audio.push(ShellMotionAudioCommand::Frequency { zero_based_handle, frequency });
        Ok(())
    }

    fn phase_two_debris(&mut self, position: [i32; 3], heading: i16) -> Result<(), String> {
        pc_car_body_update_debris::spawn_phase_two_debris(
            self.exe, position[0], position[2], heading,
            self.pool, &mut CombatWords(self.combat),
        )?;
        Ok(())
    }
}

struct PropMotionHost<'a> {
    exe: &'a [u8],
    pool: &'a mut [[u8; pc_prop_motion::EFFECT_BYTES]; pc_prop_motion::EFFECT_SLOTS],
    combat: &'a mut CombatDirector,
}

impl PropMotionRuntime for PropMotionHost<'_> {
    type Error = String;

    fn sine(&mut self, index: usize) -> Result<i16, String> {
        pc_collision_math::sin(self.exe, index).map(|value| value as i16)
    }

    fn draw(&mut self, _source: MotionDraw) -> Result<u32, String> {
        Ok(self.combat.shared_random_word())
    }

    fn smoke_effect(&mut self, request: SmokeEffect) -> Result<(), String> {
        pc_prop_motion::allocate_smoke(self.pool, request, |_| self.combat.shared_random_word());
        Ok(())
    }
}

struct WindowHost<'a> {
    pool: &'a mut [[u8; pc_window_break::EFFECT_BYTES]; pc_window_break::EFFECT_SLOTS],
    shake: &'a mut i32,
    combat: &'a mut CombatDirector,
    sounds: &'a mut SoundCueQueue,
}

impl WindowRuntime for WindowHost<'_> {
    type Error = String;

    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String> {
        self.sounds.push(id, volume, pitch);
        Ok(())
    }

    fn shake(&mut self, value: i32) -> Result<(), String> {
        *self.shake = value;
        Ok(())
    }

    fn draw(&mut self, _source: WindowDraw) -> Result<u32, String> {
        Ok(self.combat.shared_random_word())
    }

    fn spawn_debris(&mut self, request: WindowDebris) -> Result<(), String> {
        pc_window_break::allocate_debris(self.pool, request, |_| self.combat.shared_random_word());
        Ok(())
    }
}

impl RandomWordSource for CombatWords<'_> {
    fn draw(&mut self, _source: DrawSource) -> Result<u32, String> {
        Ok(self.0.shared_random_word())
    }
}

impl WorldEffects {
    /// Source0041cde0 shares allocation with all other world effects.
    /// The dedicated line renderer/lifetime join must accompany activation.
    pub(crate) fn source_line_effect(&mut self,effect:fighting_force_pc_core::pc_line_effect::LineEffect)->Option<usize> {
        fighting_force_pc_core::pc_line_effect::spawn(&mut self.pool.records,effect)
    }
    ///0041cd60 shares trail allocation and ordered RNG with world effects.
    pub(crate) fn source_charge_trail(
        &mut self, trail: fighting_force_pc_core::pc_charge_trail::Trail,
        combat: &mut CombatDirector,
    ) -> Result<Option<usize>, String> {
        fighting_force_pc_core::pc_charge_trail::spawn(&mut self.pool.records, trail,
            |site| { let word=combat.shared_random_word();
                trace!("charge trail RNG site={site:08x} word={word}"); Ok(word) })
    }
    /// 0041c930 contact preparation uses the shared stage RNG/effect pool.
    /// Call before reaction selection, while both original poses still exist.
    pub(crate) fn vulkan_contact_effect(
        &mut self, executable: &[u8], mode_flags: [u32; 2],
        joint_masks: &mut [u32; 2], combat: &mut CombatDirector,
        joint: impl FnMut(usize, i32) -> Result<[i32; 3], String>,
    ) -> Result<Option<fighting_force_pc_core::pc_vulkan_contact::ContactEffects>, String> {
        let patterns = fighting_force_pc_core::pc_vulkan_contact::contact_patterns(executable)?;
        fighting_force_pc_core::pc_vulkan_contact::prepare_contact(
            &patterns, &mut self.pool.records, mode_flags, joint_masks,
            || combat.shared_random_word(), joint,
        )
    }
    ///0041c800 per-frame electrical line on one actor, in the same pool.
    pub(crate) fn electrical_contact_effect(
        &mut self, executable: &[u8], flags: u32, joint_mask: &mut u32,
        combat: &mut CombatDirector,
        joint: impl FnMut(i32) -> Result<[i32; 3], String>,
    ) -> Result<Option<usize>, String> {
        let patterns = fighting_force_pc_core::pc_vulkan_contact::electrical_patterns(executable)?;
        fighting_force_pc_core::pc_vulkan_contact::electrical_effect(
            &patterns, &mut self.pool.records, flags, joint_mask,
            || combat.shared_random_word(), joint,
        )
    }
    
    

    pub(crate) fn bus_pool_effect(&mut self,exe:&[u8],effect:&fighting_force_pc_core::pc_bus_breakup::BusEffect,
        combat:&mut CombatDirector)->Result<bool,String> {
        fighting_force_pc_core::pc_bus_breakup::execute_pool_effect(exe,effect,&mut self.pool.records,&mut CombatWords(combat))
    }
    pub fn sequence_object(
        &mut self,exe:&[u8],host:&mut fighting_force_pc_core::pc_scripted_sequence_host::ScriptedSequenceHost,
        objects:&mut [fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject],
        collisions:&mut [fighting_force_pc_core::pc_helicopter_flight::ScriptObjectCollision],slot:usize,stage:i32,
        listener:fighting_force_pc_core::pc_vehicle_audio::ListenerPose,combat:&mut CombatDirector,
        services:&mut dyn fighting_force_pc_core::pc_scripted_sequence_host::SequenceServices,
    )->Result<bool,String>{
        host.advance_object(exe,objects,collisions,slot,stage,listener,&mut self.pool,&mut CombatWords(combat),services)
    }
    /// One registered shell object update with synchronous phase-two effects.
    pub(crate) fn shell_motion(
        &mut self, exe: &[u8], state: &mut ShellMotionState,
        kind: UpdateKind, world: &mut ShellMotionWorld,
        combat: &mut CombatDirector,
    ) -> Result<Vec<ShellMotionAudioCommand>, String> {
        let mut host = ShellMotionHost {
            exe,
            pool: &mut self.pool.records,
            combat,
            audio: Vec::new(),
        };
        pc_vehicle_shell_motion::tick(state, kind, world, &mut host)?;
        Ok(host.audio)
    }

    /// One `0040f090` model-0x366 request from code-11 shell debris.
    pub(crate) fn shell_debris(
        &mut self, position: [i32; 3], combat: &mut CombatDirector,
    ) -> Result<(), String> {
        pc_car_transition_effects::spawn_model_366(
            position, &mut self.pool.records, &mut CombatWords(combat),
        )?;
        Ok(())
    }

    pub(crate) fn hydrant_spray(&mut self, position: [i32; 3], combat: &mut CombatDirector) {
        fighting_force_pc_core::pc_hydrant::emit(&mut self.pool, position, |_| combat.shared_random_word());
    }

    ///Shared40F090 model367 dust. One variant draw only after a free slot.
    pub(crate) fn vehicle_dust(&mut self,position:[i32;3],combat:&mut CombatDirector)->Option<usize>{
        use fighting_force_pc_core::pc_stage21_helicopter_strike::{allocate_model_effect,ModelEffect};
        allocate_model_effect(&mut self.pool,ModelEffect{model:0x367,position,variant_base:0,heading:0,auxiliary_angle:0},||combat.shared_random_word())
    }

    ///40CE00/40CED0 use the shared 40F090 allocation and patch the lab
    ///steam's rise only on a successful allocation.
    pub(crate) fn spawn_pipe_steam(
        &mut self, model: i32, position: [i32; 3], phase: Option<i16>,
        combat: &mut CombatDirector,
    ) {
        use fighting_force_pc_core::pc_stage21_helicopter_strike::{allocate_model_effect, ModelEffect};
        let slot = allocate_model_effect(&mut self.pool, ModelEffect {
            model, position, variant_base: 0, heading: 0, auxiliary_angle: 0,
        }, || combat.shared_random_word());
        if let (Some(slot), Some(phase)) = (slot, phase) {
            self.pool.records[slot][0x1a..0x1c].copy_from_slice(&phase.to_le_bytes());
        }
    }

    ///435CC0 turning-bike tail, actual40F090 conditional one-word variant.
    pub(crate) fn bike_turn_smoke(&mut self,position:[i32;3],combat:&mut CombatDirector){
        self.vehicle_dust(position,combat);
    }

    /// PC 00410600: SLIDE1 samples Z then X (both mask31), then the
    /// shared model allocator draws the dust variant only when a slot exists.
    pub(crate) fn player_slide_dust(&mut self, position: [i32;2], combat: &mut CombatDirector) {
        use fighting_force_pc_core::pc_stage21_helicopter_strike::{allocate_model_effect,ModelEffect};
        let z=position[1].wrapping_add(((combat.shared_random_word()&31) as i32-16)<<16);
        let x=position[0].wrapping_add(((combat.shared_random_word()&31) as i32-16)<<16);
        allocate_model_effect(&mut self.pool,ModelEffect {model:0x367,position:[x,0,z],variant_base:0,heading:0,auxiliary_angle:0},||combat.shared_random_word());
    }

    /// One registered `0040bd30` or `0040bda0` object update.
    pub(crate) fn prop_motion(
        &mut self, exe: &[u8], state: &mut PropMotionState,
        callback: MotionCallback, combat: &mut CombatDirector,
    ) -> Result<(), String> {
        pc_prop_motion::tick(state, callback, &mut PropMotionHost {
            exe,
            pool: &mut self.pool.records,
            combat,
        })
    }

    /// One `0040eeb0` request from the code-9 prop callback.
    pub(crate) fn prop_hit_particle(
        &mut self, position: [i32; 3], heading: i16, combat: &mut CombatDirector,
    ) -> Result<(), String> {
        self.pool.spawn_car_with_source(position, heading, &mut CombatWords(combat))?;
        Ok(())
    }

    /// PC 0040f090 model366 used by the shared code17 machine response.
    pub(crate) fn machine_smoke(&mut self, position: [i32;3], combat: &mut CombatDirector) -> Result<(),String> {
        spawn_model_366(position, &mut self.pool.records, &mut CombatWords(combat))?;
        Ok(())
    }

    /// `0040f190` has no RNG draw even when the shared pool is full.
    pub(crate) fn prop_break_effect(&mut self, model: i32, position: [i32; 3]) {
        spawn_scene_model(&mut self.pool.records, model, position);
    }

    ///Authored Stage22 water/truck emitters share the existing111-row pool.
    pub(crate) fn stage22_water(&mut self,exe:&[u8],position:[i32;3],heading:i16,combat:&mut CombatDirector)->Result<Option<usize>,String>{
        fighting_force_pc_core::pc_stage22_demolition::spawn_water(exe,&mut self.pool.records,position,heading,||combat.shared_random_word())
    }
    pub(crate) fn stage22_truck_smoke(&mut self,position:[i32;3])->Option<usize>{
        fighting_force_pc_core::pc_stage22_demolition::spawn_truck_smoke(&mut self.pool.records,position)
    }

    /// `0040f1f0` draws five words only after a free effect slot is found.
    pub(crate) fn prop_fragment(
        &mut self, exe: &[u8], model: i32, position: [i32; 3],
        combat: &mut CombatDirector,
    ) -> Result<(), String> {
        spawn_fragment(exe, &mut self.pool.records, model, position, &mut CombatWords(combat))?;
        Ok(())
    }

    pub(crate) fn fixture_directed_fragment(&mut self,exe:&[u8],model:i32,position:[i32;3],heading:i16,
        combat:&mut CombatDirector) -> Result<(),String> {
        pc_car_final_effects::spawn_jeep_fragment(exe,&mut self.pool.records,model,position,heading,&mut CombatWords(combat))?;
        Ok(())
    }

    
    pub(crate) fn vehicle_body_transition(&mut self,exe:&[u8],position:[i32;2],heading:i16,combat:&mut CombatDirector)->Result<(),String>{
        fighting_force_pc_core::pc_vehicle_body_transition::spawn_first_transition_debris(exe,position[0],position[1],heading,
            &mut self.pool.records,&mut |_|Ok(combat.shared_random_word()))?;Ok(())
    }
    pub(crate) fn vehicle_body_final(&mut self,exe:&[u8],input:fighting_force_pc_core::pc_vehicle_body_40::Vehicle40FinalInput,
        combat:&mut CombatDirector)->Result<(),String>{
        fighting_force_pc_core::pc_vehicle_body_40::final_body_effects(exe,input,&mut self.pool.records,
            &mut |_|Ok(combat.shared_random_word()))?;Ok(())
    }

    ///Actual40EE10 allocator;247 subsequently uses the existing40B6E0 motion.
    pub(crate) fn firebox_fragment(&mut self,position:[i32;3],heading:i16,combat:&mut CombatDirector)->Option<usize>{
        fighting_force_pc_core::pc_firebox_fragment::spawn(&mut self.pool.records,position,heading,||combat.shared_random_word())
    }

    /// PC `0043f470` code-7 callback, sharing the live 111-record effect pool.
    pub fn window_hit(
        &mut self,
        bounds: &mut WindowBounds,
        object: &mut WindowObject,
        attacker_bonus: Option<&mut i16>,
        shared_feedback: &mut i32,
        combat: &mut CombatDirector,
        sounds: &mut SoundCueQueue,
    ) -> Result<bool, String> {
        let mut host = WindowHost {
            pool: &mut self.pool.records,
            shake: shared_feedback,
            combat,
            sounds,
        };
        pc_window_break::hit(Some(bounds), Some(object), true, attacker_bonus, &mut host)
    }

    /// HELCOP2's known shared prefix uses this same 111-slot effect pool.
    /// Model36f allocation consumes no random word; contact rescans live actors.
    pub(crate) fn helicopter_strike_prefix(
        &mut self, point: [i32; 2],
        ray: &[fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate; 8],
        impact: &[fighting_force_pc_core::pc_item_projectile_impacts::ActorImpactCandidate; 8],
    ) -> fighting_force_pc_core::pc_stage21_helicopter_strike::HelicopterStrikePlan {
        fighting_force_pc_core::pc_stage21_helicopter_strike::plan_helicopter_strike(
            &mut self.pool, point, ray, impact,
        )
    }

    pub(crate) fn helicopter_ground_flash(&mut self, point: [i32; 2]) -> Option<usize> {
        use fighting_force_pc_core::pc_stage21_helicopter_strike::{allocate_model_effect, ModelEffect};
        allocate_model_effect(&mut self.pool, ModelEffect {
            model: 0x36f, position: [point[0], 0, point[1]], variant_base: 0,
            heading: 0, auxiliary_angle: 0,
        }, || unreachable!("36f consumes no RNG"))
    }

    pub fn reset(&mut self, exe: &[u8]) -> Result<(), String> {
        self.pool = ImpactParticlePool::empty();
        self.action_effects = PlayerActionEffects::default();
        self.tables = Some(ImpactParticleTables::from_exe(exe)?);
        self.line_presentations.clear();self.jet_presentations.clear();
        Ok(())
    }

    /// The SHOOT1 ADT event calls PC 00411750 for either player or enemy.
    /// Its 16-slot action-effect ring is separate from impact particles.
    pub fn shot_action_effect(
        &mut self,
        actor_kind: i32,
        heading: u16,
        joint: [i32; 3],
        combat: &mut CombatDirector,
    ) -> Result<bool, String> {
        let actor_kind=i16::try_from(actor_kind).map_err(|_|"casing actor kind outside source short")?;
        self.action_effects.spawn_241_typed(fighting_force_pc_core::pc_player_action_effect::ShotCasingInput{
            actor_kind,heading,event_count:0,
        },joint,&mut CombatWords(combat))
    }

    ///411850: every SHOOT2 event emits a model242 shell into the SAME
    ///overwrite ring. This is visual ejection, not another firearm ray/ammo use.
    pub(crate) fn shotgun_action_effect(&mut self,actor_kind:i16,heading:u16,
        cached_joint:[i32;3],combat:&mut CombatDirector)->Result<usize,String>{
        self.action_effects.spawn_242_typed(fighting_force_pc_core::pc_player_action_effect::ShotgunCasingInput{
            actor_kind,heading,
        },cached_joint,&mut CombatWords(combat))
    }

    ///40EFD0 uses the SAME16-row ring as casings, with source's preincrement
    ///and exactlythree shared draws. Caller supplies pre-selection posed joint
    ///3 for type2 and2 otherwise, before the late skeletal preparation phase.
    pub(crate) fn grenade_arming_effect(&mut self,actor_kind:i32,heading:i16,joint:[i32;3],combat:&mut CombatDirector)
        ->fighting_force_pc_core::pc_grenade_explosion::FuseEffectSpawn{
        let words=std::array::from_fn(|_|combat.shared_random_word());
        fighting_force_pc_core::pc_grenade_explosion::spawn_arming_effect(&mut self.action_effects,actor_kind,heading,joint,words)
    }

    ///43C0D0 visits the16 overwrite-ring rows after the ordinary111 rows.
    ///241/242 share40C4C0 with bottle motion, but their bounces use fixed
    ///sound1E pitches and consume no random words. They persist until replaced.
    pub(crate) fn advance_action_effects(&mut self,exe:&[u8],sounds:&mut SoundCueQueue)->Result<(),String>{
        for row in &mut self.action_effects.records {
            let model=i32::from_le_bytes(row[..4].try_into().unwrap());
            if model==-1{continue}
            if !matches!(model,0x241|0x242){return Err(format!("action-effect ring model{model:x} lacks source update join"))}
            let effects=fighting_force_pc_core::pc_bouncing_item::tick_bouncer(exe,row)?;
            if let Some(sound)=effects.sound{sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);}
            if effects.random_bottle_sound.is_some(){return Err("casing callback unexpectedly requested bottle RNG".into())}
        }
        Ok(())
    }
    

    pub(crate) fn casing_points(&self)->Vec<ActionCasingView>{
        self.action_effects.records.iter().enumerate().filter_map(|(slot,row)|{
            (i32::from_le_bytes(row[..4].try_into().unwrap())==0x241).then(||ActionCasingView{slot,
                position:[4,8,12].map(|at|i32::from_le_bytes(row[at..at+4].try_into().unwrap()))})
        }).collect()
    }

    ///449000 mesh presentation inputs from the canonical overwrite ring.
    pub(crate) fn shotgun_casing_points(&self)->Vec<ShotgunCasingView>{
        self.action_effects.records.iter().enumerate().filter_map(|(slot,row)|{
            (i32::from_le_bytes(row[..4].try_into().unwrap())==0x242).then(||ShotgunCasingView{slot,
                position:[4,8,12].map(|at|i32::from_le_bytes(row[at..at+4].try_into().unwrap())),
                heading:u16::from_le_bytes(row[16..18].try_into().unwrap())})
        }).collect()
    }

    /// PC 0040db60 allocates explosion model 0x37d before its map callback.
    pub fn missile_explosion(&mut self, position: [i32; 3]) -> Option<usize> {
        pc_car_final_effects::spawn_scene_model(&mut self.pool.records, 0x37d, position)
    }

    /// 0040de60 allocates this effect before dispatching a non-pistol ray hit.
    pub fn projectile_spark(&mut self, position: [i32; 3]) -> Option<usize> {
        fighting_force_pc_core::pc_item_projectile_impacts::allocate_impact_spark(
            &mut self.pool, position,
        )
    }

    /// PC0040f190 allocates a zeroed scene effect, then0041cac0 writes
    /// its source actor owner at+1c. Keep the shared first-free pool owner.
    pub fn source_owned_blast(&mut self, model: i32, position: [i32; 3], owner: i16) -> Option<usize> {
        let slot = pc_car_final_effects::spawn_scene_model(&mut self.pool.records, model, position)?;
        self.pool.records[slot][0x1c..0x1e].copy_from_slice(&owner.to_le_bytes());
        Some(slot)
    }

    /// PC 0040db60 allocates BLAST1 (0x25b) at Y=0 after a floor impact.
    pub fn missile_ground_mark(&mut self, position: [i32; 3]) -> Option<usize> {
        pc_car_final_effects::spawn_scene_model(&mut self.pool.records, 0x25b, position)
    }

    /// PC 0040be60's 32 debris attempts at a falling-gate bounce. The two
    /// position draws always occur; the variant draw needs a free effect slot.
    pub fn gate_debris(
        &mut self,
        position: [i32; 2],
        combat: &mut CombatDirector,
    ) -> Result<usize, String> {
        let mut allocated = 0;
        for _ in 0..32 {
            let x_word = combat.shared_random_word();
            let z_word = combat.shared_random_word();
            let dx = (x_word & 0x3ff) as i32 - 0x200;
            let x = position[0]
                .wrapping_add(((dx >> 3).wrapping_add(dx)).wrapping_shl(16));
            let z = position[1]
                .wrapping_add(((z_word & 0xff) as i32 + 0x140).wrapping_shl(16));
            let (effect, _) = spawn_model_366(
                [x, 0, z], &mut self.pool.records, &mut CombatWords(combat),
            )?;
            allocated += usize::from(effect.slot.is_some());
        }
        Ok(allocated)
    }

    /// Developer capture: seed the same effect record at a chosen source age.
    pub fn fixture_blast(&mut self, position: [i32; 3], age: i16) -> Option<usize> {
        let slot = self.missile_ground_mark(position)?;
        self.pool.records[slot][0x16..0x18].copy_from_slice(&age.to_le_bytes());
        Some(slot)
    }

    pub fn fixture_explosion(&mut self, model_id: i32, position: [i32; 3], age: i16) -> Option<usize> {
        if model_id!=0x36f && fighting_force_pc_core::pc_effect_registry::explosion_style(model_id,age).is_err() {return None;}
        let slot = spawn_scene_model(&mut self.pool.records, model_id, position)?;
        self.pool.records[slot][0x16..0x18].copy_from_slice(&age.to_le_bytes());
        Some(slot)
    }

    pub fn blasts(&self) -> Vec<BlastView> {
        self.pool
            .records
            .iter()
            .enumerate()
            .filter_map(|(slot, row)| {
                matches!(i32::from_le_bytes(row[0..4].try_into().unwrap()), 0x25b | 0x25c).then(|| BlastView {
                    slot,
                    model_id: i32::from_le_bytes(row[0..4].try_into().unwrap()),
                    angles: [0x10,0x12,0x14].map(|at| i16::from_le_bytes(row[at..at+2].try_into().unwrap())),
                    position: [4, 8, 12]
                        .map(|at| i32::from_le_bytes(row[at..at + 4].try_into().unwrap())),
                    age: i16::from_le_bytes(row[0x16..0x18].try_into().unwrap()),
                })
            })
            .collect()
    }

    /// Registry-selected44B910/4459E0 billboards over the same effect rows.
    /// Style validation remains explicit at the renderer boundary (e.g37F).
    pub fn explosion_sprites(&self) -> Vec<ExplosionSpriteView> {
        self.pool.records.iter().enumerate().filter_map(|(slot, row)| {
            let model_id = i32::from_le_bytes(row[0..4].try_into().unwrap());
            matches!(fighting_force_pc_core::pc_effect_registry::draw(model_id),
                Ok(fighting_force_pc_core::pc_effect_registry::EffectDraw::ExplosionSprite
                    |fighting_force_pc_core::pc_effect_registry::EffectDraw::GiantExplosionSprite))
            .then(|| ExplosionSpriteView {
                slot,
                model_id,
                position: [4, 8, 12]
                    .map(|at| i32::from_le_bytes(row[at..at + 4].try_into().unwrap())),
                age: i16::from_le_bytes(row[0x16..0x18].try_into().unwrap()),
            })
        }).collect()
    }

    /// Read-only 00449110 smoke projection; pool remains the sole age owner.
    pub fn smoke_sprites(&self)->Vec<DebrisSpriteView>{
        self.pool.records.iter().enumerate().filter_map(|(slot,row)|{
            let model_id=i32::from_le_bytes(row[0..4].try_into().unwrap());
            fighting_force_pc_core::pc_smoke_style::style(model_id,0).map(|_|DebrisSpriteView{
                slot,model_id,position:[4,8,12].map(|at|i32::from_le_bytes(row[at..at+4].try_into().unwrap())),
                age:i16::from_le_bytes(row[22..24].try_into().unwrap())})
        }).collect()
    }

    ///00449110 point sprites: smoke366/367 and helicopter ground flash36f.
    pub fn debris_sprites(&self) -> Vec<DebrisSpriteView> {
        self.pool.records.iter().enumerate().filter_map(|(slot, row)| {
            let model_id = i32::from_le_bytes(row[0..4].try_into().unwrap());
            matches!(model_id, 0x366 | 0x367 | 0x368 | 0x36f | 0x36d | 0x369 | 0x36a | 0x370).then(|| DebrisSpriteView {
                slot,
                model_id,
                position: [4, 8, 12]
                    .map(|at| i32::from_le_bytes(row[at..at + 4].try_into().unwrap())),
                age: i16::from_le_bytes(row[0x16..0x18].try_into().unwrap()),
            })
        }).collect()
    }

    /// PC `0043c180` renders active type 0/1 through `00445640` and type 6
    /// through `004455b0`, and type7 through `0044c1b0`; same pool owner.
    pub fn impact_points(&self) -> Vec<ImpactPointView> {
        self.visible_points().collect()
    }

    /// Match each projected impact point to the motion which placed it
    /// there. A restored checkpoint needs no previous render or slot history.
    pub(crate) fn impact_streaks(&self) -> impl Iterator<Item=(ImpactPointView, [i32;3])> + '_ {
        self.visible_points().filter_map(|point| {
            let step = self.tables.as_ref()?.last_displacement(&self.pool.records[point.slot])?;
            Some((point, step))
        })
    }

    fn visible_points(&self) -> impl Iterator<Item=ImpactPointView> + '_ {
        self.pool.records.iter().enumerate().filter_map(|(slot, row)| {
            let kind = i32::from_le_bytes(row[0..4].try_into().unwrap());
            matches!(kind, 0 | 1 | 6 | 7).then(|| ImpactPointView {
                slot, kind,
                position: [4, 8, 12]
                    .map(|at| i32::from_le_bytes(row[at..at + 4].try_into().unwrap())),
                age: i16::from_le_bytes(row[0x1a..0x1c].try_into().unwrap()),
            })
        })
    }

    /// PC `0044b740` draws the eight-tick model-`0x25e` reaction blast.
    pub fn reaction_blasts(&self) -> Vec<ReactionBlastView> {
        self.pool.records.iter().enumerate().filter_map(|(slot, row)| {
            (i32::from_le_bytes(row[0..4].try_into().unwrap()) == 0x25e).then(|| ReactionBlastView {
                slot,
                position: [4, 8, 12]
                    .map(|at| i32::from_le_bytes(row[at..at + 4].try_into().unwrap())),
                angles: [0x10, 0x12, 0x14]
                    .map(|at| i16::from_le_bytes(row[at..at + 2].try_into().unwrap())),
                age: i16::from_le_bytes(row[0x16..0x18].try_into().unwrap()),
            })
        }).collect()
    }

    /// PC 0043ceb0 allocates two scene effects then sixteen wreck fragments.
    /// Its shared RNG calls are made in the same order as the original.
    pub fn car_final_break(
        &mut self,
        exe: &[u8],
        input: CarFinalBreakInput,
        combat: &mut CombatDirector,
    ) -> Result<usize, String> {
        let result = pc_car_final_effects::execute_final_break_effects(
            exe, input, &mut self.pool.records, &mut CombatWords(combat),
        )?;
        Ok(result.fragment_slots.iter().filter(|slot| slot.is_some()).count())
    }

    /// Apply the effect-pool calls from PC `0043d8c0` in source order.
    /// The callback's sound is queued by its caller before this function.
    pub fn jeep_breakup(
        &mut self,
        exe: &[u8],
        breakup: &JeepBreakup,
        object_position: [i32; 3],
        object_heading: i16,
        combat: &mut CombatDirector,
    ) -> Result<usize, String> {
        let result = pc_car_final_effects::execute_jeep_breakup_effects(
            exe,
            &mut self.pool.records,
            breakup.scene_models,
            object_position,
            object_heading,
            breakup.fragment_count,
            &mut CombatWords(combat),
        )?;
        Ok(result.fragment_slots.iter().filter(|slot| slot.is_some()).count())
    }

    /// Preserve the original thrown-actor particle pool and shared RNG order.
    /// The caller applies the returned audio, damage, and timer requests.
    pub fn thrown_actor_event(
        &mut self,
        event: ThrownActorEvent,
        combat: &mut CombatDirector,
    ) -> Result<ThrownActorOutcome, String> {
        pc_thrown_actor_callback::thrown_actor_callback(
            &mut self.pool,
            event,
            || combat.shared_random_word(),
        )
    }

    ///004106e0's timer-positive branch: allocate before drawing its one
    ///lifetime word.004323f0 supplies the posed joint-one world point.
    pub(crate) fn grabbed_throw_blood(&mut self, kind: i16, point: [i32;3],
        heading: u16, combat: &mut CombatDirector,
    ) {
        let Some(row) = self.pool.records.iter_mut().find(|row|
            i32::from_le_bytes(row[..4].try_into().unwrap()) == -1) else { return };
        *row = [0;36];
        row[..4].copy_from_slice(&i32::from(kind == 0x35).to_le_bytes());
        for (at, coordinate) in [(4,point[0]),(8,point[1]),(12,point[2])] {
            row[at..at+4].copy_from_slice(&coordinate.to_le_bytes());
        }
        row[16..18].copy_from_slice(&(heading & 0x7ff).to_le_bytes());
        let life = (combat.shared_random_word() & 0xf) as u16 + 0xc;
        row[32..34].copy_from_slice(&life.to_le_bytes());
    }

    ///43B480's actual40EF50: shared111pool, two draws only after allocation.
    pub(crate) fn opening_dust(&mut self,point:[i32;3],heading:i16,combat:&mut CombatDirector)->Option<usize>{
        fighting_force_pc_core::pc_stage15_opening::spawn_dust(&mut self.pool.records,point,heading,||combat.shared_random_word())
    }

    /// PC `00439a60`: fallback impact sound, then four actor-aware narrow
    /// and twelve wide particles at Hawk's posed contact joint.
    pub fn player_to_suit_hit(
        &mut self,
        exe: &[u8],
        actor_type: i16,
        joint_point: [i32; 3],
        victim: FixedPoint,
        attacker: FixedPoint,
        combat: &mut CombatDirector,
    ) -> Result<(usize, CombatSoundRequest), String> {
        let sound=self.unarmed_actor_voice(actor_type,combat);
        let allocated=self.unarmed_actor_particles(exe,actor_type,joint_point,victim,attacker,combat)?;
        Ok((allocated,sound))
    }
    pub(crate) fn unarmed_actor_voice(&mut self,actor_type:i16,combat:&mut CombatDirector)->CombatSoundRequest{
        pc_combat_audio::actor_impact_sound(actor_type,||combat.shared_random_word())
    }
    ///439A60 interleaves special-hand release and recovery before this batch.
    pub(crate) fn unarmed_actor_particles(&mut self,exe:&[u8],actor_type:i16,joint_point:[i32;3],
        victim:FixedPoint,attacker:FixedPoint,combat:&mut CombatDirector)->Result<usize,String>{
        let bearing = pc_collision_math::enemy_angle_and_distance(
            exe, victim.x >> 16, victim.z >> 16,
            attacker.x >> 16, attacker.z >> 16,
        )?.angle_u16 as i16;
        let mut allocated = 0;
        for (kind, count) in [(ImpactParticleKind::Narrow, 4), (ImpactParticleKind::Wide, 12)] {
            for _ in 0..count {
                allocated += usize::from(self.pool.spawn_actor_with_source(
                    kind, actor_type, joint_point, bearing, &mut CombatWords(combat),
                )?.is_some());
            }
        }
        Ok(allocated)
    }

    ///Shared 410510/410B30 ground impact: ordinary first-free pool, no RNG.
    pub(super) fn reaction_ground(&mut self, position:[i32;2]) {
        spawn_scene_model(&mut self.pool.records,0x25e,[position[0],0,position[1]]);
    }

    ///Reaction callbacks allocate actor-colored blood in their exact batch
    ///order. A full pool consumes no random words for that allocation.
    pub(super) fn reaction_blood(&mut self, kind:i16,point:[i32;3],heading:u16,
        narrow:usize,wide:usize,combat:&mut CombatDirector)->Result<(),String>{
        for (style,count) in [(ImpactParticleKind::Narrow,narrow),(ImpactParticleKind::Wide,wide)] {
            for _ in 0..count {self.pool.spawn_actor_with_source(style,kind,point,heading as i16,&mut CombatWords(combat))?;}
        }Ok(())
    }

    ///40CFE0 consumes its random decisions before this first-free allocation.
    ///Do not draw again or substitute an item/ring slot when the pool is full.
    pub(crate) fn spawn_cryo_steam(&mut self,position:[i32;3])->Option<usize>{
        spawn_scene_model(&mut self.pool.records,0x243,position)
    }
    pub(crate) fn cryo_steam(&self)->Vec<CryoSteamView>{
        self.pool.records.iter().enumerate().filter_map(|(slot,row)|{
            (i32::from_le_bytes(row[..4].try_into().unwrap())==0x243).then(||CryoSteamView{slot,
                position:[i32::from_le_bytes(row[4..8].try_into().unwrap()),i32::from_le_bytes(row[8..12].try_into().unwrap()),i32::from_le_bytes(row[12..16].try_into().unwrap())],
                age:i16::from_le_bytes(row[26..28].try_into().unwrap()),speed:i16::from_le_bytes(row[32..34].try_into().unwrap())})
        }).collect()
    }
    fn advance_cryo_steam(&mut self,slot:usize,opening:fighting_force_pc_core::pc_cryo_chamber::CryoOpening,
        combat:&mut CombatDirector){
        let row=&mut self.pool.records[slot];
        let mut steam=fighting_force_pc_core::pc_cryo_chamber::Steam{
            y:i32::from_le_bytes(row[8..12].try_into().unwrap()),speed:i16::from_le_bytes(row[32..34].try_into().unwrap()),
            age:i16::from_le_bytes(row[26..28].try_into().unwrap()),retired:false};
        fighting_force_pc_core::pc_cryo_chamber::advance_steam(opening,&mut steam,||combat.shared_random_word());
        row[8..12].copy_from_slice(&steam.y.to_le_bytes());row[32..34].copy_from_slice(&steam.speed.to_le_bytes());
        row[26..28].copy_from_slice(&steam.age.to_le_bytes());
        if steam.retired{row[..4].copy_from_slice(&(-1i32).to_le_bytes());}
    }

    ///0042b060's four plain narrow then four plain wide allocations.
    /// Sound, damage, reaction and004336e0 draws remain with the caller.
    pub(super) fn enemy_joint_particles(&mut self, origin: [i32;3], heading: i16,
        combat: &mut CombatDirector) -> Result<(),String> {
        for kind in [ImpactParticleKind::Narrow,ImpactParticleKind::Wide] {
            for _ in 0..4 {self.pool.spawn_with_source(kind,origin,heading,&mut CombatWords(combat))?;}
        }
        Ok(())
    }

    /// PC `0042b060`: two sound draws, eight plain particles at Hawk's X/Z
    /// and the suit joint Y, then the ordinary reaction and contact draws.
    pub fn suit_to_player_hit(
        &mut self,
        origin: [i32; 3],
        heading: i16,
        choose_reaction: bool,
        combat: &mut CombatDirector,
    ) -> Result<(Option<u32>, CombatSoundRequest), String> {
        let sound = pc_combat_audio::actor_impact_sound(0,
            || combat.shared_random_word());
        for kind in [ImpactParticleKind::Narrow, ImpactParticleKind::Wide] {
            for _ in 0..4 {
                self.pool.spawn_with_source(kind, origin, heading, &mut CombatWords(combat))?;
            }
        }
        let reaction = choose_reaction.then(|| combat.shared_random_word());
        let _ = combat.shared_random_word();
        Ok((reaction, sound))
    }

    /// PC 0042b4d0: an enemy held weapon hit selects the victim's impact sample,
    /// then requests eight narrow and 32 wide particles at the weapon point.
    pub fn enemy_held_to_player_hit(
        &mut self,
        victim: crate::content::CharacterId,
        point: [i32; 3],
        player_heading: u16,
        glass_fragment_model: Option<i32>,
        combat: &mut CombatDirector,
    ) -> Result<(usize, CombatSoundRequest), String> {
        let kind=victim.player_source_kind()
            .ok_or_else(||format!("secondary contact victim {victim:?} is not a selected player"))?;
        let sound = pc_combat_audio::actor_impact_sound(kind,
            || combat.shared_random_word());
        let mut allocated = 0;
        if let Some(model) = glass_fragment_model {
            // `0042b4d0` requests the fixed bottle-break sound before its
            // twelve `0040ed70` allocations and ordinary impact particles.
            for _ in 0..12 {
                allocated += usize::from(self.pool.spawn_glass_fragment(model, point,
                    ((player_heading ^ 0x400) as i16).wrapping_sub(0x200),
                    &mut CombatWords(combat))?.is_some());
            }
        }
        for (kind, count) in [(ImpactParticleKind::Narrow, 8), (ImpactParticleKind::Wide, 32)] {
            for _ in 0..count {
                allocated += usize::from(self.pool.spawn_with_source(
                    kind, point, (player_heading ^ 0x400) as i16, &mut CombatWords(combat),
                )?.is_some());
            }
        }
        Ok((allocated, sound))
    }

    /// PC `0040f7f0`: after the item-pool impact flash, allocate four narrow
    /// and twelve wide actor particles, then select the victim's hit sound.
    /// The caller owns the flash and the later reaction draw.
    pub fn pistol_actor_hit(
        &mut self,
        actor_type: i16,
        position: [i32; 3],
        projectile_heading: u16,
        combat: &mut CombatDirector,
    ) -> Result<(usize, CombatSoundRequest), String> {
        let mut allocated = 0;
        for (kind, count) in [(ImpactParticleKind::Narrow, 4), (ImpactParticleKind::Wide, 12)] {
            for _ in 0..count {
                allocated += usize::from(self.pool.spawn_actor_with_source(
                    kind, actor_type, position, projectile_heading as i16,
                    &mut CombatWords(combat),
                )?.is_some());
            }
        }
        let sound = pc_combat_audio::actor_impact_sound(actor_type,
            || combat.shared_random_word());
        Ok((allocated, sound))
    }

    ///40A2E0 uses the item's original XYZ and11-bit heading. Each of12
    ///attempts allocates before its3 RNG draws; a full pool consumes none.
    pub(crate) fn free_bottle_fragments(&mut self,model:i32,position:[i32;3],heading:i16,
        combat:&mut CombatDirector)->Result<usize,String>{
        let mut allocated=0;
        for _ in 0..12 {
            allocated+=usize::from(self.pool.spawn_glass_fragment(model,position,heading,
                &mut CombatWords(combat))?.is_some());
        }
        Ok(allocated)
    }

    /// PC `0043a8f0`: after the held-item flash, select the victim sound,
    /// allocate model-specific glass on a bottle break, then emit the usual
    /// eight narrow and 32 wide actor-aware particles.
    pub fn held_bat_actor_hit(
        &mut self,
        actor_type: i16,
        position: [i32; 3],
        actor_heading: u16,
        glass_fragment_model: Option<i32>,
        combat: &mut CombatDirector,
    ) -> Result<(usize, CombatSoundRequest), String> {
        let sound=self.held_actor_voice(actor_type,combat);
        let allocated=self.held_actor_particles(actor_type,position,actor_heading,glass_fragment_model,combat)?;
        Ok((allocated,sound))
    }
    ///43A8F0's408BE0 precedes victim special-hand release and item wear.
    pub(crate) fn held_actor_voice(&mut self,actor_type:i16,combat:&mut CombatDirector)->CombatSoundRequest{
        pc_combat_audio::actor_impact_sound(actor_type,||combat.shared_random_word())
    }
    ///The caller completes432250,17,attacker wear and72 before this glass
    ///and8+32 particle batch. This has no victim action/death policy.
    pub(crate) fn held_actor_particles(&mut self,actor_type:i16,position:[i32;3],actor_heading:u16,
        glass_fragment_model:Option<i32>,combat:&mut CombatDirector)->Result<usize,String>{
        let heading = (actor_heading ^ 0x400) as i16;
        let mut allocated = 0;
        if let Some(model) = glass_fragment_model {
            for _ in 0..12 {
                allocated += usize::from(self.pool.spawn_glass_fragment(
                    model, position, heading.wrapping_sub(0x200),
                    &mut CombatWords(combat),
                )?.is_some());
            }
        }
        for (kind, count) in [(ImpactParticleKind::Narrow, 8), (ImpactParticleKind::Wide, 32)] {
            for _ in 0..count {
                allocated += usize::from(self.pool.spawn_actor_with_source(
                    kind, actor_type, position, heading, &mut CombatWords(combat),
                )?.is_some());
            }
        }
        Ok(allocated)
    }

    /// PC 00439440: the victim sound precedes the four narrow and twelve
    /// wide actor-aware particles. This differs from 0040f7f0's order.
    pub fn free_item_actor_hit(
        &mut self, actor_type: i16, position: [i32; 3], actor_heading: u16,
        combat: &mut CombatDirector,
    ) -> Result<(usize, CombatSoundRequest), String> {
        let sound = self.free_item_voice(actor_type,combat);
        let allocated = self.free_item_particles(actor_type,position,actor_heading,combat)?;
        Ok((allocated,sound))
    }

    ///39440 selects the victim voice before writing its reaction. Callers
    ///may interleave those synchronous state writes before particle allocation.
    pub(crate) fn free_item_voice(&mut self,actor_type:i16,combat:&mut CombatDirector)->CombatSoundRequest {
        pc_combat_audio::actor_impact_sound(actor_type,||combat.shared_random_word())
    }
    ///39440 passes the victim's full16-bit heading (11-bit heading<<5),
    ///then allocates four narrow followed by twelve wide actor particles.
    pub(crate) fn free_item_particles(&mut self,actor_type:i16,position:[i32;3],heading_full:u16,
        combat:&mut CombatDirector)->Result<usize,String>{
        let mut allocated=0;
        for(kind,count)in [(ImpactParticleKind::Narrow,4),(ImpactParticleKind::Wide,12)]{
            for _ in 0..count{allocated+=usize::from(self.pool.spawn_actor_with_source(
                kind,actor_type,position,heading_full as i16,&mut CombatWords(combat))?.is_some());}
        }
        Ok(allocated)
    }

    /// PC `0043ceb0` and `0043d8c0` both call `0040eeb0` eight times
    /// after their item-pool flash, using the same shared effect records.
    pub fn body_debris(
        &mut self,
        position: [i32; 3],
        heading: i16,
        combat: &mut CombatDirector,
    ) -> Result<usize, String> {
        let mut allocated = 0;
        for _ in 0..8 {
            allocated += usize::from(self.pool.spawn_car_with_source(
                position, heading, &mut CombatWords(combat),
            )?.is_some());
        }
        Ok(allocated)
    }

    /// PC `0043ceb0`: first car model transition emits 24 lower and 16
    /// upper model-`0x366` pieces, using the object heading and shared RNG.
    pub fn car_dented_transition(
        &mut self,
        exe: &[u8],
        object: FixedPoint,
        heading: i16,
        combat: &mut CombatDirector,
    ) -> Result<usize, String> {
        let result = pc_car_transition_effects::spawn_transition_effects(
            exe, object.x, object.z, heading, &mut self.pool.records,
            &mut CombatWords(combat),
        )?;
        Ok(result.effects.iter().filter(|effect| effect.slot.is_some()).count())
    }

    /// Apply the ordered visual/RNG requests from the PC code-6 box callback.
    /// Item-pool allocation and audio belong to their respective Bevy systems.
    pub fn metal_box_events(
        &mut self,
        exe: &[u8],
        events: &mut [BoxEvent],
        combat: &mut CombatDirector,
        sounds: &mut SoundCueQueue,
        box_position: [i32; 3],
    ) -> Result<Option<i32>, String> {
        let mut source = CombatWords(combat);
        let mut pickup = None;
        for event in events {
            match event {
                BoxEvent::Impact(..) => {} // WorldItems allocated it before this event pass.
                BoxEvent::Sound(id, volume, pitch) => sounds.push(*id, *volume, *pitch),
                BoxEvent::Debris(x, y, z, heading) => {
                    self.pool.spawn_car_with_source([*x, *y, *z], *heading as i16, &mut source)?;
                }
                BoxEvent::BreakEffect(model, x, y, z) => {
                    spawn_scene_model(&mut self.pool.records, *model, [*x, *y, *z]);
                }
                BoxEvent::RandomDebris(model) => {
                    *model = 0x386 + (source.draw(DrawSource::BoxBreakFragment)? & 3) as i32;
                    spawn_fragment(exe, &mut self.pool.records, *model, box_position, &mut source)?;
                }
                BoxEvent::Item(model, ..) => {
                    // Only BOXMETL2's random pickup consumes this draw.
                    if (0x24b..=0x24d).contains(model) {
                        *model = 0x24b + (source.draw(DrawSource::BoxBreakItem)? % 3) as i32;
                    }
                    pickup = Some(*model);
                }
            }
        }
        Ok(pickup)
    }

    pub fn fragments(&self) -> Vec<ModelFragmentView> {
        pc_car_final_effects::model_fragment_views(&self.pool.records)
    }

    pub(crate) fn line_presentations(&self)->&[fighting_force_pc_core::pc_line_effect::LineView] {&self.line_presentations}

    pub(crate) fn jet_presentations(&self)->&[fighting_force_pc_core::pc_jet_trail::JetTrailView]{&self.jet_presentations}
    pub(crate) fn jet_projectile(&self,slot:usize)->Result<fighting_force_pc_core::pc_item_projectile::Projectile,String>{
        Ok(fighting_force_pc_core::pc_jet_trail::projectile(self.pool.records.get(slot).ok_or("Jet projectile slot outside pool")?))
    }

    fn capture_source_lines(&mut self) {
        self.jet_presentations=fighting_force_pc_core::pc_jet_trail::views(&self.pool.records);
        self.line_presentations=fighting_force_pc_core::pc_line_effect::views(&self.pool.records);
    }

    pub(crate) fn owned_blast_record_owner(&self, slot:usize)->Result<i16,String> {
        let row=self.pool.records.get(slot).ok_or("BLAST2 record slot outside pool")?;
        Ok(i16::from_le_bytes(row[0x1c..0x1e].try_into().unwrap()))
    }

    pub(crate) fn advance_with_owned_blasts(&mut self, combat: &mut CombatDirector,
        exe: &[u8], blast: impl FnMut(&mut Self, &mut CombatDirector,
            usize, fighting_force_pc_core::pc_owned_blast::BlastStep)->Result<(),String>) -> Result<(),String> {
        self.advance_with_callbacks(combat,exe,blast,|_,_,_,_|Err("moving Jet trail needs synchronous projectile host".into()))
    }
    /// One shared dispatcher loop. Callbacks may allocate into this pool;
    /// later slots update this tick, reused earlier slots wait until next tick.
    pub(crate) fn advance_with_callbacks(&mut self, combat:&mut CombatDirector,exe:&[u8],
        blast:impl FnMut(&mut Self,&mut CombatDirector,usize,fighting_force_pc_core::pc_owned_blast::BlastStep)->Result<(),String>,
        jet:impl FnMut(&mut Self,&mut CombatDirector,usize,[i32;3])->Result<(),String>)->Result<(),String>{
        self.advance_with_cryo_callbacks(combat,exe,None,blast,jet)
    }
    pub(crate) fn advance_with_cryo_callbacks(&mut self, combat:&mut CombatDirector,exe:&[u8],
        opening:Option<fighting_force_pc_core::pc_cryo_chamber::CryoOpening>,
        mut blast:impl FnMut(&mut Self,&mut CombatDirector,usize,fighting_force_pc_core::pc_owned_blast::BlastStep)->Result<(),String>,
        mut jet:impl FnMut(&mut Self,&mut CombatDirector,usize,[i32;3])->Result<(),String>)->Result<(),String>{
        let tables=self.tables.clone().ok_or("PC effect tables not loaded")?;
        self.capture_source_lines();
        for slot in 0..self.pool.records.len(){
            match i32::from_le_bytes(self.pool.records[slot][..4].try_into().unwrap()){
                0x243=>self.advance_cryo_steam(slot,opening.ok_or("cryo steam has no shared opening owner")?,combat),
                0x25c=>{let step=fighting_force_pc_core::pc_owned_blast::prepare(exe,&mut self.pool.records[slot])?;
                    blast(self,combat,slot,step)?;}
                0x36b=>fighting_force_pc_core::pc_jet_trail::retire_idle(&mut self.pool.records[slot])?,
                0x36c=>{let point=fighting_force_pc_core::pc_jet_trail::prepare(&mut self.pool.records[slot])?;
                    if let Some(point)=point{jet(self,combat,slot,point)?;}
                    fighting_force_pc_core::pc_jet_trail::finish(&mut self.pool.records[slot]);}
                _=>{tables.tick_slot_with_source(&mut self.pool,slot,&mut CombatWords(combat))?;}
            }
        }
        Ok(())
    }

    pub fn advance(&mut self, combat: &mut CombatDirector) -> Result<(), String> {
        if self.tables.is_none() {return Err("PC effect tables not loaded".into());}
        self.capture_source_lines();
        let tables = self.tables.as_ref().expect("effect tables checked");
        for slot in 0..self.pool.records.len(){
            match i32::from_le_bytes(self.pool.records[slot][..4].try_into().unwrap()){
                0x36b=>fighting_force_pc_core::pc_jet_trail::retire_idle(&mut self.pool.records[slot])?,
                0x36c=>return Err("moving Jet trail needs synchronous projectile host".into()),
                0x243=>return Err("cryo steam requires shared opening owner".into()),
                _=>{tables.tick_slot_with_source(&mut self.pool,slot,&mut CombatWords(combat))?;}
            }
        }

        Ok(())
    }
}

/// PC 00440d40 dispatches effects after actor and stage work. Newly spawned
/// debris receives its first ordinary motion callback in this same pass.
pub fn advance_world_effects(
    mut effects: ResMut<WorldEffects>,
    mut combat: ResMut<CombatDirector>,
    mut blast_host: crate::game::world_effect_blast_host::BlastContext,
    cryo: Option<Res<crate::cryo_chamber_host::CryoChamberRuntime>>,
) {
    if let Err(error) = blast_host.advance(&mut effects, &mut combat,cryo.as_deref().map(|cryo|cryo.opening)) {
        error!("PC world effect update: {error}");
    }
}


















#[path = "world_effects_cinematic.rs"]
mod cinematic;



#[path = "world_effects_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::WorldEffectsSnapshot;
