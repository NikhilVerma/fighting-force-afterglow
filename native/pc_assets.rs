//! WAD directories, models, poses and image records used by the native renderer.
use std::convert::TryInto;

#[path = "pc_character_materials.rs"]
pub mod pc_character_materials;
#[path = "pc_character_texture_pages.rs"]
pub mod pc_character_texture_pages;

/// Share the verified image across all loaders. A change on disk cannot
/// silently switch revisions between the catalog, collision and HUD.
#[cfg(feature = "owner-data")]
pub fn installed_image(root: &std::path::Path) -> Result<std::borrow::Cow<'static, [u8]>, String> {
    crate::pc_local_catalog::installed_image(root).map(std::borrow::Cow::Borrowed)
}



fn be32(bytes: &[u8], at: usize) -> Result<usize, String> {
    let end = at.checked_add(4).ok_or("offset overflow")?;
    Ok(u32::from_be_bytes(bytes.get(at..end).ok_or("short WAD")?.try_into().unwrap()) as usize)
}

fn le32(bytes: &[u8], at: usize) -> Result<usize, String> {
    let end = at.checked_add(4).ok_or("offset overflow")?;
    Ok(u32::from_le_bytes(bytes.get(at..end).ok_or("short MOD")?.try_into().unwrap()) as usize)
}

fn le16(bytes: &[u8], at: usize) -> Result<u16, String> {
    let end = at.checked_add(2).ok_or("offset overflow")?;
    Ok(u16::from_le_bytes(
        bytes.get(at..end).ok_or("short MOD")?.try_into().unwrap(),
    ))
}

pub fn record<'a>(wad: &'a [u8], wanted: &str) -> Result<&'a [u8], String> {
    let (region, size) = record_region(wad, wanted)?;
    Ok(&region[..size])
}

/// Return the named record's start through the end of its containing WAD,
/// plus the record's declared byte length. PC ADT angle streams can read
/// beyond a clip and, for the last clip, beyond the ADT record itself.
pub fn record_region<'a>(wad: &'a [u8], wanted: &str) -> Result<(&'a [u8], usize), String> {
    let count = be32(wad, 0)?;
    let table_end = count
        .checked_mul(20)
        .and_then(|n| n.checked_add(4))
        .ok_or("WAD table overflow")?;
    if count > 10_000 || table_end > wad.len() {
        return Err("invalid WAD table".into());
    }
    for i in 0..count {
        let at = 4 + 20 * i;
        let name_bytes = &wad[at..at + 12];
        let name_end = name_bytes.iter().position(|&b| b == 0).unwrap_or(12);
        let size = be32(wad, at + 12)?;
        let start = be32(wad, at + 16)?;
        let end = start.checked_add(size).ok_or("record overflow")?;
        if start < table_end || end > wad.len() {
            return Err(format!("invalid WAD record {i}"));
        }
        if name_bytes[..name_end].eq_ignore_ascii_case(wanted.as_bytes()) {
            return Ok((&wad[start..], size));
        }
    }
    Err(format!("record {wanted} missing"))
}

pub struct Model {
    pub vertices: Vec<[i16; 3]>,
    pub triangles: Vec<[usize; 3]>,
    pub surfaces: Vec<CharacterSurface>,
    pub lines: usize,
}

pub struct CharacterSurface {
    pub texture: usize,
    pub orientation: u8,
    pub corners: [u8; 3],
}

pub struct CharacterModel {
    pub model: Model,
    pub surfaces: Vec<CharacterSurface>,
    pub joints: Vec<CharacterJoint>,
}

/// 00427180 transforms each contiguous ACH range with one rigid matrix.
/// Empty ranges still correspond to commands in the original hierarchy.
pub struct CharacterJoint {
    pub vertices: std::ops::Range<usize>,
    pub parent: Option<usize>,
    /// The command's output selector. In particular 1 applies the extra
    /// head turn, and 2 and 3 write the two held-model transforms.
    pub output: usize,
}

pub struct AnimationFrame {
    pub root: [i32; 3],
    pub events: u16,
    pub angles: Vec<[i16; 3]>,
}

pub struct AnimationClip {
    pub name: String,
    /// FUN_004488c0 reads at first payload -4 and first payload +4.
    pub selection_preload: [i32; 2],
    pub frames: Vec<AnimationFrame>,
}

/// PC HAWK.ADT frame payloads use the sparse angle bitstream decoded by
/// FFORCE.EXE FUN_004488f0. The high half of each frame table entry carries
/// event flags; its low half points to the payload. All 3,686 Hawk frames
/// match that function's root words, event bits, and pose words.
pub fn animation_clips(bytes: &[u8], bone_count: usize) -> Result<Vec<AnimationClip>, String> {
    animation_clips_region(bytes, bytes.len(), bone_count)
}

/// Decode ADT clips from their original contiguous resource region. Clip
/// headers stop at `record_len`, while frame angle reads may enter the WAD
/// bytes following that record, as PC `004488f0` permits.
pub fn animation_clips_region(
    bytes: &[u8],
    record_len: usize,
    bone_count: usize,
) -> Result<Vec<AnimationClip>, String> {
    if bone_count == 0 || bone_count > 64 {
        return Err("unsupported ADT bone count".into());
    }
    if record_len > bytes.len() {
        return Err("ADT record exceeds supplied resource region".into());
    }
    let mut clips = Vec::new();
    let mut start = 0;
    while start + 16 <= record_len {
        let name_bytes = &bytes[start..start + 8];
        let name_end = name_bytes.iter().position(|byte| *byte == 0).unwrap_or(8);
        let name = std::str::from_utf8(&name_bytes[..name_end])
            .map_err(|_| "non-ASCII ADT clip name")?
            .to_string();
        let length = le32(bytes, start + 8)?;
        let frame_count = le32(bytes, start + 12)?;
        let end = start
            .checked_add(8 + length)
            .ok_or("ADT clip length overflow")?;
        if length < 8 + frame_count * 4 || frame_count == 0 || end > record_len {
            return Err(format!("invalid ADT clip {name}"));
        }
        let first_header = le32(bytes, start + 16)? as u32;
        let first_payload = start + 16 + (first_header & 0xffff) as usize;
        let before_payload = first_payload
            .checked_sub(4)
            .ok_or_else(|| format!("ADT clip {name} has invalid first payload"))?;
        if first_payload + 8 > end || before_payload < start + 16 {
            return Err(format!("ADT clip {name} has invalid selection preload"));
        }
        let selection_preload = [
            le32(bytes, before_payload)? as u32 as i32,
            le32(bytes, first_payload + 4)? as u32 as i32,
        ];
        let mut angles = vec![[0i16; 3]; bone_count];
        let mut frames = Vec::with_capacity(frame_count);
        for frame in 0..frame_count {
            let header = le32(bytes, start + 16 + frame * 4)? as u32;
            let data = start + 16 + (header & 0xffff) as usize;
            let frame_end = if frame + 1 < frame_count {
                let next = le32(bytes, start + 16 + (frame + 1) * 4)? as u32;
                start + 16 + (next & 0xffff) as usize
            } else {
                end
            };
            if frame_end > end || data + 13 > frame_end {
                return Err(format!("ADT clip {name} frame {frame} overruns data"));
            }
            let root = [0, 1, 2].map(|axis| le32(bytes, data + axis * 4).unwrap() as u32 as i32);
            let flags_start = data + 13;
            // PC 004488f0 interprets payload +0x0c as a signed byte when
            // locating angle values. Some SUIT.ADT clips use negative offsets
            // that place those values inside the preceding root words.
            let value_displacement = bytes[data + 12] as i8 as isize;
            let mut values = flags_start
                .checked_add_signed(value_displacement)
                .ok_or_else(|| format!("ADT clip {name} frame {frame} has invalid angle offset"))?;
            if values >= bytes.len() {
                return Err(format!(
                    "ADT clip {name} frame {frame} has invalid angle offset"
                ));
            }
            let mut bit = 0;
            let mut next_bit = || -> Result<bool, String> {
                if flags_start + bit / 8 >= bytes.len() {
                    return Err(format!("ADT clip {name} frame {frame} has short bitset"));
                }
                let value = (bytes[flags_start + bit / 8] >> (bit & 7)) & 1 != 0;
                bit += 1;
                Ok(value)
            };
            for bone in &mut angles {
                for angle in bone {
                    if next_bit()? {
                        if frame == 0 {
                            if values + 2 > bytes.len() {
                                return Err(format!(
                                    "ADT clip {name} frame {frame} has short angle"
                                ));
                            }
                            *angle = le16(bytes, values)? as i16;
                            values += 2;
                        } else {
                            let wide = next_bit()?;
                            let width = if wide { 2 } else { 1 };
                            if values + width > bytes.len() {
                                return Err(format!(
                                    "ADT clip {name} frame {frame} has short delta"
                                ));
                            }
                            let delta = if wide {
                                le16(bytes, values)? as i16 as i32
                            } else {
                                bytes[values] as i8 as i32
                            };
                            values += width;
                            *angle = (((*angle as i32 + delta * 2) as u16) & 0x0ffe) as i16;
                        }
                    } else if frame == 0 {
                        *angle = 0;
                    }
                }
            }
            frames.push(AnimationFrame {
                root,
                events: (header >> 16) as u16,
                angles: angles.clone(),
            });
        }
        clips.push(AnimationClip {
            name,
            selection_preload,
            frames,
        });
        start = end;
    }
    if start < record_len && bytes[start..record_len].iter().any(|byte| *byte != 0) {
        return Err("unexpected ADT trailing bytes".into());
    }
    Ok(clips)
}

#[derive(Clone, Copy)]
struct JointTransform {
    rotation: [[f64; 3]; 3],
    translation: [f64; 3],
}

impl JointTransform {
    fn identity() -> Self {
        Self {
            rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [0.0; 3],
        }
    }

    fn rotate_vector(&self, point: [f64; 3]) -> [f64; 3] {
        self.rotation.map(|row| {
            row.iter()
                .zip(point)
                .map(|(component, value)| component * value)
                .sum()
        })
    }

    fn translate(&mut self, point: [f64; 3]) {
        let rotated = self.rotate_vector(point);
        for (axis, value) in rotated.iter().enumerate() {
            self.translation[axis] += value;
        }
    }

    fn rotate(&mut self, angles: [u32; 3]) {
        // Legacy viewer approximation. This path has not been checked against
        // the PC executable; pc_pose_joints.rs is the verified pose math.
        for (axis, angle) in angles.iter().copied().enumerate() {
            if angle == 0 {
                continue;
            }
            let radians = (angle & 4095) as f64 * std::f64::consts::TAU / 4096.0;
            let (s, c) = radians.sin_cos();
            let next = match axis {
                0 => [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
                1 => [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
                _ => [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
            };
            let old = self.rotation;
            for row in 0..3 {
                for col in 0..3 {
                    self.rotation[row][col] = (0..3).map(|k| old[row][k] * next[k][col]).sum();
                }
            }
        }
    }

    fn transform(&self, point: [f64; 3]) -> [f64; 3] {
        let mut point = self.rotate_vector(point);
        for (axis, value) in point.iter_mut().enumerate() {
            *value += self.translation[axis];
        }
        point
    }
}

fn pose_character_vertices(
    bytes: &[u8],
    vertices: &mut [[i16; 3]],
    bone_angles: Option<&[[i16; 3]]>,
) -> Result<Vec<CharacterJoint>, String> {
    let joint_count = le32(bytes, 32)?;
    if joint_count == 0 || joint_count > 64 {
        return Err("unsupported ACH joint count".into());
    }
    let counts_start = 36usize;
    let mut cursor = counts_start + joint_count * 4;
    let vertex_start = le32(bytes, 4)?;
    if cursor > vertex_start {
        return Err("ACH joint table overlaps vertices".into());
    }
    let counts = (0..joint_count)
        .map(|i| le32(bytes, counts_start + 4 * i))
        .collect::<Result<Vec<_>, _>>()?;
    if counts.iter().sum::<usize>() > vertices.len() {
        return Err("ACH joint vertex counts exceed vertex count".into());
    }
    let mut joint = JointTransform::identity();
    if let Some(angles) = bone_angles {
        if angles.len() <= joint_count {
            return Err("ACH pose has too few bone angles".into());
        }
        joint.rotate(angles[0].map(|angle| angle as u16 as u32));
    }
    let mut stack = Vec::new();
    let mut parent = None;
    let mut first_vertex = 0;
    let mut group = 0;
    let mut joints = Vec::with_capacity(joint_count);
    while cursor < vertex_start {
        let command = le32(bytes, cursor)?;
        cursor += 4;
        match command {
            0 => break,
            1 => stack.push((joint, parent)),
            2 => (joint, parent) = stack.pop().ok_or("ACH joint stack underflow")?,
            _ => {
                if group >= joint_count || cursor + 44 > vertex_start {
                    return Err("ACH joint stream overrun".into());
                }
                let coordinate = (0..3)
                    .map(|axis| {
                        le32(bytes, cursor + 4 + 4 * axis).map(|v| v as u32 as i32 as f64 / 65536.0)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                joint.translate([coordinate[0], coordinate[1], coordinate[2]]);
                let angles = [
                    le32(bytes, cursor + 16)? as u32,
                    le32(bytes, cursor + 20)? as u32,
                    le32(bytes, cursor + 24)? as u32,
                ];
                joint.rotate(angles);
                // The pose stream also names a bone. Zero joint angles give
                // the file's bind pose; ADT animation can supply them later.
                let bone = le32(bytes, cursor + 28)?;
                if let Some(angles) = bone_angles {
                    let angles = angles.get(bone).ok_or("ACH pose bone out of range")?;
                    joint.rotate(angles.map(|angle| angle as u16 as u32));
                }
                let range = first_vertex..first_vertex + counts[group];
                joints.push(CharacterJoint {
                    vertices: range.clone(),
                    parent,
                    output: le32(bytes, cursor)?,
                });
                parent = Some(group);
                for vertex in &mut vertices[range] {
                    let original = [vertex[0] as f64, -vertex[1] as f64, vertex[2] as f64];
                    let posed = joint.transform(original);
                    let converted = [posed[0], -posed[1], posed[2]];
                    *vertex = converted
                        .map(|value| value.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16);
                }
                first_vertex += counts[group];
                group += 1;
                joint.rotate([
                    le32(bytes, cursor + 32)? as u32,
                    le32(bytes, cursor + 36)? as u32,
                    le32(bytes, cursor + 40)? as u32,
                ]);
                cursor += 44;
            }
        }
    }
    if group != joint_count || cursor != vertex_start || !stack.is_empty() {
        return Err("ACH joint stream did not close cleanly".into());
    }
    Ok(joints)
}

pub fn pose_character_model(
    model: &mut CharacterModel,
    bytes: &[u8],
    bone_angles: &[[i16; 3]],
) -> Result<(), String> {
    let vertex_start = le32(bytes, 4)?;
    if model.model.vertices.len() != le32(bytes, 8)? {
        return Err("ACH pose vertex count disagrees".into());
    }
    for (index, vertex) in model.model.vertices.iter_mut().enumerate() {
        let at = vertex_start + 8 * index;
        *vertex = [
            le16(bytes, at)? as i16,
            -(le16(bytes, at + 6)? as i16),
            le16(bytes, at + 4)? as i16,
        ];
    }
    model.joints = pose_character_vertices(bytes, &mut model.model.vertices, Some(bone_angles))?;
    Ok(())
}

pub fn model(bytes: &[u8]) -> Result<Model, String> {
    if bytes.len() < 20 || le32(bytes, 4)? != 16 {
        return Err("unsupported MOD header".into());
    }
    let vertex_count = le32(bytes, 8)?;
    let face_count = le32(bytes, 16)?;
    let vertex_bytes = vertex_count.checked_mul(8).ok_or("vertex count overflow")?;
    let face_bytes = face_count.checked_mul(12).ok_or("face count overflow")?;
    let expected = 20usize
        .checked_add(vertex_bytes)
        .and_then(|n| n.checked_add(face_bytes))
        .ok_or("MOD size overflow")?;
    if le32(bytes, 12)? != 16 + vertex_bytes || bytes.len() != expected {
        return Err("MOD section lengths disagree".into());
    }
    let mut vertices = Vec::with_capacity(vertex_count);
    for i in 0..vertex_count {
        let at = 20 + i * 8;
        let xyz = [
            (le16(bytes, at)? as i16) >> 1,
            (le16(bytes, at + 2)? as i16) >> 1,
            (le16(bytes, at + 4)? as i16) >> 1,
        ];
        if le16(bytes, at + 6)? != 0 {
            return Err(format!("vertex {i} has unknown extra field"));
        }
        vertices.push(xyz);
    }
    let mut triangles = Vec::new();
    let mut surfaces = Vec::new();
    let mut lines = 0;
    for i in 0..face_count {
        let at = 20 + vertex_bytes + 12 * i;
        let raw = [
            le16(bytes, at)?,
            le16(bytes, at + 2)?,
            le16(bytes, at + 4)?,
            le16(bytes, at + 6)?,
        ];
        let mut indices = [0usize; 4];
        for (j, value) in raw.iter().enumerate() {
            if *value == u16::MAX && j >= 2 {
                continue;
            }
            let index = (*value as usize) / 4;
            if value % 4 != 0 || index >= vertex_count {
                return Err(format!("face {i} has invalid vertex reference"));
            }
            indices[j] = index;
        }
        let orientation = le16(bytes, at + 8)? as u8;
        let descriptor = le16(bytes, at + 10)? as usize;
        if descriptor % 12 != 0 {
            return Err(format!("face {i} has unaligned texture descriptor"));
        }
        let texture = descriptor / 12;
        if raw[2] == u16::MAX && raw[3] == u16::MAX {
            lines += 1;
            continue;
        }
        if raw[2] == u16::MAX || raw[3] == u16::MAX {
            return Err(format!("face {i} has partial sentinel"));
        }
        // PC FUN_00425c00 draws (a,b,c) and (a,c,d). Face bit 1
        // selects a UV descriptor in FUN_00443580; it does not reorder vertices.
        for packet_corners in [[0, 1, 2], [0, 2, 3]] {
            let vertices = packet_corners.map(|corner| indices[corner]);
            if vertices[0] != vertices[1]
                && vertices[1] != vertices[2]
                && vertices[0] != vertices[2]
            {
                triangles.push(vertices);
                surfaces.push(CharacterSurface {
                    texture,
                    orientation,
                    corners: packet_corners.map(|corner| corner as u8),
                });
            }
        }
    }
    Ok(Model {
        vertices,
        triangles,
        surfaces,
        lines,
    })
}

/// Decode the static character shape stored in a PC ACH record.
/// Animation and bone transforms live elsewhere and are not applied here.
pub fn character(bytes: &[u8]) -> Result<CharacterModel, String> {
    if bytes.len() < 28 {
        return Err("short ACH".into());
    }
    let vertex_start = le32(bytes, 4)?;
    let vertex_count = le32(bytes, 8)?;
    let face_start = le32(bytes, 12)?;
    let face_count = le32(bytes, 16)?;
    let end = le32(bytes, 20)?;
    if vertex_start < 28
        || vertex_start.checked_add(vertex_count.saturating_mul(8)) != Some(face_start)
        || face_start.checked_add(face_count.saturating_mul(12)) != Some(end)
        || end.checked_add(4) != Some(bytes.len())
    {
        return Err("ACH section lengths disagree".into());
    }
    let mut vertices = Vec::with_capacity(vertex_count);
    for i in 0..vertex_count {
        let at = vertex_start + 8 * i;
        if le16(bytes, at + 2)? != 0 {
            return Err(format!("ACH vertex {i} has unknown second field"));
        }
        let y = (le16(bytes, at + 6)? as i16)
            .checked_neg()
            .ok_or("ACH character height overflow")?;
        vertices.push([le16(bytes, at)? as i16, y, le16(bytes, at + 4)? as i16]);
    }
    let joints = pose_character_vertices(bytes, &mut vertices, None)?;
    let faces = pc_character_materials::faces(bytes)?;
    if faces.len() != face_count {
        return Err("ACH face count disagrees with PC material parser".into());
    }
    // ZENG.ACH declares 397 vertices but its 33 joint groups cover 391.
    // All six trailing vertices are unreferenced by its face table. Keep the
    // source header count, but reject any face that would need an unskinned
    // vertex instead of silently drawing it at an arbitrary pose.
    let weighted_vertices = (0..le32(bytes, 32)?)
        .map(|joint| le32(bytes, 36 + joint * 4))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .sum::<usize>();
    if faces.iter().any(|face| face.vertices.iter().any(|&vertex| usize::from(vertex) >= weighted_vertices)) {
        return Err("ACH face refers to a vertex outside joint groups".into());
    }
    let mut triangles = Vec::with_capacity(face_count * 2);
    let mut surfaces = Vec::with_capacity(face_count * 2);
    for face in faces {
        let indices = face.vertices.map(usize::from);
        for packet_corners in [[0, 1, 2], [0, 2, 3]] {
            let vertices = packet_corners.map(|corner| indices[corner]);
            if vertices[0] != vertices[1]
                && vertices[1] != vertices[2]
                && vertices[0] != vertices[2]
            {
                triangles.push(vertices);
                surfaces.push(CharacterSurface {
                    texture: face.texture_ordinal as usize,
                    orientation: face.flags as u8,
                    corners: packet_corners.map(|corner| corner as u8),
                });
            }
        }
    }
    Ok(CharacterModel {
        joints,
        model: Model {
            vertices,
            triangles,
            surfaces: Vec::new(),
            lines: 0,
        },
        surfaces,
    })
}

pub fn triangle_positions(model: &Model, subdivisions: u8) -> Vec<[f32; 3]> {
    fn midpoint(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            (a[0] + b[0]) * 0.5,
            (a[1] + b[1]) * 0.5,
            (a[2] + b[2]) * 0.5,
        ]
    }
    fn emit(out: &mut Vec<[f32; 3]>, a: [f32; 3], b: [f32; 3], c: [f32; 3], depth: u8) {
        if depth == 0 {
            out.extend_from_slice(&[a, b, c]);
            return;
        }
        let ab = midpoint(a, b);
        let bc = midpoint(b, c);
        let ca = midpoint(c, a);
        emit(out, a, ab, ca, depth - 1);
        emit(out, ab, b, bc, depth - 1);
        emit(out, ca, bc, c, depth - 1);
        emit(out, ab, bc, ca, depth - 1);
    }
    let factor = 4usize.pow(subdivisions as u32);
    let mut out = Vec::with_capacity(
        model
            .triangles
            .len()
            .saturating_mul(factor)
            .saturating_mul(3),
    );
    for [ia, ib, ic] in &model.triangles {
        let a = model.vertices[*ia].map(|n| n as f32);
        let b = model.vertices[*ib].map(|n| n as f32);
        let c = model.vertices[*ic].map(|n| n as f32);
        emit(&mut out, a, b, c, subdivisions);
    }
    out
}

pub struct RgbaSheet {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// The PC's mode-2 00428f60 upload and RGB565 surface resolve. Source PDT
/// words store red in bits 0..4 and blue in bits 10..14.
pub fn pc_rgb555_rgba(value: u16) -> [u8; 4] {
    let five = |channel: u16| ((u32::from(channel) * 255 + 15) / 31) as u8;
    let green = |channel: u16| ((u32::from(channel) * 510 + 31) / 63) as u8;
    [
        five(value & 31),
        green((value >> 5) & 31),
        five(if value == 0x8000 {
            1
        } else {
            (value >> 10) & 31
        }),
        255,
    ]
}

pub fn stage_backdrop(bytes: &[u8]) -> Result<RgbaSheet, String> {
    if bytes.len() != 64 + 256 * 256 * 2
        || le16(bytes, 0)? != 256
        || le16(bytes, 2)? != 128
        || le16(bytes, 4)? != 512
    {
        return Err("unsupported stage backdrop PDT".into());
    }
    let mut pixels = Vec::with_capacity(256 * 256 * 4);
    for at in (64..bytes.len()).step_by(2) {
        let value = le16(bytes, at)?;
        pixels.extend_from_slice(&pc_rgb555_rgba(value));
    }
    Ok(RgbaSheet {
        width: 256,
        height: 256,
        pixels,
    })
}

/// Expand the first stage's paletted 8x8 tile atlas and 64x64 map into one ground image.
pub fn stage_terrain(pbl: &[u8], mpd: &[u8]) -> Result<RgbaSheet, String> {
    const ATLAS: usize = 256;
    const TILE: usize = 32;
    const MAP: usize = 64;
    const SIDE: usize = MAP * TILE;
    if pbl.len() != 512 + ATLAS * ATLAS || mpd.len() < MAP * MAP * 2 {
        return Err("unsupported stage terrain PBL/MPD".into());
    }
    let mut pixels = vec![0u8; SIDE * SIDE * 4];
    let indices = &pbl[512..];
    for row in 0..MAP {
        for col in 0..MAP {
            let cell = le16(mpd, 2 * (row * MAP + col))?;
            // The PC copy at 00429c20 treats these as signed tile words.
            // Both point before the valid atlas; 0xfffd is used by Stage 63.
            // Leave them transparent in the standalone image rather than
            // sampling the PC's overlapping scratch buffer.
            if matches!(cell, 0xfffc | 0xfffd) {
                continue;
            }
            let tile = (cell >> 2) as usize;
            if tile >= 64 {
                return Err(format!("invalid terrain tile at {col},{row}"));
            }
            let orientation = cell & 3;
            let atlas_x = (tile & 7) * TILE;
            let atlas_y = (tile >> 3) * TILE;
            for y in 0..TILE {
                for x in 0..TILE {
                    // The four low-bit variants match the original descriptor order.
                    let sx = if orientation & 1 != 0 {
                        TILE - 1 - x
                    } else {
                        x
                    };
                    let sy = if orientation & 2 == 0 {
                        TILE - 1 - y
                    } else {
                        y
                    };
                    let palette_index = indices[(atlas_y + sy) * ATLAS + atlas_x + sx] as usize;
                    // 00429d40 overwrites PBL palette entry zero before expansion.
                    let color = if palette_index == 0 { 0 } else { le16(pbl, palette_index * 2)? };
                    let out = ((row * TILE + y) * SIDE + col * TILE + x) * 4;
                    pixels[out..out + 4].copy_from_slice(&pc_rgb555_rgba(color));
                    // 00428ad0 enables color keying; source word zero is a hole.
                    if color == 0 { pixels[out + 3] = 0; }
                }
            }
        }
    }
    Ok(RgbaSheet {
        width: SIDE as u32,
        height: SIDE as u32,
        pixels,
    })
}

/// Texture descriptors in stage MOD faces index records in STAGE11.PDT.
/// Eight-pixel entries only reserve descriptor slots; the painted entries
/// carry either 16x16 or 32x32 RGB555 pixels.
pub fn stage_texture_dimensions(bytes: &[u8]) -> Result<Vec<[u16; 2]>, String> {
    let mut at = 0;
    let mut dimensions = Vec::new();
    while at < bytes.len() {
        if at + 32 > bytes.len() {
            return Err("truncated stage PDT header".into());
        }
        let width = le16(bytes, at)?;
        let height = le16(bytes, at + 2)?;
        if bytes[at + 5] != 2 || !matches!((width, height), (8, 8) | (16, 16) | (32, 32)) {
            return Err("unsupported stage PDT texture dimensions".into());
        }
        let pixel_bytes = if width == 8 {
            0
        } else {
            2 * width as usize * height as usize
        };
        at += 32 + pixel_bytes;
        if at > bytes.len() {
            return Err("truncated stage PDT pixels".into());
        }
        dimensions.push([width, height]);
    }
    if dimensions.len() != 128 {
        return Err(format!(
            "expected 128 stage PDT records, got {}",
            dimensions.len()
        ));
    }
    Ok(dimensions)
}

pub fn stage_model_atlas(bytes: &[u8]) -> Result<RgbaSheet, String> {
    const TILE: usize = 32;
    const COLS: usize = 16;
    const ROWS: usize = 8;
    const WIDTH: usize = TILE * COLS;
    const HEIGHT: usize = TILE * ROWS;
    let mut pixels = vec![0u8; WIDTH * HEIGHT * 4];
    let mut at = 0;
    let mut ordinal = 0;
    while at < bytes.len() {
        if at + 32 > bytes.len() || ordinal >= COLS * ROWS {
            return Err("invalid stage model PDT record boundary".into());
        }
        let width = le16(bytes, at)? as usize;
        let height = le16(bytes, at + 2)? as usize;
        if bytes[at + 5] != 2 || !matches!((width, height), (8, 8) | (16, 16) | (32, 32)) {
            return Err("unsupported stage model PDT texture".into());
        }
        let data_bytes = if width == 8 { 0 } else { 2 * width * height };
        let next = at + 32 + data_bytes;
        if next > bytes.len() {
            return Err("truncated stage model PDT image".into());
        }
        if data_bytes != 0 {
            let dst_x = (ordinal % COLS) * TILE;
            let dst_y = (ordinal / COLS) * TILE;
            for y in 0..height {
                for x in 0..width {
                    let value = le16(bytes, at + 32 + 2 * (y * width + x))?;
                    let out = ((dst_y + y) * WIDTH + dst_x + x) * 4;
                    pixels[out..out + 4].copy_from_slice(&pc_rgb555_rgba(value));
                }
            }
        }
        at = next;
        ordinal += 1;
    }
    if ordinal != COLS * ROWS {
        return Err("stage model PDT descriptor count disagrees".into());
    }
    Ok(RgbaSheet {
        width: WIDTH as u32,
        height: HEIGHT as u32,
        pixels,
    })
}

/// The 14 PC texture pages, laid out in a 4x4 sheet for Bevy. Each source
/// ordinal owns two PC descriptors; the second reverses U. Header-only 8x8
/// records refer to the preceding image placement and upload no new pixels.
pub struct CharacterTextureAtlas {
    pub sheet: RgbaSheet,
    pub descriptors: Vec<pc_character_texture_pages::Descriptor>,
}

impl CharacterTextureAtlas {
    pub fn uv_corners(&self, ordinal: usize, reversed_u: bool) -> Result<[[f32; 2]; 4], String> {
        let index = ordinal
            .checked_mul(2)
            .and_then(|n| n.checked_add(usize::from(reversed_u)))
            .ok_or("character texture ordinal overflow")?;
        let descriptor = self
            .descriptors
            .get(index)
            .ok_or_else(|| format!("missing PC character texture descriptor {index}"))?;
        let [left, right, top, bottom] = descriptor.bounds;
        let page_x = f32::from(descriptor.page % 4);
        let page_y = f32::from(descriptor.page / 4);
        Ok([
            [(page_x + left) / 4.0, (page_y + top) / 4.0],
            [(page_x + right) / 4.0, (page_y + top) / 4.0],
            [(page_x + right) / 4.0, (page_y + bottom) / 4.0],
            [(page_x + left) / 4.0, (page_y + bottom) / 4.0],
        ])
    }
}

pub fn character_page_atlas(
    bytes: &[u8],
    expected_records: usize,
) -> Result<CharacterTextureAtlas, String> {
    const PAGE: usize = 256;
    const SHEET: usize = PAGE * 4;
    let mut pages = pc_character_texture_pages::TexturePages::default();
    pages.append_normal_group(bytes, false)?;
    if pages.descriptors.len() != expected_records * 2 {
        return Err(format!(
            "expected {expected_records} character PDT records, got {}",
            pages.descriptors.len() / 2
        ));
    }
    let mut pixels = vec![0u8; SHEET * SHEET * 4];
    let mut at = 0usize;
    for ordinal in 0..expected_records {
        let width = le16(bytes, at)? as usize;
        let height = le16(bytes, at + 2)? as usize;
        if bytes[at + 5] != 2 || !matches!((width, height), (8, 8) | (16, 16) | (32, 32)) {
            return Err(format!("unsupported character PDT image {ordinal}"));
        }
        let has_pixels = width > 8 || height > 8;
        if has_pixels {
            let descriptor = pages.descriptors[ordinal * 2];
            let x = ((descriptor.bounds[0] * PAGE as f32) as usize)
                .checked_sub(1)
                .ok_or("invalid PC texture U bound")?;
            let y = ((descriptor.bounds[2] * PAGE as f32) as usize)
                .checked_sub(1)
                .ok_or("invalid PC texture V bound")?;
            let page = usize::from(descriptor.page);
            let dst_x = (page % 4) * PAGE + x;
            let dst_y = (page / 4) * PAGE + y;
            if dst_x + width > SHEET || dst_y + height > SHEET {
                return Err("character PDT placement outside page sheet".into());
            }
            for row in 0..height {
                for col in 0..width {
                    let value = le16(bytes, at + 32 + 2 * (row * width + col))?;
                    let dst = ((dst_y + row) * SHEET + dst_x + col) * 4;
                    pixels[dst..dst + 4].copy_from_slice(&pc_rgb555_rgba(value));
                }
            }
        }
        at += 32 + if has_pixels { width * height * 2 } else { 0 };
    }
    if at != bytes.len() {
        return Err("character PDT record boundary disagrees".into());
    }
    Ok(CharacterTextureAtlas {
        sheet: RgbaSheet {
            width: SHEET as u32,
            height: SHEET as u32,
            pixels,
        },
        descriptors: pages.descriptors,
    })
}
