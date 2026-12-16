/* meta
{"title": "Voltage", "family": "channel", "roles": ["pick"], "energy": 2, "mood": [0.62, 0.42], "demo_palette": "static",
 "disc_art": "emblem", "disc_light": true, "disc": [0.0, 0.0, 0.36], "rings": ["none"], "ring_soft": 0.6,
 "kick_light": 1.0, "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0},
 "post": {"bloom": 0.85, "threshold": 0.9, "vignette": 0.5}}
*/
// voltage -- the badge is the top load of a singing Tesla coil, and the song plays it. Modelled on real discharges:
//   - Shape: every spark is a channel of straight pieces with kinks at every scale, the angle about the same at each
//     (the tortuosity of sparks and lightning), forking as it goes; each branch leaves at an angle and bends back to
//     follow the field outward, carries a share of the current, and the current thins toward every tip. White-hot
//     cores, the blue-violet glow of air breaking down round them, a little of the song's own colour in it.
//   - The streamers: a coil fires again and again and a spark re-uses its hot channel, so each one lives a frame or
//     two, keeps its path and grows outward, then a new one takes its place. Small on average, whatever the volume:
//     the energy is in the hits. A spark stands where its band's direction is (bass at the top, the same both sides),
//     as long as the square root of its band's power (as a coil's spark grows with its power), and jumps out further
//     the moment its band hits (electricity is peaky); highs bring more of them, silence none; each frame's are as
//     strong as the music's own waveform is in its 43 ms against the moments round it.
//   - The kicks: each throws a quick, big arc toward where the music is loudest, half to three quarters of the way to
//     the frame's edge by how hard it hits, gone in about a fifth of a second; the return stroke and the strokes after
//     it flicker in its thin core, its light follows the kick smoothly. A drop's first hit throws four.
//   - Loud enough, sparks reach the frame's edge, a grounded cage round the coil, and become plasma: an arc that stays,
//     hot and thick, writhing slowly, bowed up by its own heat, a bright splash where it lands; now and then, on a hit,
//     it strikes a new path. One at a loud part, two or three in a drop; short of the edge it is a long streamer reaching.
//   - Behind it all, far off, a kick sometimes lights a soft bolt in the dark that dies away slowly.
//   - The light: the arcs are the only light. The cover hangs dim behind and is lit where they are; the badge is
//     dimmed and lit from the side its sparks stand on (its own equalizer still glows), the rim where a spark roots.
//   - The clock: a small hot spot crawling once round the badge's rim from the top, crackling.

#define PX (2.0 / u_res.y)
float sq(float x){ return x * x; }
float wrapPi(float a){ return a - TAU * floor((a + PI) / TAU); }
vec2 dirOf(float th){ return vec2(sin(th), cos(th)); }                       // th from straight up, clockwise
// how far the frame's edge is from c along the unit direction d
float toEdge(vec2 c, vec2 d){
    vec2 e = vec2(u_res.x / u_res.y, 1.0);
    vec2 t = (e - sign(d) * c) / max(abs(d), vec2(1e-4));
    return min(t.x, t.y);
}

// ---- the music
float shaped(float v){ return pow(sat((v - 0.10) / 0.85), 1.3); }
float bandF(float th){ return 0.05 + 0.72 * min(abs(th), PI) / PI; }          // bass at the top, the same both sides
float levelAt(float th, float lod, float age){ return shaped(specSoft(bandF(th), age / 4.267, lod + u_soft)); }
// how far a band has just risen: its hit, 0..1
float riseAt(float th, float age){
    float f = bandF(th);
    return smoothstep(0.08, 0.32, specSoft(f, age / 4.267, 1.0) - specSoft(f, (age + 0.09) / 4.267, 1.5));
}
float lowAt(float age){ return specSoft(0.10, max(age, 0.0) / 4.267, 0.5); }

// ---- the light: the arcs are the only light there is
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
float g_Eb = 0.0, g_Ebg = 0.0;   // light on the badge, on the backdrop
void light(vec2 a, vec2 b, float I, float h){
    if (g_in) g_Eb += I * lineLight(g_p, a, b, 0.10);
    else g_Ebg += I * lineLight(g_p, a, b, h);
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
// g_glow: a stroke's flicker is in its thin core, its glow follows the kick smoothly (a wide light that flickers is a
// strobe). g_wide: a far bolt's core is soft.
// d: the distance to the channel; dv: the sideways offset, a little more on its steep pieces but smooth across
// every kink (the glows read it: the true distance changes its slope at each kink and draws a comb in a wide glow).
float g_glow = 1.0, g_wide = 1.0;
void addLight(inout vec3 acc, float d, float dv, float I){
    float wc = max(0.6 * PX, 0.0013 * sqrt(I)) * g_wide;
    acc.x += I * exp(-sq(d / wc));
    acc.y += I * g_glow * 0.0055 * 0.0055 / (dv * dv + 0.0055 * 0.0055);
    acc.z += I * g_glow * 0.03 * 0.03 / (dv * dv + 0.03 * 0.03) * smoothstep(0.16, 0.08, dv);
}

// One discharge leaving its root along u, tilted (tb: the tangent of its angle off straight out), its shape that of
// one L long, Lv of it there so far (a spark grows along the path it keeps), carrying current I; the pixel is u along
// and lat across. It forks: nb branches, each leaving at an angle and bending back toward the field (straight out),
// carrying a share of the current; the current thins toward every tip.
void discharge(inout vec3 acc, float u, float lat, float L, float Lv, float I, float tb, float seed, float scale, int oct, int nb){
    if (u < -0.03 || u > Lv + 0.10) return;
    float uc = clamp(u, 0.0, Lv);
    vec2 k = kinks(uc, seed, oct, scale);
    float w = tb * uc + k.x, sl = tb + k.y;
    float off = max(u - Lv, 0.0) + max(-u, 0.0);
    float d = length(vec2(abs(lat - w) / sqrt(1.0 + sl * sl), off));
    addLight(acc, d, length(vec2(lat - w, off)), I * (1.0 - 0.8 * pow(uc / Lv, 1.4)));
    for (int b = 0; b < 7; b++){
        if (b >= nb) break;
        float bs = seed + 37.0 * (float(b) + 1.0);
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
        vec2 kb = kinks(sc, bs * 7.0 + 101.0, max(oct - 1, 1), 0.55 * scale);
        float wb = wp + (slp + ta) * D * (1.0 - bend) + kb.x;
        float slb = (slp + ta) * bend + kb.y;
        float ob = max(s - lb, 0.0) + max(-s, 0.0);
        float db = length(vec2(abs(lat - wb) / sqrt(1.0 + slb * slb), ob));
        float Ib = I * (1.0 - 0.8 * pow(ub / Lv, 1.4)) * (0.22 + 0.3 * hash11(bs + 17.0)) * (1.0 - 0.85 * pow(sc / lb, 1.2));
        addLight(acc, db, length(vec2(lat - wb, ob)), Ib);
    }
}

// A connected arc from the badge's rim at a to the frame's edge at b, carrying I: plasma. The channel stays (its kinks
// are the strike's, seed ep); it writhes slowly, pinned at both ends, and its own heat bows it upward. A thick hot core,
// a wide sheath, a hot spot where it roots and a splash where it lands.
void plasmaArc(inout vec3 acc, vec2 p, vec2 a, vec2 b, float I, float seed, float ep, float tf){
    vec2 ab = b - a;
    float len = max(length(ab), 1e-3);
    vec2 t = ab / len, n = vec2(-t.y, t.x), ap = p - a;
    float s = dot(ap, t), lat = dot(ap, n);
    float db = length(p - b);
    // the splash where it lands: a hot spot on the cage and a few short sparks thrown back off it, new every frame
    acc.x += I * 0.9 * exp(-sq(db / 0.007));
    acc.y += I * 0.6 * 0.012 * 0.012 / (db * db + 0.012 * 0.012);
    if (db < 0.12){
        for (int k = 0; k < 3; k++){
            float ss = floor(hash11(tf * 5.0 + float(k) + seed) * 65536.0) * 64.0;
            float th = atan(-t.x, -t.y) + (hash11(ss) - 0.5) * 2.4;
            vec2 d = dirOf(th), q = p - b;
            float Ls = 0.015 + 0.045 * hash11(ss + 1.0);
            discharge(acc, dot(q, d), dot(q, vec2(-d.y, d.x)), Ls, Ls, I * (0.25 + 0.25 * hash11(ss + 2.0)), 0.0, ss + 3.0, 0.12, 3, 1);
        }
    }
    if (s < -0.30 || s > len + 0.30 || abs(lat) > 0.12 * len + 0.34) return;
    float sc = clamp(s, 0.0, len), x = sc / len;
    float pin = sin(PI * x), dpin = PI / len * cos(PI * x);
    // slow writhing: three waves along it, drifting each its own way
    float w = 0.0, dw = 0.0;
    for (int k = 0; k < 3; k++){
        float fk = float(k);
        float F = PI * (1.4 + 1.7 * fk + hash11(seed + fk)) / len;
        float A = len * 0.040 / (1.0 + 1.4 * fk);
        float ph = TAU * hash11(seed + 7.0 + fk) + u_time * (0.30 + 0.28 * fk) * (hash11(seed + 13.0 + fk) < 0.5 ? -1.0 : 1.0);
        w += A * sin(F * sc + ph);
        dw += A * F * cos(F * sc + ph);
    }
    float bow = n.y * len * 0.07 * (0.75 + 0.25 * sin(0.27 * u_time + TAU * hash11(seed + 21.0)));   // heat rises
    vec2 kk = kinks(sc, ep, 4, 0.50);                        // the jagged path the strike burned, kept while it lasts
    float W = pin * (w + bow + kk.x);
    float dW = dpin * (w + bow + kk.x) + pin * (dw + kk.y);
    float off = max(s - len, 0.0) + max(-s, 0.0);
    float d = length(vec2(abs(lat - W) / sqrt(1.0 + dW * dW), off));
    float dv = length(vec2(lat - W, off));
    // hot knots drifting slowly out along the channel: the current in it is not even
    float knot = 0.75 + 0.5 * vnoise(vec2(sc * 9.0 - 0.6 * u_time, seed * 0.001));
    float wc = 0.0032 * knot;
    acc.x += I * knot * exp(-sq(d / wc));
    acc.y += I * 0.011 * 0.011 / (dv * dv + 0.011 * 0.011);
    acc.z += I * 0.05 * 0.05 / (dv * dv + 0.05 * 0.05) * smoothstep(0.30, 0.10, dv);
    float da = length(p - a);
    acc.x += I * 0.7 * exp(-sq(da / 0.006));
}

// the cover far behind, dim (the Default looks' backdrop); the arcs light it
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

// a colour pulled to the luminance L: the song's hue at the brightness of the electric one it is mixed into
vec3 toLuma(vec3 c, float L){ c *= L / max(luma(c), 0.02); return c / max(1.0, max(c.r, max(c.g, c.b)) / 1.6); }

vec4 scene(vec2 p, vec2 uv){
    vec2 c = u_disc.xy, x = p - c;
    float r = length(x), R = u_disc.z;
    float th = atan(x.x, x.y);
    g_p = p;
    g_in = r < R - 2.0 * PX;
    if (g_in && u_badge_light == 0) return vec4(0.0, 0.0, 0.0, 1.0);
    float lift = smoothstep(0.0, 1.0, u_energy);
    float build = smoothstep(0.0, 1.0, u_build);
    float drop = u_drop;
    float tf = floor(u_time / u_dt + 0.5);
    float u = r - R;
    vec3 acc = vec3(0.0), accP = vec3(0.0), accB = vec3(0.0);

    // ---- the kick. Its moment, from the kick impulse (u_kick = e^(-age / 0.18) for a full kick): the same while the
    // impulse dies away. A weaker kick reads as an older one, so its arc is shorter-lived and dimmer: as hard as it hits.
    float v = -0.18 * log(max(u_kick, 1e-4));
    float kf = floor((tf * u_dt - v) * 60.0 + 0.5);
    float gK = smoothstep(0.24, 0.07, v) * step(0.02, u_kick);
    float re = exp(-v / 0.02) + 0.8 * exp(-sq((v - 0.05) / 0.012)) + 0.6 * exp(-sq((v - 0.11) / 0.014));
    float kickW = 0.25 + 0.75 * smoothstep(0.06, 0.35, u_big);                  // a calm part's kicks stay small
    float hk = sat(0.65 * smoothstep(0.08, 0.45, lowAt(v - 0.05) - lowAt(v + 0.05)) + 0.35 * smoothstep(0.08, 0.8, u_big));
    // ---- loud enough for long: sparks reach the cage
    float Pz = smoothstep(0.58, 0.86, max(u_energy, 0.92 * drop));

    // ---- the streamers: each lives a frame or two, keeps its path and grows outward (a coil re-uses the hot channel),
    // then a new one takes its place. Small on average; the moment its band hits it jumps out further.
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
    float Lscale = (1.0 + 0.30 * build) * (1.0 - 0.30 * Pz);
    float Lkick = 1.0 - 0.35 * gK * kickW;                                       // while a kick's arc carries the charge
    const int NS = 14;
    for (int ci = 0; ci < NS; ci++){
        float fc = float(ci);
        float ph = floor(hash11(fc + 4242.0) * 2.0);
        float blk = floor((tf + ph) * 0.5);
        float inb = tf + ph - 2.0 * blk;                                         // 0 or 1: its frame in a pair
        bool two = hash11(blk * 16.0 + fc + 77.0) < 0.62;                       // one spark for the pair, or one each
        float gen = two ? 2.0 * blk : 2.0 * blk + inb;
        float age = two ? inb * u_dt : 0.0;                                      // since it was born: the music it was born on
        float cs = floor(hash11(gen * 16.0 + fc) * 65536.0) * 64.0;
        float th0 = TAU * (fc + hash11(cs)) / float(NS);
        float lv = levelAt(th0, 1.2, age);
        float power = lv * (0.60 + 0.40 * lift) + 0.35 * build * (0.3 + lv) + 0.25 * drop * lv;
        if (hash11(cs + 1.0) > smoothstep(0.012, 0.14, power) * dens) continue;
        float hl = hash11(cs + 2.0);
        float pk = riseAt(th0, age);
        float Lf = ((0.38 + 0.06 * lift) * sqrt(power) * (0.30 + 0.70 * hl * hl) + 0.48 * pk * (0.35 + 0.65 * hl)) * Lscale + 0.02;
        float Lv = Lf * (two && inb < 0.5 ? 0.72 : 1.0) * Lkick;
        float I = (0.35 + 0.65 * power) * (0.45 + 0.55 * hl) * (0.75 + 0.25 * hash11(cs + 3.0)) * (1.0 - 0.35 * build)
                * drive * (1.0 + 0.5 * pk) * (two && inb > 0.5 ? 1.12 : 1.0);
        float tb = (hash11(cs + 4.0) - 0.5) * 0.9;
        vec2 d0 = dirOf(th0), a0 = c + R * d0;
        light(a0, a0 + Lv * (d0 + tb * vec2(d0.y, -d0.x)), 0.55 * I, 0.22);
        if (g_in) continue;
        float lat = r * wrapPi(th - th0);
        if (abs(lat) > 0.45 * Lf + 0.12 || u > Lv + 0.10) continue;
        int nb = 2 + int(5.0 * hash11(cs + 5.0) * (0.3 + 0.7 * hl));
        discharge(acc, u, lat, Lf, Lv, I, tb, floor(hash11(cs + 6.0) * 65536.0) * 64.0, clamp(Lf / 0.55, 0.3, 1.3), 4, nb);
    }

    // ---- the kicks' arcs: quick and big, toward where the music was loudest as it hit; one, two in a big moment
    if (gK > 0.0){
        int n = (u_big > 0.4 || drop > 0.5) ? 2 : 1;
        for (int s = 0; s < 2; s++){
            if (s >= n) break;
            float ss = floor(hash11(kf * 5.0 + float(s)) * 65536.0) * 64.0;
            float best = -1.0, th0 = 0.0;
            for (int t = 0; t < 3; t++){
                float a = TAU * hash11(ss + float(t));
                float l = levelAt(a, 1.5, v) + 0.2 * hash11(ss + 9.0 + float(t));
                if (l > best){ best = l; th0 = a; }
            }
            vec2 d0 = dirOf(th0), a0 = c + R * d0;
            float L = max((toEdge(c, d0) - R) * (0.5 + 0.25 * hk), 0.22);
            float tb = (hash11(ss + 22.0) - 0.5) * 0.6;
            float Is = (2.0 + 1.3 * hash11(ss + 21.0)) * kickW * (0.6 + 0.4 * hk);
            light(a0, a0 + L * (d0 + tb * vec2(d0.y, -d0.x)), Is * gK, 0.22);
            if (g_in) continue;
            float lat = r * wrapPi(th - th0);
            if (abs(lat) > 0.5 * L + 0.2) continue;
            float I = Is * gK * (0.55 + 0.45 * min(re, 1.0));
            g_glow = 0.8 * Is * gK / max(I, 1e-4);
            discharge(acc, u, lat, L, L, I, tb, floor(hash11(ss + 23.0) * 65536.0) * 64.0, clamp(L / 0.55, 0.5, 2.2), 5, 6);
        }
        g_glow = 1.0;
    }
    // a drop's first hit throws four, all round
    if (u_impact > 0.05){
        float ai = -0.5 * log(u_impact);
        float gi = smoothstep(0.30, 0.06, ai);
        float ri = exp(-ai / 0.02) + 0.8 * exp(-sq((ai - 0.05) / 0.012)) + 0.6 * exp(-sq((ai - 0.11) / 0.014));
        float df = floor((tf * u_dt - ai) * 60.0 + 0.5);
        for (int s = 0; s < 4; s++){
            if (gi <= 0.0) break;
            float ss = floor(hash11(df * 7.0 + float(s) + 3.0) * 65536.0) * 64.0;
            float th0 = TAU * (float(s) + 0.2 + 0.6 * hash11(ss)) / 4.0;
            vec2 d0 = dirOf(th0), a0 = c + R * d0;
            float L = (toEdge(c, d0) - R) * (0.62 + 0.13 * hash11(ss + 1.0));
            float tb = (hash11(ss + 2.0) - 0.5) * 0.6;
            float Is = (2.2 + 1.0 * hash11(ss + 3.0)) * u_big;
            light(a0, a0 + L * (d0 + tb * vec2(d0.y, -d0.x)), Is * gi, 0.22);
            if (g_in) continue;
            float lat = r * wrapPi(th - th0);
            if (abs(lat) > 0.5 * L + 0.2) continue;
            float I = Is * gi * (0.55 + 0.45 * min(ri, 1.0));
            g_glow = 0.8 * Is * gi / max(I, 1e-4);
            discharge(acc, u, lat, L, L, I, tb, floor(hash11(ss + 4.0) * 65536.0) * 64.0, clamp(L / 0.55, 0.5, 2.2), 5, 6);
        }
        g_glow = 1.0;
    }

    // ---- plasma: loud enough for long, a spark reaches the cage and the arc stays. Up to three, each from its own side;
    // short of the edge it is a long streamer reaching. A new path every several seconds of drumming, on a hit.
    for (int k = 0; k < 3; k++){
        float fk = float(k);
        float lo = k == 0 ? 0.0 : (k == 1 ? 0.40 : 0.75);
        float reach = smoothstep(lo, lo + 0.25, Pz);
        if (reach <= 0.0) continue;
        float ep = floor(u_kick_acc * 0.05 + hash11(fk + 31.0));                 // a new path on a hit, every several seconds of drumming
        float es = floor(hash11(ep * 3.0 + fk) * 65536.0) * 64.0;
        float thk = fk * TAU / 3.0 + 0.35 + (hash11(es) - 0.5) * 1.6 + 0.10 * sin(0.19 * u_time + TAU * hash11(es + 1.0));
        vec2 dk = dirOf(thk), a0 = c + R * dk;
        float thl = thk + (hash11(es + 2.0) - 0.5) * 0.5 + 0.06 * sin(0.13 * u_time + TAU * hash11(es + 3.0));
        vec2 dl = dirOf(thl), b0 = c + toEdge(c, dl) * dl;
        float conn = smoothstep(0.90, 1.0, reach);
        float Ip = (1.5 + 0.5 * Pz) * (1.0 + 0.4 * u_kick * kickW) * (0.94 + 0.12 * hash11(tf * 3.0 + fk));
        light(a0, mix(a0, b0, reach), Ip * (0.35 + 0.65 * conn), 0.22);
        if (g_in) continue;
        if (conn > 0.0) plasmaArc(accP, p, a0, b0, Ip * conn, es, es + 17.0, tf);
        if (conn < 1.0){
            vec2 t = normalize(b0 - a0), q = p - a0;
            float Ls = reach * length(b0 - a0);
            float ss = floor(hash11(floor(tf * 0.5) * 3.0 + fk + 50.0) * 65536.0) * 64.0;
            discharge(acc, dot(q, t), dot(q, vec2(-t.y, t.x)), Ls, Ls, 0.9 * Ip * (1.0 - conn), 0.0, ss, clamp(Ls / 0.55, 0.5, 2.2), 5, 5);
        }
    }

    // ---- far off: now and then a kick lights a soft bolt in the dark behind, which dies away slowly
    if (u_kick > 0.03 && !g_in){
        float bs = floor(hash11(kf * 3.0 + 1.0) * 65536.0) * 64.0;
        if (hash11(bs + 1.0) < 0.2 + 0.5 * smoothstep(0.05, 0.6, u_big)){
            float ang = TAU * hash11(bs + 2.0);
            vec2 da = dirOf(ang);
            vec2 a0 = c + (0.55 + 0.35 * hash11(bs + 3.0)) * toEdge(c, da) * da;
            float thb = ang + (hash11(bs + 4.0) < 0.5 ? 1.0 : -1.0) * (0.5 * PI + (hash11(bs + 5.0) - 0.5) * 1.2);
            vec2 db = dirOf(thb), q = p - a0;
            float Lb = 0.35 + 0.45 * hash11(bs + 6.0);
            float Ib = (0.8 + 0.5 * hash11(bs + 7.0)) * u_kick * (0.85 + 0.15 * min(re, 1.0)) * (0.5 + 0.5 * kickW);
            light(a0, a0 + Lb * db, 0.5 * Ib, 0.10);
            g_wide = 2.6;
            discharge(accB, dot(q, db), dot(q, vec2(-db.y, db.x)), Lb, Lb, Ib, 0.0, floor(hash11(bs + 8.0) * 65536.0) * 64.0, 0.5, 4, 5);
            g_wide = 1.0;
        }
    }

    // ---- the song's clock: a hot spot crawling once round the rim from the top, a few small sparks crackling off it
    float aT = TAU * progress();
    vec2 dT = dirOf(aT), pT = c + (R + 0.006) * dT;
    light(pT - 0.01 * dT, pT + 0.03 * dT, 0.8, 0.22);
    if (!g_in){
        float dt = length(p - pT);
        acc.x += 1.8 * exp(-sq(dt / 0.0042));
        acc.y += 0.9 * 0.010 * 0.010 / (dt * dt + 0.010 * 0.010);
        acc.z += 0.5 * 0.03 * 0.03 / (dt * dt + 0.03 * 0.03) * smoothstep(0.16, 0.06, dt);
        if (dt < 0.12){
            for (int k = 0; k < 4; k++){
                float ts = floor(hash11(floor(tf * 0.5) * 7.0 + float(k) + 911.0) * 65536.0) * 64.0;
                float th0 = aT + (hash11(ts) - 0.5) * 0.10;
                float Lt = 0.02 + 0.05 * hash11(ts + 1.0);
                float tb = (hash11(ts + 3.0) < 0.5 ? -1.0 : 1.0) * (0.6 + 1.4 * hash11(ts + 4.0));   // hugging the rim
                discharge(acc, u - 0.006, r * wrapPi(th - th0), Lt, Lt, 0.55 + 0.4 * hash11(ts + 2.0), tb, ts + 5.0, 0.12, 3, 1);
            }
        }
    }

    // ---- the badge: dimmed, lit by its own sparks from where they stand (its equalizer still glows on its own)
    if (g_in){
        vec2 qb = x / R;
        float Lb = 0.50 + 1.2 * g_Eb / (1.0 + 0.45 * g_Eb);
        if (u_badge_light == 2){
            vec3 m = meter(qb, 1.0);
            return vec4(m.x * Lb, m.yz, 1.0);
        }
        float tintb = smoothstep(-0.6, 0.6, qb.x);
        float e = 0.10 * sat(g_Eb - 0.3);
        return vec4(Lb, e * (1.0 - tintb), e * tintb, 1.0);
    }

    // ---- the corona: the charge on the rim, a fine violet fuzz that flickers; brightest as a build gathers
    float V = 0.12 + 0.35 * lift + 1.1 * build + 0.3 * drop;
    float fuzz = 0.55 + 0.45 * hash11(floor((th / TAU + 0.5) * 360.0) + floor(hash11(tf) * 65536.0) * 64.0);
    float corona = V * fuzz * exp(-max(u, 0.0) / (0.010 + 0.012 * build));

    // ---- colour: the physics' white-violet, a little of the song's own
    vec3 cCore = mix(vec3(0.93, 0.92, 1.0), toLuma(C_HI, 0.92), 0.10);
    vec3 cGlow = mix(vec3(0.60, 0.50, 1.0), toLuma(C_HI, 0.55), 0.28);
    vec3 cHalo = mix(vec3(0.62, 0.40, 1.0), toLuma(C_HOT, 0.50), 0.32);
    vec3 cPlas = mix(vec3(0.80, 0.42, 1.0), toLuma(C_HOT, 0.55), 0.30);
    vec3 cFar = mix(vec3(0.55, 0.50, 1.0), toLuma(C_MID, 0.50), 0.45);
    vec3 cLit = mix(vec3(0.80, 0.76, 1.0), toLuma(C_HI, 0.78), 0.35);

    vec3 col = cover_back(p, r) * (0.30 + 1.3 * g_Ebg * cLit) + C_BG * 0.008;
    col += cHalo * g_Ebg * 0.014;                                                 // the air, lit
    col += cFar * (accB.x * 1.1 + accB.y * 0.30) + cHalo * accB.z * 0.02;
    col += cHalo * acc.z * 0.04 + cGlow * acc.y * 0.55 + cCore * acc.x * 4.5;
    col += cPlas * accP.z * 0.05 + cPlas * accP.y * 0.55 + cCore * accP.x * 4.0;
    col += cGlow * corona * 0.9;
    return vec4(col, 1.0);
}
