/* meta
{"title": "Phoenix", "family": "nature", "roles": ["pick"], "energy": 3, "mood": [0.72, 0.52],
 "demo_palette": "ember", "affinity": ["phoenix"],
 "disc": [0.0, 0.03, 0.215], "rings": ["none"],
 "particles": 1826816, "clock": [0.35, 0.50, 1.0], "hit_soft": 0.3, "ring_soft": 0.6, "ring_hold": 7.0, "soft_rise": 0.2,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 1.0},
 "post": {"bloom": 0.70, "threshold": 0.72, "vignette": 0.45, "ca": 0.20, "grain": 0.45, "punch": 0.35, "punch_impact": 0.50, "flash": 0.08}}
*/
// Phoenix: a bird of fire. The album cover is its heart.
//
//   kicks        the wings beat: a kick throws them down and they are up again as the next one lands, the hand after the
//                arm and the feathers after the hand. Where a song has no kicks they beat slowly by themselves
//   notes        each flight feather is a pitch, the low ones at the body, the highs at the wing's tip: a note runs out
//                along its feather and leaves its end as flame
//   loudness     how far the wings are open and how long the feathers are
//   a build      it burns down: the fire eats the feathers from their tips to the heart, and they go up as embers
//   a drop       it is born again out of the heart, in a storm of sparks
//   the song     a fuse: one ember climbs the longest tail plume, from its end at the first note to the heart at the last;
//                then the bird burns down once more, and only the heart is left

uniform vec4 u_strokes[12];            // the wing beats, newest first: seconds since it began, how long it lasts, its weight (stviz/wingbeat.py)

const float REST = 0.215;
float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }
float ease(float x){ return smoothstep(0.0, 1.0, x); }
vec2 dirOf(float a){ return vec2(cos(a), sin(a)); }
float placed(){ return u_disc0 / REST; }                                     // lyrics lift the cover and make it smaller: the bird with it

// ------------------------------------------------------------------------------------------------ colour
vec3 dye(vec3 c){ return c / max(0.03, 0.80 * max(c.r, max(c.g, c.b)) + 0.50 * luma(c)); }
// Fire: h is its heat, 0 a last glow .. 1 white; w leans it from the first colour to the second.
vec3 flame(float h, float w){
    vec3 a = mix(dye(C_MID), dye(C_HI), w), hot = dye(C_HOT);
    vec3 deep = mix(dye(C_LOW), a * a, 0.6);
    vec3 c = mix(deep, a * mix(a, vec3(1.0), 0.35), smoothstep(0.0, 0.42, h));
    c = mix(c, mix(hot, a, 0.25), smoothstep(0.36, 0.82, h));
    return mix(c, vec3(1.0), 0.75 * smoothstep(0.78, 1.25, h));
}

// ------------------------------------------------------------------------------------------------ time
// How far this sub-frame is from the frame it belongs to: the beats and the drop are the frame's, u_time is not.
float within(){ return u_time - u_dt * round(u_time / u_dt); }
float dropAge(){ return u_hits[0].y > 0.003 ? u_hits[0].x : 99.0; }
float opening(){ return u_drop * (1.0 - 0.5 * sq(u_impact)); }
float wide(){ return sat(0.12 + 0.72 * u_energy + 0.28 * u_drop); }
// Each song has its own bird: how its tail curls and spreads, how its crest stands, how full its wings are.
vec4 breed(){ return fract(vec4(7.13, 13.7, 29.3, 53.9) * (u_seed + 0.137)); }

// How far it has burnt down, 0 .. 1: before a drop, and for good as the song ends. It starts half lit.
float burnt(){
    float leave = smoothstep(u_dur - 7.5, u_dur - 1.6, u_time), kindle = 0.45 * (1.0 - smoothstep(0.0, 5.0, u_time));
    return max(max(pow(u_build, 0.72), leave), kindle);
}

// ------------------------------------------------------------------------------------------------ the beat
// How far down the wings are, 0 up .. 1 down: a kick throws them down, and they are up again as the next one comes.
// x the shoulder, y the elbow, z the hand, w the feathers' ends: each a little later than the one before. `ago`: as it
// was then.
float beatAt(float ago){
    for(int i = 0; i < 12; i++){
        float t = u_strokes[i].x - ago, lasts = u_strokes[i].y;
        if(t < 0.0) continue;
        float down = clamp(0.36 * lasts, 0.11, 0.42);
        float x = t < down ? sin(0.5 * PI * t / down) : 0.5 + 0.5 * cos(PI * min((t - down) / max(lasts - down, 0.05), 1.0));
        return x * (0.42 + 0.58 * u_strokes[i].z) * (0.45 + 0.55 * smoothstep(0.24, 0.46, lasts));
    }
    return 0.0;
}
vec4 stroke(float ago){
    return vec4(beatAt(ago), beatAt(ago + 0.035), beatAt(ago + 0.080), beatAt(ago + 0.135)) * (0.60 + 0.40 * u_big);
}
float drum(){ return textureLod(u_spec, vec2(0.074, 0.002), 1.2).r; }

struct Wing { vec2 p0, p1, p2, p3; vec4 beat; float hand, arm; };
Wing pose(vec4 f){
    Wing w;
    float o = wide(), soar = 0.05 * sin(0.9 * u_clock) * (1.0 - 0.5 * o);
    float a1 = mix(0.72, 1.08, o) - 0.80 * f.x + soar;
    float a2 = mix(0.02, 0.56, o) - 0.86 * f.y + soar;
    float a3 = mix(-0.50, 0.44, o) - 0.90 * f.z + soar;
    w.p0 = vec2(0.09, 0.10);
    w.p1 = w.p0 + 0.29 * dirOf(a1);
    w.p2 = w.p1 + 0.37 * dirOf(a2);
    w.p3 = w.p2 + 0.29 * dirOf(a3);
    w.beat = f;
    w.arm = a2;
    w.hand = a3;
    return w;
}
vec2 bone(Wing w, float s){
    float x = clamp(3.0 * s, 0.0, 2.9999);
    int i = int(x);
    float t = x - float(i);
    vec2 a = i == 0 ? 2.0 * w.p0 - w.p1 : i == 1 ? w.p0 : w.p1, b = i == 0 ? w.p0 : i == 1 ? w.p1 : w.p2;
    vec2 c = i == 0 ? w.p1 : i == 1 ? w.p2 : w.p3, d = i == 0 ? w.p2 : i == 1 ? w.p3 : 2.0 * w.p3 - w.p2;
    return 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * (b - c) + d - a) * t * t * t);
}

vec3 churn(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).rgb * 2.0 - 1.0;
}
// Which way a feather points that grows at s, and how long it is without what it plays.
float fanOf(Wing w, float s){
    float o = wide(), a = mix(-1.80 + 0.35 * w.arm, w.hand - 0.05, pow(s, 1.55));
    return mix(a, w.hand - 0.30 - 0.9 * (1.0 - s), 0.45 * (1.0 - o) * smoothstep(0.0, 0.5, s));     // half shut when it is quiet
}
float lengthOf(float s){
    return mix(mix(0.36, 0.47, breed().w), 0.70, smoothstep(0.15, 0.90, s)) * (1.0 - 0.14 * smoothstep(0.90, 1.0, s)) * mix(0.66, 1.0, wide()) * (1.0 + 0.12 * opening());
}

#ifdef WF_VERTEX
// ------------------------------------------------------------------------------------------------ what there is
const int FLIGHT = 48 * 8192;                    // flight feathers, 24 a wing
const int COVERT = FLIGHT + 176 * 2048;          // three rows of shorter ones over their roots
const int SILK   = COVERT + 768 * 512;           // flame that leaves the feathers' ends
const int SOFT   = SILK + 98304;                 // soft fire
const int BREAST = SOFT + 120 * 1024;            // round the heart
const int HEAD   = BREAST + 160 * 512;           // neck, head and beak
const int CREST  = HEAD + 7 * 2048;
const int TAIL   = CREST + 7 * 16384;
const int FUSE   = TAIL + 256;
const int EMBER  = FUSE + 98304;
//                                                  the rest: the drop's sparks

// Air that rises and rolls: how it pushes what stands at p at time t.
vec2 air(vec2 p, float t){
    return churn(vec3(3.1 * p.x, 3.1 * p.y - 2.1 * t, 0.7 * t)).xy + 0.5 * churn(vec3(7.3 * p.x + 5.0, 7.3 * p.y - 4.6 * t, 1.3 * t + 9.0)).xy;
}

vec2 breeze(vec2 p, float t){
    return churn(vec3(2.3 * p.x, 2.3 * p.y - 1.3 * t, 0.5 * t)).xy + 0.22 * churn(vec3(5.9 * p.x + 5.0, 5.9 * p.y - 2.9 * t, 0.9 * t + 9.0)).xy;
}

// The camera: in front of the bird, swinging slowly to either side of it.
vec2 lens(vec3 q, out float k){
    float a = 0.16 * sin(0.21 * u_clock + TAU * u_seed);
    q.xz = rot(a) * q.xz;
    k = 3.6 / (3.6 - q.z);
    return q.xy * k;
}

// Burning. c: how far from the heart a piece is, 0 .. 1. Gives how much of it is still there (x), how it glows as the
// fire passes it (y), and carries it off once it has (d).
vec3 burn(float c, vec3 seed, float ago, inout vec2 at){
    float front = mix(1.24, 0.03, burnt()), x = c + 0.20 * (seed.x - 0.5) - front;
    float glow = exp(-sq(min(x, 0.0) / 0.055)) * smoothstep(1.2, 0.95, front), here = 1.0, cool = 0.0;
    if(x > 0.0){
        here = exp(-7.0 * x) * step(seed.y, 0.30 + 0.70 * exp(-16.0 * x));
        glow *= exp(-9.0 * x);
        cool = 1.0 - exp(-9.0 * x);
        here *= mix(1.0, smoothstep(1.0, 0.84, burnt()), smoothstep(0.05, 0.09, c));      // at the end only the heart's own ring stays
        at += x * (vec2(0.35 * (seed.x - 0.5), 0.35 + 0.7 * seed.z) + 0.9 * air(1.4 * at + 0.35 * seed.xy, u_time) + 0.25 * at);
    }
    // born again on the drop
    float a = dropAge() - ago;
    if(a < 2.0){
        float y = a / 0.20 - 0.80 * c + 0.30;
        float e = y <= 0.0 ? 0.0 : 1.0 - exp(-3.0 * y) * cos(3.6 * y);
        float open_ = mix(0.25, 1.0, e);
        at *= open_;
        here *= smoothstep(0.0, 0.25, y) * min(open_ * open_ * 1.2, 1.0);                 // folded, they lie on each other
        glow += 0.8 * exp(-3.4 * max(a, 0.0));
    }
    return vec3(here, glow, cool);
}

float pitchOf(float s){ return 0.05 + 0.87 * s; }
float note(float f, float age){                      // what is being played: attacks, over a little of the level
    float now = specAt(f, age / 4.267), was = specAt(f, (age + 0.07) / 4.267);
    return 0.35 * now * now * now + 1.4 * sat(now - was);
}

float nearBody(float s){ return mix(0.30, 1.0, smoothstep(0.0, 0.32, s)); }    // both wings, the breast and the tail meet here

// A flight feather of the right wing: where on the bone it grows, which way, how long.
void quill(Wing w, float s, float row, out vec2 root, out vec2 d, out float len, out float curve){
    root = bone(w, s);
    float fan = pow(s, 1.55), o = wide();
    d = dirOf(fanOf(w, s));
    len = lengthOf(s) * (0.84 + 0.34 * specSoft(pitchOf(s), 0.02, 3.0));
    curve = -0.10 - 0.16 * fan * (1.0 - o) + 0.75 * (w.beat.z - w.beat.w) * fan;
}

// A point of a feather: t along it, b across it (-1 .. 1).
vec2 vane(vec2 root, vec2 d, float len, float curve, float width, float t, float b){
    vec2 n = vec2(-d.y, d.x);
    float prof = smoothstep(0.0, 0.16, t) * sqrt(max(1.0 - pow(t, 5.0), 0.0));
    float side = width * prof * b * (b > 0.0 ? 0.62 : 1.0), slip = 1.7 * abs(side) + 0.5 * width * b * b * prof;
    float x = t + slip / len;
    return root + len * (x * d + curve * x * x * n) + side * n;
}

vec3 wings(int side, vec2 q, float z){ return vec3(side == 0 ? q.x : -q.x, q.y, z); }

void put(vec3 q, float size, vec3 l, out vec2 p, out float radius, out vec3 light){
    float k;
    p = lens(q, k);
    radius = size * k;
    light = l;
}

void flight(int id, out vec2 p, out float radius, out vec3 light){
    int feather = id / 8192, j = id % 8192, side = feather & 1, i = feather / 2;
    float s = (float(i) + 0.7) / 24.0, t, b, spine = 0.0, strand = 1.0;
    vec3 h = hash33(vec3(id, 3, 7));
    Wing w = pose(stroke(0.0));
    vec2 root, d;
    float len, curve;
    quill(w, s, 0.0, root, d, len, curve);
    if(j < 512){ t = (float(j) + h.x) / 512.0; b = 0.0; spine = 1.0; }
    else {
        int k = (j - 512) / 60, m = (j - 512) % 60;
        vec2 own = hash22(vec2(k, feather));
        t = 0.02 + 0.97 * (float(k / 2) + 0.5 + 1.6 * (own.x - 0.5)) / 64.0;
        b = (float(m) + h.x) / 60.0 * ((k & 1) == 0 ? 1.0 : -1.0);
        strand = 0.35 + 1.3 * own.y * own.y;
    }
    t = sat(t);
    vec2 q = vane(root, d, len, curve, 0.044 + 0.012 * (1.0 - s), t, b);
    float c = 0.10 + 0.52 * s + 0.38 * t;
    float loose = sq(t) * (0.35 + 0.65 * abs(b));                                    // the ends are flame already
    q += (0.016 + 0.040 * loose) * loose * air(q + 0.3 * vec2(side), u_time) * (0.6 + 0.8 * u_energy);
    vec3 fire = burn(c, h, 0.0, q);
    float f = pitchOf(s), n = note(f, 0.42 * t);
    float crowd = mix(1.0, 0.25 + 0.75 * smoothstep(0.0, 0.45, t), smoothstep(0.55, 0.95, s));       // the hand's feathers share a root
    float heat = 0.58 - 0.38 * t - 0.14 * abs(b) + 0.30 * n + 0.08 * spine + 0.22 * fire.y - 0.45 * fire.z;
    float gain = mix(0.040, 0.030, t) * strand * (1.0 - 0.55 * abs(b)) + 0.30 * n * (0.35 + 0.65 * (1.0 - abs(b))) + 0.035 * fire.y;
    gain *= (0.55 + 0.45 * u_energy + 0.45 * opening()) * mix(1.0, 1.5, spine) * crowd * nearBody(s);
    put(wings(side, q, -0.10 - 0.16 * t + 0.10 * s + 0.20 * s * w.beat.z), 0.0013, flame(heat, 0.75 * s) * gain * fire.x, p, radius, light);
}

void covert(int id, out vec2 p, out float radius, out vec3 light){
    int feather = id / 2048, j = id % 2048, side = feather & 1, i = feather / 2;       // 88 a wing: 24, 28, 36
    float row = i < 24 ? 0.0 : i < 52 ? 1.0 : 2.0, many = i < 24 ? 24.0 : i < 52 ? 28.0 : 36.0;
    float s = (float(i < 24 ? i : i < 52 ? i - 24 : i - 52) + 0.5) / many, t, b, spine = 0.0;
    vec3 h = hash33(vec3(id, 4, 7));
    Wing w = pose(stroke(0.0));
    vec2 root, d;
    float len, curve;
    quill(w, s, row, root, d, len, curve);
    len *= row == 0.0 ? 0.46 : row == 1.0 ? 0.25 : 0.12;
    if(j < 128){ t = (float(j) + h.x) / 128.0; b = 0.0; spine = 1.0; }
    else {
        int k = (j - 128) / 48, m = (j - 128) % 48;
        t = 0.05 + 0.95 * (float(k / 2) + 0.5) / 20.0;
        b = (float(m) + h.x) / 48.0 * ((k & 1) == 0 ? 1.0 : -1.0);
    }
    vec2 q = vane(root, d, len, curve, row == 0.0 ? 0.040 : row == 1.0 ? 0.030 : 0.019, t, b);
    q += 0.010 * sq(t) * air(q, u_time);
    vec3 fire = burn(0.05 + 0.50 * s + 0.12 * t, h, 0.0, q);
    float n = note(pitchOf(s), 0.12 * t);
    float heat = 0.64 - 0.26 * t - 0.18 * abs(b) + 0.25 * n + 0.22 * fire.y - 0.45 * fire.z;
    float gain = 0.030 * (1.0 - 0.5 * abs(b)) * (0.4 + 0.9 * t) + 0.12 * n + 0.04 * fire.y;
    gain *= (0.55 + 0.45 * u_energy + 0.45 * opening()) * mix(1.0, 0.45, smoothstep(0.55, 0.95, s)) * mix(0.55, 1.0, smoothstep(0.0, 0.3, s));
    put(wings(side, q, -0.05 * t + 0.10 * s + 0.20 * s * w.beat.z), 0.0013, flame(heat, 0.6 * s) * gain * fire.x, p, radius, light);
}

// Where flame that left a feather `born` seconds ago is after `ago` in the air: it left it where the wing stood then.
vec2 blown(float s, float t, float b, float born, float ago, float own){
    Wing w = pose(stroke(born));
    vec2 d;
    vec2 root;
    float len, curve;
    quill(w, s, 0.0, root, d, len, curve);
    vec2 q = vane(root, d, len, curve, 0.044, t, b);
    vec2 go = 0.34 * d + vec2(0.0, 0.26);
    q += ago * go * (0.7 + 0.6 * own);
    return q + 0.24 * ago * breeze(q - 0.25 * ago * go, u_time - 0.55 * ago);
}

void silk(int id, out vec2 p, out float radius, out vec3 light){
    int line = id / 512, side = line & 1;
    vec3 h = hash33(vec3(line, 5, 7)), g = hash33(vec3(id, 5, 8));
    float s = (float(line / 2) + 0.5) / 384.0, life = (0.40 + 0.55 * h.z) * mix(0.55, 1.0, wide()) * (1.0 + 0.45 * opening());
    float x = (float(id % 512) + g.x) / 512.0, ago = x * life;
    float t = 0.62 + 0.40 * h.x, b = 1.6 * (h.y - 0.5);
    vec2 q = blown(s, t, b, ago, ago, h.x), next = blown(s, t, b, ago + life / 512.0, ago + life / 512.0, h.x);
    float apart = length(next - q), thin = min(0.0011 / max(apart, 1e-5), 1.0);        // where the wing was fast its trail is stretched
    vec3 fire = burn(0.30 + 0.62 * s, h, ago, q);
    float n = note(pitchOf(s), 0.40 + ago);
    float lick = smoothstep(0.30, 0.75, 0.5 + 0.5 * churn(vec3(11.0 * s, 5.0 * ago - 6.0 * u_time, h.y * 40.0)).x);
    float heat = 0.46 - 0.46 * x + 0.20 * n + 0.2 * fire.y;
    float gain = (0.026 + 0.17 * n) * thin * lick * sq(1.0 - x) * (0.45 + 0.55 * u_energy + 0.6 * opening()) * (1.0 - 0.7 * u_build);
    put(wings(side, q, -0.22 + 0.10 * s), 0.0013 + 0.0014 * x, flame(heat, 0.8 * s) * gain * fire.x, p, radius, light);
}

void soft(int id, out vec2 p, out float radius, out vec3 light){
    vec3 h = hash33(vec3(id, 6, 7));
    float life = 0.55 + 0.65 * h.x, turnN = floor(u_time / life + h.y), ago = (u_time / life + h.y - turnN) * life;
    vec3 r = hash33(vec3(id, turnN, 61)), g = hash33(vec3(id, turnN, 62));
    float s = r.x, t = sqrt(r.y), x = ago / life;
    vec2 q = blown(s, t, 2.0 * r.z - 1.0, max(ago - within(), 0.0), ago, g.x);
    vec3 fire = burn(0.10 + 0.52 * s + 0.38 * t, g, ago, q);
    float n = note(pitchOf(s), ago + 0.4 * t);
    float heat = 0.60 - 0.60 * x + 0.3 * n + 0.3 * fire.y;
    float gain = (0.006 + 0.030 * n) * nearBody(s) * smoothstep(0.0, 0.12, x) * sq(1.0 - x) * (0.4 + 0.6 * u_energy + 0.7 * opening());
    put(wings(id & 1, q, -0.2 + 0.25 * (g.z - 0.5)), 0.0050 + 0.012 * x, flame(heat, 0.7 * s) * gain * fire.x, p, radius, light);
}

void breast(int id, out vec2 p, out float radius, out vec3 light){
    int feather = id / 1024, j = id % 1024, ring = feather / 40;
    vec3 h = hash33(vec3(id, 8, 7)), g = hash33(vec3(feather, 8, 9));
    float a = TAU * (float(feather % 40) + 0.5 * float(ring) + 0.3 * (g.x - 0.5)) / 40.0, t, b;
    float R = u_disc.z / placed();
    vec2 out_ = dirOf(a), root = out_ * R * (0.96 - 0.03 * float(ring));
    float down = 0.5 - 0.5 * out_.y;
    vec2 d = normalize(out_ + vec2(0.55 * out_.x, -0.55) * (1.0 - 0.6 * down) + 0.12 * vec2(sin(1.3 * u_clock + 9.0 * g.y), 0.0));
    float len = (0.075 + 0.045 * float(ring)) * (0.75 + 0.5 * g.z) * (0.8 + 0.5 * u_bass);
    if(j < 64){ t = (float(j) + h.x) / 64.0; b = 0.0; }
    else {
        int k = (j - 64) / 40, m = (j - 64) % 40;
        t = 0.05 + 0.95 * (float(k / 2) + 0.5) / 12.0;
        b = (float(m) + h.x) / 40.0 * ((k & 1) == 0 ? 1.0 : -1.0);
    }
    vec2 q = vane(root, d, len, 0.25 * (out_.x > 0.0 ? -1.0 : 1.0), 0.020, t, b);
    q += 0.035 * sq(t) * air(1.6 * q, u_time);
    vec3 fire = burn(0.02 + 0.10 * t, h, 0.0, q);
    float beat = sat(drum() - 0.35);
    float heat = 0.72 - 0.50 * t - 0.2 * abs(b) + 0.25 * beat + 0.2 * sq(u_build);
    float gain = (0.045 + 0.08 * beat * u_big + 0.08 * sq(u_build)) * (1.0 - 0.5 * abs(b)) * (1.0 - 0.5 * t);
    put(vec3(q, 0.02), 0.0014, flame(heat, 0.0) * gain * fire.x, p, radius, light);
}

vec2 along(vec2 c[9], float t){
    float x = clamp(8.0 * t, 0.0, 7.9999);
    int i = int(x);
    float f = x - float(i);
    vec2 b = c[i], d = c[i + 1], a = i > 0 ? c[i - 1] : 2.0 * b - d, e = i < 7 ? c[i + 2] : 2.0 * d - b;
    return 0.5 * (2.0 * b + (d - a) * f + (2.0 * a - 5.0 * b + 4.0 * d - e) * f * f + (3.0 * (b - d) + e - a) * f * f * f);
}
float facing(){ return u_seed < 0.5 ? 1.0 : -1.0; }
// The head nods with the beat and looks round; on a drop it is thrown back.
vec2 nod(vec2 q, vec4 f){
    float k = smoothstep(0.14, 0.42, q.y);
    float a = 0.05 * sin(0.5 * u_clock) + 0.10 * f.y - 0.05 + 0.10 * opening() - 0.16 * u_build;
    vec2 c = vec2(0.0, 0.16);
    q = c + rot(-a * k) * (q - c);
    return vec2(q.x * facing(), q.y);
}

void head(int id, out vec2 p, out float radius, out vec3 light){
    const vec2 nape[9] = vec2[9](vec2(-0.125, 0.13), vec2(-0.085, 0.235), vec2(-0.066, 0.315), vec2(-0.056, 0.385), vec2(-0.036, 0.440),
                                 vec2(0.002, 0.468), vec2(0.044, 0.462), vec2(0.086, 0.442), vec2(0.118, 0.398));
    const vec2 throat[9] = vec2[9](vec2(0.125, 0.13), vec2(0.082, 0.225), vec2(0.040, 0.300), vec2(0.016, 0.360), vec2(0.018, 0.395),
                                   vec2(0.038, 0.408), vec2(0.062, 0.412), vec2(0.090, 0.416), vec2(0.118, 0.398));
    int line = id / 512;
    vec3 h = hash33(vec3(id, 9, 7)), g = hash33(vec3(line, 9, 8));
    float a = (float(line) + 0.5) / 160.0, t = (float(id % 512) + h.x) / 512.0;
    a = 0.5 - 0.5 * cos(PI * a);
    vec2 q = mix(along(nape, t), along(throat, t), a);
    float beak = smoothstep(0.735, 0.765, t), rim = sq(2.0 * a - 1.0);
    float tuft = fract(t * 15.0 + 2.0 * abs(a - 0.5) + 0.35 * g.x);                       // small feathers, row on row
    q.x -= (1.0 - beak) * 0.007 * tuft * (1.0 - a);
    vec2 e = q - vec2(0.036, 0.437);
    e = rot(-0.25) * e;
    float eye = length(e * vec2(1.0, 1.5));
    vec4 f = stroke(0.0);
    bool iris = id % 64 == 0;
    q = nod(iris ? vec2(0.037, 0.4372) + 0.0035 * (h.yz - 0.5) : q, f);
    vec3 fire = burn(iris ? 0.16 : 0.09 + 0.10 * t, h, 0.0, q);
    float gain = 0.010 + 0.022 * rim * rim + 0.020 * tuft * (1.0 - beak) + 0.012 * beak;
    gain *= smoothstep(0.0, 0.25, t) * smoothstep(0.010, 0.016, eye);
    float heat = 0.40 + 0.22 * tuft + 0.30 * rim * rim + 0.30 * beak;
    if(iris){ gain = 0.12; heat = 1.2; }
    put(vec3(q, 0.05), 0.0012, flame(heat, 0.0) * gain * (0.7 + 0.3 * u_energy + 0.3 * opening()) * fire.x, p, radius, light);
}

void crest(int id, out vec2 p, out float radius, out vec3 light){
    int feather = id / 2048, j = id % 2048;
    vec3 h = hash33(vec3(id, 10, 7));
    float i = float(feather) / 6.0, t, b;
    if(j < 512){ t = (float(j) + h.x) / 512.0; b = 0.0; }
    else {
        int k = (j - 512) / 48, m = (j - 512) % 48;
        t = 0.30 + 0.70 * (float(k / 2) + 0.5) / 16.0;
        b = (float(m) + h.x) / 48.0 * ((k & 1) == 0 ? 1.0 : -1.0);
    }
    vec4 f = stroke(0.02 + 0.10 * t);
    vec2 root = mix(vec2(0.012, 0.466), vec2(-0.050, 0.395), i);
    vec4 own = breed();
    vec2 d = dirOf(mix(mix(1.55, 2.25, own.y), mix(2.55, 3.05, own.y), i) + 0.10 * sin(1.1 * u_clock + 2.0 * i + 2.5 * t));
    float len = mix(0.20, 0.13, abs(2.0 * i - 0.7)) * mix(0.80, 1.35, own.w) * (0.85 + 0.35 * u_high + 0.25 * opening());
    vec2 q = vane(root, d, len, mix(0.10, 0.55, own.z) - 0.25 * f.w, 0.012 + 0.010 * smoothstep(0.6, 0.9, t), t, b);
    q += 0.020 * sq(t) * air(1.5 * q, u_time);
    q = nod(q, f);
    vec3 fire = burn(0.18 + 0.14 * t, h, 0.0, q);
    float n = note(0.55 + 0.4 * i, 0.15 * t);
    float gain = 0.055 * (1.0 - 0.45 * abs(b)) * (0.6 + 0.8 * smoothstep(0.6, 0.95, t)) + 0.20 * n;
    put(vec3(q, 0.03), 0.0012, flame(0.70 - 0.35 * t + 0.3 * n, 0.4) * gain * fire.x, p, radius, light);
}

// A tail plume, -3 .. 3: the middle one is the longest and carries the fuse.
vec2 plume(float i, float t, float ago, vec4 f, out vec2 d){
    float side = i == 0.0 ? 0.0 : sign(i), o = wide();
    vec4 own = breed();
    float a = -0.5 * PI + i * mix(0.13, 0.24, o) * mix(0.70, 1.20, own.x), len = (i == 0.0 ? 0.80 : 0.86 - mix(0.05, 0.13, own.y) * abs(i)) * mix(0.80, 1.0, o);
    vec2 q = vec2(0.030 * i, -0.17);
    float x = 0.0;
    d = dirOf(a);
    for(int k = 0; k < 6; k++){
        float m = (float(k) + 0.5) / 6.0 * t;
        float bend = side * (0.55 + 0.30 * abs(i)) * m * m * mix(0.5, 2.1, own.z) + (0.22 + 0.10 * abs(i)) * sin(5.0 * m - 1.7 * (u_clock - ago) + 1.9 * i) * m + 0.35 * side * f.w * m;
        d = dirOf(a + bend);
        q += len * t / 6.0 * d;
    }
    return q;
}
void tail(int id, out vec2 p, out float radius, out vec3 light){
    int feather = id / 16384, j = id % 16384;
    float i = float(feather) - 3.0, t, b, strand = 1.0, longer = 1.0;
    vec3 h = hash33(vec3(id, 11, 7));
    if(j < 1024){ t = (float(j) + h.x) / 1024.0; b = 0.0; }
    else {
        int k = (j - 1024) / 60, m = (j - 1024) % 60;
        vec2 own = hash22(vec2(k, feather + 90));
        t = 0.02 + 0.97 * (float(k / 2) + 0.5 + 2.0 * (own.x - 0.5)) / 128.0;
        b = (float(m) + h.x) / 60.0 * ((k & 1) == 0 ? 1.0 : -1.0);
        strand = 0.30 + 1.4 * own.y * own.y;
        longer = 0.65 + 0.6 * fract(own.x * 7.0 + own.y);
    }
    t = sat(t);
    vec4 f = stroke(0.05 + 0.20 * t);
    vec2 d, q = plume(i, t, 0.0, f, d), n2 = vec2(-d.y, d.x);
    float eye = bell((t - 0.90) / 0.06);
    float w = 0.014 + 0.030 * sin(PI * pow(t, 0.8)) + 0.020 * eye;
    q += w * longer * (b * n2 + 2.2 * abs(b) * d);
    q += 0.050 * sq(t) * (0.3 + 0.7 * abs(b)) * air(1.3 * q, u_time);
    vec3 fire = burn(0.14 + 0.80 * t, h, 0.0, q);
    if(i == 0.0 && b == 0.0){ fire.x = max(fire.x, 0.30 * smoothstep(0.5, 1.5, dropAge())); }
    float n = note(0.04 + 0.05 * abs(i), 0.55 * t);
    float heat = 0.66 - 0.42 * t - 0.2 * abs(b) + 0.25 * n + 0.4 * eye * (1.0 - abs(b)) + 0.2 * fire.y - 0.4 * fire.z;
    float gain = (0.028 + 0.020 * (1.0 - t)) * strand * (1.0 - 0.6 * abs(b)) + 0.10 * n + 0.05 * eye + 0.04 * fire.y;
    gain *= mix(0.30, 1.0, smoothstep(0.02, 0.24, t)) * (b == 0.0 ? 1.6 : 1.0) * (0.55 + 0.45 * u_energy + 0.4 * opening());
    put(vec3(q, -0.05 - 0.10 * abs(i)), 0.0013, flame(heat, 0.25 * abs(i)) * gain * fire.x, p, radius, light);
}

// The fuse: it burns along the middle plume, from its end to the heart, once a song.
void fuse(int id, out vec2 p, out float radius, out vec3 light){
    float t = mix(0.97, 0.06, progress()), x = float(id) / 255.0;
    vec3 h = hash33(vec3(id, 12, 7));
    vec4 f = stroke(0.05 + 0.20 * t);
    vec2 d, q = plume(0.0, t, 0.0, f, d);
    float gain = id == 0 ? 1.6 : 0.10 * (1.0 - x), size = id == 0 ? 0.0055 : 0.0012;
    if(id > 0){                                                                 // its own small sparks
        float life = 0.35 + 0.5 * h.x, y = fract(u_time / life + h.y);
        vec3 r = hash33(vec3(id, floor(u_time / life + h.y), 121));
        q += y * life * (0.16 * (r.xy - 0.5) + vec2(0.0, 0.05));
        gain = 0.35 * sq(1.0 - y);
    }
    put(vec3(q, 0.04), size, mix(dye(C_HOT), vec3(1.0), 0.5) * gain, p, radius, light);
}

// Embers: most leave the wings and are carried up, a few come up from below, far away or close to the lens. Four points
// each, one behind the other, so that a fast one is a streak. More the louder it is, and thick while the bird burns down.
void ember(int id, out vec2 p, out float radius, out vec3 light){
    int e = id / 4;
    float behind = float(id % 4);
    vec3 h = hash33(vec3(e, 13, 7));
    bool wing = h.z < 0.70;
    float life = wing ? 1.0 + 1.7 * h.x : 3.0 + 3.5 * h.x, c = u_time / life + h.y, turnN = floor(c), y = c - turnN;
    float born = y * life, ago = max(born - 0.0083 * behind, 0.0), then = max(born - within(), 0.0);
    vec3 r = hash33(vec3(e, turnN, 131)), g = hash33(vec3(e, turnN, 132));
    float amount = smoothstep(0.0, 0.05, (wing ? 0.02 + 0.22 * u_energy + 0.40 * u_drop + 1.1 * burnt() * (1.0 - u_drop) : 0.03 + 0.10 * u_energy + 0.10 * u_drop) - g.x);
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    if(amount <= 0.0) return;
    vec2 q;
    float z, big = pow(g.y, 5.0), size = 0.0010 + 0.0020 * big;
    if(wing){
        float s = mix(0.10, 1.0, pow(r.x, 0.8)), t = 0.35 + 0.70 * sqrt(r.y);
        float left = 0.10 + 0.52 * s + 0.38 * t - mix(1.24, 0.03, burnt());      // most where the fire is eating
        amount *= smoothstep(0.16, -0.02, left) * mix(1.0, 0.25 + 1.6 * bell(left / 0.20), smoothstep(0.0, 0.3, burnt()));
        q = blown(s, t, 1.4 * (r.z - 0.5), then, ago, g.z);
        q += vec2(0.0, 0.06 * ago + 0.07 * ago * ago) + 0.16 * min(ago, 1.5) * breeze(0.8 * q + g.xz, 0.4 * u_time);
        if(dropAge() < min(born, 4.0)) amount *= 0.25;
        if(r.z * 7.0 - floor(r.z * 7.0) < 0.5) q.x = -q.x;
        z = -0.4 + 1.2 * (g.z - 0.3);
    } else {
        z = -1.8 + 4.0 * r.z;
        q = vec2((2.0 * r.x - 1.0) * 2.0, -1.2 + 1.5 * r.y);
        q += vec2(0.10 * (g.z - 0.5), 0.14 + 0.25 * g.z) * ago + 0.20 * air(0.5 * q + g.xz, 0.16 * u_time) * min(ago, 1.6);
    }
    float k = 3.6 / (3.6 - z), blur = sq(max(z - 0.7, 0.0) / 1.4), soft_ = size * k + 0.013 * blur;
    p = q * k;
    float tw = 0.6 + 0.4 * sin(u_time * (5.0 + 11.0 * h.x) + TAU * g.z);
    radius = soft_;
    light = flame(0.50 - 0.40 * y + 0.35 * big, r.y) * amount * smoothstep(0.0, 0.06, y) * (1.0 - y) * tw * (0.14 + 0.9 * big) * max(sq(size * k / soft_), 0.02) * (1.0 - 0.22 * behind);
}

// The storm of the drop: sparks thrown out of the heart, that slow in the air, fall and are blown about.
void storm(int id, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    vec3 h = hash33(vec3(id / 4, 14, 7)), g = hash33(vec3(id / 4, 14, 8));
    float life = 0.7 + 3.4 * h.x * h.x, a = dropAge();
    if(a > life) return;
    a = max(a + within() - 0.00052 * float(id % 4), 0.0);
    float th = TAU * g.x, up = 2.0 * g.y - 1.0;
    vec3 d = vec3(sqrt(1.0 - up * up) * vec2(cos(th), sin(th)), up);
    float speed = 0.5 + 2.6 * h.y * h.y, drag = 1.9;
    float far = speed * (1.0 - exp(-drag * a)) / drag;
    vec3 q = d * (0.12 + far);
    q.y += 0.10 * a - 0.11 * a * a * h.z;
    q.xy += 0.22 * min(a, 1.5) * air(0.8 * q.xy, 0.3 * u_time);
    float x = a / life, k;
    p = lens(q, k);
    radius = (0.0013 + 0.0012 * g.z) * k;
    float tw = 0.6 + 0.4 * sin(u_time * (9.0 + 20.0 * g.z) + TAU * h.z);
    light = flame(0.86 - 0.75 * x, h.z) * sq(1.0 - x) * tw * (0.12 + 1.5 * pow(g.z, 5.0)) * (0.06 + 0.94 * smoothstep(0.10, 0.80, a));
}

void particle(int id, out vec2 p, out float radius, out vec3 light){
    if(id < FLIGHT) flight(id, p, radius, light);
    else if(id < COVERT) covert(id - FLIGHT, p, radius, light);
    else if(id < SILK) silk(id - COVERT, p, radius, light);
    else if(id < SOFT) soft(id - SILK, p, radius, light);
    else if(id < BREAST) breast(id - SOFT, p, radius, light);
    else if(id < HEAD) head(id - BREAST, p, radius, light);
    else if(id < CREST) crest(id - HEAD, p, radius, light);
    else if(id < TAIL) tail(id - CREST, p, radius, light);
    else if(id < FUSE) fuse(id - TAIL, p, radius, light);
    else if(id < EMBER) ember(id - FUSE, p, radius, light);
    else storm(id - EMBER, p, radius, light);
    p = u_disc.xy + placed() * p;
    radius *= placed();
}

#else
// ------------------------------------------------------------------------------------------------ the place
float n3(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).r;
}

// Where a place is on the right wing: s along the bone, y how far out along the feather that passes there (1 its end).
vec2 onWing(Wing w, vec2 q){
    float s0 = 0.0, g0 = 0.0, s = -1.0, y = 9.0;
    for(int i = 0; i <= 10; i++){
        float s1 = float(i) / 10.0 * 1.12 - 0.06;
        vec2 r = q - bone(w, sat(s1)), d = dirOf(fanOf(w, sat(s1)) + 0.5 * (s1 - sat(s1)) * 6.0);
        float g1 = r.x * d.y - r.y * d.x;
        if(i > 0 && g0 * g1 <= 0.0){
            float m = mix(s0, s1, g0 / (g0 - g1 + 1e-6));
            float l = dot(q - bone(w, sat(m)), dirOf(fanOf(w, sat(m)))) / lengthOf(sat(m));
            if(l > -0.12 && l < y){ y = l; s = m; }
        }
        s0 = s1; g0 = g1;
    }
    return vec2(s, y);
}

// The fire on a wing: sheets of flame that run out along the feathers and tear off their ends.
vec3 sheet(Wing w, vec2 q, float side){
    vec3 a = churn(vec3(3.4 * q.x + 17.0 * side, 3.4 * q.y - 1.9 * u_time, 0.5 * u_time));
    vec2 at = onWing(w, q + 0.050 * a.xy + 0.018 * churn(vec3(9.0 * q.x, 9.0 * q.y - 5.0 * u_time, 1.1 * u_time + 4.0)).xy);
    float s = at.x, y = at.y;
    if(y > 1.9) return vec3(0.0);
    float level = specSoft(0.05 + 0.87 * sat(s), max(y, 0.0) * 0.42 / 4.267, 2.6);
    vec3 r = vec3(7.0 * s + 31.0 * side, 1.7 * y - 2.0 * u_time, 0.45 * u_time);
    float f1 = n3(r), f2 = 1.0 - abs(2.0 * n3(r * vec3(2.7, 1.7, 1.7) + 5.0) - 1.0), f3 = 1.0 - abs(2.0 * n3(r * vec3(6.3, 3.1, 2.9) + 11.0) - 1.0);
    float f = 0.52 * f1 + 0.30 * f2 * f2 + 0.18 * f3 * f3;
    float reach = 1.0 + 0.30 * u_energy + 0.25 * opening();
    float front = mix(1.45, -0.05, burnt()), age = dropAge();
    if(age < 1.0) front = min(front, (age / 0.20 + 0.30) / 0.80 * 1.05);
    float left = smoothstep(0.10, -0.10, 0.10 + 0.52 * s + 0.38 * y - front) * smoothstep(0.09, 0.26, age);   // feathers first
    float body = smoothstep(-0.10, 0.10, y) * smoothstep(-0.06, 0.02, s) * smoothstep(1.06, 0.98, s) * left;
    float h = (1.0 - y / reach) * 0.62 + 2.5 * (f - 0.45) + 0.20 * level;
    float lit = sq(smoothstep(0.0, 1.25, h)) * body * smoothstep(1.62, 1.15, y);
    return flame(0.02 + 0.36 * h, 0.7 * sat(s)) * lit * (0.045 + 0.085 * u_energy + 0.065 * opening() + 0.16 * level * level);
}

// The noise has a grain along its axes: each size of it is turned another way, or the smoke has straight edges.
const mat3 TILT = mat3(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
float billow(vec3 p){                                 // rounded heads with creases between them
    p = TILT * p;
    vec3 p2 = TILT * p, p3 = TILT * p2;
    float a = 1.0 - abs(2.0 * n3(p * 1.6) - 1.0), b = 1.0 - abs(2.0 * n3(p2 * 3.7 + 3.0) - 1.0), c = 1.0 - abs(2.0 * n3(p3 * 8.3 + 8.0) - 1.0);
    return 1.0 - (0.52 * a * a + 0.28 * b * b + 0.13 * c * c + 0.07 * n3(p * 19.0 + 2.0)) * 1.10;
}

// Smoke behind the bird, lit by it: thick below, torn columns above; it thickens as the bird burns.
vec4 smoke(vec2 q, vec3 glow, float heart){
    float T = 0.0, through = 1.0, rise = 0.16 * u_time + 0.30 * u_clock, thick = 0.62 + 0.25 * u_energy + 0.35 * u_build;
    vec3 sum = vec3(0.0);
    float jit = fract(ign(gl_FragCoord.xy) + 2.0 * within() / u_dt), age = dropAge();
    vec2 to = normalize(vec2(0.0, 0.05) - q + 1e-4);
    float r = length(q), shock = 2.6 * (1.0 - exp(-1.5 * age));
    for(int i = 0; i < 12; i++){
        float z = (float(i) + jit) / 12.0;                                          // 0 near .. 1 far
        vec3 at = vec3(q * (1.5 + 0.9 * z), 1.5 * z + 7.0 * u_seed);
        at.y -= rise;
        at += 0.20 * churn(TILT * at * 1.7 + 20.0);
        float d = billow(at);
        float need = 0.47 - 0.15 * smoothstep(0.1, -0.9, q.y) - 0.06 * smoothstep(0.5, 1.7, abs(q.x)) - 0.05 * u_build;
        need += 0.10 * bell((r - shock) / 0.22) * exp(-1.2 * age);
        float den = smoothstep(need, need + 0.10, d) * thick;
        if(den > 0.003){
            float lit = sat(0.35 + 5.5 * (d - billow(at + 0.055 * vec3(to, -0.6))));  // thinner toward the light: lit
            sum += through * den * 0.135 * glow * (1.0 - 0.75 * z) * (0.05 + 1.35 * lit * lit);
            through *= exp(-0.55 * den);
        }
    }
    return vec4(sum, through);
}

vec4 scene(vec2 p, vec2 uv){
    vec2 q = (p - u_disc.xy) / placed();
    float px = 2.0 / u_res.y / placed(), R = u_disc.z / placed(), r = length(q), open_ = opening(), e = u_energy, age = dropAge();
    Wing w = pose(stroke(0.0));
    float turn_ = 0.16 * sin(0.21 * u_clock + TAU * u_seed);                          // as lens() turns the bird
    vec2 m = vec2(abs(q.x) / cos(turn_), q.y);
    float side = q.x < 0.0 ? 1.0 : 0.0, there = 1.0 - 0.80 * burnt();
    if(age < 1.0) there *= smoothstep(-0.05, 0.30, age);

    // what the bird throws on the smoke: slow, so that the picture does not pulse
    float arm = min(sdSeg(m, w.p0, w.p1), min(sdSeg(m, w.p1, w.p2), sdSeg(m, w.p2, w.p3)));
    vec2 fanAt = m - (0.5 * (w.p2 + w.p3) + vec2(0.05, -0.12));
    float wl = there * (0.50 / (1.0 + sq(arm / 0.24)) + 0.45 * exp(-dot(fanAt, fanAt) / 0.30));
    float hl = 0.55 / (1.0 + sq(max(r - R, 0.0) / 0.20)) * (0.7 + 0.8 * sq(burnt()) + 0.8 * open_);
    float power = 0.35 + 0.65 * e + 0.75 * open_ + 1.2 * exp(-3.0 * age);
    vec3 glow = (flame(0.30, 0.55) * wl + flame(0.42, 0.0) * hl) * power + flame(0.10, 0.4) * 0.030 * (0.5 + e);

    // the sky: the cover's own light, far out of focus
    float asp = u_res.x / u_res.y, fit = mix(asp, 1.0, u_cover_fit) * 1.06;
    vec3 art = art_cap(art_soft(p / (2.0 * fit) + 0.5, 6.0) * art_gain(0.016), 0.045);
    vec3 own = mix(dye(C_LOW), dye(C_MID), 0.3) * 0.012;
    vec3 sky = mix(own, art, u_has_art);
    sky = mix(sky, luma(sky) * dye(C_MID) / max(luma(dye(C_MID)), 0.05), 0.40);
    sky *= (0.55 + 0.55 * e + 0.2 * u_drop) * (1.0 - 0.45 * u_build) * exp(-0.55 * dot(p * vec2(0.62, 0.95), p * vec2(0.62, 0.95)));

    vec4 s = smoke(q, glow, hl);
    vec3 col = C_BG * 0.08 + sky * s.w + s.rgb;

    // fire
    col += sheet(w, m, side);
    // the heart
    float hb = u_kick * u_big, away = max(r - R, 0.0);
    col += flame(0.62, 0.0) * exp(-away / 0.040) * (0.06 + 0.10 * u_bass + 0.35 * hb + 0.55 * sq(u_build) + 0.35 * u_impact);
    col += flame(0.45, 0.0) * exp(-away / 0.17) * (0.012 + 0.03 * u_bass + 0.07 * hb + 0.14 * sq(u_build) + 0.26 * u_impact);
    // the drop: a ball of fire, and the front it drives before it
    if(age < 1.6){
        float n = n3(vec3(q * 5.0, 3.0 * age)) * 0.6 + n3(vec3(q * 11.0, 5.0 * age)) * 0.4;
        float ball = 0.16 + 1.25 * (1.0 - exp(-3.2 * age));
        float h = 1.0 - r / ball + 0.9 * (n - 0.5);
        col += flame(0.18 + 0.62 * h, 0.2) * smoothstep(0.0, 0.5, h) * exp(-4.6 * age) * 0.26;
        float f = 2.6 * (1.0 - exp(-1.5 * age));
        col += flame(0.55, 0.5) * bell((r - f) / (0.010 + 0.10 * age)) * exp(-3.4 * age) * 0.40 * sq(0.25 + 1.3 * n);
    }
    return vec4(max(col, 0.0), 1.0);
}
#endif
