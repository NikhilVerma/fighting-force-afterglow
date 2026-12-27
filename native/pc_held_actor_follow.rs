//! Held actor placement from PC `0042c9d0`, called by `00433780`.
//!
//! The caller owns actor links and stage collision. The source callback only
//! commits the proposed point when collision leaves both coordinates intact;
//! otherwise it breaks the two-way hold link.

use crate::pc_level_data::pe_offset;

const SINE_TABLE: u32 = 0x0046_7f50;
const COSINE_TABLE: u32 = 0x0046_8350;



#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeldActor {
    pub action: i32,
    pub heading: u16,
    pub position: [i32; 2],
    /// PC actor `+0x79`.
    pub hold_mode: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Holder {
    pub actor_type: i16,
    pub heading: u16,
    pub position: [i32; 2],
    /// PC actor `+0x79`.
    pub hold_mode: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeldFollow {
    pub actor: HeldActor,
    /// False means `0042c9d0` cleared the links on both actors.
    pub still_linked: bool,
}

fn trig(exe: &[u8], table: u32, heading: u16) -> Result<i32, String> {
    let at = pe_offset(exe, table + u32::from(heading) * 2)?;
    let bytes = exe
        .get(at..at + 2)
        .ok_or("short held-actor trigonometry table")?;
    Ok(i32::from(i16::from_le_bytes(bytes.try_into().unwrap())))
}

/// Advance the held actor once. `resolve` is the stage collision function
/// `00437ce0`: it receives the current point and the proposed point, and
/// returns the adjusted proposal. The caller applies the returned link state
/// to both actors atomically.
pub fn follow_held_actor(
    exe: &[u8],
    holder: Holder,
    target: HeldActor,
    mut resolve: impl FnMut([i32; 2], [i32; 2]) -> Result<[i32; 2], String>,
) -> Result<HeldFollow, String> {
    if target.hold_mode == 1 || holder.hold_mode == 2 || matches!(target.action, 0xac | 0x4d) {
        return Ok(HeldFollow {
            actor: target,
            still_linked: true,
        });
    }
    #[cfg(feature = "owner-data")]
    let spacing = &crate::pc_local_catalog::get()?.rules.distances;
    
    let distance = *spacing
        .get(usize::try_from(holder.actor_type).map_err(|_| "negative holder type")?)
        .ok_or("holder type outside PC spacing table")?;
    let sin = trig(exe, SINE_TABLE, holder.heading)?;
    let cos = trig(exe, COSINE_TABLE, holder.heading)?;
    let proposed = [
        holder.position[0].wrapping_add(sin.wrapping_mul(i32::from(distance))),
        holder.position[1].wrapping_sub(cos.wrapping_mul(i32::from(distance))),
    ];
    let mut actor = target;
    actor.heading = holder.heading ^ 0x400;
    let resolved = resolve(target.position, proposed)?;
    let still_linked = resolved == proposed;
    if still_linked {
        actor.position = proposed;
    }
    Ok(HeldFollow {
        actor,
        still_linked,
    })
}


