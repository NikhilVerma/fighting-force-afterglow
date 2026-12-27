//! Per-frame Stage 11 map-object callbacks selected by PC `0043b000`.
//!
//! The owning world walks objects in source order. These functions mutate one
//! record; the caller performs collision-array and sound/effect operations.


/// The object-model replacement performed by the stage-index-six branch of
/// `0043b770`. These values come from stage content; the scan and cadence are
/// kept together so another stage can use the same world update with its own
/// data. The caller owns sound, effects, and the shared random stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeriodicObjectReplacement {
    pub source_models: [i32; 2],
    pub replacement_model: i32,
    pub first_clock: i32,
    pub clock_mask: u32,
    pub max_replacements: usize,
    pub sound_id: u16,
    pub effect_kind: u8,
    pub effect_size: u8,
    pub effect_count: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectReplacementTick {
    /// Source-order object indices. Each requests one sound and four effects;
    /// each effect consumes one word from the shared PC RNG stream.
    pub replaced_indices: Vec<usize>,
}

/// The placement order and fixed world positions produced by `00431ba0`.
/// Callers supply rows after any stage-specific placement expansion; the
/// per-frame replacement rule itself is independent of the stage map format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaticObjectPlacement {
    pub model: i32,
    pub x_fixed: i32,
    pub z_fixed: i32,
}

/// A source-order request to the shared sound, RNG, and particle systems.
/// `0043b770` emits these before changing the object's model to 55.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectReplacementEvent {
    pub object_index: usize,
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub sound_id: u16,
    pub effect_kind: u8,
    pub effect_size: u8,
    pub effect_count: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaticObjectWorld {
    models: Vec<i32>,
    positions: Vec<[i32; 2]>,
}

impl StaticObjectWorld {
    pub fn from_placements(placements: impl IntoIterator<Item = StaticObjectPlacement>) -> Self {
        let (models, positions) = placements
            .into_iter()
            .map(|row| (row.model, [row.x_fixed, row.z_fixed]))
            .unzip();
        Self { models, positions }
    }

    pub fn models(&self) -> &[i32] {
        &self.models
    }

    pub fn positions(&self) -> &[[i32; 2]] {
        &self.positions
    }

    /// Emit sound/effects before mutating each model, as `0043b770` does.
    /// The caller owns RNG, audio, and particle lifetimes.
    pub fn replace_on_cadence(
        &mut self,
        clock: i32,
        stage_state: i32,
        rule: PeriodicObjectReplacement,
        mut on_event: impl FnMut(ObjectReplacementEvent),
    ) -> usize {
        if rule.max_replacements == 0
            || stage_state == 0
            || clock <= rule.first_clock
            || (clock as u32) & rule.clock_mask != 0
        {
            return 0;
        }
        let mut replaced = 0;
        for (object_index, model) in self.models.iter_mut().enumerate() {
            if rule.source_models.contains(model) {
                let [x_fixed, z_fixed] = self.positions[object_index];
                on_event(ObjectReplacementEvent {
                    object_index,
                    x_fixed,
                    z_fixed,
                    sound_id: rule.sound_id,
                    effect_kind: rule.effect_kind,
                    effect_size: rule.effect_size,
                    effect_count: rule.effect_count,
                });
                *model = rule.replacement_model;
                replaced += 1;
                if replaced == rule.max_replacements {
                    break;
                }
            }
        }
        replaced
    }
}

pub fn replace_objects_on_cadence(
    models: &mut [i32],
    clock: i32,
    stage_state: i32,
    rule: PeriodicObjectReplacement,
) -> ObjectReplacementTick {
    let mut result = ObjectReplacementTick::default();
    if stage_state == 0 || clock <= rule.first_clock || (clock as u32) & rule.clock_mask != 0 {
        return result;
    }
    if rule.max_replacements == 0 {
        return result;
    }
    for (index, model) in models.iter_mut().enumerate() {
        if rule.source_models.contains(model) {
            *model = rule.replacement_model;
            result.replaced_indices.push(index);
            if result.replaced_indices.len() == rule.max_replacements {
                break;
            }
        }
    }
    result
}

/// Source values from `0043b770`'s stage-index-six branch. This stays at the
/// PC content boundary; game-world callers receive only the replacement rule.
pub const STAGE22_OBJECT_REPLACEMENT: PeriodicObjectReplacement = PeriodicObjectReplacement {
    source_models: [200, 201],
    replacement_model: 55,
    first_clock: 60,
    clock_mask: 7,
    max_replacements: 5,
    sound_id: 0x13,
    effect_kind: 4,
    effect_size: 16,
    effect_count: 4,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateUpdate {
    pub x: i32,
    pub z: i32,
    pub timer: i16,
    /// Object +0x1c, captured from X when the timer is zero.
    pub base_x: i16,
    /// Object +0x1a, captured from Z when the timer is zero.
    pub base_z: i16,
}

/// PC `0040b820`, registered for model `0x46` at `00c71a18`.
pub fn tick_gate(gate: &mut GateUpdate) {
    let timer = gate.timer;
    if timer == 0 {
        gate.base_x = (gate.x >> 16) as i16;
        gate.base_z = (gate.z >> 16) as i16;
    }
    if timer > 0 {
        gate.timer = timer.wrapping_sub(1);
    }
    let phase = i32::from((gate.timer as u16 & 1) as u8);
    gate.x = i32::from(gate.base_x).wrapping_add(phase * 16).wrapping_shl(16);
    gate.z = i32::from(gate.base_z).wrapping_add(phase * 8).wrapping_shl(16);
}

/// PC `0040bab0`, registered for models `0x7c`, `0x7f`, and `0x15d`.
/// The contact callback sets the timer; this world callback owns the pose.
pub fn tick_panel_shake(gate: &mut GateUpdate) {
    let timer = gate.timer;
    if timer == 0 {
        gate.base_x = (gate.x >> 16) as i16;
        gate.base_z = (gate.z >> 16) as i16;
    }
    if timer > 0 {
        gate.timer = timer.wrapping_sub(1);
    }
    let phase = i32::from((gate.timer as u16 & 1) as u8);
    gate.x = i32::from(gate.base_x).wrapping_add(phase * 8).wrapping_shl(16);
    gate.z = i32::from(gate.base_z).wrapping_add(phase * 16).wrapping_shl(16);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FallingGateUpdate {
    /// Object +0x12, signed fixed-angle position.
    pub angle: i16,
    /// Object +0x16, signed angular speed.
    pub speed: i16,
    /// Object +0x1a, number of debris-producing bounces.
    pub debris_bounces: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FallingGateTick {
    pub debris: bool,
    pub first_impact_sound: bool,
}

/// PC `0040be60`, callback for the fallen gate model `0x4d`.
/// The caller emits the source's sound and 32 debris samples after this
/// state update; those effects share the world's RNG and particle pool.
pub fn tick_falling_gate(gate: &mut FallingGateUpdate) -> FallingGateTick {
    gate.speed = gate.speed.wrapping_add(0x80);
    gate.angle = gate.angle.wrapping_sub(gate.speed);
    if gate.angle >= -0x3c00 {
        return FallingGateTick { debris: false, first_impact_sound: false };
    }
    let debris = gate.debris_bounces < 4;
    let first_impact_sound = debris && gate.debris_bounces == 0;
    if debris {
        gate.debris_bounces = gate.debris_bounces.wrapping_add(1);
    }
    gate.angle = -0x3c00;
    gate.speed = (gate.speed >> 2).wrapping_neg();
    FallingGateTick { debris, first_impact_sound }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JeepUpdate {
    pub model: i32,
    pub x: i32,
    /// Object +0x10. Exactly `0x4000` selects negative-X travel.
    pub heading: i16,
    /// Object +0x18, the signed speed in whole world units per tick.
    pub speed: i16,
}

/// Motion shared by the six object models registered to PC `0040c430`.
/// Coordinates remain in signed 16.16 units at this PC-data boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BouncingObject {
    pub x_fixed: i32,
    pub y_fixed: i32,
    pub heading: i16,
    pub y_angle: i16,
    pub bounces_left: i16,
    pub horizontal_speed: i16,
    pub vertical_speed: i16,
}

/// PC `0040c430`, registered for models `0x43`, `0x55..=0x58`, and `0x5c`.
pub fn tick_bouncing_object(object: &mut BouncingObject) {
    object.horizontal_speed = object.horizontal_speed.saturating_sub(4).max(0);
    let travel = i32::from(object.horizontal_speed).wrapping_shl(16);
    object.x_fixed = if object.heading == 0x4000 {
        object.x_fixed.wrapping_sub(travel)
    } else {
        object.x_fixed.wrapping_add(travel)
    };
    object.y_fixed = object.y_fixed.wrapping_add(i32::from(object.vertical_speed).wrapping_shl(14));
    object.vertical_speed = object.vertical_speed.wrapping_add(10);
    if object.y_fixed > 0 && object.vertical_speed > 0 {
        object.vertical_speed = (-(i32::from(object.vertical_speed)) >> 2) as i16;
        object.y_fixed = 0;
        if object.bounces_left >= 0 {
            object.bounces_left = object.bounces_left.wrapping_sub(1);
        }
        if object.bounces_left < 0 {
            object.vertical_speed = 0;
        }
    }
    object.y_angle = (object.y_fixed >> 13) as i16;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JeepCollisionProfile {
    /// `0046f1c8` six-byte list fields passed to PC `004313c0`.
    pub variant: i8,
    pub collision_code: i8,
    pub durability: i8,
    pub record_field_12: i16,
}

#[derive(Clone, Debug)]
pub struct TrafficTables {
    pub choices: [i16; 16],
    pub profiles: Vec<(i16, JeepCollisionProfile)>,
}

impl TrafficTables {
    pub fn from_pc(exe: &[u8]) -> Result<Self, String> {
        let choices_at = crate::pc_level_data::pe_offset(exe, 0x0046_0590)?;
        let bytes = exe.get(choices_at..choices_at + 32).ok_or("short PC traffic choices")?;
        let choices = std::array::from_fn(|i| i16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]));
        let profiles_at = crate::pc_level_data::pe_offset(exe, 0x0046_f1c8)?;
        let mut profiles = Vec::new();
        for i in 0..1024 {
            let row = exe.get(profiles_at + i * 6..profiles_at + i * 6 + 6)
                .ok_or("short PC traffic collision table")?;
            let model = i16::from_le_bytes([row[0], row[1]]);
            if model == -1 { break; }
            if (0x4e..=0x54).contains(&model) {
                profiles.push((model, JeepCollisionProfile {
                    variant: row[2] as i8,
                    collision_code: row[3] as i8,
                    durability: row[4] as i8,
                    record_field_12: row[5] as i8 as i16,
                }));
            }
        }
        if profiles.len() != 7 { return Err("PC traffic needs seven collision profiles".into()); }
        Ok(Self { choices, profiles })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JeepTick {
    pub random_words_used: usize,
    /// On wrapping, the caller must run `004313c0`'s equivalent before the
    /// unconditional `00409210` collision-position update.
    pub rebind: Option<JeepCollisionProfile>,
}

pub fn jeep_wraps_next(jeep: &JeepUpdate) -> bool {
    let travel = i32::from(jeep.speed).wrapping_shl(16);
    let x = if jeep.heading == 0x4000 {
        jeep.x.wrapping_sub(travel)
    } else {
        jeep.x.wrapping_add(travel)
    };
    if jeep.heading == 0x4000 { x < -0x4000_0000 }
    else { x > 0x4000_0000 }
}

/// PC `0040d6b0`, registered for model `0x4f` at `00c71a3c`.
///
/// `choices` is the 16-short table at `00460590`. `profiles` contains entries
/// from the six-byte model/collision list at `0046f1c8`. The source calls
/// `00409210` after every tick; its collision pointer stays in the world.
/// This function requires all three PC random words on a wrap and rejects a
/// missing collision profile instead of silently leaving the map out of date.
pub fn tick_jeep(
    jeep: &mut JeepUpdate,
    choices: &[i16; 16],
    profiles: &[(i16, JeepCollisionProfile)],
    words: &[u32],
) -> Result<JeepTick, String> {
    let travel = i32::from(jeep.speed).wrapping_shl(16);
    let negative = jeep.heading == 0x4000;
    let x = if negative { jeep.x.wrapping_sub(travel) }
            else { jeep.x.wrapping_add(travel) };
    let wrapped = if negative { x < -0x4000_0000 }
                  else { x > 0x4000_0000 };
    if !wrapped {
        jeep.x = x;
        return Ok(JeepTick { random_words_used: 0, rebind: None });
    }
    if words.len() < 3 {
        return Err("PC jeep wrap requires three random words".into());
    }
    let model = choices[(words[1] & 0xf) as usize];
    let profile = profiles.iter().find(|(id, _)| *id == model)
        .map(|(_, profile)| *profile)
        .ok_or("PC jeep wrap needs model collision profile")?;
    jeep.x = if negative {
        ((words[0] & 0x1fff) as i32 + 0x4000).wrapping_shl(16)
    } else {
        (-(0x4000 + (words[0] & 0x1fff) as i32)).wrapping_shl(16)
    };
    jeep.model = i32::from(model);
    jeep.speed = ((words[2] & 0x3f) + 0x80) as i16;
    Ok(JeepTick { random_words_used: 3, rebind: Some(profile) })
}

/// `0043b000` entry decrements each positive global `00c6bea0` and
/// `00c6d2ac` once, in that order.
pub fn tick_effect_timer(value: &mut i32) {
    if *value > 0 { *value -= 1; }
}
