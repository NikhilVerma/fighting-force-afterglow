// All positions and native reverse Z belong to the same Bevy camera. Source
// depth is retained on the CPU only to determine the translucent painter order.
struct Vertex {
    // Target XY are normalized with a top-left origin.
    xy_depth_reciprocal_w: vec4<f32>,
    texture_uv: vec4<f32>,
    encoded_rgba: vec4<f32>,
};

struct Polygon {
    fan: array<Vertex, 4>,
};

struct RasterVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) texture_uv: vec2<f32>,
    @location(1) @interpolate(linear) encoded_rgba: vec4<f32>,
};

@group(0) @binding(0) var frame: texture_2d<f32>;
@group(1) @binding(0) var shared_depth: texture_depth_2d;
@group(1) @binding(1) var<storage, read> polygons: array<Polygon>;
@group(2) @binding(0) var surface: texture_2d<f32>;
@group(2) @binding(1) var surface_sampler: sampler;

fn to_encoded(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055,
                  c * 12.92, c <= vec3(0.0031308));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((max(c, vec3(0.0)) + 0.055) / 1.055, vec3(2.4)),
                  c / 12.92, c <= vec3(0.04045));
}

@vertex
fn fullscreen_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let positions = array<vec2<f32>, 3>(
        vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0),
    );
    return vec4(positions[index], 0.0, 1.0);
}

@fragment
fn encode_scene(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = textureLoad(frame, vec2<i32>(position.xy), 0);
    return vec4(to_encoded(pixel.rgb), pixel.a);
}

@fragment
fn decode_scene(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = textureLoad(frame, vec2<i32>(position.xy), 0);
    return vec4(to_linear(pixel.rgb), pixel.a);
}

@vertex
fn polygon_vertex(
    @builtin(vertex_index) index: u32,
    @builtin(instance_index) instance: u32,
) -> RasterVertex {
    // A flat tapered fan may repeat its final vertex. The second triangle is
    // then degenerate and standard GPU rasterization emits no fragments.
    let fan_indices = array<u32, 6>(0, 1, 2, 0, 2, 3);
    let vertex = polygons[instance].fan[fan_indices[index]];
    let coordinates = vertex.xy_depth_reciprocal_w;
    let w = 1.0 / coordinates.w;
    let ndc = vec3(2.0 * coordinates.x - 1.0, 1.0 - 2.0 * coordinates.y, coordinates.z);
    return RasterVertex(vec4(ndc * w, w), vertex.texture_uv.xy, vertex.encoded_rgba);
}

@fragment
fn draw_polygon(input: RasterVertex) -> @location(0) vec4<f32> {
    // Read the opaque shared depth from the identical camera target. Translucent
    // polygons are ordered and do not write new depth.
    let opaque = textureLoad(shared_depth, vec2<i32>(input.position.xy), 0);
    if input.position.z < opaque {
        discard;
    }
    let texel = textureSample(surface, surface_sampler, input.texture_uv);
    return vec4(to_encoded(texel.rgb) * input.encoded_rgba.rgb, texel.a * input.encoded_rgba.a);
}
