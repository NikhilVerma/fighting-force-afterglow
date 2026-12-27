//! Collision-code-12 model-0x40 impact and negative-HP destruction in PC
//! `0043daa0`. Nonnegative hits force side 4 and HP zero on every call.

use crate::pc_car_body::CarSound;
use crate::pc_car_final_break::CarSceneModel;
use crate::pc_car_final_effects::{spawn_fragment, spawn_scene_model};
use crate::pc_car_transition_effects::{EFFECT_RECORD_BYTES, EFFECT_SLOTS};
use crate::pc_rng_stream::{DrawSource, RandomWordSource};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Vehicle40ImpactInput {
    pub collision_code: i16,
    pub model: i32,
    pub hits_minus_one: i16,
    pub point_kind: i32,
    pub attacker_heading: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Vehicle40Impact {
    pub model: i32,
    pub hits_minus_one: i16,
    pub side_after: i32,
    pub impact_model: i32,
    pub particle_count: usize,
    pub particle_heading: i16,
    pub sound: CarSound,
    pub return_code: i32,
}

pub fn impact_40(input: Vehicle40ImpactInput) -> Result<Vehicle40Impact, String> {
    if input.collision_code != 12 || input.model != 0x40 || input.hits_minus_one < 0 {
        return Err("PC vehicle model-0x40 impact requires code 12 and nonnegative HP".into());
    }
    let sound = if input.point_kind == 0 {
        CarSound {
            id: 0x22,
            volume: 0xff,
            pitch: 0x1800,
        }
    } else {
        CarSound {
            id: 0x17,
            volume: 0xc0,
            pitch: 0x1800,
        }
    };
    Ok(Vehicle40Impact {
        model: 0x40,
        hits_minus_one: 0,
        side_after: 4,
        impact_model: 0x361,
        particle_count: 8,
        particle_heading: input.attacker_heading,
        sound,
        return_code: 2,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Vehicle40FinalInput {
    pub collision_code: i16,
    pub model: i32,
    pub hits_minus_one: i16,
    /// PC object +0x28/+0x2c/+0x30, separate from placement.
    pub effect_position: [i32; 3],
    pub hit_y: i32,
    /// PC reads a signed short from object +0x42, across the 36-byte row.
    pub stop_sound_channel: i16,
    pub attacker_present: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Vehicle40Final {
    pub collision_code: i16,
    pub model: i32,
    pub object_field_16: i16,
    pub object_field_20: i16,
    pub object_field_24: i32,
    pub stop_sound_channel: i16,
    pub sound: CarSound,
    pub scene_models: [CarSceneModel; 2],
    pub fragment_count: usize,
    pub attacker_hit_count_delta: i16,
    pub timer_global: i32,
    pub effect_global: i32,
    pub return_code: i32,
}

/// Callback-owned writes for the negative-HP branch. Object +0x1e and HP
/// are left untouched; the sound stop reads +0x42 unconditionally.
pub fn final_40(input: Vehicle40FinalInput) -> Result<Vehicle40Final, String> {
    if input.model != 0x40 {
        return Err("PC vehicle model-0x40 final break requires model0x40".into());
    }
    final_body(input)
}

///43DAA0 tests negative record+10 BEFORE every model-specific branch.
///Grenade/projectileFFFF can therefore destroy a fresh42 or intermediate3F,
///without first advancing the melee-only42→3F→40 sequence.
pub fn final_body(input: Vehicle40FinalInput) -> Result<Vehicle40Final, String> {
    if input.collision_code != 12 || input.hits_minus_one >= 0 {
        return Err("PC code12 final break requires negative counter".into());
    }
    let [x, _, z] = input.effect_position;
    Ok(Vehicle40Final {
        collision_code: 3,
        model: 0x43,
        object_field_16: 1,
        object_field_20: -128,
        object_field_24: 0x35d,
        stop_sound_channel: input.stop_sound_channel,
        sound: CarSound {
            id: 0x13,
            volume: 0xff,
            pitch: 0x1800,
        },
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
        return_code: 2,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VehicleFinalDraw {
    FragmentModel,
    FragmentAngle,
    FragmentField12,
    FragmentField14,
    FragmentField18,
    FragmentField20,
}

impl VehicleFinalDraw {
    pub const fn pc_return_site(self) -> u32 {
        use VehicleFinalDraw::*;
        match self {
            FragmentModel => 0x0043db79,
            FragmentAngle => 0x0040f219,
            FragmentField12 => 0x0040f242,
            FragmentField14 => 0x0040f24d,
            FragmentField18 => 0x0040f258,
            FragmentField20 => 0x0040f267,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Vehicle40FinalEffects {
    pub scene_slots: [Option<usize>; 2],
    pub fragment_slots: [Option<usize>; 16],
    pub fragment_models: [i32; 16],
    pub draw_sites: Vec<VehicleFinalDraw>,
}

struct VehicleDrawAdapter<'a, F: FnMut(VehicleFinalDraw) -> Result<u32, String>> {
    draw: &'a mut F,
    sites: Vec<VehicleFinalDraw>,
}

impl<F: FnMut(VehicleFinalDraw) -> Result<u32, String>> RandomWordSource
    for VehicleDrawAdapter<'_, F>
{
    fn draw(&mut self, source: DrawSource) -> Result<u32, String> {
        let site = match source {
            DrawSource::CarFinalBreakFragment => VehicleFinalDraw::FragmentModel,
            DrawSource::CarFragmentAngle => VehicleFinalDraw::FragmentAngle,
            DrawSource::CarFragmentField12 => VehicleFinalDraw::FragmentField12,
            DrawSource::CarFragmentField14 => VehicleFinalDraw::FragmentField14,
            DrawSource::CarFragmentField18 => VehicleFinalDraw::FragmentField18,
            DrawSource::CarFragmentField20 => VehicleFinalDraw::FragmentField20,
            _ => return Err("unexpected vehicle final-break RNG request".into()),
        };
        let value = (self.draw)(site)?;
        self.sites.push(site);
        Ok(value)
    }
}

/// The two scene models and sixteen fragment allocations use the same
/// `0040f190/0040f1f0/0040d960` callees as the car body. Vehicle fragments
/// receive object effect-pose Y; car fragments receive zero.
pub fn final_40_effects(
    exe: &[u8],
    input: Vehicle40FinalInput,
    pool: &mut [[u8; EFFECT_RECORD_BYTES]; EFFECT_SLOTS],
    draw: &mut impl FnMut(VehicleFinalDraw) -> Result<u32, String>,
) -> Result<Vehicle40FinalEffects, String> {
    final_40(input)?;
    final_body_effects(exe,input,pool,draw)
}

///Same existing effect allocator/RNG path for every source code12 model.
pub fn final_body_effects(
    exe:&[u8],input:Vehicle40FinalInput,
    pool:&mut[[u8;EFFECT_RECORD_BYTES];EFFECT_SLOTS],
    draw:&mut impl FnMut(VehicleFinalDraw)->Result<u32,String>,
)->Result<Vehicle40FinalEffects,String>{
    let state = final_body(input)?;
    let mut adapter = VehicleDrawAdapter {
        draw,
        sites: Vec::with_capacity(96),
    };
    let scene_slots = state
        .scene_models
        .map(|model| spawn_scene_model(pool, model.id, model.position));
    let mut fragment_slots = [None; 16];
    let mut fragment_models = [0; 16];
    for index in 0..16 {
        let model = 0x386 + (adapter.draw(DrawSource::CarFinalBreakFragment)? & 3) as i32;
        fragment_models[index] = model;
        fragment_slots[index] =
            spawn_fragment(exe, pool, model, input.effect_position, &mut adapter)?;
    }
    Ok(Vehicle40FinalEffects {
        scene_slots,
        fragment_slots,
        fragment_models,
        draw_sites: adapter.sites,
    })
}
