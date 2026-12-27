@group(0) @binding(0) var current_texture: texture_2d<f32>;
@group(0) @binding(1) var history_texture: texture_2d<f32>;
@group(0) @binding(2) var motion_texture: texture_2d<f32>;
@group(0) @binding(3) var depth_texture: texture_depth_2d;
@group(0) @binding(4) var nearest_sampler: sampler;

struct Output {
    @location(0) screen: vec4<f32>,
    @location(1) history: vec4<f32>,
};

// Color comparisons take place in a bounded perceptual range; output and
// history remain linear HDR so lighting is not irreversibly tone mapped.
fn perceptual(color: vec3<f32>) -> vec3<f32> {
    let positive = max(color, vec3(0.0));
    return positive / (vec3(1.0) + positive);
}

@fragment
fn fragment(@location(0) uv: vec2<f32>) -> Output {
    let current = textureSample(current_texture, nearest_sampler, uv);
    let current_depth = textureSample(depth_texture, nearest_sampler, uv);
    let dimensions = vec2<f32>(textureDimensions(current_texture));
    let motion = textureSample(motion_texture, nearest_sampler, uv).xy;
    let history_uv = uv - motion;
    let within_screen = all(history_uv >= vec2(0.0)) && all(history_uv <= vec2(1.0));
    let previous = textureSample(history_texture, nearest_sampler, clamp(history_uv, vec2(0.0), vec2(1.0)));

    var low = perceptual(current.rgb);
    var high = low;
    for (var y: i32 = -1; y <= 1; y = y + 1) {
        for (var x: i32 = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) / dimensions;
            let neighbor = perceptual(textureSample(current_texture, nearest_sampler, clamp(uv + offset, vec2(0.0), vec2(1.0))).rgb);
            low = min(low, neighbor);
            high = max(high, neighbor);
        }
    }

    let previous_perceptual = perceptual(previous.rgb);
    let current_perceptual = perceptual(current.rgb);
    let previous_clipped = clamp(previous_perceptual, low - vec3(0.012), high + vec3(0.012));
    let color_change = length(previous_perceptual - current_perceptual);
    let clip_amount = length(previous_perceptual - previous_clipped);
    let depth_change = abs(previous.a - current_depth);
    let pixel_motion = length(motion * dimensions);
    let disoccluded = depth_change > max(0.0005, current_depth * 0.05);
    // An actor can change shape without a correct per-vertex motion vector.
    // Reject that history from the current 3x3 color envelope and depth.
    let reject = !within_screen || disoccluded || pixel_motion > 1.5 || color_change > 0.045 || clip_amount > 0.018;
    var history_weight = 0.58;
    if reject { history_weight = 0.0; }

    let filtered = mix(current.rgb, previous.rgb, history_weight);
    var out: Output;
    out.screen = vec4(filtered, current.a);
    out.history = vec4(filtered, current_depth);
    return out;
}
