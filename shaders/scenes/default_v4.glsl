/* meta
{"title": "Glasswing", "family": "channel", "roles": ["optin"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "static",
 "disc_art": "emblem", "disc_light": true, "disc": [0.0, 0.0, 0.38], "rings": ["none"], "hit_soft": 0.38, "ring_soft": 0.60, "kick_light": 1.0,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.32, "rim": 0.0}, "clock": [0.094, 0.201, 1.0],
 "post": {"bloom": 0.67, "threshold": 0.82, "vignette": 0.46, "grain": 0.63, "ca": 0.56, "punch": 0.55}}
*/
// Glasswing (default_v4, once "Default v4") | The glasswing
// The iris reads the live spectrum. Behind it the same sound travels out along two
// wings of light, so the last two seconds of a drop are still in the picture.
// The wings move on the look's own clock (meta "clock"): in a calm passage they
// drift at a fifth of a drop's pace, as in the first version, and hold four seconds.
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

// A bead in a shallow channel. Measure its wake along the arc, so the light
// follows the rim even as it swells and never points off into the picture.
vec3 bezel(float r, float R, float th, float px, vec3 ink, vec3 rim, vec3 foil, float breath){
    float h = r - R, lap = progress(), f = fract(th / TAU);
    float arc = (lap - f) * TAU * (R + 0.018);
    float along = smoothstep(-px, px, arc);
    float shine = 0.5 + 0.5 * cos(3.0 * th - 0.44 * u_flow + 0.9 * sin(th * 2.0 + 0.61 * u_flow));
    vec3 light = mix(ink, rim, shine);
    vec3 c = light * (0.009 + 0.031 * shine);
    c += light * (0.05 + 0.82 * sq(shine)) * bell((h - 0.004) / (0.0016 + 0.5 * px));
    c += light * (0.055 + 0.36 * shine) * bell((h - 0.029) / (0.0011 + 0.5 * px));
    float lane = h - 0.018;
    c += mix(ink, foil, along) * (0.09 + 0.59 * along) * bell(lane / (0.0021 + 0.38 * px));
    float tail = max(arc, 0.0) / (0.066 + 0.039 * breath);
    float ripple = sq(sin(42.0 * arc - 3.1 * u_time));
    c += foil * along * exp(-tail) * (0.32 + 0.46 * ripple) * bell(lane / 0.005);
    c += foil * along * 0.13 * exp(-tail * 0.63) * glow(lane, 0.009);
    return c;
}

vec3 ember(vec2 d, float R, float px, vec3 foil, float breath){
    float a = TAU * progress();
    vec2 dir = vec2(sin(a), cos(a));
    float r = length(d - dir * (R + 0.018));
    float size = 0.0056 + 0.0022 * breath;
    vec3 core = mix(foil, vec3(1.0), 0.65);
    vec3 c = core * (1.17 + 0.65 * breath) * bell(r / (size + 0.34 * px));
    c += foil * (0.14 + 0.14 * breath) * glow(r, size * 1.95);
    // A few cinders peel away from the leading bead and cool in the groove.
    for(int j = 0; j < 3; ++j){
        float i = float(j);
        float t = fract(0.83 * u_time + i / 3.0);
        float drift = (0.06 + 0.02 * sin(i * 7.0 + u_flow)) * t;
        vec2 v = rot(-drift / R) * dir * (R + 0.018 + (0.010 + 0.008 * i) * t);
        float b = length(d - v) / (0.0018 + 0.52 * px);
        c += core * (0.49 + 0.26 * breath) * sq(sin(PI * t)) * bell(b);
    }
    return c;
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

// The fins are rooted in frequency order. Invert a travelling bend at the
// current radius. Only the free ends sway, and a change of pressure reaches
// them after the base. Adjacent fins have slightly different response times.
vec3 iris(vec3 bg, float r, float R, float th, float px, float lift, float spread,
          vec3 ink, vec3 rim, vec3 deep){
    float h = r - R - 0.032;
    if(h < -0.004 || h > 0.55) return bg;
    float n = 78.0 + 10.0 * min(2.0, floor(3.0 * u_seed));
    float phase = 0.93 * u_flow + TAU * u_seed;
    float flutter = phase - 6.0 * h;
    float pressure = specSoft(0.105, 0.0, 3.20) - specSoft(0.105, 0.064, 3.20);
    float twist = 0.59 + 0.34 * sin(0.67 * flutter) + 0.48 * pressure
                + 0.23 * sin(3.0 * th + 1.42 * flutter) + 0.095 * cos(7.0 * th - flutter);
    float a = th + twist * h * (0.16 + 1.42 * h);
    float k = floor(a * n / PI + 0.5);
    float f = abs(k / n);
    f = min(f, 2.0 - f);
    float pitch = 0.053 + 0.838 * f;
    float arc = 0.053 + 0.838 * (1.0 - abs(mod(a / PI, 2.0) - 1.0));
    vec2 weight = hash22(vec2(mod(k, 2.0 * n), floor(511.0 * u_seed)));
    float fast = specSoft(pitch, 0.009 * weight.x, 1.04 + 1.22 * u_soft);
    float body = specSoft(arc, 0.012, 2.35 + 0.80 * u_soft);
    float follow = specSoft(pitch, 0.027 + 0.013 * weight.x, 2.06 + 0.82 * u_soft);
    float echo = specSoft(arc, 0.055, 2.72);
    float lead = mix(fast, body, 0.34);
    float attack = smoothstep(-0.05, 0.32, lead - follow);
    float note = mix(lead, follow, 0.35 - 0.16 * attack);
    float voice = pow(sat((note - 0.16) * 1.19), 1.65);
    float floorH = 0.027 + 0.015 * lift + 0.031 * u_bass;
    float height = (0.226 + 0.028 * lift + 0.071 * spread) * (1.0 - 0.53 * u_build);
    float len = floorH + height * voice * (0.92 + 0.14 * weight.y + 0.10 * attack);
    float trail = floorH + height * sq(echo);
    float skirt = floorH + height * pow(sat((body - 0.16) * 1.19), 1.65);
    float tx = h / len, dy = h - len;
    float stepX = PI * r / n;
    float dx = (a * n / PI - k) * stepX;
    float w = stepX * (0.37 - 0.23 * smoothstep(0.08, 1.0, tx));
    float aa = px * (0.78 + 0.82 * max(h, 0.0));
    float cap = length(vec2(dx, max(0.0, dy))) - w;
    float face = 1.0 - smoothstep(-aa, aa, cap);
    float side = clamp(dx / w, -1.0, 1.0);
    float shine = 0.5 + 0.5 * sin(3.0 * a - 0.47 * phase + 7.0 * h);
    vec3 base = mix(deep, ink, sq(shine));
    vec3 edge = mix(ink, rim, 0.5 + 0.5 * cos(4.0 * a + 0.41 * phase - 5.0 * h));
    // A passing reflection breaks into separate glints as the slats turn.
    float glint = 0.5 + 0.5 * sin(5.0 * a - 1.81 * flutter + 1.63 * weight.x);
    float fresnel = 0.35 * bell((side + 0.46) * 3.6) + 0.14 * bell((side - 0.65) * 4.2);
    float gleam = bell((tx - 0.42 - 0.27 * cos(2.0 * a + 0.94 * phase) + 0.05 * side) * 7.4);
    float light = 0.45 + 0.97 * voice + 0.41 * attack + 0.28 * u_kick * u_big;
    vec3 c = bg * mix(0.09, 1.0, smoothstep(-0.025, 0.088, h - max(skirt, trail)));
    c += base * (0.015 + 0.17 * glow(dx, 0.0021)) * smoothstep(0.0, 0.12, h) * (1.0 - smoothstep(-0.035, 0.022, h - trail));
    c += base * (0.021 + 0.093 * voice) * exp(-max(0.0, dy) * 16.0);
    vec3 glass = mix(base, edge, smoothstep(0.08, 0.96, tx));
    glass *= (0.047 + 0.17 * sq(sat(tx)) + fresnel + 0.32 * glint * gleam) * light;
    glass += mix(edge, C_HOT, 0.20) * light * (0.13 * bell(h / 0.013) + (0.22 + 0.31 * glint) * bell(dy / 0.026));
    c = mix(c, glass, 0.95 * face);
    float head = length(vec2(dx, 0.73 * dy));
    c += mix(edge, C_HOT, 0.45) * glow(head, 0.0031) * (0.14 + light * (0.22 + 0.92 * sq(glint) + 1.17 * attack));
    return mix(bg, c, smoothstep(-0.002, 0.001, h) * (1.0 - smoothstep(0.46, 0.55, h)));
}

// The sound of `seconds` before this frame (clock_age gives them). The
// history slides under the wing every frame. Straight interpolation puts
// a corner at each row of the mipmap. A cubic B-spline over four rows
// keeps the slope continuous. Pair weights for two linear reads.
// The history ends after 4.27 s: what is older settles to the level of
// those seconds as a whole, instead of repeating the last row.
float wingNote(float pitch, float seconds, float lod){
    float stride = exp2(lod);
    float row = (seconds * 60.0 + 0.5) / stride - 0.5;
    float t = fract(row);
    float a = sq(1.0 - t) * (1.0 - t) / 6.0;
    float b = (4.0 + t * t * (3.0 * t - 6.0)) / 6.0;
    float d = t * t * t / 6.0;
    float left = a + b;
    vec2 y = (floor(row) + vec2(0.5 - a / left, 1.5 + d / (1.0 - left))) * (stride / 256.0);
    float x = pitch * 0.992 + 0.004;
    float note = mix(textureLod(u_spec, vec2(x, y.y), lod).r, textureLod(u_spec, vec2(x, y.x), lod).r, left);
    return mix(note, textureLod(u_spec, vec2(0.5), 7.0).r, smoothstep(3.3, 4.1, seconds));
}

// Trace a sheet back to its birth at the rim. Distance is in screen space:
// opening the wing reveals more history without stretching the notes already
// in flight. The free end slows as it trails off. One clock for the bend,
// the rolled hems, light in the weave and the particles caught in it.
vec3 wings(vec2 d, float px, float lift, float spread, float late,
           vec3 ink, vec3 rim, vec3 deep, vec3 fire){
    float dist = abs(d.x) - 0.255;
    float gather = max(u_build, smoothstep(0.0, 1.0, sq(u_impact)));
    float reach = 0.78 + 0.38 * lift + 0.32 * spread - 0.33 * gather;
    if(dist < -0.04 || dist > reach * 1.065) return vec3(0.0);
    float x = max(0.0, dist) / 1.45;
    // How long this part of the wing has been on its way, on the look's clock.
    // Everything below is a function of when it set out, so shape, light and
    // sound travel together, at whatever pace the music gives the clock.
    float lag = x * (1.16 + 0.69 * x);
    float born = u_clock + 11.0 * u_seed - lag;
    float pace = (u_clock_ago[1] - u_clock_ago[0]) * 7.5;
    float side = sign(d.x);
    float splay = 0.68 + 0.16 * lift + 0.15 * spread;
    // A common stroke, then a small crosswind that the two tips feel differently.
    float wingbeat = 2.58 * born + 0.46 * sin(1.53 * born);
    float air = sin(wingbeat) + 0.37 * cos(4.78 * born) + 0.19 * side * sin(3.2 * born);
    float left = clock_age(lag);
    float low = wingNote(0.095, left, 4.0);
    // Push on the rise, recoil on the release. A sustained bass only
    // carries the wing up, without forcing it into repeated downstrokes.
    float recoil = low - wingNote(0.095, left + 0.31, 4.0);
    float wake = (0.048 + 0.083 * x) * air + 0.12 * (low - 0.50) + 0.085 * recoil;
    float fan = 0.29 + 0.32 * smoothstep(0.03, 0.84, x) + 0.08 * cos(1.91 * born);
    float arch = sin(PI * x * 0.92);
    float join = smoothstep(-0.04, 0.31, dist);
    // Foreshortening towards the top and bottom leaves air above the crests.
    float screenY = d.y * (1.0 + 0.42 * sq(sq(d.y)));
    vec3 sum = vec3(0.0);
    for(int j = 0; j < 8; ++j){
        float i = float(j), f = i / 7.0, vane = 1.0 - 2.0 * f;
        float span = 1.0 - f * (0.25 - 0.12 * late) + 0.052 * sin(2.3 * i + 0.91 * born);
        float t = max(0.0, dist) / (reach * span);
        if(t >= 1.0) continue;
        float end = 1.0 - smoothstep(0.73, 1.0, t);
        float fade = join * end;
        float age = clock_age(lag * (1.0 + 0.14 * f));
        float clock = born - 0.14 * f * lag;
        float phase = 2.93 * clock - 0.91 * i + 0.45 * sin(1.48 * clock + 2.5 * f);
        float roll = sin(phase);
        float note = wingNote(0.12 + 0.74 * f, age, 3.0);
        // The root is stiff. Further out, successive folds can cross and turn
        // edge on, each carrying its own partial of the original sound.
        float billow = 0.148 * roll + 0.044 * cos(5.24 * clock + i * 0.51);
        float y = vane * fan + wake * smoothstep(0.0, 0.52, x)
                + (0.05 + arch) * billow + 0.095 * (note - 0.48) * x;
        y += late * (0.14 * x * cos(PI * f) + 0.092 * arch * sin(3.0 * PI * f + 1.89 * clock));
        float flutter = tnoise(vec3(3.6 * clock, 3.8 * f, 0.32 * side)) - 0.5;
        y += (0.016 + 0.034 * x) * flutter + 0.021 * sq(x) * sin(7.3 * clock + 1.2 * i);
        y *= splay;
        float dy = screenY - y;
        float w = (0.055 + (0.12 + 0.058 * cos(phase)) * arch) * splay * (0.24 + 0.76 * end);
        if(abs(dy) > 2.8 * w) continue;

        float z = dy / w;
        float fold = z + 0.184 * (sin(3.9 * z + phase) - roll)
                   + 0.041 * sin(6.2 * clock + 3.0 * z) * sin(4.1 * z);
        float threads = (6.7 + 0.24 * i) * fold;
        // Integrate fine strands down to a continuous veil at subpixel sizes.
        float footprint = px * (8.6 + 0.24 * i) / w;
        float line = min(0.42, 0.060 + 0.48 * footprint);
        float ridge = abs(fract(threads + 0.5) - 0.5);
        float detail = mix(bell(ridge / line) * 0.092 / line, 0.163, smoothstep(0.28, 0.82, footprint));
        float grain = tnoise(vec3(3.6 * clock, 0.95 * threads, i * 6.0 + 0.2 * side));
        float density = sq(sq(grain));
        float silk = bell(z * 1.47) * (0.018 + 0.084 * density + (0.048 + 2.4 * density) * detail);
        float hem = 0.048 * glow(dy, 0.020) + 0.27 * glow(dy, 0.0021 + 0.45 * px);

        // Stagger the motes across the fold. Integrate their motion along
        // the flow so even a mote passing several pixels per frame reads.
        float row = z * 8.0 + 0.5;
        vec2 cell = vec2(9.0 * clock + 0.618 * floor(row) + i * 2.47, row);
        vec3 rnd = hash23(floor(cell) + vec2(19.0 * side, i * 63.0));
        float speed = 1.45 / ((1.16 + 1.38 * x) * (1.0 + 0.14 * f));
        vec2 v = (fract(cell) - 0.5 - 0.63 * (rnd.xy - 0.5)) * vec2(speed / 9.0, w / 8.0);
        float size = 0.00086 + 0.00155 * rnd.z;
        float radius = sqrt(sq(size) + 0.17 * sq(px));
        float blur = sqrt(sq(radius) + sq(0.17 * speed * pace * u_dt));
        float fleck = bell(v.x / blur) * bell(v.y / radius) * (size / blur) * bell(1.26 * z);
        fleck *= smoothstep(0.16, 0.88, rnd.z) * (0.24 + 0.76 * sq(sin(12.0 * rnd.y + 2.7 * u_time)));
        float dance = 0.5 + 0.5 * cos(3.34 * clock - 1.56 * i + 0.65 * roll);
        float power = (0.39 + 1.58 * sq(note)) * (0.35 + 1.02 * sq(dance));
        vec3 hue = mix(ink, deep, 0.5 + 0.5 * sin(3.85 * f - 1.43 * clock));
        hue = mix(hue, rim, smoothstep(0.44, 0.94, dance) * (1.0 - f));
        hue = mix(hue, fire, smoothstep(0.36, 0.86, t + 0.11 * roll) * (0.10 + 0.90 * late));
        sum += fade * power * (hue * silk + mix(hue, C_HOT, 0.07) * hem
                            + mix(hue, C_HOT, 0.39) * fleck * (0.83 + 2.05 * spread));
    }
    return sum * (0.62 + 0.39 * lift + 0.76 * spread) * (1.0 - smoothstep(0.84, 0.985, abs(d.y)));
}

// The badge's own equalizer: 27 columns of LEDs above the wordmark and
// their reflection below it, bass in the middle. Dimensions are in the
// badge's space (its radius is 1); the row pitch is the printed one.
// tests/acceptance.py (5b) measures the fill with these numbers.
const float M_PITCH = 0.0615, M_STEP = 0.0302, M_ROWS = 18.0, M_COLS = 13.0;
const vec2  M_RAIL = vec2(0.127, 0.165);       // where the bars stand: above the wordmark, below it
const float M_FIRST = 0.006;                   // the first row's distance from its rail
const float M_RING = 0.89;                     // how near the badge's own ring a bar may come
const vec2  M_LED = vec2(0.350, 0.400);        // half a LED, in cells
const vec2  M_SPILL = vec2(0.0075, 0.16);      // a lit bar's glow on the plate: reach, strength
const float M_OFF = 0.05;                      // an unlit LED's own faint face

// The rows of a column that fit under the ring, counted in the reflection
// (it starts lower), so both banks are the same and stay a mirror.
float meterRoom(float col){
    float xo = (col + M_LED.x) * M_PITCH;
    return min(M_ROWS, floor((sqrt(M_RING * M_RING - xo * xo) - M_RAIL.y - M_FIRST) / M_STEP));
}

// How many rows of a column are lit, and how far the top one has come on.
// One value for the whole column: every pixel of a column asks for the same
// band at the same moment, so no part of it can show a neighbour's level.
// The spectrum already rises at once and falls over 0.14 s (analyze.py).
float meterHeight(float col, float lower){
    float f = 0.085 + 0.803 * col / M_COLS;
    float lag = 0.017 * lower + 0.004 * col * M_PITCH;
    float live = specSoft(f, lag, 1.62 + u_soft);
    float trail = specSoft(f, lag + 0.026, 2.31 + u_soft);
    float level = sat((mix(live, trail, 0.30) - 0.18) / 0.79);
    // Every column has the same scale: a bar's height is its band's level,
    // whatever the print showed there. The outer columns, which would reach
    // the ring first, start on that scale and ease into the rows they have:
    // always rising with the level, full at full level, never past their room.
    float room = meterRoom(col);
    return room * (1.0 - pow(1.0 - pow(level, 1.75), M_ROWS / room));
}

// The red channel retains the original badge. Green and blue add light
// in the badge's two ink colours. The backplate covers the old print even
// with every LED off, without changing the wordmark or the outer artwork.
vec3 meter(vec2 q, float gain){
    float lower = step(q.y, 0.0);
    float x = abs(q.x), y = abs(q.y);
    float rail = mix(M_RAIL.x, M_RAIL.y, lower);
    float h = y - rail;
    float plate = smoothstep(0.0, 0.012, h);
    // The wordmark descends into its reflection. Keep this stroke in front.
    if(lower > 0.5){
        float stem = max(0.279 - 0.31 * h - q.x, q.x - 0.343 + 1.06 * h);
        plate *= smoothstep(0.0, 0.009, stem);
    }
    float surround = 1.0 - smoothstep(0.81, 0.966, x);
    float mist = fbm3(vec3(q * 11.0, 1.1 + 0.09 * u_flow));
    float printEdge = 0.244 + 0.39 * (1.0 - smoothstep(0.0, 0.78, x)) + 0.12 * lower;
    float old = 1.0 - smoothstep(printEdge, printEdge + 0.08 + 0.15 * mist, y);
    // Keep contrast even when a tall column crosses a bright patch of art.
    float shade = (1.0 - smoothstep(0.68, 0.87, x)) * (1.0 - smoothstep(0.65, 0.79, y));
    float base = mix(0.94, gain, smoothstep(0.0, 0.035, h));
    base *= (1.0 - plate * old * surround) * (1.0 - plate * shade * (0.15 + 0.25 * u_energy));
    // The two rails' own glow, in the air in front of the grid. It lies over
    // lit and unlit LEDs alike, whatever the columns do, so that a lit LED is
    // the brighter of the two in every row, the one on the rail included.
    float air = 0.016 + 0.16 * sq(sq(mist)) + 0.22 * bell(h / 0.020) + 0.052 * bell(h / 0.109);
    float tint = smoothstep(-0.6, 0.6, q.x);
    vec2 backing = vec2(1.0 - tint, tint) * (air * plate * surround * old);

    // Both banks share one regular grid. A pixel belongs to one column and
    // one row of it; the cell's rectangle is antialiased, never the level.
    float col = floor(x / M_PITCH + 0.5);
    float pos = (h - M_FIRST) / M_STEP;
    float row = floor(pos);
    if(col > M_COLS + 1.0 || pos < -1.0 || pos >= M_ROWS + 1.0) return vec3(base, backing);
    vec2 cell = vec2(x / M_PITCH - col, fract(pos) - 0.5);
    bool mine = col <= M_COLS;
    float height = mine ? meterHeight(col, lower) : 0.0;
    float hue = smoothstep(-0.32, 0.56, sign(q.x) * col * M_PITCH + 0.20 * lower);
    hue = mix(hue, 0.85, 0.42 * (1.0 - smoothstep(0.0, 5.0, row)));
    vec2 color = vec2(1.0 - hue, hue);
    float dim = mix(1.0, 0.50 + 0.43 * smoothstep(0.0, 5.0, row), lower);

    // A little light spills from a lit bar onto the plate beside and above
    // it, from this column and the nearer neighbour. It falls to nothing
    // within the gap, so a dark column between two bright ones stays dark.
    float next = col + (cell.x >= 0.0 ? 1.0 : -1.0);
    float beside = next <= M_COLS ? meterHeight(next, lower) : 0.0;
    vec2 away = vec2(max(0.0, abs(cell.x) - M_LED.x) * M_PITCH, max(0.0, max(pos - height, -pos)) * M_STEP);
    vec2 awayNext = vec2((1.0 - abs(cell.x) - M_LED.x) * M_PITCH, max(0.0, max(pos - beside, -pos)) * M_STEP);
    float spill = smoothstep(0.0, 1.0, height) * bell(length(away) / M_SPILL.x)
                + smoothstep(0.0, 1.0, beside) * bell(length(awayNext) / M_SPILL.x);
    vec2 glow = color * (M_SPILL.y * dim * spill * plate * surround);
    if(!mine || row < 0.0 || row >= M_ROWS) return vec3(base, backing + glow);

    // Rows under the level are lit, rows over it are dark, and the one
    // the level stands in comes on as a whole, so a bar grows smoothly.
    float fill = smoothstep(0.0, 1.0, height - row);
    float px = 2.0 / (u_res.y * u_disc.z);
    vec2 edge = (M_LED - abs(cell)) * vec2(M_PITCH, M_STEP);
    vec2 coverage = sat(edge / px + 0.5);
    // In a small picture a row is a pixel or two. Draw the column whole
    // there, at the rows' average, in place of rows the pixels cannot hold.
    float rowsShow = 1.0 - smoothstep(0.15, 0.40, px / M_STEP);
    coverage.y = mix(2.0 * M_LED.y, coverage.y, rowsShow);
    float face = coverage.x * coverage.y * plate;
    float led = face * fill;
    float top = bell((height - row - 1.0) * 0.88);
    float brightness = (0.58 + 0.48 * smoothstep(0.0, 7.5, row) + 0.27 * top) * dim;
    // The bevel and highlight belong to the face, inside the same fill mask.
    float sheen = 0.84 + 0.14 * bell(cell.x * 3.0) + 0.16 * mix(0.35, bell((cell.y - 0.25) * 5.0), rowsShow);
    float surface = tnoise(vec3(q * 72.0, 2.1));
    brightness *= sheen + 0.13 * (surface - 0.5);
    // A cell that is off is still there: dark glass, in every row a bar can reach.
    float off = M_OFF * face * (1.0 - fill) * step(row, meterRoom(col) - 0.5) * (sheen + 0.13 * (surface - 0.5));
    float shadow = 0.65 * bell(cell.x * 2.0) * (1.0 - smoothstep(-1.0, 0.75, pos - height));
    return vec3(base * (1.0 - led) * (1.0 - shadow * plate),
                backing + mix(glow, color * brightness, led) + color * off);
}

// The ring hides these pixels from the world and bloom. The compositor
// applies the light to the badge before the title, lyrics and fades.
vec3 badgeLight(vec2 q){
    if(u_badge_light == 0) return vec3(0.0);
    float r = length(q);
    float th = r > 0.001 ? atan(q.x, q.y) : 0.0;
    float pitch = 0.053 + 0.838 * abs(th) / PI;
    float note = specSoft(pitch, 0.023 * r, 2.52 + u_soft);
    float old = specSoft(pitch, 0.071, 3.08);
    float spark = smoothstep(0.02, 0.36, note - old);
    float sweep = sq(sin(2.0 * th + 2.4 * r - 0.79 * u_flow));
    float tip = 0.44 + 0.53 * sq(sat(note * 1.19));
    float edge = bell((r - tip) / 0.085);
    float light = 0.68 + 0.21 * sweep + 0.26 * note + 0.095 * u_kick * u_big;
    light += (0.19 + 0.29 * spark) * edge;
    if(u_badge_light == 1){
        float fall = smoothstep(tip - 0.08, tip + 0.09, r);
        light *= 1.0 - 0.46 * fall * (1.0 - smoothstep(0.81, 0.98, r));
    }
    float gain = mix(0.94, light, smoothstep(0.26, 0.55, r));
    if(u_badge_light == 2) return meter(q, gain);
    return vec3(gain, 0.0, 0.0);
}

vec4 scene(vec2 p, vec2 uv){
    float scale = u_disc0 / 0.38, R = u_disc.z / scale, px = 2.0 / (u_res.y * scale);
    vec2 d = (p - u_disc.xy) / scale;
    float r = length(d);
    if(r < R - 2.0 * px) return vec4(badgeLight(d / R), 1.0);
    float th = atan(d.x, d.y);
    float spread = u_drop * smoothstep(0.0, 1.0, 1.0 - sq(u_impact));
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
    c += dust(r, th, lift, spread, late, ink, rim, fire);
    c += ink * (0.04 + 0.09 * lift + 0.08 * u_bass) * exp(-max(0.0, r - R) * 5.5);
    c = iris(c, r, R, th, px, lift, spread, ink, rim, deep);
    vec3 foil = mix(C_HOT, fire, 0.91);
    float breath = 0.29 + 0.29 * sin(4.2 * u_time + 1.7 * sin(1.35 * u_flow))
                 + 0.55 * u_kick * u_big + 0.45 * u_hit;
    if(r < R + 0.031 + px){
        float track = smoothstep(0.031 - px, 0.031 + px, r - R);
        c = mix(bezel(r, R, th, px, ink, rim, foil, breath), c, track);
    }
    if(r < R + 0.12) c += ember(d, R, px, foil, breath) * (1.0 - smoothstep(0.065, 0.12, r - R));
    return vec4(c, 1.0);
}
