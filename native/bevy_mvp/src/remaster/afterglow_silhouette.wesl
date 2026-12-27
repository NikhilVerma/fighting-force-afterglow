import bevy_pbr::render::forward_io::VertexOutput;
@if(NORMAL_PREPASS)
import bevy_pbr::render::mesh_view_bindings::normal_prepass_texture;

// Draw only behind a closer opaque surface. actor_prepass marks the
// player's visible fragments, so a rear sleeve cannot ink the chest.
// Reuse the normal buffer instead of reading vertices on the CPU.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    @if(NORMAL_PREPASS) {
        let coverage = textureLoad(normal_prepass_texture,vec2<i32>(in.position.xy),0).a;
        if coverage < 0.15 || abs(coverage - 2.0/3.0) < 0.14 { discard; }
    }
    @else {
        discard;
    }
    let p = in.position.xy;
    let row = fract((p.y + 0.48*p.x) / 8.0);
    // Opaque strokes with gaps. A second triangle at the same pixel prints
    // exactly the same color, even on the two-sided legacy actor meshes.
    if row > 0.48 { discard; }
    let tint = mix(vec3(0.97,0.19,0.038),vec3(1.52,0.91,0.21),smoothstep(0.11,0.36,row));
    let color = select(vec3(0.012,0.006,0.040), tint, row>0.13);
    return vec4(color,1.);
}
