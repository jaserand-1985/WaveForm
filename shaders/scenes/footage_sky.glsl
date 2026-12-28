/* meta
{"title": "Footage, open sky", "family": "film", "roles": ["pick"], "energy": 2, "mood": [0.5, 0.5],
 "demo_palette": "ice", "affinity": [],
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0},
 "post": {"bloom": 0.0, "threshold": 4.0, "vignette": 0.0, "ca": 0.0, "grain": 0.0, "punch": 0.0, "punch_impact": 0.0, "flash": 0.0, "build": 0.0}}
*/
// Footage, open sky. A film made elsewhere (footage.glsl), and WaveForm's own light in its sky: stars between the clouds, which breathe
// with the notes, and lightning that strikes behind the hills. Beside the film lie another one, white where nothing stands before the
// sky, and a list of where the camera looks and when it strikes (engine/src/sky.rs, docs/FOOTAGE.md), so that both stay where they are
// in the world while the camera moves, and hills, walls and people stand before them.
//
// A film without a sky beside it is shown as it is. A song without a film shows this sky alone, for the look's own picture,
// and a thin moon that crosses it once in the song.

uniform sampler2D u_footage;      // as large as the picture, its top row first
uniform float u_has_footage;
uniform sampler2D u_sky;          // the same, white where the sky is open
uniform float u_has_sky;
uniform vec4 u_view;              // the way the camera looks (round the horizon, up from it), half the picture's width at 1, stars out
uniform vec4 u_bolts[4];          // seconds since it struck (below zero: none), round the horizon, where it begins, how bright
#define WF_LEAST -4.0             // the light that a bright pure color comes from is below zero in the others

// The light that the final pass (shaders/post/composite.glsl, tonemap) makes this color of.
vec3 undeveloped(vec3 shown){
    vec3 v = pow(shown, vec3(2.2));
    vec3 a = 2.51 - 2.43 * v, b = 0.03 - 0.59 * v, c = -0.14 * v;
    vec3 light = (-b + sqrt(b * b - 4.0 * a * c)) / (2.0 * a);
    float all = (sqrt(1.0 + 0.096 * (light.r + light.g + light.b)) - 1.0) / 0.048;
    return light - 0.008 * all * all;
}

float h1(float n){ return fract(sin(n * 12.9898) * 43758.5453); }
vec3 h3(vec2 p){ vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973)); q += dot(q, q.yxz + 33.33); return fract((q.xxy + q.yzz) * q.zyx); }
float wander(float x, float n){                          // -1 to 1, smooth, another course for every n
    float i = floor(x), f = fract(x); f = f * f * (3.0 - 2.0 * f);
    return mix(h1(i + n * 57.31), h1(i + 1.0 + n * 57.31), f) * 2.0 - 1.0;
}

// ---- stars
// One star at most in each cell of a net over the sky. `cell`: how wide one is, in radians. px: a point of the picture, in radians.
vec3 stars(vec3 d, float cell, float share, float bright, float px, float layer){
    float el = asin(clamp(d.z, -1.0, 1.0)), row = floor(el / cell);
    float round_ = max(cos((row + 0.5) * cell), 0.05), many = floor(TAU * round_ / cell), at = fract(atan(d.y, d.x) / TAU) * many, col = floor(at);
    vec3 h = h3(vec2(col + 17.0 * layer, row + 91.0 * layer));
    if (h.z > share) return vec3(0.0);
    vec3 g = h3(vec2(col * 1.7 + 5.0, row * 2.3 + 7.0 * layer));
    vec2 off = vec2((at - col - 0.2 - 0.6 * h.x) * cell * round_, el - (row + 0.2 + 0.6 * h.y) * cell);
    float size = bright * pow(g.x, 5.0) + 0.10 * bright, wide = px * (0.62 + 0.35 * min(size, 1.5));
    float r2 = dot(off, off), point = exp(-r2 / (wide * wide)) + 0.030 * min(size, 2.0) * exp(-r2 / (wide * wide * 22.0));
    float t = u_time * (1.1 + 2.2 * g.y) + 40.0 * g.z;                        // the air makes them flicker, more of it near the horizon
    float flicker = 1.0 + (0.16 + 0.34 * exp(-max(el, 0.0) * 5.0)) * (sin(t * 2.7) * 0.6 + sin(t * 4.3 + 1.7) * 0.4);
    flicker *= 0.72 + 0.85 * smoothstep(0.15, 0.9, u_mid) * step(0.45, h1(g.z * 97.0)) + 0.35 * u_kick * step(0.8, g.y);    // and the notes light some of them
    vec3 tint = mix(vec3(1.0, 0.80, 0.60), vec3(0.72, 0.84, 1.0), smoothstep(0.1, 0.75, g.y));
    return tint * size * point * flicker;
}

vec3 night(vec3 d, float px){
    vec3 axis = normalize(vec3(0.45, -0.72, 0.53));                           // the band of the Milky Way goes round this
    float band = exp(-pow(dot(d, axis) / 0.20, 2.0)), dust = fbm3(d * 5.0);
    vec3 c = stars(d, 0.0125, 0.42 + 0.40 * band, 0.34, px, 1.0) + stars(d, 0.029, 0.40, 0.95, px, 2.0) + stars(d, 0.085, 0.34, 2.6, px, 3.0);
    c += band * vec3(0.0065, 0.0080, 0.0125) * smoothstep(0.32, 0.72, dust) * 1.8;
    return c * smoothstep(0.0, 0.16, d.z);                                    // the haze over the horizon hides them
}

// ---- lightning
float struck(float age){                                 // one strike is three, down the same way, and an afterglow. The film's own light does the same
    if (age < 0.0) return 0.0;
    float a = exp(-age / 0.05) + 0.75 * step(0.085, age) * exp(-max(age - 0.085, 0.0) / 0.055) + 0.60 * step(0.205, age) * exp(-max(age - 0.205, 0.0) / 0.09);
    return a + 0.05 * exp(-age / 0.28);
}
// How far a point is from a broken line that falls from `top` to `foot`, and how much of it lies there. x: beside the line's place.
float course(float h, float n, float wild){ return wild * (0.50 * wander(h * 9.0, n) + 0.26 * wander(h * 23.0, n + 1.0) + 0.13 * wander(h * 57.0, n + 2.0) + 0.06 * wander(h * 131.0, n + 3.0)); }
float line(vec2 p, float n, float wild, float lean, float top, float foot, float px, float wide){
    float e = 0.0008, x = p.x - lean * (top - p.y) - course(p.y, n, wild) + course(top, n, wild), k = (course(p.y + e, n, wild) - course(p.y - e, n, wild)) / (2.0 * e) - lean;
    float off = abs(x) / sqrt(1.0 + k * k), w = max(wide, px * 0.7);
    float ends = smoothstep(top + 0.002, top - 0.006, p.y) * smoothstep(foot - 0.002, foot + 0.010, p.y);
    return ends * (wide / w) * (exp(-off * off / (w * w)) + 0.075 * exp(-off / (w * 7.0)) + 0.016 * exp(-off / (w * 34.0)));
}
vec3 bolt(vec4 b, vec3 d, float px, float cloud){
    float n = floor(b.y * 977.0) + floor(b.z * 313.0), s = struck(b.x) * b.w;
    if (b.x < 0.0 || s < 0.002) return vec3(0.0);
    float az = atan(d.y, d.x) - b.y; az -= TAU * round(az / TAU);
    float el = asin(clamp(d.z, -1.0, 1.0));
    vec2 p = vec2(az * cos(el), el);
    float down = 1.0 - smoothstep(0.0, 0.028, b.x);      // it comes down within a frame
    float foot = mix(-0.06, b.z * 0.75, down), main = line(p, n, 0.115, 0.10 * (h1(n + 9.0) - 0.5), b.z, foot, px, 0.00085);
    float arms = 0.0;
    for (int i = 0; i < 7; i++){                         // arms leave it on the way down and end in the air
        float m = n + 11.0 * float(i + 1), h = b.z * (0.90 - 0.115 * float(i) - 0.05 * h1(m)), side = h1(m + 1.0) < 0.5 ? -1.0 : 1.0, lean = side * (0.55 + 0.9 * h1(m + 2.0));
        float x = 0.10 * (h1(n + 9.0) - 0.5) * (b.z - h) + course(h, n, 0.115) - course(b.z, n, 0.115);
        arms += (0.30 + 0.35 * h1(m + 4.0)) * line(p - vec2(x, 0.0), m, 0.075, lean, h, h - b.z * (0.16 + 0.24 * h1(m + 3.0)), px, 0.00050) * step(foot, h);
    }
    vec3 c = s * (main * vec3(7.6, 8.4, 10.5) + arms * exp(-b.x * 9.0) * vec3(4.6, 5.4, 8.0));
    float far = length((p - vec2(0.0, b.z * 0.8)) * vec2(0.8, 1.25)), low = length((p - vec2(0.0, 0.0)) * vec2(0.55, 1.6));   // the clouds it comes from, and the air behind the hills
    c += s * vec3(0.50, 0.60, 0.88) * (cloud * (2.6 * exp(-far * far * 16.0) + 0.7 * exp(-far * 2.4)) + 0.085 * exp(-low * low * 26.0) + 0.030 * exp(-far * 3.2));
    return c;
}

// Without a film: a thin moon goes over the sky once in the song, from its left edge to its right. A film has its own way to show that.
vec3 moon(vec2 uv, inout vec3 behind){
    float t = progress(), wide = u_res.x / u_res.y, px = 1.0 / u_res.y, r = 0.021;
    vec2 q = vec2((uv.x - mix(0.05, 0.95, t)) * wide, uv.y - 0.44 - 0.36 * sin(PI * t));
    float off = length(q), disc = smoothstep(r + px, r - px, off);
    vec2 lit = vec2(0.0, 0.0125); lit = mat2(cos(1.9), sin(1.9), -sin(1.9), cos(1.9)) * lit;    // the sun is under the right edge
    float shade = smoothstep(r - px, r + px * 2.5, length(q + lit));
    behind *= 1.0 - disc;
    return disc * (vec3(0.016, 0.020, 0.030) + vec3(1.05, 1.0, 0.90) * shade) + vec3(0.040, 0.048, 0.064) * exp(-max(off - r, 0.0) * 30.0) * (1.0 - disc) * (0.6 + 0.4 * u_mid);
}

vec4 scene(vec2 p, vec2 uv){                             // alpha 0: the cover's disc does not show
    ivec2 at = ivec2(gl_FragCoord.xy); at.y = int(u_res.y) - 1 - at.y;
    vec3 film = u_has_footage > 0.5 ? undeveloped(texelFetch(u_footage, at, 0).rgb) : vec3(0.004, 0.008, 0.018) * (1.4 - uv.y);
    bool alone = u_has_footage < 0.5;
    if (!alone && u_has_sky < 0.5) return vec4(film, 0.0);
    float open = alone ? 1.0 : texelFetch(u_sky, at, 0).g;
    if (open < 0.004) return vec4(film, 0.0);
    vec4 view = alone ? vec4(1.2, 0.42, 0.72, 1.0) : u_view;
    vec2 q = (uv * 2.0 - 1.0) * view.z * vec2(1.0, u_res.y / u_res.x);
    float cy = cos(view.x), sy = sin(view.x), cp = cos(view.y), sp = sin(view.y);
    vec3 d = normalize(vec3(cp * cy, cp * sy, sp) + q.x * vec3(-sy, cy, 0.0) + q.y * vec3(-sp * cy, -sp * sy, cp));
    float px = 2.0 * view.z / u_res.x;
    vec3 c = vec3(0.0);
    if (view.w > 0.0) c += view.w * night(d, px);
    float cloud = dot(max(film, 0.0), vec3(0.3, 0.5, 0.2));
    if (!alone) for (int i = 0; i < 4; i++) c += bolt(u_bolts[i], d, px, cloud);
    if (alone){ vec3 m = moon(uv, c); c += m; }
    return vec4(film + c * open, 0.0);
}
