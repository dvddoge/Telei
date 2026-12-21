//! Procedural portraits. rusSL lowers these Rust shader functions at build time.
russl::russl! {
struct Scene {
    viewport: Vec4, // width, height, time, world
    bounds: Vec4,   // origin, radius, hover
    voice: Vec4,
    lens: Vec4,     // horizontal anchor (0 = sky only), zoom, mirror, outline
}
#[group(0)] #[binding(0)] static P: Uniform<Scene>;
#[group(0)] #[binding(1)] static NOISE: Texture2D<f32>;
#[group(0)] #[binding(2)] static WRAP: Sampler;

struct VsOut { #[builtin(position)] pos: Vec4 }
const CORNERS: [Vec2;3] = [Vec2::new(-1.0,-1.0), Vec2::new(3.0,-1.0), Vec2::new(-1.0,3.0)];
#[vertex]
fn vs(#[builtin(vertex_index)] vi:u32)->VsOut {
    VsOut{pos:Vec4::new(CORNERS[vi],0.0,1.0)}
}

fn sat(x:f32)->f32 { x.clamp(0.0,1.0) }
fn sq(x:f32)->f32 {x*x}
fn fall(x:f32)->f32 { (-x*x).exp() }
fn rot(p:Vec2,a:f32)->Vec2 {
    Vec2::new(p.x*a.cos()-p.y*a.sin(),p.x*a.sin()+p.y*a.cos())
}
fn noise(p:Vec2)->f32 { NOISE.sample_level(WRAP,(p+0.5)/256.0,0.0).x }
fn fb(q:Vec2)->f32 {
    let mut p=q;
    let mut a=0.512;
    let mut f=0.0;
    for _j in 0..6 {
        f+=a*noise(p);
        p=Vec2::new(1.62*p.x+1.23*p.y,1.62*p.y-1.23*p.x)+7.1;
        a*=0.5;
    }
    f
}
fn star(uv:Vec2,t:f32,cut:f32)->f32 {
    let cell=uv.floor();
    let h=noise(cell);
    if h<cut { return 0.0; }
    let v=uv.fract()-0.14-0.72*Vec2::new(noise(cell+45.0),noise(cell-25.0));
    let d=v.dot(v);
    let size=sq((h-cut)/(1.0-cut));
    let twinkle=0.66+0.34*(t*(1.9+size)+cell.x*53.0+cell.y*71.0).sin();
    let mut rays=0.0;
    if size>0.85 {
        rays=0.7*((-v.x.abs()*100.0-v.y.abs()*10.0).exp()+(-v.y.abs()*100.0-v.x.abs()*14.0).exp());
    }
    (0.32+0.9*size)*twinkle*((-d*1110.0/(size+0.24)).exp()+0.23*(-d*60.0).exp()+rays)
}
const BASE:[Vec3;6]=[Vec3::new(22.0,11.0,51.0), Vec3::new(43.0,12.0,47.0), Vec3::new(6.0,18.0,40.0),Vec3::new(46.0,15.0,28.0),Vec3::new(8.0,19.0,55.0),Vec3::new(22.0,8.0,43.0)];
const NEB:[Vec3;6]=[Vec3::new(115.0,60.0,216.0),Vec3::new(154.0,50.0,107.0),Vec3::new(12.0,77.0,118.0),Vec3::new(155.0,53.0,47.0),Vec3::new(47.0,81.0,182.0),Vec3::new(108.0,39.0,154.0)];
const HUE:[Vec3;6]=[Vec3::new(196.0,148.0,255.0),Vec3::new(255.0,155.0,196.0),Vec3::new(92.0,233.0,221.0),Vec3::new(255.0,163.0,78.0),Vec3::new(143.0,181.0,255.0),Vec3::new(225.0,115.0,246.0)];
const MOONS:[Vec3;6]=[Vec3::new(0.217,0.37,0.145),Vec3::new(0.759,0.319,0.099),Vec3::ZERO,Vec3::new(0.277,0.594,0.171),Vec3::ZERO,Vec3::new(0.749,0.46,0.112)];
fn planet(uv:Vec2,i:i32,t:f32,sky:Vec3)->Vec3 {
    let moon=MOONS[i];
    let hue=HUE[i];
    let neb=NEB[i];
    let p=(uv-moon.xy)*Vec2::new(2.33,1.0)-Vec2::new(0.026*(t*0.47).sin(),0.024*(t*0.76).sin());
    let q=p/moon.z;
    let d=q.length();
    let ab=rot(q,0.37+0.098*(t*0.54).sin());
    let mut c=sky+hue*(0.51*(-p.length()*6.5).exp());
    if d<1.0 {
        let z=(1.0-d*d).sqrt();
        if i==0 {
            let trade=fb(Vec2::new(ab.x*2.0+72.0+t*0.49,ab.y*14.0+z*2.0));
            let light=sat(0.22+0.71*q.x-0.87*q.y-0.41*z);
            let day=neb.lerp(hue,0.38+0.62*trade);
            c=Vec3::new(39.0,19.0,85.0).lerp(day,0.08+light*0.9+0.056*trade+0.17*(1.0-z));
            c+=hue*(1.0-z).powf(3.0)*(0.4+0.56*light);
        } else if i==1 {
            if (q-Vec2::new(0.36,-0.33)).length()>0.87 {c=hue+Vec3::new(35.0,78.0,49.0)*(1.0-z*0.35);}
        } else if i==3 {
            c=Vec3::new(255.0,113.0,47.0).lerp(Vec3::new(255.0,221.0,150.0),0.65-0.5*q.y);
        } else {
            c=neb.lerp(Vec3::new(237.0,180.0,255.0),0.48+0.48*fb(p*32.0+t*0.1));
        }
    }
    if i==0 && (d>1.0 || ab.y>0.0) {
        let r=(ab*Vec2::new(1.0,4.93)).length();
        let rings=sat((r-1.13)*16.0)*sat((1.96-r)*13.0);
        let glow=0.24+0.3*noise(Vec2::new(r*71.0,3.9))+0.19*(r*32.0).sin();
        c+=hue*(rings*glow+0.38*(-(r-1.99).abs()*58.0).exp());
    }
    c
}
fn heavens(uv:Vec2,i:i32,t:f32,voice:f32)->Vec3 {
    let base=BASE[i];
    let neb=NEB[i];
    let hue=HUE[i];
    let x=uv.x;
    let y=uv.y;
    let u=(i as f32)*8.97+x;
    let haze=fb(Vec2::new(u*5.0+0.068*t,y*2.5+0.048*t));
    let dust=fb(Vec2::new(u*6.7+haze*1.68+t*0.105,y*5.0+haze*1.6));
    let band=fall((y-0.73+x*0.66+0.16*(u*6.3+0.14*t).sin())*3.7);
    let lum=fall((x-0.5)*3.0)*fall((y-0.49)*3.0);
    let mut c=base.lerp(neb,y*y*0.85+0.32*lum);
    c+=neb*(0.80*band*sq(sat((dust-0.24)*2.25)));
    c+=hue*(0.47*sq(sat((dust-0.39)*3.0))*band+0.36*fall((y-0.73)*5.0)*fall((x-0.5)*1.9)+voice*0.2*lum);
    let st=Vec2::new(u*2.33+0.009*t,y+0.002*t);
    c+=Vec3::new(233.0,221.0,255.0)*(star(st*11.0,t,0.808)*0.95+star(st*35.0,t,0.925)*0.84+star(st*68.0,t,0.933)*0.49);
    if i==2 {
        for k in 0..3 {
            let o=k as f32;
            let ridge=0.29+0.2*(x*6.0+o*0.77+t*0.55).cos()+0.17*x+0.28*fb(Vec2::new(x*5.0+t*0.28,12.0+o))+o*0.08;
            let h=y-ridge;
            let mut tint=Vec3::new(78.0,232.0,198.0);
            if k==1 {tint=Vec3::new(14.0,175.0,216.0);}
            if k==2 {tint=Vec3::new(103.0,88.0,214.0);}
            let amp=0.18+0.6*fb(Vec2::new((x+y*0.05)*83.0+t*1.75,o));
            c+=tint*(amp*sat(-h*32.0)*(h.min(0.0)*8.0).exp()*(1.0-0.64*sq((x*3.3).sin())));
        }
    } else if i==4 {
        for k in 0..5 {
            let a=k as f32;
            let phase=(t*(0.41+a*0.031)+a*0.389).fract();
            let origin=Vec2::new(0.27+0.209*a,0.05+0.14*(a*14.0).sin());
            let dx=(x-origin.x)*2.33+phase*1.16;
            let dy=y-origin.y+(x-origin.x)*2.33*(0.52+0.12*a.sin());
            let line=(-dy.abs()*278.0).exp()+0.22*(-dy.abs()*50.0).exp();
            let fade=sat(phase*9.0)*sat((1.0-phase)*4.0);
            c+=Vec3::new(178.0,199.0,255.0)*(line*sat(1.0-dx*2.66)*sat(1.0+dx*300.0)+1.6*(-Vec2::new(dx,dy).length()*89.0).exp())*fade;
        }
    } else {
        c=planet(uv,i,t,c);
        if i!=0 {
            let cloud=fb(Vec2::new(u*6.0+haze-t*0.19,y*11.0+dust*0.77));
            let edge=0.8-y*0.52+0.13*(x*11.0+(i as f32)+t*0.31).sin();
            let v=sat(0.8+(edge-cloud)*3.0+dust*0.33);
            c=c.lerp((base*1.2).lerp(hue,0.12+v*v*0.57),sat((cloud-edge)*10.0)*sat((y-0.12)*1.56));
        }
    }
    if y>0.31 {
        for k in 0..5 {
            let q=k as f32;
            let xx=u+(0.003+0.0029*q)*(t*0.39).sin();
            let z=q+(i as f32)*3.0;
            let depth=(x-0.49).abs();
            let n=fb(Vec2::new(xx*8.3+q*12.3,z))-0.5;
            let mut hi=0.728+q*0.060-depth.powf(1.8)*0.64+n*0.34+0.04*(x*12.0+q*2.56).sin();
            if i==3 {
                let mesa=noise(Vec2::new(xx*12.9,z+1.8));
                hi=0.742+q*0.054+n*0.119-0.19*sat((mesa-0.65)*19.0)-0.245*depth*depth;
            } else if i==1 {hi+=0.078;} else if i==2 || i==5 {
                hi+=0.037;
                if k>=2 {
                    let s=xx*(358.0-q*67.0);
                    hi-=0.035*q*noise(Vec2::new(s.floor(),q))*sat(1.0-(s.fract()-0.5).abs()*2.8)+0.012*noise(Vec2::new(xx*580.0,y*41.0));
                }
            }
            if y>hi {
                c=base.lerp(neb,0.43).lerp(Vec3::new(7.0,6.0,20.0),q*0.24);
                c+=hue*(fall((x-0.5)*4.0)*(-q*0.53).exp()*0.46+(-16.0*(y-hi)-q*0.62).exp()*0.1);
            }
        }
    }
    let edge=sq(2.0*x-1.0)+sq(2.0*y-1.0);
    c*=0.96-0.285*edge.min(1.6);
    let motes=star((uv*Vec2::new(2.33,1.0)+Vec2::new(0.021*t,0.064*t))*6.8,t,0.90);
    (c+hue*motes*0.74+(noise((uv*Vec2::new(1142.0,920.0)).floor())-0.5)*6.4)/255.0
}
// All distances and materials live in helmet space. The march is orthographic.
fn local(p:Vec3,ang:Vec3)->Vec3 {
    let a=rot(p.xy,-ang.z);
    let b=rot(Vec2::new(a.y,p.z),-ang.x);
    let c=rot(Vec2::new(a.x,b.y),ang.y);
    Vec3::new(c.x,b.x,c.y)
}
fn world(p:Vec3,ang:Vec3)->Vec3 {
    let a=rot(p.xz,-ang.y);
    let b=rot(Vec2::new(p.y,a.y),ang.x);
    Vec3::new(rot(Vec2::new(a.x,b.x),ang.z),b.y)
}
fn rounded(p:Vec2,h:Vec2,r:f32)->f32 {
    let q=p.abs()-h+r;
    q.max(Vec2::ZERO).length()+q.x.max(q.y).min(0.0)-r
}
fn cyl(p:Vec2,z:f32,r:f32,h:f32,f:f32)->f32 {
    rounded(Vec2::new(p.length(),z),Vec2::new(r,h),f)
}
fn box3(p:Vec3,h:Vec3,r:f32)->f32 {
    let q=p.abs()-h+r;
    q.max(Vec3::ZERO).length()+q.x.max(q.y).max(q.z).min(0.0)-r
}
fn cone(p:Vec3,a:Vec3,b:Vec3,r:f32,s:f32)->f32 {
    let v=p-a;
    let w=b-a;
    let t=sat(v.dot(w)/w.dot(w));
    (v-w*t).length()-r-(s-r)*t
}
fn put(prev:Vec2,d:f32,m:f32)->Vec2 {
    if d<prev.x {return Vec2::new(d,m);}
    prev
}
fn field(p:Vec3,i:i32)->Vec2 {
    let x=p.x;
    let y=p.y;
    let z=p.z;
    let u=x.abs();
    let v=Vec3::new(u,y,z);
    let b=Vec3::new(x,(y-0.01)*1.09,z*1.05);
    let mut h=Vec2::new(box3(b,Vec3::new(0.82,0.83,0.74),0.66)*0.91,0.0);
    let glass=Vec3::new(x,(y+0.045)*1.29,z-0.439+0.23*x*x+0.31*y*y);
    h=put(h,box3(glass,Vec3::new(0.785,0.692,0.392),0.389)*0.63,2.0);
    h=put(h,box3(glass,Vec3::new(0.759,0.665,0.416),0.404)*0.63,1.0);
    h=put(h,box3(glass,Vec3::new(0.732,0.63,0.466),0.418)*0.706,3.0);
    let pad=p.yz+Vec2::new(0.05,0.03);
    h=put(h,cyl(pad,u-0.803,0.343,0.11,0.073),2.0);
    h=put(h,cyl(pad,u-0.915,0.285,0.101,0.069),0.0);
    h=put(h,cyl(pad,u-1.008,0.184,0.023,0.021),1.0);
    h=put(h,cyl(pad,u-1.03,0.113,0.016,0.015),4.0);
    if i==0 {
        h=put(h,cone(p,Vec3::new(-0.41,0.45,-0.08),Vec3::new(-0.595,1.07,-0.075),0.043,0.036),2.0);
        h=put(h,(p-Vec3::new(-0.6,1.088,-0.075)).length()-0.12,4.0);
        h=put(h,(p-Vec3::new(-0.45,0.6,-0.07)).length()-0.108,1.0);
        h=put(h,box3(p-Vec3::new(0.0,0.596,0.485),Vec3::new(0.193,0.091,0.048),0.042),1.0);
        h=put(h,box3(p-Vec3::new(0.0,0.597,0.53),Vec3::new(0.105,0.026,0.013),0.012),4.0);
    } else if i==1 {
        h=put(h,cone(v,Vec3::new(0.49,0.5,-0.02),Vec3::new(0.72,1.023,-0.09),0.309,0.064)*0.76,0.0);
        h=put(h,cone(v,Vec3::new(0.54,0.62,0.14),Vec3::new(0.696,0.948,0.019),0.153,0.024)*0.74,5.0);
        for j in 0..3 {
            h=put(h,box3(v-Vec3::new(0.195*(j as f32),0.67,0.37),Vec3::new(0.042,0.081,0.07),0.035),1.0);
        }
    } else if i==2 {
        let ear=Vec3::new(rot(v.xy-Vec2::new(0.414,0.921),0.28),z);
        h=put(h,box3(ear+Vec3::new(0.0,0.0,0.082),Vec3::new(0.167,0.526,0.146),0.145),0.0);
        h=put(h,box3(ear-Vec3::new(0.0,0.035,0.047),Vec3::new(0.09,0.42,0.061),0.061),1.0);
        h=put(h,(v-Vec3::new(0.41,0.61,0.39)).length()-0.072,4.0);
    } else if i==3 {
        h=put(h,cone(v,Vec3::new(0.56,0.5,0.035),Vec3::new(0.855,0.874,0.04),0.205,0.116),1.0);
        h=put(h,cone(v,Vec3::new(0.85,0.865,0.04),Vec3::new(0.907,1.155,0.12),0.12,0.019)*0.8,1.0);
        h=put(h,cone(v,Vec3::new(0.35,0.69,-0.41),Vec3::new(0.66,1.067,-0.48),0.133,0.028),0.0);
        h=put(h,cone(v,Vec3::new(0.6,-0.317,0.31),Vec3::new(0.95,-0.465,0.373),0.115,0.028),0.0);
    } else if i==4 {
        for j in 0..3 {
            let a=j as f32;
            h=put(h,cone(v,Vec3::new(0.806,0.19-a*0.1,-0.06),Vec3::new(1.123-a*0.012,0.645-a*0.197,-0.24),0.122,0.052),if j==1 {1.0} else {0.0});
        }
        h=put(h,cyl(p.xz,y-1.04,0.47,0.03,0.024).max(0.434-p.xz.length()),4.0);
    } else {
        let hat=Vec3::new(rot(p.xy-Vec2::new(0.0,0.633),-0.1),z);
        h=put(h,cyl(Vec2::new(hat.x,z*1.05),hat.y,1.109,0.08,0.077),0.0);
        h=put(h,cone(hat,Vec3::new(0.0,-0.055,0.0),Vec3::new(-0.044,0.52,0.0),0.654,0.29)*0.8,0.0);
        h=put(h,cone(hat,Vec3::new(-0.03,0.472,0.0),Vec3::new(0.36,0.729,0.0),0.31,0.079)*0.69,0.0);
        h=put(h,(hat-Vec3::new(0.449,0.706,0.005)).length()-0.099,4.0);
        h=put(h,cyl(hat.xz,hat.y-0.14,0.594,0.079,0.058),1.0);
        h=put(h,box3(hat-Vec3::new(0.0,0.148,0.591),Vec3::new(0.108,0.092,0.04),0.028),5.0);
    }
    h
}

const BODY:[Vec3;6]=[Vec3::new(166.0,140.0,252.0),Vec3::new(255.0,141.0,186.0),Vec3::new(112.0,231.0,235.0),Vec3::new(238.0,87.0,44.0),Vec3::new(215.0,220.0,250.0),Vec3::new(112.0,62.0,170.0)];
const INNER:[Vec3;6]=[Vec3::new(92.0,56.0,177.0),Vec3::new(207.0,76.0,131.0),Vec3::new(24.0,131.0,157.0),Vec3::new(255.0,193.0,78.0),Vec3::new(75.0,119.0,233.0),Vec3::new(202.0,112.0,232.0)];
const NEON:[Vec3;6]=[Vec3::new(209.0,178.0,255.0),Vec3::new(255.0,156.0,214.0),Vec3::new(92.0,255.0,250.0),Vec3::new(255.0,189.0,70.0),Vec3::new(120.0,199.0,255.0),Vec3::new(245.0,152.0,255.0)];
fn eye(v:Vec2,i:i32)->f32 {
    let x=v.x;
    let y=v.y;
    if i==1 { return ((v+Vec2::new(0.0,0.06)).length()-0.124).abs().max(-y-0.016)-0.033; }
    if i==3 { return rounded(Vec2::new(x,y-x*0.47),Vec2::new(0.119,0.046),0.037); }
    if i==4 { return (x.abs().powf(0.67)+y.abs().powf(0.67)).powf(1.5)*0.52-0.077; }
    if i==5 {return rounded(rot(v.abs(),-0.85),Vec2::new(0.127,0.038),0.038);}
    rounded(v,Vec2::new(0.065,0.13),0.064)
}
fn shade(p:Vec3,hit:Vec2,i:i32,ang:Vec3,v:Vec4,t:f32)->Vec3 {
    let e=Vec3::new(0.002,0.0,0.0);
    let n=(Vec3::new(field(p+e,i).x,field(p+e.yxz,i).x,field(p+e.yzx,i).x)-hit.x).normalize();
    let nd=world(n,ang);
    let r=nd*(2.0*nd.z)-Vec3::new(0.0,0.0,1.0);
    let light=sat(nd.dot(Vec3::new(-0.47,0.78,0.41)));
    let edge=sq(1.0-sat(nd.z));
    let soft=sq(sat(nd.dot(Vec3::new(0.78,0.55,-0.3))));
    let bottom=sat(nd.dot(Vec3::new(0.35,-0.87,0.35)));
    let shine=sat(r.dot(Vec3::new(-0.579,0.70,0.42))).powf(27.0)+0.3*sat(r.dot(Vec3::new(0.65,0.696,-0.305))).powf(14.0);
    let stripe=(-(r.y-0.66+r.x*0.16).abs()*30.0).exp()*sat(-r.x*1.65+0.46);
    let neon=NEON[i];
    let inner=INNER[i];
    let m=hit.y;
    if m==3.0 {
        let mut c=Vec3::new(13.0,10.0,29.0)+inner*(0.05+0.18*sat(r.y));
        c+=neon*(0.235*shine+0.27*stripe+edge*0.34)+Vec3::new(107.0,100.0,156.0)*(0.47*sat(r.y*5.0-3.27)*sat(2.0*r.z));
        let a=Vec2::new(p.x.abs()-0.284,p.y+0.085);
        let blink=fall(((t*(0.21+(i as f32)*0.013)+0.141*(i as f32)).fract()-0.64)*42.0);
        let mut d=eye(a/(1.0+0.075*v.x),i).lerp(rounded(a,Vec2::new(0.09,0.019),0.018),blink);
        if i==0 || i==2 || v.y>0.01 {
            let smile=(((p.xy+Vec2::new(0.0,0.159)).length()-0.08).abs()-0.018).max(p.y+0.19);
            let open=rounded(Vec2::new(p.x,p.y+0.242),Vec2::new(0.076-0.02*v.z,0.016+0.06*v.x),0.013+0.039*v.x);
            d=d.min(smile.lerp(open,sat(v.x*2.0)));
        }
        c+=neon*(sat(0.5-d*56.0)*0.97+(0.33+0.17*v.x)*(-14.0*d.max(0.0)).exp());
        if i==1 { c+=Vec3::new(255.0,85.0,142.0)*sat(1.0-sq((p.x.abs()-0.44)/0.093)-sq((p.y+0.209)/0.05)).sqrt(); }
        return c;
    }
    if m==4.0 {return neon*(0.79+light*0.44+0.2*v.x)+255.0*(light*0.24+shine);}
    let mut b=BODY[i];
    if m==1.0 {b=inner;}
    if m==2.0 {b=Vec3::new(37.0,30.0,58.0);}
    if m==5.0 {b=Vec3::new(255.0,172.0,95.0);}
    let ao=1.0-0.32*sat(0.85-field(p+n*0.055,i).x/0.055)-0.33*sat(0.85-field(p+n*0.195,i).x/0.195);
    let mut c=b*(0.46+0.62*light+0.24*soft)+inner*(0.43*bottom);
    c+=Vec3::new(255.0,248.0,255.0)*(0.36*shine+0.18*stripe+0.33*edge)+neon*(0.52*soft+0.31*edge+0.14*v.x*edge);
    c+=Vec3::new(124.0,108.0,187.0)*(0.56*sat(r.dot(Vec3::new(-0.76,-0.38,-0.54))).powf(6.0));
    c*ao
}
const POSE:[Vec4;6]=[Vec4::new(0.15,0.31,-0.1,0.18),Vec4::new(-0.07,-0.27,0.13,0.12),Vec4::new(0.1,0.27,0.11,0.295),Vec4::new(0.07,-0.36,-0.12,0.125),Vec4::new(0.12,0.27,-0.13,0.15),Vec4::new(-0.07,-0.18,0.12,0.238)];
fn helmet(uv:Vec2,i:i32,t:f32,v:Vec4,sky:Vec3)->Vec3 {
    let pose=POSE[i];
    let now=t+2.7*(i as f32);
    let size=(if i==5 {48.5} else {52.0})*(1.0+0.044*v.y+0.054*v.w);
    let q=uv*Vec2::new(1.0,-1.0)/size+Vec2::new(0.0,pose.w);
    if q.x.abs()>1.28 || q.y< -1.08 || q.y>1.6 {return sky;}
    let ang=Vec3::new(pose.x+0.075*(now*1.5).sin()-v.w*0.16+0.06*v.z,
        pose.y*(1.0-0.53*v.y)+0.14*(now*0.92).sin(),pose.z+0.068*(now*1.27).cos()+0.086*v.w*(now*3.7).sin());
    let start=local(Vec3::new(q,1.46),ang);
    let dir=local(Vec3::new(0.0,0.0,-1.0),ang);
    let mut dist=0.0;
    for _step in 0..58 {
        let pos=start+dir*dist;
        let h=field(pos,i);
        if h.x<0.0011 {return shade(pos,h,i,ang,v,t)/255.0;}
        dist+=h.x;
        if dist>2.6 {break;}
    }
    sky
}


// The event horizon, the lit planet and the dust share one scene coordinate system.
// p is measured in apparent radii, so the lens stays circular in every viewport.
fn cosmos(point:Vec2,res:Vec2,i:i32,t:f32)->Vec3 {
    let unit=res.y*P.lens.z;
    let p=(point-P.lens.xy*res)/unit;
    let d=p.length();
    let q=rot(p,0.249+0.029*(0.19*t).sin());
    let tint=HUE[i]/255.0;
    let fog=NEB[i]/255.0;
    let u=point/res.y;
    let po=u*2.1+Vec2::new(t*0.018,(i as f32)+2.6);
    let g=fb(po);
    let fil=fb(po*2.15+g*1.91);
    let dust=fb(po*3.62+fil*2.85+g);
    let veil=fall((q.y-0.27+(g-0.51)*1.94)*0.87);
    let sky=Vec3::new(0.067,0.046,0.122);
    let s=u+Vec2::new(0.003*t,0.001*t);
    let stars=star(s*12.0,t,0.75)*0.91+star(s*29.0,t,0.84)+star(s*64.0,t,0.945)*0.69;
    let grain=(noise(point.floor())-0.5)*0.023;
    let cloudy=(0.18+veil)*(0.042+0.64*sq(sat((dust-0.26)*1.8))+0.31*fil*g);
    let night=sky+fog*cloudy+Vec3::new(0.94,0.85,1.0)*(stars+grain);
    let mut c=night;
    if P.lens.w< -2.5 { return night; }
    if P.lens.w< -1.5 {
        // Thin, backlit atmosphere, cloud bands and a crescent of scattered daylight.
        let rim=(d-1.0).abs();
        let sun=sat(0.39-0.87*q.x-0.62*q.y);
        let heat=(-rim*6.0).exp()*sun;
        c+=fog*(heat*0.98+0.32*fall(d*0.7));
        if d<1.0 {
            let z=(1.0-d*d).max(0.0).sqrt();
            let a=q+Vec2::new(t*0.024,z*0.4);
            let m=fb(a*3.7+fb(a*1.8));
            let cloud=fb(a*Vec2::new(8.5,16.5)+m*3.4);
            let ocean=fb(a*Vec2::new(4.6,14.8)+cloud*0.75+z);
            let day=sat(0.51-0.82*q.x-0.39*q.y-1.19*z);
            let surface=fog.lerp(tint,sat(0.5+1.85*(ocean-0.53)+0.8*(cloud-0.5)));
            let light=day*(0.52+0.58*cloud+0.42*m);
            c=Vec3::new(0.042,0.026,0.096)+surface*(light+0.075*cloud)+fog*(0.17*heat+0.48*sun*sq(1.0-z));
            let cities=sat((noise((a*152.0).floor())-0.93)*27.0)*fall((ocean-0.5)*39.0)*sat((m-0.43)*6.0);
            c+=Vec3::new(1.0,0.67,0.36)*cities*0.85+grain;
        }
        c+=tint*((0.045+sun)*((-rim*29.0).exp()*0.76+fall(rim*182.0)));
        let flare=(q-Vec2::new(-0.866,-0.5)).length();
        c+=tint*(1.32*fall(flare*19.0)+0.5*fall(flare*4.0));
        return c;
    }
    // The far side of the accretion disc bends up around the shadow.
    let v=q/(d+0.001);
    let r=(d-1.0).abs();
    let tilt=0.16;
    let l=Vec2::new(q.x,q.y/tilt).length();
    let striae=fb(Vec2::new(l*6.5-t*0.27,v.x*2.0+v.y+t*0.28));
    let arc=fb(Vec2::new(r*15.0,v.x*2.5+t*0.32+3.0*v.y));
    let hot=Vec3::new(1.0,0.86,0.96);
    let pink=Vec3::new(1.0,0.35,0.73);
    let color=fog.lerp(pink,sat(0.55+0.34*v.x+0.23*(arc-0.5)));
    let shine=(0.84-0.43*v.x)*(0.64+0.5*arc);
    c+=fog*(0.37*fall(d*0.45)+0.72*fall((d-1.0)*1.55));
    c+=color*(shine*(0.22+1.6*arc)*(-r*4.9).exp());
    if d<1.0{
        c=Vec3::new(0.017,0.009,0.042)+fog*(0.18*sq(d)+grain*0.4);
    }
    let ring=fall(r*83.0)+0.64*fall(r*23.0)+0.13*fall((r-0.065)*190.0);
    c+=hot*(shine*ring)+color*(shine*1.13*fall(r*10.0));
    let belt=sat(1.0-(l-1.16)*0.34);
    let near=sat((q.y-0.003)*68.0);
    let plane=sat((d-0.99)*43.0).max(near);
    let strand=(0.55+0.18*(l*21.0+fil*7.0-t*0.44).sin())*sq(striae)*3.0;
    let streak=sat((l-1.08)*15.0)*belt*plane;
    let strength=streak*(0.48+strand)*(1.07-0.19*q.x);
    c+=color*(strength*0.94)+hot*sq(strength)*0.27;
    let haze=fall((q.y-0.15)*4.0)*fall(q.x*0.41);
    c+=pink*(0.29*haze+0.48*fall((q.y-0.18)*18.0)*fall(q.x*0.57));
    c+=hot*(0.7*fall((l-1.2)*23.0)*plane);
    return c;
}

#[fragment] #[location(0)]
fn fs(input:VsOut)->Vec4 {
    let res=P.viewport.xy;
    let t=P.viewport.z;
    let i=P.viewport.w as i32;
    let v=P.voice;
    let point=input.pos.xy-P.bounds.xy;
    let uv=point/res;
    let edge=rounded(point-res*0.5,res*0.5,P.bounds.z);
    if P.lens.w>1.5{
        let sc=res.y/151.0;
        let f=t+2.7*(i as f32);
        let off=Vec2::new(1.8*(f*0.8).sin(),2.9*(f*1.51).cos()-2.0*v.w);
        let pos=(point-res*0.5)/sc-off;
        let skip=Vec3::new(-3.0,-3.0,-3.0);
        let a=Vec2::new(0.375,0.125)/sc;
        let b=Vec2::new(-0.125,0.375)/sc;
        let v0=helmet(pos-a,i,t,v,skip);
        let v1=helmet(pos+a,i,t,v,skip);
        let v2=helmet(pos-b,i,t,v,skip);
        let v3=helmet(pos+b,i,t,v,skip);
        let n=sat(v0.x+2.0)+sat(v1.x+2.0)+sat(v2.x+2.0)+sat(v3.x+2.0);
        let total=v0+v1+v2+v3-skip*(4.0-n);
        return Vec4::new(total/n.max(1.0),n*0.25);
    }
    if P.lens.w<0.0 {
        return Vec4::new(cosmos(point,res,i,t),sat(0.5-edge));
    }
    let aspect=res.x/res.y;
    let cx=if P.lens.z>0.5 {1.0-uv.x} else {uv.x};
    let crop=(aspect/2.3333).min(1.0);
    let cy=(2.3333/aspect).min(1.0);
    let coord=Vec2::new((cx-0.5)*crop+0.5,(uv.y-0.5)*cy+0.5);
    let mut c=heavens(coord,i,t,v.w);
    let accent=NEON[i]/255.0;
    let over=P.bounds.w;
    let scale=(res.y/216.0).min(res.x/230.0)*P.lens.y*(1.0+over*0.036);
    if P.lens.x>0.0 {
        let q=(point-res*Vec2::new(P.lens.x,0.5))/scale+Vec2::new(252.0,108.0);
        let clock=t+2.7*(i as f32);
        let center=Vec2::new(252.0+3.3*(clock*0.86).sin(),103.0+4.1*(clock*1.88).sin()-5.5*v.w);
        let pos=q-center;
        let len=pos.length();
        if len<119.0 {
            let sh=(pos-Vec2::new(0.0,39.0))*Vec2::new(0.017,0.033);
            c*=1.0-0.75*(-sh.dot(sh)).exp();
            let radius=70.0+5.0*v.w;
            let ring=len-radius;
            c*=1.0-v.y*sat(-ring)*(0.13+0.51*sq(len/radius));
            let orbit=Vec2::new((t*1.26).cos(),(t*1.26).sin())*radius;
            let moon=(pos-orbit).length();
            let beads=sat(3.45-moon)+sat(2.3-(pos+rot(orbit,0.34)).length());
            let lines=sat(1.1-ring.abs())*0.58+sat(1.0-(ring-7.0-v.x*4.0).abs())*0.3+sat(1.0-(ring-15.0-v.x*8.0).abs())*0.2;
            c+=accent*(lines+beads+0.61*fall(moon*0.13)+0.33*fall(ring*0.108)*v.x)*v.y;
            // Four subpixel evaluations of the silhouette and glossy reflections.
            if len<83.0 {
                let pixel=1.0/scale;
                let a=Vec2::new(0.375,0.125)*pixel;
                let b=Vec2::new(-0.125,0.375)*pixel;
                c=(helmet(pos+a,i,t,v,c)+helmet(pos-a,i,t,v,c)
                  +helmet(pos+b,i,t,v,c)+helmet(pos-b,i,t,v,c))*0.25;
            }
        }

    }
    let glow=v.y*P.lens.w;
    let width=(1.05+over*0.7+glow*1.65)*P.lens.w;
    let stroke=Vec3::new(0.16,0.14,0.215)+0.14*sq(1.0-uv.y)+0.12*over;
    c+=accent*(0.29*fall(edge/5.0)+0.18*fall(edge/2.5))*glow;
    let rim=stroke.lerp(accent+0.12,glow);
    let alpha=sat(0.5-edge);
    return Vec4::new(c.lerp(rim,sat(edge+width+0.5)*P.lens.w),alpha);
}
}
