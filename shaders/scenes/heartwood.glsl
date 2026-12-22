/* meta
{"title": "Heartwood", "family": "nature", "roles": ["pick"], "energy": 2, "mood": [0.48, 0.52],
 "demo_palette": "royal", "affinity": ["tree"],
 "disc": [0.0, -0.30, 0.215], "rings": ["none"],
 "particles": 1857592, "clock": [0.30, 0.45, 1.0], "hit_soft": 0.3, "ring_soft": 0.6, "ring_hold": 9.0, "soft_rise": 0.16,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 1.0},
 "post": {"bloom": 0.62, "threshold": 0.72, "vignette": 0.45, "ca": 0.20, "grain": 0.45, "punch": 0.35, "punch_impact": 0.45, "flash": 0.07}}
*/
// Heartwood: a song grows a tree of light. The album cover is the seed, resting where the air meets dark water.
//
//   pitch        height in the crown: low notes run in the low boughs, the highs in the crown's top; the bass in the roots
//   notes        light that leaves the seed when it is played and runs out along the wood of its own pitch; boughs lift with it
//   the wave     the waterline: the left channel left of the seed, the right one right of it
//   kicks        the seed's glow, and a low swell that goes out along the water
//   memory       every blossom is a note that was played: it opens then, at that pitch and as large as it was loud, and
//                lights up again whenever its pitch sounds. So each song grows its own tree, and no other song's
//   the song     how far the tree has grown, a loud minute more than a quiet one; one small bud climbs from the seed to
//                the crown's top, there at the last note
//   a build      blossoms close, the wood goes dark and its light runs home into the seed
//   a drop       that light climbs back through the tree at once, petals fly, and the light runs on past the wood: the
//                tree it will be stands there for as long as the drop lasts
//   quiet        petals come down and float
//   the end      the whole song goes by once more, blossom by blossom as it was played; then the bud falls home

uniform sampler2D u_memory;            // the whole song: x the band, y how far the tree had grown (stviz/growth.py)
uniform float u_grown;                 // how far it has grown now, 0..1

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }
float ease(float x){ return smoothstep(0.0, 1.0, x); }

const float TOP = 10.5;                // the end of a strand's way: 0 the seed's waist, 2 the trunk's top, then one fork each 1
const float SAP = 0.95;                // seconds a note takes from the seed to a twig's end
const float ASP = 1.7777778;

// ------------------------------------------------------------------------------------------------ colour
vec3 dye(vec3 c){ return c / max(0.03, 0.80 * max(c.r, max(c.g, c.b)) + 0.50 * luma(c)); }
vec3 turn(vec3 c, float a){
    vec3 n = vec3(0.57735027);
    return max(vec3(0.0), c * cos(a) + cross(n, c) * sin(a) + n * dot(n, c) * (1.0 - cos(a)));
}
// The colour of a pitch: low notes, the voice, the highs.
vec3 ink(float f){
    vec3 a = dye(C_MID), b = dye(C_HI);
    float apart = smoothstep(0.15, 0.60, length(a - b));
    vec3 low = dye(mix(turn(a, -0.42), turn(a, -0.12), apart)), high = dye(mix(turn(b, 0.42), b, apart));
    vec3 c = mix(mix(low, a, smoothstep(0.05, 0.42, f)), high, smoothstep(0.42, 0.88, f));
    return mix(c, c * c * 1.15, 0.65);                                       // deeper: many strands add up to its light
}

// ------------------------------------------------------------------------------------------------ time
float shown(float g){ return 2.0 * smoothstep(0.0, 0.012, g) + 8.5 * pow(max(g, 0.0), 0.40); }     // how far out the wood reaches
// Where strand k ends now. A bough's strands do not all reach as far: it tapers.
float reachOf(int k){ return max(shown(u_grown) - 2.4 * sq(hash21(vec2(k, 41))), 0.0); }
float stature(){ return mix(0.58, 1.0, ease(pow(u_grown, 0.55))); }
float opening(){ return u_drop * (1.0 - 0.5 * sq(u_impact)); }
// The end: as the song fades it goes by once more, blossom by blossom in the order they were played (0..1 through the
// song, below 0 before that); then the bud lets go of its twig and falls home (its height above the seed's rim, 1 .. 0).
float replay(){ return (u_time - (u_dur - 8.4)) / 4.6; }
float falling(){ return 1.0 - sq(max(u_time - (u_dur - 3.9), 0.0) / 1.5); }
float home(){ float a = u_time - (u_dur - 2.4); return a < 0.0 ? 0.0 : exp(-2.2 * a); }
float dropAge(){ return u_hits[0].y > 0.003 ? u_hits[0].x : 99.0; }

// ------------------------------------------------------------------------------------------------ the water
// Its surface is the sound wave itself: the left channel left of the seed, the right one right of it. A kick sends a
// low hump out along it.
float surface(float x){
    float d = x - u_disc.x, r = abs(d);
    float at = 512.0 + 266.0 * d / ASP, s = 0.0, sum = 0.0;
    int i0 = int(floor(at));
    for(int i = -11; i <= 12; i++){                                       // smoothed: its hiss would only be a jagged line
        vec2 w = texelFetch(u_wave, ivec2(clamp(i0 + i, 0, 1023), 0), 0).rg;
        float k = exp(-0.030 * sq(float(i0 + i) - at));
        s += (d < 0.0 ? w.r : w.g) * k;
        sum += k;
    }
    s /= sum;
    float room = smoothstep(0.95, 2.1, r / u_disc.z) * (1.0 - 0.45 * smoothstep(0.9, 1.75, r));
    float age = max(r - u_disc.z, 0.0) / 1.15;
    float kick = sat(specSoft(0.07, age / 4.267, 1.0) - specSoft(0.07, (age + 0.09) / 4.267, 1.0)) * exp(-1.1 * age);
    float swell = 0.004 * sin(3.1 * x + 0.7 * u_time) + 0.003 * sin(5.3 * x - 0.9 * u_time);
    return u_disc.y + swell + room * (0.125 * s * (0.35 + 0.65 * sat(u_loud)) + 0.045 * kick * (0.3 + 0.7 * u_big));
}

#ifdef WF_VERTEX
// ------------------------------------------------------------------------------------------------ the wood
const int WOOD = 1280 * 800;
const int ROOT = WOOD + 440 * 640;
const int BLOOM = ROOT + 4096 * 110;
const int PETAL = BLOOM + 6144 * 16;
const int BUD = PETAL + 128;            // the rest: motes

const float RAD[9] = float[9](0.0, 0.17, 0.33, 0.48, 0.61, 0.73, 0.84, 0.93, 1.0);

int seedling(){ return int(floor(u_seed * 997.0)); }

vec3 spline(vec3 c[14], float u){
    u = clamp(u, 0.0, 10.999);
    int i = int(u);
    float t = u - float(i), t2 = t * t, t3 = t2 * t;
    return ((1.0 - 3.0 * t + 3.0 * t2 - t3) * c[i] + (4.0 - 6.0 * t2 + 3.0 * t3) * c[i + 1]
          + (1.0 + 3.0 * t + 3.0 * t2 - 3.0 * t3) * c[i + 2] + t3 * c[i + 3]) / 6.0;
}

// Strand k's way through the crown. A limb is a cell of the crown (a slice of directions); each fork cuts the cell in
// two, first by height and then round the trunk, so the twigs fill the crown evenly whatever the seed, and a bough is
// where its twigs are on their way to. Height is pitch: low notes in the low boughs, the highs at the crown's top.
void crownWay(int k, out vec3 c[14], out float f){
    int limbs = 5 + int(2.999 * u_seed);
    int limb = k % limbs, code = k / limbs, node = limb + 1;
    float a0 = float(limb) / float(limbs), a1 = a0 + 1.0 / float(limbs), v0 = 0.0, v1 = 1.0;
    float s = stature();
    vec3 lean = (hash33(vec3(seedling(), 5, 9)) - 0.5) * vec3(0.10, 0.0, 0.10);
    float H = mix(0.30, 0.425, s);
    c[0] = vec3(0.0, -0.21, 0.0);
    c[1] = vec3(0.0);
    c[2] = vec3(-0.3 * lean.x, 0.21, 0.0);
    c[3] = vec3(lean.x, H, lean.z);
    vec3 dir = vec3(0.0, 1.0, 0.0);
    float v = 0.5;
    for(int l = 1; l <= 8; l++){
        vec3 h = hash33(vec3(node, l, seedling())) - 0.5;
        float a = mix(a0, a1, 0.5 + 0.55 * h.x);
        v = mix(v0, v1, 0.5 + 0.45 * h.y);
        float up = mix(-0.10, 0.985, v), out_ = sqrt(max(1.0 - up * up, 0.0));
        dir = vec3(out_ * cos(TAU * a), up, out_ * sin(TAU * a));
        float r = RAD[l] * (1.0 + (0.22 - 0.12 * RAD[l]) * h.z);
        c[3 + l] = c[3] + s * r * (dir * vec3(1.30, 0.67, 1.30) - vec3(0.0, 0.10 * r * out_, 0.0));
        c[3 + l].y += s * 0.15 * out_ * sin(PI * sqrt(min(r, 1.0)));              // a bough goes up before it goes out
        int bit = code & 1;
        code >>= 1;
        node = node * 2 + bit;
        if((l & 1) == 1){ float m = mix(v0, v1, 0.5 + 0.16 * h.x); if(bit == 0) v1 = m; else v0 = m; }
        else { float m = mix(a0, a1, 0.5 + 0.16 * h.y); if(bit == 0) a1 = m; else a0 = m; }
    }
    vec3 own = hash33(vec3(k, 77, seedling())) - 0.5;
    c[11] += s * 0.05 * own;
    c[12] = c[11] + s * (0.070 * dir + 0.07 * own);
    c[13] = c[12] + s * (0.070 * dir + 0.09 * own);
    f = clamp(mix(0.10, 0.92, pow(v, 0.85)) + 0.05 * own.x, 0.04, 0.96);
}

// What the music does to the wood's shape: each bough lifts and reaches with its own notes, and the wind.
vec3 alive(vec3 p, float u, float f){
    float k = sq(u / TOP);
    float lift = specSoft(f, 0.02 + 0.006 * u, 2.8 + 0.8 * u_soft);
    p *= 1.0 + k * (0.15 * lift - 0.07 - 0.10 * u_build + 0.05 * opening());
    p.y += 0.04 * k * (lift - 0.4);
    vec3 w = vec3(sin(0.61 * u_clock + 1.7 * p.y + 1.1 * p.z), 0.5 * sin(0.83 * u_clock + 2.3 * p.x), sin(0.53 * u_clock + 1.9 * p.x + 2.0));
    return p + w * k * (0.020 + 0.026 * u_energy) * (1.0 - 0.8 * u_build);
}

float young(){ return mix(0.22, 1.0, ease(pow(u_grown, 0.55))); }           // a sapling is thin

// How thick a bundle is at u: every fork shares out the strands.
float girth(float u){ return 0.056 * young() * pow(0.5, 0.42 * max(u - 1.6, 0.0)); }

// The bundle's half width y above (or below) the seed's waist: round the seed it holds the seed.
float hold(float y, float w, float flare){
    float R = u_disc.z * 1.012, a = sqrt(max(R * R - y * y, 0.0)), b = w + flare * exp(-max(y - R, 0.0) / 0.06) * smoothstep(0.5 * R, R, y);
    return -smin(-a, -b, 0.05) - 0.003;
}

// A point of strand k at u: the way, plus its own place in the bundle. t is the way it runs there.
vec3 strand(vec3 c[14], int k, float u, float f, out vec3 t){
    vec3 p = spline(c, u), q = spline(c, u + 0.12);
    t = normalize(q - p + vec3(0.0, 1e-5, 0.0));
    vec3 n = normalize(cross(t, vec3(0.31, 0.11, 0.94))), b = cross(t, n);
    vec2 h = hash22(vec2(k, 31));
    float th = TAU * h.x + 0.62 * u + 0.35 * sin(1.7 * u + TAU * h.y);
    float R = u_disc.z, w = girth(u), y = max(p.y, 0.0);
    if(u < 3.0) w = hold(y, w, 0.052 * young());
    w *= mix(1.0, 0.45 + 0.55 * h.y, smoothstep(0.85 * R, 1.35 * R, y));
    return alive(p + w * (cos(th) * n + sin(th) * b), u, f);
}
vec3 strand(vec3 c[14], int k, float u, float f){ vec3 t; return strand(c, k, u, f, t); }

// ------------------------------------------------------------------------------------------------ the camera
// Level with the water. The tree turns once in a long while.
vec2 lens(vec3 p, out float k){
    float a = 0.085 * u_clock + TAU * u_seed;
    p.xz = rot(a) * p.xz;
    k = 5.2 / (5.2 - p.z);
    return u_disc.xy + p.xy * k;
}

// ------------------------------------------------------------------------------------------------ light
float sap(float f, float u){                       // the notes on their way out: what the seed played u ago
    float age = SAP * u / TOP;
    float now = specAt(f, age / 4.267), was = specAt(f, (age + 0.07) / 4.267);
    return 0.14 * sq(now * now) + 1.15 * sat(now - was);
}
float front(float u){                               // the drop's own wave, climbing the wood
    float a = dropAge();
    return bell((u - TOP * a / 0.85) / 1.2) * exp(-0.8 * a);
}

// A line of points is as bright where it comes at the lens as where it crosses the view. q1 is a step further on.
float along(vec2 p, float z, vec3 q, vec3 q1){
    float z1;
    return clamp(length(lens(q1, z1) - p) / max(z * length(q1 - q), 1e-6), 0.10, 1.0);
}
// Out of focus: what is nearer than the trunk is a little soft, and as much light all the same.
void focus(float z, inout float radius, inout vec3 light){
    float r = radius + 0.0062 * sq(max(z - 1.06, 0.0) / 0.25);
    light *= sq(radius / r);
    radius = r;
}
float haze(float z){ return smoothstep(0.76, 1.12, z); }                 // the far side stands in the air

// Before a drop the light runs home, from the twigs and the root tips to the seed.
float homeward(float u, int k){
    float x = fract(0.16 * u + 0.85 * u_time + hash21(vec2(k % 40, 45)));
    return 0.55 * sqrt(u_build) * u_build * sq(sq(sq(x))) * smoothstep(1.0, 0.93, x);
}

void wood(int id, out vec2 p, out float radius, out vec3 light){
    int k = id / 800;
    vec3 c[14];
    float f;
    crownWay(k, c, f);
    float reach = reachOf(k);
    float open_ = opening();
    float far = clamp(mix(reach, TOP, 0.92 * open_), 0.1, TOP);        // in a drop light runs on past the wood
    bool stem = k % 4 == 1;                                               // one strand in four is seen in the trunk
    float u0 = stem ? 0.0 : min(1.6, 0.6 * far);
    float u = mix(u0, far, pow((float(id % 800) + hash21(vec2(k, 3))) / 800.0, stem ? 1.12 : 1.08));
    vec3 t, q = strand(c, k, u, f, t);
    float z;
    p = lens(q, z);
    float grown = smoothstep(reach + 0.02, reach - 0.9, u);
    float ghost = (1.0 - grown) * open_ * 0.45;
    float many = pow(0.5, 0.47 * max(TOP - 1.0 - u, 0.0)) * (stem ? mix(2.6, 1.0, smoothstep(1.6, 3.4, u)) : smoothstep(1.6, 3.4, u));
    float s = sap(f, u), tip = smoothstep(reach - 1.6, reach, u) * grown;
    float gain = 0.050 + 0.030 * u_energy + (0.45 + 0.25 * u_energy + 0.35 * open_) * s;
    gain += 0.8 * front(u) + 0.06 * tip;
    gain *= 1.0 - 0.80 * u_build * smoothstep(1.0, 7.0, u);
    gain += homeward(u, k) * grown;
    vec3 col = mix(ink(f), vec3(1.0), 0.04 + 0.10 * sat(s));
    radius = (0.00135 + 0.0010 * pow(0.5, 0.4 * u)) * z;
    light = col * gain * (grown + ghost) * many * 1.45 * mix(0.45, 1.0, young()) * haze(z) * along(p, z, q, q + 0.004 * t);
    focus(z, radius, light);
}

void roots(int id, out vec2 p, out float radius, out vec3 light){
    int k = id / 640, fans = 6 + int(2.999 * fract(u_seed * 7.0));
    int fan = k % fans, code = k / fans, node = fan + 101;
    float reach = max(shown(u_grown) + 0.5 - 2.4 * sq(hash21(vec2(k, 42))), 0.0), open_ = opening();
    float far = clamp(mix(reach, TOP, 0.9 * open_), 0.1, TOP);
    float u = far * pow((float(id % 640) + hash21(vec2(k, 4))) / 640.0, 0.98);
    float a0 = float(fan) / float(fans), a1 = a0 + 1.0 / float(fans), v0 = 0.0, v1 = 1.0;
    vec3 c[14];
    float s = stature();
    c[0] = vec3(0.0, 0.17, 0.0);
    c[1] = vec3(0.0);
    c[2] = vec3(0.0, -0.13, 0.0);
    c[3] = vec3(0.0, -0.17, 0.0);
    vec3 dir = vec3(0.0, -1.0, 0.0);
    for(int l = 1; l <= 8; l++){
        vec3 h = hash33(vec3(node, l, seedling() + 7)) - 0.5;
        float a = mix(a0, a1, 0.5 + 0.7 * h.x), v = mix(v0, v1, 0.5 + 0.7 * h.y);
        float down = mix(0.08, 0.93, v), out_ = sqrt(1.0 - down * down);
        dir = vec3(out_ * cos(TAU * a), -down, out_ * sin(TAU * a));
        float r = RAD[l] * (1.0 + (0.26 - 0.16 * RAD[l]) * h.z);
        c[3 + l] = vec3(0.0, -0.15, 0.0) + mix(0.75, 1.0, s) * r * dir * vec3(1.42, 0.66, 1.42) * s + vec3(0.0, -0.10 * smoothstep(0.0, 0.3, r), 0.0);
        c[3 + l].y += 0.05 * s * r * sin(7.0 * r + 2.0 * float(fan));
        int bit = code & 1;
        code >>= 1;
        node = node * 2 + bit;
        if((l & 1) == 1){ float m = 0.5 * (a0 + a1); if(bit == 0) a1 = m; else a0 = m; }
        else { float m = 0.5 * (v0 + v1); if(bit == 0) v1 = m; else v0 = m; }
    }
    c[12] = c[11] + 0.07 * dir;
    c[13] = c[12] + 0.07 * dir;
    vec3 q = spline(c, u), q1 = spline(c, u + 0.05);
    vec2 h = hash22(vec2(k, 51));
    float R = u_disc.z, y = max(-q.y, 0.0), th = TAU * h.x - 0.55 * u, w = girth(u) * 0.95;
    if(u < 3.0) w = mix(hold(y, w, 0.0), w * 1.7, smoothstep(1.2, 3.0, u));
    w *= mix(1.0, 0.45 + 0.55 * h.y, smoothstep(0.85 * R, 1.35 * R, y));
    vec3 off = w * vec3(cos(th), 0.35 * sin(2.0 * th) * smoothstep(2.0, 4.0, u), sin(th));
    vec3 drift = 0.012 * sq(u / TOP) * vec3(sin(0.4 * u_clock + 3.0 * q.y), 0.0, cos(0.37 * u_clock + 2.0 * q.x));
    float z;
    p = lens(q + off + drift, z);
    float f = 0.02 + 0.13 * hash21(vec2(k, 52));
    float age = 1.2 * SAP * u / TOP;
    float now = specAt(f, age / 4.267), was = specAt(f, (age + 0.07) / 4.267);
    float beat = 0.30 * sq(now * now) + 1.5 * sat(now - was);
    float many = pow(0.5, 0.42 * max(TOP - 1.0 - u, 0.0));
    float gain = 0.050 + 0.030 * u_energy + (0.42 + 0.40 * open_) * beat + 0.9 * front(u);
    float grown = smoothstep(reach, reach - 0.9, u);
    gain = gain * (1.0 - 0.75 * u_build * smoothstep(1.0, 7.0, u)) + 0.8 * homeward(u, k) * grown;
    float deep = exp(-1.0 * max(y - 0.25, 0.0) / 0.55);
    radius = (0.00145 + 0.0010 * pow(0.5, 0.4 * u)) * z;
    light = mix(ink(0.0), dye(C_LOW), 0.35) * gain * mix(0.45 * open_, 1.0, grown) * many * 2.2 * mix(0.45, 1.0, young()) * deep * haze(z);
    light *= along(p, z, q + off + drift, q1 + off + drift);
    focus(z, radius, light);
}

// Where blossom b grows, and the note it is.
void flower(int b, out vec3 q, out vec3 c0, out float f, out float g, out float u, out float note){
    g = (float(b) + hash21(vec2(b, 61))) / 4096.0;
    int k = (b * 797 + 13) % 1280;
    u = shown(g) - 2.4 * sq(hash21(vec2(k, 41))) - 0.25;                 // where the strand ended when it was played
    vec3 c[14];
    crownWay(k, c, f);
    q = strand(c, k, u, f);
    c0 = strand(c, k, u - 0.25, f);
    note = textureLod(u_memory, vec2(f, g), 0.0).r;
}

void blossom(int id, out vec2 p, out float radius, out vec3 light){
    int b = id / 110, j = id % 110;
    vec3 q, c0;
    float f, g, u, note;
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    flower(b, q, c0, f, g, u, note);
    float born = smoothstep(0.0, 0.006, u_grown - g);
    if(born <= 0.0 || note < 0.22 || u < 3.0) return;
    vec3 h = hash33(vec3(b, 5, 62));
    float worth = smoothstep(0.22, 0.95, note);
    float live = specAt(f, (0.02 + 0.10 * h.x) / 4.267);
    float hit = sat(live - specAt(f, (0.09 + 0.10 * h.x) / 4.267));
    float open_ = sat(0.30 + 0.35 * u_energy + 0.45 * opening() + 0.35 * live - 0.75 * u_build);
    float young = smoothstep(4.2, 0.6, shown(u_grown) - u);              // it flowers on this year's wood; older ones are small
    float size = (0.0070 + 0.0160 * worth) * (0.75 + 0.5 * h.y) * born * (0.50 + 0.50 * young) * (0.72 + 0.28 * open_ + 0.30 * opening());
    vec3 n = normalize(normalize(q - c0 + vec3(1e-5)) * 0.8 + (hash33(vec3(b, 6, 63)) - 0.5) * 1.1 + vec3(0.0, 0.25, 0.25));
    vec3 a = normalize(cross(n, vec3(0.13, 0.31, 0.94))), t = cross(n, a);
    float rim = 0.0, heart = 0.0;
    vec3 d;
    if(j < 100){
        int petal = j % 5, m = j / 5;
        float x, y;
        if(m < 11){ float s = float(m) / 10.0 * 2.0 - 1.0; x = 1.0 - 0.75 * s * s; y = 0.40 * sin(PI * 0.5 * s) * sqrt(max(1.0 - 0.55 * s * s, 0.0)) ; rim = 1.0; x = 0.30 + 0.70 * sqrt(max(1.0 - s * s, 0.0)); y = 0.38 * s; }
        else { x = 0.18 + 0.72 * fract(float(m) * 0.618 + 0.1); y = 0.26 * (fract(float(m) * 0.7549) * 2.0 - 1.0) * x; }
        float az = TAU * (float(petal) + 0.35 * h.z) / 5.0;
        float th = mix(0.22, 1.42, open_) * (0.72 + 0.42 * x);
        vec3 r = cos(az) * a + sin(az) * t, s = -sin(az) * a + cos(az) * t;
        d = r * x * sin(th) + n * x * cos(th) + s * y;
    } else {
        float az = TAU * float(j) * 0.618;
        d = (cos(az) * a + sin(az) * t) * 0.16 + n * 0.22;
        heart = 1.0;
    }
    float z;
    p = lens(q + size * d, z);
    radius = size * mix(0.140, 0.085, rim) * z;
    float then = bell((g - u_grown) / 0.006);                                    // just opened: the note itself
    float again = bell((g - replay()) / 0.040) * step(20.0, u_dur);
    vec3 col = mix(ink(f), dye(C_HOT), 0.12 + 0.28 * h.z);
    col = mix(col, vec3(1.0), 0.02 + 0.30 * heart + 0.15 * hit);
    float gain = 0.060 + 0.030 * u_energy + 0.07 * live * live * live + 0.55 * hit + 0.03 * opening();
    gain += 0.50 * front(u) + 0.70 * then + 1.3 * again;
    gain *= (0.35 + 0.65 * worth) * mix(0.40, 0.95, rim) * (1.0 + 0.8 * heart) * (1.0 - 0.55 * u_build);
    light = col * gain * 0.62 * (0.35 + 0.65 * young) * haze(z);
    focus(z, radius, light);
}

void petals(int id, out vec2 p, out float radius, out vec3 light){
    int b = id / 16, j = id % 16;
    vec3 h = hash33(vec3(b, 8, 71));
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    float amount, age, burst = 0.0;
    float da = dropAge();
    vec3 at, c0;
    float f, g, u, note;
    if(b < 3072){                                    // always a few on the air, more the louder it is
        float life = 9.0 + 5.0 * h.x, t = u_time / life + h.y, turnN = floor(t);
        age = (t - turnN) * life;
        vec3 r = hash33(vec3(b, turnN, 72));
        amount = smoothstep(0.0, 0.10, 0.03 + 0.30 * u_energy + 0.30 * u_drop - r.x) * smoothstep(0.0, 0.6, age) * smoothstep(life, life - 2.0, age);
        if(amount <= 0.0) return;
        flower(int(r.y * 4096.0 * pow(sat(u_grown), 0.8)), at, c0, f, g, u, note);
        h = r;
    } else {                                         // and the drop's
        age = da;
        if(da > 8.9) return;
        amount = smoothstep(8.9, 5.0, age) * smoothstep(0.0, 0.08, age);
        burst = 1.0;
        flower(int(h.y * 4096.0 * pow(sat(u_grown), 0.8)), at, c0, f, g, u, note);
    }
    if(u < 2.5) return;
    vec3 away = normalize(at + vec3(0.0, -0.25, 1e-4));
    float out_ = burst * (1.0 - exp(-2.4 * age)) * (0.35 + 0.55 * h.z);
    vec3 q = at + away * out_;
    float fall = 0.055 * age + 0.012 * age * age * mix(1.0, 0.6, burst);
    float y1 = q.y - fall * (0.7 + 0.6 * h.z);
    q.x += (0.05 * age + 0.05 * sin(1.3 * age + TAU * h.x)) * (0.5 + u_energy * 0.4);
    q.z += 0.05 * cos(1.1 * age + TAU * h.y);
    float afloat = smoothstep(0.03, -0.03, y1);
    q.y = max(y1, 0.004);
    float sp = 1.0 - afloat;
    vec3 n = normalize(vec3(sin(2.3 * age + TAU * h.x) * sp, 1.0, cos(1.9 * age + TAU * h.y) * sp));
    vec3 a = normalize(cross(n, vec3(0.2, 0.1, 0.97))), t = cross(n, a);
    float s = 2.39996 * float(j), r = sqrt((float(j) + 0.5) / 16.0);         // a petal: narrow where it held on, a little cupped
    float x = r * cos(s), y = r * sin(s) * (0.60 + 0.28 * x);
    float size = 0.0080 + 0.0060 * h.z, z;
    q += size * (a * x + t * y + n * (0.45 * x * x + 0.5 * y * y));
    p = lens(q, z);
    p.y = mix(p.y, surface(p.x) + size * 0.3 * y + 0.002, afloat);
    radius = 0.36 * size * z;
    vec3 col = mix(ink(f), dye(C_HOT), 0.45);
    light = col * amount * 0.50 * (0.10 + 0.08 * u_energy + 0.22 * burst * exp(-0.9 * age)) * (0.65 + 0.7 * sat(0.5 + 0.5 * x)) * mix(1.0, 0.30, afloat) * haze(z);
    focus(z, radius, light);
}

void motes(int id, out vec2 p, out float radius, out vec3 light){
    vec3 h = hash33(vec3(id, 9, 81)), g = hash33(vec3(id, 10, 82));
    bool under = id % 2 == 0;
    vec3 q = vec3((h.x * 2.0 - 1.0) * 2.1, 0.0, (h.z * 2.0 - 1.0) * 1.6);
    float t = 0.05 * u_clock;
    q.x += 0.10 * sin(t * (2.0 + 3.0 * g.x) + TAU * g.y);
    q.y = under ? -0.05 - 0.75 * fract(h.y - 0.25 * t * (0.5 + g.x)) : 0.03 + 1.25 * fract(h.y + 0.35 * t * (0.4 + g.x));
    float z;
    p = lens(q, z);
    float tw = 0.5 + 0.5 * sin(u_time * (0.7 + 1.6 * g.z) + TAU * g.x);
    float near = smoothstep(1.02, 1.42, z);
    radius = 0.0016 * z + 0.0035 * near * g.y;
    float band = 0.55 + 0.4 * g.y;
    float s = specAt(band, 0.3 * h.x / 4.267);
    light = mix(ink(band), dye(C_HOT), 0.5) * (0.02 + 0.10 * tw * tw * u_energy + 0.30 * s * s * s * tw) * (under ? 0.5 : 1.0) / (1.0 + 4.0 * near * g.y);
}

// How far the song is: one bud climbs one strand, from the seed at the first note to the top of the crown at the last.
void bud(int id, out vec2 p, out float radius, out vec3 light){
    int k = 85 * (5 + int(2.999 * u_seed));
    vec3 c[14];
    float f, z, behind = float(id) / 127.0;
    crownWay(k, c, f);
    float u = mix(1.4, 8.2, progress());
    vec3 q = strand(c, k, max(u - 0.55 * behind * behind, 0.9), f);
    float down = falling();
    if(down < 1.0){                                                        // it falls, its trail after it
        vec3 top = strand(c, k, u, f);
        float fell = min(1.0 - down + 0.0, 1.0), late = max(fell - 0.10 * behind * sqrt(fell), 0.0);
        q = mix(top, vec3(0.0, u_disc.z * 0.9, 0.0), vec3(ease(late), late, ease(late)));
    }
    p = lens(q, z);
    float glint = 0.80 + 0.20 * sin(2.1 * u_time) * sin(1.3 * u_time + 1.0);
    radius = (id == 0 ? 0.0075 : id == 1 ? 0.0034 : 0.0022 * (1.0 - 0.6 * behind)) * z;
    vec3 warm = mix(dye(C_HOT), vec3(1.0), 0.35);
    light = warm * glint * (id == 0 ? 0.55 : id == 1 ? 2.2 : 0.30 * sq(1.0 - behind)) * step(1e-3, down);
}

void particle(int id, out vec2 p, out float radius, out vec3 light){
    if(id < WOOD) wood(id, p, radius, light);
    else if(id < ROOT) roots(id - WOOD, p, radius, light);
    else if(id < BLOOM) blossom(id - ROOT, p, radius, light);
    else if(id < PETAL) petals(id - BLOOM, p, radius, light);
    else if(id < BUD) bud(id - PETAL, p, radius, light);
    else motes(id - BUD, p, radius, light);
}

#else
// ------------------------------------------------------------------------------------------------ the place
// The sky takes the cover's own light, far out of focus: its colours stand where they stand on the cover, brightest over
// the water behind the crown, gone at the top and in the corners. A song's own fit and brightness of the cover hold here
// too. Without a cover the look's colours stand in for it.
vec3 dusk(vec2 p, float h){
    float asp = u_res.x / u_res.y, side = mix(asp, 1.0, u_cover_fit) * 1.06;
    float open_ = sat(0.25 + 0.75 * u_energy + 0.30 * u_drop);
    vec2 c = p - 0.012 * vec2(sin(0.031 * u_time + 4.0 * u_seed), cos(0.023 * u_time + 9.0 * u_seed));
    vec3 art = art_cap(art_soft(c / (2.0 * side) + 0.5, 6.2) * art_gain(0.018), 0.052);
    vec3 own = mix(dye(C_MID), dye(C_HI), smoothstep(-0.9, 0.9, p.x + 0.6 * p.y)) * 0.016;
    vec3 col = mix(own, art, u_has_art);
    col = mix(col, luma(col) * dye(C_MID) / max(luma(dye(C_MID)), 0.05), 0.45);
    col = mix(vec3(luma(col)), col, 0.80);
    col *= 0.075 / (0.075 + max(col.r, max(col.g, col.b)));                  // one strong colour would drown the tree
    vec2 e = vec2(p.x, p.y + 0.06) / vec2(1.60, 0.80);
    float m = exp(-1.35 * sq(dot(e, e))) * mix(1.0, smoothstep(side * 1.15, side * 0.45, abs(p.x)), u_cover_fit);
    float veil = 0.72 + 0.56 * fbm(vec2(1.3 * p.x + 0.012 * u_clock, 2.6 * p.y - 0.008 * u_clock) + 9.0 * u_seed);   // thin cloud
    return col * m * veil * (0.55 + 0.65 * open_) * (1.0 - 0.35 * u_build) * (1.0 + 0.15 * u_drop) * mix(1.0, 1.35, exp(-h / 0.22));
}

vec4 scene(vec2 p, vec2 uv){
    float px = 2.0 / u_res.y;
    vec2 q = p - u_disc.xy;
    float R = u_disc.z, r = length(q);
    float off = smoothstep(0.30, 0.18, abs(q.y));                         // far from it the water is level
    float y0 = off > 0.0 ? mix(u_disc.y, surface(p.x), off) : u_disc.y, d = p.y - y0;
    float up = smoothstep(-px, px, d);
    float open_ = opening(), e = u_energy;

    vec3 night = mix(dye(C_LOW), dye(C_MID), 0.35), sky = vec3(0.0), sea = vec3(0.0);
    if(up > 0.0){
        float h = max(d, 0.0);
        sky = night * (0.010 + 0.030 * exp(-h / 0.30)) * (0.6 + 0.5 * e) + dusk(p, h);
        sky += vec3(0.8, 0.9, 1.0) * (stars(p + vec2(0.0021 * u_time, 0.0), 9.0) + 0.6 * stars(p + 4.0 + vec2(0.0013 * u_time, 0.0), 17.0)) * 0.22 * smoothstep(0.05, 0.6, h);
        // the air the crown lights
        vec2 cc = (q - vec2(0.0, 0.42 + 0.36 * stature())) / (vec2(1.15, 0.62) * mix(0.35, 1.0, stature() * sat(u_grown * 3.0)));
        float halo = exp(-1.3 * dot(cc, cc));
        sky += mix(ink(0.45), ink(0.8), sat(0.5 + 0.7 * cc.y)) * halo * (0.010 + 0.022 * e + 0.030 * open_) * (1.0 - 0.6 * u_build);
        // far hills, and haze on the water
        if(q.y < 0.12){
            float x1 = p.x + 11.0 * u_seed, rise = 0.35 + 0.65 * smoothstep(0.30, 1.6, abs(q.x));
            float hill = rise * (0.075 * fbm(vec2(1.5 * x1, 3.0)) + 0.020 * fbm(vec2(9.0 * x1, 5.0))) - 0.010;
            float near_ = rise * (0.050 * fbm(vec2(2.4 * x1 + 7.0, 8.0)) + 0.016 * fbm(vec2(21.0 * x1, 9.0))) - 0.014;
            vec3 air = sky;
            sky = mix(sky, air * 0.55 + night * 0.004, smoothstep(px, -px, q.y - hill));
            sky = mix(sky, air * 0.20, smoothstep(px, -px, q.y - near_));
        }
        float haze = exp(-h / 0.055);
        if(haze > 1e-3) sky += night * (haze - 1e-3) * (0.5 + 0.8 * fbm(vec2(p.x * 2.2 - 0.02 * u_clock, h * 9.0 + 2.0))) * (0.020 + 0.035 * e + 0.03 * open_);
    }

    // the water
    if(up < 1.0){
        float depth = max(-d, 0.0);
        sea = mix(dye(C_LOW), night, 0.4) * 0.030 * exp(-depth / 0.30) * (0.55 + 0.6 * e) + C_BG * 0.05;
        float an = atan(q.x, max(-q.y, 1e-3) + 0.25);
        float shafts = fbm(vec2(an * 7.0 + 0.05 * u_clock, 1.0)) * fbm(vec2(an * 17.0 - 0.07 * u_clock, 4.0));
        sea += ink(0.12) * shafts * exp(-depth / 0.42) * exp(-1.2 * abs(q.x)) * (0.05 + 0.10 * u_bass);
    }
    vec3 col = C_BG * 0.10 + mix(sea, sky, up);

    // the surface: a line of light
    float w = 0.0013 + 0.75 * px;
    float near = exp(-max(abs(q.x) - R, 0.0) / 0.9);
    vec3 lit = mix(ink(0.25), vec3(1.0), 0.35);
    col += lit * bell(d / w) * (0.35 + 0.75 * near) * (0.35 + 0.75 * e + 0.5 * u_level);
    col += ink(0.25) * glow(d, 0.011) * (0.05 + 0.09 * near) * (0.5 + 0.8 * u_level);

    // the seed's own light
    float hb = u_kick * u_big;
    float away = max(r - R, 0.0);
    col += mix(ink(0.2), dye(C_HOT), 0.35) * exp(-away / 0.050) * (0.10 + 0.16 * u_bass + 0.55 * hb + 0.75 * u_build * u_build + 0.6 * u_impact);
    col += ink(0.3) * exp(-away / 0.22) * (0.020 + 0.035 * u_bass + 0.10 * hb + 0.16 * u_build * u_build + 0.20 * u_impact);
    col += mix(ink(0.2), vec3(1.0), 0.4) * bell((r - R - 0.004) / (0.0022 + px)) * (0.30 + 0.35 * u_bass + 0.7 * hb + 1.2 * home());
    return vec4(max(col, 0.0), 1.0);
}
#endif
