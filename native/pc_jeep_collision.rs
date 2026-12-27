//! Game-owned writes and ordered requests from PC jeep callback `0043d8c0`.
//! Pointer validity is explicit: the original returns zero for a null
//! collision, object, or hit point. Allocation and rendering belong to their
//! existing effect subsystems, not this callback.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JeepCollision {
    pub code: i16,
    pub hit_count: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JeepObject {
    pub model: i32,
    pub position: [i32; 3],
    /// PC object +0x20.
    pub field_20: i16,
    /// PC object +0x16.
    pub field_16: i16,
    pub heading: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JeepHit {
    pub position: [i32; 3],
    pub damaging: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum JeepRequest {
    Impact {
        model: i32,
        position: [i32; 3],
    },
    Debris {
        position: [i32; 3],
        heading: i16,
    },
    Sound {
        id: i32,
        volume: i32,
        pitch: i32,
    },
    SceneModel {
        model: i32,
        position: [i32; 3],
    },
    /// One `00453610` draw followed by `0040f2b0`.
    Fragment {
        model: i32,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JeepCollisionResult {
    pub return_code: i32,
    pub collision: Option<JeepCollision>,
    pub object: Option<JeepObject>,
    pub attacker_hit_count: i16,
    /// PC globals `00c6d2ac`, `00c6bea0`; only written on destruction.
    pub timers: Option<(i32, i32)>,
    pub requests: Vec<JeepRequest>,
    pub random_words_consumed: usize,
}

/// `random_words` supplies the sixteen values returned by PC `00453610` on
/// the destruction path. No words are consumed on a regular hit.
pub fn collide(
    collision: Option<JeepCollision>,
    object: Option<JeepObject>,
    hit: Option<JeepHit>,
    attacker_heading: Option<i16>,
    attacker_hit_count: i16,
    random_words: &[u32],
) -> Result<JeepCollisionResult, String> {
    let mut result = JeepCollisionResult {
        return_code: 0,
        collision,
        object,
        attacker_hit_count,
        timers: None,
        requests: Vec::new(),
        random_words_consumed: 0,
    };
    let (Some(mut collision), Some(mut object), Some(hit)) = (collision, object, hit) else {
        return Ok(result);
    };
    result.return_code = 2;
    if collision.hit_count < 0 {
        collision.code = 3;
        object.model = match object.model {
            0x4e => 0x55,
            0x4f | 0x308 => 0x56,
            0x50 => 0x57,
            0x51..=0x54 => 0x58,
            other => other,
        };
        // Model 0x155 exits before the object fields, score, effects and
        // timers are touched, but after writing collision code 3.
        if object.model != 0x155 {
            if random_words.len() < 16 {
                return Err("PC jeep destruction needs 16 random words".into());
            }
            object.field_20 = -128;
            object.field_16 = 1;
            if attacker_heading.is_some() {
                result.attacker_hit_count = result.attacker_hit_count.wrapping_add(1);
            }
            result.requests.push(JeepRequest::Sound {
                id: 0x13,
                volume: 0xff,
                pitch: 0x1800,
            });
            result.requests.push(JeepRequest::SceneModel {
                model: 0x37c,
                position: [object.position[0], hit.position[1], object.position[2]],
            });
            result.requests.push(JeepRequest::SceneModel {
                model: 0x25b,
                position: [object.position[0], 0, object.position[2]],
            });
            for &word in &random_words[..16] {
                result.requests.push(JeepRequest::Fragment {
                    model: 0x386 + (word & 3) as i32,
                });
            }
            result.random_words_consumed = 16;
            result.timers = Some((16, 8));
        }
    } else {
        result.requests.push(JeepRequest::Impact {
            model: 0x362,
            position: hit.position,
        });
        for _ in 0..8 {
            result.requests.push(JeepRequest::Debris {
                position: hit.position,
                heading: attacker_heading.unwrap_or(0),
            });
        }
        result.requests.push(JeepRequest::Sound {
            id: if hit.damaging { 0x17 } else { 0x22 },
            volume: if hit.damaging { 0xc0 } else { 0xff },
            pitch: 0x1800,
        });
    }
    result.collision = Some(collision);
    result.object = Some(object);
    Ok(result)
}
