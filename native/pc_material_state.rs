//! PC `00424ed0` type-2 packet state requests, kept separate from vertices.
//!
//! These numeric IDs are the original Direct3D API's request arguments.
//! A native renderer translates them to its backend at the presentation edge.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MaterialRequest {
    SetState { id: u32, value: u32 },
    DrawTriangles { count: u32 },
}

pub fn type_two_requests(
    flags: u8,
    blend_capability: bool,
    prior_shade: u32,
    texture_handle: u32,
    vertex_count: u32,
) -> Vec<MaterialRequest> {
    use MaterialRequest::{DrawTriangles, SetState};
    let mut commands = Vec::with_capacity(12);
    if prior_shade != 1 {
        commands.push(SetState { id: 9, value: 1 });
    }
    if flags & 3 != 0 {
        if blend_capability {
            commands.push(SetState { id: 0x21, value: 1 });
        } else {
            commands.push(SetState { id: 0x1b, value: 1 });
            commands.push(SetState { id: 0x1b, value: 1 });
            commands.push(SetState { id: 0x15, value: 4 });
        }
    }
    commands.push(SetState {
        id: 1,
        value: texture_handle,
    });
    commands.push(DrawTriangles {
        count: vertex_count,
    });
    commands.extend([
        SetState { id: 0x1b, value: 0 },
        SetState { id: 0x1b, value: 0 },
        SetState { id: 0x15, value: 2 },
        SetState { id: 0x21, value: 0 },
    ]);
    if prior_shade != 1 {
        commands.push(SetState {
            id: 9,
            value: prior_shade,
        });
    }
    commands
}
