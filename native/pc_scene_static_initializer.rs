//! Typed boundary for PC `0041c330`, called by the ordered `00431ba0` MPD walk.
//! This only owns writes made by `0041c330`; `00411dc0`, `004065f0`, and the
//! later model-height pass remain separate, ordered stages of map loading.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SourcePosition {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ObjectOrientation {
    pub yaw: u16,   // PC static object +0x10
    pub pitch: u16, // +0x12
    pub roll: u16,  // +0x14
}

/// Fields whose gameplay meanings depend on the model callback. Their PC
/// offsets stay isolated here; callers receive a typed object, not a raw row.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct InitializerFields {
    pub at_16: i16,
    pub at_18: i16,
    pub at_1a: i16,
    pub at_1c: i16,
    pub at_1e: i16,
    pub at_20: i32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SourceSceneObject {
    pub model_id: i32,
    pub position: SourcePosition,
    pub orientation: ObjectOrientation,
    pub initializer: InitializerFields,
}

impl SourceSceneObject {
    pub fn placement(model_id: i32, x_fixed: i32, z_fixed: i32) -> Self {
        Self {
            model_id,
            position: SourcePosition {
                x: x_fixed,
                y: 0,
                z: z_fixed,
            },
            ..Self::default()
        }
    }
}

/// `0041c330` uses the two original 2048-entry angle tables for model 0x2b8,
/// and these two signed image words for model 0x2e3. The caller owns both.
pub struct InitializerTables<'a> {
    ///00411dc0 source variants0x38f..0x392 read004605b0..004605b6.
    pub barrier_yaws: [u16; 4],
    pub angle_x: &'a [i16; 2048], // PC 00467f50
    pub angle_z: &'a [i16; 2048], // PC 00468350
    pub model_2e3_x_basis: i16,   // PC 00468220
    pub model_2e3_z_basis: i16,   // PC 00468e20
}

/// Apply the source callback to a base row already appended by `00431ba0`.
/// `base_slot` is its actual index after earlier expansion helpers. The caller
/// invokes this during the MPD walk, with the *shared* stage RNG, not after it.
/// Return the number of rows appended by this callback (zero or one).
pub fn apply_source_initializer(
    objects: &mut Vec<SourceSceneObject>,
    base_slot: usize,
    source_model: i32,
    tables: &InitializerTables<'_>,
    next_word: &mut impl FnMut() -> u32,
) -> Result<usize, String> {
    if base_slot >= objects.len() {
        return Err("source base object slot missing".into());
    }
    let base = &mut objects[base_slot];
    match source_model {
        0x340 => {
            base.position = SourcePosition {
                x: 0xf000_0000u32 as i32,
                y: 0xdc00_0000u32 as i32,
                z: 0x1000_0000,
            };
            base.orientation = ObjectOrientation {
                yaw: 0x3000,
                pitch: 0,
                roll: 0,
            };
        }
        0x341 => {
            base.position = SourcePosition {
                x: 0x0100_0000,
                y: 0xef00_0000u32 as i32,
                z: 0,
            };
            base.orientation = ObjectOrientation::default();
        }
        0x343 => base.orientation.yaw = 0x2000,
        0x344 => base.orientation.yaw = 0xd000,
        0x2e3 => {
            base.orientation.yaw = 0xed00;
            base.initializer.at_16 = base
                .position
                .x
                .wrapping_sub(i32::from(tables.model_2e3_x_basis).wrapping_shl(14))
                .wrapping_shr(16) as i16;
            base.initializer.at_18 = base
                .position
                .z
                .wrapping_sub(i32::from(tables.model_2e3_z_basis).wrapping_shl(14))
                .wrapping_shr(16) as i16;
        }
        0x195 | 0x2f2 => {
            base.initializer.at_18 = 0;
            base.initializer.at_1a = 0;
        }
        0xa8 => {
            base.initializer.at_1a = -1;
            base.initializer.at_1e = -1;
        }
        0xa6 => {
            base.orientation.yaw = 0x7c00;
            base.initializer.at_1a = -1;
        }
        0xaf | 0xa0 => {
            base.orientation.yaw = 0xc000;
            if source_model == 0xa0 {
                base.initializer.at_1a = -1;
            }
        }
        0x2af => {
            base.position.z = 0x4000_0000;
            base.initializer.at_1c = 0;
        }
        0xc7 => {
            base.orientation.yaw = 0xf000;
            base.initializer.at_18 = 0x14;
        }
        0xca => base.orientation.yaw = 0xf000,
        0xcd => base.orientation.yaw = 0x1000,
        0x2b1 | 0x2b2 => base.orientation.yaw = 0x1800,
        0x204 | 0x205 | 0x206 => {
            base.initializer.at_1a = (next_word() & 0x1f) as i16;
        }
        0x2be => {
            base.model_id = 0x2bd;
            base.orientation.yaw = 0x8000;
        }
        0x2b8 => {
            if objects.len() >= 128 {
                return Err("PC static object pool is full".into());
            }
            let random = next_word() & 0x7ff;
            let parent = objects[base_slot];
            let child_slot = objects.len();
            let child = SourceSceneObject {
                model_id: 0x1d9,
                position: SourcePosition {
                    x: parent
                        .position
                        .x
                        .wrapping_add(i32::from(tables.angle_x[random as usize]) << 6),
                    y: 0xff70_0000u32 as i32,
                    z: parent
                        .position
                        .z
                        .wrapping_add(i32::from(tables.angle_z[random as usize]) << 6),
                },
                orientation: parent.orientation,
                ..SourceSceneObject::default()
            };
            objects[base_slot].initializer.at_1e = child_slot as i16;
            objects.push(child);
            return Ok(1);
        }
        _ => {}
    }
    Ok(0)
}
