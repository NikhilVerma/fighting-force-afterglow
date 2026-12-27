//! Actor-owned BLAST2:0040a0d0. Record mutation precedes object scans,
//! even on retirement; callbacks may immediately reuse the freed pool slot.
use crate::pc_collision_math;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlastStep {
    pub owner: i16,
    pub age: i16,
    pub retired: bool,
    pub radius_x: i32,
    pub radius_z: i32,
}

pub trait Host {
    /// Current actor+28/+30, reread between source callbacks.
    fn owner_center(&mut self, owner: i16) -> Result<[i32; 2], String>;
    /// Reread effect+1c after the first callback. A retired slot can be
    /// reallocated by that callback, changing the following call's owner.
    fn current_record_owner(&mut self) -> Result<i16, String>;
    ///004391c0 with the real owner's +52 mask and callback context.
    fn scan_object(&mut self, owner: i16, point: [i32; 3]) -> Result<i32, String>;
}

pub fn prepare(exe: &[u8], row: &mut [u8; 36]) -> Result<BlastStep, String> {
    if i32::from_le_bytes(row[..4].try_into().unwrap()) != 0x25c {
        return Err("owned blast requires BLAST2 record".into());
    }
    let owner = i16::from_le_bytes(row[0x1c..0x1e].try_into().unwrap());
    let age = i16::from_le_bytes(row[0x16..0x18].try_into().unwrap()).wrapping_add(1);
    row[0x16..0x18].copy_from_slice(&age.to_le_bytes());
    let retired = age > 15;
    if retired { row[..4].copy_from_slice(&(-1i32).to_le_bytes()); }
    let index = (age as usize & 15) * 128;
    Ok(BlastStep {
        owner, age, retired,
        radius_x: pc_collision_math::sin(exe, index)?.wrapping_mul(i32::from(age)).wrapping_mul(128),
        radius_z: pc_collision_math::cos(exe, index)?.wrapping_mul(i32::from(age)).wrapping_mul(128),
    })
}

pub fn scan(step: BlastStep, host: &mut impl Host) -> Result<usize, String> {
    for (index, (positive_x, positive_z)) in [(true,false),(false,true),(true,true),(false,false)].into_iter().enumerate() {
        let center = host.owner_center(step.owner)?;
        let point = [center[0].wrapping_add(if positive_x { step.radius_x } else {step.radius_x.wrapping_neg()}),
            0, center[1].wrapping_add(if positive_z {step.radius_z} else {step.radius_z.wrapping_neg()})];
        let callback_owner = if index == 0 { step.owner } else { host.current_record_owner()? };
        if host.scan_object(callback_owner, point)? != 0 { return Ok(index + 1); }
    }
    Ok(4)
}
