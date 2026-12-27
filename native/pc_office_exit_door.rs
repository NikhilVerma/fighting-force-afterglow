//!40E010: paired OFFDOOR leaves registered by411DC0 models89/8A.
pub trait World {
    fn exit_requested(&self) -> bool;
    fn left_heading(&self) -> i16;
    fn latch(&self) -> i16;
    fn set_latch(&mut self, value: i16);
    fn play(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String>;
    fn impact(&mut self, frames: i32);
    fn open_exit_gate(&mut self) -> Result<(), String>;
    fn set_headings(&mut self, left: i16, right: i16);
}
pub fn advance(w: &mut impl World) -> Result<(), String> {
    if !w.exit_requested() {
        w.set_latch(0);
        return Ok(());
    }
    let mut heading = i32::from(w.left_heading());
    if heading < 0x4000 {
        let mut step = (heading + 0x21) >> 4;
        if step > 0x30 && w.latch() == 0 {
            w.play(0x7d, 255, 0x1200)?;
            w.set_latch(1);
        }
        if step > 0x100 {
            step = 0x100
        }
        heading += step;
    }
    if heading > 0x4000 {
        w.play(0x14, 255, 0x1600)?;
        w.impact(8);
        heading = 0x4000;
        w.open_exit_gate()?;
    }
    let heading = heading as i16;
    w.set_headings(heading, heading.wrapping_neg());
    Ok(())
}
