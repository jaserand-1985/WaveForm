/* meta
{"title": "Cymatics", "family": "channel", "roles": ["optin"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "static",
 "disc_art": "emblem", "disc_meter": true, "disc": [0.0, 0.0, 0.38], "rings": ["none"], "hit_soft": 0.5, "ring_soft": 0.7,
 "kick_light": 1.0, "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0}, "clock": [0.12, 0.30, 0.80],
 "post": {"bloom": 0.75, "threshold": 0.8, "vignette": 0.5}}
*/
// cymatics -- the badge stands in a shallow pool of clear liquid with the song's cover on its floor, under a lamp.
// The music drives the badge and the badge drives the liquid, and the liquid gathers the lamp's light into lines on
// the floor (caustics): every wave the music makes is drawn in light over the cover. Nothing else draws the music.
//   - The equalizer: round the badge the liquid stands in a mound, each direction as high as its band (bass at the
//     top, the same both sides). The mound's edge gathers the light into one bright line, as far out as the band is
//     loud: the spectrum's outline, drawn by the liquid.
//   - The rings: what the badge plays leaves it as rings, each direction carrying its band as it was when the ring
//     set out, so every ring is the spectrum of its moment; the bass sends long rings, the mids short ones.
//   - The figure: grooves and drops raise standing waves round the badge (Faraday waves, N-fold, N from the seed),
//     and the light on the floor falls into their lattice. In the song's second half the liquid finds another
//     symmetry (N + 2, wrapped into 5..8), so a later drop draws a figure of its own.
//   - The drop: one great ring of liquid leaves the badge.
//   - The clock: a drop of clear liquid floats round the badge once a song; its lens focuses the lamp to a point.

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }

// Glasswing's turn about the grey axis: a family of colours round the cover's own hue.
vec3 tint(vec3 c, float angle){
    vec3 axis = vec3(0.57735027);
    vec3 v = c * cos(angle) + cross(axis, c) * sin(angle) + axis * dot(axis, c) * (1.0 - cos(angle));
    v = max(v, vec3(0.0));
    return v / max(0.045, 0.70 * max(v.r, max(v.g, v.b)) + 0.66 * luma(v));
}

const float R0 = 0.38;      // the badge's resting radius (badge space)
const float K = 1.6;        // how strongly the liquid bends the light onto the floor

// The sound of band f that left the badge's rim when the look's clock stood `back` behind now.
float carried(float f, float back, float lod){
    float age = clock_age(back);
    float v = specSoft(f, min(age, 4.25) / 4.267, lod);
    return mix(v, specSoft(f, 0.6, 5.0), smoothstep(3.2, 4.2, age));
}

// The spectrum at f (0 = bass .. 1 = treble) as a rounded line: NC broad bands joined by a cubic B-spline (Default v3's
// way), mirrored past both ends so the figure crosses its two axes without a kink. The liquid turns every small
// wrinkle of a line into a fold of light, so it must be round.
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

// The slope of the liquid's surface at x (its gradient, scaled).
vec2 slopes(vec2 x, float lift, float drop, float N){
    float r = length(x), th = atan(x.x, x.y);
    vec2 er = x / max(r, 1e-4), et = vec2(er.y, -er.x);
    float s = max(r - R0, 0.0);
    float start = smoothstep(0.0, 0.03, s);
    float dr = 0.0, dt = 0.0;
    float clk = u_clock;
    float band = 0.04 + 0.38 * (1.0 - cos(th));                // the band of this direction: bass at the top (smooth there and at the bottom)

    // The equalizer: a mound round the badge, A exp(-s / w), each direction as high as its band.
    {
        float lev = spectrumAt(abs(th) / PI);
        float bass = pow(sat((specSoft(0.10, 0.0, 3.2) - 0.15) / 0.85), 1.4);
        float A = 0.0022 + 0.030 * (0.30 * bass + 0.70 * pow(sat((lev - 0.12) / 0.83), 1.5)) + 0.010 * u_kick * u_big;
        float w = 0.05;
        dr -= A / w * exp(-s / w) * start;
    }

    // The rings: each direction carries its band as it was when the ring set out. A build holds its breath.
    float fall = exp(-s / 1.6) / sqrt(1.0 + 2.5 * s) * start * (1.0 - 0.6 * u_build);
    {
        float k = TAU / 0.17, v = 0.46;
        float lev = carried(band, s / v, 1.8 + u_soft);
        float env = pow(sat((lev - 0.18) / 0.78), 1.5);
        dr += 0.020 * (0.5 + 0.5 * lift) * (1.0 - 0.3 * drop) * env * fall * sin(k * (s - v * clk));
    }
    {   // the mids: short ripples, the lace in the light
        float k = TAU / 0.085, v = 0.32;
        float lev = carried(0.48, s / v, 2.0 + u_soft);
        float env = pow(sat((lev - 0.30) / 0.65), 1.6);
        dr += 0.0055 * (0.3 + 0.7 * lift) * (1.0 - 0.4 * drop) * env * fall * sin(k * (s - v * clk));
    }
    {   // the bass: long rings all round
        float k = TAU / 0.30, v = 0.40;
        float lev = carried(0.09, s / v, 2.2 + u_soft);
        float env = pow(sat((lev - 0.15) / 0.80), 1.6);
        dr += 0.036 * (0.55 + 0.45 * lift) * env * fall * sin(k * (s - v * clk));
    }

    // The figure: standing waves round the badge (Faraday waves), N-fold, each as loud as its band; the second half
    // of the song has its own symmetry, faded over from the first across a tenth of the song.
    const vec4 M[3] = vec4[3](vec4(0.14, 1.0, 10.0, 0.050), vec4(0.42, 2.0, 18.0, 0.026), vec4(0.66, 3.0, 29.0, 0.012));
    float form = (0.10 + 0.80 * lift + 0.55 * drop) * (1.0 - 0.75 * u_build);
    float later = smoothstep(0.55, 0.65, progress());
    float c = 0.74 + 0.05 * drop, wb = 0.40 + 0.08 * drop;
    float B = bell((r - c) / wb) * start;
    float dB = -2.0 * (r - c) / sq(wb) * B;
    for (int h = 0; h < 2; ++h){
        float share = h == 0 ? 1.0 - later : later;
        if (share < 0.001) continue;
        float Nh = h == 0 ? N : 5.0 + mod(N - 3.0, 4.0);
        for (int m = 0; m < 3; ++m){
            vec4 q = M[m];
            float lev = specSoft(q.x, 0.05, 4.4);
            float a = q.w * pow(sat((lev - 0.25) / 0.70), 1.6) * form * share;
            float n = q.y * Nh, k = q.z;
            float ang = n * th + float(m) * 1.3 + 0.7 * float(h) + (m == 1 ? -0.05 : 0.04) * clk;
            float rr = k * (r - R0);
            dr += a * cos(ang) * (dB * cos(rr) / k - B * sin(rr));
            dt -= a * B * cos(rr) * n / (k * max(r, 0.1)) * sin(ang);
        }
    }

    // A quiet pool is never quite still: slow N-fold swells drift round, and the light on the floor with them.
    {
        float a = 0.024 * (1.0 - 0.6 * drop), k = 7.0, n = N;
        float B = bell((r - 0.95) / 0.62) * start;
        float ang = n * th + 0.045 * u_time + TAU * u_seed;
        float rr = k * (r - R0) - 0.16 * u_time;
        dr -= a * B * cos(ang) * sin(rr);
        dt -= a * B * cos(rr) * n / (k * max(r, 0.1)) * sin(ang);
    }

    // The drop: one great ring of liquid leaves the badge (its ring, hit_rings).
    float e = 0.01, xr = s / 1.15;
    dr += 0.07 * (hit_rings(xr + e) - hit_rings(xr - e)) / (2.0 * e) * start;

    // Never quite still: a long slow swell.
    dr += 0.005 * sin(7.0 * s - 0.5 * clk + 1.7 * sin(0.21 * u_time)) * start;
    return er * dr + et * dt;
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

vec4 scene(vec2 p, vec2 uv){
    float scale = u_disc0 / 0.38, px = 2.0 / (u_res.y * scale);
    vec2 x = (p - u_disc.xy) / scale;
    float r = length(x), R = u_disc.z / scale;
    float lift = smoothstep(0.0, 1.0, u_energy);
    float N = 5.0 + floor(u_seed * 3.999);

    float warm = smoothstep(0.0, 0.52, C_MID.r - C_MID.b);
    vec3 ink = tint(C_MID, -0.04);
    vec3 rim = tint(C_MID + 0.14 * C_HI, mix(-0.42, 0.10, warm));
    vec3 deep = tint(C_MID + 0.48 * C_LOW, mix(0.77, -0.81, warm));
    vec3 fire = tint(C_MID, mix(3.04, 3.69, warm));

    // The slope and how it changes (a pixel either way): the light it gathers.
    float e = 0.0016;
    vec2 D = slopes(x, lift, u_drop, N);
    vec2 Gx = (slopes(x + vec2(e, 0.0), lift, u_drop, N) - slopes(x - vec2(e, 0.0), lift, u_drop, N)) / (2.0 * e);
    vec2 Gy = (slopes(x + vec2(0.0, e), lift, u_drop, N) - slopes(x - vec2(0.0, e), lift, u_drop, N)) / (2.0 * e);

    // Caustics: the light lands focused or spread, 1 / |det J|. Shorter waves of light bend a little more, so every
    // line has a fringe (three of the look's colours stand in for the rainbow).
    vec3 light = vec3(0.0);
    float peak = 0.0, white = 0.0;
    for (int i = 0; i < 3; ++i){
        float k = K * (1.0 + (0.10 + 0.05 * u_drop) * float(i));
        float det = (1.0 - k * Gx.x) * (1.0 - k * Gy.y) - k * k * Gx.y * Gy.x;
        float fd = fwidth(det);                                   // a line thinner than a pixel is spread over it
        float I = 1.0 / sqrt(det * det + 0.0016 + 0.5 * fd * fd);
        vec3 col = i == 0 ? mix(rim, fire, 0.40) : i == 1 ? ink : deep;
        light += col * pow(I, 1.3);
        white += pow(I, 1.3);
        peak = max(peak, I);
    }
    light = light / 3.0 + C_HOT * 0.012 * sq(max(peak - 6.0, 0.0));
    white /= 3.0;

    // The clock: a floating drop, once round from the top. Its lens gathers the lamp to a point and leaves a ring
    // of shadow round it on the floor, and it draws a fine wake behind it (the two arms at Kelvin's 19.5 degrees).
    float a = TAU * progress();
    vec2 nrm = vec2(sin(a), cos(a)), tng = vec2(nrm.y, -nrm.x);
    vec2 b = 0.93 * nrm;
    float bd = length(x - b);
    light *= 1.0 - 0.75 * bell((bd - 0.016) / 0.010);
    float behind = -dot(x - b, tng), aside = abs(dot(x - b, nrm));
    float arm = bell((aside - 0.354 * behind) / (0.0022 + 0.5 * px)) * step(0.0, behind) * exp(-behind / 0.07) * smoothstep(0.004, 0.02, behind);
    light += mix(ink, fire, 0.5) * 3.0 * arm;
    white *= 1.0 - 0.75 * bell((bd - 0.016) / 0.010);

    // The lamp lights the middle of the pool; the corners stay in the dark. The cover keeps its own colours under the
    // lamp (a pale one is held lower, or the whole pool turns to haze); the gathered light carries the look's.
    float spot = (0.30 + 0.70 * bell(r / 1.25)) * (1.0 + 0.22 * u_drop);    // and burns brighter in a drop
    float pale = smoothstep(0.14, 0.34, art_mean());
    vec3 art = floorArt(p + 0.5 * D * scale, r) * (1.3 - 0.5 * pale);
    vec3 c = C_BG * 0.25 + (art * mix(vec3(white), light, 0.35) + 0.020 * (0.6 + 0.4 * lift) * light) * spot;
    c += mix(fire, vec3(1.0), 0.45) * (2.6 * bell(bd / (0.0042 + 0.6 * px)) + 0.10 * glow(bd, 0.016));

    // The meniscus: the liquid climbs the badge's edge and catches the light all round.
    float men = r - R;
    c += mix(ink, C_HOT, 0.3) * (bell((men - 0.004) / (0.0018 + 0.5 * px)) * (0.6 + 0.5 * u_kick * u_big) + 0.06 * glow(max(men, 0.0), 0.02));

    if (u_badge_light == 2 && r < R - 2.0 * px) return vec4(meter(x / R, 1.0), 1.0);
    return vec4(c, 1.0);
}
