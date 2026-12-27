//! Nonterminal collision-code-12 impact on the stopped stage vehicle.
//!
//! PC `0043daa0` also contains model changes and final destruction. Those
//! branches stay explicit errors until their ordered effects are translated.

use crate::pc_car_body::CarSound;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleBodyHitInput {
    pub collision_code: i16,
    pub hits_minus_one: i16,
    pub object_model: i32,
    pub side: i32,
    pub point_kind: i32,
    pub attacker_heading: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleBodyHit {
    pub hits_minus_one: i16,
    /// `None` means `0043daa0` does not write object +0x16 or +0x1a.
    pub pitch_target: Option<i16>,
    pub roll_target: Option<i16>,
    pub impact_model: i32,
    pub particle_count: usize,
    pub particle_heading: i16,
    pub sound: CarSound,
    pub return_code: i32,
}

pub fn nonterminal_hit(input: VehicleBodyHitInput) -> Result<VehicleBodyHit, String> {
    if input.collision_code != 12 || input.object_model != 0x42 {
        return Err("PC vehicle body hit requires code 12 and model 0x42".into());
    }
    if input.hits_minus_one <= 0 {
        return Err("PC vehicle body model transition is not translated".into());
    }
    let (sound_id, volume) = if input.point_kind == 0 {
        (0x22, 0xff)
    } else {
        (0x17, 0xc0)
    };
    let (pitch_target, roll_target) = match input.side {
        0 => (None, Some(0x180)),
        1 => (Some(0x300), None),
        2 => (None, Some(-0x180)),
        3 => (Some(-0x300), None),
        // `0043daa0` only writes a tilt for the four oriented sides. A
        // carried value such as 4 still takes the same hit/effect branch.
        _ => (None, None),
    };
    Ok(VehicleBodyHit {
        hits_minus_one: input.hits_minus_one - 1,
        pitch_target,
        roll_target,
        impact_model: 0x361,
        particle_count: 8,
        particle_heading: input.attacker_heading,
        sound: CarSound { id: sound_id, volume, pitch: 0x1800 },
        return_code: 2,
    })
}
