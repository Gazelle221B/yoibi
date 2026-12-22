// Premultiplied billboards. Alpha zero with non-zero RGB emits light.
struct Puff{
    @location(0) p:vec4f,
    @location(1) tint:vec4f,
    @location(2) size:vec4f,
}
struct Sprite{
    @builtin(position) pos:vec4f,
    @location(0) q:vec2f,
    @location(1) tint:vec4f,
    @location(2) @interpolate(flat) kind:i32,
    @location(3) seed:f32,
}
@vertex fn puff_vs(v:Puff,@builtin(vertex_index) id:u32)->Sprite{
    let corners=array<vec2f,6>(vec2f(-1,-1),vec2f(1,-1),vec2f(-1,1),vec2f(-1,1),vec2f(1,-1),vec2f(1,1));
    let uv=corners[id];
    let angle=v.size.z;
    let co=cos(angle);let si=sin(angle);
    let ab=uv*v.size.xy;
    let offset=vec2f(co*ab.x-si*ab.y,si*ab.x+co*ab.y);
    var x=g.right.xyz; var y=g.up.xyz;
    if(v.p.w==4.){ x=vec3f(1.,0.,0.);y=vec3f(0.,0.,1.); }
    let world=v.p.xyz+x*offset.x+y*offset.y;
    return Sprite(g.vp*vec4f(world,1.),uv,v.tint,i32(v.p.w),v.size.w);
}
// The pak's flipbooks: eight frames a row of smoke, splash, blast and flash. Kinds 7 to 10
// play them, with the seed as the age (0..1). Without the pak the atlas is one clear texel and
// the CPU never asks for these kinds.
@group(1) @binding(0) var flipbook: texture_2d<f32>;
@group(1) @binding(1) var flipbook_sampler: sampler;
fn flip(row:f32,age:f32,p:vec2f)->vec4f{
    let x=sat(age)*6.999;
    let i=floor(x);
    let uv=clamp(p*vec2f(0.5,-0.5)+0.5,vec2f(0.004),vec2f(0.996));
    let a=textureSampleLevel(flipbook,flipbook_sampler,(vec2f(i,row)+uv)*vec2f(0.125,0.25),0.);
    let b=textureSampleLevel(flipbook,flipbook_sampler,(vec2f(i+1.,row)+uv)*vec2f(0.125,0.25),0.);
    return mix(a,b,x-i);
}
@fragment fn puff_fs(i:Sprite)->@location(0) vec4f{
    if(i.kind>=7){
        let s=flip(f32(i.kind-7),i.seed,i.q);
        if(i.kind==7){
            return i.tint*vec4f(s.rgb,1.)*s.a;
        }else if(i.kind==8){
            // Keep the white crests, wash the cartoon cyan towards the sea.
            let l=dot(s.rgb,vec3f(0.2126,0.7152,0.0722));
            return i.tint*vec4f(mix(vec3f(l),s.rgb,0.3),1.)*s.a;
        }
        // Blast and flash burn: their light adds, their alpha only dims a little.
        return vec4f(i.tint.rgb*s.rgb*s.a,i.tint.a*s.a);
    }
    let p=i.q;
    let r2=dot(p,p);
    let k=i.kind;
    var a=sat(1.-r2);
    if(k==0){
        a=a*a/(1.+7.5*r2);
    }else if(k==1){
        // Flickering, lobed smoke billows
        let cloudiness=cloud(vec2f(i.seed*7.,i.seed*0.192)+p*0.074);
        a=smoothstep(0.26,1.2,a+0.88*(cloudiness-0.5))*a;
    }else if(k==2){
        // A two-winged tern, wingtips dipping out of phase
        let u=abs(p.x);
        let height=sin(g.eye.w*5.6+i.seed)*0.44*u+0.22*sin(4.29*u)-0.14;
        let width=(1.-u)*(0.12+0.19*p4(1.-u));
        a=1.-smoothstep(width,width+0.07,abs(p.y-height));
    }else if(k==3){
        a=p4(a);
    }else if(k==4){
        let breakup=cloud(p*0.089+i.seed);
        a*=smoothstep(0.12,0.53,breakup+0.12-p.y*p.y*0.24);
    }else if(k==5){
        let crosshair=max(exp(-abs(p.y)*52.),exp(-abs(p.x)*65.));
        a=(0.16*crosshair+0.95/(1.+38.*r2))*a*a;
    }else if(k==6){
        a*=1.-smoothstep(0.09,0.76,abs(p.x));
    }
    return i.tint*a;
}

// The radius and angular velocity are from the CPU ring generator. The
// only operation between batches is a rotation, independent of job cadence.
struct SignalLight {
    @builtin(position) pos:vec4f,
    @location(0) uv:vec2f,
    @location(1) @interpolate(flat) energy:vec3f,
}
fn insignia(p:vec2f,u:f32)->f32{
    let r=length(p);
    let inv=max(0.,0.99-r);
    let a=atan2(p.y,p.x)+inv*(1.34*inv+0.44)-u*0.028;
    // Inverse of the four swept embroideries on the flagship's main sail.
    let sector=fract(0.63661977*a+0.5);
    let t=0.5+0.5*tan((sector-0.5)*1.57079633);
    let peak=min(t/0.4375,(1.-t)/0.5625);
    let rim=0.404+0.536*peak;
    let band=smoothstep(0.045,0.078,min(t,1.-t));
    let flame=band*(1.-smoothstep(rim-0.015,rim+0.015,r));
    let notch=(1.-smoothstep(0.037,0.066,abs(t-0.45)))*smoothstep(0.40,0.51,r)*(1.-smoothstep(0.65,0.78,r));
    let ring=1.-smoothstep(0.011,0.028,abs(r-0.305));
    let hub=1.-smoothstep(0.19,0.21,r);
    return max(max(hub,ring),flame*(1.-notch)*smoothstep(0.338,0.361,r));
}
@vertex fn fleet_vs(@location(0) lane:vec4f,@builtin(vertex_index) id:u32)->SignalLight{
    let corners=array<vec2f,6>(vec2f(-1,-1),vec2f(1,-1),vec2f(-1,1),vec2f(-1,1),vec2f(1,-1),vec2f(1,1));
    let uv=corners[id];
    let angle=lane.z*min(0.3,g.festival.y);
    let c=cos(angle);let s=sin(angle);
    let q=vec2f(lane.x*c-lane.y*s,lane.x*s+lane.y*c);
    let radius=length(q);
    let fraction=radius/max(g.festival.x,1.);
    let dir=vec2f(-q.y,q.x)*sign(lane.z)/max(1.,radius);
    let light=q-dir*6.44;
    let seed=select(lane.w,-1.-lane.w,lane.w<0.);
    let mark=insignia(q/max(g.festival.x,1.),g.eye.w);
    let sea=0.41*sin(0.25*g.eye.w+0.066*light.y+seed);
    let at=vec3f(light.x,select(4.1+sea,0.13,lane.w<0.),light.y);
    var pos=g.vp*vec4f(at,1.);
    let z=max(1.,pos.w);
    let opening=smoothstep(0.,0.68,g.festival.z-2.32*fraction);
    let crest=1.-smoothstep(4.,54.+0.007*radius,abs(distance(q,g.ship.xz)-300.*g.festival.w));
    let sparkle=0.88+0.12*sin(2.2*g.eye.w+seed*33.);
    let warm=mix(vec3f(1.,0.195,0.028),vec3f(1.,0.664,0.137),seed);
    let cool=vec3f(0.053,0.72,0.90);
    let natural=mix(warm,cool,select(0.,0.93,seed<0.048));
    let eye=length(g.eye.xyz-at);
    let far=smoothstep(0.08,0.89,abs(g.eye.y)/max(1.,eye));
    let density=mix(1./(1.+0.00092*eye+0.0000024*eye*eye),1.,far);
    let coverage=sat(0.86*g.size.y*20./max(1.,eye));
    let level=mix(0.13,1.,smoothstep(0.18,1.0,coverage));
    let glow=natural*(0.20+1.64*mark)*(0.58+0.84*seed)*sparkle*opening*density*level;
    let energy=glow+(0.5*warm+vec3f(0.32,0.82,1.))*crest*opening*2.80*mix(density,1.,0.27);
    let size=max(1.68+0.35*mark+crest*0.64,clamp(0.97*g.size.y/z,0.,52.));
    pos=vec4f(pos.xy+uv*(size*2.)*g.size.zw*z,pos.zw);
    return SignalLight(pos,uv,energy);
}
@fragment fn fleet_fs(v:SignalLight)->@location(0) vec4f{
    let r=dot(v.uv,v.uv);
    let k=sat(1.-r);
    let core=k*k/(1.+8.*r);
    return vec4f(v.energy*(core*1.17+0.114*k*k),0.);
}
