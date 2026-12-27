// Adapted from Bevy 0.20.1, bevy_pbr/src/render/{forward_io,pbr}.wesl.
// Bevy contributors, MIT OR Apache-2.0. See art/licenses/Bevy-Credits.txt.
// Modified the fragment inputs and applied vertex fog after material lighting.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct SourceVertexOutput {
    /// This is `clip position` when the struct is used as a vertex stage output
    /// and `frag coord` when used as a fragment stage input
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @if(VERTEX_UVS_A)
    @location(2) uv: vec2<f32>,
    @if(VERTEX_UVS_B)
    @location(3) uv_b: vec2<f32>,
    @if(VERTEX_TANGENTS)
    @location(4) world_tangent: vec4<f32>,
    @if(VERTEX_COLORS)
    @location(5) color: vec4<f32>,
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    @location(6) @interpolate(flat) instance_index: u32,
    @if(VISIBILITY_RANGE_DITHER)
    @location(7) @interpolate(flat) visibility_range_dither: i32,
    // D3D transformed/lit vertex fog factor: screen-linear, distinct from UV/RHW.
    @location(8) @interpolate(linear) fog_visibility: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> source_fog: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> source_specular: vec4<f32>;
fn to_encoded(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3(0.0031308));
}
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((max(c, vec3(0.0)) + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}
@fragment
fn fragment(source: SourceVertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in: VertexOutput;
    in.position = source.position;
    in.world_position = source.world_position;
    in.world_normal = source.world_normal;
@if(VERTEX_UVS_A)
    in.uv = source.uv;
@if(VERTEX_UVS_B)
    in.uv_b = source.uv_b;
@if(VERTEX_TANGENTS)
    in.world_tangent = source.world_tangent;
@if(VERTEX_COLORS)
    in.color = source.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    in.instance_index = source.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    in.visibility_range_dither = source.visibility_range_dither;
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);
    var out: FragmentOutput;
    out.color = pbr_input.material.base_color;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    }
    if source_fog.w != 0.0 || source_specular.w != 0.0 {
        var encoded = to_encoded(out.color.rgb);
        if source_specular.w != 0.0 {
            encoded = clamp(encoded + source_specular.rgb, vec3(0.0), vec3(1.0));
        }
        if source_fog.w != 0.0 {
            encoded = mix(source_fog.rgb, encoded, clamp(source.fog_visibility, 0.0, 1.0));
        }
        out.color = vec4<f32>(to_linear(encoded), out.color.a);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
