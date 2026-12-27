//! PC44E5B0 target admission/context and44E750 horizontal JUMPS1 arc.
//! Animation selection, frame clock, vertical root, damage and collision belong
//! to the caller. Integer positions and executable trigonometry stop here.
use crate::pc_collision_math;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub slot: u8,
    pub action: i32,
    pub health: i32,
    /// Actual actor X/Z in16.16, not rendered/interpolated coordinates.
    pub position: [i32; 2],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JumpArc {
    pub midpoint: [i16; 2],
    pub distance: i16,
    pub duration: i16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub target_slot: u8,
    pub heading: u16,
    pub arc: JumpArc,
}

/// Source scans slots2..7 and chooses the smallest absolute signed angle,
/// not nearest distance. Strict improvement retains the earlier slot on ties.
/// No actor-type or world-height filter exists in this callback.
pub fn select(
    exe: &[u8], kind: u8, position: [i32; 2], heading: u16,
    candidates: impl IntoIterator<Item = Candidate>,
) -> Result<Option<Selection>, String> {
    let duration = *[9i16, 15, 13, 14].get(usize::from(kind))
        .ok_or("JUMPS1 expects selected player kind0..3")?;
    let mut roster = [None; 8];
    for candidate in candidates {
        if (2..8).contains(&candidate.slot) {
            let slot = usize::from(candidate.slot);
            if roster[slot].replace(candidate).is_some() {
                return Err("JUMPS1 has duplicate canonical actor slot".into());
            }
        }
    }
    let origin = [position[0] >> 16, position[1] >> 16];
    let mut best_angle = 0x2000i16;
    let mut chosen = None;
    for candidate in roster.into_iter().flatten() {
        if candidate.health <= 0 || !matches!(candidate.action, 0xfc | 0xfd) { continue; }
        let target = [candidate.position[0] >> 16, candidate.position[1] >> 16];
        let bearing = pc_collision_math::enemy_angle_and_distance(exe,
            origin[0], origin[1], target[0], target[1])?;
        if bearing.approximate_distance > 0x200 { continue; }
        // NEG EAX followed by MOVSX AX preserves the signed-short edge case.
        let angle = (bearing.angle_u16 as i16)
            .wrapping_sub(heading.wrapping_mul(32) as i16).wrapping_abs();
        if angle < best_angle { best_angle = angle; chosen = Some((candidate, target)); }
    }
    let Some((candidate, target)) = chosen else { return Ok(None); };
    let facing = pc_collision_math::angle_and_distance(exe,
        origin[0], origin[1], target[0], target[1])?.angle_index as u16;
    let dx = target[0].wrapping_sub(origin[0]);
    let dz = target[1].wrapping_sub(origin[1]);
    let square = dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz));
    // Admission bounds the actual distance to512, so signed overflow is
    // unreachable for a normal canonical actor pair reaching this branch.
    if square < 0 { return Err("JUMPS1 admitted distance squared overflow".into()); }
    let distance = if square == 0 { 0 } else {
        let half = ((31 - (square as u32).leading_zeros()) / 2) as i32;
        let mut estimate = half | (1 << half);
        for _ in 0..4 { estimate = (square / estimate).wrapping_add(estimate) >> 1; }
        estimate
    };
    Ok(Some(Selection { target_slot: candidate.slot, heading: facing,
        arc: JumpArc {
            midpoint: [origin[0].wrapping_add(target[0]).wrapping_shr(1) as i16,
                origin[1].wrapping_add(target[1]).wrapping_shr(1) as i16],
            distance: distance as i16, duration,
        },
    }))
}
impl JumpArc {
    /// Current decoded source frame+4 and live heading+38. Outside the
    /// duration44E750 returns0 and leaves the caller's current X/Z untouched.
    pub fn position_at(self, exe: &[u8], frame: i32, heading: u16)
        -> Result<Option<[i32; 2]>, String> {
        if frame < 0 || frame >= i32::from(self.duration) { return Ok(None); }
        let phase = (frame.wrapping_mul(0x410) / i32::from(self.duration)).min(0x400);
        let radius = pc_collision_math::cos(exe, phase as usize)?
            .wrapping_mul(i32::from(self.distance)) >> 15;
        let x = i32::from(self.midpoint[0]).wrapping_shl(16)
            .wrapping_sub(pc_collision_math::sin(exe, usize::from(heading))?.wrapping_mul(radius));
        let z = i32::from(self.midpoint[1]).wrapping_shl(16)
            .wrapping_add(pc_collision_math::cos(exe, usize::from(heading))?.wrapping_mul(radius));
        Ok(Some([x,z]))
    }
}


