//! PC Stage FE fighter draw boundary, translated from `FFORCE.EXE:00444540`.
//!
//! This preserves the original draw order and integer inputs. Polygon skinning
//! and rasterization are separate boundaries.

use crate::pc_collision_math::sin;

pub const MENU_FIGHTERS: usize = 4;
pub const MENU_ACTOR_BYTES: usize = 0xf4;

fn word(row: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}

fn short(row: &[u8], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuActorDrawKind {
    Body {
        model: u32,
        pose: u32,
        tint: [i8; 3],
    },
    Shadow {
        model: u32,
    },
    Selection {
        model: u32,
        player: u8,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MenuActorDraw {
    pub actor: u8,
    pub kind: MenuActorDrawKind,
    /// Raw 16.16 position passed to `00402010`, after subtracting camera.
    pub translation: [i32; 3],
    /// Raw angle passed to `00401df0`.
    pub yaw: i32,
    /// Raw angle passed to `00401f00`; 0 for the body, 0x8000 otherwise.
    pub pitch: i32,
    /// Body-only second `00402010` translation.
    pub local_offset: [i32; 3],
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MenuActorPulse {
    /// `00c5a444`, advanced once per call.
    pub tint_phase: u16,
    /// `00c5a440`, advanced once per actor.
    pub marker_phase: u16,
}

/// Each actor row begins at PC `00c6fe80`; pose rows begin at `00c623e0`.
/// The selected slice corresponds to `00444540`'s pointer and count arguments.
pub fn actor_draws(
    exe: &[u8],
    rows: &mut [[u8; MENU_ACTOR_BYTES]; MENU_FIGHTERS],
    selected: &[u8],
    camera: [i32; 3],
    pulse: &mut MenuActorPulse,
    models: &[u32; MENU_FIGHTERS],
    type_heights: &[i32; MENU_FIGHTERS],
    shadow_model: u32,
    marker_models: [u32; 2],
) -> Result<Vec<MenuActorDraw>, String> {
    if selected.len() > 2 {
        return Err("PC menu accepts at most two selected fighters".into());
    }
    pulse.tint_phase = (pulse.tint_phase.wrapping_add(0x40)) & 0x7ff;
    let mut draws = Vec::with_capacity(10);
    for (index, complete_row) in rows.iter_mut().enumerate() {
        // `00444540` starts its cursor at copied actor +0x9c and addresses
        // the body fields through negative offsets. Keep public rows aligned
        // with the complete 0xf4-byte actor copy made by `0042ec10`.
        let row = &mut complete_row[0x10..];
        let primary = selected.first() == Some(&(index as u8));
        let secondary = selected.get(1) == Some(&(index as u8));
        let tint_at = 0x8d;
        if primary || secondary {
            let brightness = (sin(exe, usize::from(pulse.tint_phase))? >> 10) as i8;
            row[tint_at..tint_at + 3].fill(brightness as u8);
            row[0x8c] |= 1;
        } else {
            let first = row[tint_at] as i8;
            if first > 0 {
                for value in &mut row[tint_at..tint_at + 3] {
                    *value = value.wrapping_sub(1);
                }
                row[0x8c] |= 1;
            }
            if (row[tint_at] as i8) < 0 {
                for value in &mut row[tint_at..tint_at + 3] {
                    *value = value.wrapping_add(1);
                }
                row[0x8c] |= 1;
            }
        }
        let kind = short(row, 0x24);
        if !(0..4).contains(&kind) {
            return Err(format!(
                "PC menu actor {index} has invalid model kind {kind}"
            ));
        }
        let heading = i32::from(short(row, 0x28));
        let ground = [
            word(row, 0x18).wrapping_sub(camera[0]),
            0_i32.wrapping_sub(camera[1]),
            word(row, 0x20).wrapping_sub(camera[2]),
        ];
        let pose = 0x00c623e0_u32 + (index as u32) * 0x238;
        draws.push(MenuActorDraw {
            actor: index as u8,
            kind: MenuActorDrawKind::Body {
                model: models[kind as usize],
                pose,
                tint: [row[0x8d] as i8, row[0x8e] as i8, row[0x8f] as i8],
            },
            translation: [
                ground[0],
                type_heights[kind as usize]
                    .wrapping_add(word(row, 0x1c))
                    .wrapping_sub(camera[1]),
                ground[2],
            ],
            yaw: (heading.wrapping_mul(-0x20) as i16 as i32).wrapping_add(0x8000),
            pitch: 0,
            local_offset: [0, word(row, 0), word(row, 0x10)],
        });
        draws.push(MenuActorDraw {
            actor: index as u8,
            kind: MenuActorDrawKind::Shadow {
                model: shadow_model,
            },
            translation: ground,
            yaw: (heading.wrapping_shl(21)) >> 16,
            pitch: 0x8000,
            local_offset: [0; 3],
        });
        pulse.marker_phase = (pulse.marker_phase.wrapping_add(8)) & 0x7ff;
        if primary || secondary {
            draws.push(MenuActorDraw {
                actor: index as u8,
                kind: MenuActorDrawKind::Selection {
                    model: marker_models[if primary { 0 } else { 1 }],
                    player: if primary { 0 } else { 1 },
                },
                translation: ground,
                yaw: (i32::from(pulse.marker_phase).wrapping_shl(21)) >> 16,
                pitch: 0x8000,
                local_offset: [0; 3],
            });
        }
    }
    Ok(draws)
}
