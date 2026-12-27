//! Direct3D request order for the checked stage-zero TL draw stream.
//!
//! IDs remain PC API IDs at this boundary. A native backend translates
//! render state, texture page, and triangle/indexed draw requests together.

use crate::pc_material_state::{type_two_requests, MaterialRequest};
use crate::pc_tl_draw_stream::{DrawSource, TlDraw, TlDrawStream};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenderRequest {
    SetState { id: u32, value: u32 },
    DrawTriangles { count: u32 },
    DrawIndexed { vertex_count: u32, index_count: u32 },
}

fn set(commands: &mut Vec<RenderRequest>, id: u32, value: u32) {
    commands.push(RenderRequest::SetState { id, value });
}

fn blend_on(commands: &mut Vec<RenderRequest>, flags: u16, capability: bool) {
    if flags & 3 == 0 {
        return;
    }
    if capability {
        set(commands, 0x21, 1);
    } else {
        set(commands, 0x1b, 1);
        set(commands, 0x1b, 1);
        set(commands, 0x15, 4);
    }
}

fn blend_off(commands: &mut Vec<RenderRequest>) {
    set(commands, 0x1b, 0);
    set(commands, 0x1b, 0);
    set(commands, 0x15, 2);
    set(commands, 0x21, 0);
}

fn indexed(commands: &mut Vec<RenderRequest>, draw: &TlDraw) {
    commands.push(RenderRequest::DrawIndexed {
        vertex_count: draw.vertices.len() as u32,
        index_count: draw.indices.len() as u32,
    });
}

fn texture(draw: &TlDraw) -> u32 {
    draw.texture_page.map_or(0, |page| u32::from(page) + 1)
}

/// `initial_shade` is PC `DAT_00499974` at entry to `00440bc0`.
pub fn requests(
    stream: &TlDrawStream,
    blend_capability: bool,
    initial_shade: u32,
) -> Result<Vec<RenderRequest>, &'static str> {
    stream.validate()?;
    let mut commands = Vec::new();
    let mut shade = initial_shade;
    for draw in &stream.draws {
        match draw.source {
            DrawSource::Background | DrawSource::SceneParticle
                if draw.texture_page.is_none() => {
                // `00447a10` selects mode 2 before submitting type 5.
                set(&mut commands, 9, 2);
                shade = 2;
                if shade != 1 {
                    set(&mut commands, 9, 1);
                }
                set(&mut commands, 1, 0);
                indexed(&mut commands, draw);
                if shade != 1 {
                    set(&mut commands, 9, shade);
                }
            }
            DrawSource::Terrain => {
                set(&mut commands, 1, texture(draw));
                commands.push(RenderRequest::DrawTriangles {
                    count: draw.vertices.len() as u32,
                });
            }
            DrawSource::Scene if draw.material_flags == 0 => {
                set(&mut commands, 1, texture(draw));
                commands.push(RenderRequest::DrawTriangles {
                    count: draw.vertices.len() as u32,
                });
            }
            DrawSource::Scene => {
                for request in type_two_requests(
                    draw.material_flags as u8,
                    blend_capability,
                    shade,
                    texture(draw),
                    draw.vertices.len() as u32,
                ) {
                    commands.push(match request {
                        MaterialRequest::SetState { id, value } => {
                            RenderRequest::SetState { id, value }
                        }
                        MaterialRequest::DrawTriangles { count } => {
                            RenderRequest::DrawTriangles { count }
                        }
                    });
                }
            }
            DrawSource::Background | DrawSource::SceneSprite | DrawSource::HudText | DrawSource::HudHealth
                if draw.texture_page.is_some() => {
                // PC `00424ed0` type 6 leaves shade mode 1 selected.
                if shade != 1 {
                    set(&mut commands, 9, 1);
                    shade = 1;
                }
                blend_on(&mut commands, draw.material_flags, blend_capability);
                set(&mut commands, 1, texture(draw));
                indexed(&mut commands, draw);
                blend_off(&mut commands);
            }
            DrawSource::HudHealth => {
                // The untextured health fill uses PC type 7 and restores shade.
                let old_shade = shade;
                blend_on(&mut commands, draw.material_flags, blend_capability);
                if shade != 2 {
                    set(&mut commands, 9, 2);
                    shade = 2;
                }
                set(&mut commands, 1, 0);
                indexed(&mut commands, draw);
                if shade != old_shade {
                    set(&mut commands, 9, old_shade);
                    shade = old_shade;
                }
                blend_off(&mut commands);
                // Type 7 runs the shared reset label after its own reset.
                set(&mut commands, 0x21, 0);
            }
            DrawSource::Background => unreachable!("background page is either present or absent"),
            DrawSource::HudText | DrawSource::SceneSprite | DrawSource::SceneParticle =>
                return Err("untextured PC type-6 sprite packet"),
        }
    }
    Ok(commands)
}
