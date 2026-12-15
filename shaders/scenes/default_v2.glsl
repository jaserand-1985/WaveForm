/* meta
{"title": "Default v2", "family": "channel", "roles": ["optin"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "static",
 "disc_art": "emblem", "disc_meter": true, "disc": [0.0, 0.0, 0.38], "rings": ["spikes"], "hit_soft": 0.75, "kick_light": 1.0,
 "ring_fx": {"shade": 0.0, "rays": 0.7, "dust": 0.35, "shock": 0.3, "rim": 0.6},
 "post": {"bloom": 0.65, "threshold": 0.9, "vignette": 0.65}}
*/
// default_v2 -- the channel look with the spikes ring. The owner, on seeing circle_spikes round a disc: "looks
// like a great default_v2. The new circle_spikes scene should just be a copy of the default scene with
// circle_none replaced with circle_spikes, that's it." So this is emblem.glsl line for line (the StaticTrapeze
// emblem in the disc, the cover as a faint soft backdrop at 0.95 of the frame, the halo, the song's clock, the
// soft slow hits) without the bars emblem.glsl draws for itself: the ring layer draws the spectrum here, as
// circle_spikes' needles. Change one of the two files and the other wants the same change.
// Never picked by itself (role "optin"): python -m stviz --look default_v2, or the menu.

#define PX (2.0 / u_res.y)

// The backdrop at p: rgb, and in a how much of it shows there. The cover at 0.95 of the frame, its
// edges dissolving over a border nearly half the frame's half height wide. Never at rest: a long
// breath of size, a slow sway, a touch nearer when the song is loud. The border goes with it.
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
    float r = length(d), R = u_disc.z;
    if(u_badge_light == 2 && r < R - 4.0 / u_res.y) return vec4(meter(d / R, 1.0), 1.0);   // the badge's own equalizer (common.glsl)

    // ---- the cover, out of focus and dim. Loud passages open it up; a quiet one leaves a ghost.
    float open = sat(0.20 + 0.80 * u_energy + 0.30 * u_drop);
    vec4 bk = back(p, mix(1.1, 0.9, open));
    vec3 bg = art_cap(bk.rgb * art_gain(0.022), 0.12);
    bg = mix(vec3(luma(bg)), bg, 0.88);                                             // a touch of its colour given up: it is the backdrop
    bg *= (0.60 + 0.60 * open) * (1.0 + 0.07 * u_kick * u_big) * (1.0 - 0.25 * u_build);
    bg *= bk.a;                                                                     // the soft border
    bg *= mix(1.0, 0.55, smoothstep(0.70, 2.0, length(p * vec2(0.78, 1.0))));      // the corners fall away a little more,
    bg *= mix(0.50, 1.0, smoothstep(R * 1.2, R * 3.0, r));                          // and so does the pool the figure stands in
    vec3 col = bg + C_BG * 0.35;

    // ---- a halo behind the emblem: the bass opens it, a drop holds it open
    float halo = exp(-max(r - R, 0.0) / (0.30 + 0.12 * u_bass + 0.10 * u_drop));
    col += mix(C_LOW, C_MID, 0.55) * halo * (0.10 + 0.13 * u_bass + 0.16 * u_drop);

    // ---- the song's clock: an orbit, and a bead that goes round it once
    float RO = 0.90 * u_disc0 / 0.38, t = progress();             // with the disc: lyrics shrink the figure (gl.Engine.layout)
    float ang = fract(atan(d.x, d.y) / TAU);                                       // 0 at the top, clockwise
    float line = circle_line(r, RO, 0.0012 + PX);
    float gone = smoothstep(t + 0.0015, t - 0.0015, ang);                          // the way it has come
    float tail = gone * exp(-(t - ang) * 26.0);                                    // brightest just behind the bead
    col += C_HI * line * (0.045 + 0.16 * gone + 0.55 * tail);
    float bd = length(d - RO * vec2(sin(TAU * t), cos(TAU * t)));
    col += mix(C_HI, C_HOT, 0.6) * (1.3 * glow(bd, 0.0055) + 0.22 * glow(bd, 0.022)) * (0.85 + 0.35 * u_kick * u_big);
    return vec4(col, 1.0);
}
