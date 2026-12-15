/* meta
{"title": "Tension", "family": "channel", "roles": ["pick"], "energy": 2, "mood": [0.55, 0.45], "demo_palette": "static",
 "disc_art": "emblem", "disc_light": true, "disc": [0.0, 0.0, 0.38], "rings": ["none"], "ring_soft": 0.6,
 "kick_light": 1.0, "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0}, "ring_hold": 3.5,
 "post": {"bloom": 0.55, "threshold": 0.9, "vignette": 0.5}}
*/
// tension -- the badge is fitted into a sheet of clear crystal that stands between two polarising filters on a light
// box. Crystal under no stress passes no light: the frame is dark. Under stress it turns the light's polarisation by as
// much as it is stressed (photoelasticity), and the light comes through in the colours of interference, in the order
// physics gives them (Michel-Levy): grey, white, straw, orange, the first-order red, then violet, blue, green, yellow and
// the paler higher orders. The music is force; the picture is that force as light.
//   - The equalizer: a hoop of crystal, a round glass rod, stands round the badge, bent by the music into the
//     spectrum's outline (bass at the top, the same both sides). A bent rod is stressed across its width, tension on
//     one side of its middle and compression on the other (sigma = E k y): its colours run along it in stripes about a
//     dark line, as many as it is bent hard, so a calm passage leaves it a soft grey ring of glass and a loud one lights
//     every bend. Pushed outward it is stretched as well, which carries it into the second order's blues and greens.
//   - It rings like a bell: every kick strikes it and it answers in its own bending modes (an oval, three and four
//     lobes, each at its own pitch, w_n ~ n (n^2 - 1) / sqrt(n^2 + 1), dying away); the drop strikes it hardest. It has
//     mass: it heaves with a phrase and does not twitch with every note.
//   - The bezel: where the badge is fitted into the crystal the stress stands in a narrow band of fine rings, as wide as
//     the band is loud there, with a rosette at each of the hub's pins (Flamant's figure of a load on an edge).
//   - The thump: when the badge swells it presses harder: rings are born at its rim and the hoop is stretched.
//   - The build: the fit tightens and the hoop draws in: the breath before the drop.
//   - The drop: the coil springs. One stress wave (dynamic photoelasticity) leaves the badge as a thin ring of colour,
//     losing order as it spreads, and runs on until it has left the frame (meta "ring_hold").
//   - The polarisers turn slowly, so the plane polariscope's dark brushes (the isoclinics) wheel round the hoop.
//   - The clock: a small steel ball pressed into the crystal, once round from the top, with its own knot of rings.
// Light: each pixel's retardation is split over sixteen wavelengths and summed through the eye's colour matching, with
// the lamp's own spectrum (white light narrowed toward the cover's colours) and the crystal's dispersion; rings too fine
// for a pixel average to the colour they average to, as a camera would see them. The rod is glass: it bends the room
// behind it and catches a lamp's glint. The seed sets the rod's gauge and how far it stands from the badge.

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }

const float R0 = 0.38;              // the badge's resting radius (badge space: the frame is 2 high)
const int NP = 10;                  // pins a side
const float CA = 0.011;             // a pin's contact half-width: the stress under it is finite
const float LAMPK = 2.5;            // how narrow the lamp's light is round its colour (1: as broad as the colour)

// ---- light: sixteen wavelengths (nm) and what each one is in linear sRGB (equal energy sums to white)
const int NL = 16;
const float LAM[NL] = float[NL](405.0, 424.3, 443.7, 463.0, 482.3, 501.7, 521.0, 540.3, 559.7, 579.0, 598.3, 617.7, 637.0, 656.3, 675.7, 695.0);
const vec3 LRGB[NL] = vec3[NL](vec3(0.0078, -0.0069, 0.0490),
    vec3(0.0254, -0.0313, 0.2530),
    vec3(0.0290, -0.0383, 0.3640),
    vec3(-0.0141, -0.0037, 0.2975),
    vec3(-0.0536, 0.0523, 0.1294),
    vec3(-0.0998, 0.1339, 0.0335),
    vec3(-0.1281, 0.2393, -0.0120),
    vec3(-0.0744, 0.2767, -0.0302),
    vec3(0.0598, 0.2354, -0.0318),
    vec3(0.2234, 0.1467, -0.0252),
    vec3(0.3418, 0.0467, -0.0154),
    vec3(0.3368, -0.0153, -0.0071),
    vec3(0.2177, -0.0235, -0.0028),
    vec3(0.0949, -0.0107, -0.0012),
    vec3(0.0279, -0.0018, -0.0005),
    vec3(0.0054, 0.0004, -0.0002));

// The lamp's spectrum from its colour: three overlapping shares of the spectrum that add up to one (white is flat),
// narrowed round the colour (LAMPK).
float lampAt(float lam, vec3 c){
    float b = sat((550.0 - lam) / 100.0), r = sat((lam - 550.0) / 75.0);
    return pow(max(dot(c, vec3(r, 1.0 - b - r, b)), 0.0), LAMPK);
}

// The light that comes through where the crystal retards by G nm, dG nm across a pixel. Each wavelength passes
// sin^2(pi G / lambda); the crystal's birefringence is a little stronger in the blue.
vec3 fringes(float G, float dG, vec3 lampc){
    vec3 acc = vec3(0.0), white = vec3(0.0);
    for (int i = 0; i < NL; ++i){
        float lam = LAM[i];
        float k = TAU * (1.0 + 0.07 * (550.0 / lam - 1.0)) / lam;
        float blur = exp(-sq(k * dG) / 22.0);                       // a pixel's own average of the ring
        float I = 0.5 - 0.5 * cos(k * G) * blur;
        float S = lampAt(lam, lampc);
        acc += I * S * LRGB[i];
        white += S * LRGB[i];
    }
    return max(acc, vec3(0.0)) * (luma(lampc) / max(luma(white), 0.02));
}

// The spectrum at f (0 = bass .. 1 = treble) as a rounded line: 15 broad bands joined by a cubic B-spline.
const float NC = 15.0;
float ctl(float j){
    j = abs(j);
    j = j > NC - 1.0 ? 2.0 * (NC - 1.0) - j : j;
    return specSoft(0.05 + 0.72 * j / (NC - 1.0), 0.0, 1.7 + u_soft);
}
float spectrumAt(float f){
    float u = f * (NC - 1.0), i = floor(u), t = u - i, t2 = t * t, t3 = t2 * t;
    return ((1.0 - 3.0 * t + 3.0 * t2 - t3) * ctl(i - 1.0) + (3.0 * t3 - 6.0 * t2 + 4.0) * ctl(i)
          + (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) * ctl(i + 1.0) + t3 * ctl(i + 2.0)) / 6.0;
}
float shaped(float v){ return pow(sat((v - 0.10) / 0.85), 1.3); }

// The same outline as the hoop feels it: a hoop has mass, so it follows the music over about a sixth of a second (three
// moments of the history, broad bands): it heaves with a phrase and swells with a kick, it does not twitch.
float ctlH(float j){
    j = abs(j);
    j = j > NC - 1.0 ? 2.0 * (NC - 1.0) - j : j;
    float f = 0.05 + 0.72 * j / (NC - 1.0);
    return 0.45 * specSoft(f, 0.0, 2.6 + u_soft) + 0.35 * specSoft(f, 0.07 / 4.267, 2.6 + u_soft) + 0.20 * specSoft(f, 0.15 / 4.267, 2.6 + u_soft);
}
float hoopAt(float f){
    float u = f * (NC - 1.0), i = floor(u), t = u - i, t2 = t * t, t3 = t2 * t;
    return ((1.0 - 3.0 * t + 3.0 * t2 - t3) * ctlH(i - 1.0) + (3.0 * t3 - 6.0 * t2 + 4.0) * ctlH(i)
          + (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) * ctlH(i + 1.0) + t3 * ctlH(i + 2.0)) / 6.0;
}

// How loud the music was `age` seconds ago, all of it (broad bands, a quarter second averaged).
float loudness(float age){
    float a = min(age, 4.2) / 4.267;
    return (specSoft(0.15, a, 4.0) + specSoft(0.45, a, 4.0) + specSoft(0.75, a, 4.0)) / 3.0;
}

// A kick's attack `age` seconds ago: how fast the bass rose then.
float thump(float age){
    float a = min(age, 4.1) / 4.267;
    return sat((specSoft(0.07, a, 1.0) - specSoft(0.07, a + 0.09 / 4.267, 1.0)) * 3.2);
}

// A uniaxial stress s along e as the part of the stress the light sees (the deviator: sxx - syy, 2 sxy).
vec2 along(vec2 e, float s){ return s * vec2(e.x * e.x - e.y * e.y, 2.0 * e.x * e.y); }

// The cover behind the polariscope, dim (the Default looks' backdrop).
vec3 cover_back(vec2 p, float r){
    vec2 extent = vec2(u_res.x / u_res.y, 1.0);
    vec2 drift = 0.008 * vec2(sin(0.031 * u_time + 4.0 * u_seed), cos(0.023 * u_time + 9.0 * u_seed));
    float zoom = 0.95 * (1.0 + 0.010 * sin(0.045 * u_time + TAU * u_seed) + 0.012 * u_energy);
    vec2 c = (p - drift) / zoom, e = extent - abs(c);
    float m = smoothstep(0.0, 0.52, e.x) * smoothstep(0.0, 0.44, e.y);
    vec3 pic = art_soft(c * 0.5 / extent + 0.5, 1.2 + 1.2 * (1.0 - smoothstep(0.44, 0.96, r)));
    pic = art_cap(pic * art_gain(0.016), 0.08);
    return mix(vec3(luma(pic)), pic, 0.85) * smoothstep(0.0, 1.0, m);
}

// The lamp's colour at p: white light warmed by the cover's own colours there (only its colours: far out of focus).
vec3 lampColour(vec2 p){
    vec2 extent = vec2(u_res.x / u_res.y, 1.0);
    vec3 c = art_soft(clamp(p * 0.5 / extent + 0.5, 0.0, 1.0), 5.5);
    c = c / max(luma(c), 0.03);
    vec3 hue = C_HI / max(luma(C_HI), 0.03);
    c = mix(hue, c, 0.5 * u_has_art);
    c = mix(vec3(1.0), c, 0.45);
    return c / max(luma(c), 0.05);
}

vec4 scene(vec2 p, vec2 uv){
    float scale = u_disc0 / R0, px = 2.0 / (u_res.y * scale);
    vec2 x = (p - u_disc.xy) / scale;
    float r = length(x), R = u_disc.z / scale, s = max(r - R, 0.0);
    vec2 er = r > 1e-4 ? x / r : vec2(0.0, 1.0);
    float th = atan(x.x, x.y);
    float lift = smoothstep(0.0, 1.0, u_energy);
    float build = smoothstep(0.0, 1.0, u_build);
    float loud = smoothstep(0.08, 0.62, loudness(0.1));
    float swell = max(u_disc.z / max(u_disc0, 1e-4) - 1.0, 0.0);
    // how big the moment is, for the crystal: a quiet passage a thin rim of rings, a drop a wide field of them
    float size = (0.25 + 0.75 * lift + 0.55 * u_drop) * mix(0.55, 1.0, loud);

    vec2 D = vec2(0.0);                                             // the deviator, in fringe orders at 550 nm

    // ---- Round the rim, where the badge is fitted into the crystal: a narrow band of rings, as many as the hub
    // presses (the thump harder still, the build tighter), as wide as this direction's band is loud.
    float e = (0.018 + 0.05 * size * shaped(spectrumAt(abs(th) / PI))) * (1.0 - 0.3 * build);
    float A = (0.8 + 1.8 * size) * (1.0 + 6.0 * swell + 0.3 * u_kick * u_big) + 1.5 * build;
    float w = e / log(max(A, 1.0) / 0.62);
    D += along(er, -A * exp(-s / w) * smoothstep(e + 0.7 * px, e - 0.7 * px, s));

    // ---- The equalizer: a hoop of crystal round the badge, bent by the music into the spectrum's outline (bass at the
    // top, the same both sides). A bent beam is stressed across its width, tension on one side of its middle and
    // compression on the other (sigma = E k y): its colours run along it in stripes, mirrored about a dark line, as
    // many as it is bent hard. Where the outline turns sharply (a loud band among quiet ones) it is bright with
    // colour; where it runs smooth it is dark glass. Pushed outward as a whole it is stretched as well, which moves the
    // dark line across it.
    float HG = 0.085 + 0.04 * u_seed, HH = 0.020 + 0.010 * u_seed;   // the hoop's gap from the rim, its half width
    float hs = (0.05 + 0.21 * min(size, 1.3)) * (1.0 - 0.5 * build);   // at most 0.32: the hoop stays in the frame
    // The hoop rings like a bell: every kick strikes it (the bass's attack, a moment ago, as it was) and it answers in
    // its own bending modes, an oval, a three- and a four-lobed wobble, each at its own pitch, dying away; the drop
    // strikes it hardest. A ring's modes: w_n ~ n (n^2 - 1) / sqrt(n^2 + 1).
    vec3 ringA = vec3(0.0);
    const vec3 OMEGA = vec3(3.4, 9.6, 18.4), TAUR = vec3(1.5, 1.0, 0.7);
    for (int k = 0; k < 34; ++k){
        float ag = 0.03 + 0.06 * float(k);
        float strike = thump(ag) * (0.25 + 0.75 * smoothstep(0.30, 0.74, loudness(ag)));
        ringA += strike * sin(OMEGA * ag) * exp(-ag / TAUR) * 0.06;
    }
    for (int i = 0; i < 2; ++i){
        vec4 h = u_hits[i];
        if (h.y < 0.003 || h.x > 3.5) continue;
        ringA += 0.5 * h.y * sin(OMEGA * h.x) * exp(-h.x / (1.6 * TAUR));
    }
    ringA *= vec3(0.014, 0.008, 0.0045) * (0.35 + 0.65 * size);
    float dth = 0.02;
    float t0 = acos(clamp(cos(th), -1.0, 1.0)) / PI, tm = acos(clamp(cos(th - dth), -1.0, 1.0)) / PI, tp = acos(clamp(cos(th + dth), -1.0, 1.0)) / PI;
    float base = R0 + HG + 0.6 * (R - R0);
    vec3 cn = vec3(cos(2.0 * th), cos(3.0 * th), cos(4.0 * th)), sn = vec3(sin(2.0 * th), sin(3.0 * th), sin(4.0 * th));
    float r0c = base + hs * shaped(hoopAt(t0)) + dot(ringA, cn);
    float rmc = base + hs * shaped(hoopAt(tm));
    float rpc = base + hs * shaped(hoopAt(tp));
    float sp = r0c - dot(ringA, cn);
    float d1 = (rpc - rmc) / (2.0 * dth) - dot(ringA * vec3(2.0, 3.0, 4.0), sn);
    float d2 = (rpc - 2.0 * sp + rmc) / (dth * dth) - dot(ringA * vec3(4.0, 9.0, 16.0), cn);
    float kap = (r0c * r0c + 2.0 * d1 * d1 - r0c * d2) / pow(r0c * r0c + d1 * d1, 1.5);
    float y = (r - r0c) * r0c / sqrt(r0c * r0c + d1 * d1);          // across the hoop, outward
    float inHoop = smoothstep(HH + 0.7 * px, HH - 0.7 * px, abs(y));
    vec2 eth = vec2(er.y, -er.x);
    vec2 tg = normalize(d1 * er + r0c * eth);
    float stretch = (r0c - (R0 + HG)) / (R0 + HG);
    // (and a little stress frozen in when it was bent to shape: at rest it is a soft grey line of glass)
    float sig = 40.0 * (kap - 1.0 / (R0 + HG)) * y + 1.6 * stretch + 5.0 * swell + 0.2;
    // the hoop is a round rod: the light crosses more glass in its middle than near its sides, so its colours fade
    // out toward its outline
    float yn = clamp(y / HH, -1.0, 1.0), tf = sqrt(max(1.0 - yn * yn, 0.0));
    D += along(tg, sig) * inHoop * tf;

    // The pins: rosettes of rings tangent to the rim (Flamant), each as wide as its band presses, gone a little beyond.
    float gain = 0.03 * size * (1.0 + 4.0 * swell) * (1.0 - 0.5 * build);
    for (int j = 0; j < NP; ++j){
        float f = (float(j) + 0.5) / float(NP);
        float a = f * PI;
        float rho = 0.003 + gain * shaped(spectrumAt(f));
        float L = 0.012 + 2.2 * rho;
        vec2 u = vec2(sin(a), cos(a));
        for (int sd = 0; sd < 2; ++sd){
            vec2 uu = sd == 0 ? u : vec2(-u.x, u.y);
            vec2 d = x - R * uu;
            float r2 = dot(d, d) + CA * CA, rr = sqrt(r2);
            D += along(d / rr, -rho * dot(d, uu) / r2 * sq(max(1.0 - r2 / (L * L), 0.0)));
        }
    }

    // ---- The drop: the coil springs. Its rings leave the badge as one wave, gathering pace as it unwinds, losing
    // order as it spreads (the engine keeps the drop's row while it is on screen: meta "ring_hold").
    for (int i = 0; i < 2; ++i){
        vec4 h = u_hits[i];
        if (h.y < 0.003 || h.x > 3.5) continue;
        float at = 0.85 * h.x * (1.0 + 0.25 * h.x);
        float wd = (0.016 + 0.012 * h.x) * mix(1.0, 1.4, h.z);
        float ring = bell((s - at) / wd);
        float amp = 3.4 * h.y * sqrt(R / (R + at)) * exp(-0.3 * h.x);
        D += along(er, -amp * ring);
    }

    // ---- The crystal is never quite free of stress: faint, slow drifts of it, frozen in when it was cast.
    vec2 rq = x * 1.1 + vec2(0.013, -0.008) * u_time;
    D += 0.05 * vec2(fbm(rq + 3.1 * u_seed) - 0.5, fbm(rq + 17.0 + 3.1 * u_seed) - 0.5);

    // ---- The clock: a small steel ball pressed into the crystal, once round from the top (clockwise); the stress
    // under it is a small knot of rings, the ball itself dark.
    float ang = TAU * progress();
    vec2 bc = 0.93 * vec2(sin(ang), cos(ang));
    vec2 db = x - bc;
    float rb = length(db);
    D += along(rb > 1e-4 ? db / rb : vec2(0.0, 1.0), -3.2 * exp(-max(rb - 0.0165, 0.0) / 0.008) * exp(-sq(sq(max(rb - 0.0165, 0.0) / 0.03))));

    // ---- What the light makes of it.
    float N = length(D);
    float G = 550.0 * N;
    float dG = fwidth(G);
    vec3 lampc = lampColour(p);
    float lamp = 0.72 * (0.5 + 0.5 * bell(r / 1.2)) * (1.0 + 0.35 * u_drop);
    // the polarisers turn slowly: the plane polariscope's dark brushes, where the stress lies along a filter
    float al = 0.035 * u_time + TAU * u_seed;
    float s2 = (D.y * cos(2.0 * al) - D.x * sin(2.0 * al)) / max(N, 1e-5);
    float iso = 1.0 - 0.4 * (1.0 - sq(s2));
    vec3 light = fringes(G, dG, lampc) * lamp * iso;

    // The room behind, seen past the polarisers (and bent through the rod where the rod is), the filters' faint leak,
    // and the light of the stress.
    vec2 nrm = normalize(r0c * er - d1 * eth);                     // the hoop's outward normal
    vec3 back = cover_back(p + nrm * (0.028 * yn * tf * scale) * inHoop, r);
    vec3 col = back * (1.0 - 0.25 * inHoop * (1.0 - tf)) * (1.0 + 0.30 * u_drop) + 0.004 * lampc * lamp + light;
    // the rod is glass: a glint of a lamp above and to the left runs along it, and its outline catches a little light
    vec3 n3 = vec3(nrm * yn, tf);
    float glint = pow(max(dot(n3, normalize(vec3(-0.30, 0.45, 1.66))), 0.0), 70.0);
    col += mix(lampc, vec3(1.0), 0.6) * (0.30 * glint * inHoop + 0.035 * bell((abs(y) - HH) / (0.0025 + 0.6 * px)));

    // the ball: dark polished steel, the lamp's catchlight on it and a rim of the light behind
    float fb = smoothstep(0.0165 + px, 0.0165 - px, rb);
    vec2 hl = db - vec2(-0.0055, 0.0065);
    vec3 steel = vec3(0.015) + mix(lampc, vec3(1.0), 0.5) * (0.9 * bell(length(hl) / 0.0035) + 0.08 * smoothstep(0.010, 0.0165, rb));
    col = mix(col, steel, fb);

    // ---- The badge, lit by the crystal round it (behind the disc: its light map): the rings at its rim.
    if (u_badge_light != 0 && r < R - 2.0 * px){
        vec2 qb = x / R;
        float rq2 = length(qb), thb = atan(qb.x, qb.y);
        float lit = smoothstep(0.62, 0.97, rq2) * (0.06 + 0.24 * shaped(spectrumAt(abs(thb) / PI)) * (0.4 + size) + 4.0 * swell);
        if (u_badge_light == 2) return vec4(meter(qb, 1.0 + lit), 1.0);
        float tintb = smoothstep(-0.6, 0.6, qb.x);
        return vec4(1.0 + lit, 0.16 * lit * (1.0 - tintb), 0.16 * lit * tintb, 1.0);
    }
    return vec4(col, 1.0);
}
