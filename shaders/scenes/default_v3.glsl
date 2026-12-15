/* meta
{"title": "Default v3", "family": "channel", "roles": ["optin"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "static",
 "disc_art": "emblem", "disc_meter": true, "disc": [0.0, 0.0, 0.38], "rings": ["none"], "hit_soft": 0.75, "kick_light": 1.0,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.28, "rim": 0.0},
 "post": {"bloom": 0.72, "threshold": 0.85, "vignette": 0.65}}
*/
// default_v3 -- the classic round visualizer, done as well as this engine can: the look a music channel is known
// by. (The owner: "a very very nice high quality visualization similar to the signature NoCopyrightSounds one ...
// candidate for a default_v3". This is our own picture in that tradition, nothing of theirs is in it.)
//
//   The emblem in a disc that bounces with the bass.
//   The spectrum round it as one smooth, filled, living outline: white in front, and behind it three more of the
//   same outline in the cover's colours, each a little later and a little larger. A hit throws the white out
//   first and the colours follow and overshoot it, so every beat opens a fan of colour and folds it away again.
//   Bass is at the top, as in every ring style of this engine, and the spectrum runs down both sides to the
//   treble at the bottom: left and right are mirror images. Part of every outline is the bass itself, the same
//   all the way round, so a kick swells the whole figure and the single bands ride on that as bumps: a living
//   circle, not a creature with limbs. (Tried and dropped: top and bottom mirrored too, which stood there as a
//   rounded box in a drop; and the bare bands with the bass at the bottom, which hung two tails off the emblem.)
//   A field of soft dots streams out of the centre at the viewer: slow when the song idles, faster as it
//   fills, a push on every kick. Near ones are large and out of focus.
//   The cover and the disc are laid out as in Default and Default v2 (the owner: "for Default v3 we should be using
//   the same cover art layout sizing and such as default v1 and v2"): the emblem's disc at 0.38, the cover as the
//   backdrop at 0.95 of the frame, a little soft, its edges dissolving into the dark. back() is theirs line for line.
//   The song's clock is a hairline along the bottom edge that fills from left to right.
//
// Never picked by itself (role "optin"): python -m stviz --look default_v3, d3 in the menu.

#define PX (2.0 / u_res.y)

// The spectrum at f (0 = bass .. 1 = treble), `age` seconds ago, 0..1, as a rounded line: NC values across the
// spectrum, each a broad band, joined by a cubic B-spline. A spline has no corners however the values jump, and
// the values are mirrored past both ends, so the line also crosses the two axes of the figure without a kink.
const float NC = 25.0;
float ctl(float j, float a){
    j = abs(j);
    j = j > NC - 1.0 ? 2.0 * (NC - 1.0) - j : j;
    return specSoft(0.085 + 0.66 * j / (NC - 1.0), a, 1.4);
}
float band(float f, float age){
    float a = age / 4.27, u = f * (NC - 1.0), i = floor(u), t = u - i, t2 = t * t, t3 = t2 * t;
    float s = ((1.0 - 3.0 * t + 3.0 * t2 - t3) * ctl(i - 1.0, a) + (3.0 * t3 - 6.0 * t2 + 4.0) * ctl(i, a)
             + (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) * ctl(i + 1.0, a) + t3 * ctl(i + 2.0, a)) / 6.0;
    // In a loud passage every band is well up, and an outline that follows the bare level is a fat ring. So the
    // level is read above a floor and steepened: what stands out are the bands that lead.
    float own = pow(sat((s - 0.20) / 0.80), 1.6) * mix(1.0, 0.80, f);     // the bass leads, the treble is finer
    float all = pow(sat((specSoft(0.10, a, 3.2) - 0.15) / 0.85), 1.4);    // the bass, for the whole figure
    return 0.36 * all + 0.64 * own;
}

// Dots streaming out of the centre toward the eye. Nine sheets of them at different depths; a sheet is a grid
// of cells with at most one dot each, and comes nearer all the time: its dots spread, grow and go out of focus,
// and when it has passed the eye it starts again far away with new dots.
vec3 dots(vec2 p, float lift){
    vec3 acc = vec3(0.0);
    float tr = 0.030 * u_flow + 0.010 * u_kick_acc + 7.0 * u_seed;        // how far they have come: the song's pace, and a push per kick
    for (int i = 0; i < 9; i++){
        float ph = float(i) / 9.0 - tr, z = fract(ph), cyc = floor(ph);   // z: 1 far away .. 0 at the eye
        float zd = 0.12 + 1.60 * pow(z, 1.6);                             // depth; a dot at w is seen at w / zd
        vec2 w = p * zd * 4.5 + 17.0 * float(i);                          // which cell of this sheet the pixel looks into
        vec2 id = floor(w);
        vec3 h = hash23(id + 131.0 * float(i) + 57.0 * cyc);
        if (h.z < 0.42) continue;                                         // some cells are empty
        vec3 g = hash23(id + 7.7 + 131.0 * float(i) + 57.0 * cyc);
        float size = 0.35 + 1.25 * g.x * g.x;
        float blur = 1.0 + 5.0 * smoothstep(0.40, 0.0, z);                // out of focus near the eye
        float rad = 0.034 * size * blur;                                  // in the sheet's cell units: it grows on screen as the sheet nears
        vec2 dv = w - id - (0.5 + (h.xy - 0.5) * (0.92 - 2.0 * min(rad, 0.42)));
        float d = length(dv);
        float far_ = smoothstep(1.0, 6.0, blur);                           // 0 in focus .. 1 a bokeh disc
        float disc = smoothstep(rad, rad * mix(0.25, 0.86, far_), d);     // a soft point far off, a flat bokeh disc up close,
        disc *= 1.0 + 0.55 * far_ * smoothstep(0.55 * rad, 0.92 * rad, d); // with the brighter rim a lens gives one
        float life = smoothstep(1.0, 0.86, z) * smoothstep(0.0, 0.10, z); // fades in far away, and out as it passes
        float tw = 0.75 + 0.25 * sin(u_time * (0.8 + 3.0 * g.y) + TAU * g.z);
        vec3 c = mix(mix(C_HOT, vec3(1.0), 0.5), mix(C_MID, C_HI, g.y), mix(0.30 * g.z + 0.25, 0.92, far_));   // up close they take the cover's colour
        acc += c * disc * life * tw * (0.30 + 1.9 * g.x * g.x) / (0.40 + 0.60 * blur * blur) * mix(1.0, 0.36, far_) * lift;
    }
    return acc;
}

// The backdrop at p, as Default and Default v2 have it (emblem.glsl): rgb, and in a how much of it shows there. The
// cover at 0.95 of the frame, its edges dissolving over a border nearly half the frame's half height wide. Never at
// rest: a long breath of size, a slow sway, a touch nearer when the song is loud. The border goes with it.
vec4 back(vec2 p, float lod){
    float asp = u_res.x / u_res.y;
    float z = 0.95 * (1.0 + 0.010 * sin(u_time * 0.045 + TAU * u_seed) + 0.012 * u_energy + 0.004 * u_bass);
    vec2 sway = 0.008 * vec2(sin(u_time * 0.031 + 4.0 * u_seed), cos(u_time * 0.023 + 9.0 * u_seed));
    vec2 c = (p - sway) / z;                                    // the cover's own space: its edges at |c.x| = asp, |c.y| = 1
    vec2 e = vec2(asp, 1.0) - abs(c);                            // how far inside each edge
    float m = smoothstep(0.0, 0.52, e.x) * smoothstep(0.0, 0.44, e.y);
    return vec4(art_soft(c / vec2(2.0 * asp, 2.0) + 0.5, lod), m * m * (3.0 - 2.0 * m));
}

vec4 scene(vec2 p, vec2 uv){
    vec2 d = p - u_disc.xy;
    float r = length(d), R = u_disc.z, k = ring_k(), asp = u_res.x / u_res.y;
    if(u_badge_light == 2 && r < R - 4.0 / u_res.y) return vec4(meter(d / R, 1.0), 1.0);   // the badge's own equalizer (common.glsl)
    float open = sat(0.20 + 0.80 * u_energy + 0.30 * u_drop);

    // ---- the backdrop: the cover, a little soft and dim, as in Default and Default v2. Loud passages open it up.
    vec4 bk = back(p, mix(1.1, 0.9, open));
    vec3 bg = art_cap(bk.rgb * art_gain(0.022), 0.12);
    bg = mix(vec3(luma(bg)), bg, 0.88);                                             // a touch of its colour given up: it is the backdrop
    bg *= (0.60 + 0.60 * open) * (1.0 + 0.07 * u_kick * u_big) * (1.0 - 0.25 * u_build);
    bg *= bk.a;                                                                     // the soft border
    bg *= mix(1.0, 0.55, smoothstep(0.70, 2.0, length(p * vec2(0.78, 1.0))));      // the corners fall away a little more,
    bg *= mix(0.50, 1.0, smoothstep(R * 1.2, R * 3.0, r));                          // and so does the pool the figure stands in
    vec3 col = bg + C_BG * 0.35;
    col += mix(C_LOW, C_MID, 0.5) * exp(-r * r / 0.55) * (0.05 + 0.10 * u_bass + 0.10 * u_drop);   // a pool of light the figure stands in

    // ---- the dots, behind the figure
    col += dots(p, (0.45 + 0.75 * open) * (1.0 + 0.35 * u_kick * u_big)) * smoothstep(R * 0.9, R * 1.6, r);

    // ---- the spectrum: four outlines, the far ones first. Each is filled from the disc out to its line.
    // f is 0 at the top of the figure (bass) and 1 at its bottom (treble), the same down both sides.
    float f = abs(atan(d.x, d.y)) / PI;
    // The cover sits as large as in Default and Default v2 (meta "disc"); the outlines keep the height they had
    // round the smaller disc this look started with, so a drop still stays inside the frame.
    float H = (0.203 + 0.049 * u_drop) * k * (1.0 - 0.30 * u_build);
    float glowSum = 0.0;
    for (int L = 3; L >= 0; L--){
        float fl = float(L);
        float a = band(f, 0.036 * fl + 0.010 * fl * fl);                               // 0, 0.046, 0.112, 0.198 s ago
        float edge = R + (0.010 + 0.013 * fl) * k + a * H * (1.0 + 0.36 * fl);         // the later, the larger
        float cov = smoothstep(PX, -PX, r - edge);
        float rim = exp(-max(r - edge, 0.0) / (0.010 + 0.012 * fl));                   // light just outside its line
        vec3 c = L == 0 ? mix(C_HOT, vec3(1.0), 0.65) * (0.92 + 0.22 * a)
               : (L == 1 ? mix(C_HI, C_HOT, 0.25) * (0.95 + 0.5 * a) : (L == 2 ? C_MID * (0.85 + 0.5 * a) : mix(C_LOW, C_MID, 0.35) * (0.70 + 0.4 * a)));
        float al = L == 0 ? 1.0 : (L == 1 ? 0.92 : (L == 2 ? 0.80 : 0.62));
        col += c * rim * (1.0 - cov) * (L == 0 ? 0.20 : 0.14) * (0.4 + a);
        col = mix(col, c, cov * al);
        glowSum += a;
    }
    // the white one is not flat: it is brightest along its line and a shade deeper toward the emblem, which sits in it
    col *= 1.0 - 0.30 * exp(-max(r - R, 0.0) / (0.020 * k)) * smoothstep(R * 0.98, R * 1.02, r);

    // ---- the song's clock: a hairline along the bottom edge
    float t = progress(), x01 = (p.x / asp) * 0.5 + 0.5;
    float bar = smoothstep(1.5 * PX, 0.0, abs(p.y + 0.978) - 0.0010);
    col += mix(C_HI, C_HOT, 0.4) * bar * (0.07 + 0.45 * smoothstep(t + 0.002, t - 0.002, x01)) * smoothstep(0.0, 0.03, x01) * smoothstep(1.0, 0.97, x01);
    return vec4(col, 1.0);
}
