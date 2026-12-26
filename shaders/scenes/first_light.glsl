/* meta
{"title": "First Light", "family": "space", "roles": ["pick"], "energy": 2, "mood": [0.55, 0.35],
 "demo_palette": "sunset", "affinity": [],
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0},
 "solids": "ice", "veil": true, "maps": [[4096, 2048], [2048, 1024], [4096, 2048], [8192, 4]], "particles": 14000,
 "post": {"bloom": 0.55, "threshold": 0.9, "exposure": 1.0, "vignette": 0.28, "ca": 0.35, "grain": 0.5, "punch": 0.0, "punch_impact": 0.0, "flash": 0.0, "build": 0.5}}
*/
// First Light. One flight through a planet's rings, low among thousands of rocks of ice, in the planet's shadow. Each drop is a sunrise:
// the sun's edge comes out from behind the planet on the first beat, the light runs over the rings, and the eye rises out of the ice.
//
// What the music does. The rings are the equalizer: each has a note of its own, low ones near the planet, and a note's light runs round
// its ring to both sides from the middle. Drums send a wave of light out through all of them, strike lightning on the planet's night
// side and light the edges of the ice. The song's clock is the moon in the rings' gap, from the left to the right: the waves that it
// leaves on both sides of the gap are as high as the song was loud at that moment, and they glow as far as the song has been.
//
// The rocks are solid models (docs/SCENES.md, 1f) and engine/src/flight.rs flies the eye. Lengths are in planet radii: x from the eye to
// the planet's middle, y to the right, z up from the rings' plane.

uniform vec4 u_sun;            // the way to the sun; how much of it is out from behind the planet, 0 to 1
uniform vec4 u_shade;          // the way to the light that the planet keeps from the rings; how far it has come over them, 0 to 1
uniform vec4 u_dawn;           // seconds since the last sunrise; how great that was, 0 to 1; how far the ice has gone by; how far the sun is past
                               // the planet's edge, in degrees, below 0 behind it
uniform sampler2D u_map0;      // the planet: how light its clouds are, and their fine grain
uniform sampler2D u_map1;      // the moon: how light its ground is, how high
uniform sampler2D u_map2;      // the sky's clouds of gas, half the way round: how bright, which of two colors
uniform sampler2D u_map3;      // the rings from the inside out: how thick, how light
uniform sampler2D u_tape;      // the whole song (engine/src/tape.rs): drums, bass, how loud, the number of the last hit
uniform float u_tape_pace;     // moments a second on it

const float GAP = 1.6, MOON = 0.0185, MOON_SPAN = 20.5;      // as in engine/src/flight.rs
const float HALF_GAP = 0.024, INNER = 1.24, WIDE = 1.12;     // half the gap; the rings' inner edge, and how far it is to the outer one

float tn(vec3 p){ return 2.0 * tnoise(p) - 1.0; }
float max3(vec3 c){ return max(c.r, max(c.g, c.b)); }
float sq(float x){ return x * x; }

// ---------------------------------------------------------------------------------------------------------------- the song
vec4 heard(float t){
    float x = max(t, 0.0) * u_tape_pace;
    int k = int(x);
    vec4 a = texelFetch(u_tape, ivec2(k & 1023, min(k >> 10, 31)), 0), b = texelFetch(u_tape, ivec2((k + 1) & 1023, min((k + 1) >> 10, 31)), 0);
    return t < 0.0 ? vec4(0.0) : vec4(mix(a.rgb, b.rgb, x - float(k)), floor(a.a * 63.75 + 0.5));
}
// Light that a sunrise throws, and that goes again.
float burst(float fades){ return u_dawn.y * exp(-fades * u_dawn.x) * (1.0 - exp(-30.0 * u_dawn.x)); }

// ---------------------------------------------------------------------------------------------------------------- colors
// The palette's colors as light: as strong as each other, and none quite pure.
vec3 tint(vec3 c){ c /= max(max3(c), 1e-3); return max(c, 0.10); }
#define COOL  tint(C_LOW)
#define MAIN_ tint(C_MID)
#define SOFT  tint(C_HI)
#define WARM  tint(C_HOT)

// A color made as bright as `l`: what cannot be so bright and so pure gets paler.
vec3 bright(vec3 c, float l){
    c *= l / max(luma(c), 1e-3);
    float m = max3(c);
    return m > 1.0 ? mix(c, vec3(l), sat((m - 1.0) / max(m - l, 1e-3))) : c;
}
// The planet's clouds, 0 deep and dark to 1 high and nearly white.
vec3 band(float t){
    t = sat(t);
    vec3 c = t < 0.45 ? mix(COOL, MAIN_, smoothstep(0.0, 0.42, t)) : mix(mix(MAIN_, SOFT, smoothstep(0.45, 0.78, t)), WARM, smoothstep(0.72, 1.0, t));
    float l = mix(0.022, 0.90, pow(t, 2.1));
    return bright(mix(c, vec3(1.0), 0.10 + 0.52 * t * t), l);
}

// ---------------------------------------------------------------------------------------------------------------- places
float wayAt(){ return radians(MOON_SPAN) * min(u_res.x / u_res.y * 0.5625, 1.0); }       // how far to either side the moon goes
float moonAt(){ return wayAt() * (2.0 * progress() - 1.0); }
vec3 moonPlace(){ float a = moonAt(); return vec3(-GAP * cos(a), GAP * sin(a), 0.0); }

// How far a ray goes until it meets a ball round `middle`, how near its middle it goes, and 0 to 1 how much of the pixel the ball covers.
vec3 ball(vec3 from, vec3 V, vec3 middle, float r, float pixel){
    vec3 to = middle - from;
    float along = dot(to, V), near = sqrt(max(dot(to, to) - along * along, 0.0));
    float covers = along > 0.0 ? smoothstep(0.75, -0.75, (near - r) / (pixel * along)) : 0.0;
    return vec3(along - sqrt(max(r * r - near * near, 0.0)), near, covers);
}
float pixelAt(){ return 2.0 / (u_res.y * u_focal); }                                      // of a thing one planet radius away

// What of the sun's light the planet lets pass to a place in the rings, and the red edge of its shadow.
vec2 shaded(vec3 p){
    float k = dot(p, u_shade.xyz), c = sqrt(max(dot(p, p) - k * k, 0.0));
    return k > 0.0 ? vec2(1.0, 0.0) : vec2(smoothstep(0.975, 1.035, c), exp(-sq((c - 1.0) / 0.022)));
}

// ================================================================================================================== maps
#ifdef WF_MAP
vec3 h3(vec3 p){                                              // finer than hash33: 32 bits each
    uvec3 v = uvec3(ivec3(floor(p)) + 100000) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y; v ^= v >> 16u; v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return vec3(v) / 4294967295.0;
}
float gn(vec3 p){
    vec3 i = floor(p), w = p - i, u = w * w * w * (w * (w * 6.0 - 15.0) + 10.0);
    #define G(a) dot(normalize(h3(i + a) * 2.0 - 1.0 + 1e-5), w - a)
    return mix(mix(mix(G(vec3(0, 0, 0)), G(vec3(1, 0, 0)), u.x), mix(G(vec3(0, 1, 0)), G(vec3(1, 1, 0)), u.x), u.y),
               mix(mix(G(vec3(0, 0, 1)), G(vec3(1, 0, 1)), u.x), mix(G(vec3(0, 1, 1)), G(vec3(1, 1, 1)), u.x), u.y), u.z);
}
float gfbm(vec3 p, int n){ float a = 0.5, s = 0.0; for (int i = 0; i < n; i++){ s += a * gn(p); p = p * 2.03 + vec3(11.3, 7.1, 3.7); a *= 0.5; } return s * 1.6; }
float ridge(vec3 p, int n){
    float a = 0.5, s = 0.0, w = 1.0;
    for (int i = 0; i < n; i++){ float r = max(1.0 - abs(gn(p)) * 2.0, 0.0); r *= r * w; w = sat(r * 2.0); s += a * r; p = p * 2.07 + vec3(5.3, 1.7, 9.2); a *= 0.5; }
    return s;
}
vec3 way(vec2 uv, vec2 span){ float lon = (uv.x * 2.0 - 1.0) * PI * span.x, lat = (uv.y - 0.5) * PI * span.y; return vec3(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat)); }

#if WF_MAP == 0
// Clouds that jets and storms have drawn out for a long time: each place is followed back along the wind to where it came from.
vec3 slope(vec3 p){                                           // of the noise `gn`
    vec3 i = floor(p), w = p - i, u = w * w * w * (w * (w * 6.0 - 15.0) + 10.0), du = 30.0 * w * w * (w * (w - 2.0) + 1.0);
    #define H(x, y, z) normalize(h3(i + vec3(x, y, z)) * 2.0 - 1.0 + 1e-5)
    vec3 a = H(0, 0, 0), b = H(1, 0, 0), c = H(0, 1, 0), d = H(1, 1, 0), e = H(0, 0, 1), f = H(1, 0, 1), g = H(0, 1, 1), h = H(1, 1, 1);
    float va = dot(a, w), vb = dot(b, w - vec3(1, 0, 0)), vc = dot(c, w - vec3(0, 1, 0)), vd = dot(d, w - vec3(1, 1, 0)),
          ve = dot(e, w - vec3(0, 0, 1)), vf = dot(f, w - vec3(1, 0, 1)), vg = dot(g, w - vec3(0, 1, 1)), vh = dot(h, w - vec3(1, 1, 1));
    vec3 turn = mix(mix(mix(a, b, u.x), mix(c, d, u.x), u.y), mix(mix(e, f, u.x), mix(g, h, u.x), u.y), u.z);
    return turn + du * vec3(mix(mix(vb - va, vd - vc, u.y), mix(vf - ve, vh - vg, u.y), u.z), mix(mix(vc - va, vd - vb, u.x), mix(vg - ve, vh - vf, u.x), u.z),
                            mix(mix(ve - va, vf - vb, u.x), mix(vg - vc, vh - vd, u.x), u.y));
}
vec3 stream(vec3 p){
    vec3 q = p * vec3(1.0, 1.0, 2.4);
    return (slope(q * 8.0) * 3.36 + slope(q * 17.0 + 4.0) * 3.995 + slope(q * 34.0 + 9.0) * 3.332 + slope(q * 70.0 + 2.0) * 2.1) * vec3(1.0, 1.0, 2.4);
}
const int STORMS = 18;                                        // where, how wide, which way round
const vec4 STORM[STORMS] = vec4[](vec4(-2.75, -0.34, 0.115, 1.0), vec4(0.77, 0.51, 0.085, 1.0), vec4(1.51, -0.54, 0.070, 1.0), vec4(-1.58, -0.57, 0.062, 1.0),
    vec4(-0.19, -0.30, 0.058, 1.0), vec4(-1.57, -0.31, 0.052, 1.0), vec4(2.31, 0.18, 0.050, -1.0), vec4(-2.27, 0.17, 0.046, -1.0),
    vec4(2.33, -0.50, 0.043, -1.0), vec4(-2.10, -0.25, 0.040, -1.0), vec4(0.25, -0.19, 0.038, -1.0), vec4(-1.90, 0.26, 0.036, -1.0),
    vec4(-1.06, -0.41, 0.034, 1.0), vec4(-2.73, 0.53, 0.050, -1.0), vec4(-1.16, 0.35, 0.042, -1.0), vec4(-0.89, 0.11, 0.060, -1.0),
    vec4(-0.84, -0.34, 0.037, 1.0), vec4(0.78, -0.16, 0.040, 1.0));
vec3 eyeOf(vec4 s){ return vec3(cos(s.y) * cos(s.x), cos(s.y) * sin(s.x), sin(s.y)); }
vec3 wind(vec3 p){
    float jets = 0.9 * sin(p.z * 17.0 + 0.6) + 0.55 * sin(p.z * 31.0 + 2.1) + 0.35 * sin(p.z * 9.0 - 1.0);
    vec3 v = cross(p, stream(p)) * 0.021 * (0.965 + 0.585 * cos(p.z * 17.0 + 0.6)) + vec3(-p.y, p.x, 0.0) * jets * 0.20;
    for (int i = 0; i < STORMS; i++){
        vec3 k = eyeOf(STORM[i]);
        float w = exp(-sq(distance(p, k) / STORM[i].z));
        v = mix(v, vec3(0.0), w * 0.85) + cross(k, p) * STORM[i].w * w * 9.0;
    }
    return v;
}
vec2 clouds(vec3 p, vec3 q){                                  // at p, of what came from q
    float z = q.z + gfbm(q * vec3(3.0, 3.0, 9.0), 4) * 0.016;
    float b = 0.46 + 0.22 * sin(z * 23.0 + 0.4) + 0.14 * sin(z * 41.0 + 1.9) + 0.10 * sin(z * 67.0 + 0.2) + 0.07 * sin(z * 113.0 + 2.7);
    b += gfbm(q * vec3(6.0, 6.0, 95.0), 6) * 0.17 + gfbm(q * vec3(20.0, 20.0, 120.0), 6) * 0.13;
    float fine = gfbm(q * vec3(46.0, 46.0, 240.0), 5), rough = ridge(q * vec3(14.0, 14.0, 90.0), 5) - 0.35;
    b += fine * 0.15 + rough * 0.10;
    b = mix(b, 0.20 + 0.25 * gfbm(q * 9.0, 5) + 0.05 * fine, 0.85 * smoothstep(0.62, 0.95, abs(p.z)));
    for (int i = 0; i < STORMS; i++){
        float d = distance(p, eyeOf(STORM[i])) / STORM[i].z, core = exp(-d * d * 1.1);
        b += (i == 0 ? 0.42 : 0.26) * core - 0.18 * exp(-sq((d - 1.25) * 3.0)) + 0.10 * core * sin(d * 14.0 + fine * 5.0);
    }
    return vec2((b - 0.44) * 0.92 + 0.46, 0.5 + 0.5 * fine + 0.35 * rough);
}
vec2 map(vec2 uv){
    const float dt = 0.0132;
    vec3 p = way(uv, vec2(1.0)), q = p;
    for (int i = 0; i < 80; i++){ vec3 m = normalize(q - wind(q) * dt * 0.5); q = normalize(q - wind(m) * dt); }
    return clouds(p, q);
}
#elif WF_MAP == 1
float craters(vec3 p, float f, float seed, float cover){
    vec3 q = p * f + seed, i = floor(q);
    float h = 0.0;
    for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) for (int z = -1; z <= 1; z++){
        vec3 c = i + vec3(x, y, z), r = h3(c + seed * 3.0);
        if (r.x > cover) continue;
        float s = 0.16 + 0.30 * r.y * r.y, d = distance(q, c + 0.2 + 0.6 * h3(c + 17.0 + seed)) / s;
        if (d < 2.2) h += s * ((d < 1.0 ? (d * d - 1.0) * 0.9 : 0.0) + 0.42 * exp(-sq((d - 1.0) * 4.0)) + 0.25 * exp(-d * d * 28.0) * step(0.30, s));
    }
    return h;
}
vec2 map(vec2 uv){
    vec3 p = way(uv, vec2(1.0)), w = p + 0.05 * vec3(gfbm(p * 4.0, 4), gfbm(p * 4.0 + 5.0, 4), gfbm(p * 4.0 + 9.0, 4));
    float h = gfbm(w * 2.2, 6) * 0.35 + ridge(w * 6.0, 6) * 0.05;
    h += craters(w, 2.3, 1.0, 0.55) * 0.42 + craters(w, 5.0, 4.0, 0.5) * 0.26 + craters(w, 11.0, 7.0, 0.5) * 0.14 + craters(w, 24.0, 11.0, 0.55) * 0.07;
    float seas = smoothstep(-0.12, 0.10, gfbm(w * 1.6 + 3.0, 5));
    return vec2(mix(0.34, 0.62, seas) + gfbm(w * 14.0, 5) * 0.10 + h * 0.10, h * 0.9 + 0.5);
}
#elif WF_MAP == 2
vec2 map(vec2 uv){
    vec3 w = way(uv, vec2(0.5)) * 1.35;
    vec3 o = vec3(gfbm(w + 1.0, 5), gfbm(w + 5.0, 5), gfbm(w + 9.0, 5)), v = w * 2.0 + o * 2.2;
    vec3 o2 = vec3(gfbm(v, 5), gfbm(v + 3.0, 5), gfbm(v + 7.0, 5));
    float d = gfbm(w * 1.7 + o2 * 1.5, 7) * 0.5 + 0.5, cloud = smoothstep(0.42, 0.95, d + 0.22 * o.x), threads = ridge(w * 2.1 + o2 * 1.2, 8);
    float dark = smoothstep(0.50, 0.82, gfbm(w * 2.6 - o2 * 1.8 + 20.0, 7) * 0.5 + 0.5);
    float light = (cloud * cloud * 0.34 + pow(threads, 2.6) * cloud * 0.62) * mix(1.0, 0.12, 0.85 * dark);
    return vec2(sqrt(light), smoothstep(0.38, 0.75, gfbm(w * 1.3 + o * 1.6 + 40.0, 5) * 0.5 + 0.5));
}
#else
float line(float x, float f, float seed){ x *= f; float i = floor(x), w = x - i; return 2.0 * mix(h3(vec3(i, seed, 3.0)).x, h3(vec3(i + 1.0, seed, 3.0)).x, w * w * (3.0 - 2.0 * w)) - 1.0; }
vec2 map(vec2 uv){
    float x = uv.x, r = INNER + WIDE * x;
    float tex = 0.5 * line(x, 14.0, 30.0) + 0.45 * line(x, 37.0, 31.0) + 0.40 * line(x, 90.0, 32.0) + 0.34 * line(x, 210.0, 33.0) + 0.28 * line(x, 520.0, 34.0) + 0.20 * line(x, 1300.0, 35.0) + 0.13 * line(x, 3100.0, 36.0);
    float fine = 0.40 * line(x, 420.0, 60.0) + 0.35 * line(x, 900.0, 61.0) + 0.30 * line(x, 2100.0, 62.0) + 0.20 * line(x, 4000.0, 63.0);
    float dens = r < 1.52 ? 0.16 + 0.10 * tex : r < 1.945 ? 0.86 + 0.16 * tex : 0.56 + 0.13 * tex;
    dens *= smoothstep(1.24, 1.30, r) * (1.0 - smoothstep(2.27, 2.275, r)) * (0.93 + 0.16 * fine);
    float division = smoothstep(1.945, 1.952, r) * (1.0 - smoothstep(2.022, 2.030, r));
    dens *= 1.0 - division * (0.90 - 0.12 * sat(3.0 * line(x, 60.0, 77.0)));
    dens *= 1.0 - 0.92 * exp(-pow(abs(r - 1.705) / 0.0022, 4.0));
    dens *= (1.0 - 0.92 * exp(-pow(abs(r - 2.105) / 0.0025, 4.0))) * (1.0 - 0.92 * exp(-pow(abs(r - 2.215) / 0.0032, 4.0)));
    dens += 0.34 * exp(-sq((r - 2.325) / 0.0035)) + 0.30 * exp(-sq((r - 2.333) / 0.0014));
    float warm = sat(0.5 + 0.5 * line(x, 22.0, 91.0) + 0.25 * tex);
    return vec2(dens, mix(0.62, 0.89, warm) * (0.78 + 0.26 * clamp(tex + 0.35 * fine, -1.0, 1.0)));
}
#endif

// ================================================================================================================== the ice
#elif defined(WF_SOLID)
float grain(vec3 q){                                          // rough, and rougher in it
    return 0.5 * tn(q) + 0.27 * tn(q * 2.03 + 7.0) + 0.15 * tn(q * 4.1 + 3.0) + 0.08 * tn(q * 8.3 + 11.0)
         + 0.25 * tn(q * 3.7 + 4.0) + 0.135 * tn(q * 7.5 + 15.1) + 0.075 * tn(q * 15.2 + 27.4) + 0.04 * tn(q * 30.7 + 44.2);
}
vec3 solid(vec3 at, vec3 N, vec3 on, float size){
    vec3 V = normalize(at), Sun = u_sun.xyz, q = on * 1.2 * pow(max(size * 1e4, 0.02), 0.72);
    const float e = 0.07;
    float fine = sat(0.35 / max(length(fwidth(q)), 1e-4));               // no bumps where a pixel holds many
    float h0 = grain(q) * fine;
    vec3 g = fine * vec3(grain(q + vec3(e, 0, 0)), grain(q + vec3(0, e, 0)), grain(q + vec3(0, 0, e))) - h0;
    vec3 B = normalize(N - (g - N * dot(g, N)) * (0.14 / e));
    float flood = u_shade.w, over = u_eye.z < 0.0 ? -1.0 : 1.0;
    float t = sat(0.55 + 0.55 * h0);
    vec3 A = mix(0.15 * mix(vec3(1.0), COOL, 0.45), 0.60 * mix(vec3(1.0), MAIN_, 0.42), t);
    A = mix(A, 0.95 * mix(vec3(1.0), SOFT, 0.28), 0.55 * smoothstep(0.55, 0.95, 0.5 * N.z * over + 0.5 + 0.22 * h0));
    vec4 b = heard(u_time);
    // By night: the sky's light from above, what comes round the planet's edge, and a rim that the drums light.
    float up = 0.5 + 0.5 * B.z * over, key = pow(sat(dot(B, normalize(Sun + vec3(-0.10, 0.0, 0.30 * over)))), 1.5);
    float rim = pow(1.0 - sat(dot(B, -V)), 3.5) * sat(dot(B, Sun) + 0.45), dawn = exp(0.30 * min(u_dawn.w, 0.0));
    vec3 c = A * (0.11 * COOL * (0.10 + 0.90 * up * up) + 1.10 * mix(MAIN_, vec3(1.0), 0.15) * key * (0.30 + 0.28 * dawn + 0.20 * b.g) * (1.0 - 0.6 * flood));
    c += rim * MAIN_ * (0.10 + 0.70 * b.r * b.r) * (1.0 - 0.4 * flood);
    // By day: what the rings throw back from below, and the sun itself, with the sheen of a rough surface.
    c += A * mix(vec3(1.0), SOFT, 0.45) * (0.10 + pow(sat(0.52 - 0.40 * B.z * over - 0.22 * B.y), 1.8)) * 0.55 * flood;
    float NL = dot(B, Sun);
    if (u_sun.w > 0.001 && NL > 0.0){
        vec3 H = normalize(Sun - V);
        float NV = max(dot(B, -V), 1e-3), NH = sat(dot(B, H)), VH = sat(dot(-V, H));
        const float a = 0.3844, a2 = a * a;
        float D = a2 / sq(NH * NH * (a2 - 1.0) + 1.0), vis = 0.5 / (NL * (NV * (1.0 - a) + a) + NV * (NL * (1.0 - a) + a)), F = 0.028 + 0.972 * pow(1.0 - VH, 5.0);
        c += (A + D * vis * F) * NL * 2.7 * u_sun.w * mix(vec3(1.0), WARM, 0.18);
    }
    return c;
}

// ================================================================================================================== the rings
#elif defined(WF_VEIL)
float veil(vec2 q, inout vec3 light, inout vec3 through){
    vec3 cam = u_eye, V = normalize(u_focal * u_ahead + q.x * u_right + q.y * u_up);
    float dist = -cam.z / V.z;
    if (abs(V.z) < 1e-6 || dist <= 0.0 || dist > 9.0) return 0.0;
    vec3 p = cam + V * dist;
    float r = length(p.xy), phi = atan(p.y, -p.x), u = (r - INNER) / WIDE, pixel = pixelAt();
    if (u < -0.01 || u > 1.01) return 0.0;
    // How much of the rings' width a pixel covers: more the flatter they are seen.
    vec2 out_ = p.xy / r, on = normalize(V.xy);
    float fw = dist * pixel * (abs(dot(out_, on)) / max(abs(V.z), 1e-3) + abs(dot(out_, vec2(-on.y, on.x))));
    vec3 globe = ball(cam, V, vec3(0.0), 1.0, pixel), moon = ball(cam, V, moonPlace(), MOON, pixel);
    float hidden = (dist > globe.x ? globe.z : 0.0);
    hidden = max(hidden, dist > dot(moonPlace() - cam, V) ? moon.z : 0.0);
    if (hidden > 0.999) return 0.0;
    vec2 t4 = textureLod(u_map3, vec2(u, 0.5), max(log2(fw / WIDE * float(textureSize(u_map3, 0).x)), 0.0)).rg;
    float time = u_time, flood = u_shade.w;

    // The moon has drawn waves on both sides of its gap, as high as the song was loud when it went by.
    float gone = moonAt() - phi, when = time - gone / (2.0 * wayAt()) * u_dur;
    vec4 was = heard(when);
    float played = smoothstep(0.0, 0.018, gone) * step(0.0, when);
    float A = (0.0022 + 0.0130 * was.b * was.b + 0.0030 * was.g) * played * (0.72 + 0.28 * exp(-gone * 1.4));
    float lo = GAP - HALF_GAP + A * sin(phi * 104.0), hi = GAP + HALF_GAP + A * sin(phi * 104.0 + 1.5), soft = 0.0011 + fw * 0.5;
    float gap = smoothstep(lo - soft, lo + soft, r) * (1.0 - smoothstep(hi - soft, hi + soft, r));
    float ripple = sin((r - GAP) * 620.0 * sign(r - GAP) - phi * 104.0) * exp(-abs(r - GAP) / 0.085) * A * 60.0 * smoothstep(0.006, 0.002, fw);

    // Ice in clumps, that goes by with the rocks.
    float close = sat(1.0 - dist / 0.55), go = r - u_dawn.z, clump = 0.0;
    clump += 0.5 * tn(vec3(go * 1500.0, phi * 170.0, 1.0)) * smoothstep(0.0012, 0.0004, fw);
    clump += 0.8 * tn(vec3(go * 5200.0, phi * 800.0, 5.0)) * close * smoothstep(0.0004, 0.00012, fw);
    float dens = sat(t4.r * (1.0 + 0.30 * ripple) * (1.0 + 0.22 * clump)) * (1.0 - gap);
    vec3 ice = mix(0.42 * mix(vec3(0.5), MAIN_, 0.85), 1.05 * mix(vec3(1.0), SOFT, 0.30), smoothstep(0.38, 0.92, t4.g)) * mix(0.40, 1.12, smoothstep(0.30, 0.95, t4.g)) * (1.0 + 0.20 * clump);
    ice += 9.0 * pow(sat(tn(vec3(go * 9000.0, phi * 1500.0, 2.0))), 9.0) * close * smoothstep(0.0003, 0.0001, fw);

    // The sun on them, or through them when they are seen from the other side.
    vec2 day = shaded(p);
    float mu = sat(dot(V, u_sun.xyz)), toSun = 0.34 + 1.05 * mu * mu * mu + 1.6 * pow(mu, 14.0);
    float tau = -log(1.0 - min(dens, 0.985)), slant = min(1.0 / max(abs(V.z), 0.02), 7.0);
    float same = smoothstep(-0.05, 0.05, cam.z * sign(u_sun.z) / max(abs(cam.z), 0.004)), lit = mix(1.5 * exp(-1.6 * tau) * (0.2 + 0.8 * dens), 1.0, same);
    vec3 c = ice * day.x * toSun * lit * (0.62 + 0.55 * burst(0.9)) * mix(vec3(1.0), WARM, 0.18) * mix(0.55, 1.0, flood) * smoothstep(0.0, 0.15, flood);
    c += ice * tint(mix(WARM, vec3(1.0, 0.35, 0.12), 0.5)) * day.y * 0.55 * flood;
    c += ice * mix(COOL, MAIN_, 0.35) * mix(0.050, 0.085, flood);
    // From under them the light of the other side comes through where they are thin.
    c += smoothstep(0.0, -0.02, cam.z) * mix(SOFT, WARM, sat(u)) * exp(-1.9 * tau) * sat(3.0 * dens) * (0.16 + 0.22 * heard(time).b);

    // Each ring has its note. Its light sets out in the middle, before the planet, and runs round to both sides.
    float age = min(abs(phi) * 2.1, 4.2), note = specSoft(sat(u), age / 4.267, 1.6), lane = 0.35 + 0.65 * smoothstep(0.25, 0.85, t4.g);
    c += (0.10 + ice) * mix(mix(MAIN_, SOFT, sat(2.0 * u)), WARM, sat(2.0 * u - 1.0)) * lane * sq(note) * exp(-0.35 * age) * mix(0.62, 0.85, flood);
    // A drum's light goes out from the planet through all of them.
    vec4 then = heard(time - max(u, 0.0) * 1.8);
    c += (0.20 + ice) * then.r * then.r * mix(mix(SOFT, vec3(1.0), 0.3), MAIN_, sat(u * 1.3 - 0.1)) * mix(0.26, 1.15, flood);

    float op = (1.0 - exp(-tau * slant * 0.62)) * smoothstep(0.010, 0.060, dist);
    float lip = (exp(-abs(r - lo) / (0.0016 + soft)) + exp(-abs(r - hi) / (0.0016 + soft))) * 0.80;
    vec3 shine = lip * mix(0.05 * COOL, mix(mix(COOL, vec3(1.0), 0.35), 1.1 * SOFT, was.r) * (0.70 + 1.1 * was.b) * exp(-gone * 0.9), played) * smoothstep(0.010, 0.10, dist);
    float shows = 1.0 - hidden;
    light = (c * op + shine * 0.95) * shows;
    through = vec3(1.0 - op * shows);
    return dist * dot(V, u_ahead);
}

// ================================================================================================================== the stars
#elif defined(WF_VERTEX)
void particle(int id, out vec2 p, out float radius, out vec3 light){
    vec3 h = hash33(vec3(float(id), 11.0 + floor(u_seed * 97.0), 3.0)), k = hash33(vec3(float(id), 5.0, 29.0));
    float z = mix(-0.80, 0.80, h.x), a = (h.y - 0.5) * 0.62 * TAU, w = sqrt(1.0 - z * z);
    vec3 V = vec3(w * cos(a), w * sin(a), z), c = vec3(dot(V, u_right), dot(V, u_up), dot(V, u_ahead)), to = normalize(-u_eye);
    p = u_focal * c.xy / max(c.z, 1e-3);
    float edge = acos(clamp(dot(V, to), -1.0, 1.0)) - asin(1.0 / length(u_eye));      // from the planet's, in radians
    float big = pow(h.z, 26.0), shows = c.z > 0.1 ? smoothstep(0.004, 0.022, edge) : 0.0;
    radius = shows > 0.0 ? 0.0011 + 0.0026 * big : 0.0;
    float day = 1.0 - 0.55 * u_sun.w * exp(-degrees(acos(clamp(dot(V, u_sun.xyz), -1.0, 1.0))) / 22.0);
    light = mix(mix(vec3(1.0), WARM, 0.35), mix(vec3(1.0), COOL, 0.35), k.x) * (0.11 + 0.9 * pow(h.z, 7.0) + 9.0 * big) * shows * day;
    light *= 1.0 + (0.25 + 0.9 * u_high) * 0.35 * sin(u_time * (1.0 + 3.0 * k.y) + TAU * k.z);
}

// ================================================================================================================== planet, moon, sky
#else
vec3 planet(vec3 n, vec3 V){
    vec3 Sun = u_sun.xyz;
    float lat = asin(clamp(n.z, -1.0, 1.0)), flat_ = max(1.0 - n.z * n.z, 1e-4), turned = 0.0016 * u_time + u_seed;
    vec2 uv = vec2(atan(-n.y, -n.x) / TAU + turned, 0.5 + lat / PI);
    vec3 dx = dFdx(n), dy = dFdy(n);
    vec2 gx = vec2((n.x * dx.y - n.y * dx.x) / (flat_ * TAU), dx.z / (sqrt(flat_) * PI)), gy = vec2((n.x * dy.y - n.y * dy.x) / (flat_ * TAU), dy.z / (sqrt(flat_) * PI));
    vec2 t4 = textureGrad(u_map0, uv, gx, gy).rg;
    // A grain finer than the map's where the planet is seen near by.
    t4.r += 0.05 * (t4.g - 0.5);
    vec3 base = band(t4.r) * mix(vec3(1.0), mix(vec3(1.0), COOL, 0.35), smoothstep(0.15, 0.8, abs(n.z)));
    vec4 b = heard(u_time);
    float flood = u_shade.w, ndl = dot(n, Sun);
    // The day: the clouds have a height, which a low sun shows.
    vec2 e = vec2(1.0 / 1500.0, 0.0);
    vec2 slope = vec2(textureGrad(u_map0, uv + e.xy, gx, gy).r - textureGrad(u_map0, uv - e.xy, gx, gy).r, textureGrad(u_map0, uv + e.yx, gx, gy).r - textureGrad(u_map0, uv - e.yx, gx, gy).r);
    vec3 east = normalize(vec3(-n.y, n.x, 1e-5)), north = cross(n, east), bump = normalize(n + (east * slope.x - north * slope.y) * vec3(0.9));
    float day = smoothstep(-0.05, 0.32, ndl) * sat(dot(bump, Sun) * 1.25 + 0.08), sh = 1.0;
    if (n.z * Sun.z < 0.0 && abs(Sun.z) > 0.01){                   // the rings' shadow
        float r = length((n - Sun * (n.z / Sun.z)).xy), u = (r - INNER) / WIDE;
        if (u > 0.0 && u < 1.0) sh = 1.0 - 0.88 * textureLod(u_map3, vec2(u, 0.5), 3.0).r;
    }
    vec3 c = base * mix(tint(mix(WARM, vec3(1.0, 0.35, 0.15), 0.6)), mix(vec3(1.0), WARM, 0.10), smoothstep(0.0, 0.34, ndl)) * day * sh * 1.9;
    // The night: light that the rings throw back, most of it round the middle and on the side of them that is lit.
    float below = smoothstep(0.0, -0.03, u_eye.z);
    float face = sat(dot(n, -V)), belt = exp(-sq(n.z * 2.3)), under = mix(mix(0.16, 2.4, below), 1.0, smoothstep(-0.02, 0.02, n.z * sign(Sun.z)));
    c += under * base * mix(mix(vec3(1.0), COOL, 0.55), mix(vec3(1.0), MAIN_, 0.25), flood) * mix(0.060, 0.42, flood) * (0.13 + 0.87 * belt) * pow(face, 0.95);
    // A drum's light runs over the clouds from the side of the sun, and each belt lights up with its note, the low ones near the rings.
    vec4 wave = heard(u_time - 0.42 * acos(clamp(ndl, -1.0, 1.0)));
    float note = specSoft(sat(abs(n.z) * 1.12), 0.0, 1.6), limb = pow(face, 0.7) * smoothstep(0.0, 0.03, abs(n.z));
    c += limb * base * (mix(SOFT, vec3(1.0), 0.4) * wave.r * wave.r * mix(0.10, 0.42, flood) + mix(MAIN_, WARM, sat(abs(n.z) * 1.3)) * sq(note) * mix(0.10, 0.34, flood));
    // Lightning in its clouds, somewhere else on each drum hit.
    vec2 g = uv * vec2(104.0, 52.0);
    float glow = 0.0, wide = max(cos(lat), 0.15);
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++){
        vec2 cell = floor(g) + vec2(x, y);
        vec3 h = hash33(vec3(cell, b.a)), h2 = hash33(vec3(cell, b.a + 71.0));
        if (h.x < 0.945) continue;
        vec2 d = (g - cell - 0.25 - 0.5 * h.yz) * vec2(wide, 1.0) + 0.16 * vec2(tn(vec3(g * 3.1, 1.0)), tn(vec3(g * 3.1, 9.0)));
        glow += (0.35 + h2.x) * (exp(-dot(d, d) * 4.5) * 0.80 + 0.55 * exp(-dot(d, d) * 60.0));
    }
    if (glow > 0.004){
        float br = sat(1.0 - abs(tn(vec3(g * 2.3, b.a)) + 0.5 * tn(vec3(g * 5.1, b.a + 3.0))));
        glow *= 0.10 + 0.75 * br * br * br + 2.6 * pow(br, 26.0);
        float vein = 0.12 + 3.4 * t4.r * t4.r * t4.r;
        c += glow * b.r * b.r * vein * mix(mix(COOL, vec3(1.0), 0.25), vec3(1.15), sat(glow * vein * 0.6)) * 2.0 * (1.0 - day) * pow(face, 0.4) * mix(1.0, 0.55, flood);
    }
    return c;
}

// The planet's air: a thin line of light along its edge, brightest where the sun is behind it.
vec3 air(vec3 cam, vec3 V){
    float along = -dot(cam, V);
    if (along <= 0.0) return vec3(0.0);
    vec3 q = cam + V * along;
    float h = length(q), lit = smoothstep(-0.42, 0.06, dot(q / h, u_sun.xyz)), mu = sat(dot(V, u_sun.xyz)), x = (h - 1.0) * 1000.0;
    float haze = pow(mu, 26.0) * 0.55 + pow(mu, 170.0) * 1.5 + pow(mu, 1200.0) * 4.0, bass = heard(u_time).g, drum = heard(u_time).r;
    vec3 c = x > 0.0 ? WARM * exp(-x / 1.7) * 1.1 + SOFT * exp(-x / 5.0) * 0.60 + mix(MAIN_, COOL, 0.6) * exp(-x / 13.0) * 0.50
                     : WARM * exp(x / 2.2) * 0.9 + SOFT * exp(x / 11.0) * 0.36 + mix(MAIN_, COOL, 0.6) * exp(x / 42.0) * 0.16;
    return c * (lit * (0.16 + 2.6 * haze) * (1.0 + 0.30 * bass + 0.9 * drum * drum) * mix(0.62, 1.15, u_sun.w) * (1.0 + 1.3 * burst(1.1)) + 0.016 + 0.05 * bass * bass);
}

vec3 moonGround(vec3 n, vec3 m, vec3 V){
    vec3 east = normalize(vec3(-n.y, n.x, 1e-5)), north = cross(n, east);
    vec2 uv = vec2(atan(-n.y, -n.x) / TAU + 0.008 * u_time * 0.2, 0.5 + asin(clamp(n.z, -1.0, 1.0)) / PI);
    const float e = 1.0 / 1400.0;
    vec2 t4 = textureLod(u_map1, uv, 0.5).rg;
    vec2 dh = vec2(textureLod(u_map1, uv + vec2(e, 0), 0.5).g - textureLod(u_map1, uv - vec2(e, 0), 0.5).g, textureLod(u_map1, uv + vec2(0, e), 0.5).g - textureLod(u_map1, uv - vec2(0, e), 0.5).g);
    vec3 nn = normalize(n - (east * dh.x + north * dh.y) * 9.0), Sun = u_sun.xyz, ground = mix(vec3(0.62, 0.60, 0.68), vec3(0.94, 0.91, 0.92), sat(t4.r)) * t4.r * 1.35;
    float flood = u_shade.w, kick = heard(u_time).r;
    vec3 c = ground * sat(dot(nn, Sun) * 1.15 + 0.04) * shaded(m).x * flood * 3.2;
    c += ground * mix(mix(vec3(0.6), COOL, 0.35), mix(vec3(0.8), SOFT, 0.35), flood) * mix(0.85, 0.95, flood) * (0.10 + 0.90 * pow(sat(dot(nn, normalize(-V * 0.55 + vec3(0.0, -0.55, 0.62 * sign(u_eye.z))))), 1.4));
    return c + pow(1.0 - sat(dot(n, -V)), 3.0) * mix(mix(COOL, vec3(1.0), 0.3), 1.1 * SOFT, kick) * (0.45 + 0.9 * kick);
}

vec3 sky(vec3 V){
    vec2 q = vec2(atan(V.y, V.x) / PI + 0.5, 0.5 + asin(clamp(V.z, -1.0, 1.0)) / (0.5 * PI));
    vec2 gas = texture(u_map2, vec2(u_seed < 0.5 ? q.x : 1.0 - q.x, q.y)).rg;
    float light = gas.r * gas.r, since = u_dawn.x, out_ = u_sun.w, great = u_dawn.y;
    vec4 b = heard(u_time);
    float rad = degrees(acos(clamp(dot(V, u_sun.xyz), -1.0, 1.0)));             // from the sun
    vec3 hue = mix(mix(MAIN_, SOFT, 0.35), mix(COOL, MAIN_, 0.25), smoothstep(0.0, 0.6, gas.g));
    hue = mix(hue, mix(WARM, COOL, 0.35), 0.75 * smoothstep(0.62, 1.0, gas.g));
    // The gas takes some of its color from the cover, far out of focus.
    vec3 cover = art_soft(vec2(0.5) + 0.42 * vec2(q.x - 0.5, q.y - 0.5) * 2.0, 5.2);
    hue = mix(hue, tint(cover + 0.02 * hue), 0.40 * u_has_art);
    vec3 c = 0.0075 * mix(COOL, MAIN_, 0.4) + hue * light * (0.62 + 0.35 * u_energy + 0.30 * b.g) * (1.0 + 0.5 * burst(1.05) + 2.2 * sq(heard(u_time - rad * 0.010).r));
    // The sun's rays, long before it is out.
    vec3 Sun = u_sun.xyz, up = normalize(vec3(0.0, 0.0, 1.0) - Sun * Sun.z), side = cross(Sun, up);
    vec2 s = vec2(dot(V, side), dot(V, up));
    vec2 ring = s / max(length(s), 1e-6);
    float rays = 0.8 * sq(sat(0.5 + 0.5 * tn(vec3(ring * 4.2, rad * 0.05 - u_time * 0.10)))), r2 = sat(0.5 + 0.5 * tn(vec3(ring * 11.0, rad * 0.07 - u_time * 0.16 + 4.0))), r3 = sat(0.5 + 0.5 * tn(vec3(ring * 31.0, rad * 0.10 - u_time * 0.22 + 9.0)));
    rays += 0.9 * r2 * r2 * r2 + 0.9 * sq(sq(r3));
    float flash = burst(1.05), reach = mix(2.6 + 0.4 * b.g, mix(3.0, 5.6, 1.0 - exp(-3.0 * since)) + 7.0 * flash + 1.6 * b.r * b.r, out_);
    float amount = mix(0.55 * exp(0.28 * min(u_dawn.w, 0.0)), 1.0 + 1.5 * flash, out_) * (1.0 + 0.25 * b.g + 0.95 * b.r * b.r);
    float front = since < 9.0 ? great * exp(-sq((rad - since * 46.0) / (2.0 + since * 9.0))) * exp(-since * 2.2) * 0.30 : 0.0;
    c += (rays * exp(-rad / reach) * 1.05 + exp(-rad / 1.7) * 1.1) * mix(MAIN_, mix(vec3(1.0), WARM, 0.12), exp(-rad / 3.6)) * amount + front * mix(MAIN_, vec3(1.0), 0.2);
    // Its disc.
    return c + 40.0 * mix(vec3(1.0), WARM, 0.12) * smoothstep(0.75, -0.75, (rad - 0.42) / degrees(pixelAt()));
}

vec4 scene(vec2 q, vec2 uv){
    vec3 cam = u_eye, V = normalize(u_focal * u_ahead + q.x * u_right + q.y * u_up), m = moonPlace();
    float pixel = pixelAt();
    vec3 globe = ball(cam, V, vec3(0.0), 1.0, pixel), moon = ball(cam, V, m, MOON, pixel);
    vec3 nearest = cam + V * dot(-cam, V), n = normalize(globe.y < 1.0 ? cam + V * globe.x : nearest);
    vec3 c = vec3(0.0);
    if (globe.z < 1.0) c += (1.0 - globe.z) * sky(V);
    vec3 ground = planet(n, V);                                    // always worked out: its derivatives have to go on past the edge
    c += globe.z * ground + air(cam, V);
    if (moon.z > 0.0){
        vec3 at = moon.y < MOON ? cam + V * moon.x : cam + V * dot(m - cam, V);
        c = mix(c, moonGround(normalize(at - m), m, V), moon.z);
    }
    return vec4(c, 0.0);
}
#endif
