//! Collision code 10, original PC `0043ceb0`, for first-stage car bodies.
//!
//! This module owns the callback's hit and first model transition. Item,
//! particle, and sound commands are returned to the world runtime, which
//! executes them in the PC callback order. Final destruction and the second
//! model transition have separate, explicit boundaries.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarCollision {
    pub code: i16,
    /// Original collision record `+0x10`, initialized from definition variant.
    pub hits_minus_one: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarBody {
    pub model_id: i32,
    /// Object `+0x16` and `+0x1a`: targets consumed by PC `0040bff0`.
    pub pitch_target: i16,
    pub roll_target: i16,
    /// `+0x1e` is an audio handle plus one in the PC object. The native
    /// renderer/audio layer owns the numeric handle; this flag preserves the
    /// callback's first-hit versus later-hit branch.
    pub loop_sound_active: bool,
    /// Object `+0x20`, set to 300 when the loop sound starts.
    pub loop_sound_pitch: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarHit {
    pub point: [i32; 3],
    /// Fourth word of the original contact point, used only for sound class.
    pub point_kind: i32,
    pub attacker_heading: i16,
    pub stage_state: i32,
    /// Live global `00c735e4`, changed to 4 by model `0x60`/`0x6e`.
    pub side: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarSound {
    pub id: i32,
    pub volume: i32,
    pub pitch: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarHitResult {
    pub return_code: i32,
    pub impact_model: i32,
    pub particle_count: usize,
    pub particle_heading: i16,
    pub sounds: Vec<CarSound>,
    pub side_after: i32,
    /// Model change. For `Debris`, run the 40-effect helper after sounds;
    /// for `Breakout`, run the ordered item-spawn helper after sound 0x74.
    pub model_transition: Option<CarModelTransition>,
    /// PC attacker `+0x8a` credit added by the second transition.
    pub attacker_hit_count_delta: i16,
    /// PC object `+0x24` written when the car body breaks open.
    pub object_effect_state_24: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarModelTransitionKind {
    /// Model 0x5f/0x6d: 40 model-0x366 effects.
    Debris,
    /// Model 0x60/0x6e: five items and possibly a sixth pickup item.
    Breakout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarModelTransition {
    pub from_model: i32,
    pub to_model: i32,
    pub kind: CarModelTransitionKind,
    pub effect_count: usize,
}

/// The nonbreaking branch of `0043ceb0`. A hit that would change car model
/// returns an error before mutation, so the caller cannot silently skip its
/// ordered transition effects.
pub fn hit_nonbreaking(
    collision: &mut CarCollision,
    body: &mut CarBody,
    hit: CarHit,
) -> Result<CarHitResult, String> {
    hit_impl(collision, body, hit, false, false, true)
}

/// Includes the first PC model transition, whose debris is emitted by
/// `pc_car_transition_effects::spawn_transition_effects` at the world boundary.
pub fn hit(
    collision: &mut CarCollision,
    body: &mut CarBody,
    hit: CarHit,
) -> Result<CarHitResult, String> {
    hit_impl(collision, body, hit, true, false, true)
}

/// Direct-comparison entrypoint for the second transition. The shared world
/// dispatcher should call this only once its ordered item requests are joined.
pub fn hit_second_transition(
    collision: &mut CarCollision,
    body: &mut CarBody,
    hit: CarHit,
    attacker_present: bool,
) -> Result<CarHitResult, String> {
    hit_impl(collision, body, hit, false, true, attacker_present)
}

fn hit_impl(
    collision: &mut CarCollision,
    body: &mut CarBody,
    hit: CarHit,
    allow_first_transition: bool,
    allow_second_transition: bool,
    attacker_present: bool,
) -> Result<CarHitResult, String> {
    if collision.code != 10 || !matches!(body.model_id, 0x5e..=0x60 | 0x6c..=0x6e) {
        return Err("PC car-body callback requires collision code 10 and a car model".into());
    }
    if collision.hits_minus_one < 0 {
        return Err("PC car-body final-break callback is not translated".into());
    }
    if collision.hits_minus_one == 0 && !matches!(body.model_id, 0x60 | 0x6e) {
        let first = allow_first_transition && matches!(body.model_id, 0x5e | 0x6c);
        let second = allow_second_transition && matches!(body.model_id, 0x5f | 0x6d);
        if !first && !second {
            return Err("PC car-body model transition is not translated for this model".into());
        }
    }

    let mut sounds = vec![if hit.point_kind == 0 {
        CarSound {
            id: 0x22,
            volume: 0xff,
            pitch: 0x1800,
        }
    } else {
        CarSound {
            id: 0x17,
            volume: 0xc0,
            pitch: 0x1800,
        }
    }];
    let mut side = hit.side;
    if matches!(body.model_id, 0x60 | 0x6e) {
        side = 4;
        collision.hits_minus_one = 1;
    } else if matches!(hit.stage_state, 0 | 7) {
        if !body.loop_sound_active {
            sounds.push(CarSound {
                id: 0x6c,
                volume: 0xff,
                pitch: 0x1800,
            });
            body.loop_sound_active = true;
        }
        body.loop_sound_pitch = 300;
    }

    let (roll, pitch) = if matches!(body.model_id, 0x5f | 0x6d) {
        (0x300, 0x600)
    } else {
        (0x180, 0x300)
    };
    match side {
        0 => body.roll_target = roll,
        1 => body.pitch_target = pitch,
        2 => body.roll_target = -roll,
        3 => body.pitch_target = -pitch,
        _ => {}
    }
    collision.hits_minus_one = collision.hits_minus_one.wrapping_sub(1);
    let model_transition = if collision.hits_minus_one < 0 {
        let from_model = body.model_id;
        body.model_id += 1;
        collision.hits_minus_one = collision.hits_minus_one.wrapping_add(4);
        let (kind, sound_id, effect_count) = if matches!(body.model_id, 0x5f | 0x6d) {
            (CarModelTransitionKind::Debris, 0x73, 40)
        } else {
            (CarModelTransitionKind::Breakout, 0x74, 0)
        };
        sounds.push(CarSound {
            id: sound_id,
            volume: 0xff,
            pitch: 0x1800,
        });
        Some(CarModelTransition {
            from_model,
            to_model: body.model_id,
            kind,
            effect_count,
        })
    } else {
        None
    };
    Ok(CarHitResult {
        return_code: 2,
        impact_model: 0x361,
        particle_count: 8,
        particle_heading: hit.attacker_heading,
        sounds,
        side_after: side,
        attacker_hit_count_delta: i16::from(
            attacker_present
                && matches!(
                    model_transition,
                    Some(CarModelTransition {
                        kind: CarModelTransitionKind::Breakout,
                        ..
                    })
                ),
        ),
        object_effect_state_24: if matches!(
            model_transition,
            Some(CarModelTransition {
                kind: CarModelTransitionKind::Breakout,
                ..
            })
        ) {
            Some(0x37)
        } else {
            None
        },
        model_transition,
    })
}
