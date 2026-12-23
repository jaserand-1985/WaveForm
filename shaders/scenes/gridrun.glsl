/* meta
{"title": "Gridrun", "family": "geometry", "roles": ["main", "drop"], "energy": 2, "mood": [0.83, 0.60], "demo_palette": "sunset",
 "affinity": ["grid"],
 "disc": [0.0, 0.17, 0.27], "rings": ["none", "dots", "bars"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.5},
 "post": {"bloom": 1.0, "threshold": 0.75}}
*/
// gridrun -- synthwave. Neon grid floor rolling toward you, a striped sun on the horizon framed
// by spectrum mountains. The album disc is the face of the sun. The floor is a height field of the spectrum history (flat road in the
// middle, hills at the sides): it stays low until the drop raises it into a canyon.
// u_seed moves the horizon and changes the number of slits in the sun.

const float CAM_H = 1.0;
const float FOCAL = 1.25;
const float FOG = 0.05;
float gA;                              // hill height this frame

float terr(vec2 xz){
    float ax = abs(xz.x);
    float f = 0.8 * (1.0 - sat((ax - 1.3) / 11.0));           // highs by the road, bass far out
    float age = sat((xz.y - 0.5) / 42.0);                      // near = now, the horizon = 4 s ago
    // two taps on a diagonal blur both the bands and the history: rolling hills, not needles
    float s = 0.5 * (specAt(f - 0.03, age - 0.012) + specAt(f + 0.03, age + 0.012));
    return gA * smoothstep(1.3, 6.0, ax) * pow(s, 1.3);
}

// Box-filtered line pattern: lines lw wide (fraction of a cell) on the integers, seen through
// a footprint w cells wide. Far away it settles on the average instead of shimmering.
float gridLine(float x, float w, float lw){
    w = max(w, 1e-4);
    float a = x + 0.5 * lw - 0.5 * w, b = a + w;
    return ((floor(b) * lw + min(fract(b), lw)) - (floor(a) * lw + min(fract(a), lw))) / w;
}

// the sun and its halo at screen position q (also sampled mirrored, for the glossy road)
vec3 sun(vec2 q, vec2 c, float R, float slits){
    float px = 2.0 / u_res.y, d = length(q - c) - R, yr = (q.y - c.y) / R;
    // The song's clock is the sun itself: it starts whole, and the slits climb it from the bottom
    // as the song goes on, until at the end they have reached its crown.
    float top = mix(-0.78, 0.86, progress());                   // how far up the slits have come (they start at the horizon, not below it)
    float th = mix(0.0, 0.62, sat((top - yr) / 1.25));          // they open from nothing at the top and widen toward the bottom
    float b = fract(yr * slits + 0.12 * u_flow);                // ... and slide down
    b = b > 0.5 + 0.5 * th ? b - 1.0 : b;
    float aa = 1.5 * slits * px / R;
    float lit = mix(1.0, smoothstep(-aa, aa, abs(b - 0.5 * th) - 0.5 * th), step(yr, top) * smoothstep(0.0, 0.04, th));
    // three-stop gradient, kept under 1.0 so it stays a colour instead of burning out to white
    vec3 body = (yr < 0.0 ? mix(C_MID, C_HI, sat(1.0 + 1.3 * yr)) : mix(C_HI, C_HOT, 0.55 * sat(1.2 * yr)))
              * (0.80 + 0.30 * u_bass + 0.5 * u_drop);
    vec3 halo = mix(C_MID, C_HI, 0.5) * (0.22 * exp(-6.0 * max(d, 0.0)) + 0.07 * exp(-1.8 * max(d, 0.0)))
              * (0.6 + 0.5 * u_bass + 0.6 * u_drop);
    float inside = smoothstep(px, -px, d);
    // The slit that is being cut now is a thread of light through the sun, and it shines a little way out on both sides.
    float v = (yr - top) * R, out_ = max(abs(q.x - c.x) - R * sqrt(1.0 - top * top), 0.0), w = max(0.0022, px);
    float thread = (exp(-v * v / (w * w)) + 0.10 * exp(-abs(v) / 0.012)) * exp(-out_ / 0.030);
    return halo * (1.0 - inside) + body * inside * lit * (1.0 - 0.6 * exp(-v * v / 1.2e-4)) + mix(C_HOT, vec3(1.0), 0.5) * thread * 1.25;         // the slits show plain sky
}

// shooting stars, drop only. One slot every 1.7 s per comet, path and timing from a hash.
vec3 comets(vec2 p){
    vec3 acc = vec3(0.0);
    for (int k = 0; k < 3; k++){
        float slot = u_time / 1.7 + 0.37 * float(k), ph = fract(slot);
        vec3 h = hash23(vec2(floor(slot), 17.0 * float(k) + 3.0));
        vec2 dir = normalize(vec2(h.z < 0.5 ? 1.0 : -1.0, -0.35 - 0.3 * h.y));
        vec2 head = vec2(mix(-1.9, 1.9, h.x), mix(0.55, 1.05, h.y)) + dir * ph * 2.2;
        vec2 tail = head - dir * 0.45 * smoothstep(0.0, 0.15, ph);
        float along = sat(dot(p - tail, dir) / 0.45);           // 0 at the tail .. 1 at the head
        acc += mix(C_HI, C_HOT, along) * glow(sdSeg(p, head, tail), 0.004) * along * along * sin(PI * ph) * 2.5;
    }
    return acc;
}

vec4 scene(vec2 p, vec2 uv){
    float px = 2.0 / u_res.y;
    float yh = -0.15 - 0.05 * hash11(u_seed * 977.0 + 3.0);     // horizon line on screen
    float slits = 4.0 + floor(4.0 * hash11(u_seed * 977.0 + 41.0));
    gA = (0.22 + 0.30 * u_energy + 1.6 * u_drop) * (1.0 - 0.6 * u_build);    // the build flattens the land
    vec3 ro = vec3(0.0, CAM_H, 0.0);
    vec3 rd = normalize(vec3(p.x, p.y - yh, FOCAL));
    float sy = p.y - yh;                                        // height above the horizon

    // sky: dark, warming toward the horizon; sparse stars
    vec3 hzc = C_BG * 0.35 + C_LOW * 0.30 + C_MID * 0.22;       // colour at the horizon = fog colour
    vec3 col = C_BG * 0.35 + C_LOW * 0.30 * exp(-3.0 * max(sy, 0.0)) + C_MID * 0.22 * exp(-9.0 * max(sy, 0.0));
    col += vec3(stars(p * 0.9 + 4.0 + 10.0 * u_seed, 12.0) + stars(p * rot(0.7) + 9.0, 27.0)) * smoothstep(0.05, 0.5, sy) * 0.8;

    // sun: the album disc is its face. It draws in while a drop builds and is back when it lands.
    // A little bigger than the disc, so it reads as a striped border round the cover (1.75 was "too big").
    float sunR = 1.24 * u_disc.z * (1.0 + 0.08 * u_drop) * (1.0 - 0.10 * u_build);
    vec2 sc = u_disc.xy;
    float vis = 1.0;                                            // mountains and floor stand in front of the disc
    col += sun(p, sc, sunR, slits);
    col += comets(p) * u_drop;


    // far range: the mirrored spectrum as a silhouette, bass at the edges so it frames the sun
    float fx = 0.8 * (1.0 - sat(abs(p.x) / 1.78));
    float mh = (0.03 + 0.05 * fbm(vec2(2.3 * p.x + 20.0 * u_seed, 0.5)) + 0.24 * pow(spec(fx), 1.4))
             * smoothstep(0.22, 0.80, abs(p.x));                 // none in front of the cover
    float md = sy - mh;
    col = mix(col, C_BG * 0.25 + C_LOW * 0.06, smoothstep(px, -px, md));
    vis *= smoothstep(-px, px, md);
    col += mix(C_MID, C_HI, 0.5) * glow(md, 0.0035) * (0.8 + 1.6 * spec(fx));

    // floor: march the height field (cheap: one texture read per step)
    if (rd.y < 0.0 || gA > CAM_H){
        float t = rd.y < -1e-4 ? max((CAM_H - gA) / -rd.y, 0.3) : 0.3;
        float tp = t, dy = 1.0, dyp = 1.0;
        bool hit = false;
        for (int i = 0; i < 128; i++){
            vec3 q = ro + rd * t;
            dy = q.y - terr(q.xz);
            if (dy < 0.0){ hit = true; break; }
            if (t > 70.0 || (rd.y >= 0.0 && q.y > gA)) break;
            tp = t; dyp = dy;
            t += clamp(0.5 * dy, 0.006 * t + 0.005, 0.06 * t + 0.2);   // small floor: thin ridges are not stepped over
        }
        if (hit){
            t = tp + (t - tp) * dyp / max(dyp - dy, 1e-5);       // secant step: exact on the flat road
            vec3 q = ro + rd * t;
            float h0 = terr(q.xz);
            float hz = (terr(q.xz + vec2(0.0, 0.05)) - h0) / 0.05;            // slope away from the eye
            float hx = (terr(q.xz + vec2(0.05, 0.0)) - h0) / 0.05;            // slope across
            float wp = t * px / FOCAL;                           // world size of one pixel out there
            float zw = q.z + 3.0 * u_flow;                       // the grid rolls toward you, the hills stay put
            // Line widths are corrected for slope so a hill looks like wireframe, not paint: a line
            // drawn 5 cm wide on the ground would cover a whole cliff face that looks at the camera.
            float graze = abs(hz * rd.z - rd.y);                 // how squarely the ray meets the surface along z
            float lx = gridLine(1.6 * q.x + 0.5, 1.6 * wp, 0.07 / sqrt(1.0 + hx * hx));
            float lz = gridLine(1.6 * zw, 1.6 * wp / max(graze, 0.03), 0.07 * min(1.0, max(-rd.y, 0.06) / max(graze, 1e-3)));
            float pulse = pow(specAt(0.09, sat((q.z - 0.5) / 42.0)), 1.6);    // bass history: kicks run to the horizon
            // Lines stay in the saturated stops. Edge-on slopes average many lines into a tint, and
            // with the pale accent in the mix that tint was a chalky white.
            vec3 lc = mix(C_MID, C_HI, sat(q.z / 28.0 + 0.6 * q.y));
            vec3 fc = C_BG * 0.15 + C_LOW * 0.12 * q.y
                    + lc * max(lx, lz) * (0.8 + 2.6 * pulse * (0.30 + 0.70 * u_big) + 3.0 * u_impact) * (1.0 - 0.5 * u_build);
            // glossy road: the sun smeared down it wherever the ground is flat, like a wet street
            float below = yh - p.y;
            float fres = mix(0.15, 0.7, pow(1.0 - sat(-rd.y), 5.0));
            vec2 mq = vec2(p.x, yh + below / 2.6);
            vec3 img = mix(sun(mq, sc, sunR, slits), disc_art(mq), smoothstep(0.01, -0.01, disc_sd(mq)));   // the sun and the cover in it
            fc += img * fres * exp(-1.6 * below) * (1.0 - smoothstep(0.0, 0.08, q.y)) * 0.55;
            col = mix(hzc, fc, exp(-FOG * t));
            vis = 0.0;
        }
    }
    return vec4(col, vis);
}
