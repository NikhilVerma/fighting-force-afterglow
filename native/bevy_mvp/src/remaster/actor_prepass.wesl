// Match the response maps of the forward pass.
// Keep Bevy's mask, winding, shadow and motion behavior. On the normal
// prepass only, mark visible player pixels in the spare two alpha bits.
import bevy_pbr::{
    prepass::io,
    render::{
        mesh_bindings::mesh,
        pbr_bindings::{material, normal_map_texture, normal_map_sampler},
        mesh_view_bindings::view,
        pbr_functions,
        pbr_prepass_functions,
        pbr_types,
    },
};

@if(CITY_SIGHT && NORMAL_PREPASS)
import remaster::remaster::street_view::opening;

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: io::VertexOutput, @builtin(front_facing) front: bool) -> io::FragmentOutput {
    pbr_prepass_functions::prepass_sample_color_and_alpha_discard(in);
    @if(CITY_SIGHT && NORMAL_PREPASS) {
        if opening(in.world_position.xyz, mesh[in.instance_index].tag, in.position.xy) > 0.0 { discard; }
    }
    var out: io::FragmentOutput;
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    @if(NORMAL_PREPASS) {
        let flags = material.flags;
        let facing = pbr_functions::winding_corrected_front_facing(mesh[in.instance_index].flags, front);
        let two_sided = (flags & pbr_types::STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) != 0u;
        let lit = (flags & pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u;
        var n = select(in.world_normal, pbr_functions::prepare_world_normal(in.world_normal, two_sided, facing), lit);
        @if(VERTEX_TANGENTS && STANDARD_MATERIAL_NORMAL_MAP && VERTEX_UVS_A) {
            let detail = textureSampleBias(normal_map_texture, normal_map_sampler, in.uv, view.mip_bias).rgb;
            let frame = pbr_functions::calculate_tbn_mikktspace(n, in.world_tangent);
            n = pbr_functions::apply_normal_mapping(flags, frame, two_sided, facing, detail);
        }
        let tag = mesh[in.instance_index].tag;
        let hero = (tag & (1u << 26u)) != 0u;
        let polished = (tag & (1u << 27u)) != 0u;
        var coverage = select(select(1.0, 1.0/3.0, polished), 2.0/3.0, hero);
        @if(CITY_SIGHT) {
            // Reserve the remaining code for paving exposed to rain.
            // Fading walls replace HDR alpha, but preserve this prepass.
            var outdoors = true;
            @if(VERTEX_UVS_B) {
                outdoors = in.uv_b.y > 0.5;
            }
            if (tag & 255u) == 26u && outdoors { coverage = 0.0; }
        }
        out.normal = vec4(n*0.5+vec3(0.5), coverage);
    }
    @if(MOTION_VECTOR_PREPASS)
    out.motion_vector = pbr_prepass_functions::calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
@else
@fragment
fn fragment(in: io::VertexOutput) {
    pbr_prepass_functions::prepass_sample_color_and_alpha_discard(in);
}
