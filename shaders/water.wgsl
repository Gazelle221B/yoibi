@group(2) @binding(0) var reflected: texture_2d<f32>;
struct SeaVertex {
    @builtin(position) pos:vec4f,
    @location(0) p:vec3f,
    @location(1) slope:vec2f,
    @location(2) crest:f32,
    @location(3) shoal:f32,
    @location(4) breakers:vec2f,
    @location(5) wake:vec3f,
}
fn billow(k:vec4f,p:vec2f)->vec4f{
    let w=dot(k.xy,p)-k.z*g.eye.w;
    let a=k.w;
    return vec4f(a*sin(w),a*cos(w)*k.xy,sin(w));
}
@vertex fn water_vs(@location(0) grid:vec2f)->SeaVertex{
    let origin=floor(g.eye.xz*4.)*0.25;
    let spread=mix(1.,3.2,smoothstep(60.,1250.,g.eye.y)*g.fx.z);
    let xz=origin+grid*spread;
    let storm=1.-smoothstep(165.,290.,distance(xz,g.weather.xy));
    let scale=1.+storm*1.2;
    var wave=vec4f(0.);
    for(var i=0u;i<4u;i++){wave+=billow(g.waves[i],xz);}
    let t=g.eye.w;
    let d=length(grid);
    let fine=1.-smoothstep(42.,180.,d);
    var r=vec4f(0.);
    if(fine>0.){
        r=billow(vec4f(0.955,0.438,3.05,0.068),xz)
         +billow(vec4f(-0.698,1.731,4.45,0.023),xz)
         +billow(vec4f(2.144,1.82,5.26,0.012),xz);
    }
    let p=vec3f(xz.x,(wave.x+r.x*fine)*scale,xz.y);
    let n=(wave.yz+r.yz*fine)*scale;
    var shoal=300.;
    var shore=vec2f(0.);
    for(var i=0u;i<22u;i++){
        let rock=g.sand[i];
        let q=distance(xz,rock.xy)-rock.z;
        if(q<shoal){shoal=q;shore=rock.xy;}
    }
    var foam=0.;
    var fizz=0.;
    var streak=0.;
    if(distance(xz,g.ship.xz)<120.){
        let rel=xz-g.ship.xz;
        let a=dot(-rel,g.helm.xy);
        let lateral=abs(dot(rel,vec2f(-g.helm.y,g.helm.x)));
        let cut=smoothstep(-7.3,-3.,a)*(1.-smoothstep(4.,9.,a));
        let waterline=0.55+1.74*sin(sat((a+7.8)/16.)*3.1415926);
        let velocity=sat(g.helm.z*0.116);
        let contact=exp(-sq((lateral-waterline)*1.92))*cut;
        let bow=smoothstep(-7.8,-5.7,a)*(1.-smoothstep(-4.5,6.,a));
        let spray=exp(-sq((lateral-0.61-(a+7.5)*0.415)/(0.4+0.064*(a+8.))));
        foam=contact*(0.38+0.84*velocity)+spray*bow*velocity;
        var edge=200.;
        var aft=0.;
        var last=g.trail[0].xy;
        for(var j=1u;j<16u;j++){
            let b=g.trail[j].xy;
            let axis=b-last;
            let k=sat(dot(xz-last,axis)/max(dot(axis,axis),0.01));
            let e=distance(last+axis*k,xz);
            if(e<edge){edge=e;aft=mix(g.trail[j-1u].z,g.trail[j].z,k);}
            last=b;
        }
        let span=1.47+aft*0.145;
        let wake=smoothstep(4.,9.,aft)*(1.-smoothstep(21.,47.,aft))*exp(-aft*0.026)*velocity;
        let track=exp(-sq((edge-span)/(0.51+aft*0.048)));
        let body=exp(-sq(edge/(1.53+aft*0.092)));
        let arcs=0.5+0.5*cos(aft*2.0-edge*1.3+t*4.5);
        fizz=wake*(track*1.33+body*(0.42+arcs*0.48));
        streak=wake*(0.47*track+0.68*body);
    }
    for(var i=0u;i<4u;i++){
        let v=g.ports[i];
        let rel=xz-v.xy;
        let a=dot(-rel,v.zw);
        let lateral=abs(dot(rel,vec2f(-v.w,v.z)));
        foam+=exp(-sq((lateral-2.-a*0.25)/(1.3+max(0.,a)*0.054)))*smoothstep(-6.,2.,a)*(1.-smoothstep(6.,44.,a))*0.8;
    }
    return SeaVertex(g.vp*vec4f(p,1.),p,n,wave.w*0.25+0.036*r.w,shoal,shore,vec3f(foam,fizz,streak));
}
fn ripple(p:vec2f)->vec2f{
    let a=noise(p).ba;
    let b=noise(p+vec2f(0.002,0.)).ba;
    let c=noise(p+vec2f(0.,0.002)).ba;
    return vec2f(b.x-a.x+0.7*(b.y-a.y),c.x-a.x+0.7*(c.y-a.y));
}
@fragment fn water_fs(i:SeaVertex)->@location(0) vec4f{
    let t=g.eye.w;
    let p=i.p.xz;
    let dir=normalize(i.p-g.eye.xyz);
    let distance_eye=distance(i.p,g.eye.xyz);
    let s=g.sun.xyz;
    let storm=g.sun.w;
    let wind=g.wind.xy;
    let near=1.-smoothstep(30.,180.,distance_eye);
    let details=1.-smoothstep(14.,44.,distance_eye);
    let a=p*vec2f(0.028,0.086)+t*vec2f(-0.018,-0.070);
    let b=vec2f(p.x-p.y,p.y+0.85*p.x)*vec2f(0.082,0.21)+vec2f(0.054,-0.069)*t;
    let broken=noise(a*0.33).ba;
    let swash=a+broken*0.07;
    var detail=ripple(swash)*0.74;
    if(near>0.01){detail+=ripple(b+broken*0.039)*vec2f(0.65,0.89)*near;}
    if(details>0.01){
        let capillary=ripple(2.6*b-a+t*0.04);
        let cross_wave=cos(vec2f(dot(p,vec2f(4.7,7.1))-t*8.92,dot(p,vec2f(-9.1,2.3))-t*9.41)+broken*3.7);
        detail+=(capillary*0.33+vec2f(0.017,0.028)*cross_wave.x+vec2f(-0.021,0.007)*cross_wave.y)*details;
    }
    let folds=noise(p*vec2f(0.021,0.069)-t*vec2f(0.0037,0.021)+0.055*broken).ba;
    let ridges=noise(p*vec2f(0.053,0.12)+t*vec2f(-0.016,0.055)+0.011*folds).ba;
    let chops=(noise(a*0.51).ba-0.5)*0.27+(folds-0.5)*0.41+(ridges-0.5)*near*0.27;
    let n=normalize(vec3f(-i.slope.x,1.,-i.slope.y)+vec3f(detail.x+chops.x,0.,detail.y+chops.y)*(1.+0.66*storm));
    let edge=sat(1.+dot(dir,n));
    let fresnel=0.035+0.92*edge*p4(edge);
    let h=normalize(s-dir);
    let refl=reflect(dir,n);
    let fwd=sat(dot(refl,s));
    let up=sat(refl.y);
    let sky=mix(horizon(refl),mix(vec3f(0.024,0.054,0.12),vec3f(0.04,0.07,0.115),storm),1.-exp(-up*5.5));
    let shade=mix(shade_at(i.p,0.00039),1.,0.14+0.34*g.wind.z);
    let highlight=sat(dot(h,n));
    let glint=(pow(highlight,668.)*3.25+pow(highlight,122.)*0.47)*(1.-0.45*g.wind.z);
    let shoal=1.-smoothstep(0.,22.,i.shoal+(broken.y-0.5)*12.);
    let scatter=sat(0.36+0.33*i.crest+i.p.y*0.12+0.26*n.z);
    let rim=sat(dot(-dir,-s)*0.6+0.4);
    let water=mix(vec3f(0.002,0.007,0.042),vec3f(0.002,0.073,0.155),scatter);
    let refraction=vec3f(0.002,0.169,0.178)*(shoal+sat(i.crest-0.17)*rim*1.22);
    let sea=(water+refraction)*(0.18+0.82*shade)*(1.-0.66*storm)*(1.-0.46*g.wind.z)+vec3f(0.002,0.041,0.037)*g.wind.w;
    let distortion=n.xz*vec2f(0.065,0.116)+vec2f(0.,i.p.y*0.28/max(4.,distance_eye));
    let uv=i.pos.xy*g.size.zw;
    let glass=textureSampleLevel(reflected,linear_sampler,clamp(uv+distortion,vec2f(0.001),vec2f(0.999)),0.);
    let under=mix(sky,glass.rgb,glass.a*0.95);
    let sheen=mix(sea,under,0.025+0.74*fresnel);
    let sparkle=glint*sun_color()*(1.-0.95*storm)*(0.14+0.86*shade)*(1.-0.84*glass.a);
    var color=sheen+sparkle+mix(vec3f(0.29,0.095,0.034),vec3f(0.05,0.09,0.18),g.wind.z)*p8(fwd)*fresnel*(1.-storm);
    let grain=noise(p*0.126+t*0.018+broken*0.11).ba;
    let lace=noise(b*1.42+grain*0.095).a;
    let foamgrain=grain.x*0.51+grain.y*0.22+lace*0.27;
    let fringe=abs(i.shoal+3.+7.*(broken.x-0.5)+1.15*cos(t*1.85-i.shoal*0.53));
    let beach=(1.-smoothstep(0.2,6.2,fringe))*(0.68+0.52*broken.y);
    let cap=smoothstep(0.36-0.24*storm,0.88-storm*0.22,i.crest+0.75*(broken.x-0.5)+0.36*(ridges.x-0.5));
    let wake=i.wake.x+i.wake.y;
    let foam=sat(max(beach,cap)+wake*0.65);
    let filigree=smoothstep(0.71,0.83,foamgrain+foam*0.32)*smoothstep(0.,0.32,foam);
    let froth=sat(foam*(0.13+1.39*foamgrain)+filigree*0.77-0.19);
    let white=mix(vec3f(0.24,0.48,0.57),vec3f(0.69,0.91,0.98),shade)*(0.64+0.39*grain.x-0.4*storm);
    color=mix(color,white*(1.-0.57*g.wind.z),froth*0.86);
    let fire=i.wake.z*(0.23+g.ship.w*1.32)*pow(foamgrain*1.6,2.)+filigree*wake*0.37;
    color+=vec3f(0.005,0.52,0.54)*fire;
    // Glimmer of the four salvage cores, broken up by the surface slope.
    for(var k=0u;k<4u;k++){
        let light=g.lamps[k];
        let q=light.xyz-i.p;
        let f=sat(dot(refl,normalize(q)));
        color+=light.w*vec3f(0.013,1.66,1.54)*(0.65+pow(f,95.)*18.)/(1.+dot(q,q)*0.052);
    }
    let along=length(p-g.ship.xz);
    color+=vec3f(0.01,0.078,0.102)*g.ship.w*exp(-along*0.13);
    let haze=1.-exp(-0.00205*max(distance_eye-28.,0.)*(1.+4.*storm));
    let sky_edge=horizon(dir)*(0.61+0.28*storm);
    let ink=mix(vec3f(0.0021,0.007,0.027),vec3f(0.012,0.028,0.072),p4(1.-sat(-dir.y)));
    let deep=mix(ink,horizon(dir),smoothstep(-0.034,0.,dir.y));
    color=mix(color,mix(sky_edge,deep,g.fx.z),haze);
    color=mix(color,horizon(dir),smoothstep(3200.,4330.,distance_eye)*(1.-g.fx.z));
    return vec4f(color,1.);
}
