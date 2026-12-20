struct Pencil{
    @location(0) p:vec2f,
    @location(1) uv:vec2f,
    @location(2) color:vec4f,
    @location(3) kind:f32,
}
struct Letter{
    @builtin(position) pos:vec4f,
    @location(0) uv:vec2f,
    @location(1) color:vec4f,
    @location(2) @interpolate(flat) kind:f32,
}
@vertex fn ink_vs(v:Pencil)->Letter{
    let p=vec4f(v.p*vec2f(2.,-2.)+vec2f(-1.,1.),0.,1.);
    return Letter(p,v.uv,v.color,v.kind);
}
@group(1) @binding(0) var art:texture_2d<f32>;
@fragment fn ink_fs(i:Letter)->@location(0) vec4f{
    let size=vec2f(textureDimensions(atlas));
    let px=max(1.,dot(vec2f(5.)/size,vec2f(0.5)/max(fwidth(i.uv),vec2f(0.000001))));
    var a=i.color.a;
    var rgb=i.color.rgb;
    let dx=fwidth(i.uv);
    if(i.kind>3.5){
        let feather=max(dx.x,0.00001);
        a*=sat(0.5+(1.-length(i.uv))/feather);
    }else if(i.kind>2.5){
        // Signed lateral distance and half width in physical pixels.
        a*=min(2.*i.uv.y,sat(i.uv.y+0.5-abs(i.uv.x)));
    }else if(i.kind>1.5){
        let pic=textureSampleLevel(art,linear_sampler,i.uv,0.);
        rgb*=pic.rgb;a*=pic.a;
    }else if(i.kind>0.5){
        let s=textureSampleLevel(atlas,linear_sampler,i.uv,0.).rgb;
        let d=max(min(s.r,s.g),min(max(s.r,s.g),s.b))-0.5;
        a*=sat(d*px+0.516+0.062*(1.-smoothstep(1.1,2.8,px)));
    }
    return vec4f(select(rgb,pow(rgb,vec3f(2.2)),g.fx.w>0.5),a);
}
