//! STG1GATE.MOD attack response from the PC collision callback 0043e0e0.
//!
//! The callback receives the selected collision record, its linked map
//! object, an attack point, and optionally the attacker. It installs the
//! collision record as the stage's map control on every valid invocation.
//! Sound, particles, and item creation remain commands for their owners.

pub const GATE_MODEL: i32 = 0x46;
pub const GATE_ATTACK_CODE: i16 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateCollision {
    /// Collision record +0x0c; also the map control used by 00407aa0.
    pub code: i16,
    /// Collision record +0x10, initialized to 3 by 004313c0 variant 4.
    pub hits_minus_one: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateObject {
    pub model_id: i32,
    /// Object +0x16 hit animation timer.
    pub hit_timer: i16,
    /// Object +0x1a, cleared by the final normal hit.
    pub extra_timer: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateEvent {
    Sound { id: i32, volume: i32, duration: i32 },
    Effect { model_id: i32 },
    SpawnItem { model_id: i32 },
    SpawnObject { model_id: i32 },
    AttackerHit,
    ClearWaveLock,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateResponse {
    pub accepted: bool,
    /// `Some(code)` means 00c6f984 now points at this collision record.
    pub map_control: Option<i16>,
    pub events: Vec<GateEvent>,
}

/// One already selected code-14 attack contact. `present` records the PC's
/// three non-null arguments (collision, object, attack point). The caller
/// feeds the returned `map_control` into StageRuntime's optional control.
pub fn hit(
    collision: &mut GateCollision,
    object: &mut GateObject,
    stage_state: i32,
    attacker_present: bool,
    present: [bool; 3],
) -> GateResponse {
    if present.iter().any(|yes| !yes) {
        return GateResponse {
            accepted: false,
            map_control: None,
            events: vec![],
        };
    }
    let mut events = vec![GateEvent::Sound {
        id: 0x76,
        volume: 0xff,
        duration: 0x1800,
    }];
    object.hit_timer = 8;
    if stage_state != 1 {
        collision.hits_minus_one = 4;
        events.push(GateEvent::Effect { model_id: 0x362 });
    } else if collision.hits_minus_one < 0 {
        collision.code = 0;
        object.model_id = 0x47;
        events.extend([
            GateEvent::Sound {
                id: 0x13,
                volume: 0xff,
                duration: 0x1800,
            },
            GateEvent::SpawnItem { model_id: 0x37c },
            GateEvent::SpawnItem { model_id: 0x25b },
            GateEvent::SpawnObject { model_id: 0x48 },
            GateEvent::SpawnObject { model_id: 0x49 },
            GateEvent::ClearWaveLock,
        ]);
    } else {
        events.push(GateEvent::Effect { model_id: 0x361 });
        let before = collision.hits_minus_one;
        object.model_id = match before {
            0 => 0x4c,
            1 => 0x4b,
            2 => 0x4a,
            _ => 0x46,
        };
        collision.hits_minus_one = before.wrapping_sub(1);
        if collision.hits_minus_one < 0 {
            collision.hits_minus_one = 0;
            collision.code = 0;
            if attacker_present {
                events.push(GateEvent::AttackerHit);
            }
            object.model_id = 0x4d;
            object.hit_timer = 0;
            object.extra_timer = 0;
            events.push(GateEvent::ClearWaveLock);
        }
    }
    GateResponse {
        accepted: true,
        map_control: Some(collision.code),
        events,
    }
}
