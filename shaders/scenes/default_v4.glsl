/* meta
{"title": "Default v4", "family": "channel", "roles": ["optin"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "static",
 "disc_art": "emblem", "disc": [0.0, 0.0, 0.38], "rings": ["none"], "hit_soft": 0.38, "ring_soft": 0.60, "kick_light": 1.0,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.32, "rim": 0.0},
 "post": {"bloom": 0.67, "threshold": 0.82, "vignette": 0.46, "grain": 0.63, "ca": 0.56, "punch": 0.55}}
*/
// Default v4 | The glasswing
// The iris reads the live spectrum. Behind it the same sound travels out along two
// wings of light, so the last second of music is still in the picture.
// All dimensions below are in the badge's space, including when it lifts for lyrics.

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }

// Split the light from the cover into a few adjacent colours and one contrasting
// reflection. Turn about the grey axis, retaining the character of muted palettes.
vec3 tint(vec3 c, float angle){
    vec3 axis = vec3(0.57735027);
    vec3 v = c * cos(angle) + cross(axis, c) * sin(angle) + axis * dot(axis, c) * (1.0 - cos(angle));
    v = max(v, vec3(0.0));
    return v / max(0.045, 0.70 * max(v.r, max(v.g, v.b)) + 0.66 * luma(v));
}

// The cover in a channel look is already 16:9. Keep its full width and let the
// edges fall into the dark, as in the other Defaults.
vec3 backdrop(vec2 p, float r, float lift){
    vec2 extent = vec2(u_res.x / u_res.y, 1.0);
    vec2 drift = 0.008 * vec2(sin(0.031 * u_time + 4.0 * u_seed), cos(0.023 * u_time + 9.0 * u_seed));
    float zoom = 0.95 * (1.0 + 0.010 * sin(0.045 * u_time + TAU * u_seed) + 0.012 * u_energy + 0.004 * u_bass);
    vec2 c = (p - drift) / zoom, e = extent - abs(c);
    float m = smoothstep(0.0, 0.52, e.x) * smoothstep(0.0, 0.44, e.y);
    vec3 pic = art_soft(c * 0.5 / extent + 0.5, 0.94 + 1.05 * (1.0 - smoothstep(0.44, 0.96, r)));
    pic = art_cap(pic * art_gain(0.024), 0.115);
    return C_BG * 0.44 + mix(vec3(luma(pic)), pic, 0.90) * smoothstep(0.0, 1.0, m)
         * (0.72 + 0.48 * lift) * mix(0.16, 1.0, smoothstep(0.46, 1.07, r)) * (1.0 - 0.38 * u_build);
}

// A pin of light in a polished, recessed track makes one circuit per song.
vec3 bezel(float r, float R, float th, float px, vec3 ink, vec3 rim, vec3 foil){
    float h = r - R, lap = progress(), f = fract(th / TAU);
    float along = sat(0.5 + (lap - f) * TAU * r / (2.0 * px));
    float glint = pow(abs(sin(th + u_flow * 0.13)), 12.0);
    float shine = 0.18 + 0.48 * glint + 0.32 * sq(cos(3.0 * th - u_flow * 0.16));
    vec3 light = mix(ink, rim, shine);
    vec3 c = light * (0.013 + 0.14 * shine);
    c += rim * (0.08 + 1.45 * shine) * bell((h - 0.004) / (0.0012 + 0.46 * px));
    c += light * 0.23 * shine * bell((h - 0.009) / 0.003);
    c *= 1.0 - 0.91 * smoothstep(0.009, 0.014, h);
    c += mix(ink, foil, along) * (0.10 + 1.1 * along) * bell((h - 0.019) / (0.0026 + 0.35 * px));
    c += foil * along * (0.05 + 0.5 * exp(-max(lap - f, 0.0) * 45.0)) * glow(h - 0.019, 0.007);
    c += light * (0.04 + 0.8 * shine) * bell((h - 0.029) / (0.0011 + 0.5 * px));
    return c;
}

float starburst(vec2 d, float s){
    vec2 v = abs(d) / s;
    return 2.5 * exp(-dot(v,v)) + 0.44 * glow(length(v), 2.2)
         + 0.9 * exp(-v.x * 0.14 - v.y * 3.7) + 0.7 * exp(-v.y * 0.23 - v.x * 3.7);
}

// A cloud of backlit dust, in perspective. In log-polar space the particles
// accelerate and spread as they come closer. A cell's angle wraps at the seam.
vec3 dust(float r, float th, float lift, float spread, float late, vec3 ink, vec3 rim, vec3 fire){
    vec3 sum = vec3(0.0);
    float logR = log(max(r, 0.1));
    float t = u_flow + 0.14 * u_time + 0.10 * u_kick_push;
    for(int j = 0; j < 5; ++j){
        float i = float(j), layer = i / 4.0;
        float sectors = 29.0 + 12.0 * i;
        float speed = 0.135 - 0.021 * i;
        float a = th / TAU + 0.028 * sin(i * 3.8 + 0.17 * t + logR * 2.1);
        vec2 g = vec2(a, (logR - speed * t) / TAU) * sectors;
        vec2 id = floor(g);
        vec3 h = hash23(vec2(mod(id.x, sectors), id.y + 177.0 * i + floor(u_seed * 737.0)));
        float density = 0.81 - 0.088 * spread;
        if(h.z < density) continue;
        vec2 v = fract(g) - 0.5 - (h.xy - 0.5) * 0.56;
        float bokeh = (1.0 - layer) * smoothstep(0.78, 1.71, r) * sq(h.x);
        float w = 0.013 + 0.021 * h.z * h.z + 0.106 * bokeh;
        v.y /= 1.0 + spread * (1.0 - bokeh) * (0.19 + 0.53 * h.y);
        float dist = length(v) / w;
        float light = bell(dist * 1.26) + 0.10 * bell(dist * 0.43);
        light = mix(light, 0.69 * (1.0 - smoothstep(0.57, 1.05, dist)), bokeh);
        float tw = 0.25 + 0.75 * sq(sin(h.y * 63.0 + u_time * (0.79 + h.x * 1.65)));
        float weight = sq(smoothstep(density, 1.0, h.z));
        float lit = 1.09 * weight * tw / (1.0 + 16.0 * bokeh);
        vec3 color = mix(mix(ink, rim, h.x), fire, smoothstep(0.74 - 0.24 * late, 0.93, h.y));
        sum += mix(color, C_HOT, 0.24 * weight) * (light * lit);
    }
    return sum * (0.57 + 0.17 * lift + 0.22 * spread) * smoothstep(0.48, 0.79, r);
}

// Slow, deep shafts behind the faster live spectrum. The light samples its
// source at the rim and breaks up as it travels through the moving mist.
vec3 rays(vec2 d, float r, float th, float lift, float spread, vec3 ink, vec3 deep){
    vec2 rayDir = d / max(0.1, r);
    float z = 0.18 * u_flow + 11.7 * u_seed;
    float f = 0.068 + 0.76 * abs(th) / PI;
    float note = specSoft(f, max(0.0, r - 0.48) * 0.13, 3.06);
    float pulse = specSoft(0.10, max(0.0, r - 0.48) * 0.19, 3.44);
    float cloud = fbm3(vec3(d * 2.88 - rayDir * sin(z * 0.27), z));
    vec2 v = rot(0.07 * z + 0.022 * cloud) * rayDir;
    float ray1 = tnoise(vec3(12.0 * v, z));
    float ray2 = tnoise(vec3(51.0 * v, 1.4 * z));
    float beam = (0.13 + 1.40 * sq(ray1)) * (0.30 + sq(ray2));
    float air = sq(cloud + 0.13) * (0.39 + 2.3 * beam);
    float halo = exp(-max(0.0, r - 0.46 - 0.23 * note) * (4.8 - 0.72 * spread));
    vec3 hue = mix(ink, deep, 0.32 + 0.26 * cos(3.0 * th - 0.87 * z));
    return hue * (0.030 + 0.18 * sq(note) + 0.038 * pulse) * halo * air * (0.79 + 0.23 * lift + 0.23 * spread);
}

// Bent optical fins. Invert the bend at this radius to find the fin's root.
// Its frequency never rotates. Both sides read bass at twelve, highs at six.
vec3 iris(vec3 bg, float r, float R, float th, float px, float lift, float spread,
          vec3 ink, vec3 rim, vec3 deep){
    float h = r - R - 0.035;
    float n = 84.0 + 12.0 * min(2.0, floor(3.0 * u_seed));
    float phase = 0.32 * u_flow + TAU * u_seed;
    float bend = (0.79 + 0.33 * sin(phase * 0.68)) * h * (0.20 + 1.49 * h);
    float a = th + bend;
    float k = floor(a * n / PI + 0.5);
    float f = abs(k / n);
    f = min(f, 2.0 - f);
    float pitch = 0.053 + 0.838 * f;
    float slope = 1.22 + 0.97 * u_soft;
    float fast = specSoft(pitch, 0.0, slope);
    float arc = 0.053 + 0.838 * (1.0 - abs(mod(a / PI, 2.0) - 1.0));
    float body = specSoft(arc, 0.0, 2.55 + 0.50 * u_soft);
    float peak = specSoft(arc, 0.052, 2.48);
    float voice = pow(sat((mix(fast, body, 0.31) - 0.145) * 1.17), 1.64);
    float floorH = 0.037 + 0.012 * lift + 0.041 * u_bass;
    float height = (0.226 + 0.028 * lift + 0.075 * spread) * (1.0 - 0.53 * u_build);
    float len = floorH + height * voice;
    float trail = floorH + (0.028 + height * 1.12) * sq(peak);
    float skirt = floorH + height * pow(sat((body - 0.145) * 1.17), 1.64);
    float tx = h / len, dy = h - len;
    float stepX = PI * r / n;
    float dx = (a * n / PI - k) * stepX;
    float w = stepX * (0.36 - 0.20 * smoothstep(0.12, 1.0, tx));
    float aa = px * (0.72 + 0.78 * max(h, 0.0));
    float cap = length(vec2(dx, max(0.0, dy))) - w;
    float face = 1.0 - smoothstep(-aa, aa, cap);
    float side = clamp(dx / w, -1.0, 1.0);
    float head = length(vec2(dx, dy));
    float shine = 0.5 + 0.5 * sin(3.0 * a - 0.69 * phase + 7.0 * h);
    vec3 base = mix(deep, ink, sq(shine));
    vec3 edge = mix(ink, rim, 0.5 + 0.5 * cos(4.0 * a + 0.7 * phase - 5.0 * h));
    float gleam = bell((tx - 0.42 - 0.23 * cos(2.0 * a + phase) + 0.034 * side) * 12.0);
    float fresnel = 0.58 * bell((side + 0.56) * 4.6) + 0.16 * bell((side - 0.7) * 5.2);
    // The darker gaps hold a second, delayed impression, like light inside glass.
    vec3 c = bg * (0.021 + 0.979 * smoothstep(-0.008, 0.081, h - max(skirt, trail)));
    c += base * (0.045 + 0.32 * glow(dx, 0.0016)) * smoothstep(0.0, 0.12, h) * (1.0 - smoothstep(-0.025, 0.008, h - trail));
    c += base * (0.026 + 0.126 * voice) * exp(-max(0.0, dy) * 21.0);
    vec3 glass = mix(base, edge, smoothstep(0.07, 0.85, tx));
    glass *= (0.023 + 0.19 * sq(sat(tx)) + fresnel + 0.41 * gleam) * (0.57 + 1.19 * voice + 0.56 * u_kick * u_big);
    glass += mix(edge, C_HOT, 0.38) * (0.42 + 1.5 * voice) * (0.21 * bell(h / 0.009) + 0.84 * bell(dy / 0.018));
    c = mix(c, glass, face);
    c += mix(edge, vec3(1.0), 0.43) * glow(head, 0.0034) * (0.47 + 2.4 * voice);
    return mix(bg, c, smoothstep(-0.002, 0.001, h));
}

// Along a wing, x is distance from the roots, z runs across the width of
// a folded sheet of fibres. Its rolled edge gathers light into a bright seam.
// The longer fibres carry older notes. Low harmonics lift the entire wing,
// individual partials pick out separate folds.
vec3 wings(vec2 d, float px, float lift, float spread, float late,
           vec3 ink, vec3 rim, vec3 deep, vec3 fire){
    float clock = u_flow * 0.62 + 0.29 * u_time + 13.0 * u_seed;
    float reach = (0.62 + 0.47 * lift + 0.32 * spread) * (1.0 - 0.51 * max(u_build, sq(u_impact)));
    float rise = 0.60 + 0.16 * lift + 0.16 * spread;
    vec2 q = vec2((abs(d.x) - 0.255) / reach, d.y / rise);
    if(q.x < -0.12 || q.x > 1.24) return vec3(0.0);
    // Foreshorten the extremities, even at the top of the arc.
    q.y *= 1.0 + (0.27 + 0.21 * late) * spread * sq(sq(d.y));
    vec3 wind = vec3(q.x * 2.8 - 0.75 * clock, q.y * 3.15, 2.7 + 0.24 * clock);
    vec2 turn = vec2(tnoise(wind), tnoise(wind + 7.3)) - 0.5;
    wind += vec3(turn.yx, 0.0) * 0.95;
    vec2 curl1 = vec2(tnoise(wind * 2.47), tnoise(wind * 2.47 + 9.3)) - 0.5;
    vec2 curl2 = vec2(tnoise(wind * 6.8), tnoise(wind * 6.8 + 12.7)) - 0.5;
    q += (0.133 * turn + 0.051 * curl1 + 0.011 * curl2) * smoothstep(-0.15, 0.8, q.x);
    float x = sat(q.x);
    float bass = specSoft(0.10, x * 0.24, 3.95);
    float arc = 0.14 * sin(4.5 * x - 0.73 * clock) + 0.071 * sin(8.0 * x - 1.23 * clock)
              + (bass - 0.48) * 0.21;
    vec3 sum = vec3(0.0);
    for(int j=0; j<8; ++j){
        float i = float(j), f = i / 7.0;
        float span = 0.974 - 0.29 * f + 0.048 * sin(2.4 * i + 0.45 * clock) + 0.12 * late * f;
        float t = sat(q.x / span);
        float phase = 0.81 * i - 0.95 * clock;
        float crest = 0.34 + 0.78 * x - 0.25 * x * sin(4.3 * x + 0.71 * clock);
        float note = specSoft(0.15 + 0.74 * f, (0.16 + 0.17 * f) * x, 3.54);
        float sweep = sin(PI * t);
        float y = mix(0.17, -0.14, f) + (0.5 - f) * crest
                + x * (arc + 0.13 * (note - 0.51)) + 0.21 * cos(phase + 5.3 * t) * sweep
                + (0.055 + 0.17 * late) * cos(f * PI) * sq(x);
        y += late * sweep * (0.16 * sin(3.0 * PI * f + 2.0 * t - 0.6 * clock) + 0.19 * cos(f * PI));
        y -= (0.17 - 0.09 * late) * sin(t * 4.3 - 0.7) * (0.94 - 1.9 * f);
        float w = 0.022 + (0.17 + 0.092 * sin(phase + x * 5.2)) * sweep;
        float z = (q.y - y) / w;
        float fade = smoothstep(-0.04, 0.30, q.x) * (1.0 - smoothstep(0.78, 0.998, q.x / span));
        if(abs(z) > 3.0 || fade < 0.001) continue;

        // Cross-section of the fabric: a sharp caustic, a translucent skirt
        // and filaments that bunch and separate on the way to the pointed end.
        float z1 = z + 0.20 * sin(3.5 * z + 3.2 * t + phase);
        float threads = z1 * (6.4 + 0.30 * i) + 1.4 * sin(4.0 * t + phase);
        float grain = tnoise(vec3(7.0 * t - 2.9 * clock, threads * 0.92, 6.0 * i));
        float density = sq(sq(grain));
        float ridge = abs(fract(threads) - 0.5);
        float footprint = px * (10.0 + 0.38 * i) / (w * rise);
        float line = min(0.37, 0.054 + 0.49 * footprint);
        float detail = mix(bell(ridge / line) * 0.09 / line, 0.159, smoothstep(0.27, 0.79, footprint));
        float seam = (q.y - y) * rise;
        float caustic = 0.054 * glow(seam, 0.023) + 0.34 * glow(seam, 0.0026 + 0.5 * px);
        float silk = bell(z1 * 1.6) * (0.019 + 0.086 * density + (0.05 + 2.35 * density) * detail);
        float dance = 0.50 + 0.50 * cos(t * 10.5 + 1.7 * i - 2.1 * clock);
        float power = (0.5 + 1.25 * note) * (0.30 + 0.96 * sq(dance));
        vec3 hue = mix(ink, deep, 0.5 + 0.5 * sin(4.0 * f + 3.7 * t - 0.24 * clock));
        hue = mix(hue, rim, smoothstep(0.44, 0.94, dance) * (1.0 - f));
        hue = mix(hue, fire, smoothstep(0.39, 0.86, t + 0.16 * sin(phase)) * (0.09 + 0.91 * late));
        sum += fade * power * (hue * silk + mix(hue, C_HOT, 0.06) * caustic);
    }
    return sum * (0.59 + 0.36 * lift + 0.73 * spread) * (1.0 - smoothstep(0.84, 0.985, abs(d.y)));
}

// Tiny sparks in the slipstream. Advect in screen space so that a strand can
// illuminate passing particles without stretching them around its tightest turns.
vec3 sparks(vec2 d, vec3 wing, float spread, float late, vec3 rim, vec3 fire){
    vec3 sum = vec3(0.0);
    float lit = smoothstep(0.007, 0.37, max(wing.r, max(wing.g, wing.b)));
    float t = u_flow + 0.11 * u_kick_push;
    for(int j=0; j<3; ++j){
        float i = float(j), freq = 16.0 + i * 23.0;
        vec2 p = vec2(abs(d.x), d.y);
        float wind = 0.043 * sin(p.x * 6.0 - 1.7 * t + 2.0 * i) + p.y * 0.07 * sin(4.2 * p.x - t);
        vec2 uv = (p - vec2(t * (0.31 - 0.063 * i), wind)) * freq;
        vec3 h = hash23(floor(uv) + vec2(137.0 * i, 79.0 * sign(d.x)));
        vec2 v = (fract(uv) - 0.5 - 0.68 * (h.xy - 0.5)) / freq;
        float w = (0.0015 + 0.0023 * h.x) * (1.0 - 0.24 * i);
        float pt = exp(-dot(v,v) / (w*w));
        if(j==0 && h.z > 0.93) pt += starburst(v, w) * 0.47;
        float br = 0.5 + 0.5 * sin(23.0 * h.x + (2.0 + 3.0 * h.y) * t);
        vec3 color = mix(rim, fire, smoothstep(0.36 - 0.22 * late, 0.86, h.y));
        sum += mix(color, vec3(1.0), 0.22) * (br * h.z * pt);
    }
    return sum * (0.28 + 0.72 * spread) * (0.022 + 3.7 * sqrt(lit));
}

vec4 scene(vec2 p, vec2 uv){
    float scale = u_disc0 / 0.38, R = u_disc.z / scale, px = 2.0 / (u_res.y * scale);
    vec2 d = (p - u_disc.xy) / scale;
    float r = length(d);
    if(r < R - 2.0 * px) return vec4(0.0, 0.0, 0.0, 1.0);
    float th = atan(d.x, d.y);
    float spread = u_drop * (1.0 - sq(u_impact));
    float late = smoothstep(0.47, 0.72, progress());
    float lift = smoothstep(0.0, 1.0, u_energy);
    // Turn warm covers towards rose, cool ones towards violet. Let the cover's
    // own highlights show through where the light catches the tips.
    float warm = smoothstep(0.0, 0.52, C_MID.r - C_MID.b);
    vec3 ink = tint(C_MID, -0.04);
    vec3 rim = tint(C_MID + 0.14 * C_HI, mix(-0.42, 0.10, warm));
    vec3 deep = tint(C_MID + 0.48 * C_LOW, mix(0.77 + 0.32 * late, -0.81 - 0.17 * late, warm));
    vec3 fire = tint(C_MID, mix(3.04, 3.69, warm));
    vec3 c = backdrop(p, r, lift);
    vec3 wing = wings(d, px, lift, spread, late, ink, rim, deep, fire);
    c += wing + rays(d, r, th, lift, spread, ink, deep);
    c += dust(r, th, lift, spread, late, ink, rim, fire) + sparks(d, wing, spread, late, rim, fire);
    c += ink * (0.04 + 0.09 * lift + 0.08 * u_bass) * exp(-max(0.0, r - R) * 5.5);
    if(r < 1.05) c = iris(c, r, R, th, px, lift, spread, ink, rim, deep);
    vec3 foil = mix(C_HOT, fire, 0.91);
    float track = smoothstep(0.033 - px, 0.033 + px, r - R);
    c = mix(bezel(r, R, th, px, ink, rim, foil), c, track);
    float pos = TAU * progress();
    vec2 gem = d - (R + 0.019) * vec2(sin(pos), cos(pos));
    c += foil * starburst(gem, 0.010) * (2.7 + 0.77 * u_kick * u_big);
    return vec4(c, 1.0);
}
