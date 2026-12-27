//! First-stage world state joining the PC map loader, collision array, gate
//! callback, stage callback, and movement collision view.
//!
//! Collision record +0x0c is owned by `records`. `gate_record` represents
//! 00c6f984 as an index into that array, not a second collision-code value.

use crate::pc_attack_object_scan::{self, AttackRecord, Contact};
use crate::pc_breakable_box::MetalBox;
use crate::pc_car_body::{self, CarBody, CarCollision, CarHit, CarHitResult};
use crate::pc_car_final_break::{self, CarFinalBreakInput, CarFinalBreakResult};
use crate::pc_collision::{self, CollisionResult, RuntimeShape};
use crate::pc_jeep_collision::{self, JeepCollision, JeepCollisionResult, JeepHit, JeepObject};
use crate::pc_object_collision;
use crate::pc_stage_box_objects::{self, BoxObject};
use crate::pc_stage_gate_activation::{self, GateCollision, GateEvent, GateObject};
use crate::pc_stage_initial_state::{self, InitialMapObject, InitialStageMap};
use crate::pc_stage_progression::StagePlayers;
use crate::pc_stage_runtime::StageRuntime;
use crate::pc_vehicle_body_hit::{self, VehicleBodyHit, VehicleBodyHitInput};
use crate::pc_vehicle_body_transition::{self, VehicleFirstTransition, VehicleFirstTransitionInput};
use crate::pc_vehicle_body_breakout::{
    self, VehicleBreakoutHit, VehicleBreakoutInput, VehicleModel3fRegularHit,
};
use crate::pc_vehicle_body_40::{self, Vehicle40Impact, Vehicle40ImpactInput};
use crate::pc_stage_object_updates::{self, GateUpdate, JeepCollisionProfile, JeepUpdate};
use crate::pc_stage_object_updates::FallingGateUpdate;
use crate::pc_car_transition_effects::spawn_model_366;
use crate::pc_car_body_update_debris::spawn_phase_two_debris;
use crate::pc_impact_effects::ImpactParticlePool;
use crate::pc_audio::SoundRequest;
use crate::pc_vehicle_audio::VehicleAudioCommand;
use crate::pc_rng_stream::{DrawSource, RandomWordSource};
use crate::pc_stage_vehicle::VehicleCollisionProbe;
use crate::pc_vehicle_contact::select_vehicle_contact;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldObject {
    pub placement: InitialMapObject,
    /// PC object +0x28/+0x2c/+0x30, read as final-break effect pose.
    pub effect_position: [i32; 3],
    /// Live object +0x12 and +0x14, driven by model callbacks.
    pub angle: i16,
    pub alternate_angle: i16,
    pub hit_timer: i16,
    /// PC object +0x18, signed traffic speed.
    pub speed: i16,
    pub extra_timer: i16,
    /// PC object +0x1c, gate's captured X baseline.
    pub base_x: i16,
    /// True when PC object +0x1e contains a channel token.
    pub loop_sound_active: bool,
    /// PC object +0x1e: original sound ID returned by `00442600`, plus one.
    pub loop_sound_channel_plus_one: i16,
    /// PC object +0x20, used by the car loop-sound lifetime callback.
    pub loop_sound_pitch: i16,
    /// PC object +0x24, selected by the car breakout branch for later draw.
    pub effect_model_id: i32,
}

pub struct StageWorld {
    pub objects: Vec<WorldObject>,
    pub records: Vec<AttackRecord>,
    /// Collision-array index -> object slot created from the same MPD row.
    /// Map collision records have no linked object.
    record_object_slots: Vec<Option<usize>>,
    /// Collision record selected by a valid 0043e0e0 call; initially null.
    pub gate_record: Option<usize>,
    gate_object: usize,
    gate_collision: usize,
    /// PC `00c735e4`, the car hit side selected by the collision scan.
    car_impact_side: i32,
    /// PC globals 00c6d2ac and 00c6bea0, written by the final car break.
    pub car_break_timer: i32,
    pub car_break_effect: i32,
    traffic_choices: [i16; 16],
    traffic_profiles: Vec<(i16, JeepCollisionProfile)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CarDispatchOutcome {
    Hit(CarHitResult),
    FinalBreak {
        input: CarFinalBreakInput,
        result: CarFinalBreakResult,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleDebrisOrigin {
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub heading: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleBreakoutOrigin {
    pub effect_x_fixed: i32,
    pub effect_z_fixed: i32,
    pub heading: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VehicleBodyDispatchOutcome {
    Hit(VehicleBodyHit),
    Model40Impact(Vehicle40Impact),
    Model3fHit(VehicleModel3fRegularHit),
    FirstTransition {
        result: VehicleFirstTransition,
        debris_origin: VehicleDebrisOrigin,
    },
    Breakout {
        result: VehicleBreakoutHit,
        origin: VehicleBreakoutOrigin,
    },
}

impl CarDispatchOutcome {
    pub fn attacker_hit_count_delta(&self) -> i16 {
        match self {
            Self::Hit(result) => result.attacker_hit_count_delta,
            Self::FinalBreak { result, .. } => result.attacker_hit_count_delta,
        }
    }
}

pub struct LoadedStageWorld {
    pub world: StageWorld,
    /// Pass its items and wave objects to `StageInitialState`.
    pub initial: InitialStageMap,
}

impl StageWorld {
    /// 00431ba0 creates objects and 24 map collisions; 004321e0 appends the
    /// nine object collisions in placement order. No record indices are
    /// supplied by callers or inferred from an attack point.
    pub fn load_stage11(
        exe: &[u8],
        mpd: &[u8],
        models_wad: &[u8],
        random_words: [u16; 4],
    ) -> Result<LoadedStageWorld, String> {
        let map = crate::pc_level_data::stage11_map(exe, mpd)?;
        let initial = pc_stage_initial_state::load_stage11_initial_map(exe, mpd, random_words)?;
        let object_collisions =
            pc_object_collision::stage11_object_collisions(exe, models_wad, &map)?;
        let mut records = pc_attack_object_scan::stage11_attack_records(&map, &object_collisions);
        if initial.objects.len() != 69
            || map.collision_records.len() != 24
            || object_collisions.len() != 9
            || records.len() != 33
        {
            return Err("unexpected PC first-stage world layout".into());
        }
        // 00431ba0 links every non-circle map record to the first expanded
        // stage object whose integer X/Z lie inside its inclusive bounds.
        // This link is read by 0043c1c0 on projectile impact even when the
        // same record's collision code is only 2 and melee ignores it.
        let mut record_object_slots = Vec::with_capacity(records.len());
        for record in &map.collision_records {
            let object_slot = match record.geometry {
                crate::pc_level_data::CollisionGeometry::Rectangle {
                    min_x,
                    max_x,
                    min_z,
                    max_z,
                } => initial.objects.iter().position(|object| {
                    let x = object.x_fixed >> 16;
                    let z = object.z_fixed >> 16;
                    min_x <= x && x <= max_x && min_z <= z && z <= max_z
                }),
                crate::pc_level_data::CollisionGeometry::Circle { .. } => None,
            };
            let current = &mut records[record_object_slots.len()];
            current.has_object = object_slot.is_some();
            current.object_index = object_slot;
            record_object_slots.push(object_slot);
        }
        let mut claimed_object_slots = vec![false; initial.objects.len()];
        for collision in &object_collisions {
            // 00411dc0 expands one 0x398 marker into three consecutive
            // identical-ID jeeps. 004321e0 appends their collision records
            // in that same order, so claim each matching object once.
            let slot = initial
                .objects
                .iter()
                .enumerate()
                .find(|(index, object)| {
                    !claimed_object_slots[*index]
                        && object.source_mpd_offset == collision.source_mpd_offset
                        && object.id == i32::from(collision.model_id)
                })
                .map(|(index, _)| index)
                .ok_or_else(|| {
                    format!(
                        "PC collision at MPD offset {:#x} has no object",
                        collision.source_mpd_offset
                    )
                })?;
            claimed_object_slots[slot] = true;
            record_object_slots.push(Some(slot));
        }
        // 004321e0 stores a pointer to the expanded object, not the local
        // collision ordinal. Keep the scanner's contact in the same slot
        // space as `objects` and `record_object_slots`.
        for (record, slot) in records.iter_mut().zip(&record_object_slots) {
            record.object_index = *slot;
            record.has_object = slot.is_some();
        }
        let gate_placement = map
            .objects
            .iter()
            .filter(|row| row.model_id == 0x46)
            .collect::<Vec<_>>();
        if gate_placement.len() != 1 {
            return Err("PC stage gate placement is not unique".into());
        }
        let gate_collision_local = object_collisions
            .iter()
            .position(|row| {
                row.model_id == 0x46 && row.source_mpd_offset == gate_placement[0].mpd_offset
            })
            .ok_or("PC stage gate has no collision record")?;
        let gate_collision = map.collision_records.len() + gate_collision_local;
        let gate_object =
            record_object_slots[gate_collision].ok_or("PC stage gate has no expanded object")?;
        let pc_stage_object_updates::TrafficTables {
            choices: traffic_choices,
            profiles: traffic_profiles,
        } = pc_stage_object_updates::TrafficTables::from_pc(exe)?;
        let objects = initial
            .objects
            .iter()
            .copied()
            .map(|placement| WorldObject {
                effect_position: [placement.x_fixed, placement.y_fixed, placement.z_fixed],
                placement,
                angle: 0,
                alternate_angle: 0,
                hit_timer: 0,
                speed: 0,
                extra_timer: 0,
                base_x: 0,
                loop_sound_active: false,
                loop_sound_channel_plus_one: 0,
                loop_sound_pitch: 0,
                effect_model_id: 0,
            })
            .collect();
        Ok(LoadedStageWorld {
            world: Self {
                objects,
                records,
                record_object_slots,
                gate_record: None,
                gate_object,
                gate_collision,
                car_impact_side: 0,
                car_break_timer: 0,
                car_break_effect: 0,
                traffic_choices,
                traffic_profiles,
            },
            initial,
        })
    }

    pub fn gate_collision_index(&self) -> usize {
        self.gate_collision
    }
    pub fn gate_object_index(&self) -> usize {
        self.gate_object
    }
    pub fn gate_code(&self) -> i16 {
        self.records[self.gate_collision].collision_code
    }

    pub fn object_slot_for_record(&self, record_index: usize) -> Option<usize> {
        self.record_object_slots
            .get(record_index)
            .copied()
            .flatten()
    }

    /// The BOXMETL2 portion of PC `0043b000` object callbacks. Call after
    /// actor motion and before camera/stage scripting in `00440d40`.
    pub fn tick_metal_boxes(&mut self, exe: &[u8]) -> Result<(), String> {
        for slot in 0..self.objects.len() {
            if self.objects[slot].placement.id == 0x260 {
                self.tick_metal_box_at(exe, slot)?;
            }
        }
        Ok(())
    }

    fn tick_metal_box_at(&mut self, exe: &[u8], slot: usize) -> Result<(), String> {
            let object = &mut self.objects[slot];
            let record_index = self
                .record_object_slots
                .iter()
                .position(|linked| *linked == Some(slot))
                .ok_or("PC metal box has no collision record")?;
            let collision = &self.records[record_index];
            let mut state = BoxObject {
                box_state: MetalBox {
                    hits_minus_one: collision.hits_minus_one,
                    collision_code: collision.collision_code,
                    model_id: object.placement.id,
                    x: object.placement.x_fixed,
                    y: object.placement.y_fixed,
                    z: object.placement.z_fixed,
                    object_flags_16: object.hit_timer,
                },
                angle: object.angle,
                alternate_angle: object.alternate_angle,
            };
            pc_stage_box_objects::tick(exe, &mut state)?;
            object.placement.y_fixed = state.box_state.y;
            object.angle = state.angle;
            object.alternate_angle = state.alternate_angle;
            object.hit_timer = state.box_state.object_flags_16;
        Ok(())
    }

    /// PC `0040bff0`, the per-frame update registered for ordinary car
    /// models `0x5e/0x5f/0x6c/0x6d` by `00418f00`. The two target fields
    /// receive impulses from collision callback `0043ceb0`.
    pub fn tick_car_bodies(&mut self, audio: &mut Vec<VehicleAudioCommand>) {
        for object in &mut self.objects {
            if !matches!(object.placement.id, 0x42 | 0x5e | 0x5f | 0x6c | 0x6d) {
                continue;
            }
            Self::tick_car_body(object, audio);
        }
    }

    fn tick_car_body(object: &mut WorldObject, audio: &mut Vec<VehicleAudioCommand>) {
            let roll_target = i32::from(object.extra_timer);
            let roll_angle = i32::from(object.angle);
            let roll_target = (roll_target + (-(roll_target + roll_angle) >> 3)) as i16;
            object.extra_timer = roll_target;
            object.angle =
                i32::from(object.angle.wrapping_add(roll_target >> 2)).clamp(-0x400, 0x400) as i16;

            let pitch_target = i32::from(object.hit_timer);
            let pitch_angle = i32::from(object.alternate_angle);
            let pitch_target = (pitch_target + (-(pitch_target + pitch_angle) >> 3)) as i16;
            object.hit_timer = pitch_target;
            object.alternate_angle =
                i32::from(object.alternate_angle.wrapping_add(pitch_target >> 2))
                    .clamp(-0x600, 0x600) as i16;
            let mut sound = crate::pc_car_loop_audio::CarLoopState {
                phase: object.base_x,
                channel_plus_one: object.loop_sound_channel_plus_one,
                timer: object.loop_sound_pitch,
            };
            crate::pc_car_loop_audio::tick_body_timer(&mut sound, audio);
            object.loop_sound_channel_plus_one = sound.channel_plus_one;
            object.loop_sound_active = sound.channel_plus_one != 0;
            object.loop_sound_pitch = sound.timer;
    }

    /// Source `0043b000` map-object pass, in increasing 36-byte slot order.
    /// The caller runs its timer preamble before actor callbacks.
    pub fn tick_stage_objects(
        &mut self, exe: &[u8], models_wad: &[u8],
        actors: &[[u8; crate::pc_actor_spawn::ACTOR_BYTES]; 8],
        particles: &mut ImpactParticlePool,
        audio: &mut Vec<VehicleAudioCommand>,
        mut source: Option<&mut dyn RandomWordSource>,
    ) -> Result<Vec<DrawSource>, String> {
        let mut draws = Vec::new();
        for slot in 0..self.objects.len() {
            let model = self.objects[slot].placement.id;
            match model {
                0x260 => self.tick_metal_box_at(exe, slot)?,
                0x42 | 0x5e | 0x5f | 0x6c | 0x6d =>
                    Self::tick_car_body(&mut self.objects[slot], audio),
                // `00418f00` binds `0040c0c0` to these four post-hit body
                // models. It first calls `0040bff0`, then advances +0x1c;
                // phase two emits the model-0x367 debris loop once.
                0x3f | 0x40 | 0x60 | 0x6e => {
                    let object = &mut self.objects[slot];
                    Self::tick_car_body(object, audio);
                    let mut sound = crate::pc_car_loop_audio::CarLoopState {
                        phase: object.base_x,
                        channel_plus_one: object.loop_sound_channel_plus_one,
                        timer: object.loop_sound_pitch,
                    };
                    crate::pc_car_loop_audio::tick_broken_body(&mut sound, audio);
                    object.loop_sound_channel_plus_one = sound.channel_plus_one;
                    object.loop_sound_active = sound.channel_plus_one != 0;
                    object.loop_sound_pitch = sound.timer;
                    if object.base_x == 2 {
                        self.car_break_timer = 8;
                        let random = source.as_deref_mut()
                            .ok_or("PC phase-two car debris needs shared RNG stream")?;
                        let result = spawn_phase_two_debris(
                            exe, object.placement.x_fixed, object.placement.z_fixed,
                            object.placement.heading, &mut particles.records, random,
                        )?;
                        draws.extend(result.draw_sources);
                    }
                    object.base_x = sound.phase;
                }
                // 0041a590 binds the same 0040b820 gate shaker to the
                // intact model and its three damaged variants. The gate
                // hit switches model before this frame's object pass.
                0x46 | 0x4a..=0x4c => {
                    let object = &mut self.objects[slot];
                    let mut gate = GateUpdate {
                        x: object.placement.x_fixed,
                        z: object.placement.z_fixed,
                        timer: object.hit_timer,
                        base_x: object.base_x,
                        base_z: object.extra_timer,
                    };
                    pc_stage_object_updates::tick_gate(&mut gate);
                    object.placement.x_fixed = gate.x;
                    object.placement.z_fixed = gate.z;
                    object.hit_timer = gate.timer;
                    object.base_x = gate.base_x;
                    object.extra_timer = gate.base_z;
                }
                0x4d => {
                    let object = &mut self.objects[slot];
                    let mut gate = FallingGateUpdate {
                        angle: object.angle,
                        speed: object.hit_timer,
                        debris_bounces: object.extra_timer,
                    };
                    let tick = pc_stage_object_updates::tick_falling_gate(&mut gate);
                    object.angle = gate.angle;
                    object.hit_timer = gate.speed;
                    object.extra_timer = gate.debris_bounces;
                    if tick.debris {
                        self.car_break_timer = 6;
                        if tick.first_impact_sound {
                            audio.push(VehicleAudioCommand::Request(SoundRequest {
                                id: 0x75, volume: 0xff, pitch: 0x1800,
                            }));
                        }
                        let random = source.as_deref_mut()
                            .ok_or("PC falling gate debris needs shared RNG stream")?;
                        for _ in 0..32 {
                            let x_word = random.draw(DrawSource::GateDebrisX)?;
                            let z_word = random.draw(DrawSource::GateDebrisZ)?;
                            draws.extend([DrawSource::GateDebrisX, DrawSource::GateDebrisZ]);
                            let dx = (x_word & 0x3ff) as i32 - 0x200;
                            let x = object.placement.x_fixed.wrapping_add(
                                ((dx >> 3).wrapping_add(dx)).wrapping_shl(16));
                            let z = object.placement.z_fixed.wrapping_add(
                                ((z_word & 0xff) as i32 + 0x140).wrapping_shl(16));
                            let (_, variant_draws) = spawn_model_366(
                                [x, 0, z], &mut particles.records, random,
                            )?;
                            draws.extend(variant_draws);
                        }
                    }
                }
                0x4e..=0x54 => {
                    let object = &self.objects[slot];
                    let mut jeep = JeepUpdate {
                        model, x: object.placement.x_fixed,
                        heading: object.placement.heading,
                        speed: object.speed,
                    };
                    let mut words = [0; 3];
                    if pc_stage_object_updates::jeep_wraps_next(&jeep) {
                        let negative = jeep.heading == 0x4000;
                        let sources = if negative {
                            [DrawSource::TrafficNegativeWrapPosition,
                             DrawSource::TrafficNegativeWrapModel,
                             DrawSource::TrafficNegativeWrapSpeed]
                        } else {
                            [DrawSource::TrafficPositiveWrapPosition,
                             DrawSource::TrafficPositiveWrapModel,
                             DrawSource::TrafficPositiveWrapSpeed]
                        };
                        let random = source.as_deref_mut()
                            .ok_or("PC traffic wrap needs shared RNG stream")?;
                        for (index, kind) in sources.into_iter().enumerate() {
                            words[index] = random.draw(kind)?;
                            draws.push(kind);
                        }
                    }
                    let tick = pc_stage_object_updates::tick_jeep(
                        &mut jeep, &self.traffic_choices, &self.traffic_profiles, &words,
                    )?;
                    let record_index = self.record_object_slots.iter()
                        .position(|linked| *linked == Some(slot))
                        .ok_or("PC traffic object has no collision record")?;
                    if let Some(profile) = tick.rebind {
                        let geometry = pc_object_collision::updated_traffic_collision(
                            exe, models_wad, jeep.model as i16,
                            jeep.x, object.placement.z_fixed,
                        )?;
                        let record = &mut self.records[record_index];
                        record.geometry = match geometry {
                            pc_object_collision::ObjectGeometry::OrientedRectangle {
                                center_x, center_z, half_width_x, half_length_z,
                            } => pc_collision::RuntimeGeometry::OrientedRectangle {
                                center_x, center_z, half_width_x, half_length_z,
                                heading_u16: jeep.heading as u16,
                            },
                            _ => return Err("PC traffic collision rebind expected oriented geometry".into()),
                        };
                        record.collision_code = i16::from(profile.collision_code);
                        record.hits_minus_one = i16::from(profile.variant).wrapping_sub(1);
                        record.callback_index = profile.record_field_12;
                    }
                    let object = &mut self.objects[slot];
                    object.placement.id = jeep.model;
                    object.placement.x_fixed = jeep.x;
                    object.speed = jeep.speed;
                    let record = &mut self.records[record_index];
                    let (half_width, half_length) = match &mut record.geometry {
                        pc_collision::RuntimeGeometry::OrientedRectangle {
                            center_x, center_z, half_width_x, half_length_z,
                            heading_u16,
                        } => {
                            *center_x = jeep.x >> 16;
                            *center_z = object.placement.z_fixed >> 16;
                            *heading_u16 = jeep.heading as u16;
                            (*half_width_x, *half_length_z)
                        }
                        _ => return Err("PC traffic collision update needs oriented geometry".into()),
                    };
                    let mut scratch = [0u8; 24];
                    scratch[0..2].copy_from_slice(&(half_width as i16).to_le_bytes());
                    scratch[2..4].copy_from_slice(&(half_length as i16).to_le_bytes());
                    if let Some(hit_slot) = select_vehicle_contact(
                        exe, actors, &scratch, VehicleCollisionProbe {
                            model: jeep.model as u16, x: jeep.x,
                            z: object.placement.z_fixed, steering: jeep.heading,
                        },
                    )? {
                        return Err(format!(
                            "PC traffic 00409210 actor contact with slot {hit_slot} is not joined"
                        ));
                    }
                }
                0x43 | 0x55..=0x58 | 0x5c => {
                    let object = &mut self.objects[slot];
                    let mut motion = pc_stage_object_updates::BouncingObject {
                        x_fixed: object.placement.x_fixed,
                        y_fixed: object.placement.y_fixed,
                        heading: object.placement.heading,
                        y_angle: object.angle,
                        bounces_left: object.hit_timer,
                        horizontal_speed: object.speed,
                        vertical_speed: object.loop_sound_pitch,
                    };
                    pc_stage_object_updates::tick_bouncing_object(&mut motion);
                    object.placement.x_fixed = motion.x_fixed;
                    object.placement.y_fixed = motion.y_fixed;
                    object.angle = motion.y_angle;
                    object.hit_timer = motion.bounces_left;
                    object.speed = motion.horizontal_speed;
                    object.loop_sound_pitch = motion.vertical_speed;
                }
                _ => {}
            }
        }
        Ok(draws)
    }

    /// Apply the callback-owned state transition for an already selected
    /// code-10 car collision. The caller owns its item, particle and audio
    /// requests in the order returned by the typed outcome.
    pub fn dispatch_car(
        &mut self,
        contact: Contact,
        point: [i32; 3],
        attacker_heading: i16,
        stage_state: i32,
    ) -> Result<CarDispatchOutcome, String> {
        self.dispatch_car_with_callback_word(
            contact, point, attacker_heading, stage_state, 0,
        )
    }

    /// Actor-motion `00437ce0` passes a three-dword point to `0043ceb0`,
    /// which also reads the adjacent reused stack dword for its car sound.
    /// The caller supplies that observed word separately from collision data.
    pub fn dispatch_car_with_callback_word(
        &mut self,
        contact: Contact,
        point: [i32; 3],
        attacker_heading: i16,
        stage_state: i32,
        callback_stack_word: i32,
    ) -> Result<CarDispatchOutcome, String> {
        if contact.collision_code != 10 {
            return Err("PC car callback requires collision code 10".into());
        }
        let slot = self
            .object_slot_for_record(contact.record_index)
            .ok_or("PC car collision has no linked stage object")?;
        let record = &mut self.records[contact.record_index];
        let object = &mut self.objects[slot];
        if record.hits_minus_one < 0 {
            let input = CarFinalBreakInput {
                effect_position: object.effect_position,
                hit_y: point[1],
                loop_sound_plus_one: object.loop_sound_channel_plus_one,
                attacker_present: true,
            };
            let result = pc_car_final_break::final_break(input);
            record.collision_code = result.collision_code;
            object.placement.id = result.object_model;
            object.hit_timer = result.object_field_16;
            object.loop_sound_active = false;
            object.loop_sound_channel_plus_one = 0;
            object.loop_sound_pitch = result.object_field_20;
            object.effect_model_id = result.object_field_24;
            self.car_break_timer = result.timer_global;
            self.car_break_effect = result.effect_global;
            return Ok(CarDispatchOutcome::FinalBreak { input, result });
        }
        let mut collision = CarCollision {
            code: record.collision_code,
            hits_minus_one: record.hits_minus_one,
        };
        let mut body = CarBody {
            model_id: object.placement.id,
            pitch_target: object.hit_timer,
            roll_target: object.extra_timer,
            loop_sound_active: object.loop_sound_active,
            loop_sound_pitch: object.loop_sound_pitch,
        };
        let hit = CarHit {
            point,
            point_kind: callback_stack_word,
            attacker_heading,
            stage_state,
            // 004391c0 writes 00c735e4 while selecting an oriented
            // object. The scan's side is the source value for this hit;
            // motion contacts without an oriented side keep the live global.
            side: contact.oriented_side.unwrap_or(self.car_impact_side),
        };
        let result = if collision.hits_minus_one == 0 && matches!(body.model_id, 0x5f | 0x6d) {
            pc_car_body::hit_second_transition(&mut collision, &mut body, hit, true)?
        } else {
            pc_car_body::hit(&mut collision, &mut body, hit)?
        };
        record.hits_minus_one = collision.hits_minus_one;
        object.placement.id = body.model_id;
        object.hit_timer = body.pitch_target;
        object.extra_timer = body.roll_target;
        object.loop_sound_active = body.loop_sound_active;
        if !body.loop_sound_active {
            object.loop_sound_channel_plus_one = 0;
        } else if object.loop_sound_channel_plus_one == 0 {
            // `00442600(0x6c, ...)` returns the fixed descriptor ID 0x6c.
            object.loop_sound_channel_plus_one = 0x6d;
        }
        object.loop_sound_pitch = body.loop_sound_pitch;
        if let Some(model) = result.object_effect_state_24 {
            object.effect_model_id = model;
        }
        self.car_impact_side = result.side_after;
        Ok(CarDispatchOutcome::Hit(result))
    }

    /// PC `0043daa0` impacts and transitions through body model `0x3f`.
    pub fn dispatch_vehicle_body(
        &mut self,
        contact: Contact,
        attacker_heading: i16,
        point_kind: i32,
        attacker_present: bool,
    ) -> Result<VehicleBodyDispatchOutcome, String> {
        let slot = self.object_slot_for_record(contact.record_index)
            .ok_or("PC vehicle body collision has no linked stage object")?;
        let record = &mut self.records[contact.record_index];
        let object = &mut self.objects[slot];
        if record.collision_code != 12 {
            return Err("PC vehicle body callback requires collision code 12".into());
        }
        if object.placement.id == 0x40 {
            let result = pc_vehicle_body_40::impact_40(Vehicle40ImpactInput {
                collision_code: record.collision_code,
                model: object.placement.id,
                hits_minus_one: record.hits_minus_one,
                point_kind,
                attacker_heading,
            })?;
            record.hits_minus_one = result.hits_minus_one;
            self.car_impact_side = result.side_after;
            return Ok(VehicleBodyDispatchOutcome::Model40Impact(result));
        }
        // `004391c0` updates 00c735e4 on oriented attack contact, while
        // `00437ce0` can dispatch code 12 without writing that global. The
        // vehicle callback reads its last value in either path.
        let side = contact.oriented_side.unwrap_or(self.car_impact_side);
        if object.placement.id == 0x3f {
            let input = VehicleBreakoutInput {
                collision_code: record.collision_code,
                model: object.placement.id,
                hits_minus_one: record.hits_minus_one,
                side,
                point_kind,
                attacker_present,
            };
            if record.hits_minus_one == 0 {
                let result = pc_vehicle_body_breakout::breakout_hit(input)?;
                let origin = VehicleBreakoutOrigin {
                    effect_x_fixed: object.effect_position[0],
                    effect_z_fixed: object.effect_position[2],
                    heading: object.placement.heading,
                };
                record.hits_minus_one = result.hits_minus_one;
                object.placement.id = result.model;
                object.effect_model_id = result.object_field_24;
                if let Some(pitch) = result.pitch_target {
                    object.hit_timer = pitch;
                }
                if let Some(roll) = result.roll_target {
                    object.extra_timer = roll;
                }
                return Ok(VehicleBodyDispatchOutcome::Breakout { result, origin });
            }
            let result = pc_vehicle_body_breakout::nonterminal_model_3f_hit(input)?;
            record.hits_minus_one = result.hits_minus_one;
            if let Some(pitch) = result.pitch_target {
                object.hit_timer = pitch;
            }
            if let Some(roll) = result.roll_target {
                object.extra_timer = roll;
            }
            return Ok(VehicleBodyDispatchOutcome::Model3fHit(result));
        }
        if record.hits_minus_one == 0 {
            let result = pc_vehicle_body_transition::first_transition(
                VehicleFirstTransitionInput {
                    model: object.placement.id,
                    hits_minus_one: record.hits_minus_one,
                    side,
                    point_kind,
                },
            )?;
            let debris_origin = VehicleDebrisOrigin {
                x_fixed: object.placement.x_fixed,
                z_fixed: object.placement.z_fixed,
                heading: object.placement.heading,
            };
            record.hits_minus_one = result.hits_minus_one;
            object.placement.id = result.model;
            if let Some(pitch) = result.pitch_target {
                object.hit_timer = pitch;
            }
            if let Some(roll) = result.roll_target {
                object.extra_timer = roll;
            }
            return Ok(VehicleBodyDispatchOutcome::FirstTransition {
                result,
                debris_origin,
            });
        }
        let result = pc_vehicle_body_hit::nonterminal_hit(VehicleBodyHitInput {
            collision_code: record.collision_code,
            hits_minus_one: record.hits_minus_one,
            object_model: object.placement.id,
            side,
            point_kind,
            attacker_heading,
        })?;
        record.hits_minus_one = result.hits_minus_one;
        if let Some(pitch) = result.pitch_target {
            object.hit_timer = pitch;
        }
        if let Some(roll) = result.roll_target {
            object.extra_timer = roll;
        }
        Ok(VehicleBodyDispatchOutcome::Hit(result))
    }

    /// The PC `00437480` point scan writes global `00c735e4` on an oriented
    /// rectangle hit, even when its caller only uses the selected record.
    pub fn remember_oriented_face(&mut self, face: u8) {
        self.car_impact_side = i32::from(face);
    }

    /// Dispatch the first-stage code-13 callback at the selected collision
    /// record. The caller supplies the fourth hit-point word read by
    /// `0043d8c0` and the original RNG words only on its destruction path.
    /// The callback itself never decrements collision +0x10.
    pub fn dispatch_jeep(
        &mut self,
        contact: Contact,
        point: [i32; 3],
        hit_flag: bool,
        attacker_heading: Option<i16>,
        attacker_hit_count: i16,
        random_words: &[u32],
    ) -> Result<JeepCollisionResult, String> {
        let record = self.records.get(contact.record_index)
            .ok_or("PC jeep contact selects a missing collision record")?;
        if contact.collision_code != 13 || record.collision_code != 13
            || contact.object_index != record.object_index {
            return Err("PC jeep callback requires the active code-13 record".into());
        }
        let slot = self.object_slot_for_record(contact.record_index)
            .ok_or("PC jeep collision has no linked stage object")?;
        let object = self.objects[slot];
        let result = pc_jeep_collision::collide(
            Some(JeepCollision { code: record.collision_code,
                hit_count: record.hits_minus_one }),
            Some(JeepObject {
                model: object.placement.id,
                position: [object.placement.x_fixed, object.placement.y_fixed,
                    object.placement.z_fixed],
                field_20: object.loop_sound_pitch,
                field_16: object.hit_timer,
                heading: object.placement.heading,
            }),
            Some(JeepHit { position: point, damaging: hit_flag }),
            attacker_heading,
            attacker_hit_count,
            random_words,
        )?;
        if let Some(collision) = result.collision {
            self.records[contact.record_index].collision_code = collision.code;
            self.records[contact.record_index].hits_minus_one = collision.hit_count;
        }
        if let Some(jeep) = result.object {
            let object = &mut self.objects[slot];
            object.placement.id = jeep.model;
            object.hit_timer = jeep.field_16;
            object.loop_sound_pitch = jeep.field_20;
        }
        if let Some((timer, effect)) = result.timers {
            self.car_break_timer = timer;
            self.car_break_effect = effect;
        }
        Ok(result)
    }

    /// 004391c0 selects the first contact from the complete 33-record array.
    /// Only code 14 is handled here; other callbacks have separate owners.
    pub fn attack_gate(
        &mut self,
        exe: &[u8],
        point_fixed: [i32; 3],
        attacker_flags: &mut u16,
        stage_state: i32,
        attacker_present: bool,
    ) -> Result<Option<Vec<GateEvent>>, String> {
        let contact =
            pc_attack_object_scan::scan(exe, &self.records, Some(point_fixed), attacker_flags)?;
        match contact {
            Some(contact)
                if contact.record_index == self.gate_collision
                    && contact.collision_code == pc_stage_gate_activation::GATE_ATTACK_CODE =>
            {
                self.dispatch_gate(contact, stage_state, attacker_present)
                    .map(Some)
            }
            _ => Ok(None),
        }
    }

    pub fn dispatch_gate(
        &mut self,
        contact: Contact,
        stage_state: i32,
        attacker_present: bool,
    ) -> Result<Vec<GateEvent>, String> {
        if contact.record_index != self.gate_collision
            || contact.object_index != self.records[self.gate_collision].object_index
            || contact.collision_code != pc_stage_gate_activation::GATE_ATTACK_CODE
            || self.gate_code() != pc_stage_gate_activation::GATE_ATTACK_CODE
        {
            return Err("contact does not select the active PC first-stage gate".into());
        }
        let record = &mut self.records[self.gate_collision];
        let object = &mut self.objects[self.gate_object];
        let mut collision = GateCollision {
            code: record.collision_code,
            hits_minus_one: record.hits_minus_one,
        };
        let mut gate_object = GateObject {
            model_id: object.placement.id,
            hit_timer: object.hit_timer,
            extra_timer: object.extra_timer,
        };
        let response = pc_stage_gate_activation::hit(
            &mut collision,
            &mut gate_object,
            stage_state,
            attacker_present,
            [true; 3],
        );
        if !response.accepted {
            return Err("selected PC gate hit was rejected".into());
        }
        record.collision_code = collision.code;
        record.hits_minus_one = collision.hits_minus_one;
        object.placement.id = gate_object.model_id;
        object.hit_timer = gate_object.hit_timer;
        object.extra_timer = gate_object.extra_timer;
        self.gate_record = Some(self.gate_collision);
        Ok(response.events)
    }

    /// 00407aa0 reads 00c6f984 and writes through it to collision +0x0c.
    /// StageRuntime currently holds a value copy, so this boundary copies in
    /// and immediately writes out. All callers read the indexed record.
    pub fn update_wave(
        &mut self,
        runtime: &mut StageRuntime<'_>,
        players: StagePlayers,
    ) -> Result<bool, String> {
        // 00407aa0 prunes item records at 00c70620. Stage objects, including
        // the gate model, are separate records and survive this transition.
        runtime.map_control = self
            .gate_record
            .map(|index| self.records[index].collision_code);
        let changed = runtime.update_wave(players)?;
        if let Some(index) = self.gate_record {
            self.records[index].collision_code = runtime
                .map_control
                .ok_or("PC stage callback lost gate collision pointer")?;
        }
        Ok(changed)
    }

    /// Persistent counter-47 type-17 handoff from PC 0042bd70. The callback
    /// inserts models 0x42/0x41 into the object pool and two collision rows;
    /// only the first collision row is active and points to model 0x42.
    pub fn apply_vehicle_handoff(
        &mut self,
        handoff: crate::pc_stage_vehicle::VehicleHandoff,
        scratch: [u8; 24],
    ) -> Result<(), String> {
        if self.objects.len() != 69 || self.records.len() != 33 {
            return Err("PC vehicle handoff expected original stage-11 pool counts".into());
        }
        if handoff.stage_state_delta != 1
            || handoff.collision_record_count_delta != 2
            || handoff.objects[0].model != 0x42
            || handoff.objects[1].model != 0x41
        {
            return Err("PC vehicle handoff request differs from 0042bd70".into());
        }
        let first = handoff.objects[0];
        if first.x != handoff.objects[1].x
            || first.z != handoff.objects[1].z
            || first.rotation != handoff.objects[1].rotation
        {
            return Err("PC vehicle handoff objects disagree on transform".into());
        }
        for object in handoff.objects {
            let placement = InitialMapObject {
                source_mpd_offset: usize::MAX,
                id: i32::from(object.model),
                x_fixed: object.x,
                y_fixed: object.y,
                z_fixed: object.z,
                heading: object.rotation,
            };
            self.objects.push(WorldObject {
                placement,
                effect_position: [object.x, object.y, object.z],
                angle: 0,
                alternate_angle: 0,
                hit_timer: 0,
                speed: 0,
                extra_timer: 0,
                base_x: 0,
                loop_sound_active: object.sound_channel_plus_one != 0,
                loop_sound_channel_plus_one: object.sound_channel_plus_one,
                loop_sound_pitch: 0,
                effect_model_id: 0,
            });
        }
        let short = |at: usize| i16::from_le_bytes(scratch[at..at + 2].try_into().unwrap());
        self.records.push(AttackRecord {
            geometry: pc_collision::RuntimeGeometry::OrientedRectangle {
                center_x: first.x >> 16,
                center_z: first.z >> 16,
                half_width_x: i32::from(short(0)),
                half_length_z: i32::from(short(2)),
                heading_u16: first.rotation as u16,
            },
            collision_code: short(12),
            hits_minus_one: short(16),
            callback_index: short(18),
            has_object: true,
            object_index: Some(69),
        });
        self.records.push(AttackRecord {
            geometry: pc_collision::RuntimeGeometry::Rectangle {
                min_x: 0,
                max_x: 0,
                min_z: 0,
                max_z: 0,
            },
            collision_code: 0,
            hits_minus_one: 0,
            callback_index: 0,
            has_object: false,
            object_index: None,
        });
        self.record_object_slots.extend([Some(69), None]);
        Ok(())
    }

    pub fn movement_shapes(&self) -> Vec<RuntimeShape> {
        pc_attack_object_scan::movement_shapes(&self.records)
    }

    pub fn resolve_movement(
        &self,
        exe: &[u8],
        current: [i32; 2],
        proposed: [i32; 2],
    ) -> Result<CollisionResult, String> {
        pc_collision::resolve_runtime_shapes(
            exe,
            current[0],
            current[1],
            proposed[0],
            proposed[1],
            &self.movement_shapes(),
        )
    }
}
