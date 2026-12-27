/* meta
{"title": "Volcano", "family": "nature", "roles": ["pick"], "energy": 3, "mood": [0.72, 0.30],
 "demo_palette": "ember", "affinity": ["volcano", "lava"],
 "disc": [0.0, 0.46, 0.20], "rings": ["none"], "particles": 545000,
 "maps": [[4096, 4096]], "clock": [0.45, 0.0, 1.35], "hit_soft": 0.3, "ring_soft": 0.6, "soft_rise": 0.0,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.5},
 "post": {"bloom": 0.66, "threshold": 0.72, "vignette": 0.42, "ca": 0.18, "grain": 0.45, "punch": 0.35, "punch_impact": 0.60, "flash": 0.10}}
*/
// Volcano. A mountain at night on a plain of black glass, seen while walking slowly round it. The cover glows in the smoke
// over its crater.
//
// What the song does here:
//   the notes      are the rivers: RIVERS of them all round, each one waiting for its own pitch, and a sound runs down
//                  from the crater at the pace the lava does. At the foot it goes on into the cracks of the plain.
//   the kicks      make the crater flare and throw a handful of sparks; u_strokes knows when each one was.
//   a build        lets the lava sink. The rivers run dry from the top, the smoke thins, and the ground cracks open from
//                  the mountain's foot to ours: it is the same lava, gone below. At the very end the crater begins to glow.
//   a drop         is the eruption: a cloud that grows from the crater until it takes the sky, a fountain, bombs with
//                  trails, small lightning on the strong beats, and the rivers filling again from the rim downwards while
//                  the cracks cool. When it is over the cloud thins to the smoke it was.
//   the song's way is the small moon, which goes over the mountain once, from one side to the other.
//   the seed       says which side of the mountain is ours, how the rivers wind and what sky it is.
//
// The mountain is a height over the ground (height), met by walking the ray; the rivers lie in the valleys of the same
// function, so lava is always at the bottom of something. The plain is cells with cracks between them, each cell leaning
// its own way, which is what makes black glass of it. The smoke is a volume, but looked at straight on (smoke says why).
// Sparks, fountain, bombs and embers are particles; those behind the mountain are hidden by hand (clear).

uniform vec4 u_strokes[12];            // a beat for every kick, newest first: seconds since it began, how long it lasts, its weight (engine/src/wingbeat.rs)

const float REST = 0.20;
const float FOC = 1.5, HZ = -0.53;     // the lens, and where the horizon stands in the picture
const float CAM = 7.0, EYE = 0.55;     // how far the mountain's axis is, how high the eye
const float TOP = 3.15, RIM = 0.52, FOOT = 4.9;
const float RIVERS = 22.0;
const float FLOW = 0.72;               // seconds a sound takes for one step down the mountain

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }
float ease(float x){ return smoothstep(0.0, 1.0, x); }
float placed(){ return u_disc0 / REST; }

// ------------------------------------------------------------------------------------------------ colour
vec3 dye(vec3 c){ return c / max(0.03, 0.80 * max(c.r, max(c.g, c.b)) + 0.50 * luma(c)); }
vec3 ink(float f){
    vec3 a = dye(C_MID), b = dye(C_HI), low = dye(mix(C_LOW, C_MID, 0.45));
    vec3 c = mix(mix(low, a, smoothstep(0.02, 0.36, f)), b, smoothstep(0.36, 0.80, f));
    return mix(c, dye(C_HOT), 0.35 * smoothstep(0.80, 1.0, f));
}
vec3 fire(){ return dye(mix(C_MID, C_HI, 0.45)); }          // what the crater is full of
vec3 moonlight(){ return dye(mix(pow(textureLod(u_art, vec2(0.5), 20.0).rgb, vec3(2.2)), C_MID, 1.0 - 0.6 * u_has_art) + 0.01); }

// ------------------------------------------------------------------------------------------------ time
uniform float u_drop_age;              // seconds since the last drop began, a soft one too. 99 before the first
float dropAge(){ return u_drop_age; }
float opening(){ return u_drop * (1.0 - 0.5 * sq(u_impact)); }
float building(){ return sqrt(sat(u_build)); }              // u_build is the square of this, which runs evenly to the drop
float lately(int n){ return sat((u_clock_ago[n] / (float(n) * 2.0 / 15.0) - 0.45) / 0.90); }
// 1 when a drop comes so soon after another that the mountain never fell asleep.
float stillUp(float a){
    if(a > 2.2) return 0.0;
    float n = a / (2.0 / 15.0), i = floor(n);
    int k = int(i);
    float from = mix(u_clock_ago[k], u_clock_ago[k + 1], n - i), to = mix(u_clock_ago[min(k + 15, 32)], u_clock_ago[min(k + 16, 32)], n - i);
    return smoothstep(0.70, 0.84, sat(((to - from) / 2.0 - 0.45) / 0.90));
}
// u_strokes is the frame's, u_time the sub-frame's: what has to be the same number all through a frame takes this off first.
float within(){ return u_time - u_dt * round(u_time / u_dt); }
// The number of a beat, which its sparks are drawn from: the same in every frame it lives in.
float born(float ago){ return floor((u_time - within() - ago) * 30.0 + 0.5); }
float turn(){ return TAU * u_seed + 0.022 * u_clock; }      // we walk slowly round it
float heard(float f, float down){                           // a pitch as it passes this far down the mountain
    float a = min(down * FLOW, 4.1), now = specSoft(f, a / 4.267, 1.2), was = specSoft(f, (a + 0.09) / 4.267, 1.2);
    return 0.40 * now * now * now + 1.6 * sat(now - was);
}
// How full the rivers are this far from the axis. A build drains them from the top; the drop fills them again.
float full(float r){
    float x = building(), a = dropAge(), level = smoothstep(0.0, 0.9, r - mix(-0.6, 5.2, smoothstep(0.02, 0.80, x)));
    if(a < 4.0) level *= max(smoothstep(0.0, 0.35, RIM + 3.4 * a - r), stillUp(a));
    return level;
}
float surge(float r){ float a = dropAge(); return a < 4.0 ? bell((r - RIM - 3.4 * a + 0.15) / 0.40) * (1.0 - stillUp(a)) : 0.0; }
// The cracks in the plain: open from the mountain's foot to ours in a build, and cool after the drop.
float cracked(float r){
    float x = building(), a = dropAge();
    float open_ = smoothstep(0.0, 1.2, mix(3.0, 9.0, smoothstep(0.15, 0.95, x)) - r) * smoothstep(0.1, 0.55, x);
    return max(open_ * (0.35 + 0.9 * x * x), exp(-0.55 * a) * (1.0 - 0.7 * stillUp(a)) * 1.25);
}
float crater(){ return (0.38 + 0.42 * u_energy + 0.9 * opening() + 0.9 * u_kick * u_big) * (1.0 - 0.80 * smoothstep(0.05, 0.6, building())) + 0.9 * smoothstep(0.80, 1.0, building()); }

// ------------------------------------------------------------------------------------------------ the mountain
float cone(float r){
    float u = sat((r - RIM) / (FOOT - RIM));
    return r > RIM ? TOP * pow(1.0 - u, 1.75) : TOP - 1.1 * (1.0 - sq(r / RIM));
}
// Which river's valley a place is in, and where across it: -0.5 .. 0.5.
float valley(vec2 P, float r, out float i){
    vec2 d = P / max(r, 1e-3);
    // it winds, but never so much with the angle that a river would turn and run uphill
    float w = 1.1 * tnoise(vec3(d * 1.1, r * 0.75 + 7.0 * u_seed)) + (0.38 * tnoise(vec3(d * 2.0, r * 2.1 + 3.0)) + 0.10 * tnoise(vec3(d * 5.0, r * 5.0))) * smoothstep(0.5, 1.5, r);
    float a = atan(P.y, P.x) / TAU * RIVERS + w;
    i = mod(floor(a), RIVERS);
    return fract(a) - 0.5;
}
// How far from the lava, in steps, and how wide it is there. Lower down a river parts in two.
float river(float x, float i, float r, out float wide){
    float split = 0.23 * smoothstep(1.6 + 1.5 * hash11(i + 40.0), 3.6, r) * step(0.35, hash11(i + 50.0));
    wide = (0.017 + 0.012 * r) * (0.5 + 0.8 * hash11(i + 60.0));
    return abs(abs(x) - split) * TAU * r / RIVERS;
}
float height(vec2 P, bool close_){
    float r = length(P), i, x = valley(P, r, i), h = cone(r);
    float up = smoothstep(5.1, 2.9, r) * smoothstep(0.1, 0.9, r);
    h += up * (0.075 + 0.085 * r) * (pow(abs(2.0 * x), 1.3) - 0.45) * (0.45 + 1.1 * tnoise(vec3(P * 0.8, 5.0)));
    h += up * 0.26 * (tnoise(vec3(P * 1.9, 1.0)) - 0.5) + 0.22 * smoothstep(1.2, 0.3, r) * (tnoise(vec3(P * 2.9, 9.0 * u_seed)) - 0.6);
    if(close_){                                             // gullies that the rain has cut, and stones
        float g = tnoise(vec3(P * 5.0, 2.0)), k = tnoise(vec3(P * 11.0, 3.0));
        h += smoothstep(5.2, 3.2, r) * (0.075 * (abs(2.0 * g - 1.0) - 0.4) + 0.034 * (abs(2.0 * k - 1.0) - 0.4) + 0.018 * (tnoise(vec3(P * 27.0, 4.0)) - 0.5));
    }
    return h;
}
// The mountain never changes, so what makes it differ from a cone is drawn once: x near by, y from afar. Nothing does past LAND.
uniform sampler2D u_map0;
const float LAND = 5.25;
#ifdef WF_MAP
vec2 map(vec2 uv){ vec2 P = LAND * (2.0 * uv - 1.0); return 0.5 + 0.7 * (vec2(height(P, true), height(P, false)) - cone(length(P))); }
#endif
float ground_(vec2 P, bool close_){
    float r = length(P);
    if(r > LAND) return 0.0;
    vec2 h = (textureLod(u_map0, 0.5 + 0.5 * P / LAND, 0.0).rg - 0.5) / 0.7;
    return cone(r) + (close_ ? h.x : h.y);
}
vec2 onGround(vec3 p){ return rot(turn()) * (p.xz - vec2(0.0, CAM)); }

vec3 stir(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).rgb * 2.0 - 1.0;
}

#ifdef WF_VERTEX
// ------------------------------------------------------------------------------------------------ what flies
const int BURST = 12 * 12000;                               // a handful of sparks for every kick
const int JET = BURST + 260000;                             // the eruption
const int BOMBS = JET + 90 * 900;                           // what it throws far, with its trail
//                                                             the rest: embers on the wind

bool project(vec3 w, out vec2 p, out float k){
    k = FOC / max(w.z, 0.05);
    p = vec2(0.0, HZ) + k * vec2(w.x, w.y - EYE);
    return w.z > 0.3;
}
// 0 in the ground, or behind the mountain.
float clear(vec3 w){
    if(w.y < cone(length(w.xz - vec2(0.0, CAM))) - 0.02) return 0.0;
    if(w.z < CAM - 0.4 || w.y > TOP + 0.15) return 1.0;
    float c = 1.0;
    for(int i = 1; i <= 5; i++){
        vec3 q = mix(w, vec3(0.0, EYE, 0.0), float(i) * 0.09);
        c = min(c, smoothstep(-0.06, 0.02, q.y - cone(length(q.xz - vec2(0.0, CAM)))));
    }
    return c;
}
vec3 wind(vec3 at, float t){ return vec3(0.10 * t * t, 0.0, 0.0) + (0.05 + 0.13 * t) * stir(vec3(at.xy * 0.9 + 3.0, 0.5 * u_time + at.z)); }

void burst(int id, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    vec4 beat = u_strokes[id % 12];
    int n = id / 12;
    float a = beat.x, who = born(a);
    if(a > 3.2 || who < 0.0) return;
    a += within();
    vec3 h = hash33(vec3(n, 21.0, who)), r = hash33(vec3(n, 22.0, who)), way = hash33(vec3(n / 60, 23.0, who));
    float power = beat.z * (0.45 + 0.75 * u_energy + 0.35 * u_drop) * (1.0 - 0.85 * smoothstep(0.05, 0.5, building()));
    if(h.z > 0.25 + 0.75 * power) return;
    float t = a - 0.05 - 0.12 * r.y, th = TAU * way.x + 0.35 * (h.x - 0.5), out_ = (0.10 + 0.62 * way.y) * (0.6 + 0.4 * h.x), up = (1.3 + 2.0 * power * (0.35 + 0.65 * way.z)) * (0.55 + 0.45 * h.y);
    if(t < 0.0) return;
    vec3 at = vec3(0.14 * (r.x - 0.5) + cos(th) * out_ * t, TOP - 0.10 + up * t - 1.25 * t * t, CAM + 0.14 * (r.z - 0.5) + sin(th) * out_ * t);
    at += 0.6 * wind(at, t);
    float k;
    if(!project(at, p, k)) return;
    float life = 1.1 + 1.6 * r.z, cool = sat(1.0 - t / life);
    radius = (0.0062 + 0.0060 * pow(r.x, 6.0)) * k * (0.6 + 0.4 * cool);
    light = mix(fire(), dye(C_HOT), 0.45 * cool * cool) * 0.34 * cool * cool * power * clear(at);
}

void jet(int id, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    if(u_drop < 0.01) return;
    vec3 h = hash33(vec3(id, 24, 7)), r = hash33(vec3(id, 24, 8));
    float lasts = 2.0 + 0.9 * h.z, turnover = (u_time + 40.0 * h.x) / lasts, t = fract(turnover) * lasts, round_ = floor(turnover), a = dropAge();
    vec3 g = hash33(vec3(id, 25, round_));
    float was = a - t;                                      // when it was thrown, in seconds of the drop
    if(was < 0.0 && stillUp(a) < 0.5) return;
    float force = 0.80 + 0.45 * exp(-0.9 * max(was, 0.0)) + 0.16 * sin(2.1 * (u_time - t)) + 0.10 * sin(5.3 * (u_time - t));
    // jets that lean each their own way, each a sheaf of threads
    vec3 own = hash33(vec3(id % 23, 30.0, floor(u_time / lasts * 0.2 + h.x)));
    float th = TAU * own.x + 0.7 * (g.x - 0.5), spread = 0.06 + 1.25 * own.y + 0.22 * g.y, up = 4.3 * force * (0.40 + 0.60 * mix(own.z, g.z, 0.40)) * (1.0 - 0.38 * own.y);
    vec3 at = vec3(0.10 * (r.x - 0.5) + cos(th) * spread * t, TOP - 0.15 + up * t - 1.75 * t * t, CAM + 0.10 * (r.y - 0.5) + sin(th) * spread * t);
    at += 0.8 * wind(at, t);
    float k;
    if(!project(at, p, k)) return;
    float cool = sat(1.0 - t / (1.3 + 1.6 * r.z));
    radius = (0.0052 + 0.0080 * pow(r.x, 6.0)) * k * (0.55 + 0.45 * cool);
    light = mix(fire(), dye(C_HOT), 0.40 * cool * cool * cool) * (0.030 + 0.085 * cool * cool) * (0.12 + 0.88 * smoothstep(0.05, 0.60, t)) * opening() * (0.7 + 0.5 * u_kick * u_big + 0.4 * u_loud) * clear(at);
}

void bomb(int id, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    int who = id / 900;
    float back = (float(id % 900) + 0.5) / 900.0, a = dropAge();
    // half are thrown as the drop begins, half later, on the strong beats
    vec3 h = hash33(vec3(who, 26, 7));
    float t, seed_ = 0.0;
    if(who < 45) t = a + within() - 0.05 - 0.9 * h.z * h.z;
    else {
        vec4 beat = u_strokes[who % 9];
        t = beat.x - 0.05 + within();
        seed_ = born(beat.x);
        if(beat.z < 0.45 || u_drop < 0.6 || a < beat.x + 1.0) return;
    }
    if(t < 0.0 || t > 4.6) return;
    h = hash33(vec3(who, 27.0, seed_));
    vec3 j = hash33(vec3(id, 28.0, seed_));
    float x = back * back, s = t - (0.45 + 0.5 * hash21(vec2(who, 72))) * x;                                  // this point of the trail was the bomb itself, so long ago
    if(s < 0.0) return;
    float th = TAU * h.x, out_ = 0.70 + 1.60 * h.y, up = 2.4 + 2.7 * h.z;
    vec3 at = vec3(cos(th) * out_ * s, TOP - 0.05 + up * s - 1.35 * s * s, CAM + sin(th) * out_ * s);
    at += (0.010 + 0.10 * x) * (j - 0.5) + vec3(0.12 * x, 0.10 * x * x, 0.0);
    float k;
    if(!project(at, p, k)) return;
    float cool = exp(-0.45 * s);
    float size = 0.55 + 0.9 * pow(hash21(vec2(who, 73)), 3.0);
    radius = size * mix(0.0100, 0.0052, sqrt(back)) * k;
    light = mix(mix(fire(), dye(C_HOT), 0.5 * (1.0 - back)), dye(C_LOW), 0.5 * x) * (0.24 * sq(1.0 - back) + 0.05) * (0.4 + 1.2 * pow(j.y, 3.0)) * cool * clear(at) * (0.35 + 0.65 * u_drop);
}

void ember(int id, out vec2 p, out float radius, out vec3 light){
    vec3 h = hash33(vec3(id, 29, 7)), r = hash33(vec3(id, 29, 8));
    float D = ease(lately(20)), z = 2.2 + 6.0 * h.z, wide = 1.5 * z, climb = 0.10 + 0.13 * r.x;
    vec3 at = vec3(2.0 * wide * fract(h.x + 0.045 * u_clock / wide) - wide, 6.5 * fract(h.y + climb * u_clock / 6.5) - 0.1, z);
    at += 0.35 * stir(vec3(at.xy * 0.7 + 9.0 * r.x, 0.30 * u_time + 7.0 * h.z)) + 0.10 * stir(vec3(at.xy * 2.3, 0.8 * u_time + 5.0 * r.y));
    float k, on = step(r.z, 0.03 + 0.08 * u_energy + 0.22 * D);
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    if(on < 0.5 || !project(at, p, k)) return;
    float big = pow(r.y, 7.0), f = 0.2 + 0.7 * h.z, tw = 0.55 + 0.45 * sin(u_time * (2.0 + 5.0 * r.x) + TAU * r.y);
    radius = (0.0030 + 0.0045 * big) * k;
    light = mix(ink(f), dye(C_HOT), 0.25) * (0.05 + 0.55 * big) * tw * (0.30 + 0.5 * u_energy + 0.7 * D + 0.8 * specSoft(f, 0.02, 1.5)) * smoothstep(6.0, 2.0, at.y) * (1.0 - 0.6 * u_build) * clear(at);
}

void particle(int id, out vec2 p, out float radius, out vec3 light){
    if(id < BURST) burst(id, p, radius, light);
    else if(id < JET) jet(id - BURST, p, radius, light);
    else if(id < BOMBS) bomb(id - JET, p, radius, light);
    else ember(id - BOMBS, p, radius, light);
}
#else
// ------------------------------------------------------------------------------------------------ the night
vec3 moonAt(){                                              // the song's clock: a small moon goes over the sky, z its size
    float s = progress(), a = mix(2.75, 0.39, s);
    return vec3(1.62 * cos(a), HZ + 0.10 + 1.25 * sin(a), 0.034);
}
float clearing(vec2 at){ return exp(-sq(length(at - moonAt().xy) / 0.115)); }                          // smoke and cloud part before it: a clock is always in sight
vec3 sky(vec2 at, bool full_){
    float e = u_energy, D = opening(), up = max(at.y - HZ, 0.0);
    vec3 c = mix(dye(C_LOW), dye(C_MID), 0.30) * (0.006 + 0.040 * exp(-3.0 * up)) * (0.6 + 0.6 * e + 0.8 * D);
    // hills at the end of the plain
    float hx = at.x + FOC * 0.022 * u_clock + 5.0 * u_seed, hill = 0.004 + 0.035 * fbm(vec2(hx * 2.2, 1.0)) + 0.05 * sq(vnoise(vec2(hx * 0.9, 7.0)));
    float before = smoothstep(hill + 0.003, hill - 0.003, at.y - HZ);
    c *= 1.0 - 0.55 * before;
    if(before > 0.99) full_ = false;
    if(full_){
        vec2 st = at + vec2(FOC * 0.022 * u_clock, 0.0), g = rot(-0.5 + 0.9 * u_seed) * st;
        float n = fbm3(vec3(g * 1.7, 4.0 + 9.0 * u_seed)), river = bell((g.y - 0.35) / 0.40);
        c += mix(dye(C_MID), dye(C_HI), n) * river * sq(smoothstep(0.35, 0.85, n)) * 0.09;
        c += mix(vec3(1.0), dye(C_HI), 0.45) * (0.6 * stars(st, 15.0) * step(0.93, hash21(floor(st * 15.0) + 90.0)) + 0.22 * stars(st + 7.3, 31.0) * step(0.86, hash21(floor((st + 7.3) * 31.0) + 80.0)) + (0.03 + 0.30 * river * n) * stars(st + 3.1, 81.0) * step(0.62, hash21(floor((st + 3.1) * 81.0) + 60.0))) * (0.60 + 0.35 * e) * smoothstep(0.02, 0.45, up);
        vec3 m = moonAt();
        vec2 v = at - m.xy;
        float d = length(v), body = smoothstep(m.z, m.z - 0.004, d);
        vec3 nn = vec3(v / m.z, sqrt(max(1.0 - dot(v, v) / (m.z * m.z), 0.0)));
        float lit = sat(dot(nn, normalize(vec3(u_disc.xy - m.xy, 0.25))));
        c = mix(c, mix(moonlight(), vec3(1.0), 0.4) * (0.02 + 0.85 * lit * (0.7 + 0.5 * tnoise(vec3(v * 90.0, 3.0)))), body);
        c += moonlight() * 0.10 * exp(-max(d - m.z, 0.0) / 0.035) * (1.0 - body);
    }
    return c;
}
// What a mirror of black glass would show in this direction: the cover, the crater under it, and the night.
vec3 mirrored(vec3 rd){
    rd.y = abs(rd.y);
    vec2 at = vec2(0.0, HZ) + FOC * rd.xy / max(rd.z, 0.12);
    float r = max(length(at - u_disc.xy) / placed() - REST, 0.0), D = opening();
    vec3 c = sky(at, false);
    c += moonlight() * (0.55 * exp(-r / 0.10) + 0.10 * exp(-r / 0.45)) * (0.5 + 0.5 * u_energy + 0.4 * D) * (1.0 - 0.5 * u_build);
    vec2 v = at - vec2(0.0, 0.04);
    c += fire() * crater() * (0.55 * exp(-dot(v, v) / 0.020) + 0.22 * exp(-length(v) / 0.30));
    return c;
}

// ------------------------------------------------------------------------------------------------ the ground
// The plain is broken into plates: x how far to the nearest crack, yz the plate's own number.
vec3 plates(vec2 P){
    vec2 i = floor(P), f = P - i, best = vec2(0.0), own = vec2(0.0);
    float d1 = 9.0;
    for(int y = -1; y <= 1; y++) for(int x = -1; x <= 1; x++){
        vec2 g = vec2(x, y), o = g + 0.12 + 0.76 * hash22(i + g + 300.0) - f;
        float d = dot(o, o);
        if(d < d1){ d1 = d; best = o; own = i + g; }
    }
    float edge = 9.0;
    for(int y = -2; y <= 2; y++) for(int x = -2; x <= 2; x++){
        vec2 g = own - i + vec2(x, y), o = g + 0.12 + 0.76 * hash22(i + g + 300.0) - f;
        if(dot(o - best, o - best) > 1e-5) edge = min(edge, dot(0.5 * (best + o), normalize(o - best)));
    }
    return vec3(edge, own);
}

vec3 ground(vec3 pos, vec3 rd, float t){
    vec2 P = onGround(pos);
    float r = length(P), i, x = valley(P, r, i), wide, d = river(x, i, r, wide), e = u_energy, D = opening(), px = 1.6 * t / FOC / u_res.y;
    float s = 0.0035 * t, h = ground_(P, true);
    mat2 back = rot(-turn());
    vec2 g = vec2(ground_(P + vec2(s, 0.0), true) - h, ground_(P + vec2(0.0, s), true) - h) / s;
    float slope = smoothstep(5.1, 4.0, r + 0.7 * (tnoise(vec3(P * 1.4, 6.0)) - 0.5)), plain = 1.0 - slope;
    vec3 n = normalize(vec3(-(back * g), 1.0).xzy);

    // the plates of the plain
    const float SIZE = 2.1;
    vec2 Q = P * SIZE + 1.1 * (vec2(tnoise(vec3(P * 1.1, 1.0)), tnoise(vec3(P * 1.1, 8.0))) - 0.5) + 0.22 * (vec2(tnoise(vec3(P * 7.0, 3.0)), tnoise(vec3(P * 7.0, 5.0))) - 0.5) + 0.07 * (vec2(tnoise(vec3(P * 23.0, 3.0)), tnoise(vec3(P * 23.0, 5.0))) - 0.5);
    vec3 plate = plates(Q), chip = plates(Q * 3.1 + 40.0);
    float crack = plate.x / SIZE, crack2 = chip.x / (3.1 * SIZE), rough = fbm3(vec3(P * 5.0, 4.0));
    vec2 lean = (hash22(plate.yz + 70.0) - 0.5) * 0.16 + 0.05 * (vec2(tnoise(vec3(P * 9.0, 2.0)), tnoise(vec3(P * 9.0, 6.0))) - 0.5);
    float lip = max(smoothstep(0.045, 0.0, crack), 0.6 * smoothstep(0.014, 0.0, crack2));
    vec3 np = normalize(vec3(lean.x, 1.0, lean.y) + 0.35 * lip * vec3(rough - 0.5, 0.0, 0.3 * rough));
    n = normalize(mix(n, np, plain));

    // light: the cover's from over the crater, the crater's own down the upper slopes, the lava's beside it
    vec3 cover = vec3(0.0, 4.9, CAM - 0.6), to = cover - pos, L = normalize(to);
    float rock = 0.014 + 0.050 * rough * rough + 0.012 * rough;
    vec3 alb = mix(vec3(rock), rock * dye(C_LOW), 0.35);
    vec3 col = alb * moonlight() * sat(0.25 + 0.9 * dot(n, L)) * (0.80 + 0.65 * e + 0.1 * D) * 2.3 * exp(-0.04 * dot(to, to)) * (1.0 - 0.45 * u_build);
    col += alb * mix(dye(C_LOW), dye(C_MID), 0.5) * 0.16 * (0.4 + 0.6 * n.y);
    col += alb * mix(moonlight(), dye(C_HI), 0.4) * sq(sat(dot(n, normalize(vec3(-0.80, 0.35, -0.35))))) * 0.80 * slope;
    float near = exp(-max(r - RIM, 0.0) / 0.75);
    col += alb * fire() * crater() * (2.6 * near + 0.22 * exp(-r / 2.6)) * (0.20 + 0.80 * sat(dot(n, normalize(vec3(0.0, TOP + 0.9, CAM) - pos))));

    // the rivers
    float f = fract(i * 0.618 + 0.13), down = max(r - RIM, 0.0), strong = 0.45 + 0.75 * hash11(i + 80.0), fill = full(r), hear = heard(f, down);
    float glow_ = fill * strong * (0.23 + 0.16 * e + 0.22 * D + 1.9 * hear * (0.6 + 0.4 * e + 0.6 * D)) + 1.3 * surge(r) * strong;
    float along = r * 2.6 - 1.15 * u_clock, w2 = wide * (0.55 + 0.45 * fill + 0.35 * D);
    float ax = x * TAU * r / RIVERS, c1 = tnoise(vec3(ax * 26.0, along * 3.4, i)), c2 = tnoise(vec3(ax * 60.0, along * 8.5, i + 9.0));
    float c3 = tnoise(vec3(P * 31.0, 0.25 * u_time));
    float flake = min(min(abs(2.0 * c1 - 1.0), 0.20 + abs(2.0 * c2 - 1.0)), 0.16 + 1.4 * abs(2.0 * c3 - 1.0));                                       // plates of crust adrift on it, and the seams between them
    float melt = smoothstep(w2 + px, w2 * 0.6, d + 0.5 * w2 * (c1 - 0.5));
    float vein = 0.10 + 1.45 * smoothstep(0.42, 0.04, flake) + 0.55 * smoothstep(w2 * 0.45, 0.0, d);
    vec3 lava = mix(ink(f), dye(C_HOT), sat(0.05 + 0.35 * hear + 0.35 * surge(r)) * smoothstep(w2 * 0.7, 0.0, d) * smoothstep(0.4, 0.0, flake));
    float upper = smoothstep(5.6, 4.3, r + 0.8 * (c1 - 0.5));
    col *= 1.0 - 0.55 * smoothstep(w2 * 2.2, w2, d) * slope;
    col += lava * melt * vein * glow_ * 1.15 * upper;
    col += ink(f) * (0.10 * exp(-d / (0.050 + 0.030 * r)) + 0.022 * exp(-d / 0.30)) * glow_ * (0.4 + 1.2 * rough) * upper;

    // the cracks: the lava that has gone into the ground
    float c_ = cracked(r), feed = exp(-sq(max(r - 4.3, 0.0) / 1.0)) * (0.20 + 0.3 * e + 1.6 * hear) * fill + D * (0.10 + 0.30 * specSoft(0.10, 0.03 + 0.1 * r / 7.0, 2.0));
    float pf = fract(dot(plate.yz, vec2(0.371, 0.618))), beat = 0.75 + 0.35 * u_kick + 0.25 * sin(1.7 * u_time + TAU * pf);
    float open_ = (c_ * beat + feed) * smoothstep(2.6, 4.4, r + 1.2 * c_), cw = (0.0030 + 0.0085 * sat(c_)) * (0.2 + 1.6 * tnoise(vec3(P * 3.0, 5.0)));
    float line = smoothstep(cw + px, cw * 0.3, crack) * min(1.0, 2.5 * cw / px), hot = sat(0.10 + 0.6 * c_) * smoothstep(cw * 0.8, 0.0, crack);
    float fine_ = smoothstep(cw * 0.45 + px, 0.0, crack2) * min(1.0, 1.2 * cw / px) * smoothstep(0.45, 0.70, tnoise(vec3(P * 1.7, 9.0)));
    vec3 cc = ink(0.25 + 0.5 * pf);
    float flat_ = mix(px, px * t / EYE, plain);             // how much ground one point of the picture covers, seen this flat
    open_ *= mix(0.22, 1.0, smoothstep(0.16, 0.045, flat_));
    line *= smoothstep(0.20, 0.05, flat_);
    fine_ *= smoothstep(0.08, 0.02, flat_);
    col *= mix(1.0, 1.0 - 0.8 * smoothstep(cw * 2.4 + 0.008, cw, crack), plain);
    col += (mix(cc, dye(C_HOT), 0.5 * hot) * line * 1.25 + cc * (0.45 * fine_ + 0.13 * exp(-crack / 0.022) + 0.030 * exp(-crack / 0.12)) * (0.4 + 1.2 * rough)) * open_ * mix(0.35, 1.0, plain);

    // black glass: what stands over it is seen in it
    float gloss = plain * (0.35 + 0.65 * smoothstep(0.35, 0.65, hash21(plate.yz + 33.0))) * (1.0 - lip) * smoothstep(0.75, 0.35, rough) * mix(0.3, 1.0, smoothstep(0.20, 0.05, px * t / EYE)), fres = 0.05 + 0.95 * pow(1.0 - sat(dot(-rd, n)), 4.0);
    col += mirrored(reflect(rd, n)) * gloss * fres * 0.85;
    // the air between
    col = mix(col, sky(vec2(0.0, HZ + 0.02), false) + fire() * crater() * 0.010, 1.0 - exp(-sq(t / 17.0)));
    return col;
}

float land(vec3 ro, vec3 rd, out float near){               // how far a ray goes before it meets the ground, 99 if it does not
    near = 9.0;
    float t = rd.y < 0.0 ? min(0.9, EYE / -rd.y) : 0.9, was = t;
    for(int i = 0; i < 64; i++){
        vec3 p = ro + rd * t;
        if(p.y > TOP + 0.25 && rd.y > 0.0) return 99.0;
        float h = p.y - ground_(onGround(p), i > 24);
        if(h < 0.0012 * t){ return t; }
        near = min(near, h / t);
        was = t;
        t += max(h * 0.52, 0.004 * t);
        if(t > 24.0) return rd.y < 0.0 ? min(EYE / -rd.y, 40.0) : 99.0;
    }
    return t;
}

// ------------------------------------------------------------------------------------------------ the smoke
// It rises from the crater and its puffs grow as they rise, so they are looked up in a measure of their own that grows
// alike in every direction. On a drop it is a cloud that takes the sky.
// The answer is how far out of it a place is: 0 on its axis, 1 where it ends. head is the cloud of a drop: how high its
// middle is, how wide and how high it is.
float plume(vec3 p, float big, vec3 head, float rise, out float y, out vec3 q){
    y = max(p.y - TOP + 0.10, 0.0);
    p.x -= 0.035 * y * y * (1.0 - 0.6 * big);
    p.z -= CAM;
    float R = 0.36 + mix(0.52, 0.42, big) * y, stem = dot(p.xz, p.xz) / (R * R);
    vec3 c = vec3(p.x, y - head.x, p.z) / vec3(head.y, head.z, min(head.y, 2.6));
    float grow = mix(0.13, 0.07, big), least = mix(0.34, 0.43, big), S = least + grow * y;       // how large the puffs are here
    q = vec3(p.x / S, log(1.0 + y * grow / least) / grow - 2.2 * rise, p.z / S + 7.0 * u_seed);
    return smin(stem, dot(c, c) + 4.0 * (1.0 - big), 0.5);
}
const mat3 TILT = mat3(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
float puffs(vec3 q){                                        // round heads, sharp creases between them; each measure turned, or the noise's own grid shows
    q += 0.55 * (textureLod(u_noise, q * 0.8 / 64.0, 0.0).gba - 0.5);
    vec3 a = TILT * q, b = TILT * a * 2.13, c = TILT * b * 2.2;
    return 0.52 * tnoise(a) + 0.30 * (1.0 - abs(2.0 * tnoise(b + 3.0) - 1.0)) + 0.18 * (1.0 - abs(2.0 * tnoise(c + 7.0) - 1.0));
}

vec3 smoke(vec3 ro, vec3 rd, float far, vec2 at, vec3 col, out float veil){
    float a = dropAge(), b = building(), up_ = stillUp(a), big = ease(max(lately(26), lately(12))), D = opening(), e = u_energy;
    float young = a < 4.0 ? (1.0 - up_) * smoothstep(4.0, 2.0, a) : 0.0, grown = a < 20.0 ? mix(1.0 - exp(-1.3 * a), 1.0, up_) : 1.0;
    vec3 head = mix(vec3(0.1, 0.25, 0.25), vec3(3.55 + 0.12 * sin(0.4 * u_clock), 4.5, 2.55), vec3(sqrt(grown), grown, grown));
    big = max(big, young * u_drop);
    // looked at straight on, not along the ray: a ray climbs through the cloud and would draw every puff out into a streak
    float wide = mix(1.9, 2.9, big), t0 = CAM - wide, t1 = min(CAM + wide, far * rd.z);
    vec2 here = vec2(at.x, at.y - HZ) * CAM / FOC + vec2(0.0, EYE);
    veil = 0.0;
    if(here.y < TOP - 0.1 || t1 <= t0) return col;
    const int N = 32;
    float dt = (t1 - t0) / float(N), T = 1.0, rise = 0.30 * u_clock, thick = mix(9.0, 15.0, big) * (1.0 - 0.75 * smoothstep(0.1, 0.8, b));
    vec3 sum = vec3(0.0), hot = mix(fire(), dye(C_HOT), 0.25), moon = moonlight(), air = mix(dye(C_LOW), dye(C_MID), 0.4);
    float power = crater();
    vec2 v = (at - u_disc.xy) / placed();
    float rim = max(length(v) - REST, 0.0), open_ = 1.0 - clearing(at);
    vec3 near = mix(moon, dye(art_soft(0.5 + 0.40 * normalize(v + 1e-4), 5.0) + 0.02), 0.6 * u_has_art);
    float t = t0 + dt * ign(gl_FragCoord.xy);
    for(int i = 0; i < N; i++, t += dt){
        vec3 p = vec3(here, t), q;
        float y, rho = plume(p, big, head, rise, y, q);
        if(rho > 1.7) continue;
        float n = puffs(q), d = smoothstep(0.0, 0.22, n - 0.30 - 0.40 * rho + 0.03 * big);
        d *= mix(smoothstep(5.2, 2.4, y) * (0.55 + 0.45 * e), 1.0, big) * open_;
        if(d < 0.004) continue;
        // lit from under by the crater, from inside by the cover
        vec3 dir = normalize(vec3(-p.x, TOP - 0.4 - p.y, CAM - p.z));
        float under = sq(sat(0.40 + 2.4 * (n - puffs(q + dir * 0.42))));
        float s = d * thick * dt;
        vec3 l = hot * power * (0.70 * exp(-length(vec3(p.x, y, p.z - CAM)) / mix(0.60, 1.15, big)) + 0.026 * big) * (0.04 + 2.0 * under);
        l += near * (0.40 * exp(-rim / 0.07) + 0.13 * exp(-rim / 0.28)) * (0.10 + 1.7 * under) * (0.50 + 0.50 * e + 0.15 * D + 0.4 * u_kick * u_big) * (1.0 - 0.4 * u_build);
        l += air * 0.030 * (0.4 + 0.9 * under) * (0.6 + 0.6 * e);
        l += hot * young * 0.40 * exp(-1.2 * a) * under;
        float k = 1.0 - exp(-s);
        sum += T * k * l;
        T *= 1.0 - k;
        if(t < CAM - 0.2) veil += k * (1.0 - veil);
        if(T < 0.02) break;
    }
    return col * T + sum;
}

// A short bolt in the cloud, on the strong beats of a drop. Small: it is not to light the picture.
vec3 lightning(vec2 at){
    vec3 c = vec3(0.0);
    if(u_drop < 0.5 || dropAge() < 0.8) return c;
    for(int i = 0; i < 3; i++){
        vec4 beat = u_strokes[i];
        float who = born(beat.x), on = exp(-9.0 * beat.x) * step(0.4, beat.z);
        vec3 h = hash33(vec3(who, 31, 7));
        if(on < 0.02 || h.z < 0.45) continue;
        float side = h.x < 0.5 ? -1.0 : 1.0;
        vec2 A = u_disc.xy + vec2(side * (0.30 + 0.45 * h.y), 0.10 + 0.40 * abs(h.x - 0.5)), B = A + vec2(side * 0.20 * (h.y - 0.7), -0.30);
        float u = sat(dot(at - A, B - A) / dot(B - A, B - A));
        vec2 w = vec2(tnoise(vec3(u * 7.0, who, 1.0)) - 0.5, 0.0) * 0.16 + vec2(tnoise(vec3(u * 23.0, who, 4.0)) - 0.5, 0.0) * 0.05;
        float d = length(at - mix(A, B, u) - w * smoothstep(0.0, 0.1, u));
        c += mix(dye(C_HI), vec3(1.0), 0.55) * on * (1.6 * bell(d / 0.0028) + 0.10 * exp(-d / 0.05)) * (1.0 - 0.6 * u);
    }
    return c;
}

vec4 scene(vec2 p, vec2 uv){
    vec3 ro = vec3(0.0, EYE, 0.0), rd = normalize(vec3(p - vec2(0.0, HZ), FOC));
    float near, t = land(ro, rd, near), D = opening(), veil;
    vec3 col = t < 90.0 ? ground(ro + rd * t, rd, t) : sky(p, true);
    col = smoke(ro, rd, t, p, col, veil);
    if(t > 90.0) col += lightning(p);
    // the light over the crater
    vec2 v = p - vec2(0.0, HZ + FOC * (TOP - EYE + 0.05) / CAM);
    float power = crater(), above = t > 90.0 ? 1.0 : 0.45;
    power = power / (1.0 + 0.45 * power);
    col += fire() * power * above * (0.20 * exp(-dot(v * vec2(0.7, 1.4), v * vec2(0.7, 1.4)) / 0.0035) + 0.09 * exp(-length(v) / 0.11) + 0.022 * exp(-length(v) / 0.45));
    // the blast: a thin ring that runs out through the air
    float a = dropAge();
    if(a < 1.5) col += mix(fire(), dye(C_HOT), 0.4) * (1.0 - stillUp(a)) * bell((length(v * vec2(1.0, 1.25)) - 1.9 * a) / (0.006 + 0.028 * a)) * 0.34 * exp(-3.0 * a) * above;
    return vec4(col, 1.0 - 0.10 * veil);
}
#endif
