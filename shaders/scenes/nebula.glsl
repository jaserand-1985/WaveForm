/* meta
{"title": "Nebula", "family": "space", "roles": ["main"], "energy": 1, "mood": [0.36, 0.25], "demo_palette": "nebula",
 "affinity": ["nebula", "cosmic", "nova"],
 "cover": "world", "disc": [0.0, 0.0, 0.36], "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0}, "soft_rise": 0.175,
 "post": {"bloom": 0.8, "threshold": 0.8, "vignette": 0.65}}
*/
// nebula -- slow flight through glowing gas with dark dust lanes, toward the album cover: it
// shines, clear and readable, through an opening in the gas at the end of the corridor, holding
// still among the stars while the camera looks around. Volumetric raymarch on the noise texture
// (tnoise / fbm3), so 40 steps stay affordable at 1440p.
//
// The music is light echoes. The cover is the star of this nebula and what it plays travels
// outward through the gas as rings of light, the way a flash from a real star is seen crossing
// the clouds around it: distance from the cover is time (the gas beside it is now, the gas at
// the frame's edge two seconds ago) and the direction is pitch (bass out to the left and right,
// where the cloud walls are, the highs up and down). Every kick is a ring running out through the
// walls; a melody is arcs between. The gas takes its colours from the part of the cover it floats
// in front of. The rim of the opening burns with what is sounding now. A kick is the cover's
// light flaring: the gas cores and the opening's rim light up, the young stars flare, the shafts and
// the dust pulse, and
// the flight steps forward through the gas (soft gas has no edges to show the engine's zoom alone).
//
// So that the picture does not repeat itself for three minutes, the song moves it: the whole
// nebula turns slowly; shafts of the cover's light fan out through the gas and turn with it;
// young stars in the clouds flare, each on its own band; star dust streams out past the camera,
// faster when the song is loud; a build draws the opening in and dims the gas; and a main drop
// throws a shockwave out through the clouds (a soft drop: its flash only). The bass and the highs change places round the
// cover as the echo pattern turns.
//
// Composition is guaranteed, not left to the noise: the camera flies down a corridor that is
// kept clear of gas, so the middle of the frame always looks far into space, and gas density
// never drops to nothing, so the sides of the frame always hold glowing walls.

vec2 path(float z){ return vec2(0.6 * sin(0.175 * z), 0.4 * cos(0.142 * z)); }

// gas emits, dust only absorbs. Dust wraps the gas, which is what gives depth.
// detail: 0..1 ridge value, used to draw filaments into the glow.
void medium(vec3 q, out float gas, out float dust, out float tint, out float detail){
    float open = smoothstep(0.9, 3.4, length(q.xy - path(q.z)));      // the clear corridor
    q += 30.0 * u_seed;
    vec3 w = q + 0.7 * vec3(tnoise(q * 0.45 + 3.1), tnoise(q * 0.45 + 7.7), tnoise(q * 0.45 + 1.3));   // wispy warp
    float n = fbm3(w * 0.5);
    float rd = 0.65 * tnoise(w * 1.1 + 11.0) + 0.35 * tnoise(w * 2.3 + 5.0);
    detail = 1.0 - abs(2.0 * rd - 1.0);
    n *= 0.62 + 0.62 * detail;                                         // ridged: sheets and filaments, not cotton wool
    float bank = smoothstep(0.35, 0.65, tnoise(q * 0.11 + 40.0));      // thick banks here, thin wisps there, never nothing
    float lo = 0.61 - 0.10 * bank - 0.07 * u_energy;                   // loud passages: the gas thickens
    gas = smoothstep(lo, lo + 0.24, n) * (0.6 + 0.4 * bank) * open;
    dust = smoothstep(lo - 0.12, lo, n) * (1.0 - smoothstep(lo, lo + 0.08, n));
    dust += 0.8 * smoothstep(0.07, 0.0, abs(rd - 0.33)) * smoothstep(lo - 0.12, lo + 0.10, n);   // dark lanes beside the bright filaments
    dust *= (0.25 + 0.75 * bank) * open;                               // thin regions stay clear: stars shine through the wisps
    tint = smoothstep(0.25, 0.75, tnoise(q * 0.2 + 20.0));             // stretched so the whole palette shows
}

// Star dust streaming out past the camera from the cover's place: motes in log-polar cells, so
// they speed up toward the frame's edge the way things do when you fly through them, drawn out
// into short streaks along their way. q: p relative to the cover's centre. travel: how far they
// have flown. stretch: 0 round .. 1 long.
vec3 dustStream(vec2 q, float travel, float stretch){
    vec3 acc = vec3(0.0);
    float rr = max(length(q), 1e-3), an = atan(q.y, q.x);
    for (int L = 0; L < 3; L++){
        float fl = float(L), na = 12.0 + 8.0 * fl, nr = 2.2 + 0.9 * fl;       // na even: the cells meet cleanly at +-PI
        vec2 g = vec2(an / TAU * na, log(rr) * nr - travel * (0.10 + 0.05 * fl));
        vec2 id = floor(g), fr = g - id - 0.5;
        vec3 h = hash23(id + 53.0 * fl + floor(u_seed * 1000.0) + 200.0);
        if (h.z < 0.55) continue;
        vec2 dv = (fr - (h.xy - 0.5) * 0.6) * vec2(TAU * rr / na, rr / nr);  // x: across its way, y: along it
        float size = (0.0010 + 0.0040 * h.x * h.x) * (0.3 + rr);
        acc += mix(C_HI, C_HOT, h.y) * exp(-dv.x * dv.x / (size * size) - dv.y * dv.y / (size * size * (1.0 + 40.0 * stretch * rr))) * (0.3 + 2.0 * h.x * h.x);
    }
    return acc * smoothstep(0.55, 1.15, rr);
}

const float GS = 1.72;       // the cover's side on screen, p units. The opening shows the round middle of it
const float ES = 3.6;        // light echoes: p units the light crosses in the 4.27 s of history

vec4 scene(vec2 p, vec2 uv){
    // kicks: each kick pushes the flight forward as the badge swells on it (u_kick_push: a quick
    // surge that eases off, as heavy as the kick, a quarter in a calm part and all of it in a drop;
    // it only grows, never a jolt back. The owner, 2026-12-11: a step on every bass onset jolted in
    // calm parts; "biased towards the kicks and beats like the badge, so it feels weighty"), and its
    // light (kl) runs through the gas, the cover's shafts and the dust, gently in a quiet part and
    // fully in a drop, the way Eclipse and Blob answer a kick
    float kl = u_kick * (0.25 + 0.75 * u_big);
    float t = 0.25 * u_flow, z = 0.96 * t + 2.5 * u_kick_push, roll = 0.035 * t + 0.15 * sin(0.09 * t);   // the whole nebula turns slowly (the cover stays upright)
    vec3 ro = vec3(path(z), z);
    vec3 ta = vec3(path(z + 3.0), z + 3.0) + vec3(0.35 * sin(0.13 * t + 1.0), 0.25 * sin(0.11 * t), 0.0);   // down the corridor, wandering a little
    vec3 rd = ray(p, ro, ta, roll, 1.4);

    vec2 sp = rd.xy / (1.0 + rd.z) * 3.0;                              // stereographic: stars stay round
    float far = smoothstep(0.42, 0.80, fbm(sp * 0.8 + 7.0 * u_seed));  // faint clouds at infinity: depth behind the stars
    vec3 col = C_BG * 0.25 + pal(0.2 + 0.5 * fbm(sp * 0.45 + 3.0)) * 0.05 * far;

    // the cover, at infinity straight down the corridor: where +z lands on screen for this camera
    // (same basis as ray()). Upright whatever the roll, so it reads as a picture, not as debris.
    vec3 cf = normalize(ta - ro), cr = normalize(cross(vec3(sin(roll), cos(roll), 0.0), cf)), cu = cross(cf, cr);
    // the cover and its opening swell with the bass and the kick exactly as the badge does in every
    // other world (u_disc.z: gl.disc_radius); the light echoes, shafts and dust stay where they are
    float pf = u_disc.z / max(u_disc0, 1e-3);
    vec2 gq0 = (p - 1.4 * vec2(cr.z, cu.z) / cf.z) / GS, gq = gq0 / pf;
    vec3 wash = art_soft(gq0 * (GS / 3.4) + 0.5, 5.5);                 // the same picture over the whole frame: colours only
    vec3 hue = mix(vec3(1.0), wash / max(luma(wash), 0.03), 0.75 * u_has_art);   // what the gas is tinted with here
    float pale = smoothstep(0.14, 0.34, art_mean());                    // a pale cover is held down a little
    // the opening the cover shines through: its edge wanders like the edge of a cloud
    // (it stays inside the cover's square: past the picture's edge there is nothing to show)
    float gr = length(gq) + 0.15 * (fbm(gq * 2.6 + 9.0 * u_seed + vec2(0.0, 0.02 * u_flow)) - 0.5)
                          + 0.05 * (fbm(gq * 8.0 - 4.0 * u_seed - vec2(0.03 * u_flow, 0.0)) - 0.5);
    gr /= (1.0 - 0.26 * u_build) * (1.0 + 0.04 * u_drop);              // a build draws the opening in; the drop lets it go
    float hole = smoothstep(0.47, 0.29, gr) * smoothstep(0.50, 0.455, max(abs(gq.x), abs(gq.y)));
    vec3 img = art_cap(art_soft(gq + 0.5, 0.0 + 0.6 * pale) * art_gain(0.12), 0.62 - 0.12 * pale) * hole
             * (0.85 + 0.25 * u_level + 0.20 * u_drop + 0.4 * u_impact + 0.12 * kl);
    col += img + wash * 0.02 * art_gain(0.075) + vec3(stars(sp, 9.0) + stars(sp + 5.0, 21.0)) * (1.0 - sat(3.0 * luma(img)));

    // light echoes: where this pixel lies round the cover says which band it shows (bass to the
    // left and right, the highs up and down, the same in all four quarters) and how far out it lies
    // says how long ago
    vec2 ev = gq0 * GS;                                                 // p relative to the cover's centre
    float er = length(ev);
    vec2 edir = ev / max(er, 1e-3), eq = rot(0.045 * t) * ev;            // the pattern turns: bass and highs change places round the cover
    float ef = 0.04 + 0.72 * abs(atan(eq.y, abs(eq.x) + 1e-5)) / (0.5 * PI);
    float now = pow(spec(ef), 1.3);
    // a main drop throws a shockwave out through the clouds, from the kick it starts on (u_hits holds that hit and no
    // other); a soft drop has its flash and no ring (the owner: soft drops have no kick ring). It ran on u_impact,
    // which every drop has.
    float si = u_hits[0].y > 0.0 ? exp(-u_hits[0].x / 0.5) : 0.0;      // as u_impact, for a main drop only
    float sw = (er - 0.60 - 2.8 * (1.0 - si)) / 0.22, shock = exp(-sw * sw) * si;
    // a kick is the cover's light flaring: the gas nearest the opening lights most
    float klit = 1.0 + 0.15 * kl * exp(-0.45 * max(er - 0.70, 0.0));

    vec3 acc = vec3(0.0);
    // dithered start hides the slices. White noise that changes every frame, and the four
    // sub-frames share the step between them evenly (u_jitter.x is a van der Corput sequence): a
    // fixed screen pattern with four unrelated starts showed as a dot screen in the gas at 100 %.
    float T = 1.0, s = 0.3 + 0.25 * fract(hash31(vec3(gl_FragCoord.xy, floor(u_time / u_dt + 0.5))) + u_jitter.x + 0.5);
    for (int i = 0; i < 40; i++){
        float ds = 0.14 + 0.035 * s;                                   // longer steps further out
        float gas, dust, tint, detail;
        medium(ro + rd * s, gas, dust, tint, detail);
        gas *= smoothstep(1.2, 6.0, s) * (1.0 - 0.90 * hole);          // near gas is thin: no fog wall in your face. And none over the cover
        dust *= 1.0 - 0.90 * hole;
        if (gas + dust > 0.002){
            // body colour stays in the saturated middle of the palette; the pale accent is for cores only
            float g4 = gas * gas * gas * gas;
            // the echo: this band as it sounded when the light now crossing this gas left the cover.
            // Deeper gas is a little later still, so a ring has thickness and is not painted on.
            float ea = sat((er - 0.70) / ES + 0.010 * (s - 5.0)), lv0 = specAt(ef, ea);
            float front = max(lv0 - specAt(ef, ea + 0.024), 0.0);                    // the leading edge of a note: a thin bright arc
            float lvl = pow(lv0, 1.4);
            vec3 body = pal(0.18 + 0.6 * tint + 0.07 * sin(TAU * progress()));       // the colours drift a little over the song
            body = mix(body, hue * luma(body) * 1.15, 0.6 * u_has_art);
            vec3 e = body * (0.2 + 0.6 * gas) * (0.4 + 1.2 * detail * detail) * (0.22 + 2.3 * lvl + 7.0 * front * (0.30 + 0.70 * u_big) + 5.0 * shock)
                   + mix(body, C_HOT, 0.5) * (lvl * lvl + 2.0 * front * (0.30 + 0.70 * u_big)) * (0.22 + 0.5 * gas)   // where the music is loud the ring burns pale
                   + C_HOT * g4 * (0.1 + 0.5 * kl + 0.3 * u_drop);                            // cores flare on kicks
            e *= klit;
            // emission is tied to opacity (front-to-back "over"), so however much gas lies along
            // the ray the result can never exceed the gas colour: no white-out inside a cloud
            float ag = 1.0 - exp(-gas * 0.65 * ds);
            acc += T * e * ag * exp(-0.05 * s);
            T *= (1.0 - ag) * exp(-dust * 3.0 * ds);
            if (T < 0.03) break;
        }
        s += ds;
    }
    col = col * T + acc * (0.9 + 0.35 * u_level + 0.3 * u_energy + 0.3 * u_drop) * (1.0 - 0.25 * u_build);
    col += mix(C_HI, C_HOT, 0.6) * shock * 0.16;
    // shafts of the cover's light fan out through the gas, where there is gas to catch them (noise
    // by direction, so there is no seam anywhere round the cover)
    // (many fine ones, soft-edged: a few broad wedges looked like a poster's rays)
    float shaft = smoothstep(0.10, 0.46, fbm(edir * 3.4 + vec2(0.05 * u_flow, 3.0)) * fbm(edir * 10.0 - vec2(0.0, 0.07 * u_flow)))
                * exp(-1.1 * max(er - 0.70, 0.0)) * smoothstep(0.60, 0.95, er);
    col += mix(C_MID, C_HI, 0.5) * shaft * (0.04 + 0.13 * u_energy + 0.28 * u_drop + 0.45 * u_impact + 0.15 * kl) * (0.30 + 0.70 * (1.0 - T)) * (1.0 - 0.5 * u_build);
    // the rim of the opening burns with what sounds now: the inner wall of the gas, lit by the cover
    // (thin, in wisps, and only as bright as its band: a steady bright ring here reads as an eye)
    float rim = exp(-pow((gr - 0.415) / 0.024, 2.0)) * (0.30 + 1.4 * fbm(edir * 4.5 + vec2(2.0, 4.0 * er - 0.25 * u_flow)));
    col += mix(C_MID, C_HI, 0.6 * now) * rim * (0.05 + 1.0 * now * now + 0.50 * kl);
    // young stars in the clouds, each on its own band: they flare, with a cross of light, when it sounds
    for (int k = 0; k < 12; k++){
        vec3 h = hash23(vec2(float(k) * 13.0 + 5.0, floor(u_seed * 1000.0) + 77.0));
        vec2 sv = sp - (h.xy * 2.0 - 1.0) * vec2(1.80, 1.02);
        float a = min(max(spec(0.08 + 0.70 * h.z), 0.75 * specAt(0.08 + 0.70 * h.z, 0.016)) + 0.50 * kl, 1.0), fl = a * a, sr = length(sv);
        float cross_ = exp(-abs(sv.x) / 0.0028 - abs(sv.y) / (0.010 + 0.11 * fl)) + exp(-abs(sv.y) / 0.0028 - abs(sv.x) / (0.010 + 0.11 * fl));
        col += mix(C_HI, C_HOT, 0.6) * (exp(-sr * sr / 2.5e-5) * (0.45 + 2.6 * fl) + glow(sr, 0.020) * (0.03 + 0.22 * fl) + cross_ * 0.55 * fl)
             * (1.0 - hole) * (0.35 + 0.65 * T);
    }
    // star dust streams out past the camera, faster and longer when the song is loud
    // (and it surges on every kick, with the flight)
    col += dustStream(ev, 0.44 * u_flow + 4.6 * u_kick_push, 0.25 * u_energy + 0.75 * u_drop + 0.5 * kl) * (0.16 + 0.40 * u_energy + 0.55 * u_drop + 0.20 * kl) * (1.0 - 0.6 * u_build);
    // the song's clock: a comet crosses the top of the frame once, left to right, a straight gas
    // tail and a curved dust tail behind it
    {
        float xs = mix(-1.70, 1.70, progress());
        vec2 head = vec2(xs, 0.86 - 0.10 * xs * xs / 2.89), dirc = normalize(vec2(1.0, -0.2 * xs / 2.89));
        vec2 cq = p - head;
        float cu = -dot(cq, dirc), cv = cq.x * dirc.y - cq.y * dirc.x, cr = length(cq);   // cu: how far behind the head. cv: off its path
        float gasT = exp(-cv * cv / pow(0.0016 + 0.020 * max(cu, 0.0), 2.0)) * exp(-max(cu, 0.0) / 0.17) * step(0.0, cu);            // the straight gas tail
        float dv = cv - 0.9 * cu * cu;
        float dustT = exp(-dv * dv / pow(0.0030 + 0.060 * max(cu, 0.0), 2.0)) * exp(-max(cu, 0.0) / 0.10) * step(0.0, cu);          // the dust tail, broader and curving away
        col += C_HI * gasT * 0.42 + mix(C_MID, C_HI, 0.4) * dustT * 0.30
             + mix(C_HI, C_HOT, 0.7) * (exp(-cr * cr / 1.6e-5) * 1.3 + glow(cr, 0.012) * 0.22);                                      // the head and its coma
    }
    return vec4(col, 0.0);                                             // no disc in this world: the cover is out among the stars
}
