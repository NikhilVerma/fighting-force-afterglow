// Materials for the actual registered level meshes. Coordinates are evaluated
// before camera projection, so interior parallax and wet surfaces stay put.
import remaster::remaster::street_view::{opening, city_time};
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::{get_tag, get_world_from_local},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, calculate_F0, main_pass_post_lighting_processing},
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

fn pattern(p: vec2<f32>) -> f32 {
    var v = fract(p.xyx * vec3(0.1031,0.1030,0.0973));
    v += dot(v,v.yzx + 33.33);
    return fract((v.x+v.y)*v.z);
}

fn pane_color(p:vec2<f32>, look:vec2<f32>, native:vec3<f32>, flank:f32) -> vec3<f32> {
    let index=floor(p);
    let st=fract(p);
    let row=pattern(vec2(index.y,5.2));
    let choice=pattern(index+13.73);
    let lamp=pattern(index);
    let light=mix(vec3(0.18,0.83,1.6),vec3(1.95,0.81,0.2),smoothstep(0.45,0.52,choice));
    let led=mix(vec3(0.02,0.27,0.57),vec3(0.85,0.095,0.24),flank);
    let warm=mix(vec3(0.032,0.045,0.12),vec3(0.34,0.065,0.09),flank);
    let wall=mix(warm*vec3(0.34,0.31,0.48),vec3(0.055,0.09,0.165),row*0.35);
    let glazing=step(0.13,st.x)*step(st.x,0.87)*step(0.23,st.y)*step(st.y,0.91);
    let frame=step(st.x,0.06)+step(st.y,0.065);
    let clock=city_time();
    // Only the occasional apartment changes. No global flashing or random
    // frame seeds. A lit room holds its state for several seconds.
    let cycle=clock.x*0.056+pattern(index+18.0);
    let occupant=step(0.81,pattern(index+4.32))*clock.y;
    let late=0.22*occupant*(smoothstep(0.14,0.18,fract(cycle))-smoothstep(0.71,0.73,fract(cycle)));
    let lit=smoothstep(0.67,0.79,lamp+0.31*(row-0.5)+late);
    let curtain=clamp(st+clamp(look,vec2(-1.0),vec2(1.0))*0.22,vec2(0.0),vec2(1.0));
    let cavity=step(0.08,curtain.y)*step(curtain.y,0.96)*step(0.03,curtain.x)*step(curtain.x,0.92);
    let shade=step(curtain.y,0.45+0.62*pattern(index+9.17));
    let mullion=1.0-0.59*(1.0-smoothstep(0.014,0.054,abs(st.x-0.5)));
    let luminous=light*lit*(0.4+pattern(index+3.31))*(0.11+0.77*shade)*(0.27+0.73*cavity);
    let traveler=fract(2.31*cycle)*1.9-0.45;
    let body=1.0-smoothstep(0.08,0.18,abs(curtain.x-traveler));
    let moving_shadow=occupant*body*(1.0-smoothstep(0.53,0.65,curtain.y))*0.86;
    let blinds=1.0-0.19*step(0.51,row)*step(0.71,fract(curtain.y*6.0))*clock.y;
    let glass=warm*(0.37+0.45*row+0.16*curtain.y)+luminous*(1.0-moving_shadow)*blinds;
    let strip=step(fract((p.y+0.054)*0.167),0.016)*led*(0.40+flank*0.63);
    return mix(wall,glass*mullion,glazing)-frame*0.003+strip+native*0.11;
}

fn tower(position:vec3<f32>, n:vec3<f32>, view:vec3<f32>, native:vec3<f32>) -> vec3<f32> {
    let west=abs(n.x)>abs(n.z);
    let p=vec2(select(position.x,position.z,west),position.y);
    let look=vec2(select(view.x,view.z,west),view.y)/max(abs(dot(n,view)),0.2);
    let flank=smoothstep(0.05,0.9,dot(n,normalize(vec3(0.55,0.0,0.93))));
    return pane_color(p*vec2(2.34,1.20),look,native,flank);
}

fn box2(p:vec2<f32>, ext:vec2<f32>) -> f32 {
    let q=abs(p)-ext;
    return max(q.x,q.y);
}

// Decompose the original six-letter paint marking into strokes. The doors
// remain legible at oblique angles without blowing up the tiny baked texels.
fn door_stencil(uv:vec2<f32>) -> f32 {
    let slot=i32(floor(uv.x));
    let p=vec2(fract(uv.x),uv.y);
    let stem=box2(p-vec2(0.19,0.5),vec2(0.12,0.48));
    let foot=box2(p-vec2(0.46,0.112),vec2(0.38,0.095));
    let cap=box2(p-vec2(0.46,0.89),vec2(0.38,0.096));
    let middle=box2(p-vec2(0.43,0.51),vec2(0.35,0.089));
    let bowl=length((p-vec2(0.44,0.70))*vec2(0.72,1.0));
    let ring=abs(length((p-vec2(0.48,0.50))*vec2(1.15,0.94))-0.37)-0.116;
    var d=1.0;
    if slot==0 { d=min(stem,max(abs(bowl-0.19)-0.093,0.30-p.x)); }
    if slot==1 { d=ring; }
    if slot==2 { d=min(stem,foot); }
    if slot==3 { d=box2(p-vec2(0.424,0.50),vec2(0.144,0.48)); }
    if slot==4 { d=max(ring,-box2(p-vec2(0.94,0.50),vec2(0.39,0.155))); }
    if slot==5 { d=min(min(stem,foot),min(middle,cap)); }
    return 1.0-smoothstep(-0.026,0.036,d);
}

// Keep warm metal on the joint and cool light on the surrounding
// panel. Model-space widths are stable when a door opens or a prop turns.
fn lift_panel(c:vec3<f32>, q:vec3<f32>, n:vec3<f32>, paint:vec3<f32>) -> vec3<f32>{
    if abs(n.y)>0.82 {return c;}
    let y=q.y;
    let v=mix(q.z,q.x,step(abs(n.x),abs(n.z)));
    let t=fract((v+32.0)/260.0)-0.5;
    let channel=abs(t)*260.0;
    let y_band=min(abs(y-337.0),abs(y-692.0));
    let shadow=1.0-smoothstep(0.0,8.0,y_band);
    let recess=1.0-smoothstep(0.52,1.90,channel);
    let divider=1.0-smoothstep(0.65,1.55,abs(channel-3.4));
    let pale=dot(paint,vec3(0.19,0.63,0.18));
    let metal=mix(c*vec3(0.67,0.81,1.07),pale*vec3(0.084,0.16,0.23),0.27);
    let toe=0.31+0.69*smoothstep(0.0,53.0,y);
    let led=trim_line(y,18.0,1.28)*(1.0-smoothstep(68.0,77.0,channel));
    let piping=trim_line(y_band,8.0,1.9);
    let bronze=vec3(2.80,1.135,0.185);
    let light=vec3(0.07,1.65,2.63);
    let grain=(0.91+0.15*pattern(floor(vec2(v*0.15,y*0.82))));
    return metal*grain*toe*(1.0-0.83*recess)*(1.0-0.72*shadow)
        +bronze*(piping*0.73+0.047*divider+0.046*exp(-y_band*0.043))
        +light*(led+0.058*exp(-abs(y-20.0)*0.035));
}

fn trim_line(x:f32, a:f32, radius:f32) -> f32 {
    return 1.0-smoothstep(radius-0.35,radius+0.35,abs(x-a));
}
fn police_marking(side:vec2<f32>, paint:vec3<f32>, shine:vec3<f32>) -> vec3<f32>{
    let x=side.x;
    let y=side.y;
    let panel=1.0-smoothstep(-1.0,1.0,box2(side-vec2(0.0,46.0),vec2(129.0,41.0)));
    let shade=clamp(dot(paint,vec3(0.37,0.48,0.15)),0.0,1.0);
    let pearl=vec3(0.46,0.56,0.69)*(0.34+0.56*shade+0.18*smoothstep(8.0,80.0,y));
    let navy=vec3(0.011,0.030,0.088)*(0.91+shade*1.65);
    let sweep=7.2*smoothstep(6.0,165.0,x);
    let band=1.0-smoothstep(22.0,23.2,abs(y-42.0-sweep));
    var coat=mix(paint,pearl,panel);
    coat=mix(coat,navy,band*panel);
    let amber=trim_line(y,16.0+sweep,1.1)+trim_line(y,68.0+sweep,0.74);
    coat+=vec3(1.0,0.49,0.066)*amber*panel*0.72;
    let type_uv=vec2((x-0.15*(y-43.0)-16.0)/22.3+3.0,(y-29.0-sweep)/26.0);
    let word=door_stencil(type_uv);
    coat=mix(coat,vec3(0.77,0.85,1.0),word);
    let shield=(side-vec2(-87.0,42.0))/vec2(17.0,18.5);
    let shape=max(max(abs(shield.x)-0.92,shield.y-0.93),abs(shield.x)*0.56-shield.y-0.89);
    let star=0.258/cos(0.6283185-abs(fract(atan2(shield.x,shield.y)*0.795775+0.5)-0.5)*1.2566371);
    let decal=1.0-smoothstep(-0.07,0.03,shape);
    let a=atan2(shield.x,shield.y);
    let folded=abs(fract(a*0.795775+0.5)-0.5)*1.2566371;
    let ray=vec2(sin(folded),cos(folded))*length(shield);
    let accent=0.65+0.27*cos(a*5.0);
    let foil=select(vec3(0.018,0.073,0.15),vec3(1.04,0.65,0.19)*accent,shape> -0.10 || ray.y+ray.x*2.9<0.78 || length(shield)<star);
    coat=mix(coat,foil,decal);
    return coat+shine*0.44;
}

// Painted in model space. The emblem uses the original door's red ring,
// lightning Z and small CORP mark. Keep those strokes legible in motion.
fn courier_mark(local: vec2<f32>) -> f32 {
    let p=local-vec2(0.18*local.y,0.0);
    let ring=length(p/vec2(89.,51.));
    let break_ring=1.-smoothstep(0.04,0.095,abs(ring-0.91));
    let diagonal=abs(p.x-1.26*p.y);
    let slash=max(diagonal-11.5,abs(p.y)-26.5);
    let caps=box2(vec2(p.x,abs(p.y)-26.),vec2(40.,6.3));
    let symbol=1.-smoothstep(-0.7,0.7,min(slash,caps));
    let stroke=max(symbol,break_ring);
    let uv=vec2((local.x-0.18*(local.y+70.))/26.0+2.,(local.y+79.)/23.);
    let slot=i32(floor(uv.x));
    var text=0.;
    if slot==0 { text=door_stencil(vec2(4.+fract(uv.x),uv.y)); }
    if slot==1 { text=door_stencil(uv); }
    if slot==2 || slot==3 { text=door_stencil(vec2(fract(uv.x),uv.y)); }
    if slot==2 {
        let f=vec2(fract(uv.x)-0.80+0.83*uv.y,uv.y-0.25);
        text=max(text,1.-smoothstep(-0.035,0.035,box2(f,vec2(0.148,0.222))));
    }
    return max(stroke,text);
}

fn black_van(native:vec3<f32>, paint:vec3<f32>, q:vec3<f32>, n:vec3<f32>, v:vec3<f32>) -> vec3<f32>{
    let ray=reflect(-v,n);
    let sky=exp(-abs(ray.y-0.21)*5.8);
    let glass=q.z < -73.0 && q.y>164.0 && q.y<272.0;
    let silhouette=1.0-clamp(abs(dot(n,v)),0.0,1.0);
    let blue=vec3(0.085,0.26,0.56);
    var c=native*0.73+paint*vec3(0.57,0.23,0.36)+blue*(0.015+0.18*silhouette*silhouette);
    if glass {
        let frame=max(trim_line(q.y,170.,5.6),trim_line(q.y,269.,4.2));
        let post=trim_line(q.z+0.51*(q.y-170.),-139.,3.5);
        c=native+vec3(0.008,0.02,0.041);
        c=mix(c,vec3(0.011,0.019,0.035),max(frame,post));
    }
    let stripe=trim_line(q.y,79.0,1.8)+trim_line(q.y,12.0,1.0);
    c+=vec3(0.83,0.067,0.038)*stripe*0.68;
    let side_z=q.z*sign(q.x);
    if abs(q.x)>137. && q.y>80. && q.y<272. && q.z> -72. && q.z<390. {
        let flank=vec2(side_z-147.*sign(q.x),q.y-195.);
        let logo=courier_mark(flank);
        let sheen=0.5+0.5*sky;
        let metal=vec3(0.12,0.17,0.27);
        let rails=trim_line(q.y,90.,1.5)+trim_line(q.y,259.,1.5);
        let brushed=0.93+0.07*pattern(floor(q.yz*vec2(0.86,0.1)));
        c=vec3(0.008,0.014,0.035)+blue*(0.012+0.073*sky+0.36*silhouette*silhouette);
        c+=metal*rails*sheen+native.g*vec3(0.27,0.43,0.88);
        let blade=abs(flank.x-0.56*flank.y);
        let vents=step(99.,blade)*step(blade,153.)*step(fract(blade/13.),0.68);
        c+=vec3(0.108,0.012,0.035)*vents*(1.-smoothstep(43.,69.,abs(flank.y)));
        let vinyl=mix(vec3(1.36,0.034,0.024),vec3(2.1,0.14,0.036),smoothstep(-54.,40.,flank.y));
        c=mix(c,vinyl*sheen,logo)*brushed;
        let handle=box2(q.zy-vec2(-49.,125.),vec2(14.,4.6));
        c=mix(c,metal*1.1,1.-smoothstep(-0.95,0.7,handle));
    }
    if abs(q.z)>376. && abs(q.x)<164. {
        let x=abs(q.x);
        if q.z>0. {
            let spine=trim_line(x,0.,1.65);
            let panel=trim_line(x,144.,1.14)+trim_line(q.y,170.,1.14);
            let tail=trim_line(q.y,62.,18.)*step(36.,x);
            let bulb=vec3(2.03,0.027,0.008)*(0.44+0.18*cos(q.y*0.84));
            c=mix(c*0.86,bulb,tail);
            c=c*(1.-0.74*spine-0.32*panel)+vec3(0.19,0.27,0.42)*trim_line(q.y,30.,2.3);
            let high=trim_line(q.y,254.,3.4)*step(x,39.);
            c+=vec3(2.1,0.022,0.011)*high;
        } else {
            let grille=(1.-smoothstep(57.,62.,x))*step(35.,q.y)*step(q.y,146.);
            let slit=trim_line(fract(q.y/12.)*12.,6.0,0.75);
            c=mix(c,vec3(0.003,0.008,0.018)+slit*vec3(0.09,0.13,0.22),grille);
        }
    }
    let joint=(trim_line(q.z,161.0,1.25)+trim_line(q.z,-73.0,1.2))*step(83.0,q.y);
    let lamp=step(386.0,abs(q.z))*step(71.0,abs(q.x))*step(87.0,q.y)*step(q.y,131.0);
    let ribs=0.62+0.25*cos(q.x*1.7);
    let marker=abs(q.x)>142.;
    let tint=select(vec3(0.97,1.19,1.63),vec3(1.8,0.37,0.025),marker);
    c+=lamp*ribs*select(tint,vec3(0.25,0.013,0.008),q.z>0.0);
    return c*(1.0-0.61*joint);
}

// A cracked pane catches strips of sunset instead of reflecting a clean
// building. Work in the local pane plane, including when the car pitches.
fn crazing(uv:vec2<f32>, glass:vec3<f32>, source:vec3<f32>) -> vec3<f32> {
    let cell=uv/24.;
    let base=floor(cell);
    var nearest=4.;
    var second=4.;
    for(var j=-1;j<=1;j++){
        for(var i=-1;i<=1;i++){
            let square=base+vec2(f32(i),f32(j));
            let seed=square+vec2(pattern(square+3.),pattern(square-7.));
            let delta=cell-seed;
            let d=dot(delta,delta);
            second=min(second,max(nearest,d));
            nearest=min(nearest,d);
        }
    }
    let edge=1.-smoothstep(0.004,0.092,second-nearest);
    let scatter=vec3(0.31,0.47,0.64)*(0.83*edge+0.28*nearest);
    return glass*0.42+source*0.35+scatter;
}

fn lacquer(native:vec3<f32>, albedo:vec3<f32>, q:vec3<f32>, n:vec3<f32>, view:vec3<f32>, axes:mat4x4<f32>, police:bool, power:bool, damaged:bool) -> vec3<f32> {
    let y=q.y;
    let f=pow(1.0-clamp(abs(dot(n,view)),0.0,1.0),5.0);
    let trim_light=vec3(0.23,0.28,0.38)+min(native,vec3(1.5))*0.66;
    let glass=y>91.5 && y<select(164.5,158.0,police);
    let shine=trim_light*(0.03+0.42*f);
    let c=native+albedo*0.045;
    var result=c;
    if glass {
        // The highlights come from the glass BRDF, the same light probes as
        // the rest of the body and the reflected screen. Keep local trim.
        let lateral=abs(dot(n,axes[0].xyz))>0.72;
        let seam=trim_line(q.z,-38.0,4.25)+trim_line(q.z,33.0,1.55);
        let rim=select(1.0,1.0-min(1.0,seam),lateral);
        let edge=trim_line(y,94.,2.1)+trim_line(y,156.5,1.6);
        let light=native+vec3(0.007,0.014,0.028)+trim_light*edge*0.17;
        let uv=vec2(select(q.x,q.z,lateral),q.y);
        var tint=light;
        if damaged {
            tint=crazing(uv,light,albedo);
        }
        result=mix(vec3(0.003,0.006,0.019),tint,rim);
    }
    if abs(q.x)>114.0 && y<95.0 {
        if police && power && y<91.0 && q.z> -218.0 && q.z<138.0 {
            result=police_marking(vec2(q.z*sign(q.x),y),result,shine);
        }
        let bottom=1.0-smoothstep(6.0,16.0,y);
        let chrome=trim_line(y,8.0,1.52)+trim_line(y,89.0,1.25);
        let latch=step(69.0,y)*step(y,73.5)*step(0.73,fract((q.z+58.0)*0.0061));
        result=result*(1.0-bottom*0.66)+trim_light*(chrome*0.27+latch*0.43);
    }
    if power && police && y>77.0 && y<91.5 && q.z>139.0 && abs(n.y)>0.5 {
        let lip=trim_line(q.z,313.0,1.20)+trim_line(abs(q.x),106.0,0.9);
        result=mix(result,vec3(0.012,0.027,0.054)+0.24*shine+native*0.65,0.72)*(1.0-lip*0.58);
    }
    if power && q.z>339.0 && abs(q.x)<71.0 && y<79.0 {
        let rib=trim_line(fract((q.x+0.05)/12.0)*12.0,5.0,0.9);
        let trim=trim_line(y,72.0,1.2)+trim_line(y,32.0,1.5);
        let grille=step(31.0,y)*step(y,73.0);
        result=mix(c,vec3(0.003,0.006,0.019)+trim_light*(0.10+0.39*rib),grille)+trim*0.54;
    }
    if power && y<79.0 && abs(q.z)>337.0 && abs(q.x)>71.0 {
        let front=q.z>0.0;
        let bulb=step(40.0,y)*step(y,66.0)*step(abs(q.x),122.0);
        let color=select(vec3(2.55,0.044,0.018),vec3(1.33,1.74,2.28),front);
        result+=bulb*color*(0.67+0.33*sin(q.x*1.24));
    }
    if police && y>160.0 {
        let tint=select(vec3(0.018,0.17,2.15),vec3(2.15,0.013,0.065),q.x<0.0);
        let band=smoothstep(161.0,169.0,y);
        let lamp=0.81+0.19*cos(q.x*0.69);
        result=mix(c*0.15,tint*lamp,select(0.025,0.56,power)*band);
    }
    return result;
}

// Cast concrete scored along the sloping planter face of the HQ mesh.
// The front is 250 MOD units tall. Repeat drainage channels and marker
// lamps across the two spans, allowing the authored gate gap to show.
fn planter(paint:vec3<f32>, native:vec3<f32>, q:vec3<f32>) -> vec3<f32> {
    let st=q.xy;
    let bay=fract((st.x+65.)/277.)-0.5;
    let d=abs(bay)*277.;
    let drip=pattern(floor(st*vec2(0.048,0.004)));
    let stone=pattern(floor(st*0.45));
    let gravel=pattern(floor(st*0.105));
    let cavity=1.0-smoothstep(2.8,4.3,d);
    let lip=trim_line(d,5.2,1.15);
    let cap=trim_line(st.y,228.,1.85);
    let base=smoothstep(8.0,92.0,st.y);
    let light=0.50+0.27*base+stone*0.13+gravel*0.07+drip*0.12;
    var c=(native*0.85+paint*0.14+vec3(0.012,0.023,0.045))*light;
    c=c*(1.-0.72*cavity-0.62*cap)+vec3(0.043,0.046,0.069)*lip;
    let recess=box2(vec2(d,st.y-193.),vec2(46.,11.));
    let fixture=box2(vec2(d,st.y-195.),vec2(36.,3.6));
    c=mix(c,vec3(0.002,0.005,0.014),1.-smoothstep(-1.,1.,recess));
    let amber=vec3(1.55,0.415,0.063);
    c+=amber*(1.-smoothstep(-0.7,1.5,fixture));
    let wash=length(vec2(d*0.88,st.y-188.));
    c+=amber*(0.078*exp(-wash*0.017))*(1.-smoothstep(178.,199.,st.y));
    return c;
}

// Keep the cutouts from the PC fence texture. The bars and metal edge
// trim catch the sun. The warning tape follows the falling mesh.
fn security_gate(paint:vec3<f32>, native:vec3<f32>, q:vec3<f32>, n:vec3<f32>, v:vec3<f32>) -> vec3<f32> {
    let h=q.y;
    let edge=max(1.-smoothstep(26.,29.,h),smoothstep(370.,373.,h));
    let x=abs(q.x);
    let stripe=step(0.43,fract((x-h*0.74)/54.));
    let face=mix(vec3(0.012,0.017,0.029),vec3(0.69,0.26,0.026),stripe);
    let rib=trim_line(h,365.,2.)+trim_line(h,30.,2.3);
    let gloss=pow(1.-clamp(abs(dot(n,v)),0.,1.),2.);
    let steel=native*1.3+paint*vec3(0.20,0.26,0.37)+vec3(0.035,0.057,0.123)*(0.53+gloss);
    return mix(steel,face,edge*0.76)+vec3(1.9,0.35,0.069)*rib*0.68;
}

fn office(p:vec3<f32>, q:vec3<f32>, n:vec3<f32>, v:vec3<f32>, paint:vec3<f32>, native:vec3<f32>) -> vec3<f32>{
    if q.z < -1920. && q.y < 250.1 && abs(n.y) < 0.75 {
        return planter(paint,native,q);
    }
    let surface=native*0.75+paint*vec3(0.34,0.20,0.21);
    let street_glass=step(0.27,paint.g+paint.b)*step(0.96*paint.r,paint.b);
    let floor_line=1.0-smoothstep(0.01,0.03,abs(fract((p.y+0.35)*0.67)-0.97));
    let glint=pow(1.0-abs(dot(n,v)),3.0);
    let light=vec3(0.071,0.49,1.00)*(0.32+glint+0.84*floor_line);
    let detail=tower(p,n,v,paint);
    let upper=smoothstep(2.0,3.2,p.y)*(1.0-abs(n.y));
    let blue=vec3(0.047,0.3,0.78);
    return mix(surface,surface*0.5+detail,0.81*upper)+street_glass*light+blue*(floor_line*upper);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var data = pbr_input_from_standard_material(in, is_front);
    data.material.base_color = alpha_discard(data.material.flags,data.material.alpha_cutoff,data.material.base_color);
    let packed=get_tag(in.instance_index);
    let gap=opening(in.world_position.xyz, packed, in.position.xy);
    let transition=(packed & (1u << 25u)) != 0u;
    if transition {
        let cutoff=f32((packed >> 16u) & 255u)/255.0;
        if gap<=0.0 || gap>=1.0 || data.material.base_color.a<cutoff { discard; }
    } else if gap>0.0 { discard; }
    let kind=packed & 255u;
    let power=(packed & 256u)!=0u;
    let damaged=(packed & 512u)!=0u;
    let pos=in.world_position.xyz;
    let n=data.N;
    let v=data.V;
    let m=get_world_from_local(in.instance_index);
    let rel=pos-m[3].xyz;
    let q=vec3(dot(rel,m[0].xyz),dot(rel,m[1].xyz),dot(rel,m[2].xyz))*256.0;
    let paint=data.material.base_color.rgb;
    // Modulate the sampled response. The painted shell and windows are
    // dielectrics. Only the exposed rails and steel fittings are conductors.
    let vehicle = kind==3u || kind==4u || kind==10u;
    let metal = kind==7u || kind==8u || kind==9u || kind==11u || kind==12u || kind==18u;
    let ground = kind==26u;
    var rain_bed = true;
    if ground {
        // Ground UV1 belongs to the tile, not to scene or fighter atlases.
        // Keep the sampled grain after anchoring it to the actual finish.
        var nominal = 0.43;
        @if(VERTEX_UVS_B) {
            nominal = in.uv_b.x;
            rain_bed = in.uv_b.y>0.5;
        }
        let grain = data.material.perceptual_roughness-0.57;
        data.material.perceptual_roughness = clamp(nominal+0.60*grain,0.23,1.);
    } else if vehicle {
        let pane = select(q.y>91.5 && q.y<select(164.5,158.0,kind==3u), q.z < -73.0 && q.y>164.0 && q.y<272.0, kind==10u);
        let relief = data.material.perceptual_roughness;
        let scars = select(0.0, 0.23, damaged);
        // A clear top layer over the car paint. Keep exposed glass as a
        // single dielectric and frost it when the PC switches damaged shells.
        // With LOAD_PREPASS_NORMALS Bevy reads the base normal from the
        // G-buffer but skips the tangent branch that sets clearcoat_N.
        // A zero vector would give maximum grazing Fresnel at every angle.
        data.clearcoat_N = normalize(mix(data.world_normal,data.N,select(0.16,0.66,damaged)));
        data.material.clearcoat = select(0.78, 0., pane);
        data.material.clearcoat_perceptual_roughness = clamp(0.12+0.12*relief+scars,0.12,0.56);
        data.material.perceptual_roughness = clamp(relief*0.58+scars,0.24,0.76);
        if pane {
            let glass_tint=vec3(0.011,0.03,0.065)+paint*select(0.05,0.32,damaged);
            data.material.base_color=vec4(glass_tint,data.material.base_color.a);
            data.material.reflectance=vec3(0.51);
            data.material.perceptual_roughness=0.07+0.09*relief+scars;
            data.N=normalize(mix(data.world_normal,data.N,select(0.09,0.65,damaged)));
        }
    } else if kind==13u {
        // Brushed steel over a dark plinth, with an enamel token sign.
        let mast=q.x>=-0.5;
        let enamel=mast && q.y>116.5 && q.y<162.0 && abs(n.y)<0.65;
        let brushed=select(0.68,0.04,enamel);
        data.material.metallic=brushed;
        data.material.perceptual_roughness=mix(0.16,0.54,data.material.perceptual_roughness);
        if !enamel {
            let lintel=select(0.0,0.19,q.y>39.0);
            data.material.base_color=vec4(mix(paint,vec3(0.19,0.29,0.42),0.24+lintel),data.material.base_color.a);
        }
    } else if kind==14u || kind==16u {
        data.material.perceptual_roughness=0.18+0.19*data.material.perceptual_roughness;
    } else if kind==17u {
        data.material.perceptual_roughness=0.35+0.37*data.material.perceptual_roughness;
    } else if metal {
        let patina = clamp(data.material.perceptual_roughness,0.28,0.88);
        data.material.perceptual_roughness=patina*0.66;
        data.material.metallic = select(0.47,0.78,kind==7u);
    } else if kind==19u || kind==25u {
        let gloss=smoothstep(0.30,0.97,abs(n.y));
        data.material.perceptual_roughness*=mix(0.66,0.51,gloss);
    } else if kind==20u || kind==21u {
        data.material.perceptual_roughness *= 0.48;
        data.material.metallic=select(0.0,0.67,kind==20u);
    } else if kind==5u {
        data.material.perceptual_roughness = max(0.73,data.material.perceptual_roughness);
    }
    let native=apply_pbr_lighting(data);
    var c=native.rgb;
    if kind==1u {
        c=tower(pos,n,v,paint)*0.91+native.rgb*0.28;
    } else if kind==2u {
        c=office(pos,q,n,v,paint,c);
    } else if kind==3u || kind==4u {
        c=lacquer(c,paint,q,n,v,m,kind==3u,power,damaged);
    } else if kind==5u {
        let st=vec2(q.x,q.y);
        let key=pattern(floor(st/vec2(206.0,193.0)));
        let joint=abs(fract((st.x+1.0)/206.0)-0.5);
        let edge=1.0-smoothstep(0.002,0.012,joint);
        let bevel=1.0-smoothstep(0.00,0.009,abs(joint-0.019));
        let lamp=step(181.0,q.y)*step(q.y,186.0)*step(0.13,joint);
        let pits=pattern(floor(st*0.52));
        let streak=pattern(floor(st*vec2(0.1,0.005)));
        let fade=smoothstep(0.0,58.0,q.y);
        let panel=(paint*0.25+c*0.84+vec3(0.018,0.021,0.036))*mix(0.56,1.0,fade);
        c=panel*(0.62+0.21*key+0.17*pits+streak*0.16-0.58*edge+bevel*0.45);
        c+=lamp*vec3(0.085,0.50,0.93)*(0.26+0.74*key);
    } else if kind==7u {
        let fresnel=pow(1.0-clamp(abs(dot(n,v)),0.0,1.0),2.0);
        c+=paint*0.18+vec3(0.13,0.24,0.34)*(0.09+fresnel);
    } else if kind==8u && q.y>1145.0 && abs(q.z)>250.0 {
        c+=vec3(2.7,1.7,0.55)*step(q.y,1174.0);
    } else if kind==9u && q.y>65.0 && q.y<130.0 {
        c+=vec3(0.42,1.97,2.22);
    }
    if kind==10u {
        c=black_van(c,paint,q,n,v);
    } else if kind==11u {
        let y=q.y;
        let blade=trim_line(y,497.,2.8)+trim_line(y,80.,5.0);
        let led=trim_line(y,518.,2.2)*step(68.,abs(q.z));
        let grain=pattern(floor(q.xy*vec2(0.7,0.10)));
        c=c*1.1+vec3(0.034,0.042,0.075)*(0.51+grain);
        c+=vec3(2.4,0.08,0.023)*led+vec3(0.17,0.34,0.55)*blade;
    } else if kind==12u {
        c=security_gate(paint,c,q,n,v);
    } else if kind==13u {
        let mast=step(-0.5,q.x);
        let slot=mast*trim_line(q.y,161.0,1.2);
        let accent=mast*step(108.0,q.y)*smoothstep(0.03,0.27,paint.g-max(paint.r,paint.b));
        let edge=mast*trim_line(q.y,11.0,1.1);
        let toe=0.23+0.77*smoothstep(1.0,28.0,q.y);
        c*=toe;
        // A reader lamp chases up the green arrow. Its cadence belongs
        // to this kiosk, independent of the player or the barrier state.
        let clock=city_time();
        let phase=fract(clock.x*0.57+pattern(floor(m[3].xz*4.0)));
        let scan=trim_line(q.y,109.+phase*67.,7.0);
        let reader=accent*(1.+clock.y*(0.85*scan-0.12));
        c+=vec3(0.06,1.68,1.28)*(slot+reader)+vec3(0.055,0.22,0.36)*edge;
    } else if kind==14u {
        let sign=smoothstep(0.01,0.33,paint.r);
        let line=trim_line(q.y,15.0,1.65)+trim_line(q.y,278.0,1.7);
        c+=paint*(0.13+sign*1.8)+vec3(0.09,1.57,2.3)*line;
    } else if kind==15u {
        c+=vec3(2.8,1.2,0.44)*smoothstep(0.025,0.22,max(paint.g,paint.r));
    } else if kind==16u {
        // Slow phosphor roll on information screens. The PC artwork
        // remains legible even on the brightest part of the scan.
        let clock=city_time();
        let phase=fract(0.0034*q.y+0.32*clock.x+pattern(floor(m[3].xz)));
        let scan=(1.0-smoothstep(0.025,0.17,abs(phase-0.5)))*clock.y;
        c+=vec3(0.52,1.3,1.76)*paint*(1.12+0.12*cos(q.y*2.55)+0.44*scan);
    } else if kind==17u {
        let strip=trim_line(q.y,709.0,3.0)+trim_line(q.y,727.0,0.95);
        let toe=trim_line(q.y,28.0,2.0);
        c=c*vec3(0.62,0.87,1.04)+strip*vec3(0.41,1.78,2.82)+toe*vec3(0.72,0.35,0.08);
    } else if kind==19u || kind==25u {
        c=lift_panel(c,q,n,paint);
    } else if kind==20u {
        let ribs=trim_line(q.y,319.0,2.75);
        let brush=pattern(floor(vec2(q.z+q.x,q.y)*vec2(0.084,0.91)));
        c=c*vec3(0.79,0.99,1.32)*(0.87+0.19*brush)+ribs*vec3(0.34,1.36,1.85);
    } else if kind==21u {
        let sign=smoothstep(387.,401.,q.y);
        let edge=trim_line(q.y,385.,2.0);
        let tint=select(vec3(1.0,0.57,0.28),vec3(0.21,0.83,1.0),paint.b>paint.r);
        c+=tint*(2.1*paint*sign+edge*1.62);
        c+=vec3(0.02,0.17,0.26)*exp(-abs(q.y-385.0)*0.026);
    } else if kind==22u || kind==23u {
        let rim=select(241.0,398.0,kind==23u);
        c+=vec3(2.66,0.89,0.10)*trim_line(q.y,rim,2.1);
        c+=paint*vec3(0.68,0.40,0.20)*smoothstep(rim-45.,rim,q.y);
    } else if kind==24u && abs(n.y)<0.57 {
        let rim=min(abs(q.y-598.0),abs(q.y-399.0));
        c+=vec3(0.074,1.15,1.83)*(trim_line(rim,3.0,2.2)+0.047*exp(-rim*0.031));
    }
    var out: FragmentOutput;
    out.color=main_pass_post_lighting_processing(data,vec4(c,native.a));
    if transition {
        out.color.a=1.0-gap;
        return out;
    }
    // The opaque HDR buffer has 1024 exact half-float codes in [0.5,1).
    // Preserve the sampled roughness and the normal-incidence specular
    // response for local rays, without an extra full-resolution MRT.
    // Only tagged opaque surfaces use these codes. Alpha 1 is the fallback.
    if ground {
        // A masked floor has already discarded holes. Use a distinct
        // half-float exponent for dry and rain-bearing ground, with a
        // 10-bit mantissa carrying the actual sampled surface roughness.
        let low = select(0.125,0.25,rain_bed);
        out.color.a=low*(1.+round(data.material.perceptual_roughness*1023.)/1024.);
    } else if (packed & (1u<<27u)) != 0u && out.color.a >= 1.0 {
        let f0=calculate_F0(data.material.base_color.rgb,data.material.metallic,data.material.reflectance);
        let coat=data.material.clearcoat;
        let normal_reflection=mix(f0,vec3(1.),0.04*coat);
        let spec=clamp(dot(normal_reflection,vec3(0.2126,0.7152,0.0722)),0.,1.);
        let spread=mix(data.material.perceptual_roughness,data.material.clearcoat_perceptual_roughness,coat);
        let code=32.*round(clamp(spread,0.,1.)*31.)+round(sqrt(spec)*31.);
        out.color.a=0.5+code/2048.;
    }
    return out;
}
