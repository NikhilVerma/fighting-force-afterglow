//! PC `0043ceb0` branch entered with collision HP already negative.
//! Values here are callback-owned writes and ordered requests. The world
//! applies them to its object, collision, audio, model, and fragment pools.

use crate::pc_rng_stream::{DrawSource, RandomWordSource};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CarFinalBreakInput {
    /// PC object words +0x28,+0x2c,+0x30; these are the break-effect pose.
    pub effect_position: [i32; 3],
    pub hit_y: i32,
    /// PC object +0x1e, encoded as sound handle plus one.
    pub loop_sound_plus_one: i16,
    pub attacker_present: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CarSceneModel {
    pub id: i32,
    pub position: [i32; 3],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarFinalBreakResult {
    pub return_code: i32,
    pub collision_code: i16,
    pub object_model: i32,
    pub object_field_16: i16,
    pub object_field_1e: i16,
    pub object_field_20: i16,
    pub object_field_24: i32,
    pub stop_sound_handle: Option<i16>,
    pub sound_id: i32,
    pub scene_models: [CarSceneModel; 2],
    pub fragment_count: usize,
    pub attacker_hit_count_delta: i16,
    pub timer_global: i32,
    pub effect_global: i32,
}

/// Call the returned requests in PC order: optional sound stop, sound 0x13,
/// two scene models, then sixteen pairs of `draw_fragment` and fragment spawn.
pub fn final_break(input: CarFinalBreakInput) -> CarFinalBreakResult {
    let [x, _, z] = input.effect_position;
    CarFinalBreakResult {
        return_code: 2,
        collision_code: 3,
        object_model: 0x64,
        object_field_16: 1,
        object_field_1e: 0,
        object_field_20: -128,
        object_field_24: 0x35d,
        stop_sound_handle: (input.loop_sound_plus_one != 0)
            .then(|| input.loop_sound_plus_one.wrapping_sub(1)),
        sound_id: 0x13,
        scene_models: [
            CarSceneModel {
                id: 0x37c,
                position: [x, input.hit_y, z],
            },
            CarSceneModel {
                id: 0x25b,
                position: [x, 0, z],
            },
        ],
        fragment_count: 16,
        attacker_hit_count_delta: i16::from(input.attacker_present),
        timer_global: 16,
        effect_global: 8,
    }
}

/// One PC `00453610` draw at return site `0043cf98`, immediately followed
/// by the corresponding `0040f1f0` fragment spawn at the world boundary.
pub fn draw_fragment(source: &mut dyn RandomWordSource) -> Result<i32, String> {
    Ok(0x386 + (source.draw(DrawSource::CarFinalBreakFragment)? & 3) as i32)
}
