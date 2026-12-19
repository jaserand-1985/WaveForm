/* meta
{"title":"Eclipse II", "family":"channel", "roles":["pick"], "energy":2, "mood":[0.63,0.24],
 "demo_palette":"ember", "disc_art":"emblem", "disc_meter":true, "disc":[0.0,0.026,0.344], "rings":["none"],
 "particles":778240, "clock":[0.13,0.40,0.94], "ring_hold":3.2, "soft_rise":0.14,
 "ring_fx":{"shade":0.0,"rays":0.0,"dust":0.0,"rim":0.0,"shock":0.0},
 "post":{"bloom":0.68,"threshold":0.54,"vignette":0.42,"grain":0.40,"ca":0.13,
         "punch":0.20,"punch_impact":0.28,"flash":0.17}}
*/
// Eclipse II. The badge is the moon and occults the star (a song can have
// its cover there instead). Its edge is a common horizon for the wind, the
// closed loops of plasma and the last bead of sunlight.
#define PX (2.0/u_res.y)
const float REST=0.344;
// Lyrics lift the badge and make it smaller. The whole figure is worked out
// at its resting size round the badge's centre, then placed with it.
float placed(){ return u_disc0/REST; }
float edge(){ return u_disc.z/placed(); }
float sq(float x){ return x*x; }
float bell(float x){ return exp(-x*x); }
vec2 axis(float a){ return vec2(cos(a),sin(a)); }
float shutter(){ return u_time-u_dt*round(u_time/u_dt); }
float closeIn(){ return max(u_build,sq(u_impact)); }
float opened(){ return u_drop*(1.0-sq(u_impact)); }
float strike(){ return u_kick*(0.13+0.87*u_big); }
float volume(){ return min(1.55,u_loud); }
float fieldTilt(){
    return 0.31*sin(TAU*u_seed)+0.082*sin(0.083*u_clock+5.3*u_seed)
           +0.15*(progress()-0.5);
}

vec3 unitColor(vec3 c){ return c/max(0.025,max(c.r,max(c.g,c.b))); }
vec3 shift(vec3 c,float a){
    vec3 n=vec3(0.57735);
    return max(vec3(0.0),c*cos(a)+cross(n,c)*sin(a)+n*dot(n,c)*(1.0-cos(a)));
}
struct Light { vec3 outer; vec3 silk; vec3 fire; vec3 core; };
Light sunlight(){
    vec3 m=unitColor(C_MID), h=unitColor(C_HI), hot=unitColor(C_HOT);
    float warm=smoothstep(-0.1,0.45,m.r-m.b);
    float apart=smoothstep(0.20,0.78,length(m-h));
    // Separate neighbouring cover colours on opposite sides of the
    // primary hue. Keep a palette's distinct secondary colour intact.
    vec3 outer=unitColor(shift(m*m,mix(-0.47,-0.13,warm)));
    vec3 silk=mix(shift(m,mix(-0.27,0.08,warm)),h,0.28+0.65*apart);
    vec3 fire=unitColor(mix(shift(m*m,mix(1.17,0.29,warm)),h*h,apart));
    return Light(outer,silk,fire,mix(hot,vec3(1.0),0.46));
}

// A travelling crest needs the same neighbours as it moves up the
// 60 Hz history. Sample fractional rows, including the open shutter.
float note(float pitch,float seconds){
    vec2 n=vec2(textureSize(u_spec,0));
    vec2 p=(vec2(pitch*(n.x-1.0),60.0*(seconds-shutter()))+0.5)/n;
    vec2 a=vec2(1.45,0.70)/n, b=vec2(-0.72,1.56)/n;
    return 0.36*textureLod(u_spec,p,0.0).r
          +0.16*(textureLod(u_spec,p-a,0.0).r+textureLod(u_spec,p+a,0.0).r
                +textureLod(u_spec,p-b,0.0).r+textureLod(u_spec,p+b,0.0).r);
}
float excite(float level){ return sq(sat((level-0.21)*1.39)); }

// The two equatorial streamers carry bass and the polar brushes treble.
// Relative loudness sets the overall extent, even on sustained chords.
float pitchAt(vec2 source){ return 0.055+0.85*abs(source.y); }
float reach(){
    return (0.105+0.72*volume()+0.15*u_energy)*(1.0-0.54*closeIn()+0.31*opened());
}

// A single expanding skin, shared by the wind and the gas beyond it.
// u_hits contains main arrivals only. No global shock from circle_none.
float shockDistance(float t){ return t*(1.02-0.072*t); }
float frontShape(vec2 dir){
    return 1.0+0.088*(fbm3(vec3(dir*4.1,u_seed*33.0))-0.5);
}
float wavefront(float h,vec2 dir){
    float t=u_hits[0].x+shutter();
    if(t>3.1) return 0.0;
    float d=h-shockDistance(t)*frontShape(dir);
    float w=0.058+0.079*t;
    return bell(d/(d>0.0 ? w : 1.95*w))*smoothstep(0.0,0.12,t)
           *(1.0-smoothstep(0.75,2.82,t));
}

#ifdef WF_VERTEX
const int LOOPS=14*40*512;
const int SILK=512*768;
const int MIST=32768;

// The open lines meet in streamers on opposite sides. Start with a
// broad root and draw the strands together a little behind the wave.
// During a chorus a second fan peels away from each streamer.
void streamer(int id,out vec2 p,out float radius,out vec3 light){
    bool dust=id>=SILK;
    int i=dust ? (id-SILK)/64 : id/768;
    float j=float(i);
    float side=mod(j,2.0);
    float wing=mod(floor(j/2.0),2.0);
    vec3 key=hash23(vec2(j,412.0+u_seed*710.0));
    vec3 rnd=hash23(vec2(float(id),679.0));
    float band=(floor(j/4.0)+key.x)/128.0;
    float pitch=0.055+0.81*band;
    float t=0.17*u_clock+side*2.43+TAU*u_seed;
    float v=(float(id%768)+key.z)/768.0;
    if(dust) v=fract(rnd.x+u_time*(0.18+0.41*key.z));
    float h=1.73*v;
    float phase=1.4*t+0.67*wing+0.29*band;
    float arch=2.0*wing-1.0;
    float lean=fieldTilt()+PI*side;
    float bend=sin(phase-1.8*h);
    float fan=0.38+0.18*cos(phase*0.48);
    float a=band*(1.17+0.19*cos(phase))*arch;
    float gather=1.0-exp(-h*h*(2.9+fan));
    float lift=opened()*(0.13+0.09*smoothstep(0.36,0.73,progress()));
    float fold=0.18*sin(2.3*band+t+wing)+0.093*sin(6.3*band+phase);
    float b=0.12*bend+0.15*arch+fold+0.095*(key.y-0.5);
    a=mix(a,b,0.95*gather)+arch*(0.07+lift)*sin(3.8*h+0.53*band)*gather;
    float eddy=tnoise(vec3(7.1*band,4.5*h-1.6*t,16.0*wing+phase));
    a+=(0.015+0.035*gather)*(eddy-0.5)+0.030*(key.x-0.5);
    vec2 d=axis(lean+a);
    float wave=wavefront(h,d);
    a+=wave*arch*0.052;
    float drift=dust ? 0.23*(rnd.y-0.5)*(0.26+v) : 0.0;
    p=(edge()+h)*axis(a+lean+drift);
    float age=h*(0.73+0.15*band+0.11*key.z);
    float energy=note(pitch,age);
    float head=sat((energy-note(pitch,age+0.09))*3.3);
    float current=excite(energy);
    float span=(0.29+0.32*key.y+0.34*eddy)*(0.27+0.74*reach())*(1.0-0.32*band);
    float tail=exp(-sq(h/(span*(0.50+0.98*current+0.21*head))));
    float fade=smoothstep(0.002,0.10,h)*(1.0-smoothstep(0.71,1.0,v));
    float flux=(0.084+0.76*current+0.82*head+wave)*fade*tail;
    Light L=sunlight();
    vec3 hue=mix(L.outer,L.silk,0.42+0.39*wing);
    if(dust){
        radius=0.00078+0.0022*sq(sq(rnd.z));
        light=mix(hue,L.core,0.56)*flux*sq(sq(rnd.z))*(0.047+0.40*head+0.44*wave);
    }else{
        radius=0.0020+0.0037*sq(key.z);
        float hot=0.0055+0.044*sq(sq(key.x));
        light=hue*flux*hot*sq(0.0033/radius);
    }
}

// A main arrival blows loose a veil of incandescent grains. Follow the
// same uneven front through the clouds, then separate by initial speed.
void eruption(int id,out vec2 p,out float radius,out vec3 light){
    float t=u_hits[0].x+shutter();
    p=vec2(0.0);
    radius=0.0;
    light=vec3(0.0);
    if(t<=0.0 || t>=3.0) return;
    vec3 rnd=hash23(vec2(float(id),541.0*u_seed));
    vec3 key=hash23(vec2(float(id/128),31.0*u_seed));
    float a=TAU*key.x+0.15*(rnd.x-0.5)+t*(key.y-0.5)*0.19;
    vec2 d=axis(a);
    float base=shockDistance(t)*frontShape(d);
    float h=base*(1.0+0.055*(key.z-0.5)+0.080*(rnd.z-0.5)-0.33*sq(rnd.y));
    p=d*(edge()+h);
    radius=0.00096+0.0021*sq(sq(rnd.x));
    float fade=smoothstep(0.01,0.20,t)*(1.0-smoothstep(1.08,3.0,t));
    Light L=sunlight();
    light=mix(L.silk,L.core,key.y)*fade*sq(key.y)*sq(rnd.z)*(0.20+0.44*rnd.x);
}

// Closed field lines. Two active regions have large twisted arches.
// Smaller, less ordered loops break the edge between them. An entire
// bundle opens on one note, then hot material runs down the other leg.
void prominence(int id,out vec2 p,out float radius,out vec3 light){
    float group=float(id/(512*40));
    float line=float(id/512);
    vec3 key=hash23(vec2(group,9.0+u_seed*1103.0));
    vec3 rnd=hash23(vec2(line,37.0+u_seed*405.0));
    float strand=(mod(line,40.0)+rnd.x)/40.0;
    float u=(float(id%512)+rnd.z)/512.0;
    float signX=(mod(group,2.0)<1.0 ? 1.0 : -1.0);
    float t=u_clock*(0.29+0.13*key.y)+key.z*TAU;
    float az=TAU*(group-2.0+0.81*key.y)/12.0;
    if(group<2.0) az=0.26+3.39*group+0.17*key.z;
    az+=0.19*sin(0.49*t)+0.13*key.x;
    // Keep the smaller arcades close to the surface at the poles.
    // Mirror the active latitudes on alternate arrangements.
    if(u_seed>0.50) az=-az;
    float band=group<2.0 ? 0.125+0.32*group : 0.07+0.80*fract(0.383*group+key.x*0.12);
    float avg=0.0;
    for(int i=0;i<16;i++){
        avg+=textureLod(u_spec,vec2(band,(0.5+float(i)*1.38-60.0*shutter())/256.0),0.0).r;
    }
    float power=excite(avg/16.0);
    float tall=group<2.0 ? 1.0-0.31*group : 0.094+0.37*sq(key.x)*(0.34+0.66*sq(cos(az)));
    float strength=0.70+0.30*sin(t+1.42*sin(0.45*t));
    float lift=(0.019+0.162*tall)*(0.59+0.78*power)*(0.56+0.60*strength);
    lift*=(0.26+0.77*reach())*(0.86+0.23*opened());
    float spread=(0.078+0.25*tall)*(0.75+0.32*strength)*(0.84+0.20*opened());
    float arc=PI*u;
    float x=-cos(arc), s=sin(arc);
    float phase=key.z*TAU+2.6*arc+0.61*t;
    float v=strand-0.5;
    float twist=sin(phase+1.89*v+0.55*rnd.z);
    float h=lift*s*(0.84+0.64*v+0.19*v*twist+0.11*(rnd.x-0.5));
    float w=spread*((0.94+0.49*v)*x+0.31*v*twist+0.14*(rnd.y-0.5));
    float a=az+fieldTilt()+w+h*(signX*0.68*sin(t*0.63)+0.065*twist);
    // Filaments share a large kink but split into independent wisps.
    vec3 tex=vec3(u*7.3-0.84*t,2.2*v+10.1*group,rnd.x*0.24+t*0.22);
    float knot=fbm3(tex), fleck=tnoise(vec3(26.0*u-t*4.1,line,0.67*t));
    a+=0.046*s*(knot-0.5)+0.008*(fleck-0.5);
    h*=1.0+0.17*(knot-0.5)+0.034*(fleck-0.5);
    // In projection the foot of each arch disappears behind the badge.
    h-=0.007;
    p=(edge()+h)*axis(a);
    float speed=0.21+0.44*tall+0.16*strand;
    float here=note(band,u*speed);
    float hot=sat(3.35*(here-note(band,u*speed+0.079)));
    float core=0.078+1.0*excite(here)+1.32*hot+0.49*strike()*(1.0-s);
    float width=0.0014+0.0048*sq(sq(rnd.z));
    float stride=(spread*(edge()+h)*s+lift*(0.46+abs(x)))*PI/512.0;
    radius=max(0.83*stride,width);
    Light L=sunlight();
    vec3 dye=mix(mix(L.fire,L.silk,0.41*s*strand),L.core,0.28*hot+0.22*sq(rnd.x));
    float flux=(0.029+0.14*sq(rnd.y))*(0.41+0.72*strength)*core*(0.42+0.65*tall);
    flux*=smoothstep(0.0,2.0*radius,h)*sat(3.0*volume())*(0.35+1.6*sq(fleck));
    light=dye*flux*stride*0.0026/sq(radius);
}

void particle(int id,out vec2 p,out float radius,out vec3 light){
    if(id<LOOPS) prominence(id,p,radius,light);
    else if(id<LOOPS+SILK+MIST) streamer(id-LOOPS,p,radius,light);
    else eruption(id-LOOPS-SILK-MIST,p,radius,light);
    p=u_disc.xy+placed()*p;
    radius*=placed();
}

#else

// Stars are filtered as points. The near field has a few resolved
// diffraction spikes, the distant clusters dissolve into the dust.
vec3 cluster(vec2 q,float density,float seed,Light L){
    vec2 s=q*density+seed;
    vec3 rnd=hash23(floor(s));
    vec2 off=(fract(s)-0.5-0.76*(rnd.xy-0.5))/density;
    float mag=pow(rnd.z,14.0);
    float w=(0.00053+0.0015*mag)*min(1.0,27.0/density);
    float w2=w*w+0.30*PX*PX;
    float r2=dot(off,off);
    float hot=exp(-r2/w2)*w*w/w2;
    float blink=0.86+0.14*cos(TAU*rnd.y+u_time*(0.56+1.25*rnd.x));
    float flare=0.0;
    if(density<20.0 && mag>0.53){
        flare=0.044*exp(-r2/0.00013)+0.14*exp(-r2/0.00030)*bell(min(abs(off.x),abs(off.y))/0.0012);
    }
    return mix(L.silk,L.core,rnd.x)*(hot+flare)*mag*blink;
}

// Backlight the fringes of a broken bank of interstellar dust. Long
// scales drift past the stars, fine folds stay in their parent clouds.
vec3 deepSky(vec2 p,float r,float wave,Light L){
    vec2 q=p*rot(fieldTilt()*0.52);
    float t=0.017*u_clock;
    // The cover, from outside the corona to the sides of the picture.
    vec2 a=p*vec2(u_res.y/u_res.x,1.0)*0.5;
    float mask=(1.0-smoothstep(0.365,0.50,abs(a.x)))*smoothstep(0.49,1.08,r);
    vec3 cover=art_soft(a+0.5,0.43+3.8*(1.0-mask))*art_gain(0.023);
    cover=art_cap(cover,mix(0.103,0.036,smoothstep(0.10,0.34,art_mean())));
    vec3 c=(0.33*C_BG+0.0019*L.silk)+cover*mask*(0.74+0.28*u_energy);
    vec3 g=vec3(1.47*q.x,1.76*q.y,11.5*u_seed)+vec3(-t*0.17,0.0,0.16*t);
    vec2 roll=vec2(fbm3(g),fbm3(g+13.6))-0.5;
    g.xy+=0.87*roll;
    float fog=fbm3(1.69*g);
    vec3 f=3.35*g+1.45*fog;
    float clouds=fbm3(f), fine=fbm3(4.33*f);
    float rim=bell((fog+0.22*clouds+0.10*fine-0.715)/0.073);
    float detail=sq(0.10+clouds*fine*2.95);
    float bank=smoothstep(0.57,1.42,length(q*vec2(0.92,1.3))+0.61*roll.x);
    float lane=smoothstep(-0.09,0.15,0.46-fog+0.16*roll.y);
    float dust=bank*(0.30+0.70*lane);
    vec3 gas=mix(L.outer,unitColor(C_LOW),smoothstep(-0.6,0.8,q.y+0.28*q.x+roll.y));
    c*=1.0-0.56*bank*(1.0-lane);
    c+=gas*dust*(0.004+0.088*rim*detail+0.064*sq(sq(clouds)))*(0.79+0.44*u_energy+0.31*opened());
    c+=wave*(0.027+0.135*rim*detail)*gas;
    vec2 star=p+vec2(0.0015,0.00065)*u_clock;
    c+=(0.80*cluster(star,14.0,8.1,L)+0.67*cluster(star*rot(1.1),32.0,57.8,L)
        +cluster(star,81.0,3.9,L)*(0.38+1.58*rim*detail))*(0.59+0.41*lane);
    return c;
}

// Trace a parcel backwards through the spreading polar wind. At low
// altitude the field lines leave normally. Higher up, the two sides of
// each fan bend together into a long, asymmetric equatorial streamer.
vec2 root(vec2 dir,float h,float layer){
    float t=u_clock*0.086+TAU*u_seed+layer*2.51;
    float b=1.0-exp(-2.8*h);
    float skew=0.12*sin(t+2.1*dir.x)+0.072*cos(1.7*t+3.3*dir.y);
    vec2 d=dir*rot(-fieldTilt()-b*(skew+0.085*layer));
    float bend=0.77*b*(0.69+0.16*sin(1.43*t)+0.24*layer);
    d.y*=1.0+0.78*b;
    d=normalize(d);
    float split=(0.43*layer+0.25*cos(t+4.0*d.x))*b;
    float twist=0.060*b*sin(5.6*d.y+1.42*t+2.3*h)+0.022*b*sin(12.1*d.x+10.0*d.y-2.0*t);
    return d*rot(bend*d.x*d.y+twist+split);
}

// Broad streamers contain ribbons and many finer fibres. Move their
// texture along the field. Pitch is attached to the foot of each fibre.
vec3 wind(vec2 dir,float h,float layer,Light L){
    vec2 foot=root(dir,h,layer);
    float band=pitchAt(foot);
    float age=h*(0.63+0.22*band+0.17*layer);
    float now=note(band,age);
    float before=note(band,age+0.081);
    float pulse=excite(max(now,0.84*before));
    float tip=sat(3.05*(now-before));
    float reachHere=reach()*(0.74+0.36*sq(foot.x));
    float t=0.098*u_clock;
    vec3 pos=vec3(foot,0.0)+vec3(0.0,0.0,17.0*u_seed+18.0*layer);
    float knots=fbm3(pos*3.1+vec3(0.0,0.0,t));
    float path=h*3.0-2.2*t;
    float fold=tnoise(foot.xyx*vec3(17.2,17.2,2.7)+vec3(1.3,5.2,path+pos.z));
    vec2 fibres=foot*rot(0.04*(fold-0.5)+0.012*(knots-0.5));
    float a=tnoise(vec3(fibres*39.0,path*0.59+pos.z));
    float b=tnoise(vec3(fibres*120.0,path*0.92+pos.z));
    float c=tnoise(vec3(fibres*323.0,path*1.13+pos.z));
    float line=0.70*a*a+0.85*sq(sq(b))+0.58*sq(sq(c));
    float width=0.050+0.26*sq(knots)+0.072*sq(foot.x)+0.079*fold;
    float extent=(0.06+0.94*reachHere)*width;
    float plume=exp(-h/(extent*(0.43+1.07*pulse+0.38*fold)));
    float base=exp(-h/(extent*0.71));
    float light=base*(0.042+0.43*sq(knots))+plume*(0.23+line)*(0.14+1.03*pulse+0.93*tip);
    light*=(0.105+1.45*sq(fold)+0.21*knots)*(0.19+0.42*volume()+0.16*opened());
    vec3 color=mix(L.silk,mix(L.outer,unitColor(C_LOW),layer*0.62),0.39+0.55*sat(h*1.45));
    color=mix(color,L.core,0.38*exp(-6.7*h)+0.22*tip);
    return color*light;
}

// Ragged streamers of gas under the fine threads. The wave compresses
// the wrinkles on its leading edge and stretches them in its wake.
vec3 veil(vec2 d,float h,float wave,Light L){
    float t=u_clock*0.18+u_seed*31.0;
    float x=h-0.064*wave;
    vec2 f=root(d,h,0.52);
    vec3 g=vec3(4.8*f,2.8*x-t);
    float cells=fbm3(g);
    float size=reach()*(0.048+0.24*sq(cells));
    float pulse=excite(note(pitchAt(f),h*0.8));
    float heave=exp(-h/max(0.014,size*(0.50+1.70*pulse)));
    vec3 q=vec3(d*(0.64+0.50*x)+0.27*f,h*0.40-t*0.23)*9.0;
    q+=1.8*vec3(fbm3(q+0.86),fbm3(q+7.0),cells);
    float k=fbm3(q);
    float dust=fbm3(3.4*q+1.87*k);
    float fold=bell((k+0.29*dust-0.70)/0.087);
    float strands=0.28+0.84*sq(dust)+1.35*fold*sq(0.54+dust);
    float shade=0.12+1.55*sq(cells);
    vec3 color=mix(L.outer,L.fire,0.19+0.77*sq(k));
    vec3 gas=color*heave*strands*shade*(0.087+0.27*pulse+0.060*strike());
    if(wave>0.001){
        float t0=u_hits[0].x+shutter();
        float dist=h-shockDistance(t0)*frontShape(d);
        float ripple=bell((dist+0.062*(k-0.45))/(0.017+0.032*t0));
        gas+=mix(L.outer,L.silk,dust)*wave*(0.019+0.057*strands+0.11*ripple*fold);
    }
    return gas;
}

// The granulated chromosphere, the only continuous white along the edge.
vec3 limb(vec2 d,float h,Light L){
    float z=0.54*u_clock+91.0*u_seed;
    float cells=fbm3(vec3(d*47.0,z-11.0*h));
    float lace=tnoise(vec3(d*166.0,z-23.0*h));
    float noteHere=excite(note(pitchAt(d*rot(-fieldTilt())),0.0));
    float height=(0.003+0.011*sq(cells)+0.007*sq(lace))*(0.78+noteHere+strike());
    float intensity=0.41+0.65*noteHere+0.57*strike()+0.97*u_impact;
    vec3 c=L.core*(1.55+intensity)*exp(-h/0.0035);
    c+=mix(L.fire,L.core,cells)*exp(-h/height)*intensity*(0.55+3.80*sq(lace));
    c+=L.silk*exp(-h/0.048)*intensity*(0.08+0.56*sq(cells));
    return c;
}

vec2 sunlightGap(){ return vec2(sin(TAU*progress()),cos(TAU*progress())); }

vec3 diamond(vec2 q,float R,Light L){
    vec2 sun=sunlightGap();
    vec2 p=q-R*sun;
    float r=length(p);
    float beam=0.82+0.82*strike()+0.52*u_hit+1.6*u_impact;
    float glint=bell(p.y/0.0016)*exp(-abs(p.x)*10.0);
    for(int i=0;i<3;i++){
        vec2 d=p*rot(0.30+float(i)*PI/3.0);
        glint+=bell(d.x/(0.0015+0.020*abs(d.y)))*exp(-abs(d.y)*33.0);
    }
    float g=glow(r,0.009)*5.4+0.14*glow(r,0.038);
    return L.core*(g+0.35*glint)*beam;
}

vec4 scene(vec2 p,vec2 uv){
    Light L=sunlight();
    float px=PX/placed();
    vec2 q=(p-u_disc.xy)/placed();
    float r=length(q), R=edge();
    // The bead burns a little way over the badge's edge.
    vec3 bead=diamond(q,R,L);
    float glare=sat(0.9*luma(bead));
    if(r<R-2.0*px){
        if(u_badge_light==2) return vec4(meter(q/R,1.0)+vec3(0.0,glare,glare),1.0);   // the badge's own equalizer (common.glsl)
        return vec4(bead,1.0-glare);
    }
    vec2 d=q/max(r,0.00001);
    float h=max(r-R,0.0);
    float wave=wavefront(h,d);
    vec3 c=deepSky(p,r,wave,L)+wave*L.silk*(0.021+0.028*volume());
    vec3 corona=wind(d,h,0.0,L)+0.54*wind(d,h,1.0,L);
    c+=limb(d,h,L)+corona*(0.61+0.70*wave)+veil(d,h,wave,L);
    return vec4(c+bead,1.0-glare);
}
#endif
