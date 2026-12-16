/* meta
{"title": "Voltage", "family": "channel", "roles": ["pick"], "energy": 2, "mood": [0.62, 0.42], "demo_palette": "static",
 "disc_art": "emblem", "disc_light": true, "disc": [0.0, 0.0, 0.36], "rings": ["none"], "ring_soft": 0.6,
 "particles": 498048, "kick_light": 1.0, "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 1.26},
 "post": {"bloom": 0.74, "threshold": 0.80, "vignette": 0.47, "ca": 0.18, "flash": 0.30}}
*/
// Voltage. The badge is the top load of a singing Tesla coil, the edge of the frame the cage it stands in.
//
// What the electricity does is worked out a song ahead (stviz/voltage.py): when an arc strikes, how long the music
// feeds it, when it lets go; how many bolts a hit lights in the sky; which notes are sounding. Here it is drawn.
//
//   An arc is not one line. The coil fires thirty times a second and every stroke looks for its own way along the hot
//   channel the last ones left: the broad bends stay, the small ones are thrown anew (route). Each stroke is a thin
//   white core; the ones before it still glow over it, cooling and rising, so an arc is a sheaf of strands that
//   crackles. Where the channel parts in two, both ways carry current for a moment (braid).
//   The first stroke lights every branch the spark tried on its way (tree). The strokes after it keep to the one way
//   that got through. A kick lights the branches of a standing arc again.
//   When the music no longer feeds it, it tears. What is left at the badge still tries: shorter with every stroke, it
//   ends up one of the small sparks there. The gas along its way stays hot a while, breaks into beads, rises, goes out
//   (embers).
//   Every note has a spark, at its own place round the rim (the song's low ones at the top, its high ones below, the
//   two sides the two channels): it leaps when the note starts and keeps its stem while the note sounds.
//   A kick strikes from the badge to the cage. A snare answers from the cage: its wires spit inward. Hats creep along
//   the rim. Before a drop the cage crackles all round, the sparks draw in, and it all lets go at once.
//
// Two stages draw it. The points (WF_VERTEX) are the long arcs, the sky, the cage and the corona: samples on curves,
// close enough to be lines. The full-screen stage draws the sparks at the rim, the metal, and the light all of it
// throws: the discharge is the only light there is.

#define PX (2.0 / u_res.y)
float sq(float x){ return x * x; }
float bell(float x){ return exp(-x*x); }
float wrapPi(float a){ return a - TAU * floor((a + PI) / TAU); }
vec2 dirOf(float th){ return vec2(sin(th), cos(th)); }                       // th from straight up, clockwise
vec2 perp(vec2 d){ return vec2(-d.y, d.x); }
float aspect(){ return u_res.x / u_res.y; }
float scale(){ return max(u_disc0 / 0.36, 1e-4); }
float electrode(){ return u_disc.z + 0.034 * scale(); }                      // the outside of the badge's metal
// a number to draw others from: whole, and small enough that adding to it stays exact
float keyOf(vec3 v){ return floor(hash31(v) * 65536.0) * 64.0; }

// ---- the music (stviz/voltage.py timeline)
const int ARCS = 12, SKY = 10, NOTES = 5;
const int ROW_ARC = 4, ROW_ARC2 = 16, ROW_SKY = 28, ROW_NOTE = 38;
#define VOLUME    u_discharge[0].x
#define VOICE     u_discharge[0].y
#define SYLLABLE  u_discharge[0].z
#define THUMP     u_discharge[1].x
#define SNAP      u_discharge[1].y
#define PULL      u_discharge[1].z
#define KICK      u_discharge[2]          // its number, its age, how hard, the volume it landed in
#define SNARE     u_discharge[3]
float beat(){ return sat(0.80*THUMP + 0.41*u_kick) * (0.36 + 0.64*VOLUME); }
float squeeze(){ return sat(0.74*PULL*VOLUME + 0.85*pow(u_build, 7.0)); }    // the charge draws in before a hit
float shaped(float v){ return pow(sat((v - 0.10) / 0.85), 1.3); }
float bandF(float th){ return 0.05 + 0.72 * abs(wrapPi(th)) / PI; }          // bass at the top, the same both sides
float levelAt(float th, float lod, float age){ return shaped(specSoft(bandF(th), age / 4.267, lod + u_soft)); }
// how far a band has just risen: its hit, 0..1
float riseAt(float th, float age){
    float f = bandF(th);
    return smoothstep(0.08, 0.32, specSoft(f, age / 4.267, 1.0) - specSoft(f, (age + 0.09) / 4.267, 1.5));
}

// ---- colours: the song's, with a trace of the blue of broken-down air. Only the hottest cores are near white.
vec3 toLuma(vec3 c, float L){ c *= L / max(luma(c), 0.02); return c / max(1.0, max(c.r, max(c.g, c.b)) / 1.6); }
vec3 gas(){ return mix(vec3(0.23, 0.16, 1.0), toLuma(C_MID, 0.37), 0.78); }
vec3 glass(){ return toLuma(mix(C_MID, C_HI, 0.36), 0.39); }
vec3 sparkColor(){ return mix(vec3(0.82, 0.86, 1.0), toLuma(C_HOT, 0.94), 0.43); }
vec3 cold(){ return mix(vec3(0.42, 0.29, 1.0), toLuma(C_HI, 0.55), 0.49); }     // a spark that has not got across: no heat in it yet

// ---- the cage: a point on the frame's edge, s along it clockwise from the top left
vec2 wall(float s){
    vec2 e = vec2(aspect(), 1.0);
    s = mod(s, 4.0 * (e.x + e.y));
    float k = s - 2.0 * e.x;
    return vec2(e.x - abs(clamp(k, -2.0*e.x, 0.0) + clamp(k - 2.0, 0.0, 2.0*e.x)),
                1.0 - clamp(k, 0.0, 2.0) + clamp(k - 2.0 - 2.0*e.x, 0.0, 2.0));
}
float around(){ return 4.0 * (aspect() + 1.0); }

// ---- the arcs
const float BANG = 30.0;                                                     // strokes a second
// The frame's own moment. Every sub-sample of a frame draws the same strokes: what moves between them is drawn as
// copies side by side.
float frameTime(){ return floor(u_time / u_dt + 0.5) * u_dt; }

struct Arc {
    vec2 a, b;             // its root on the rim, its foot on the cage
    float key, phase;
    float age;             // seconds since it struck
    float stroke, born;    // the stroke this frame shows, the one it struck with
    float current, size;
    float cool, since;     // 0 while it holds .. 1 cold; seconds since it let go
};

Arc arcOf(int k){
    vec4 v = u_discharge[ROW_ARC + k], w = u_discharge[ROW_ARC2 + k];
    float key = keyOf(vec3(v.x, u_seed * 65535.0, 1.0)), phase = hash11(key + 8.0), T = frameTime();
    // Its foot holds one wire for a while, then the next one takes over. Once it has let go it goes nowhere.
    float hop = (v.y - w.z) / 0.24 + hash11(key + 1.0), h0 = floor(hop), go = smoothstep(0.84, 1.0, hop - h0);
    vec2 slip = mix(hash22(vec2(key + 2.0, h0)), hash22(vec2(key + 2.0, h0 + 1.0)), go) - 0.5;
    vec2 b = wall((w.x + hash11(u_seed * 8191.0) + 0.040 * slip.x) * around());
    vec2 d = b - u_disc.xy;
    float th = atan(d.x, d.y) + 0.56 * (hash11(key + 4.0) - 0.5) + 0.09 * slip.y;
    return Arc(u_disc.xy + electrode() * dirOf(th), b, key, phase, v.y,
               floor(T * BANG + phase + 0.001), floor((T - v.y) * BANG + phase + 0.001), v.z, w.y, v.w, w.z);
}
// How far stroke n gets (1: to the cage) and how strong it is. The smaller arcs of a hit need a stroke to get across.
// After the arc has let go each stroke falls shorter than the last, some hardly start.
vec2 reachOf(Arc a, float n){
    if (a.cool > 0.0){
        float after = a.since - (frameTime() * BANG + a.phase - n) / BANG;   // seconds after letting go that it fired
        if (after > -0.001){
            float h = hash21(vec2(a.key + 13.0, n));
            return vec2(0.045 + 0.84 * exp(-after / 0.115) * (0.35 + 0.65 * h), (0.30 + 0.70 * h) * exp(-after / 0.24) * smoothstep(1.0, 0.72, a.cool));
        }
    }
    if (n < a.born + 0.5 && a.size < 0.66) return vec2(0.30 + 0.42 * hash11(a.key + 14.0), 0.8);
    return vec2(1.0);
}
// The first stroke is the bright one; two more follow it down the same way. A kick lights a standing arc again.
float flare(float t){ t = max(t, 0.0); return exp(-t * 24.0) + 0.45 * bell((t - 0.067) / 0.014) + 0.22 * bell((t - 0.133) / 0.020); }
float sing(){ return sat(0.85 * SYLLABLE * smoothstep(0.30, 0.85, VOICE) + 0.60 * SNAP); }   // a standing arc swells with the lead and the snare
float hitOf(Arc a){
    float again = KICK.y < a.age - 0.03 ? KICK.z * (0.35 + 0.65 * KICK.w) * flare(KICK.y) : 0.0;
    return max(flare(a.age), again);
}
// The light it throws follows its heat, not its strokes: a wide light that flickers is a strobe.
float heatOf(Arc a){
    return a.current * (1.0 - smoothstep(0.0, 0.55, a.cool)) * (0.80 + 0.32 * exp(-a.age * 6.8) + 0.24 * beat()) * (1.0 - 0.70 * squeeze());
}

// ---- a kick's own strikes: out from the badge toward where the music was loudest as it hit, most of the way to the
// cage. They leave on its frame and are gone in a fifth of a second: one, two in a big moment, three in the biggest.
const int KICKS = 3;
struct Strike { vec2 a, way; float key, power, glow; };                      // glow: smooth, what it throws on the scene
Strike strikeOf(int s){
    float v = max(KICK.y, 0.0), hk = KICK.z, w = hk * (0.22 + 0.46 * KICK.w + 0.32 * u_big);
    float g = (1.0 - smoothstep(0.050, 0.215, v)) * smoothstep(0.0, 0.31, hk);
    float most = s == 0 ? 1.0 : (s == 1 ? step(0.48, max(hk * KICK.w, 0.6 * step(0.5, u_drop))) : step(0.68, hk * KICK.w));
    float key = keyOf(vec3(KICK.x, float(s), 12.0 + floor(u_seed * 512.0)));
    float best = -1.0, th = 0.0;
    for (int t = 0; t < 3; t++){
        float a = TAU * hash11(key + float(t)), l = levelAt(a, 1.5, v) + 0.2 * hash11(key + 9.0 + float(t));
        if (l > best){ best = l; th = a; }
    }
    vec2 d = dirOf(th), e = vec2(aspect(), 1.0), tt = (e - sign(d) * u_disc.xy) / max(abs(d), vec2(1e-4));
    float L = max((min(tt.x, tt.y) - electrode()) * (0.46 + 0.36 * hk), 0.22) * (s == 0 ? 1.0 : 0.86);
    float I = w * g * most * (s == 0 ? 0.94 : (s == 1 ? 0.64 : 0.46));
    return Strike(u_disc.xy + electrode() * d, rot(0.55 * (hash11(key + 22.0) - 0.5)) * d * L, key, I * (0.5 + 0.9 * flare(v)), I);
}

// ---- the storm far behind: from one edge of the frame to another, some across it, some down it, some slantwise
struct Bolt { vec2 a, b; float key, power, leaf, far; };
Bolt boltOf(int j){
    vec4 s = u_discharge[ROW_SKY + j];
    float key = keyOf(vec3(s.x, u_seed * 65535.0, 2.0));
    vec3 h = hash23(vec2(key, 1.0));
    vec2 g = hash22(vec2(key, 2.0)), e = vec2(aspect(), 1.0) * 1.05;
    float side = g.x < 0.5 ? -1.0 : 1.0;
    vec2 a = vec2(-side * e.x, 1.7 * (h.x - 0.5)), b = vec2(side * e.x, 1.7 * (h.y - 0.5));
    if (h.z > 0.74){ a = vec2(side * e.x * (0.15 + 0.8 * h.x), e.y); b = vec2(-side * e.x, -0.9 + 1.1 * h.y); }
    else if (h.z > 0.40){ a = vec2(1.9 * e.x * (h.x - 0.5), e.y); b = vec2(a.x * 0.35 + 1.3 * e.x * (h.y - 0.5), -e.y); }
    float t = s.y;
    float flash = exp(-t * 17.0) + 0.55 * bell((t - 0.083) / 0.024) + 0.30 * bell((t - 0.183) / 0.030);
    return Bolt(a, b, key, s.z * (0.80 * flash + 0.50 * (1.0 - smoothstep(0.0, 1.0, s.w))),
                s.z * (0.95 * exp(-t * 9.0) + 0.16 * (1.0 - smoothstep(0.0, 0.8, s.w))), g.y);
}

#ifdef WF_VERTEX

// ================================================================================================ the points

// Light of one sample on a line: ds of it, drawn as a Gaussian. The line is as bright however many samples it has, and
// where they stand far apart each is wide enough to meet the next.
vec3 lineFlux(vec3 c, float ds, inout float r){ r = max(r, 0.62 * ds); return c * (0.56419 * ds / r); }

// One bend, -1..1: mostly slight, now and then sharp, as the kinks of real sparks are.
float kink(float r){ r = 2.0*r - 1.0; return r * (0.36 + 0.64*r*r); }

// The way from (0,0) to (1,0), broken near its middle, that point pushed aside, each half broken again: both ends stay
// put and it is as crooked at every scale. key: which way. stroke: which of its strokes. The broad bends are the
// channel's own and only sway; the smaller a bend the sooner a stroke finds another way round it, each in its own time,
// so a channel never changes everywhere at once. z: how bright this piece is (one seen end on is brighter). w: how
// much way there is here for a step of x (a path full of bends is longer than the line between its ends).
vec4 route(float x, float key, float stroke, float rough, int detail){
    vec2 lo = vec2(0.0), hi = vec2(1.0, 0.0);
    float cell = 1.0, bead = 0.5, share = 1.0;
    for (int j = 0; j < 9; ++j){
        if (j >= detail) break;
        float hold = j < 2 ? 0.0 : (j == 2 ? 14.0 : (j == 3 ? 9.0 : (j == 4 ? 5.0 : (j == 5 ? 3.0 : 1.0))));
        float gen = hold > 0.0 ? floor(stroke / hold + hash21(vec2(key + 5.0, cell))) : 0.0;
        vec3 r = hash33(vec3(key, cell, gen));
        float turn = rough * kink(r.y) * (j < 2 ? 0.86 : 1.0);
        if (j < 3) turn += 0.030 * sin(stroke / BANG * (1.6 + 1.9 * r.x) + TAU * r.z);
        if (j == 5) bead = r.z;
        float pivot = 0.36 + 0.28 * r.x;
        vec2 mid = mix(lo, hi, pivot) + perp(hi - lo) * turn;
        if (x < pivot){ hi = mid; x /= pivot; cell *= 2.0; share *= pivot; }
        else { lo = mid; x = (x - pivot) / (1.0 - pivot); cell = cell * 2.0 + 1.0; share *= 1.0 - pivot; }
    }
    return vec4(mix(lo, hi, x), bead, length(hi - lo) / share);
}

// A bend that would leave the frame turns back before the edge. (Eased against it instead, an arc ran along the edge as a
// straight line.)
vec2 insideCage(vec2 chord, vec2 p){
    vec2 v = p - chord, room = max(vec2(aspect(), 1.0) - sign(v) * chord, vec2(0.0));
    return p - 1.75 * sign(v) * max(abs(v) - 0.70 * room, vec2(0.0));
}

// The arc's channel at x (0 the rim .. 1 the cage) on stroke n. It bows upward as it heats, and what the older strokes
// left rises off it.
vec4 trunk(Arc a, float x, float n, int detail){
    vec2 ab = a.b - a.a;
    vec4 q = route(x, a.key, n, 0.37, detail);
    float pin = 4.0 * x * (1.0 - x);
    float held = max(a.age - a.since - (a.stroke - n) / BANG * step(a.cool, 0.0), 0.0);
    float lift = (0.05 + 0.09 * hash11(a.key + 9.0)) * (1.0 - exp(-held / 0.6)) + 0.11 * max(a.stroke - n, 0.0) / BANG * step(a.cool, 0.0);
    return vec4(insideCage(a.a + x * ab, a.a + ab * q.x + perp(ab) * q.y + vec2(0.0, pin * lift)), q.z, q.w * length(ab));
}

// A forked spark from root along way. Its first `stem` points are the stem, the rest its twigs, `per` each. charge:
// the share of the current left at this point, none at any tip. ds: the length this point stands for.
void fork(vec2 root, vec2 way, float key, int m, int stem, int per, int twigs, int detail, out vec2 p, out float charge, out float ds){
    float u = (float(m) + 0.5) / float(stem);
    charge = 1.0;
    ds = length(way) / float(stem);
    if (m >= stem){
        int k = min((m - stem) / per, twigs - 1);
        u = (float((m - stem) % per) + 0.5) / float(per);
        vec3 f = hash33(vec3(key, 900.0 + float(k), 1.0));
        float base = (float(k) + 0.35 + 0.6 * f.x) / (float(twigs) + 0.6);
        vec2 q = route(base, key, 0.0, 0.38, detail).xy;
        root += way * q.x + perp(way) * q.y;
        way = rot((k % 2 == 0 ? -1.0 : 1.0) * (0.30 + 0.60 * f.y)) * way * (1.0 - base) * (0.38 + 0.38 * f.z);
        key += 101.0 + 7.0 * float(k);
        charge = 0.62 * (1.0 - 0.7 * base);
        ds = length(way) / float(per);
    }
    vec4 q = route(u, key, 0.0, 0.38, detail);
    p = root + way * q.x + perp(way) * q.y;
    ds *= q.w;
    charge *= pow(1.0 - u, 0.85);
}

// The strokes: the newest and the four before it, each weaker, yellower and a little higher than the next.
void strokes(Arc a, int i, inout vec2 p, inout float radius, inout vec3 light){
    int s = i < 3072 ? 0 : 1 + (i - 3072) / 1536;
    float count = s == 0 ? 3072.0 : 1536.0, u = (float(s == 0 ? i : (i - 3072) % 1536) + 0.5) / count;
    float n = a.stroke - float(s);
    if (n < a.born - 0.5) return;
    float spent = max(frameTime() * BANG + a.phase - n, 0.0);                // how long ago it fired, in strokes
    vec2 r = reachOf(a, n);
    float x = u * r.x, hit = s == 0 ? hitOf(a) : 0.0;
    vec4 q = trunk(a, x, n, 8);
    float amp = 0.55 + 0.45 * hash21(vec2(a.key + 11.0, n));                 // no two strokes are alike, and now and
    if (hash21(vec2(a.key + 12.0, n)) < 0.09) amp *= 0.40;                   // then one hardly fires
    amp *= r.y * exp(-0.58 * spent) * (r.x < 1.0 ? pow(1.0 - u, 0.7) : 1.0);
    float ends = bell(x / 0.045) + (r.x < 1.0 ? 0.0 : bell((1.0 - x) / 0.040));
    p = q.xy;
    radius = 0.00128 * (0.55 + 0.75 * a.size) * (0.86 + 0.34 * a.current) * (s == 0 ? 1.0 + 0.40 * hit : 0.88) * (1.0 + 0.5 * ends);
    vec3 c = mix(sparkColor(), glass() * 1.9, sat(0.26 * spent + 0.10));
    float swell = 0.66 + 0.80 * sing();
    radius *= 0.92 + 0.22 * sing();
    light = lineFlux(c * a.current * amp * swell * 6.4 * (0.50 + 0.95 * q.z + 0.5 * ends + 0.8 * hit) * (1.0 - 0.58 * squeeze()),
                     q.w * r.x / count, radius);
}

// What the arc leaves along its way when it lets go: hot gas. It parts into beads where it was thinnest, and each
// rises, turns and goes out in its own time, from white through the song's colours to nothing.
void embers(Arc a, int i, inout vec2 p, inout float radius, inout vec3 light){
    float x = (float(i) + 0.5) / 4608.0, span = length(a.b - a.a), k = mod(a.key / 64.0, 997.0);
    vec4 q = trunk(a, x, floor((frameTime() - a.since) * BANG + a.phase + 0.001), 8);
    float e = 0.42 * vnoise(vec2(x * span * 15.0, k)) + 0.58 * vnoise(vec2(x * span * 62.0, k + 7.0));
    e = smoothstep(0.22, 0.80, e);
    float gone = smoothstep(0.80 * e - 0.10, 0.80 * e + 0.18, a.cool);
    float beads = mix(1.0, 2.2 * e * e * e, smoothstep(0.0, 0.26, a.cool));
    vec2 swirl = textureLod(u_noise, (vec3(q.xy * 6.0, a.since * 3.2) + 31.0 * hash23(vec2(a.key, 17.0))) / 64.0, 0.0).rg - 0.5;
    p = q.xy + vec2(0.0, a.since * (0.04 + 0.17 * e)) + swirl * 0.42 * a.since;
    radius = 0.0010 * (0.55 + 0.75 * a.size) + 0.0048 * a.cool * e;
    vec3 c = mix(mix(sparkColor(), glass() * 1.6, sat(4.0 * a.cool)), toLuma(C_MID, 0.27), smoothstep(0.20, 0.85, a.cool));
    light = lineFlux(c * a.current * (1.0 - gone) * beads * pow(1.0 - a.cool, 1.4) * 1.25, q.w / 4608.0, radius);
}

// The glow of the gas round the channel.
void sheath(Arc a, int i, inout vec2 p, inout float radius, inout vec3 light){
    bool halo = i >= 1024;
    float count = halo ? 256.0 : 1024.0, u = (float(halo ? i - 1024 : i) + 0.5) / count;
    vec2 r = reachOf(a, a.stroke);
    float x = u * r.x, glowing = heatOf(a) * (0.88 + 0.30 * sing() + 0.50 * hitOf(a)) * (r.x < 1.0 ? 1.0 - u : 1.0);
    vec4 q = trunk(a, x, a.stroke, 8);
    p = q.xy;
    radius = halo ? 0.0185 : 0.0054 * (0.75 + 0.45 * a.size);
    light = lineFlux(mix(gas(), glass(), 0.24 + 0.63 * x) * glowing * (halo ? 0.15 : 0.58), q.w * r.x / count, radius);
}

// A second way round a stretch of the channel: it parts, carries its share for a few strokes, and is gone.
void braid(Arc a, int i, inout vec2 p, inout float radius, inout vec3 light){
    int j = i / 1536;
    if (a.cool > 0.0 || a.size < 0.40 || reachOf(a, a.stroke).x < 1.0) return;
    float hold = 4.0 + 2.0 * float(j), clock = a.stroke / hold + 0.37 * float(j);
    float key = keyOf(vec3(a.key, 40.0 + float(j), floor(clock)));
    vec3 h = hash23(vec2(key, 1.0));
    float x0 = 0.66 * h.x, x1 = min(x0 + 0.16 + 0.42 * h.y, 1.0), u = (float(i % 1536) + 0.5) / 1536.0;
    vec2 A = trunk(a, x0, a.stroke, 8).xy, ab = trunk(a, x1, a.stroke, 8).xy - A;
    vec4 q = route(u, key, a.stroke, 0.44, 7);
    p = A + ab * q.x + perp(ab) * q.y;
    radius = 0.00092 * (0.7 + 0.45 * a.size);
    light = lineFlux(mix(sparkColor(), glass() * 1.6, 0.35) * a.current * (0.25 + 0.75 * h.z) * (1.0 - 0.5 * fract(clock)) * 2.9 * (0.4 + 1.1 * q.z)
                     * (1.0 - 0.58 * squeeze()), q.w * length(ab) / 1536.0, radius);
}

// Every way the spark tried: lit by the first stroke, dark three or four later. A kick lights a standing arc's again.
void tree(Arc a, int i, inout vec2 p, inout float radius, inout vec3 light){
    int j = i / 896;
    float t = a.age, power = 0.42 + 0.58 * min(a.size, 1.5);
    if (KICK.y < a.age - 0.03 && a.cool <= 0.0){ t = KICK.y; power = 0.80 * KICK.z * (0.25 + 0.75 * KICK.w); }
    float first = floor((frameTime() - t) * BANG + a.phase + 0.001), spent = frameTime() * BANG + a.phase - first;
    if (spent > 6.0) return;
    float key = keyOf(vec3(a.key, first, 60.0 + float(j)));
    vec3 h = hash23(vec2(key, 1.0)), g = hash23(vec2(key, 2.0));
    float x = reachOf(a, first).x * (float(j) + 0.15 + 0.7 * h.x) / 10.0;
    vec2 root = trunk(a, x, first, 8).xy;
    vec2 way = trunk(a, min(x + 0.06, 1.0), first, 4).xy - trunk(a, max(x - 0.06, 0.0), first, 4).xy;
    float L = length(a.b - a.a) * (0.055 + 0.27 * h.y * h.y) * (1.10 - 0.70 * x) * (0.50 + 0.50 * min(a.size, 1.5));
    way = rot((g.x < 0.5 ? -1.0 : 1.0) * (0.30 + 0.80 * g.y)) * way * (L / max(length(way), 1e-4)) * (spent < 1.0 ? 0.76 : 1.0);
    float charge, ds;
    fork(root, way, key, i % 896, 384, 128, 4, 6, p, charge, ds);
    radius = (0.00062 + 0.00075 * charge) * (0.75 + 0.32 * a.size);
    light = lineFlux(mix(gas() * 1.5, sparkColor(), 0.22 + 0.70 * charge) * a.current * power * charge * (0.45 + 0.55 * g.z) * exp(-0.60 * spent) * 4.6, ds, radius);
}

// Small sparks off a standing arc, more of them as the music moves.
void sides(Arc a, int i, inout vec2 p, inout float radius, inout vec3 light){
    int j = i / 320;
    if (a.cool > 0.25 || a.stroke < a.born + 1.5) return;
    float hold = 2.0 + float(j % 2);
    float key = keyOf(vec3(a.key, floor(a.stroke / hold + 0.31 * float(j)), 80.0 + float(j)));
    vec3 h = hash23(vec2(key, 1.0)), g = hash23(vec2(key, 2.0));
    if (h.x > 0.18 + 0.55 * beat() + 0.75 * sing()) return;
    float x = 0.05 + 0.88 * h.y;
    vec2 root = trunk(a, x, a.stroke, 8).xy, way = trunk(a, x + 0.05, a.stroke, 4).xy - trunk(a, x - 0.05, a.stroke, 4).xy;
    way = rot((g.x < 0.5 ? -1.0 : 1.0) * (0.45 + 0.85 * g.y)) * way / max(length(way), 1e-4) * (0.030 + 0.15 * h.z * h.z);
    float charge, ds;
    fork(root, way, key, i % 320, 192, 64, 2, 5, p, charge, ds);
    radius = 0.00058 + 0.00050 * charge;
    light = lineFlux(mix(gas() * 1.5, sparkColor(), 0.25 + 0.6 * charge) * charge * a.current * (0.5 + 0.5 * g.z) * 2.7 * (1.0 - 4.0 * a.cool), ds, radius);
}

// Where it lands the wires round its foot reach out to meet it.
void leaders(Arc a, int i, inout vec2 p, inout float radius, inout vec3 light){
    int j = i / 512;
    if (a.cool > 0.2 || reachOf(a, a.stroke).x < 1.0) return;
    float key = keyOf(vec3(a.key, floor(a.stroke / 2.0 + 0.4 * float(j)), 100.0 + float(j)));
    vec3 h = hash23(vec2(key, 1.0)), g = hash23(vec2(key, 2.0));
    vec2 way = normalize(a.a - a.b);
    way = rot((g.x < 0.5 ? -1.0 : 1.0) * (0.35 + 0.95 * g.y)) * way * (0.030 + 0.12 * h.y * h.y) * (0.6 + 0.5 * a.size) * (1.0 + 0.5 * hitOf(a));
    float charge, ds;
    fork(a.b, way, key, i % 512, 256, 64, 4, 5, p, charge, ds);
    radius = 0.00060 + 0.00058 * charge;
    light = lineFlux(mix(glass() * 1.5, sparkColor(), 0.25 + 0.6 * charge) * charge * a.current * (0.35 + 0.65 * h.z) * 3.6 * (1.0 - 5.0 * a.cool), ds, radius);
}

// Metal thrown off where it bites: droplets with the strike's speed that arc down and lose their heat.
void spatter(Arc a, int i, inout vec2 p, inout float radius, inout vec3 light){
    float j = float(i / 16);
    vec3 h = hash23(vec2(a.key, j + 270.0));
    bool foot = h.y < 0.68;
    vec2 v = foot ? a.a - a.b : a.b - a.a;
    float start = (foot ? 0.034 : 0.0) + 0.23 * sq(h.x);
    float t = max(0.0, a.age - start), life = t / (0.09 + 0.46 * sq(h.z));
    if (a.age < start || life > 1.0) return;
    float tail = float(i % 16) / 15.0, back = max(0.0, t - 0.0150 * tail);    // sixteen points: the streak it draws
    v = rot(2.7 * (hash11(a.key + j + 189.0) - 0.5)) * v / max(length(v), 1e-4);
    float speed = (0.25 + 1.9 * sq(hash11(a.key + j + 459.0))) * (0.65 + 0.4 * a.size);
    p = (foot ? a.b : a.a) + v * speed * back / (1.0 + 2.4 * back) - vec2(0.0, 1.5 * back * back);
    radius = 0.00055 + 0.00060 * h.z;
    light = mix(glass() * 1.4, sparkColor(), bell(life / 0.30)) * (1.0 - life) * (1.0 - 0.8 * tail) * sq(h.z) * (0.5 + 0.5 * a.size) * a.current * 1.0;
}

void arcPoint(int i, Arc a, inout vec2 p, inout float radius, inout vec3 light){
    if (i < 9216){
        if (a.cool > 0.0 && i >= 4608) embers(a, i - 4608, p, radius, light);
        else strokes(a, i, p, radius, light);
    }
    else if (i < 10496) sheath(a, i - 9216, p, radius, light);
    else if (i < 13568) braid(a, i - 10496, p, radius, light);
    else if (i < 22528) tree(a, i - 13568, p, radius, light);
    else if (i < 23808) sides(a, i - 22528, p, radius, light);
    else if (i < 25344) leaders(a, i - 23808, p, radius, light);
    else spatter(a, i - 25344, p, radius, light);
}

// A kick's strike: cold air, so it is violet where an arc is gold. The stem, what the stroke before left, its glow, and
// a dozen branches that fork again.
void strikePoint(int i, int s, inout vec2 p, inout float radius, inout vec3 light){
    Strike k = strikeOf(s);
    if (k.power < 0.004) return;
    float n = floor(max(KICK.y, 0.0) * BANG + 0.001), L = length(k.way), thin = 0.55 + 0.45 * min(k.glow * 1.6, 1.4);
    if (i < 5504){
        int part = i < 3072 ? 0 : (i < 4608 ? 1 : (i < 5376 ? 2 : 3));
        float count = part == 0 ? 3072.0 : (part == 1 ? 1536.0 : (part == 2 ? 768.0 : 128.0));
        float u = (float(i - (part == 0 ? 0 : (part == 1 ? 3072 : (part == 2 ? 4608 : 5376)))) + 0.5) / count;
        if (part == 1 && n < 0.5) return;
        vec4 q = route(u, k.key, n - (part == 1 ? 1.0 : 0.0), 0.31, 8);
        p = k.a + k.way * q.x + perp(k.way) * q.y;
        float tip = pow(1.0 - u, 0.62), root = bell(u / 0.07);
        radius = part < 2 ? 0.00150 * thin * (0.45 + 0.75 * tip + 0.4 * root) : (part == 2 ? 0.0060 : 0.0185);
        vec3 c = part < 2 ? mix(cold() * 1.4, sparkColor(), 0.30 + 0.60 * tip) : cold();
        float I = part == 0 ? 6.6 * (0.55 + 0.9 * q.z + 0.6 * root) : (part == 1 ? 2.6 : (part == 2 ? 0.80 : 0.20));
        light = lineFlux(c * I * tip * (part == 2 || part == 3 ? k.glow : k.power), q.w * L / count, radius);
    } else {
        int j = (i - 5504) / 960;
        float key = k.key + 64.0 * float(j + 1) + 1.0, charge, ds;
        vec3 h = hash23(vec2(key, 1.0)), g = hash23(vec2(key, 2.0 + n));
        float x = 0.05 + 0.90 * (float(j) + 0.1 + 0.8 * h.x) / 12.0;
        vec2 q = route(x, k.key, n, 0.31, 8).xy;
        vec2 way = rot((h.y < 0.5 ? -1.0 : 1.0) * (0.24 + 0.62 * h.z)) * k.way * (1.0 - 0.80 * x) * (0.22 + 0.46 * hash11(key + 3.0));
        fork(k.a + k.way * q.x + perp(k.way) * q.y, way, key, (i - 5504) % 960, 480, 160, 3, 6, p, charge, ds);
        radius = (0.00062 + 0.00078 * charge) * (0.6 + 0.5 * thin);
        light = lineFlux(mix(cold() * 1.4, sparkColor(), 0.12 + 0.70 * charge) * charge * k.power * (1.0 - 0.55 * x) * (0.45 + 0.75 * g.x) * 4.4, ds, radius);
    }
}

// A bolt of the storm: the same crooked way, thinner and dimmer, its branches lit by the first stroke.
void skyPoint(int i, int j, inout vec2 p, inout float radius, inout vec3 light){
    if (u_discharge[ROW_SKY + j].z <= 0.0) return;
    Bolt b = boltOf(j);
    vec2 ab = b.b - b.a;
    vec3 tint = mix(vec3(0.52, 0.36, 1.0), toLuma(C_HI, 0.55), 0.66);
    float span = length(ab);
    if (i < 4480){
        bool halo = i >= 4096;
        float count = halo ? 384.0 : 4096.0, x = (float(halo ? i - 4096 : i) + 0.5) / count;
        vec4 q = route(x, b.key, 0.0, 0.35, 9);
        p = b.a + ab * q.x + perp(ab) * q.y;
        radius = halo ? 0.0185 : mix(0.0019, 0.0011, b.far);
        light = lineFlux(tint * b.power * (halo ? 0.040 : mix(0.66, 0.32, b.far) * (0.40 + 1.2 * q.z)), q.w * span / count, radius);
    } else {
        int k = (i - 4480) / 1088;
        float key = keyOf(vec3(b.key, 7.0, float(k))), charge, ds;
        vec3 h = hash23(vec2(key, 1.0));
        vec2 g = hash22(vec2(key, 2.0));
        vec2 q = route((float(k) + 0.1 + 0.8 * h.x) / 6.0, b.key, 0.0, 0.35, 9).xy;
        vec2 way = rot((g.x < 0.5 ? -1.0 : 1.0) * (0.28 + 0.46 * g.y)) * ab * (0.05 + 0.20 * h.y * h.y);
        fork(b.a + ab * q.x + perp(ab) * q.y, way, key, (i - 4480) % 1088, 512, 192, 3, 7, p, charge, ds);
        radius = mix(0.0013, 0.0009, b.far);
        light = lineFlux(tint * b.leaf * charge * mix(0.62, 0.30, b.far) * (0.35 + 0.65 * h.z), ds, radius);
    }
    // behind the badge, and swallowed by its glow before that
    light *= smoothstep(0.010, 0.16, length(p - u_disc.xy) - electrode());
}

// The corona: hundreds of hair-fine brushes on the metal, as long as the band there is loud, so the rim carries the whole
// spectrum however quiet it is. It stands up in a build.
void corona(int i, inout vec2 p, inout float radius, inout vec3 light){
    float f = float(i / 64), hold = 1.0 + floor(3.0 * hash11(f + 211.0));
    float key = keyOf(vec3(f, floor(frameTime() * BANG / hold + hash11(f + 97.0)), 5.0)), charge, ds;
    vec3 h = hash23(vec2(key, 1.0));
    float th = TAU * (f + h.x) / 192.0;
    float V = (0.07 + 0.62 * levelAt(th, 1.2, 0.0) * (0.35 + 0.65 * VOLUME) + 0.95 * u_build * u_build + 0.40 * beat()) * (1.0 - 0.55 * squeeze());
    vec2 d = dirOf(th);
    fork(u_disc.xy + (electrode() - 0.002) * d, rot(0.95 * (h.z - 0.5)) * d * (0.007 + 0.064 * V) * (0.30 + 1.25 * h.y * h.y) * scale(), key, i % 64, 40, 24, 1, 4, p, charge, ds);
    radius = 0.00062;
    light = lineFlux(mix(gas() * 1.6, sparkColor(), 0.25 + 0.45 * charge) * charge * (0.30 + 1.15 * V), ds, radius);
}

// Hats: sparks that creep from one winding of the rim to another.
void creep(int i, inout vec2 p, inout float radius, inout vec3 light){
    float f = float(i / 256), u = (float(i % 256) + 0.5) / 256.0;
    float key = keyOf(vec3(f, floor(frameTime() * BANG / 2.0 + hash11(f + 31.0)), 6.0));
    vec3 h = hash23(vec2(key, 1.0)), g = hash23(vec2(key, 2.0));
    float power = sat(0.85 * u_hit + 0.45 * SNAP + 0.12 * u_high) * (0.4 + 0.6 * VOLUME);
    if (h.x > 0.95 * power) return;
    float th = TAU * h.y, R = electrode();
    vec2 A = u_disc.xy + R * dirOf(th), B = u_disc.xy + R * dirOf(th + (h.z < 0.5 ? -1.0 : 1.0) * (0.06 + 0.20 * g.x));
    vec4 q = route(u, key, 0.0, 0.50, 6);
    vec2 ab = B - A, out_ = normalize(0.5 * (A + B) - u_disc.xy);
    p = A + ab * q.x + perp(ab) * q.y + out_ * length(ab) * (0.18 + 0.42 * g.y) * 4.0 * u * (1.0 - u);
    radius = 0.00078;
    light = lineFlux(mix(gas() * 1.5, sparkColor(), 0.7) * (0.5 + 0.5 * g.z) * (0.7 + 1.6 * power) * (0.5 + q.z), q.w * length(ab) / 256.0, radius);
}

// The cage answers a snare: its wires spit inward. In a build they crackle of themselves, more and more.
// Kept small and faint (the owner, 2026-12-16: the edge fringes "barely noticeable, but still there"): FRINGE_REACH of
// their length, FRINGE_LIGHT of their light.
const float FRINGE_REACH = 0.55, FRINGE_LIGHT = 0.25;
void cage(int i, inout vec2 p, inout float radius, inout vec3 light){
    float f = float(i / 384), phase = hash11(f + 61.0), T = frameTime();
    float first = floor((T - SNARE.y) * BANG + phase + 0.001), spent = T * BANG + phase - first;
    float power = SNARE.z * (0.12 + 0.88 * SNARE.w * SNARE.w) * exp(-0.50 * spent), tense = 0.85 * pow(u_build, 1.6) * (1.0 - squeeze());
    float key = keyOf(vec3(f, SNARE.x, 7.0));
    if (tense > power){
        float clock = T * BANG / 3.0 + 7.0 * phase;
        key = keyOf(vec3(f, floor(clock), 8.0));
        power = tense * (1.0 - 0.6 * fract(clock)) * step(hash11(key + 3.0), 0.25 + 0.75 * tense);
    }
    if (power < 0.03) return;
    vec3 h = hash23(vec2(key, 1.0)), g = hash23(vec2(key, 2.0));
    vec2 b = wall((f + h.x) / 28.0 * around());
    vec2 in_ = abs(b.x) > aspect() - 1e-3 ? vec2(-sign(b.x), 0.0) : vec2(0.0, -sign(b.y));
    float charge, ds;
    fork(b, rot(1.5 * (g.x - 0.5)) * in_ * (0.025 + 0.19 * h.y * h.y) * (0.45 + 0.75 * sat(power)) * FRINGE_REACH, key, i % 384, 192, 64, 3, 6, p, charge, ds);
    radius = 0.00058 + 0.00055 * charge;
    light = lineFlux(mix(glass() * 1.5, sparkColor(), 0.20 + 0.6 * charge) * charge * power * (0.35 + 0.65 * g.z) * 3.4 * FRINGE_LIGHT, ds, radius);
}

const int PER_ARC = 25856, PER_BOLT = 11008, PER_STRIKE = 17024;
const int AT_SKY = ARCS * PER_ARC, AT_STRIKE = AT_SKY + SKY * PER_BOLT, AT_CORONA = AT_STRIKE + KICKS * PER_STRIKE, AT_CREEP = AT_CORONA + 192 * 64, AT_CAGE = AT_CREEP + 14 * 256;
void particle(int id, out vec2 p, out float radius, out vec3 light){
    p = vec2(0.0); radius = 0.0; light = vec3(0.0);
    if (id < AT_SKY){
        int k = id / PER_ARC;
        if (u_discharge[ROW_ARC + k].z > 0.0) arcPoint(id % PER_ARC, arcOf(k), p, radius, light);
    }
    else if (id < AT_STRIKE) skyPoint((id - AT_SKY) % PER_BOLT, (id - AT_SKY) / PER_BOLT, p, radius, light);
    else if (id < AT_CORONA) strikePoint((id - AT_STRIKE) % PER_STRIKE, (id - AT_STRIKE) / PER_STRIKE, p, radius, light);
    else if (id < AT_CREEP) corona(id - AT_CORONA, p, radius, light);
    else if (id < AT_CAGE) creep(id - AT_CREEP, p, radius, light);
    else cage(id - AT_CAGE, p, radius, light);
    radius = min(radius, 14.0 * PX);
    // Nothing lands on the badge: what is under it is its own light.
    float gap = length(p - u_disc.xy) - u_disc.z;
    light *= smoothstep(max(0.023 * scale(), 2.3 * radius), max(0.032 * scale(), 2.9 * radius), gap);
    if (dot(light, light) < 1e-10) radius = 0.0;
}

#else

// ================================================================================================ the full screen

// ---- the light: the discharge is the only light there is
// A straight source from a to b on a surface h away, at p: 1 under a long source, (h/d)^2 far from it, its length
// over 2h under a short one (a line light, cos-weighted).
float lineLight(vec2 p, vec2 a, vec2 b, float h){
    vec2 ab = b - a;
    float L = max(length(ab), 1e-4);
    vec2 ap = p - a;
    float s = dot(ap, ab / L);
    float q2 = max(dot(ap, ap) - s * s, 0.0) + h * h;
    return 0.5 * h * h / q2 * (s / sqrt(q2 + s * s) + (L - s) / sqrt(q2 + sq(L - s)));
}
vec2 g_p;
bool g_in;                       // the pixel is on the badge: only the light matters
float g_contact = 0.0;
float g_Eb = 0.0, g_Ebg = 0.0;   // light on the badge, on the backdrop
void light(vec2 a, vec2 b, float I, float h){
    if (g_in) g_Eb += I * lineLight(g_p, a, b, 0.10);
    else {
        g_Ebg += I * lineLight(g_p, a, b, h);
        g_contact += I * min(1.0, length(b - a) * 16.0) * glow(length(g_p - a), 0.039);
    }
}

// ---- the sparks at the rim
// A random function of straight pieces between random values at the integers, -1..1, and its slope; 0 at x = 0.
vec2 pl(float x, float seed){
    float i = floor(x), f = x - i;
    float a = i == 0.0 ? 0.5 : hash11(i + seed), b = hash11(i + 1.0 + seed);
    return vec2(mix(a, b, f) * 2.0 - 1.0, 2.0 * (b - a));
}
// The sideways wander of a spark u along its way (u >= 0), and its slope: straight pieces with kinks at every scale,
// about the same angle at each. seed.x throws its broad bends, seed.y the fine ones: a spark that keeps its stem
// while it crackles keeps the first. scale: the size of its largest kinks against a long spark's.
vec2 kinks(float u, vec2 seed, int oct, float scale){
    vec2 s = vec2(0.0);
    float F = 2.6 / scale, A = 0.13 * scale;
    for (int k = 0; k < 5; k++){
        if (k >= oct) break;
        vec2 n = pl(u * F, (k < 2 ? seed.x : seed.y) + 1009.0 * float(k));
        s += A * vec2(n.x, n.y * F);
        F *= 2.75; A *= 0.364;
    }
    return s;
}

// a lit channel at distance d with current I: a white-hot core, a tight glow and a wide one.
// d: the distance to the channel; dv: the sideways offset, a little more on its steep pieces but smooth across
// every kink (the glows read it: the true distance changes its slope at each kink and draws a comb in a wide glow).
void addLight(inout vec3 acc, float d, float dv, float I){
    float wc = max(0.6 * PX, 0.0013 * sqrt(I));
    acc.x += I * exp(-sq(d / wc));
    acc.y += I * 0.0055 * 0.0055 / (dv * dv + 0.0055 * 0.0055);
    acc.z += I * 0.03 * 0.03 / (dv * dv + 0.03 * 0.03) * (1.0 - smoothstep(0.045, 0.08, dv));
}

// One discharge leaving its root along u, tilted (tb: the tangent of its angle off straight out), its shape that of
// one L long, Lv of it there so far (a spark grows along the path it keeps), carrying current I; the pixel is u along
// and lat across. It forks: nb branches, each leaving at an angle and bending back toward the field (straight out),
// carrying a share of the current; the current thins toward every tip.
void discharge(inout vec3 acc, float u, float lat, float L, float Lv, float I, float tb, vec2 seed, float scale, int oct, int nb){
    if (u < -0.03 || u > Lv + 0.10) return;
    float uc = clamp(u, 0.0, Lv);
    vec2 k = kinks(uc, seed, oct, scale);
    float w = tb * uc + k.x, sl = tb + k.y;
    float off = max(u - Lv, 0.0) + max(-u, 0.0);
    float d = length(vec2(abs(lat - w) / sqrt(1.0 + sl * sl), off));
    addLight(acc, d, length(vec2(lat - w, off)), I * (1.0 - 0.8 * pow(uc / Lv, 1.4)) * (1.0 - smoothstep(0.0, 0.030, off)));
    for (int b = 0; b < 7; b++){
        if (b >= nb) break;
        float bs = seed.y + 37.0 * (float(b) + 1.0);
        float ub = L * (0.10 + 0.82 * hash11(bs + 3.0));
        if (ub > Lv - 0.004) continue;
        float s = u - ub;
        float lb = min((L - ub) * (0.25 + 0.6 * hash11(bs + 5.0)), 1.2 * (Lv - ub)) + 0.008;
        if (s < -0.02 || s > lb + 0.08) continue;
        float sc = clamp(s, 0.0, lb);
        vec2 kp = kinks(ub, seed, oct, scale);
        float wp = tb * ub + kp.x, slp = tb + kp.y;
        float ta = (hash11(bs + 7.0) < 0.5 ? -1.0 : 1.0) * (0.5 + 0.8 * hash11(bs + 11.0));
        float D = 0.03 + 0.10 * hash11(bs + 13.0) * scale;
        float bend = exp(-sc / D);
        vec2 kb = kinks(sc, vec2(bs + 1313.0), max(oct - 1, 1), 0.55 * scale);
        float wb = wp + (slp + ta) * D * (1.0 - bend) + kb.x;
        float slb = (slp + ta) * bend + kb.y;
        float ob = max(s - lb, 0.0) + max(-s, 0.0);
        float db = length(vec2(abs(lat - wb) / sqrt(1.0 + slb * slb), ob));
        float Ib = I * (1.0 - 0.8 * pow(ub / Lv, 1.4)) * (0.22 + 0.3 * hash11(bs + 17.0)) * (1.0 - 0.85 * pow(sc / lb, 1.2));
        addLight(acc, db, length(vec2(lat - wb, ob)), Ib * (1.0 - smoothstep(0.0, 0.020, ob)));
    }
}

// the cover far behind, dim (the Default looks' backdrop); the arcs light it
vec3 cover_back(vec2 p, float r){
    vec2 extent = vec2(aspect(), 1.0);
    vec2 drift = 0.008 * vec2(sin(0.031 * u_time + 4.0 * u_seed), cos(0.023 * u_time + 9.0 * u_seed));
    float zoom = 0.95 * (1.0 + 0.010 * sin(0.045 * u_time + TAU * u_seed) + 0.012 * u_energy);
    vec2 c = (p - drift) / zoom, e = extent - abs(c);
    float m = smoothstep(0.0, 0.52, e.x) * smoothstep(0.0, 0.44, e.y);
    vec3 pic = art_soft(c * 0.5 / extent + 0.5, 3.0 + 1.0 * (1.0 - smoothstep(0.44, 1.2, r)));
    pic = art_cap(pic * art_gain(0.009), 0.041);
    // 1.15: the owner, 2026-12-15: "make cover art 15% more visible"
    return 1.15 * mix(vec3(luma(pic)), pic, 0.85) * smoothstep(0.0, 1.0, m);
}

// Where an arc lands: the wire it stands on, and the mesh round it, lit.
vec3 landing(Arc a, vec2 p){
    vec2 q = p - a.b;
    float r = length(q);
    if (r > 0.53) return vec3(0.0);
    float hot = heatOf(a) * (1.0 - smoothstep(0.0, 0.30, a.cool));
    vec2 depth = vec2(aspect(), 1.0) - abs(p);
    float z = min(depth.x, depth.y);
    float edge = bell(z / 0.081);
    vec3 tint = glass();
    float hit = hitOf(a);
    vec3 col = tint * (0.69 * bell(r / 0.065) + 0.086 * bell(r / 0.19) + 0.093 * edge * bell(r / 0.24));
    col += sparkColor() * (3.2 * bell(r / 0.015) + 0.62 * bell(z / 0.007) * bell(r / 0.081));
    vec2 wire = abs(fract(vec2(p.x + p.y, p.x - p.y) / 0.046 + 0.5) - 0.5);
    float mesh = bell(min(wire.x, wire.y) / (0.030 + 0.76 * PX / 0.046));
    col += tint * mesh * edge * bell(r / 0.24) * (0.095 + 0.16 * hit);
    return col * (0.76 + 0.44 * hit + 0.28 * beat()) * hot * (0.55 + 0.45 * a.size) * (1.0 - smoothstep(0.35, 0.51, r));
}

// Polished conductor with a recessed, dark track. The outside edge takes
// the light from the nearest strike. Tiny windings catch each band's note.
vec3 bezel(float th, float h, float px){
    vec3 copper = toLuma(C_MID, 0.37);
    vec3 gold = toLuma(C_HI, 0.58);
    vec3 ion = gas();
    float shine = sq(0.5 + 0.5*cos(3.0*th + 0.19*u_flow + 1.2*sin(th*2.0 - 0.28*u_flow)));
    float lit = g_contact / (1.0 + 0.43*g_contact);
    float band = levelAt(th, 1.9, 0.0);
    float roll = 0.085 + 0.49*shine + 0.44*lit;
    float wind = 0.5 + 0.5*cos(168.0*th);
    wind = mix(wind, 0.5, smoothstep(0.004, 0.010, px));
    vec3 rim = mix(copper, gold, shine);
    vec3 col = rim*(0.008 + 0.021*shine);
    col += gold * roll * bell((h - 0.003)/(0.0014 + 0.36*px));
    col += mix(rim, ion, 0.48) * (0.085 + 0.32*band + 0.2*lit) * bell((h - 0.014)/(0.0011 + 0.28*px));
    col += mix(rim, ion, 0.63) * (0.22 + 0.78*wind) * (0.07 + 0.38*band + 0.21*lit) * bell((h - 0.026)/0.0042);
    col += mix(rim, sparkColor(), 0.38) * (0.19 + roll + 0.62*band) * bell((h - 0.032)/(0.0015 + 0.33*px));
    col += ion * (0.13 + 0.51*lit) * bell((h - 0.035)/0.0038);
    return col;
}

// A pin spark in the recess, one clockwise lap. Distances are along and
// across the curved track. Even the two little whiskers have soft tails.
vec3 pilot(float th, float h, float px, float tf){
    float along = wrapPi(th - TAU*progress()) * (u_disc.z/scale() + 0.014);
    float across = h - 0.014;
    float d = length(vec2(along, across));
    float w = sqrt(sq(0.00225) + 0.23*px*px);
    vec3 ice = mix(vec3(0.67, 0.89, 1.0), sparkColor(), 0.46);
    vec3 col = ice*2.2*bell(d/w)*sq(0.00225/w);
    col += mix(vec3(0.23, 0.50, 1.0), toLuma(C_HOT, 0.55), 0.42) * (0.46*bell(d/0.0052) + 0.10*bell(d/0.009));
    float age = abs(along);
    float seed = 41.0*floor(tf/4.0) + step(0.0, along)*791.0;
    float s = pl(age*360.0, seed).x * 0.0021;
    float tail = bell(age/(along < 0.0 ? 0.015 : 0.008));
    return col + ice * 0.68 * tail * bell((across - s)/(0.00087 + 0.30*px));
}

vec4 scene(vec2 p, vec2 uv){
    vec2 c = u_disc.xy, x = p - c;
    float r = length(x), R = electrode();
    float th = r > 1e-6 ? atan(x.x, x.y) : 0.0;
    g_p = p;
    g_in = r < u_disc.z - 2.0 * PX;
    if (g_in && u_badge_light == 0) return vec4(0.0, 0.0, 0.0, 1.0);
    float lift = smoothstep(0.0, 1.0, u_energy);
    float build = smoothstep(0.0, 1.0, u_build);
    float tick = floor(frameTime() * 60.0 + 0.5);
    float u = r - R;
    vec3 acc = vec3(0.0);

    // ---- the kick's strikes carry the charge while they stand: the other sparks draw back a little
    vec3 splash = vec3(0.0);
    float struck = 0.0;
    for (int s = 0; s < KICKS; ++s){
        Strike k = strikeOf(s);
        if (k.glow < 0.004) continue;
        struck += k.glow;
        light(k.a, k.a + k.way, 2.2 * k.glow, 0.19);
        if (g_in) continue;
        float r0 = length(p - k.a);
        splash += k.glow * (sparkColor() * 2.0 * bell(r0 / 0.013) + gas() * 0.8 * bell(r0 / 0.052));
    }
    float Lkick = (1.0 - 0.27 * sat(struck)) * (1.0 - 0.76 * squeeze());

    // the waveform itself: each frame's sparks are as strong as the sound in the frame's own moment
    float wNear = 0.0, wAll = 0.0;
    for (int k = 0; k < 8; k++){
        vec2 wv = wave(0.06 + 0.88 * (float(k) + 0.5) / 8.0);
        float e = 0.5 * (wv.x * wv.x + wv.y * wv.y);
        wAll += e;
        if (k >= 2 && k <= 5) wNear += e;
    }
    float drive = clamp(sqrt(wNear / 4.0) / max(sqrt(wAll / 8.0), 1e-3), 0.6, 1.4);
    float attack = sat(0.48 * SNAP + 0.42 * SYLLABLE + 0.51 * u_hit);

    // ---- the notes: each has its place on the rim and keeps its stem while it sounds
    for (int n = 0; n < NOTES; ++n){
        vec4 note = u_discharge[ROW_NOTE + n];
        if (note.y <= 0.0) continue;
        float id = floor(note.w), pan = (note.w - id - 0.5) / 0.45;
        float place = PI * (0.03 + 0.94 * note.x), lead = hash11(id + 3.0) < 0.5 ? -1.0 : 1.0;
        for (int side = 0; side < 2; ++side){
            float sgn = side == 0 ? -1.0 : 1.0;
            float reach = note.y * (sgn == lead ? 1.0 : 0.56) * sat(1.0 + 1.3 * sgn * pan);
            if (reach < 0.03) continue;
            float key = keyOf(vec3(id, float(side), 11.0 + floor(u_seed * 512.0)));
            float gen = floor(tick / 3.0 + hash11(key));
            vec3 h = hash23(vec2(key, gen));
            float th0 = sgn * place + 0.20 * (hash11(key + 1.0) - 0.5) + 0.018 * (h.z - 0.5);
            float L = (0.026 + 0.66 * reach) * (0.84 + 0.32 * h.x) * Lkick;
            float Lv = L * (note.z < 0.014 ? 0.60 : 1.0);
            float I = (0.40 + 1.05 * reach) * (0.72 + 0.40 * h.y) * drive * (1.0 + 0.35 * attack) * (1.0 - 0.61 * squeeze());
            float tb = (hash11(key + 4.0) - 0.5) * 0.85;
            vec2 d0 = dirOf(th0), a0 = c + R * d0;
            light(a0, a0 + Lv * (d0 + tb * vec2(d0.y, -d0.x)), 0.55 * I, 0.18);
            if (g_in) continue;
            float lat = r * wrapPi(th - th0);
            if (abs(lat) > 0.78 * L + 0.16 || u > Lv + 0.10) continue;
            discharge(acc, u, lat, L, Lv, I, tb, vec2(key, floor(h.z * 65536.0) * 64.0), clamp(L / 0.55, 0.3, 1.3), 4, 2 + int(4.5 * h.x));
        }
    }

    // ---- static: short sparks where the charge has gathered. It wanders round the rim with the music, so it is never
    // the same all the way round, and it waits for something to happen: few sparks between sounds, many on one
    float dens = (0.16 + 0.26 * VOLUME + 0.95 * attack + 0.14 * build) * (1.0 - 0.59 * squeeze());
    float Lscale = (0.52 + 0.28 * VOLUME + 0.66 * attack) * (1.0 - 0.23 * u_drop) * Lkick;
    float gather = 0.63 * u_flow + 1.9 * sin(0.21 * u_flow + TAU * u_seed);
    const int NS = 13;
    for (int ci = 0; ci < NS; ++ci){
        float fc = float(ci);
        float ph = hash11(fc + 53.0);
        float group = floor(u_time * (4.0 + 7.0 * ph) + ph);
        float foot = hash21(vec2(group, fc + u_seed * 1024.0));
        float count = (ph < 0.33 ? 3.0 : (ph < 0.86 ? 2.0 : 1.0));
        float frame = tick + floor(11.0 * ph);
        float inb = mod(frame, count), age = inb / 60.0;
        float cs = floor(hash21(vec2(floor(frame / count), fc + 513.0 * u_seed)) * 65536.0) * 64.0;
        float th0 = TAU * (fc + foot) / float(NS) + 0.063 * (hash11(cs) - 0.5);
        float lv = levelAt(th0, 1.2, age);
        float pk = riseAt(th0, age);
        float power = lv * (0.54 + 0.46 * VOLUME) + 0.43 * pk + 0.13 * build;
        float here = 0.5 + 0.5 * cos(th0 - gather);
        if (hash11(cs + 1.0) > dens * smoothstep(0.023, 0.37, power) * (0.45 + 1.15 * here)) continue;
        float hl = hash11(cs + 2.0);
        float Lf = (0.34 * sqrt(power) * (0.22 + 0.80 * hl * hl) + 0.43 * pk * (0.29 + 0.65 * hl)) * Lscale * (0.70 + 0.50 * here) + 0.014;
        float Lv = Lf * (count > 1.0 && inb < 0.5 ? 0.67 : 1.0);
        float I = (0.32 + 0.82 * power) * (0.56 + 0.44 * hl) * (0.74 + 0.26 * hash11(cs + 3.0)) * drive
                * (1.0 + 0.42 * attack) * (1.0 - 0.61 * squeeze());
        float tb = (hash11(cs + 4.0) - 0.5) * 0.9;
        vec2 d0 = dirOf(th0), a0 = c + R * d0;
        light(a0, a0 + Lv * (d0 + tb * vec2(d0.y, -d0.x)), 0.55 * I, 0.18);
        if (g_in) continue;
        float lat = r * wrapPi(th - th0);
        if (abs(lat) > 0.78 * Lf + 0.16 || u > Lv + 0.10) continue;
        int nb = 2 + int(5.0 * hash11(cs + 5.0) * (0.3 + 0.7 * hl));
        discharge(acc, u, lat, Lf, Lv, I, tb, vec2(floor(hash11(cs + 6.0) * 65536.0) * 64.0), clamp(Lf / 0.55, 0.3, 1.3), 4, nb);
    }

    // ---- the arcs: their light, and where they stand
    for (int i = 0; i < ARCS; ++i){
        if (u_discharge[ROW_ARC + i].z <= 0.0) continue;
        Arc arc = arcOf(i);
        float heat = heatOf(arc), reach = reachOf(arc, arc.stroke).x;
        light(arc.a, mix(arc.a, arc.b, reach), heat * 1.36, 0.183);
        if (g_in) continue;
        if (reach > 0.99 || arc.cool > 0.0) splash += landing(arc, p);
        float r0 = length(p - arc.a);
        splash += heat * (sparkColor() * 2.55 * bell(r0 / 0.012) + gas() * 0.64 * bell(r0 / 0.049));
    }

    // ---- the badge: dimmed, lit by its own sparks from where they stand (its equalizer still glows on its own)
    if (g_in){
        vec2 qb = x / u_disc.z;
        float Lb = 0.61 + 1.48 * g_Eb / (1.0 + 0.53 * g_Eb);
        if (u_badge_light == 2){
            vec3 m = meter(qb, 1.0);
            return vec4(m.x * Lb, m.yz, 1.0);
        }
        float tintb = smoothstep(-0.6, 0.6, qb.x);
        float e = 0.10 * sat(g_Eb - 0.3);
        return vec4(Lb, e * (1.0 - tintb), e * tintb, 1.0);
    }

    // The storm lights the cloud it is in.
    float storm = 0.0;
    for (int j = 0; j < SKY; ++j){
        if (u_discharge[ROW_SKY + j].z <= 0.0) continue;
        Bolt b = boltOf(j);
        storm += (0.55 * b.power + 0.45 * b.leaf) * lineLight(p, b.a, b.b, 0.26);
    }

    // The glow of the corona (its brushes are points).
    float V = 0.10 + 0.24 * lift + 1.34 * build + 0.12 * u_drop + 0.34 * attack + 0.50 * beat();
    float corona = 0.62 * V * exp(-max(u, 0.0) / (0.011 + 0.016 * build));

    vec3 cCore = sparkColor();
    vec3 cGlow = cold();
    vec3 cHalo = mix(vec3(0.36, 0.15, 1.0), toLuma(C_MID, 0.39), 0.72);
    vec3 cLit = mix(vec3(0.80, 0.76, 1.0), toLuma(C_HI, 0.78), 0.48);
    float air = fbm3(vec3(p * 3.0, 0.18 * u_time + u_seed * 7.0));
    float field = g_Ebg / (1.0 + 0.27 * g_Ebg);
    float haze = field * (0.43 + 1.34 * sq(air));
    storm = storm / (1.0 + 0.35 * storm);
    vec3 col = cover_back(p, r) * (0.42 + (1.23 * field + 0.60 * storm) * cLit) + C_BG * 0.008;
    col += cHalo * haze * 0.026;
    col += mix(vec3(0.40, 0.26, 1.0), toLuma(C_MID, 0.40), 0.62) * storm * sq(air) * 0.060;
    // One broad pressure front, timed from the main drop. A soft drop
    // has no hit ring and its contacts alone light up the air.
    col += mix(gas(), glass(), air) * hit_rings(max(u, 0.0) / 1.18) * (0.012 + 0.12 * sq(air));
    col *= (1.0 - 0.47 * squeeze());
    col += cHalo * acc.z * 0.048 + cGlow * acc.y * 0.55 + cCore * acc.x * 4.5;
    col += gas() * corona + splash;

    float h = (r - u_disc.z) / scale(), px = PX / scale();
    if (h < 0.043 + px)
        col = mix(bezel(th, h, px), col, smoothstep(0.032 - px, 0.036 + px, h));
    // The pilot's Gaussian tails have died out long before this radial bound.
    if (abs(h - 0.014) < 0.065 + 4.0 * px) col += pilot(th, h, px, tick);
    return vec4(col, 1.0);
}
#endif
