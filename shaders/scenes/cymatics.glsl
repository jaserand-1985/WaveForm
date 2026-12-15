/* meta
{"title": "Cymatics", "family": "channel", "roles": ["optin"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "static",
 "disc_art": "emblem", "disc_meter": true, "disc": [0.0, 0.0, 0.38], "rings": ["none"], "hit_soft": 0.5, "ring_soft": 0.7,
 "kick_light": 1.0, "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0}, "clock": [0.15, 0.32, 0.85], "ring_hold": 6.5,
 "post": {"bloom": 0.75, "threshold": 0.8, "vignette": 0.5}}
*/
// cymatics -- the badge stands in a pool of clear water with the song's cover on its floor, under two lamps: a ring
// of light low over the water and a small bright lamp high overhead. The music drives the badge and the badge drives
// the water. We look straight down and see the water do two things with the light, as real water does:
//   - It REFLECTS: the ring lamp is mirrored in the surface, a perfect ring round the badge while the water is still,
//     bent and broken by every wave; its diffuser is a soft sheen that shows the swell; the overhead lamp glints on
//     the flanks of the ripples. Fresnel's law for water (2 % head on) weighs all of it.
//   - It REFRACTS: the cover on the floor is seen through the surface and wavers with it, and the overhead lamp's light
//     is gathered by the waves into lines on the floor (caustics, 1 / |det J| of the light's path), each with a fringe,
//     since short waves of light bend more.
// The waves obey water's own law, w^2 = g k + (tension / density) k^3: in a ring that leaves the badge the long waves
// and the shortest ripples run ahead, the crests run through the group, the short ones die soonest (viscosity), and
// steep crests are sharper than their troughs (Stokes). What drives them:
//   - The equalizer: round the badge the water is drawn down in a dimple, each direction as deep as its band (bass at
//     the top, the same both sides). Its wall gathers the light into one bright line, as far out as the band is loud.
//   - The rings: what the badge plays leaves it as waves, each band at its own wavelength (bass long, treble short),
//     each direction as loud as its band was when the wave set out, so every ring is the spectrum of its moment.
//   - The figure: grooves and drops raise standing waves round the badge (Faraday waves, N-fold, N from the seed); in
//     the song's second half the water finds another symmetry (N + 2, wrapped into 5..8).
//   - The drop: one great ring train leaves the badge, as from a stone thrown into a pond.
//   - The clock: a drop of clear liquid floats round the badge once a song, its lens a point of light on the floor.

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }

// Glasswing's turn about the grey axis: a family of colours round the cover's own hue.
vec3 tint(vec3 c, float angle){
    vec3 axis = vec3(0.57735027);
    vec3 v = c * cos(angle) + cross(axis, c) * sin(angle) + axis * dot(axis, c) * (1.0 - cos(angle));
    v = max(v, vec3(0.0));
    return v / max(0.045, 0.70 * max(v.r, max(v.g, v.b)) + 0.66 * luma(v));
}

const float R0 = 0.38;                      // the badge's resting radius (badge space: the frame is 2 high)
// The water's law of waves, w^2 = G k + S k^3, on the look's clock: the slowest waves (0.08 long) go 0.75 a second
// of clock, long swells and the finest ripples faster, so that in a drop a ring crosses the frame within the 4.27 s
// of sound the engine remembers and keeps its own sound until it is off screen. NU: viscosity (a 0.05 ripple dies
// within half a unit).
const float G = 22.05, S = 3.58e-3, NU = 8.1e-5;
// The optics: the eye 5 over the water; the floor 1.5 under it (refraction 1.333: a slope s moves what is seen and
// lit there by 0.375 s); the ring lamp 0.26 over the water, mirrored at RING by still water; the overhead lamp.
const float HC = 5.0, KF = 0.375, HL = 0.26, RING = 0.66, HS = 6.0, RS = 0.05;

float omega(float k){ return sqrt(G * k + S * k * k * k); }
float groupv(float k){ return (G + 3.0 * S * k * k) / (2.0 * omega(k)); }

// The travelling waves: wavelength, the band that drives it, its steepest slope.
const int NW = 6;
const float LAM[NW] = float[NW](0.40, 0.27, 0.18, 0.12, 0.08, 0.052);
const float BND[NW] = float[NW](0.06, 0.12, 0.22, 0.36, 0.52, 0.70);
const float STEEP[NW] = float[NW](0.150, 0.125, 0.080, 0.045, 0.024, 0.014);
const float DROPW[NW] = float[NW](0.20, 0.24, 0.22, 0.15, 0.07, 0.04);   // the drop's ring train, slope by wavelength

// The spectrum at f (0 = bass .. 1 = treble) as a rounded line: NC broad bands joined by a cubic B-spline (Default v3's
// way), mirrored past both ends so the figure crosses its two axes without a kink. Water turns every small wrinkle of
// a line into a fold of light, so it must be round.
const float NC = 15.0;
float ctl(float j){
    j = abs(j);
    j = j > NC - 1.0 ? 2.0 * (NC - 1.0) - j : j;
    return specSoft(0.05 + 0.72 * j / (NC - 1.0), 0.0, 1.9 + u_soft);
}
float spectrumAt(float f){
    float u = f * (NC - 1.0), i = floor(u), t = u - i, t2 = t * t, t3 = t2 * t;
    return ((1.0 - 3.0 * t + 3.0 * t2 - t3) * ctl(i - 1.0) + (3.0 * t3 - 6.0 * t2 + 4.0) * ctl(i)
          + (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) * ctl(i + 1.0) + t3 * ctl(i + 2.0)) / 6.0;
}

// How loud band f was `age` seconds ago; older than the history: its long average.
float heard(float f, float age, float lod){
    float v = specSoft(f, min(age, 4.25) / 4.267, lod);
    return mix(v, specSoft(f, 0.6, 5.0), smoothstep(3.2, 4.2, age));
}

// What drives the water near one pixel, worked out once there (it changes slowly across a pixel): each travelling
// wave's height, the dimple's depth, the figure's amplitudes, the shiver's.
struct Sea {
    float wave[NW];
    float dimple;
    float fig[3];
    float later;
    float shiver;
};

Sea sea(vec2 x, float lift, float drop){
    Sea A;
    float r = length(x), th = atan(x.x, x.y), s = max(r - R0, 0.0);
    float dirband = 0.04 + 0.38 * (1.0 - cos(th));                 // the band of this direction: bass at the top
    float fall = (1.0 - 0.6 * u_build) / sqrt(1.0 + 2.5 * s);       // a ring spreads its height round a longer line
    for (int j = 0; j < NW; ++j){
        float k = TAU / LAM[j], back = s / groupv(k);               // clock since this part of the wave left the badge
        float age = clock_age(back);
        float own = pow(sat((heard(BND[j], age, 1.8 + u_soft) - 0.15) / 0.80), 1.5);
        float dir = pow(sat((heard(dirband, age, 2.4 + u_soft) - 0.15) / 0.80), 1.2);
        float damp = exp(-2.0 * NU * k * k * back);
        A.wave[j] = STEEP[j] / k * own * (0.60 + 0.40 * dir) * fall * damp * (0.55 + 0.45 * lift) * (1.0 - 0.40 * drop);
    }
    float lev = spectrumAt(abs(th) / PI);
    float bass = pow(sat((specSoft(0.10, 0.0, 3.2) - 0.15) / 0.85), 1.4);
    A.dimple = 0.0094 + 0.128 * (0.30 * bass + 0.70 * pow(sat((lev - 0.12) / 0.83), 1.5)) + 0.043 * u_kick * u_big;
    float form = (0.10 + 0.80 * lift + 0.55 * drop) * (1.0 - 0.75 * u_build);
    const vec4 M[3] = vec4[3](vec4(0.14, 1.0, 10.0, 0.21), vec4(0.42, 2.0, 18.0, 0.11), vec4(0.66, 3.0, 29.0, 0.051));
    for (int m = 0; m < 3; ++m)
        A.fig[m] = M[m].w * pow(sat((specSoft(M[m].x, 0.05, 4.4) - 0.25) / 0.70), 1.6) * form;
    A.later = smoothstep(0.55, 0.65, progress());
    A.shiver = 0.009 * pow(sat((specSoft(0.78, 0.0, 3.0) - 0.20) / 0.70), 1.3) * (0.3 + 0.7 * lift) * (1.0 - 0.5 * u_build);
    return A;
}

// The slope of the water's surface at x (the gradient of its height).
vec2 slope(vec2 x, Sea A, float N, float clk, float drop){
    float r = length(x), th = atan(x.x, x.y);
    vec2 er = x / max(r, 1e-4), et = vec2(er.y, -er.x);
    float s = max(r - R0, 0.0);
    float gr = 0.0, gt = 0.0;

    // The travelling waves, crests sharpened as a steep water wave's are: h = a (cos p + k a cos 2p / 2).
    for (int j = 0; j < NW; ++j){
        float k = TAU / LAM[j], a = A.wave[j];
        float ph = k * s - omega(k) * clk + 1.7 * float(j);
        gr -= a * k * (sin(ph) + k * a * sin(2.0 * ph));
    }

    // The dimple round the badge, -d exp(-s / w): its wall gathers the light into the equalizer's line.
    const float WD = 0.05;
    gr += A.dimple / WD * exp(-s / WD);

    // The figure: standing waves round the badge, N-fold; the second half of the song has its own symmetry.
    const vec4 M[3] = vec4[3](vec4(0.14, 1.0, 10.0, 0.21), vec4(0.42, 2.0, 18.0, 0.11), vec4(0.66, 3.0, 29.0, 0.051));
    float c = 0.74 + 0.05 * drop, wb = 0.40 + 0.08 * drop;
    float B = bell((r - c) / wb), dB = -2.0 * (r - c) / sq(wb) * B;
    for (int h = 0; h < 2; ++h){
        float share = h == 0 ? 1.0 - A.later : A.later;
        if (share < 0.001) continue;
        float Nh = h == 0 ? N : 5.0 + mod(N - 3.0, 4.0);
        for (int m = 0; m < 3; ++m){
            float a = A.fig[m] * share, n = M[m].y * Nh, k = M[m].z;
            float ang = n * th + float(m) * 1.3 + 0.7 * float(h) + (m == 1 ? -0.05 : 0.04) * clk;
            float rr = k * (r - R0);
            gr += a * cos(ang) * (dB * cos(rr) / k - B * sin(rr));
            gt -= a * B * cos(rr) * n / (k * max(r, 0.1)) * sin(ang);
        }
    }

    // A quiet pool is never quite still: slow N-fold swells drift round.
    {
        float a = 0.065 * (1.0 - 0.6 * drop), k = 7.0, n = N;
        float Bs = bell((r - 0.95) / 0.62);
        float ang = n * th + 0.045 * u_time + TAU * u_seed;
        float rr = k * (r - R0) - 0.16 * u_time;
        gr -= a * Bs * cos(ang) * sin(rr);
        gt -= a * Bs * cos(rr) * n / (k * max(r, 0.1)) * sin(ang);
        gr += 0.021 * sin(7.0 * s - 0.5 * clk + 1.7 * sin(0.21 * u_time));
    }

    // The drop: a ring train leaves the badge as from a stone thrown in. Each wavelength's group sets out at once and
    // goes at its own group speed, its crests at their own phase speed, so the train spreads into rings of every size,
    // and runs on until the last of it has left the frame (meta "ring_hold": the engine keeps the drop's row 6.5 s).
    for (int i = 0; i < 2; ++i){
        vec4 hit = u_hits[i];
        if (hit.y < 0.003 || hit.x > 6.5) continue;
        float tc = 0.85 * hit.x;                                    // clock since the drop (its pace in a drop)
        for (int j = 0; j < NW; ++j){
            float k = TAU / LAM[j], w = omega(k), cg = (G + 3.0 * S * k * k) / (2.0 * w);
            float at = cg * tc, width = 0.035 + 0.30 * tc * abs(cg - w / k) + 0.06 * tc;
            float env = bell((s - at) / width) * exp(-2.0 * NU * k * k * tc) / sqrt(1.0 + 2.5 * at);
            gr -= DROPW[j] * hit.y * env * sin(k * s - w * tc);
        }
    }

    vec2 g = (er * gr + et * gt) * smoothstep(0.0, 0.03, s);

    return g;
}

// The treble shivers the surface with ripples too fine and low to move the light on the floor, but a mirror image
// is far more sensitive than the light under the water: they make the reflections shimmer. Seven directions at
// lengths with no common measure, so they never line up into a grid.
vec2 shiver(vec2 x, float amp, float clk){
    vec2 g = vec2(0.0);
    for (int i = 0; i < 7; ++i){
        float fi = float(i), a = 2.39996 * fi + 5.0 * u_seed;
        vec2 d = vec2(cos(a), sin(a));
        float k = TAU / (0.021 + 0.0047 * fi * (1.0 + 0.31 * fract(0.618 * fi)));
        g -= amp * d * sin(k * dot(d, x) - omega(k) * clk + 2.1 * fi);
    }
    return g / sqrt(7.0);
}

// The cover on the pool's floor, dim (the Default looks' backdrop).
vec3 floorArt(vec2 p, float r){
    vec2 extent = vec2(u_res.x / u_res.y, 1.0);
    vec2 drift = 0.008 * vec2(sin(0.031 * u_time + 4.0 * u_seed), cos(0.023 * u_time + 9.0 * u_seed));
    float zoom = 0.95 * (1.0 + 0.010 * sin(0.045 * u_time + TAU * u_seed) + 0.012 * u_energy);
    vec2 c = (p - drift) / zoom, e = extent - abs(c);
    float m = smoothstep(0.0, 0.52, e.x) * smoothstep(0.0, 0.44, e.y);
    vec3 pic = art_soft(c * 0.5 / extent + 0.5, 1.0 + 1.0 * (1.0 - smoothstep(0.44, 0.96, r)));
    pic = art_cap(pic * art_gain(0.022), 0.11);
    return mix(vec3(luma(pic)), pic, 0.88) * smoothstep(0.0, 1.0, m);
}

// A line of light at distance d, its footprint fw on screen: never thinner than a pixel, its light kept.
float tube(float d, float w, float fw){
    float wv = max(w, 0.75 * fw);
    return bell(d / wv) * (w / wv);
}

vec4 scene(vec2 p, vec2 uv){
    float scale = u_disc0 / 0.38, px = 2.0 / (u_res.y * scale);
    vec2 x = (p - u_disc.xy) / scale;
    float r = length(x), R = u_disc.z / scale;
    float lift = smoothstep(0.0, 1.0, u_energy);
    float N = 5.0 + floor(u_seed * 3.999);
    float clk = u_clock;

    float warm = smoothstep(0.0, 0.52, C_MID.r - C_MID.b);
    vec3 ink = tint(C_MID, -0.04);
    vec3 rim = tint(C_MID + 0.14 * C_HI, mix(-0.42, 0.10, warm));
    vec3 deep = tint(C_MID + 0.48 * C_LOW, mix(0.77, -0.81, warm));
    vec3 fire = tint(C_MID, mix(3.04, 3.69, warm));

    // The surface's slope here and how it bends (a pixel either way).
    Sea A = sea(x, lift, u_drop);
    float e = 0.0016;
    vec2 g = slope(x, A, N, clk, u_drop);
    vec2 gx = (slope(x + vec2(e, 0.0), A, N, clk, u_drop) - slope(x - vec2(e, 0.0), A, N, clk, u_drop)) / (2.0 * e);
    vec2 gy = (slope(x + vec2(0.0, e), A, N, clk, u_drop) - slope(x - vec2(0.0, e), A, N, clk, u_drop)) / (2.0 * e);

    // ---- Through the water: the floor. The overhead lamp's light is bent toward each crest on its way down and lands
    // focused or spread, 1 / |det J| of its path; shorter waves of light bend a little more (a fringe on every line).
    vec3 light = vec3(0.0);
    float peak = 0.0, white = 0.0;
    for (int i = 0; i < 3; ++i){
        float k = KF * (1.0 + (0.05 + 0.03 * u_drop) * float(i));
        float det = (1.0 + k * gx.x) * (1.0 + k * gy.y) - k * k * gx.y * gy.x;
        float fd = fwidth(det);
        float I = 1.0 / sqrt(det * det + 0.0016 + 0.5 * fd * fd);
        vec3 col = i == 0 ? mix(rim, fire, 0.40) : i == 1 ? ink : deep;
        light += col * pow(I, 1.3);
        white += pow(I, 1.3);
        peak = max(peak, I);
    }
    light = light / 3.0 + C_HOT * 0.012 * sq(max(peak - 6.0, 0.0));
    white /= 3.0;

    // The clock: a floating drop, once round from the top. Its lens gathers the lamp to a point on the floor with a
    // ring of shadow round it, and it draws a fine wake (two arms at Kelvin's 19.5 degrees).
    float a = TAU * progress();
    vec2 nrm2 = vec2(sin(a), cos(a)), tng = vec2(nrm2.y, -nrm2.x);
    vec2 b = 0.93 * nrm2;
    float bd = length(x - b);
    float shade = 1.0 - 0.75 * bell((bd - 0.016) / 0.010);
    light *= shade;
    white *= shade;
    float behind = -dot(x - b, tng), aside = abs(dot(x - b, nrm2));
    light += mix(ink, fire, 0.5) * 3.0 * bell((aside - 0.354 * behind) / (0.0022 + 0.5 * px)) * step(0.0, behind)
           * exp(-behind / 0.07) * smoothstep(0.004, 0.02, behind);

    // The floor is seen through the surface (refraction moves it with the slope), lit by the lamp in the middle of the
    // pool, brighter in a drop; the cover keeps its own colours (a pale one held lower, or the pool turns to haze).
    float spot = (0.50 + 0.50 * bell(r / 1.5)) * (1.0 + 0.22 * u_drop);       // out to the frame's edges: no ripple goes dark before it leaves
    float pale = smoothstep(0.14, 0.34, art_mean());
    vec3 art = floorArt(p + KF * g * scale, r) * (1.3 - 0.5 * pale);
    vec3 under = (art * mix(vec3(white), light, 0.35) + 0.020 * (0.6 + 0.4 * lift) * light) * spot;

    // ---- On the water: what the surface mirrors, as much as Fresnel's law gives at this angle.
    vec3 n = normalize(vec3(-(g + shiver(x, A.shiver, clk)), 1.0));
    vec3 v = normalize(vec3(x, -HC));
    float F = 0.02 + 0.98 * pow(1.0 - sat(dot(-v, n)), 5.0);
    vec3 rd = reflect(v, n);
    float tz = 1.0 / max(rd.z, 0.08);
    // The ring lamp, low over the water: where the mirrored ray meets its plane, scaled so still water shows x at x.
    vec2 PL = (x + rd.xy * tz * HL) / (1.0 + HL / HC);
    float dl = length(PL) - RING, fl = fwidth(dl);
    vec3 side = mix(rim, ink, smoothstep(-0.35, 0.35, PL.x / max(length(PL), 1e-3)));
    vec3 lamp = mix(side, C_HOT, 0.45) * 80.0 * tube(dl, 0.0045, fl) + mix(deep, side, 0.5) * 3.0 * bell(dl / 0.10);
    // The overhead lamp glints where a ripple turns the eye's ray back up to it: out on the water, not on the dimple's
    // steep wall, where it would only stand beside the meniscus as blots.
    vec2 PS = x + rd.xy * tz * HS;
    float ds = length(PS), fs = fwidth(ds);
    // Far out only the steepest little ripples could turn the ray back that far: specks, so there they fade.
    float glint = bell(ds / max(RS, 1.3 * fs)) * sq(RS / max(RS, 1.3 * fs)) * smoothstep(0.08, 0.22, r - R0) * (1.0 - smoothstep(0.95, 1.5, r));
    vec3 over = F * (lamp + mix(C_HOT, side, 0.35) * 110.0 * glint);

    vec3 col = C_BG * 0.25 + (1.0 - F) * under + over;
    col += mix(fire, vec3(1.0), 0.45) * (2.6 * bell(bd / (0.0042 + 0.6 * px)) + 0.10 * glow(bd, 0.016));

    // The meniscus: the water climbs the badge's edge and catches the light all round.
    float men = r - R;
    col += mix(ink, C_HOT, 0.3) * (bell((men - 0.004) / (0.0018 + 0.5 * px)) * (0.6 + 0.5 * u_kick * u_big) + 0.06 * glow(max(men, 0.0), 0.02));

    if (u_badge_light == 2 && r < R - 2.0 * px) return vec4(meter(x / R, 1.0), 1.0);
    return vec4(col, 1.0);
}
