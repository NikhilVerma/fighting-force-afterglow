//! Attackable stage objects. Geometry and hit counts come from the PC stage
//! loader; this module owns game state rather than executable memory records.
use super::{
    car_breakout::{CarBreakoutInput, CarBreakoutPlan},
    game::world_items::WorldItems,
    world_collision::FixedPoint,
};
use crate::game_audio::SoundCueQueue;
use bevy::prelude::Vec2;
use fighting_force_pc_core::{
    pc_collision_math,
    pc_object_collision::ObjectGeometry,
    pc_stage_gate_activation::{self, GateCollision, GateEvent, GateObject},
    pc_stage_object_updates::{self, FallingGateUpdate, GateUpdate},
};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum ContactShape {
    Rectangle {
        min: [i32; 2],
        max: [i32; 2],
    },
    OrientedRectangle {
        center: [i32; 2],
        half: [i32; 2],
        sine: i32,
        cosine: i32,
    },
}

impl ContactShape {
    pub fn from_pc(geometry: ObjectGeometry, heading: u16, exe: &[u8]) -> Result<Self, String> {
        Ok(match geometry {
            ObjectGeometry::Rectangle {
                min_x,
                max_x,
                min_z,
                max_z,
            } => Self::Rectangle {
                min: [min_x, min_z],
                max: [max_x, max_z],
            },
            ObjectGeometry::OrientedRectangle {
                center_x,
                center_z,
                half_width_x,
                half_length_z,
            } => {
                let angle = ((heading as usize) >> 5) & 0x7ff;
                Self::OrientedRectangle {
                    center: [center_x, center_z],
                    half: [half_width_x, half_length_z],
                    sine: pc_collision_math::sin(exe, angle)?,
                    cosine: pc_collision_math::cos(exe, angle)?,
                }
            }
        })
    }

    /// Reuse the verified 004391c0 selector for oriented impact-side choice.
    pub fn oriented_contact_side(&self, exe: &[u8], point: [i32;3], heading: i16) -> Result<Option<i32>,String> {
        use fighting_force_pc_core::{pc_attack_object_scan::{self, AttackRecord}, pc_collision::RuntimeGeometry};
        let Self::OrientedRectangle { center, half, .. } = *self else { return Ok(None) };
        let record = AttackRecord {
            geometry: RuntimeGeometry::OrientedRectangle { center_x: center[0],center_z: center[1],
                half_width_x: half[0],half_length_z: half[1],heading_u16: heading as u16 },
            collision_code: 11,hits_minus_one: 0,callback_index: 0,has_object: true,object_index: Some(0),
        };
        Ok(pc_attack_object_scan::scan(exe,&[record],Some(point),&mut 0)?.and_then(|c|c.oriented_side))
    }

    /// Window callback reads the source rectangle's four signed bounds.
    pub fn window_bounds(&self, collision_code: i8) -> Result<fighting_force_pc_core::pc_window_break::WindowBounds, String> {
        let Self::Rectangle { min, max } = self else {
            return Err("window callback requires verified source rectangle bounds".into());
        };
        let short = |value| i16::try_from(value).map_err(|_| "window collision bound exceeds PC short".to_string());
        Ok(fighting_force_pc_core::pc_window_break::WindowBounds {
            min_x: short(min[0])?, max_x: short(max[0])?,
            min_z: short(min[1])?, max_z: short(max[1])?,
            collision_code: i16::from(collision_code),
        })
    }

    /// PC 004391c0 tests integer X/Z after shifting its 16.16 attack point.
    /// The shape boundaries are open, including for rotated objects.
    pub fn contains_attack_point(&self, world_point: Vec2) -> bool {
        let x = (world_point.x * 256.0).floor() as i32;
        let z = (world_point.y * 256.0).floor() as i32;
        match *self {
            Self::Rectangle { min, max } => min[0] < x && x < max[0] && min[1] < z && z < max[1],
            Self::OrientedRectangle {
                center,
                half,
                sine,
                cosine,
            } => {
                let dx = x.wrapping_sub(center[0]);
                let dz = z.wrapping_sub(center[1]);
                let local_x = cosine.wrapping_mul(dx).wrapping_add(sine.wrapping_mul(dz)) >> 15;
                let local_z = cosine.wrapping_mul(dz).wrapping_sub(sine.wrapping_mul(dx)) >> 15;
                -half[0] < local_x && local_x < half[0] && -half[1] < local_z && local_z < half[1]
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectHit {
    Damaged { remaining: i32 },
    Destroyed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateBodyHit {
    pub opened: bool,
    pub remaining: i32,
    pub events: Vec<GateEvent>,
}

/// PC 0043e2d0, shared attack callback for collision code 15. The content
/// loader supplies the initial hit count from the executable definition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BreakablePanelHit {
    pub impact_model: i32,
    pub broken: bool,
    pub remaining_hits: i32,
}

pub fn apply_breakable_panel_contact(
    model: &mut i32,
    remaining_hits: &mut i32,
    collision_code: &mut i8,
    stage_state_one: bool,
) -> BreakablePanelHit {
    if !stage_state_one {
        // Source stores 4 (rather than 3) in the hits-minus-one word here.
        *remaining_hits = 5;
        return BreakablePanelHit {
            impact_model: 0x362,
            broken: false,
            remaining_hits: *remaining_hits,
        };
    }
    *remaining_hits -= 1;
    let broken = *remaining_hits == 0;
    if broken {
        *model = 0x37;
        *collision_code = 0;
    }
    BreakablePanelHit {
        impact_model: 0x361,
        broken,
        remaining_hits: *remaining_hits,
    }
}

/// The mutable fields of a gate object, separate from its attack collision
/// record. PC 0040b820, 0040bab0 and 0040be60 update these once per frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GateMotion {
    /// Stable content placement, used to bind the separate visual instance.
    pub origin: FixedPoint,
    pub hit_timer: i16,
    pub base_x: i16,
    pub base_z: i16,
    pub angle: i16,
    pub extra_timer: i16,
}

impl GateMotion {
    pub fn at(position: FixedPoint) -> Self {
        Self {
            origin: position,
            hit_timer: 0,
            base_x: (position.x >> 16) as i16,
            base_z: (position.z >> 16) as i16,
            angle: 0,
            extra_timer: 0,
        }
    }

    /// Returns whether the source requested debris and its first-hit sound.
    pub fn advance(&mut self, model_id: i32, position: &mut FixedPoint) -> (bool, bool) {
        match model_id {
            0x7c | 0x7f | 0x15d => {
                let mut gate = GateUpdate {
                    x: position.x,
                    z: position.z,
                    timer: self.hit_timer,
                    base_x: self.base_x,
                    base_z: self.base_z,
                };
                pc_stage_object_updates::tick_panel_shake(&mut gate);
                position.x = gate.x;
                position.z = gate.z;
                self.hit_timer = gate.timer;
                self.base_x = gate.base_x;
                self.base_z = gate.base_z;
                (false, false)
            }
            0x46 | 0x4a..=0x4c => {
                let mut gate = GateUpdate {
                    x: position.x,
                    z: position.z,
                    timer: self.hit_timer,
                    base_x: self.base_x,
                    base_z: self.base_z,
                };
                pc_stage_object_updates::tick_gate(&mut gate);
                position.x = gate.x;
                position.z = gate.z;
                self.hit_timer = gate.timer;
                self.base_x = gate.base_x;
                self.base_z = gate.base_z;
                (false, false)
            }
            0x4d => {
                let mut gate = FallingGateUpdate {
                    angle: self.angle,
                    speed: self.hit_timer,
                    debris_bounces: self.extra_timer,
                };
                let tick = pc_stage_object_updates::tick_falling_gate(&mut gate);
                self.angle = gate.angle;
                self.hit_timer = gate.speed;
                self.extra_timer = gate.debris_bounces;
                (tick.debris, tick.first_impact_sound)
            }
            _ => (false, false),
        }
    }
}

/// Shared code-14 body response for punches and held-item strikes. Bevy
/// health is contacts remaining; the PC record stores hits-minus-one.
pub fn apply_stage11_gate_contact(
    model: &mut i32,
    remaining: &mut i32,
    collision_code: &mut i8,
    motion: &mut GateMotion,
    armed: bool,
) -> GateBodyHit {
    apply_stage11_gate_contact_optional_actor(model,remaining,collision_code,motion,armed,true)
}
pub fn apply_stage11_gate_contact_optional_actor(
    model:&mut i32,remaining:&mut i32,collision_code:&mut i8,motion:&mut GateMotion,armed:bool,attacker_present:bool,
)->GateBodyHit{
    let mut collision = GateCollision {
        code: i16::from(*collision_code),
        hits_minus_one: (*remaining - 1) as i16,
    };
    let mut object = GateObject {
        model_id: *model,
        hit_timer: motion.hit_timer,
        extra_timer: motion.extra_timer,
    };
    let response = pc_stage_gate_activation::hit(
        &mut collision, &mut object, i32::from(armed), attacker_present, [true; 3],
    );
    assert!(response.accepted, "active gate contact must be accepted");
    *model = object.model_id;
    *collision_code = collision.code as i8;
    *remaining = if collision.code == 0 { 0 } else { i32::from(collision.hits_minus_one) + 1 };
    motion.hit_timer = object.hit_timer;
    motion.extra_timer = object.extra_timer;
    GateBodyHit {
        opened: response.events.contains(&GateEvent::ClearWaveLock),
        remaining: *remaining,
        events: response.events,
    }
}

/// Route source callback requests while keeping the gate's state update in
/// `apply_stage11_gate_contact`. The rare negative-counter spawn path remains
/// explicit until its item and object records are joined to Bevy.
pub fn route_gate_events(
    events: &[GateEvent],
    hit_point: [i32; 3],
    camera_heading: i16,
    items: &mut WorldItems,
    sounds: &mut SoundCueQueue,
) -> Result<(), String> {
    for event in events {
        match *event {
            GateEvent::Sound { id, volume, duration } => sounds.push(id, volume, duration),
            GateEvent::Effect { model_id } => {
                items.spawn_impact_flash(model_id, hit_point, camera_heading)?;
            }
            GateEvent::AttackerHit | GateEvent::ClearWaveLock => {}
            GateEvent::SpawnItem { model_id } | GateEvent::SpawnObject { model_id } => {
                return Err(format!("gate spawn model {model_id:#x} is not joined to Bevy"));
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum CarBodyPhase {
    Intact,
    Dented,
    Open,
}

impl CarBodyPhase {
    ///0043ceb0 reads the current body model on every contact. A stage can
    ///start with an already dented/open body; it does not restart phase one.
    pub fn from_source_model(model: i32) -> Self {
        match model {
            0x5f | 0x6d => Self::Dented,
            0x60 | 0x6e => Self::Open,
            _ => Self::Intact,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CarBodyHit {
    Damaged { phase: CarBodyPhase, remaining: i32 },
    Transition { phase: CarBodyPhase },
}

/// The code-10 callback 0043ceb0 has two four-contact body phases. On the
/// open body it writes a collision counter of zero on each ordinary hit;
/// final destruction belongs to a separate object-motion callback.
pub fn hit_car_body(phase: &mut CarBodyPhase, remaining: &mut i32) -> CarBodyHit {
    if *phase == CarBodyPhase::Open {
        *remaining = 1;
    }
    *remaining -= 1;
    if *remaining == 0 && *phase != CarBodyPhase::Open {
        *phase = match *phase {
            CarBodyPhase::Intact => CarBodyPhase::Dented,
            CarBodyPhase::Dented => CarBodyPhase::Open,
            CarBodyPhase::Open => unreachable!(),
        };
        *remaining = 4;
        CarBodyHit::Transition { phase: *phase }
    } else {
        CarBodyHit::Damaged {
            phase: *phase,
            remaining: *remaining,
        }
    }
}

/// Apply the code-10 callback after any verified contact source has selected
/// the car. Melee and projectile dispatch both reach PC 0043ceb0.
pub fn apply_car_body_contact(
    model: &mut i32,
    phase: &mut CarBodyPhase,
    remaining: &mut i32,
    position: FixedPoint,
    heading: i16,
    stage_state: i32,
    executable: &[u8],
    items: &mut WorldItems,
) -> Result<(CarBodyHit, Option<usize>), String> {
    let closed_model = *model;
    let outcome = hit_car_body(phase, remaining);
    let mut pickup_slot = None;
    if let CarBodyHit::Transition { phase } = outcome {
        if phase == CarBodyPhase::Open {
            let plan = CarBreakoutPlan::from_pc(
                executable,
                CarBreakoutInput {
                    position,
                    heading,
                    closed_model,
                    stage_state,
                },
            )?;
            pickup_slot = items.spawn_car_breakout(&plan)?;
            *model = plan.opened_model;
        } else {
            *model += 1;
        }
    }
    Ok((outcome, pickup_slot))
}

/// PC 0043c860 (metal box) and the normal stage-state branch of 0043e0e0
/// (gate) each subtract one from a collision record's hits-minus-one value.
/// The initial variant is 2 or 4 respectively. Attack button does not alter it.
pub fn apply_verified_hit(remaining: &mut i32) -> ObjectHit {
    *remaining = remaining.saturating_sub(1);
    if *remaining == 0 {
        ObjectHit::Destroyed
    } else {
        ObjectHit::Damaged {
            remaining: *remaining,
        }
    }
}


