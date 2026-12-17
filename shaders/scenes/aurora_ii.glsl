/* meta
{"title": "Aurora II", "family": "nature", "roles": ["pick"], "energy": 2, "mood": [0.40, 0.56],
 "demo_palette": "aurora", "cover": "world", "rings": ["none"],
 "clock": [0.16, 0.36, 0.98], "ring_hold": 4.8, "soft_rise": 0.15,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0},
 "post": {"bloom": 0.71, "threshold": 0.53, "vignette": 0.39, "ca": 0.13, "grain": 0.45,
          "punch": 0.0, "punch_impact": 0.11, "flash": 0.17}}
*/
// Aurora II. Each ray follows a field line towards a common point above
// the lake. The light runs up the line while the whole sheet drifts.
const float SHORE = -0.305;
#define PIX (2.0 / u_res.y)
float sq(float x){ return x*x; }
float bell(float x){ return exp(-x*x); }
float noise1(float x, float y){ return tnoise(vec3(x, y, 5.21)); }
float later(){ return smoothstep(0.32, 0.71, progress()); }
// The foot lights on the downbeat. The whole curtain unfurls more slowly.
float gather(){ return max(u_build, u_impact); }
float openSky(){ return u_drop*(1.0-u_impact); }
float drum(){ return u_kick*(0.18 + 0.82*u_big); }

vec3 tint(vec3 c){
    return c / max(max(c.r,max(c.g,c.b)), 0.015);
}

// Oxygen green at the base, ionized nitrogen along the lower lip and
// red light high up. The recording's palette colours the air in between.
struct Light { vec3 ice; vec3 green; vec3 blue; vec3 red; vec3 snow; };
Light light(){
    vec3 m = tint(C_MID), h = tint(C_HI);
    vec3 green = vec3(0.022,1.0,0.26) * (0.72+0.55*h);
    vec3 blue = mix(vec3(0.018,0.26,1.0),m*m,0.38);
    vec3 red = mix(vec3(0.77,0.026,0.73),tint(C_HOT)*vec3(1.0,0.21,1.0),0.32);
    return Light(vec3(0.47,1.0,0.87)*(0.66+0.52*h),green,blue,red,
                 mix(vec3(0.36,0.64,1.0),h,0.37));
}

// One camera for every layer, including the reflected view. The shore
// sets the pitch of the lens. Project all plumb lines towards the same
// vanishing point, well above the frame. The seed mirrors the score.
const float FOCAL = 1.88;
const float CONVERGENCE = -SHORE/(FOCAL*FOCAL+SHORE*SHORE);
float fieldAngle(vec2 p){
    float scale = 1.0-CONVERGENCE*(p.y-SHORE);
    return (u_seed<0.5 ? 1.0 : -1.0)*p.x/scale;
}

// A low hem is further away. Compress its rays and the distance they
// climb in a second together, with some latitude for folds at either end.
float depthScale(float h){ return clamp(0.35+h,0.56,1.38); }
const float RISE_TIME = 0.28;  // fraction of the 4.267 s spectrum history per unit

// Rebuilding the mipmaps of the scrolling spectrum groups different
// notes together on every frame. Read the full-rate rows and move the
// filter with the note instead. The shutter offset is positive later in
// the frame, when light at this height was launched more recently.
float shutterOffset(){
    return u_time-round(u_time/u_dt)*u_dt;
}

// Rotate the sample offsets to avoid stripes in either pitch or time.
float ringSamples(vec2 p, vec2 d, vec2 scale){
    vec2 a = scale*d, b = scale*vec2(-d.y,d.x);
    return textureLod(u_spec,p+a,0.0).r + textureLod(u_spec,p-a,0.0).r
         + textureLod(u_spec,p+b,0.0).r + textureLod(u_spec,p-b,0.0).r;
}

vec2 shaftUV(float freq, float age, vec2 size){
    // Each audio tick advances the texture exactly one row. Sample at
    // texel centres and let the texture clamp at the newest available note.
    float row = age*size.y - 60.0*shutterOffset();
    return (vec2(freq*(size.x-1.0),row)+0.5)/size;
}

float shaftLight(float freq, float age, float sigma){
    vec2 size = vec2(textureSize(u_spec,0));
    vec2 p = shaftUV(freq,age,size);
    return 0.22*textureLod(u_spec,p,0.0).r
         + 0.14*ringSamples(p,vec2(0.53,1.18),sigma/size)
         + 0.055*ringSamples(p,vec2(2.06,0.86),sigma/size);
}

// The dimmer tail needs fewer samples, still at full time resolution.
float shaftTail(float freq, float age, float sigma){
    vec2 size = vec2(textureSize(u_spec,0));
    vec2 p = shaftUV(freq,age,size);
    return 0.28*textureLod(u_spec,p,0.0).r
         + 0.18*ringSamples(p,vec2(0.68,1.44),sigma/size);
}

// Let struck rays dim from their roots as the pulse rises. Without this
// lingering light short notes break up into little horizontal dashes.
float afterglow(float freq, float age, float recent){
    float sustain = max(recent, shaftTail(freq,age+0.026,2.95));
    float fade = max(0.77*shaftTail(freq,age+0.078,3.66),
                     0.54*shaftTail(freq,age+0.116,4.2));
    return max(0.94*sustain,fade);
}

// Invert a cubic with vertical tangents in projection at both turns.
float unbend(float x){ return 0.5 + sin(asin(clamp(2.0*x-1.0,-1.0,1.0))/3.0); }

// A pitch belongs to the material coordinate s. At the base use the
// current attack, higher up sample the sound that left the base earlier.
vec3 rayLight(float s, float y, float fold, float k, float blur, float period, Light L){
    float t = u_clock, ph = 11.3*u_seed + 7.1*k;
    float charge = u_energy, lift = openSky(), wind = gather();
    float v = s + 0.106*sin(2.3*s+ph+0.13*t) + 0.052*sin(4.7*s-0.11*t);
    float rise = 0.5 + 0.5*sin(1.86*v-0.53+1.09*sin(ph+0.124*t)+1.57*k);
    float lobe = 0.5 + 0.5*sin(5.1*v+1.7*ph+0.19*t);
    float ripple = noise1(6.0*v+ph,0.14*t+k) - 0.5;
    float hem = 0.040 + 0.56*rise + 0.235*lobe + 0.24*ripple
              + 0.069*(noise1(16.0*s,0.17*t+ph)-0.5) + 0.024*(noise1(39.0*s,ph+0.145*t)-0.5);
    // Turns facing the viewer dive in depth. The back of each fold
    // emerges above the near side, glowing through the intervening air.
    hem += 0.151*sin(TAU*s/period+0.31*sin(t*0.145+ph));
    float distance = k==1.0 ? 0.46 : 1.31;
    float h = 0.082 + distance*(0.244 + hem*0.94)*(0.70+0.14*charge+0.14*lift-0.24*wind);
    float dy = y-h;
    float foot = max(dy,0.0);
    float width = 0.015 + 0.025*h + 0.055*fold + blur;
    if(dy < -0.46) return vec3(0.0);

    float freq = abs(fract(0.32*s+0.20*k+0.708)-0.5)*1.82 + 0.026;
    float climb = foot/depthScale(h);
    float age = climb*RISE_TIME+0.009*k;
    float fresh = shaftLight(freq,age,2.4);
    float body = shaftLight(freq,age+0.042,4.25);
    float note = sat((max(fresh,afterglow(freq,age,body))-0.123)/(0.52+0.31*charge));
    float onset = sat(2.8*(fresh-body));
    float base = smoothstep(0.10,0.83,noise1(2.27*s+ph-0.19*t,1.43*k+0.093*t));
    float fine = s + 0.052*noise1(5.0*v-t*0.18,0.16*t) + 0.011*noise1(15.0*s,0.087*t);
    float strands = (0.14+2.26*sq(noise1(15.0*fine-0.26*t,ph+0.28*t))) *
                    (0.30+1.40*noise1(55.0*fine+0.21*t,ph-0.23*t));
    strands *= 1.0 + (0.84+0.45*u_high)*(noise1(165.0*fine,0.34*t+ph)-0.5)
                     * (1.0-smoothstep(0.002,0.01,PIX+blur+0.006*fold));
    strands = mix(strands,1.0,0.67*smoothstep(0.0,0.048,blur));
    float tall = distance*(0.065+(0.11+0.096*base)*sq(note)+0.085*onset+0.048*lift);
    float f = foot / (tall+0.012);
    float ray = exp(-f) * smoothstep(-1.7*width,0.030,dy);
    float core = bell((dy-0.020)/(width*1.14));
    float air = exp(-abs(dy)*8.6) * smoothstep(-0.46,-0.23,dy);
    float shade = sat(0.085+0.78*noise1(1.15*s+0.065*t,ph)+0.21*later()-0.09*rise+0.155*k);
    vec3 hue = mix(L.green,L.blue,shade*shade);
    vec3 high = mix(hue, L.red, smoothstep(0.35,2.05,f)*(0.83+0.15*later()));
    float strength = (0.24+0.65*sq(base)+0.12*fold) * (0.46+0.60*note+0.58*onset)
                   * (0.34+0.056*charge+0.091*lift-0.18*wind);
    float beat = drum()*bell((s+0.42)*1.83);
    float edge = bell((dy+0.008)/(width*0.46));
    vec3 col = high * ray * (0.118+0.88*strands) * (0.30+0.88*sq(note)+0.9*onset);
    col += hue * (0.23*core + 0.25*air) + L.ice * core*(0.018+0.76*beat+0.18*onset);
    col += L.red * edge * (0.069+0.25*onset+0.28*u_hit);
    float front = max(u_hits[0].x+shutterOffset(),0.0)*2.2;
    float wave = bell((abs(s)+2.0*climb-front)/(0.135+front*0.075));
    col += L.ice * (core+ray*strands) * wave * 1.58 * (1.0-smoothstep(2.1,3.0,front));
    return col * strength * (1.0+0.15*fold);
}

// In plan view the sheet winds back on itself. Along a sightline we
// can see the front, the back and the inside of a fold at once. Split
// the curve at its turns and solve the three spans analytically.
vec3 sheet(vec2 q, float k, float blur, Light L){
    float t = u_clock, y = q.y-SHORE, ph = 6.28*u_seed+4.1*k;
    float x = (k==1.0 ? -1.0 : 1.0)*fieldAngle(q);
    float period = (1.39+0.55*u_seed)*(k==1.0 ? 0.69 : 0.86);
    x += 0.40*sin(0.114*t+ph) - 0.18*cos(0.13*t) + 0.52*k;
    x += 0.072*sin(x*2.3+ph+0.17*t)+0.021*sin(x*6.1-0.18*t);
    x += 0.043*noise1(2.9*x+0.027*t,1.10+ph)+0.040*sin(x*2.7+1.5+ph);
    float a = x/period, id = floor(a+0.5), d = a-id;
    float b = 0.115 + 0.076*sin(3.7*id+0.2*t+ph);
    float adj = d<0.0 ? -1.0 : 1.0;
    float b2 = 0.115 + 0.076*sin(3.7*(id+adj)+0.2*t+ph);
    float v = (abs(d)+b)/(1.0+b+b2);
    float s = (id+adj*(0.13+0.74*unbend(v)))*period;
    vec3 c = rayLight(s,y,bell((abs(d)+b)*10.0),k,blur,period,L);
    float feather = min(b, (0.083+blur)/period+PIX);
    float left = b-abs(d);
    if(left > -feather){
        float rounded = left >= feather ? left : sq(left+feather)/(4.0*feather);
        float back = unbend(0.5+adj*0.5*(1.0-rounded/b));
        float fac = smoothstep(-feather,feather,left);
        float fold = bell(left*10.0);
        float b3 = 0.115 + 0.076*sin(3.7*(id-adj)+0.2*t+ph);
        float opposite = unbend(rounded/(1.0+b+b3));
        c += fac*rayLight((id-adj*(0.13+0.74*opposite))*period,y,fold,k,blur,period,L);
        c += fac*rayLight((id+0.13-0.26*back)*period,y,fold,k,blur,period,L);
    }
    return c;
}

// Sample a treble attack at launch. Once a meteor is in flight, a
// quieter passage cannot shorten its tail or change its path.
float meteors(vec2 q){
    float light = 0.0;
    for(int k=0;k<2;k++){
        float beat = u_time/1.67+float(k)*0.53;
        vec3 r = hash23(vec2(floor(beat),39.0*float(k)+floor(81.0*u_seed)));
        float elapsed = fract(beat)*1.67;
        float age = elapsed/4.267;
        float pitch = 0.68+0.24*r.x;
        float treble = specSoft(pitch,age,2.0);
        float flash = smoothstep(0.64,0.87,treble)*smoothstep(0.018,0.17,treble-specSoft(pitch,age+0.026,2.1));
        float duration = 0.64+r.z*0.33;
        if(elapsed>duration||flash<0.001) continue;
        float life = elapsed/duration;
        vec2 origin = vec2((r.y-0.5)*3.1,0.65+0.33*r.x);
        vec2 dir = normalize(vec2((r.y<0.5 ? 1.0:-1.0),-0.28-0.39*r.z));
        vec2 d = origin+dir*life*(0.67+0.59*r.y)-q;
        float along = dot(d,dir);
        float w = sqrt(sq(0.0017)+0.28*sq(PIX));
        float tail = exp(-max(along,0.0)*14.0)*smoothstep(-w,w,along);
        float beam = tail*bell(dot(d,vec2(dir.y,-dir.x))/w)*(0.0017/w);
        light += (beam+1.6*bell(length(d)/(1.65*w)))*flash*sq(sin(PI*life));
    }
    return light;
}

// A crescent tracks playback across the range. Its earthshine can be
// seen through faint curtains. Even the lake sees the same lunar phase.
vec2 moonPosition(){
    float a = PI*progress();
    return vec2(-1.594*cos(a),0.27+0.49*sin(a));
}
// Small, fixed stars. Broaden subpixel centres at preview size while
// preserving their light. The dust lanes reveal fainter stars.
vec3 pinStars(vec2 q,float cluster,Light L){
    vec2 cell = q*68.0;
    vec3 h = hash23(floor(cell));
    float r = 0.00077+0.00060*h.x;
    float variance = sq(r)+0.32*sq(PIX);
    vec2 pos = (fract(cell)-0.255-0.49*h.xy)/68.0;
    float d = dot(pos,pos);
    float light = exp(-d/variance)*sq(r)/variance;
    float power = sq(sq(h.z))*(0.042+0.62*cluster)*(1.0-smoothstep(0.003,0.009,PIX));
    return mix(L.snow,vec3(1.0,0.82,0.64),sq(h.y)*0.74)*light*power;
}

vec3 starlight(vec2 q,float blur,Light L){
    vec2 u = q-vec2(0.0,0.72);
    vec3 c = vec3(0.0);
    if(blur==0.0){
        vec2 dust = rot(0.51)*u + vec2(5.8*u_seed,0.014);
        float gal = fbm(4.2*dust);
        float lanes = fbm(dust*vec2(11.1,16.0)+2.5*gal);
        float clumps = fbm(dust*vec2(42.3,73.0)+3.8*lanes);
        float height = dust.y+0.21*(gal-0.5)+0.047*(lanes-0.5);
        float plane = bell(height/0.168);
        float rift = bell((height+0.02+0.086*(lanes-0.5))/0.052);
        float bank = sq(gal+0.18)*sq(lanes+0.32)*plane;
        float gas = bank*(0.19+3.5*sq(clumps))*(1.0-0.82*rift);
        c += (0.018*L.blue+0.041*L.red+0.032*L.snow)*gas;
        c += pinStars(q+u_seed,gas,L);
        vec2 s = q+vec2(17.12*u_seed,0.0);
        float dusts = stars(s*1.9,31.0);
        float shine = 0.53*stars(s,13.0)+0.12*stars(s+8.0,33.0);
        c += L.snow*((0.015+0.088*bank)*dusts+shine*(1.0+0.3*u_hit)+meteors(q));
    }
    vec2 m = q-moonPosition();
    float r = length(m);
    if(r<0.54){
        float px = (0.82*PIX+blur*0.28);
        float disc = 1.0-smoothstep(0.042-px,0.042+px,r);
        float sun = smoothstep(0.044-px,0.044+px,length(m-vec2(0.016,0.011)));
        float rim = bell((r-0.042)/0.0024);
        vec2 uv = m/0.042;
        vec3 normal = vec3(uv,sqrt(max(0.0,1.0-dot(uv,uv))));
        float mare = fbm3(normal*4.8+vec3(33.0,5.4,7.1));
        float albedo = mix(0.40,1.15,smoothstep(0.20,0.69,mare));
        vec3 silver = mix(L.snow,vec3(1.0,0.925,0.81),0.80)*(blur>0.0 ? 0.54 : 1.0);
        c = mix(c,(L.snow*0.018+silver*(2.92*sun+0.021*rim))*albedo,disc);
        c += silver*(0.22*glow(length(m+vec2(0.018,0.015)),0.025)+0.018*glow(r,0.125))
            * (1.0-smoothstep(0.3,0.54,r));
    }
    return c;
}

float pitch(float x){ return abs(fract(0.251*x+0.713)-0.5)*1.83+0.025; }

// Slice the sky perpendicular to the field lines. A current wraps
// the sheet around a moving eddy. Integrate every crossing, including
// the almost edge-on folds that concentrate the light into pillars.
vec3 vortex(vec2 p,float blur,Light L){
    float t = u_clock, ph = u_seed*TAU;
    float energy = u_energy, lift = openSky(), wind = gather();
    float y = p.y-SHORE;
    float x = fieldAngle(p);
    float span = 0.69+0.16*energy+0.21*lift-0.23*wind;
    float center = 0.62*sin(t*0.086+0.94*ph-0.92)+0.23*sin(t*0.13);
    float level = 0.14+span*(0.645+0.109*sin(ph+t*0.148));
    float twist = 3.07+0.81*sin(0.185*t+ph)+0.38*lift;
    float shear = 1.68+0.95*sin(0.14*t-ph);
    vec2 shoulder = vec2(-1.18+0.32*sin(0.103*t+ph), 0.18*cos(0.077*t));
    float freq = pitch(x);
    float note = specSoft(freq,0.0,1.93);
    float sustain = specSoft(freq,0.055,3.1);
    float start = sat(3.85*(note-sustain));
    float hot = sat((max(note,0.93*sustain)-0.15)/(0.52+0.28*energy));
    float filament = x+0.092*noise1(3.4*x+0.13*t,0.082*t+ph)+0.026*noise1(12.0*x+ph,0.103*t);
    float ray = (0.34+1.81*sq(noise1(12.4*filament-0.38*t,ph+0.14*t)))*
                (0.50+1.19*noise1(39.3*filament+0.16*t,ph-0.22*t));
    ray *= 1.0+(0.94+0.29*u_high)*(noise1(140.0*filament-0.41*t,0.2*t)-0.5)
              *(1.0-smoothstep(0.002,0.011,PIX));
    // Fine line groups share the same field direction and musical clock.
    float resolved = 1.0-smoothstep(0.0018,0.008,PIX+blur);
    float fold = noise1(92.0*filament+0.18*t,ph+0.13*t);
    float comb = noise1(178.0*filament-0.16*t,0.082*t+ph);
    float threads = sq(fold)*sq(comb);
    ray *= 1.0+resolved*(1.38*threads-0.143);
    ray = mix(ray,0.66,0.69*smoothstep(0.0,0.036,blur));
    vec3 sum = vec3(0.0);
    const float stepH = 0.014;
    for(int i=0; i<106; ++i){
        float h = 0.09+stepH*float(i);
        float dy = y-h;
        if(dy < -0.18) break;
        vec2 v = vec2(x-center,(h-level)/span);
        float radius = dot(v,v);
        vec2 w = rot(twist*exp(-4.12*radius))*v;
        vec2 j = w-shoulder;
        w = rot(-shear*exp(-6.82*dot(j,j)))*j+shoulder;
        float u = w.x+center;
        float a = u+0.088*sin(5.3*u+0.19*t+ph)+0.07*sin(2.4*u-0.136*t);
        float line = w.y-0.265*sin(2.72*a+0.14*t+ph)
                    -0.123*sin(5.4*a+1.2*ph-0.157*t)
                    -0.235*(tnoise(vec3(4.5*u,3.1*w.y,0.11*t+ph))-0.5);
        if(abs(line)>0.27) continue;
        line -= 0.103*(tnoise(vec3(12.0*u-t*0.119,7.0*w.y,0.21*t+ph))-0.5);
        float width = 0.041+0.025*exp(-4.0*radius)+blur;
        line -= 0.023*(tnoise(vec3(36.0*u+0.13*t,14.0*w.y,0.29*t+ph))-0.5);
        float offset = abs(line)/width;
        if(offset>=2.8) continue;
        float mass = bell(offset)*(1.0-smoothstep(2.4,2.8,offset))
                   * (stepH*0.564/(span*width)) * smoothstep(0.09,0.22,h);
        float height = max(0.0,dy);
        // The tips still carry the previous note when the next one
        // hits the base. A little afterglow softens fast drum rolls.
        float climb = height/depthScale(h);
        float age = RISE_TIME*climb;
        float old = shaftLight(freq,age,2.88);
        float trail = shaftLight(freq,age+0.055,4.85);
        float attack = sat(2.7*(old-trail));
        float played = sat((max(old,afterglow(freq,age,trail))-0.10)/(0.58+energy*0.27));
        float body = 0.28+0.96*noise1(1.59*u-0.16*t,ph+0.07*t);
        float fall = climb/(0.084+0.205*sq(played)+0.065*attack+0.059*lift);
        float rise = smoothstep(-0.058,0.036,dy)*exp(-fall);
        float charge = 0.21+0.74*sq(played)+0.61*attack;
        vec3 lamp = mix(L.green,L.blue,0.01+0.52*noise1(1.39*u,0.11*t+ph)+0.17*later());
        vec3 high = mix(lamp,L.red,smoothstep(0.25,2.03,fall)*(0.82+0.15*later()));
        float glow = bell((dy-0.014)/0.058);
        vec3 c = lamp*(0.27*glow+0.21*exp(-abs(dy)*7.0)*smoothstep(-0.18,-0.105,dy));
        c += high*rise*(0.17+1.34*ray)*charge;
        c += L.red*bell((dy+0.022)/0.021)*(0.17+0.27*start);
        c += resolved*threads*rise*(0.28+0.68*attack)*mix(lamp,L.ice,0.45);
        float front = 2.24*max(u_hits[0].x+shutterOffset(),0.0);
        float flash = bell((abs(x-center)+climb*2.0-front)/(0.114+0.098*front))*(1.0-smoothstep(2.4,3.2,front));
        c += L.ice*(glow*(0.25*start+0.69*drum()*bell(x*1.44))+1.4*flash*(glow+ray*rise));
        sum += c*mass*body*(1.0+0.26*attack);
    }
    return sum*(0.59+0.43*hot+0.08*start)*(0.54+0.093*energy+0.24*lift-0.26*wind);
}

vec3 sky(vec2 q,float blur,Light L){
    float y = q.y-SHORE;
    vec3 night = vec3(0.001,0.002,0.011)+0.016*C_LOW;
    vec3 c = night + L.blue*0.097*exp(-3.9*y);
    vec2 p = q - vec2(0.0,0.33);
    float size = mix(1.55,0.73,u_cover_fit);
    vec2 g = p/(2.0*size);
    float vign = 1.0-smoothstep(0.20,0.50,length(g));
    vec3 artLight = art_soft(g+0.5,1.8+blur*36.0)*art_gain(0.009);
    // Hold back brightly coloured paper without dimming a dark cover.
    float pale = smoothstep(0.105,0.38,art_mean());
    artLight = mix(artLight, (0.62*L.snow+0.14)*luma(artLight),0.55*pale);
    c += art_cap(artLight,mix(0.037,0.016,pale))*vign;
    c += starlight(q,blur,L) * smoothstep(0.1,0.58,y);
    vec3 northern = vortex(q,blur,L) + 0.57*sheet(q,1.0,blur,L);
    if(u_drop>0.001) northern += sheet(q,2.0,blur,L)*u_drop*0.62;
    return c+northern;
}

// Rock spurs viewed across the water. Trace the ridges in depth, then
// use the same relief at a finer scale to decide where snow can hold.
float crags(vec2 p, int octaves){
    float a = 0.087, r = 0.0;
    for(int i=0; i<octaves; ++i){
        float n = 1.0-abs(2.0*tnoise(vec3(p,13.0))-1.0);
        r += a*(n-0.50);
        p = mat2(1.64,1.22,-1.22,1.64)*p+9.78;
        a *= 0.49;
    }
    return r;
}
float relief(float x,float z,float mass,float axis,int octaves){
    vec2 p = vec2(x, z);
    p.x += (tnoise(vec3(x*3.3, z*3.9,12.4))-0.5)*0.065;
    return mass-0.97*abs(z-axis) + crags(vec2(4.8,4.2)*p,octaves);
}
float ridgeHeight(float x){
    float side = sign(x);
    float a = abs(x);
    float key = 18.2*u_seed+side*3.65;
    float peak = 1.08+0.22*sin(key);
    float h = max(0.505+0.081*cos(key*7.0)-abs(a-peak)*0.91,
                  0.32+0.052*cos(key*4.0)-abs(a-peak+0.49)*0.89);
    h = max(h,0.55-0.74*abs(a-1.79+0.12*sin(key*3.0)));
    return max(0.088+0.185*a,h);
}

vec3 polarLight(float x,Light L){
    // Diffuse light comes from a wider patch of sky than a reflected
    // ray on the water. Average over pitch and time, not across peaks.
    float angle = fieldAngle(vec2(x,0.34));
    float lit = specSoft(pitch(angle),0.052,4.08);
    float region = noise1(1.59*angle-0.16*u_clock,TAU*u_seed+0.07*u_clock);
    float cool = noise1(1.39*angle,0.11*u_clock+TAU*u_seed);
    vec3 curtain = mix(L.green,L.blue,0.01+0.52*cool+0.17*later());
    float light = sq(lit)*(0.29+0.93*region)*(0.64+0.34*u_drop);
    return curtain*light;
}

vec3 rangeLight(vec2 p,vec3 c,float glowSky,vec3 polar,Light L){
    float y = p.y-SHORE, a = abs(p.x);
    float x = p.x+38.0*u_seed;
    vec3 haze = mix(L.snow,L.blue,0.58) * (0.42+0.69*glowSky) + 0.18*polar;
    float far = 0.155+0.13*a + 0.69*crags(vec2(x*6.7,17.3),6);
    if(y<far+PIX){
        // Narrow gullies fan out below the crest and dissolve into haze.
        float depth = max(0.0,far-y);
        float grain = fbm3(vec3(89.0*x,72.0*y,14.1));
        float rib = x+0.41*depth*sin(23.0*x)+0.023*(grain-0.5);
        vec2 facet = vec2(rib*6.7,17.3+depth*3.2);
        float aspect = crags(facet+vec2(0.06,0.0),4)-crags(facet-vec2(0.06,0.0),4);
        float face = smoothstep(-0.028,0.034,aspect);
        float snow = smoothstep(0.34,0.76,grain*0.72+0.40*face);
        vec3 distant = haze*(0.064+0.088*exp(-8.0*y));
        distant += (L.snow*0.045+polar*0.059)*snow*exp(-depth*24.0);
        c = mix(c,distant,1.0-smoothstep(-PIX,PIX,y-far));
    }
    float mass = ridgeHeight(p.x) + 0.061*(noise1(x*8.4,24.1)-0.5);
    float axis = 0.73+0.115*(noise1(x*3.5,12.0)-0.5);
    if(y>mass+0.14) return c;
    float z = axis-max(mass+0.14-y,0.0);
    float last = z;
    bool found = false;
    for(int i=0;i<48;i++){
        float dz = y-relief(x,z,mass,axis,5);
        if(dz<=0.0){found=true;break;}
        last = z;
        z += clamp(dz*0.41,0.005,0.034);
        if(z>axis+0.125) break;
    }
    if(!found) return c;
    for(int i=0;i<4;i++){
        float mid = 0.5*(last+z);
        if(relief(x,mid,mass,axis,5)>y) z = mid;
        else last = mid;
    }
    float e = max(0.0013,0.64*PIX);
    float h = relief(x,z,mass,axis,7);
    float run = (ridgeHeight(p.x+0.012)-ridgeHeight(p.x-0.012))/0.024;
    float hx = relief(x+e,z,mass+e*run,axis,7);
    float hz = relief(x,z+e,mass,axis,7);
    vec3 n = normalize(vec3(h-hx,e,h-hz));
    vec3 sun = normalize(vec3(-0.79+0.23*moonPosition().x,0.68,0.04));
    vec3 block = normalize(vec3(-run + (crags(vec2(x*4.8,z*4.2),3)-crags(vec2((x+0.018)*4.8,z*4.2),3))/0.018,1.0,-0.97));
    float direct = max(0.0,dot(mix(block,n,0.34),sun));
    float strata = fbm3(vec3(x*71.0,z*39.0,y*97.0));
    float snow = smoothstep(0.36,0.81,n.y+0.38*y+0.54*(strata-0.5))
                *smoothstep(0.08,0.39,y+0.12*(strata-0.5));
    vec3 rock = L.snow*(0.014+0.047*direct)*(0.35+0.9*strata);
    vec3 cap = L.snow*(0.032+0.21*direct*direct)*(0.5+0.92*strata);
    float high = smoothstep(0.0,0.43,y);
    vec3 mountain = mix(rock,cap,snow)*(0.40+0.49*glowSky)*(0.38+0.62*high);
    // A wind-scoured lip and broken seams of snow in the rock.
    float seam = noise1(117.0*x+36.0*z+12.0*strata,41.0*z+21.0*y);
    float ledge = smoothstep(0.42,0.79,seam+0.25*strata-0.09);
    float skyView = (1.0-smoothstep(0.0,0.086,abs(axis-z)))
                  * (0.23+0.77*smoothstep(0.26,0.75,n.y+0.35*direct));
    mountain += polar*(0.012+0.14*snow)*high*(0.25+0.75*direct);
    mountain += (0.062*L.snow+0.176*polar)*skyView*(0.36+0.64*ledge)*high;
    mountain += (0.063*L.snow+0.106*polar)*snow*ledge*(0.25+direct)*high;
    return mountain + haze*(0.005+0.067*exp(-8.0*y)+0.012*z);
}

// Young firs on the two ridges. Sample adjacent cells so boughs can
// overlap and the gaps between stands stay irregular.
float firs(float x,float stepX,float size){
    float s = x/stepX, a = floor(s), top = 0.0;
    for(int i=-1; i<=1; ++i){
        float j = a+float(i);
        vec3 r = hash23(vec2(j,310.0*size));
        float d = abs(s-j-0.15-0.7*r.x);
        float needle = 0.83+0.17*noise1(s*11.3,4.0*j);
        float h = (1.0-d/(0.41+r.y*0.48))*needle*(0.32+0.68*r.z);
        top = max(top,h);
    }
    return top*size;
}

float edge(float e,float px){ return 1.0-smoothstep(-px,px,e); }
// From closer in, trace each drooping bough. The height down a fir
// selects a whorl, distance from the trunk bends its tip down.
vec2 spruce(vec2 p,float r,float footprint){
    float k = 1.0-p.y;
    if(k<0.0||k>1.08||abs(p.x)>0.256) return vec2(0.0);
    float x = abs(p.x+0.011*k*sin(6.2*k+r)), aa = clamp(0.77*footprint,0.002,0.085);
    float side = p.x<0.0 ? 0.0:7.3;
    float d = k-x*(0.35+0.16*sin(k*9.7+r+side)+0.22*noise1(6.6*k+r,side));
    float tier = d*(13.0+3.5*fract(r*16.0));
    tier += 0.084*sin(123.0*x+2.7*r+side)+0.16*(noise1(52.0*x+r,47.0*d)-0.5);
    float limb = fract(tier)-0.5;
    float b = hash11(floor(tier)+floor(21.0*r)+42.0*side);
    float width = (0.005+0.204*max(0.0,d))*(0.52+0.56*b);
    float leaves = noise1(112.0*x+31.3*r,93.0*p.y+side);
    float fringe = noise1(294.0*x+18.6*r,239.0*p.y);
    float twigs = 0.80+0.34*leaves+0.18*fringe-0.70*abs(limb-0.046);
    float trunk = (0.001+0.008*k)-x;
    float needles = width*twigs-x;
    float cover = smoothstep(-aa,aa,max(trunk,needles));
    // The top of a bough catches light. Its underside shelters the trunk.
    float powder = bell((limb+0.24+0.44*(leaves-0.5)+0.16*(fringe-0.5))/0.166);
    float exposed = smoothstep(0.13,0.92,x/max(width,0.003));
    float frost = powder*(0.06+exposed)*(0.25+0.55*leaves+0.80*fringe)*smoothstep(0.03,0.24,k);
    return vec2(cover,cover*frost);
}

float cabinX(){ return (u_seed<0.6?1.0:-1.0)*(0.69+0.14*sin(27.1*u_seed)); }

vec2 islandTrees(vec2 q){
    float j = floor(q.x*26.0);
    vec2 cover = vec2(0.0);
    for(int k=-1; k<=1; ++k){
        float id = j+float(k);
        vec3 h = hash23(vec2(id,31.0+floor(17.0*u_seed)));
        float x = (id+0.5+0.55*(h.x-0.5))/26.0;
        float d = x-cabinX();
        float height = (0.054+0.111*h.z)*smoothstep(0.075,0.125,abs(d))
                     * (1.0-smoothstep(0.185,0.405,abs(d)));
        if(height>0.005){
            vec2 v = q-vec2(x,SHORE+max(0.0,0.018-0.16*d*d));
            vec2 tree = spruce(v/height,17.0*h.y,PIX/height);
            cover = cover*(1.0-tree.x)+tree;
        }
    }
    return cover;
}

vec3 forest(vec3 c,vec2 p,float power,vec3 polar,Light L){
    float x = p.x+37.0*u_seed, y = p.y-SHORE;
    if(y>0.37) return c;
    float m = 0.033+0.077*sq(p.x)+0.10*(fbm(vec2(1.5*x,24.5))-0.4);
    float a = m+firs(x,0.005,0.023);
    vec3 dusk = L.snow*(0.42+0.58*power)+0.32*polar;
    // Patches of light on the canopy follow the slope and break up at
    // the scale of individual crowns. Haze collects below each ridge.
    float grove = noise1(22.0*x,19.0*(y-m));
    float tip = noise1(180.0*x,86.0*y);
    float tuft = (0.21+0.79*tip)*(0.34+0.66*grove);
    vec3 distant = L.snow*(0.008+0.022*power*exp(-y*6.4));
    distant += dusk*tuft*0.042*exp(-max(0.0,a-y)*23.0);
    c = mix(c,distant,edge(y-a,PIX));
    float hill = 0.014+0.047*sq(p.x)
               + 0.06*(fbm(vec2(2.3*x+3.6,17.2))-0.4);
    float clump = noise1(7.2*x,5.3);
    float b = hill+firs(x+7.3,0.0074,0.034)*(0.38+clump+0.27*grove);
    b += 0.008*(noise1(288.0*x,247.0*y)-0.5);
    float wind = 0.028*u_time;
    float mist = fbm3(vec3(x*2.4-wind,33.0*y,0.026*u_time));
    float hollow = bell((y-0.057-0.027*(mist-0.5))/0.061);
    c += dusk*(0.036+0.134*mist)*hollow;
    float needles = noise1(177.0*x+0.012*tip,43.0*y);
    vec3 tree = L.snow*(0.0035+0.009*power*exp(-18.0*y));
    tree += dusk*(0.005+0.039*sq(needles))*grove*bell((b-y)/0.027);
    c = mix(c,tree,edge(y-b,PIX));
    // Thin streamers cross in front of the lower trees and behind the island.
    float drift = noise1(5.0*x-1.36*wind,45.0*y+mist);
    float veil = bell((y-0.018-0.024*(mist-0.55))/(0.009+0.021*drift));
    c += L.blue*(0.021+0.017*power)*sq(mist+0.3)*exp(-23.0*y);
    c += dusk*0.073*sq(drift)*mist*veil;
    return c;
}

const vec3 LAMP = vec3(1.0,0.38,0.082);
const float DOCK_END = 0.456;

// The gable, side wall and eaves are in the same projection in the
// lake. A lamp in the loft and two windows look out over the cove.
vec3 cabin(vec3 c,vec2 q,float power,Light L){
    float unit = 0.076, aa = PIX/unit;
    vec2 p = (q-vec2(cabinX(),SHORE+0.027))/unit;
    if(max(abs(p.x),abs(p.y))>3.0) return c;
    float loftWind = max(0.0,p.y-1.035);
    float smoke = p.x-0.35+0.38*loftWind
                + (0.15*sin(4.0*p.y-u_time*1.06)+0.11*sin(p.y*6.6+u_time*0.89))*smoothstep(0.0,0.67,loftWind);
    float trail = bell(smoke/(0.066+0.16*max(p.y-0.87,0.0))) * smoothstep(0.98,1.21,p.y)
                * (1.0-smoothstep(1.03,2.55,p.y));
    float vapor = fbm3(vec3(5.0*p.x,4.2*p.y-0.74*u_time,0.28*u_time));
    c += mix(L.snow,LAMP,0.21*exp(-2.8*loftWind))*0.094*trail*vapor;
    float ridge = max(abs(p.x+0.24)-0.51,max(-p.y,p.y-0.84+1.02*abs(p.x+0.24)));
    float wing = max(abs(p.x-0.50)-0.25,max(-p.y,p.y-0.39));
    float wood = 0.74+0.26*sin(82.0*p.y)*smoothstep(0.0,0.042,0.06-aa);
    float chimney = max(abs(p.x-0.35)-0.043,max(0.62-p.y,p.y-1.045));
    chimney = min(chimney,max(abs(p.x-0.35)-0.072,abs(p.y-1.035)-0.021));
    c = mix(c,L.snow*0.004,edge(chimney,aa));
    c = mix(c,(L.snow*0.006+LAMP*0.008)*wood,edge(min(ridge,wing),aa));
    float roof = max(abs(p.y-0.645)-0.24,abs(p.x+0.24-(0.885-p.y)/1.02-0.298)-0.299);
    float trim = max(abs(p.y-0.613)-0.297,abs(p.y-0.87+abs(p.x+0.24)*1.02)-0.041);
    float snow = 0.56+0.44*noise1(p.x*9.7,5.51*p.y);
    c = mix(c,L.snow*(0.113+0.10*power)*snow,edge(roof,aa));
    c = mix(c,L.snow*0.013,edge(trim,aa));
    float eave = max(abs(p.y-0.654)-0.288,abs(p.y-0.918+abs(p.x+0.24)*1.02)-0.028*snow);
    c = mix(c,L.snow*(0.14+0.15*power),edge(eave,aa));
    float beam = max(abs(abs(p.x+0.24)-0.46)-0.022,abs(p.y-0.19)-0.205);
    c = mix(c,L.snow*0.002,edge(beam,aa));
    vec2 w = p-vec2(-0.24,0.26);
    vec2 v = p-vec2(0.51,0.227);
    float loft = max(abs(w.x)-0.067,abs(w.y-0.276)-0.075);
    float pane = max(abs(abs(w.x)-0.163)-0.068,abs(w.y+0.035)-0.112);
    float panes = max(abs(abs(v.x)-0.102)-0.055,abs(v.y)-0.091);
    float bulb = 1.0+0.13*noise1(3.0*u_time,7.2);
    float crossbar = abs(p.y-0.262);
    float mullion = min(abs(abs(w.x)-0.163),abs(abs(v.x)-0.102));
    float glass = 0.035+0.965*smoothstep(0.004,0.021+aa,min(mullion,crossbar));
    glass *= 0.81+0.19*noise1(p.x*18.0,3.0*p.y);
    c += (LAMP+vec3(0.18,0.06,0.013))*2.28*bulb*glass*edge(min(min(pane,panes),loft),aa);
    c += LAMP*bulb*(0.126*bell(length(w)*2.37)+0.107*bell(length(v)*3.35)
                   +0.016*bell(length(w)*0.82));
    return c;
}

// The landing lies just above the water. Put the boards, posts and
// lantern in the reflected world so a passing wave bends them together.
vec3 landing(vec3 c,vec2 p,Light L){
    float x = -sign(cabinX())*(p.x-cabinX()), y = p.y-SHORE;
    if(x<0.245 || x>0.57 || y>0.14) return c;
    float u = (x-DOCK_END)/0.042+3.0;
    float station = clamp(floor(u+0.5),0.0,3.0);
    float post = max(abs(u-station)*0.042-0.0024,y-0.0225);
    float deck = max(abs(x-0.369)-0.103,abs(y-0.010)-0.0032);
    float frost = max(abs(x-0.369)-0.103,abs(y-0.0135)-0.0014);
    c = mix(c,L.snow*0.002,edge(min(deck,post),PIX));
    c += L.snow*0.066*edge(frost,PIX);
    vec2 lamp = vec2(x-DOCK_END,y-0.026);
    float glass = max(abs(lamp.x)-0.0033,abs(lamp.y)-0.0056);
    c = mix(c,L.snow*0.003,edge(max(abs(lamp.x)-0.0053,abs(lamp.y-0.0068)-0.0013),PIX));
    c += LAMP*(1.24*edge(glass,PIX)+0.090*bell(length(lamp)/0.013)
              +0.026*bell(length(lamp)/0.040));
    return c;
}

vec3 world(vec2 p,float blur,Light L){
    float y = p.y-SHORE;
    float power = 0.32+0.46*u_energy+0.27*u_drop;
    vec3 polar = polarLight(p.x,L);
    vec3 c = sky(p,blur,L);
    c = rangeLight(p,c,power,polar,L);
    c = forest(c,p,power,polar,L);
    if(y<0.30){
        float x = p.x-cabinX(), seed = 43.0*u_seed;
        float rubble = fbm(vec2(p.x*113.0,seed+77.0*y));
        float ground = 0.021+0.017*fbm(vec2(p.x*23.4,seed)) - 0.19*x*x
                     + 0.011*(rubble-0.47);
        vec2 trees = abs(x)<0.48 && y<0.19 ? islandTrees(p) : vec2(0.0);
        c = mix(c,L.snow*0.003,max(trees.x,edge(y-ground,PIX)));
        c += trees.y*(0.048*L.snow+0.088*polar+LAMP*0.125*bell(x*8.0));
        c = cabin(c,p,power,L);
        float turf = smoothstep(-0.013,0.01,ground)*edge(y-ground,PIX);
        float crust = smoothstep(0.18,0.88,rubble+0.23*(noise1(44.0*x,133.0*y)-0.5));
        float drift = bell((y-ground)/(0.003+0.005*crust));
        vec3 lightOnBank = (0.065*L.snow+0.068*polar)*(0.38+0.62*power);
        float pool = bell((x+0.018)*19.0)+0.66*bell((x-0.040)*26.0);
        float shade = 0.69+0.31*sq(sin(94.0*x+0.55*rubble));
        lightOnBank += LAMP*(0.215*pool*shade+0.042*bell(8.8*x));
        vec3 land = L.snow*(0.002+0.007*crust)+lightOnBank*(0.58+0.64*crust)*drift;
        land += LAMP*0.047*pool*bell((y-ground)/0.020);
        c = mix(c,land,turf);
        c = landing(c,p,L);
    }
    return c;
}

// Looking down on the lake. Equal distances on the water are closer
// together on screen at the far shore. Bass notes travel out across it,
// so the rough patch outlives the hit and passes through the reflection.
vec3 lake(vec2 p,Light L){
    float d = SHORE-p.y;
    const float shoreDepth = 0.30, lens = 1.62;
    float z = 0.56/(d+shoreDepth);
    vec2 pos = vec2(p.x*z,lens*(z-1.0));
    float r = length(pos);
    float age = r*0.212;
    float bass = specSoft(0.062,age,2.6);
    float push = bass-specSoft(0.062,age+0.031,2.6);
    // A main drop enters through the far end of the valley. Put its
    // centre beyond the waterline so only the approaching arc is visible.
    const float setback = 2.6;
    float fromBank = lens*z*d/shoreDepth;
    vec2 path = vec2(pos.x,fromBank+setback);
    float travel = length(path)-setback;
    vec2 normal = path/(travel+setback);
    // The wave slows in the shallows. Measure the delay on the lake
    // surface so the leading crest and its wake follow the same route.
    float delay = travel*(1.0+0.28*travel)/1.49;
    float t = u_time;
    float swell = noise1(2.62*pos.x+0.069*t,6.1*pos.y+0.18*t)-0.5;
    vec2 s = vec2(p.x*mix(0.96,1.24,z),log(0.13+d));
    float n = tnoise(vec3(12.0*s.x+0.39*t,59.0*s.y-1.4*t,swell+0.63*t))-0.5;
    float chop = tnoise(vec3(31.0*s.x-0.52*t,157.0*s.y-2.7*t+3.1*n,1.7*t))-0.5;
    float filt = 1.0-smoothstep(0.36,1.8,157.0*PIX/(0.13+d));
    float wave = n+0.76*filt*chop;
    float v = u_hits[0].x-delay + (0.026*swell+0.015*wave)*smoothstep(0.0,0.10,d);
    float shock = smoothstep(-0.042,0.01,v)*exp(-max(v,0.0)*3.3)
                * (1.0-smoothstep(3.6,4.8,u_hits[0].x));
    float phase = 35.0*v-6.0*v*v;
    float roll = shock*cos(phase)*exp(-travel*0.20);
    float slope = (0.081+0.072*bass+0.085*abs(push))*wave+0.075*swell;
    slope += 0.089*push*pos.y/max(r,0.038);
    float edge = smoothstep(0.0,0.14,d);
    float bank = smoothstep(0.0,0.010,d);
    vec2 q = vec2(p.x+(0.039*n-0.017*filt*chop)*edge,
                  SHORE+d+slope*(0.26+0.71*d)*edge);
    q += roll*bank*vec2(0.032*normal.x, -min(0.65*d,0.14*(0.26+0.71*d))*normal.y);
    vec3 reflected = world(q,0.012+0.028*d,L);
    float shine = (0.64-0.58*d)*(1.0+0.34*wave+0.12*swell);
    // Ripples turn a small fraction of sky light towards the eye.
    // Keep the bright faces in the moving reflection, away from dark water.
    float glint = smoothstep(0.03,0.41,chop+0.36*n+0.22*roll);
    float facets = noise1(56.0*s.x-0.24*t,201.0*s.y-1.8*t+1.2*wave);
    float sheen = (0.64+0.78*glint)*facets;
    float breeze = (0.25+0.44*u_energy+0.20*roll)*smoothstep(-0.61,0.29,swell);
    shine *= 1.0+0.45*edge*filt*(sheen-0.48)*breeze;
    vec3 col = reflected*shine + L.blue*(0.009+0.009*u_energy)*exp(-2.8*d);
    col += L.ice*(0.15+0.10*u_energy)*luma(reflected)*glint*sq(facets)*filt*edge*breeze;
    float streak = bell((p.x-cabinX()+0.12*slope)/(0.038+0.086*d));
    float glitter = sq(max(0.0,0.16+n+filt*chop));
    float lamp = bell((p.x-cabinX()+sign(cabinX())*DOCK_END+0.066*slope)/(0.011+0.044*d));
    col += LAMP*(0.8*streak+0.22*lamp)*glitter*exp(-7.1*d);
    col += L.ice*(0.41*sq(max(roll,0.0))*bank+0.045*max(push,0.0)*edge)*(0.21+glitter);
    // A shallow layer of mist obscures patches of the mirrored forest.
    float vapor = noise1(p.x*4.1-0.031*t,67.0*d+0.013*t);
    float wisp = noise1(p.x*7.8-0.044*t,11.3*d);
    col += L.snow*0.032*sq(vapor)*wisp*bell((d-0.046)/0.052)*bank;
    return col;
}

vec3 nearShore(vec3 c,vec2 p,Light L){
    float x = abs(p.x);
    if(x<1.10||p.y>0.48) return c;
    float side = (p.x<0.0 ? 19.0:31.0);
    float seed = side+floor(70.0*u_seed);
    vec2 stand = vec2(0.0);
    for(int i=0;i<12;i++){
        float f = float(i);
        vec3 h = hash23(vec2(f,seed));
        float base = 1.265+0.52*h.x;
        float ht = (0.21+0.94*smoothstep(1.13,1.89,base))*(0.42+0.62*h.z);
        if(i==0){
            base = p.x<0.0 ? 1.596 : 1.682;
            ht = p.x<0.0 ? 1.204 : 0.865;
        }
        vec2 q = vec2(x-base,p.y+1.06)/ht;
        vec2 tree = spruce(q,23.1*h.y,PIX/ht);
        tree.y *= (0.84-0.38*smoothstep(-0.03,0.03,q.x))*(0.68+0.32*h.y);
        stand = stand*(1.0-tree.x)+tree;
    }
    float bank = -1.13+0.51*(x-1.30)+0.17*(fbm(vec2(7.2*x,seed))-0.5);
    vec3 rime = (0.042+0.022*u_energy)*L.snow+0.12*polarLight(p.x,L);
    c = mix(c,L.snow*0.0012,stand.x) + rime*stand.y;
    vec3 earth = L.snow*0.0012+rime*0.34*bell((p.y-bank)/0.019)*noise1(81.0*x,seed);
    return mix(c,earth,edge(p.y-bank,PIX));
}

vec4 scene(vec2 p,vec2 uv){
    Light L = light();
    vec3 c = p.y>=SHORE ? world(p,0.0,L) : lake(p,L);
    return vec4(nearShore(c,p,L),0.0);
}
