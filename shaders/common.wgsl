// Metres, right-handed Y up. HDR until the lens pass.
struct Scene {
    vp: mat4x4f,
    inv: mat4x4f,
    shade: mat4x4f,
    eye: vec4f,
    sun: vec4f,
    size: vec4f,
    ship: vec4f,
    helm: vec4f,
    wind: vec4f, // prevailing wind, night amount, dawn progress
    solar: vec4f, // true sun vector, daylight
    weather: vec4f,
    light: vec4f,
    right: vec4f,
    up: vec4f,
    fx: vec4f,
    festival: vec4f, // radius, time since batch, opening age, signal age
    bones: array<vec4f,64>,
    waves: array<vec4f,4>,
    lamps: array<vec4f,4>,
    sand: array<vec4f,22>,
    trail: array<vec4f,16>,
    ports: array<vec4f,4>,
    skies: array<vec4f,4>, // horizon of each painted sky (dusk, night, dawn, storm), w 1 if present
}
@group(0) @binding(0) var<uniform> g: Scene;
@group(0) @binding(1) var field: texture_2d<f32>;
@group(0) @binding(2) var sea_sampler: sampler;
@group(0) @binding(3) var atlas: texture_2d<f32>;
@group(0) @binding(4) var linear_sampler: sampler;
fn sat(x:f32)->f32{return clamp(x,0.,1.);}
fn sq(x:f32)->f32{return x*x;}
fn p4(x:f32)->f32{let y=x*x;return y*y;}
fn p8(x:f32)->f32{return sq(p4(x));}
fn noise(p:vec2f)->vec4f{return textureSampleLevel(field,sea_sampler,p,0.);}
fn cloud(p:vec2f)->f32{return noise(p).b;}
fn screen(p:vec4f)->vec2f{return vec2f(p.x,-p.y)/p.w*0.5+0.5;}
fn ray(uv:vec2f)->vec3f{
    let p=g.inv*vec4f(uv*vec2f(2.,-2.)+vec2f(-1,1),0.5,1.);
    return normalize(p.xyz-p.w*g.eye.xyz);
}
fn sun_color()->vec3f{
    let copper=mix(vec3f(2.55,1.13,0.46),vec3f(2.19,1.41,0.65),g.wind.w);
    let key=mix(copper,vec3f(0.32,0.52,0.91),g.wind.z);
    let overcast=mix(vec3f(0.52,0.59,0.84),vec3f(0.19,0.29,0.47),g.wind.z);
    return mix(key,overcast,g.sun.w)+g.weather.w*vec3f(0.7,0.83,1.);
}
// How much each painted sky (dusk, night, dawn, storm) shows, by the amounts that drive the
// procedural one.
fn sky_weights()->vec4f{
    let storm=g.sun.w;
    let clear=(1.-storm)*(1.-g.wind.z);
    return vec4f(clear*(1.-g.wind.w),(1.-storm)*g.wind.z,clear*g.wind.w,storm);
}
fn brightness(c:vec3f)->f32{return dot(c,vec3f(0.2126,0.7152,0.0722));}
fn horizon(dir:vec3f)->vec3f{
    let air=procedural_horizon(dir);
    // With a painted sky, lean the horizon's hue (never its brightness) towards the painting's.
    let w=sky_weights();
    let tint=w.x*g.skies[0].xyz+w.y*g.skies[1].xyz+w.z*g.skies[2].xyz+w.w*g.skies[3].xyz;
    let hue=tint/max(brightness(tint),0.0001);
    return mix(air,hue*brightness(air),0.32*g.skies[0].w);
}
fn procedural_horizon(dir:vec3f)->vec3f{
    let side=pow(sat(0.5+0.5*dot(dir,g.solar.xyz)),3.);
    let dawn=g.wind.w;
    let bright=mix(vec3f(1.13,0.378,0.127),vec3f(1.42,0.68,0.196),dawn);
    let fair=mix(mix(vec3f(0.19,0.205,0.38),vec3f(0.25,0.42,0.55),dawn),bright,side);
    let evening=mix(vec3f(0.022,0.043,0.115),vec3f(0.048,0.10,0.182),sat(dir.z*0.5+0.5));
    let storm=mix(vec3f(0.095,0.165,0.245),vec3f(0.018,0.042,0.088),g.wind.z);
    return mix(mix(fair,evening,g.wind.z),storm,g.sun.w)+g.weather.w*vec3f(0.2,0.32,0.62);
}
fn fog(color:vec3f,dir:vec3f,d:f32)->vec3f{
    let s=sat(g.sun.w+0.38*(1.-smoothstep(100.,330.,distance(g.eye.xz+dir.xz*d,g.weather.xy))));
    let k=1.-exp(-max(d-11.,0.)*(0.0027+0.0047*s));
    let air=horizon(dir);
    let shade=mix(mix(vec3f(0.066,0.083,0.187),vec3f(0.048,0.086,0.137),g.sun.w),vec3f(0.009,0.02,0.055),g.wind.z);
    let hot=p8(max(0.,dot(dir,g.solar.xyz)))*g.solar.w;
    let haze=mix(shade,air,0.11+0.44*k+0.23*hot);
    return mix(color,haze,k);
}
struct Quad{
    @builtin(position) pos:vec4f,
    @location(0) uv:vec2f,
}
@vertex fn triangle(@builtin(vertex_index) i:u32)->Quad{
    let q=vec2f(f32((i<<1u)&2u),f32(i&2u));
    return Quad(vec4f(q*vec2f(2.,-2.)+vec2f(-1.,1.),1.,1.),q);
}
