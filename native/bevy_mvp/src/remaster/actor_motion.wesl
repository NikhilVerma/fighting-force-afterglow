// ACH animations arrive already posed. Transform the preceding local vertex
// by the preceding instance transform, so a planted boot can stay still while
// a fist travels. Original PC meshes without history retain rigid velocity.
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, view_transformations::position_world_to_clip},
};

@vertex
fn vertex(in: Vertex, @if(ACTOR_PREVIOUS_POSE) @location(8) previous: vec3<f32>) -> VertexOutput {
    let v = decompress_vertex(in, in.instance_index);
    let model = mesh_functions::get_world_from_local(in.instance_index);
    var out: VertexOutput;
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4(v.position,1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z,1.0);
    }
    @if(VERTEX_UVS_A)
    out.uv = v.uv;
    @if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS && VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, in.instance_index);
    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS && VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(model, v.tangent, in.instance_index);
    @if(VERTEX_COLORS)
    out.color = v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(in.instance_index,model[3]);
    @if(MOTION_VECTOR_PREPASS) {
        let old = mesh_functions::get_previous_world_from_local(in.instance_index);
        @if(ACTOR_PREVIOUS_POSE)
        let p = previous;
        @else
        let p = v.position;
        out.previous_world_position = mesh_functions::mesh_position_local_to_world(old,vec4(p,1.0));
    }
    return out;
}
