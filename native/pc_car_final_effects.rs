//! Effect-pool writes inside PC `0040f190`, `0040f1f0`, and `0040d960`
//! when called by the car's final-break callback `0043ceb0`.

use crate::pc_car_final_break::{draw_fragment, final_break, CarFinalBreakInput};
use crate::pc_car_transition_effects::{EFFECT_RECORD_BYTES, EFFECT_SLOTS};
use crate::pc_collision_math::{cos, sin};
use crate::pc_rng_stream::{DrawSource, RandomWordSource};

pub type EffectPool = [[u8; EFFECT_RECORD_BYTES]; EFFECT_SLOTS];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModelFragmentView {
    pub slot: usize,
    pub model_id: i32,
    pub position: [i32; 3],
    /// PC effect record +0x10/+0x12/+0x14, drawn by 00449070.
    pub angles: [i16; 3],
}

pub fn model_fragment_views(pool: &EffectPool) -> Vec<ModelFragmentView> {
    pool.iter().enumerate().filter_map(|(slot, row)| {
        let model_id = i32_at(row, 0);
        (matches!(crate::pc_effect_registry::update(model_id),Ok(Some(crate::pc_effect_registry::EffectUpdate::Fragment(_))))
            && matches!(crate::pc_effect_registry::draw(model_id),Ok(crate::pc_effect_registry::EffectDraw::Mesh|crate::pc_effect_registry::EffectDraw::FragmentMesh))).then(|| ModelFragmentView {
            slot,
            model_id,
            position: [i32_at(row, 4), i32_at(row, 8), i32_at(row, 12)],
            angles: [i16_at(row, 0x10), i16_at(row, 0x12), i16_at(row, 0x14)],
        })
    }).collect()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarFinalEffectsResult {
    pub scene_slots: [Option<usize>; 2],
    pub fragment_slots: [Option<usize>; 16],
    pub fragment_models: [i32; 16],
    pub draw_sources: Vec<DrawSource>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JeepBreakupEffectsResult {
    pub scene_slots: [Option<usize>; 2],
    pub fragment_slots: Vec<Option<usize>>,
    pub selector_words: Vec<u32>,
    pub draw_sources: Vec<DrawSource>,
}

fn i16_at(row: &[u8; EFFECT_RECORD_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}

fn i32_at(row: &[u8; EFFECT_RECORD_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}

fn put_i16(row: &mut [u8; EFFECT_RECORD_BYTES], at: usize, value: i16) {
    row[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_i32(row: &mut [u8; EFFECT_RECORD_BYTES], at: usize, value: i32) {
    row[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn first_free(pool: &EffectPool) -> Option<usize> {
    // The Rust array starts at PC pool slot 1 (00c6acc4).
    pool.iter().position(|record| i32_at(record, 0) == -1)
}

/// `0040f190`: 36-byte clear, then model and fixed X/Y/Z. No RNG draw.
pub fn spawn_scene_model(
    pool: &mut EffectPool,
    model_id: i32,
    position: [i32; 3],
) -> Option<usize> {
    let slot = first_free(pool)?;
    let row = &mut pool[slot];
    *row = [0; EFFECT_RECORD_BYTES];
    put_i32(row, 0, model_id);
    for (axis, value) in position.into_iter().enumerate() {
        put_i32(row, 4 + 4 * axis, value);
    }
    Some(slot)
}

/// One `0040d960` call. The car final-break path starts fragments at Y=0,
/// so they move below zero and do not reach its positive-Y child allocation.
fn tick_fragment(exe: &[u8], pool: &mut EffectPool, slot: usize) -> Result<(), String> {
    let row = &mut pool[slot];
    let angle = i16_at(row, 0x10) as usize;
    let horizontal_speed = i16_at(row, 0x18) as i32;
    let x = i32_at(row, 4).wrapping_sub((sin(exe, angle)? * horizontal_speed) >> 1);
    let z = i32_at(row, 12).wrapping_add((cos(exe, angle)? * horizontal_speed) >> 1);
    let vertical_speed = i16_at(row, 0x20).wrapping_sub(6);
    let y = i32_at(row, 8).wrapping_add((vertical_speed as i32).wrapping_mul(-0x8000));
    put_i32(row, 4, x);
    put_i32(row, 8, y);
    put_i32(row, 12, z);
    put_i16(row, 0x12, i16_at(row, 0x12).wrapping_add(0x1180));
    put_i16(row, 0x14, i16_at(row, 0x14).wrapping_add(0x1c80));
    put_i16(row, 0x20, vertical_speed);
    if y > 0 {
        put_i32(row, 0, -1);
        spawn_scene_model(pool, 0x37e, [x, 0, z]);
    } else {
        let age = i16_at(row, 0x1a).wrapping_add(1);
        put_i16(row, 0x1a, age);
        if age & 1 == 0 {
            spawn_scene_model(pool, 0x25d, [x, y, z]);
        }
    }
    Ok(())
}

/// `0040f1f0`: allocate one fragment, draw five fields, then tick twice.
/// If the effect pool is full it consumes none of those five RNG words.
pub fn spawn_fragment(
    exe: &[u8],
    pool: &mut EffectPool,
    model_id: i32,
    position: [i32; 3],
    source: &mut dyn RandomWordSource,
) -> Result<Option<usize>, String> {
    spawn_fragment_with_draw_sources(exe,pool,model_id,position,source,[
        DrawSource::CarFragmentAngle,DrawSource::CarFragmentField12,
        DrawSource::CarFragmentField14,DrawSource::CarFragmentField18,DrawSource::CarFragmentField20,
    ])
}

/// Same fragment initialization inlined by other original callbacks. The
/// caller supplies diagnostic RNG provenance; allocation and motion stay shared.
pub fn spawn_fragment_with_draw_sources(
    exe: &[u8], pool: &mut EffectPool, model_id: i32, position: [i32;3],
    source: &mut dyn RandomWordSource, draws: [DrawSource;5],
) -> Result<Option<usize>,String> {
    let Some(slot) = first_free(pool) else {
        return Ok(None);
    };
    let row = &mut pool[slot];
    *row = [0; EFFECT_RECORD_BYTES];
    let angle = source.draw(draws[0])?;
    put_i32(row, 0, model_id);
    for (axis, value) in position.into_iter().enumerate() {
        put_i32(row, 4 + 4 * axis, value);
    }
    put_i16(row, 0x10, (angle & 0x7ff) as i16);
    let field12 = source.draw(draws[1])?;
    put_i16(row, 0x12, (field12 as i16).wrapping_shl(1));
    let field14 = source.draw(draws[2])?;
    put_i16(row, 0x14, (field14 as i16).wrapping_shl(1));
    let field18 = source.draw(draws[3])?;
    put_i16(row, 0x18, ((field18 & 0x3f) + 0x50) as i16);
    let field20 = source.draw(draws[4])?;
    put_i16(row, 0x20, ((field20 & 0x3f) + 0x50) as i16);
    tick_fragment(exe, pool, slot)?;
    put_i16(&mut pool[slot], 0x1a, 0);
    tick_fragment(exe, pool, slot)?;
    put_i16(&mut pool[slot], 0x1a, 0);
    Ok(Some(slot))
}

/// PC `0040f2b0`, used by jeep destruction. Unlike `0040f1f0`, the
/// fragment angle incorporates the jeep heading and models `0x386..0x389`
/// start with the source's higher vertical speed `0xa0..0xdf`.
pub fn spawn_jeep_fragment(
    exe: &[u8],
    pool: &mut EffectPool,
    model_id: i32,
    position: [i32; 3],
    heading_index: i16,
    source: &mut dyn RandomWordSource,
) -> Result<Option<usize>, String> {
    let Some(slot) = first_free(pool) else {
        return Ok(None);
    };
    let row = &mut pool[slot];
    *row = [0; EFFECT_RECORD_BYTES];
    let angle = source.draw(DrawSource::JeepFragmentAngle)?;
    put_i32(row, 0, model_id);
    for (axis, value) in position.into_iter().enumerate() {
        put_i32(row, 4 + 4 * axis, value);
    }
    put_i16(
        row,
        0x10,
        (i32::from(heading_index)
            .wrapping_sub(0x100)
            .wrapping_add((angle & 0x1ff) as i32)
            & 0x7ff) as i16,
    );
    let field12 = source.draw(DrawSource::JeepFragmentField12)?;
    put_i16(row, 0x12, (field12 as i16).wrapping_shl(1));
    let field14 = source.draw(DrawSource::JeepFragmentField14)?;
    put_i16(row, 0x14, (field14 as i16).wrapping_shl(1));
    let fast = (0x386..=0x389).contains(&model_id);
    let speed = source.draw(if fast {
        DrawSource::JeepFragmentSpeed
    } else {
        DrawSource::JeepFragmentSpeedRegular
    })?;
    put_i16(
        row,
        0x18,
        ((speed & 0x3f) + if fast { 0xa0 } else { 0x50 }) as i16,
    );
    let field20 = source.draw(DrawSource::JeepFragmentField20)?;
    put_i16(row, 0x20, ((field20 & 0x3f) + 0x50) as i16);
    tick_fragment(exe, pool, slot)?;
    put_i16(&mut pool[slot], 0x1a, 0);
    tick_fragment(exe, pool, slot)?;
    put_i16(&mut pool[slot], 0x1a, 0);
    Ok(Some(slot))
}

/// Ordered effect-pool calls made by PC `0043d8c0` after its sound request.
/// Each selector draw happens even when the fragment pool is full; nested
/// `0040f2b0` draws happen only when an allocation succeeds.
pub fn execute_jeep_breakup_effects(
    exe: &[u8],
    pool: &mut EffectPool,
    scene_models: [(i32, [i32; 3]); 2],
    object_position: [i32; 3],
    object_heading: i16,
    fragment_count: usize,
    source: &mut dyn RandomWordSource,
) -> Result<JeepBreakupEffectsResult, String> {
    let scene_slots = scene_models.map(|(model, position)| spawn_scene_model(pool, model, position));
    let mut fragment_slots = Vec::with_capacity(fragment_count);
    let mut selector_words = Vec::with_capacity(fragment_count);
    let mut draw_sources = Vec::with_capacity(fragment_count * 6);
    for _ in 0..fragment_count {
        let selector = source.draw(DrawSource::JeepFinalBreakFragment)?;
        selector_words.push(selector);
        draw_sources.push(DrawSource::JeepFinalBreakFragment);
        let model = 0x386 + (selector & 3) as i32;
        let slot = spawn_jeep_fragment(
            exe, pool, model, object_position, object_heading >> 5, source,
        )?;
        if slot.is_some() {
            draw_sources.extend([
                DrawSource::JeepFragmentAngle,
                DrawSource::JeepFragmentField12,
                DrawSource::JeepFragmentField14,
                DrawSource::JeepFragmentSpeed,
                DrawSource::JeepFragmentField20,
            ]);
        }
        fragment_slots.push(slot);
    }
    Ok(JeepBreakupEffectsResult {
        scene_slots,
        fragment_slots,
        selector_words,
        draw_sources,
    })
}

/// Execute callback requests and their original effect-pool callees in order.
/// This includes the two scene models and sixteen fragment selectors.
pub fn execute_final_break_effects(
    exe: &[u8],
    input: CarFinalBreakInput,
    pool: &mut EffectPool,
    source: &mut dyn RandomWordSource,
) -> Result<CarFinalEffectsResult, String> {
    let request = final_break(input);
    let scene_slots = request
        .scene_models
        .map(|model| spawn_scene_model(pool, model.id, model.position));
    let mut fragment_slots = [None; 16];
    let mut fragment_models = [0; 16];
    let mut draw_sources = Vec::with_capacity(96);
    for index in 0..16 {
        let model = draw_fragment(source)?;
        draw_sources.push(DrawSource::CarFinalBreakFragment);
        fragment_models[index] = model;
        fragment_slots[index] = spawn_fragment(
            exe,
            pool,
            model,
            [input.effect_position[0], 0, input.effect_position[2]],
            source,
        )?;
        if fragment_slots[index].is_some() {
            draw_sources.extend([
                DrawSource::CarFragmentAngle,
                DrawSource::CarFragmentField12,
                DrawSource::CarFragmentField14,
                DrawSource::CarFragmentField18,
                DrawSource::CarFragmentField20,
            ]);
        }
    }
    Ok(CarFinalEffectsResult {
        scene_slots,
        fragment_slots,
        fragment_models,
        draw_sources,
    })
}
