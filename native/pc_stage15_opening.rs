//!43B480 Stage15 opening destruction and later intermittent debris.
//!Caller owns the43B770 countdown; unconsumed C61F64 return storage is omitted.
pub trait World {
    fn tick(&self) -> i32;
    fn play(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String>;
    fn impact(&mut self, frames: i32, shake: i32);
    fn open_scene(&mut self) -> Result<(), String>;
    fn random_word(&mut self) -> u32;
    ///Some is431310's explicit heading; None is431160's current camera heading.
    fn item(&mut self, model: i32, point: [i32; 3], heading: Option<i16>) -> Result<(), String>;
    fn dust(&mut self, point: [i32; 3], heading: i16) -> Result<(), String>;
}
fn sample_model(w: &mut impl World) -> i32 {
    (w.random_word() as i32) % 3 + 0x2a3
}
pub fn advance(w: &mut impl World) -> Result<(), String> {
    if w.tick() == 210 {
        w.play(0x83, 255, 0x1800)?;
        w.impact(16, 4);
        w.play(0x13, 255, 0x1800)?;
        w.play(0x80, 255, 0x1900)?;
        w.open_scene()?;
        for y in [-168i32, -504, -840] {
            for x in [
                -0x2800000, -0x1800000, -0x800000, 0x800000, 0x1800000, 0x2800000,
            ] {
                let m = 0x2a7 + (w.random_word() & 3) as i32;
                w.item(m, [x, y.wrapping_shl(16), 0xdc80000], Some(0))?;
            }
        }
        for _ in 0..96 {
            let a = (w.random_word() & 63) as i32 - 96;
            let x = a + (w.random_word() & 127) as i32;
            let a = w.random_word() & 255;
            let y = -((a + (w.random_word() & 511)) as i32).wrapping_shl(16);
            w.dust([x.wrapping_shl(19), y, 0xdc80000], (x & 2047) as i16)?;
        }
        for _ in 0..16 {
            let z = ((w.random_word() & 15) as i32 + 384).wrapping_shl(19);
            let x = ((w.random_word() & 31) as i32 - 16).wrapping_shl(19);
            let m = sample_model(w);
            w.item(m, [x, -0x800000, z], None)?;
        }
        for _ in 0..16 {
            let a = (w.random_word() & 63) as i32 - 96;
            let x = a + (w.random_word() & 127) as i32;
            let y = -((w.random_word() & 511) as i32).wrapping_shl(16);
            let m = sample_model(w);
            w.item(m, [x.wrapping_shl(19), y, 0x8000000], None)?;
        }
    }
    if w.tick() != 210 && w.tick() > 209 && w.random_word() & 31 == 0 {
        let y = -((w.random_word() & 511) as i32).wrapping_shl(16);
        let a = (w.random_word() & 63) as i32 - 96;
        let x = a + (w.random_word() & 127) as i32;
        let m = sample_model(w);
        w.item(m, [x.wrapping_shl(19), y, 0x8000000], None)?;
        let pitch = (w.random_word() & 511) as i32 + 0x1700;
        let sample = 0x81 + (w.random_word() & 1) as i32;
        w.play(sample, 255, pitch)?;
    }
    Ok(())
}
///Actual40EF50 at the PC111-row allocator boundary. No draw on exhaustion.
pub fn spawn_dust(
    pool: &mut [[u8; 36]; 111],
    point: [i32; 3],
    heading: i16,
    mut random: impl FnMut() -> u32,
) -> Option<usize> {
    let slot = pool
        .iter()
        .position(|r| i32::from_le_bytes(r[..4].try_into().unwrap()) == -1)?;
    let row = &mut pool[slot];
    *row = [0; 36];
    row[..4].copy_from_slice(&7i32.to_le_bytes());
    for (at, v) in [(4, point[0]), (8, point[1]), (12, point[2])] {
        row[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    row[16..18].copy_from_slice(&heading.to_le_bytes());
    let life = (((random() & 31) + 16) as i16) >> 1;
    row[32..34].copy_from_slice(&life.to_le_bytes());
    let speed = (((random() & 31) + 64) as i16) >> 1;
    row[24..26].copy_from_slice(&speed.to_le_bytes());
    Some(slot)
}

///407CD0 cue. Invoke at the actual camera phase AFTER the item pass.
pub fn camera_cue(tick: u64, mut random: impl FnMut() -> u32) -> Option<[i32; 3]> {
    (tick == 150).then(|| [0xd0, 255, (random() & 255) as i32 + 0x1600])
}
