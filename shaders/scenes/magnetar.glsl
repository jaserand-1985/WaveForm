/* meta
{"title": "Magnetar", "family": "channel", "roles": ["pick"], "energy": 2, "mood": [0.58, 0.42], "demo_palette": "static",
 "disc_art": "emblem", "disc_light": true, "disc": [0.0, 0.0, 0.359], "rings": ["none"],
 "particles": 880768, "clock": [0.18, 0.32, 0.87], "hit_soft": 0.35, "ring_soft": 0.64,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0},
 "post": {"bloom": 0.83, "threshold": 0.67, "vignette": 0.43, "grain": 0.55, "ca": 0.38, "punch": 0.50}}
*/
// Magnetar. A live spectrum inside a twisted magnetic field. Each flux tube
// contains a stream of lights. Ripples from the notes run along the tubes.
const float REST = 0.359;
float sq(float x){ return x*x; }
float gauss(float x){ return exp(-x*x); }
float section(){ return smoothstep(0.0, 1.0, u_energy); }
float tension(){ return max(u_build, sq(u_impact)); }
float release(){ return u_drop * (1.0 - sq(u_impact)); }

vec3 dye(vec3 c){
    return c / max(0.03, 0.83 * max(c.r, max(c.g, c.b)) + 0.47 * luma(c));
}

vec3 turn(vec3 c, float a){
    vec3 n = vec3(0.57735);
    return max(vec3(0.0), c * cos(a) + cross(n, c) * sin(a) + n * dot(n,c) * (1.0 - cos(a)));
}

void poles(out vec3 A, out vec3 B, out vec3 shade){
    vec3 base = dye(C_MID), second = dye(C_HI);
    float warm = smoothstep(-0.05, 0.48, base.r - base.b);
    float apart = smoothstep(0.18, 0.68, length(base - second));
    A = dye(mix(base, base*base, 0.55));
    // When the two hues are close, open up the pair a little, towards
    // vermilion on warm covers, towards violet on cool ones.
    B = dye(mix(turn(base, mix(0.89, -0.65, warm)), turn(second*second, -0.25), apart));
    shade = dye(turn(A, mix(0.39, -0.30, warm)) + 0.10 * C_LOW);
}

// Direction of a frequency channel at height h. The same twist is
// inverted by the vertex stage at launch and read directly at the coil.
float twist(float th, float h){
    return h * (1.20 + 0.47*cos(3.0*th+0.45*u_clock) + 0.21*sin(0.91*u_clock)) - 1.4*h*h;
}
float pitch(float j){ return 0.047 + 0.868 * abs(fract(j/180.0+0.5)*2.0-1.0); }
float voltage(float x){ return sq(sat((x-0.12)*1.28)); }
float stroke(){
    return (0.163+0.054*section()+0.069*release()) * (1.0-0.56*tension()) * (0.51+0.49*sat(u_loud));
}
float currentAt(float f, float age){
    return 0.72 * specSoft(f,age,1.68+u_soft) + 0.28 * specSoft(f,age+0.023,2.81+0.55*u_soft);
}

#ifdef WF_VERTEX

// A stratified cloud on each of six sheets, then densely sampled
// streamlines, loose dust, the spray off 180 tips and the drop front.
// The metadata reserves the sum. All indices are stable across seeks.
const int CLOUD = 768 * 512;
const int FIELD = CLOUD + 96 * 4096;
const int WIND = FIELD + 16384;
const int SPRAY = WIND + 180 * 160;
// The last 49,152 samples are dark outside main drops.

// 768 flux lines, 512 samples apiece. Strands on the same sheet share a
// winding and a phase. Different latitudes travel at different speeds.
void field(int id, out vec3 pos, out float size, out vec3 col){
    bool ray = id >= CLOUD;
    int line = ray ? (id-CLOUD)/4096 : id/512;
    float samples = ray ? 4096.0 : 512.0;
    float sampleID = float(ray ? id % 4096 : id % 512);
    if(ray) line = line*8 + 3;
    vec3 h = hash23(vec2(line, 47)), rnd = hash23(vec2(id, 12));
    float sheet = floor(float(line) / 128.0);
    float side = mod(sheet, 2.0), signum = 1.0 - 2.0 * side;
    float layer = floor(sheet * 0.5);
    float v = (mod(float(line), 128.0) + 0.5) / 128.0 - 0.5;
    float e = section(), open = release(), build = tension();
    float power = (0.395 + 0.235*e + 0.246*open) * (1.0 - 0.62*build);
    float time = u_clock, tail = smoothstep(0.40,0.76,progress());
    float turns = 2.0 + min(2.0, floor(3.0*u_seed));
    float drift = (0.29 + 0.060*layer + v*0.083) * time;
    float phase = (sampleID + h.x + (ray ? 0.0 : 0.6*(rnd.x-0.5))) * (TAU/samples) + signum * drift;
    float w = phase * turns + signum*0.48*time + TAU*u_seed + PI*side + 1.9*layer;
    // The returning field folds back on itself late in the song. A whole
    // number of windings at all times keeps the junction closed.
    w += tail * (0.55+0.40*open) * sin(2.0*phase - 0.21*time + side*PI);
    float dust = smoothstep(0.70,0.99,h.y);
    float phi = w + v*(0.78 + 0.7*open + 0.50*sin(2.0*phase + 0.37*time))
                + 0.48*sin(3.0*phase - time*0.23 + v*4.0) + 0.045*h.z;
    float knot = 0.5 + 0.5*cos(phi);
    float press = 0.39 + 0.60*knot + 0.17*v + 0.038*(h.z-0.5);
    float band = 0.052 + 0.87*(0.08 + 0.84*layer*0.5 + v*0.28);
    // A sample of sound enters a line at its root, then moves with it.
    float path = fract(signum*phase / TAU + 0.5 * side);
    float age = clock_age(path * 1.15) / 4.267;
    float note = specSoft(band, age, 2.5+u_soft);
    float old = specSoft(band, min(0.999,age+0.046), 3.1);
    float envelope = sq(sin(PI*path));
    float impulse = smoothstep(0.015, 0.34, note-old) * envelope;
    float current = mix(0.5, smoothstep(0.18,0.87,note), envelope);
    float spin = 0.17*sin(phase*2.0 + time*0.34) + 0.10*sin(phase*5.0 - time*0.21 + layer);
    float L = (1.01 - 0.15*layer) * (0.94 + 0.12*sin(time*0.29 + v + 3.0*phase) + 0.036*current);
    // A slow lift from this sheet's own register, distinct from the
    // much faster light propagating around it.
    float lift = smoothstep(0.20,0.87,specSoft(band,0.013,3.65));
    float reach = power*press*L * (0.942+0.089*lift);
    float r = 0.445 + 0.07*e + reach;
    float z = power * (0.48*sin(phi) + spin + 0.16*v);
    vec3 p = vec3(vec2(cos(phase),sin(phase))*r, z);
    if(!ray) p += (rnd - 0.5) * (0.009 + 0.240*dust) * (0.4+power);
    p.yz = rot(0.72 + 0.24*sin(0.18*time+1.6*u_seed) + 0.14*tail) * p.yz;
    p.xz = rot(0.25*cos(0.15*time+u_seed*3.0)) * p.xz;
    p.x *= 1.14 + 0.14*power;
    p.y *= 0.94 - 0.14*open;
    p.xy = rot(0.23*sin(0.19*time + 3.0*u_seed) - 0.125)*p.xy;
    vec3 a,b,d;
    poles(a,b,d);
    float lobe = sq(sin(phase*2.0 + v*6.0 + 0.57*time + 2.3*layer));
    float gold = 0.5 + 0.5*sin(phase + 0.63*time + v*4.0);
    col = mix(mix(d, a, gold), b, side);
    col = mix(col, vec3(1.0), 0.065*impulse + 0.013*lobe);
    float specular = sq(sq(sq(lobe)));
    float shine = (0.40 + 0.60*h.x) * (0.38 + 1.5*specular + 0.45*gold);
    float glint = pow(rnd.z, 48.0) * (0.5 + lobe);
    size = 0.00155 + 0.0011*h.z + 0.0013*glint;
    if(ray){
        float pulse = gauss(13.0*sin(phase - side*PI - 0.82*time*signum + v*0.35 - layer));
        float knotLight = sq(lobe) * (0.1 + 0.90*current);
        size = 0.00127 + 0.00074*pulse + 0.00046*specular;
        col = mix(col, vec3(1.0), 0.18*pulse + 0.039*specular);
        float excite = smoothstep(0.20,0.80,current+0.25*impulse);
        float ion = 0.14 + 0.86*sq(sq(0.5+0.5*cos(1.2*layer + 0.40*time - phase - side*2.0)));
        float braid = (0.31 + 0.69*ion) * (0.45 + 0.36*excite + 0.19*open);
        col *= (0.061 + 0.075*e + 0.178*open) * (0.25 + shine) * (0.17 + 1.50*knotLight + 2.3*impulse + 3.55*pulse)
             * (0.87 + 0.45*p.z) * (1.0 - 0.86*build) * braid;
        col *= 1.0 + 0.82*u_kick*u_big*specular*(1.0-0.40*layer);
    }
    else col *= (0.016 + 0.027*e + 0.043*open) * (0.53 + 0.70*current + 1.8*impulse)
          * shine * (0.86+0.48*p.z) * (0.45 + 0.52*rnd.y + 12.0*glint) * (1.0-0.75*build);
    pos = p;
}

// Detached grains spiral out into the space in front of the field.
void wind(int id, out vec3 pos, out float size, out vec3 col){
    vec3 u = hash23(vec2(id, 19)), v = hash23(vec2(id, 31));
    float f = fract(u.x + (0.13+0.22*v.x)*u_clock);
    float a = u.y*TAU + 0.38*u_clock - 2.7*f;
    float r = 0.4 + (1.84+0.4*v.x)*sq(f);
    float z = (v.y-0.5)*r*1.7;
    pos = vec3(r*cos(a),r*sin(a),z);
    vec3 hot, cold, ink;
    poles(hot,cold,ink);
    float e = section(), open = release();
    size = 0.0012 + 0.003*sq(v.z);
    float weight = pow(u.z,6.0);
    col = mix(u.z > 0.8 ? hot : ink,cold,step(0.5,v.x)) * (0.16 + 0.84*weight)
        * (0.046 + 0.088*e + 0.31*open) * (0.34 + sq(sin(a*3.0-5.0*f+u.z*17.0)))
        * smoothstep(0.04,0.28,f)*(1.0-smoothstep(0.75,1.0,f));
}

// Flecks split off each illuminated tip. Look back to the pitch's
// amplitude at launch. Spread first in the plane, then towards the lens.
void eject(int id, out vec3 pos, out float size, out vec3 col){
    vec3 u = hash23(vec2(id, 13)), v = hash23(vec2(id, 87));
    float j = float(id%180)+0.5, band = pitch(j);
    float speed = 1.1 + 0.46*v.x;
    float t = fract(u.x + speed*u_clock);
    float age = clock_age(t/speed) / 4.267;
    float signal = currentAt(band,age);
    float power = voltage(signal);
    float spark = smoothstep(0.015,0.25,signal-specSoft(band,age+0.046,3.0));
    float launch = 0.024 + power*stroke(), h = launch + (0.24 + 0.72*v.z*v.z)*t;
    float alpha = TAU*j/180.0;
    float th = alpha;
    for(int k=0;k<4;k++) th = alpha + twist(th,launch);
    th += t * (0.16 + 0.26*v.z + t*(u.y-0.5));
    float r = u_disc.z*REST/u_disc0 + 0.039 + h;
    pos = vec3(r*sin(th), r*cos(th), t*t*(v.y-0.5)*1.5);
    vec3 a,b,d;
    poles(a,b,d);
    float az = 0.5+0.5*cos(2.0*alpha+0.86*sin(0.39*u_clock));
    col = mix(a,b,smoothstep(0.12,0.90,az));
    float hot = pow(u.z,12.0);
    size = 0.00115 + 0.0014*hot + 0.0006*v.x;
    col *= (0.022+0.73*hot) * (power*0.32 + 2.2*spark + 0.34*power*release())
         * smoothstep(0.0,0.036,t) * sq(1.0-t);
}

// One shell per main drop. The pinpricks leave the coil on the same
// front as hit_rings below, then fan out according to their velocity.
// Soft drops, like everyday kicks, don't have a row in u_hits.
void burst(int id, out vec3 pos, out float size, out vec3 col){
    vec4 hit = u_hits[0];
    float time = hit.x / (mix(0.36, 1.20, hit.z) * max(0.1,hit.w));
    if(time >= 1.0){
        pos = vec3(0.0);
        size = 0.001;
        col = vec3(0.0);
        return;
    }
    vec3 u = hash23(vec2(id, 193)), v = hash23(vec2(id, 151));
    float theta = u.x*TAU;
    float a = theta + 0.31*time + 0.017*sin(22.0*theta + 9.0*u_seed);
    float hot = pow(v.x, 8.0);
    float off = (u.y - 0.5) * (0.054 + 0.69*time) * (0.34 + v.z);
    float d = 1.22 * hit.w * time + off;
    float r = REST + 0.055 + d;
    pos = vec3(r*sin(a), r*cos(a), d*(v.y-0.5)*0.64);
    vec3 A,B,D;
    poles(A,B,D);
    col = mix(mix(A,B,0.5+0.5*cos(2.0*theta+0.86*sin(0.39*u_clock))),C_HOT,0.16*hot);
    col *= hit.y * (0.081+1.21*hot) * (0.68+u.z) * smoothstep(0.0,0.046,time) * sq(1.0-time);
    size = 0.0016+0.0025*hot;
}

void particle(int id, out vec2 p, out float radius, out vec3 light){
    vec3 pos;
    float width;
    if(id < FIELD) field(id, pos, width, light);
    else if(id < WIND) wind(id, pos, width, light);
    else if(id < SPRAY) eject(id, pos, width, light);
    else if(u_hits[0].y > 0.0) burst(id, pos, width, light);
    else {
        p = vec2(0.0);
        radius = 0.0;
        light = vec3(0.0);
        return;
    }
    float scale = u_disc0 / REST;
    float depth = 5.4 / max(5.4 - pos.z, 2.0);
    vec2 q = pos.xy * depth;
    float edge = length(q) - u_disc.z/scale;
    float gap = smoothstep(0.069, 0.239+0.089*section()+0.083*release(), edge);
    if(id < FIELD) gap *= gap;
    else if(id >= WIND) gap = smoothstep(0.008,0.048,edge);
    float focus = abs(pos.z - 0.12);
    float blur = (id < FIELD ? 0.0056 : 0.0090)*focus*focus;
    float disc = sqrt(width*width + blur*blur);
    light *= gap * (width*width/(disc*disc));
    p = u_disc.xy + scale*q;
    radius = gap > 0.0 ? scale * disc * depth : 0.0;
}

#else

vec3 atmosphere(vec2 p, vec2 q, float r, float h, vec3 a, vec3 b, vec3 d){
    float lift = section(), open = release();
    vec2 uv = p * vec2(u_res.y/u_res.x,1.0) * (0.49-0.006*sin(u_time*0.08));
    // Keep the edges of the cover sharp and the coil's backdrop soft.
    // Compress highlights gently so bright areas keep their detail.
    vec3 bg = art_soft(0.5 + uv, 0.60 + 1.60*(1.0-smoothstep(0.4,1.0,r)));
    bg *= art_gain(0.039);
    float lum = max(luma(bg), 1e-4);
    bg *= 0.054 * log(1.0 + 19.0*lum) / lum;
    float k = 1.0-smoothstep(0.29,0.64,length(uv*vec2(0.90,1.0)));
    bg *= (0.12 + 0.88*smoothstep(0.49,1.12,r)) * k * (0.77 + 0.07*lift);
    vec2 dir = q/max(r, 1e-6);
    float l = 0.5+0.5*sin(2.5*dir.y+u_clock*0.28);
    vec3 haze = mix(a,b,l);
    float n = fbm3(vec3(q*2.4,0.062*u_clock));
    float shaft = tnoise(vec3(dir*32.0,0.36*u_clock));
    float g = (0.28 + 0.72*n)*(0.6+0.4*shaft);
    bg += (0.24*C_BG + 0.002*d) + exp(-3.2*h) * haze * g * (0.056 + 0.061*lift + 0.12*open);
    bg += hit_rings((h-0.035)/1.22)*mix(C_HOT,haze,0.53)*0.16;
    return bg;
}

// The near edge of the field. Each frequency lifts a filament from the
// windings. As they turn, the illuminated ends describe the spectrum.
vec3 coil(float th, float r, float R, float px, vec3 a, vec3 b, vec3 d){
    float h = r-R-0.039;
    if(h < -0.016 || h > 0.57) return vec3(0.0);
    float e = section();
    float span = stroke();
    float bend = th-twist(th,h);
    float unit = TAU/180.0;
    float j = floor(bend/unit)+0.5;
    float f = pitch(j);
    float note = specSoft(f,0.0,1.68+u_soft);
    float low = specSoft(f,0.023,2.81+0.55*u_soft);
    float shape = voltage(0.72*note+0.28*low);
    float spark = smoothstep(0.026,0.27,note-low);
    float top = 0.024 + shape*span;
    float height = sat(h/top);
    float x = (bend-j*unit)*r;
    float w = unit*r*(0.056 + 0.14*sq(1.0-height));
    float width = sqrt(w*w+0.36*px*px);
    float tip = gauss(length(vec2(x,h-top))/(0.0033+0.26*px));
    float body = smoothstep(-px,px,h)*(1.0-smoothstep(top-0.003,top+px,h));
    float az = 0.5+0.5*cos(2.0*bend+0.86*sin(0.39*u_clock));
    vec3 ramp = mix(mix(d,a,height),b,smoothstep(0.12,0.90,az));
    float bar = gauss(x/width)*w/width;
    float mirror = gauss((height-0.83)*6.0);
    vec3 c = ramp * body * bar * (0.17 + sq(height)*1.49 + 0.52*mirror + 1.0*spark + 0.22*e);
    c += mix(ramp,C_HOT,0.25) * tip * (0.72 + 2.5*shape+2.4*spark);
    c += ramp * glow(h-top,0.026) * (0.015+0.028*shape);
    c += ramp * glow(h,0.006) * (0.16+0.45*shape+0.63*u_kick*u_big);
    // A faint reflection on the inner side of each strand.
    float crest = h - (0.028 + shape*span*0.80);
    c += ramp * glow(x+0.003,0.0018) * exp(-abs(crest)/0.040) * 0.16;
    return c * (1.0-smoothstep(0.41,0.57,h));
}

vec3 dial(vec2 q, float th, float h, float R, float px, vec3 a, vec3 b){
    float t = progress(), angle = TAU*t;
    vec2 dir = vec2(sin(angle),cos(angle));
    vec2 local = q - dir*(R+0.019);
    float dist = length(local);
    float trail = mod(angle-th,TAU);
    float swept = smoothstep(-px, px, (t-fract(th/TAU))*TAU*R);
    vec3 light = mix(a,b,0.5+0.5*sin(th*3.0+0.61*u_clock));
    float shine = sq(sin(1.5*th+0.29*u_clock));
    vec3 c = light*(0.005+0.027*shine);
    c += light * gauss((h-0.003)/(0.0015+0.44*px)) * (0.21+0.75*shine);
    c += mix(b,a,swept) * (0.13+0.58*swept) * gauss((h-0.019)/(0.0017+0.35*px));
    c += light * gauss((h-0.034)/(0.0012+0.42*px)) * (0.16+0.25*shine);
    float wake = gauss((h-0.019)/0.0037) * exp(-trail*5.8) * smoothstep(0.0,0.024,trail);
    c += a * (wake*(1.40+0.55*cos(93.0*trail-1.7*u_time)) + 0.34*glow(dist,0.019));
    c += mix(a,vec3(1.0),0.55) * 0.65 * gauss(dot(local,dir)/0.022) * gauss(dot(local,vec2(-dir.y,dir.x))/0.0016);
    c += mix(a,vec3(1.0),0.73) * 3.6*gauss(dist/(0.006+px*0.36));
    return c;
}

vec4 scene(vec2 p, vec2 uv){
    float scale = u_disc0 / REST, R = u_disc.z / scale, px = 2.0/(scale*u_res.y);
    vec2 q = (p-u_disc.xy)/scale;
    float r = length(q), h = r-R;
    if(h < -2.0*px){
        if(u_badge_light == 0) return vec4(0.0, 0.0, 0.0, 1.0);
        float gain = 0.99 + (0.046 + 0.31*u_kick*u_big + 0.10*u_high) * smoothstep(0.38,0.92,r/R);
        return vec4(u_badge_light == 2 ? meter(q/R,gain) : vec3(gain,0.0,0.0),1.0);
    }
    float th = r > 1e-6 ? atan(q.x,q.y) : 0.0;
    vec3 a,b,d;
    poles(a,b,d);
    vec3 c = atmosphere(p,q,r,max(0.0,h),a,b,d);
    c += coil(th,r,R,px,a,b,d);
    if(h < 0.044+px){
        vec3 bezel = dial(q,th,h,R,px,a,b);
        c = mix(bezel,c,smoothstep(0.034,0.039,h));
    }
    return vec4(c,1.0);
}
#endif
