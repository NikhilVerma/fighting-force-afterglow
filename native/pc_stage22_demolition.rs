//!Stage-index6 control in0043B770, and its two authored static emitters.
//!Mutable rows/pools remain borrowed from their actual scene/effect owners.
pub trait DemolitionHost {
    type Error;
    fn scene_count(&mut self) -> Result<usize, Self::Error>;
    fn model(&mut self, slot: usize) -> Result<i32, Self::Error>;
    fn position(&mut self, slot: usize) -> Result<[i32; 2], Self::Error>;
    fn sound(&mut self) -> Result<(), Self::Error>;
    fn feedback(&mut self) -> Result<(), Self::Error>;
    fn random_word(&mut self) -> Result<u32, Self::Error>;
    fn fragment(&mut self, model: i32, position: [i32; 3]) -> Result<(), Self::Error>;
    fn retire(&mut self, slot: usize) -> Result<(), Self::Error>;
}
pub fn advance<H: DemolitionHost>(
    frame: i32,
    stage_phase: i32,
    host: &mut H,
) -> Result<usize, H::Error> {
    if frame <= 60 || stage_phase == 0 || frame & 7 != 0 {
        return Ok(0);
    }
    let mut cursor = 0;
    let mut retired = 0;
    while cursor < host.scene_count()? {
        if matches!(host.model(cursor)?, 200 | 201) {
            host.sound()?;
            host.feedback()?;
            for _ in 0..4 {
                let [x, z] = host.position(cursor)?;
                let model = 0x386 + (host.random_word()? & 3) as i32;
                host.fragment(model, [x, 0, z])?;
            }
            host.retire(cursor)?;
            retired += 1;
            if retired > 4 {
                break;
            }
        }
        cursor += 1;
    }
    Ok(retired)
}

fn h(row: &[u8; 36], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}
fn d(row: &[u8; 36], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}
fn ph(row: &mut [u8; 36], at: usize, v: i16) {
    row[at..at + 2].copy_from_slice(&v.to_le_bytes())
}
fn pd(row: &mut [u8; 36], at: usize, v: i32) {
    row[at..at + 4].copy_from_slice(&v.to_le_bytes())
}
///0041CF80/0040A090 effects, with signed-short and dword wrap semantics.
pub fn tick_effect(row: &mut [u8; 36]) -> Result<bool, String> {
    match d(row, 0) {
        0x36a => {
            let age = h(row, 0x16).wrapping_add(1).min(55);
            ph(row, 0x16, age);
            for (at, v) in [(4, 0x10), (8, 0x12), (12, 0x14)] {
                pd(
                    row,
                    at,
                    d(row, at).wrapping_add(i32::from(h(row, v)).wrapping_mul(65536)),
                );
            }
            let retired = d(row, 8) > 0;
            if retired {
                pd(row, 8, 0);
                pd(row, 0, -1);
            }
            let v = h(row, 0x12).wrapping_add(1);
            ph(row, 0x12, v);
            Ok(retired)
        }
        0x370 => {
            let age = h(row, 0x16).wrapping_add(1);
            ph(row, 0x16, age);
            let retired = age > 31;
            if retired {
                pd(row, 0, -1);
            }
            Ok(retired)
        }
        model => Err(format!("not a Stage22 emitter effect{model:x}")),
    }
}
///41CC90 uses the same111-row pool as demolition fragments. Its sole RNG
///draw occurs only after successful allocation; source heading is a full word.
pub fn spawn_water(
    exe: &[u8],
    pool: &mut [[u8; 36]; 111],
    position: [i32; 3],
    heading: i16,
    mut random: impl FnMut() -> u32,
) -> Result<Option<usize>, String> {
    let Some(slot) = pool.iter().position(|row| d(row, 0) == -1) else {
        return Ok(None);
    };
    let row = &mut pool[slot];
    *row = [0; 36];
    pd(row, 0, 0x36a);
    for (i, p) in position.into_iter().enumerate() {
        pd(row, 4 + i * 4, p);
    }
    let word = random();
    let magnitude = 31 + (word & 3) as i32;
    let angle = (((word as i32) >> 6).wrapping_add(i32::from(heading)) >> 5) & 2047;
    let sine = crate::pc_collision_math::sin(exe, angle as usize)?;
    let cosine = crate::pc_collision_math::cos(exe, angle as usize)?;
    let pitch_sine = crate::pc_collision_math::sin(exe, 0x100)?;
    let pitch_cosine = crate::pc_collision_math::cos(exe, 0x100)?;
    let sx = (sine * magnitude >> 15) as i16;
    let sz = (-cosine * magnitude >> 15) as i16;
    ph(row, 0x10, (pitch_cosine * i32::from(sx) >> 15) as i16);
    ph(row, 0x12, (-(magnitude * pitch_sine) >> 15) as i16);
    ph(row, 0x14, (pitch_cosine * i32::from(sz) >> 15) as i16);
    Ok(Some(slot))
}
///40F090(model370) consumes no RNG and leaves all counters zero.
pub fn spawn_truck_smoke(pool: &mut [[u8; 36]; 111], position: [i32; 3]) -> Option<usize> {
    let slot = pool.iter().position(|row| d(row, 0) == -1)?;
    let row = &mut pool[slot];
    *row = [0; 36];
    pd(row, 0, 0x370);
    for (i, p) in position.into_iter().enumerate() {
        pd(row, 4 + i * 4, p);
    }
    Some(slot)
}

///41D400's immutable authored TRCKEXP smoke offsets/count. PC file addresses
///stay at this boundary; callers receive ordinary position vectors.
pub fn truck_smoke_points(exe: &[u8]) -> Result<Vec<[i32; 3]>, String> {
    fn word(exe: &[u8], va: u32) -> Result<i32, String> {
        let at = crate::pc_level_data::pe_offset(exe, va)?;
        Ok(i32::from_le_bytes(
            exe.get(at..at + 4)
                .ok_or("short truck smoke point table")?
                .try_into()
                .unwrap(),
        ))
    }
    let count = word(exe, 0x4677c4)?;
    if count <= 0 || count > 128 {
        return Err("invalid authored truck smoke point count".into());
    }
    (0..count as u32)
        .map(|i| {
            Ok([
                word(exe, 0x4676c8 + i * 12)?,
                word(exe, 0x4676cc + i * 12)?,
                word(exe, 0x4676d0 + i * 12)?,
            ])
        })
        .collect()
}
