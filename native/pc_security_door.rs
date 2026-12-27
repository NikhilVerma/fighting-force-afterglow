//! Security-door contact response, original PC function `0043F6B0` (callback 22).
//!
//! The native boundary validates non-null record, scene and contact arguments and
//! supplies their actual mutable owner through `DoorState`. Original record
//! offsets `+0x10/+0x0c` are the signed hit counter/callback gate; scene offsets
//! `+0/+4/+8/+0x0c/+0x16/+0x1a` are model/XYZ/impact/smoke state. No raw layout
//! or address is needed by gameplay callers. This is distinct from `0043CD50`:
//! it does not clear the script lock and uses a different destruction sequence.

/// Borrowed canonical state, not a detached copy awaiting a later commit.
/// Mutations happen before the next runtime service, as in the original.
pub trait DoorState {
    fn position(&self) -> [i32; 3];
    fn set_impact_timer(&mut self, frames: i16);
    /// Signed 16-bit wrapping subtraction, returning the new counter.
    fn decrement_counter(&mut self) -> i16;
    fn set_counter(&mut self, counter: i16);
    fn set_gate(&mut self, gate: i16);
    fn set_model(&mut self, model: i32);
    fn set_smoke_timer(&mut self, frames: i16);
}

/// Services execute synchronously. In particular, fragment/part allocators must
/// complete their allocation-dependent random draws before the next caller draw.
pub trait Runtime {
    type Error;
    fn impact(&mut self, model: i32, point: [i32; 3]) -> Result<(), Self::Error>;
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), Self::Error>;
    /// Scan actual initialized scene rows in order; change only the first model
    /// 0x15c to 0x15d, if present. Return whether a row changed.
    fn advance_first_fuel(&mut self) -> Result<bool, Self::Error>;
    fn feedback(&mut self, frames: i32, shake: i32) -> Result<(), Self::Error>;
    fn random_word(&mut self) -> Result<u32, Self::Error>;
    /// Original 0040F2B0, including its own allocation and conditional RNG.
    fn fragment(&mut self, model: i32, point: [i32; 3], heading: i16) -> Result<(), Self::Error>;
    /// Original 00431310, with its fifth argument supplied as heading.
    fn part(&mut self, model: i32, point: [i32; 3], heading: i16) -> Result<(), Self::Error>;
}

/// A valid source callback always returns 2, including a non-destructive hit.
/// Null original arguments return 0 and must be rejected at the native boundary.
pub fn hit<D: DoorState, R: Runtime>(
    door: &mut D,
    point: [i32; 3],
    credit: Option<&mut i16>,
    runtime: &mut R,
) -> Result<i32, R::Error> {
    door.set_impact_timer(8);
    runtime.impact(0x361, point)?;
    runtime.sound(0x76, 0xff, 0x1800)?;
    if door.decrement_counter() >= 0 {
        return Ok(2);
    }

    if let Some(credit) = credit {
        *credit = credit.wrapping_add(1);
    }
    door.set_counter(0);
    door.set_gate(0);
    door.set_model(0x37);
    door.set_impact_timer(0);
    door.set_smoke_timer(0);
    runtime.advance_first_fuel()?;
    runtime.sound(0x13, 0xff, 0x1800)?;
    runtime.feedback(8, 4)?;

    for _ in 0..12 {
        // 43F795/43F7AD/43F7BF: three unconditional caller draws. The
        // decompiler incorrectly assigns arguments to these RNG calls because
        // the following fragment's arguments are pushed between them.
        let lateral = ((runtime.random_word()? & 0x1ff) as i32 - 0x100).wrapping_shl(16);
        let z = door.position()[2].wrapping_add(lateral);
        let y = -((runtime.random_word()? & 0x7f) as i32).wrapping_shl(16);
        let x = door.position()[0];
        let model = 0x38a + (runtime.random_word()? & 3) as i32;
        runtime.fragment(model, [x, y, z], 0x200)?;
    }

    // Nine source 00431310 calls, row-major top-to-bottom and +Z to -Z.
    // Every invocation remains synchronous; no deferred effect queue here.
    let heights = [-0x0190_0000, -0x00f0_0000, -0x0050_0000];
    let depths = [0x0100_0000, 0, -0x0100_0000];
    let mut model = 0x15e;
    for y in heights {
        for depth in depths {
            let [x, _, z] = door.position();
            runtime.part(model, [x, y, z.wrapping_add(depth)], 0)?;
            model += 1;
        }
    }
    Ok(2)
}
