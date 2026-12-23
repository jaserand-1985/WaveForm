/* meta
{"title": "Blob", "family": "geometry", "roles": ["main", "drop"], "energy": 3, "mood": [0.93, 0.18], "demo_palette": "vapor",
 "affinity": ["gravity"],
 "cover": "world", "disc": [0.0, 0.02, 0.23], "rings": ["none"], "eye": {"at": [0.0, 0.02, 0.27]},
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0},
 "post": {"bloom": 0.7, "threshold": 0.9}}
*/
// blob -- a ferrofluid orb with the album cover painted on its front: the picture is on the
// liquid itself, curved, wet and glossy, with no window and no frame, and it melts into the black
// liquid round it. (Round 2 showed the cover behind a round glass window, "a sticker on the
// blob"; a first round-3 version wrapped the cover over the whole ball and its spikes, and the
// owner asked for it to be "confined to the sticker area".) Hundreds of fine liquid spikes stand
// on an even lattice round the picture and follow the spectrum: bass on top, mirrored left and
// right. The liquid is calm where the picture is. Quiet music leaves a smooth glossy ball; a drop
// raises needles and throws droplets into orbit. It mirrors a dark studio of soft lights in
// palette colours.
// The song's clock is one droplet of plain black liquid that circles the ball once: from the left,
// across the front, round the right and back behind.
//
// The owner, after a full song of it: "Reflections do not look accurate, reflections and surface and spikes
// need significantly more detail (not looking for more spikes). Spikes are too muted in quiet parts. Art should
// look more transparent on the surface since it's supposed to be a part of it. Spikes should also come up where
// the cover art is, just more muted so distortion is there but not super excessive." So:
//   reflections   the fluid now mirrors itself: every reflection is traced a second time, and where a
//                 neighbouring spike, the ball or a droplet is in the way, that is what shows, with the room
//                 mirrored in it in turn. (Before, every flank showed the room as if nothing stood beside it.)
//                 The room has more in it to mirror: windows with glazing bars, a ring light, small lamps, a floor.
//   surface       the liquid between the spikes is never flat: fine ripples run over it.
//   quiet parts   the spikes never lie down: a third of their height is always there, and the spectrum moves it.
//   the picture   is in the liquid, not on it: the liquid's black and its reflections show through it, its edge
//                 is a wide fade, and the spikes rise in it too, a quarter as tall, carrying the picture up with them.

const float FOC = 2.4, DIST = 3.3, RB = 0.70;     // lens, camera distance, ball radius
const float NS = 220.0;                           // spikes
const float GOLD = 1.61803398875;
const float RHO = 0.159;                          // a spike's foot radius on the unit sphere (0.62 of the lattice spacing)

const float CAP = 0.385;                          // the picture's radius on the ball (unit sphere, across the view axis): the old sticker's size
float g_s, g_gain, g_spin;                        // per pixel: pulse scale, spike gain, spin
float g_h, g_mat;                                 // at the last map(): fluid height, material (0 the ball, 1 a droplet)
vec3  g_bead;                                     // where the clock's droplet is

// How tall the spike at q (unit vector, body frame) stands, 0..1.2.
float spikeAmp(vec3 q, float i){
    vec2 c = rot(-g_spin) * q.xy;                                   // where it is on screen: the band pattern does not turn with the fluid
    float f = abs(atan(c.x, c.y)) / PI;                             // bass on top, air at the bottom, mirrored
    float lv = pow(spec(f * 0.78 + 0.01), 1.3);
    // Where the picture is they rise too, a quarter as far, and not at all under the owner's logo.
    float open = q.z > 0.0 ? 1.0 : mix(0.24 * (1.0 - u_marked), 1.0, smoothstep(mix(0.55, 1.15, u_marked) * CAP, CAP + RHO + 0.22, length(q.xy)));
    return mix(0.16, 1.0, lv) * (0.8 + 0.4 * hash11(i + 3.0)) * open;
}

// Height of the fluid above the sphere in direction d (unit, body frame). The spikes sit on a
// spherical Fibonacci lattice: even, dense, seamless. Its two poles are on the view axis, one
// in the middle of the picture and one at the back. Inverse mapping after Keinert et al. 2015: the four
// lattice points around d, each a cone with hollow flanks; their sum has liquid valleys.
float field(vec3 d){
    float m = 1.0 - 1.0 / NS;
    float phi = min(atan(d.y, d.x), PI), ct = d.z;
    float k = max(2.0, floor(log(NS * PI * sqrt(5.0) * (1.0 - ct * ct)) / log(GOLD + 1.0)));
    float Fk = pow(GOLD, k) / sqrt(5.0);
    vec2 F = vec2(round(Fk), round(Fk * GOLD));
    vec2 ka = 2.0 * F / NS;
    vec2 kb = TAU * (fract((F + 1.0) * GOLD) - (GOLD - 1.0));
    mat2 iB = mat2(ka.y, -ka.x, kb.y, -kb.x) / (ka.y * kb.x - ka.x * kb.y);
    vec2 c = floor(iB * vec2(phi, ct - m));
    float h = 0.0;
    for (int s = 0; s < 4; s++){
        float i = round(dot(F, vec2(float(s - 2 * (s / 2)), float(s / 2)) + c));
        if (i < 0.0 || i >= NS) continue;
        float ph = TAU * fract(i * GOLD), cz = m - 2.0 * i / NS, sz = sqrt(max(1.0 - cz * cz, 0.0));
        vec3 q = vec3(cos(ph) * sz, sin(ph) * sz, cz);
        float x = length(q - d) / RHO;
        if (x < 1.0) h += spikeAmp(q, i) * (1.0 - x) * (1.0 - x);
    }
    return h * g_gain;
}

float map(vec3 q){
    vec3 u = q / (RB * g_s);                                        // the ball as a unit sphere
    float r = length(u);
    vec3 d = u / max(r, 1e-4);
    float th = acos(clamp(-d.z, -1.0, 1.0));                        // angle from the middle of the picture
    float wob = (tnoise(d * 1.6 + vec3(0.0, 0.15 * u_flow, 0.0)) - 0.5) * (0.02 + 0.05 * u_bass);
    float rip = 0.012 * u_kick * (0.20 + 0.80 * u_big) * sin(14.0 * th - 9.0 * (1.0 - u_kick)) * exp(-1.2 * th);   // kick: rings run from the front to the back, as far as the moment is big
    g_h = field(vec3(rot(g_spin) * d.xy, d.z));
    float calm = d.z > 0.0 ? 1.0 : smoothstep(CAP - 0.10, CAP + 0.26, length(d.xy));   // the picture's patch of liquid moves less
    float body = r - 1.0 - g_h - (wob + rip) * mix(0.55, 1.0, calm);
    g_mat = 0.0;
    float dd = body * RB * g_s;
    float db = length(q - g_bead) - 0.046;                          // the clock's droplet
    if (db < dd){ dd = db; g_mat = 1.0; }
    if (u_drop > 0.001){                                            // droplets bud off and orbit, facing the camera
        for (int s = 0; s < 3; s++){
            float fs = float(s), an = 0.35 * u_flow * (0.8 + 0.15 * fs) + TAU * fs / 3.0;
            vec3 pc = mix(0.45, 1.0, u_drop) * vec3((1.30 + 0.10 * fs) * cos(an), (0.78 + 0.05 * fs) * sin(an), 0.25 * sin(1.7 * an + fs));
            float dr = length(q - pc) - (0.085 + 0.02 * fs) * u_drop;
            if (dr < dd) g_mat = 1.0;
            dd = smin(dd, dr, 0.18 * u_drop);
        }
    }
    return dd;
}

vec3 normal(vec3 q){
    vec2 e = vec2(0.0025, -0.0025);
    return normalize(e.xyy * map(q + e.xyy) + e.yyx * map(q + e.yyx) + e.yxy * map(q + e.yxy) + e.xxx * map(q + e.xxx));
}

// A rectangular soft light seen in direction d: centred on L, long side along `up`.
float softbox(vec3 d, vec3 L, vec3 up, float halfLen, float halfWid){
    float w = dot(d, L);
    if (w <= 0.0) return 0.0;
    vec3 u = normalize(cross(up, L));
    vec2 q = vec2(dot(d, u), dot(d, cross(L, u))) / w;
    return (1.0 - smoothstep(0.6 * halfWid, halfWid, abs(q.x))) * (1.0 - smoothstep(0.75 * halfLen, halfLen, abs(q.y)));
}

// The same light with glazing bars: `bars` dark lines across its long side, one down the middle. A mirror shows
// what it mirrors, and a plain white rectangle shows nothing: the bars are what a spike's flank has to bend.
float window(vec3 d, vec3 L, vec3 up, float halfLen, float halfWid, float bars){
    float w = dot(d, L);
    if (w <= 0.0) return 0.0;
    vec3 u = normalize(cross(up, L));
    vec2 q = vec2(dot(d, u), dot(d, cross(L, u))) / w;
    float a = (1.0 - smoothstep(0.6 * halfWid, halfWid, abs(q.x))) * (1.0 - smoothstep(0.75 * halfLen, halfLen, abs(q.y)));
    float pane = smoothstep(0.03, 0.09, abs(fract(0.5 * bars * (q.y / halfLen + 1.0)) - 0.5)) * smoothstep(0.02, 0.07, abs(q.x) / halfWid);
    return a * (0.25 + 0.75 * pane) * (0.80 + 0.20 * q.y / halfLen);     // and a little brighter toward one end
}

// The studio the fluid mirrors: a dark room with a floor, two tall windows left and right, a wide light overhead,
// a ring light round the lens, a back light for the rim, a row of small lamps, and the glow that stands behind
// the ball in the picture (so what the fluid shows of the room agrees with the room you see).
vec3 env(vec3 d){
    float flash = 1.0 + 0.5 * u_kick * (0.25 + 0.75 * u_big) + 0.8 * u_impact + 0.45 * u_drop;
    vec3 c = mix(C_BG, C_LOW, 0.30 * sat(0.5 + 0.5 * d.y)) * 0.6;
    c += C_LOW * 0.35 * exp(-d.y * d.y / 0.02);                         // horizon band: what makes a mirror read as a mirror
    if (d.y < 0.0){                                                     // the floor: dark and glossy, the pool of glow on it
        vec2 fl = d.xz / max(-d.y, 0.05);
        c = mix(c, C_BG * 0.16 + mix(C_MID, C_HI, 0.3) * 0.075 * exp(-dot(fl, fl) / 5.0) * (0.5 + u_level)
                   + C_LOW * 0.10 * exp(d.y / 0.10), smoothstep(0.0, -0.10, d.y));           // darker than the walls, lighter toward the horizon
    }
    c += mix(C_LOW, C_MID, 0.35) * 0.55 * pow(sat(d.z), 3.0) * (0.22 + 0.10 * u_bass + 0.30 * u_drop);   // the glow behind the ball
    c += C_MID * window(d, normalize(vec3(-0.85, 0.25, -0.45)), vec3(0.0, 1.0, 0.0), 1.1, 0.24, 4.0) * 2.0 * flash;
    c += C_HI * window(d, normalize(vec3(0.85, 0.05, -0.50)), vec3(0.0, 1.0, 0.0), 0.9, 0.18, 3.0) * 1.8 * flash;
    c += C_HOT * window(d, normalize(vec3(0.10, 0.95, -0.15)), vec3(0.0, 0.0, 1.0), 0.6, 0.38, 3.0) * 1.2 * flash;
    c += mix(C_HI, C_HOT, 0.5) * softbox(d, normalize(vec3(0.3, 0.3, 0.9)), vec3(0.0, 1.0, 0.0), 0.5, 0.5) * 1.2;
    c += C_LOW * softbox(d, normalize(vec3(-0.2, -0.9, -0.3)), vec3(0.0, 0.0, 1.0), 0.9, 0.9) * 0.5;
    float ca = acos(clamp(-d.z, -1.0, 1.0));                            // angle from the lens
    c += mix(C_HI, C_HOT, 0.6) * exp(-(ca - 0.30) * (ca - 0.30) / 0.0009) * 0.45 * flash;                // the ring light, faint: a hint of the lens in every tip
    for (int i = 0; i < 5; i++){                                        // small lamps along the back wall, high up
        vec3 L = normalize(vec3(-0.9 + 0.45 * float(i), 0.55 + 0.05 * sin(2.0 * float(i)), 0.55));
        c += mix(C_HOT, vec3(1.0), 0.3) * exp(-(1.0 - dot(d, L)) / 0.0010) * 2.2;
    }
    return c;
}

// What the fluid shows at q in the mirror direction rf: the room, unless the fluid itself is in the way. Then it
// shows that (a neighbouring spike's flank, the ball behind a droplet), which is a mirror too and shows the room
// once more, a little darker. n: the normal at q.
vec3 mirrored(vec3 q, vec3 n, vec3 rf){
    float t = 0.012;
    vec3 o = q + n * 0.006;
    for (int i = 0; i < 20; i++){
        float dd = map(o + rf * t);
        if (dd < 0.0018){
            vec3 q2 = o + rf * t, n2 = normal(q2), r2 = reflect(rf, n2);
            float f2 = pow(1.0 - sat(dot(n2, -rf)), 4.0);
            return env(r2) * mix(0.50, 0.95, f2) + C_HI * f2 * f2 * 0.15;
        }
        t += max(0.85 * dd, 0.010);
        if (t > 0.75) break;                                            // nothing of the fluid is further off than that
    }
    return env(rf);
}

vec4 scene(vec2 p, vec2 uv){
    vec2 pc = p - u_disc.xy;                                            // the ball is centred on the album disc
    g_s = u_disc.z / u_disc0;
    g_spin = 0.05 * u_flow + TAU * u_seed;
    g_gain = (0.085 + 0.195 * smoothstep(0.10, 0.85, u_energy) + 0.09 * u_drop + 0.05 * u_impact) * (1.0 - 0.5 * u_build) * (1.0 + 0.15 * u_kick * (0.25 + 0.75 * u_big));   // quiet: a third of their height is still there ("spikes are too muted in quiet parts")
    float Rw = RB * g_s;
    // the song's clock: one droplet circles the ball once, clear of the tallest spikes: from the
    // left, across the front below the middle, round the right and home over the top, a little
    // behind the ball but above it, so it is in sight all song long
    float ca = TAU * progress(), tilt = mix(1.26, 0.37, smoothstep(-0.7, 0.7, sin(ca)));
    g_bead = 1.24 * vec3(-cos(ca), -sin(tilt) * sin(ca), -cos(tilt) * sin(ca));

    vec3 ro = vec3(0.0, 0.0, -DIST), rd = normalize(vec3(pc, FOC));

    // backdrop: a dark room, a soft light behind the ball, a pool of glow on the floor, dust in the air
    float rr = length(pc);
    vec3 col = C_BG * (0.12 + 0.12 * uv.y);
    col += mix(C_LOW, C_MID, 0.35) * exp(-1.9 * rr * rr) * (0.22 + 0.10 * u_bass + 0.30 * u_drop);     // enough light behind the ball to cut its outline
    float fx = pc.x / 0.9, fy = (p.y + 0.93) / 0.08;
    col += mix(C_MID, C_HI, 0.3) * exp(-fx * fx - fy * fy) * 0.09 * (0.5 + u_level);
    col += C_HI * 0.22 * (stars(p * 0.8 + vec2(0.012 * u_flow, 0.020 * u_time), 5.0)
                        + 0.6 * stars(p * 1.3 + vec2(7.0 - 0.008 * u_flow, 0.012 * u_time), 6.0));

    // march only inside the sphere that bounds body + spikes (+ droplets during a drop)
    float Rb = max(Rw * (1.0 + 1.25 * g_gain) + 0.03, 1.31);         // the clock's droplet is always out there
    if (u_drop > 0.001) Rb = max(Rb, 1.75);
    float bq = dot(ro, rd), disc = bq * bq - dot(ro, ro) + Rb * Rb;
    if (disc > 0.0){
        float t = -bq - sqrt(disc), t1 = -bq + sqrt(disc);
        float slope = 2.4 * g_gain / RHO;                                // how steep a spike's flank can be
        float relax = 0.9 / sqrt(1.0 + slope * slope);                   // so the march cannot tunnel through one
        bool hit = false;
        float dd = 1.0;
        for (int i = 0; i < 150; i++){
            dd = map(ro + rd * t);
            if (dd < 0.0006 * t){ hit = true; break; }
            t += dd * relax;
            if (t > t1) break;
        }
        if (!hit && t <= t1 && dd < 0.02) hit = true;                    // out of steps on a grazing ray: close enough
        if (hit){
            vec3 q = ro + rd * t;
            map(q);
            float hs = g_h, mat = g_mat;
            vec3 n = normal(q);
            float rel = hs / max(1.2 * g_gain, 1e-3);                                  // 0 in a valley, 1 at a tall tip
            // the liquid between the spikes is alive: fine ripples run over it, fading out up a spike's flank
            vec3 rq = q * 34.0 + vec3(0.0, 0.5 * u_flow, 0.25 * u_flow);
            n = normalize(n + 0.050 * (1.0 - smoothstep(0.05, 0.55, rel)) * (1.0 - mat)
                              * (vec3(tnoise(rq), tnoise(rq + 17.3), tnoise(rq + 41.1)) - 0.5));
            vec3 rf = reflect(rd, n);
            float fres = pow(1.0 - sat(dot(n, -rd)), 4.0);
            vec3 irid = palc(0.35 + 0.8 * fres + 0.10 * n.y + 0.01 * u_flow);          // thin film: colour slides with view angle
            vec3 seen = mirrored(q, n, rf);
            vec3 mirror = seen * mix(vec3(0.62), irid * 1.25, 0.22 + 0.45 * fres) + irid * fres * fres * 0.30 + C_HI * fres * fres * 0.30;
            if (mat > 0.5){
                col = mirror;                                                          // a droplet: the plain black liquid, a mirror
            } else {
                float ao = mix(1.0, mix(0.30, 1.0, smoothstep(0.02, 0.40, rel)), smoothstep(0.04, 0.25, g_gain));
                // The cover is painted on the front of the ball, in the round patch the sticker used
                // to fill, and melts into the black liquid at its edge. It is laid on by direction
                // from the ball's centre and does not turn with the fluid. Lit like wet paint: the
                // picture in soft light from the upper left, and the room's lights mirrored in the
                // gloss over it, most at grazing angles.
                vec3 dq = normalize(q);
                // The picture is IN the liquid: the liquid's black shows through it (it covers four fifths at
                // its middle and fades out over half its radius), and all of the liquid's gloss lies over it.
                float patch = dq.z < 0.0 ? smoothstep(1.16 * CAP, 0.55 * CAP, length(dq.xy)) : 0.0;
                vec3 skin = art_cap(art_soft(0.5 + 0.5 * dq.xy / (1.10 * CAP), mix(0.9, 7.0, u_marked)) * clamp(0.20 / max(art_mean(), 0.03), 0.8, 2.6), 1.15);
                float dif = 0.40 + 0.60 * sat(0.35 + 0.65 * dot(n, normalize(vec3(-0.45, 0.55, -0.70))));
                vec3 painted = skin * dif * 1.10 * mix(0.60, 1.0, ao) + mirror * (0.24 + 0.62 * fres);   // darker down between the spikes, like the liquid
                col = mix(mirror * ao, painted, 0.80 * patch * u_has_art);              // everywhere else, and without a cover, it is the black mirror
                if (dq.z < 0.0) col *= 1.0 - 0.80 * u_marked * smoothstep(1.55 * CAP, 0.90 * CAP, length(dq.xy));   // under the logo the liquid is still and dark, the pupil of an eye
                col += C_HOT * smoothstep(0.70, 1.0, rel) * (0.30 * u_energy + 0.5 * u_drop);   // the tallest tips glow
            }
        }
    }
    return vec4(col, 0.0);                                              // no disc in this world: the cover is the ball's skin
}
