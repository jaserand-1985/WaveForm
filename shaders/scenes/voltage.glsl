/* meta
{"title": "Voltage", "family": "channel", "roles": ["pick"], "energy": 2, "mood": [0.62, 0.42], "demo_palette": "static",
 "disc_art": "emblem", "disc_light": true, "disc": [0.0, 0.0, 0.36], "rings": ["none"], "ring_soft": 0.6,
 "kick_light": 1.0, "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0},
 "post": {"bloom": 0.85, "threshold": 0.9, "vignette": 0.55}}
*/
// voltage -- the badge is the top load of a singing Tesla coil, and the song plays it. Modelled on real discharges:
//   - Shape: every spark is a channel of straight pieces with kinks at every scale, the angle about the same at each
//     (the tortuosity of sparks and lightning), forking as it goes; each branch leaves at an angle and bends back to
//     follow the field outward, carries a share of the current, and the current thins toward every tip. White-hot
//     cores, the blue-violet glow of air that is breaking down round them.
//   - Time: a coil fires again and again, and every firing throws a new set of sparks; a camera catches one set a
//     frame, so the picture crackles frame to frame as real footage does. Nothing in a spark is smoothed over time.
//   - The music: a spark stands where its band's direction is (bass at the top, the same both sides) and is as long
//     as the square root of that band's power, as a Tesla coil's spark grows with its power; longer sparks carry more
//     current; highs bring more of them; silence leaves only the corona. Each frame's sparks are as strong as the
//     music's own waveform is in that frame's 43 ms against the moments round it.
//   - Kicks fire a bolt toward where the music is loudest; in a drop it is lightning to the frame's edges, the same
//     channel through its return stroke and the strokes after it (the flicker in the thin core, the glow following
//     the kick smoothly: a wide light that flickers is a strobe), a new channel each kick, five at the drop's first.
//     While a bolt carries the charge the streamers shrink.
//   - A build pushes more power in: longer streamers, the corona on the rim swelling white-violet.
//   - The air glows softly round the coil with what it is doing (smoothed); the cover hangs dim and soft behind.
//   - The clock: a small ball of lightning drifting once round from the top, never quite still.

#define PX (2.0 / u_res.y)
float sq(float x){ return x * x; }
float wrapPi(float a){ return a - TAU * floor((a + PI) / TAU); }

// ---- the music
float shaped(float v){ return pow(sat((v - 0.10) / 0.85), 1.3); }
float bandF(float th){ return 0.05 + 0.72 * min(abs(th), PI) / PI; }          // bass at the top, the same both sides
float levelAt(float th, float lod){ return shaped(specSoft(bandF(th), 0.0, lod + u_soft)); }
float loudness(float age){
    float a = min(age, 4.2) / 4.267;
    return (specSoft(0.15, a, 4.0) + specSoft(0.45, a, 4.0) + specSoft(0.75, a, 4.0)) / 3.0;
}

// ---- the shape of a discharge
// A random function of straight pieces between random values at the integers, -1..1, and its slope; 0 at x = 0.
vec2 pl(float x, float seed){
    float i = floor(x), f = x - i;
    float a = i == 0.0 ? 0.5 : hash11(i + seed), b = hash11(i + 1.0 + seed);
    return vec2(mix(a, b, f) * 2.0 - 1.0, 2.0 * (b - a));
}
// The sideways wander of a discharge u along its way (u >= 0), and its slope: straight pieces with kinks at every
// scale, about the same angle at each (the tortuosity of real sparks and lightning). scale: the size of its largest
// kinks against a long spark's.
vec2 kinks(float u, float seed, int oct, float scale){
    vec2 s = vec2(0.0);
    float F = 2.6 / scale, A = 0.13 * scale;
    for (int k = 0; k < 5; k++){
        if (k >= oct) break;
        vec2 n = pl(u * F, seed + 1009.0 * float(k));
        s += A * vec2(n.x, n.y * F);
        F *= 2.75; A *= 0.364;
    }
    return s;
}

// a lit channel at distance d with current I: a white-hot core, a tight glow and a wide one. The glows are times
// g_glow: a lightning stroke's flicker is in its thin core, its glow follows the kick smoothly (a wide light that
// flickers is a strobe).
float g_glow = 1.0;
void addLight(inout vec3 acc, float d, float I){
    float wc = max(0.6 * PX, 0.0013 * sqrt(I));
    acc.x += I * exp(-sq(d / wc));
    acc.y += I * g_glow * 0.0055 * 0.0055 / (d * d + 0.0055 * 0.0055);
    acc.z += I * g_glow * 0.03 * 0.03 / (d * d + 0.03 * 0.03) * smoothstep(0.16, 0.08, d);
}

// One discharge leaving the rim at angle th0, tilted (tb: the tangent of its angle off straight out), L long, carrying
// current I; the pixel is u out from the rim and lat round from th0's line. It forks: nb branches, each leaving at an
// angle and bending back toward the field (straight out), carrying a share of the current; the current thins toward
// every tip.
void discharge(inout vec3 acc, float u, float lat, float L, float I, float tb, float seed, float scale, int oct, int nb){
    if (u < -0.03 || u > L + 0.10) return;
    float uc = clamp(u, 0.0, L);
    vec2 k = kinks(uc, seed, oct, scale);
    float w = tb * uc + k.x, sl = tb + k.y;
    float d = abs(lat - w) / sqrt(1.0 + sl * sl);
    d = length(vec2(d, max(u - L, 0.0) + max(-u, 0.0)));
    float a = uc / L;
    float Ia = I * (1.0 - 0.8 * pow(a, 1.4));
    addLight(acc, d, Ia);
    for (int b = 0; b < 7; b++){
        if (b >= nb) break;
        float fb = float(b);
        float bs = seed + 37.0 * (fb + 1.0);
        float ub = L * (0.10 + 0.82 * hash11(bs + 3.0));
        float s = u - ub;
        float lb = (L - ub) * (0.25 + 0.6 * hash11(bs + 5.0)) + 0.012;
        if (s < -0.02 || s > lb + 0.08) continue;
        float sc = clamp(s, 0.0, lb);
        vec2 kp = kinks(ub, seed, oct, scale);
        float wp = tb * ub + kp.x, slp = tb + kp.y;
        float ta = (hash11(bs + 7.0) < 0.5 ? -1.0 : 1.0) * (0.5 + 0.8 * hash11(bs + 11.0));
        float D = 0.03 + 0.10 * hash11(bs + 13.0) * scale;
        float bend = exp(-sc / D);
        vec2 kb = kinks(sc, bs * 7.0 + 101.0, max(oct - 1, 1), 0.55 * scale);
        float wb = wp + (slp + ta) * D * (1.0 - bend) + kb.x;
        float slb = (slp + ta) * bend + kb.y;
        float db = abs(lat - wb) / sqrt(1.0 + slb * slb);
        db = length(vec2(db, max(s - lb, 0.0) + max(-s, 0.0)));
        float Ib = I * (1.0 - 0.8 * pow(ub / L, 1.4)) * (0.22 + 0.3 * hash11(bs + 17.0)) * (1.0 - 0.85 * pow(sc / lb, 1.2));
        addLight(acc, db, Ib);
    }
}

// the cover far behind, dim (the Default looks' backdrop)
vec3 cover_back(vec2 p, float r){
    vec2 extent = vec2(u_res.x / u_res.y, 1.0);
    vec2 drift = 0.008 * vec2(sin(0.031 * u_time + 4.0 * u_seed), cos(0.023 * u_time + 9.0 * u_seed));
    float zoom = 0.95 * (1.0 + 0.010 * sin(0.045 * u_time + TAU * u_seed) + 0.012 * u_energy);
    vec2 c = (p - drift) / zoom, e = extent - abs(c);
    float m = smoothstep(0.0, 0.52, e.x) * smoothstep(0.0, 0.44, e.y);
    vec3 pic = art_soft(c * 0.5 / extent + 0.5, 3.0 + 1.0 * (1.0 - smoothstep(0.44, 1.2, r)));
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

    // ---- the badge: the top load, lit at its rim by the corona (behind the disc: its light map)
    if (r < R - 2.0 * PX){
        if (u_badge_light == 0) return vec4(0.0, 0.0, 0.0, 1.0);
        vec2 qb = x / R;
        float lit = smoothstep(0.85, 0.99, length(qb)) * (0.15 + 0.35 * lift + 0.8 * build);
        if (u_badge_light == 2) return vec4(meter(qb, 1.0 + lit), 1.0);
        float tintb = smoothstep(-0.6, 0.6, qb.x);
        return vec4(1.0 + lit, 0.16 * lit * (1.0 - tintb), 0.16 * lit * tintb, 1.0);
    }

    float u = r - R;
    vec3 acc = vec3(0.0);

    // the strike's envelope (below), needed first: while a bolt carries the charge the streamers shrink
    float big = drop + (1.0 - drop) * 0.45 * u_big;
    float age = -0.18 * log(max(u_kick, 1e-4));
    float re = exp(-age / 0.02) + 0.8 * exp(-sq((age - 0.06) / 0.012)) + 0.5 * exp(-sq((age - 0.12) / 0.015));
    float env = u_kick * (1.0 - (0.2 + 0.25 * drop) * (1.0 - min(re, 1.0)));

    // ---- the streamers: the coil fires again and again, and every firing throws a new set of sparks; a camera catches
    // one set a frame. A spark stands where its band's direction is (bass at the top) and is as long as the square
    // root of that band's power (a Tesla coil's spark grows so with its power); the longer ones carry more current;
    // highs bring more of them; silence none. The coil is driven by the music's own waveform: each frame's sparks are
    // as strong as the sound is in the frame's 43 ms against the moments round it.
    float tf = floor(u_time / u_dt + 0.5);
    float setIdx = tf;
    float sseed = floor(hash11(setIdx) * 65536.0) * 64.0;
    float wNear = 0.0, wAll = 0.0;
    for (int k = 0; k < 8; k++){
        float xk = 0.06 + 0.88 * (float(k) + 0.5) / 8.0;
        vec2 wv = wave(xk);
        float e = 0.5 * (wv.x * wv.x + wv.y * wv.y);
        wAll += e;
        if (k >= 2 && k <= 5) wNear += e;
    }
    float drive = clamp(sqrt(wNear / 4.0) / max(sqrt(wAll / 8.0), 1e-3), 0.6, 1.4);
    float dens = 0.55 + 0.45 * smoothstep(0.03, 0.4, u_high);
    float Lmax = (0.36 + 0.26 * lift + 0.28 * drop) * (1.0 + 0.35 * build) * (1.0 - 0.35 * env * big);
    const int NS = 14;
    for (int c = 0; c < NS; c++){
        float fc = float(c);
        float cs = sseed + 8.0 * fc;
        float th0 = TAU * (fc + hash11(cs)) / float(NS);
        float lat = r * wrapPi(th - th0);
        if (abs(lat) > 0.45 * Lmax + 0.12) continue;
        float lv = levelAt(th0, 1.2);
        float power = lv * (0.60 + 0.40 * lift) + 0.35 * build * (0.3 + lv) + 0.25 * drop * lv;
        if (hash11(cs + 1.0) > smoothstep(0.012, 0.14, power) * dens) continue;
        float hl = hash11(cs + 2.0);
        float L = Lmax * sqrt(power) * (0.30 + 0.70 * hl * hl) + 0.02;
        if (u > L + 0.10) continue;
        float I = (0.35 + 0.65 * power) * (0.45 + 0.55 * hl) * (0.75 + 0.25 * hash11(cs + 3.0)) * (1.0 - 0.35 * build) * drive;
        float tb = (hash11(cs + 4.0) - 0.5) * 0.9;
        float scale = clamp(L / 0.55, 0.3, 1.3);
        int nb = 2 + int(5.0 * hash11(cs + 5.0) * (0.3 + 0.7 * hl));
        discharge(acc, u, lat, L, I, tb, floor(hash11(cs + 6.0) * 65536.0) * 64.0, scale, 4, nb);
    }

    // ---- the strikes: a kick fires a bolt (in a drop, lightning out to the frame's edges); the same channel through its
    // return stroke and the strokes after it, a new one each kick. The kick's moment, from the kick impulse
    // (u_kick = e^(-age / 0.18) for a full kick): it stays the same while the impulse dies away.
    if (u_kick * big > 0.02 || u_impact > 0.02){
        float kf = floor((tf * u_dt - age) * 60.0 + 0.5);
        int n = drop > 0.5 ? 2 : 1;
        if (u_impact > 0.05) n = 5;
        for (int s = 0; s < 5; s++){
            if (s >= n) break;
            float ss = floor(hash11(kf * 5.0 + float(s)) * 65536.0) * 64.0;
            // the bolt goes where the music is loudest of three tries
            float best = -1.0, th0 = 0.0;
            for (int t = 0; t < 3; t++){
                float a = TAU * hash11(ss + float(t));
                float l = levelAt(a, 1.5) + 0.2 * hash11(ss + 9.0 + float(t));
                if (l > best){ best = l; th0 = a; }
            }
            float lat = r * wrapPi(th - th0);
            float L = mix(0.35 + 0.45 * u_big, 1.75 + 0.5 * hash11(ss + 20.0), drop);
            if (abs(lat) > 0.5 * L + 0.2) continue;
            float Is = (2.2 + 1.5 * hash11(ss + 21.0)) * big;
            float I = Is * max(env, 0.8 * u_impact * (1.0 - 0.15 * float(s)));
            g_glow = max(u_kick, 0.8 * u_impact) * Is / max(I, 1e-4) * 0.8;
            float tb = (hash11(ss + 22.0) - 0.5) * 0.6;
            discharge(acc, u, lat, L, I, tb, floor(hash11(ss + 23.0) * 65536.0) * 64.0, clamp(L / 0.55, 0.5, 2.2), 5, 6);
        }
    }

    g_glow = 1.0;

    // ---- the corona: the charge on the rim, a fine violet fuzz that flickers; brightest as a build gathers
    float V = 0.12 + 0.35 * lift + 1.1 * build + 0.3 * drop;
    float fuzz = 0.55 + 0.45 * hash11(floor((th / TAU + 0.5) * 360.0) + sseed);
    float corona = V * fuzz * exp(-max(u, 0.0) / (0.010 + 0.012 * build));

    // ---- the air: dark, lit softly round the badge by what the coil is doing (smooth: a wide light that flickers is
    // a strobe)
    float P = (0.15 + 0.85 * lift) * smoothstep(0.05, 0.6, loudness(0.15)) + 0.5 * build + 0.6 * drop;
    vec2 hp = x * 1.2 + vec2(0.0, -0.012 * u_time);
    float hz = fbm(hp + 0.5 * vec2(fbm(hp * 0.8 + 0.02 * u_time), fbm(hp * 0.8 + 5.0)));
    float amb = P * exp(-u / 0.40) * (0.4 + 0.9 * hz);

    // ---- the song's clock: a small ball of lightning, once round from the top, never quite still
    float aClk = TAU * progress();
    vec2 cpos = 0.93 * vec2(sin(aClk), cos(aClk)) + 0.012 * vec2(sin(0.7 * u_time + 1.0), cos(0.53 * u_time + 2.0));
    float dc = length(x - cpos);
    float orb = (0.85 + 0.15 * hash11(setIdx + 77.0)) * (1.1 * exp(-sq(dc / 0.0045)) + 0.08 * 0.02 * 0.02 / (dc * dc + 0.02 * 0.02));

    vec3 cCore = vec3(0.93, 0.92, 1.0);
    vec3 cGlow = vec3(0.60, 0.50, 1.0);
    vec3 cHalo = vec3(0.62, 0.40, 1.0);
    vec3 col = cover_back(p, r) * (0.8 + 0.4 * P) + C_BG * 0.010;
    col += cHalo * amb * 0.035;
    col += cHalo * acc.z * 0.04 + cGlow * acc.y * 0.55 + cCore * acc.x * 4.5;
    col += cGlow * corona * 0.9;
    col += mix(cCore, cGlow, 0.4) * orb;
    return vec4(col, 1.0);
}
