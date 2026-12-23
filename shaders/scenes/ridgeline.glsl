/* meta
{"title": "Ridgeline", "family": "spectrum", "roles": ["legacy"], "energy": 2, "mood": [0.60, 0.40], "demo_palette": "ice",
 "affinity": ["ridge"],
 "disc": [0.0, 0.40, 0.27], "rings": ["scope", "wave", "spikes"],
 "ring_fx": {"shade": 0.2, "rays": 0.5, "dust": 0.3, "shock": 0.6}}
*/
// ridgeline -- the last four seconds of spectrum as glowing ridgelines receding toward the moon,
// which is the album disc.
// The front line is live. Every line behind it is a snapshot that keeps its shape while it travels
// away, so the terrain moves as one rigid body. u_seed: line count, mirrored or left-to-right.

const float Y0 = -0.93;     // screen y of the front line's base
const float HM = 0.30;      // mathematical horizon (z = infinity)
const float ZF = 4.0;       // depth of the farthest line (front line is z = 1)
const float XW = 2.0;       // half width of the mountain range, world units
const float HS = 0.40;      // world height of a full-scale peak

float sq(float x){ return x * x; }

// terrain height 0..1 at world x for a snapshot of the given age (0..1 = 0..4.27 s)
float hgt(float xw, float age, bool mirror){
    float u = min(abs(xw) / XW, 1.0);
    // mirrored: sqrt() rounds the fold at the centre so the two halves meet without a crease
    float f = mirror ? min(sqrt(xw * xw + 0.012) / XW, 1.0) : 0.5 + 0.5 * clamp(xw / XW, -1.0, 1.0);
    return pow(specAt(0.04 + 0.80 * f, age), 1.3) * smoothstep(1.0, 0.6, u);   // lines run out flat at both ends
}

vec4 scene(vec2 p, vec2 uv){
    float px = 2.0 / u_res.y;
    float n = floor(mix(40.0, 60.0, hash11(u_seed * 977.0)));
    bool mirror = hash11(u_seed * 977.0 + 3.0) > 0.35;
    float phase = fract(u_time * n / 4.27);                 // one new line every (history length / n) seconds
    float hs = HS * (1.0 + 0.6 * u_drop) * (1.0 - 0.5 * u_build);
    // the song's clock: a pearl of light rides the live front line once across the frame, left to
    // right, up and down with the music under it; behind it the line burns white, before it the line
    // still has its colour
    float xs = mix(-1.70, 1.70, progress());

    vec3 acc = vec3(0.0);
    float T = 1.0;                                          // how much of what lies behind is still visible
    for (int i = 0; i <= int(n); i++){                      // near to far; i = 0 is the live line
        float d01 = i == 0 ? 0.0 : (float(i) - 1.0 + phase) / n;        // 0 front .. 1 far = age of the snapshot
        float born = i == 1 ? smoothstep(0.0, 1.0, phase) : 1.0;        // a new snapshot fades out of the live line
        float z = 1.0 + d01 * (ZF - 1.0);
        float xw = p.x * z;
        float h = hgt(xw, d01, mirror);
        float y = HM - (HM - Y0) / z + h * hs / z;
        float slope = (hgt(xw + 0.02, d01, mirror) - h) / 0.02 * hs;    // screen-space slope (z cancels)
        float dist = (p.y - y) / sqrt(1.0 + slope * slope);

        float fog = exp(-3.0 * d01);
        float lw = max(0.0024 / z, 0.7 * px);
        float pulse = hit_rings(d01 / 0.95);                 // one pulse per drum hit runs away over the lines
        vec3 lc = mix(pal(mix(0.88, 0.30, sqrt(d01))), C_HOT, 0.5 * u_drop * fog);
        float core = smoothstep(lw + px, max(lw - px, 0.0), abs(dist));
        float act = 0.28 + 0.72 * smoothstep(0.0, 0.12, h);                 // a line glows where it carries sound
        // pulse gain stays near 1: the front lines fill the bottom third of the frame, and in a
        // drum roll (5 kicks a second) a stronger pulse there is a strobe
        float I = (i == 0 ? 1.6 : 1.0) * act * fog * born * (1.0 + 1.1 * pulse + 0.22 * u_kick * (0.3 + 0.7 * u_big) + 1.5 * u_impact);
        if (i == 0){
            float past = smoothstep(xs + 0.004, xs - 0.004, p.x);
            lc = mix(lc, C_HOT, 0.55 * past);
            I *= mix(0.42, 1.25, past);
        }
        acc += T * lc * (core + 0.25 * glow(dist, 3.0 * lw)) * I;

        // the body of this ridge hides everything behind it; a little of its light bleeds down into it
        float fill = smoothstep(px, -px, p.y - y) * born;
        acc += T * fill * (C_BG * 0.25 * fog + lc * 0.08 * act * fog * exp(-22.0 * z * max(y - p.y, 0.0)));
        T *= 1.0 - fill;
        if (T < 0.01) break;
    }

    // sky behind the terrain: sun sitting on the far edge, haze, stars
    float yh = HM - (HM - Y0) / ZF;
    float sl = max(disc_sd(p), 0.0);                        // the moon is the album disc: this is its light in the sky
    vec3 sky = C_BG * (0.2 + 0.6 * exp(-3.0 * abs(p.y - yh)));
    sky += vec3(stars(p + 2.0, 12.0) + stars(p * rot(0.7) + 6.0, 23.0)) * 0.7 * smoothstep(yh + 0.1, 0.9, p.y);
    sky += C_HI * glow(sl, 0.30) * (0.10 + 0.14 * u_energy + 0.25 * u_drop) + C_MID * exp(-9.0 * sl) * (0.10 + 0.5 * u_impact);
    sky += C_MID * exp(-14.0 * abs(p.y - yh)) * (0.10 + 0.25 * u_drop + 0.5 * u_impact);
    acc += T * sky;

    float pl = length(p - vec2(xs, Y0 + hgt(xs, 0.0, mirror) * hs));
    acc *= 1.0 - 0.90 * exp(-pl * pl / 9.0e-4);             // a little dark round it, so it stands out from the line it rides
    acc += mix(C_HI, C_HOT, 0.7) * (exp(-pl * pl / 1.3e-4) * 1.7 + glow(pl, 0.020) * 0.22);

    // a few dust motes between us and the terrain
    acc += C_HI * stars(p * 0.7 + vec2(0.01 * u_flow, 0.02 * u_time), 5.0) * 0.25;
    return vec4(acc, T);                                    // the ridges stand in front of the moon
}
