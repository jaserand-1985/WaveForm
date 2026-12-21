/* meta
{"title": "Astrolux", "family": "geometry", "roles": ["pick"], "energy": 2, "mood": [0.55, 0.48],
 "demo_palette": "static", "disc": [0.0, 0.14, 0.27], "rings": ["none"],
 "particles": 733184, "clock": [0.16, 0.34, 0.92], "ring_hold": 4.8, "soft_rise": 0.16,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 1.0},
 "post": {"bloom": 0.56, "threshold": 0.78, "vignette": 0.46, "ca": 0.20, "grain": 0.42,
          "punch": 0.22, "punch_impact": 0.28, "flash": 0.20}}
*/
// Astrolux -- A precision celestial armillary prism floating above an infinite obsidian mirror pool.
// Three nested 3D gyroscopic rings carry sculpted spectrum crystal prisms, jewel-toned braided
// melodic silk ribbons (393k particles reading clock-synced spectrum history), and a live 3D
// stereo waveform halo, blooming into a rotating geodesic astrolabe cathedral on drops.

#define PIX (2.0 / u_res.y)

const float REST    = 0.27;      // disc resting radius at lyrics-free baseline
const float FLOOR_Y = -0.74;     // obsidian mirror plane height in rest-scaled disc space (p.y ~ -0.60)
const float CAM_Z   = 4.7;       // camera distance from armillary centre
const float FOCAL   = 2.62;      // perspective focal length

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }

// Safe normalized scaling for lyrics-room repositioning/shrinking
float placed(){ return u_disc0 / REST; }
float discR(){ return u_disc.z / max(placed(), 1e-4); }

// Smooth musical envelopes (anti-flash: broad light only uses these slow signals)
float secEnergy(){ return smoothstep(0.0, 1.0, u_energy); }
float tension(){ return max(u_build, sq(u_impact)); }
float release(){ return u_drop * (1.0 - sq(u_impact)); }
float loudScale(){ return 0.58 + 0.42 * clamp(u_loud, 0.25, 1.45); }
float drum(){ return u_kick * (0.10 + 0.90 * u_big); }

// Explicit LOD helpers safe in both vertex & fragment stages
float tnoiseLod(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).r;
}
vec2 waveLod(float x){
    return textureLod(u_wave, vec2(clamp(x, 0.002, 0.998), 0.5), 0.0).rg;
}

// --------------------------------------------------------------------------- palette alchemy
// Derives an iridescent optical family purely from the cover's palette stops.
// Even near-monochrome covers unfold into luminous adjacent hues (warm covers stay warm-to-rose).
vec3 dye(vec3 c){
    return c / max(0.035, 0.78 * max(c.r, max(c.g, c.b)) + 0.50 * luma(c));
}
vec3 hueTurn(vec3 c, float a){
    const vec3 k = vec3(0.57735027);
    float ca = cos(a), sa = sin(a);
    return max(vec3(0.0), c * ca + cross(k, c) * sa + k * dot(k, c) * (1.0 - ca));
}
void opticalPalette(out vec3 pA, out vec3 pB, out vec3 pC, out vec3 pDeep){
    vec3 base = dye(C_MID);
    vec3 hi   = dye(C_HI);
    vec3 hot  = dye(C_HOT);
    float warm  = smoothstep(-0.04, 0.45, base.r - base.b);
    float apart = smoothstep(0.16, 0.65, length(base - hi));
    pA = dye(mix(base, base * base, 0.35));
    // Open monochrome palettes gently: aqua/violet on cool covers, rose/amber on warm ones
    vec3 shifted = hueTurn(base, mix(0.95, -0.62, warm));
    pB = dye(mix(shifted, hueTurn(hi, -0.26), apart));
    pC = dye(mix(mix(pB, hot, 0.65), vec3(1.0), 0.08));
    pDeep = dye(hueTurn(pA, mix(0.46, -0.34, warm)) + 0.16 * C_LOW);
}
vec3 prismIridesce(float t, vec3 pA, vec3 pB, vec3 pC){
    float s = fract(t);
    vec3 c1 = mix(pA, pB, smoothstep(0.0, 0.48, s));
    vec3 c2 = mix(pB, pC, smoothstep(0.32, 0.82, s));
    vec3 c3 = mix(c2, pA, smoothstep(0.76, 1.0, s));
    return s < 0.48 ? c1 : c3;
}

// --------------------------------------------------------------------------- seed structure
float braidK(){
    float s = floor(u_seed * 4.0);
    return 3.0 + min(s, 3.0);                // 3, 4, 5, or 6-fold harmonic braid
}
float bladeCount(){
    float s = floor(fract(u_seed * 3.71 + 0.13) * 3.0);
    return s < 1.0 ? 48.0 : (s < 2.0 ? 60.0 : 72.0);
}
void harmonicMode(out float lMode, out float mMode){
    float s = floor(fract(u_seed * 5.31 + 0.27) * 4.0);
    lMode = 3.0 + mod(s, 3.0);               // 3, 4, or 5
    mMode = 2.0 + floor(s * 0.5) * 2.0;      // 2 or 4
}

// Smooth cubic B-spline spectrum curve (0 = bass .. 1 = treble), mirrored smoothly at ends
const float N_CTL = 21.0;
float specCtl(float j){
    j = abs(j);
    if (j > N_CTL - 1.0) j = 2.0 * (N_CTL - 1.0) - j;
    float f = 0.045 + 0.78 * clamp(j / (N_CTL - 1.0), 0.0, 1.0);
    return specSoft(f, 0.0, 1.45 + u_soft);
}
float specCurve(float f){
    float u = clamp(f, 0.0, 1.0) * (N_CTL - 1.0);
    float i = floor(u), t = u - i, t2 = t * t, t3 = t2 * t;
    float s = ((1.0 - 3.0 * t + 3.0 * t2 - t3) * specCtl(i - 1.0)
             + (3.0 * t3 - 6.0 * t2 + 4.0) * specCtl(i)
             + (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) * specCtl(i + 1.0)
             + t3 * specCtl(i + 2.0)) / 6.0;
    return pow(sat((s - 0.14) / 0.86), 1.25);
}

// --------------------------------------------------------------------------- 3D armillary rig
mat3 rotX(float a){ float c = cos(a), s = sin(a); return mat3(1,0,0, 0,c,s, 0,-s,c); }
mat3 rotY(float a){ float c = cos(a), s = sin(a); return mat3(c,0,-s, 0,1,0, s,0,c); }
mat3 rotZ(float a){ float c = cos(a), s = sin(a); return mat3(c,s,0, -s,c,0, 0,0,1); }

// Ring 1: Equatorial Crystal Crown (opened toward viewer so prism monoliths shine as hero geometry)
mat3 armillaryM1(){
    float t = u_clock;
    float open = release(), build = tension();
    float tiltX = (0.78 + 0.14 * sin(0.11 * t + TAU * u_seed) + 0.08 * open) * (1.0 - 0.22 * build);
    float tiltY = 0.24 * sin(0.08 * t + 1.7 * u_seed);
    float spinZ = 0.20 * t + TAU * u_seed;
    return rotY(tiltY) * rotX(tiltX) * rotZ(spinZ);
}
// Ring 2: Counter-tilted Ecliptic Harmonic Loom
mat3 armillaryM2(){
    float t = u_clock;
    float open = release(), build = tension();
    float tiltX = (-0.86 + 0.16 * cos(0.09 * t + 3.1 * u_seed) - 0.10 * open) * (1.0 - 0.25 * build);
    float tiltY = 0.54 + 0.14 * sin(0.07 * t + 2.3 * u_seed);
    float spinZ = -0.16 * t + 2.1 * u_seed;
    return rotY(tiltY) * rotX(tiltX) * rotZ(spinZ);
}
// Ring 3: Outer Grand Meridian & Stereo Waveform Halo
mat3 armillaryM3(){
    float t = u_clock;
    float open = release(), build = tension();
    float tiltX = 0.28 + 0.10 * sin(0.06 * t + 4.2 * u_seed);
    float tiltY = (1.08 + 0.14 * cos(0.05 * t + 1.1 * u_seed) + 0.10 * open) * (1.0 - 0.18 * build);
    float spinZ = 0.08 * t - 1.3 * u_seed;
    return rotY(tiltY) * rotX(tiltX) * rotZ(spinZ);
}

// Camera ray & projection (shared identically between fragment & vertex stages)
void camBasis(out vec3 ro, out vec3 fwd, out vec3 right, out vec3 up){
    float t = u_clock;
    float e = secEnergy(), open = release();
    float yaw = 0.065 * sin(0.055 * t + TAU * u_seed);
    float pitch = 0.040 * cos(0.042 * t + 3.7 * u_seed) + 0.015 * open;
    float dist = CAM_Z - 0.14 * e - 0.24 * open + 0.26 * tension();
    ro = vec3(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch)) * dist;
    fwd = normalize(-ro);
    right = normalize(cross(fwd, vec3(0.0, 1.0, 0.0)));
    up = cross(right, fwd);
}

// World-space point -> rest-scaled disc-relative 2D screen coords + camera depth
bool proj3D(vec3 wp, vec3 ro, vec3 fwd, vec3 right, vec3 up, out vec2 q, out float zCam){
    vec3 v = wp - ro;
    zCam = dot(v, fwd);
    if (zCam < 0.35) { q = vec2(0.0); return false; }
    float s = FOCAL / zCam;
    q = vec2(dot(v, right), dot(v, up)) * s;
    return true;
}

// Main drop shockwave normalized progress [0..1], or -1 if inactive
float dropWaveProgress(out float wGain, out float wSize){
    vec4 h = u_hits[0];
    wGain = h.y;
    wSize = max(0.25, h.w);
    if (wGain <= 0.001) return -1.0;
    float dur = mix(1.35, 3.85, clamp(h.z + 0.35, 0.0, 1.0)) * wSize;
    float a = h.x / max(dur, 0.25);
    return (a >= 0.0 && a < 1.0) ? a : -1.0;
}

// Shared ring radii (world units sized to float gracefully above the mirror pool)
float ring1R(){ return 0.50 + 0.025 * secEnergy() + 0.040 * release() - 0.060 * tension(); }
float ring2R(){ return 0.63 + 0.032 * secEnergy() + 0.052 * release() - 0.075 * tension(); }
float ring3R(){ return 0.74 + 0.025 * secEnergy() + 0.042 * release() - 0.080 * tension(); }

// ============================================================================ VERTEX PARTICLES
#ifdef WF_VERTEX

// Total = 733,184 particles across 5 cohesive optical pools:
//  A: 393,216 = 128 x 3,072  Jewel-toned braided 3D harmonic silk ribbons (clock-synced spectrum)
//  B: 184,320 = 144 x 1,280  Crystal prism dispersion corona & blade-tip sparks
//  C:  98,304 =  64 x 1,536  Geodesic astrolabe cathedral lattice (latitude + longitude arcs)
//  D:  36,864                Expanding 3D chromatic drop shockwave comet-ring
//  E:  20,480                8,192 foreground dust + 12,288 mirrored obsidian pool reflections
const int POOL_A = 393216;
const int POOL_B = POOL_A + 184320;
const int POOL_C = POOL_B + 98304;
const int POOL_D = POOL_C + 36864;
const int DUST_N = 8192;

// Pool A: Jewel-toned braided 3D harmonic silk ribbons around Ring 1 & Ring 2
void poolSilk(int id, mat3 M1, mat3 M2, vec3 pA, vec3 pB, vec3 pC, vec3 pDeep,
              out vec3 wp, out float size, out vec3 col){
    const int PER_STRAND = 3072;
    int sID = id / PER_STRAND;
    int pID = id - sID * PER_STRAND;
    float fs = float(sID);
    float side = fs < 64.0 ? 0.0 : 1.0;          // 0 = Ring 1 loom, 1 = Ring 2 loom
    float localS = side < 0.5 ? fs : fs - 64.0;
    float lane = (localS + 0.5) / 64.0;
    vec3 hs = hash23(vec2(fs, 17.0));
    vec3 hp = hash23(vec2(float(pID), fs * 1.3 + 5.0));

    float e = secEnergy(), open = release(), build = tension();
    float K = braidK();
    float speed = (side < 0.5 ? 0.32 : -0.25) * (1.0 + 0.14 * hs.x);
    float u = (float(pID) + 0.30 * (hp.x - 0.5)) / float(PER_STRAND);
    float theta = u * TAU + speed * u_clock + TAU * hs.y;

    float band = 0.06 + 0.80 * abs(2.0 * lane - 1.0);
    float pathPos = fract(u + 0.5 * side + 0.11 * u_clock);
    float ageSec = clock_age(pathPos * 1.35);
    float ageNorm = clamp(ageSec / 4.267, 0.0, 0.996);
    float note = specSoft(band, ageNorm, 1.9 + u_soft);
    float old  = specSoft(band, min(0.996, ageNorm + 0.042), 2.8);
    float spark = smoothstep(0.025, 0.28, note - old);
    float amp = smoothstep(0.14, 0.92, note);

    float baseR = side < 0.5 ? ring1R() : ring2R();
    float twistAng = K * theta + (lane - 0.5) * TAU + (side < 0.5 ? 0.52 : -0.44) * u_clock;
    float ribbonW = (0.036 + 0.048 * e + 0.072 * open) * (1.0 - 0.55 * build);
    float waveMod = 0.38 + 0.62 * amp;
    float r = baseR + ribbonW * (0.48 * cos(twistAng) + 0.52 * sin(twistAng * 0.5 + 0.8 * lane) * waveMod);
    float z = ribbonW * (0.68 * sin(twistAng) * waveMod + 0.22 * (lane - 0.5));
    z += 0.015 * sin(theta * (K - 1.0) - 0.42 * u_clock) * (0.4 + 0.6 * amp);

    vec3 localP = vec3(cos(theta) * r, sin(theta) * r, z);
    localP += (hp - 0.5) * vec3(0.0020, 0.0020, 0.0034) * (0.5 + 0.7 * hs.z);
    wp = (side < 0.5 ? M1 : M2) * localP;

    // Distinct jewel-toned contrast between the two counter-rotating looms (never washes to white!)
    vec3 loomMain = side < 0.5 ? mix(pDeep, pA, lane) : mix(pB, pC, lane);
    float grad = fract(theta / TAU + 0.30 * lane + 0.05 * u_clock);
    vec3 tintCol = mix(loomMain, prismIridesce(grad + 0.45 * side, pA, pB, pC), 0.38);
    float pulseWave = sq(sq(0.5 + 0.5 * cos(theta * 2.0 - 1.1 * u_clock * (side < 0.5 ? 1.0 : -1.0) + lane * 4.0)));
    float glint = pow(max(hp.z, 0.0), 34.0);
    tintCol = mix(tintCol, vec3(1.0), 0.07 * spark + 0.05 * pulseWave + 0.26 * glint);

    // Carefully calibrated HDR weight so overlapping ribbons stay saturated & translucent on drops
    float bright = (0.018 + 0.025 * e + 0.036 * open) * (0.40 + 0.90 * amp + 1.35 * spark + 0.72 * pulseWave);
    bright *= (0.45 + 0.55 * sq(sin(PI * pathPos))) * (1.0 - 0.60 * build);
    bright *= 0.66 + 0.34 * hs.z;
    bright *= 1.0 + 0.45 * drum() * pulseWave * sq(amp);

    col = tintCol * bright * loudScale();
    size = 0.00138 + 0.00072 * pulseWave + 0.0015 * glint + 0.00045 * amp;
}

// Pool B: Crystal prism dispersion corona & blade-tip sparks streaming off Ring 1
void poolCorona(int id, mat3 M1, vec3 pA, vec3 pB, vec3 pC, out vec3 wp, out float size, out vec3 col){
    int lid = id - POOL_A;
    const int PER = 1280;
    int sID = lid / PER;
    int pID = lid - sID * PER;
    vec3 hs = hash23(vec2(float(sID), 41.0));
    vec3 hp = hash23(vec2(float(pID), float(sID) * 2.1 + 9.0));

    float e = secEnergy(), open = release(), build = tension();
    float nB = bladeCount();
    float bIdx = mod(float(sID), nB);
    float mirrorF = abs(bIdx / nB * 2.0 - 1.0);
    float band = 0.05 + 0.80 * mirrorF;

    float speed = 0.72 + 0.52 * hs.x;
    float t = fract(float(pID) / float(PER) + speed * u_clock * 0.42 + hs.y);
    float ageSec = clock_age(t / speed * 1.15);
    float ageNorm = clamp(ageSec / 4.267, 0.0, 0.996);
    float sig = specSoft(band, ageNorm, 1.65 + u_soft);
    float prevSig = specSoft(band, min(0.996, ageNorm + 0.045), 2.8);
    float attack = smoothstep(0.025, 0.28, sig - prevSig);
    float level = pow(sat((sig - 0.14) / 0.86), 1.3);

    float theta0 = (bIdx + 0.5) / nB * TAU;
    float swirl = theta0 + t * (0.30 + 0.36 * open) * (mod(float(sID), 2.0) < 0.5 ? 1.0 : -1.0)
                + 0.06 * sin(t * 7.0 + hs.z * TAU);
    float bladeH = (0.05 + (0.16 + 0.12 * e + 0.14 * open) * level * loudScale()) * (1.0 - 0.50 * build);
    float r = ring1R() + 0.015 + bladeH + (0.24 + 0.50 * hs.z + 0.28 * open) * sq(t);
    float z = (hp.y - 0.5) * (0.035 + 0.38 * t) * (0.5 + 0.5 * hs.x);

    wp = M1 * vec3(cos(swirl) * r, sin(swirl) * r, z);

    float hueShift = mirrorF * 0.72 + t * 0.55 + (hp.z - 0.5) * 0.18;
    vec3 tintCol = prismIridesce(hueShift, pA, pB, pC);
    float hot = pow(max(hp.z, 0.0), 14.0);
    tintCol = mix(tintCol, vec3(1.0), 0.18 * attack + 0.58 * hot);

    float fade = smoothstep(0.0, 0.045, t) * sq(1.0 - t);
    float bright = (0.038 + 0.12 * level + 0.36 * attack) * (0.18 + 0.95 * hot) * fade;
    bright *= (0.55 + 0.45 * e + 0.65 * open) * (1.0 - 0.55 * build);

    col = tintCol * bright * loudScale();
    size = 0.0012 + 0.0019 * hot + 0.00045 * (1.0 - t);
}

// Pool C: Geodesic astrolabe cathedral lattice (crisp latitude + longitude arcs blossoming on drops)
void poolCathedral(int id, mat3 M2, vec3 pA, vec3 pB, vec3 pC, out vec3 wp, out float size, out vec3 col){
    int lid = id - POOL_B;
    const int CURVES = 64;
    const int PER = 1536;
    int cID = lid / PER;
    int pID = lid - cID * PER;
    float isLon = cID >= 32 ? 1.0 : 0.0;
    float localC = isLon > 0.5 ? float(cID - 32) : float(cID);
    float fc = (localC + 0.5) / 32.0;
    float fp = float(pID) / float(PER);
    vec3 hp = hash23(vec2(float(pID), float(cID) * 1.7 + 31.0));

    float e = secEnergy(), open = release(), build = tension();
    float lMode, mMode;
    harmonicMode(lMode, mMode);

    float phi, lat;
    if (isLon < 0.5) {
        // Sweeping latitude harmonic rings
        phi = fp * TAU + 0.12 * u_clock;
        float latBase = (fc - 0.5) * PI * 0.86;
        lat = latBase + 0.09 * sin(mMode * phi - 0.25 * u_clock) * (0.35 + 0.65 * open);
    } else {
        // Crisp meridian longitude ribs
        phi = fc * TAU - 0.08 * u_clock;
        lat = (fp - 0.5) * PI * 0.94;
        phi += 0.11 * sin(lMode * lat + 0.22 * u_clock) * (0.30 + 0.70 * open);
    }

    float nodal = sin(mMode * phi + 0.30 * u_clock) * cos(lMode * lat);
    float band = 0.06 + 0.80 * abs(sin(lat));
    float amp = specSoft(band, 0.0, 2.3 + u_soft);
    float shellR = 0.76 + 0.11 * open + 0.06 * e + (0.055 + 0.095 * open) * nodal * (0.4 + 0.6 * amp);
    shellR *= 1.0 - 0.20 * build;

    vec3 sp = vec3(cos(lat) * cos(phi), sin(lat), cos(lat) * sin(phi)) * shellR;
    wp = M2 * sp + (hp - 0.5) * 0.0028;

    float veil = smoothstep(0.10, 0.85, e * 0.52 + open * 0.95);
    float nodeGlow = sq(0.5 + 0.5 * cos(mMode * phi + lMode * lat - 0.45 * u_clock));
    vec3 tintCol = isLon < 0.5
        ? mix(pA, pB, fc)
        : mix(pB, pC, 0.5 + 0.5 * sin(fc * TAU));
    float glint = pow(max(hp.z, 0.0), 30.0);
    tintCol = mix(tintCol, vec3(1.0), 0.10 * nodeGlow + 0.42 * glint);

    float bright = (0.011 + 0.048 * veil) * (0.28 + 0.92 * nodeGlow + 0.48 * amp) * (0.65 + 1.6 * glint);
    bright *= 1.0 - 0.72 * build;

    col = tintCol * bright * loudScale();
    size = 0.00118 + 0.00135 * glint + 0.0004 * open;
}

// Pool D: Expanding 3D chromatic drop shockwave comet-ring
void poolShockwave(int id, mat3 M1, vec3 pA, vec3 pB, vec3 pC, out vec3 wp, out float size, out vec3 col){
    float wGain, wSize;
    float a = dropWaveProgress(wGain, wSize);
    if (a < 0.0) { wp = vec3(0.0); size = 0.0; col = vec3(0.0); return; }

    int lid = id - POOL_C;
    vec3 h1 = hash23(vec2(float(lid), 193.0));
    vec3 h2 = hash23(vec2(float(lid), 257.0));

    float ease = 1.0 - pow(max(1.0 - a, 0.0), 2.35);
    float theta = h1.x * TAU + 0.24 * ease + 0.018 * sin(18.0 * h1.x + TAU * u_seed);
    float spread = (h1.y - 0.5) * (0.030 + 0.20 * ease) * (0.35 + h2.z);
    float r = ring1R() + 0.04 + 2.35 * wSize * ease + spread;
    float z = (h2.y - 0.5) * (0.025 + 0.24 * ease) * (1.0 - 0.4 * ease);

    wp = M1 * vec3(cos(theta) * r, sin(theta) * r, z);

    float hot = pow(max(h2.x, 0.0), 7.0);
    vec3 tintCol = mix(prismIridesce(h1.x + 0.35 * ease, pA, pB, pC), pC, 0.28 + 0.42 * hot);
    float env = smoothstep(0.0, 0.04, a) * sq(1.0 - a);
    col = tintCol * wGain * (0.14 + 1.35 * hot) * env * (0.75 + 0.55 * h1.z);
    size = 0.0016 + 0.0028 * hot;
}

// Pool E: Foreground observatory dust & mirrored obsidian pool particle reflections
void poolDustAndMirror(int id, mat3 M1, mat3 M2, vec3 pA, vec3 pB, vec3 pC,
                       out vec3 wp, out float size, out vec3 col, out bool isMirror){
    int lid = id - POOL_D;
    if (lid < DUST_N) {
        isMirror = false;
        vec3 h1 = hash23(vec2(float(lid), 311.0));
        vec3 h2 = hash23(vec2(float(lid), 389.0));
        float e = secEnergy(), open = release();
        float x = (h1.x - 0.5) * 3.8 + 0.14 * sin(0.09 * u_clock + h2.x * TAU);
        float y = (h1.y - 0.38) * 2.05 + 0.09 * cos(0.07 * u_clock + h2.y * TAU);
        float z = mix(-1.4, 1.35, h1.z);
        wp = vec3(x, y, z);

        float tw = 0.5 + 0.5 * sin(u_time * (0.7 + 2.4 * h2.x) + h2.z * TAU);
        float rare = pow(max(h2.z, 0.0), 4.0);
        vec3 tintCol = mix(prismIridesce(h1.x + h1.y, pA, pB, pC), vec3(1.0), 0.32 * rare);
        float safe = smoothstep(-1.15, -0.45, x) + smoothstep(-0.55, -0.15, y);
        float fadeFloor = smoothstep(FLOOR_Y - 0.02, FLOOR_Y + 0.12, y);
        col = tintCol * (0.045 + 0.18 * rare) * (0.45 + 0.55 * tw)
            * (0.45 + 0.55 * e + 0.45 * open) * sat(safe) * fadeFloor;
        size = 0.0012 + 0.0024 * rare;
    } else {
        // Mirrored specular shimmer of Ring 1 & Ring 2 across the obsidian water surface
        isMirror = true;
        int mid = lid - DUST_N;
        float side = mid < 6144 ? 0.0 : 1.0;
        float fm = float(mid);
        vec3 hm = hash23(vec2(fm, 503.0));
        float theta = (mod(fm, 6144.0) / 6144.0) * TAU + (side < 0.5 ? 0.24 : -0.20) * u_clock;
        float r = side < 0.5 ? ring1R() : ring2R();
        float band = 0.06 + 0.78 * abs(sin(theta * 2.0));
        float amp = specSoft(band, 0.0, 2.2 + u_soft);
        vec3 src = (side < 0.5 ? M1 : M2) * vec3(cos(theta) * r, sin(theta) * r, 0.0);
        float drop = src.y - FLOOR_Y;
        if (drop < 0.04) { wp = vec3(0.0); size = 0.0; col = vec3(0.0); return; }
        float ripple = (0.022 + 0.025 * hm.x) * sin(src.x * 14.0 - u_clock * 1.3 + drop * 8.0) * (0.45 + 0.55 * release());
        wp = vec3(src.x + ripple, FLOOR_Y - drop * 0.26, src.z);

        vec3 tintCol = side < 0.5 ? mix(pA, pB, 0.4 + 0.4 * sin(theta)) : mix(pB, pC, 0.5 + 0.4 * cos(theta));
        float atten = exp(-drop * 1.25) * (0.35 + 0.65 * amp);
        float e = secEnergy(), open = release();
        col = tintCol * atten * (0.048 + 0.072 * e + 0.088 * open) * (0.65 + 0.65 * hm.y);
        float titleCalm = mix(0.24, 1.0, sat(smoothstep(-1.25, -0.35, wp.x) + smoothstep(-0.96, -0.78, wp.y)));
        col *= titleCalm;
        size = 0.0020 + 0.0028 * hm.z;
    }
}

void particle(int id, out vec2 p, out float radius, out vec3 light){
    vec3 pA, pB, pC, pDeep;
    opticalPalette(pA, pB, pC, pDeep);
    mat3 M1 = armillaryM1();
    mat3 M2 = armillaryM2();

    vec3 wp;
    float width;
    vec3 col;
    bool isMirror = false;

    if      (id < POOL_A) poolSilk(id, M1, M2, pA, pB, pC, pDeep, wp, width, col);
    else if (id < POOL_B) poolCorona(id, M1, pA, pB, pC, wp, width, col);
    else if (id < POOL_C) poolCathedral(id, M2, pA, pB, pC, wp, width, col);
    else if (id < POOL_D) poolShockwave(id, M1, pA, pB, pC, wp, width, col);
    else                  poolDustAndMirror(id, M1, M2, pA, pB, pC, wp, width, col, isMirror);

    if (width <= 0.0 || dot(col, vec3(1.0)) <= 1e-6) {
        p = vec2(0.0); radius = 0.0; light = vec3(0.0); return;
    }

    vec3 ro, fwd, right, up;
    camBasis(ro, fwd, right, up);
    vec2 q;
    float zCam;
    if (!proj3D(wp, ro, fwd, right, up, q, zCam)) {
        p = vec2(0.0); radius = 0.0; light = vec3(0.0); return;
    }

    // Strict album cover disc protection & clean float above obsidian waterline
    float R = discR();
    float dEdge = length(q) - R;
    float discMask = isMirror
        ? smoothstep(FLOOR_Y + 0.01, FLOOR_Y - 0.05, q.y)
        : smoothstep(0.008, 0.055, dEdge) * (id >= POOL_C && id < POOL_D ? 1.0 : smoothstep(FLOOR_Y - 0.02, FLOOR_Y + 0.09, q.y));

    if (!isMirror && wp.z < 0.0) {
        discMask *= smoothstep(0.025, 0.11, dEdge);
    }

    float focusErr = abs(zCam - CAM_Z);
    float bokeh = (id < POOL_A ? 0.0038 : 0.0062) * focusErr * focusErr;
    float effW = sqrt(width * width + bokeh * bokeh);
    float scale = placed();
    float energyKeep = (width * width) / max(effW * effW, 1e-9);

    vec2 screenP = u_disc.xy + scale * q;
    float asp = u_res.x / max(u_res.y, 1.0);
    float edgeFade = smoothstep(asp + 0.08, asp - 0.18, abs(screenP.x))
                   * smoothstep(1.08, 0.84, abs(screenP.y));

    p = screenP;
    radius = (discMask > 0.0 && edgeFade > 0.0) ? (scale * effW * (FOCAL / zCam)) : 0.0;
    light = col * discMask * energyKeep * edgeFade;
}

#else
// ============================================================================ FRAGMENT STAGE

bool intersectPlane(vec3 ro, vec3 rd, mat3 M, out vec3 localHit, out float tHit){
    vec3 n = M[2];
    float denom = dot(rd, n);
    if (abs(denom) < 1e-4) { localHit = vec3(0.0); tHit = -1.0; return false; }
    tHit = dot(-ro, n) / denom;
    if (tHit <= 0.1) { localHit = vec3(0.0); return false; }
    vec3 worldHit = ro + rd * tHit;
    localHit = transpose(M) * worldHit;
    return true;
}

// Sculpted machined optical ring track with dual chamfer rails & engraved vernier ticks
vec3 renderMachinedRing(vec3 lp, float r0, float halfW, float tickN, vec3 pA, vec3 pB, vec3 pC,
                        float depthShade, float px){
    float r = length(lp.xy);
    float d = r - r0;
    if (abs(d) > halfW * 4.5 + 0.03) return vec3(0.0);
    float th = atan(lp.y, lp.x);
    float band = 0.05 + 0.82 * abs(sin(th));
    float lv = specCurve(band);

    float railA = bell((abs(d) - halfW) / (0.0020 + 0.45 * px));
    float core  = smoothstep(halfW + px, halfW - 0.5 * px, abs(d));
    float groove = bell(d / (0.0014 + 0.35 * px));

    float tc = abs(fract(th / TAU * tickN + 0.5) - 0.5) * (TAU * r / tickN);
    float tick = smoothstep(0.0018 + px, 0.0005, tc) * smoothstep(halfW * 0.88, halfW * 0.25, abs(d));

    vec3 tintCol = prismIridesce(th / TAU + 0.04 * u_clock, pA, pB, pC);
    float gloss = 0.48 + 0.52 * sq(sin(th * 2.0 + 0.35 * u_clock));
    float e = secEnergy(), open = release();

    vec3 c = tintCol * (0.065 * core * gloss + (0.30 + 0.42 * e + 0.30 * open) * railA * gloss);
    c += mix(tintCol, pC, 0.45) * (0.16 + 0.56 * lv) * tick;
    c += mix(tintCol, vec3(1.0), 0.32) * groove * (0.18 + 0.40 * lv) * (0.6 + 0.4 * gloss);
    c += tintCol * exp(-abs(d) / 0.018) * (0.038 + 0.055 * e + 0.065 * open);
    return c * depthShade * loudScale();
}

// A crown blade's level: its own band's level now, read as the Default looks read their bars (emblem.glsl): nothing
// blurred across bands or over time but what a calm song's u_soft gives every look, at a fixed scale, so each beat and
// each sung note stands up on its own. The blades followed the song's loudness before: the spectrum smoothed over 21
// points and blurred over time (specCurve), their height times the section's energy and loudness (the owner,
// 2026-12-20: "not expressive enough. It has a hard time capturing the beats and vocals. It seems to want to follow the
// energy/loudness of the song instead. I think it should behave more like the circle bars on the default
// visualizations"). Only the blades changed: the sparks off their tips still read the smoothed level.
// Then, on drafts of One More Day (the owner, 2026-12-21): "still not expressive enough in quiet parts. they are also too
// muted in parts before drops. the 'floor' needs to be higher"; and after a draft with a higher foot (0.09) and 1.6
// times the gain in calm parts, the floor meant while music plays: "make it 1.2x", "my main concern was only really the
// pre drop retractions", "silent should be like 0.01"; and after a draft of that, "do 1.4", and of the ceiling (0.35
// then) "make it 0.45". So a blade whose band is silent is a sliver (CROWN_FOOT; the Default looks' bars stand 0.012),
// one at full level stands 0.45 (CROWN_TOP) in a drop and in a calm part alike, the gain is 1.4 times as much where the
// song is calm (no drums: u_energy under 0.15, gone by 0.75, and none in a drop, which has CROWN_DROP), and a build no
// longer squeezes the blades (they shrank to 0.52 of their height as a drop built). Measured on that song against
// 0.1.0.72: calm parts moving 79% more from frame to frame, builds 90%, grooves 48% and drops 30% more; every part
// taller (builds 43%, calm parts 18%, drops 8%), the tallest blades 15% taller.
const float CROWN_FOOT = 0.01;   // a blade's height when its band is silent, in the crown ring's units (radius 0.5)
const float CROWN_TOP  = 0.45;   // and at full level in a drop: the ceiling (a calm part's too, while CROWN_CALM is 0.40)
const float CROWN_GAIN = (CROWN_TOP - CROWN_FOOT) / 1.4;   // what full level adds outside a drop (0.314)
const float CROWN_DROP = 0.4 * CROWN_GAIN;   // and in a drop 0.4 of that more, as the Default looks' bars grow by 0.10 of 0.25
const float CROWN_CALM = 0.40;   // the gain 1.4 times as much where the song is calm
float crownLevel(float band){ return pow(spec(band), 1.25); }
float crownWas(float band){ return pow(max(specAt(band, 0.014), 0.8 * specAt(band, 0.034)), 1.25); }   // a moment ago

// Ring 1 Crystal Prism Crown: hero faceted diamond-monolith blades standing around the equatorial ring
vec3 renderCrystalCrown(vec3 lp, float r0, vec3 pA, vec3 pB, vec3 pC, float depthShade, float px){
    float r = length(lp.xy);
    float h = r - r0;
    if (h < -0.025 || h > CROWN_TOP * 1.08 + 0.06) return vec3(0.0);  // the tallest blade (CROWN_TOP x 1.08) and its glint

    float open = release();
    float calm = (1.0 - smoothstep(0.15, 0.75, u_energy)) * (1.0 - open);
    float gain = CROWN_GAIN * (1.0 + CROWN_CALM * calm) + CROWN_DROP * open;
    float nB = bladeCount();
    float th = atan(lp.y, lp.x);
    float unit = TAU / nB;
    float sIdx = floor(th / unit + 0.5);
    vec3 acc = vec3(0.0);

    for (int j = -1; j <= 1; j++) {
        float k = sIdx + float(j);
        float a = k * unit;
        float mirrorF = abs(fract(k / nB + 0.5) * 2.0 - 1.0);
        float band = 0.05 + 0.80 * mirrorF;
        float lv = crownLevel(band);
        float attack = smoothstep(0.02, 0.24, lv - crownWas(band));                 // rising past where it just stood: a hit

        float cadence = 0.80 + 0.28 * (mod(abs(k), 2.0) < 0.5 ? 1.0 : 0.0);
        float bladeH = (CROWN_FOOT + gain * lv) * cadence;

        vec2 rel = vec2(lp.x * sin(a) - lp.y * cos(a), lp.x * cos(a) + lp.y * sin(a));
        float x = rel.x;
        float y = rel.y - r0;
        if (y < -0.01 || y > bladeH + 0.06) continue;

        float t = clamp(y / max(bladeH, 1e-4), 0.0, 1.0);
        float halfW = unit * r0 * (0.31 * (1.0 - 0.52 * t) + 0.06 * (1.0 - t));
        float tipCut = smoothstep(bladeH + px, bladeH - 0.016, y);
        float baseCut = smoothstep(-0.004 - px, 0.006, y);
        float body = smoothstep(halfW + px, halfW - 0.5 * px, abs(x)) * tipCut * baseCut;

        // Crisp two-tone crystal facet shading + prismatic bevel edges + sharp center ridge
        float facetSign = x >= 0.0 ? 1.0 : -1.0;
        float facetLit = mix(0.42, 1.05, sat(0.5 + 0.52 * facetSign * sin(a + 0.55 * u_clock)));
        float edgeBevel = bell((abs(x) - halfW * 0.80) / (0.0014 + 0.45 * px)) * tipCut * baseCut;
        float ridge = bell(x / (0.0012 + 0.42 * px)) * tipCut * baseCut;
        float apex = bell(length(vec2(x, y - bladeH)) / (0.0048 + 0.45 * px));

        float hueP = mirrorF * 0.78 + 0.26 * t + 0.04 * u_clock;
        vec3 colCore  = prismIridesce(hueP, pA, pB, pC);
        vec3 colEdgeL = prismIridesce(hueP - 0.11, pA, pB, pC);
        vec3 colEdgeR = prismIridesce(hueP + 0.11, pA, pB, pC);
        vec3 dispEdge = x < 0.0 ? colEdgeL : colEdgeR;

        float sheen = 0.26 + 0.90 * t * t + 0.55 * attack;
        vec3 bc = colCore * body * facetLit * sheen * (0.48 + 0.92 * lv);
        bc += dispEdge * edgeBevel * (0.48 + 0.88 * lv);
        bc += mix(colCore, vec3(1.0), 0.40) * ridge * (0.36 + 0.78 * t * lv);
        // Hot diamond apex glint (only tiny crystal tips tap drum impulse)
        bc += mix(colCore, vec3(1.0), 0.68) * apex * (0.78 + 2.1 * lv + 1.55 * attack + 0.80 * drum() * lv);
        bc += colCore * bell(y / 0.010) * exp(-sq(x / max(halfW * 1.5, 1e-4))) * (0.24 + 0.48 * lv);
        acc += bc;
    }
    return acc * depthShade;
}

// Ring 3 Live 3D Stereo Waveform Halo (smooth liquid-glass calligraphy)
vec3 renderWaveformHalo(vec3 lp, float r0, vec3 pA, vec3 pB, vec3 pC, float depthShade, float px){
    float r = length(lp.xy);
    float d = r - r0;
    if (abs(d) > 0.22) return vec3(0.0);
    float th = atan(lp.y, lp.x);
    float u = fract(th / TAU + 0.5);
    float wCoord = abs(u * 2.0 - 1.0);
    vec2 w = waveLod(0.04 + 0.92 * wCoord);
    float e = secEnergy(), open = release();
    float ampScale = (0.040 + 0.036 * e + 0.046 * open) * (1.0 - 0.55 * tension()) * loudScale();

    float dL = d - w.x * ampScale;
    float dR = d - w.y * ampScale;
    float coreW = 0.0029 + 0.55 * px;
    float lCore = bell(dL / coreW);
    float rCore = bell(dR / coreW);
    float lHalo = exp(-abs(dL) / 0.016) * 0.16;
    float rHalo = exp(-abs(dR) / 0.016) * 0.16;

    float mono = bell((dL - dR) / 0.007);
    vec3 c = pA * (lCore * 1.05 + lHalo) + pB * (rCore * 1.05 + rHalo);
    c += mix(pC, vec3(1.0), 0.32) * (lCore * rCore) * mono * 0.65;
    return c * depthShade * (0.68 + 0.52 * e + 0.42 * open);
}

// Expanding 3D chromatic caustic shockwave on Ring 1 plane during main drops
vec3 renderDropWave(vec3 lp, vec3 pA, vec3 pB, vec3 pC, float depthShade){
    float wGain, wSize;
    float a = dropWaveProgress(wGain, wSize);
    if (a < 0.0) return vec3(0.0);

    float ease = 1.0 - pow(max(1.0 - a, 0.0), 2.35);
    float rWave = ring1R() + 0.04 + 2.35 * wSize * ease;
    float d = length(lp.xy) - rWave;
    float thick = 0.022 + 0.068 * ease;

    float gR = bell((d - 0.012 * (0.4 + ease)) / thick);
    float gG = bell(d / thick);
    float gB = bell((d + 0.012 * (0.4 + ease)) / thick);
    float env = smoothstep(0.0, 0.04, a) * sq(1.0 - a) * wGain;
    return (gR * pC + gG * pB + gB * pA) * env * 0.72 * depthShade;
}

// Precision metallic-glass bezel hugging the album cover + 360-degree song progress alidade
vec3 renderBezel(vec2 q, float R, vec3 pA, vec3 pB, vec3 pC, float px){
    float r = length(q);
    float h = r - R;
    if (h < -0.01 || h > 0.14) return vec3(0.0);
    float th = atan(q.x, q.y);
    float th01 = fract(th / TAU);
    float prog = progress();
    float e = secEnergy(), open = release();

    float rim0 = bell(h / (0.0028 + 0.45 * px));
    float rim1 = bell((h - 0.016) / (0.0018 + 0.42 * px));
    float rim2 = bell((h - 0.034) / (0.0016 + 0.40 * px));
    float grooveShade = smoothstep(0.004, 0.010, h) * smoothstep(0.034, 0.024, h);

    const float NT = 72.0;
    float tk = floor(th01 * NT + 0.5);
    float tc = abs(fract(th01 * NT + 0.5) - 0.5) * (TAU * r / NT);
    float fBand = 0.06 + 0.80 * abs(fract(tk / NT + 0.5) * 2.0 - 1.0);
    float lv = specCurve(fBand);
    float tickMask = smoothstep(0.0016 + px, 0.0005, tc) * smoothstep(0.016, 0.019, h) * smoothstep(0.033, 0.029, h);

    vec3 tintCol = prismIridesce(th01 + 0.03 * u_clock, pA, pB, pC);
    float sheen = 0.45 + 0.55 * sq(sin(th * 2.0 - 0.25 * u_clock));

    vec3 c = tintCol * rim0 * (0.95 + 0.52 * e + 0.85 * drum()) * sheen;
    c += mix(tintCol, vec3(0.95), 0.25) * rim1 * (0.40 + 0.24 * sheen);
    c += tintCol * rim2 * (0.28 + 0.22 * sheen);
    c += tintCol * tickMask * (0.14 + 0.58 * lv);
    c += mix(C_BG, tintCol, 0.15) * grooveShade * 0.025;

    // Song progress alidade: crescent-diamond jewel orbiting once per song clockwise from top
    float swept = smoothstep(px, -px, (th01 - prog) * TAU * R);
    float trailAng = mod(prog * TAU - th, TAU);
    float trail = bell((h - 0.024) / 0.0030) * exp(-trailAng * 6.5) * smoothstep(0.0, 0.025, trailAng);
    c += mix(pA, pC, 0.55) * bell((h - 0.024) / (0.0016 + 0.35 * px)) * (0.06 + 0.48 * swept);
    c += pC * trail * 0.90;

    float pa = prog * TAU;
    vec2 jewelPos = vec2(sin(pa), cos(pa)) * (R + 0.024);
    vec2 dJ = q - jewelPos;
    float jDist = length(dJ);
    vec2 radDir = vec2(sin(pa), cos(pa));
    vec2 tanDir = vec2(cos(pa), -sin(pa));
    float diamond = bell(abs(dot(dJ, radDir)) / 0.011 + abs(dot(dJ, tanDir)) / 0.0055);
    c += mix(pC, vec3(1.0), 0.72) * (2.6 * bell(jDist / (0.0065 + 0.35 * px)) + 0.85 * diamond);
    c += pB * glow(jDist, 0.022) * (0.34 + 0.18 * open);

    return c;
}

vec3 evalArmillary(vec2 q, float R, vec3 ro, vec3 fwd, vec3 right, vec3 up,
                   mat3 M1, mat3 M2, mat3 M3, vec3 pA, vec3 pB, vec3 pC, float px, bool isRefl){
    vec3 rd = normalize(fwd * FOCAL + right * q.x + up * q.y);
    vec3 col = vec3(0.0);
    float rDist = length(q);

    float frontDisc = smoothstep(0.004, 0.032, rDist - R);
    float backDisc  = smoothstep(0.015, 0.065, rDist - R);
    float camDist = length(ro);

    vec3 lp;
    float tHit;

    // 1. Ring 3 (Outer Grand Meridian + Live 3D Stereo Waveform Halo)
    if (intersectPlane(ro, rd, M3, lp, tHit)) {
        bool inFront = tHit < camDist;
        float depth = inFront ? 1.0 : 0.56;
        float occ = isRefl ? 1.0 : (inFront ? frontDisc : backDisc);
        col += renderMachinedRing(lp, ring3R(), 0.009, 96.0, pA, pB, pC, depth * 0.72, px) * occ;
        col += renderWaveformHalo(lp, ring3R(), pA, pB, pC, depth, px) * occ;
    }

    // 2. Ring 2 (Ecliptic Harmonic Loom)
    if (intersectPlane(ro, rd, M2, lp, tHit)) {
        bool inFront = tHit < camDist;
        float depth = inFront ? 1.0 : 0.58;
        float occ = isRefl ? 1.0 : (inFront ? frontDisc : backDisc);
        col += renderMachinedRing(lp, ring2R(), 0.013, 120.0, pB, pC, pA, depth * 0.88, px) * occ;
    }

    // 3. Ring 1 (Equatorial Crystal Crown + Drop Shockwave)
    if (intersectPlane(ro, rd, M1, lp, tHit)) {
        bool inFront = tHit < camDist;
        float depth = inFront ? 1.0 : 0.54;
        float occ = isRefl ? 1.0 : (inFront ? frontDisc : backDisc);
        col += renderMachinedRing(lp, ring1R(), 0.015, bladeCount() * 2.0, pA, pB, pC, depth * 1.05, px) * occ;
        col += renderCrystalCrown(lp, ring1R() + 0.016, pA, pB, pC, depth, px) * occ;
        col += renderDropWave(lp, pA, pB, pC, depth) * occ;
    }

    return col;
}

vec4 scene(vec2 p, vec2 uv){
    vec3 pA, pB, pC, pDeep;
    opticalPalette(pA, pB, pC, pDeep);

    float scale = placed();
    vec2 q = (p - u_disc.xy) / max(scale, 1e-4);
    float R = discR();
    float r = length(q);
    float px = PIX / max(scale, 1e-4);
    float e = secEnergy(), open = release(), build = tension();

    vec3 ro, fwd, right, up;
    camBasis(ro, fwd, right, up);
    mat3 M1 = armillaryM1();
    mat3 M2 = armillaryM2();
    mat3 M3 = armillaryM3();

    // ---- 1. Deep velvet observatory stage + ultra-soft cover art atmosphere
    vec3 col = C_BG * 0.22 + vec3(0.0022, 0.0028, 0.0068);
    // Soft ambient cover wash: keeps cover identity present while letting the 3D armillary shine
    col += cover_stage(p, 0.0060, 2.95, 0.42, 1.65);

    // Distant celestial meridian arcs & diagonal volumetric observatory light shafts
    float skyR = length(q * vec2(0.86, 1.0));
    float skyA = r > 1e-4 ? atan(q.y, q.x) : 0.0;
    float arch1 = bell((skyR - 1.20) / (0.002 + px)) * (0.20 + 0.80 * sq(sin(skyA + 0.08 * u_clock)));
    float arch2 = bell((skyR - 1.56) / (0.002 + px)) * (0.20 + 0.80 * sq(cos(skyA - 0.05 * u_clock)));
    col += mix(pDeep, pA, 0.45) * (arch1 * 0.042 + arch2 * 0.025) * (0.5 + 0.5 * e);

    // Subtle slow volumetric diagonal light haze from upper corners
    float shaft = exp(-sq((q.x * 0.65 - q.y * 0.75 + 0.28 * sin(0.05 * u_clock)) / 0.58))
                * smoothstep(-0.3, 1.1, q.y);
    col += mix(pDeep, pA, 0.35) * shaft * (0.022 + 0.024 * e + 0.032 * open);

    // Two parallax layers of crisp stars
    float starMask = smoothstep(R * 1.08, R * 1.55, r) * smoothstep(FLOOR_Y - 0.06, FLOOR_Y + 0.14, q.y);
    col += (mix(pC, vec3(1.0), 0.5) * stars(p * 0.92 + vec2(0.004 * u_clock, 0.0), 14.0) * 0.15
          + mix(pB, vec3(1.0), 0.35) * stars(p * 1.15 - vec2(0.002 * u_clock, 0.001 * u_clock), 24.0) * 0.09) * starMask;

    // Soft slow-breathing radial atmospheric halo behind the armillary (strictly slow envelopes)
    float rays = fbm(vec2(cos(skyA), sin(skyA)) * 2.2 + 0.04 * u_clock + 7.0 * u_seed);
    float halo = exp(-max(r - R, 0.0) * 2.35) * (0.35 + 0.65 * rays);
    col += mix(pDeep, pA, 0.5 + 0.5 * sin(skyA * 2.0 + 0.12 * u_clock)) * halo
         * (0.038 + 0.052 * e + 0.072 * open) * (1.0 - 0.35 * build);

    // ---- 2. Primary 3D armillary (smoothly lifted clear of the obsidian pool horizon)
    vec3 armCol = evalArmillary(q, R, ro, fwd, right, up, M1, M2, M3, pA, pB, pC, px, false);
    float aboveFloor = smoothstep(FLOOR_Y - 0.04, FLOOR_Y + 0.12, q.y);
    col += armCol * aboveFloor;

    // ---- 3. Infinite obsidian mirror pool (soft misty horizon, zero hard laser line & zero clamping smear!)
    float floorBlend = smoothstep(FLOOR_Y + 0.015, FLOOR_Y - 0.025, q.y);
    // Keep soft horizon mist glowing gently across the waterline without vertically smearing the reflection
    float mist = bell((q.y - FLOOR_Y) / (0.088 + 0.03 * e)) * exp(-abs(q.x) * 0.82);
    col += mix(pA, pB, 0.5 + 0.5 * sin(q.x * 2.4 + 0.16 * u_clock)) * mist
         * (0.032 + 0.040 * e + 0.052 * open) * (1.0 - floorBlend);
    if (floorBlend > 0.001) {
        float yBelow = max(FLOOR_Y - q.y, 0.0);
        float zPlane = 0.68 / (yBelow + 0.09);
        vec2 surf = vec2(q.x * zPlane * 0.40, zPlane);

        float ripAmt = 0.0040 + 0.0060 * e + 0.0085 * open;
        float wGain, wSize;
        float da = dropWaveProgress(wGain, wSize);
        float dropRip = 0.0;
        if (da >= 0.0) {
            float dRing = length(surf * vec2(0.85, 0.42)) - (0.8 + 4.8 * wSize * da);
            dropRip = sin(dRing * 9.0) * exp(-dRing * dRing * 0.55) * (1.0 - da) * wGain * 0.025;
        }
        float n1 = tnoiseLod(vec3(surf * 1.45, 0.18 * u_clock)) - 0.5;
        float n2 = tnoiseLod(vec3(surf * 3.10 + vec2(4.2, 1.7), -0.26 * u_clock)) - 0.5;
        vec2 grad = vec2(n1 * 0.72 + n2 * 0.28, n2 * 0.80 - n1 * 0.24) * ripAmt + vec2(0.0, dropRip);

        // Framed mirror reflection starting right under the floating crown so the entire sculpture reflects in view
        vec2 qRefl = vec2(q.x, -0.54 + yBelow * 2.15) + grad * vec2(3.2, 4.4);
        vec2 pRefl = u_disc.xy + scale * qRefl;

        float reflEdge = smoothstep(0.0, 0.032, FLOOR_Y - q.y);
        float fresnel = mix(0.30, 0.85, exp(-yBelow * 2.6)) * reflEdge;
        vec3 refl = vec3(0.0);

        float dCover = disc_sd(pRefl);
        if (dCover < 0.015) {
            float mCov = smoothstep(0.012, -0.012, dCover);
            refl += disc_art(pRefl) * mCov * 0.46;
        }

        refl += evalArmillary(qRefl, R, ro, fwd, right, up, M1, M2, M3, pA, pB, pC, px * 2.2, true) * 0.54;
        refl += renderBezel(qRefl, R, pA, pB, pC, px * 1.8) * 0.40;

        float glintWave = 0.55 + 0.45 * sin(surf.y * 5.2 - u_clock * 0.85 + n1 * 4.0);
        refl += mix(pA, pB, 0.5 + 0.5 * sin(q.x * 2.4 + 0.16 * u_clock)) * mist
              * (0.068 + 0.082 * e + 0.105 * open) * glintWave;

        vec3 obsBase = C_BG * 0.12 + vec3(0.0014, 0.0018, 0.0048);
        vec3 floorCol = obsBase + refl * fresnel * exp(-yBelow * 0.88);

        // Calm bottom-left title safe corner
        float titleMask = smoothstep(-1.30, -0.36, q.x) + smoothstep(-0.98, -0.78, q.y);
        floorCol *= mix(0.24, 1.0, sat(titleMask));

        col = mix(col, floorCol, floorBlend);
    }

    // ---- 4. Precision bezel & song progress alidade hugging u_disc.z
    col += renderBezel(q, R, pA, pB, pC, px);

    // Gentle vignette darkening in bottom-left title safe zone above waterline
    float safeCorner = smoothstep(-1.35, -0.45, q.x) + smoothstep(-0.96, -0.68, q.y);
    col *= mix(0.55, 1.0, sat(safeCorner));

    // ---- 5. Disc visibility: album cover always shines clean (>94% visible)
    float inside = smoothstep(R + px, R - px, r);
    col *= 1.0 - inside * 0.96;

    return vec4(max(col, vec3(0.0)), 1.0);
}
#endif
