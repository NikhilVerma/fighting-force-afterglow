//! Composed PC first-player movement tick for healthy, unarmed digital input.
//!
//! Order follows FFORCE.EXE 00440d40: 0044e970 updates input/clip state,
//! then 0043b000 dispatches 00438670 to advance the ADT and move/collide.
//! Combat damage, analog input, and stage callbacks remain outside this
//! controlled path. Unarmed PUNCH1/KICK1 animation timing is included.
//! Reverse input uses Hawk's ROT1 clip and finishes with a half turn.

use crate::{
    pc_actor_spawn::ACTOR_BYTES,
    pc_actor_animation::{ActorAnimationState, AnimationBinding},
    pc_assets::AnimationClip,
    pc_collision::{self, RuntimeShape},
    pc_point_probe::probe_point,
    pc_attack_object_scan::AttackRecord,
    pc_movement,
    pc_player_active_movement::active_movement_requests,
    pc_player_animation_choice::{base_movement_slot, choose_movement_slot},
    pc_player_facing::{face_digital_direction, face_target_angle},
    pc_player_actor_proximity::{apply_proximity_heading, direction_to_nearby_actor, low_target_attack, ProximityDirection},
    pc_player_attack_history::PlayerAttackHistory,
    pc_spawn_item::ItemPool,
    pc_player_idle_transition::{idle_movement_request, IdleInput},
    pc_player_input::PlayerButtons,
    pc_item_acquisition::{apply_acquisition_state, begin_acquisition, AcquisitionState},
    pc_first_level_item_use::{configured_x_right_hand, use_first_level_right_hand_item, HeldItemAction, HeldItemActionEffect},
};

/// PC 0044e970 LAB_00451dd8, after a 0x93, 0x9a, or 0xfb hit clip ends.
/// The corresponding animation request is handled by `PcPlayerMovement`.
pub fn complete_player_hit_actor(
    actor: &mut [u8; ACTOR_BYTES], game_tick: i32,
) -> Result<(), String> {
    let health = i16::from_le_bytes(actor[0x42..0x44].try_into().unwrap());
    if health <= 0 {
        return Err("PC projectile-hit recovery entered dead-player game-over branch".into());
    }
    actor[0x4a..0x4c].copy_from_slice(&0i16.to_le_bytes());
    actor[0xb0..0xb4].copy_from_slice(&game_tick.wrapping_add(0x2d).to_le_bytes());
    Ok(())
}

/// Original 0044e970 clip-end requests at LAB_00451dd8/00451ec4.
pub fn player_hit_recovery_request(action: i32, clip_finished: bool) -> Option<i32> {
    if !clip_finished { return None; }
    match action {
        0x9a => Some(0x96),
        0x93 | 0xfb => Some(0x95),
        0x96 => Some(0x45),
        _ => None,
    }
}

/// State read from the live held item and actor before PC 0044e970.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldItemControl {
    pub right: Option<HeldItemAction>,
    pub left: Option<HeldItemAction>,
    pub health: i16,
    pub action: Option<HeldItemActionEffect>,
    pub drop_requested: bool,
    pub throw_requested: bool,
    pub throw_left_requested: bool,
    /// Item velocity at +0x20 from PC 0044e970's exhausted throw clip.
    pub throw_speed: Option<u16>,
}

pub struct ProximityContext<'a> {
    pub exe: &'a [u8],
    pub actors: &'a [[u8; ACTOR_BYTES]; 8],
    pub items: &'a ItemPool,
    pub mode: i32,
    pub collision_shapes: &'a [RuntimeShape],
    pub collision_records: &'a [AttackRecord],
}

fn low_punch_target(
    context: &ProximityContext<'_>, heading: u16,
    x_fixed: i32, z_fixed: i32, direction: Option<ProximityDirection>,
) -> Result<bool, String> {
    // 0044e970 probes a point 0x200 trig units ahead with 00437480.
    // A collision record whose +0x12 callback selector is nonzero selects 0x1c
    // before the grounded nearby-actor test.
    let [point_x, point_z] = crate::pc_point_probe::ground_attack_point(
        context.exe, heading, x_fixed, z_fixed,
    )?;
    let selected = probe_point(context.exe, point_x, point_z, context.collision_shapes)?;
    if let Some(index) = selected.hit_index {
        let record = context.collision_records.get(index)
            .ok_or("PC low-punch probe selected a missing collision record")?;
        if record.callback_index != 0 { return Ok(true); }
    }
    Ok(direction.is_some_and(|direction| low_target_attack(direction, context.actors)))
}

fn player_proximity(
    context: &ProximityContext<'_>, heading: u16, base: i32,
) -> Result<ProximityDirection, String> {
    let mut direction = direction_to_nearby_actor(
        context.exe, context.actors, context.items, 0, context.mode,
        heading as i16,
    )?;
    let locked = matches!(base,
        0x93 | 0x95 | 0x96 | 0xb1..=0xb3 | 0x76 | 0x79 | 0x7b | 0x7c | 0x7e |
        0x42 | 0x43 | 0x41 | 0x5c | 0x22 | 0x29 | 3 | 4 | 0x21 |
        0xab | 0xaa | 0xad | 0xb4..=0xba | 0x82 | 0x83);
    let actor = &context.actors[0];
    if actor[0x7a] != 0xff
        || i16::from_le_bytes(actor[0x42..0x44].try_into().unwrap()) <= 0
        || locked {
        direction.front = false;
        direction.rear = false;
    }
    Ok(direction)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PcPlayerMovement {
    pub animation: ActorAnimationState,
    pub attack_history: PlayerAttackHistory,
    pub buttons: PlayerButtons,
    /// Actor +0x40, written by 0044e320 before selecting the next clip.
    pub previous_base_slot: i16,
    pub heading: u16,
    pub desired_heading: i16,
    pub x_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
    pub previous_input: u32,
}

fn asset_for_slot<'a>(
    slot: i32,
    clips: &'a [AnimationClip],
    bindings: &'a [AnimationBinding],
) -> Result<(&'a AnimationClip, u16), String> {
    let binding = bindings
        .iter()
        .find(|binding| i32::from(binding.slot) == slot)
        .ok_or_else(|| format!("missing PC animation slot {slot:#x}"))?;
    let clip = clips
        .get(binding.clip_index)
        .ok_or("invalid PC clip binding")?;
    Ok((clip, binding.metadata_flags))
}

impl PcPlayerMovement {
    pub fn new_idle(
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
        x_fixed_16_16: i32,
        z_fixed_16_16: i32,
        heading: u16,
    ) -> Result<Self, String> {
        let mut animation = ActorAnimationState {
            slot: 0,
            next_frame: -1,
            roots: [0; 3],
            events: 0,
            field_20: 0,
            field_52: 0,
            field_54: 0,
        };
        let (clip, flags) = asset_for_slot(0x45, clips, bindings)?;
        animation.select_common(Some(clip), 0x45, flags, 0)?;
        let mut attack_history = PlayerAttackHistory::default();
        attack_history.select_animation_metadata(flags);
        Ok(Self {
            animation,
            attack_history,
            buttons: PlayerButtons { counters: [0; 6] },
            previous_base_slot: 0,
            heading,
            desired_heading: 0,
            x_fixed_16_16,
            z_fixed_16_16,
            previous_input: 0,
        })
    }

    fn select(
        &mut self,
        requested_slot: i32,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
    ) -> Result<(), String> {
        let (previous_base, chosen) =
            choose_movement_slot(self.animation.slot, requested_slot, None, None, false);
        self.previous_base_slot = previous_base;
        let chosen = chosen.ok_or("PC movement selection returned without a clip")?;
        let (clip, flags) = asset_for_slot(chosen, clips, bindings)?;
        if self.animation.select_common(Some(clip), chosen, flags, 0)? {
            self.attack_history.select_animation_metadata(flags);
        }
        Ok(())
    }

    /// Select a reaction requested by the original actor-contact callback.
    pub fn select_contact_reaction(
        &mut self,
        slot: i32,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
    ) -> Result<(), String> {
        // Contact callbacks call 00437a60 directly, bypassing 0044e320.
        // The latter alone writes actor +0x40 (previous normalized slot).
        let (clip, flags) = asset_for_slot(slot, clips, bindings)?;
        if self.animation.select_common(Some(clip), slot, flags, 0)? {
            self.attack_history.select_animation_metadata(flags);
        }
        Ok(())
    }

    /// `00409210` calls `004488f0` immediately after selecting the vehicle
    /// hit clip, before the ordinary `00438670` movement pass.
    pub fn advance_contact_pose(
        &mut self,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
    ) -> Result<(), String> {
        let (clip, _) = asset_for_slot(self.animation.slot, clips, bindings)?;
        self.animation.advance(Some(clip))?;
        Ok(())
    }

    fn select_with_right_item(
        &mut self,
        requested_slot: i32,
        right_model: Option<i32>,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
    ) -> Result<(), String> {
        let (previous_base, chosen) = choose_movement_slot(
            self.animation.slot, requested_slot, None, right_model,
            bindings.iter().any(|binding| binding.slot == 0x47),
        );
        self.previous_base_slot = previous_base;
        let chosen = chosen.ok_or("PC held-item movement selection returned without a clip")?;
        let (clip, flags) = asset_for_slot(chosen, clips, bindings)?;
        if self.animation.select_common(Some(clip), chosen, flags, 0)? {
            self.attack_history.select_animation_metadata(flags);
        }
        Ok(())
    }

    fn select_punch_or_pickup(
        &mut self,
        acquisition: Option<&mut AcquisitionState>,
        held: Option<&mut HeldItemControl>,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
        low_target: bool,
    ) -> Result<(), String> {
        if let Some(state) = held {
            if let Some(item) = state.right.as_mut() {
                let effect = use_first_level_right_hand_item(item)?;
                if let Some(slot) = effect.animation_slot {
                    self.select(slot as i32, clips, bindings)?;
                }
                if effect.reset_input_latch { self.buttons.counters = [0; 6]; }
                state.action = Some(effect);
                return Ok(());
            }
        }
        if let Some(state) = acquisition {
            if state.left_item == -1 && state.right_item == -1 && state.selected_slot >= 0 {
                if let Some(slot) = begin_acquisition(state) {
                    self.select(slot, clips, bindings)?;
                    self.buttons.counters = [0; 6];
                }
                return Ok(());
            }
        }
        self.select(if low_target { 0x1c } else { 0 }, clips, bindings)?;
        self.buttons.counters = [0; 6];
        Ok(())
    }

    pub fn tick(
        &mut self,
        exe: &[u8],
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
        input: u32,
        camera_heading: i16,
        two_player_separation: bool,
        collision_shapes: &[RuntimeShape],
    ) -> Result<(), String> {
        self.control(
            clips,
            bindings,
            input,
            camera_heading,
            two_player_separation,
        )?;
        self.advance_animation(exe, clips, bindings, collision_shapes)
    }

    /// PC `0044e970` input and clip selection, before enemy callbacks.
    pub fn control(
        &mut self,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
        input: u32,
        camera_heading: i16,
        two_player_separation: bool,
    ) -> Result<(), String> {
        self.control_with_acquisition(
            clips, bindings, input, camera_heading, two_player_separation, 0, None,
        )
    }

    /// The item state is read from the live stage pool before `0044e970` and
    /// written back after its player branch. `None` retains the unarmed path.
    pub fn control_with_acquisition(
        &mut self,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
        input: u32,
        camera_heading: i16,
        two_player_separation: bool,
        event_kind: i32,
        mut acquisition: Option<&mut AcquisitionState>,
    ) -> Result<(), String> {
        self.control_with_held_item(clips, bindings, input, camera_heading,
            two_player_separation, event_kind, acquisition.as_deref_mut(), None)
    }

    pub fn control_with_held_item(
        &mut self,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
        input: u32,
        camera_heading: i16,
        two_player_separation: bool,
        event_kind: i32,
        acquisition: Option<&mut AcquisitionState>,
        held: Option<&mut HeldItemControl>,
    ) -> Result<(), String> {
        self.control_with_held_item_and_proximity(
            clips, bindings, input, camera_heading, two_player_separation,
            event_kind, acquisition, held, None,
        )
    }

    pub fn control_with_held_item_and_proximity(
        &mut self,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
        input: u32,
        camera_heading: i16,
        two_player_separation: bool,
        event_kind: i32,
        mut acquisition: Option<&mut AcquisitionState>,
        mut held: Option<&mut HeldItemControl>,
        proximity: Option<ProximityContext<'_>>,
    ) -> Result<(), String> {
        if two_player_separation {
            return Err("two-player separation is not composed in this runtime".into());
        }
        let base = base_movement_slot(self.animation.slot);
        let mut nearby = None;
        if base == 0x45 {
            if self.animation.next_frame == -1 {
                let right_model = acquisition.as_ref().and_then(|state|
                    (state.right_item >= 0).then_some(state.model_id));
                self.select_with_right_item(0x45, right_model, clips, bindings)?;
            }
            let transition = idle_movement_request(IdleInput {
                controller_word: input,
                camera_heading,
                heading: self.heading,
                desired_heading: self.desired_heading,
                run_counter: self.buttons.counters[5],
                player_character: event_kind,
            });
            self.heading = transition.heading;
            self.desired_heading = transition.desired_heading;
            if let Some(context) = proximity.as_ref() {
                let direction = player_proximity(context, self.heading, base)?;
                self.heading = apply_proximity_heading(self.heading, direction);
                nearby = Some(direction);
            }
            self.buttons
                .tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            if let Some(slot) = transition.requested_slot {
                if slot == 0x5c {
                    // 0044e320 remaps a reverse-walk request through the
                    // held right item. Model 0x1f3 chooses slot 0x5e.
                    let right_model = acquisition.as_ref().and_then(|state|
                        (state.right_item >= 0).then_some(state.model_id));
                    self.select_with_right_item(slot, right_model, clips, bindings)?;
                } else {
                    self.select(slot, clips, bindings)?;
                }
                // 0044e970 sets actor +0x0c to WALK before 0044e320 for
                // the idle-to-WALK and reverse-turn requests. Its +0x40
                // write therefore records WALK, not the old idle clip.
                if matches!(slot, 0x52 | 0x5c) {
                    self.previous_base_slot = 0x52;
                }
                for _ in 0..transition.fast_forward_frames {
                    let (clip, _) = asset_for_slot(self.animation.slot, clips, bindings)?;
                    self.animation.advance(Some(clip))?;
                }
            }
            // 0044e970 tests buffered actions against the newly selected
            // normalized slot. Reverse movement selects ROT1 (0x5c), which
            // is outside its standing/walking/running attack gate.
            if base_movement_slot(self.animation.slot) != 0x5c {
                if self.buttons.counters[3] != 0
                    && held.as_ref().is_some_and(|state| state.right.is_some())
                {
                    let effect = configured_x_right_hand(self.animation.slot);
                    self.select(effect.animation_slot.unwrap() as i32, clips, bindings)?;
                    self.buttons.counters = [0; 6];
                    if let Some(state) = held.as_deref_mut() {
                        state.action = Some(effect);
                    }
                } else if self.buttons.counters[2] != 0
                    && held.as_ref().is_some_and(|state| state.right.is_some())
                {
                    // The pre-dispatch right-hand branch of 0044e970 handles
                    // an idle kick latch before the unarmed KICK1 branch. Its
                    // choice depends on the current raw standing variant.
                    let slot = if self.animation.slot == 0x46 {
                        0xa1
                    } else {
                        0x9f
                    };
                    self.select(slot, clips, bindings)?;
                    self.buttons.counters = [0; 6];
                } else if (self.buttons.counters[3] != 0 || self.buttons.counters[2] != 0)
                    && held.as_ref().is_some_and(|state| state.left.is_some())
                    && base_movement_slot(self.animation.slot) == 0x45
                {
                    // 0044e970 checks both attack counters for the left hand
                    // after the right-hand choice. Raw 0x4e throws from joint
                    // 2; other standing clips release held items immediately.
                    let throwing = self.animation.slot == 0x4e;
                    self.buttons.counters = [0; 6];
                    if throwing {
                        self.select(0xa3, clips, bindings)?;
                    } else {
                        self.select(0x45, clips, bindings)?;
                    }
                    if let Some(state) = held.as_deref_mut() {
                        if !throwing {
                            state.drop_requested = true;
                        }
                    }
                } else if self.try_secondary_held_action(held.as_deref_mut(), clips, bindings)? {
                } else if self.buttons.counters[2] != 0 {
                    // 0044e970 tests the kick latch before the punch latch for
                    // an unarmed player in STBY1. 00449600 clears all six.
                    let low = if let Some(context) = proximity.as_ref() {
                        low_punch_target(
                            context,
                            self.heading,
                            self.x_fixed_16_16,
                            self.z_fixed_16_16,
                            nearby,
                        )?
                    } else {
                        false
                    };
                    self.select(if low { 0x1c } else { 0x1a }, clips, bindings)?;
                    self.buttons.counters = [0; 6];
                } else if self.buttons.counters[0] != 0 {
                    let low = if let Some(context) = proximity.as_ref() {
                        low_punch_target(
                            context,
                            self.heading,
                            self.x_fixed_16_16,
                            self.z_fixed_16_16,
                            nearby,
                        )?
                    } else {
                        false
                    };
                    self.select_punch_or_pickup(
                        acquisition.as_deref_mut(),
                        held.as_deref_mut(),
                        clips,
                        bindings,
                        low,
                    )?;
                } else if self.buttons.counters[3] != 0 {
                    // 0044ff1f consumes the configured 0x100 action at STBY1.
                    self.buttons.counters = [0; 6];
                    self.select(0x18, clips, bindings)?;
                }
            }
        } else if base == 0x52 || base == 0x57 {
            let facing = face_digital_direction(
                base,
                input,
                camera_heading,
                self.heading,
                self.desired_heading,
            );
            self.heading = facing.heading;
            self.desired_heading = facing.desired_heading;
            if let Some(context) = proximity.as_ref() {
                let direction = player_proximity(context, self.heading, base)?;
                self.heading = apply_proximity_heading(self.heading, direction);
                nearby = Some(direction);
            }
            let finished_before_input = self.animation.next_frame == -1;
            let slot_before_input = self.animation.slot;
            let result = active_movement_requests(
                self.animation.slot,
                input,
                self.previous_input,
                self.buttons,
                two_player_separation,
            )
            .ok_or("not a PC WALK/RUN slot")?;
            let had_movement_request = !result.requested_slots.is_empty();
            self.buttons = result.buttons;
            for slot in result.requested_slots {
                if matches!(slot, 0x45 | 0x5c) {
                    // PC 0045097e calls 0044e320 after WALK ends. That
                    // selector reads the held right item: model 0x1dd maps
                    // the frame-6920 request 0x45 to clip 0x47.
                    let right_model = held.as_ref().and_then(|state|
                        state.right.map(|item| item.model_id));
                    self.select_with_right_item(slot, right_model, clips, bindings)?;
                } else {
                    self.select(slot, clips, bindings)?;
                }
            }
            // 0044e970 handles buffered attacks after WALK/RUN movement
            // requests. RUN uses separate KICK/PUNCH clips. Its kick requires
            // actor +0x40 to report a prior RUN selection through 0044e320.
            if base == 0x52 {
                if self.try_secondary_held_action(held.as_deref_mut(), clips, bindings)? {
                } else if self.buttons.counters[2] != 0 {
                    let low = if let Some(context) = proximity.as_ref() {
                        low_punch_target(context, self.heading, self.x_fixed_16_16,
                            self.z_fixed_16_16, nearby)?
                    } else { false };
                    self.select(if low { 0x1c } else { 0x1a }, clips, bindings)?;
                    self.buttons.counters = [0; 6];
                } else if self.buttons.counters[0] != 0 {
                    let low = if let Some(context) = proximity.as_ref() {
                        low_punch_target(context, self.heading, self.x_fixed_16_16,
                            self.z_fixed_16_16, nearby)?
                    } else { false };
                    self.select_punch_or_pickup(acquisition.as_deref_mut(), held.as_deref_mut(), clips, bindings, low)?;
                }
            } else if self.buttons.counters[2] != 0 && self.previous_base_slot == 0x57 {
                self.select(0x42, clips, bindings)?;
                self.buttons.counters = [0; 6];
            } else if self.buttons.counters[0] != 0 {
                self.select(0x43, clips, bindings)?;
            }
            // The clip-end branch at 0045119c runs after the attack checks.
            // In particular, a buffered run kick tests actor +0x40 before
            // a finished RUN clip renews itself and writes 0x57 there.
            if finished_before_input && !had_movement_request
                && self.animation.slot == slot_before_input
            {
                let next = if input & 0xf == 0 { 0x45 }
                    else if self.buttons.counters[5] == 0 { 0x52 }
                    else { 0x57 };
                self.select(next, clips, bindings)?;
            }
        } else if matches!(base, 0x76 | 0x7b | 0x7e | 0x79 | 0x80) {
            self.buttons.tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            if self.animation.next_frame == -1 {
                let state = acquisition.as_deref_mut()
                    .ok_or("PC acquisition animation needs live item state")?;
                let next = apply_acquisition_state(state, base, event_kind)
                    .ok_or("unsupported PC acquisition state")?;
                self.select(next, clips, bindings)?;
            }
        } else if matches!(base, 0x77 | 0x7a | 0x7c | 0x7d | 0x7f | 0x81) {
            // `0044e970:0044f223..0044f32c` executes digital facing and
            // actor proximity before dispatching these active clips.
            if input & 0xf != 0 {
                let facing = face_digital_direction(
                    base, input, camera_heading, self.heading, self.desired_heading,
                );
                self.heading = facing.heading;
                self.desired_heading = facing.desired_heading;
                if let Some(context) = proximity.as_ref() {
                    let direction = player_proximity(context, self.heading, base)?;
                    self.heading = apply_proximity_heading(self.heading, direction);
                    nearby = Some(direction);
                }
            }
            self.buttons.tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            if self.animation.next_frame == -1 {
                let right_model = acquisition.as_ref().and_then(|state|
                    (state.right_item >= 0).then_some(state.model_id));
                self.select_with_right_item(0x45, right_model, clips, bindings)?;
            }
        } else if matches!(base, 0x21 | 0x23 | 0x27 | 0x42 | 0x43 | 0xc0 | 0xa0 | 0xa2 | 0xa4 | 0x9e) {
            if base == 0x9e && input & 0xf != 0 {
                // `0044e970` keeps JUMP1's previous desired angle while
                // actor frame +0x04 is below eight, but still executes the
                // signed turn step. Later frames use digital facing.
                let facing = if self.animation.next_frame < 8 {
                    face_target_angle(base, self.desired_heading,
                        self.heading, self.desired_heading)
                } else {
                    face_digital_direction(base, input, camera_heading,
                        self.heading, self.desired_heading)
                };
                self.heading = facing.heading;
                self.desired_heading = facing.desired_heading;
            }
            if matches!(base, 0x23 | 0x27 | 0xc0) {
                // 0044e970 runs the shared digital facing pass before
                // dispatching these clip callbacks. Slot 0xc0 remains in
                // this pass while an Up input turns the player.
                let facing = face_digital_direction(
                    base, input, camera_heading, self.heading, self.desired_heading,
                );
                self.heading = facing.heading;
                self.desired_heading = facing.desired_heading;
                if let Some(context) = proximity.as_ref() {
                    let direction = player_proximity(context, self.heading, base)?;
                    self.heading = apply_proximity_heading(self.heading, direction);
                    nearby = Some(direction);
                }
            }
            self.buttons.tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            // 0044e970's JUMP1 branch accepts a buffered kick before
            // animation frame eight and selects KICK4 (0x27).
            if base == 0x9e
                && self.animation.next_frame != -1
                && self.animation.next_frame < 8
                && self.buttons.counters[0] == 0
                && self.buttons.counters[2] != 0
            {
                self.select(0x27, clips, bindings)?;
                self.buttons.counters = [0; 6];
            } else if base == 0x9e
                && self.animation.next_frame != -1
                && self.animation.next_frame < 8
                && self.buttons.counters[0] != 0
                && held.as_ref().is_some_and(|state| state.health > 0x20)
            {
                // 0044e970's early JUMP1 punch is the health-costing
                // 0x21 action, including its 00432330 held-item release.
                let state = held.as_deref_mut().unwrap();
                state.health -= 0x20;
                state.action = Some(HeldItemActionEffect {
                    animation_slot: Some(0x21),
                    sound_id: Some(0x2f),
                    reset_input_latch: true,
                    ..Default::default()
                });
                state.drop_requested = state.left.is_some() || state.right.is_some();
                self.select(0x21, clips, bindings)?;
                self.buttons.counters = [0; 6];
            }
            if self.animation.next_frame == -1 {
                let right_model = held.as_ref().and_then(|state|
                    state.right.map(|item| item.model_id));
                self.select_with_right_item(0x45, right_model, clips, bindings)?;
            }
        } else if matches!(base, 0x9f | 0xa1 | 0xa3) {
            self.buttons.tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            if self.animation.next_frame == -1 {
                let (next, speed) = match base {
                    0x9f => (0xa0, 0x40),
                    0xa1 => (0xa2, 0x20),
                    _ => (0xa4, 0x20),
                };
                self.select(next, clips, bindings)?;
                if let Some(state) = held.as_deref_mut() {
                    state.throw_requested = true;
                    state.throw_left_requested = base == 0xa3;
                    state.throw_speed = Some(speed);
                }
            }
        } else if matches!(base, 0x93 | 0x9a | 0xfb) {
            // PC 0044e970 holds these three hit clips until their last ADT
            // frame, then LAB_00451dd8 requests a recovery clip. 0x93
            // preserves its desired heading during digital input. Both
            // 0x9a and 0xfb use the ordinary facing pass; 0xfb also runs
            // the nearby-actor correction (0044f32c). The real-clock PC
            // route writes 57 -> 185 -> 169 on 0xfb at frame 4556.
            if matches!(base, 0x9a | 0xfb) {
                let facing = face_digital_direction(
                    base, input, camera_heading, self.heading, self.desired_heading,
                );
                self.heading = facing.heading;
                self.desired_heading = facing.desired_heading;
                if base == 0xfb && input & 0xf != 0 {
                    if let Some(context) = proximity.as_ref() {
                        let direction = player_proximity(context, self.heading, base)?;
                        self.heading = apply_proximity_heading(self.heading, direction);
                        nearby = Some(direction);
                    }
                }
            }
            self.buttons.tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            if let Some(slot) = player_hit_recovery_request(base, self.animation.next_frame == -1) {
                self.select(slot, clips, bindings)?;
            }
        } else if base == 0x95 {
            // PC 0044e970 holds the recovery pose while this ADT clip runs.
            self.buttons.tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            // At clip end, the nested dispatch falls through 00451e55 and
            // requests the ordinary standing slot.
            if self.animation.next_frame == -1 { self.select(0x45, clips, bindings)?; }
        } else if base == 0x96 {
            // PC 0044e970 LAB_00451ec4: the turned recovery clip keeps its
            // facing until its end, then rotates 0x400 and returns to STBY1.
            self.buttons.tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            if self.animation.next_frame == -1 {
                self.heading ^= 0x400;
                self.desired_heading = self.heading.wrapping_shl(5) as i16;
                self.select(player_hit_recovery_request(base, true).unwrap(), clips, bindings)?;
            }
        } else if matches!(base, 0x85..=0x89 | 0x98 | 0x99) {
            // PC 0044e970 keeps ordinary hit reactions until their ADT clip
            // ends, then its 00451e55 branch requests STBY1 (0x45) through
            // 0044e320, which selects the held-item standing clip.
            // The shared digital-facing pass still runs before 0042b9a0, so
            // directional input can turn the actor during a reaction.
            let facing = face_digital_direction(
                base, input, camera_heading, self.heading, self.desired_heading,
            );
            self.heading = facing.heading;
            self.desired_heading = facing.desired_heading;
            self.buttons.tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            if self.animation.next_frame == -1 {
                let right_model = held.as_ref().and_then(|state|
                    state.right.map(|item| item.model_id));
                self.select_with_right_item(0x45, right_model, clips, bindings)?;
            }
        } else if base == 0x5c {
            // ROT1 locks directional input until its final ADT frame. The
            // 00451ec4 end branch then rotates the actor half a turn and
            // requests STBY1; held direction is handled on the next tick.
            let masked_input = input & !0xf;
            self.buttons
                .tick_action_counters(masked_input & !self.previous_input);
            self.buttons.latch_action_bits(masked_input);
            self.previous_input = masked_input;
            if self.animation.next_frame == -1 {
                self.heading ^= 0x400;
                self.desired_heading = self.heading.wrapping_shl(5) as i16;
                // 00451efc calls 0044e320 for this request. With a held
                // model 0x1dd, frame 10016 selects 0x47 after ROT1.
                let right_model = held.as_ref().and_then(|state|
                    state.right.map(|item| item.model_id));
                self.select_with_right_item(0x45, right_model, clips, bindings)?;
            }
        } else if matches!(base, 0x18 | 0x19) {
            // 0044ff1f chains 0x18 to 0x19 on ADT event 0x200 when
            // another 0x100 edge is buffered. At 00451ec4, 0x19's
            // exhausted clip turns by 0x400 before returning to STBY1.
            self.buttons.tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            if base == 0x18 && self.animation.events & 0x200 != 0
                && self.buttons.counters[3] != 0
            {
                self.buttons.counters = [0; 6];
                self.select(0x19, clips, bindings)?;
            } else if self.animation.next_frame == -1 {
                if base == 0x19 {
                    self.heading ^= 0x400;
                    self.desired_heading = self.heading.wrapping_shl(5) as i16;
                }
                self.select(0x45, clips, bindings)?;
            }
        } else if matches!(base, 0 | 1 | 2 | 0x1a | 0x1b | 0x1c) {
            // 0044e970 returns an exhausted unarmed attack to STBY1. The
            // attack's ADT frames still advance and apply their root motion.
            // The generic digital facing branch runs before attack handling,
            // so held direction also turns an actor during PUNCH1/KICK1.
            let facing = face_digital_direction(
                base,
                input,
                camera_heading,
                self.heading,
                self.desired_heading,
            );
            self.heading = facing.heading;
            self.desired_heading = facing.desired_heading;
            self.buttons
                .tick_action_counters(input & !self.previous_input);
            self.buttons.latch_action_bits(input);
            // 0044e970 tests the current ADT event bit 0x200 while an
            // attack is active. A buffered punch advances 0 -> 1 -> 2;
            // a buffered kick advances 0x1a -> 0x1b. 00449600 then clears
            // the six action counters.
            let chain = if self.animation.events & 0x200 != 0 {
                match base {
                    0 | 1 if self.buttons.counters[0] != 0 => Some(base + 1),
                    0x1a if self.buttons.counters[2] != 0 => Some(0x1b),
                    _ => None,
                }
            } else { None };
            if let Some(slot) = chain {
                self.select(slot, clips, bindings)?;
                self.buttons.counters = [0; 6];
            } else if self.animation.next_frame == -1 {
                // The 0044e970 exhausted-attack branch calls 0044e320.
                // That selector maps standing 0x45 to 0x48 while Hawk
                // still holds model 0x1f3, even when its uses are zero.
                let right_model = held.as_ref().and_then(|state|
                    state.right.map(|item| item.model_id));
                self.select_with_right_item(0x45, right_model, clips, bindings)?;
            }
        } else {
            return Err(format!("unsupported PC player movement slot {base:#x}"));
        }
        if base != 0x5c {
            self.previous_input = input;
        }
        if nearby.is_none() {
            if let Some(context) = proximity.as_ref() {
                let direction = player_proximity(context, self.heading, base)?;
            self.heading = apply_proximity_heading(self.heading, direction);
            }
        }
        Ok(())
    }

    fn try_secondary_held_action(
        &mut self,
        held: Option<&mut HeldItemControl>,
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
    ) -> Result<bool, String> {
        if self.buttons.counters[1] == 0 {
            return Ok(false);
        }
        let mut held = held;
        if held.as_ref().and_then(|state| state.right).is_some_and(|item| item.model_id >= 0x20a) {
            self.select(0xa1, clips, bindings)?;
            self.buttons.counters = [0; 6];
            if let Some(state) = held.as_deref_mut() {
                state.action = Some(HeldItemActionEffect {
                    animation_slot: Some(0xa1),
                    reset_input_latch: true,
                    ..Default::default()
                });
            }
            return Ok(true);
        }
        if self.buttons.counters[0] != 0 && held.as_ref().is_some_and(|state| state.health > 0x20) {
            let state = held.as_deref_mut().unwrap();
            state.health -= 0x20;
            self.select(0x21, clips, bindings)?;
            self.buttons.counters = [0; 6];
            state.action = Some(HeldItemActionEffect {
                animation_slot: Some(0x21),
                sound_id: Some(0x2f),
                reset_input_latch: true,
                ..Default::default()
            });
            state.drop_requested = true;
            return Ok(true);
        }
        if self.buttons.counters[0] == 0 && self.buttons.counters[2] == 0 {
            // 0044e970 selects JUMP1 for the secondary button when neither
            // attack button is buffered. A held item is not required.
            if self.animation.slot != 0x57 && self.previous_base_slot != 0x57 {
                self.select(0x9e, clips, bindings)?;
            }
            self.buttons.counters = [0; 6];
            return Ok(true);
        }
        Ok(false)
    }

    /// PC `00438670` player ADT/root update, after enemy callbacks.
    pub fn advance_animation(
        &mut self,
        exe: &[u8],
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
        collision_shapes: &[RuntimeShape],
    ) -> Result<(), String> {
        self.advance_animation_observed(exe, clips, bindings, collision_shapes, |_| Ok(()))
    }

    /// The original `00437ce0` dispatches attached object callbacks during
    /// the motion solve. Keep their order relative to later actor separation.
    pub fn advance_animation_observed(
        &mut self,
        exe: &[u8],
        clips: &[AnimationClip],
        bindings: &[AnimationBinding],
        collision_shapes: &[RuntimeShape],
        mut on_contact: impl FnMut(usize) -> Result<(), String>,
    ) -> Result<(), String> {
        let previous_roots = self.animation.roots;
        let (clip, flags) = asset_for_slot(self.animation.slot, clips, bindings)?;
        self.animation.advance(Some(clip))?;
        // 00438670's metadata-bit-0 branch accumulates the previous ADT
        // forward root in actor +0x20 before contact or pose construction.
        if flags & 1 != 0 {
            self.animation.field_20 = self.animation.field_20.wrapping_add(previous_roots[2]);
            // `00438670` still calls `00437ce0` in this metadata branch.
            // A stationary actor can be pushed by an overlapping object;
            // frame 9695's oriented car record moves Hawk one world unit.
            let resolved = pc_collision::resolve_runtime_shapes_observed(
                exe, self.x_fixed_16_16, self.z_fixed_16_16,
                self.x_fixed_16_16, self.z_fixed_16_16, collision_shapes,
                &mut on_contact,
            )?;
            self.x_fixed_16_16 = resolved.x_fixed_16_16;
            self.z_fixed_16_16 = resolved.z_fixed_16_16;
        } else if let Some(proposal) = pc_movement::propose_root_motion(
            exe,
            flags,
            self.heading as i16,
            previous_roots[1],
            previous_roots[2],
            self.x_fixed_16_16,
            self.z_fixed_16_16,
        )? {
            let resolved = pc_collision::resolve_runtime_shapes_observed(
                exe,
                self.x_fixed_16_16,
                self.z_fixed_16_16,
                proposal.x_fixed_16_16,
                proposal.z_fixed_16_16,
                collision_shapes,
                &mut on_contact,
            )?;
            self.x_fixed_16_16 = resolved.x_fixed_16_16;
            self.z_fixed_16_16 = resolved.z_fixed_16_16;
        }
        Ok(())
    }
}
