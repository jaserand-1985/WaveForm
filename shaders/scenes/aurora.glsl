/* meta
{"title": "Aurora", "family": "nature", "roles": ["main"], "energy": 1, "mood": [0.22, 0.50], "demo_palette": "aurora",
 "affinity": ["aurora"],
 "cover": "world", "disc": [0.0, 0.36, 0.24], "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0},
 "post": {"bloom": 0.85, "threshold": 0.8}}
*/
// aurora -- pillars of light over a mountain lake. The aurora is the equalizer: a row of tall
// vertical pillars, one per band, bass in the middle. A pillar flashes when its band sounds and
// stands taller the louder it is. The album cover is not a disc here: it is in the night sky
// behind the aurora, faint and out of focus, plainest while the song is quiet and the curtains are
// low. The lake mirrors all of it. The song's clock is a crescent moon crossing the sky.
//
// The owner, after a full song of it: "Lights need to be slower since aurora is slow (maybe slow it down 50%?).
// Needs more lighting detail and remove hard edges in the middle, way more detail in the landscape and landscape
// objects. And very slightly more transparent cover art, maybe 15% more." So:
//   slower   every motion of the light runs at half the speed it had, and a pillar no longer flashes with its
//            band: it swells over a tenth of a second and sinks over half a second.
//   detail   three sizes of rays in every curtain, each pillar a shade of its own, a fringe of the hot colour
//            under the hem, a wide soft glow round every sheet, and the light now falls on the land.
//   no hard edges   a curtain's hem was a bright line with nothing under it, and several of them crossed the
//            middle of the frame: now the light fades out below the hem. The cover in the sky is softer too
//            (its own shapes drew lines up there) and 15% fainter.
//   landscape   the mountains have snow, rock ribs, a lit crest and haze at their feet; a forest stands along
//            the far shore, with a cabin whose window is lit; the pines in the corners have ragged tiers and a
//            lit edge; boulders lie on the near shore; mist drifts over the water.

const float Y0 = -0.30;                       // far shore, p units
#define PX (2.0 / u_res.y)

// A band's level as aurora light has it: read averaged over a tenth of a second, so it swells instead of
// snapping on, and with a memory twice as long as a flash's: down over half a second.
float held(float f, float age){
    float a = specSoft(f, age, 2.6);
    a = max(a, 0.82 * specSoft(f, age + 0.028, 2.6));
    a = max(a, 0.58 * specSoft(f, age + 0.060, 2.6));
    return max(a, 0.32 * specSoft(f, age + 0.100, 2.6));
}

// Ground line of curtain k: slow sines plus a noise wobble, as a fraction of its distance.
float meander(float x, float k, float t){
    return 0.20 * sin(0.50 * x + 2.1 * k + 0.30 * t) + 0.11 * sin(1.35 * x - 1.3 * k - 0.22 * t)
         + 0.28 * (tnoise(vec3(0.45 * x, 4.0 * k, 0.25 * t)) - 0.5);
}

// The curtains are real sheets, not a 2D trick: thin vertical walls standing on meandering
// ground lines at four distances. The view ray is sampled at a stack of altitudes and each sheet
// is splatted where the ray pierces it. That gives true perspective for free: a sharp wavy hem,
// folds that glow where a sheet is seen edge-on, far curtains packed low over the horizon.
// Along each sheet stand soft pillars, one per band (bass in the middle of the frame): the
// louder the band, the higher its light shoots up, and it flashes when the band is struck.
const float PW = 0.26;                        // pillar spacing along a sheet
const float XM = 3.4;                         // a sheet's coordinate at the frame edge

vec3 curtains(vec3 rd, float dither, int steps){
    if (rd.y < 0.015) return vec3(0.0);
    float t = 0.03 * u_flow + 40.0 * u_seed;                     // half the speed it had: aurora is slow
    float gx = rd.x / rd.y, gz = rd.z / rd.y;                    // ground covered per unit of altitude
    float ratio = mix(1.5, 1.75, hash11(u_seed * 613.0));        // seed: how far apart the curtains stand
    float quiet = 1.0 - smoothstep(0.15, 0.6, u_energy);
    vec3 acc = vec3(0.0);
    for (int i = 0; i < steps; i++){
        float s = mix(-0.22, 1.0, (float(i) + dither) / float(steps));
        float hn = s * abs(s), dhn = 2.44 * max(abs(s), 0.04) / float(steps);   // height above the hem, from a little under it (-0.05) to 1, sampled densest at the hem
        float low = smoothstep(-0.05, 0.035, hn);                // the light fades out below the hem: no line there
        float h = 1.0 + 2.0 * hn, x = gx * h, z = gz * h;
        float dzs = 2.0 * gz * dhn;                              // how far apart the samples land along z
        for (int k = 0; k < 4; k++){
            float fk = float(k), zk = 1.5 * pow(ratio, fk);
            float xa = 2.4 * x / zk;                             // position along the sheet, same apparent scale at every distance
            float dz = z - zk * (1.0 + 0.9 * meander(xa, fk + 10.0 * u_seed, t));
            float w = max(0.05 * zk, 0.8 * dzs);                 // never thinner than the sampling: no gaps, no sparkle
            if (abs(dz) > 3.0 * w) continue;                     // this sample is nowhere near sheet k
            float sheet = exp(-dz * dz / (w * w)) * dzs / (1.7725 * w);   // normalised: one pierce counts once however it is sampled
            sheet += 0.16 * exp(-dz * dz / (12.0 * w * w)) * dzs / (1.7725 * w);                 // and the air round it glows, wide and faint

            // the pillars round this place: the one it lies in and one either side. Two were not enough: the one to
            // the left was left out over the first half of each pillar's width, while its light there was still up to
            // half its brightest, so every pillar's glow ended in a hard vertical edge on its right (the owner: "hard
            // edges in the glow on the middle pillars", where the bass pillars are brightest)
            float c = xa / PW + 0.37 * fk, id = floor(c);
            float pil = 0.0, hot = 0.0, level = 0.0;
            for (int j = -1; j < 2; j++){
                float pid = id + float(j);
                vec3 hh = hash23(vec2(pid + 300.0, 31.0 + 7.0 * fk));
                float dx = (c - pid - 0.5 - 0.30 * (hh.x - 0.5)) / (0.26 + 0.22 * hh.z);      // soft, and no two the same width
                float g = exp(-dx * dx);
                float f = min(abs((pid + 0.5 - 0.37 * fk) * PW) / XM, 1.0) * 0.76 + 0.01;
                float now = specSoft(f, 0.012 * fk, 2.2), a = max(held(f, 0.012 * fk) - 0.18 * quiet * (0.5 + hh.y), 0.0);
                float on = 0.5 * max(now - specSoft(f, 0.012 * fk + 0.04, 2.2), 0.0);                 // a band coming up: a brightening, no longer a flash
                float top = (0.07 + 0.85 * pow(a, 0.85) * (0.75 + 0.5 * hh.y)) * (1.0 + 0.35 * u_drop);   // how high this pillar shoots
                float up = pow(max(1.0 - max(hn, 0.0) / top, 0.0), 1.5);
                pil += g * up * (0.25 + 1.3 * pow(a, 1.2) + 2.2 * on);
                hot += g * on;
                level += g * a;
            }
            float lit = mix(0.30, 1.0, smoothstep(0.34 - 0.25 * u_drop + 0.2 * u_build, 0.66, tnoise(vec3(0.33 * xa + 3.0 * fk, 5.0 * fk, 0.2 * t))));  // lit stretches, dimmer ones
            // rays in three sizes: broad folds, the streaks, and hair-fine striations that only show where the light is strong
            float rays = (0.40 + 1.3 * pow(tnoise(vec3(3.2 * xa, 7.0 * fk, 1.5 * t)), 2.5))
                       * (0.72 + 0.56 * tnoise(vec3(0.9 * xa + 2.0 * fk, 3.0 * hn, 0.6 * t)))
                       * (0.80 + 0.55 * pow(tnoise(vec3(11.0 * xa, 5.0 * fk + 2.0 * hn, 1.1 * t)), 2.0));
            float shim = 1.0 + 1.0 * u_high * (tnoise(vec3(13.0 * xa, 3.0 * fk, 0.65 * u_time)) - 0.5);    // shimmer on the highs
            float pulse = 0.82 + 0.36 * tnoise(vec3(0.16 * xa - 0.5 * t, 9.0 * fk, 0.35 * t));             // slow patches of brightness wander along the sheet
            float hn0 = max(hn, 0.0);
            float band = exp(-hn0 / 0.045) * low * (0.30 + 0.5 * level);                                   // the unbroken glow along the hem
            float hue = tnoise(vec3(0.21 * xa + 5.0 * fk, 1.7, 0.15 * t));                                 // each stretch of a sheet a shade of its own
            vec3 body = mix(mix(C_HI, C_LOW * 1.5, 0.5), mix(C_MID, C_HI, 0.5), 0.55 * hue) * 0.8;
            vec3 tint = mix(mix(mix(C_MID, C_HI, 0.35 * hue) * 0.9, C_HOT * 1.4, exp(-hn0 / 0.05) * sat(0.25 + 2.5 * hot)), body, smoothstep(0.18, 0.75, hn0));   // hem, body, crown
            tint += mix(C_HOT, C_HI, 0.3) * 0.55 * exp(-abs(hn + 0.012) / 0.016) * sat(0.3 + level);       // the fringe under the hem
            float wk = (k == 0 ? u_drop : 1.0) * exp(-0.14 * zk);                                           // the overhead sheet only comes with the drop
            acc += tint * (sheet * lit * rays * shim * pulse * (pil * low + band) * wk);
        }
    }
    // The curtains fill the sky, so their overall level follows the slow section energy.
    return acc * 1.45 * (0.45 + 0.35 * u_energy + 0.12 * u_drop) * (1.0 - 0.4 * u_build);
}

// A few shooting stars while the drop lasts.
float meteors(vec2 q){
    float acc = 0.0;
    for (int k = 0; k < 3; k++){
        float T = 0.9 * u_time + 0.37 * float(k), ph = fract(T);
        vec3 h = hash23(vec2(floor(T), 17.0 * float(k) + 3.0));
        vec2 dir = normalize(vec2(h.z < 0.5 ? -1.0 : 1.0, -0.38 - 0.3 * h.y));
        float life = sin(PI * ph);
        vec2 head = vec2(mix(-1.4, 1.4, h.x), mix(0.45, 0.95, h.y)) + dir * 0.9 * ph;
        float d = sdSeg(q, head - dir * 0.20 * life, head);
        acc += exp(-d * d / 4e-6) * sat(1.0 - length(q - head) / (0.20 * life + 1e-3)) * life;
    }
    return acc;
}

// Alpine profile: broad massifs with pointed summits.
float skyline(float x, float off){
    float r = 1.0 - abs(2.0 * vnoise(vec2(2.3 * x + 5.0, off + 9.0)) - 1.0);
    return fbm(vec2(x, off)) * (0.7 + 0.6 * r * r);
}

// A mountainside at q, under the crest `top`: rock with ribs running down it, snow in its gullies and on its upper
// slopes, the crest lit from behind by the aurora, haze at its foot. nearness: 0 the far range .. 1 the near one.
// light: how much aurora there is to light it; glowc: its colour.
vec3 rock(vec2 q, float top, float nearness, float light, vec3 glowc){
    float dpt = max(top - q.y, 0.0), x = q.x * mix(1.0, 1.6, nearness) + 31.0 * nearness + 50.0 * u_seed;
    float rib = 1.0 - abs(2.0 * vnoise(vec2(26.0 * x + 6.0 * vnoise(vec2(3.0 * x, 9.0 * dpt)), 7.0 * dpt)) - 1.0);   // ribs, bent a little as they run down
    float alt = smoothstep(Y0 + 0.03, Y0 + 0.30, top);                                 // snow lies on the higher summits
    float cap = (0.030 + 0.12 * fbm(vec2(9.0 * x, 1.7))) * (0.15 + 0.85 * alt);        // how far down from the crest it reaches here,
    float streak = fbm(vec2(38.0 * x, 10.0 * dpt + 2.0));                              // and its tongues running on down the gullies
    float snow = smoothstep(0.0, 0.022, cap * (0.50 + 1.0 * streak) - dpt) * (0.75 + 0.25 * rib);
    vec3 base = mix(C_BG * 0.22 + C_LOW * 0.03, C_BG * 0.035, nearness);               // the far range is pale with distance
    vec3 c = base * (0.88 + 0.20 * rib);
    c += glowc * snow * (0.030 + 0.085 * light) * mix(1.0, 0.45, nearness);            // snow takes the aurora's colour
    c += glowc * exp(-dpt / 0.010) * (0.05 + 0.16 * light) * mix(1.0, 0.5, nearness);  // the crest, lit from behind
    c += C_LOW * 0.05 * exp(-max(q.y - Y0, 0.0) / 0.05) * (1.0 - nearness);            // haze at the foot of the far range
    return c;
}

// The top of a row of small conifers along the far shore: one pointed tree per cell, no two the same height,
// some cells bare, on ground that rolls a little.
float treeline(float x, float dens, float hmax){
    float c = x * dens, i = floor(c), f = c - i;
    vec2 h = hash22(vec2(i, 77.0));
    return hmax * (0.30 + 0.70 * h.x) * pow(1.0 - abs(2.0 * f - 1.0), 0.85) * step(0.12, h.y) + 0.25 * hmax * vnoise(vec2(0.35 * c, 3.0));
}

const vec2  GC = vec2(0.0, 0.36);             // the middle of the cover in the sky
const float GS = 1.20;                        // its side
float g_cover;                                // its brightness this frame

// The cover as light in the sky: a soft patch of the picture, and the rest of the sky stays night.
// The patch's edge wanders like the edge of a cloud, so a cover with a flat bright background
// never draws a circle up there; such a pale cover is also kept softer and fainter.
// lod: the softness in the sky; the lake asks for more, so lettering on a cover is never readable upside down.
vec3 coverSky(vec2 q, float lod){
    vec2 g = (q - GC) / GS;
    float pale = smoothstep(0.14, 0.34, art_mean());
    float r = length(g) + 0.24 * (fbm(g * 2.3 + 9.0 * u_seed + vec2(0.01 * u_flow, 0.0)) - 0.5);
    vec3 c = art_soft(g + 0.5, lod + 1.8 * pale);
    // on a pale cover the pale part is paper, not subject: only its colour stays in the sky
    float mx = max(c.r, max(c.g, c.b)), ch = (mx - min(c.r, min(c.g, c.b))) / max(mx, 1e-3);
    c *= mix(1.0, smoothstep(0.12, 0.50, ch), pale);
    return art_cap(c * art_gain(0.075), 0.19 - 0.06 * pale) * smoothstep(0.62, 0.14, r) * g_cover;
}

// Everything above the waterline at q. xyz: colour. w: 1 where the sky shows, 0 where a mountain
// stands. The lake calls this with a mirrored q and starlight 0: a star smeared by ripples reads
// as a scratch.
vec4 world(vec2 q, float starlight, int steps, float dither, float lod){
    float el = sat((q.y - Y0) / 1.3);
    vec3 col = C_BG * mix(0.42, 0.10, sqrt(el)) + C_LOW * 0.035 * exp(-6.0 * el);
    vec3 cv = coverSky(q, lod) * smoothstep(0.0, 0.14, el);
    col += vec3(stars(q * rot(0.3) + 2.0, 10.0) + stars(q + 9.0, 23.0)) * smoothstep(0.02, 0.3, el) * 0.9 * starlight * (1.0 - sat(4.0 * luma(cv)));
    col += cv + C_LOW * 0.10 * exp(-2.6 * length(q - GC));                                    // the cover, and its light in the air
    // the song's clock: a thin crescent moon crosses the sky once, left to right, rising from
    // behind the mountains on one side and setting behind them on the other. The aurora plays in
    // front of it and the lake mirrors it.
    {
        float pr = progress();
        vec2 mq = (q - vec2(-1.46 * cos(PI * pr), 0.20 + 0.58 * sin(PI * pr))) / 0.030;
        float ml = length(mq);
        if (ml < 6.0){
            float lit = smoothstep(0.96, 1.04, length(mq - vec2(0.40, 0.34)));                // the dark of the moon covers all but a crescent
            col = mix(col, C_LOW * 0.05 + C_HI * 0.92 * lit, smoothstep(1.04, 0.96, ml));
            col += C_HI * glow(max(ml - 1.0, 0.0), 1.1) * 0.030;
        }
    }
    col += curtains(normalize(vec3(q.x, q.y - Y0, 1.25)), dither, steps);

    // The land: two ranges, the far one pale with distance. Peaks rise toward the frame edges so the cover stands
    // over a valley. The aurora lights them: their snow and their crests are as bright as it is.
    float so = 50.0 * u_seed, light = 0.40 + 0.45 * u_energy + 0.25 * u_drop;
    vec3 glowc = mix(C_MID, C_HI, 0.45);
    float edge = 0.25 + 0.95 * smoothstep(0.25, 1.6, abs(q.x));
    float far = Y0 + 0.04 + 0.44 * edge * pow(skyline(0.8 * q.x + so, 0.37 * so), 1.5);
    float ns = skyline(1.7 * q.x + so + 7.0, 0.61 * so);
    float near = Y0 - 0.01 + 0.40 * edge * ns * ns;
    float mf = smoothstep(PX, -PX, q.y - far), mn = smoothstep(PX, -PX, q.y - near);
    if (mf > 0.0) col = mix(col, rock(q, far, 0.0, light, glowc), mf);
    if (mn > 0.0) col = mix(col, rock(q, near, 1.0, light, glowc), mn);

    // the far shore: a forest in two rows, tips catching the light, and a cabin with one lit window
    float land = max(mf, mn);
    if (q.y < Y0 + 0.075){
        float f1 = Y0 + 0.013 + treeline(q.x + so, 46.0, 0.030), f2 = Y0 + 0.003 + treeline(1.31 * q.x + 3.0 + so, 33.0, 0.046);
        float t1 = smoothstep(PX, -PX, q.y - f1), t2 = smoothstep(PX, -PX, q.y - f2);
        col = mix(col, C_BG * 0.055 + glowc * 0.035 * light * exp(-max(f1 - q.y, 0.0) / 0.005), t1);
        col = mix(col, C_BG * 0.022 + glowc * 0.022 * light * exp(-max(f2 - q.y, 0.0) / 0.004), t2);
        float side = hash11(u_seed * 911.0) < 0.5 ? -1.0 : 1.0;
        vec2 c = q - vec2(side * mix(0.50, 0.92, hash11(u_seed * 911.0 + 4.0)), Y0 + 0.003);
        float house = max(abs(c.x) - 0.030, max(-c.y, c.y - 0.022));
        float roof = max(c.y - 0.022 - 0.020 * (1.0 - abs(c.x) / 0.037), 0.022 - c.y);
        float chim = max(abs(c.x - 0.017) - 0.0035, max(0.026 - c.y, c.y - 0.043));
        float hut = smoothstep(PX, -PX, min(house, min(roof, chim)));
        col = mix(col, C_BG * 0.018, hut);
        vec2 wn = c - vec2(-0.010, 0.0115);
        col = mix(col, mix(C_HOT, vec3(1.0), 0.2) * 1.5, smoothstep(PX, -PX, max(abs(wn.x), abs(wn.y)) - 0.0042));   // the window
        col += C_HOT * glow(length(wn), 0.010) * 0.10;                                     // and its light on the snow round it
        land = max(land, max(max(t1, t2), hut));
    }
    return vec4(col, 1.0 - land);
}

// Pines in the bottom corners: the near shore. x: 1 inside a tree. y: 1 on the edge of a bough that faces the
// lake and the light over it. Each tree is a stack of drooping tiers, ragged, no two alike.
vec2 pines(vec2 p){
    float m = 0.0, rim = 0.0, sd = step(0.0, p.x);
    for (int i = 0; i < 9; i++){
        float fi = float(i);
        vec3 h = hash23(vec2(fi + 40.0 * sd, 91.0 + floor(u_seed * 100.0)));
        float xc = 1.80 - 0.062 * fi - 0.04 * h.x;                     // marching in from the frame edge, shorter as they come
        float top = mix(0.12, -0.66, fi / 8.0) + 0.16 * (h.y - 0.5);
        float tt = (top - p.y) / (top + 1.08);                         // 0 at the tip, 1 at the foot (below the frame)
        if (tt < 0.0) continue;
        float tiers = 10.0 + 6.0 * h.z, ft = fract(tiers * tt);
        float hw = (0.003 + 0.100 * tt) * (0.50 + 0.50 * ft * ft)                              // the tiers of branches, drooping to a point
                 * (0.80 + 0.40 * vnoise(vec2(90.0 * p.y + 13.0 * fi, 7.0 * fi + (p.x > xc * sign(p.x) ? 0.0 : 3.0))));   // ragged, and not the same on both sides
        float e = abs(abs(p.x) - xc) - hw;
        float in_ = smoothstep(PX, -PX, e);
        if (in_ > m){ rim = smoothstep(-0.007, -0.001, e) * step(abs(p.x), xc) * (0.4 + 0.6 * ft); }
        m = max(m, in_);
    }
    return vec2(m, rim * m);
}

// The near shore along the bottom edge: boulders, lower in the middle so the lake stays open. Returns how far
// below their top p is (negative above them).
float boulders(vec2 p){
    float h = -0.900 + 0.060 * vnoise(vec2(5.0 * p.x + 9.0 * u_seed, 2.0)) + 0.034 * vnoise(vec2(17.0 * p.x + 3.0, 5.0))
            - 0.075 * smoothstep(1.25, 0.15, abs(p.x));
    return h - p.y;
}

vec4 scene(vec2 p, vec2 uv){
    vec3 col;
    float dither = ign(gl_FragCoord.xy);
    g_cover = 0.85 * (1.10 - 0.35 * smoothstep(0.15, 0.6, u_energy) + 0.20 * u_level + 0.5 * u_impact);   // 15% fainter than it was
    if (p.y > Y0){
        vec4 w = world(p, 1.0, 40, dither, 3.7);
        col = w.rgb + (C_HOT + 1.0) * 2.0 * meteors(p) * u_drop * w.a;
    } else {
        // still water: a mirror whose image is smeared up and down by ripples, dimmer toward the viewer
        float d = Y0 - p.y, row = 26.0 * d / (0.22 + d);                        // wavelets lie closer together toward the far shore
        float wv = fbm(vec2(2.2 * p.x + 0.04 * u_time, 2.2 * row - 0.30 * u_time));
        float sw = fbm(vec2(0.7 * p.x - 0.03 * u_time, 0.5 * row + 0.10 * u_time)) - 0.5;   // long slow swell
        vec2 e = vec2(p.x, 3.2 * (p.y - (2.0 * Y0 - 0.10)));                      // rings on the water, out in the middle of the lake
        float er = length(e);
        float ring = sin(TAU * (2.6 * er - u_kick_acc)) * exp(-1.3 * er) * (0.3 + 0.7 * u_energy) * (0.30 + 0.70 * u_big);   // every kick moves them out by one
        vec2 q = vec2(p.x + 0.030 * sw * (0.3 + d), Y0 + d * (1.0 + 0.25 * sw) + 0.05 * (wv - 0.5) * (0.1 + d)) + 0.008 * ring * e / max(er, 1e-3);
        q.y = max(q.y, Y0 + 0.002);
        vec3 m = world(q, 0.0, 18, dither, 4.4).rgb;
        col = m * mix(0.66, 0.28, sat(d / 0.7)) * (0.62 + 0.76 * wv) + C_BG * 0.05;          // the wavelets break the image into dashes
        col += C_HI * 0.05 * ring * exp(-4.0 * abs(p.x)) * sat(1.0 - d);          // the rings catch the light
    }
    col += (C_LOW * 0.08 + C_MID * 0.03 * u_mid) * exp(-28.0 * abs(p.y - Y0));     // mist on the shoreline,
    col += C_LOW * (0.045 + 0.04 * u_energy) * fbm(vec2(1.4 * p.x - 0.015 * u_time, 20.0 * (p.y - Y0) + 0.01 * u_time))
         * exp(-abs(p.y - Y0 + 0.035) / 0.055);                                    // and drifting in banks over the water
    float light = 0.40 + 0.45 * u_energy + 0.25 * u_drop;
    vec3 glowc = mix(C_MID, C_HI, 0.45);
    float bd = boulders(p);
    col = mix(col, C_BG * 0.030 + glowc * 0.030 * light * exp(-max(bd, 0.0) / 0.007), smoothstep(-PX, PX, bd));   // boulders, their tops catching the light
    vec2 tree = pines(p);
    col = mix(col, C_BG * 0.025 + glowc * 0.050 * light * tree.y, tree.x);
    return vec4(col, 0.0);                        // no disc in this world: the cover is in the sky
}
