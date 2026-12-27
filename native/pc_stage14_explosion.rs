//!43B770 stage-index3, followed by449A50. Timer entry belongs to43B770's caller.
pub trait World {
    fn phase(&self) -> i32;
    fn crossed(&mut self, z: i32) -> Result<bool, String>;
    fn play(&mut self, sample: i32, volume: i32, pitch: i32) -> Result<(), String>;
    fn set_phase(&mut self, phase: i32);
    fn blast(&mut self, model: i32, point: [i32; 3]) -> Result<(), String>;
    fn impact(&mut self, frames: i32, shake: i32);
    fn random_word(&mut self) -> u32;
    fn fragment(&mut self, model: i32, point: [i32; 3], heading: i16) -> Result<(), String>;
    fn unlock_script(&mut self);
}
pub fn advance(w: &mut impl World) -> Result<(), String> {
    if w.phase() == 1 && w.crossed(0x200000)? {
        w.play(0x13, 255, 0x1800)?;
        w.play(0xc9, 255, 0x1800)?;
        w.set_phase(2);
        for x in [-0x3000000, 0x3000000] {
            for y in [-0x1800000, -0x1000000, -0x800000] {
                w.blast(0x37d, [x, y, 0x3c00000])?;
            }
            w.blast(0x25b, [x, 0, 0x3c00000])?;
        }
        w.impact(16, 4);
        w.play(0x13, 192, 0x1300)?;
        for (x, heading) in [(-0x3000000, 0x600), (0x3000000, 0x200)] {
            for _ in 0..16 {
                let y = -((w.random_word() & 255) as i32).wrapping_shl(16);
                let model = 0x386 + (w.random_word() & 3) as i32;
                //The five allocator draws happen immediately before the next
                //caller selector, and only when a real effect slot is free.
                w.fragment(model, [x, y, 0x3c00000], heading)?;
            }
        }
        w.play(0x13, 128, 0xe00)?;
        w.unlock_script();
    }
    Ok(())
}
