//! First-stage terrain face records from the PC `00429d40` and `00423ea0`.
//!
//! This boundary owns map indexing and face records. Projection, clipping,
//! texture upload, and Direct3D submission are separate renderer boundaries.

pub const MAP_SIDE: usize = 64;
pub const GRID_SIDE: usize = 33;
pub const FACE_SIDE: usize = 32;
pub const FACE_COUNT: usize = FACE_SIDE * FACE_SIDE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerrainCamera {
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub heading: i16,
    pub pitch: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerrainFace {
    pub corners: [i16; 4],
    pub two_sided: i16,
    pub texture: i16,
}

/// Terrain look-ahead in whole map tiles. The sixteen headings sample the
/// perimeter of a square. Heading zero is the midpoint of the north edge.
/// Both the texture window and the projected grid need exactly this offset.
pub(crate) fn window_offset(heading: i16, pitch: i16) -> [i32; 2] {
    if pitch >= 0x2000 {
        return [0, 0];
    }
    const RADIUS: i32 = 12;
    let sector = (i32::from(heading) + 0x800) >> 12;
    let step = (sector + 2).rem_euclid(16); // count from the northwest corner
    let along = (step % 4 - 2) * (RADIUS / 2);
    match step / 4 {
        0 => [along, -RADIUS],
        1 => [RADIUS, along],
        2 => [-along, RADIUS],
        _ => [-RADIUS, -along],
    }
}

/// The 64×64 map window start used by PC `00423ea0` before visiting faces.
pub fn window_start(camera: TerrainCamera) -> (i32, i32) {
    let [dx, dz] = window_offset(camera.heading, camera.pitch);
    let center = (FACE_SIDE / 2) as i32;
    (
        ((!camera.x_fixed) >> 24) + dx + center,
        ((!camera.z_fixed) >> 24) + dz + center,
    )
}

/// Decode the first 8192 MPD bytes as signed terrain texture selectors.
pub fn map_tiles(mpd: &[u8]) -> Option<[i16; MAP_SIDE * MAP_SIDE]> {
    let bytes = mpd.get(..MAP_SIDE * MAP_SIDE * 2)?;
    Some(std::array::from_fn(|index| {
        i16::from_le_bytes([bytes[index * 2], bytes[index * 2 + 1]])
    }))
}

/// Build the 1024 twelve-byte face records produced by the PC terrain path.
pub fn faces(
    tiles: &[i16; MAP_SIDE * MAP_SIDE],
    camera: TerrainCamera,
    texture_base: i16,
) -> [TerrainFace; FACE_COUNT] {
    let (start_x, start_z) = window_start(camera);
    std::array::from_fn(|face_index| {
        let row = face_index / FACE_SIDE;
        let col = face_index % FACE_SIDE;
        let corner = (row * GRID_SIDE + col) as i16;
        let map_x = (start_x.wrapping_sub(col as i32) & 63) as usize;
        let map_z = (start_z.wrapping_sub(row as i32) & 63) as usize;
        let selector = tiles[map_z * MAP_SIDE + map_x];
        TerrainFace {
            corners: [corner + 33, corner + 34, corner + 1, corner],
            two_sided: 1,
            texture: if selector < 0 {
                -1
            } else {
                selector.wrapping_add(texture_base)
            },
        }
    })
}

pub fn packed_faces(faces: &[TerrainFace; FACE_COUNT]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(FACE_COUNT * 12);
    for face in faces {
        for value in [
            *face.corners.first().unwrap(),
            face.corners[1],
            face.corners[2],
            face.corners[3],
            face.two_sided,
            face.texture,
        ] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes
}
