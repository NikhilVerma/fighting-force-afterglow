//! ACH face and material references as loaded and drawn by the PC game.
//!
//! Sources: FFORCE.EXE 00443680 (ACH load), 00427180 (character draw),
//! 00426880/00425c00 (polygon draw), and 004292b0 (PDT descriptor setup).

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Face {
    /// Indices into the ACH vertex array, after the loader's divide by four.
    pub vertices: [u16; 4],
    /// First 16-bit face attribute. Bit 0 disables back-face rejection;
    /// bit 1 selects the second texture descriptor, whose U axis is reversed.
    pub flags: u16,
    /// Ordinal of the 12-byte source PDT descriptor.
    pub texture_ordinal: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LoadedFace {
    pub vertices: [u16; 4],
    pub flags: u16,
    /// PC runtime descriptor index after 00443680's group-base relocation.
    pub descriptor: i16,
}

impl Face {
    pub fn load(self, descriptor_group_base: i16) -> Result<LoadedFace, String> {
        let descriptor = i32::from(self.texture_ordinal) * 2
            + i32::from(descriptor_group_base)
            + i32::from((self.flags & 2) != 0);
        let descriptor = i16::try_from(descriptor)
            .map_err(|_| "ACH descriptor exceeds PC signed-short range")?;
        Ok(LoadedFace {
            vertices: self.vertices,
            flags: self.flags,
            descriptor,
        })
    }

    /// 00426880 and 00425c00 split a four-corner face on diagonal 0--2.
    /// The PC path preserves repeated corners; it may cull a degenerate face
    /// later according to the projected winding.
    pub fn triangles(self) -> [[u16; 3]; 2] {
        let [a, b, c, d] = self.vertices;
        [[a, b, c], [a, c, d]]
    }

    pub fn two_sided(self) -> bool {
        self.flags & 1 != 0
    }
    pub fn reversed_u(self) -> bool {
        self.flags & 2 != 0
    }

    /// Screen-space winding gate in both PC polygon paths. `screen` contains
    /// the projected X/Y of corners 0, 1, and 2, in the game's Y-down view.
    /// Other clip gates still run before and after this test in the renderer.
    pub fn accepts_winding(self, screen: [[f32; 2]; 3]) -> bool {
        let [a, b, c] = screen;
        self.two_sided() || (c[0] - a[0]) * (b[1] - a[1]) - (b[0] - a[0]) * (c[1] - a[1]) <= 0.0
    }
}

/// Read the source ACH face table. The PC loader starts at file offset +4;
/// offsets in the header are relative to that copied payload.
pub fn faces(ach: &[u8]) -> Result<Vec<Face>, String> {
    fn word(bytes: &[u8], at: usize) -> Result<u16, String> {
        Ok(u16::from_le_bytes(
            bytes
                .get(at..at + 2)
                .ok_or("short ACH")?
                .try_into()
                .map_err(|_| "short ACH")?,
        ))
    }
    fn long(bytes: &[u8], at: usize) -> Result<usize, String> {
        Ok(u32::from_le_bytes(
            bytes
                .get(at..at + 4)
                .ok_or("short ACH")?
                .try_into()
                .map_err(|_| "short ACH")?,
        ) as usize)
    }
    let vertex_count = long(ach, 8)?;
    let face_start = long(ach, 12)?.checked_add(4).ok_or("ACH offset overflow")?;
    let face_count = long(ach, 16)?;
    let payload_end = long(ach, 20)?.checked_add(4).ok_or("ACH offset overflow")?;
    let expected_end = face_start
        .checked_add(
            face_count
                .checked_mul(12)
                .ok_or("ACH face table overflow")?,
        )
        .ok_or("ACH face table overflow")?;
    if vertex_count > u16::MAX as usize
        || face_count > 100_000
        || expected_end != payload_end
        || expected_end != ach.len()
    {
        return Err("ACH face table boundary disagrees with header".into());
    }
    let mut output = Vec::with_capacity(face_count);
    for face in 0..face_count {
        let at = face_start + face * 12;
        let flags = word(ach, at + 8)?;
        let raw_descriptor = word(ach, at + 10)?;
        if raw_descriptor % 12 != 0 {
            return Err(format!("ACH face {face} has unaligned PDT descriptor"));
        }
        let mut vertices = [0u16; 4];
        for (corner, vertex) in vertices.iter_mut().enumerate() {
            let raw = word(ach, at + corner * 2)?;
            if raw % 4 != 0 || usize::from(raw / 4) >= vertex_count {
                return Err(format!("ACH face {face} has invalid vertex index"));
            }
            *vertex = raw / 4;
        }
        output.push(Face {
            vertices,
            flags,
            texture_ordinal: raw_descriptor / 12,
        });
    }
    Ok(output)
}

/// The two 004292b0 descriptors use the same 1-pixel inset bounds. The
/// second one swaps the left and right U values. Values are normalized to
/// the PC 256x256 texture page, whose placement is allocated at runtime.
pub fn pc_uv_corners(
    page_x: u16,
    page_y: u16,
    width: u16,
    height: u16,
    second_descriptor: bool,
) -> Result<[[f32; 2]; 4], String> {
    if width < 2
        || height < 2
        || u32::from(page_x) + u32::from(width) > 256
        || u32::from(page_y) + u32::from(height) > 256
    {
        return Err("PDT rectangle outside PC texture page".into());
    }
    let left = (f32::from(page_x) + 1.0) / 256.0;
    let right = (f32::from(page_x) + f32::from(width) - 1.0) / 256.0;
    let top = (f32::from(page_y) + 1.0) / 256.0;
    let bottom = (f32::from(page_y) + f32::from(height) - 1.0) / 256.0;
    let (left, right) = if second_descriptor {
        (right, left)
    } else {
        (left, right)
    };
    Ok([[left, top], [right, top], [right, bottom], [left, bottom]])
}
