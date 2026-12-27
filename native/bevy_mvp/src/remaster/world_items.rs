//! Ground items and hand ownership. PC record layouts stay in the content loader.
use super::super::car_breakout::CarBreakoutPlan;
use super::super::world_collision::FixedPoint;
use super::free_item_motion::FreeItemMotion;
use super::held_item_actions::HeldAnimation;
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_bouncing_item::BouncingItemEffects,
    pc_collision::RuntimeShape,
    pc_falling_effect::FallingEffect,
    pc_item_consumables::{ConsumableEffect, ConsumableItem, PlayerConsumableState, apply_selected_consumable},
    pc_item_acquisition::{AcquisitionState, apply_acquisition_state, begin_acquisition},
    pc_missile_motion::{MissileState, MissileTick},
    pc_missile_spawn::MissileSpawn,
    pc_object_interactions::{NearbyActor, NearbyItem, WORLD_ITEM_SLOTS, first_nearby_item},
    pc_stage_progression::PRUNE_ITEM_Z,
};

///Readonly binding capability, supplied by actual loaded player content.
///The equipment selector owns the source rule, never an inferred clip fallback.
pub trait PlayerIdleBank {
    fn idle_action_name(&self,slot:u16)->Option<&str>;
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PlayerIdleAction<'a>{pub slot:u16,pub clip:&'a str}

#[derive(Clone, Copy, Debug)]
pub struct GroundItemSpawn {
    pub model_id: i32,
    pub position: FixedPoint,
    pub use_count: i16,
    pub heading: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemLocation {
    Ground,
    Held,
    /// Released by 00432330 with horizontal speed four at record +0x18.
    /// The nearby selector can acquire a settled item only while uses remain.
    Dropped,
    /// Source-specific moving parts; wheels become pickups when they settle.
    LoosePart,
    /// PC 0040e0d0 allocates rockets in the same 64-record item pool.
    InFlight,
    ///Source point smoke; the actual callback selects small16/large64
    ///phase/Y motion. Both use the same physical slot and age owner.
    Smoke,
    /// PC 00431370 allocates models 0x361/0x362 in the shared item pool.
    /// Their 0040a2a0 callback advances a six-frame FXSPRITE flash.
    ImpactFlash { frame: u8 },
    /// Source 00409f70 floating bonus text; never an available pickup.
    ScorePopup { age: i16 },
    /// Scripted arrivals use the same pool and snapshot ownership as pickups.
    HoverBike { flight: fighting_force_pc_core::pc_hover_bike_motion::HoverBikeFlight,
        rider_slot: Option<u8>, engine_started: bool },
    Removed,
}

#[derive(Clone, Copy, Debug)]
pub struct SmokeState {
    pub fall_phase: i16,
}

#[derive(Clone, Copy, Debug)]
pub struct SourceItemSpawn {
    pub y_fixed: i32,
    pub heading: i16,
    pub field_12: Option<i16>,
    pub field_18: Option<i16>,
    pub field_20: Option<i16>,
    pub field_22: Option<i16>,
}

#[derive(Clone, Copy, Debug)]
pub struct WorldItem {
    pub model_id: i32,
    pub position: FixedPoint,
    pub y_fixed: i32,
    pub heading: i16,
    pub use_count: i16,
    /// PC item short +0x1e; free-item collision count, distinct from uses +0x16.
    pub bounce_count: i16,
    pub location: ItemLocation,
    pub free_motion: Option<FreeItemMotion>,
    pub missile: Option<MissileState>,
    pub smoke: Option<SmokeState>,
    ///Callback-selected window/paper motion; never shares an actor clock.
    pub scene_debris:Option<fighting_force_pc_core::pc_scene_debris::SceneDebris>,
    /// Source allocator fields retained for later free-item motion/rendering.
    pub source_spawn: Option<SourceItemSpawn>,
}

impl WorldItem {
    ///Source449620 draws the CURRENT+12 angle updated by40A2E0. When
    ///free motion owns the row, allocator metadata is not a live angle copy.
    pub(crate) fn presentation_pitch(&self)->i16{
        if let Some(state)=self.scene_debris{return state.angles()[0]}
        self.free_motion.as_ref().map_or_else(||self.source_spawn.and_then(|v|v.field_12).unwrap_or(0),|motion|motion.tilt_angle())
    }
    pub(crate) fn presentation_roll(&self)->i16{self.scene_debris.map_or(0,|state|state.angles()[1])}
    /// PC pool word +8 is height for a free item and sentinel1 when held.
    /// Keep the ownership enum authoritative even for older saved held rows.
    pub fn source_state(&self) -> i32 {
        if self.location == ItemLocation::Held {1} else {self.y_fixed}
    }

    /// Ground health and score rows still run their generic lifetime callback.
    pub(crate) fn is_ground_consumable(&self) -> bool {
        self.location == ItemLocation::Ground && self.has_consumable_lifetime()
    }

    pub(crate) fn has_consumable_lifetime(&self) -> bool {
        (0x24b..=0x255).contains(&self.model_id)
    }

    pub(crate) fn set_bounce_count(&mut self,value:i16){
        self.bounce_count=value;if let Some(motion)=self.free_motion.as_mut(){motion.set_bounce_count(value);}
    }
    ///Held inventory and its retained physical row name the same source use
    ///word. Keep both views coherent when a held action spends ammunition.
    pub(crate) fn set_use_count(&mut self,value:i16){
        self.use_count=value;if let Some(motion)=self.free_motion.as_mut(){motion.set_use_count(value);}
    }
    ///Acquisition changes source Y to1, retaining every other physics field.
    ///Items genuinely allocated held may still have no physical owner yet.
    pub(crate) fn mark_acquired(&mut self){
        self.location=ItemLocation::Held;self.y_fixed=1;
        if matches!(self.model_id,0x200..=0x202){self.ensure_bouncer_motion().mark_held();return;}
        if let Some(motion)=self.free_motion.as_mut(){
            motion.set_model_id(self.model_id);motion.set_use_count(self.use_count);
            motion.set_bounce_count(self.bounce_count);motion.mark_held();
            self.heading=motion.heading();
        }
    }
    fn ensure_bouncer_motion(&mut self)->&mut FreeItemMotion {
        self.free_motion.get_or_insert_with(||{
            let mut motion=FreeItemMotion::bouncer(self.model_id,
                [self.position.x,self.y_fixed,self.position.z],self.heading,self.use_count);
            motion.set_bounce_count(self.bounce_count);motion
        })
    }

    /// The source mutates one pool row even if the item was just released.
    /// Update the private free-motion copy used by the next source tick too.
    pub fn change_model(&mut self, model_id: i32) {
        self.model_id = model_id;
        if let Some(motion) = &mut self.free_motion {
            motion.set_model_id(model_id);
        }
    }
}

#[derive(Resource, Default, Clone)]
pub struct WorldItems {
    pub slots: Vec<WorldItem>,
    pub(crate) vending_spray_cursor: u8,
    /// Final coordinates of absent actors, still read by source homing slots.
    retired_guidance_targets: std::collections::BTreeMap<u8,[i32;2]>,
}

impl WorldItems {
    ///0042cce0 commands17/18 allocate before consuming one RNG word.
    /// Returning None on pool exhaustion leaves the RNG untouched.
    pub fn spawn_hover_bike(
        &mut self, pattern: fighting_force_pc_core::pc_hover_bike_spawn::WavePattern,
        remaining: usize, row: [i16; 6], mut random_word: impl FnMut() -> u16,
    ) -> Result<Option<usize>, String> {
        if remaining == 0 { return Err("hover-bike wave has no remaining row".into()); }
        if !self.has_free_slot() { return Ok(None); }
        let request = fighting_force_pc_core::pc_hover_bike_spawn::launch_request(
            pattern, remaining, row, random_word())?;
        Ok(Some(self.allocate_first_free(WorldItem {
            model_id: request.model,
            position: FixedPoint { x: request.position[0], z: request.position[2] },
            y_fixed: request.position[1], heading: request.heading,
            use_count: 0, bounce_count: 0,
            location: ItemLocation::HoverBike { flight: request.into(), rider_slot: None, engine_started: false },
            free_motion: None, missile: None, smoke: None, scene_debris:None, source_spawn:None,
        })))
    }

    /// One callback, called by the item-pool host in slot order. Actor creation,
    /// script unlock and audio remain explicit effects owned by that host.
    pub fn advance_hover_bike(
        &mut self, slot: usize, exe: &[u8], tick: i32,
        rider: Option<fighting_force_pc_core::pc_hover_bike_motion::RiderPose>,
    ) -> Result<fighting_force_pc_core::pc_hover_bike_motion::FlightEffects, String> {
        use fighting_force_pc_core::pc_hover_bike_motion::{advance, FlightPhase};
        let item = self.slots.get_mut(slot).ok_or("hover-bike slot outside pool")?;
        let ItemLocation::HoverBike { mut flight, rider_slot, engine_started } = item.location else {
            return Err("item slot is not a hover-bike".into());
        };
        let effects = advance(exe, &mut flight, tick, rider)?;
        item.model_id = flight.model();
        item.position = FixedPoint { x: flight.position[0], z: flight.position[2] };
        item.y_fixed = flight.position[1];
        item.heading = flight.heading;
        item.location = if flight.phase == FlightPhase::Removed { ItemLocation::Removed }
            else { ItemLocation::HoverBike { flight, rider_slot, engine_started } };
        Ok(effects)
    }

    pub fn attach_hover_bike_rider(&mut self, slot: usize, rider: u8) -> Result<(), String> {
        let item = self.slots.get_mut(slot).ok_or("hover-bike slot outside pool")?;
        let ItemLocation::HoverBike { rider_slot, .. } = &mut item.location else {
            return Err("item slot is not a hover-bike".into());
        };
        *rider_slot = Some(rider);
        Ok(())
    }

    pub(crate) fn set_pickup_launch(&mut self, slot: usize, speed: i16, vertical: i16) {
        let item = &mut self.slots[slot];
        if let Some(motion) = &mut item.free_motion { motion.set_launch(speed, vertical); }
        if let Some(source) = &mut item.source_spawn {
            source.field_18 = Some(speed); source.field_20 = Some(vertical);
        }
    }
    pub(crate) fn set_pickup_heading(&mut self, slot: usize, heading: i16) {
        let item = &mut self.slots[slot]; item.heading = heading;
        if let Some(motion) = &mut item.free_motion { motion.set_heading(heading); }
        if let Some(source) = &mut item.source_spawn { source.heading = heading; }
    }

    /// `00431290` allocates scripted actor inventory into the first free
    /// record. Field +8 is one while held; the hand link lives on the actor.
    pub fn spawn_actor_held_item(
        &mut self, model_id: i32, use_count: i16, position: FixedPoint,
    ) -> Option<usize> {
        if !self.slots.iter().any(|item| item.location == ItemLocation::Removed)
            && self.slots.len() >= WORLD_ITEM_SLOTS { return None; }
        Some(self.allocate_first_free(WorldItem {
            model_id, position, y_fixed: 1, heading: 0, use_count, bounce_count: 0,
            location: ItemLocation::Held,
            free_motion: None, missile: None, smoke: None, scene_debris:None, source_spawn:None,
        }))
    }

    pub fn release_actor_item(&mut self, slot: usize, point: [i32; 3]) -> Result<(), String> {
        let item = self.slots.get_mut(slot).ok_or("held item outside PC pool")?;
        // 00432330 can name the same pool slot in both hands. It writes
        // the right point and then overwrites it with the left point.
        item.position = FixedPoint { x: point[0], z: point[2] };
        item.y_fixed = point[1];
        item.location = ItemLocation::Dropped;
        if matches!(item.model_id,0x200..=0x202) {
            item.ensure_bouncer_motion().release_at(point);return Ok(());
        }
        if let Some(motion)=item.free_motion.as_mut(){
            motion.set_model_id(item.model_id);motion.set_use_count(item.use_count);
            motion.set_bounce_count(item.bounce_count);motion.release_at(point);
            item.heading=motion.heading();return Ok(());
        }
        let mut motion = FreeItemMotion::released(item.model_id, point, item.heading, item.use_count);
        motion.set_bounce_count(item.bounce_count);
        item.free_motion = Some(motion);
        Ok(())
    }

    /// PC 0044e970 releases a right-hand item at posed joint 3. The shared
    /// free-item callback owns its later flight and collision.
    pub fn throw_right_item(&mut self, slot: usize, point: [i32; 3], actor_heading: i16, speed: i16, owner: i16) -> Result<(), String> {
        let item = self.slots.get_mut(slot).ok_or("thrown item outside PC pool")?;
        if item.location != ItemLocation::Held { return Err("throw targets a non-held item".into()) }
        item.position = FixedPoint { x: point[0], z: point[2] };
        item.y_fixed = point[1];
        item.heading = actor_heading.wrapping_shl(5);
        item.location = ItemLocation::Dropped;
        if matches!(item.model_id,0x200..=0x202) {
            item.ensure_bouncer_motion().throw_at(point,actor_heading,speed,owner);return Ok(());
        }
        if let Some(motion)=item.free_motion.as_mut(){
            motion.set_model_id(item.model_id);motion.set_use_count(item.use_count);
            motion.set_bounce_count(item.bounce_count);motion.throw_at(point,actor_heading,speed,owner);
            return Ok(());
        }
        let mut motion = FreeItemMotion::thrown(item.model_id, point, actor_heading, item.use_count, speed, owner);
        motion.set_bounce_count(item.bounce_count);
        item.free_motion = Some(motion);
        Ok(())
    }

    pub fn reset(&mut self, spawns: &[GroundItemSpawn]) {
        self.vending_spray_cursor = 0;
        self.clear_retired_guidance_targets();
        self.slots = spawns
            .iter()
            .map(|spawn| WorldItem {
                model_id: spawn.model_id,
                position: spawn.position,
                y_fixed: 0,
                heading: spawn.heading,
                use_count: spawn.use_count,
                bounce_count: 0,
                location: ItemLocation::Ground,
                free_motion: None,
                missile: None,
                smoke: None,
                scene_debris:None, source_spawn:None,
            })
            .collect();
    }

    /// `00431160` places a corpse consumable in the first free item slot.
    /// Its model family `0x24b..0x254` starts with 300 use-count ticks.
    pub fn spawn_corpse_drop(&mut self, model_id: i32, position: FixedPoint, heading: i16) -> Result<usize, String> {
        if !self.slots.iter().any(|item| item.location == ItemLocation::Removed)
            && self.slots.len() >= WORLD_ITEM_SLOTS
        {
            return Err("PC item pool has no free slot for corpse drop".into());
        }
        Ok(self.allocate_first_free(WorldItem {
            model_id,
            position,
            y_fixed: 0,
            heading,
            use_count: if (0x24b..=0x254).contains(&model_id) { 300 }
                else { i16::from(fighting_force_pc_core::pc_stage_initial_state::item_default_use_count(model_id as i16)) },
            bounce_count: 0,
            location: ItemLocation::Ground,
            free_motion: None,
            missile: None,
            smoke: None,
            scene_debris:None, source_spawn:None,
        }))
    }

    /// Reserve the first free PC item record for 0040e0d0. A full pool
    /// produces no missile or launch sound, as in the original allocator.
    pub fn spawn_missile(&mut self, spawn: MissileSpawn) -> Option<usize> {
        if !self.slots.iter().any(|item| item.location == ItemLocation::Removed)
            && self.slots.len() >= WORLD_ITEM_SLOTS
        {
            return None;
        }
        Some(self.allocate_first_free(WorldItem {
            model_id: spawn.model_id,
            position: FixedPoint { x: spawn.position[0], z: spawn.position[2] },
            y_fixed: spawn.position[1],
            heading: spawn.heading,
            use_count: 0,
            bounce_count: 0,
            location: ItemLocation::InFlight,
            free_motion: None,
            missile: Some(MissileState::from(spawn)),
            smoke: None,
            scene_debris:None, source_spawn:None,
        }))
    }

    /// Guided launches require actual current Body coordinates or a final
    /// retired coordinate. Never initialize from selector defaults/origin.
    pub fn spawn_missile_targeted(&mut self, spawn: MissileSpawn, current_target: Option<[i32; 2]>) -> Result<Option<usize>, String> {
        if !(-1..8).contains(&spawn.target_actor) {
            return Err("missile target outside source actor slots".into());
        }
        if spawn.target_actor != -1 && current_target.or_else(||self.retired_guidance_target(spawn.target_actor)).is_none() {
            return Err("guided launch requires actual target-slot coordinates".into());
        }
        Ok(self.spawn_missile(spawn))
    }

    /// One coordinate owner only while Body is absent. Current Body always
    /// wins and its insertion removes the retired entry, preserving slot reuse.
    pub fn retain_missile_target_position(&mut self, slot: u8, position: [i32;2]) {
        if slot < 8 { self.retired_guidance_targets.insert(slot,position); }
    }
    pub fn retired_guidance_target(&self, slot: i16) -> Option<[i32;2]> {
        u8::try_from(slot).ok().and_then(|slot|self.retired_guidance_targets.get(&slot).copied())
    }
    pub fn forget_retired_guidance_target(&mut self, slot:u8) { self.retired_guidance_targets.remove(&slot); }
    pub fn clear_retired_guidance_targets(&mut self) { self.retired_guidance_targets.clear(); }
    pub fn retired_guidance_targets(&self)->&std::collections::BTreeMap<u8,[i32;2]>{ &self.retired_guidance_targets }

    /// Developer start only: inject a source-model weapon for a bounded
    /// state replay without changing the normal stage spawn list.
    pub fn spawn_dev_held_item(
        &mut self, model_id: i32, use_count: i16, position: FixedPoint, heading: i16,
    ) -> Option<usize> {
        if !self.slots.iter().any(|item| item.location == ItemLocation::Removed)
            && self.slots.len() >= WORLD_ITEM_SLOTS
        {
            return None;
        }
        Some(self.allocate_first_free(WorldItem {
            model_id, position, y_fixed: 0, heading, use_count, bounce_count: 0,
            location: ItemLocation::Held,
            free_motion: None,
            missile: None,
            smoke: None,
            scene_debris:None, source_spawn:None,
        }))
    }

    /// Apply the verified 0040db60 state transition to the same item slot.
    /// Callers handle its ordered collision, sound, effect, and damage requests.
    pub fn apply_missile_tick(&mut self, slot: usize, tick: &MissileTick) -> Result<(), String> {
        let item = self.slots.get_mut(slot).ok_or("missile outside PC item pool")?;
        if item.location != ItemLocation::InFlight || item.missile.is_none() {
            return Err("missile tick targets a non-missile item".into());
        }
        item.model_id = tick.state.model_id;
        item.position = FixedPoint { x: tick.state.position[0], z: tick.state.position[2] };
        item.y_fixed = tick.state.position[1];
        item.heading = tick.state.heading;
        if tick.state.model_id == -1 {
            item.location = ItemLocation::Removed;
            item.missile = None;
        } else {
            item.missile = Some(tick.state);
        }
        Ok(())
    }

    /// PC 00431160: first free 36-byte item record, current camera heading,
    /// and zeroed timer/phase fields. A full pool silently drops the effect.
    pub fn spawn_missile_smoke(&mut self, position: [i32; 3], heading: i16) -> Option<usize> {
        self.spawn_falling_smoke(fighting_force_pc_core::pc_falling_effect::FallingKind::SmallSmoke,position,heading)
    }
    fn spawn_falling_smoke(&mut self,kind:fighting_force_pc_core::pc_falling_effect::FallingKind,
        position:[i32;3],heading:i16)->Option<usize>{
        if !self.slots.iter().any(|item| item.location == ItemLocation::Removed)
            && self.slots.len() >= WORLD_ITEM_SLOTS
        {
            return None;
        }
        Some(self.allocate_first_free(WorldItem {
            model_id: kind.model(),
            position: FixedPoint { x: position[0], z: position[2] },
            y_fixed: position[1], heading, use_count: 0, bounce_count: 0,
            location: ItemLocation::Smoke,
            free_motion: None, missile: None,
            smoke: Some(SmokeState { fall_phase: 0 }),
            scene_debris:None, source_spawn:None,
        }))
    }

    ///431160/431310 selected physical callbacks. Unknown callbacks error;
    ///this does not manufacture a generic pickup or an independent item pass.
    pub(crate) fn spawn_callback_item(&mut self,model:i32,position:[i32;3],heading:Option<u16>,camera_yaw:i16)
        ->Result<Option<usize>,String>{
        let callback=fighting_force_pc_core::pc_item_update_registry::callback_address(model)?
            .ok_or("callback item has no source handler")?;
        let heading=heading.map_or(camera_yaw,|yaw|yaw as i16);
        if let Some(kind)=fighting_force_pc_core::pc_falling_effect::FallingKind::for_callback(callback){
            if model!=kind.model(){return Err("item smoke model differs from its actual source policy".into())}
            return Ok(self.spawn_falling_smoke(kind,position,heading));
        }
        if fighting_force_pc_core::pc_scene_debris::SceneDebris::for_callback(callback).is_some(){
            return self.spawn_scene_debris(model,position,heading);
        }
        Err(format!("source item callback {callback:08x} is not this allocator service"))
    }

    /// Allocate an original hit sprite before the producer's other effects.
    /// A full original pool silently drops the flash.
    pub fn spawn_impact_flash(
        &mut self, model_id: i32, position: [i32; 3], heading: i16,
    ) -> Result<Option<usize>, String> {
        if !matches!(model_id, 0x361 | 0x362) {
            return Err(format!("model {model_id:#x} has no impact-flash callback"));
        }
        if !self.slots.iter().any(|item| item.location == ItemLocation::Removed)
            && self.slots.len() >= WORLD_ITEM_SLOTS
        {
            return Ok(None);
        }
        Ok(Some(self.allocate_first_free(WorldItem {
            model_id,
            position: FixedPoint { x: position[0], z: position[2] },
            y_fixed: position[1],
            heading,
            use_count: 0,
            bounce_count: 0,
            location: ItemLocation::ImpactFlash { frame: 0 },
            free_motion: None,
            missile: None,
            smoke: None,
            scene_debris:None, source_spawn:None,
        })))
    }

    pub fn spawn_score_popup(&mut self, model_id: i32, position: [i32; 3], heading: i16) -> Option<usize> {
        debug_assert!(matches!(model_id, 0x35e..=0x360));
        if self.slots.len() >= WORLD_ITEM_SLOTS && !self.slots.iter().any(|item| item.location == ItemLocation::Removed) {
            return None;
        }
        Some(self.allocate_first_free(WorldItem { model_id,
            position: FixedPoint { x: position[0], z: position[2] }, y_fixed: position[1],
            heading, use_count: 0, bounce_count: 0, location: ItemLocation::ScorePopup { age: 0 },
            free_motion: None, missile: None, smoke: None, scene_debris:None, source_spawn:None }))
    }
    pub fn advance_score_popup(&mut self, slot: usize) {
        let item = &mut self.slots[slot];
        let ItemLocation::ScorePopup { age } = item.location else { return; };
        let mut motion = crate::score_popup::ScorePopupMotion { height_fixed: item.y_fixed, age };
        let alive = motion.advance();
        item.y_fixed = motion.height_fixed;
        item.location = if alive { ItemLocation::ScorePopup { age: motion.age } } else {
            item.model_id = -1; ItemLocation::Removed
        };
    }

    /// PC 0040a2a0 frees the item when the old frame equals six.
    pub fn advance_impact_flash(&mut self, slot: usize) -> Result<(), String> {
        let item = self.slots.get_mut(slot).ok_or("impact flash outside PC item pool")?;
        let ItemLocation::ImpactFlash { frame } = item.location else {
            return Err("impact flash callback targets another item".into());
        };
        if frame == 6 {
            item.model_id = -1;
            item.location = ItemLocation::Removed;
        } else {
            item.location = ItemLocation::ImpactFlash { frame: frame + 1 };
        }
        Ok(())
    }

    /// Model-0x23f's callback is PC 0040a200. The first callback draws one
    /// shared RNG word, including when the effect was allocated earlier in
    /// this same ascending-slot dispatcher pass.
    pub fn advance_missile_smoke(
        &mut self, slot: usize, mut random_word: impl FnMut() -> u32,
    ) -> Result<(), String> {
        let item = self.slots.get_mut(slot).ok_or("smoke outside PC item pool")?;
        if item.location != ItemLocation::Smoke {
            return Err("smoke callback targets a non-smoke item".into());
        }
        let callback=fighting_force_pc_core::pc_item_update_registry::callback_address(item.model_id)?
            .ok_or("smoke item has no source callback")?;
        let kind=fighting_force_pc_core::pc_falling_effect::FallingKind::for_callback(callback)
            .ok_or("smoke item callback is not a falling-effect policy")?;
        let state = item.smoke.as_mut().ok_or("smoke has no phase state")?;
        let current = FallingEffect {
            age: item.use_count,
            phase: state.fall_phase,
            y_fixed: item.y_fixed,
        };
        let draw = if current.age == 0 { Some(random_word()) } else { None };
        let step = current.step_for_kind(kind,draw)?;
        item.use_count = step.state.age;
        state.fall_phase = step.state.phase;
        item.y_fixed = step.state.y_fixed;
        if step.expired {
            item.model_id = -1;
            item.location = ItemLocation::Removed;
        }
        Ok(())
    }

    /// Dispatch one dropped record at its position in PC 0043c090's
    /// ascending 64-slot item pass.
    pub fn advance_bouncer_slot(
        &mut self, slot: usize, executable: &[u8],
    ) -> Result<Option<BouncingItemEffects>, String> {
        let Some(item) = self.slots.get_mut(slot) else { return Ok(None) };
        if !matches!(item.location,ItemLocation::Ground|ItemLocation::Dropped|ItemLocation::Held){return Ok(None)}
        if !matches!(item.model_id, 0x200..=0x202) {
            return Err(format!("item slot {slot} is not registered for PC 0040c4c0"));
        }
        let motion = item.ensure_bouncer_motion();
        let (step, effects) = motion.step_bouncer(executable)?;
        item.model_id = step.model;
        item.position = FixedPoint { x: step.position[0], z: step.position[2] };
        item.y_fixed = step.position[1];
        item.use_count = step.use_count;
        item.bounce_count = step.bounce_count;
        if step.model == -1 {
            item.location = ItemLocation::Removed;
            item.free_motion = None;
        }
        Ok(Some(effects))
    }

    /// Dispatch one dropped record at its position in PC 0043c090's
    /// ascending 64-slot item pass.
    pub fn advance_dropped_slot(
        &mut self,
        slot: usize,
        executable: &[u8],
        shapes: &[RuntimeShape],
    ) -> Result<Option<(usize, i16, i16, bool)>, String> {
        self.advance_dropped_slot_with_contact(slot, executable, shapes, |_, _, _| {
            Err("free-item contact has no world adapter".into())
        }).map(|result| result.map(|(slot, old, new, removed, _)| (slot, old, new, removed)))
    }

    pub fn advance_dropped_slot_with_contact(
        &mut self, slot: usize, executable: &[u8], shapes: &[RuntimeShape],
        mut contact: impl FnMut(i16, [i32; 3], i32) -> Result<i32, String>,
    ) -> Result<Option<(usize, i16, i16, bool, Vec<fighting_force_pc_core::pc_audio::SoundRequest>)>, String> {
        self.advance_dropped_slot_with_world_contact(
            slot, executable, shapes, |owner, point, model, _| contact(owner, point, model),
        )
    }

    /// Keep the source item slot occupied while the contact callback mutates
    /// the shared pool. PC 00439440 allocates flashes before the next motion
    /// substep, so callers need access to this pool during the callback.
    pub fn advance_dropped_slot_with_world_contact(
        &mut self, slot: usize, executable: &[u8], shapes: &[RuntimeShape],
        mut contact: impl FnMut(i16, [i32; 3], i32, &mut Self) -> Result<i32, String>,
    ) -> Result<Option<(usize, i16, i16, bool, Vec<fighting_force_pc_core::pc_audio::SoundRequest>)>, String> {
        let mut sounds=Vec::new();
        let mut result=self.advance_dropped_slot_with_callback(slot,executable,shapes,|event,pool|match event{
            fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::Contact{owner,point,model}=>contact(owner,point,model,pool),
            fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::Sound(sound)=>{sounds.push(sound);Ok(0)},
            fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::BottleBreak{..}=>Err("free bottle contact requires a synchronous effect service".into()),
        })?;
        if let Some(step)=result.as_mut(){step.4=sounds;}
        Ok(result)
    }

    pub(crate) fn advance_dropped_slot_with_callback(&mut self,slot:usize,executable:&[u8],shapes:&[RuntimeShape],
        mut callback:impl FnMut(fighting_force_pc_core::pc_free_item_physics::FreeItemCallback,&mut Self)->Result<i32,String>)
        ->Result<Option<(usize,i16,i16,bool,Vec<fighting_force_pc_core::pc_audio::SoundRequest>)>,String>{
        let Some(item) = self.slots.get(slot) else { return Ok(None) };
        let held_generic=item.location==ItemLocation::Held
            && !fighting_force_pc_core::pc_item_update_registry::needs_specific_callback(item.model_id)?;
        let ground_consumable = item.is_ground_consumable();
        if item.location != ItemLocation::Dropped && !held_generic && !ground_consumable { return Ok(None) }
        let mut motion = match item.free_motion {
            Some(motion)=>motion,
            None if held_generic || ground_consumable=>FreeItemMotion::loose_part(item.model_id,
                [item.position.x,item.source_state(),item.position.z],item.heading,
                item.source_spawn.and_then(|v|v.field_12).unwrap_or(0),item.use_count,item.source_spawn),
            None=>return Err("dropped item has no free motion".into()),
        };
        //Actions and the private physical row share these source fields.
        //Do not mark Held Y1 again here: source physics can change hidden XYZ
        //while the actual actor hand alias remains unchanged.
        motion.set_model_id(item.model_id);motion.set_use_count(item.use_count);
        motion.set_bounce_count(item.bounce_count);motion.set_heading(item.heading);
        let old_speed = motion.speed();
        let step = motion.step_with_callback(executable, shapes, |event|callback(event,self))?;
        let item = self.slots.get_mut(slot).ok_or("dropped item slot vanished during contact")?;
        item.free_motion = Some(motion);
        item.heading = motion.heading();
        item.model_id = step.model;
        item.position = FixedPoint { x: step.position[0], z: step.position[2] };
        item.y_fixed = step.position[1];
        item.use_count = step.use_count;
        item.bounce_count = step.bounce_count;
        if step.model == -1 {
            item.location = ItemLocation::Removed;
            item.free_motion = None;
        }
        Ok(Some((slot, old_speed, step.speed, step.model == -1, step.sounds)))
    }

    ///44FD90 arms only a currently held, previously unarmed grenade/dynamite.
    ///The existing item use word is the fuse; no second timer is introduced.
    pub(crate) fn arm_grenade(&mut self,slot:usize,fuse_ticks:i16)->Result<(),String>{
        let item=self.slots.get_mut(slot).ok_or("grenade arming slot absent")?;
        if item.location!=ItemLocation::Held||!matches!(item.model_id,0x1f0|0x1f1)||item.use_count!=0{
            return Err("grenade arming requires an unarmed held1F0/1F1".into())
        }
        if fuse_ticks<=0{return Err("grenade fuse must be positive".into())}
        item.use_count=fuse_ticks;
        if let Some(motion)=item.free_motion.as_mut(){motion.set_use_count(fuse_ticks);}
        Ok(())
    }

    ///Single existing slot's40AC60 prefix. The caller remains in ascending
    ///64-slot dispatch and must finish any returned burst synchronously before
    ///advancing another slot. Armed held items tick too; unarmed drops stay0.
    pub(crate) fn advance_grenade_slot_with_world_contact(&mut self,slot:usize,exe:&[u8],shapes:&[RuntimeShape],
        mut contact:impl FnMut(i16,[i32;3],i32,&mut Self)->Result<i32,String>)
        ->Result<(Vec<fighting_force_pc_core::pc_audio::SoundRequest>,Option<fighting_force_pc_core::pc_grenade_explosion::Burst>),String>{
        let item=self.slots.get(slot).ok_or("grenade slot outside source pool")?;
        if !matches!(item.model_id,0x1f0|0x1f1){return Err("grenade callback requires1F0/1F1".into())}
        let mut motion=item.free_motion.unwrap_or_else(||FreeItemMotion::loose_part(item.model_id,
            [item.position.x,item.source_state(),item.position.z],item.heading,
            item.source_spawn.and_then(|v|v.field_12).unwrap_or(0),item.use_count,item.source_spawn));
        motion.set_use_count(item.use_count);
        let (step,burst)=motion.step_grenade_with_contact(exe,shapes,|owner,point,model,_row|contact(owner,point,model,self))?;
        let item=self.slots.get_mut(slot).ok_or("grenade slot vanished during motion")?;
        item.model_id=step.model;item.position=FixedPoint{x:step.position[0],z:step.position[2]};
        item.y_fixed=step.position[1];item.use_count=step.use_count;item.bounce_count=step.bounce_count;
        //The same40AC60 call owns held fuse/physical state too. Retain its
        //updated row; do not add a second generic or fuse callback.
        item.free_motion=Some(motion);
        Ok((step.sounds,burst))
    }
    ///40AE44 runs only AFTER all live object and actor callbacks complete.
    ///Other bytes intentionally survive until the first-free allocator reuses it.
    pub(crate) fn finish_grenade_burst(&mut self,slot:usize)->Result<(),String>{
        let item=self.slots.get_mut(slot).ok_or("grenade retirement slot missing")?;
        item.model_id=-1;item.location=ItemLocation::Removed;item.free_motion=None;Ok(())
    }

    /// Generic source parts keep their allocator fields and join ordinary
    /// free-item motion, making settled panels available to player pickup.
    pub fn activate_loose_generic(&mut self, slot: usize) -> Result<(),String> {
        let item = self.slots.get_mut(slot).ok_or("loose part slot missing")?;
        let angle = item.source_spawn.and_then(|source|source.field_12).unwrap_or(0);
        item.free_motion.get_or_insert_with(|| FreeItemMotion::loose_part(item.model_id,
            [item.position.x,item.y_fixed,item.position.z],item.heading,angle,item.use_count,item.source_spawn));
        item.location = ItemLocation::Dropped;
        Ok(())
    }

    pub fn advance_loose_wheel(&mut self, slot: usize, executable: &[u8]) -> Result<(),String> {
        let item = self.slots.get_mut(slot).ok_or("loose wheel slot missing")?;
        let angle = item.source_spawn.and_then(|source|source.field_12).unwrap_or(0);
        let motion = item.free_motion.get_or_insert_with(|| FreeItemMotion::loose_part(item.model_id,
            [item.position.x,item.y_fixed,item.position.z],item.heading,angle,item.use_count,item.source_spawn));
        let step = motion.step_loose_wheel(executable)?;
        let tilt = motion.tilt_angle();
        item.model_id = step.model; item.position = FixedPoint { x: step.position[0],z: step.position[2] };
        item.y_fixed = step.position[1]; item.use_count = step.use_count;
        if let Some(source) = &mut item.source_spawn { source.field_12 = Some(tilt); }
        if matches!(item.model_id,0x210..=0x212) { item.location = ItemLocation::Dropped; }
        Ok(())
    }

    ///0040f3a0 reserves a shared item slot before its heading RNG draw.
    pub fn spawn_scripted_tire(&mut self, position:[i32;3], heading:u16,
        source:&mut dyn fighting_force_pc_core::pc_rng_stream::RandomWordSource,
    ) -> Result<Option<usize>,String> {
        if !self.has_free_slot() { return Ok(None); }
        let launch=fighting_force_pc_core::pc_bus_breakup::tire_launch(position,heading,source)?;
        Ok(Some(self.allocate_first_free(WorldItem {
            model_id:0x210, position:FixedPoint {x:position[0],z:position[2]},
            y_fixed:position[1], heading:launch.heading, use_count:0, bounce_count:0,
            location:ItemLocation::Dropped, free_motion:Some(FreeItemMotion::scripted_tire(launch)),
            missile:None, smoke:None,
            scene_debris:None, source_spawn:Some(SourceItemSpawn { y_fixed:position[1],heading:launch.heading,
                field_12:Some(0),field_18:Some(0x80),field_20:Some(0x40),field_22:Some(0) }),
        })))
    }

    /// 00431310: allocate one zero-initialized loose record, without RNG or
    /// default pickup uses. Its registered callback owns subsequent motion.
    pub(crate) fn spawn_loose_part(&mut self, model: i32, position: [i32; 3], heading: i16) -> Result<Option<usize>,String> {
        let callback=fighting_force_pc_core::pc_item_update_registry::callback_address(model)?;
        if let Some(kind)=callback.and_then(fighting_force_pc_core::pc_falling_effect::FallingKind::for_callback){
            return Ok(self.spawn_falling_smoke(kind,position,heading));
        }
        let state=callback.and_then(fighting_force_pc_core::pc_scene_debris::SceneDebris::for_callback);
        if !self.has_free_slot() { return Ok(None); }
        Ok(Some(self.allocate_first_free(WorldItem {
            model_id: model, position: FixedPoint { x: position[0], z: position[2] },
            y_fixed: position[1], heading, use_count: 0, bounce_count: 0,
            location: ItemLocation::LoosePart, free_motion: None, missile: None, smoke: None,
            scene_debris:state, source_spawn:state.is_none().then_some(SourceItemSpawn { y_fixed: position[1], heading,
                field_12: Some(0), field_18: Some(0), field_20: Some(0), field_22: Some(0) }),
        })))
    }

    ///43B480 uses431310/431160: first-free allocation, zero callback state,
    ///no RNG. SourceSpawn is absent because typed debris is the sole motion owner.
    pub(crate) fn spawn_scene_debris(&mut self,model:i32,position:[i32;3],heading:i16)->Result<Option<usize>,String>{
        let callback=fighting_force_pc_core::pc_item_update_registry::callback_address(model)?.ok_or("scene debris callback is null")?;
        let state=fighting_force_pc_core::pc_scene_debris::SceneDebris::for_callback(callback).ok_or("scene debris callback is untranslated")?;
        if !self.has_free_slot(){return Ok(None)}
        Ok(Some(self.allocate_first_free(WorldItem{model_id:model,position:FixedPoint{x:position[0],z:position[2]},y_fixed:position[1],heading,use_count:0,bounce_count:0,
            location:ItemLocation::LoosePart,free_motion:None,missile:None,smoke:None,scene_debris:Some(state),source_spawn:None})))
    }
    ///Called once by the production64-slot pass. False delegates other
    ///source callbacks to their existing owners, never to a default success.
    pub(crate) fn advance_callback_item(&mut self,slot:usize,exe:&[u8],camera_yaw:i16,
        combat:&mut super::super::enemy_combat::CombatDirector)->Result<bool,String>{
        let Some(item)=self.slots.get(slot)else{return Ok(false)};
        if item.is_ground_consumable() {
            // Stationary, grounded consumables have no contact or sound work.
            self.advance_dropped_slot(slot, exe, &[])?;
            return Ok(true);
        }
        if item.location==ItemLocation::LoosePart {
            let callback=fighting_force_pc_core::pc_item_update_registry::callback_address(item.model_id)?;
            if let Some(initial) = callback.and_then(fighting_force_pc_core::pc_scene_debris::SceneDebris::for_callback) {
                if let fighting_force_pc_core::pc_scene_debris::SceneDebris::Rigid { .. } = initial {
                    // Older saves retained the original zeroed allocator row
                    // while the missing continuation left the part at rest.
                    let item = &mut self.slots[slot];
                    if item.scene_debris.is_none() {
                        item.scene_debris = Some(initial);
                        item.source_spawn = None;
                    }
                }
                self.advance_scene_debris(slot,exe,camera_yaw,combat)?;return Ok(true);
            }
        }
        if item.location==ItemLocation::Smoke {
            self.advance_missile_smoke(slot,||combat.shared_random_word())?;return Ok(true);
        }
        Ok(false)
    }
    pub(crate) fn advance_scene_debris(&mut self,slot:usize,exe:&[u8],camera_yaw:i16,
        combat:&mut super::super::enemy_combat::CombatDirector)->Result<(),String>{
        let smoke={
            let item=self.slots.get(slot).ok_or("scene debris source slot absent")?;
            let state=item.scene_debris.as_ref().ok_or("scene debris actual motion owner absent")?;
            if fighting_force_pc_core::pc_item_update_registry::callback_address(item.model_id)?!=Some(state.callback()){
                return Err("scene debris live callback differs from its typed owner".into())
            }
            state.emits_smoke().then_some([item.position.x,item.y_fixed,item.position.z])
        };
        //40D1E0 emits431160 BEFORE its initial speed draw. No current item
        //borrow survives the first-free allocation; it cannot reuse this live row.
        if let Some(point)=smoke{self.spawn_missile_smoke(point,camera_yaw);}
        let item=self.slots.get_mut(slot).ok_or("scene debris source slot absent")?;
        let state=item.scene_debris.as_mut().ok_or("scene debris actual motion owner absent")?;
        let retired=fighting_force_pc_core::pc_scene_debris::advance(exe,item.model_id,state,fighting_force_pc_core::pc_scene_debris::Pose{x:&mut item.position.x,y:&mut item.y_fixed,z:&mut item.position.z,heading:&mut item.heading},||combat.shared_random_word())?;
        if retired{item.model_id=-1;item.location=ItemLocation::Removed;}Ok(())
    }

    ///435CC0's431290/4311E0 wreck pickups. Random launch words are
    ///drawn even when allocation fails; native safely omits source row[-1]
    ///corruption while preserving those two RNG draws.
    pub(crate) fn spawn_bike_wreck_pickup(&mut self,model:i32,position:[i32;3],heading:i16,random_launch:bool,
        combat:&mut super::super::enemy_combat::CombatDirector)->Option<usize>{
        let slot=self.spawn_bouncing_pickup(super::super::car_breakout::BreakoutPickupSpawn{model_id:model,position,heading,
            use_count:i16::from(fighting_force_pc_core::pc_stage_initial_state::item_default_use_count(model as i16)),
            source_field_18:0,source_field_20:0,source_field_22:if random_launch{1}else{0}});
        if random_launch{
            let speed=((combat.shared_random_word()&15)+50)as i16;
            let vertical=((combat.shared_random_word()&15)+60)as i16;
            if let Some(slot)=slot{self.set_pickup_launch(slot,speed,vertical);}
        }
        slot
    }

    /// The PC attempts each of the five 00431310 allocations before the
    /// optional 00431290 pickup. A full pool skips that request; it neither
    /// rolls back earlier wheels nor aborts the running game.
    pub fn spawn_car_breakout(&mut self, plan: &CarBreakoutPlan) -> Result<Option<usize>, String> {
        for part in plan.loose_parts {
            if !self.has_free_slot() { continue; }
            self.allocate_first_free(WorldItem {
                model_id: part.model_id,
                position: FixedPoint {
                    x: part.position[0],
                    z: part.position[2],
                },
                y_fixed: part.position[1],
                heading: part.heading,
                use_count: 0,
                bounce_count: 0,
                location: ItemLocation::LoosePart,
                free_motion: None,
                missile: None,
                smoke: None,
                scene_debris:None, source_spawn:Some(SourceItemSpawn {
                    y_fixed: part.position[1],
                    heading: part.heading,
                    field_12: part.source_field_12,
                    field_18: None,
                    field_20: None,
                    field_22: None,
                }),
            });
        }
        Ok(plan.pickup.and_then(|pickup| self.spawn_bouncing_pickup(pickup)))
    }

    /// Shared typed launch request for car and fixture pickups. The caller
    /// supplies the original allocator's use count and post-allocation fields.
    pub fn spawn_bouncing_pickup(&mut self, pickup: super::super::car_breakout::BreakoutPickupSpawn) -> Option<usize> {
        if !self.has_free_slot() { return None; }
        Some(self.allocate_first_free(WorldItem {
            model_id: pickup.model_id,
            position: pickup.ground_position(), y_fixed: pickup.position[1],
            heading: pickup.heading, use_count: pickup.use_count, bounce_count: 0,
            location: ItemLocation::Dropped,
            free_motion: Some(FreeItemMotion::car_breakout(pickup)),
            missile: None, smoke: None,
            scene_debris:None, source_spawn:Some(SourceItemSpawn {
                y_fixed: pickup.position[1], heading: pickup.heading, field_12: None,
                field_18: Some(pickup.source_field_18), field_20: Some(pickup.source_field_20),
                field_22: Some(pickup.source_field_22),
            }),
        }))
    }

    pub(crate) fn has_free_slot(&self) -> bool {
        self.slots.len() < WORLD_ITEM_SLOTS
            || self.slots.iter().any(|item| item.location == ItemLocation::Removed)
    }

    /// PC 0043e0e0's two 00431160 allocations. Each speed word is drawn
    /// after its allocation attempt, even when no slot is available.
    pub fn spawn_exploded_gate_parts(
        &mut self, position: FixedPoint, mut random_word: impl FnMut() -> u32,
    ) -> [Option<usize>; 2] {
        std::array::from_fn(|index| {
            let slot = self.has_free_slot().then(|| self.allocate_first_free(WorldItem {
                model_id: 0x48 + index as i32,
                position, y_fixed: 0, heading: if index == 0 { 0x0c00 } else { -0x0c00 },
                use_count: 0, bounce_count: 0, location: ItemLocation::LoosePart,
                free_motion: None, missile: None, smoke: None,
                scene_debris:None, source_spawn:Some(SourceItemSpawn { y_fixed: 0,
                    heading: if index == 0 { 0x0c00 } else { -0x0c00 },
                    field_12: Some(0), field_18: None, field_20: None, field_22: None }),
            }));
            let speed = (random_word() & 0x3f) as i16 + if index == 0 { 0x1c0 } else { 0x200 };
            if let Some(slot) = slot {
                let item = &mut self.slots[slot];
                item.free_motion = Some(FreeItemMotion::gate_debris(
                    item.model_id, [position.x, 0, position.z], item.heading, speed));
            }
            slot
        })
    }

    pub fn advance_exploded_gate_part(&mut self, slot: usize, executable: &[u8]) -> Result<(), String> {
        let item = self.slots.get_mut(slot).ok_or("gate debris slot missing")?;
        let motion = item.free_motion.as_mut().ok_or("gate debris has no motion state")?;
        let step = motion.step_gate_debris(executable)?;
        item.position = FixedPoint { x: step.position[0], z: step.position[2] };
        item.y_fixed = step.position[1];
        item.use_count = step.use_count;
        if let Some(source) = &mut item.source_spawn { source.field_12 = Some(motion.tilt_angle()); }
        Ok(())
    }

    fn allocate_first_free(&mut self, item: WorldItem) -> usize {
        if let Some(slot) = self
            .slots
            .iter()
            .position(|old| old.location == ItemLocation::Removed)
        {
            self.slots[slot] = item;
            slot
        } else {
            let slot = self.slots.len();
            self.slots.push(item);
            slot
        }
    }

    /// PC 00407aa0 clears item records south of -1792 source units on the
    /// state-one position gate. Held item positions are not tracked by this
    /// host yet, so preserve those slots until their live pose is available.
    pub fn prune_stage11_gate_ground(&mut self) -> usize {
        let mut removed = 0;
        for item in self.slots.iter_mut().take(WORLD_ITEM_SLOTS) {
            if matches!(
                item.location,
                ItemLocation::Ground | ItemLocation::Dropped | ItemLocation::LoosePart
            ) && item.position.z < PRUNE_ITEM_Z
            {
                item.model_id = -1;
                item.location = ItemLocation::Removed;
                removed += 1;
            }
        }
        removed
    }

    

    /// Preserve 00432430's selected-player strength and character gates.
    /// The Hawk wrapper remains for historical single-character fixtures.
    pub fn nearby_for_character(
        &self,
        executable: &[u8],
        position: FixedPoint,
        heading: u16,
        left: Option<usize>,
        right: Option<usize>,
        character: super::super::content::CharacterId,
    ) -> Result<Option<usize>, String> {
        let character_type = character.player_source_kind()
            .ok_or("item selection requires a playable character")?;
        let mut rows = [NearbyItem::default(); WORLD_ITEM_SLOTS];
        for (index, item) in self.slots.iter().take(WORLD_ITEM_SLOTS).enumerate() {
            if matches!(item.location, ItemLocation::Ground | ItemLocation::Dropped) {
                rows[index] = NearbyItem {
                    model_id: item.model_id,
                    x_fixed: item.position.x,
                    y_fixed: item.y_fixed,
                    z_fixed: item.position.z,
                    use_count: item.use_count,
                };
            }
        }
        first_nearby_item(
            executable,
            NearbyActor {
                x_fixed: position.x,
                z_fixed: position.z,
                heading,
                character_type,
                left_item: left.map_or(-1, |slot| slot as i8),
                right_item: right.map_or(-1, |slot| slot as i8),
            },
            &rows,
            0x60,
        )
    }

    /// PC 0044e970 applies a selected consumable before polling input.
    /// Keep the original item and player arithmetic in the shared PC core;
    /// translate its changed rows back into the Bevy item pool here.
    pub fn consume_selected(
        &mut self,
        slot: usize,
        player: &mut PlayerConsumableState,
    ) -> Result<ConsumableEffect, String> {
        if slot >= self.slots.len() || slot >= WORLD_ITEM_SLOTS {
            return Err("selected consumable outside PC item pool".into());
        }
        let mut rows = [ConsumableItem { model_id: -1, use_count: 0 }; WORLD_ITEM_SLOTS];
        for (row, item) in rows.iter_mut().zip(&self.slots) {
            *row = ConsumableItem { model_id: item.model_id, use_count: item.use_count };
        }
        let effect = apply_selected_consumable(player, &mut rows, Some(slot))?;
        if effect.consumed {
            for (item, row) in self.slots.iter_mut().zip(rows) {
                item.use_count = row.use_count;
                if row.model_id == -1 && item.model_id != -1 {
                    item.model_id = -1;
                    item.location = ItemLocation::Removed;
                    item.free_motion = None;
                }
            }
        }
        Ok(effect)
    }
}



#[derive(Clone, Copy, Debug)]
pub struct PickupAnimation {
    pub clip: &'static str,
    pub slot: i32,
    /// The first selected tick is frame zero, as in 0044e970.
    pub frame: usize,
    pub selected_tick: u64,
}

#[derive(Component, Debug, Clone)]
pub struct PlayerEquipment {
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub right_model: Option<i32>,
    pub pending: Option<usize>,
    pub animation: Option<PickupAnimation>,
    pub held_action: Option<HeldAnimation>,
    pub wrench: Option<super::rail_weapon::WrenchAnimation>,
}

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct EnemyEquipment {
    pub right: Option<usize>,
    pub left: Option<usize>,
}

/// PC 00432250 drops selected props before the hit's damage or reaction.
/// Model 0x200 is special only in the right hand.
fn special_release_mask(items: &WorldItems, right: Option<usize>, left: Option<usize>) -> (bool, bool) {
    let model = |slot: Option<usize>| slot.and_then(|slot| items.slots.get(slot)).map(|item| item.model_id);
    (model(right).is_some_and(|id| id > 0x209 || id == 0x200),
     model(left).is_some_and(|id| id > 0x209))
}

fn release_special_hands(
    items: &mut WorldItems, right: &mut Option<usize>, left: &mut Option<usize>,
    right_point: [i32; 3], left_point: [i32; 3],
) -> Result<(), String> {
    let (drop_right, drop_left) = special_release_mask(items, *right, *left);
    for (release, hand, point) in [(drop_right, right, right_point), (drop_left, left, left_point)] {
        if release {
            let slot = hand.take().ok_or("PC special hand release lost item")?;
            items.release_actor_item(slot, point)?;
        }
    }
    Ok(())
}

impl EnemyEquipment {
    /// Enemy pickup completion callbacks 004345e0, 004347e0, 004346e0,
    /// and 00434760. The planner supplies a mode-four item target; the
    /// callback commits it only if item word +8 still says free.
    pub fn complete_pickup(
        &mut self,
        items: &mut WorldItems,
        target: Option<usize>,
        action_slot: i32,
    ) -> Result<i32, String> {
        let (left_hand, followup) = match action_slot {
            0x76 => (false, 0x77),
            0x79 => (false, 0x7a),
            0x7b => (false, 0x7c),
            0x7e => (true, 0x7f),
            _ => return Err(format!("unsupported enemy pickup action {action_slot:#x}")),
        };
        if let Some(index) = target {
            let item = items.slots.get_mut(index).ok_or("enemy pickup item outside PC pool")?;
            if matches!(item.location, ItemLocation::Ground | ItemLocation::Dropped)
                && item.source_state()==0 {
                if left_hand {
                    self.left = Some(index);
                } else {
                    self.right = Some(index);
                }
                if action_slot == 0x79 {
                    item.model_id = match item.model_id {
                        0x20a => 0x20b,
                        0x20c => 0x20d,
                        other => other,
                    };
                }
                item.mark_acquired();
            }
        }
        Ok(followup)
    }

    pub fn has_special_hand(&self, items: &WorldItems) -> bool {
        let (right, left) = special_release_mask(items, self.right, self.left);
        right || left
    }

    pub fn release_special_hands(
        &mut self, items: &mut WorldItems, right: [i32; 3], left: [i32; 3],
    ) -> Result<(), String> {
        release_special_hands(items, &mut self.right, &mut self.left, right, left)
    }

    pub fn throw_right_hand(
        &mut self, items: &mut WorldItems, point: [i32; 3], heading: i16, owner: u8,
    ) -> Result<usize, String> {
        let slot = self.right.ok_or("enemy throw has no right-hand item")?;
        items.throw_right_item(slot, point, heading, 0x40, i16::from(owner))?;
        self.right = None;
        Ok(slot)
    }

    /// Correct the original 004358b0 left-link bug while retaining its
    /// joint-two point, speed, heading and actor ownership.
    pub fn throw_left_hand(
        &mut self, items: &mut WorldItems, point: [i32; 3], heading: i16, owner: u8,
    ) -> Result<usize, String> {
        let slot = self.left.ok_or("enemy throw has no left-hand item")?;
        items.throw_right_item(slot, point, heading, 0x40, i16::from(owner))?;
        self.left = None;
        Ok(slot)
    }

    /// PC `00432330` releases right joint 3 before left joint 2.
    pub fn release_hands(
        &mut self, items: &mut WorldItems, right: [i32; 3], left: [i32; 3],
    ) -> Result<(), String> {
        for (slot, point) in [(self.right.take(), right), (self.left.take(), left)] {
            if let Some(slot) = slot { items.release_actor_item(slot, point)?; }
        }
        Ok(())
    }
}

impl Default for PlayerEquipment {
    fn default() -> Self {
        Self {
            left: None,
            right: None,
            right_model: None,
            pending: None,
            animation: None,
            held_action: None,
            wrench: None,
        }
    }
}

impl PlayerEquipment {
    ///A successful37A60 forced selection replaces the actor's single action.
    ///Pickup/use continuations are native-owned state for that old action, not
    ///independent jobs. Do not release actual hand items or change their models:
    ///the source hit caller separately owns special/heavy hand-release policy.
    pub(crate) fn interrupt_pickup_and_use(&mut self) {
        self.animation = None;
        self.pending = None;
        self.held_action = None;
    }
    pub fn has_special_hand(&self, items: &WorldItems) -> bool {
        let (right, left) = special_release_mask(items, self.right, self.left);
        right || left
    }

    pub fn release_special_hands(
        &mut self, items: &mut WorldItems, right: [i32; 3], left: [i32; 3],
    ) -> Result<(), String> {
        release_special_hands(items, &mut self.right, &mut self.left, right, left)?;
        if self.right.is_none() { self.right_model = None; }
        Ok(())
    }

    pub fn throw_right_hand(
        &mut self, items: &mut WorldItems, point: [i32; 3], actor_heading: i16, speed: i16, owner:crate::game::PlayerSlot,
    ) -> Result<usize, String> {
        let slot = self.right.ok_or("right-hand throw has no held item")?;
        items.throw_right_item(slot, point, actor_heading, speed, owner.index()as i16)?;
        self.right = None;
        self.right_model = None;
        Ok(slot)
    }
    /// 0044e970 clears +0x7d when THROW5A completes and launches the
    /// item from posed joint 2 at speed 0x20, retaining its actual player owner.
    pub fn throw_left_hand(
        &mut self, items: &mut WorldItems, point: [i32; 3], actor_heading: i16, owner:crate::game::PlayerSlot,
    ) -> Result<usize, String> {
        let slot = self.left.ok_or("left-hand throw has no held item")?;
        items.throw_right_item(slot, point, actor_heading, 0x20, owner.index()as i16)?;
        self.left = None;
        Ok(slot)
    }
    /// 00432330 releases right bone 3 before left bone 2. The caller has
    /// already obtained both points from the current PC pre-input pose.
    pub fn release_hands(
        &mut self,
        items: &mut WorldItems,
        right_hand: [i32; 3],
        left_hand: [i32; 3],
    ) -> Result<(), String> {
        for (slot, point) in [(self.right.take(), right_hand), (self.left.take(), left_hand)] {
            let Some(slot) = slot else { continue };
            items.release_actor_item(slot, point)?;
        }
        self.right_model = None;
        Ok(())
    }

    pub fn begin_pickup(&mut self, items: &WorldItems, slot: usize, tick: u64) -> bool {
        self.begin_pickup_outcome(items,slot,tick).is_ok()
    }
    ///Same live admission, returning its actual failed guard for diagnostics.
    ///No proximity rescan, fallback selection or extra state/RNG operation.
    pub fn begin_pickup_outcome(&mut self, items:&WorldItems,slot:usize,tick:u64)->Result<(),&'static str>{
        let (clip, selected) = self.pickup_action(items, slot)?;
        self.pending = Some(slot);
        self.animation = Some(PickupAnimation {
            clip,
            slot: selected,
            frame: 0,
            selected_tick: tick,
        });
        Ok(())
    }

    pub(crate) fn pickup_action(&self, items: &WorldItems, slot: usize) -> Result<(&'static str, i32), &'static str> {
        let Some(item) = items.slots.get(slot) else {
            return Err("candidate_slot_absent");
        };
        if !matches!(item.location, ItemLocation::Ground | ItemLocation::Dropped) {return Err("candidate_not_ground_or_dropped")}
        if item.y_fixed != 0 {return Err("candidate_not_landed")}
        if item.use_count < 0 {return Err("candidate_negative_uses")}
        if self.animation.is_some() {return Err("pickup_animation_active")}
        let mut state = self.acquisition_state(item.model_id, 0, slot as i32);
        let Some(selected) = begin_acquisition(&mut state) else {
            return Err("source_acquisition_declined");
        };
        let Some(clip) = pickup_clip(selected) else {
            return Err("selected_pickup_clip_unbound");
        };
        Ok((clip, selected))
    }

    

    /// 44E99A saves actor +34 (fighter kind), read again by the 45193D and
    /// 451AAC hand-selection branches. It is not an animation event counter.
    ///Use only at the real callback completion point, after retained events.
    ///This does not seek a pose or read flags from a fabricated final frame.
    pub fn advance_for_character_completed(&mut self,items:&mut WorldItems,tick:u64,clip_frames:usize,
        character:crate::content::CharacterId,completed:bool)->Result<(),String>{
        if completed&&let Some(animation)=self.animation.as_mut(){
            animation.frame=clip_frames;animation.selected_tick=tick.wrapping_sub(1);
        }
        self.advance_for_character(items,tick,clip_frames,character)
    }
    pub fn advance_for_character(
        &mut self, items: &mut WorldItems, tick: u64, clip_frames: usize,
        character: crate::content::CharacterId,
    ) -> Result<(), String> {
        let kind = character.player_source_kind()
            .ok_or_else(|| format!("pickup completion requires a selected fighter: {character:?}"))?;
        self.advance_for_kind(items, tick, clip_frames, i32::from(kind));
        Ok(())
    }

    fn advance_for_kind(&mut self, items: &mut WorldItems, tick: u64, clip_frames: usize, kind: i32) {
        let Some(mut animation) = self.animation else {
            return;
        };
        if animation.selected_tick == tick {
            return;
        }
        animation.frame += 1;
        if animation.frame < clip_frames {
            self.animation = Some(animation);
            return;
        }
        let Some(slot) = self.pending else {
            self.animation = None;
            return;
        };
        let item = &mut items.slots[slot];
        let mut state = self.acquisition_state(
            item.model_id,
            item.source_state(),
            slot as i32,
        );
        if let Some(next_slot) = apply_acquisition_state(&mut state, animation.slot, kind) {
            self.left = (state.left_item >= 0).then_some(state.left_item as usize);
            self.right = (state.right_item >= 0).then_some(state.right_item as usize);
            self.right_model = self.right.map(|_| state.model_id);
            if state.item_state == 1 {
                item.change_model(state.model_id);
                item.mark_acquired();
            }
            if let Some(next_clip) = pickup_clip(next_slot) {
                self.animation = Some(PickupAnimation {
                    clip: next_clip,
                    slot: next_slot,
                    frame: 0,
                    selected_tick: tick,
                });
                return;
            }
        }
        self.pending = None;
        self.animation = None;
    }

    fn acquisition_state(
        &self,
        model_id: i32,
        item_state: i32,
        selected_slot: i32,
    ) -> AcquisitionState {
        AcquisitionState {
            left_item: self.left.map_or(-1, |slot| slot as i8),
            right_item: self.right.map_or(-1, |slot| slot as i8),
            pending_item: self.pending.map_or(-1, |slot| slot as i8),
            model_id,
            item_state,
            selected_slot,
        }
    }

    fn left_model(&self, items: &WorldItems) -> Option<i32> {
        self.left.and_then(|slot| items.slots.get(slot)).map(|item| item.model_id)
    }

    fn held_movement_choice(&self,items:&WorldItems,requested:i32)->Option<i32>{
        let right=self.right.and_then(|slot|items.slots.get(slot)).map(|item|item.model_id);
        fighting_force_pc_core::pc_player_animation_choice::choose_movement_slot(0x45,requested,self.left_model(items),right,false).1
    }
    ///44E320 chooses the slot before any root/pose/raw-action consumer reads it.
    pub fn idle_action<'a>(&self,items:&WorldItems,bank:&'a impl PlayerIdleBank)
        ->Result<PlayerIdleAction<'a>,String>{
        let right=self.right.and_then(|slot|items.slots.get(slot)).map(|item|item.model_id);
        let (_,selected)=fighting_force_pc_core::pc_player_animation_choice::choose_movement_slot(
            0x45,0x45,self.left_model(items),right,bank.idle_action_name(0x47).is_some());
        let slot=u16::try_from(selected.ok_or("equipment idle selection unexpectedly refused")?)
            .map_err(|_|"equipment idle slot exceeds source range")?;
        let clip=bank.idle_action_name(slot).ok_or_else(||format!("selected equipment idle{slot:x} has no actual bank binding"))?;
        Ok(PlayerIdleAction{slot,clip})
    }
    

    /// PC 0044e320 changes the movement clip while a launcher is in the
    /// right hand. The WALK3/RUN3/ROT10 root arrays match their bare clips;
    /// WALK3's footstep event moves from frame 14 to frame 15.
    pub fn held_walk_clip(&self, items: &WorldItems) -> &'static str {
        if self.held_movement_choice(items,0x52)==Some(0x55){return "WALK4"}
        match self.left_model(items) {
            Some(0x203) => return "WALK2",
            Some(0x1f8) => return "WALK5",
            _ => {}
        }
        if matches!(self.right_model, Some(0x203)) { "WALK2" }
        else if matches!(self.right_model, Some(0x1fa | 0x1fb | 0x1fd)) { "WALK3" }
        else { "WALK" }
    }

    pub fn held_run_clip(&self, items: &WorldItems) -> &'static str {
        match self.left_model(items) {
            Some(0x203) => return "RUN2",
            Some(0x1f8) => return "RUN5",
            _ => {}
        }
        if matches!(self.right_model, Some(0x203)) { "RUN2" }
        else if matches!(self.right_model, Some(0x1fa | 0x1fb | 0x1fd)) { "RUN3" }
        else { "RUN" }
    }

    pub fn held_turn_clip(&self, items: &WorldItems) -> &'static str {
        if self.held_movement_choice(items,0x5c)==Some(0x5d){return "ROT3"}
        match self.left_model(items) {
            Some(0x203) => return "ROT6",
            Some(0x1f8) => return "ROT15",
            _ => {}
        }
        if matches!(self.right_model, Some(0x203)) { "ROT6" }
        else if matches!(self.right_model, Some(0x1fa | 0x1fb | 0x1fd)) { "ROT10" }
        else { "ROT1" }
    }
}



/// Pickup branches in 0044e970 and names from the executable's 0046c8b0
/// table. Content loading and action selection share this list so a valid
/// source pickup cannot silently fail because its motion was not loaded.
pub const PLAYER_PICKUP_CLIPS: [(i32, &str); 11] = [
    (0x76, "PICK1"), (0x77, "PICK2"),
    (0x79, "PICK4A"), (0x7a, "PICK4B"),
    (0x7b, "PICK1B"), (0x7c, "PICK2B"), (0x7d, "PICK2C"),
    (0x7e, "PICK2A1"), (0x7f, "PICK2A2"),
    (0x80, "PICK5A"), (0x81, "PICK5B"),
];

pub fn pickup_clip(slot: i32) -> Option<&'static str> {
    PLAYER_PICKUP_CLIPS.iter().find_map(|&(source_slot, clip)| {
        (source_slot == slot).then_some(clip)
    })
}























#[path="world_items_checkpoint.rs"]
mod checkpoint;


