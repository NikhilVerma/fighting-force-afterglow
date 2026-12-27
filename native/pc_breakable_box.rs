//! Shared code-6 object callback: PC 004391c0 -> 0043c860.
//! Original object model selects random, fixed, or absent item drops.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetalBox {
    pub hits_minus_one: i16,
    pub collision_code: i16,
    pub model_id: i32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub object_flags_16: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Impact(i32, i32, i32, i32),
    Sound(i32, i32, i32),
    Debris(i32, i32, i32, i32),
    BreakEffect(i32, i32, i32, i32),
    RandomDebris(i32),
    Item(i32, i32, i32, i32, i32),
}

/// Original code-6 hit response. `random_values` supplies eight debris
/// choices on a breaking hit and a ninth item choice only for model 0x260.
pub fn hit(
    metal_box: &mut MetalBox,
    point: [i32; 3],
    attacker_bonus: Option<&mut i16>,
    attacker_heading: i16,
    random_values: &[u32],
    events: &mut Vec<Event>,
) -> i32 {
    let original_model = metal_box.model_id;
    events.push(Event::Impact(0x361, point[0], point[1], point[2]));
    events.push(Event::Sound(0x71, 0xff, 0x1800));
    let heading = if attacker_bonus.is_some() {
        i32::from(attacker_heading)
    } else {
        0
    };
    for _ in 0..8 {
        events.push(Event::Debris(point[0], point[1], point[2], heading));
    }
    metal_box.hits_minus_one = metal_box.hits_minus_one.wrapping_sub(1);
    if metal_box.hits_minus_one < 0 {
        metal_box.collision_code = 0;
        metal_box.model_id = 0x37;
        if let Some(bonus) = attacker_bonus {
            *bonus = bonus.wrapping_add(1);
        }
        events.push(Event::Sound(0x13, 0xff, 0x1800));
        events.push(Event::BreakEffect(
            0x37d,
            metal_box.x,
            -0x20_0000,
            metal_box.z,
        ));
        for &random in random_values.iter().take(8) {
            events.push(Event::RandomDebris(0x386 + (random & 3) as i32));
        }
        let item = match original_model {
            0x260 => Some(0x24b + (random_values[8] % 3) as i32),
            0x261 => Some(499),
            0x262 => Some(0x1f8),
            0x263 => Some(0x1f0),
            0x264 => Some(0x1f1),
            0x265 => Some(0x1f9),
            _ => None,
        };
        if let Some(item) = item {
            events.push(Event::Item(item, metal_box.x, 0, metal_box.z, 0));
        }
    } else {
        metal_box.object_flags_16 = 0x10;
    }
    1
}
