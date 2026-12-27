/* meta
{"title":"Gargantua","family":"space","roles":["pick"],"energy":2,"mood":[0.54,0.46],
 "cover":"world","rings":["none"],"demo_palette":"ember",
 "maps":[[4096,2048]],"clock":[0.48,0.065,0.61],"ring_hold":3.6,"soft_rise":0.18,
 "eye":{"at":[-0.167,0.363,0.36],"sway":[0.082,0.019,0.015],"pace":[0.061,0.072,0.072]},
 "ring_fx":{"shade":0.0,"rays":0.0,"dust":0.0,"shock":0.0,"rim":0.0},
 "post":{"bloom":0.44,"threshold":0.77,"vignette":0.29,"ca":0.095,"grain":0.42,
         "punch":0.0,"punch_impact":0.0,"flash":0.035}}
*/
// Gargantua ("Periapsis" until it was finished; its id stays periapsis).
// The light from one disk meets the eye on several paths.
// All distances in the lens are in units of the critical impact parameter.
// The camera and differential rotation use the integrated clock. The clock
// runs at 0.506 in the quietest passages and 0.61 in a drop. Light follows
// the full-rate spectrum independently. Only a main drop drives front().
// The gas shines a quarter more in drops and loud passages (shine), and a
// hairline inside the ring carries the waveform of the moment (lens).
#define PIX (2.0 / u_res.y)
const float HAIR=0.55;    // the waveform's hairline in the shadow: as strong as a second version had it
const float SWING=0.0127; // and how far the wave moves it: 0.75 of that version's wave on screen (0.020, a smaller hole)
float sq(float x){ return x*x; }
float bell(float x){ return exp(-x*x); }
float line(float d, float w, float px){
    float a=sqrt(w*w+0.32*px*px);
    return w/a*bell(d/a);
}
float inside(float d, float px){ return 1.0-smoothstep(-px,px,d); }
vec3 tint(vec3 c){ return c/max(0.012,max(c.r,max(c.g,c.b))); }
float shutter(){ return u_time-u_dt*round(u_time/u_dt); }
float drum(){ return u_kick*(0.10+0.90*u_big); }
float release(){ return u_drop*sq(1.0-sat(u_build+u_impact)); }
// The gas shines a quarter more in drops and in loud passages (the owner, 2026-12-18).
// A gain on its light only: its highlights also run whiter, its opacity stays.
float shine(){ return 1.0+0.38*max(release(),smoothstep(0.60,0.90,u_energy)); }
float front(float delay, float width){
    float t=u_hits[0].x+shutter();
    return bell((t-delay)/width)*smoothstep(0.0,0.07,t)*(1.0-smoothstep(2.8,3.5,t));
}

// Move the sampling footprint with a launched note, even within the shutter.
float note(float freq, float seconds){
    vec2 n=vec2(textureSize(u_spec,0));
    vec2 uv=(vec2(freq*(n.x-1.0),60.0*(seconds-shutter()))+0.5)/n;
    vec2 a=vec2(1.32,0.63)/n, b=vec2(-0.54,1.95)/n;
    float x=0.34*textureLod(u_spec,uv,0.0).r
           +0.21*(textureLod(u_spec,uv-a,0.0).r+textureLod(u_spec,uv+a,0.0).r)
           +0.12*(textureLod(u_spec,uv-b,0.0).r+textureLod(u_spec,uv+b,0.0).r);
    return sat((x-0.22)*1.52);
}

// Low-frequency attacks travel with the current. A sustained bass
// note keeps the lane hot without launching the same accent again.
float bassFront(float age){
    float attack=note(0.17,age)-note(0.17,age+0.115);
    return sat(2.7*attack)*(0.13+0.87*u_big);
}

struct Light { vec3 night; vec3 cold; vec3 flame; vec3 core; };
Light lighting(){
    vec3 a=tint(C_MID), b=tint(C_HI), c=tint(C_HOT);
    return Light(mix(tint(C_LOW),a,0.33),mix(a,vec3(1.0),0.16),
                 b*mix(vec3(1.0),b,0.33),mix(c,vec3(1.0),0.14));
}

// Slow orbital parallax. Even at the instant of a drop the view follows
// only integrated time. The music moves the plasma within this frame.
// The head's "eye" is the dark over the disk, which goes with this.
struct View { vec2 center; float scale; float roll; float tilt; };
View camera(){
    float phase=TAU*u_seed;
    float arc=sin(0.072*u_clock+phase);
    float scale=0.458+0.019*arc;
    vec2 center=vec2(-0.167+0.082*cos(0.061*u_clock+phase),0.163+0.019*arc);
    float roll=0.215+0.042*arc+0.052*(u_seed-0.50);
    float tilt=0.123+0.016*cos(0.110*u_clock+phase);
    return View(center,scale,roll,tilt);
}

// A fourth order Taylor step in orbital angle. x = impact / radius,
// x'' + x = k*x^2. Stop the orbit on capture or escape, including the
// backward extension of an escaped ray which would make a phantom disk.
vec2 orbit(vec2 state, float k, float angle){
    float h=angle/9.0;
    float x=state.x, v=state.y;
    for(int j=0;j<9;j++){
        float f=k*x;
        float a=x*(f-1.0), g=2.0*f-1.0;
        float jerk=g*v, snap=g*a+2.0*k*v*v;
        x+=h*(v+h*(0.5*a+h*(jerk/6.0+h*snap/24.0)));
        v+=h*(a+h*(0.5*jerk+h*(snap/6.0+h*(g*jerk+6.0*k*v*a)/24.0)));
        if(x<0.0 || k*x>1.50) return vec2(-1.0,0.0);
    }
    return vec2(x,v);
}

// Four independent fields at one point of a flow.
vec4 field4(vec3 p){
    vec3 f=fract(p);
    return texture(u_noise,(floor(p)+f*f*(3.0-2.0*f)+0.5)/64.0)-0.5;
}

// Orbiting streams. Each octave shears along an orbit of its own. Use
// unit vectors for longitude so that no seam ever runs through the plasma.
vec3 turbulence(vec2 az, vec2 dir, float lr, float footprint, float wind){
    float t=u_clock;
    vec2 a=rot(0.15*t-1.8*lr)*az, b=rot(0.24*t-1.2*lr)*az;
    vec2 roll=(1.0-smoothstep(-0.5,0.75,az.y))*(rot(0.48*lr-0.083*t)*dir);
    vec3 z=vec3(4.5*a+2.1*roll,7.0*lr+wind);
    float eddy=tnoise(z+13.0*u_seed)-0.5;
    float curl1=tnoise(2.31*z+eddy+0.13*t)-0.5;
    float whorl=eddy+0.46*curl1;
    float fine=1.0-smoothstep(0.003,0.02,footprint);
    float fold=lr+0.061*whorl+0.015*(tnoise(vec3(b*21.0,lr*51.0+whorl*5.0))-0.5);
    vec3 stir=vec3(roll*13.0,fold*8.7+2.8*whorl);
    float shear=fbm3(stir+fbm3(stir*0.76)*1.92);
    fold+=0.047*(shear-0.5);
    vec3 p=vec3(b*8.3+3.8*roll,fold*25.0+wind);
    float filaments=0.0, amp=1.0;
    for(int i=0;i<6;i++){
        float n=tnoise(p)-0.5;
        float mask=1.0-smoothstep(0.40,1.7,footprint*abs(25.0*exp2(float(i))));
        filaments+=amp*n*mask;
        p=vec3(rot(0.87)*p.xy*2.13,p.z*2.02)+vec3(13.3,4.5,18.1)+n*0.92;
        amp*=0.73;
    }
    float thread=tnoise(vec3(a*19.0,fold*207.0+wind))-0.5;
    float body=tnoise(vec3(2.0*a,lr*12.4+wind));
    float clumps=fbm3(stir*2.23+0.38*filaments+2.9*shear);
    float lace=bell((clumps-0.61)/0.102);
    return vec3(whorl,filaments*0.91+thread*0.39*fine+(lace-0.3)*0.45,body);
}

// A narrow strip of the back half spans most of the sky. Give its
// strands both an orbital longitude and a length along the magnified arc.
// Gas seen below the hole is inverted, but still flows to the right.
vec2 streamers(vec2 dir, vec2 az, float lr, float b, float footprint, float px){
    float t=u_clock;
    float d=0.31*lr;
    float span=0.31*footprint+0.26*px/max(b,0.7);
    vec2 path=vec2(dir.x,abs(dir.y));
    vec2 a=rot(0.72*d-0.086*t)*path;
    vec2 e=rot(1.28*d-0.153*t)*path;
    vec2 shear=rot(0.18*t-1.42*lr)*az;
    vec3 z=vec3(a*6.6+1.7*shear,8.7*d+13.9*u_seed);
    vec4 lift=field4(z);
    vec4 eddy=field4(2.35*z+1.35*lift.xyz+vec3(11.4,0.15*t,0.0));
    vec4 curl=field4(5.28*z+2.57*lift.xyz+1.05*eddy.xyz);
    vec3 twist=lift.xyz+0.42*eddy.yzw+0.17*curl.xyz;
    vec3 strand=vec3(12.0*e+4.6*shear,46.0*d+10.2*u_seed)+twist*vec3(0.94,1.21,1.82);
    vec4 m=field4(strand);
    vec4 f=field4(strand*2.11+0.83*m.zxy);
    vec4 g=field4(strand*4.32+1.57*m.zxy+0.73*f.wyz);
    float fine=1.0-smoothstep(0.0031,0.011,span);
    float core=line(m.w+0.26*f.y,0.065,21.0*span)
              +0.91*line(m.x+0.19*f.z,0.041,19.0*span)
              +0.78*line(f.w+0.2*g.y,0.063,33.0*span);
    float glints=line(g.z,0.066,52.0*span)+0.78*line(g.y,0.05,54.0*span);
    float shade=1.55*m.y+1.13*f.x+fine*0.90*g.w-0.76*line(m.z+0.2*f.x,0.081,17.0*span);
    return vec2(exp2(shade),core+0.79*fine*glints);
}

// Emissivity and optical depth at a crossing. The far side of the
// disk is magnified into an arc. Resolve pitches along that arc, then
// unwind the score toward the outer edge as notes travel through it.
vec4 plasma(float radius, vec2 az, vec2 dir, float b, float footprint, float px,
            bool secondary, Light L){
    if(radius<0.70 || radius>8.6) return vec4(0.0);
    float lr=log(radius);
    float face=smoothstep(-0.42,0.88,az.y);
    float lag=max(0.0,lr-0.045)*0.78;
    float swing=0.70*lag+0.087*sin(0.19*u_clock+u_seed*TAU);
    float lane=mix((rot(-swing)*vec2(dir.x,abs(dir.y))).x,sin(1.43*az.x+0.48*swing),face);
    float pitch=0.48+0.44*lane;
    float volume=note(pitch,lag);
    float old=note(pitch,lag+0.113);
    float attack=sat(2.8*(volume-old));
    float power=volume*volume;
    float wave=front(0.12+1.29*max(0.0,lr),0.14+0.06*abs(lr));
    float wind=4.1+8.4*u_seed+0.097*u_clock;
    vec3 n=turbulence(az,dir,lr,footprint,wind);
    float flame=0.73*n.x+n.y+0.64*(n.z-0.5);
    float rim=smoothstep(0.77,1.18,radius-0.038*n.x);
    float tail=6.5+0.39*sin(0.082*u_clock+u_seed*TAU);
    float veil=1.0-smoothstep(tail-2.5,tail+1.3,radius-1.75*n.x-0.55*flame);
    float mass=rim*veil*(1.0-smoothstep(7.0,8.55,radius));
    float heat=exp2(clamp(2.59*flame,-4.0,2.85));
    float doppler=dir.x*min(1.0,b/radius);
    float peak=exp(-0.69*max(0.0,radius-1.1));
    float beaming=exp2(1.72*doppler);
    float inner=bell((lr-0.16)/0.17);
    float strength=0.32+0.22*u_energy+0.47*release()-0.28*u_build;
    float spark=0.60*power+1.82*attack+2.06*wave+1.47*inner*u_impact;
    float light=(0.043+0.18*peak)*beaming*heat*(strength+spark+inner*drum()*0.68);
    float drawn=(1.0-face)*(1.0-smoothstep(0.026,0.075,footprint));
    if(drawn>0.0){
        vec2 strands=streamers(dir,az,lr,b,footprint,px);
        float shine=0.20+0.39*strands.x+strands.y*(0.54+0.52*attack+0.49*wave);
        light*=mix(1.0,shine,drawn);
    }
    light*=1.0+0.27*inner;
    light/=1.0+0.055*light;
    light*=shine();
    vec3 c=mix(L.flame*L.flame,L.flame,smoothstep(0.01,0.32,light));
    c=mix(c,L.cold,(0.21*face+0.14*smoothstep(3.4,5.5,radius))*(1.0-0.66*wave));
    c=mix(c,L.core,0.81*smoothstep(0.40,2.55,light)+0.11*wave);
    float opacity=mass*sat(1.07+0.12*flame);
    float emit=secondary ? 0.62 : mix(0.96,0.53,face);
    return vec4(c*(light*mass*emit),opacity);
}

// The lens squeezes each stellar image radially and stretches it
// along the tangent. Filter the core in both directions at picker size.
float lensedStars(vec2 s, vec2 radial, float pull, float scale){
    vec2 g=s*scale;
    vec3 h=hash23(floor(g));
    if(h.z<0.57) return 0.0;
    vec2 delta=fract(g)-(0.18+0.64*h.xy);
    vec2 d=vec2(dot(delta,radial),dot(delta,vec2(-radial.y,radial.x)))/scale;
    float mag=sq(sq((h.z-0.57)/0.43));
    vec2 stretch=vec2(1.0+pull,max(0.08,abs(1.0-pull)));
    vec2 radius=(0.00082+0.00090*mag)*vec2(1.0+0.61*pull,sqrt(stretch.y));
    vec2 width=sqrt(radius*radius+0.24*PIX*PIX*stretch*stretch);
    vec2 offset=d/width;
    float energy=radius.x*radius.y/(width.x*width.y);
    float glint=note(0.63+0.31*h.x,0.0);
    float flux=(0.067+2.91*mag)*(0.85+1.7*sq(glint));
    vec2 border=abs(fract(g)-0.5);
    float edge=0.5-max(border.x,border.y);
    return energy*flux*exp(-dot(offset,offset))*smoothstep(0.0,0.105,edge);
}

// The source plane of the stars folds back on itself around the lens.
vec3 sky(vec2 p, vec2 q, float b, Light L){
    float pull=4.6/max(b*b,1.0);
    vec2 s=p-q*pull;
    s+=vec2(u_time*0.002,17.0*u_seed);
    vec3 field=vec3(s*1.52,0.009*u_clock);
    float mist=fbm3(field);
    float fil=fbm3(field*3.65+3.7*mist);
    float dust=pow(sat(1.22*mist+0.70*fil-0.51),3.0);
    vec3 bg=L.night*(0.009+0.128*dust)+L.flame*sq(fil)*dust*0.12;
    // Project the cover through a shallower bend than the distant stars.
    // Let it reach the dark corners even when the disk fills the frame.
    vec2 chart=(p-0.88*q/max(1.0,b*b))/(2.0*mix(u_res.x/u_res.y,1.0,u_cover_fit));
    float edge=1.0-smoothstep(0.404,0.5,max(abs(chart.x),abs(chart.y)));
    vec3 art=art_soft(0.5+chart,2.4+2.8*(1.0-smoothstep(1.45,3.15,b)));
    float pale=smoothstep(0.135,0.47,art_mean());
    bg+=edge*art_cap(art*art_gain(0.008),mix(0.027,0.009,pale));
    vec2 radial=q/max(0.00001,length(q));
    float points=lensedStars(s,radial,pull,17.0)+0.33*lensedStars(s+2.89,radial,pull,38.0);
    bg+=mix(L.cold,L.core,fil)*points*0.67;
    return bg*smoothstep(1.12,1.95,b);
}

// Sight lines grazing the disk cross its atmosphere many times.
// Follow the nearer half of each orbit from the hot rim into the cooler
// foreground. Fixed radii keep even the smallest fibres in the same
// current across shutter samples.
vec3 foreground(vec3 c, vec2 q, float tilt, float px, Light L){
    if(q.y>0.70 || q.y< -1.68) return c;
    float x=q.x;
    float live=0.41+0.23*u_energy+0.36*release()-0.29*u_build;
    float gain=shine();
    for(int i=0;i<21;i++){
        float id=float(i);
        float r=1.04+0.113*id+0.0085*sq(id);
        if(abs(x)>=r) continue;
        float z=sqrt(max(0.0,sq(r)-sq(x)));
        float thick=0.058+0.011*r;
        float v=(q.y+tilt*z)/thick;
        if(v< -3.1 || v>5.1) continue;
        float angle=atan(z,x);
        float lr=log(r);
        float along=angle-u_clock*(0.038+0.51/(r*sqrt(r)));
        float inner=bell((r-1.12)/1.07);

        // A note lifts the upper skin and trails to the left as it cools.
        float lag=0.41*max(0.0,lr-0.081);
        float lane=0.49+0.45*cos(angle-0.89*lag);
        float level=note(lane,lag);
        float tail=note(lane,lag+0.121);
        // Heat responds at once. Pressure averages a wider range of
        // pitches over the previous third of a second before lifting gas.
        float age=(lag-shutter())/4.267;
        float pressure=0.48*specSoft(lane,age+0.016,3.0)
                      +0.36*specSoft(lane,age+0.047,3.0)
                      +0.16*specSoft(lane,age+0.078,3.0);
        float liftNote=smoothstep(0.18,0.89,pressure);
        float flash=front(0.14+1.27*lr,0.21);
        float lift=inner*(0.41+1.13*liftNote+0.47*flash+0.48*release());

        // The same eddy lifts a ridge, twists the material underneath it
        // and casts a dark wake. Shear stretches the small curls along it.
        vec3 w=vec3(3.7*along+0.72*id,0.30*v,2.3*id+8.4*u_seed);
        vec4 a=field4(w);
        vec4 b=field4(2.18*w+1.39*a.xyz+vec3(0.0,0.0,0.064*u_clock));
        vec4 k=field4(4.36*w+1.3*b.xyz+1.1*a.zxy);
        float ridge=v-0.21-lift*(0.66+1.15*a.z)-0.98*a.x-0.59*b.y-0.28*k.w;
        float width=0.88+0.51*a.y+0.21*b.w;
        float density=bell(ridge/width);
        density*=smoothstep(0.06,0.48,z/r)*(1.0-smoothstep(4.16,6.64,r))
                *smoothstep(0.94,1.25,r)*(1.0-smoothstep(2.4,3.1,-v))*(1.0-smoothstep(4.4,5.1,v));
        if(density<0.001) continue;

        vec3 u=vec3(9.5*along+0.42*v,2.53*ridge+1.12*a.y+0.34*k.z,6.71*id+u_seed*13.0);
        vec4 m=field4(u+1.47*b.zxw+0.83*k.xyz);
        vec4 f=field4(u*2.17+2.88*b.zxw+1.69*k.xyz+1.13*m.zxy);
        vec4 g=field4(u*4.82+6.2*b.zxw+3.54*k.xyz+2.26*m.zxy+1.02*f.yzw);
        float foot=px/thick;
        float hair=1.0-smoothstep(0.046,0.15,foot);
        float thread=line(m.x+0.19*f.y,0.054,foot)+0.81*line(f.w,0.051,1.4*foot)
                    +hair*(0.64*line(g.x,0.071,2.4*foot)+0.44*line(g.y,0.056,2.4*foot));
        float heat=exp2(2.81*a.w+2.13*b.x+2.24*m.z+1.61*f.x+1.06*g.w*hair);
        float alpha=1.0-exp(-density*(0.35+0.13*heat+0.48*thread));
        float crest=bell((ridge-0.65*width)/0.49);
        float lightNow=live+0.84*sq(level)+2.92*max(level-tail,0.0)+1.49*flash;
        float travel=0.58*max(0.0,angle-0.25)*r;
        if(travel<3.4 && r<3.0){
            float trail=bassFront(travel)*bell((r-1.47)/0.78);
            lightNow+=trail*3.7*(1.0-smoothstep(1.72,3.4,travel));
        }
        float power=(0.016+0.071*inner)*(0.95+0.52*x/r)*heat
                   *(0.21+2.04*thread+0.90*crest)*(lightNow+inner*0.84*drum())*gain;
        vec3 gas=mix(L.flame*L.flame,L.flame,smoothstep(0.008,0.19,power));
        gas=mix(gas,L.core,0.79*smoothstep(0.26,1.8,power));
        c=mix(c,gas*power+L.night*0.005,alpha);

        // Only a fraction of each current is exposed to the inner rim.
        // Draw a bright seam on that face and leave the underside in shade.
        float skin=line(m.y+0.31*f.z+0.14*g.z,0.048,foot)
                  +0.77*line(f.y+0.31*g.y,0.057,1.5*foot)+0.56*hair*line(g.z,0.081,2.4*foot);
        float exposure=sq(sat(0.48+1.20*a.y+0.88*b.z+0.82*m.w+0.40*f.x));
        float fire=skin*exposure*sqrt(density)*smoothstep(1.12,2.61,r);
        fire*=0.20+1.22*sq(sat(0.50+1.36*a.w+0.93*b.x+0.45*m.z));
        c+=mix(L.flame,L.core,sat(skin*0.48))*fire*(0.30+0.17*x/r)*lightNow*gain;
    }
    return c;
}

// A second route for the light of a note. While one wave runs out
// through the disk, a tongue of hot gas spirals in toward the shadow.
// Look up the pitch at its point of origin as the orbit winds tighter.
vec3 infall(vec2 dir, float b, float px, Light L){
    if(b<0.79 || b>1.49) return vec3(0.0);
    vec2 path=vec2(dir.x,abs(dir.y));
    float d=b-1.013;
    float t=u_clock;
    float side=1.0-smoothstep(-0.25,0.23,dir.y);
    vec4 a=field4(vec3(rot(-0.31*t+2.1*d)*path*6.2,3.1*d+u_seed*8.4+5.1*side));
    float fold=d+0.032*a.x;
    vec4 f=field4(vec3(rot(-0.39*t+4.8*fold)*path*12.1,25.0*fold)+1.8*a.xyz);
    fold+=0.013*f.z;
    float age=1.79*max(0.0,0.195-fold)+0.058*side;
    float pitch=0.48+0.44*(rot(-age*(1.22+2.10*age))*path).x;
    float now=note(pitch,age);
    float prev=note(pitch,age+0.103);
    float fed=0.34*sq(now)+1.19*max(0.0,now-prev);
    vec4 w=field4(vec3(rot(-0.48*t+3.7*fold)*path*17.3,84.0*fold)+1.1*f.xyz);
    float streams=exp2(2.17*a.y+1.83*f.w+1.24*w.z)
                 *(0.36+0.97*line(f.x+0.18*w.x,0.086,11.0*px)+0.74*line(w.y,0.094,34.0*px));
    float shade=smoothstep(-0.076,0.04,d)*(1.0-smoothstep(0.16,0.38,fold));
    float inward=bell((fold-0.112)/0.084);
    float pressure=0.19+0.22*release()+0.45*drum()+0.49*u_impact;
    vec3 hue=mix(L.flame*L.flame,L.core,sat(0.45*fed+0.062*streams));
    return hue*streams*(0.68+0.31*dir.x)*(1.0-0.36*side)*shade*(0.073*inward*pressure+fed*(0.11+0.31*inward))
          *shine();
}

// The waveform of this moment along the ring, from its top (0) down either side (1): both
// channels, a little averaged. Outside lens(), whose own `wave` hides common's wave().
float hum(float turn){
    vec2 pair=vec2(0.0);
    for(int j=0;j<8;j++) pair+=wave(0.05+0.30*turn+0.005*float(j));
    return (pair.x+pair.y)/16.0;
}

vec3 lens(vec2 p, View eye, Light L){
    vec2 center=eye.center;
    float scale=eye.scale, roll=eye.roll, tilt=eye.tilt;
    vec2 q=rot(roll)*(p-center);
    float b=max(0.0001,length(q)/scale), px=PIX/scale;
    vec2 dir=q/(b*scale);
    // One compression front for a main arrival. Light paths through it
    // converge, then spread out again behind the leading edge.
    float arrival=2.46*log(max(1.0,b));
    float wave=front(arrival,0.40)*smoothstep(1.025,1.23,b);
    float slope=clamp((u_hits[0].x+shutter()-arrival)/0.40,-3.0,3.0);
    b*=1.0+0.016*slope*wave;
    float phi=atan(tilt,-dir.y);
    float k=0.577350269/max(0.03,b);
    vec2 ray1=orbit(vec2(0.0,1.0),k,phi);
    vec2 ray2=vec2(-1.0);
    if(b>0.98 && b<2.53 && ray1.x>0.0) ray2=orbit(ray1,k,PI);
    float r1=min(10.0,b/max(0.0001,ray1.x)), r2=min(10.0,b/max(0.0001,ray2.x));
    vec2 az=vec2(dir.x*sin(phi),cos(phi)*sqrt(1.0+sq(tilt)));
    az/=max(length(az),1e-6);
    float f1=fwidth(r1)/max(0.60,r1), f2=fwidth(r2)/max(0.60,r2);
    vec3 c=sky(p,p-center,b,L);
    vec4 second=plasma(r2,-az,dir,b,f2,px,true,L);
    c=c*(1.0-second.a)+second.rgb;
    // Near-critical light winds all the way around the shadow.
    float d=b-1.013;
    float v=note(0.48+0.44*dir.x,0.0);
    float hot=(0.51+0.41*dir.x)*(0.43+0.48*u_energy+1.6*sq(v)+1.4*drum()+2.0*u_impact);
    c+=infall(dir,b,px,L);
    c+=L.flame*(0.21*glow(d,0.023)+0.033*glow(d,0.113))*hot*smoothstep(0.58,1.02,b);
    c+=L.core*(2.86*line(d,0.0031,px)+0.15*line(d-0.014,0.003,px))*hot;
    // Inside it a hairline of light that went round once more. It carries the sound itself:
    // the waveform of this moment, from the top of the ring down both sides. From a second
    // version, as far inside the ring and as bright, its wave a quarter lower (the owner, 2026-12-18).
    float turn=abs(atan(dir.x,dir.y))/PI;
    c+=L.core*HAIR*line(d+0.035-SWING*hum(turn),0.0032,px)*(0.35+0.65*hot);
    c+=L.flame*0.115*drum()*glow(b-1.10,0.052);
    float gas=fbm3(vec3(dir*13.4,1.7*b-u_clock*0.06));
    c+=mix(L.cold,L.flame,0.64)*(0.04+0.33*sq(gas))*sq(wave)*(1.0-smoothstep(1.68,3.28,b));
    vec4 first=plasma(r1,az,dir,b,f1,px,false,L);
    c=foreground(c*(1.0-first.a)+first.rgb,q/scale,tilt,px,L);
    // The forward limb receives the brief pressure pulse on each beat.
    // Its glow belongs to the gas and the sky. Inside the shadow keep only
    // a trace, so the hole stays the darkest part of the frame at a drop.
    vec2 focusPoint=q/scale-vec2(1.25,0.07);
    float burst=0.072+0.83*drum()+0.51*u_impact;
    float strike=glow(length(focusPoint*vec2(0.63,1.6)),0.23);
    float veil=mix(0.22,1.0,smoothstep(0.80,1.06,b));
    return c+L.core*burst*veil*(0.59*strike+0.15*bell(focusPoint.y/0.020)*bell(focusPoint.x/0.72));
}

// The inlet. z increases towards the viewer, with z=0 at the far shore.
// Form a glacial valley with a spur on the right for the receiver array.
const float WATER=-0.574;
const float RAKE=0.36;
float table(vec2 xz, float ridge){
    vec2 d=(xz-vec2(1.155,0.61))*vec2(0.32,0.42);
    // Leave a level ledge under the station but fracture the sides.
    float r=length(d);
    r*=1.0-(ridge-0.42)*0.36*smoothstep(0.037,0.105,r);
    return 1.0-smoothstep(0.042,0.121,r);
}
float terrain(vec2 xz){
    float x=xz.x, z=xz.y;
    vec3 p=vec3(x*3.7,z*4.3,13.2+u_seed*29.0);
    float ridge=0.0, a=0.57, erosion=1.0;
    for(int j=0;j<7;j++){
        float ravine=1.0-abs(2.0*tnoise(p)-1.0);
        ridge+=a*erosion*ravine;
        erosion=mix(0.33,1.0,ravine);
        p.xy=rot(0.83)*p.xy*2.13+vec2(6.2,17.6);
        a*=0.49;
    }
    float far=bell((z-0.16)/0.185);
    float side=smoothstep(0.21,1.80,abs(x+0.11));
    float ledge=smoothstep(0.53,1.60,abs(x)+0.22*x);
    float valley=bell((x+0.085)/0.45);
    float height=(0.098-0.061*valley+0.46*side)*far*(0.11+ridge)
                 +(0.085+0.41*ledge)*bell((z-0.57)/0.24)*(ridge-0.06)
                 +0.81*bell((z-0.98)/0.31)*smoothstep(0.86,1.93,abs(x))*(ridge-0.12)
                 -0.148*z-0.134*bell((x+0.16)/0.79)*smoothstep(0.05,0.29,z);
    height*=1.0-0.67*bell((x-1.08)/0.44);
    height-=0.048*bell((x+0.11)/0.64)*smoothstep(0.06,0.18,z);
    height=mix(height,0.362+0.020*(ridge-0.4),table(xz,ridge));
    height*=1.0-smoothstep(1.08,1.24,z);
    return height;
}

// The rock never changes, and the walk along a ray asks for it hundreds of times, so it is drawn once.
uniform sampler2D u_map0;
const vec2 LAND_AT=vec2(-2.2,-0.1), LAND_SIZE=vec2(4.4,1.5);
#ifdef WF_MAP
vec2 map(vec2 uv){ return vec2(0.35+0.4*terrain(LAND_AT+LAND_SIZE*uv),0.0); }
#endif
float walked(vec2 xz){
    vec2 at=(xz-LAND_AT)/LAND_SIZE;
    if(any(greaterThan(abs(at-0.5),vec2(0.499)))) return terrain(xz);
    return (textureLod(u_map0,at,0.0).r-0.35)*2.5;
}

// At most one visible surface per ray. Refine the first crossing so the
// rims, the half-lit faces of the rock, and their reflections all agree.
vec3 cliffs(vec3 skyColor, vec2 p, bool mirror, View eye, Light L){
    if(p.y>0.36) return skyColor;
    float slope=mirror ? RAKE : -RAKE;
    float waterZ=max(0.0,(p.y-WATER)/slope);
    float z=mirror ? min(waterZ,1.26) : 1.26;
    float endZ=mirror ? 0.0 : waterZ;
    bool hit=false;
    float dz=0.006;
    for(int i=0;i<320;i++){
        if(z<endZ) break;
        float gap=p.y-(WATER+slope*z)-walked(vec2(p.x,z));
        if(gap<0.0){
            hit=true;
            break;
        }
        dz=clamp(0.057*gap,0.004,0.048);
        z-=dz;
    }
    if(!hit) return skyColor;
    float stepZ=dz*0.5;
    for(int j=0;j<6;j++){
        z=min(z+stepZ,mirror ? waterZ : 1.26);
        if(p.y>(WATER+slope*z)+walked(vec2(p.x,z))) z-=stepZ;
        stepZ*=0.50;
    }
    vec2 xz=vec2(p.x,z);
    float h=walked(xz);
    vec2 ep=vec2(0.0036+0.47*PIX,0.0);
    vec2 grad=vec2(walked(xz-ep)-walked(xz+ep),walked(xz-ep.yx)-walked(xz+ep.yx));
    vec3 normal=normalize(vec3(grad.x,ep.x*2.0,grad.y));
    float source=eye.center.x+1.21*eye.scale;
    vec3 lamp=normalize(vec3(0.62*(source-p.x),0.79,-0.61-0.32*z));
    float light=sat(dot(normal,lamp));
    float edgeLight=sat(dot(normal,normalize(vec3(-p.x,0.04,-0.70))));
    vec3 rock=vec3(xz.x,h,xz.y);
    float fissure=fbm3(rock*vec3(74.2,22.0,48.6)+u_seed*12.0);
    // Sheltered faces stay cool. Only the ridges with a clear path to
    // the approaching limb take its warm light.
    float shade=1.0;
    float dist=0.015;
    for(int i=0;i<6;i++){
        float gap=h+lamp.y*dist-walked(xz+lamp.xz*dist);
        shade=min(shade,smoothstep(-0.32*dist,0.29*dist,gap));
        dist*=1.9;
    }
    float snow=smoothstep(0.27,0.73,normal.y+0.63*(fissure-0.5)+0.43*h)
              *smoothstep(0.035,0.26,h+0.13*(fissure-0.5));
    float ice=0.073+0.90*snow;
    float wave=front(1.21+0.61*abs(p.x)+0.90*z,0.31);
    float key=0.70+0.45*release()+0.14*u_energy+wave*1.1+0.11*drum();
    vec3 sun=mix(L.core,L.flame,0.42);
    vec3 bounce=L.cold*(0.014+0.095*ice)*(0.44+normal.y*0.47);
    float direct=(0.49*light+0.32*edgeLight)*(0.12+0.88*shade);
    vec3 stone=key*(bounce+sun*ice*direct)*(0.12+1.27*sq(fissure));
    float beds=fbm3(rock*vec3(27.2,73.0,53.8)+fissure*1.9);
    stone+=key*L.cold*(0.025+0.026*light)*sq(beds)*smoothstep(0.54,0.82,fissure);
    stone+=0.002*L.night;
    stone+=sun*key*sq(sat(light*edgeLight))*shade*(0.24+0.64*beds)*fissure;
    float strata=fbm3(vec3(26.0*xz.x,114.0*h+3.6*beds,21.0*xz.y));
    stone*=0.72+0.58*strata;
    stone+=L.cold*sq(strata)*0.033*normal.y;
    float fog=exp(-3.85*z);
    vec3 haze=mix(L.cold,L.flame,0.13+0.51*bell((p.x-0.21)/0.65));
    stone=mix(stone,haze*key*(0.076+0.18*bell(h/0.19)+0.062*wave),fog);
    float vapor=fbm3(vec3(6.0*p.x+0.046*u_clock,7.2*z,26.0*h));
    stone+=haze*key*sq(vapor)*(0.09*exp(-3.1*z)+0.05)*bell(h/0.15);
    // Work lights on the ridge. Tuck the bases in broken ground.
    vec2 delta=p-vec2(1.146,-0.403);
    float flood=bell((delta.x+0.044)/0.081)*bell(delta.y/0.056);
    stone+=L.flame*flood*(0.14+0.26*normal.y)*fissure;
    float foam=bell(h/0.007)*sq(fissure);
    stone+=L.cold*foam*(0.06+0.02*wave);
    return stone;
}

float bar(vec2 p, vec2 a, vec2 b, float radius, float px){
    return inside(sdSeg(p,a,b)-radius,px);
}
float panel(vec2 p, vec2 halfSize, float px){
    vec2 d=abs(p)-halfSize;
    return inside(max(d.x,d.y),px);
}

// A tracking dish seen a little above the rim. The foreshortened aperture,
// the parabola enclosing the ribs and the feed share a single bearing.
vec3 receiver(vec3 c, vec2 p, vec2 base, float scale, float pitch, View eye, Light L){
    vec2 q=(p-base)/scale;
    if(abs(q.x)>2.30 || q.y< -0.40 || q.y>2.54) return c;
    float px=0.71*PIX/scale;
    float band=note(pitch,0.0);
    float signal=sq(band)+1.6*front(1.21+0.61*abs(base.x)+0.90*0.61,0.20);
    vec3 steel=L.cold*0.028, black=L.night*0.005;
    vec3 gold=L.flame*(0.78+signal), lamp=L.core*(0.68+signal);
    // Guyed mast and a pair of beacons behind the receiver.
    vec2 top=vec2(0.71,0.89);
    float mast=bar(q,vec2(0.71,0.02),top,0.010,px);
    mast=max(mast,bar(q,vec2(0.33,0.11),top,0.004,px));
    mast=max(mast,bar(q,vec2(0.97,-0.01),top,0.004,px));
    mast=max(mast,bar(q,vec2(0.57,0.73),vec2(0.81,0.73),0.009,px));
    mast=max(mast,panel(q-vec2(0.68,0.35),vec2(0.05,0.18),px));
    c=mix(c,steel*0.52,mast);
    float red=length(q-top);
    c+=gold*(1.44*line(red,0.016,px)+0.25*glow(red,0.045));
    // Two splayed legs, a drive housing, and a service catwalk.
    vec2 g=vec2(abs(q.x),q.y);
    float frame=bar(g,vec2(0.36,0.04),vec2(0.065,0.92),0.049,px);
    frame=max(frame,bar(g,vec2(0.33,0.12),vec2(0.001,0.53),0.023,px));
    frame=max(frame,panel(g-vec2(0.0,0.20),vec2(0.41,0.113),px));
    frame=max(frame,panel(g-vec2(0.0,0.775),vec2(0.22,0.17),px));
    frame=max(frame,panel(g-vec2(0.0,0.58),vec2(0.36,0.018),px));
    frame=max(frame,bar(g,vec2(0.0,0.68),vec2(0.35,0.68),0.007,px));
    frame=max(frame,panel(g-vec2(0.335,0.63),vec2(0.008,0.05),px));
    c=mix(c,black+steel*(0.36+0.64*step(q.x,-0.08)),frame);
    float baseNoise=fbm3(vec3(q*vec2(9.5,7.8),5.7));
    float foundation=panel(q-vec2(0.08,0.131),vec2(0.732,0.127),px);
    foundation=max(foundation,panel(q-vec2(0.65,0.063),vec2(0.38,0.065),px));
    foundation*=smoothstep(-0.015,0.045,q.y-0.11*(baseNoise-0.5));
    float inset=hash11(45.0+floor(17.0*q.x));
    vec3 siding=steel*(0.07+0.56*baseNoise+0.12*inset);
    c=mix(c,siding+L.flame*0.045*bell((q.y-0.24)/0.017),foundation);
    c+=gold*line(q.y-0.261,0.005,px)*foundation*(0.11+0.30*inset);
    float slit=panel(q-vec2(-0.043,0.151),vec2(0.50,0.018),px);
    c+=gold*slit*(0.048+0.98*inset)*step(0.35,fract(q.x*17.0));
    c+=gold*glow(q.y-0.138,0.065)*0.082*bell((q.x+0.15)/0.47);
    c+=lamp*panel(q-vec2(-0.55,0.102),vec2(0.018,0.040),px);
    c+=L.flame*0.18*glow(length(q-vec2(-0.55,0.102)),0.091);
    for(int j=0;j<2;j++){
        vec2 light=q-vec2(j==0? -0.34:0.34,0.59);
        c+=gold*(line(length(light),0.014,px)+0.07*glow(length(light),0.058));
    }
    vec2 k=q-vec2(0.0,0.88);
    vec2 target=eye.center-base;
    float aim=atan(-target.x,target.y)-0.067;
    vec2 v=rot(aim)*k;
    float x=abs(v.x);
    float rim=sqrt(max(0.0,1.0-x*x));
    float aperture=0.57-0.158*rim;
    float bowl=0.15+0.42*x*x;
    vec2 face=vec2(v.x,(v.y-0.57)/0.158);
    float dr=length(face);
    float rpx=px*mix(6.3,1.0,smoothstep(0.67,1.0,x));
    float lip=inside(dr-1.0,rpx);
    float shell=inside(bowl-v.y,px)*inside(v.y-aperture,px)*inside(x-1.0,px);
    float ribs=abs(fract(12.0*v.x/(1.03+0.47*v.y)+0.5)-0.5);
    float beam=line(ribs,0.052,7.0*px);
    float tiles=hash21(floor(face*vec2(8.0,6.0)));
    float sector=atan(face.y,abs(face.x)+1e-7)/TAU;
    float web=line(fract(sector*18.0+0.5)-0.5,0.011,3.0*px/max(dr,0.35));
    float flicker=0.21+0.42*tiles+0.29*hash11(42.0+floor(36.0*sector));
    vec3 skin=black+steel*(0.16+beam*0.92+flicker*0.26);
    skin+=L.flame*sq(x)*0.044*beam;
    c=mix(c,skin,shell);
    c+=shell*L.flame*line(v.y-bowl,0.009,px)*(0.076+0.16*beam);
    float glint=(0.24+0.21*signal+0.20*drum())*bell((face.x+0.57)/0.49)*smoothstep(-0.86,0.25,face.y);
    vec3 faceLight=L.flame*(0.044+0.18*sq(dr)+glint)*(flicker+0.68*web);
    c=mix(c,steel+faceLight,lip);
    c+=lamp*0.39*line(dr-1.0,0.031,rpx);
    c+=lip*gold*0.066*line(dr-0.66,0.022,rpx);
    // Feed struts and triangular underside braces.
    vec2 s=vec2(x,v.y);
    float rods=bar(s,vec2(0.13,0.042),vec2(0.81,0.43),0.018,px);
    rods=max(rods,bar(s,vec2(0.0,0.05),vec2(0.45,0.24),0.019,px));
    rods=max(rods,bar(s,vec2(0.88,0.53),vec2(0.0,1.00),0.011,px));
    rods=max(rods,bar(s,vec2(0.46,0.415),vec2(0.0,1.00),0.009,px));
    rods=max(rods,panel(s-vec2(0.0,0.074),vec2(0.21,0.090),px));
    rods=max(rods,panel(s-vec2(0.0,1.0),vec2(0.076,0.045),px));
    for(int i=0;i<5;i++){
        float x0=0.14+0.132*float(i), x1=x0+0.132;
        vec2 brace=vec2(x0+0.066,0.15+0.42*sq(x0+0.066));
        rods=max(rods,bar(s,vec2(x0,0.57*x0-0.03),brace,0.008,px));
        rods=max(rods,bar(s,vec2(x1,0.57*x1-0.03),brace,0.008,px));
    }
    c=mix(c,black+steel*0.24,rods);
    c=mix(c,steel,inside(length(k)-0.113,px));
    c+=gold*0.13*line(length(k)-0.066,0.008,px);
    float diode=length(v-vec2(0.0,1.065));
    return c+(3.8*line(diode,0.017,px)+0.19*glow(diode,0.052))*lamp;
}

// A survey flight marks elapsed song time. Both engine lights and the
// fading vapour trail bank along the same track, behind the near cliffs.
float course(float x){ return -0.43+0.094*x+0.154*x*x; }
vec3 flight(vec3 c, vec2 p, Light L){
    float x=mix(-0.96,0.88,progress());
    vec2 q=vec2(p.x-x,p.y-course(p.x));
    if(abs(q.x)>0.39 || abs(q.y)>0.125) return c;
    float d=max(0.0,-q.x);
    vec3 ice=mix(L.cold,vec3(1.0),0.49);
    float px=PIX*0.70;
    float span=0.68+0.32*bell(x);
    q/=span;
    px/=span;
    float tail=abs(q.y+0.086*q.x)-0.0046;
    float jet=line(tail,0.00085+0.024*d,px)*exp(-18.0*d);
    c+=ice*jet*smoothstep(0.018,0.040,d)*0.51;
    if(abs(q.x)>0.107 || abs(q.y)>0.054) return c;
    float hull=panel(q,vec2(0.019,0.0036),px);
    hull=max(hull,bar(q,vec2(-0.014,0.003),vec2(0.031,0.0),0.0022,px));
    hull=max(hull,bar(q,vec2(-0.010,0.004),vec2(-0.022,0.013),0.0023,px));
    hull=max(hull,bar(q,vec2(-0.018,-0.006),vec2(0.018,0.002),0.0022,px));
    c=mix(c,L.night*0.014,hull);
    c+=L.core*bar(q,vec2(-0.007,0.005),vec2(0.014,0.003),0.001,px)*0.63;
    float r=length(vec2(q.x+0.018,tail));
    float thruster=2.15*line(r,0.0022,px)+0.21*glow(r,0.008);
    return c+ice*thruster*(0.71+0.42*sq(u_high));
}

vec3 world(vec2 p, Light L){
    float depth=WATER-p.y;
    bool mirror=depth>0.0;
    View eye=camera();
    vec2 view=p;
    float d=max(0.0,depth), grain=0.0, spark=0.0;
    vec3 glitter=vec3(0.0);
    if(mirror){
        float t=u_time;
        float offset=p.x-eye.center.x;
        float delay=d*(1.0+0.32*sq(offset));
        float wave=front(1.63+2.45*d+0.17*sq(p.x),0.23);
        float pulse=bassFront(min(3.9,4.2*delay))*(1.0-smoothstep(0.58,0.90,delay));
        vec3 st=vec3(p.x*4.3/(d+0.37),11.65/(d+0.21)+0.68*t,0.41*t);
        float n=fbm3(st);
        float chop=fbm3(st*2.79+1.34*n)-0.5;
        float stretch=smoothstep(0.0,0.38,d);
        grain=0.75*n+0.47*chop;
        float swell=sin(33.0*d-9.5*t+1.82*sq(p.x))*wave;
        float slope=n-0.5+0.56*chop+0.19*swell+0.088*pulse;
        // Short facets on the same swell break the reflection of the
        // brightest gas into narrow glints. Let the far shore settle.
        vec3 wind=vec3(9.4*p.x/(d+0.28),32.7/(d+0.18)+1.20*t,0.43*t);
        float ripple=fbm3(wind+1.56*chop)-0.5;
        slope+=0.23*ripple;
        float streak=bell((offset-0.28-0.4*d+chop*0.29)/(0.17+0.89*d));
        float glint=smoothstep(0.11,0.34,ripple+0.53*slope);
        glitter=mix(L.core,L.flame,0.19)*streak*glint*smoothstep(0.02,0.08,d)
               *(0.33+0.86*pulse+0.58*release()+1.70*wave)*exp(-1.8*d);
        float tide=0.52+0.38*u_energy+0.35*release()+wave;
        view.y=WATER+d+(0.074+0.38*stretch)*slope*tide*smoothstep(0.0,0.095,d);
        view.x+=d*(0.089*chop+0.051*ripple);
        spark=wave*sq(sat(slope+0.46))+0.81*sq(max(0.0,swell));
    }
    vec3 col=lens(view,eye,L);
    float vapor=fbm3(vec3(2.8*view.x+u_clock*0.031,7.4*view.y,7.2*u_seed));
    vec3 mist=mix(L.cold,L.flame,0.19+0.57*bell((view.x-0.31)/0.67));
    float bank=bell((view.y-WATER)/0.23);
    col+=mist*bank*(0.12+0.29*vapor)*(0.54+0.36*release());
    col+=L.cold*0.081*bell((view.x-1.06)/0.52)*bell((view.y+0.22)/0.31)*(0.53+vapor);
    col=flight(col,view,L);
    if(mirror){
        col=cliffs(col+glitter,view,true,eye,L);
        col=col*(0.17+sq(grain)*1.05)+L.cold*(0.011+0.14*spark);
    }
    col=cliffs(col,p,false,eye,L);
    // Mist gathers where the far shore meets its reflection.
    float vaporBand=fbm3(vec3(5.1*p.x+0.043*u_clock,51.0*p.y,0.056*u_time));
    float fog=bell((p.y-WATER+0.038+0.022*(vapor-0.5))/0.063)*bell((p.x+0.06)/0.788);
    fog*=1.0-smoothstep(0.54,0.96,abs(p.x));
    col=mix(col,mist*(0.15+0.14*vaporBand+0.12*release()+0.17*front(1.63,0.27)),
            fog*(0.38+0.60*vaporBand));
    return receiver(col,p,vec2(1.146,-0.423),0.133,0.57,eye,L);
}

vec4 scene(vec2 p, vec2 uv){
    Light L=lighting();
    return vec4(world(p,L),0.0);
}
