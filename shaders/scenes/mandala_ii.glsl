/* meta
{"title": "Mandala II", "family": "channel", "roles": ["pick"], "energy": 2, "mood": [0.54, 0.63], "demo_palette": "static",
 "disc_art": "emblem", "disc_light": true, "disc": [0.0, 0.0, 0.274], "rings": ["none"],
 "particles": 670720, "clock": [0.15, 0.36, 1.0], "hit_soft": 0.28, "soft_rise": 0.14,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0},
 "post": {"bloom": 0.74, "threshold": 0.73, "vignette": 0.46, "ca": 0.29, "grain": 0.56, "punch": 0.45, "punch_impact": 0.54, "flash": 0.36}}
*/
// Mandala II. A flower of pleated silk and enamel. The folds open to
// individual notes. The light in their veins remembers the attack.
const float REST = 0.274;
float sq(float x){ return x*x; }
float bell(float x){ return exp(-x*x); }
float petalCount(){ return 8.0 + 2.0 * min(3.0, floor(4.0*u_seed)); }
// Hold the folded pose through impact, then relax it over the attack.
float fold(){ return max(u_build, sq(u_impact)); }
float bloom(){ return u_drop * (1.0-sq(u_impact)); }
float lift(){ return smoothstep(0.03, 0.94, u_energy); }
float later(){ return smoothstep(0.38,0.74,progress()); }
float lead(){ return u_seed*TAU + 0.081*u_clock + 0.12*sin(0.41*u_clock) + 0.079*u_kick_push; }
vec2 axis(float th){ return vec2(sin(th), cos(th)); }

vec3 hue(vec3 c, float a){
    vec3 k = vec3(0.57735027);
    return max(vec3(0.0), c*cos(a) + cross(k,c)*sin(a) + k*dot(k,c)*(1.0-cos(a)));
}
vec3 ink(vec3 c){
    return c / max(0.026, 0.71*max(max(c.r,c.g),c.b) + 0.82*luma(c));
}

struct Dyes { vec3 root; vec3 wing; vec3 edge; vec3 gilt; };
Dyes dyes(){
    vec3 m = ink(C_MID), h = ink(C_HI);
    float split = smoothstep(0.19, 0.65, length(h-m));
    vec3 core = ink(mix(m,m*m,0.76));
    // Cool enamel opens toward teal, warm enamel toward rose.
    float cool = smoothstep(-0.18,0.20,m.b-m.r);
    float hand = 2.0*cool-1.0;
    vec3 wing = ink(mix(hue(core,mix(-1.04,0.81,cool)),h*h,split));
    vec3 edge = ink(hue(core,mix(0.12,-0.94,cool)));
    vec3 metal = ink(mix(hue(core,2.76*hand),C_HOT,0.095));
    return Dyes(core, wing, edge, metal);
}

// A slow hinge and a faster travelling light use the same pitch.
// Time for the light is distance along the blade in seconds.
float note(float f, float age, float lod){
    return sat((specSoft(f,age/4.267,lod)-0.13)*1.30);
}

// All three whorls turn on the same bearings in both passes. In the
// second half of a song the folds gradually turn over the other way.
struct Whorl {
    float n, phase, bend;
    vec2 band;
    float reach, flex, hold;
};
Whorl whorl(int layer){
    float n = petalCount(), turn = lead();
    float spin = mix(0.24,0.43,hash11(u_seed*907.0+4.0))*(1.0-1.62*later());
    float open = lift(), ex = bloom(), close = fold();
    if(layer==0) return Whorl(n,turn,spin,vec2(0.026,0.272),
                              0.185+0.156*open+0.092*ex-0.115*close,0.206,1.0);
    if(layer==1) return Whorl(n,PI/n-turn*0.71,-spin,vec2(0.25,0.562),
                              0.157+0.088*open+0.074*ex-0.091*close,0.186,0.47);
    return Whorl(2.0*n,turn*1.15,spin,vec2(0.50,0.90),
                 0.106+0.050*open+0.034*ex-0.049*close,0.104,0.17);
}

// Bend the angle before choosing a petal. Its centre and both seams
// twist together. The pitch belongs to the petal even as it turns.
struct Blade {
    float id, f, level, wave, len, x, width;
};
Blade blade(Whorl row, float angle, float r, float h){
    float span = TAU/row.n;
    float z = h/(row.reach+0.72*row.flex);
    float wave = sin(2.7*z - 0.46*u_clock + row.phase);
    float field = (angle-row.phase)/span - row.bend*(z*z-0.15*z+0.1*wave*z);
    float id = floor(field+0.5);
    float pitch = abs(fract(id/row.n+0.5)*2.0-1.0);
    float f = mix(row.band.x,row.band.y,pitch);
    float fast = note(f,0.0,1.46+0.72*u_soft);
    float a = mix(fast,note(f,0.105,2.84),0.21+0.44*row.hold);
    float len = row.reach + row.flex*a + (0.032-0.014*row.hold)*u_kick*u_big;
    float arch = max(sin(PI*sat(h/len)),0.0);
    float width = 0.5*span*r * arch*(0.96+0.035*wave) * (0.88+0.11*a);
    return Blade(id,f,a,wave,len,(field-id)*span*r,width);
}

// The lace lies in a tilted plane behind the corolla. There is room
// for fourteen loops. A note runs out through both halves of a loop,
// and reaches the far end about a second after its attack.
#ifdef WF_VERTEX
const int THREADS = 14*18*2048;
const int POLLEN = THREADS + 14*6144;
const int AIR = POLLEN + 3072;
// AIR + 65536 = 670720 points with fixed identities.

// The point pass adds light after the petals have been painted.
// Suppress the lace behind both rows, including a soft contact shadow.
float laceVisibility(vec2 q){
    float r = length(q);
    float h = r - u_disc.z*REST/u_disc0;
    float gap = smoothstep(0.13+0.074*lift()+0.05*bloom(),0.32+0.068*lift()+0.047*bloom(),h);
    if(gap==0.0 || h>0.71) return gap;
    float th = atan(q.x,q.y);
    for(int i=0; i<2; ++i){
        Whorl row = whorl(i);
        if(h>row.reach+row.flex+0.070) continue;
        Blade b = blade(row,th,r,h);
        float d = max(abs(b.x)-b.width,h-b.len);
        gap *= smoothstep(-0.002,0.029,d);
    }
    return gap;
}

void lace(int id, Dyes c, out vec2 q, out float width, out vec3 light){
    bool loose = id >= THREADS;
    int i = loose ? id-THREADS : id;
    float sector = float(loose ? i/6144 : i/(18*2048));
    float n = petalCount();
    q = vec2(0.0); width = 0.0; light = vec3(0.0);
    if(sector >= n) return;
    vec3 j = hash23(vec2(i,583.0));
    vec3 s = hash23(vec2(i,741.0));
    float layer = loose ? j.y : float((i/2048)%18)/17.0;
    float band = 0.075+0.76*abs(fract(0.5+sector/n)*2.0-1.0);
    float t = loose ? fract(j.x+0.071*u_clock) : (float(i%2048)+0.5)/2048.0;
    float arch = sin(PI*t);
    float lag = (1.03+0.23*layer)*arch;
    float power = note(band,lag,2.33+0.56*u_soft);
    float attack = max(0.0,power-note(band,lag+0.15,2.65));
    float fan = sin(TAU*t);
    float phase = 0.42*u_clock + 0.34*layer;
    float sway = 0.5+0.5*cos(0.62*u_clock+sector*2.0*TAU/n);
    float second = later()*bloom();
    float feather = 0.42+0.18*cos(phase) + 0.10*bloom()+0.13*second;
    float wind = (layer-0.5)*(0.45*sin(phase+3.0*arch)+0.28*fan);
    float angle = lead() + TAU/n*(sector+0.37+feather*fan+wind+(0.05+0.12*second)*sin(2.0*TAU*t));
    float h = 0.328+0.255*lift()+0.144*bloom()-0.215*fold();
    float span = h*(0.78+0.35*layer+0.105*cos(phase+TAU*t)+0.088*sway);
    float r = 0.36 + span*arch + (0.075*power+0.027*attack)*arch;
    float depth = 0.47*fan + 0.33*sin(phase+4.0*arch);
    vec2 dir = axis(angle);
    float z = 1.0+0.09*depth;
    q = r*dir*vec2(1.0+0.34*sq(arch),0.96)*z;
    vec3 dye = mix(c.wing,c.edge,0.5+0.5*sin(2.0*angle+0.34*u_clock+3.7*layer));
    vec3 gold = mix(c.gilt,C_HOT,0.33);
    float glowAt = 0.27+0.68*power+1.15*attack;
    float alpha = smoothstep(0.076,0.38,arch)*(0.28+0.39*lift()+0.58*bloom());
    float glint = 0.5+0.50*sin(65.0*t+phase*4.1+6.0*layer+0.21*u_hit_acc);
    if(loose){
        // Free dust drifts off both sides, some of it in front of the lace.
        float spread = (s.y-0.5)*(0.02+0.52*s.z*s.z);
        q += spread*axis(s.x*TAU+0.65*u_clock) + 0.058*dir*j.z;
        float hot = pow(j.z,14.0);
        width = 0.00125+0.0021*hot;
        light = mix(dye,gold,s.x)*(0.046+hot*2.03)*sq(0.24+0.76*glint);
    } else {
        float outer = step(0.499,abs(layer-0.5));
        width = 0.00144+0.00045*outer;
        float edge = 0.35+0.65*sq(sin(1.52*phase+6.3*layer+2.3*arch));
        light = mix(dye,gold,outer*(0.4+0.42*second))*(0.081+0.265*outer)*edge*(0.4+0.90*glint);
    }
    float gap = laceVisibility(q);
    if(loose) gap = mix(gap,1.0,0.13*s.y*smoothstep(0.45,0.68,length(q)));
    light *= gap*alpha*glowAt;
    if(gap*alpha==0.0) width = 0.0;
}

void drift(int id, Dyes c, out vec2 q, out float width, out vec3 light){
    vec3 s = hash23(vec2(id,21.0));
    vec3 j = hash23(vec2(id,29.0));
    float t = fract(s.y+u_clock*(0.033+0.105*s.z));
    float r = 0.37+1.86*t;
    float a = s.x*TAU+0.55*sin(2.6*t+0.19*u_clock)+0.13*u_clock;
    q = r*axis(a);
    float size = pow(j.y,8.0);
    float blur = 0.013*pow(j.x,7.0);
    float b = 0.0015+size*0.0022;
    width = sqrt(b*b+blur*blur);
    float shimmer = 0.55+0.45*sin(u_time*(1.1+s.z*3.4)+j.z*TAU);
    light = mix(c.edge,c.gilt,s.z)*(0.06+2.2*size)*(0.11+0.89*sq(shimmer));
    light *= (0.27+0.40*lift()+0.54*bloom())*sq(b/width)*smoothstep(0.45,0.81,r)
             * bell((t-0.44)*2.4)*(1.0-smoothstep(0.86,1.0,t));
}

// One main drop lets a whole flower of sparks loose. The slower
// grains peel off the front and coast. Soft drops have no such hit.
void scatter(int id, Dyes c, out vec2 q, out float width, out vec3 light){
    vec4 hit = u_hits[0];
    float t = hit.x / mix(1.42,2.20,hit.z);
    q = vec2(0.0); width = 0.0; light = vec3(0.0);
    if(hit.y<=0.0 || t>=1.0) return;
    vec3 v = hash23(vec2(id,209.0));
    vec3 s = hash23(vec2(id,450.0));
    float a = TAU*v.x;
    float petal = 0.5+0.5*cos(petalCount()*a);
    float edge = sq(s.y);
    float travel = 1.0-sq(1.0-t);
    float path = travel*(0.67+0.37*petal);
    float drag = (1.0-0.14*edge)/(1.0+0.59*edge*travel);
    float r = 0.308+2.03*path*drag*(0.98+0.044*s.z);
    q = axis(a+lead()+0.27+0.29*path+0.31*t*t*(v.y-0.5))*r;
    float hot = pow(s.x,8.0);
    width = 0.0016+0.0024*hot;
    light = mix(mix(c.wing,c.edge,petal),mix(c.gilt,C_HOT,0.69),hot);
    light *= (0.076+1.07*hot)*(0.45+v.z)*hit.y*sq(1.0-t)*smoothstep(0.0,0.09,t);
}

void particle(int id, out vec2 p, out float radius, out vec3 light){
    Dyes c = dyes();
    vec2 q;
    if(id<POLLEN) lace(id,c,q,radius,light);
    else if(id<AIR) drift(id,c,q,radius,light);
    else scatter(id,c,q,radius,light);
    float scale = u_disc0/REST;
    p = u_disc.xy + q*scale;
    radius *= scale;
    // Protect the badge light map and let grains go dark before clipping.
    light *= smoothstep(u_disc.z+0.024,u_disc.z+0.074,length(q)*scale);
    vec2 margin = vec2(u_res.x/u_res.y,1.0)-abs(p);
    light *= smoothstep(0.0,0.034,min(margin.x,margin.y));
}

#else
float line(float d, float w, float px){
    float a = sqrt(w*w + 0.38*px*px);
    return (w/a)*bell(d/a);
}

vec3 ground(vec2 p, vec2 q, float r, Dyes c){
    vec2 uv = p * vec2(u_res.y/u_res.x, 1.0) * (0.486+0.005*sin(0.09*u_clock));
    float clear = smoothstep(0.49,1.04,r);
    vec3 sky = art_soft(0.5 + uv, 0.32 + 1.76*(1.0-clear));
    sky = art_cap(sky * art_gain(0.030),0.109);
    float air = fbm3(vec3(q*2.1,0.048*u_clock+14.0*u_seed));
    vec3 dust = mix(c.root,c.wing,air);
    float extent = 0.48 + 0.17*lift() + 0.09*bloom();
    float halo = bell((r-extent)/0.41) * (0.35+air*air);
    sky *= (0.23+0.77*clear)*(0.82+0.17*lift()+0.14*bloom());
    return sky + 0.46*C_BG + dust * (0.002 + halo*(0.030+0.012*lift()+0.037*bloom()));
}

void petals(inout vec3 bg, Dyes c, float angle, float r, float h, float px, int layer){
    Whorl row = whorl(layer);
    if(h > row.reach+row.flex+0.11) return;
    Blade b = blade(row,angle,r,h);
    float id = b.id, f = b.f, a = b.level, wave = b.wave;
    float len = b.len, x = b.x, width = b.width;
    float span = TAU/row.n, phase = row.phase, hold = row.hold;
    float strike = u_kick*u_big;
    float t = sat(h/len);
    float w = 0.5*span*r;
    float arch = max(sin(PI*t),0.0);
    float flute = smoothstep(0.28,0.89,t);
    float side = abs(x)-width;
    float d = max(side,h-len);
    float seam = smoothstep(0.0,0.045,w-abs(x));
    if(d > 0.10) return;

    // Soft cast shadow and a sliver of light beyond the folded edge.
    float edge = length(max(vec2(0.86*side,h-len), vec2(0.0)));
    bg *= 1.0 - 0.63*seam*bell(edge/0.032);
    bg += c.root * seam * 0.088*bell(edge/0.012) * (0.46+a);
    if(d > 12.0*px || h>len+px) return;

    float v = clamp(x/max(width,0.002),-1.0,1.0);
    float u = abs(v);
    float trace = note(f,0.47*t + 0.08*u, 1.85+0.51*u_soft);
    float onset = max(0.0,trace-note(f,0.47*t+0.08*u+0.13,2.4));
    float rel = 0.50 + 0.50*cos(2.0*(phase+id*span)+0.47*u_clock);
    float light = 0.14 + 0.45*a + 0.39*trace + 0.67*onset + 0.09*sat(u_loud);
    float curl = sin(3.8*t + 0.62*wave + 0.45*v);
    float cam = 0.55 + 0.35*sin(2.7*t-0.33*u_clock + 0.38*v);
    float sunset = later()*bloom();
    vec3 inkA = layer==1 ? c.wing : c.root;
    vec3 inkB = layer==1 ? mix(c.root,c.wing,0.63*sunset) : c.edge;
    if(layer==0) inkA = mix(inkA, c.wing, 0.63*sunset);
    vec3 body = mix(inkA,inkB,sat(0.16+0.65*rel + 0.34*v - 0.28*curl));
    vec3 rim = mix(inkB,C_HOT,0.26+0.31*rel);
    vec3 wire = mix(c.gilt,C_HOT,0.098+0.28*cam);
    if(layer!=1) rim = mix(rim,wire,0.63*sunset);
    float key = smoothstep(-0.8,0.95,v*(1.7*rel-0.85)+0.38*curl);
    float ridge = u + 0.097*curl + 0.08*wave;
    float rib = 0.5+0.5*cos(18.0*ridge+1.1*v);
    float relief = sq(rib) * sq(0.61+0.38*key);
    float shine = bell((v-0.60*curl-0.25*wave)/0.118);
    // Strands curve along each fold, then converge into the rim.
    float strands = (12.0+3.0*hold)*u + 2.2*curl*u*(1.0-u);
    float thread = sq(0.5+0.5*cos(TAU*strands));
    float fine = smoothstep(24.0,70.0,width/px);
    float silk = mix(0.42,thread,fine);
    vec3 col = body*(0.018+0.045*key+0.17*relief+0.16*silk*(0.14+rib));
    col += rim*(0.03+0.42*silk)*shine*flute*key;
    col *= (0.21+1.13*light)*(0.42+0.64*arch);
    // A narrow reflection travels along one cheek of the curved face.
    float caustic = bell((u - 0.71 + 0.085*curl + 0.06*wave)/0.062);
    float lip = light*caustic*(0.2+0.8*key)*(0.12+0.44*shine+0.24*silk+0.18*onset);
    col += mix(rim,wire,0.13+0.76*sunset)*lip*flute;
    col += inkB*0.35*sq(sq(u))*light*key;
    // A leaf of darker glass between the ribs, cut out at the tip.
    float cell = sat((t-0.29)/0.59);
    float lace = 0.47*width*max(sin(PI*cell),0.0);
    float inlay = abs(x)-lace;
    float window = smoothstep(0.29,0.46,t)*(1.0-smoothstep(0.80,0.90,t));
    float hollow = window*(1.0-smoothstep(-px,px,inlay));
    col = mix(col,0.064*body*light + 0.048*sq(u)*rim,0.88*hollow);
    float cy = (t-0.635)*len;
    float size = min(0.13*len,0.032*hold + 0.030*len) * (0.82+0.18*trace);
    vec2 local = vec2(x,cy*0.62);
    float opal = length(local);
    float pearl = glow(opal,0.414*size);
    // A dark bezel surrounds each opal. The glint slides across its dome.
    float distance = opal-size;
    float sideLight = sat(0.38+dot(local,axis(phase+id*span+0.24*u_clock))/size);
    float cap = 1.0-smoothstep(-px,px,distance);
    float gleam = length(local - 0.29*size*axis(phase+id*span+0.24*u_clock));
    float engrave = line(distance,0.0018,px)*(0.23+0.71*sideLight)
                  + line(distance-0.006,0.0012,px)*0.29;
    col += wire*engrave*window*(0.56+0.82*sunset)*hold;
    col = mix(col,inkA*light*(0.024+0.16*sideLight)*sq(sat(opal/size)),0.86*cap);
    col += rim*line(gleam,0.0026+0.0019*hold,px)*cap*(0.32+0.81*light);
    // Fine, scalloped veins under the enamel, interrupted by the jewel.
    float vein = 0.5+0.5*cos(82.0*t - 4.9*u + 1.9*sin(14.0*t+v));
    col += wire * sq(sq(vein))*0.123*hollow*(1.0-cap)*smoothstep(0.02,0.31,u)*light;
    col += wire*(0.60*line(inlay,0.0017,px)+0.06*bell(inlay/0.009))*window*light;
    col += inkB*(0.29+0.46*key)*pearl*window*light;
    col += rim*bell(opal/(0.223*size))*(0.15+0.84*trace+2.9*onset);
    // Folded hems: a hard highlight on one face and reflected colour inside it.
    float taper = PI*w*cos(PI*t)/len;
    float tilt = span*r*row.bend*1.85*h/sq(row.reach+0.72*row.flex);
    float facePx = px*sqrt(1.0+sq(taper+sign(x)*tilt));
    float hem = line(side+0.002,0.0028,facePx);
    float rim2 = line(side+0.010,0.0016,facePx);
    float glint = bell((t-0.26-0.53*cam)/0.080);
    col += (rim*hem*(0.23+0.56*key+0.80*glint) + wire*rim2*0.56)
           * (0.37+light+0.46*strike);
    col += rim*line(x,0.0018,px)*(0.38+0.52*cam+0.90*onset)*(1.0-window);
    float running = hit_rings((h+0.11*sq(v))/0.96);
    col += C_HOT * running * (0.04+0.44*relief + 0.90*hem + 0.42*silk);
    float coverage = (1.0-smoothstep(-facePx,facePx,side))*(1.0-smoothstep(-px,px,h-len));
    bg = mix(bg,col,coverage*0.965);
}

// Small stamens and a travelling point of light on the enamel bezel.
vec3 heart(vec3 bg, Dyes c, vec2 q, float th, float r, float R, float px){
    float h = r-R;
    if(h > 0.21) return bg;
    float n = 144.0;
    float k = th*n/TAU;
    float fi = abs(floor(k+0.5))*2.0/n;
    float f = 0.067+0.796*fi;
    float a = note(f,0.0,1.25+u_soft*0.45);
    float b = note(f,0.085,2.03);
    float s = mix(a,b,0.32);
    float len = 0.011 + (0.085+0.037*lift()+0.025*bloom()) * sq(s);
    float d = (fract(k+0.5)-0.5)*r*TAU/n;
    float along = h-0.032;
    float tip = length(vec2(d,along-len));
    vec3 color = mix(c.edge,c.wing,0.5+0.5*sin(th*2.0+u_clock*0.27));
    vec3 gold = mix(c.gilt,C_HOT,0.22);
    bg *= 1.0 - 0.88*bell(max(h-0.044,0.0)/0.059);
    bg += mix(color,gold,sq(sat(along/len))*0.77)*(0.36+a)*line(d,0.00165,px)
          *(1.0-smoothstep(-px,px,along-len));
    bg += mix(gold,C_HOT,0.43)*line(tip,0.0031,px)*(0.19+1.38*s+1.65*max(a-b,0.0));
    if(h > 0.036+px) return bg;

    float pr = TAU*progress();
    float back = mod(pr-th,TAU);
    float walked = smoothstep(-px,px,(pr-mod(th,TAU))*R)*smoothstep(0.0,0.042,mod(th,TAU));
    float shine = sq(sin(3.0*th-0.41*u_clock));
    vec3 frame = 0.013*color + (0.22+0.93*shine)*color*line(h-0.003,0.0024,px);
    frame += mix(color,gold,walked) * (0.15+0.80*walked)*line(h-0.017,0.0017,px);
    frame += color*(0.16+0.73*shine)*line(h-0.030,0.0019,px);
    float firefly = length(q-(R+0.017)*axis(pr));
    frame += gold*exp(-back/0.19)*line(h-0.017,0.003,px)*1.36*smoothstep(0.0,0.04,pr);
    frame += C_HOT * (2.8*line(firefly,0.0053,px)+0.38*glow(firefly,0.011));
    return mix(frame,bg,smoothstep(0.031,0.036,h));
}

vec4 scene(vec2 p, vec2 uv){
    float scale = u_disc0/REST;
    vec2 q = (p-u_disc.xy)/scale;
    float r = length(q), R = u_disc.z/scale, h = r-R, px = 2.0/(u_res.y*scale);
    if(h < -2.0*px){
        if(u_badge_light==0) return vec4(0.0,0.0,0.0,1.0);
        float gain = 0.99 + (0.08+0.22*u_kick*u_big+0.09*u_high)*smoothstep(0.5,0.92,r/R);
        return vec4(u_badge_light==2 ? meter(q/R,gain) : vec3(gain,0.0,0.0),1.0);
    }
    float th = r>0.00001 ? atan(q.x,q.y) : 0.0;
    Dyes c = dyes();
    vec3 col = ground(p,q,r,c);
    petals(col,c,th,r,h,px,0);
    petals(col,c,th,r,h,px,1);
    petals(col,c,th,r,h,px,2);
    return vec4(heart(col,c,q,th,r,R,px),1.0);
}
#endif
