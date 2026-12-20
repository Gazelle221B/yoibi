@group(1) @binding(0) var film:texture_2d<f32>;
@group(1) @binding(1) var halo:texture_2d<f32>;
fn sample_color(uv:vec2f)->vec3f{return textureSampleLevel(film,linear_sampler,uv,0.).rgb;}
fn hot(uv:vec2f)->vec3f{
    let col=sample_color(uv);
    let lum=dot(col,vec3f(0.3,0.6,0.1));
    return col*smoothstep(0.51,2.18,lum);
}
@fragment fn downsample(q:Quad)->@location(0) vec4f{
    let dx=g.size.zw;
    let uv=q.uv;
    let col=hot(uv+dx)+hot(uv-dx)+hot(uv+vec2f(dx.x,-dx.y))+hot(uv+vec2f(-dx.x,dx.y));
    return vec4f(col*0.25,1.);
}
fn wide(uv:vec2f,step:vec2f)->vec4f{
    var c=sample_color(uv)*0.153;
    c+=0.231*(sample_color(uv+step*1.43)+sample_color(uv-step*1.43));
    c+=0.128*(sample_color(uv+step*3.35)+sample_color(uv-step*3.35));
    c+=0.0502*(sample_color(uv+step*5.29)+sample_color(uv-step*5.29));
    c+=0.0143*(sample_color(uv+step*7.21)+sample_color(uv-step*7.21));
    return vec4f(c,1.);
}
@fragment fn blur_x(q:Quad)->@location(0) vec4f{return wide(q.uv,vec2f(5.*g.size.z,0.));}
@fragment fn blur_y(q:Quad)->@location(0) vec4f{return wide(q.uv,vec2f(0.,4.*g.size.w));}
fn luma(v:vec3f)->f32{return sqrt(dot(max(vec3f(0.),v),vec3f(0.243,0.672,0.085)));}
fn antialias(uv:vec2f)->vec3f{
    let mid=sample_color(uv);
    let px=g.size.zw;
    let d=px*0.74;
    let y=luma(mid);
    let a=luma(sample_color(uv-d));let b=luma(sample_color(uv+vec2f(d.x,-d.y)));
    let c=luma(sample_color(uv+vec2f(-d.x,d.y)));let e=luma(sample_color(uv+d));
    let lo=min(y,min(min(a,b),min(c,e)));
    let hi=max(y,max(max(a,b),max(c,e)));
    if(hi-lo<max(0.052,hi*0.17)){return mid;}
    let axis=vec2f(c+e-a-b,a+c-b-e);
    let dist=clamp(axis/(min(abs(axis.x),abs(axis.y))+0.066*(a+b+c+e)+0.007),vec2f(-5.),vec2f(5.))*px;
    let coarse=0.5*(sample_color(uv-0.16667*dist)+sample_color(uv+0.16667*dist));
    let fine=0.5*coarse+0.25*(sample_color(uv-0.5*dist)+sample_color(uv+0.5*dist));
    let val=luma(fine);
    return mix(mid,select(fine,coarse,val<lo||val>hi),0.84);
}
fn aces(rgb:vec3f)->vec3f{
    let x=max(rgb,vec3f(0.));
    return clamp((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14),vec3f(0.),vec3f(1.));
}
fn grain(p:vec2f)->f32{return fract(52.982*fract(dot(p,vec2f(0.06711,0.00583))))-0.5;}
@fragment fn film_fs(q:Quad)->@location(0) vec4f{
    let uv=q.uv;
    let ab=(uv-0.5)*2.;
    let vignette=smoothstep(0.28,1.87,dot(ab,ab));
    let bloom=min(vec3f(2.9),textureSampleLevel(halo,linear_sampler,uv,0.).rgb);
    var c=antialias(uv)+bloom*0.129;
    let sun=screen(g.vp*vec4f(g.eye.xyz+g.sun.xyz*1500.,1.));
    let facing=sat(dot(ray(vec2f(0.5)),g.sun.xyz));
    let line=sun-0.5;
    let delta=uv-0.5;
    let spark=exp(-21.*length(delta+line*0.68))+exp(-54.*length(delta+line*1.15));
    let rays=p8(facing)*(1.-g.sun.w)*g.solar.w;
    c+=vec3f(0.089,0.034,0.014)*spark*rays;
    c*=g.fx.x*(0.83-0.34*vignette);
    c+=vec3f(0.55,0.036,0.01)*g.fx.y*(0.28+vignette);
    c=aces(c);
    let l=dot(c,vec3f(0.27,0.62,0.11));
    c=mix(vec3f(l),c,1.045);
    c+=vec3f(0.0014,0.003,0.009)*(1.-l);
    c=pow(max(c,vec3f(0.)),vec3f(0.454545));
    c+=grain(q.pos.xy)*(1./250.);
    return vec4f(select(c,pow(max(vec3f(0.),c),vec3f(2.2)),g.fx.w>0.5),1.);
}
