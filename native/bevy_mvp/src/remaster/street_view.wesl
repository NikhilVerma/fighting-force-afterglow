// City fragment and camera prepass must agree down to the same sample.
// A light's shadow view never uses this test.
import bevy_pbr::render::mesh_view_bindings::view;

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<storage, read> street: array<vec4<f32>>;

fn city_time() -> vec2<f32> {
    return street[0].xy;
}

fn cover(q: vec3<f32>, bounds: vec4<f32>, limit: vec4<f32>) -> f32 {
    if q.z >= limit.x { return 0.0; }
    // A rounded silhouette in angular units. Use the same feather
    // at the sides and at the boots, independent of pose and aspect.
    let delta = abs(q.xy - bounds.xy) - bounds.zw + vec2(limit.w);
    let outside = length(max(delta, vec2(0.0))) - limit.w;
    let edge = 1.0 - smoothstep(0.0, 0.255, outside * limit.z);
    return edge * smoothstep(0.0, 0.88, (limit.x - q.z) * limit.y);
}

fn opening(pos: vec3<f32>, tag: u32, pixel: vec2<f32>) -> f32 {
    if (tag & 255u) == 26u || street[2].x == 0.0 { return 0.0; }
    let eye = (view.view_from_world * vec4(pos, 1.0)).xyz;
    let q = vec3(eye.xy / max(-eye.z, 0.001), -eye.z);
    let gap = max(cover(q, street[1], street[2]), cover(q, street[3], street[4]));
    // Behind the feather the normal buffer belongs to the road. Its AO,
    // contact shadows and motion differ from the foreground wall's. Cross
    // that change of surface over the first few percent of the fade.
    // Both passes use identical stationary screen coordinates, even
    // without TAA. The rest of the edge is continuous alpha.
    if gap > 0.0 && gap < 0.12 {
        let threshold = fract(52.982 * fract(dot(floor(pixel), vec2(0.06711056, 0.00583715))));
        if gap < threshold * 0.12 { return 0.0; }
    }
    return gap;
}
