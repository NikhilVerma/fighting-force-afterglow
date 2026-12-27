//! PC 00449110 -> 00445060 visible effect sprite packet.

use crate::pc_actor_packets::{ActorDescriptor, ActorPolygon, INDEXED_SCENE_SPRITE};
use crate::pc_projection::ProjectedPoint;
use crate::pc_screen_clip::{clip_screen, ClipVertex, ClipViewport};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectSpriteStyle {
    pub ordinal: i32,
    pub size: f64,
    pub light: u32,
}

///00449110's authored sprite frame, source size and opacity/light request.
pub fn effect_sprite_style(model_id: i32, state: i16) -> Result<EffectSpriteStyle,String> {
    let (ordinal, size, light) = match model_id {
        //00449110 uses the authored eight-word size table at0046ea48.
        0x36d => {
            const SIZES: [i32;8] = [288,384,512,768,1280,1024,768,768];
            let age=usize::try_from(state).map_err(|_| "negative charge trail age")?;
            let size=*SIZES.get(age).ok_or("charge trail age outside live frames")?;
            (i32::from(state)+0x83,f64::from(size),0x50u32)
        },
        //00449110 authored water and truck-smoke frame/size/light requests.
        // 00445060 reads only the first two arguments, including here
        // where 00449110 passes 0x128 in the unused third argument.
        0x369 => ((i32::from(state) >> 1) + 0x58, 768.0, 0x50u32),
        0x36a => ((i32::from(state)>>2)+0x58,512.0,0x28u32),
        0x370 => ((i32::from(state)>>1)+0x6a,512.0,0x50u32),
        0x36f => (i32::from(state) + 0x66, 512.0, 100u32),
        0x361 => (i32::from(state) + 7, 256.0, 0x50u32),
        0x362 => (i32::from(state) + 0x42, 256.0, 0x50u32),
        0x366 => (i32::from(state) + 0x21, 384.0,
            (0x32i32 - i32::from(state) * 2).max(0) as u32),
        // 00449110 uses half the signed phase for model 0x367's frame,
        // while its light still decreases by two per phase.
        0x367 => ((i32::from(state) >> 1) + 0x21, 384.0,
            (0x32i32 - i32::from(state) * 2).max(0) as u32),
        0x368 => ((i32::from(state) >> 1) + 0x21, 512.0,
            (0x32i32 - i32::from(state) * 4).max(0) as u32),
        // 00449110: missile smoke and the separate model-0x240 item sprite.
        0x23f => (
            0x49,
            f64::from((i32::from(state) + 8) * 0x20),
            (0x32i32 - i32::from(state) * 2).max(0) as u32,
        ),
        0x240 => (
            0x57,
            f64::from((i32::from(state) + 8) * 0x20),
            (0x32i32 - (i32::from(state) >> 1)).max(0) as u32,
        ),
        _ => return Err(format!("00449110 effect kind {model_id:#x} unsupported")),
    };
    Ok(EffectSpriteStyle {ordinal,size,light})
}

///00449110 subtracts16 from model36d's projected depth before00445060.
/// Other point families retain the projection result unchanged.
pub const fn effect_sprite_depth_bias(model_id: i32) -> i32 {
    if model_id == 0x36d {16} else {0}
}

pub fn effect_sprite(
    model_id: i32,
    state: i16,
    point: ProjectedPoint,
    group_base: usize,
    descriptors: &[ActorDescriptor],
    sizes: &[[u16; 2]],
    screen_scale: [f32; 2],
    viewport: ClipViewport,
) -> Result<Option<ActorPolygon>, String> {
    if point.outside { return Ok(None); }
    effect_sprite_with_style(effect_sprite_style(model_id,state)?,effect_sprite_depth_bias(model_id),point,group_base,descriptors,sizes,screen_scale,viewport)
}
///Already recovered callback style (including giant explosions), same445060
///descriptor/size/clip math. Extra caller arguments0x98/200 are UNUSED by445060.
pub fn effect_sprite_with_style(style:EffectSpriteStyle,depth_bias:i32,point:ProjectedPoint,group_base:usize,descriptors:&[ActorDescriptor],sizes:&[[u16;2]],screen_scale:[f32;2],viewport:ClipViewport)->Result<Option<ActorPolygon>,String>{
    if point.outside{return Ok(None)}
    let EffectSpriteStyle{ordinal,size,light}=style;
    let descriptor_index = group_base.checked_add(
        usize::try_from(ordinal.checked_mul(2).ok_or("effect descriptor overflow")?)
            .map_err(|_| "negative effect descriptor")?
    ).ok_or("effect descriptor overflow")?;
    let descriptor = descriptors.get(descriptor_index)
        .ok_or("effect descriptor outside PDT table")?;
    let [width, height] = *sizes.get(descriptor_index)
        .ok_or("effect descriptor size outside PDT table")?;
    let adjusted_depth=point.depth.wrapping_sub(depth_bias);
    if adjusted_depth <= 0 { return Ok(None); }

    // 00445060 uses the 00443840 point's integer depth and callback size.
    // The two scaling globals are 0049d178 and 0049a160 at 640x480.
    let scale_x = f64::from(screen_scale[0]);
    let scale_y = f64::from(screen_scale[1]);
    let depth = f64::from(adjusted_depth);
    let half_width = f64::from(width) * scale_x * size * scale_x / depth * 0.5;
    let half_height = f64::from(height) * scale_y * size * scale_x / depth * 0.5;
    let left = (f64::from(point.x) - half_width) as f32;
    let right = (f64::from(point.x) + half_width) as f32;
    let top = (f64::from(point.y) - half_height) as f32;
    let bottom = (f64::from(point.y) + half_height) as f32;
    let z = (depth * f64::from(f32::from_bits(0x3780_0d56))) as f32;
    let reciprocal_depth = (1.0 / depth) as f32;
    let diffuse = if descriptor.flags & 8 != 0 { 0xffff_ffff }
        else { (light << 24) | 0x00ff_ffff };
    let [u_left, u_right, v_top, v_bottom] = descriptor.uv_bounds;
    let corner = |x, y, u, v| ClipVertex {
        x, y, z, reciprocal_depth, diffuse, specular: 0xff00_0000, u, v,
    };
    let vertices = clip_screen(&[
        corner(left, top, u_left, v_top),
        corner(right, top, u_right, v_top),
        corner(right, bottom, u_right, v_bottom),
        corner(left, bottom, u_left, v_bottom),
    ], viewport);
    if vertices.is_empty() { return Ok(None); }
    if vertices.len() != 4 {
        return Err(format!("00445060 clipped sprite has {} vertices", vertices.len()));
    }
    Ok(Some(ActorPolygon {
        page: descriptor.page,
        flags: descriptor.flags | INDEXED_SCENE_SPRITE,
        vertices,
    }))
}
