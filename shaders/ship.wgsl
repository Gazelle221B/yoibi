struct ModelVertex {
    @location(0) p: vec3f,
    @location(1) n: vec4f,
    @location(2) paint: vec4u,
    @location(3) attr: vec3f,
    @location(4) a: vec4f,
    @location(5) b: vec4f,
    @location(6) c: vec4f,
    @location(7) origin: vec4f,
    @location(8) props: vec4f,
}
struct Surface{
    @builtin(position) pos:vec4f,
    @location(0) world:vec3f,
    @location(1) n:vec3f,
    @location(2) base:vec3f,
    @location(3) uv:vec2f,
    @location(4) @interpolate(flat) mat:u32,
    @location(5) emission:f32,
    @location(6) local:vec3f,
    @location(7) @interpolate(flat) props:vec4f,
}
fn rotate_part(q:vec4f,p:vec3f)->vec3f{
    return p+2.*cross(q.xyz,cross(q.xyz,p)+q.w*p);
}
fn animate(v:ModelVertex)->vec3f{
    let m=v.paint.a;
    var p=v.p;
    let t=g.eye.w;
    if(m==5u){
        let reef=v.props.y;
        // Bought sails carry the height each vertex reefs to; the procedural rig has three heads.
        let head=select(select(select(9.22,11.42,p.y>9.4),8.48,p.z< -1.),v.attr.z,v.attr.z>0.);
        p.y=mix(p.y,head,reef);
        let fly=sin(v.attr.y*2.7)+v.attr.y*0.23;
        let flutter=0.097*sin(3.75*t+v.attr.x*6.8+p.y*1.2)+0.065*sin(6.2*t-p.x*3.4+p.y*2.5);
        let billow=sin(3.14159265*v.attr.y);
        let fold=sin(v.attr.x*54.+p.y*0.75+t*1.47);
        p.z+=(fly*flutter+billow*fold*0.033)*(1.-reef);
        p.y+=v.attr.y*v.attr.y*(1.-reef)*0.045*sin(5.3*t+v.attr.x*11.);
    }
    if(m==6u){
        let u=v.attr.x;
        p.x+=u*(0.34*sin(t*5.7-6.*u)+0.14*sin(t*8.1-9.*u+p.y*3.));
        p.y+=u*(0.11*sin(t*4.5-6.*u));
    }
    if(v.n.w<0.){
        let island=g.sand[u32(round(-v.n.w*127.))-1u];
        return p+vec3f(island.x,0.,island.y);
    }
    if(v.n.w>0.){
        let i=2u*(u32(round(v.n.w*127.))-1u);
        p=rotate_part(g.bones[i],p)+g.bones[i+1u].xyz;
    }
    return (mat4x4f(v.a,v.b,v.c,v.origin)*vec4f(p,1.)).xyz;
}
fn srgb8(c:vec3f)->vec3f{let k=c/255.;return k*(k*0.93+0.07);}
// The livery of a bought sail, painted from its uv as atelier's canvas.rs stitches the procedural
// sails: a gold-edged hem, and on the widest sail the four-flame sun on a red ground.
fn livery(uv:vec2f,kind:u32,aspect:f32)->vec3f{
    let enemy=kind>3u;
    let k=select(kind,kind-3u,enemy);
    let red=srgb8(select(vec3f(184.,33.,39.),vec3f(104.,33.,48.),enemy));
    let ivory=srgb8(select(vec3f(255.,233.,184.),vec3f(69.,56.,67.),enemy));
    let edge=srgb8(select(vec3f(255.,187.,68.),vec3f(127.,84.,63.),enemy));
    let gold=srgb8(select(vec3f(255.,195.,72.),vec3f(167.,111.,67.),enemy));
    let flash=srgb8(select(vec3f(255.,235.,146.),vec3f(212.,151.,98.),enemy));
    let shadow=srgb8(select(vec3f(220.,104.,31.),vec3f(117.,61.,54.),enemy));
    let ground=select(ivory,red,k<3u);
    let other=select(red,ivory,k<3u);
    // Distance to the nearest edge in widths of the sail, so the hem is as wide up as across.
    let hem=min(uv,vec2f(1.)-uv);
    let d=min(hem.x,hem.y/max(aspect,0.05));
    var c=ground;
    if(k<3u){
        if(d<0.018){c=edge;}else if(d<0.034){c=red*0.7;}else if(d<0.062){c=other;}else if(d<0.08){c=edge;}
    }else{
        if(d<0.025){c=edge;}else if(d<0.06){c=other;}
    }
    if(k!=1u){return c;}
    let q=(uv-0.5)/vec2f(0.3,min(0.45,0.3*aspect));
    let rad=length(q);
    if(rad>=1.){return c;}
    if(rad<0.11){return flash;}
    if(rad<0.199){return gold;}
    if(rad<0.229){return shadow;}
    if(rad<0.27){return red;}
    if(rad<0.36){return gold;}
    // Undo the curl of the flames, then find where along its quarter this ray falls.
    let twist=max(0.99-rad,0.);
    let theta=atan2(q.y,q.x)+1.34*twist*twist+0.44*twist;
    let quarter=1.5707963;
    let local=theta-quarter*round(theta/quarter);
    let a=(tan(local)+1.)*0.5;
    let peak=select((1.-a)/0.5625,a/0.4375,a<0.4375);
    let tongue=0.404+0.536*peak;
    if(rad>=tongue){return red;}
    let r=0.36+(rad-0.36)*0.44/(tongue-0.36);
    if(a<0.0625||a>0.9375||(r>0.443&&r<0.68&&a>0.53&&a<0.62)){return red;}
    if(a>0.78||(r>0.74&&a>0.52)){return shadow;}
    if(a<0.19||(r>0.74&&a<0.44)){return flash;}
    return gold;
}
fn model(v:ModelVertex,mirror:bool)->Surface{
    var p=animate(v);
    if(v.paint.a==9u){
        let bend=min(1.,abs(v.attr.y))*0.16*sin(g.eye.w*2.3+dot(p,vec3f(0.31,0.19,0.13)));
        p+=vec3f(g.wind.x,0.,g.wind.y)*bend;
    }
    let ov=select(p,vec3f(p.x,-p.y,p.z),mirror);
    var rest=v.n.xyz;
    var rgb=vec3f(v.paint.rgb)/255.;
    // A sail's third attribute is its reef height, never emission.
    var e=select(v.attr.z,0.,v.paint.a==5u);
    if(v.n.w>0.){
        let i=2u*(u32(round(v.n.w*127.))-1u);
        rest=rotate_part(g.bones[i],rest);
        if(v.paint.w==7u || v.paint.w==11u){
            e*=g.bones[i+1u].w;
            if(i>=42u&&i<56u&&v.props.w>0.){rgb=vec3f(0.34,1.,0.94);}
        }
    }
    let n=normalize(mat3x3f(v.a.xyz,v.b.xyz,v.c.xyz)*rest);
    if(v.paint.w==7u||v.paint.w==11u){e*=v.props.x;}
    if(v.paint.w>=14u){
        let on=f32(v.paint.w-13u)<=v.props.w;
        e*=select(0.,v.props.x,on);
        rgb=select(vec3f(0.09,0.17,0.23),vec3f(1.,0.61,0.23),on);
    }
    var base=rgb*(rgb*0.93+0.07);
    // A bought sail's colour names its livery; carry the pattern as emission and its shape as base.
    if(v.paint.a==5u && v.attr.z>0. && v.paint.r>=1u && v.paint.r<=6u){
        e=f32(v.paint.r);
        base=vec3f(f32(v.paint.g)/50.,0.,0.);
    }
    return Surface(g.vp*vec4f(ov,1.),p,n,base,v.attr.xy,v.paint.a,e,v.p,v.props);
}
@vertex fn object_vs(v:ModelVertex)->Surface{return model(v,false);}
@vertex fn mirror_vs(v:ModelVertex)->Surface{return model(v,true);}
@vertex fn shade_vs(v:ModelVertex)->@builtin(position) vec4f{return g.shade*vec4f(animate(v),1.);}

fn radiance(v:Surface,lite:bool)->vec3f{
    let sun=g.sun.xyz;
    let m=v.mat;
    let dir=normalize(v.world-g.eye.xyz);
    let view=-dir;
    var n=normalize(v.n);
    if((m==5u || m==6u || m==9u || m==12u) && dot(n,view)<0.){n=-n;}
    let d=distance(v.world,g.eye.xyz);
    let shadow=shade_at(v.world+n*0.036,0.000095);
    let h=normalize(sun+view);
    let rim=p4(1.-sat(dot(view,n)));
    let brass=m==2u;
    let iron=m==3u;
    let metal=brass||iron;
    let weave=m==5u||m==6u||m==12u;
    let bright=m==7u||m==11u||m>=14u;
    var albedo=v.base;
    let painted=m==5u && v.emission>0.5;
    if(painted){albedo=livery(v.uv,u32(round(v.emission)),v.base.r);}
    let ao=sat(0.7+0.28*n.y+v.world.y*0.056);
    var ao2=1.;
    var diff=sat(dot(n,sun)*0.8+0.2);
    var texture_tint=vec3f(1.);
    var gloss=select(0.08,0.61,metal);
    var rough=select(30.,69.,metal);
    if(!lite && d<450.){
        let uv=vec2f(v.local.x+v.local.z*0.74,v.local.y+v.local.z*0.12);
        let grain=noise(uv*vec2f(0.41,0.99)).ba;
        let dust=noise(uv*0.026).ba;
        var variation=0.88+0.22*grain.x;
        if(m==0u||m==1u){
            let oak=noise(vec2f(uv.x*0.097,(uv.y+0.028*dust.x)*2.72)).b;
            variation=0.62+oak*0.66;
            let wet=1.-smoothstep(0.26,1.47,v.world.y+0.21*(dust.y-0.5)+0.088*grain.y);
            gloss+=0.33*wet;
            rough+=35.*wet;
            variation*=1.-0.28*wet;
            ao2=0.77+0.21*dust.x;
        }
        if(weave){
            let hem=min(v.uv,vec2f(1.)-v.uv);
            let panel=v.uv.x*9.;
            let seams=abs(fract(panel+0.5)-0.5);
            let ridge=cos(panel*6.28318+0.48*sin(v.uv.y*6.+panel*0.64+0.8*g.eye.w));
            let ragged=sin((v.uv.y+v.uv.x*0.076+grain.y*0.004)*183.);
            let double_layer=smoothstep(0.016,0.052,min(hem.x,hem.y));
            let dye=0.61+0.26*grain.y+0.3*dust.x+0.09*ridge+0.033*ragged;
            let stitching=0.68+0.32*smoothstep(0.008,0.048,seams);
            variation=dye*mix(1.,stitching*(0.76+0.24*double_layer),select(0.,1.,m==5u));
            let stripe=0.5+0.5*sin(v.uv.y*7.5+v.uv.x*1.8-0.22*ridge);
            diff=0.046+(0.24+0.15*stripe)*abs(dot(n,sun));
            gloss=0.013;
        }
        if(m==8u||m==10u){
            let beach=1.-smoothstep(0.35,1.55,v.world.y+0.37*dust.x);
            let rock=noise(uv*0.104+0.074*dust).a;
            variation=(0.51+0.6*rock+0.27*grain.y+0.15*dust.x)*(1.-beach*0.36);
            ao2=0.59+0.73*dust.x;
            gloss+=beach*0.34;
        }
        if(m==9u){diff=0.42+0.58*abs(dot(n,sun));}
        if(metal){variation=0.75+0.52*grain.x;}
        albedo*=variation;
    }
    let sky_fill=mix(vec3f(0.27,0.21,0.26),vec3f(0.47,0.61,0.98),0.5+0.5*n.y);
    let ambient=sky_fill*(0.32+0.26*ao)*(1.-0.52*g.sun.w)*mix(vec3f(1.),vec3f(0.35,0.51,0.76),g.wind.z);
    let direct=sun_color()*(0.13+0.87*shadow)*(0.88-0.22*g.sun.w);
    let bounce=vec3f(0.042,0.28,0.29)*max(0.,-n.y);
    var color=albedo*(ambient*ao2+diff*direct+bounce);
    let shine=gloss*pow(sat(dot(h,n)),rough);
    let tint=select(vec3f(1.),mix(albedo,vec3f(1.,0.56,0.22),0.55),brass);
    color+=shine*tint*direct*2.4+rim*(0.047+gloss*0.26)*sky_fill;
    if(metal){
        let reflection=reflect(dir,n);
        let glint=smoothstep(-0.018,0.14,reflection.y);
        color+=tint*(0.028+0.24*glint+0.27*rim)*horizon(reflection);
    }
    if(weave){
        let thin=p8(sat(dot(dir,sun)));
        let trans=thin*(0.18+0.82*shadow)*(1.-g.sun.w);
        let sail_tint=mix(vec3f(0.35,0.19,0.061),vec3f(0.055,0.089,0.17),g.wind.z);
        let backlight=0.54+0.46*sat(dot(-n,sun));
        color+=(albedo+0.015)*sail_tint*(trans+0.026)*backlight;
        if(m==5u){
            let foot=pow(v.uv.y,3.)*0.26;
            color+=foot*vec3f(0.28,0.099,0.016)*(0.15+min(v.props.w,4.)*0.21)*v.props.x;
            color+=vec3f(0.045,0.027,0.012)*trans*sat(albedo.r-albedo.g);
        }
    }
    if(bright){
        color+=v.base*(v.emission*0.94);
        if(v.emission>0.1){color+=v.emission*0.093;}
    }else if(!painted){color+=v.emission*albedo;}
    if(v.props.w>=0. && d<140.){
        let delta=v.local-vec3f(0.,3.75,5.75);
        let cabin=1.85/(1.+dot(delta,delta));
        let lantern=vec3f(1.14,0.42,0.087)*(0.62+min(1.,v.props.w*0.34));
        color+=(albedo+0.08)*lantern*cabin*v.props.x;
        color+=v.props.z*vec3f(1.,0.28,0.08);
    }
    return fog(color,dir,d);
}
@fragment fn object_fs(v:Surface)->@location(0) vec4f{return vec4f(radiance(v,false),1.);}
@fragment fn mirror_fs(v:Surface)->@location(0) vec4f{
    if(v.world.y< -0.6){discard;}
    return vec4f(radiance(v,true),1.);
}
