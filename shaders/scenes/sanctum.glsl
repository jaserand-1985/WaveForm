/* meta
{"title": "Sanctum", "family": "geometry", "roles": ["pick"], "energy": 2, "mood": [0.55, 0.42],
 "demo_palette": "ember", "affinity": ["sanctum", "cathedral", "nave"],
 "disc": [0.0, 0.25, 0.31], "rings": ["spikes"],
 "ring_fx": {"shade": 0.0, "rays": 0.7, "dust": 0.25, "shock": 0.55, "rim": 1.0, "reach": 0.70, "pulse": 0.5},
 "post": {"bloom": 0.95, "threshold": 0.84}}
*/
// sanctum -- a cathedral of light, seen down the nave. The album cover is the rose window at
// the far end, and every tall lancet window along the side walls is a band of the spectrum:
// light fills each window from the sill up with its band, so the whole church is an equalizer.
// Lancets, the rose window and its ring are reflected in the wet stone floor by tracing the
// reflected ray to the wall it really lands on. Columns and pointed arches stand in silhouette
// against the light; dust hangs in the shafts; a carpet of live waveform runs up the aisle; a
// small ember walks up it through the song (the song's clock); a drop bursts the light and sends
// one ring out across the floor.

const float WALL_Z  = 8.0;
const float FLOOR_Y = -2.25;
const float SIDE_X  = 3.9;
const float AX      = 2.35;
const float VS      = -1.72;   // lancet sill
const float VSP     = 1.10;    // lancet spring
const float VAP     = 3.15;    // lancet apex

float g_focal, g_bay, g_colz, g_hw, g_aexp, g_spring, g_apex, g_YW, g_RW, g_colr;
int   g_nl;
vec3  g_ember;   // the song's clock: an ember walking up the aisle

// pointed arch half-width: full below the spring, closing to a point at the apex
float pointy(float y, float spring, float apex, float w, float e){
    if (y <= spring) return w;
    float t = sat((y - spring) / max(apex - spring, 1e-3));
    return w * (1.0 - pow(t, e));
}

bool arcadeSolid(float z, float y){
    if (y <= g_spring) return false;
    if (y >= g_apex) return true;
    float u = abs(fract((z - g_colz) / g_bay) - 0.5) * g_bay;
    float hw = pointy(y, g_spring, g_apex, g_bay * 0.5 - 0.15, g_aexp);
    return u >= hw;
}

// stone blocks: 1 inside a block, 0 on the mortar grooves
float blocks(vec2 q, vec2 sz){
    vec2 b = q / sz;
    b.x += 0.5 * floor(b.y);
    vec2 f = fract(b);
    return smoothstep(0.0, 0.035, f.x) * smoothstep(1.0, 0.965, f.x)
         * smoothstep(0.0, 0.045, f.y) * smoothstep(1.0, 0.955, f.y);
}

// one lancet: q = (across, height), f = its spectral band. Returns rgb; a = window coverage.
vec4 lancet(vec2 q, float f, float id){
    float hw = pointy(q.y, VSP, VAP, g_hw, g_aexp);
    float inY = smoothstep(VS - 0.02, VS + 0.04, q.y) * smoothstep(VAP, VAP - 0.07, q.y);
    float shape = smoothstep(hw + 0.016, hw - 0.026, abs(q.x)) * inY;
    if (shape <= 0.001) return vec4(0.0);
    float inner = smoothstep(hw - 0.038, hw - 0.080, abs(q.x))
                * smoothstep(VS + 0.06, VS + 0.10, q.y)
                * smoothstep(VAP - 0.09, VAP - 0.14, q.y);

    float lvl  = 0.25 * spec(f - 0.045) + 0.50 * spec(f) + 0.25 * spec(f + 0.045);
    float lvlS = 0.50 * lvl + 0.50 * specSoft(f, 0.12, 3.0);
    float fill = (0.06 + 0.80 * pow(sat(lvlS * 1.06), 1.02)) * (0.66 + 0.36 * u_energy) * (1.0 - 0.58 * u_build);
    fill = sat(fill + 0.30 * u_drop);
    float innerH = VAP - VS - 0.10;
    float litY = VS + 0.05 + innerH * fill;
    float lit = smoothstep(litY + 0.045, litY - 0.045, q.y);

    // diamond leading
    vec2 g = vec2(q.x, q.y) * vec2(5.6, 5.0);
    float la = abs(fract((g.x + g.y) * 0.62) - 0.5);
    float lb = abs(fract((g.x - g.y) * 0.62) - 0.5);
    float lead = smoothstep(0.0, 0.07, min(la, lb));
    vec2 pid = floor(vec2((g.x + g.y) * 0.62, (g.x - g.y) * 0.62));
    float ph = hash21(pid + 37.0 * id);
    float ty = sat((q.y - VS) / innerH);
    float pt = 0.16 + 0.42 * ty + 0.10 * (ph - 0.5) + 0.06 * id + 0.04 * sin(ty * 11.0 + id * 2.3);
    vec3 gc = mix(pal(pt), pal(pt + 0.26), ph * ph);
    gc = mix(gc, mix(C_LOW, C_MID, ph), 0.28 * (1.0 - ty));
    float bright = (0.26 + 0.82 * pow(sat(lvl), 1.10)) * (0.28 + 0.50 * sat(u_energy + 0.50 * u_drop)) * (1.0 - 0.56 * u_build);
    bright += 0.24 * u_drop + 0.26 * u_impact;
    float topEdge = exp(-abs(q.y - litY) / 0.034);
    vec3 glass = gc * (0.025 + 0.95 * lit * bright) * (0.12 + 0.88 * lead);
    glass += mix(C_HI, C_HOT, 0.50) * topEdge * (0.11 + 0.38 * lit * bright) * (0.35 + 0.65 * lead);

    // a stained-glass rosette in the body of the lancet
    vec2 mc = vec2(0.0, -0.20 + 0.12 * (id - 1.5));
    vec2 mq = (q - mc) / max(g_hw * 0.66, 0.05);
    float mr = length(mq), ma = atan(mq.y, mq.x);
    if (mr < 1.0){
        float med = smoothstep(1.0, 0.90, mr);
        float ringM = exp(-pow((mr - 0.80) / 0.075, 2.0)) + exp(-pow((mr - 0.34) / 0.07, 2.0));
        float spoke = exp(-pow(abs(fract(ma / (PI * 0.25) + 0.5) - 0.5) * 0.6 / 0.10, 2.0)) * smoothstep(0.30, 0.38, mr);
        float mpat = sat(ringM + 0.60 * spoke);
        vec3 mcol = mix(pal(0.32 + 0.30 * ty + 0.10 * id), C_HOT, 0.30);
        glass = mix(glass, mcol * (0.06 + 0.85 * lit * bright) * (0.28 + 0.72 * mpat), med * 0.90);
    }

    // mullion and arch frame: pale stone catching the window's own light
    vec3 st = C_BG * 0.42 + C_LOW * 0.055 + C_MID * 0.022;
    st *= 0.55 + 0.45 * blocks(q + id * 3.0, vec2(0.20, 0.16));
    st += mix(C_MID, C_HI, 0.45) * 0.07 * (0.16 + 0.45 * u_energy + 0.35 * u_drop);
    float bevel = exp(-pow((abs(q.x) - (hw - 0.020)) / 0.022, 2.0)) * inY;
    st += mix(C_MID, C_HI, 0.60) * bevel * (0.16 + 0.34 * u_energy + 0.30 * u_drop);
    vec3 col = mix(st, glass, inner);
    return vec4(col, shape);
}

// a side wall at world (z, y), side = +-1: dark stone, damp stains, bays of lancets
vec3 sideWall(float z, float y, float side){
    vec3 col = C_BG * 0.42 + C_LOW * 0.022 + C_MID * 0.008;
    float mb = blocks(vec2(z + side * 1.7, y), vec2(1.05, 0.62));
    float n1 = fbm(vec2(z * 0.85 + side * 5.0, y * 0.75) + 3.0 * u_seed);
    col *= (0.48 + 0.52 * mb) * (0.76 + 0.44 * n1);
    float damp = fbm(vec2(z * 2.1 + side * 3.0, y * 0.32 - 1.0));
    col *= 0.80 + 0.40 * damp;
    // dark wainscot below the sills
    col *= 1.0 - 0.45 * smoothstep(VS - 0.05, VS - 0.35, y);

    float bf = (z - g_colz) / g_bay;
    float fr = fract(bf);
    float ucen = (fr - 0.5) * g_bay;
    float fbase = mix(0.95, 0.05, sat((z - g_colz) / (WALL_Z - g_colz)));
    for (int j = 0; j < 3; j++){
        if (j >= g_nl) break;
        float fj = float(j);
        float cj = ((fj + 0.5) / float(g_nl) - 0.5) * g_bay;
        float f = sat(fbase + (fj - float(g_nl - 1) * 0.5) * 0.030);
        vec4 w = lancet(vec2(ucen - cj, y), f, fj + 3.0 * side);
        if (w.a > 0.001){
            col = mix(col, w.rgb, w.a);
        }
        // soft spill of the glass light on the stone around the window
        col += w.rgb * 0.11 * exp(-abs(ucen - cj) / 0.50) * (0.3 + 0.7 * u_energy) * (1.0 - 0.5 * u_build);
    }
    return col;
}

// the far wall at world (x, y): stone, a great pointed blind arch, and the halo of the rose window
vec3 farWall(vec2 w){
    vec3 col = C_BG * 0.28 + C_LOW * 0.013 + C_MID * 0.004;
    float mb = blocks(w + vec2(11.3, 4.1), vec2(1.35, 0.68));
    float n1 = fbm(w * 0.75 + 7.0 * u_seed);
    col *= (0.28 + 0.72 * mb) * (0.60 + 0.60 * n1);
    // two string courses across the wall
    col += C_LOW * 0.05 * (exp(-pow((w.y - 4.55) / 0.055, 2.0)) + 0.7 * exp(-pow((w.y - 5.45) / 0.045, 2.0)));
    col *= mix(0.34, 1.0, smoothstep(FLOOR_Y, FLOOR_Y + 1.5, w.y));
    col += C_LOW * 0.03 * exp(-pow((w.y + 1.35) / 0.07, 2.0));

    float tt = sat((w.y - 0.85) / (6.2 - 0.85));
    float hw = 3.75 * (w.y > 0.85 ? 1.0 - pow(tt, 1.75) : 1.0);
    float ax = abs(w.x);
    float inside = smoothstep(hw + 0.02, hw - 0.02, ax) * smoothstep(6.20, 6.16, w.y);
    col *= mix(1.0, 0.55, inside);
    col += C_LOW * 0.012 * inside;
    // arch mouldings
    float dEdge = abs(ax - hw);
    float ribs = exp(-pow((dEdge - 0.07) / 0.060, 2.0)) + 0.55 * exp(-pow((dEdge - 0.23) / 0.050, 2.0));
    ribs *= smoothstep(6.30, 6.05, w.y) * smoothstep(-2.25, -1.0, w.y);
    col += mix(C_MID, C_HI, 0.55) * ribs * (0.035 + 0.085 * u_energy + 0.11 * u_drop) * (1.0 - 0.4 * u_build);

    // halo of the rose window
    float rw = length(w - vec2(0.0, g_YW));
    float outR = max(rw - g_RW, 0.0);
    col += mix(C_MID, C_HI, 0.50) * exp(-outR / 0.32) * (0.05 + 0.16 * u_energy + 0.24 * u_drop) * (1.0 - 0.35 * u_build);
    col += mix(C_HI, C_HOT, 0.35) * exp(-outR / 0.085) * (0.17 + 0.33 * u_bass + 0.26 * u_drop);
    // stone ring moulding round the window, carved into blocks
    float ringM = smoothstep(g_RW * 1.012, g_RW * 1.048, rw) * smoothstep(g_RW * 1.18, g_RW * 1.13, rw);
    float ringO = exp(-pow((rw - g_RW * 1.32) / 0.06, 2.0));
    float wang = atan(w.y - g_YW, w.x);
    float stones = 0.58 + 0.42 * abs(sin(wang * 12.0 + 0.3)) * (0.75 + 0.25 * vnoise(vec2(rw * 4.0, 2.0)));
    col += mix(C_MID, C_HI, 0.50) * (ringM * stones + 0.5 * ringO) * (0.10 + 0.24 * u_energy + 0.18 * u_bass + 0.25 * u_drop);
    return col;
}

// the arcade spandrel wall between the arches: nearly black stone with a lit edge
vec3 arcadeColor(vec3 P, vec3 rd){
    float side = rd.x > 0.0 ? 1.0 : -1.0;
    vec3 col = C_BG * 0.32 + C_LOW * 0.016;
    float mb = blocks(vec2(P.z + side * 0.4, P.y), vec2(0.95, 0.55));
    col *= 0.65 + 0.35 * mb;
    float u = abs(fract((P.z - g_colz) / g_bay) - 0.5) * g_bay;
    float hw = pointy(P.y, g_spring, g_apex, g_bay * 0.5 - 0.15, g_aexp);
    float dA = abs(u - hw);
    float rim = exp(-pow((dA - 0.055) / 0.085, 2.0)) * step(g_spring - 0.10, P.y);
    float rim2 = exp(-pow((dA - 0.20) / 0.06, 2.0)) * step(g_spring - 0.10, P.y);
    float toward = 0.35 + 0.65 * sat(P.z / WALL_Z);
    float lit = (0.10 + 0.30 * u_energy + 0.36 * u_drop) * (1.0 - 0.35 * u_build) * toward;
    col += mix(C_MID, C_HI, 0.5) * (rim + 0.45 * rim2) * lit;
    // string course above the arches
    col += mix(C_MID, C_HI, 0.5) * exp(-pow((P.y - (g_apex + 0.38)) / 0.05, 2.0)) * (0.04 + 0.10 * u_energy + 0.12 * u_drop) * (0.6 + 0.4 * mb);
    return col;
}

// a column: dark stone, a clustered pier, rim-lit by the window behind it
vec3 columnColor(vec3 P, vec3 n, vec3 rd, int part){
    vec3 col = C_BG * 0.16 + C_LOW * 0.012;
    float ang = atan(n.z, n.x);
    // four engaged shafts round the core (ridges and valleys) and a mottled stone surface
    float ridge = pow(abs(sin(ang * 4.0)), 12.0);
    float lobe  = pow(abs(sin(ang * 4.0)), 0.45);
    float grit  = 0.64 + 0.36 * vnoise(vec2(P.y * 4.5, ang * 3.5 + P.z));
    if (part == 0){
        col *= (0.42 + 0.58 * lobe) * grit * (0.82 + 0.18 * blocks(vec2(P.y * 1.7, ang * 0.8), vec2(0.72, 0.55)));
        col *= 1.0 - 0.40 * smoothstep(FLOOR_Y + 1.2, FLOOR_Y + 0.18, P.y);
    } else if (part == 2){
        float band = 0.52 + 0.48 * sin((P.y - g_spring) * 54.0);
        float leaf = 0.45 + 0.55 * pow(abs(sin(ang * 7.0 + 0.4)), 0.8);
        col *= band * leaf * grit;
    } else {
        float band = 0.58 + 0.42 * sin((P.y - FLOOR_Y) * 36.0);
        col *= band * grit;
    }

    vec3 Lp = vec3(0.0, g_YW, WALL_Z);
    vec3 toL = Lp - P;
    vec3 L = normalize(toL);
    float ndl = sat(dot(n, L) * 0.5 + 0.5);
    float facing = sat(dot(n, normalize(vec3(-P.x, 0.0, WALL_Z - P.z))) * 0.5 + 0.5);
    float rim = pow(1.0 - abs(dot(n, -rd)), 2.4);
    float lit = (0.28 + 0.40 * u_energy + 0.50 * u_drop) * (1.0 - 0.40 * u_build);
    vec3 lc = mix(C_MID, C_HI, 0.55);
    col += lc * (0.014 * ndl + 0.018 * facing * facing) * lit * grit;
    // vertical ridges catch the window light as slim bright lines
    col += lc * ridge * (0.03 + 0.14 * facing) * (0.35 + 0.40 * u_energy + 0.5 * u_drop) * 0.35;
    float rimS = pow(1.0 - abs(dot(n, -rd)), 3.0);
    col += lc * rimS * (0.25 + 0.75 * ndl) * (0.50 + 0.40 * u_energy + 0.4 * u_drop) * (0.35 + 0.65 * lobe) * 0.85;
    col += mix(C_HI, C_HOT, 0.4) * pow(rimS, 2.2) * 0.28 * (0.18 + 0.5 * u_big) * (0.3 + 0.7 * ndl);
    if (part == 2){
        float edge = exp(-abs(P.y - (g_spring - 0.015)) / 0.030) + 0.65 * exp(-abs(P.y - (g_spring - 0.245)) / 0.030);
        col += lc * edge * (0.05 + 0.14 * u_energy + 0.16 * u_drop) * (0.35 + 0.65 * ndl) * (0.25 + 0.75 * lobe);
    }
    if (part == 1){
        col += lc * exp(-abs(P.y - (FLOOR_Y + 0.16)) / 0.030) * 0.06 * (0.4 + 0.6 * ndl);
    }
    return col;
}

vec3 floorColor(vec3 P, vec3 rd){
    // stone tiles
    vec2 tq = P.xz / 0.92;
    float row = floor(tq.y);
    tq.x += 0.5 * mod(row, 2.0);
    vec2 tf = fract(tq);
    vec2 tid = floor(tq);
    float aw = clamp(0.014 + 0.0045 * length(P.xz), 0.014, 0.12);
    float gx = smoothstep(aw, 0.0, min(tf.x, 1.0 - tf.x));
    float gz = smoothstep(aw, 0.0, min(tf.y, 1.0 - tf.y));
    float grout = max(gx, gz);
    float th = hash21(tid + 7.0);
    float mott = fbm(P.xz * 0.65 + 2.0 * u_seed);
    vec3 stone = (C_BG * 0.55 + C_LOW * 0.045) * (0.74 + 0.36 * th) * (0.78 + 0.44 * mott);
    stone *= 1.0 - 0.58 * grout;
    // inlaid strip borders running up the aisle
    float border = exp(-pow((abs(P.x) - 0.92) / 0.035, 2.0));
    stone += C_MID * border * 0.05 * (0.4 + 0.6 * u_energy);
    // altar steps
    float sz = P.z;
    float riser = exp(-pow((sz - 6.95) / 0.03, 2.0)) + exp(-pow((sz - 7.28) / 0.03, 2.0))
                + exp(-pow((sz - 7.61) / 0.03, 2.0));
    stone *= 1.0 - 0.62 * riser;
    stone *= 1.0 + 0.35 * smoothstep(6.95, 7.65, sz);

    // reflection
    vec3 rr = vec3(rd.x, -rd.y, rd.z);
    float damp = 0.55 + 0.45 * fbm(P.xz * 0.45 + 5.0);
    float rdist = length(P.xz - vec2(0.0, WALL_Z - 0.3));
    float hring = hit_rings(sat(rdist / 9.5));
    rr.x += (0.004 * sin(P.z * 3.1 + P.x * 2.0 + u_time * 0.9) + 0.035 * hring * sin(rdist * 5.0 - u_time * 3.0)) * damp;
    rr.y += (0.0025 * sin(P.x * 4.0 + P.z * 2.3 - u_time * 0.7) + 0.030 * hring * sin(rdist * 6.0 - u_time * 4.0)) * damp;
    rr = normalize(rr);

    vec3 rcol = vec3(0.0);
    float tfar = (WALL_Z - P.z) / max(rr.z, 1e-4);
    float tside = 1e9;
    if (abs(rr.x) > 1e-4){
        float sx = rr.x > 0.0 ? SIDE_X : -SIDE_X;
        float ts = (sx - P.x) / rr.x;
        if (ts > 0.0) tside = ts;
    }
    // the columns are mirrored too
    float tcolR = 1e9; int csR = 0, ckR = 0;
    float rr2 = rr.x * rr.x + rr.z * rr.z;
    for (int side = 0; side < 2; side++){
        float sx = side == 0 ? -1.0 : 1.0;
        for (int k = 0; k < 4; k++){
            vec2 c2 = vec2(sx * AX, g_colz + float(k) * g_bay);
            vec2 oc = P.xz - c2;
            float bb = dot(oc, rr.xz);
            float cc = dot(oc, oc) - g_colr * g_colr;
            float dsc = bb * bb - rr2 * cc;
            if (dsc <= 0.0) continue;
            float tt = (-bb - sqrt(dsc)) / rr2;
            if (tt <= 0.0 || tt >= tcolR) continue;
            float yy = P.y + rr.y * tt;
            if (yy > FLOOR_Y && yy < g_spring - 0.21){ tcolR = tt; csR = side; ckR = k; }
        }
    }
    if (tcolR < tside && tcolR < tfar){
        float sx = csR == 0 ? -1.0 : 1.0;
        vec2 c2 = vec2(sx * AX, g_colz + float(ckR) * g_bay);
        vec3 Ph = P + rr * tcolR;
        vec3 nr = normalize(vec3(Ph.x - c2.x, 0.0, Ph.z - c2.y));
        float rimR = pow(1.0 - abs(dot(nr, -rr)), 3.0);
        rcol = C_BG * 0.16 + C_LOW * 0.014
             + mix(C_MID, C_HI, 0.50) * rimR * (0.30 + 0.35 * u_energy + 0.4 * u_drop) * 0.55 * (0.5 + 0.5 * u_big);
    } else if (tside < tfar){
        vec3 Ph = P + rr * tside;
        rcol = sideWall(Ph.z, Ph.y, rr.x > 0.0 ? 1.0 : -1.0) * 0.90;
    } else {
        vec3 Ph = P + rr * tfar;
        vec3 w = Ph;
        rcol = farWall(w.xy) * 0.90;
        vec2 pref = w.xy * (g_focal / WALL_Z);
        float dr = length(pref - u_disc.xy);
        if (dr < u_disc.z){
            vec2 o1 = vec2(0.0, 0.014) * damp, o2 = vec2(0.008, 0.020) * damp;
            vec3 art = 0.50 * disc_art(pref) + 0.30 * disc_art(pref + o1) + 0.20 * disc_art(pref + o2);
            rcol = art * 0.82;
        }
        vec3 rl = ring_light(pref);
        rcol += rl / (1.0 + rl) * 0.46;
    }

    float graze = pow(1.0 - sat(-rd.y), 3.0);
    float refw = (0.13 + 0.58 * graze) * (0.45 + 0.55 * damp) * exp(-P.z * 0.028);
    vec3 col = stone * (1.0 - 0.22 * refw) + rcol * refw * (0.78 + 0.28 * u_energy + 0.30 * u_drop);

    // the ring a drop sends across the floor
    col += mix(C_HI, C_HOT, 0.5) * hring * (0.16 + 0.50 * u_big) * exp(-0.12 * rdist);

    // a compass rose inlaid in the stone under the nave
    {
        vec2 mq = P.xz - vec2(0.0, 4.55);
        float mr = length(mq), ma = atan(mq.y, mq.x);
        float wM = clamp(0.030 + 0.004 * P.z, 0.020, 0.070);
        float med = 0.0;
        med += exp(-pow((mr - 0.24) / wM, 2.0));
        med += exp(-pow((mr - 0.72) / wM, 2.0));
        med += exp(-pow((mr - 1.10) / wM, 2.0));
        med += exp(-pow((mr - 1.66) / wM, 2.0));
        med += exp(-pow((mr - 2.22) / wM, 2.0));
        float cell = (ma + PI) / TAU * 16.0;
        float dsp = abs(fract(cell) - 0.5) * (TAU * mr / 16.0);
        float star = exp(-pow(dsp / (wM * 0.85), 2.0));
        float rmax = mix(1.10, 1.66, 1.0 - mod(floor(cell), 2.0));
        med += star * smoothstep(0.24, 0.40, mr) * smoothstep(rmax + 0.05, rmax - 0.05, mr);
        // small circles at the outer ring's spokes
        float node = exp(-pow(length(vec2(dsp, mr - 2.22)) / (wM * 2.0), 2.0));
        med += node * 0.6;
        med *= smoothstep(2.42, 2.20, mr);
        col += mix(C_HI, C_HOT, 0.35) * med * (0.09 + 0.20 * u_energy + 0.28 * u_drop + 0.06 * u_kick * u_big) * (1.0 - 0.35 * u_build) * 0.50;
    }

    // the aisle: a carpet of light whose two edges are the live waveform (left and right channels)
    float inAisel = smoothstep(0.75, 1.05, P.z) * smoothstep(WALL_Z - 0.9, WALL_Z - 1.6, P.z);
    vec2 wv = wave(fract(P.z * 0.24 + u_flow * 0.035));
    float ch = P.x >= 0.0 ? wv.r : wv.g;
    float amp = 0.14 + 0.26 * (0.25 + 0.75 * u_level);
    float hwA = 0.50 + amp * ch;
    float ad = abs(P.x);
    float aedge = exp(-pow((ad - hwA) / 0.050, 2.0));
    float aglow = exp(-pow((ad - hwA) / 0.15, 2.0));
    float afill = smoothstep(hwA, hwA - 0.10, ad) * smoothstep(0.0, 0.18, hwA - ad);
    float weave = 0.72 + 0.28 * sin(P.z * 5.0 + P.x * 2.0 + u_time * 0.6) * sin(P.z * 1.7 - P.x * 3.0);
    vec3 acol = mix(pal(0.26 + 0.38 * sat(P.z / 7.0)), palc(0.18 + 0.48 * sat(P.z / 7.0)), 0.40);
    float alit = (0.42 + 0.42 * u_energy + 0.34 * u_drop) * (1.0 - 0.35 * u_build);
    col += acol * (afill * 0.20 * weave + aedge * 0.62 + aglow * 0.12) * alit * inAisel;

    // the ember's warm pool
    float ed = length(P.xz - g_ember.xz);
    col += mix(C_HI, C_HOT, 0.45) * exp(-ed * ed / 0.70) * 0.30;
    return col;
}

float motes(vec2 p, float zplane, float seed){
    vec2 w = p * (zplane / g_focal);
    w.y -= 0.03 * u_flow;
    w.x += 0.10 * sin(u_time * 0.11 + seed);
    vec2 c = w / 0.62;
    vec2 id = floor(c), fr = fract(c) - 0.5;
    vec3 h = hash23(id + seed + floor(u_seed * 97.0));
    float m = step(0.52, h.z);
    vec2 off = (h.xy - 0.5) * 0.55;
    float d = length(fr - off);
    float sz = 0.011 + 0.026 * h.x * h.x;
    float tw = 0.6 + 0.4 * sin(u_time * (0.8 + 2.6 * h.x) + TAU * h.y);
    return m * exp(-d * d / (sz * sz)) * (0.35 + 1.2 * h.x * h.x) * tw;
}

vec4 scene(vec2 p, vec2 uv){
    float s1 = hash11(u_seed * 911.0 + 1.7);
    float s2 = hash11(u_seed * 577.0 + 4.3);
    float s3 = hash11(u_seed * 331.0 + 8.1);
    g_focal  = mix(1.40, 1.58, s1) * (1.0 + 0.012 * sin(u_flow * 0.09 + TAU * u_seed) + 0.010 * u_energy);
    g_bay    = mix(2.15, 2.45, s2);
    g_colz   = 7.2 - 3.0 * g_bay;
    g_nl     = 2 + int(s3 * 1.999);
    g_hw     = (g_bay / float(g_nl)) * 0.33;
    g_aexp   = mix(1.36, 1.94, hash11(u_seed * 377.0 + 2.0));
    g_spring = mix(0.62, 0.88, hash11(u_seed * 173.0 + 9.0));
    g_apex   = g_spring + mix(2.05, 2.45, hash11(u_seed * 211.0 + 5.0));
    g_colr   = mix(0.27, 0.34, hash11(u_seed * 51.0 + 7.0));
    g_YW     = u_disc.y * WALL_Z / g_focal;
    g_RW     = u_disc.z * WALL_Z / g_focal;

    // the song's clock: an ember rising slowly up the aisle to the rose window
    float pr = progress();
    g_ember = vec3(0.55 * sin(pr * TAU * 1.5 + 2.0 * u_seed),
                   -1.05 + 0.20 * sin(pr * TAU * 2.5 + 1.0),
                   mix(1.65, 6.5, pr));
    vec2 pe = g_ember.xy * (g_focal / g_ember.z);

    vec3 rd = normalize(vec3(p, g_focal));

    // exit of the nave box
    float t = WALL_Z / max(rd.z, 1e-4);
    int surf = 0;                                      // 0 far wall, 1 floor, 3 side wall, 4 arcade, 5 column
    if (rd.y < 0.0){
        float tf = FLOOR_Y / rd.y;
        if (tf > 0.0 && tf < t){ t = tf; surf = 1; }
    }
    if (abs(rd.x) > 1e-4){
        float sx = rd.x > 0.0 ? SIDE_X : -SIDE_X;
        float ts = sx / rd.x;
        if (ts > 0.0 && ts < t){ t = ts; surf = 3; }
        float sa = rd.x > 0.0 ? AX : -AX;
        float ta = sa / rd.x;
        if (ta > 0.0 && ta < t){
            float ya = rd.y * ta, za = rd.z * ta;
            if (arcadeSolid(za, ya)){ t = ta; surf = 4; }
        }
    }
    // columns: shaft, plinth and capital, each its own radius, nearest wins
    int colh = -1, colPart = 0;
    float a2 = rd.x * rd.x + rd.z * rd.z;
    for (int side = 0; side < 2; side++){
        float sx = side == 0 ? -1.0 : 1.0;
        for (int k = 0; k < 4; k++){
            float zc = g_colz + float(k) * g_bay;
            vec2 c2 = vec2(sx * AX, zc);
            float b2 = -(rd.x * c2.x + rd.z * c2.y);
            for (int part = 0; part < 3; part++){
                float r2 = part == 0 ? g_colr : part == 1 ? g_colr * 1.48 : g_colr * 1.30;
                float c3 = dot(c2, c2) - r2 * r2;
                float disc = b2 * b2 - a2 * c3;
                if (disc <= 0.0) continue;
                float tt = (-b2 - sqrt(disc)) / a2;
                if (tt <= 0.0 || tt >= t) continue;
                float yy = rd.y * tt;
                bool ok = part == 0 ? (yy >= FLOOR_Y + 0.15 && yy <= g_spring - 0.21)
                        : part == 1 ? (yy >= FLOOR_Y && yy <= FLOOR_Y + 0.16)
                        : (yy >= g_spring - 0.26 && yy <= g_spring + 0.04);
                if (ok){ t = tt; surf = 5; colh = side * 4 + k; colPart = part; }
            }
        }
    }

    vec3 P = rd * t;
    vec3 col; float vis;
    if (surf == 1){
        col = floorColor(P, rd); vis = 0.0;
    } else if (surf == 5){
        float side = colh >= 4 ? 1.0 : -1.0;
        int k = colh - (colh >= 4 ? 4 : 0);
        vec2 c2 = vec2(side * AX, g_colz + float(k) * g_bay);
        vec3 n = normalize(vec3(P.x - c2.x, 0.0, P.z - c2.y));
        col = columnColor(P, n, rd, colPart); vis = 0.0;
    } else if (surf == 4){
        col = arcadeColor(P, rd); vis = 0.0;
    } else if (surf == 3){
        col = sideWall(P.z, P.y, rd.x > 0.0 ? 1.0 : -1.0); vis = 1.0;
    } else {
        col = farWall(P.xy); vis = 1.0;
    }

    // haze in the nave
    float fog = 1.0 - exp(-t * 0.020);
    vec3 fogc = C_BG * 0.36 + C_LOW * 0.010 + C_MID * 0.004 * (0.35 + 0.65 * u_energy);
    col = mix(col, fogc, fog * 0.60);
    // low mist curling along the floor
    float mist = fbm(vec2(p.x * 1.1 + 0.03 * u_flow, p.y * 2.4 + 2.0 * u_seed));
    float lowM = smoothstep(-0.15, -1.0, p.y) * (0.12 + 0.20 * u_energy + 0.16 * u_drop);
    col += mix(C_LOW, C_MID, 0.5) * pow(max(mist, 0.0), 2.4) * lowM * (1.0 - 0.4 * u_build);
    // incense smoke rising from the altar candles, curling in the window light
    {
        float rise = u_flow * 0.050;
        vec2 sp = vec2(p.x * 2.3, (p.y + 0.42) * 1.5);
        vec2 wp = vec2(fbm(sp * 1.2 + vec2(0.0, rise)), fbm(sp * 1.2 + vec2(7.3, rise + 2.0)));
        float sn = fbm(sp * 1.7 + vec2(1.5, 0.0) - vec2(0.0, rise * 1.5) + wp * 1.6);
        float wisp = smoothstep(0.50, 0.84, sn);
        float sm = smoothstep(-0.52, -0.34, p.y) * smoothstep(0.72, 0.20, p.y) * smoothstep(1.15, 0.50, abs(p.x));
        col += mix(C_MID, C_HI, 0.50) * wisp * sm * (0.10 + 0.12 * u_energy + 0.10 * u_drop) * (1.0 - 0.35 * u_build);
    }

    // light shafts fanning from the rose window
    vec2 q = p - u_disc.xy;
    float rq = length(q);
    vec2 dq2 = q / max(rq, 1e-4);
    float sh1 = fbm(dq2 * 3.4 + vec2(3.1 * u_seed, 0.02 * u_flow));
    float sh2 = fbm(dq2 * 8.0 - vec2(1.7 * u_seed, 0.03 * u_flow));
    float shafts = smoothstep(0.44, 0.78, sh1 * 0.62 + sh2 * 0.38);
    float smask = smoothstep(u_disc.z * 0.96, u_disc.z * 1.18, rq) * exp(-max(rq - u_disc.z, 0.0) * 2.15);
    float slit = (0.16 + 0.42 * pow(u_energy, 1.4) + 0.72 * u_drop) * (0.86 + 0.14 * u_bass) * (1.0 - 0.50 * u_build);
    col += mix(C_MID, C_HI, 0.55) * shafts * smask * slit * 1.30;
    col += mix(C_HI, C_HOT, 0.4) * smask * exp(-max(rq - u_disc.z, 0.0) * 2.6) * (0.03 + 0.08 * u_bass + 0.18 * u_impact);

    // dust in the air
    float lightNear = 0.30 + 0.70 * exp(-rq * 0.80);
    float moteDim = (0.28 + 0.42 * u_energy + 0.55 * u_drop) * (1.0 - 0.35 * u_build);
    vec3 dust = mix(C_HI, C_HOT, 0.35) * (motes(p, 2.3, 1.0) * 0.60 + motes(p, 5.6, 7.0) * 0.42) * lightNear * moteDim;
    col += dust * (0.50 + 1.7 * shafts);

    // votive candles on the altar steps, before the rose window
    for (int i = 0; i < 7; i++){
        float fi = float(i);
        float cx = -1.80 + 0.60 * fi;
        float sc = hash11(fi * 3.7 + floor(u_seed * 53.0) + 1.0);
        float flick = 0.76 + 0.16 * sin(u_time * (1.6 + 1.4 * sc) + sc * TAU) + 0.08 * sin(u_time * 6.3 + fi * 1.7);
        float zc = 6.75, kf = g_focal / zc;
        vec2 bp = vec2(cx, FLOOR_Y + 0.02) * kf;
        vec2 fp = vec2(cx, FLOOR_Y + 0.62 + 0.05 * sin(fi * 2.4 + sc * 5.0)) * kf;
        float hwC = 0.032 * kf;
        // wax stick, rim-lit by its own flame
        float stick = smoothstep(hwC, hwC * 0.45, abs(p.x - bp.x)) * smoothstep(bp.y, bp.y + 0.012, p.y) * smoothstep(fp.y, fp.y - 0.015, p.y);
        col = mix(col, mix(C_BG, mix(C_LOW, C_HI, 0.45), 0.55) * (0.35 + 0.65 * sat((p.y - bp.y) / max(fp.y - bp.y, 1e-3))) * (0.6 + 0.4 * u_energy), stick);
        vec2 dc = p - fp;
        float cr = 0.013 * kf;
        vec2 dcy = vec2(dc.x * 1.5, dc.y * 0.68);
        float corec = exp(-dot(dcy, dcy) / (cr * cr));
        float glowc = exp(-length(dc) / (cr * 4.8));
        col += (mix(C_HI, C_HOT, 0.55) * corec * 1.45 + mix(C_MID, C_HI, 0.55) * glowc * 0.24) * flick * (0.72 + 0.28 * u_energy);
        // its dancing flame mirrored on the wet floor
        if (surf == 1){
            vec2 fm = vec2(cx, 2.0 * FLOOR_Y - (FLOOR_Y + 0.62 + 0.05 * sin(fi * 2.4 + sc * 5.0))) * kf;
            vec2 dcm = p - fm;
            dcm.x += 0.006 * sin(u_time * 2.1 + fi + dcm.y * 35.0);
            float rf = exp(-dcm.x * dcm.x / (cr * cr * 1.3)) * exp(-abs(dcm.y) / (cr * 5.5));
            col += mix(C_HI, C_HOT, 0.45) * rf * 0.50 * flick * (0.6 + 0.4 * u_energy);
        }
    }

    // the ember: core, halo, and its broken reflection on the wet floor
    vec2 de = p - pe;
    float er = 0.018 * g_focal / g_ember.z;
    float core = exp(-dot(de, de) / (er * er));
    float halo = exp(-length(de) / (er * 5.0));
    col += (mix(C_HOT, vec3(1.0), 0.55) * core * 2.2 + mix(C_HI, C_HOT, 0.55) * halo * 0.36) * (0.72 + 0.28 * u_energy);
    if (surf == 1){
        vec2 pm = vec2(g_ember.x, 2.0 * FLOOR_Y - g_ember.y) * (g_focal / g_ember.z);
        vec2 dm = p - pm;
        dm.x += 0.009 * sin(u_time * 1.9 + dm.y * 40.0);
        float streak = exp(-dm.x * dm.x / (er * er * 1.6)) * exp(-abs(dm.y) / (er * 11.0));
        col += mix(C_HI, C_HOT, 0.5) * streak * 0.58;
    }

    return vec4(max(col, 0.0), vis);
}
