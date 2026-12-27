/* meta
{"title": "Ocean", "family": "nature", "roles": ["main"], "energy": 1, "mood": [0.10, 0.30], "demo_palette": "deepsea",
 "affinity": ["sea", "ocean", "tidal", "undertow"],
 "disc": [0.0, 0.212, 0.27], "rings": ["spikes"],
 "ring_fx": {"shade": 0.0, "rays": 0.6, "dust": 0.0, "shock": 0.3},
 "maps": [[2048, 2048]],
 "post": {"bloom": 0.9, "threshold": 0.75}}
*/
// ocean -- night sea under a low moon, and the moon is the album disc, with the spectrum round it as
// fine spikes; the sea cuts the ring off at the waterline and shows it again, mirrored and broken by
// the waves ("missing circle_spikes (reflection of waveform spikes in water)"). The sea carries the
// sound too: the swell is the spectrum history, rolling in from the horizon. Distance is time (the
// far water is now, the water at your feet is four seconds old) and sideways is frequency, bass
// in the middle. Every beat arrives as a crest with the moon's glitter on its face.
//
// A drop's ring is on the water as well as in the sky: a ring of raised, lit water opens from the
// point under the moon and its near side runs at the camera, down the frame at an even pace, in a
// little over a second ("ring should also travel over the water towards camera like a shockwave
// blast"). Like a real blast it is fast at first and slows, and it thins out before it reaches us.
//
// The sea is a heightfield of wave trains with narrow crests and broad troughs. Each train's
// phase and height are bent by noise, so crests are short and come in groups instead of
// forming a lattice. Few octaves for the traced shape, more for the normals: the shape gives
// silhouettes, the normals give the glitter.

const float HZ = -0.156;   // the horizon's height on screen (the owner, 2026-12-11: "a few pixels" down from -0.12, then 9 px twice more)
const float FOC = 1.5;
vec3  MOON;         // direction to the moon, set in scene()
float WT;           // wave time
float g_camz, g_sw; // camera z, height of the musical swell
vec2  g_fc;         // the drop's front: its centre on the sea, far out under the moon,
float g_fr, g_fw, g_fh;   // its radius now, its half width and its height (0 while no front is running)

// Height of the drop's front at a point of the sea: a ring of raised water, growing from g_fc.
float front(vec2 xz){
    if (g_fh <= 0.0) return 0.0;
    float q = (length(xz - g_fc) - g_fr) / g_fw;
    return g_fh * exp(-q * q);
}

// The music as swell, 0..1, at a point of the sea.
float swell(vec2 q){
    float d = q.y - g_camz;
    if (d < 0.5) return 0.0;
    if (d > 28.0) return 0.0;
    // Now is the water at the bottom edge of the frame (about 7 units out); from there the swell
    // rolls away from us at 5.6 units a second.
    float f = sat(abs(q.x) / (0.55 * d + 0.5)), age = sat((d - 6.5) / 24.0);
    // broad across (five wide bands, blended), sharp along: crests roll in, they do not stand in rows
    float x = f * 4.0, i = min(floor(x), 3.0), w = smoothstep(0.0, 1.0, x - i);
    // read a little averaged (a fifteenth of a second): water has no cliffs, and a crest with a
    // sheer back face had a saw-toothed outline
    float s = mix(specSoft(0.05 + 0.17 * i, age, 2.0), specSoft(0.05 + 0.17 * (i + 1.0), age, 2.0), w);
    // It is tallest at the bottom of the frame and dies away steadily from there, gone by 27 units:
    // the far third of the sea is calm. A crest as tall as the eye is high reaches the horizon line
    // on screen however far away it is. So while the swell kept its height into the distance and
    // the eye was lower than the crests, they piled up against the line and it cut the whole shape
    // off flat ("ocean still clips waves on the flat horizontal line ... it should allow the wave
    // form to dissipate in the distance without hard clipping"). Now the eye is above all but the
    // very tallest (scene()), and a crest's top stays well under the line as it shrinks away.
    float far = 1.0 - smoothstep(7.5, 27.0, d);
    return pow(s, 1.5) * smoothstep(3.0, 7.5, d) * far * sqrt(far) * (1.0 - 0.55 * f);
}

// The sea asks for the same noise hundreds of times a pixel. Its numbers are drawn once, for each point its own and the next row's, so two
// reads get the four that a place lies between. They are mixed here: a texture's own filter is where the facets come from (see sea()).
uniform sampler2D u_map0;
#ifdef WF_MAP
vec2 map(vec2 uv){                                                               // drawn twice as fine as it is kept
    float side = 0.5 * u_map_size.x; vec2 i = floor(uv * side) - 0.5 * side;
    return vec2(hash21(i), hash21(i + vec2(0.0, 1.0)));
}
#endif
float known(vec2 p){
    vec2 i = floor(p), f = p - i, u = f * f * (3.0 - 2.0 * f);
    int half_ = textureSize(u_map0, 0).x / 2;
    if(any(greaterThan(abs(i), vec2(half_ - 2)))) return vnoise(p);
    ivec2 at = ivec2(i) + half_;
    vec2 a = texelFetch(u_map0, at, 0).rg, b = texelFetch(u_map0, at + ivec2(1, 0), 0).rg, c = mix(a, b, u.x);
    return mix(c.x, c.y, u.y);
}

// Uses the hash noise, not the noise texture: the normals are differences of this function and
// the texture's 8-bit filtering shows up in them as a grid of facets.
float sea(vec2 q, int oct, float chop){
    vec2 w = q + 3.0 * (vec2(known(q * 0.09 + vec2(0.0, 0.02 * WT)), known(q * 0.09 + vec2(13.0, 0.02 * WT))) - 0.5);
    float h = 0.0, a = 0.5, f = 0.42;
    for (int i = 0; i < oct; i++){
        float fi = float(i);
        float ang = 0.55 * fi * (mod(fi, 2.0) < 0.5 ? 1.0 : -1.0);               // fan the trains around the swell direction
        vec2 d = vec2(sin(ang), cos(ang));
        float g = known(w * f * 0.30 + 17.0 * fi + 0.03 * WT);                  // wave groups: where this train is tall, and its phase slip
        float c = pow(max(0.5 + 0.5 * sin(dot(w, d) * f + 1.4 * sqrt(f) * WT + 1.7 * fi + 5.0 * g), 0.0), chop);   // deep water: short waves run slower
        h += a * (0.45 + 1.1 * g) * (c - 0.42);
        w += 0.6 * d * (c - 0.42) * a;                                           // each train drags the next: crests bunch up
        f *= 1.85; a *= 0.55;
    }
    return h;
}

// Height of the point p (at distance t along its ray) above the sea.
float above(vec3 p, float t, float amp, float chop){
    return p.y - amp * exp(-t / 120.0) * sea(p.xz, 3, chop) - g_sw * swell(p.xz) - front(p.xz);
}

// The crossing between a point of the ray above the water (ta) and one below it (tb): false position.
float crossing(vec3 ro, vec3 rd, float ta, float ha, float tb, float hb, float amp, float chop){
    for (int j = 0; j < 5; j++){
        float tm = mix(ta, tb, ha / (ha - hb));
        float hm = above(ro + rd * tm, tm, amp, chop);
        if (hm < 0.0){ tb = tm; hb = hm; } else { ta = tm; ha = hm; }
    }
    return mix(ta, tb, ha / (ha - hb));
}

// First hit of a ray with the sea, or -1 when it meets none. The march runs through the slab that
// can contain the surface. Each step is a fraction of the height above the water, so a steep crest
// ahead is walked up to and never stepped over (linear steps did that, and its outline came out in
// terraces); the step is kept within limits that grow with distance. Waves flatten with distance.
// A ray that only grazes the top of a crest dips under the water between two samples and is out
// again at the next: missed, by a different margin for every pixel, and the crest's outline came
// out saw-toothed. So wherever the ray comes close to the water and leaves again, the lowest point
// in between is searched for (golden section), and if it is under water, that is a hit.
// Rays level with the horizon and above it are traced as well: a swell taller than the eye stands
// against the sky. (They used to be sky by decree, and every tall crest was sliced off flat along
// the horizon line: "the ocean cuts off when it clips into the horizon".)
float trace(vec3 ro, vec3 rd, float amp, float chop){
    float top = 0.85 * amp + g_sw + g_fh, t0 = 0.0, t1 = 220.0;
    if (rd.y < -1e-4){ t0 = max((ro.y - top) / -rd.y, 0.0); t1 = min((ro.y + 0.62 * amp) / -rd.y, t1); }
    else if (ro.y >= top) return -1.0;                                   // nothing out there is taller than the eye
    else t1 = rd.y > 1e-4 ? min((top - ro.y) / rd.y, g_fh > 0.0 ? 90.0 : 30.0) : (g_fh > 0.0 ? 90.0 : 30.0);   // the ray climbs out of the slab there; past 28 units no swell is left to meet, only a drop's front
    float tp = t0, hp = 1e3, ta = t0, ha = 1e3, tb = t0;
    for (int i = 0; i < 110; i++){
        float hb = above(ro + rd * tb, tb, amp, chop);
        if (hb < 0.0) return crossing(ro, rd, ta, ha, tb, hb, amp, chop);
        if (ha < hp && ha <= hb && ha < 0.6 * (tb - tp)){                // closest at the sample before, and close: did it dip under in between?
            float l = tp, r = tb;
            for (int j = 0; j < 7; j++){
                float m1 = mix(l, r, 0.382), m2 = mix(l, r, 0.618);
                if (above(ro + rd * m1, m1, amp, chop) < above(ro + rd * m2, m2, amp, chop)) r = m2; else l = m1;
            }
            float tm = 0.5 * (l + r), hm = above(ro + rd * tm, tm, amp, chop);
            if (hm < 0.0) return crossing(ro, rd, tp, hp, tm, hm, amp, chop);
        }
        tp = ta; hp = ha; ta = tb; ha = hb;
        tb += clamp(0.45 * hb, 0.010 + 0.008 * tb, 0.20 + 0.07 * tb);
        if (tb > t1) break;
    }
    return rd.y < -1e-4 ? min(max(tb, ro.y / -rd.y), t1) : -1.0;         // a downward ray that found nothing meets the far, flat sea
}

// Small water: the wind's ripples, far too fine to trace, bent into the normal. Five sizes from
// 0.8 units down to 5 cm, each drifting its own way, longer across the wind than along it. Without
// them the sea was smooth folds with a satin sheen: liquid metal, not water. A size fades out where
// it gets smaller than what a pixel covers on the water (`foot`: it would only sparkle as noise).
// Returns the slope they add.
vec2 ripple(vec2 xz, float foot){
    vec2 g = vec2(0.0);
    float f = 2.4, a = 0.034;
    for (int i = 0; i < 5; i++){
        float fi = float(i), k = exp(-foot * foot * f * f);
        if (k > 0.02){
            vec2 q = xz * vec2(0.6, 1.0) * f + vec2(0.23 * fi - 0.3, -0.55 - 0.21 * fi) * WT * (1.0 + 0.45 * fi) + 7.3 * fi;
            float n0 = known(q);
            g += a * k * f * vec2(0.6 * (known(q + vec2(0.3, 0.0)) - n0), known(q + vec2(0.0, 0.3)) - n0) / 0.3;
        }
        f *= 2.0; a *= 0.52;
    }
    return g;
}

vec3 seaNormal(vec2 xz, float t, float amp, float chop, float foot){
    float e = 0.02 + 0.005 * t;                   // wider footprint with distance: far glitter stays calm
    float h0 = sea(xz, 6, chop), e2 = 0.12 + 0.02 * t, s0 = swell(xz);
    vec2 r = ripple(xz, foot) * (0.55 + 0.75 * u_energy);                // a calm passage has smoother water
    if (g_fh > 0.0){                                                     // the front's own slope
        vec2 dv = xz - g_fc;
        float dl = max(length(dv), 1e-3), q = (dl - g_fr) / g_fw;
        r += (dv / dl) * (g_fh * exp(-q * q) * -2.0 * q / g_fw);
    }
    return normalize(vec3(amp * (h0 - sea(xz + vec2(e, 0.0), 6, chop)) / e + g_sw * (s0 - swell(xz + vec2(e2, 0.0))) / e2 - r.x, 1.0,
                          amp * (h0 - sea(xz + vec2(0.0, e), 6, chop)) / e + g_sw * (s0 - swell(xz + vec2(0.0, e2))) / e2 - r.y));
}

// direct = seen by the camera (adds the disc and stars); reflections get the glow only and the
// water adds its own specular lobes, which keeps the glitter controllable.
vec3 sky(vec3 d, bool direct, float mr){
    float h = sat(d.y);
    vec3 c = mix(C_LOW * 0.10 + C_BG * 0.5, C_BG * 0.12, pow(h, 0.45));
    float m = max(dot(d, MOON), 0.0);
    float pump = 1.0 + 0.5 * u_kick * (0.3 + 0.7 * u_big) + 0.4 * u_energy;
    c += (C_HI * 0.45 * pow(m, 70.0 + 220.0 * u_build) + C_MID * 0.10 * pow(m, 8.0)) * pump;   // halo, tightens on the build
    float da = max(acos(min(m, 1.0)) - atan(u_disc.z / FOC), 0.0);                             // how far outside the moon's edge, as an angle
    c += (C_HI * 0.36 * exp(-da / 0.040) + mix(C_MID, C_HI, 0.4) * 0.20 * exp(-da / 0.17)) * (0.8 + 0.3 * u_energy) * (1.0 - 0.4 * u_build);   // a plain moon needs its glow: without a ring round it, it looked cut out
    c += C_MID * 0.10 * exp(-9.0 * h) * (0.3 + 0.7 * m * m);                                   // horizon haze, brightest under the moon
    if (direct){
        vec2 sp = d.xy / (1.0 + d.z) * 3.0;
        c += vec3(stars(sp, 9.0) + stars(sp + 5.0, 21.0)) * smoothstep(0.03, 0.25, h) * (1.0 - pow(m, 30.0));
    }
    if (u_drop > 0.001){                                                                      // the drop lights the sky
        float az = atan(d.x, d.z);
        float bd = (h - 0.30 - 0.06 * sin(2.0 * az + 0.2 * WT)) / 0.13;
        float fol = fbm(vec2(5.0 * az + 0.1 * WT, 2.0 * h - 0.15 * WT));
        c += mix(C_MID, C_HI, fol) * exp(-bd * bd) * fol * fol * u_drop;
    }
    c += C_HOT * exp(-28.0 * h) * 0.6 * u_impact;                                              // flash along the horizon (the engine adds its own)
    return c;
}

vec4 scene(vec2 p, vec2 uv){
    WT = 0.55 * u_flow + 100.0 * u_seed;
    float amp = (0.40 + 0.30 * u_energy + 0.12 * u_bass + 0.25 * u_drop) * (1.0 - 0.5 * u_build);   // build: the sea holds its breath
    float chop = 1.1 + 0.3 * u_energy + 0.8 * u_drop;
    float mr = 0.0;
    MOON = normalize(vec3(u_disc.x, u_disc.y - HZ, FOC));                // the album disc is the moon
    g_sw = 0.9 * (0.25 + 0.55 * u_energy + 0.35 * u_drop) * (1.0 - 0.5 * u_build);

    // The lens is shifted, not tilted, and the camera does not turn: the horizon and the moon stay put.
    vec3 ro = vec3(0.0, 0.0, 0.9 * u_flow);
    g_camz = ro.z;
    // The drop's front (u_hits holds the hit a drop starts on, and no other): a ring that opens from a point 160
    // units out, on the horizon under the moon. Its radius is chosen so that its near side goes down the frame at a
    // nearly even pace, from the horizon to the bottom edge (on the water that is fast at first and ever slower, as a
    // blast wave is). A crisp hit's front lives 1.25 s, a soft one's (a calm song) 2.2 s; it is tallest when
    // young and has thinned to nothing by the time its near side is at our feet. It opened 26 units out once, under
    // the horizon, and its sides bent away from us at the frame's edges: it did not come from the badge (the owner,
    // 2026-12-11). From 160 units out the whole visible front comes at us, its far side is in the sea mist, and it
    // keeps a slight bow (from 400 it was a straight line).
    const float FD = 160.0, EYE = 1.85;
    g_fh = 0.0;
    float fa = u_hits[0].x / mix(1.25, 2.2, u_hits[0].z), flit = 0.0;
    if (u_hits[0].y > 0.0 && fa < 1.0){
        float yd = FOC * EYE / FD + 0.85 * pow(fa, 1.3);                 // how far under the horizon its near side is, on screen
        g_fc = vec2(0.0, ro.z + FD);
        g_fr = FD - FOC * EYE / yd;
        g_fw = 0.45 + 0.50 * fa;
        flit = min(u_hits[0].y, 1.3) * smoothstep(0.0, 0.05, fa) * (1.0 - smoothstep(0.55, 1.0, fa));
        g_fh = flit * 0.50 * (1.0 - 0.45 * fa);
    }
    ro.y = EYE + 0.5 * amp * sea(ro.xz, 2, 1.0) + 0.05 * sin(0.4 * WT);                // ride the swell, with the eye above it
    vec3 rd = normalize(vec3(p.x, p.y - HZ, FOC));

    // the song's clock: a ship crosses the horizon once, left to right: a dark hull against the
    // glow, and one warm light at its masthead
    float xs = mix(-1.70, 1.70, progress()), pxl = 2.0 / u_res.y;
    vec2 sh = p - vec2(xs, HZ + 0.0015 * sin(0.9 * u_time));                 // from its waterline
    vec2 ml = sh - vec2(-0.004, 0.0195);                                     // from its masthead light
    vec3 lamp = mix(C_HI, C_HOT, 0.7) * (exp(-dot(ml, ml) / 5.0e-6) * 1.0 + glow(length(ml), 0.007) * 0.09);

    float t = trace(ro, rd, amp, chop);
    if (t < 0.0){
        vec3 sk = sky(rd, true, mr);
        // The hull goes on under its waterline, deeper than the boat rides up and down (0.0015): at the top of its ride
        // it stood on the sea's line with a pixel of sky under it. Now its edge is 2.5 px under the horizon at every
        // moment and size of picture, so it is solid dark to 1.5 px under (the edge is 2 px soft), more than a pixel into
        // the water (rays meet the water from at most a quarter of a pixel under the horizon, at 4K), which hides that
        // part ("make sure the ocean boat is at least 1px into the water across the whole song").
        float sunk = 0.0015 + 2.5 * pxl;
        float hull = max(abs(sh.x) - (0.017 - 0.4 * sh.y), max(-(sh.y + sunk), sh.y - 0.0065));          // a low hull, wider at the deck... seen from far
        float house = max(abs(sh.x + 0.004) - 0.0055, max(0.0060 - sh.y, sh.y - 0.0125));       // the wheelhouse
        float mast = max(abs(sh.x + 0.004) - 0.0009, max(0.0120 - sh.y, sh.y - 0.0190));
        float boat = smoothstep(pxl, -pxl, min(hull, min(house, mast)));
        sk = mix(sk, C_BG * 0.03, boat);
        // The boat and its light are in front of the moon's ring: the ring is hidden where they are (alpha is
        // the ring's and the disc's visibility). It was drawn over them ("should draw in front of it").
        return vec4(sk + lamp, 1.0 - max(boat, sat(exp(-dot(ml, ml) / 5.0e-6))));
    }
    vec3 pos = ro + rd * t;
    float A = amp * exp(-t / 120.0);
    float foot = 2.0 / u_res.y / FOC * t * t / max(ro.y - pos.y, 0.3);    // what a pixel covers on the water, along the view
    float rough = 1.0 - exp(-30.0 * foot * foot);                        // the ripples it can no longer show: they are roughness now
    vec3 n = seaNormal(pos.xz, t, A, chop, foot);
    vec3 rf = reflect(rd, n);
    rf.y = abs(rf.y);

    float facing = sat(dot(n, -rd));
    float fre = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    float crest = smoothstep(0.10, 0.60, pos.y / max(A, 1e-3));
    float toward = pow(sat(dot(normalize(rd.xz), normalize(MOON.xz))), 4.0);
    float sw = swell(pos.xz);                                            // the crests of the music carry the glitter
    // The water itself: dark where you look down into it, and the moon's light comes through the
    // thin tops of the waves that stand between you and it.
    vec3 body = C_BG * 0.30 + C_LOW * 0.05 * (0.4 + 0.6 * facing)
              + mix(C_LOW, C_MID, 0.7) * 0.16 * crest * (0.25 + 0.75 * toward) * (0.6 + 0.8 * sw);
    vec3 col = mix(body, sky(rf, false, mr), fre);

    // Glitter. Near, where the ripples are drawn, the moon is a scatter of small hard glints. Far,
    // where a pixel holds a thousand ripples, it is their sum: a soft band.
    float sp = max(dot(rf, MOON), 0.0);
    float gl = (pow(sp, mix(1300.0, 240.0, rough)) * mix(9.0, 2.4, rough) * (0.5 + 1.5 * u_high) + pow(sp, 150.0) * 0.20 + pow(sp, 26.0) * 0.035)
             * (0.55 + 2.2 * sw) * (1.0 + 0.4 * u_kick * (0.3 + 0.7 * u_big));
    float fnt = g_fh > 0.0 ? front(pos.xz) / g_fh : 0.0;                // 0..1 across the drop's front
    gl *= 1.0 + 3.0 * fnt * flit;                                        // the front carries the moon's glitter on its face
    gl = 1.0 - exp(-0.8 * gl);
    col += mix(C_HI, C_HOT, gl * gl) * gl * 2.1;
    col += mix(C_MID, C_HI, 0.5) * sw * sw * 0.08 * toward;              // and a little of the moon's colour on the swell

    // The ring round the moon, mirrored. Looked up twice: once in water a good deal calmer than this sea is, so
    // the image keeps the ring's shape under the horizon (a mirror image that the swell bends), and once in the
    // water as it is, which breaks it into glints. Brightest far out, where water mirrors best.
    vec3 r1 = reflect(rd, normalize(mix(vec3(0.0, 1.0, 0.0), n, 0.13))), r2 = rf;
    r1.y = abs(r1.y);
    vec2 p1 = r1.xy / max(r1.z, 0.08) * FOC + vec2(0.0, HZ), p2 = r2.xy / max(r2.z, 0.08) * FOC + vec2(0.0, HZ);
    vec3 mir = 0.42 * (ring_light(p1) + ring_light(p1 + vec2(0.0, 2.0 * pxl))) + 0.30 * ring_light(p2);
    col += mir * (0.40 + 0.60 * fre) * 1.25 * step(0.0, r1.z);

    // The drop's front itself: lit water, hot along its crest.
    col += mix(C_HI, C_HOT, 0.3 + 0.5 * fnt) * fnt * fnt * flit * (0.30 + 0.55 * facing);

    // Sea mist: the far water takes the colour of the sky it meets, so there is no hard line where
    // they join. ("Can the horizon not be a horizontal line?") Near water is clear.
    vec3 hz = sky(normalize(vec3(rd.x, 0.004, rd.z)), false, mr);
    col = mix(col, hz, 0.97 * (1.0 - exp(-t * t / 2100.0)));
    float below = max(HZ - p.y, 0.0);                                    // the masthead light on the water: a short broken streak
    col += mix(C_HI, C_HOT, 0.7) * exp(-abs(sh.x + 0.004 + 0.003 * sin(70.0 * below + 3.0 * u_time)) / 0.0035) * exp(-below / 0.030) * 0.30 * (0.6 + 0.8 * sw);
    col += lamp;
    return vec4(col, 0.0);                                               // the sea is in front of the moon's ring
}
