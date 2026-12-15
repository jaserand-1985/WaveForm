/* meta
{"title": "Voltage", "family": "channel", "roles": ["pick"], "energy": 2, "mood": [0.62, 0.42], "demo_palette": "static",
 "disc_art": "emblem", "disc_light": true, "disc": [0.0, 0.0, 0.36], "rings": ["none"], "ring_soft": 0.6,
 "kick_light": 1.0, "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0}, "ring_hold": 60.0,
 "post": {"bloom": 0.8, "threshold": 0.85, "vignette": 0.55}}
*/
// voltage -- the badge is charged, and the music is its discharge. The StaticTrapeze badge already wears a crown of
// lightning in its print; here that charge leaves it.
//   - Calm: a few long filaments of plasma, as in a plasma lamp, wander slowly out from the rim (their pace is the
//     musical clock's). Each stands in its band's direction (bass at the top, the same both sides) and reaches as far
//     as that band is loud, so their tips draw the spectrum's outline; a kick lights them and throws them a little
//     further. A louder passage brings more of them, quicker, branching.
//   - The build: they are drawn back into the rim, the charge gathers there as a white corona, and it crackles.
//   - The drop: it discharges. Lightning, jagged and branching, strikes out to the frame's edges, one or two great
//     channels among lesser ones, a new set each drop; their cores flicker on every kick while their glow holds (a
//     wide light that flickers is a strobe). Sparks are thrown off on the kicks and fall as they cool; one soft swell
//     of light, the drop's shock, runs out through the air.
//   - The air: a dark haze, lit where the discharge is; far off in it the storm flickers now and then, more often when
//     the music is loud. Behind it all, the cover, dim and soft.
//   - The clock: a small ball of lightning, drifting once round from the top, never quite still.
// Colours: the cover's own (the cores white-hot), so a blue cover gives blue lightning and a gold one gold.

#define PX (2.0 / u_res.y)
float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }
float wrapPi(float a){ return a - TAU * floor((a + PI) / TAU); }

// smooth 1D noise, -1..1, and a jagged one (straight pieces between random points, as lightning goes)
float n1(float x){ float i = floor(x), f = x - i; return mix(hash11(i), hash11(i + 1.0), f * f * (3.0 - 2.0 * f)) * 2.0 - 1.0; }
float nj(float x){ float i = floor(x), f = x - i; return mix(hash11(i), hash11(i + 1.0), f) * 2.0 - 1.0; }

float shaped(float v){ return pow(sat((v - 0.10) / 0.85), 1.3); }
float bandF(float th){ return 0.05 + 0.72 * min(abs(th), PI) / PI; }
float levelAt(float th, float lod){ return shaped(specSoft(bandF(th), 0.0, lod + u_soft)); }
float thump(float age){
    float a = min(age, 4.1) / 4.267;
    return sat((specSoft(0.07, a, 1.0) - specSoft(0.07, a + 0.09 / 4.267, 1.0)) * 3.2);
}
float loudness(float age){
    float a = min(age, 4.2) / 4.267;
    return (specSoft(0.15, a, 4.0) + specSoft(0.45, a, 4.0) + specSoft(0.75, a, 4.0)) / 3.0;
}

// ---- a filament's way out from the rim: u is how far out (screen units), the result its sideways wander
float wanderSmooth(float u, float id, float t){
    float a = smoothstep(0.0, 0.22, u);
    return a * (0.070 * n1(u * 2.3 + 97.0 * id + 0.13 * t) + 0.026 * n1(u * 5.9 + 53.0 * id - 0.31 * t)
              + 0.009 * n1(u * 14.0 + 31.0 * id + 0.80 * t));
}
float wanderJag(float u, float id, float t){
    float a = smoothstep(0.0, 0.08, u);
    return a * (0.090 * nj(u * 3.1 + 97.0 * id + 0.05 * t) + 0.038 * nj(u * 8.3 + 53.0 * id + 0.11 * t)
              + 0.016 * nj(u * 21.0 + 31.0 * id) + 0.006 * nj(u * 57.0 + 17.0 * id));
}
float wander(float u, float id, float t, int kind){ return kind == 0 ? wanderSmooth(u, id, t) : wanderJag(u, id, t); }

// A filament leaves the rim at angle th0 and wanders (kind 0: smooth, as plasma; 1: jagged, as lightning). lat: the
// pixel's sideways offset from the straight line out. Returns the distance to it; slope: its slope there.
float filDist(float lat, float u, float id, float t, int kind, float extra, float extraSlope){
    const float e = 0.004;
    float w0 = wander(u, id, t, kind) + extra;
    float slope = (wander(u + e, id, t, kind) - wander(u - e, id, t, kind)) / (2.0 * e) + extraSlope;
    return abs(lat - w0) / sqrt(1.0 + slope * slope);
}

// the light of one filament at distance d: a hot core and two glows (inner, outer); each fades to nothing before the
// distance where the loops stop looking (no seams)
vec3 filLight(float d, float wc, float wi, float wo, float cut){
    float f = smoothstep(cut, 0.6 * cut, d);
    return vec3(exp(-sq(d / wc)), wi * wi / (d * d + wi * wi), wo * wo / (d * d + wo * wo) * f) * vec3(1.0, f, 1.0);
}

// the cover far behind, dim (the Default looks' backdrop)
vec3 cover_back(vec2 p, float r){
    vec2 extent = vec2(u_res.x / u_res.y, 1.0);
    vec2 drift = 0.008 * vec2(sin(0.031 * u_time + 4.0 * u_seed), cos(0.023 * u_time + 9.0 * u_seed));
    float zoom = 0.95 * (1.0 + 0.010 * sin(0.045 * u_time + TAU * u_seed) + 0.012 * u_energy);
    vec2 c = (p - drift) / zoom, e = extent - abs(c);
    float m = smoothstep(0.0, 0.52, e.x) * smoothstep(0.0, 0.44, e.y);
    vec3 pic = art_soft(c * 0.5 / extent + 0.5, 3.2 + 1.0 * (1.0 - smoothstep(0.44, 1.2, r)));
    pic = art_cap(pic * art_gain(0.007), 0.035);
    return mix(vec3(luma(pic)), pic, 0.85) * smoothstep(0.0, 1.0, m);
}

vec4 scene(vec2 p, vec2 uv){
    vec2 x = p - u_disc.xy;
    float r = length(x), R = u_disc.z;
    float th = atan(x.x, x.y);
    float lift = smoothstep(0.0, 1.0, u_energy);
    float build = smoothstep(0.0, 1.0, u_build);
    float drop = u_drop;
    float T = u_time, F = u_flow;

    // the drop's age, from its row
    float tau = 1e3, bs = 0.0;
    for (int i = 0; i < HITS; i++){
        if (u_hits[i].y > 0.003 && u_hits[i].x < tau){ tau = u_hits[i].x; bs = u_hits[i].y; }
    }

    // ---- the badge, lit from its rim by the discharge (behind the disc: its light map)
    if (r < R - 2.0 * PX){
        if (u_badge_light == 0) return vec4(0.0, 0.0, 0.0, 1.0);
        vec2 qb = x / R;
        float rq = length(qb);
        float lit = smoothstep(0.80, 0.99, rq) * (0.25 + 0.5 * lift + 0.8 * build) * (0.5 + levelAt(th, 2.0));
        if (u_badge_light == 2) return vec4(meter(qb, 1.0 + lit), 1.0);
        float tintb = smoothstep(-0.6, 0.6, qb.x);
        return vec4(1.0 + lit, 0.16 * lit * (1.0 - tintb), 0.16 * lit * tintb, 1.0);
    }

    vec3 cHot = mix(vec3(1.0), C_HOT / max(luma(C_HOT), 0.05), 0.35);
    vec3 cIn = C_HI / max(luma(C_HI), 0.05);
    vec3 cOut = C_MID / max(luma(C_MID), 0.05);

    vec3 L = vec3(0.0);                 // the filaments' light: x hot cores, y inner glow, z outer glow (lights the air)

    // ---- the tendrils: the spectrum's reach in each direction (bass at the top), wandering as plasma does. A calm
    // passage has a few long, slow ones; a loud one all of them, quick.
    const int NTD = 20;
    for (int i = 0; i < NTD; i++){
        float fi = float(i);
        float hi = hash11(fi * 3.7 + 5.0);
        float pres = smoothstep(hi - 0.12, hi + 0.12, 0.55 + 0.60 * lift + 0.3 * drop);
        if (pres < 0.01) continue;
        float th0 = TAU * (fi + 0.5 + 0.40 * n1(0.035 * F + 11.0 * fi + 61.0 * u_seed) + u_seed) / float(NTD) + 0.010 * T;
        float lat = r * wrapPi(th - th0);
        if (abs(lat) > 0.36) continue;
        float lv = levelAt(th0, 2.2);
        float Lr = ((0.26 + 0.10 * lift + 0.46 * lv + 0.12 * lv * drop) * (1.0 - 0.70 * build) + 0.10 * u_kick * u_big) * (0.6 + 0.8 * hi);
        float u = r - R;
        if (u > Lr + 0.20) continue;
        float id = fi + 1.0 + 100.0 * floor(u_seed * 50.0);
        float d = filDist(lat, u, id, F, 0, 0.0, 0.0);
        float fade = smoothstep(Lr, Lr * 0.45, u) * smoothstep(-0.004, 0.006, u) * pres;
        float I = (0.30 + 0.9 * lv) * (0.50 + 0.50 * lift) * (1.0 - 0.45 * drop) * (1.0 + 0.5 * u_kick * u_big);
        float z = hash11(fi * 9.0 + 2.0) * 2.0 - 1.0;                  // nearer (+) or farther (-) than the badge
        float wc = (0.0015 + 0.0014 * smoothstep(0.2, 0.0, u)) * (1.0 + 0.8 * max(z, 0.0));
        I *= 0.75 + 0.35 * z;
        L += I * fade * filLight(d, wc, 0.009, 0.035, 0.30);
        // branches peel away from it, more of them when the music is loud
        for (int b = 0; b < 2; b++){
            float fb = float(b);
            if (hash11(fi * 5.0 + fb * 17.0) > 0.35 + 0.6 * lift) continue;
            float ub = Lr * (0.28 + 0.28 * fb + 0.1 * hash11(fi + fb * 31.0));
            if (u < ub) continue;
            float side = hash11(fi * 7.0 + fb * 3.0 + 1.0) < 0.5 ? -1.0 : 1.0;
            float s = u - ub;
            float div = side * (0.35 + 0.3 * hash11(fi * 2.0 + fb));
            float extra = div * s + 0.8 * wanderSmooth(s, id + 40.0 + 20.0 * fb, F);
            float db = filDist(lat, u, id, F, 0, extra, div);
            float Lb = Lr * (0.50 - 0.12 * fb);
            float fadeb = smoothstep(Lb, 0.35 * Lb, s) * smoothstep(0.0, 0.012, s) * pres;
            L += 0.6 * I * fadeb * filLight(db, 0.0012, 0.008, 0.030, 0.25);
        }
    }

    // ---- the build: the charge crackles round the rim in short sparks
    if (build > 0.01){
        float slot = floor(T * 14.0);
        for (int m = 0; m < 9; m++){
            float fm = float(m);
            float hm = hash11(slot * 9.0 + fm);
            float thm = TAU * hm;
            float lat = r * wrapPi(th - thm);
            float u = r - R;
            float Lm = 0.03 + 0.07 * hash11(slot * 9.0 + fm + 77.0);
            if (abs(lat) > 0.10 || u > Lm + 0.05) continue;
            float d = filDist(lat, u, slot + fm * 0.1 + 500.0, T, 1, 0.0, 0.0);
            float fade = smoothstep(Lm, 0.3 * Lm, u) * smoothstep(-0.003, 0.004, u);
            L += build * (0.6 + 0.8 * hash11(slot + fm * 3.0)) * fade * filLight(d, 0.0011, 0.006, 0.02, 0.09);
        }
    }

    // ---- the drop's lightning: bolts out to the frame's edges, flickering on every kick, a new set each drop
    float boltI = drop * (0.35 + 0.65 * u_kick) + 1.0 * u_impact;
    float boltG = drop * (0.80 + 0.20 * u_kick) + 0.25 * u_impact;
    if (boltG > 0.01){
        float seed = tau < 60.0 ? floor((u_time - tau) * 10.0) : 7919.0 + floor(u_time / 20.0);   // a set per drop
        const int NB = 7;
        for (int j = 0; j < NB; j++){
            float fj = float(j);
            float th0 = TAU * (fj + 0.5 + 0.6 * (hash11(seed + fj * 13.0) - 0.5)) / float(NB) + 0.02 * u_time;
            float lat = r * wrapPi(th - th0);
            if (abs(lat) > 0.60) continue;
            float u = r - R;
            float id = seed * 0.01 + fj + 200.0;
            float d = filDist(lat, u, id, T, 1, 0.0, 0.0);
            float reach = 1.9 * smoothstep(0.0, 0.25, tau);
            float fade = smoothstep(reach, reach * 0.6, u);
            float zb = hash11(seed + fj * 5.0 + 3.0) * 2.0 - 1.0;
            float great = 0.40 + 0.95 * sq(hash11(seed * 3.0 + fj * 19.0 + 7.0));
            L += great * (0.7 + 0.35 * zb) * fade * vec3(1.8 * boltI, boltG, 0.55 * boltG) * filLight(d, 0.0024 * (0.7 + 0.5 * great) * (1.0 + 0.9 * max(zb, 0.0)), 0.012, 0.05, 0.55);
            for (int b = 0; b < 3; b++){
                float fb = float(b);
                float ub = (0.12 + 0.24 * fb + 0.12 * hash11(seed + fj * 7.0 + fb)) * reach;
                if (u < ub) continue;
                float side = hash11(seed + fj * 3.0 + fb * 11.0) < 0.5 ? -1.0 : 1.0;
                float s = u - ub;
                float div = side * (0.45 + 0.4 * hash11(fj * 2.0 + fb + seed));
                float extra = div * s + wanderJag(s, id + 50.0 + 30.0 * fb, T);
                float db = filDist(lat, u, id, T, 1, extra, div);
                float Lb = reach * (0.30 - 0.07 * fb);
                float fadeb = smoothstep(Lb, 0.3 * Lb, s) * smoothstep(0.0, 0.01, s);
                L += 0.5 * great * fadeb * vec3(boltI, 0.7 * boltG, 0.5 * boltG) * filLight(db, 0.0014, 0.008, 0.035, 0.4);
            }
        }
    }

    // ---- sparks: thrown off on the kicks of a drop, falling as they cool
    float spk = 0.0;
    if (drop > 0.01){
        for (int sl = 0; sl < 6; sl++){
            float slotT = floor(T / 0.2) - float(sl);
            float age = T - slotT * 0.2;
            if (age > 1.2) continue;
            float strength = drop * thump(age) * (0.4 + 0.6 * u_big);
            if (strength < 0.12) continue;
            for (int m = 0; m < 5; m++){
                vec3 h = hash33(vec3(slotT, float(m), 7.0));
                float a = TAU * h.x;
                vec2 dir = vec2(sin(a), cos(a));
                float life = 0.6 + 0.6 * hash11(slotT * 5.0 + float(m) * 3.0);
                if (age > life) continue;
                vec2 pos = dir * (R + 0.04 + 0.35 * h.y) + dir * (0.5 + 0.9 * h.z) * (1.0 - exp(-2.2 * age)) / 2.2 - vec2(0.0, 0.30) * age * age;
                float dd = length(x - pos);
                spk += strength * sq(1.0 - age / life) * exp(-sq(dd / 0.0026));
            }
        }
    }

    // ---- the corona: the charge on the rim, brightest before the drop
    float rim = exp(-max(r - R, 0.0) / (0.018 + 0.02 * build)) * (0.25 + 0.5 * lift + 1.4 * build) * (0.5 + levelAt(th, 2.0));

    // ---- the drop's shock: one ring of light through the air
    float shock = 0.0;
    if (tau < 2.6){
        float rs = R + 1.5 * pow(tau, 0.8);
        float ws = 0.10 + 0.22 * tau;
        shock = 0.16 * bs * exp(-tau / 0.8) * bell((r - rs) / ws) * smoothstep(0.0, 0.08, tau);
    }

    // ---- the song's clock: a small ball of lightning, once round from the top, never still
    float aClk = TAU * progress();
    vec2 cpos = 0.93 * vec2(sin(aClk), cos(aClk)) + 0.012 * vec2(n1(0.6 * T + 3.0), n1(0.6 * T + 41.0));
    float dc = length(x - cpos);
    float flick = 0.8 + 0.2 * n1(7.0 * T + 9.0);
    float orb = flick * (1.3 * exp(-sq(dc / 0.0045)) + 0.10 * 0.022 * 0.022 / (dc * dc + 0.022 * 0.022));

    // ---- far off in the haze, the storm: a cloud lit from inside for a moment, flickering as lightning does
    float far = 0.0;
    for (int f = 0; f < 2; f++){
        float per = 2.6 + 1.3 * float(f);
        float k = floor(T / per + 0.37 * float(f));
        float tl = T - (k - 0.37 * float(f)) * per;
        vec3 h = hash33(vec3(k, float(f), 31.0));
        if (h.z > 0.25 + 0.55 * lift + 0.2 * drop) continue;
        float t0 = 0.4 * h.x * per;
        float a = tl - t0;
        if (a < 0.0 || a > 0.7) continue;
        float env = smoothstep(0.0, 0.05, a) * exp(-a / 0.22) * (0.65 + 0.35 * sin(a * 48.0 + 6.0 * h.y));
        float ang = TAU * h.y;
        vec2 c = vec2(1.25 * sin(ang) * (u_res.x / u_res.y) * 0.62, 0.75 * cos(ang));
        far += env * exp(-sq(length(x - c) / (0.30 + 0.15 * h.x)));
    }

    // ---- the air: a haze, lit by the discharge where it is
    vec2 hp = x * 1.25 + vec2(0.0, -0.015 * T);
    float hz = fbm(hp + 0.6 * vec2(fbm(hp * 0.8 + 0.02 * T), fbm(hp * 0.8 - 0.017 * T + 5.0)));
    float hz2 = fbm(x * 3.1 + vec2(0.011 * T, 0.0) + 3.0 * hz);
    float air = 0.12 + 1.7 * sq(hz) * (0.5 + 0.8 * hz2);

    vec3 col = cover_back(p, r) * (0.7 + 0.3 * lift) + C_BG * 0.012 * (0.5 + hz);
    col += cOut * L.z * 0.08 * air;                      // the air lit round the discharge
    col += mix(cOut, cIn, 0.3) * far * 0.045 * (0.3 + air);
    col += cIn * L.y * 0.24;                             // the glow round each filament
    col += cHot * L.x * 1.6;                             // the hot cores
    col += cIn * rim * 0.9;
    col += mix(cIn, cHot, 0.4) * shock * air * 1.2;
    col += mix(cHot, cIn, 0.5) * orb;
    col += cHot * spk * 2.2;
    return vec4(col, 1.0);
}
