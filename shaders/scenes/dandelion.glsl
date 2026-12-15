/* meta
{"title": "Dandelion", "family": "nature", "roles": ["pick"], "energy": 2, "mood": [0.42, 0.40], "demo_palette": "ice",
 "affinity": ["dandelion", "wish", "seeds"],
 "disc": [0.0, 0.0, 0.24], "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.8},
 "clock": [0.03, 0.07, 0.48],
 "post": {"bloom": 0.85, "threshold": 0.75, "vignette": 0.5}}
*/
// Dandelion -- a dandelion clock of light, the cover at its heart. Opus 5.5's look (2026-12-15).
//
// The head: about 120 seeds in three sets round the cover, leaning away from us, standing in the picture's plane and
// leaning toward us, so the fluff is a ball and not a ring. Each seed is a stalk (beak) with its parachute (pappus) on
// the end: 80 to 110 bristles on a shallow cup that curls up at the rim, each bristle its own length and lean, drawn
// one by one where they lie apart on screen and as the veil they make together where they do not (pappus()), so a
// parachute is as fine at 4K as it is smooth when it is small, far, out of focus or moving fast.
//
// The music is the seeds:
//   - Every seed is one band of the spectrum (bass at the top, mirrored). How far its stalk reaches is that band's level
//     through a damped spring (spring(): the level over the last second weighted by a spring's impulse response), so
//     a note that starts throws the seed a third past its mark and it swings back, and the head's outline is the
//     spectrum, moving with weight. A kick jolts the whole head the same way (the low end's spring).
//   - The parachutes open with their band, and their tips glint with the highs.
//   - Seeds let go: each slot of the head may release its seed once per unit of the look's own clock (meta "clock":
//     slow in a calm passage, quick in a drop), the louder its band was then the likelier, and grows a new one
//     whose parachute opens as it grows. A released seed flies on the air, turns to hang under its parachute, tumbles,
//     and drifts off; seeds that come toward the camera grow and go out of focus.
//   - A build-up draws the stalks in, folds the parachutes a little and makes the head shiver. The drop's gust blows
//     away nearly half the head at once (a soft drop a fifth), the seeds thrown out across the frame and past the
//     camera, and the head grows back in a second and a half. The drop's one ring is a front of light running out
//     through the fluff (hit_rings), not a drawn ring.
// Seeds in flight are worked out from the moment they let go (clock_age), and whether a slot let go is asked of the
// band it stood in at that moment, so a seed never pops in or out when the pace changes, and the slot it left is
// empty exactly while it flies. Letting go is one motion: the seed in the air starts as the seed on the head was
// (size, bristles, opening, brightness, the way it pointed) and only then becomes a seed of the air; the bare stalk
// it leaves fades in 0.4 s. The head turns slowly on its stem; the spectrum stays where it is.
//
// The stage: the cover across the frame, soft and dim (cover_stage), seeds of other heads adrift far off in the dark,
// a light behind the head that throws shafts out through the fluff, brighter in a drop and on a kick.
// Colours: the cover's family, turned toward violet for the low seeds and aqua for the high ones (a warm cover toward
// rose and gold), near white where the light is strongest; each seed in flight carries a small glow of the cover's
// opposite colour, like a lantern. The song's clock is one seed, let go as the song begins, drifting once across the
// sky above the head.

#define R0 0.24                      // the disc this look is drawn for: every size below is in its units
const float ZC = 6.0;                // the camera's distance from the head (perspective)
const float PERIOD = 1.0;            // a slot may let a seed go once per this much of the look's clock
const float TURN = 0.018;            // the head turns slowly on its stem, radians a second (the spectrum stays put)
const vec2  LIGHT = vec2(-0.5446, 0.8387);   // where the light behind the head comes from, on screen: up and left

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }
float cross2(vec2 a, vec2 b){ return a.x * b.y - a.y * b.x; }
float wrapPi(float a){ return a - TAU * floor(a / TAU + 0.5); }
float persp(float z){ return ZC / max(ZC - z, 0.25); }

// The cover's colour turned round the grey axis and brought to one brightness: a family of hues round the cover's own.
vec3 tint(vec3 c, float a){
    vec3 axis = vec3(0.57735027);
    vec3 v = c * cos(a) + cross(axis, c) * sin(a) + axis * dot(axis, c) * (1.0 - cos(a));
    v = max(v, vec3(0.0));
    return v / max(0.045, 0.70 * max(v.r, max(v.g, v.b)) + 0.66 * luma(v));
}

// ------------------------------------------------------------------------------------------------ the stalk's spring
// A seed's stalk is pushed out by its band and swings on its own stiffness: its length is the band's level over the
// last moments weighted by a damped spring's impulse response (damping 0.3, tabulated at 7 taps a natural period). A
// note that starts carries it a third past its mark and it swings back once; a held note holds it.
const float SPRING[12] = float[12](0.31909, 0.56323, 0.37766, 0.04941, -0.17093, -0.19997,
                                   -0.10044, 0.01614, 0.07477, 0.06544, 0.02188, -0.01628);
float spring(float f, float period){
    float s = 0.0, dt = period / 7.0;
    for (int i = 0; i < 12; i++)
        s += SPRING[i] * specSoft(f, (float(i) + 0.5) * dt / 4.267, 1.2 + 1.3 * u_soft);
    return s;
}

// ----------------------------------------------------------------------------------------------------- fibres
// A fibre seen across: w its own half width, wr the half width it is drawn at (a pixel at least, more out of focus).
// It gives its own width's worth of light however it is drawn, so a fibre finer than a pixel is faint, never lost,
// and the look is the same at every resolution.
float fibre(float d, float w, float wr){ return (w / wr) * exp(-sq(d / wr)); }

vec2 seg(vec2 p, vec2 a, vec2 b){
    vec2 pa = p - a, ba = b - a;
    float t = sat(dot(pa, ba) / max(dot(ba, ba), 1e-9));
    return vec2(length(pa - ba * t), t);
}

// One pappus, the seed's parachute: nb bristles on a shallow cone of half angle al round the axis u, about l long
// (world units), turned spin round u. A: its apex on screen, s: screen units per world unit there, blur: how far out
// of focus (screen units), px: a pixel. Returns the bristles' light and their tips'.
// A pixel is crossed by at most two bristles of a cone, one on its near side and one on its far side: they are where
// the pixel's direction from the apex meets the cone, and only those and their neighbours are drawn. Where bristles
// lie closer than two pixels apart they are drawn as the veil they make together, so a small or distant parachute
// stays smooth instead of shimmering. Each bristle has a length of its own: the fringe is ragged, as a real one is.
const float BW = 0.00050;            // a bristle's own half width (world units): finer than a pixel
vec2 pappus(vec2 q, vec2 A, float s, vec3 u, float l, float al, float nb, float spin, float blur, float px, float id){
    vec2 Q = (q - A) / s;
    float rq = length(Q);
    float pad = (2.5 * blur + 2.0 * px) / s;
    if (rq > 1.12 * l + pad) return vec2(0.0);
    vec3 e1 = abs(u.z) < 0.999 ? normalize(vec3(-u.y, u.x, 0.0)) : vec3(1.0, 0.0, 0.0);
    vec3 e2 = cross(u, e1);
    // the bristles leave the apex nearly flat and curl up toward their tips, as a real parachute's do: the cone's
    // half angle is taken at this pixel's distance from the apex, so every bristle is a curve, and the whole a shallow cup
    float rr = rq / l;
    float curl = 0.20 * rr * rr * smoothstep(0.5, 1.4, al);
    al -= curl;
    float ca = cos(al), sa = sin(al);
    float C = ca * cross2(u.xy, Q);
    float P1 = sa * cross2(e1.xy, Q), P2 = sa * cross2(e2.xy, Q);
    float rho = length(vec2(P1, P2));
    float ph = rho > 1e-8 ? atan(P2, P1) : 0.0;
    float c = -C / max(rho, 1e-8);
    float dps = acos(clamp(c, -1.0, 1.0));
    float inFan = smoothstep(1.03, 0.97, abs(c));
    float stepA = TAU / nb;
    float wr = sqrt(sq(BW * s) + sq(0.55 * px) + sq(blur));
    float wf = sqrt(sq(4.0 * BW * s) + sq(1.2 * px) + sq(blur));      // the barbs' fuzz round each bristle
    vec2 sum = vec2(0.0);
    for (int side = 0; side < 2; side++){
        float psi = ph + (side == 0 ? dps : -dps);
        float jf = floor((psi - spin) / stepA + 0.5);
        float p0 = spin + jf * stepA;
        vec2 D0 = ca * u.xy + sa * (cos(p0) * e1.xy + sin(p0) * e2.xy);
        vec2 D1 = ca * u.xy + sa * (cos(p0 + stepA) * e1.xy + sin(p0 + stepA) * e2.xy);
        float gap = rq * s * abs(cross2(D0, D1)) / max(length(D0) * length(D1), 1e-6);
        // lines only where neighbouring bristles are further apart than they are drawn wide (a pixel in focus, more
        // out of focus or in motion): else their mean, which keeps a blurred parachute as bright as a sharp one
        float wt = sqrt(sq(0.55 * px) + sq(blur));
        float lines = smoothstep(2.4 * wt, 5.4 * wt, gap);
        float tAt = dot(Q, D0) / max(l * dot(D0, D0), 1e-6);           // how far out along the bristles, signed
        // the veil: the bristles' mean light where they are too close to tell apart. They converge on the apex, so it
        // is densest there and airy at the rim; they lie in loose clumps, so it is streaked, not a flat disc
        float clump = 0.45 + 1.1 * vnoise(vec2((psi - spin) * nb / 5.0, id * 3.1));
        float veil = (1.0 - exp(-BW * s * 1.7725 * clump / max(gap, 1e-5))) * (0.55 + 0.45 * sat(tAt))
                   * smoothstep(-0.02, 0.10, tAt) * smoothstep(1.08 + pad / l, 0.78, tAt) * inFan;
        vec2 one = vec2(0.0);
        if (lines > 0.001){
            for (int k = -1; k <= 1; k++){
                float jj = jf + float(k);
                float pj = spin + jj * stepA;
                float hb = hash21(vec2(mod(jj, nb), id));
                float lj = l * (0.78 + 0.34 * hb);
                // each bristle stands a little higher or lower than its neighbours: a spray, not a disc
                float aj = al + 0.42 * (hash21(vec2(mod(jj, nb), id + 7.0)) - 0.5);
                vec2 D = cos(aj) * u.xy + sin(aj) * (cos(pj) * e1.xy + sin(pj) * e2.xy);
                float DD = max(dot(D, D), 1e-6);
                float t = sat(dot(Q, D) / (lj * DD));
                float d = length(Q - D * (lj * t)) * s;
                float along = (0.45 + 0.55 * t) * (0.65 + 0.7 * hb) * (1.0 - smoothstep(0.9, 1.0, t) * 0.5);
                one.x += (fibre(d, BW * s, wr) + 0.12 * fibre(d, 4.0 * BW * s, wf)) * along;
                one.y += (BW * s / wr) * bell(length(Q - D * lj) * s / max(1.2 * px, 0.8 * blur + 0.5 * px)) * hb * hb;
            }
        }
        float wsd = side == 0 ? 1.0 : step(abs(c), 1.0);
        sum += wsd * mix(vec2(veil, 0.25 * veil), one, lines);
    }
    return sum;
}

// --------------------------------------------------------------------------------------------- one seed, drawn
// A whole seed at q: the stalk (beak) from B through M to its apex A, the parachute on it, and (in flight) the seed
// body below the stalk. Points are on screen (design units); s is the scale at the apex; u the parachute's axis
// (world). Returns the light: x parachute, y tips, z stalk, w seed body.
vec4 seedLight(vec2 q, vec2 B, vec2 M, vec2 A, float s, vec3 u, float l, float al, float nb, float spin,
               float blur, float px, float body, float id){
    vec4 o = vec4(0.0);
    o.xy = pappus(q, A, s, u, l, al, nb, spin, blur, px, id);
    float wb = 0.0010 * s;                                     // the beak: a little thicker than a bristle
    float wr = sqrt(sq(wb) + sq(0.55 * px) + sq(blur));
    vec2 a = seg(q, B, M), b = seg(q, M, A);
    // out of focus a stalk would fade to nothing next to its parachute's glow: it keeps a little more of its light,
    // so a seed passing close to the camera is still one seed and not a parachute and a loose spark
    float keep = 1.0 + 4.0 * blur / max(blur + 0.004 * s, 1e-6);
    o.z = (fibre(a.x, wb, wr) * (0.15 + 0.35 * a.y) + fibre(b.x, wb, wr) * (0.50 + 0.50 * b.y)) * keep;
    if (body > 0.0){                                           // the seed itself, a small ribbed spindle under the stalk
        vec2 dirB = (B - M) / max(length(B - M), 1e-6);
        vec2 e = seg(q, B, B + dirB * 0.026 * s);
        float wbd = 0.0032 * s * (1.0 - 0.45 * e.y);
        float wr2 = sqrt(sq(wbd) + sq(0.55 * px) + sq(blur));
        o.w = body * fibre(e.x, wbd, wr2) * (0.7 + 0.6 * e.y) / (1.0 + 2.0 * blur / max(0.004 * s, 1e-6));
    }
    return o;
}

// Seeds far off in the dark, long gone from other heads: soft out-of-focus lights that drift up and across on the
// breeze, two layers of them at two distances. Each is a little parachute too, too far and too soft to make out: a
// round glow with a brighter crown. They brighten with the song.
vec3 farSeeds(vec2 p, float t, vec2 drift, float glowAmt, vec3 c1, vec3 c2){
    vec3 acc = vec3(0.0);
    for (int L = 0; L < 2; L++){
        float fl = float(L);
        float cell = mix(0.34, 0.21, fl);
        vec2 g = p / cell + drift * mix(0.6, 1.0, fl) * t / cell + vec2(17.0 * fl, 0.0);
        vec2 id = floor(g);
        for (int dy = -1; dy <= 1; dy++)
        for (int dx = -1; dx <= 1; dx++){
            vec2 c = id + vec2(dx, dy);
            vec3 h = hash33(vec3(c, 41.0 + fl + floor(u_seed * 313.0)));
            if (h.z < 0.70) continue;
            vec2 o = 0.5 + 0.38 * (h.xy - 0.5) + 0.10 * vec2(sin(0.4 * t + 9.0 * h.x), cos(0.33 * t + 7.0 * h.y));
            vec2 d = (g - c - o) * cell;
            float rad = cell * mix(0.10, 0.06, fl) * (0.7 + 0.6 * h.x);
            float dd = length(d * vec2(1.0, 1.15)) / rad;
            float disc = smoothstep(1.0, 0.75, dd) * (0.55 + 0.45 * smoothstep(0.35, 0.95, dd));
            float tw = 0.6 + 0.4 * sin(0.7 * t + 11.0 * h.y);
            acc += mix(c1, c2, h.y) * disc * tw * mix(0.30, 0.55, fl) * smoothstep(0.70, 1.0, h.z) * glowAmt;
        }
    }
    return acc;
}

// The three sets of seeds on the head, by how far they lean out of the picture's plane: 0 the far side (leaning
// away), 1 the silhouette, 2 the near side (leaning toward us).
float setN(int st){ return st == 0 ? 40.0 : st == 1 ? 44.0 + 6.0 * floor(3.0 * u_seed) : 36.0; }
float setOff(int st){ return st == 0 ? 0.31 : st == 1 ? 0.0 : 0.73; }
vec2  setTilt(int st){ return st == 0 ? vec2(-1.20, -0.50) : st == 1 ? vec2(-0.42, 0.42) : vec2(0.42, 1.12); }

// How long a seed's stalk is for its band's level x (the spring's, which may swing past 1 and below 0): the spectrum's
// shape round the head. Steep, so a loud band stands out as a spike and a quiet one sinks back toward the heart.
float stalk(float x, float open){
    return 0.10 + 0.04 * open + 0.60 * pow(sat(x), 1.35) * (0.75 + 0.25 * open) + 0.15 * max(x - 1.0, 0.0);
}

// Whether slot k of a set let its seed go at release n (of the look's clock), `age` seconds ago: a loud band sheds more.
// The same answer for the slot (which regrows) and for the seed in flight, at every frame after the release.
float released(float km, float n, int st, float f, float age){
    float lvl = specSoft(f, min(age, 4.2) / 4.267, 2.0);
    return step(hash31(vec3(km, n, float(st) + 11.0)), 0.04 + 0.40 * sq(sat(lvl * 1.15 - 0.10)));
}

// ------------------------------------------------------------------------------------------------ the scene
vec4 scene(vec2 p, vec2 uv){
    float kk = u_disc0 / R0;
    vec2 q = (p - u_disc.xy) / kk;                   // design units round the head's centre
    float px = 2.0 / (u_res.y * kk);
    float R = u_disc.z / kk;
    float r = length(q);
    float th = atan(q.x, q.y + 1e-9);                // 0 at the top, clockwise

    float open = smoothstep(0.0, 1.0, u_energy);
    float build = u_build;
    float drop = u_drop;
    float soff = u_time - floor(u_time / u_dt + 0.5) * u_dt;   // this sub-sample's offset from its frame's moment

    // colours: the cover's family, turned one way for the low seeds and the other for the high ones (a cool cover
    // toward violet and aqua, a warm one toward rose and gold), near white where the light is strongest; the seeds
    // themselves carry the cover's opposite, a small warm (or cool) glow, like lanterns
    float warm = smoothstep(0.0, 0.52, C_MID.r - C_MID.b);
    vec3 frost = mix(tint(C_HI, 0.10), vec3(1.0), 0.30);
    vec3 deep = tint(C_MID + 0.5 * C_LOW, mix(0.55, -0.55, warm));
    vec3 ember = mix(tint(C_HOT, 0.0), frost, 0.4);
    vec3 lantern = mix(tint(C_MID, mix(3.0, 3.6, warm)), frost, 0.18);
    float hueLow = mix(0.48, -0.42, warm), hueHigh = mix(-0.40, 0.32, warm);

    // ---- the stage: the cover, soft and dim, across the frame (a pale cover dimmer still: the night must stay dark
    // behind the light of the seeds); a light behind the head
    float pale = smoothstep(0.10, 0.34, art_mean());
    vec3 col = cover_stage(p, mix(0.016, 0.006, pale), 1.5, 1.05 * u_disc.z, 4.0 * u_disc.z) * mix(1.0, 0.55, pale);
    col += deep * (0.008 + 0.022 * open + 0.030 * drop + 0.020 * u_kick * u_big) * (1.0 - 0.4 * build)
         * exp(-max(r - R, 0.0) / 0.42);

    // the wind: a slow turning breeze, stronger when the song is
    float wa = 0.6 * sin(0.071 * u_time + 6.0 * u_seed) + 0.4 * sin(0.031 * u_time + 2.0);
    vec2 wind = vec2(cos(wa), 0.35 * sin(wa)) * (0.020 + 0.030 * open + 0.035 * drop);

    // far seeds adrift in the dark behind it all
    col += farSeeds(p, u_time, vec2(-0.010, -0.020), (0.030 + 0.050 * open + 0.050 * drop) * (1.0 - 0.5 * build),
                    mix(tint(C_MID, hueLow), frost, 0.3), mix(tint(C_MID, hueHigh), frost, 0.3));

    // the drop's gust: seconds since the drop landed (impact is exp(-t/0.5) from its first frame)
    float since = u_impact > 0.012 ? -0.5 * log(u_impact) + soff : 99.0;
    float mainDrop = 0.0;
    for (int i = 0; i < HITS; i++) if (u_hits[i].w > 1.5 && u_hits[i].x < 2.2) mainDrop = 1.0;
    float burstShare = mix(0.18, 0.45, mainDrop);
    float gust = hit_rings((r - R) / 0.80);          // the drop's one ring: a front of wind through the fluff

    // the whole head's start on a kick: the low end's spring, less its slow level
    float jolt = (spring(0.07, 0.42) - specSoft(0.07, 0.10, 4.0)) * (0.3 + 0.7 * u_big);

    vec3 light = vec3(0.0);
    vec3 front = vec3(0.0);                           // the light of what stands in front of the cover's plane
    float cover = 0.0;                                // how much of the cover it hides here

    // ---- the fluff as a volume: a shell of it round the heart, brightest toward its edge where a sight line runs
    // through most of it; its edge follows the spectrum round the head, as the seeds' do
    float fP = 0.06 + 0.80 * abs(th) / PI;
    float S = 0.9 * R + stalk(mix(specSoft(fP, 0.02, 3.0), specSoft(fP, 0.10, 4.0), 0.5), open)
              * (1.0 - 0.24 * build) * (1.0 + 0.12 * drop) + 0.075;
    if (r > R && r < S * 1.15){
        float shell = smoothstep(R, R + 0.10, r) * smoothstep(S * 1.10, S * 0.90, r) * (0.35 + 0.65 * sq(r / S));
        vec3 hz = mix(tint(C_MID, mix(hueLow, hueHigh, fP)), frost, 0.35);
        col += hz * shell * (0.006 + 0.014 * open + 0.016 * drop) * (1.0 - 0.45 * build) * (1.0 + 0.4 * u_kick * u_big);
    }
    // shafts of the light behind the head, broken up by the fluff it comes through, reaching out into the dark; the
    // light's side of the head throws the most
    {
        vec2 dP = q / max(r, 1e-3);
        float sh = fbm(dP * 2.6 + 7.0 * u_seed + 0.035 * u_flow) * fbm(dP * 7.5 - 0.05 * u_flow + 3.0);
        float reach = smoothstep(0.75 * S, 1.0 * S, r) * exp(-max(r - S, 0.0) / (0.50 + 0.25 * drop));
        col += mix(deep, frost, 0.25) * sq(sh) * 3.0 * reach * (0.75 + 0.35 * dot(dP, LIGHT))
             * (0.006 + 0.016 * open + 0.030 * drop + 0.020 * u_kick * u_big) * (1.0 - 0.6 * build);
    }

    // ---- the head: three sets of seeds round the heart, from the far side to the near side. Under the cover's rim
    // only the near side's parachutes, which stand in front of it
    if (r > 0.92 * R && r < 1.25){
        for (int st = 0; st < 3; st++){
            if (r < R && st < 2) continue;              // under the cover only the near side, at its rim
            float N = setN(st), off = setOff(st);
            vec2 tr = setTilt(st);
            float lit = st == 0 ? 0.30 : st == 1 ? 1.0 : 0.36;
            float blur = st == 0 ? 0.0016 : st == 1 ? 0.0 : 0.0030;
            float turn = TURN * u_time + TAU * u_seed;
            float k0 = floor((th - turn) / TAU * N - off + 0.5);
            for (int j = -3; j <= 3; j++){
                float kf = k0 + float(j);
                float km = mod(kf, N);
                vec3 h = hash33(vec3(km, float(st) * 17.0 + 3.0, floor(u_seed * 977.0)));
                vec3 h2 = hash33(vec3(km, float(st) * 17.0 + 4.0, floor(u_seed * 977.0)));
                float a0 = (kf + off + 0.40 * (h.x - 0.5)) * TAU / N + TAU * u_seed;
                float a = a0 + TURN * u_time;
                float tilt = mix(tr.x, tr.y, h2.x);
                float f = 0.06 + 0.80 * abs(wrapPi(a)) / PI;
                float x = st >= 1 ? spring(f, mix(0.55, 0.30, f))
                                  : mix(specSoft(f, 0.03, 2.0), specSoft(f, 0.09, 3.0), 0.5);
                // its slot lets a seed go now and then (the stream on the look's clock) and on a drop's gust;
                // a new one grows in its place, its parachute opening as it does. Whether it went is asked as the
                // seed in flight asks it: of the band the slot stood in when it let go
                float grow = 1.0, gone = 99.0;             // gone: seconds since the slot last let its seed go
                if (st >= 1){
                    float n0 = floor(u_clock / PERIOD - h.z);
                    float back0 = u_clock - (n0 + h.z) * PERIOD;
                    if (back0 < u_clock_ago[CLOCK_AGO - 1]){
                        float age0 = clock_age(back0);
                        float fr = 0.06 + 0.80 * abs(wrapPi(a0 + TURN * (u_time - age0))) / PI;
                        float went = released(km, n0, st, fr, age0);
                        grow = mix(1.0, smoothstep(0.03, 0.22, back0), went);
                        gone = mix(99.0, age0, went);
                    }
                    if (h.y <= burstShare){
                        grow = min(grow, smoothstep(0.35, 1.60, since));
                        gone = min(gone, since);
                    }
                }
                float Lf = max(stalk(x, open) * (1.0 - 0.24 * build) * (1.0 + 0.12 * drop) * (0.70 + 0.60 * h2.y)
                               * (st == 1 ? 1.0 : 0.88) + 0.06 * jolt, 0.10);
                vec2 dir = vec2(sin(a), cos(a));
                vec3 u3 = vec3(dir * cos(tilt), sin(tilt));
                vec3 base = u3 * 0.90 * R;
                vec2 B = base.xy * persp(base.z);
                // bend: the breeze across the stalk, a ripple running round the head, a shiver before a drop
                vec2 across = vec2(dir.y, -dir.x);
                float sway = 0.012 * (0.4 + u_mid + 0.5 * drop) * sin(3.0 * a - 6.0 * u_clock + 6.0 * h.x)
                           + 0.006 * sq(build) * sin(31.0 * u_time + 7.0 * h.y)
                           + 0.010 * (tnoise(vec3(0.8 * u_time + 9.0 * h.x, km, 1.3 + float(st))) - 0.5) * (0.3 + open);
                float e = lit * (0.40 + 0.80 * sat(x)) * (1.0 + 0.5 * drop) * (1.0 + 0.35 * u_kick * u_big) * (1.0 + 1.4 * gust)
                        * (0.80 + 0.30 * dot(dir, LIGHT));
                vec3 fc = mix(tint(C_MID, mix(hueLow, hueHigh, f)), frost, 0.30);
                // the bare stalk a seed has just left: the seed takes off from its tip, the stalk fades in 0.4 s
                if (gone < 0.4){
                    vec2 bf = (wind - dot(wind, dir) * dir) * sq(Lf / 0.45) + across * sway * (Lf / 0.45);
                    vec3 tf = base + u3 * Lf + vec3(bf, 0.0), mf = base + u3 * (0.5 * Lf) + vec3(bf * 0.25, 0.0);
                    float sF = persp(tf.z), wb = 0.0010 * sF;
                    float dd = min(seg(q, B, mf.xy * persp(mf.z)).x, seg(q, mf.xy * persp(mf.z), tf.xy * sF).x);
                    vec3 bare = e * mix(fc, frost, 0.4) * 0.6 * fibre(dd, wb, sqrt(sq(wb) + sq(0.55 * px) + sq(blur)))
                              * (1.0 - smoothstep(0.0, 0.4, gone));
                    light += bare;
                    if (st == 2){
                        front += bare;
                        cover += luma(bare) * 0.9;
                    }
                }
                if (grow < 0.004) continue;                 // nothing has grown back yet
                float L = Lf * grow;
                e *= 0.25 + 0.75 * grow;
                vec2 bend = (wind - dot(wind, dir) * dir) * sq(L / 0.45) + across * sway * (L / 0.45);
                vec3 tip = base + u3 * L + vec3(bend, 0.0);
                vec3 mid = base + u3 * (0.5 * L) + vec3(bend * 0.25, 0.0);
                vec3 ax = normalize(tip - mid + vec3(0.0, 0.0, 1e-6));
                float sA = persp(tip.z);
                vec2 A = tip.xy * sA, M = mid.xy * persp(mid.z);
                float lb = 0.085 * (0.85 + 0.30 * h.z) * (0.30 + 0.70 * grow);
                // quick reject: this seed cannot reach q
                if (length(q - A) > (1.12 * lb + 0.02) * sA + 3.0 * blur && seg(q, B, A).x > 0.008 + 3.0 * blur) continue;
                // the parachute opens as the seed grows and as its band sounds, and folds a little before a drop
                float al = mix(0.30, 1.42, sat(sq(grow) * (0.82 + 0.18 * sat(x)) * (1.0 - 0.20 * build)));
                float nb = 80.0 + floor(32.0 * h.x);
                float spin = TAU * h.y + 0.3 * sin(u_time * (0.7 + h.z) + 5.0 * h.x);
                vec4 sl = seedLight(q, B, M, A, sA, ax, lb, al, nb, spin, blur, px, 0.0, km + 100.0 * float(st));
                vec3 add = e * (fc * sl.x * 1.6 + ember * sl.y * (1.2 + 2.0 * u_hit)) + e * mix(fc, frost, 0.4) * sl.z * 0.9;
                light += add;
                if (st == 2){
                    front += add;
                    cover += luma(add) * 0.9;
                }
            }
        }
    }

    // ---- seeds in flight: from the silhouette and the near side, on the clock's stream and on a drop's gust
    for (int st = 1; st < 3; st++){
        float N = setN(st), off = setOff(st);
        vec2 tr = setTilt(st);
        for (int i = 0; i < 88; i++){
            float kf = float(i);
            if (kf >= N) break;
            vec3 h = hash33(vec3(kf, float(st) * 17.0 + 3.0, floor(u_seed * 977.0)));
            vec3 h2 = hash33(vec3(kf, float(st) * 17.0 + 4.0, floor(u_seed * 977.0)));
            float a0 = (kf + off + 0.40 * (h.x - 0.5)) * TAU / N + TAU * u_seed;
            float tilt = mix(tr.x, tr.y, h2.x);
            float n0 = floor(u_clock / PERIOD - h.z);
            bool stale = false;                       // the stream's releases from here on are older than the history
            for (int m = 0; m < 4; m++){
                float age, kind;
                float n = n0 - float(m);
                if (m < 3){
                    if (stale) continue;
                    float back = u_clock - (n + h.z) * PERIOD;
                    if (back >= u_clock_ago[CLOCK_AGO - 1]){ stale = true; continue; }
                    age = clock_age(back);
                    kind = 0.0;
                } else {
                    if (since > 2.2 || h.y > burstShare) continue;
                    age = since;
                    kind = 1.0;
                }
                // where its slot stood on the turning head when it let go, and the band there
                float a = a0 + TURN * (u_time - age);
                float f = 0.06 + 0.80 * abs(wrapPi(a)) / PI;
                if (kind < 0.5 && released(kf, n, st, f, age) < 0.5) continue;
                vec2 dir = vec2(sin(a), cos(a));
                vec3 u3 = vec3(dir * cos(tilt), sin(tilt));
                vec3 hr = hash33(vec3(kf + 101.0 * n, float(st) + 7.0 * kind, 5.0));
                float lvl = specSoft(f, min(age, 4.2) / 4.267, 2.0);
                // it takes off from the tip of its stalk (as long as the slot's seed was, and bent by the same breeze)
                float L0 = stalk(lvl, open) * (0.70 + 0.60 * h2.y) * (st == 1 ? 1.0 : 0.88);
                vec3 start = u3 * (0.90 * R + L0) + vec3((wind - dot(wind, dir) * dir) * sq(L0 / 0.45), 0.0);
                // a drop's gust throws its seeds hard, out across the frame and some past the camera; the stream
                // only lets them go
                vec3 v0 = kind > 0.5 ? u3 * (1.3 + 1.5 * hr.x) + vec3(0.0, 0.15, 1.6 * sq(hr.y))
                                     : u3 * (0.14 + 0.26 * hr.x) + vec3(0.0, 0.04, 0.30 * (hr.y - 0.25));
                vec3 air = vec3(wind * 3.0, 0.0) + vec3(0.0, 0.07, 0.0);
                float td = kind > 0.5 ? 0.75 : 0.9;
                float ex = exp(-age / td);
                vec3 pos = start + air * age + (v0 - air) * td * (1.0 - ex);
                vec3 vel = air + (v0 - air) * ex;
                pos.xy += 0.03 * age * vec2(sin(1.3 * age + 6.0 * hr.z), cos(0.9 * age + 4.0 * hr.x));
                float sP = persp(pos.z);
                vec2 P = pos.xy * sP;
                float blurF = 0.006 * abs(pos.z) * sP + 0.5 * length(vel.xy) * sP * u_dt;
                // the same parachute that sat on the head: its size, bristles and turn, so letting go is one motion
                float lb = 0.085 * (0.85 + 0.30 * h.z);
                if (length(q - P) > (1.12 * lb + 0.06) * sP + 3.0 * blurF) continue;
                float fade = (1.0 - smoothstep(kind > 0.5 ? 1.6 : 3.2, kind > 0.5 ? 2.15 : 4.1, age))
                           * (1.0 - smoothstep(ZC - 2.8, ZC - 1.8, pos.z));
                if (fade <= 0.0) continue;
                vec3 up = vec3(0.0, 1.0, 0.0);
                // it turns to hang under its parachute as it slows, and rocks and tumbles on the air: none of that at
                // the moment it lets go, where it points the way its stalk did
                float free = 1.0 - exp(-age / 0.5);
                float tum = (0.45 + 0.35 * hr.x) * free;
                vec3 ax = normalize(mix(u3, up, 1.0 - exp(-age / 0.8))
                                    + tum * vec3(sin(1.6 * age + 9.0 * hr.x), 0.25 * sin(1.1 * age + 2.0 * hr.z), cos(1.3 * age + 3.0 * hr.y)));
                vec2 axs = ax.xy / max(length(ax.xy), 1e-4);
                float beak = 0.060 * (0.85 + 0.3 * hr.z);
                vec2 B = P - axs * beak * sP * length(ax.xy);
                vec2 M = mix(B, P, 0.5);
                float rate = 0.8 + 1.6 * hr.x;                 // it starts to turn once it is free
                float spin = TAU * h.y + rate * (age - 0.5 * free);
                float al = mix(mix(0.30, 1.42, 0.82 + 0.18 * sat(lvl)), mix(1.05, 1.45, hr.y), smoothstep(0.0, 0.6, age));
                vec4 sl = seedLight(q, B, M, P, sP, ax, lb, al, 80.0 + floor(32.0 * h.x), spin, blurF, px,
                                    smoothstep(0.0, 0.3, age), kf + 100.0 * float(st));
                // as bright as it was on the head at first, then as a seed in the air is
                float onHead = (st == 1 ? 1.0 : 0.36) * (0.40 + 0.80 * sat(lvl)) * (0.80 + 0.30 * dot(dir, LIGHT)) * (1.0 + 0.5 * drop);
                float inAir = (0.70 + 0.35 * kind) * (1.0 + 0.3 * drop) * mix(1.0, 0.65, sat(length(pos.xy) - 0.9));
                float e = fade * mix(onHead, inAir, smoothstep(0.0, 0.5, age));
                vec3 fc = mix(tint(C_MID, mix(hueLow, hueHigh, f)), frost, 0.30);
                vec3 add = e * (fc * sl.x * 1.6 + ember * sl.y + mix(fc, frost, 0.4) * sl.z * 0.9 + lantern * sl.w * 1.4);
                light += add;
                if (pos.z > 0.15){
                    front += add;
                    cover += luma(add) * 0.6;
                }
            }
        }
    }

    // ---- the song's clock: one seed, let go as the song began, drifts once across the sky above the head and is at
    // the far side as it ends. It rocks under its parachute and its seed glows like a small lantern.
    {
        float pr = progress();
        float asp = u_res.x / u_res.y;
        vec2 cp = vec2(mix(-0.82, 0.82, pr) * asp, 0.80 + 0.035 * sin(TAU * 2.0 * pr + 1.3) + 0.012 * sin(1.1 * u_time));
        vec2 cq = (cp - u_disc.xy) / kk;
        if (length(q - cq) < 0.16){
            float rock = 0.28 * sin(0.9 * u_time + 1.7) + 0.10 * sin(2.3 * u_time);
            vec3 ax = normalize(vec3(sin(rock), cos(rock), 0.35 * sin(0.7 * u_time)));
            vec2 B = cq - normalize(ax.xy) * 0.066 * length(ax.xy);
            vec4 sl = seedLight(q, B, mix(B, cq, 0.5), cq, 1.0, ax, 0.072, 1.30, 96.0, 0.4 * u_time, 0.0, px, 1.2, 991.0);
            vec3 fc = mix(tint(C_MID, 0.5 * (hueLow + hueHigh)), frost, 0.45);
            light += (0.85 + 0.25 * open) * (fc * sl.x * 1.6 + ember * sl.y + mix(fc, frost, 0.4) * sl.z * 0.9
                                             + lantern * sl.w * (1.8 + 0.6 * sin(2.0 * u_time)));
        }
    }

    col += light;
    float vis = 1.0 - clamp(cover, 0.0, 0.5);
    if (r < R) col = front;                          // under the cover only what stands in front of it shows
    return vec4(col, vis);
}
