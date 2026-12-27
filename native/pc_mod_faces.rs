//! PC MOD resource loading boundary from FFORCE.EXE 00443580.
//!
//! File offsets and signed 16-bit fields stop here. Render code receives
//! half-scaled vertices, vertex indices, and resolved PDT descriptor slots.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModFace {
    pub indices: [u16; 4],
    pub flags: u16,
    pub descriptor_index: i16,
    pub line: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModGeometry {
    pub vertices: Vec<[i16; 3]>,
    pub faces: Vec<ModFace>,
}

fn word(bytes: &[u8], offset: usize) -> Result<i16, &'static str> {
    let raw: [u8; 2] = bytes
        .get(offset..offset + 2)
        .ok_or("truncated MOD word")?
        .try_into()
        .map_err(|_| "truncated MOD word")?;
    Ok(i16::from_le_bytes(raw))
}

fn long(bytes: &[u8], offset: usize) -> Result<usize, &'static str> {
    let raw: [u8; 4] = bytes
        .get(offset..offset + 4)
        .ok_or("truncated MOD dword")?
        .try_into()
        .map_err(|_| "truncated MOD dword")?;
    Ok(u32::from_le_bytes(raw) as usize)
}

/// Decode one original MOD record using the texture-group base written by
/// 004292b0 at `00c6d140 + group * 2` before 00443580 loads the model.
pub fn decode_mod(bytes: &[u8], descriptor_group_base: i16) -> Result<ModGeometry, &'static str> {
    let vertex_offset = long(bytes, 4)?;
    let vertex_count = long(bytes, 8)?;
    let face_offset = long(bytes, 12)?;
    let face_count = long(bytes, 16)?;
    if vertex_offset != 16 {
        return Err("unsupported MOD header");
    }
    if vertex_count > u16::MAX as usize {
        return Err("MOD vertex count exceeds native index type");
    }
    let vertex_bytes = vertex_count.checked_mul(8).ok_or("MOD size overflow")?;
    let face_bytes = face_count.checked_mul(12).ok_or("MOD size overflow")?;
    let vertex_end = 20usize
        .checked_add(vertex_bytes)
        .ok_or("MOD size overflow")?;
    let face_end = vertex_end
        .checked_add(face_bytes)
        .ok_or("MOD size overflow")?;
    if face_offset != 16 + vertex_bytes || bytes.len() != face_end {
        return Err("MOD section length mismatch");
    }
    let mut vertices = Vec::with_capacity(vertex_count);
    for index in 0..vertex_count {
        let at = 20 + index * 8;
        if word(bytes, at + 6)? != 0 {
            return Err("unknown MOD vertex extra field");
        }
        vertices.push([
            word(bytes, at)? >> 1,
            word(bytes, at + 2)? >> 1,
            word(bytes, at + 4)? >> 1,
        ]);
    }
    let mut faces = Vec::with_capacity(face_count);
    for index in 0..face_count {
        let at = 20 + vertex_bytes + index * 12;
        let raw = [
            word(bytes, at)?,
            word(bytes, at + 2)?,
            word(bytes, at + 4)?,
            word(bytes, at + 6)?,
        ];
        let line = raw[3] == -1;
        let mut indices = [0u16; 4];
        for corner in 0..if line { 2 } else { 4 } {
            if raw[corner] < 0 || raw[corner] % 4 != 0 {
                return Err("invalid MOD face vertex offset");
            }
            let vertex = usize::try_from(raw[corner] / 4).map_err(|_| "invalid MOD face index")?;
            if vertex >= vertex_count {
                return Err("MOD face vertex out of range");
            }
            indices[corner] = vertex as u16;
        }
        let flags = word(bytes, at + 8)? as u16;
        let raw_descriptor = word(bytes, at + 10)?;
        // 00443580 resolves the signed byte offset by truncating offset / 6.
        // Stage 63 NWING01 uses -3084 to refer back into earlier PDT groups;
        // line records can also have a remainder (TARGET uses 0x4000).
        let descriptor_index = i32::from(raw_descriptor) / 6
            + i32::from(descriptor_group_base)
            + i32::from(flags & 2 != 0);
        let descriptor_index =
            i16::try_from(descriptor_index).map_err(|_| "MOD descriptor index overflow")?;
        faces.push(ModFace {
            indices,
            flags,
            descriptor_index,
            line,
        });
    }
    Ok(ModGeometry { vertices, faces })
}
