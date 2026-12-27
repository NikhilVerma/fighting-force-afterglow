struct Billboard {
    rect: vec4<f32>,
    uv: vec4<f32>,
    parameters: vec4<f32>,
    positions: array<vec4<f32>,4>,
    uvs: array<vec4<f32>,4>,
    colors: array<vec4<f32>,4>,
};
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var atlas_sampler: sampler;
@group(0) @binding(4) var<storage, read> billboards: array<Billboard>;

fn to_encoded(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3(0.0031308));
}
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((max(c, vec3(0.0)) + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}
fn cross2(a: vec2<f32>, b: vec2<f32>) -> f32 { return a.x*b.y-a.y*b.x; }
fn barycentric(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>,c:vec2<f32>)->vec3<f32>{
    let denominator=cross2(b-a,c-a);
    if denominator == 0.0 { return vec3<f32>(-1.0); }
    let second=cross2(p-a,c-a)/denominator;
    let third=cross2(b-a,p-a)/denominator;
    return vec3<f32>(1.0-second-third,second,third);
}
@fragment
fn fragment(@location(0) uv: vec2<f32>, @builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let background = textureLoad(scene, pixel, 0);
    let world_depth = textureLoad(depth, pixel, 0);
    var color = to_encoded(background.rgb);
    var changed = false;
    for (var i = 0u; i < arrayLength(&billboards); i += 1u) {
        let sprite = billboards[i];
        let local = (uv - sprite.rect.xy) / sprite.rect.zw;
        if any(local < vec2(0.0)) || any(local > vec2(1.0)) { continue; }
        var fragment_depth=sprite.parameters.x;
        var sample_uv=mix(sprite.uv.xy,sprite.uv.zw,local);
        var diffuse=vec4<f32>(1.0,1.0,1.0,sprite.parameters.y);
        if sprite.parameters.z != 0.0 {
            var covered=false;
            //Keep original clipped fan order, including a rotated first corner.
            for(var triangle=0u;triangle<2u;triangle+=1u){
                let first=sprite.positions[0];
                let second=sprite.positions[triangle+1u];
                let third=sprite.positions[triangle+2u];
                let weights=barycentric(uv,first.xy,second.xy,third.xy);
                if any(weights<vec3<f32>(0.0)){continue;}
                let rhw=weights.x*first.w+weights.y*second.w+weights.z*third.w;
                if rhw<=0.0{continue;}
                sample_uv=(weights.x*sprite.uvs[0].xy*first.w+
                    weights.y*sprite.uvs[triangle+1u].xy*second.w+
                    weights.z*sprite.uvs[triangle+2u].xy*third.w)/rhw;
                fragment_depth=1.0-dot(weights,vec3<f32>(first.z,second.z,third.z));
                diffuse=weights.x*sprite.colors[0]+weights.y*sprite.colors[triangle+1u]+weights.z*sprite.colors[triangle+2u];
                covered=true;break;
            }
            if !covered{continue;}
        }
        if fragment_depth < world_depth {continue;}
        let texel = textureSampleLevel(atlas, atlas_sampler, sample_uv, 0.0);
        let alpha = texel.a * diffuse.a;
        if alpha <= 0.0 { continue; }
        color = mix(color, to_encoded(texel.rgb)*diffuse.rgb, alpha);
        changed = true;
    }
    if !changed { return background; }
    return vec4(to_linear(color), background.a);
}
