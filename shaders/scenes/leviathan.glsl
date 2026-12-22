/* meta
{"title": "Leviathan", "family": "nature", "roles": ["pick"], "energy": 2, "mood": [0.50, 0.38],
 "demo_palette": "deepsea", "affinity": ["leviathan", "whale"],
 "disc": [0.0, 0.50, 0.20], "rings": ["none"], "particles": 756000,
 "clock": [0.45, 0.0, 1.35], "hit_soft": 0.3, "ring_soft": 0.6, "soft_rise": 0.0,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.5},
 "post": {"bloom": 0.66, "threshold": 0.72, "vignette": 0.42, "ca": 0.18, "grain": 0.45, "punch": 0.30, "punch_impact": 0.45, "flash": 0.08}}
*/
// Leviathan. A night sea with a pane of glass standing in it: over the water the sky, under it the deep, and in both a
// whale made of light. The cover is the moon.
//
// What the song does here:
//   the notes      run along her as lines of light, from her head to her tail in FLOW seconds: the lowest in the grooves of
//                  her throat, the highest on her back. The small stars on her skin and fins each wait for one pitch.
//   the kicks      are the beats of her tail (u_strokes: the beat knows when the next one comes, so she is never caught
//                  half way), and over the water each one sends a ring across the sea.
//   the sound      itself is the water's line in the glass, the left channel on the left, the right one on the right.
//   a build        takes her down out of sight. She turns in the deep, and what is seen first is her light behind her.
//   a drop         is the leap. Her nose reaches the surface as it begins, never sooner or later: the way up is told by
//                  u_build and the leap by the seconds since, and both say SURFACING and STEEP where they meet. Then she
//                  swims in the sky with others behind her, over her own reflection, and sinks back when it is over.
//   the song's way is her calf's: it starts behind her tail and ends beside her eye.
//   the seed       says which way she swims, how the lines run on her and what sky it is.
//
// She is one body: a round spine that bends (spine, girth), fins and flukes as flat ovals, met by walking the ray. Her
// calf is the same body, smaller and quicker. The spray, the wake, the bubbles, the life in the water and the far ones are
// particles; those behind her are dimmed by hand (seen), as particles know no depth.

uniform vec4 u_strokes[12];            // a beat for every kick, newest first: seconds since it began, how long it lasts, its weight (engine/src/wingbeat.rs)

const float REST = 0.20;
const float FOC = 1.5;
const float LEN = 4.3, FAR = 3.3;      // how long she is, how far away. The lens looks through a pane of glass at 1
const float FLOW = 1.5;                // seconds a sound takes from her head to her tail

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
vec3 moonlight(){ return dye(mix(pow(textureLod(u_art, vec2(0.5), 20.0).rgb, vec3(2.2)), C_MID, 1.0 - 0.6 * u_has_art) + 0.01); }

// ------------------------------------------------------------------------------------------------ time
// Seconds since the last drop began, a soft one too: it has no ring to tell it by, but u_impact falls by the same law.
float dropAge(){ return u_impact > 1e-20 ? -0.5 * log(min(u_impact, 1.0)) : 99.0; }
float opening(){ return u_drop * (1.0 - 0.5 * sq(u_impact)); }
float way(){ return 0.55 * u_clock; }                       // how far she has swum
float heads(){ return u_seed < 0.5 ? 1.0 : -1.0; }          // which way
// How much of the last n * 2/15 seconds was a drop: the look's clock runs at 0.45 outside one and at 1.35 inside.
float lately(int n){ return sat((u_clock_ago[n] / (float(n) * 2.0 / 15.0) - 0.45) / 0.90); }

// Where she is: x how high her middle is over the water, y how far her nose points up, z the lens over the water,
// w where the horizon stands in the picture. She swims under the water. As a drop builds she dives out of sight, turns
// in the deep and comes up faster and faster; her nose is at the surface when the drop is there, so the build ends where
// the leap begins. She swims on in the sky, and sinks back when it is over.
const float SURFACING = -1.80, STEEP = 1.02, ASIDE = 1.35, ALOFT = 1.10;
float building(){ return sqrt(sat(u_build)); }              // u_build is the square of this, which runs evenly to the drop
float leaping(float a){ return max(u_drop, smoothstep(1.2, 0.8, a)); }
// 1 when a drop comes so soon after another that she is still in the sky.
float stillUp(float a){
    if(a > 2.2) return 0.0;
    float n = a / (2.0 / 15.0), i = floor(n);
    int k = int(i);
    float from = mix(u_clock_ago[k], u_clock_ago[k + 1], n - i), to = mix(u_clock_ago[min(k + 15, 32)], u_clock_ago[min(k + 16, 32)], n - i);
    return smoothstep(0.70, 0.84, sat(((to - from) / 2.0 - 0.45) / 0.90));
}
vec4 pose(float ago){
    float a = max(dropAge() - ago, 0.0), x = building(), slow = ease(max(lately(32), lately(15))) * (1.0 - smoothstep(0.0, 0.62, x));
    float rush = pow(sat((x - 0.74) / 0.26), 2.5), up = ALOFT, sway = 0.045 * sin(0.55 * (u_clock - ago)) * (1.0 - rush);
    float under = mix(-1.04 - 1.85 * smoothstep(0.05, 0.74, x), SURFACING, rush);
    float nose = -0.52 * smoothstep(0.0, 0.35, x) * (1.0 - smoothstep(0.48, 0.76, x)) + STEEP * smoothstep(0.68, 0.94, x);
    vec4 calm = vec4(mix(under, up, slow) + sway, nose - 0.40 * sin(PI * slow) * (1.0 - u_drop), mix(0.05, 0.52, slow), mix(0.17, -0.31, slow));
    if(dropAge() > 20.0) return calm;
    float e = 1.0 - exp(-2.2 * a) * (cos(3.0 * a) + 0.53 * sin(3.0 * a)), c = 1.0 - exp(-3.6 * a) * (1.0 + 3.6 * a), high = stillUp(dropAge());
    e = mix(e, 1.0, high);
    c = mix(c, 1.0, high);
    vec4 leap = vec4(mix(SURFACING, up, e) + sway * e, STEEP * exp(-0.9 * a) * cos(1.55 * a) * (1.0 - high), mix(0.05, 0.52, c), mix(0.17, -0.31, c));
    return mix(calm, leap, leaping(dropAge()));
}

// She leaps beside the moon, not across it, and comes back under it.
float aside(float ago){
    float a = max(dropAge() - ago, 0.0), before = ASIDE * smoothstep(0.52, 0.86, building());
    return a > 20.0 ? before : mix(before, ASIDE * exp(-sq(max(a - 0.8, 0.0) / 1.7)) * (1.0 - stillUp(dropAge())), leaping(dropAge()));
}

// The kicks, as Phoenix's wings have them: 0 up .. 1 down.
float beatAt(float ago){
    for(int i = 0; i < 12; i++){
        float t = u_strokes[i].x - ago, lasts = u_strokes[i].y;
        if(t < 0.0) continue;
        float down = clamp(0.40 * lasts, 0.13, 0.50);
        float x = t < down ? sin(0.5 * PI * t / down) : 0.5 + 0.5 * cos(PI * min((t - down) / max(lasts - down, 0.05), 1.0));
        return x * (0.35 + 0.65 * u_strokes[i].z) * (0.35 + 0.65 * smoothstep(0.24, 0.55, lasts));
    }
    return 0.0;
}
// How her back bends: x its middle, y its tail, z the tail's flukes, w the long fins.
vec4 bend(float ago, float own){
    float c = 1.75 * (u_clock - ago * 0.9) + own, k = 0.5 + 0.5 * u_energy;
    return vec4(0.30 * sin(c) + 0.9 * k * (beatAt(ago + 0.02) - 0.4),
                sin(c - 1.1) + 1.5 * k * (beatAt(ago + 0.10) - 0.4),
                sin(c - 1.9) + 1.5 * k * (beatAt(ago + 0.19) - 0.4),
                sin(0.8 * c + 0.6) + 1.2 * k * (beatAt(ago + 0.05) - 0.4));
}

float heard(float f, float s){                              // a pitch as it passes s along her body
    float a = s * FLOW, now = specSoft(f, a / 4.267, 1.2), was = specSoft(f, (a + 0.09) / 4.267, 1.2);
    return 0.40 * now * now * now + 1.6 * sat(now - was);
}

// ------------------------------------------------------------------------------------------------ her
// In her own measure: x from her nose 0 to her tail 1, y up, z to her side.
struct Whale { vec3 c; mat3 m; vec4 b; float size; };
Whale mother(float ago){
    vec4 g = pose(ago);
    float h = heads(), yaw = 0.24 + 0.22 * sin(0.17 * (u_clock - ago) + TAU * u_seed), roll = h * (0.27 + 0.15 * sin(0.23 * (u_clock - ago) + 2.0) + 0.12 * ease(lately(32)));
    vec3 f = normalize(vec3(h * cos(g.y) * cos(yaw), sin(g.y), -cos(g.y) * sin(yaw)));    // to her nose
    vec3 r = normalize(cross(f, vec3(0.0, 1.0, 0.0))), u = cross(r, f);
    vec3 r2 = cos(roll) * r + sin(roll) * u, u2 = cross(r2, f);
    return Whale(vec3(0.10 * sin(0.21 * (u_clock - ago)) + h * aside(ago), g.x, FAR), mat3(-f, u2, r2), bend(ago, 0.0), LEN);
}
Whale calf(float ago){                                      // the song's clock: she starts behind the tail and ends beside the eye
    Whale w = mother(ago);
    float c = u_clock - ago;
    vec3 at = vec3(mix(0.68, -0.26, progress()) * LEN, -0.47 + 0.05 * sin(0.9 * c), 0.0);
    w.c += w.m * vec3(at.x, 0.0, 0.0) + vec3(0.0, at.y, -0.85 + 0.10 * sin(0.5 * c));
    float a = 0.12 * sin(0.9 * c + 1.0);
    w.m = w.m * mat3(cos(a), sin(a), 0.0, -sin(a), cos(a), 0.0, 0.0, 0.0, 1.0);
    w.b = bend(ago, 2.0);
    w.b.xyz = 1.2 * vec3(0.3 * sin(3.1 * c), sin(3.1 * c - 1.1), sin(3.1 * c - 1.9));
    w.size = 0.21 * LEN;
    return w;
}
const float MID = 0.44;                                     // this much of her is ahead of her middle
vec3 into(Whale w, vec3 p){ return (transpose(w.m) * (p - w.c)) / w.size + vec3(MID, 0.0, 0.0); }
vec3 outOf(Whale w, vec3 q){ return w.c + w.m * ((q - vec3(MID, 0.0, 0.0)) * w.size); }

float spine(float s, vec4 b){ float u = max(s - 0.22, 0.0) / 0.82; return 0.085 * mix(b.x, b.y, u) * u * u; }
float girth(float s){ s = clamp(s, 0.0, 1.0); return 0.335 * sqrt(s) * pow(1.0 - s, 1.3) + 0.011 * smoothstep(0.0, 0.05, s); }
float flat2(vec2 v, vec2 r){                                // a flat oval: nearly its distance
    vec2 a = v / r, b = a / r;
    float k = length(a);
    return k * (k - 1.0) / max(length(b), 1e-3);
}
const vec3 ARM = vec3(0.265, -0.050, 0.080);
void finFrame(vec4 b, out vec3 a, out vec3 c, out vec3 n){
    float lift = -0.38 + 0.22 * b.w + 0.05 * ease(lately(32));
    a = normalize(vec3(0.60, sin(lift), 0.80 * cos(lift)));
    c = normalize(vec3(1.0, 0.0, 0.0) - a.x * a);
    n = cross(a, c);
    c = 0.94 * c - 0.34 * n;                                // its front edge a little up, so that the light catches it
    n = cross(a, c);
}
float flukeTilt(vec4 b){ return 0.085 / 0.82 * (2.0 * b.y) * 0.9 + 0.28 * (b.z - b.y); }

float body(vec3 q, vec4 b){
    float s = q.x, y = q.y - spine(s, b), z = abs(q.z);
    float low = smoothstep(0.0, 0.08, s) * smoothstep(0.62, 0.22, s), r = girth(s);
    vec2 c = vec2(z / (1.0 - 0.38 * smoothstep(0.55, 0.92, s)), y + 0.008 * low);
    c.y /= c.y < 0.0 ? 1.0 + 0.30 * low : 1.0 - 0.22 * smoothstep(0.26, 0.04, s);
    float over = max(max(-s, s - 1.0), 0.0), d = (over > 0.0 ? length(vec2(length(c), over)) : length(c)) - r;
    d *= 0.78;
    // the back's small fin
    vec3 v = vec3((s - 0.672 - 0.7 * (y - 0.078)) / 0.034, (y - 0.074) / 0.030, z / 0.008);
    float k = length(v);
    d = smin(d, (k - 1.0) * 0.008 * max(k * 0.4, 1.0), 0.016);
    return d;
}
float fins(vec3 q, vec4 b){
    float z = abs(q.z);
    vec3 a, c, n, v = vec3(q.x, q.y, z) - ARM;
    finFrame(b, a, c, n);
    float u = dot(v, a) / 0.36, w = clamp(u, 0.0, 1.0);
    vec2 e = vec2(dot(v, c) - 0.055 * w * w, dot(v, n) - 0.045 * b.w * w * w);
    float lobes = 1.0 + 0.10 * sin(38.0 * w) * step(e.x, 0.0) * w;                                 // knuckles on the front edge
    float d = flat2(e, vec2(0.047 * sqrt(1.0 - 0.98 * w * w) * (0.70 + 0.9 * w * (1.0 - w)) * lobes, 0.0095 * (1.0 - 0.72 * w)));
    float out_ = max(max(-u, u - 1.0), 0.0) * 0.36;
    d = out_ > 0.0 ? length(vec2(max(d, 0.0), out_)) : d;
    // the flukes
    float t = flukeTilt(b), s = q.x - 0.955, y = q.y - spine(0.955, b);
    vec2 g = vec2(cos(t) * s + sin(t) * y, -sin(t) * s + cos(t) * y);
    float x = min(z / 0.185, 1.0), mid = 0.012 + 0.50 * z - 1.05 * z * z, wide = 0.050 * pow(max(1.0 - x * x, 0.0), 0.65) * (0.62 + 0.9 * x) + 0.001;
    float f = flat2(vec2(g.x - mid, g.y - 0.10 * z * z * b.z * 3.0), vec2(wide, 0.0075 * (1.0 - 0.7 * x) + 0.001));
    float past = max(z - 0.185, 0.0);
    f = past > 0.0 ? length(vec2(max(f, 0.0), past)) : f;
    return min(d, f) * 0.80;
}
float whale(vec3 q, vec4 b){ return smin(body(q, b), fins(q, b), 0.022); }

vec3 stir(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).rgb * 2.0 - 1.0;
}

vec2 hole_(){ return vec2(1.45 * heads(), FAR); }           // where she comes out of the water, on a drop

// Smooth where the card's own filter would show its steps.
float fine(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    ivec3 a = ivec3(i) & 63, b = (a + 1) & 63;
    #define AT(x, y, z) texelFetch(u_noise, ivec3(x, y, z), 0).r
    vec4 c = mix(vec4(AT(a.x, a.y, a.z), AT(a.x, b.y, a.z), AT(a.x, a.y, b.z), AT(a.x, b.y, b.z)), vec4(AT(b.x, a.y, a.z), AT(b.x, b.y, a.z), AT(b.x, a.y, b.z), AT(b.x, b.y, b.z)), f.x);
    #undef AT
    vec2 d = mix(c.xz, c.yw, f.y);
    return mix(d.x, d.y, f.z);
}

#ifdef WF_VERTEX
// ------------------------------------------------------------------------------------------------ what is too small to be drawn any other way
const int WAKE = 300 * 800;                                 // the light she stirs up: strands from her flukes, her fins and her back
const int KRILL = WAKE + 120000;                            // life in the water, that lights up where she passes
const int AIR = KRILL + 16000;                              // the breath she lets go, down in the deep
const int SPRAY = AIR + 200000;                             // the leap
const int POD = SPRAY + 5 * 24000;                          // others, far away, that rise with her
//                                                             the rest: dust in the sky

// 1 where nothing of her is between the lens and a place this far away.
float seen(vec2 p, float z, Whale w, vec4 g){
    if(z < w.c.z - 0.15) return 1.0;
    float free = 1.0;
    vec2 was = vec2(0.0);
    float rw = 0.0;
    for(int i = 0; i <= 8; i++){
        float s = 0.015 + 0.115 * float(i);
        vec3 c = outOf(w, vec3(s, spine(s, w.b), 0.0));
        float k = FOC / max(c.z, 0.3), r = girth(s) * w.size * k;
        vec2 at = vec2(0.0, g.w) + k * vec2(c.x, c.y - g.z);
        if(i > 0){
            vec2 e = at - was;
            float h = sat(dot(p - was, e) / max(dot(e, e), 1e-6));
            float R = mix(rw, r, h);
            free = min(free, smoothstep(0.93, 1.03, length(p - was - e * h) / max(R, 1e-4)));
        }
        was = at;
        rw = r;
    }
    return free;
}
bool project(vec3 w, vec4 g, out vec2 p, out float k){      // false where the water's surface or its line in the lens hides it
    k = FOC / max(w.z, 0.05);
    p = vec2(0.0, g.w) + k * vec2(w.x, w.y - g.z);
    float wl = g.w - FOC * g.z;
    return w.z > 0.25 && (w.y < 0.0) == (p.y < wl);
}
// A place on her skin: s along her, th round her from her back.
vec3 onSkin(float s, float th, vec4 b){
    float r = girth(s), low = smoothstep(0.0, 0.08, s) * smoothstep(0.62, 0.22, s), y = r * cos(th);
    y *= y < 0.0 ? 1.0 + 0.30 * low : 1.0 - 0.22 * smoothstep(0.26, 0.04, s);
    return vec3(s, spine(s, b) + y - 0.008 * low, r * sin(th) * (1.0 - 0.38 * smoothstep(0.55, 0.92, s)));
}
vec3 onFluke(float x, float back, float side, vec4 b){      // x 0 the middle .. 1 the tip, back 0 the front edge .. 1 the rear one
    float z = 0.185 * x, t = flukeTilt(b), wide = 0.050 * pow(max(1.0 - x * x, 0.0), 0.65) * (0.62 + 0.9 * x);
    vec2 g = vec2(0.012 + 0.50 * z - 1.05 * z * z + (2.0 * back - 1.0) * wide, 0.30 * z * z * b.z);
    return vec3(0.955 + cos(t) * g.x - sin(t) * g.y, spine(0.955, b) + sin(t) * g.x + cos(t) * g.y, side * z);
}
vec3 onFin(float u, float side, vec4 b){
    vec3 a, c, n;
    finFrame(b, a, c, n);
    vec3 v = ARM + a * 0.36 * u + c * (0.055 * u * u + 0.02 * (1.0 - u)) + n * 0.045 * b.w * u * u;
    return vec3(v.xy, side * v.z);
}

void wake(int id, vec4 g, out vec2 p, out float radius, out vec3 light){
    int line = id / 800;
    vec3 h = hash33(vec3(line, 5, 7)), j = hash33(vec3(id, 5, 8));
    float side = (line & 1) == 0 ? 1.0 : -1.0, life = (1.0 + 1.6 * h.z) * (0.75 + 0.25 * u_energy + 0.35 * opening());
    float x = (float(id % 800) + j.x) / 800.0, ago = x * life;
    Whale w = mother(ago);
    float kind = float(line) / 300.0, f, strong;
    vec3 q;
    if(kind < 0.60){ q = onFluke(0.15 + 0.85 * sqrt(h.x), 0.96, side, w.b); f = 0.12 + 0.5 * h.x; strong = 1.0; }
    else if(kind < 0.82){ q = onFin(0.45 + 0.57 * h.x, side, w.b); f = 0.35 + 0.5 * h.x; strong = 0.8; }
    else { q = onSkin(0.10 + 0.85 * h.x, 0.6 * h.y * side, w.b); f = 0.55 + 0.4 * h.y; strong = 0.45; }
    vec3 at = outOf(w, q), start = at;
    float gone = 0.55 * u_clock_ago[0];
    // she has swum on since: 0.55 u_clock is her way
    float then = ago / (2.0 / 15.0), fl = floor(then);
    int k0 = int(min(fl, 31.0));
    gone = 0.55 * mix(u_clock_ago[k0], u_clock_ago[k0 + 1], then - fl);
    vec3 go = w.m * vec3(1.0, 0.0, 0.0);
    at += go * gone * 0.85;
    at += (0.05 + 0.20 * ago) * ago * stir(vec3(start.xy * 1.1 - 0.4 * vec2(ago), 0.35 * u_time + 5.0 * h.y)) + 0.05 * ago * (h - 0.5);
    float k;
    if(!project(at, g, p, k)){ p = vec2(9.0); radius = 0.0; light = vec3(0.0); return; }
    float l = heard(f, 0.8 + 0.6 * ago), wet = at.y < 0.0 ? 1.0 : 0.0;
    radius = (0.0024 + 0.0050 * x) * k;
    float left = dropAge() - ago;                           // none from before the leap, and none while she flies up
    strong *= mix(1.0, smoothstep(0.7, 1.7, left), leaping(dropAge())) * (1.0 - smoothstep(0.55, 0.8, building()));
    float gain = (0.030 + 0.16 * l) * strong * sq(1.0 - x) * smoothstep(0.0, 0.03, x) * (0.35 + 0.65 * u_energy + 0.55 * opening()) * (1.0 - 0.7 * u_build);
    gain *= 0.4 + 1.2 * h.y * h.y + 1.6 * pow(j.y, 24.0);
    light = mix(ink(f), dye(C_HOT), 0.25 * (1.0 - wet) * (1.0 - x)) * gain * seen(p, at.z, mother(0.0), g);
}

void krill(int id, vec4 g, out vec2 p, out float radius, out vec3 light){
    vec3 h = hash33(vec3(id, 6, 7)), r = hash33(vec3(id, 6, 8));
    float z = 1.15 + 5.5 * h.z * h.z, wide = 1.35 * z;
    vec3 at = vec3(2.0 * wide * fract(h.x - heads() * way() / (2.0 * wide)) - wide, -2.7 * h.y - 0.02, z);
    at += 0.12 * stir(vec3(at.xy * 1.4 + 9.0 * r.x, 0.3 * u_time + h.z * 9.0));
    float k;
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    if(!project(at, g, p, k)){ p = vec2(9.0); return; }
    Whale w = mother(0.0);
    vec3 q = into(w, at);
    float s = clamp(q.x, 0.0, 1.0), d = length(vec3(q.x - s, q.y - spine(s, w.b), 0.55 * q.z));
    float woken = exp(-sq(max(d - girth(s), 0.0) / 0.055)) * smoothstep(-0.05, 0.15, q.x) + 0.7 * exp(-sq(d / 0.12)) * smoothstep(0.9, 1.1, q.x);
    float f = 0.15 + 0.75 * r.y, l = heard(f, s), big = pow(r.z, 5.0), tw = 0.55 + 0.45 * sin(u_time * (1.0 + 2.5 * r.x) + TAU * r.y);
    float blur = smoothstep(1.9, 1.15, z);
    radius = (0.0022 + 0.0034 * big) * k + 0.010 * blur;
    float depth = exp(0.75 * at.y);
    light = moonlight() * (0.012 + 0.03 * u_energy) * depth * (0.3 + 1.2 * big) + ink(f) * woken * (0.05 + 0.9 * l) * (0.4 + 0.9 * u_energy);
    light *= tw * exp(-0.10 * z) * sq((0.0022 + 0.0034 * big) * k / radius) * (1.0 - 0.5 * u_build) * seen(p, z, w, g);
}

void air(int id, vec4 g, out vec2 p, out float radius, out vec3 light){
    vec3 h = hash33(vec3(id, 10, 7)), r = hash33(vec3(id, 10, 8)), s = hash33(vec3(id / 400, 10, 9));
    float x = building(), on = max(smoothstep(0.30, 0.62, x), exp(-2.5 * dropAge()));
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    if(on < 0.004) return;
    float up = fract(h.y + u_time * (0.16 + 0.12 * r.x)), z = 2.2 + 2.2 * s.z;
    vec3 at = vec3(heads() * mix(-0.3, 2.2, s.x) + (0.03 + 0.16 * up) * (h.x - 0.5) * 2.0, -3.2 + 3.2 * up, z);
    at.x += 0.05 * sin(9.0 * up + TAU * s.y + 4.0 * r.y) + 0.10 * stir(vec3(at.x, 2.0 * up + 7.0 * s.y, 0.4 * u_time)).x;
    float k;
    if(!project(at, g, p, k)){ p = vec2(9.0); return; }
    radius = (0.0024 + 0.0075 * pow(r.z, 5.0)) * k * (0.6 + 0.6 * up);
    light = mix(moonlight(), dye(C_HI), 0.5) * on * (0.05 + 0.20 * exp(1.1 * at.y)) * (0.5 + 0.5 * sin(u_time * (3.0 + 4.0 * r.y) + 40.0 * h.x)) * smoothstep(0.0, 0.1, up) * seen(p, z, mother(0.0), g);
}

void spray(int id, vec4 g, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    float a = dropAge();
    if(a > 7.0) return;
    vec3 h = hash33(vec3(id, 7, 7)), r = hash33(vec3(id, 7, 8)), sheet = hash33(vec3(id / 160, 7, 9));
    vec3 at;
    float born, t, size, gain;
    if(id % 5 < 3){                                         // thrown up round her as she comes through
        // each jet leaves the water where her skin breaks it, and that runs from her nose to her tail
        float when = 0.78 * sheet.z, far_ = sheet.y * sheet.y;
        born = when + 0.22 * h.y;
        t = a - born;
        if(t < 0.0) return;
        float th = TAU * sheet.x + 0.10 * (h.x - 0.5), wide = 0.16 + 0.55 * sin(PI * sat((when + 0.12) / 0.95));
        float up = (1.6 + 4.6 * far_) * (1.0 - 0.75 * h.y) * (1.0 - 0.35 * sheet.z), out2 = (0.25 + 1.5 * hash21(vec2(id / 160, 71))) * (1.0 - 0.45 * h.y);
        vec2 d = vec2(cos(th), 0.7 * sin(th));
        at = vec3(heads() * (2.35 - 3.3 * born) + d.x * (wide + out2 * t) + heads() * 0.25 * t, up * t - 2.3 * t * t, FAR + d.y * (wide + out2 * t));
        at += (0.04 + 0.16 * t) * stir(vec3(at.xy * 1.7 + 5.0 * sheet.xy, 2.0 * t)) + (0.015 + 0.08 * t) * (r - 0.5);
        gain = 0.26 * smoothstep(0.0, 0.05, t) * (0.5 + far_) * (1.0 - 0.6 * h.y);
        size = 0.0042 + 0.0070 * pow(r.x, 4.0) + 0.005 * t;
    } else {                                                // and running off her as she flies
        born = 0.45 + 4.2 * h.x * h.x;
        t = a - born;
        if(t < 0.0) return;
        Whale w = mother(t);
        float s = 0.05 + 0.93 * r.x;
        at = outOf(w, r.y < 0.75 ? onSkin(s, PI * (0.55 + 0.4 * (h.y - 0.5)) * (r.y < 0.375 ? 1.0 : -1.0), w.b) : onFluke(h.y, 0.9, r.y < 0.87 ? 1.0 : -1.0, w.b));
        at += vec3(-0.35 * heads() * t, -1.5 * t * t, 0.0) + 0.06 * t * (r - 0.5);
        gain = 0.11 * exp(-0.35 * born);
        size = 0.0036 + 0.0030 * r.z;
    }
    if(at.y < 0.0) return;
    float k;
    if(!project(at, g, p, k)){ p = vec2(9.0); return; }
    radius = size * k;
    float glint = pow(0.5 + 0.5 * sin(u_time * 13.0 * (0.5 + h.y) + 60.0 * r.y), 6.0);
    light = mix(moonlight(), dye(C_HI), 0.6 * h.z) * gain * (0.35 + 1.3 * glint) * exp(-0.45 * t) * (1.0 - stillUp(a)) * mix(1.0, seen(p, at.z, mother(0.0), g), step(FAR, at.z));
}

void pod(int id, vec4 g, out vec2 p, out float radius, out vec3 light){
    int who = id / 24000;
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    float i = float(who), slow = lately(32), here = sat(slow * 2.6 - 0.22 * i) ;
    if(here <= 0.0) return;
    vec3 h = hash33(vec3(id, 8, 7)), r = hash33(vec3(id, 8, 8)), own = hash33(vec3(i, 8, 9));
    // to the left and the right of the moon, none near it
    vec2 to = who == 0 ? vec2(-1.22, 0.50) : who == 1 ? vec2(1.26, 0.60) : who == 2 ? vec2(-0.74, 0.27) : who == 3 ? vec2(0.86, 0.26) : vec2(1.62, 0.22);
    float c = 1.5 * u_clock * (0.8 + 0.4 * own.x) + 9.0 * own.y, size = 0.30 + 0.16 * own.z - (who > 1 ? 0.12 : 0.0);
    vec4 b = 1.1 * vec4(0.3 * sin(c), sin(c - 1.1), sin(c - 1.9), sin(0.8 * c));
    vec3 q;
    float glow = 1.0, f;
    float front = 1.0, lean = 0.42 + 0.2 * sin(0.21 * u_clock + 4.0 * own.z);
    if(r.z < 0.72){
        float lane = floor(26.0 * h.y), th = PI * (lane + 0.5) / 26.0;                       // lines from her nose to her tail
        q = onSkin(h.x, th * (r.x < 0.5 ? 1.0 : -1.0), b);
        f = mix(0.90, 0.05, th / PI);
        glow = 0.80;
        front = smoothstep(0.35, -0.15, sin(th) * (r.x < 0.5 ? 1.0 : -1.0) * cos(lean) - cos(th) * sin(lean));
    } else if(r.z < 0.88){ q = onFluke(h.x, h.y < 0.6 ? h.y / 0.6 : 1.0, r.x < 0.5 ? 1.0 : -1.0, b); f = 0.2; glow = 0.8; }
    else { q = onFin(h.x, r.x < 0.5 ? 1.0 : -1.0, b); f = 0.4; q.x += 0.075 * (h.y - 0.5) * sqrt(1.0 - h.x * h.x); }
    float yaw = 0.32 + 0.25 * sin(0.13 * u_clock + 5.0 * own.x), nose = 0.10 * sin(0.4 * c) + 0.8 * (1.0 - here);
    q.x -= MID;
    q.yz = vec2(q.y * cos(lean) + q.z * sin(lean), q.z * cos(lean) - q.y * sin(lean));
    vec2 v = vec2(-heads() * (q.x * cos(yaw) + q.z * sin(yaw)), q.y);
    v = rot(-nose * heads()) * v;
    vec2 mid = vec2(to.x + 0.05 * sin(0.17 * u_clock + 7.0 * own.y) + 0.6 * sign(to.x) * sq(1.0 - here), mix(g.w - 0.16, to.y + 0.02 * sin(0.7 * c), ease(here)));
    p = mid + v * size;
    if(p.y < g.w + 0.004) return;
    float l = heard(f, 0.3 + h.x);
    radius = 0.0011;
    light = ink(f) * glow * (0.10 + 0.90 * front) * (0.024 + 0.26 * l) * (0.45 + 0.55 * opening()) * smoothstep(0.0, 0.25, here) * (who > 1 ? 0.7 : 1.0) * seen(p, 9.0, mother(0.0), g);
}

void dust(int id, vec4 g, out vec2 p, out float radius, out vec3 light){
    vec3 h = hash33(vec3(id, 9, 7)), r = hash33(vec3(id, 9, 8));
    float z = 1.1 + 6.0 * h.z, wide = 1.35 * z, slow = ease(lately(32));
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    if(slow < 0.01) return;
    vec3 at = vec3(2.0 * wide * fract(h.x - heads() * way() / (2.0 * wide)) - wide, 3.2 * h.y + 0.02, z) + 0.15 * stir(vec3(h.xy * 50.0, 0.25 * u_time));
    float k, big = pow(r.z, 7.0), tw = 0.5 + 0.5 * sin(u_time * (1.5 + 3.0 * r.x) + TAU * r.y);
    if(!project(at, g, p, k)){ p = vec2(9.0); return; }
    float f = 0.3 + 0.65 * r.y;
    radius = (0.0020 + 0.0030 * big) * k;
    light = mix(ink(f), dye(C_HOT), 0.3 * r.x) * (0.004 + 0.7 * big) * (0.25 + 1.6 * specSoft(f, 0.02, 1.5)) * tw * slow * 0.30 * seen(p, z, mother(0.0), g);
}

void particle(int id, out vec2 p, out float radius, out vec3 light){
    vec4 g = pose(0.0);
    if(id < WAKE) wake(id, g, p, radius, light);
    else if(id < KRILL) krill(id - WAKE, g, p, radius, light);
    else if(id < AIR) air(id - KRILL, g, p, radius, light);
    else if(id < SPRAY) spray(id - AIR, g, p, radius, light);
    else if(id < POD) pod(id - SPRAY, g, p, radius, light);
    else dust(id - POD, g, p, radius, light);
}
#else
// ------------------------------------------------------------------------------------------------ the sky
vec3 sky(vec2 at, float hz, bool mirrored){                 // at: a place in the picture
    vec3 moon = moonlight();
    vec2 m = (at - u_disc.xy) / placed();
    float r = length(m), up = at.y - hz, e = u_energy, D = opening();
    vec3 c = mix(dye(C_LOW), dye(C_MID), 0.35) * (0.010 + 0.030 * exp(-2.6 * max(up, 0.0))) * (0.6 + 0.6 * e);
    // a river of far stars, and the near ones
    vec2 g = rot(0.55 + 0.6 * u_seed) * at;
    float river = exp(-sq((g.y + 0.10 * sin(1.7 * g.x)) / 0.42)), n = fbm3(vec3(g * 1.9, 3.0 + 9.0 * u_seed)), n2 = fbm3(vec3(g * 4.6 + 5.0, 1.0 + 0.01 * u_time));
    c += mix(dye(C_MID), dye(C_HI), n2) * river * sq(smoothstep(0.30, 0.85, n)) * smoothstep(0.75, 0.35, n2) * (0.10 + 0.10 * e + 0.16 * D);
    if(!mirrored){
        vec2 st = at + heads() * vec2(0.012 * way(), 0.0);
        c += mix(vec3(1.0), dye(C_HI), 0.45) * (0.7 * stars(st, 15.0) * step(0.90, hash21(floor(st * 15.0) + 90.0)) + 0.30 * stars(st + 7.3, 31.0) * step(0.78, hash21(floor((st + 7.3) * 31.0) + 80.0)) + (0.05 + 0.40 * river) * stars(st + 3.1, 71.0)) * (0.55 + 0.35 * e + 0.5 * D) * smoothstep(-0.02, 0.35, up);
    }
    // the moon's light in the air
    float k = max(r - REST, 0.0);
    c += moon * (0.34 * exp(-k / 0.045) + 0.13 * exp(-k / 0.24) + 0.030 * exp(-k / 0.8)) * (0.45 + 0.50 * e + 0.35 * D + 0.5 * u_kick * u_big) * (1.0 - 0.45 * u_build);
    c += dye(C_HI) * 0.030 * bell((r - 0.62) / 0.022) * (0.3 + 0.5 * e + 0.8 * D);
    // thin cloud low over the sea, lit from the moon's side
    float cx = at.x * 0.9 + heads() * 0.05 * way(), cl = fbm3(vec3(cx * 1.6, up * 5.5 / (0.35 + up), 0.03 * u_time + 5.0 * u_seed));
    float cloud = smoothstep(0.52, 0.80, cl + 0.10 * bell((up - 0.16) / 0.18) - 0.10 * smoothstep(0.25, 0.7, up)) * smoothstep(0.0, 0.06, up);
    c = mix(c, moon * (0.030 + 0.16 * exp(-1.6 * r)) * (0.5 + 0.6 * e + 0.5 * D) * (0.4 + 0.9 * sat((cl - 0.55) * 4.0)), 0.75 * cloud);
    if(mirrored && r < REST) c = mix(c, disc_art(at) * 1.5, smoothstep(REST, REST - 0.02, r));
    return c;
}

// ------------------------------------------------------------------------------------------------ her skin
vec3 skin(vec3 q, vec3 n, vec3 rd, vec3 pos, Whale w, float foot, float wet, bool small){
    vec4 b = w.b;
    float s = q.x, y = q.y - spine(s, b), z = abs(q.z), th = atan(z, y + 0.008), e = u_energy, D = opening();
    vec3 moon = moonlight(), Lm = normalize(vec3(-0.15 * heads(), 0.95, mix(-0.20, 0.55, wet < 0.5 ? 1.0 : 0.0)));
    float onBody = smoothstep(0.004, -0.004, body(q, b) - fins(q, b)), belly = smoothstep(1.55, 2.0, th) * onBody;
    float rough = fbm3(vec3(s * 30.0, th * 6.0, 2.0)), facing = sat(-dot(n, rd));
    vec3 alb = mix(vec3(0.028, 0.034, 0.045), 0.10 * dye(C_LOW), 0.45) * (0.7 + 0.6 * rough);
    alb = mix(alb, vec3(0.16, 0.17, 0.19) * (0.6 + 0.8 * rough), 0.65 * belly);
    float d = dot(n, Lm), caust = 1.0;
    if(wet > 0.5){                                          // the light that comes down through the waves plays on her back
        vec2 c = pos.xz * 1.7 + vec2(heads() * way(), 0.0) + Lm.xz * pos.y;
        float a1 = tnoise(vec3(c * 1.9, 0.55 * u_time)), a2 = tnoise(vec3(c * 3.7 + 4.0, 0.7 * u_time + 9.0));
        caust = 0.35 + 3.2 * pow(1.0 - abs(a1 + 0.6 * a2 - 0.8) / 0.8, 7.0);
    }
    vec3 col = alb * moon * (sat(d) * (0.9 + 0.9 * e) * caust * 1.5 + 0.10);
    col += alb * mix(dye(C_MID), dye(C_HI), 0.4) * (1.0 - wet) * (0.35 + 0.65 * sat(0.5 + 0.5 * n.y)) * (0.5 + 0.5 * e + 0.5 * D);
    float rim = pow(1.0 - sat(-dot(n, rd)), 3.0);
    col += mix(moon, dye(C_HI), 0.5) * rim * (0.05 + 0.16 * e + 0.22 * D) * (0.35 + 0.65 * sat(0.5 + 0.7 * n.y));
    vec3 h = reflect(rd, n);
    col += moon * pow(sat(dot(h, normalize(vec3(0.0, 0.55, 0.8)))), 18.0) * (1.0 - wet) * 0.5;

    // what she hears, as light: from her head to her tail, the low notes along her throat and belly, the highs on her back
    float f = mix(0.90, 0.05, sat(th / PI)), on = small ? 0.55 : 1.0, still_ = 0.020 + 0.055 * e + 0.05 * D;
    float l = heard(f, small ? 0.4 + 0.2 * s : s), power = (0.55 + 0.45 * e + 0.6 * D + 0.55 * u_kick * u_big * (0.4 + 0.6 * D)) * (1.0 - 0.75 * u_build * smoothstep(1.0, 0.0, s + 1.0 - 1.1 * u_build));
    vec3 c = ink(f);
    // throat grooves
    float gmask = belly * smoothstep(0.015, 0.05, s) * smoothstep(0.54, 0.42, s), gw = th * 15.0;
    float groove = pow(0.5 + 0.5 * cos(TAU * gw), 5.0) * smoothstep(0.9, 0.25, foot * 15.0 / max(girth(s), 0.02) * 3.0);
    col = mix(col, col * 0.45, gmask * pow(0.5 - 0.5 * cos(TAU * gw), 2.0));
    col += c * gmask * groove * smoothstep(0.05, 0.35, facing) * (still_ * 1.4 + 1.5 * l) * power * on;
    // running lines along her sides
    float nx = fine(vec3(s * 3.4 + 2.0, th * 1.3, 11.0 + 20.0 * u_seed)) + 0.30 * fine(vec3(s * 8.0, th * 3.1, 7.0));
    float lines = nx * 7.0 + th * 6.5, g = abs(fract(lines) - 0.5), gr = fwidth(lines);
    float kept = smoothstep(0.38, 0.62, tnoise(vec3(s * 9.0 + 5.0, floor(lines) * 3.7, 2.0)));                 // each runs for a while and is gone
    float thin = (0.5 - g) / (0.045 + 1.2 * gr);
    float line = (exp(-thin * thin) + 0.10 * exp(-(0.5 - g) * 7.0)) * smoothstep(0.9, 0.3, gr) * kept * smoothstep(3.0, 11.0, gr / foot) * smoothstep(0.03, 0.25, facing);
    float side = onBody * smoothstep(0.25, 0.70, th) * (1.0 - belly) * smoothstep(0.02, 0.12, s) * smoothstep(1.0, 0.85, s);
    col += c * line * side * (still_ + 2.2 * l) * power * on;
    col += c * side * 0.16 * l * power * on * (0.5 + rough);                                                   // and the skin glows with them
    // stars on her back and fins
    vec2 cell = onBody > 0.5 ? vec2(s * 46.0, th * 9.0 * max(girth(s), 0.03) * 9.0) : vec2(s * 46.0, z * 46.0);
    vec2 ci = floor(cell);
    vec3 hh = hash23(ci + 40.0 * floor(sign(q.z)));
    float dot_ = length(cell - ci - 0.2 - 0.6 * hh.xy) * 1.0, big = hh.z * hh.z * hh.z;
    float spot = smoothstep(0.10 + 0.20 * big, 0.03 + 0.10 * big, dot_) * step(0.45, hh.z) * (1.0 - belly) * smoothstep(0.025, 0.010, y - girth(s)) * smoothstep(0.05, 0.3, facing);
    float fs = 0.35 + 0.6 * hh.x, ls = heard(fs, small ? 0.5 : s);
    float where_ = max(smoothstep(1.15, 0.5, th) * onBody, 1.0 - onBody);
    col += ink(fs) * spot * where_ * (still_ * 2.5 + 3.0 * ls) * (0.3 + big) * power * on * (0.8 + 0.2 * sin(3.0 * u_time + 40.0 * hh.y));
    // the edges of her fins
    col += dye(C_HI) * (1.0 - onBody) * rim * (0.08 + 0.18 * e + 0.18 * D) * power;
    // her eye, and the line of her mouth
    vec2 eye = vec2(s - 0.205, y + 0.012);
    float white = small ? 0.0 : step(0.03, z);
    col = mix(col, vec3(0.002), white * smoothstep(0.0085, 0.0065, length(eye * vec2(0.85, 1.2))));
    col += dye(C_HOT) * white * (0.9 * smoothstep(0.0028, 0.0010, length(eye - vec2(-0.002, 0.002))) + 0.22 * bell((length(eye * vec2(0.85, 1.2)) - 0.0085) / 0.0012));
    float jaw = -0.004 - 0.020 * smoothstep(0.02, 0.19, s) - 0.020 * smoothstep(0.15, 0.21, s);
    col *= 1.0 - 0.75 * white * bell((y - jaw) / (0.0022 + foot)) * smoothstep(0.215, 0.19, s) * onBody;
    return col;
}

// A ray through her. Gives how far it goes (or far), and how near it came.
float meet(Whale w, vec3 ro, vec3 rd, float far, int steps, out float near){
    near = 9.0;
    vec3 o = into(w, ro), d = (transpose(w.m) * rd) / w.size;
    vec3 lo = vec3(-0.16, -0.36, -0.52), hi = vec3(1.28, 0.36, 0.52);
    vec3 a = (lo - o) / d, b = (hi - o) / d, mn = min(a, b), mx = max(a, b);
    float t = max(max(mn.x, max(mn.y, mn.z)), 0.0), end = min(min(mx.x, min(mx.y, mx.z)), far);
    if(t >= end) return far;
    for(int i = 0; i < steps; i++){
        float h = whale(o + d * t, w.b);
        near = min(near, h);
        if(h < 0.00035) return t;
        t += h * w.size;
        if(t > end) return far;
    }
    return near < 0.0007 ? t : far;
}
vec3 normalOf(Whale w, vec3 q, float e){
    vec2 k = vec2(1, -1);
    vec3 n = k.xyy * whale(q + k.xyy * e, w.b) + k.yyx * whale(q + k.yyx * e, w.b) + k.yxy * whale(q + k.yxy * e, w.b) + k.xxx * whale(q + k.xxx * e, w.b);
    return normalize(w.m * n);
}

// ------------------------------------------------------------------------------------------------ the water
// Its line is the sound itself, the left channel left of the moon, the right one right of it.
float line(float x){
    float at = 512.0 + 250.0 * x / 1.7778, s = 0.0, sum = 0.0;
    int i0 = int(floor(at));
    for(int i = -9; i <= 10; i++){
        vec2 v = texelFetch(u_wave, ivec2(clamp(i0 + i, 0, 1023), 0), 0).rg;
        float k = exp(-0.034 * sq(float(i0 + i) - at));
        s += mix(v.r, v.g, smoothstep(-0.16, 0.16, x)) * k;
        sum += k;
    }
    float swell = 0.010 * sin(2.3 * x + 0.8 * u_time) + 0.006 * sin(4.9 * x - 1.1 * u_time);
    return swell * (0.6 + 0.6 * u_energy) + 0.060 * s / sum * (0.3 + 0.7 * sat(u_loud));
}

vec4 scene(vec2 p, vec2 uv){
    vec4 g = pose(0.0);
    float lens_ = g.z, hz = g.w, e = u_energy, D = opening(), foot = 2.0 / u_res.y;
    vec2 q0 = p - vec2(0.0, hz);
    vec3 ro = vec3(0.0, lens_, 0.0), rd = normalize(vec3(q0, FOC)), moon = moonlight();
    float wl = hz - FOC * lens_, disp = abs(p.y - wl) < 0.25 ? line(p.x) : 0.0;
    bool under = p.y < wl + disp;
    Whale w = mother(0.0), c = calf(0.0);
    vec3 col;
    float far = 60.0, vis = 1.0, below = max(wl + disp - p.y, 0.0);
    float seaT = rd.y < -1e-4 ? lens_ / -rd.y : 1e4;
    if(under){
        // deep water: the moon's light comes down in shafts and is gone before the bottom
        vec2 from = vec2(u_disc.x, wl + 0.62);
        float a = (p.x - from.x) / max(from.y - p.y, 0.05), t = 0.10 * u_time;
        float shaft = tnoise(vec3(a * 5.0 + 9.0 + t, 0.7 * t, 3.0)) * tnoise(vec3(a * 13.0 - 1.4 * t, 1.1 * t + 5.0, 1.0)) * 2.2 + 0.5 * sq(tnoise(vec3(a * 31.0 + t, t, 8.0)));
        vec3 deep = mix(dye(C_LOW), dye(C_MID), 0.45);
        col = deep * (0.016 + 0.105 * exp(-2.5 * below)) * (0.55 + 0.75 * e + 0.6 * D) * (1.0 - 0.55 * u_build);
        col += mix(moon, deep, 0.45) * sq(shaft) * exp(-1.55 * below) * exp(-0.35 * a * a) * (0.10 + 0.20 * e) * (1.0 - 0.6 * u_build);
        // before she is seen again, her light comes up out of the deep
        vec2 her = vec2(0.0, hz) + FOC / FAR * vec2(w.c.x + 0.9 * heads(), w.c.y + 0.4 - lens_);
        col += ink(0.35 + 0.3 * sin(0.7 * u_time)) * smoothstep(0.55, 0.95, building()) * exp(-1.9 * length((p - her) * vec2(0.8, 1.0))) * (0.16 + 0.35 * specSoft(0.12, 0.02, 2.0));
        far = 9.0;
    } else if(seaT < 200.0){
        vec3 pos = ro + rd * seaT;
        vec2 m = pos.xz + vec2(heads() * way(), 0.0);
        float fade = 1.0 / (1.0 + 0.030 * seaT * seaT), T = u_time;
        vec2 s1 = stir(vec3(m * vec2(0.9, 1.6), 0.35 * T)).xy, s2 = stir(vec3(m * vec2(2.7, 4.6), 0.6 * T + 4.0)).xy, s3 = stir(vec3(m * vec2(8.0, 13.0), 1.1 * T + 8.0)).xy;
        vec2 tilt = (0.075 * s1 + 0.075 * s2 * sqrt(fade) + 0.060 * s3 * fade) * (0.55 + 0.45 * e + 0.5 * D);
        float foam = 0.0, age = dropAge();
        vec2 hole = pos.xz - hole_();                                             // where she came out
        float r = length(hole), ring = r - 1.75 * age;
        if(age < 6.0){
            float k = bell(ring / (0.16 + 0.10 * age)) * exp(-0.55 * age);
            tilt += normalize(hole + 1e-4) * k * 0.55 * sin(ring * 14.0 / (1.0 + age));
            float froth = tnoise(vec3(m * 6.0, 0.8 * T)) * tnoise(vec3(m * 15.0, 1.3 * T));
            foam += smoothstep(0.10, 0.45, froth * 1.6) * (k * 0.9 + smoothstep(1.3 + 0.35 * age, 0.2, r) * exp(-0.65 * age));
        }
        // every beat of her tail sends a ring over the sea
        float rings = 0.0, high = smoothstep(-0.3, 0.6, w.c.y);
        if(high > 0.0){
            vec2 from = pos.xz - outOf(w, vec3(0.95, 0.0, 0.0)).xz;
            float d = length(from);
            for(int i = 0; i < 5; i++){
                float t = u_strokes[i].x - 0.10, k = bell((d - 0.15 - 1.9 * t) / (0.07 + 0.10 * t)) * step(0.0, t) * exp(-1.1 * t) * u_strokes[i].z * high;
                tilt += from / max(d, 0.1) * k * 0.20;
                rings += k;
            }
        }
        vec3 n = normalize(vec3(-tilt.x, 1.0, -tilt.y)), rr = reflect(rd, n);
        rr.y = abs(rr.y) + 0.01;
        rr.z = max(rr.z, 0.08);
        vec2 at = vec2(0.0, hz) + FOC * rr.xy / rr.z;
        float fres = 0.06 + 0.94 * pow(1.0 - sat(dot(-rd, n)), 4.0);
        col = sky(at, hz, true) * fres * 1.3 + mix(dye(C_LOW), dye(C_MID), 0.4) * 0.012 * (0.5 + e + D);
        // she herself, upside down in it
        if(w.c.y > -1.9 && seaT < 14.0){
            float n3, t3 = meet(w, pos, rr, 14.0, 30, n3);
            if(t3 < 14.0){
                vec3 ps = pos + rr * t3, q = into(w, ps);
                if(ps.y > 0.0) col = mix(col, skin(q, normalOf(w, q, 0.002), rr, ps, w, 5.0 * foot * (seaT + t3) / FOC / LEN, 0.0, false), sat(0.15 + 2.4 * fres));
            } else col += mix(dye(C_MID), dye(C_HI), 0.35) * exp(-max(n3, 0.0) / 0.030) * step(n3, 0.4) * (0.05 + 0.10 * D) * fres * 2.0;
        }
        // white water where she goes through it
        vec3 qs = into(w, pos);
        if(all(lessThan(abs(qs - vec3(0.5, 0.0, 0.0)), vec3(0.9, 0.5, 0.5)))){
            float d = whale(qs, w.b) * LEN, froth = tnoise(vec3(m * 7.0, 1.5 * T)) * 0.6 + 0.4 * tnoise(vec3(m * 19.0, 2.0 * T));
            foam += smoothstep(0.32, 0.0, d) * smoothstep(0.30, 0.70, 0.75 * froth + 0.25 * tnoise(vec3(m * 47.0, 2.5 * T)) + 0.35 * smoothstep(0.12, 0.0, d));
        }
        col += mix(dye(C_MID), dye(C_HI), 0.5) * rings * (0.05 + 0.20 * D) * (0.5 + s2.x + s3.y * 0.6);
        col += mix(moon, vec3(1.0), 0.3) * min(foam, 1.6) * 0.42 * (0.5 + 0.6 * e + 0.4 * D);
        col = mix(col, sky(vec2(p.x, hz + 0.01), hz, true) * 0.9, 1.0 - exp(-seaT * seaT / 1800.0));
        far = seaT;
        vis = 1.0;
    } else col = sky(p, hz, false);

    // the line where the lens stands in the water
    float edge = p.y - wl - disp;
    if(wl > -1.3){
        col *= 1.0 - 0.55 * bell(edge / 0.010);
        col += mix(moon, dye(C_HI), 0.5) * (0.55 * bell(edge / (0.0022 + foot)) + 0.10 * bell((edge + 0.012) / 0.012)) * (0.35 + 0.6 * e + 0.7 * D) * (0.55 + 0.45 * exp(-1.4 * sq(p.x - u_disc.x)));
    }

    // her, and her calf
    float n1, n2, wet = under ? 1.0 : 0.0;
    vec3 haze = mix(dye(C_LOW), dye(C_MID), 0.45) * 0.030 * (0.5 + 0.8 * e) * (1.0 - 0.55 * u_build);
    float t1 = meet(w, ro, rd, far, 56, n1), t2 = meet(c, ro, rd, far, 40, n2);
    float t = min(t1, t2);
    float dim = under ? exp(-0.55 * max(-w.c.y - 0.9, 0.0) * 1.8) : 1.0;
    if(t < far){
        bool small = t2 < t1;
        Whale x = small ? c : w;
        vec3 pos = ro + rd * t, q = into(x, pos), n = normalOf(x, q, 0.0010);
        vec3 s = skin(q, n, rd, pos, x, foot * t / FOC / x.size, wet, small);
        float fog = under ? exp(-0.13 * t) : 1.0;
        col = mix(haze, s * dim, fog);
        vis = 0.0;
    }
    // the light round her, in the water and in the air
    float l = 0.35 + 0.65 * sat(specSoft(0.12, 0.05, 3.0) + 0.5 * u_mid);
    if(t >= far){
        col += mix(dye(C_MID), dye(C_HI), 0.35) * exp(-max(n1, 0.0) / 0.018) * (0.035 + 0.05 * e + 0.08 * D) * l * dim * step(n1, 0.3);
        col += dye(C_HI) * exp(-max(n2, 0.0) / 0.040) * 0.05 * dim * step(n2, 0.4);
    }
    return vec4(col, vis);
}
#endif
