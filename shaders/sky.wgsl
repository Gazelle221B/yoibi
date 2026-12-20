// Double cloud deck. A domain-warped higher stratum and a broken lower
// deck with a sunset lining evaluated along the incident light.
fn sky(dir:vec3f)->vec3f{
    let h=max(0.,dir.y);
    let s=g.solar.xyz;
    let d=sat(dot(dir,s));
    let fair=(1.-g.sun.w)*g.solar.w;
    let moonlight=g.wind.z*(1.-g.sun.w);
    let glow=exp(-length(dir-s)*5.3);
    let warm=horizon(dir);
    let top=mix(mix(vec3f(0.013,0.025,0.069),vec3f(0.013,0.044,0.115),fair),vec3f(0.002,0.005,0.027),g.wind.z);
    let middle=mix(mix(vec3f(0.046,0.079,0.138),vec3f(0.088,0.123,0.275),fair),vec3f(0.01,0.024,0.074),g.wind.z);
    let band=mix(middle,top,smoothstep(0.12,0.65,h));
    var sky=mix(warm,band,1.-exp(-h*11.3));
    sky+=vec3f(1.45,0.294,0.048)*glow*fair;
    let sunray=length(dir-s);
    let disc=1.-smoothstep(0.0162,0.0176,sunray);
    let corona=0.003/(0.0024+sq(sunray));
    let sunlight=vec3f(8.3,5.6,3.5)*disc*fair+mix(vec3f(1.32,0.47,0.132),vec3f(1.62,1.03,0.32),g.wind.w)*corona*fair;
    let t=g.eye.w;
    let plane=dir.xz/(0.055+h);
    let high=plane*vec2f(0.021,0.041)+vec2f(-t*0.00065,0.15);
    let cirrus=smoothstep(0.39,0.79,cloud(high+cloud(high*2.4)*0.045));
    sky+=cirrus*mix(vec3f(0.035,0.024,0.049),vec3f(0.6,0.205,0.09),d)*exp(-1.55*h)*fair;
    let p=plane*0.061+g.eye.xz*0.000093-t*g.wind.xy*0.00094+vec2f(0.29,0.76);
    let w=noise(p*0.73+vec2f(0.04,0.)).ba;
    let curl=p+0.081*(w-0.5);
    let a=noise(curl);
    let b=noise(curl*2.21+0.018*a.ba+vec2f(0.3,t*0.0013)).ab;
    let c=noise(curl*5.92+b*0.031);
    let foam=noise(curl*25.+c.ba*0.21);
    let density=0.53*a.b+0.22*b.x+0.16*c.b+0.09*foam.a+0.19*(w.x-0.5);
    let mass=density-0.5+g.sun.w*0.14-0.115*exp(-13.*sunray)-moonlight*0.04;
    let shadow=cloud(curl+s.xz*0.026);
    let height=smoothstep(-0.06,0.19,mass);
    let billow=(1.-smoothstep(-0.14,0.095,shadow-density))*0.6+0.4*(b.x+c.b*0.7);
    let lit=sat(billow-height*0.87+0.18);
    let lining=exp(-max(mass,0.)*28.)*sat(1.25-shadow);
    let deep=mix(vec3f(0.021,0.039,0.075),vec3f(0.044,0.048,0.126),fair);
    let rose=mix(vec3f(0.105,0.132,0.25),vec3f(0.444,0.087,0.073),sat(d*0.9+0.05)*fair);
    var vapor=mix(deep,rose,lit*lit);
    vapor+=(lining+0.36*lit)*mix(vec3f(0.043,0.055,0.092),vec3f(0.88,0.42,0.143)*(0.22+glow*2.96),d*fair);
    let sheet=smoothstep(-0.031,0.026,mass)*smoothstep(0.004,0.069,h);
    let moon_rim=pow(sat(dot(dir,normalize(vec3f(-0.41,0.31,-0.88)))),12.);
    vapor=mix(vapor,vapor*vec3f(0.19,0.26,0.29)+vec3f(0.027,0.055,0.088)*moon_rim*lining,g.wind.z);
    sky=mix(sky,vapor,sheet*0.94);
    sky+=sunlight*(1.-0.86*sheet);
    let column=normalize(dir.xz+0.00001);
    let rays=cloud(column*0.85+vec2f(t*0.00041,0.24));
    sky+=glow*vec3f(0.83,0.39,0.17)*rays*rays*fair;
    sky+=g.weather.w*vec3f(0.6,0.73,0.99)*(0.44+lit);
    // Project the upper hemisphere onto the unit disc. Hashes are stable
    // across camera pans. A second sparse octave adds a handful of beacons.
    if(moonlight>0.003 && h>0.012){
        let az=dir.xz/(1.+h);
        let stars=az*318.;
        let cell=floor(stars);
        var seed=fract(cell.xyx*vec3f(0.1031,0.103,0.0973));
        seed+=dot(seed,seed.yzx+33.33);
        let point=fract((seed.xxy+seed.yxx)*seed.zyx);
        let pos=fract(stars)-0.21-0.58*point.xy;
        let star=(1.-smoothstep(0.026,0.17,length(pos)))*smoothstep(0.987,0.9999,point.z);
        let sparkle=0.83+0.17*sin(t*1.5+point.x*128.);
        let star_tint=mix(vec3f(0.62,0.8,1.42),vec3f(1.32,1.13,0.91),point.y);
        let mist=cloud(az*1.23+0.084);
        let belt=exp(-sq((az.x+az.y*0.37+0.13)*7.3))*smoothstep(0.32,0.72,mist);
        var galaxy=vec3f(0.012,0.023,0.046)*belt;
        galaxy+=star*star_tint*sparkle*(0.81+2.6*belt);
        let moon=normalize(vec3f(-0.41,0.31,-0.88));
        let q=dir-moon;
        let r=length(q);
        let disc=1.-smoothstep(0.0224,0.024,r);
        let pits=noise(q.xy*6.3+0.42).ba;
        let maria=0.80+0.20*smoothstep(0.37,0.61,pits.x*0.72+pits.y*0.28);
        let glow=0.14*exp(-r*8.)+0.49*exp(-r*36.);
        galaxy+=vec3f(0.48,0.73,1.16)*(glow+disc*1.88*maria);
        sky+=galaxy*(1.-sheet*0.91)*smoothstep(0.012,0.135,h)*moonlight;
    }
    return sky;
}
@fragment fn sky_fs(q:Quad)->@location(0) vec4f{
    let dir=ray(q.uv);
    let clouds=sky(dir);
    if(g.fx.z>0. && dir.y<0.){
        // Continue the sea far past the grid when the gallery camera rises
        // several kilometres above the lanterns.
        let ink=mix(vec3f(0.0021,0.007,0.027),vec3f(0.012,0.028,0.072),p4(1.-sat(-dir.y)));
        return vec4f(mix(ink,clouds,smoothstep(-0.034,0.,dir.y)),1.);
    }
    return vec4f(clouds,1.);
}
