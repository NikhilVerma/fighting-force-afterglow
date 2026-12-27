import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

@if(!BINDLESS && VERTEX_UVS_A && VERTEX_UVS_B)
import bevy_pbr::render::pbr_bindings::{base_color_texture, base_color_sampler};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

fn encode(rgb: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(max(rgb, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055,
                  rgb * 12.92, rgb <= vec3(0.0031308));
}

fn decode(rgb: vec3<f32>) -> vec3<f32> {
    return select(pow((rgb + 0.055) / 1.055, vec3(2.4)),
                  rgb / 12.92, rgb <= vec3(0.04045));
}

fn signed_byte(packed: u32, offset: u32) -> i32 {
    let value = i32((packed >> offset) & 255u);
    return select(value, value - 256, value >= 128);
}

// UV1 comes from fighter_rig::Region. Reversed copies and texture islands
// retain their own paint but share the same garment response.
struct Finish {
    skin: f32,
    face: f32,
    fabric: f32,
    hide: f32,
    cavity: f32,
}

fn finish_at(paint: vec3<f32>, surface: vec2<f32>) -> Finish {
    let region = u32(round(surface.x));
    let head = select(0.0, 1.0, region == 1u);
    let woven = select(0.0, 1.0, region >= 4u && region <= 6u);
    let boot = select(0.0, 1.0, region == 3u || region == 7u);
    let guard = select(0.0, 1.0, region == 2u);
    // Some gloves and vests include painted bare skin in the same tile.
    // Use relative chroma so dark complexions also get the warm bounce.
    let chroma = (paint.rg - paint.gb) / (paint.r + 0.034);
    let skin = smoothstep(0.07, 0.33, chroma.x) * smoothstep(0.02, 0.16, chroma.y)
        * (1.0 - max(woven, boot));
    let dark = 1.0 - smoothstep(0.055, 0.29, dot(paint, vec3(0.2126,0.7152,0.0722)));
    let hide = max(boot, guard * dark * (1.0 - skin));
    let fabric = max(woven, (1.0 - head) * (1.0 - skin) * (1.0 - hide) * 0.62);
    return Finish(skin, head, fabric, hide, clamp(surface.y, 0.0, 1.0));
}

// A painted key and a broad sky fill keep faces legible on the shaded side.
// Rough cloth scatters grazing light, leather has a tight highlight, and
// skin picks up warm light along the terminator without bleaching dark eyes.
fn fighter_ink(albedo: vec3<f32>, radiance: vec3<f32>, normal: vec3<f32>, view: vec3<f32>, f: Finish) -> vec3<f32> {
    let luma = vec3(0.2126, 0.7152, 0.0722);
    let paint = max(albedo, vec3(0.0));
    let pigment = dot(paint, luma);
    let n = normalize(normal + vec3(0.0,0.00001,0.0));
    let key = normalize(vec3(0.55,0.80,0.93));
    let light = dot(n, key);
    let direct = dot(max(radiance, vec3(0.0)), luma) / (pigment + 0.024);
    let shadow = smoothstep(0.10, 0.45, direct);
    let sky = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let band = smoothstep(-0.04, 0.24, light) * shadow;
    let nv = clamp(abs(dot(n, view)), 0.0, 1.0);
    let edge = 1.0 - nv;
    let hue = mix(vec3(0.84,0.91,1.06), vec3(1.21,1.02,0.91), f.skin);
    let shade = mix(vec3(0.56,0.40,0.65), vec3(0.84,0.96,1.12), sky);
    let fill = mix(shade, vec3(1.14,1.05,0.91), band);
    let stroke = pow(paint, vec3(0.82)) * hue;
    let scatter = (1.0 - smoothstep(0.04,0.6,abs(light))) * f.skin;
    let warm = vec3(0.26,0.052,0.031) * scatter;
    let portrait = vec3(0.34,0.29,0.22) * f.face * (0.44 + 0.56 * nv);
    let folds = mix(vec3(1.0),vec3(0.70,0.61,0.68),f.cavity * (1.0 - 0.55*band));
    // A broad reflected sky is strongest on surfaces facing away from
    // the sun. Preserve local contrast on cloth and lift only shaded skin.
    let away = 1.0 - smoothstep(-0.42,0.45,light);
    let wrap = (0.21 + 0.79*sky) * away * (1.0-0.64*f.cavity);
    let bounce = mix(vec3(0.19,0.34,0.49),vec3(0.40,0.31,0.32),f.skin);
    let base = (stroke * (fill * 0.91 + portrait + warm + bounce*wrap)
        + radiance * 0.53) * folds;

    let rim = mix(vec3(0.08,0.52,1.10), vec3(1.60,0.67,0.19), smoothstep(-0.23,0.53,light));
    let grazing = smoothstep(0.43,0.86,edge);
    let strength = (0.14 + 0.88 * sky) * (0.48 + 0.82 * sqrt(pigment));
    let outline = rim * strength * (0.48*edge*edge*edge + 0.81*grazing) * (1.0-0.42*f.face);
    let sheen = vec3(0.090,0.17,0.29) * f.fabric * edge*edge * (0.18+0.82*sky);
    let half_vec = normalize(view + key + vec3(0.0,0.00001,0.0));
    let spec = max(0.0, dot(n, half_vec));
    let glint = pow(spec, 38.0) * (0.10 + 0.43*f.skin - 0.08*f.fabric)
        + smoothstep(0.925,0.97,spec) * 0.55 * f.hide;
    let fleck = vec3(1.0,0.66,0.41) * glint * (0.20+0.80*shadow);
    return base + (outline + sheen + fleck) * (1.0 - 0.55*f.cavity);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

    var input = pbr_input_from_standard_material(in, is_front);
    input.material.base_color = alpha_discard(
        input.material.flags, input.material.alpha_cutoff, input.material.base_color);

    // 427180's diffuse and additive bytes operate in display color space.
    // The signed bytes remain per instance even when multiple actors share
    // the same base texture, material and draw batch.
    let tag = get_tag(in.instance_index);
    let has_source_rgb = (tag & (1u << 24u)) != 0u;
    let signed = vec3(signed_byte(tag, 0u), signed_byte(tag, 8u), signed_byte(tag, 16u));
    let diffuse = select(vec3(255),
                         select((254 + signed * 2) & vec3(255), vec3(255), signed > vec3(0)),
                         has_source_rgb);
    let additive = select(vec3(0), max(signed, vec3(0)) >> vec3(1u), has_source_rgb);
    let styled = (tag & (1u << 25u)) != 0u;
    var surface = vec2(0.0);
    @if(VERTEX_UVS_B)
    surface = in.uv_b;
    var albedo = input.material.base_color.rgb;
    @if(!BINDLESS && VERTEX_UVS_A && VERTEX_UVS_B) {
        // Restore just the painted brows, mouth and hairline lost to
        // filtering. A real mip is available on the padded modern atlas.
        if styled && round(surface.x) == 1.0 && textureNumLevels(base_color_texture) > 1u {
            let soft = textureSampleLevel(base_color_texture, base_color_sampler, in.uv, 1.0).rgb;
            let detail = clamp((albedo - soft) * 0.66, -0.30 * albedo, 0.25 * albedo);
            albedo = clamp(albedo + detail, vec3(0.0), vec3(1.0));
        }
    }
    let encoded_diffuse = encode(albedo) * vec3<f32>(diffuse) / 255.0;
    input.material.base_color = vec4(decode(encoded_diffuse), input.material.base_color.a);

    var color = input.material.base_color;
    let lit = (input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u;
    if lit {
        let finish = finish_at(albedo, surface);
        if styled {
            input.material.perceptual_roughness = clamp(input.material.perceptual_roughness *
                (0.69 + 0.23*finish.fabric - 0.12*finish.skin - 0.29*finish.hide), 0.25, 0.97);
            input.material.reflectance = vec3(0.45 - 0.12*finish.fabric + 0.10*finish.hide);
        }
        color = apply_pbr_lighting(input);
        if styled {
            color = vec4(fighter_ink(input.material.base_color.rgb,color.rgb,input.N,input.V,finish),color.a);
        }
    }
    if any(additive > vec3(0)) {
        var encoded = encode(color.rgb) + vec3<f32>(additive) / 255.0;
        if !lit {
            encoded = clamp(encoded, vec3(0.0), vec3(1.0));
        }
        color = vec4(decode(encoded), color.a);
    }

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(input, color);
    return out;
}
