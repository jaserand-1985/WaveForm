// common.glsl -- prepended to every scene, right after "#version 330 core".
//
// A scene file defines exactly one function:
//
//     vec4 scene(vec2 p, vec2 uv)
//
//   p  : centred, aspect-correct. y in [-1, 1] (up), x in [-16/9, 16/9] at 16:9.
//   uv : 0..1 across the frame, origin bottom-left.
//   returns LINEAR HDR rgb. Values above 1 are welcome, they feed bloom. Alpha is "disc
//   visibility": 1 = the album cover and ring layer show here, 0 = this pixel of the world stands
//   in front of them (docs/ART_DIRECTION.md section 3). Feedback scenes keep state in alpha
//   instead; for them visibility is always 1.
//
// Tone mapping, bloom, vignette, grain, fades and the title overlay are NOT a scene's job.

uniform vec2  u_res;
uniform float u_time;      // seconds since song start (sub-frame accurate under motion blur)
uniform float u_dt;        // seconds per frame
uniform float u_dur;       // song length in seconds
uniform float u_flow;      // "musical time": advances 0.4x..1.6x real time with intensity. Use for travel.
uniform float u_seed;      // 0..1, constant for one render. Use it to vary structure between songs.

uniform float u_bass, u_mid, u_high;   // smooth band envelopes, 0..1
uniform float u_level;                 // overall loudness, 0..1, fast
uniform float u_loud;                  // how loud it SOUNDS now against the song's average: 1 at the average, 0.5 six dB under, 1.4 three
                                       // over (A-weighted, 0.3 s; analyze._loudness). For things that should be as big as the music is loud.
uniform float u_energy;                // section intensity, 0..1, slow (~1 s)
uniform float u_kick, u_hit;           // impulses. u_kick: every drum hit, kick or snare (the engine builds it from the hits,
                                       // gl.hits_at): jumps to 1 on a hard hit, decays in 0.18 s; swells and lingers in a calm
                                       // song. u_hit: a high onset, decay 0.12 s
uniform float u_kick_acc, u_hit_acc;   // eased onset counters, only ever grow: stepped-but-smooth motion
uniform float u_kick_push;             // how far the kicks have pushed a flying camera: the badge's swell added up (gl.kick_push)
uniform float u_drop;                  // 1 inside a drop section (in 0.06 s, out 1.2 s)
uniform float u_build;                 // 0 -> 1 (t^2) over up to 8 s before a drop, snaps back to 0 on impact
uniform float u_impact;                // 1 on the first frame of a drop, exp decay 0.5 s
uniform float u_big;                   // how big the moment is, 0..1 (gl.hit_gain): ~0.04 quiet, ~0.25 loud groove, 1 in a drop of an
                                       // intense song. Multiply everything a KICK does by it (rings, pulses, flares): they are
                                       // welcome in a drop and "too much" everywhere else.

uniform vec3  u_pal[5];                // linear rgb. 0 background tint, 1 low, 2 primary, 3 secondary, 4 hot accent
#define HITS 8
uniform vec4  u_hits[HITS];            // the drum hits still in the air, newest first (gl.hits_at): x seconds since the hit, y how bright
                                       // its ring is (0..1: a hard hit in a big moment), z how soft it is drawn (0 crisp .. 1 a slow swell),
                                       // w its size (the drop's ring goes 1.8 times as far). In practice: one row per drop.
uniform float u_clock;                 // the look's own clock (meta "clock": gl.clock), which is u_flow when the look has none
#define CLOCK_AGO 33
uniform float u_clock_ago[CLOCK_AGO];  // how far that clock stood behind, now and every 2/15 s back through the spectrum's 4.27 s:
                                       // use clock_age()
uniform float u_soft;                  // the song: 0 punchy .. 1 calm (gl.song_soft). A calm song's light swells, it does not snap.
uniform vec4 u_discharge[43];          // Voltage only: what the music does to its arcs, its sky and its notes, worked out a song ahead (stviz/voltage.py timeline)
uniform sampler2D u_spec;              // x: 30 Hz..16 kHz log, y: age, 0 = now .. 1 = 4.27 s ago
uniform sampler2D u_wave;              // x: 43 ms of waveform, r = left, g = right, -1..1
uniform sampler2D u_prev;              // feedback scenes only: this scene's previous frame
uniform sampler2D u_art;               // the album cover's centre square (sRGB); use disc_art()
uniform float     u_has_art;           // 0 when no art was supplied
uniform sampler3D u_noise;             // 64^3 random rgba, tiling
uniform sampler2D u_ring;              // worlds only: this frame's ring layer (rgb light, a cover); use ring_light()
uniform float u_cover_fit;             // the song's own: how much of the cover a look that spreads it behind shows, 0 it fills the
                                       // frame's width (as the looks were made) .. 1 the whole cover (cover.framing); cover_stage reads it
uniform float u_cover_light = 1.0;     // the song's own: the cover's brightness in a look that spreads it behind (meta "backdrop"),
                                       // 0..2; 1 as the looks were made and in every other look (cover.framing). art_soft applies it

uniform vec3  u_disc;                  // xy: disc centre in p units. z: its radius this frame (swells with bass and kick)
uniform float u_disc0;                 // its resting radius (meta "disc")
uniform float u_marked;                // 0..1, how much of the owner's logo is in the disc, or in the look's "eye" (disc_art() knows)
uniform int   u_badge_light;           // disc_light scenes: 0 off, 1 radial badge, 2 stacked meters
uniform vec4  u_fx;                    // ring layer only: shade, rays, dust, shock (meta "ring_fx")
uniform vec3  u_fx2;                   // ring layer only: rim, reach, (spare)

uniform vec2  u_jitter;                // sub-pixel offset of this sub-sample (engine)
uniform float u_weight;                // 1 / sub-samples (engine)

#define PI  3.14159265359
#define TAU 6.28318530718
#define sat(x) clamp(x, 0.0, 1.0)
#define C_BG  u_pal[0]
#define C_LOW u_pal[1]
#define C_MID u_pal[2]
#define C_HI  u_pal[3]
#define C_HOT u_pal[4]

mat2  rot(float a){ float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
float luma(vec3 c){ return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// ------------------------------------------------------------------------------------ hashing
// Integer based, no sin(): identical on every GPU and no banding at large coordinates.
// Inputs are floored, so pass cell ids / lattice points, not continuous coordinates.
uint  hashu(uint x){ x ^= x >> 16; x *= 0x7feb352dU; x ^= x >> 15; x *= 0x846ca68bU; x ^= x >> 16; return x; }
uint  hashu(ivec2 p){ return hashu(uint(p.x) ^ hashu(uint(p.y) + 0x9e3779b9U)); }
uint  hashu(ivec3 p){ return hashu(uint(p.x) ^ hashu(uint(p.y) ^ hashu(uint(p.z) + 0x9e3779b9U))); }
float u2f(uint h){ return float(h >> 8) * (1.0 / 16777216.0); }
float hash11(float p){ return u2f(hashu(uint(int(floor(p))) + 0x68bc21ebU)); }
float hash21(vec2 p){ return u2f(hashu(ivec2(floor(p)))); }
float hash31(vec3 p){ return u2f(hashu(ivec3(floor(p)))); }
vec2  hash22(vec2 p){ uint h = hashu(ivec2(floor(p))); return vec2(u2f(h), u2f(hashu(h))); }
vec3  hash23(vec2 p){ uint h = hashu(ivec2(floor(p))); uint g = hashu(h); return vec3(u2f(h), u2f(g), u2f(hashu(g))); }
vec3  hash33(vec3 p){ uint h = hashu(ivec3(floor(p))); uint g = hashu(h); return vec3(u2f(h), u2f(g), u2f(hashu(g))); }
// screen-space dither value for raymarch start offsets (changes per sub-sample, so it averages out)
float ign(vec2 px){ return fract(52.9829189 * fract(dot(px + 31.0 * u_jitter, vec2(0.06711056, 0.00583715)))); }

// -------------------------------------------------------------------------------------- noise
float vnoise(vec2 p){
    vec2 i = floor(p), f = p - i, u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1, 0)), u.x),
               mix(hash21(i + vec2(0, 1)), hash21(i + vec2(1, 1)), u.x), u.y);
}
// 3D value noise from the noise texture: ~8x cheaper than hashing, use it inside raymarch loops.
float tnoise(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return texture(u_noise, (i + f + 0.5) / 64.0).r;
}
float fbm(vec2 p){                     // 5 octaves, 0..1
    float a = 0.5, s = 0.0;
    for (int i = 0; i < 5; i++){ s += a * vnoise(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p + 11.7; a *= 0.5; }
    return s / 0.96875;
}
float fbm3(vec3 p){                    // 5 octaves, 0..1, texture based
    float a = 0.5, s = 0.0;
    for (int i = 0; i < 5; i++){ s += a * tnoise(p); p = p * 2.03 + vec3(17.1, 3.7, 9.3); a *= 0.5; }
    return s / 0.96875;
}
vec2 curl(vec2 p){                     // divergence-free 2D flow field
    const float e = 0.02;
    float a = fbm(p + vec2(0, e)) - fbm(p - vec2(0, e));
    float b = fbm(p + vec2(e, 0)) - fbm(p - vec2(e, 0));
    return vec2(a, -b) / (2.0 * e);
}

// ------------------------------------------------------------------------------------ palette
// Every colour a scene emits should come from here: that is what makes scene x palette work.
vec3 pal(float t){                     // 0 = background tint .. 1 = hot accent, clamped
    t = sat(t) * 4.0;
    int i = min(int(t), 3);
    return mix(u_pal[i], u_pal[i + 1], t - float(i));
}
vec3 palc(float t){                    // cyclic through the four colourful stops, never the dark one
    t = fract(t) * 4.0;
    int i = int(t);
    return mix(u_pal[1 + i], u_pal[1 + ((i + 1) & 3)], smoothstep(0.0, 1.0, t - float(i)));
}

// -------------------------------------------------------------------------------------- audio
// In a calm song (u_soft) both read the spectrum a little averaged, up to a tenth of a second and six
// bands: its shapes glide where an intense song's snap. "Visuals should match mood/energy."
float spec(float f){ return textureLod(u_spec, vec2(f * 0.992 + 0.004, 0.002), 2.5 * u_soft).r; }           // now
float specAt(float f, float age){ return textureLod(u_spec, vec2(f * 0.992 + 0.004, age * 0.996 + 0.002), 2.5 * u_soft).r; }
// The same, averaged over time and pitch (the history is mipmapped): lod 3 is about an eighth of a
// second and six bands, lod 4 a quarter of a second and twelve. For things that should heave, not
// twitch: a blanket of cloud, a swell.
float specSoft(float f, float age, float lod){ return textureLod(u_spec, vec2(f * 0.992 + 0.004, age * 0.996 + 0.002), lod).r; }
// Seconds ago (0 .. 4.27) that the look's clock stood `back` behind where it stands now: the moment something that
// travels on u_clock set out. Its sound is the spectrum's of that age (specSoft(f, clock_age(back) / 4.267, lod)),
// however the clock's pace has changed since, so what travels keeps the sound it left with.
float clock_age(float back){
    int lo = 0, hi = CLOCK_AGO - 1;
    for(int s = 0; s < 5; ++s){
        int mid = (lo + hi) / 2;
        if(u_clock_ago[mid] < back) lo = mid; else hi = mid;
    }
    float a = u_clock_ago[lo], b = u_clock_ago[hi];
    return (float(lo) + sat((back - a) / max(b - a, 1e-6))) * (2.0 / 15.0);
}
vec2  wave(float x){ return texture(u_wave, vec2(x, 0.5)).rg; }
vec3  art(vec2 q){ return pow(texture(u_art, vec2(q.x, 1.0 - q.y)).rgb, vec3(2.2)); }   // q 0..1, origin bottom-left

// -------------------------------------------------------------------------------------- disc
// The album cover sits in a disc at u_disc (the engine draws it after the grade). A world builds
// around it: it can light from it, reflect it, and stand in front of it (return alpha < 1).
float disc_sd(vec2 p){ return length(p - u_disc.xy) - u_disc.z; }     // signed distance to the disc edge, negative inside

// The cover as it sits in the disc (darker toward the rim, like the sprite), linear rgb, for
// reflections: disc_art(p) at a mirrored or rippled p. The caller masks to the disc (disc_sd < 0).
// Explicit LOD, so it is safe inside branches.
vec3 disc_art(vec2 p){
    vec2 q = (p - u_disc.xy) / max(u_disc.z, 1e-4);
    float lod = log2(max(float(textureSize(u_art, 0).x) / max(u_disc.z * u_res.y, 1.0), 1.0));
    vec3 c = pow(textureLod(u_art, vec2(0.5 + 0.5 * q.x, 0.5 - 0.5 * q.y), lod).rgb, vec3(2.2));
    if (u_marked > 0.0)                                                   // behind the logo it is out of focus and darker
        c = mix(c, 0.5 * pow(textureLod(u_art, vec2(0.5 + 0.5 * q.x, 0.5 - 0.5 * q.y), log2(float(textureSize(u_art, 0).x)) - 2.6).rgb, vec3(2.2)), u_marked);
    float t = sat((length(q) - 0.8) / 0.2);
    return c * (1.0 - 0.3 * t * t * (3.0 - 2.0 * t));
}

// The ring layer as it is drawn this frame (the spectrum's shape round the disc in whatever style the look has,
// its rim, the light behind it, the drop's ring), as light, at p: for a world that shows the ring a second time,
// mirrored in water or on a floor. ring_light(p) at a mirrored or rippled p, like disc_art. Black outside the
// frame and in a look without a ring layer. (The ring is drawn over the world afterwards, so a world could not
// see it: the owner missed "the circle waveform spikes in the reflection".)
vec3 ring_light(vec2 p){
    vec2 q = vec2(p.x * u_res.y / u_res.x, p.y) * 0.5 + 0.5;
    vec2 in_ = step(vec2(0.0), q) * step(q, vec2(1.0));
    return textureLod(u_ring, q, 0.0).rgb * in_.x * in_.y;
}

// The cover as light, for worlds that carry it in their picture instead of as a disc (meta
// "cover": "world": they return alpha 0 everywhere, so the engine's disc, ring and sprite never
// show). q: 0..1 across the cover, origin bottom-left; outside it the edge colours carry on.
// art_level: one mip level, bicubic in four bilinear taps, so a strong blur stays smooth and
// never shows the level's texels.
vec3 art_level(vec2 q, int L){
    vec2 sz = vec2(textureSize(u_art, L));
    vec2 st = vec2(q.x, 1.0 - q.y) * sz - 0.5, f = fract(st), i = st - f, f2 = f * f, f3 = f2 * f;
    vec2 w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0, w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0, w3 = f3 / 6.0;
    vec2 g0 = w0 + w1, g1 = 1.0 - g0;
    vec2 a = (i - 0.5 + w1 / g0) / sz, b = (i + 1.5 + w3 / g1) / sz;
    float l = float(L);
    vec3 c = g0.y * (g0.x * textureLod(u_art, a, l).rgb + g1.x * textureLod(u_art, vec2(b.x, a.y), l).rgb)
           + g1.y * (g0.x * textureLod(u_art, vec2(a.x, b.y), l).rgb + g1.x * textureLod(u_art, b, l).rgb);
    return pow(max(c, 0.0), vec3(2.2));
}
// The song's own brightness of the cover behind (u_cover_light): at 1 exactly the cover, as the looks were made.
vec3 art_light(vec3 c){ return u_cover_light == 1.0 ? c : c * u_cover_light; }
// art_soft: the cover at a chosen softness, at the song's own brightness (art_light). lod says how much detail is
// left: 1024 / 2^lod "pixels" across the cover, whatever the texture's own size (the pipeline enlarges every cover to
// 2560 px with firm edges, cover.enlarge). 0 = 1024 across, readable up to about 1.5, 4 = colours
// only; below 0 asks for more than 1024 and gets what the texture has.
vec3 art_soft(vec2 q, float lod){
    lod = max(lod - log2(1024.0 / float(textureSize(u_art, 0).x)), 0.0);
    vec3 sharp = pow(textureLod(u_art, vec2(q.x, 1.0 - q.y), lod).rgb, vec3(2.2));
    if (lod < 0.4) return art_light(sharp);
    int L = int(floor(lod));
    float k = lod - float(L);
    vec3 soft = k < 0.01 ? art_level(q, L) : mix(art_level(q, L), art_level(q, L + 1), k);
    return art_light(mix(sharp, soft, smoothstep(0.4, 1.4, lod)));
}
// The cover's average brightness (linear, of its average colour). Dark covers with a lit subject
// are about 0.02..0.10, pale or flat ones 0.2..0.5.
float art_mean(){ return luma(pow(textureLod(u_art, vec2(0.5), 20.0).rgb, vec3(2.2))); }
// Gain that brings the cover's average brightness to `target` (linear): a dark cover is lifted and
// a pale one held down, so a ghost of the cover is about as faint in every video. 0 without art.
float art_gain(float target){ return u_has_art * clamp(target / max(art_mean(), 0.02), 0.5, 4.0); }

// A ghost of the cover never gets brighter than `cap` (linear): a soft shoulder that keeps the
// colour. A white subject on a dark cover would otherwise outshine the world it hangs behind.
// The song's own brightness of the cover behind (u_cover_light, art_soft) moves the cap with it,
// so the capped cover is that much brighter or darker, its highlights too.
vec3 art_cap_at(vec3 c, float cap){
    float l = max(luma(c), 1e-4);
    return c * (cap * (1.0 - exp(-l / cap)) / l);
}
vec3 art_cap(vec3 c, float cap){      // two calls: at 1 the cap stays the caller's constant, and the looks their own to the bit
    return u_cover_light == 1.0 ? art_cap_at(c, cap) : art_cap_at(c, max(cap * u_cover_light, 1e-6));
}

// The cover behind a look, as the Default looks show theirs (the owner, 2026-12-11: "every visual needs the cover art
// in some way"): the cover's square across the frame's width at 0.95 (its middle band shows; with a song's own fit,
// u_cover_fit, more of it, up to the whole cover across the frame's height, dark at its sides), a little soft, its edges
// dissolving into the dark over a wide border; never at rest (a slow breath of size and a sway); as bright as the song
// is loud; held dim whatever the cover (art_gain, art_cap); darker in the pool the figure stands in, from r0 to r1 round
// the disc. level: its average brightness (linear): the Defaults' is about 0.022, a figure of fine lines wants less.
// soft: how soft it is shown (art_soft's lod, in a quiet passage 0.3 more): the Defaults' is about 1; fine lines read
// better over a softer one. Black without art. Add it to the stage, under everything else.
vec3 cover_stage(vec2 p, float level, float soft, float r0, float r1){
    float asp = u_res.x / u_res.y;
    float open = clamp(0.20 + 0.80 * u_energy + 0.30 * u_drop, 0.0, 1.0);
    float z = 0.95 * (1.0 + 0.010 * sin(u_time * 0.045 + TAU * u_seed) + 0.012 * u_energy + 0.004 * u_bass);
    vec2 sway = 0.008 * vec2(sin(u_time * 0.031 + 4.0 * u_seed), cos(u_time * 0.023 + 9.0 * u_seed));
    vec2 c = (p - sway) / z;                                     // the frame's edges at |c.x| = asp, |c.y| = 1
    float s = mix(asp, 1.0, u_cover_fit);                        // the cover's half side: the frame's half width .. its half height
    vec2 e = vec2(s, 1.0) - abs(c);                              // its sides dissolve where they are, as the frame's edges do
    float m = smoothstep(0.0, 0.52, e.x) * smoothstep(0.0, 0.44, e.y);
    m = m * m * (3.0 - 2.0 * m);
    float pool = smoothstep(r0, r1, length(p - u_disc.xy));
    // softer still near the figure, as if the figure were in focus and the cover behind it not: an edge in the cover
    // (an eclipse's moon, a horizon) never draws a hard line round the figure
    float near = 1.0 - smoothstep(r0, 1.3 * r1, length(p - u_disc.xy));
    float lod = soft + 0.3 * (1.0 - open) + 3.0 * near;
    vec3 bg = art_cap(art_soft(c / (2.0 * s) + 0.5, lod) * art_gain(level), 5.5 * level);
    bg = mix(vec3(luma(bg)), bg, 0.85);                          // a touch of its colour given up: it is the backdrop
    bg = mix(bg, luma(bg) * u_pal[3] / max(luma(u_pal[3]), 0.02), 0.25);   // and pulled a quarter toward the look's colours, as the Defaults' is (a white corona goes pale, not grey)
    bg *= (0.60 + 0.60 * open) * (1.0 + 0.22 * u_drop) * (1.0 + 0.06 * u_kick * u_big) * (1.0 - 0.25 * u_build) * m;   // a drop lights the world too
    bg *= mix(1.0, 0.55, smoothstep(0.70, 2.0, length(p * vec2(0.78, 1.0))));   // the corners fall away a little more
    bg *= mix(0.40, 1.0, pool);                                                    // the pool the figure stands in
    return bg;
}

// -------------------------------------------------------------------------------------- shape
float glow(float d, float r){ return r * r / (d * d + r * r); }       // soft falloff, 1 at d = 0
float smin(float a, float b, float k){ float h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
float sdBox(vec3 p, vec3 b){ vec3 q = abs(p) - b; return length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0); }
float sdSeg(vec2 p, vec2 a, vec2 b){ vec2 pa = p - a, ba = b - a; return length(pa - ba * sat(dot(pa, ba) / dot(ba, ba))); }

// camera ray: eye ro looking at ta, roll in radians, focal ~1.2 (wide) .. 2.5 (tele)
vec3 ray(vec2 p, vec3 ro, vec3 ta, float roll, float focal){
    vec3 f = normalize(ta - ro);
    vec3 r = normalize(cross(vec3(sin(roll), cos(roll), 0.0), f));
    return normalize(p.x * r + p.y * cross(f, r) + focal * f);
}

// One layer of stars on a plane. scale = cells per unit of p. Returns HDR brightness.
// Sized in p units (not pixels) so the look is the same at every resolution.
float stars(vec2 p, float scale){
    p *= scale;
    vec2 i = floor(p), f = p - i;
    vec3 h = hash23(i);
    float m = (h.z - 0.6) / 0.4;                                     // 40% of the cells hold a star
    if (m <= 0.0) return 0.0;
    float d = length(f - (0.2 + 0.6 * h.xy));
    float mag = m * m; mag *= mag;                                   // few bright, many faint
    float r = 0.0018 * scale * (0.6 + 1.4 * mag);
    float tw = 0.7 + 0.3 * sin(u_time * (1.0 + 3.0 * h.x) + TAU * h.y);
    return (0.04 + 3.0 * mag) * tw * exp(-d * d / (r * r));
}

// ----------------------------------------------------------------------------- the song's clock
// How far the song is: 0 at its first frame .. 1 at its last. Every world shows it with one small
// thing of its own that makes one journey per song (docs/ART_DIRECTION.md section 4b). There is
// no shared marker on purpose: each world draws its own, in its own material, small and quiet.
float progress(){ return sat(u_time / max(u_dur, 1.0)); }

// The light of the drum hits' rings at x, where x runs from 0, where a ring is born, to 1, where it
// dies. One ring per hit, kick or snare (gl.hits_at): a crisp hit is a soft band of light (never
// a drawn line: those were "distracting") that covers the way in a third of a second; a soft one
// (a hit without punch, any hit of a calm song) is a broad swell that takes over a second and is
// dimmer for being wider. Its brightness is the hit's ring weight, and only one hit per drop has
// one: the kick the drop starts on (gl.hit_table). "We should only have one big kick ring per
// drop." Every other hit shows as brightness, through u_kick ("the normal and softer kicks can
// manifest as just background brightness changes ... so kick rings aren't distracting").
// The hit that opens a drop has the drop's ring: the same ring, bigger (h.w), not a second one.
// Everything that answers a hit with something that travels is drawn with this (the ring layer,
// the flower's petals, the limb of the world in orbit, the ridge lines, the skyline's water), so
// each hit has one ring everywhere and none is lost when two hits come close together. (A ring
// driven by the one kick impulse lost them; rings read from the spectrum's rising edges drew
// several for one hit.)
float hit_rings(float x){
    float s = 0.0;
    for (int i = 0; i < HITS; i++){
        vec4 h = u_hits[i];
        float a = h.x / (mix(0.36, 1.20, h.z) * h.w);
        if (a >= 1.0) continue;
        float q = (x - a * h.w) / (mix(0.050, 0.17, h.z) * (0.6 + 1.5 * a) * h.w);   // it widens as it goes; the drop's ring goes past x = 1
        s += h.y * exp(-q * q) * pow(1.0 - a, 1.2) * smoothstep(0.0, 0.05 + 0.20 * h.z, a) * mix(1.0, 0.6, h.z);
    }
    return s;
}

// --------------------------------------------------------------------------------- ring layer
// The circle_*.glsl ring styles are drawn OVER the world: rgb is light added, alpha is how much
// of the world they hide (premultiplied); the engine multiplies both by the world's visibility.
// They draw around u_disc. Every radial size scales with the disc (ring_k: 1 at the classic
// radius 0.36), ring lengths also with ring_fx "reach" (ring_len). The album cover is laid into
// the disc after the grade (cover.sprite), so the disc is left opaque black here.
float ring_k(){ return u_disc0 / 0.36; }
float ring_len(){ return ring_k() * u_fx2.y; }
float circle_line(float r, float r0, float w){ return smoothstep(w, 0.0, abs(r - r0)); }

// Dust motes in log-polar cells, so they keep their shape as they fly outward. p: relative to the disc centre.
vec3 circle_dust(vec2 p, float R){
    vec3 acc = vec3(0.0);
    float rr = max(length(p), 1e-3), an = atan(p.y, p.x);
    for (int L = 0; L < 3; L++){
        float fl = float(L), na = 10.0 + 6.0 * fl, nr = 2.0 + 0.8 * fl;      // na even: no seam at +-PI
        vec2 g = vec2(an / TAU * na, log(rr) * nr - u_flow * (0.07 + 0.04 * fl));
        vec2 id = floor(g), fr = g - id - 0.5;
        vec3 h = hash23(id + 53.0 * fl + floor(u_seed * 1000.0));
        if (h.z < 0.45) continue;                                            // half the cells are empty
        vec2 dv = (fr - (h.xy - 0.5) * 0.6) * vec2(TAU * rr / na, rr / nr);  // cell units -> p units
        float size = (0.0015 + 0.006 * h.x * h.x) * (0.4 * ring_k() + rr);
        float tw = 0.5 + 0.5 * sin(u_time * (1.0 + 4.0 * h.x) + TAU * h.y);
        acc += mix(C_HI, C_HOT, h.y) * exp(-dot(dv, dv) / (size * size)) * (0.3 + 2.0 * h.x * h.x) * mix(1.0, tw, 0.6);
    }
    return acc * smoothstep(R * 1.05, R * 1.9, rr);
}

// What every ring style shares, each scaled by the world's ring_fx: light spilling from behind
// the disc (rays), rim lines (rim), a shock ring per kick and a big one on the drop (shock),
// dust (dust), a shade behind the ring so it reads over any world (shade), and the opaque disc.
// col / cov: the style's own spectrum shape and its coverage. q: p relative to the disc centre.
vec4 circle_finish(vec3 col, float cov, vec2 q, float R){
    float r = length(q), px = 2.0 / u_res.y, k = ring_k();
    vec2 dir = q / max(r, 1e-3);
    float rays = fbm(dir * 2.5 + 9.0 * u_seed + 0.05 * u_flow) * fbm(dir * 7.0 - 0.08 * u_flow);
    col += C_MID * rays * exp(-2.4 * max(r - R, 0.0) / k) * (0.25 + 0.9 * u_mid + 0.8 * u_drop) * 0.5 * u_fx.y;
    col += C_HI * circle_line(r, R + 0.017 * k, 0.002 + px) * 1.2 * u_fx2.x;
    // The drop's ring: the kick a drop starts on sends one big, soft, bright ring of light outward
    // (hit_rings). No other hit has a ring: every other one is a breath of the glow round the
    // disc, which stays where it is and so does not pull the eye.
    col += mix(C_HI, C_HOT, 0.6) * hit_rings((r - R - 0.05 * k) / (1.25 * k)) * 1.15 * u_fx.w;
    col += mix(C_MID, C_HI, 0.5) * exp(-max(r - R, 0.0) / (0.42 * k)) * u_kick * (0.10 + 0.30 * u_big) * min(2.0 * u_fx.w, 1.0);
    col += circle_dust(q, R) * (0.5 + 0.7 * u_energy + 0.5 * u_high) * u_fx.z;
    float disc = smoothstep(px, -px, r - R);
    col *= 1.0 - disc;                                                  // nothing glows from under the cover
    col += mix(C_MID, C_HOT, u_kick * u_big) * circle_line(r, R, 0.003 + px) * (1.2 + 1.5 * u_kick * u_big) * u_fx2.x;   // lit rim
    float shade = sat(u_fx.x) * smoothstep(R * 2.1, R * 1.05, r);
    return vec4(col, max(max(cov, shade), disc));
}

// ---------------------------------------------------------------- the badge's own equalizer
// For the Default looks' badge with an equalizer printed above and below its wordmark (cover._stacked_bars: the
// StaticTrapeze badge), when the song's own colours have it play the music (the Colors sheet; off unless chosen):
// u_badge_light is 2 and a scene with "disc_light" or "disc_meter" returns meter(q, gain) as the pixels under the
// disc (docs/SCENES.md, "Lighting a badge"). Glasswing (default_v4) passes its own radial light as the gain; the
// other Default looks pass 1, the badge as printed.
float meterSq(float x){ return x * x; }
float meterBell(float x){ return exp(-x * x); }

// The badge's own equalizer: 27 columns of LEDs above the wordmark and
// their reflection below it, bass in the middle. Dimensions are in the
// badge's space (its radius is 1); the row pitch is the printed one.
// tests/acceptance.py (5b) measures the fill with these numbers.
const float M_PITCH = 0.0615, M_STEP = 0.0302, M_ROWS = 18.0, M_COLS = 13.0;
const vec2  M_RAIL = vec2(0.127, 0.165);       // where the bars stand: above the wordmark, below it
const float M_FIRST = 0.006;                   // the first row's distance from its rail
const float M_RING = 0.89;                     // how near the badge's own ring a bar may come
const vec2  M_LED = vec2(0.350, 0.400);        // half a LED, in cells
const vec2  M_SPILL = vec2(0.0075, 0.16);      // a lit bar's glow on the plate: reach, strength
const float M_OFF = 0.05;                      // an unlit LED's own faint face

// The rows of a column that fit under the ring, counted in the reflection
// (it starts lower), so both banks are the same and stay a mirror.
float meterRoom(float col){
    float xo = (col + M_LED.x) * M_PITCH;
    return min(M_ROWS, floor((sqrt(M_RING * M_RING - xo * xo) - M_RAIL.y - M_FIRST) / M_STEP));
}

// How many rows of a column are lit, and how far the top one has come on.
// One value for the whole column: every pixel of a column asks for the same
// band at the same moment, so no part of it can show a neighbour's level.
// The spectrum already rises at once and falls over 0.14 s (analyze.py).
float meterHeight(float col, float lower){
    float f = 0.085 + 0.803 * col / M_COLS;
    float lag = 0.017 * lower + 0.004 * col * M_PITCH;
    float live = specSoft(f, lag, 1.62 + u_soft);
    float trail = specSoft(f, lag + 0.026, 2.31 + u_soft);
    float level = sat((mix(live, trail, 0.30) - 0.18) / 0.79);
    // Every column has the same scale: a bar's height is its band's level,
    // whatever the print showed there. The outer columns, which would reach
    // the ring first, start on that scale and ease into the rows they have:
    // always rising with the level, full at full level, never past their room.
    float room = meterRoom(col);
    return room * (1.0 - pow(1.0 - pow(level, 1.75), M_ROWS / room));
}

// The red channel retains the original badge. Green and blue add light
// in the badge's two ink colours. The backplate covers the old print even
// with every LED off, without changing the wordmark or the outer artwork.
vec3 meter(vec2 q, float gain){
    float lower = step(q.y, 0.0);
    float x = abs(q.x), y = abs(q.y);
    float rail = mix(M_RAIL.x, M_RAIL.y, lower);
    float h = y - rail;
    float plate = smoothstep(0.0, 0.012, h);
    // The wordmark descends into its reflection. Keep this stroke in front.
    if(lower > 0.5){
        float stem = max(0.279 - 0.31 * h - q.x, q.x - 0.343 + 1.06 * h);
        plate *= smoothstep(0.0, 0.009, stem);
    }
    float surround = 1.0 - smoothstep(0.81, 0.966, x);
    float mist = fbm3(vec3(q * 11.0, 1.1 + 0.09 * u_flow));
    float printEdge = 0.244 + 0.39 * (1.0 - smoothstep(0.0, 0.78, x)) + 0.12 * lower;
    float old = 1.0 - smoothstep(printEdge, printEdge + 0.08 + 0.15 * mist, y);
    // Keep contrast even when a tall column crosses a bright patch of art.
    float shade = (1.0 - smoothstep(0.68, 0.87, x)) * (1.0 - smoothstep(0.65, 0.79, y));
    float base = mix(0.94, gain, smoothstep(0.0, 0.035, h));
    base *= (1.0 - plate * old * surround) * (1.0 - plate * shade * (0.15 + 0.25 * u_energy));
    // The two rails' own glow, in the air in front of the grid. It lies over
    // lit and unlit LEDs alike, whatever the columns do, so that a lit LED is
    // the brighter of the two in every row, the one on the rail included.
    float air = 0.016 + 0.16 * meterSq(meterSq(mist)) + 0.22 * meterBell(h / 0.020) + 0.052 * meterBell(h / 0.109);
    float tint = smoothstep(-0.6, 0.6, q.x);
    vec2 backing = vec2(1.0 - tint, tint) * (air * plate * surround * old);

    // Both banks share one regular grid. A pixel belongs to one column and
    // one row of it; the cell's rectangle is antialiased, never the level.
    float col = floor(x / M_PITCH + 0.5);
    float pos = (h - M_FIRST) / M_STEP;
    float row = floor(pos);
    if(col > M_COLS + 1.0 || pos < -1.0 || pos >= M_ROWS + 1.0) return vec3(base, backing);
    vec2 cell = vec2(x / M_PITCH - col, fract(pos) - 0.5);
    bool mine = col <= M_COLS;
    float height = mine ? meterHeight(col, lower) : 0.0;
    float hue = smoothstep(-0.32, 0.56, sign(q.x) * col * M_PITCH + 0.20 * lower);
    hue = mix(hue, 0.85, 0.42 * (1.0 - smoothstep(0.0, 5.0, row)));
    vec2 color = vec2(1.0 - hue, hue);
    float dim = mix(1.0, 0.50 + 0.43 * smoothstep(0.0, 5.0, row), lower);

    // A little light spills from a lit bar onto the plate beside and above
    // it, from this column and the nearer neighbour. It falls to nothing
    // within the gap, so a dark column between two bright ones stays dark.
    float next = col + (cell.x >= 0.0 ? 1.0 : -1.0);
    float beside = next <= M_COLS ? meterHeight(next, lower) : 0.0;
    vec2 away = vec2(max(0.0, abs(cell.x) - M_LED.x) * M_PITCH, max(0.0, max(pos - height, -pos)) * M_STEP);
    vec2 awayNext = vec2((1.0 - abs(cell.x) - M_LED.x) * M_PITCH, max(0.0, max(pos - beside, -pos)) * M_STEP);
    float spill = smoothstep(0.0, 1.0, height) * meterBell(length(away) / M_SPILL.x)
                + smoothstep(0.0, 1.0, beside) * meterBell(length(awayNext) / M_SPILL.x);
    vec2 glow = color * (M_SPILL.y * dim * spill * plate * surround);
    if(!mine || row < 0.0 || row >= M_ROWS) return vec3(base, backing + glow);

    // Rows under the level are lit, rows over it are dark, and the one
    // the level stands in comes on as a whole, so a bar grows smoothly.
    float fill = smoothstep(0.0, 1.0, height - row);
    float px = 2.0 / (u_res.y * u_disc.z);
    vec2 edge = (M_LED - abs(cell)) * vec2(M_PITCH, M_STEP);
    vec2 coverage = sat(edge / px + 0.5);
    // In a small picture a row is a pixel or two. Draw the column whole
    // there, at the rows' average, in place of rows the pixels cannot hold.
    float rowsShow = 1.0 - smoothstep(0.15, 0.40, px / M_STEP);
    coverage.y = mix(2.0 * M_LED.y, coverage.y, rowsShow);
    float face = coverage.x * coverage.y * plate;
    float led = face * fill;
    float top = meterBell((height - row - 1.0) * 0.88);
    float brightness = (0.58 + 0.48 * smoothstep(0.0, 7.5, row) + 0.27 * top) * dim;
    // The bevel and highlight belong to the face, inside the same fill mask.
    float sheen = 0.84 + 0.14 * meterBell(cell.x * 3.0) + 0.16 * mix(0.35, meterBell((cell.y - 0.25) * 5.0), rowsShow);
    float surface = tnoise(vec3(q * 72.0, 2.1));
    brightness *= sheen + 0.13 * (surface - 0.5);
    // A cell that is off is still there: dark glass, in every row a bar can reach.
    float off = M_OFF * face * (1.0 - fill) * step(row, meterRoom(col) - 0.5) * (sheen + 0.13 * (surface - 0.5));
    float shadow = 0.65 * meterBell(cell.x * 2.0) * (1.0 - smoothstep(-1.0, 0.75, pos - height));
    return vec3(base * (1.0 - led) * (1.0 - shadow * plate),
                backing + mix(glow, color * brightness, led) + color * off);
}
