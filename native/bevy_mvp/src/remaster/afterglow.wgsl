// The view prefix uses the same matrices as the Bevy main pass, including
// its mirrored PC projection. Reconstruct positions in the actual world.
struct Camera {
    clip_from_world: mat4x4<f32>,
    unjittered_clip_from_world: mat4x4<f32>,
    world_from_clip: mat4x4<f32>,
    world_from_view: mat4x4<f32>,
};
struct Art {
    scene: vec4<f32>,
    sun: vec4<f32>,
    probe: vec4f,
    lights: array<vec4f, 16>,
    vehicles: array<vec4f, 8>,
    feet: array<vec4f, 24>,
    wakes: array<vec4f, 16>,
    ground_relief: f32,
    living_city: f32,
    drains: array<vec4f, 4>,
};
@group(0) @binding(0) var scene_color: texture_2d<f32>;
@group(0) @binding(1) var depth_buffer: texture_depth_2d;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var linear_samp: sampler;
@group(0) @binding(4) var<uniform> camera: Camera;
@group(0) @binding(5) var<uniform> art: Art;
@group(0) @binding(6) var ibl: texture_cube<f32>;

// The material pass uses this same prefiltered cube, fixed in the world.
// Mips progress from mirror reflection to the widest GGX lobe.
fn radiance(dir: vec3f, rough: f32) -> vec3f {
    let rotated = vec3f(art.probe.x*dir.x + art.probe.y*dir.z,
        dir.y, art.probe.x*dir.z - art.probe.y*dir.x);
    return textureSampleLevel(ibl, linear_samp, rotated, rough * 7.).rgb * art.probe.z;
}

fn color_at(uv: vec2f) -> vec3f {
    return textureSampleLevel(scene_color, linear_samp, uv, 0.0).rgb;
}
fn world(uv: vec2f, depth: f32) -> vec3f {
    let h = camera.world_from_clip * vec4f(uv * vec2f(2.,-2.) + vec2f(-1.,1.), max(0.00001,depth),1.);
    return h.xyz / h.w;
}
const luma = vec3f(0.2126,0.7152,0.0722);
const ember = vec3f(1.0,0.24,0.055);
const twilight = vec3f(0.033,0.056,0.178);

fn hash(p: vec2f) -> f32 {
    var v = fract(p.xyx * vec3f(0.1031,0.1030,0.0973));
    v += dot(v,v.yzx + 33.33);
    return fract((v.x+v.y)*v.z);
}
fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f*f*(3.-2.*f);
    let a = mix(hash(i),hash(i+vec2f(1.,0.)),s.x);
    let b = mix(hash(i+vec2f(0.,1.)),hash(i+1.),s.x);
    return mix(a,b,s.y);
}
fn clouds(p: vec2f) -> f32 {
    return 0.56*noise(p) + 0.28*noise(p*2.17+19.) + 0.16*noise(p*5.43+41.);
}
fn pixel(uv: vec2f) -> vec2i {
    let size = vec2i(textureDimensions(depth_buffer));
    return clamp(vec2i(vec2f(size)*uv),vec2i(0),size-1);
}
fn depth_at(uv: vec2f) -> f32 { return textureLoad(depth_buffer,pixel(uv),0); }
fn normal_at(p: vec2i) -> vec3f { return textureLoad(normals,p,0).xyz*2.-1.; }
fn project(p: vec3f) -> vec3f {
    let h = camera.clip_from_world * vec4f(p,1.);
    return h.xyz / max(0.0001,h.w)*vec3f(0.5,-0.5,1.) + vec3f(0.5,0.5,0.);
}
fn edge_fade(uv:vec2f) -> f32 {
    let d=min(uv,vec2f(1.)-uv);
    return smoothstep(0.0,0.065,min(d.x,d.y));
}

fn horizon(ray:vec3f) -> vec3f {
    let y=max(0.,ray.y);
    let sunset=exp(-7.8*y);
    let glint=pow(clamp(dot(normalize(ray.xz),normalize(art.sun.xz)),0.,1.),12.);
    return mix(twilight,vec3f(1.0,0.197,0.048),sunset) + glint * vec3f(0.95,0.35,0.124) * sunset;
}

// Angular coordinates keep the distant city locked to the same direction
// through the mirrored PC projection. A common seam wraps all the buildings.
fn skyline_layer(sky:vec3f, angle:f32, h:f32, count:f32, lift:f32, height:f32, far:f32) -> vec3f {
    let x=fract(angle)*count;
    let block=floor(x);
    let cell=fract(x);
    let id=vec2f(block,count);
    let a=hash(id);
    let b=hash(id+24.);
    let c=hash(id+36.);
    let width=0.265+0.208*a;
    let q=abs(cell-0.5);
    let roof=lift+height*(b*b*0.73+0.27*c);
    let setback=(0.011+0.025*c)*step(0.61,a)*step(q,0.24);
    let penthouse=step(q,0.082)*0.011;
    let aerial=step(0.62,c)*step(q,0.014)*0.037;
    let ceiling=roof+setback+penthouse+aerial;
    if h>ceiling || q>width { return sky; }
    let side=smoothstep(0.236+0.53*b,0.25+0.53*b,cell);
    let column=floor(12.+9.*c);
    let row=floor(h*174.);
    let pane=vec2f(cell*column,h*174.);
    let st=fract(pane);
    let index=floor(pane)+id*20.;
    let variation=hash(index);
    let room=hash(vec2f(row,block));
    let on=step(0.71,hash(index+8.)*0.63+0.37*room);
    let windows=step(0.27,st.x)*step(0.29,st.y)*step(st.y,0.67);
    let structure=mix(vec3f(0.014,0.019,0.067),vec3f(0.076,0.049,0.128),side);
    let horizon_light=vec3f(0.28,0.078,0.113)*(1.-smoothstep(0.,0.139,h));
    let body=structure+vec3f(0.033,0.017,0.15)*(b*0.43 + a*0.4)+horizon_light;
    let neon=mix(vec3f(0.12,0.57,1.7),vec3f(2.6,0.14,0.13),step(0.6,c));
    let hotel=step(0.79,b)*step(0.5,c)*step(0.97,fract(pane.y/5.0));
    let crown=step(0.44,a)*step(0.,roof-h)*(1.-smoothstep(0.0008,0.0027,abs(roof-h-0.004)));
    let stream=(1.-smoothstep(0.007,0.026,abs(q-width+0.056)))*step(a,0.32);
    let trim=neon*(crown*0.33+stream*0.36+hotel*0.42);
    let lit=mix(vec3f(0.33,0.71,1.0),vec3f(1.8,0.67,0.23),step(0.44,b*0.68+variation*0.32));
    let moving=sin(art.scene.x*0.41+variation*27.+row*3.3);
    let occupancy=1.-art.living_city*step(0.84,variation)*smoothstep(0.69,0.8,moving);
    let light=lit*windows*on*(0.38+variation)*step(h,roof-0.005)*occupancy;
    let tip=step(0.01,aerial)*smoothstep(ceiling-0.006,ceiling,h);
    let tower=body+trim+light+tip*vec3f(4.,0.031,0.021);
    return mix(tower,sky*0.66+vec3f(0.10,0.013,0.038),far*0.84);
}

// An open ceiling in a map without a sky used to show the black clear
// color. Continue the visible structure on a fixed world plane, only in
// empty pixels. The lights converge in perspective as the camera moves.
fn canopy(eye:vec3f,ray:vec3f) -> vec3f {
    // The upper edge of the indoor wall panels and pillar capitals
    // lies about 790 model units above the floor.
    let t=max(0.48,3.14-eye.y)/max(ray.y,0.001);
    let local=(eye+ray*t).xz;
    let tile=abs(fract(local/vec2f(3.0,3.5))-0.5);
    let bay=hash(floor(local/vec2f(3.0,3.5)));
    let beam=smoothstep(0.428,0.46,max(tile.x,tile.y));
    let slat=smoothstep(0.92,0.99,fract(local.x*2.0));
    let trough=1.-smoothstep(0.01,0.064,abs(tile.x-0.075));
    let panel=trough*(1.-smoothstep(0.28,0.31,tile.y));
    let light=mix(vec3f(0.25,1.22,2.86),vec3f(3.7,1.42,0.36),step(0.66,bay));
    let metal=vec3f(0.031,0.056,0.088)*(0.84+bay*0.35)*(1.-beam*0.78-slat*0.17);
    let field=metal+light*panel*(0.63+0.37*bay);
    return mix(field,vec3f(0.016,0.041,0.096),smoothstep(12.,36.,t));
}

// Behind the foreground towers an elevated line carries two directions of
// traffic. Longitude is periodic, including the lane movement at the seam.
fn viaduct(back: vec3f, u:f32, h:f32) -> vec3f {
    let longitude=u*6.28318531;
    let deck=0.031+0.006*sin(3.*longitude+1.5);
    let y=h-deck;
    if y > 0.019 || y < -0.052 {return back;}
    let pier=abs(fract(u*92.)-0.5);
    let bridge=vec3f(0.064,0.044,0.105);
    if y < -0.006 {
        if pier<0.036+0.14*smoothstep(-0.012,-0.006,y) {return mix(back,bridge,0.87);}
        return back;
    }
    if y<0.0 {
        let edge=smoothstep(-0.002,0.,y);
        return mix(back,bridge+vec3f(0.2,0.034,0.045)*edge,0.92);
    }
    var c=back;
    for (var lane=0;lane<2;lane++) {
        let x=fract(u*vec2f(164.,193.)[lane]+art.scene.x*vec2f(-0.87,1.2)[lane]);
        let band=y-f32(lane)*0.004;
        let shape=0.004+0.003*(1.-smoothstep(0.06,0.16,abs(x-0.5)));
        if band<shape && band>0. && abs(x-0.5)<0.204 {c=mix(c,bridge,0.92);}
        let lamp=vec2f((x-select(0.695,0.310,lane==1))*0.033,band-0.0022);
        let tint=select(vec3f(2.15,0.12,0.035),vec3f(1.57,1.28,0.81),lane==1);
        c+=tint*exp(-dot(lamp,lamp)*399000.);
    }
    return c;
}

fn skyline(source:vec3f,ray:vec3f) -> vec3f {
    if art.probe.w > 0.5 {
        // Keep the PC panorama's terrain and scroll. Light the upper sky
        // from the actual cloudy HDR and fade distant, dark seams into air.
        let sky = radiance(vec3f(ray.x, max(0.035,ray.y), ray.z), 0.025);
        let clear = smoothstep(0.085,0.34,dot(source,luma));
        let horizon = exp(-abs(ray.y)*9.0);
        let mist = vec3f(0.29,0.46,0.59);
        let distant = mix(source,mist,(1.-clear)*horizon*0.47);
        return mix(distant, sky*1.24, clear*smoothstep(-0.04,0.19,ray.y)*0.90);
    }
    if art.scene.z<0.003 {return source;}
    let theta=atan2(ray.x,ray.z);
    let u=theta/6.28318531+0.5;
    let h=ray.y/max(0.02,length(ray.xz));
    let h0=clamp(h,0.,1.);
    let cloud_uv=normalize(ray.xz)*3.9+vec2f(h0*0.64,h0*18.5);
    let texture=clouds(cloud_uv+vec2f(art.scene.x*0.0045,0.))+noise(cloud_uv*4.18)*0.1;
    let glow=1.-smoothstep(0.01,0.32,h0+0.095*(texture-0.46));
    let cloud_mask=smoothstep(0.47,0.694,texture)*smoothstep(0.045,0.25,h);
    let sun=normalize(vec3f(art.sun.x,0.154,art.sun.z));
    let halo=distance(ray,sun);
    let air=mix(vec3f(0.096,0.025,0.32),vec3f(1.68,0.104,0.035),glow);
    let plume=mix(vec3f(0.021,0.023,0.103),vec3f(0.53,0.074,0.135),glow);
    let sky=mix(air,plume,cloud_mask)+vec3f(1.85,0.39,0.068)*glow*glow*glow;
    let disk=1.-smoothstep(0.045,0.047,halo);
    let rim=exp(-10.*halo)*vec3f(2.15,1.21,0.28);
    var mural=sky+rim+disk*vec3f(3.0,2.15,0.9);
    mural=skyline_layer(mural,u+0.54,h,121.,0.028,0.202,0.72);
    mural=skyline_layer(mural,u+0.15,h,76.,0.026,0.179,0.35);
    if art.living_city>0.5 {mural=viaduct(mural,u,h);}
    mural=skyline_layer(mural,u,h,49.,0.009,0.141,0.05);
    let horizon_haze=exp(-27.*max(h,0.0));
    mural+=vec3f(0.31,0.095,0.082)*horizon_haze+rim*0.13;
    // Keep the original panorama's light and color in the haze.
    mural+=min(source,vec3f(1.5))*vec3f(0.076,0.056,0.094);
    return mix(source,mural,art.scene.z);
}

// Spread the reflected image farther as the ray travels over rough
// pavement. A fixed, normalized kernel stays stable as the camera moves.
fn reflected_color(uv: vec2f, travel: f32, roughness: f32) -> vec3f {
    let size = vec2f(textureDimensions(scene_color));
    let radius = roughness * (0.004 + min(0.016, travel * 0.006));
    let dx = vec2f(radius * size.y / size.x, 0.);
    // A longer vertical footprint softens the reflected silhouette.
    let dy = vec2f(0., radius * 1.6);
    let core = color_at(uv);
    let mid = color_at(uv + 0.51*dx) + color_at(uv - 0.51*dx)
        + color_at(uv + 0.51*dy) + color_at(uv - 0.51*dy);
    let wide = color_at(uv + dx + dy) + color_at(uv - dx + dy)
        + color_at(uv - dx - dy) + color_at(uv + dx - dy);
    return 0.24 * core + 0.13 * mid + 0.06 * wide;
}

// Reflect the actual visible geometry, including moving characters. The
// sample is valid only when the ray enters a surface from its visible side.
fn reflection(origin:vec3f, direction:vec3f, roughness:f32) -> vec4f {
    var last_t = 0.0;
    var t = 0.085;
    var front = true;
    for (var i = 0; i < 23; i++) {
        let s = project(origin + direction*t);
        if min(s.x,s.y) < 0.0 || max(s.x,s.y)>1.0 || s.z<=0.0 { break; }
        let z = depth_at(s.xy);
        if front && z>s.z {
            var a=last_t;
            var b=t;
            for(var j=0; j<4; j++){
                let h=(a+b)*0.5;
                let test=project(origin+direction*h);
                if depth_at(test.xy)>test.z {b=h;} else {a=h;}
            }
            let hit=project(origin+direction*b);
            // Test thickness in metres. A fixed depth-buffer epsilon smears
            // silhouettes across distant walls on a reversed-Z projection.
            let at=world(hit.xy,depth_at(hit.xy));
            let gap=distance(at,origin+direction*b);
            let tolerance=0.062+0.021*b;
            let side=dot(normal_at(pixel(hit.xy)),-direction);
            let confidence=(1.-smoothstep(tolerance,2.*tolerance,gap))
                * smoothstep(-0.06,0.22,side) * edge_fade(hit.xy)
                * (1.-smoothstep(7.,18.,b));
            if confidence>0.01 {
                return vec4f(reflected_color(hit.xy,b,roughness),confidence);
            }
        }
        front=z<=s.z;
        last_t=t;
        t+=0.087+t*0.17;
    }
    return vec4f(0.);
}

// Water displacement only on the actual pavement pixels. The two fronts
// perturb both the reflected geometry and its sunset highlight.
// A small field of drops with world-fixed landing points. The falling
// streak and the expanding crown share a clock, cell and impact position.
fn rain_cell(cell:vec2f) -> vec4f {
    let seed = hash(cell+2.5);
    let landing = (cell+0.22+0.56*vec2f(seed,hash(cell+91.)))*0.54;
    let cycle = 0.97+0.53*hash(cell+17.);
    return vec4f(landing,fract(art.scene.x*cycle+seed*11.0),cycle);
}

fn disturbance(p:vec2f, grain:f32) -> vec3f {
    var slope=vec2f(0.);
    var crests=0.;
    for (var i=0u;i<16u;i++){
        let wake=art.wakes[i];
        if wake.w==0. {break;}
        let delta=p-wake.xy;
        let d2=dot(delta,delta);
        if d2>0.84 {continue;}
        let dist=sqrt(d2);
        let phase=wake.z;
        let crest=dist-(0.057+0.67*phase)+0.014*grain;
        let amp=wake.w*(1.-phase)*(1.-phase)*smoothstep(0.,0.04,phase);
        let outer=exp(-1450.*crest*crest);
        let inner=exp(-1950.*(crest+0.081)*(crest+0.081));
        let tangent=delta/max(dist,0.005);
        slope+=tangent*amp*(outer-inner*0.6);
        crests+=amp*(outer+0.45*inner)*(0.61+0.32*tangent.x+grain*0.31);
    }
    if art.living_city > 0.5 {
        let drop=rain_cell(floor(p/0.54));
        let age=drop.z/drop.w;
        if age<0.34 {
            let dir=p-drop.xy;
            let d=length(dir);
            let radius=0.012+0.32*age;
            let front=d-radius;
            let wave=exp(-12900.*front*front);
            let rear=exp(-16100.*(front+0.022)*(front+0.022));
            let amp=(1.-smoothstep(0.02,0.34,age));
            slope+=dir/max(d,0.001)*(wave-rear*0.55)*amp*0.36;
            crests+=amp*(wave*0.26+0.12*rear);
        }
    }
    return vec3f(slope,crests);
}

fn wet_surface(color: vec3f, point: vec3f, normal: vec3f) -> f32 {
    let asphalt=(1.-smoothstep(0.05,0.26,abs(point.y))) * smoothstep(0.945,0.99,abs(normal.y));
    let grass=smoothstep(0.005,0.055,color.g-max(color.r*0.84,color.b*1.1));
    return asphalt*art.scene.z*(1.-grass);
}

fn pooled_water(p: vec2f) -> f32 {
    return clouds(p*vec2f(0.60,0.96));
}

// The forward BRDF already contains the HDR probe. Replace part of that
// response with the local hit instead of adding a second mirror on top.
// Approximate Smith masking and shadowing of a reflected direction.
// A broad lobe at grazing incidence should not turn grit into a mirror.
fn visibility_ggx(cosine:f32, roughness:f32) -> f32 {
    let nv=clamp(cosine,0.,1.);
    let k=0.5*roughness*roughness;
    let g=nv/max(nv*(1.-k)+k,0.0001);
    return g*g;
}

fn fresnel(f0: f32, nv:f32, roughness:f32) -> f32 {
    let f = 1.-clamp(nv,0.,1.);
    return f0+(max(1.-roughness,f0)-f0)*f*f*f*f*f;
}

// Decode the two 5-bit values from the tagged, opaque city pass. Load
// the same texel as the depth sample so no filtering mixes material IDs.
fn local_reflection(base:vec3f,p:vec3f,n:vec3f,ray:vec3f,d:f32,alpha:f32) -> vec3f {
    var rough=0.36;
    var f0=0.04;
    if alpha >= 0.125 && alpha < 0.5 {
        let low=select(0.125,0.25,alpha>=0.25);
        rough=clamp((alpha/low-1.)*(1024./1023.),0.06,1.);
    } else if alpha >= 0.5 && alpha < 1.0 {
        let code=u32(round((alpha-0.5)*2048.));
        rough=clamp(f32(code>>5u)/31.,0.06,1.);
        let root=f32(code&31u)/31.;
        f0=root*root;
    }
    let nv=abs(dot(n,-ray));
    let weight=fresnel(f0,nv,rough)*visibility_ggx(nv,rough)
        *(1.-smoothstep(8.,17.,d))*(1.-smoothstep(0.35,0.59,rough));
    if weight<0.024 {return base;}
    let r=reflect(ray,n);
    let hit=reflection(p+select(-n,n,dot(n,-ray)>0.)*0.025,r,rough);
    // The forward pass has already integrated the probe, AO, direct
    // lamps and material tint. Replace only the visible Fresnel fraction.
    // Subtracting the unrestricted probe from that *shaded* signal could
    // erase whole colour channels in dark halls.
    return mix(base,hit.rgb,hit.a*weight);
}

fn wet_paving(surface:vec3f, point:vec3f, ray:vec3f, range:f32, ground:vec3f) -> vec3f {
    let p=point.xz;
    // World anchored aggregates and pools keep their place when the camera turns.
    let pools=pooled_water(p);
    let grain=noise(p*105.)-0.5;
    let ripple=clouds(p*vec2f(12.,53.))-0.5;
    let hairline=abs(noise(p*1.4+noise(p*4.6)*0.36)-0.52);
    let crack=(1.-smoothstep(0.001,0.009,hairline))*smoothstep(0.46,0.69,pools);
    // Most rain sits between the grains. Only the deep parts of pools
    // get a smooth surface, for both the car reflection and the sun.
    let water=smoothstep(0.335,0.585,pools+grain*0.062+ripple*0.14);
    let roughness=mix(0.84,0.33,water);
    let waviness=mix(0.053,0.018,water);
    let waves=disturbance(p,grain)*(0.28+0.72*water);
    // A film of rain follows the stone beneath it. Pools level out and
    // keep their own wakes. Ignore flat prepass quantisation and props.
    let coverage=smoothstep(0.00005,0.0003,-point.y)*(1.-smoothstep(0.0025,0.0035,-point.y));
    let slope=ground.xz*max(0.24,coverage*art.ground_relief)*mix(1.,0.07,water);
    let n=normalize(vec3f(waviness*ripple+0.124*waves.x+slope.x,1.,waviness*(noise(p*65.)-0.5)+0.124*waves.y+slope.y));
    let bounced=reflect(ray,n);
    let f=fresnel(0.022,dot(-ray,n),roughness);
    var spec=vec4f(0.);
    if water>0.15 && range<19. {
        spec=reflection(point+vec3f(0.,0.020,0.),bounced,roughness);
    }
    let film=sqrt(water)*f*visibility_ggx(dot(-ray,n),roughness);
    let confidence=spec.a*(1.-smoothstep(12.,19.,range));
    let substrate=surface * (1.+(grain*0.24+ripple*0.17-crack*0.55)*(1.-smoothstep(6.,18.,range)));
    // The thin dielectric layer attenuates the substrate by its reflected
    // fraction. A miss or a screen-edge hit falls back to the filtered
    // light field along the actual, perturbed reflection direction.
    let reflected=mix(radiance(bounced,roughness),spec.rgb,confidence);
    let diffuse=substrate*vec3f(0.68,0.77,0.95)*(0.96-water*0.31);
    let splash=waves.z*vec3f(0.19,0.32,0.49);
    return mix(diffuse,reflected,film)+splash;
}

// Broad underbody shade and tight foot contact. Project onto actual visible
// flooring so there are no free-floating dark quads at steps or walls.
fn contact(p:vec3f) -> f32 {
    var occlusion=0.;
    if abs(p.y)<0.07 {
        for(var i=0u;i<8u;i++){
            let car=art.vehicles[i];
            if dot(car.zw,car.zw)<0.5 { break; }
            let offset=p.xz-car.xy;
            let axis=abs(vec2f(dot(offset,car.zw),dot(offset,vec2f(car.w,-car.z))));
            let radius=length(max(axis-vec2f(1.1,0.32),vec2f(0.)));
            occlusion=max(occlusion,0.81*(1.-smoothstep(0.,0.56,radius)));
        }
    }
    for(var i=0u;i<24u;i++){
        let foot=art.feet[i];
        if foot.w==0. {break;}
        let height=abs(foot.y-p.y);
        let delta=(foot.xz-p.xz)*vec2f(1.,1.16);
        let dist2=dot(delta,delta);
        if dist2>0.62 || height>0.51 {continue;}
        let tight=0.68*exp(-dist2*51.)*(1.-smoothstep(0.02,0.19,height));
        let soft=0.37*exp(-dist2*11.)*(1.-smoothstep(0.04,0.51,height));
        let shade=1.-(1.-tight)*(1.-soft);
        occlusion=max(occlusion,shade);
    }
    return 1.-occlusion;
}

fn edges(uv:vec2f, depth:f32, n:vec3f, texel:vec2f) -> vec2f {
    var outline=0.;
    var crease=0.;
    let step_size = texel * clamp(0.00155/texel.y,1.,2.85);
    let directions = array<vec2f,4>(vec2f(0.,1.),vec2f(0.,-1.),vec2f(1.,0.),vec2f(-1.,0.));
    for(var i=0;i<4;i++){
        let coord=pixel(uv+directions[i]*step_size);
        let other=textureLoad(depth_buffer,coord,0);
        let delta=(depth-other)/max(depth,1e-5);
        outline=max(outline,smoothstep(0.049,0.145,delta));
        let sharp=1.-clamp(dot(n,normal_at(coord)),0.,1.);
        crease=max(crease,smoothstep(0.34,0.94,sharp)*(1.-smoothstep(.02,.08,abs(delta))));
    }
    return vec2f(outline,crease);
}
fn grade(c:vec3f) -> vec3f {
    let y=dot(c,luma);
    // Cross-light the toe and keep warm skin separate from the cyan fill.
    // Highlight compression and gamut handling happen once, in AgX.
    let shade=1.-smoothstep(0.013,0.25,y);
    // Warm sunlight loses saturation in the AgX shoulder. Preserve a
    // cooler penumbra with enough separation for distant opponents.
    let sunlit=smoothstep(0.10,0.56,y);
    let tint=mix(vec3f(1.12,0.968,0.91),vec3f(0.48,0.91,1.56),shade);
    let contrast=0.73+0.51*smoothstep(0.024,0.63,y);
    let pigment=max(vec3f(0.),mix(vec3f(y),c,1.38));
    let room=mix(vec3f(0.69,0.92,1.15),vec3f(0.99,0.92,1.1),art.scene.y);
    let reflected=shade*vec3f(0.0011,0.0025,0.0059);
    return pigment*tint*contrast*mix(room,vec3f(1.04,0.935,0.98),sunlit)+reflected;
}

// Lens glow is confined to line of sight. Sample depth at the emitter,
// and again at the fragment to keep nearby fighters in front of the halo.
fn glints(uv:vec2f, eye:vec3f, range:f32, aspect:f32) -> vec3f {
    var glow=vec3f(0.);
    for (var i=0u; i<u32(art.scene.w); i++) {
        let light=art.lights[i];
        let center=light.xy;
        let radius=light.z;
        let delta=(uv-center)*vec2f(aspect,1.);
        let beacon=abs(light.w)<=1.01;
        let security=light.w==4.;
        let power=select(0.43,abs(light.w)*0.81,beacon);
        let disk=clamp(select(0.145,0.061,security)/max(radius,0.1),0.0037,0.095);
        if abs(delta.x)>disk*10.0 || abs(delta.y)>disk*4.7 {continue;}
        let front=distance(eye,world(center,depth_at(center)));
        let at_lens=smoothstep(radius-0.20,radius-0.04,front);
        let mask=smoothstep(radius-0.90,radius-0.12,range);
        let lens=delta/disk;
        let r=length(lens);
        let red_or_blue=select(vec3f(0.025,0.35,2.10),vec3f(2.2,0.045,0.066),light.w>0.0);
        let row=select(vec3f(1.6,0.85,0.32),vec3f(0.11,0.91,1.35),light.w==3.);
        let lamp=select(row,vec3f(2.14,0.024,0.016),security);
        let tint=select(lamp,red_or_blue,beacon);
        let intensity=mask*at_lens*power*edge_fade(center)*(1.-smoothstep(14.,31.,radius));
        let core=exp(-dot(lens,lens)*3.35);
        let mist=0.57*exp(-1.5*r);
        let streak=0.53*exp(-abs(lens.x)*0.36-abs(lens.y)*12.);
        let glint=0.2*exp(-abs(lens.x)*9.-abs(lens.y)*2.);
        glow+=intensity*(tint*(mist+streak+glint)+core*(tint+vec3f(0.8)));
    }
    return glow;
}

// Four nearest visible storm drains. Integrate a drifting column only
// over the part of each view ray in front of real scene depth.
fn steam(c:vec3f, eye:vec3f, ray:vec3f, limit:f32) -> vec3f {
    var result=c;
    for (var i=0u;i<4u;i++) {
        let grate=art.drains[i];
        if grate.w<=0. {break;}
        let mid=grate.xyz + vec3f(0.12,0.53,0.);
        let along=dot(mid-eye,ray);
        if along < 0. || along-1.>limit {continue;}
        let dd=eye+ray*along-mid;
        if dot(dd,dd)>0.91 {continue;}
        let t=art.scene.x;
        var density=0.;
        for (var j=0;j<7;j++) {
            let step_d=along+0.191*(f32(j)-3.);
            let p=eye+ray*step_d-grate.xyz;
            if p.y<0.009 || p.y>1.24 || step_d>limit || step_d<0. {continue;}
            let drift=vec2f(0.24+0.118*sin(4.1*p.y-1.91*t),0.075*cos(3.0*p.y-2.2*t))*p.y;
            let d=p.xz-drift;
            let radius=0.117+0.24*p.y;
            let q=dot(d,d)/(radius*radius);
            if q<2. {
                let loc=vec2f(p.x+p.z*0.8,p.y-t*0.55) + grate.xz;
                let swirl=clouds(loc*vec2f(3.45,2.75)+0.34*noise(loc.yx*2.0+t*0.31));
                let body=(1.-smoothstep(0.11,1.24,p.y))*smoothstep(0.009,0.11,p.y);
                density+=body*(1.-smoothstep(0.,1.76,q))*smoothstep(0.24,0.78,swirl);
            }
        }
        let rim=pow(max(0.,dot(ray,normalize(art.sun.xyz))),3.);
        let tint=mix(vec3f(0.28,0.36,0.61),vec3f(1.43,0.65,0.25),0.17+rim*0.83);
        result=mix(result,tint,(1.-exp(-0.245*density))*grate.w*smoothstep(0.55,1.85,along));
    }
    return result;
}

@fragment
fn fragment(@location(0) uv: vec2f) -> @location(0) vec4f {
    let texel=1./vec2f(textureDimensions(scene_color));
    let pixel_source=textureLoad(scene_color,pixel(uv),0);
    let source=pixel_source.rgb;
    // The city transition writes negative opacity. Preserve the foreground
    // lighting at the opaque end and reveal the shaded floor at the other.
    let reveal=clamp(1.+pixel_source.a,0.,1.);
    let depth=depth_at(uv);
    let eye=camera.world_from_view[3].xyz;
    let point=world(uv,depth);
    let ray=normalize(point-eye);
    let d=distance(eye,point);
    let n=normal_at(pixel(uv));
    var color=source;
    if depth<=0.000001 {
        color=skyline(source,ray);
        if art.scene.y < 0.5 && dot(source,luma) < 0.00001 {
            color=canopy(eye,ray);
        }
    } else {
        let border=edges(uv,depth,n,texel);
        let distance_fade=1.-smoothstep(12.,28.,d);
        // Read the response only on pixels marked by the city's normal
        // prepass. A horizontal boot, a crate or a patch of carpet at
        // pavement height must never acquire a pool.
        let mask=textureLoad(normals,pixel(uv),0).w;
        let polished=abs(mask-0.3333)<0.1;
        let response=pixel_source.a;
        let wet_tile=mask<0.1;
        let rain_bed=wet_tile && (response<0.0 || (response>=0.25 && response<0.5));
        let wetness=select(0.,wet_surface(source,point,n)*reveal,rain_bed);
        if wetness>0.01 {
            color=mix(color,wet_paving(source,point,ray,d,n),wetness);
        }
        if (polished || rain_bed) && wetness<=0.01 && d<17. && reveal>0. {
            color=mix(color,local_reflection(color,point,normalize(n),ray,d,response),reveal);
        }
        if abs(n.y)>0.87 && d<24. {color*=mix(1.,contact(point),reveal);}
        let ink=clamp(border.x*0.32+border.y*0.19,0.,0.63)*distance_fade*reveal;
        color=mix(color,vec3f(0.003,0.002,0.012),ink);
        let facingSun=pow(max(0.,dot(normalize(vec3f(art.sun.x,0.12,art.sun.z)),ray)),5.);
        let twilight_air=mix(vec3f(0.043,0.086,0.24),vec3f(0.82,0.125,0.104),facingSun*facingSun*art.scene.z);
        let haze=mix(twilight_air,vec3f(0.29,0.46,0.59),art.probe.w);
        let thickness=mix(0.026,0.017,art.scene.y);
        let lengthInAir=max(0.,d-2.4);
        let falloff=exp(-0.19*max(0.,point.y-0.7));
        let veil=1.-exp(-lengthInAir*thickness*(0.26+0.74*falloff));
        color=mix(color,haze,veil*reveal);
        color=grade(color);
    }
    if art.drains[0].w>0. {color=steam(color,eye,ray,d);}
    color+=glints(uv,eye,d,texel.y/texel.x);
    let r=uv*2.-1.;
    let corner=dot(r,r);
    color*=1.-0.16*smoothstep(0.23,1.78,corner);
    // Keep full scene radiance for TAA, motion integration and bloom.
    // The lens resolves AgX at the end of the camera chain, before the HUD.
    return vec4f(max(color,vec3f(0.))*exp2(art.sun.w+0.35),1.);
}

// A boot hides the pavement directly below the strike. Look for exposed
// wet ground on the rim, requiring a matching height and normal. A roof,
// foreground fighter or wall covering the strike cannot stand in for it.
fn spray_surface(foot: vec2f) -> f32 {
    let rim = array<vec2f,4>(
        vec2f(-0.16,0.), vec2f(0.16,0.), vec2f(0.,-0.16), vec2f(0.,0.16)
    );
    var wet = 0.;
    for (var i=0u; i<4u; i++) {
        let p = foot + rim[i];
        let center = project(vec3f(p.x,0.,p.y));
        if center.z<=0. || any(center.xy<vec2f(0.)) || any(center.xy>vec2f(1.)) {continue;}
        let ground = world(center.xy,depth_at(center.xy));
        if abs(ground.y)<0.044 && distance(ground.xz,p)<0.12 {
            let n = normal_at(pixel(center.xy));
            wet = max(wet,wet_surface(color_at(center.xy),ground,n));
        }
    }
    return wet * mix(0.50,1.,smoothstep(0.38,0.59,pooled_water(foot)));
}

struct Spray {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) tint: vec4f,
    @location(2) @interpolate(flat) jet: f32,
};

fn arc(root: vec3f, travel: vec3f, lift: f32, t: f32) -> vec3f {
    return root + travel*t + vec3f(0.,4.*lift*t*(1.-t),0.);
}

fn falling_drop(id:u32, vertex:u32) -> Spray {
    let eye=camera.world_from_view[3].xyz;
    let cell=floor(eye.xz/0.54)+vec2f(f32(id%45u),f32(id/45u))-vec2f(22.);
    let state=rain_cell(cell);
    let h=(1.-state.z)*5.8;
    let root=vec3f(state.x,h,state.y);
    let gust=vec3f(-0.096,0.,0.063)*h;
    let end=root+gust;
    let along=vec3f(-0.096,1.,0.063);
    let away=end-eye;
    let d=length(away);
    let k=hash(cell+14.1);
    let corners=array<vec2f,6>(vec2f(-1.,0.),vec2f(1.,0.),vec2f(1.,1.),
        vec2f(-1.,0.),vec2f(1.,1.),vec2f(-1.,1.));
    let uv=corners[vertex];
    let side=normalize(cross(along,away)+vec3f(0.00001));
    let a=(1.-uv.y)*(0.064+0.068*k);
    let pos=end+along*a+side*uv.x*(0.0014+0.00102*d);
    let clip=camera.clip_from_world*vec4f(pos,1.);
    let fade=smoothstep(0.92,1.95,d)*(1.-smoothstep(6.4,11.,d))*smoothstep(0.,0.06,state.z);
    let ink=mix(vec3f(0.27,0.49,0.85),vec3f(1.12,0.81,0.56),k*k);
    return Spray(clip,uv,vec4f(ink,fade*art.scene.z*(0.096+0.153*k)), -1.);
}

// Each live contact draws one fan of droplets. Their phase is the same
// age as the rings. All coordinates are world metres, even through a
// camera turn. Short skids kick up less water than a landing.
@vertex
fn spray_vertex(
    @builtin(instance_index) contact_id: u32,
    @builtin(vertex_index) vertex: u32
) -> Spray {
    if contact_id>=16u {return falling_drop(contact_id-16u,vertex);}
    let wake = art.wakes[contact_id];
    let off = Spray(vec4f(-2.,-2.,0.,1.),vec2f(0.),vec4f(0.),0.);
    if wake.z>=0.74 || wake.w<=0. {return off;}
    let drop = vertex / 6u;
    let seed = wake.xy + vec2f(f32(drop)*11.31,4.27);
    let speed = hash(seed);
    let band = hash(seed+15.);
    let sheen = hash(seed+29.);
    let age = wake.z+0.027-0.044*hash(seed+44.);
    if age<=0. {return off;}
    let wet = spray_surface(wake.xy);
    if wet<=0.01 {return off;}
    let flight = (0.30+0.221*speed)*sqrt(wake.w*mix(0.58,1.,wet));
    let phase = age/flight;
    if phase>=1. {return off;}
    let angle = f32(drop)*2.399963 + 6.2831853*hash(wake.xy) + 0.38*sheen;
    let radial = vec3f(cos(angle),0.,sin(angle));
    let root = vec3f(wake.x,0.008,wake.y) + radial*(0.071+0.051*band);
    let travel = radial*(0.16+0.40*band)*sqrt(wake.w)*mix(0.72,1.,wet);
    // Ballistic centre, with flight measured in units of the 0.77 s wake.
    let lift = (9.81*0.77*0.77/8.)*flight*flight;
    let tip = arc(root,travel,lift,phase);
    // A few jets leave a narrow thread at lift-off. Each breaks into a
    // bead and a satellite rather than stretching the whole highlight.
    let jet = select(0.,1.-smoothstep(0.08,0.45,phase),drop%5u==0u);
    let tail = arc(root,travel,lift,max(0.,phase-0.037-0.15*jet));
    let eye = camera.world_from_view[3].xyz;
    let across = cross(tip-tail,normalize(eye-tip));
    let axis = across * inverseSqrt(max(dot(across,across),1e-8));
    let radius = (0.0021+0.0036*sheen+0.0013*jet)*sqrt(wake.w)*mix(0.78,1.,wet);
    let width = min(radius,0.36*length(across));
    let corners = array<vec2f,6>(
        vec2f(-1.,0.), vec2f(1.,0.), vec2f(1.,1.),
        vec2f(-1.,0.), vec2f(1.,1.), vec2f(-1.,1.)
    );
    let uv = corners[vertex%6u];
    let pos = mix(tail,tip,uv.y) + axis*width*uv.x;
    let clip = camera.clip_from_world*vec4f(pos,1.);
    let fade = (1.-smoothstep(0.70,1.,phase))*(1.-smoothstep(8.,15.,distance(eye,root)));
    let intensity = wet*fade*(0.54+0.36*sheen);
    let highlight = mix(vec3f(0.81,1.58,2.12),vec3f(2.28,1.37,0.57),smoothstep(0.34,0.80,dot(radial,art.sun.xyz)));
    return Spray(clip,uv,vec4f(highlight*exp2(art.sun.w),intensity),jet);
}

@fragment
fn spray_fragment(in: Spray) -> @location(0) vec4f {
    // Bevy's reverse-Z prepass puts larger depth values closer to us.
    if textureLoad(depth_buffer,vec2i(in.clip.xy),0)>in.clip.z {discard;}
    let v = in.uv.y;
    if in.jet<0. {
        let taper=(1.-in.uv.x*in.uv.x)*smoothstep(0.,0.66,v)*(1.-smoothstep(0.78,1.,v));
        return vec4f(in.tint.rgb,in.tint.a*taper);
    }
    let bead = vec2f(in.uv.x,(v-0.75)*(3.95+4.5*in.jet));
    let drop = 1.-smoothstep(0.29,1.,dot(bead,bead));
    let glint = bead-vec2f(-0.19,0.23);
    let gleam = 1.-smoothstep(0.01,0.48,dot(glint,glint));
    let strand = abs(in.uv.x+in.jet*v*(1.-v));
    let thread = (1.-smoothstep(0.04,0.27+0.35*v,strand))*smoothstep(0.,0.37,v)*(1.-smoothstep(0.47,0.74,v));
    let satellite = vec2f(1.85*in.uv.x,(v-0.31)*11.);
    let beadlet = in.jet*(1.-smoothstep(0.18,1.,dot(satellite,satellite)));
    let body = mix(vec3f(0.055,0.21,0.39),in.tint.rgb,0.22+0.42*drop+0.48*gleam);
    let mask = max(0.9*drop,0.50*thread);
    return vec4f(mix(body,in.tint.rgb,beadlet),max(mask,0.74*beadlet)*in.tint.a);
}
