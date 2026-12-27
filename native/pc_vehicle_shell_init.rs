//! Source vehicle body and wheel object expansion in PC `00411dc0`.
//! `00431ba0` has already written the body row and passes the next 36-byte
//! object row plus the same MPD placement X/Z to this initializer.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneObject {
    pub model: i32,
    pub position: [i32; 3],
    pub heading: i16,
}

/// Returns the number of rows appended after the body. Other model families
/// are owned by their own `00411dc0` branches and are not changed here.
pub fn expand_shell(
    source_model: i32,
    placement_x: i32,
    placement_z: i32,
    body: &mut SceneObject,
    following: &mut SceneObject,
) -> usize {
    let (child_model, heading) = match source_model {
        0x5e | 0x5f => (0x5d, 0x4900u16),
        0x6c | 0x6d => (0x5d, 0xa000u16),
        0x2d0 => (0x2d3, 0xe000u16),
        _ => return 0,
    };
    body.heading = heading as i16;
    following.model = child_model;
    following.position[0] = placement_x;
    following.position[2] = placement_z;
    following.heading = heading as i16;
    1
}
