//! Stage object code 13, PC 0043d8c0. The stage collision scan selects a
//! jeep; this subsystem owns its response and leaves effect allocation to
//! the renderer/audio systems.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JeepBody {
    pub model_id: i32,
    pub collision_code: i16,
    pub hit_count: i16,
    /// Source object +0x16; its display meaning still needs a live frame.
    pub object_field_16: i16,
    /// Source object +0x20; its display meaning still needs a live frame.
    pub object_field_20: i16,
}

///Only distinct source scene cells owned by the code13/bounce response.
///Model, gate and hit counter remain on the actual Prop.
#[derive(Clone, Copy, Debug, Eq, PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JeepBreakState {
    pub object_field_16: i16,
    pub object_field_20: i16,
}
///A short borrowed view of canonical fields, not a copied JeepBody.
pub(crate) struct JeepView<'a> {
    pub model: &'a mut i32,
    pub gate: &'a mut i8,
    pub health: &'a i32,
    pub state: &'a mut JeepBreakState,
}
trait Fields {
    fn model(&self) -> i32;
    fn gate(&self) -> i16;
    fn hits(&self) -> i16;
    fn set_model(&mut self, value: i32);
    fn set_gate(&mut self, value: i16);
    fn set_break_fields(&mut self, timer: i16, speed: i16);
}
impl Fields for JeepBody {
    fn model(&self) -> i32 {
        self.model_id
    }
    fn gate(&self) -> i16 {
        self.collision_code
    }
    fn hits(&self) -> i16 {
        self.hit_count
    }
    fn set_model(&mut self, v: i32) {
        self.model_id = v
    }
    fn set_gate(&mut self, v: i16) {
        self.collision_code = v
    }
    fn set_break_fields(&mut self, t: i16, s: i16) {
        self.object_field_16 = t;
        self.object_field_20 = s;
    }
}
impl Fields for JeepView<'_> {
    fn model(&self) -> i32 {
        *self.model
    }
    fn gate(&self) -> i16 {
        i16::from(*self.gate)
    }
    fn hits(&self) -> i16 {
        (*self.health as i16).wrapping_sub(1)
    }
    fn set_model(&mut self, v: i32) {
        *self.model = v
    }
    fn set_gate(&mut self, v: i16) {
        *self.gate = v as i8
    }
    fn set_break_fields(&mut self, t: i16, s: i16) {
        self.state.object_field_16 = t;
        self.state.object_field_20 = s;
    }
}
impl JeepView<'_> {
    pub(crate) fn contact(&mut self, hit: JeepContact) -> Result<JeepResponse, String> {
        contact(self, hit)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JeepContact {
    /// Source hit point in signed 16.16 units, including its real Y.
    pub point: [i32; 3],
    /// Source object position; destruction scene models use this X/Z.
    pub object_position: [i32; 3],
    /// 00439a60 supplies zero for a player melee contact. Other callers
    /// must supply their observed fourth point word.
    pub hit_word: i32,
    pub attacker_heading: Option<i16>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SoundCue {
    pub id: i32,
    pub volume: i32,
    pub pitch: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImpactBurst {
    pub point: [i32; 3],
    pub model_id: i32,
    pub debris_count: usize,
    pub debris_heading: i16,
    pub sound: SoundCue,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JeepBreakup {
    pub sound: SoundCue,
    pub scene_models: [(i32, [i32; 3]); 2],
    /// Each fragment first draws one selector, then runs the 0040f2b0
    /// allocator. The caller must preserve that per-fragment order.
    pub fragment_count: usize,
    pub attacker_hit_credit: i16,
    pub break_timer: i32,
    pub break_effect: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JeepResponse {
    Impact(ImpactBurst),
    Breakup(JeepBreakup),
    RemovedWithoutEffects,
}

impl JeepBody {
    ///Compatibility/oracle boundary. Native Prop calls borrow its actual fields.
    pub fn contact(&mut self, hit: JeepContact) -> Result<JeepResponse, String> {
        contact(self, hit)
    }
}
///43D8C0 never changes the collision hit counter. Its negative entry writes
///the gate/model and two distinct scene response cells directly.
fn contact(state: &mut impl Fields, hit: JeepContact) -> Result<JeepResponse, String> {
    if state.gate() != 13 {
        return Err("jeep impact requires an active code-13 collision".into());
    }
    if state.hits() >= 0 {
        return Ok(JeepResponse::Impact(ImpactBurst {
            point: hit.point,
            model_id: 0x362,
            debris_count: 8,
            debris_heading: hit.attacker_heading.unwrap_or(0),
            sound: if hit.hit_word == 0 {
                SoundCue {
                    id: 0x22,
                    volume: 0xff,
                    pitch: 0x1800,
                }
            } else {
                SoundCue {
                    id: 0x17,
                    volume: 0xc0,
                    pitch: 0x1800,
                }
            },
        }));
    }
    state.set_gate(3);
    state.set_model(match state.model() {
        0x4e => 0x55,
        0x4f | 0x308 => 0x56,
        0x50 => 0x57,
        0x51..=0x54 => 0x58,
        other => other,
    });
    if state.model() == 0x155 {
        return Ok(JeepResponse::RemovedWithoutEffects);
    }
    state.set_break_fields(1, -128);
    let [x, _, z] = hit.object_position;
    Ok(JeepResponse::Breakup(JeepBreakup {
        sound: SoundCue {
            id: 0x13,
            volume: 0xff,
            pitch: 0x1800,
        },
        scene_models: [(0x37c, [x, hit.point[1], z]), (0x25b, [x, 0, z])],
        fragment_count: 16,
        attacker_hit_credit: i16::from(hit.attacker_heading.is_some()),
        break_timer: 16,
        break_effect: 8,
    }))
}




