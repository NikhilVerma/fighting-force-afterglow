//! Player animation event -> transformed attack point -> complete stage scan.
//!
//! PC 0044e970 dispatches bits 4/8 before 00438670 advances the animation.
//! 0043a720 calls 00438fb0 then 00439a60, which calls 004391c0 before its
//! actor loop. An object callback returning one consumes this contact.

use crate::pc_attack_object_scan;
use crate::pc_attack_point::{self, AttackPointInput};
use crate::pc_breakable_box::{Event as BoxEvent, MetalBox};
use crate::pc_car_body::{CarHitResult, CarModelTransitionKind, CarSound};
use crate::pc_car_breakout::breakout_spawns;
use crate::pc_car_transition_effects::spawn_transition_effects;
use crate::pc_car_final_effects::execute_final_break_effects;
use crate::pc_impact_effects::ImpactParticlePool;
use crate::pc_jeep_collision::JeepRequest;
use crate::pc_rng_stream::{DrawSource, RandomWordSource};
use crate::pc_spawn_item::ItemPool;
use crate::pc_stage_initial_state::item_default_use_count;
use crate::pc_stage_gate_activation::GateEvent;
use crate::pc_shared_effect::Stage11EffectWrite;
use crate::pc_stage_world::{CarDispatchOutcome, StageWorld, VehicleBodyDispatchOutcome};
use crate::pc_vehicle_body_transition::spawn_first_transition_debris;
use crate::pc_vehicle_body_breakout::breakout_items;

#[derive(Clone, Copy, Debug)]
pub struct PlayerObjectEvent {
    pub slot: i32,
    pub events: i32,
    pub joint2: [i32; 3],
    pub joint3: [i32; 3],
    pub joint4: [i32; 3],
    pub joint5: [i32; 3],
    pub camera_yaw: i16,
    pub camera_pitch: i16,
    pub stage_offset: [i32; 3],
    pub heading: i16,
    pub stage_state: i32,
    /// Original stage variant global `00c5a6b8`, distinct from script state.
    pub stage_variant: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectResponse {
    Box {
        record: usize,
        object: usize,
        events: Vec<BoxEvent>,
    },
    Gate {
        record: usize,
        events: Vec<GateEvent>,
        effect_write: Option<Stage11EffectWrite>,
    },
    Car {
        record: usize,
        object: usize,
        sounds: Vec<CarSound>,
        stop_loop_sound: bool,
        draw_sources: Vec<DrawSource>,
        effect_write: Option<Stage11EffectWrite>,
    },
    VehicleBody {
        record: usize,
        object: usize,
        sounds: Vec<CarSound>,
        draw_sources: Vec<DrawSource>,
        effect_write: Option<Stage11EffectWrite>,
    },
    Jeep {
        record: usize,
        object: usize,
        sounds: Vec<CarSound>,
        draw_sources: Vec<DrawSource>,
    },
}

pub struct CarImpactRuntime<'a> {
    pub items: &'a mut ItemPool,
    pub particles: &'a mut ImpactParticlePool,
    pub source: &'a mut dyn RandomWordSource,
    pub item_heading: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarEffectOrigin {
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub heading: i16,
    pub stage_variant: i32,
}

/// Execute `0043ceb0`'s item and debris requests in callback order. Both
/// melee scans and actor-motion object reactions use this same effect path.
pub fn apply_car_hit_effects(
    exe: &[u8],
    result: &CarHitResult,
    point: [i32; 3],
    origin: CarEffectOrigin,
    runtime: &mut CarImpactRuntime<'_>,
) -> Result<Vec<DrawSource>, String> {
    runtime.items.allocate_effect(
        result.impact_model, point[0], point[1], point[2], runtime.item_heading,
    );
    let mut draw_sources = Vec::new();
    for _ in 0..result.particle_count {
        if runtime.particles.spawn_car_with_source(
            point, result.particle_heading, runtime.source,
        )?.is_some() {
            draw_sources.extend([
                DrawSource::CarParticleAngle,
                DrawSource::CarParticleLifetime,
                DrawSource::CarParticleMagnitude,
            ]);
        }
    }
    if let Some(transition) = result.model_transition {
        match transition.kind {
            CarModelTransitionKind::Debris => {
                let effect = spawn_transition_effects(
                    exe, origin.x_fixed, origin.z_fixed, origin.heading,
                    &mut runtime.particles.records, runtime.source,
                )?;
                if effect.effects.len() != transition.effect_count {
                    return Err("PC car transition effect count differs from callback".into());
                }
                draw_sources.extend(effect.draw_sources);
            }
            CarModelTransitionKind::Breakout => {
                let spawns = breakout_spawns(
                    exe, origin.x_fixed, origin.z_fixed, origin.heading,
                    transition.to_model, origin.stage_variant,
                )?;
                for item in spawns.items {
                    let slot = runtime.items.allocate_effect(
                        item.model_id, item.position[0], item.position[1],
                        item.position[2], item.heading,
                    ).ok_or("PC car breakout item pool is full")?;
                    if let Some(value) = item.item_field_12 {
                        runtime.items.records[slot][0x12..0x14]
                            .copy_from_slice(&value.to_le_bytes());
                    }
                }
                if let Some(pickup) = spawns.pickup {
                    let count = item_default_use_count(pickup.model_id as i16);
                    let slot = runtime.items.allocate(
                        pickup.model_id, pickup.position[0], pickup.position[1],
                        pickup.position[2], pickup.heading, count,
                    ).ok_or("PC car breakout pickup pool is full")?;
                    let row = &mut runtime.items.records[slot];
                    row[0x18..0x1a].copy_from_slice(&pickup.field_18.to_le_bytes());
                    row[0x20..0x22].copy_from_slice(&pickup.field_20.to_le_bytes());
                    row[0x22..0x24].copy_from_slice(&pickup.field_22.to_le_bytes());
                }
            }
        }
    }
    Ok(draw_sources)
}

/// Execute the final-break pool calls after the callback's sound requests.
pub fn apply_car_final_break_effects(
    exe: &[u8], input: crate::pc_car_final_break::CarFinalBreakInput,
    runtime: &mut CarImpactRuntime<'_>,
) -> Result<Vec<DrawSource>, String> {
    Ok(execute_final_break_effects(
        exe, input, &mut runtime.particles.records, runtime.source,
    )?.draw_sources)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectContact {
    pub joint: i32,
    pub point: [i32; 3],
    pub response: Option<ObjectResponse>,
}

/// One or both current ADT event bits, before the player animation advances.
/// `flags` is actor +0x52 and `bonus_count` is actor +0x8a. The caller resets
/// them at the PC animation-selection boundary. The random words are supplied
/// by the game RNG; only a breaking box consumes them.
pub fn resolve_player_object_events(
    exe: &[u8],
    world: &mut StageWorld,
    attack: PlayerObjectEvent,
    flags: &mut u16,
    bonus_count: &mut i16,
    random_words: &[u32; 9],
) -> Result<Vec<ObjectContact>, String> {
    resolve_player_object_events_with_car(
        exe, world, attack, flags, bonus_count, random_words, None,
    )
}

/// Same PC scan with the world-owned effect pools and RNG available for
/// code-10 car impacts. Other object responses keep their existing owners.
pub fn resolve_player_object_events_with_car(
    exe: &[u8],
    world: &mut StageWorld,
    attack: PlayerObjectEvent,
    flags: &mut u16,
    bonus_count: &mut i16,
    random_words: &[u32; 9],
    mut car_runtime: Option<&mut CarImpactRuntime<'_>>,
) -> Result<Vec<ObjectContact>, String> {
    let mut contacts = Vec::new();
    for (bit, joint, position) in [
        (2, 2, attack.joint2), (4, 3, attack.joint3),
        (8, 4, attack.joint4), (0x10, 5, attack.joint5),
    ] {
        if attack.events & bit == 0 {
            continue;
        }
        // PC 0044e970 dispatches each set contact bit to 0043a720 for
        // joints 2 through 5 regardless of the current animation slot.
        // The slot only selects a sound after a successful contact. A slot
        // whitelist here rejected valid RUN punch (0x43) contacts.
        let point = pc_attack_point::point(
            exe,
            AttackPointInput {
                joint,
                joint_position: position,
                camera_yaw: attack.camera_yaw,
                camera_pitch: attack.camera_pitch,
                stage_offset: attack.stage_offset,
            },
        )?;
        let selected = pc_attack_object_scan::scan(exe, &world.records, Some(point), flags)?;
        let response = match selected {
            None => None,
            Some(contact) if contact.collision_code == 6 => {
                let object_index = world
                    .object_slot_for_record(contact.record_index)
                    .ok_or("PC box collision has no linked stage object")?;
                let object = &mut world.objects[object_index];
                if object.placement.id != 0x260 {
                    return Err("PC box collision points to a different model".into());
                }
                let record = &world.records[contact.record_index];
                let mut metal_box = MetalBox {
                    hits_minus_one: record.hits_minus_one,
                    collision_code: record.collision_code,
                    model_id: object.placement.id,
                    x: object.placement.x_fixed,
                    y: object.placement.y_fixed,
                    z: object.placement.z_fixed,
                    object_flags_16: object.hit_timer,
                };
                let mut events = Vec::new();
                pc_attack_object_scan::dispatch_metal_box(
                    &mut world.records,
                    contact,
                    &mut metal_box,
                    point,
                    bonus_count,
                    attack.heading,
                    random_words,
                    &mut events,
                )?;
                object.placement.id = metal_box.model_id;
                object.placement.y_fixed = metal_box.y;
                object.hit_timer = metal_box.object_flags_16;
                Some(ObjectResponse::Box {
                    record: contact.record_index,
                    object: object_index,
                    events,
                })
            }
            Some(contact) if contact.collision_code == 14 => {
                let events = world.dispatch_gate(contact, attack.stage_state, true)?;
                if events.contains(&GateEvent::AttackerHit) {
                    *bonus_count = bonus_count.wrapping_add(1);
                }
                let effect_write = events.iter().any(|event|
                    matches!(event, GateEvent::SpawnObject { .. }))
                    .then_some(Stage11EffectWrite::GateNegativeCounterBreak);
                Some(ObjectResponse::Gate {
                    record: contact.record_index,
                    events,
                    effect_write,
                })
            }
            Some(contact) if contact.collision_code == 10 => {
                let runtime = car_runtime.as_deref_mut()
                    .ok_or("PC car hit needs the world effect and RNG runtime")?;
                let object_index = world.object_slot_for_record(contact.record_index)
                    .ok_or("PC car contact has no linked object")?;
                let object = world.objects[object_index].placement;
                let origin = CarEffectOrigin {
                    x_fixed: object.x_fixed,
                    z_fixed: object.z_fixed,
                    heading: object.heading,
                    stage_variant: attack.stage_variant,
                };
                let result = world.dispatch_car(
                    contact, point, attack.heading, attack.stage_variant,
                )?;
                let credit = result.attacker_hit_count_delta();
                let effect_write = matches!(result, CarDispatchOutcome::FinalBreak { .. })
                    .then_some(Stage11EffectWrite::CarFinalBreak);
                let (sounds, stop_loop_sound, draw_sources) = match result {
                    CarDispatchOutcome::Hit(hit) => (
                        hit.sounds.clone(), false,
                        apply_car_hit_effects(exe, &hit, point, origin, runtime)?,
                    ),
                    CarDispatchOutcome::FinalBreak { input, result } => (
                        vec![CarSound { id: result.sound_id, volume: 0xff, pitch: 0x1800 }],
                        result.stop_sound_handle.is_some(),
                        apply_car_final_break_effects(exe, input, runtime)?,
                    ),
                };
                *bonus_count = bonus_count.wrapping_add(credit);
                Some(ObjectResponse::Car {
                    record: contact.record_index,
                    object: object_index,
                    sounds,
                    stop_loop_sound,
                    draw_sources,
                    effect_write,
                })
            }
            Some(contact) if contact.collision_code == 12 => {
                let runtime = car_runtime.as_deref_mut()
                    .ok_or("PC vehicle body impact needs effect pools and RNG")?;
                let object_index = world.object_slot_for_record(contact.record_index)
                    .ok_or("PC vehicle body contact has no linked object")?;
                // The original point helper writes three words; the fourth
                // stack word was zero on this controlled attack route.
                let outcome = world.dispatch_vehicle_body(contact, attack.heading, 0, true)?;
                let effect_write = matches!(outcome, VehicleBodyDispatchOutcome::Breakout { .. })
                    .then_some(Stage11EffectWrite::VehicleFinalBreak);
                let (impact_model, particle_count, sounds, debris_origin, breakout_origin, credit) = match outcome {
                    VehicleBodyDispatchOutcome::Hit(hit) => (
                        hit.impact_model,
                        hit.particle_count,
                        vec![hit.sound],
                        None,
                        None,
                        0,
                    ),
                    VehicleBodyDispatchOutcome::Model40Impact(hit) => (
                        hit.impact_model,
                        hit.particle_count,
                        vec![hit.sound],
                        None,
                        None,
                        0,
                    ),
                    VehicleBodyDispatchOutcome::Model3fHit(hit) => (
                        hit.impact_model,
                        hit.particle_count,
                        vec![hit.sound],
                        None,
                        None,
                        0,
                    ),
                    VehicleBodyDispatchOutcome::FirstTransition {
                        result,
                        debris_origin,
                    } => (
                        result.impact_model,
                        result.particle_count,
                        result.sounds.to_vec(),
                        Some((debris_origin, result.debris_count)),
                        None,
                        0,
                    ),
                    VehicleBodyDispatchOutcome::Breakout { result, origin } => (
                        result.impact_model,
                        result.particle_count,
                        result.sounds.to_vec(),
                        None,
                        Some(origin),
                        result.attacker_hit_count_delta,
                    ),
                };
                runtime.items.allocate_effect(
                    impact_model, point[0], point[1], point[2], runtime.item_heading,
                );
                let mut draw_sources = Vec::new();
                for _ in 0..particle_count {
                    if runtime.particles.spawn_car_with_source(
                        point, attack.heading, runtime.source,
                    )?.is_some() {
                        draw_sources.extend([
                            DrawSource::CarParticleAngle,
                            DrawSource::CarParticleLifetime,
                            DrawSource::CarParticleMagnitude,
                        ]);
                    }
                }
                if let Some((origin, expected_count)) = debris_origin {
                    let debris = spawn_first_transition_debris(
                        exe,
                        origin.x_fixed,
                        origin.z_fixed,
                        origin.heading,
                        &mut runtime.particles.records,
                        &mut |site| {
                            let source = DrawSource::from_pc_return_site(site.pc_return_site())
                                .ok_or("unmapped PC vehicle transition RNG site")?;
                            runtime.source.draw(source)
                        },
                    )?;
                    if debris.debris.len() != expected_count {
                        return Err("PC vehicle transition debris count differs from callback".into());
                    }
                    for site in debris.draws {
                        draw_sources.push(
                            DrawSource::from_pc_return_site(site.pc_return_site())
                                .ok_or("unmapped PC vehicle transition RNG site")?,
                        );
                    }
                }
                if let Some(origin) = breakout_origin {
                    for item in breakout_items(
                        exe, origin.effect_x_fixed, origin.effect_z_fixed, origin.heading,
                    )? {
                        let slot = runtime.items.allocate_effect(
                            item.model,
                            item.position[0],
                            item.position[1],
                            item.position[2],
                            item.heading,
                        );
                        // 00431310 returns -1 when all 64 slots are full.
                        // 0043daa0 still completes the breakout; the four
                        // failed requests leave the item pool unchanged.
                        if let Some(slot) = slot {
                            runtime.items.records[slot][0x12..0x14]
                                .copy_from_slice(&item.field_12.to_le_bytes());
                        }
                    }
                }
                *bonus_count = bonus_count.wrapping_add(credit);
                Some(ObjectResponse::VehicleBody {
                    record: contact.record_index,
                    object: object_index,
                    sounds,
                    draw_sources,
                    effect_write,
                })
            }
            Some(contact) if contact.collision_code == 13 => {
                // `00439a60` writes point[3]=0 immediately before calling
                // `004391c0`; that word selects the ordinary sound branch.
                let runtime = car_runtime.as_deref_mut()
                    .ok_or("PC jeep impact needs effect pools and RNG")?;
                let object_index = world.object_slot_for_record(contact.record_index)
                    .ok_or("PC jeep contact has no linked object")?;
                let result = world.dispatch_jeep(
                    contact, point, false, Some(attack.heading), *bonus_count, &[],
                )?;
                *bonus_count = result.attacker_hit_count;
                let mut sounds = Vec::new();
                let mut draw_sources = Vec::new();
                for request in result.requests {
                    match request {
                        JeepRequest::Impact { model, position } => {
                            runtime.items.allocate_effect(
                                model, position[0], position[1], position[2],
                                runtime.item_heading,
                            );
                        }
                        JeepRequest::Debris { position, heading } => {
                            if runtime.particles.spawn_car_with_source(
                                position, heading, runtime.source,
                            )?.is_some() {
                                draw_sources.extend([
                                    DrawSource::CarParticleAngle,
                                    DrawSource::CarParticleLifetime,
                                    DrawSource::CarParticleMagnitude,
                                ]);
                            }
                        }
                        JeepRequest::Sound { id, volume, pitch } => {
                            sounds.push(CarSound { id, volume, pitch });
                        }
                        JeepRequest::SceneModel { .. } | JeepRequest::Fragment { .. } => {
                            return Err("PC melee jeep hit entered unreachable destruction path".into());
                        }
                    }
                }
                Some(ObjectResponse::Jeep {
                    record: contact.record_index,
                    object: object_index,
                    sounds,
                    draw_sources,
                })
            }
            Some(contact) if contact.collision_code == 3 => {
                // The stage callback table maps code 3 to 0043c5b0,
                // whose entire body returns zero. The contact scan still
                // marks this joint, and a zero response allows actor hits.
                None
            }
            Some(contact) => {
                return Err(format!(
                    "PC object callback code {} is not translated",
                    contact.collision_code
                ))
            }
        };
        contacts.push(ObjectContact {
            joint,
            point,
            response,
        });
    }
    Ok(contacts)
}
