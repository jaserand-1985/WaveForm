/* meta
{"title": "Cathedral", "family": "geometry", "roles": ["pick"], "energy": 2, "mood": [0.58, 0.46],
 "demo_palette": "royal", "affinity": ["cathedral"],
 "disc": [0.0, 0.17, 0.20], "rings": ["none"], "particles": 262144,
 "clock": [0.30, 0.45, 1.25], "hit_soft": 0.3, "ring_soft": 0.6, "ring_hold": 9.0, "soft_rise": 0.2,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.35},
 "post": {"bloom": 0.62, "threshold": 0.75, "vignette": 0.40, "ca": 0.15, "grain": 0.45, "punch": 0.30, "punch_impact": 0.45, "flash": 0.10}}
*/
// Cathedral: a nave of stone standing in still water. The album cover is the great window at its end.
//
//   notes        round the cover, a petal of the window for each pitch: light fills it as high as the note is loud. From
//                there the sound goes down the nave toward us: it runs along the ribs and shafts, low notes at the floor and
//                the highs in the vault, and through the side windows as it passes them
//   candles      they stand between the piers, a pitch each, and burn as tall as it is loud. Few in a quiet part, all in a loud one
//   kicks        a ring that goes out over the water from under the window
//   loudness     how much day there is behind the glass
//   a build      the day goes, the petals empty, and the candles go out, the near ones first
//   a drop       the light comes back, and as it comes down the nave the walls and the vault turn to stained glass: the
//                cover itself, in panes that play the music. Some come loose and hang in the air. After the drop they turn
//                back to stone one by one
//   the song     the sun crosses the sky once: the window's light falls to the left at the first note and to the right at the last,
//                and in it a paper lantern drifts over the water, from one side to the other
//   each song    its own window: how many petals, how many lancets under it, and its own cut of the glass

const float FOC = 1.35;                // the lens
const float RC = 0.50;                 // the cover's radius in the window. The nave is 2 wide
const float HW = 1.30;                 // the window's middle above the floor
const float EYE = 0.30;
const float SPR = 1.62, RN = 1.105, CROWN = 2.72;                  // the vault: where it springs, its arcs' radius, its top
const float BAY = 0.46;
const float A2 = 0.185, R2 = 3.363, SILL = 1.30;                   // the wall arch over each clerestory window
const float A3 = 0.145, S3 = 0.50, R3 = 0.3056;                    // the arcade

const float CARRY = 2.1;               // how fast a sound travels down the nave, half widths a second

float petals(){ return 16.0 + 4.0 * floor(3.999 * u_seed); }                   // 16, 20, 24 or 28

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }
float ease(float x){ return smoothstep(0.0, 1.0, x); }

// ------------------------------------------------------------------------------------------------ colour
vec3 dye(vec3 c){ return c / max(0.03, 0.80 * max(c.r, max(c.g, c.b)) + 0.50 * luma(c)); }
vec3 ink(float f){                                         // the colour of a pitch
    vec3 a = dye(C_MID), b = dye(C_HI), low = dye(mix(C_LOW, C_MID, 0.45));
    vec3 c = mix(mix(low, a, smoothstep(0.02, 0.36, f)), b, smoothstep(0.36, 0.80, f));
    return mix(c, dye(C_HOT), 0.35 * smoothstep(0.80, 1.0, f));
}

// ------------------------------------------------------------------------------------------------ time
float way(){ return 0.20 * u_clock; }                      // how far we have come down the nave
float dropAge(){ return u_hits[0].y > 0.003 ? u_hits[0].x : 99.0; }
float opening(){ return u_drop * (1.0 - 0.5 * sq(u_impact)); }
float END(){ return FOC * RC / u_disc0; }                  // how far away the end wall is
vec2 sunward(){ return vec2(mix(0.33, -0.33, progress()), 0.70); }        // the way to the sun: it crosses the sky once a song
// The light behind the windows.
float day(){ return (0.30 + 0.62 * u_energy + 0.55 * opening()) * (1.0 - 0.80 * u_build); }
// The walls turn to glass on a drop, from the window toward us, and back to stone one pane at a time.
float glassed(float far, float own){
    float a = dropAge();
    float came = a < 20.0 ? smoothstep(0.0, 0.30, a - far / 3.4 - 0.22 * own) : 1.0;
    return came * smoothstep(0.62 * own, 0.62 * own + 0.38, u_drop);
}
float heard(float f, float far){                           // a pitch as it sounds `far` down the nave from the window
    float a = far / CARRY;
    float now = specSoft(f, a / 4.267, 1.2), was = specSoft(f, (a + 0.09) / 4.267, 1.2);
    return 0.45 * now * now * now + 1.5 * sat(now - was);
}

// ------------------------------------------------------------------------------------------------ the window's light
vec3 artAt(vec2 q, float lod){                             // the cover as light, q in cover radii from its middle
    lod = max(lod - log2(1024.0 / float(textureSize(u_art, 0).x)), 0.0);
    return pow(textureLod(u_art, vec2(0.5 + 0.5 * q.x, 0.5 - 0.5 * q.y), lod).rgb, vec3(2.2));
}
float pitchOf(vec2 q){ return 0.05 + 0.86 * abs(atan(q.x, q.y)) / PI; }        // round the window: the bass on top
// The light the window lets through at q, blurred: what falls on the floor and hangs in the air.
vec3 through(vec2 q, float soft){
    float r = length(q);
    if(r > 1.95) return vec3(0.0);
    float edge = 0.04 + 0.05 * soft;
    vec3 c = artAt(q, 3.4 + 0.6 * soft) * art_gain(0.20) * smoothstep(1.0 + edge, 1.0 - edge, r);
    float a = atan(q.x, q.y) / TAU * petals(), f = pitchOf(q);
    float bars = mix(1.0, 0.25 + 1.5 * sq(cos(PI * (a - 0.5))), exp(-0.35 * soft));
    float l = specSoft(f, 0.01, 2.6);
    c += ink(f) * bars * (0.10 + 0.80 * l * l) * smoothstep(1.10 - edge, 1.16 + edge, r) * smoothstep(1.70 + edge, 1.58 - edge, r);
    return c;
}

#ifdef WF_VERTEX
// ------------------------------------------------------------------------------------------------ candles, dust and glass dust
const int BAYS = 9, ROW = 7;                               // candles stand in rows between the piers, ROW a bay and a side
const int FLAME = 56;
const int CANDLES = BAYS * ROW * 2 * FLAME * 2;            // and once more in the water
const int MOTES = CANDLES + 110000;
const int COUNT = 262144;

vec2 lens(vec3 w, float end, out float k){                 // w: from the camera's foot
    float sway = 0.10 * sin(0.13 * u_clock + TAU * u_seed);
    vec2 shift = u_disc.xy - FOC * vec2(-sway, HW - EYE) / end;
    k = FOC / max(w.z, 0.02);
    return shift + k * vec2(w.x - sway, w.y - EYE);
}
vec3 stir(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).rgb * 2.0 - 1.0;
}

void candle(int id, float end, out vec2 p, out float radius, out vec3 light){
    int j = id % FLAME, c = id / FLAME;
    bool wet = c >= BAYS * ROW * 2;
    if(wet) c -= BAYS * ROW * 2;
    float side = (c & 1) == 0 ? 1.0 : -1.0;
    int row = (c / 2) % ROW, bay = c / 2 / ROW;
    float first = floor(way() / BAY), z = (first + float(bay) + (float(row) + 0.5) / float(ROW)) * BAY - way();   // it stays where it stands
    float no = first + float(bay);
    vec3 own = hash33(vec3(row, no, 31.0 + side)), h = hash33(vec3(j, row, 33));
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    if(z < 0.12 || z > end - 0.12) return;
    float far = end - z;
    // quiet: a few. A build blows them out, the near ones first; a drop lights them again from the window on
    float want = smoothstep(own.x - 0.08, own.x + 0.08, 0.20 + 1.1 * u_energy + u_drop);
    float blown = smoothstep(0.0, 0.25, u_build * 1.35 - 0.10 - 0.72 * z / end);
    float a = dropAge(), again = a < 20.0 ? smoothstep(0.0, 0.25, a - far / 3.4) : 1.0;
    float on = want * (1.0 - blown) * again;
    if(on < 0.01) return;
    float f = 0.06 + 0.84 * float(row) / float(ROW - 1), l = specSoft(f, far / CARRY / 4.267, 1.6);
    float tall = 0.020 + 0.055 * l * l, y = float(j) / float(FLAME - 1);
    float foot = 0.055 + 0.075 * own.y;
    vec3 warm = mix(dye(C_HOT), vec3(1.0, 0.60, 0.26), 0.55);
    vec3 w = vec3(side * (0.83 + 0.035 * own.z), 0.0, z);
    float size, gain;
    if(j < 40){                                            // the flame
        y = (float(j) + 0.5) / 40.0;
        float lean = 0.010 * stir(vec3(3.0 * w.z + 9.0 * side, 1.3 * u_time + 7.0 * own.x, own.y * 9.0)).x;
        w += vec3(lean * y * y, foot + tall * y, 0.0);
        size = 0.0010 + 0.0036 * sin(PI * pow(y, 0.48)) * (1.0 - 0.35 * y);
        gain = 0.17 * (1.0 - 0.55 * y) * (0.3 + 0.7 * smoothstep(0.0, 0.25, y));
        light = mix(warm, vec3(1.0, 0.92, 0.78), 0.55 * (1.0 - y));
    } else if(j < 44){                                     // its glow
        w.y = foot + 0.4 * tall;
        size = 0.030;
        gain = 0.010 * (0.5 + l);
        light = warm;
    } else {                                               // the wax, lit from within under the flame
        y = float(j - 44) / 11.0;
        w.y = foot * (1.0 - y);
        size = 0.0045;
        gain = 0.075 * exp(-3.2 * y);
        light = warm;
    }
    if(wet){
        w.y = -w.y;
        w.x += 0.006 * stir(vec3(7.0 * w.x, 13.0 * w.y, 0.9 * u_time + w.z * 5.0)).x * (1.0 + u_energy);
        gain *= 0.40;
    }
    float k;
    p = lens(w, end, k);
    radius = size * k;
    light *= gain * on * (0.75 + 0.25 * sin(u_time * (7.0 + 4.0 * own.z) + 40.0 * own.x)) * smoothstep(0.12, 0.35, z);
    if(radius * u_res.y * 0.5 > 14.0) light *= 1.6;
}

void mote(int id, float end, out vec2 p, out float radius, out vec3 light){
    vec3 h = hash33(vec3(id, 41, 7)), g = hash33(vec3(id, 42, 7));
    vec3 w = vec3(1.9 * h.x - 0.95, 2.35 * h.y, end * fract(h.z - way() / end));
    w.y = 2.35 * fract(h.y - 0.006 * u_time * (0.4 + g.x));
    w += 0.10 * stir(vec3(w.xy * 1.7, w.z * 1.7 + way() * 1.7) + vec3(0.0, 0.0, 0.11 * u_time));
    vec2 wq = (w.xy + (end - w.z) * sunward() - vec2(0.0, HW)) / RC;
    vec3 c = through(wq, 1.0 + (end - w.z));
    float big = pow(g.y, 6.0), k;
    p = lens(w, end, k);
    float size = 0.0011 + 0.0016 * big, near = smoothstep(0.75, 0.25, w.z);
    radius = size * k + 0.010 * near * near;
    float tw = 0.55 + 0.45 * sin(u_time * (0.7 + 2.0 * g.z) + TAU * g.x);
    light = (c * 1.5 * day() + dye(C_MID) * 0.012 * day()) * (0.10 + 1.0 * big) * tw * sq(size * k / radius) * smoothstep(0.10, 0.3, w.z) * smoothstep(0.0, 0.1, end - w.z);
}

// Glass dust: it bursts out of the window with the drop and hangs, turning and glinting, as long as the drop lasts.
void glitter(int id, float end, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    if(u_drop < 0.01) return;
    vec3 h = hash33(vec3(id, 51, 7)), g = hash33(vec3(id, 52, 7));
    float a = dropAge(), z = end * fract(h.z - (way() + 0.08 * u_clock * g.x) / end), far = end - z;
    float here = a < 20.0 ? smoothstep(0.0, 0.2, a - far / 3.0) : 1.0;
    if(here <= 0.0) return;
    float spread = a < 20.0 ? 1.0 - exp(-2.2 * max(a - far / 3.0, 0.0)) : 1.0;
    float th = TAU * h.x, r = sqrt(h.y);
    vec3 to = vec3(0.97 * (2.0 * h.x - 1.0), 0.05 + 2.3 * fract(h.y - 0.012 * u_time * (0.5 + g.x)), z);
    vec3 from = vec3(0.6 * r * cos(th), HW + 0.6 * r * sin(th), z);
    vec3 w = mix(from, to, spread) + 0.06 * stir(vec3(to.xy * 2.0, h.z * 40.0 + 0.2 * u_time));
    float f = 0.06 + 0.86 * g.y, l = specSoft(f, far / CARRY / 4.267, 1.2), k;
    float glint = pow(0.5 + 0.5 * sin(u_time * (2.0 + 6.0 * g.z) + 60.0 * g.x), 14.0);
    p = lens(w, end, k);
    radius = (0.0012 + 0.0012 * g.z) * k;
    vec3 c = mix(ink(f), dye(artAt(2.0 * g.xz - 1.0, 5.0) + 0.01), 0.5 * u_has_art);
    c *= mix(vec3(1.0), c, 0.7);
    light = mix(c, vec3(1.0), 0.22 * glint) * (0.03 + 1.5 * glint * (0.15 + l)) * here * u_drop * (1.0 + 3.0 * exp(-2.5 * max(a - far / 3.0, 0.0)));
    light *= smoothstep(0.35, 1.0, z) * 0.60 * step(0.55, h.z * 7.0 - floor(h.z * 7.0) + exp(-0.8 * max(a - far / 3.0, 0.0)));
}

void particle(int id, out vec2 p, out float radius, out vec3 light){
    float end = END();
    if(id < CANDLES) candle(id, end, p, radius, light);
    else if(id < MOTES) mote(id - CANDLES, end, p, radius, light);
    else glitter(id - MOTES, end, p, radius, light);
}
#else
// ------------------------------------------------------------------------------------------------ the building
float pointed(vec2 q, float a, float s, float r){          // a pointed arch, q.x >= 0 from its middle: how far inside it
    return q.y < s ? a - q.x : r - length(vec2(q.x + r - a, q.y - s));
}
// q: x from the middle of the nave (>= 0), y from the floor, z from the middle of its bay (>= 0)
struct Plan { float nave, lun, arc, post; };
Plan plan(vec3 q){
    return Plan(pointed(q.xy, 1.0, SPR, RN), pointed(q.zy, A2, SPR, R2), pointed(q.zy, A3, S3, R3), 0.5 * BAY - q.z);
}
float ribs(vec3 q, Plan k){
    float d = length(vec2(k.nave - 0.010, k.post)) - 0.030;                                   // shafts, and the arches they carry
    d = min(d, length(vec2(k.nave, k.lun)) - 0.015);                                          // the crossing ribs
    d = min(d, length(vec2(q.x, q.y - CROWN)) - 0.017);                                       // the ridge
    return d;
}
float stone(vec3 q){
    Plan k = plan(q);
    float cross_ = min(min(k.lun, 1.10 - q.x), q.y - SILL);
    float arcade = min(k.arc, 1.40 - q.x);
    float aisle = min(pointed(vec2(abs(q.x - 1.43), q.y), 0.29, 0.52, 0.32), 1.0);
    float tz = abs(mod(q.z + 0.045, 0.09) - 0.045);
    float gallery = min(min(pointed(vec2(tz, q.y), 0.032, 1.05, 0.06), q.y - 0.90), min(1.07 - q.x, A2 - 0.045 - q.z + 0.03));
    float d = max(max(k.nave, cross_), max(max(arcade, aisle), gallery));
    d = min(d, ribs(q, k));
    d = min(d, max(length(vec2(q.x - 1.02, k.post)) - 0.072, q.y - S3 - 0.02));                // the piers
    d = min(d, max(length(vec2(q.x - 1.02, k.post)) - 0.098 + 0.6 * abs(q.y - S3), abs(q.y - S3) - 0.028));
    d = min(d, max(length(vec2(q.x - 1.02, k.post)) - 0.105 + 0.4 * q.y, q.y - 0.055));
    d = min(d, max(length(vec2(k.nave - 0.010, k.post)) - 0.046 + 0.5 * abs(q.y - SPR), abs(q.y - SPR) - 0.022));
    d = min(d, length(vec2(k.arc, q.x - 0.997)) - 0.014);                                     // a moulding round each arch
    d = min(d, length(vec2(k.nave, q.y - 0.86)) - 0.013);                                     // two string courses
    d = min(d, length(vec2(k.nave, q.y - 1.265)) - 0.015);
    return d;
}
vec3 fold(vec3 pos){ return vec3(abs(pos.x), pos.y, abs(mod(pos.z + way() + 0.5 * BAY, BAY) - 0.5 * BAY)); }
float at(vec3 pos){ return stone(fold(pos)); }
vec3 facing(vec3 pos, float e){
    vec2 k = vec2(1, -1);
    return normalize(k.xyy * at(pos + k.xyy * e) + k.yyx * at(pos + k.yyx * e) + k.yxy * at(pos + k.yxy * e) + k.xxx * at(pos + k.xxx * e));
}
float march(vec3 ro, vec3 rd, float t, float far, int steps){
    for(int i = 0; i < steps; i++){
        float d = at(ro + rd * t);
        if(d < 0.0005 * t) break;
        t += d;
        if(t > far) return far;
    }
    return min(t, far);
}

// ------------------------------------------------------------------------------------------------ glass
// Panes in lead: x how far from the lead, yz the pane's own two numbers.
vec3 leaded(vec2 q){
    vec2 i = floor(q), f = q - i, id = vec2(0.0);
    float a = 9.0, b = 9.0;
    for(int y = -1; y <= 1; y++) for(int x = -1; x <= 1; x++){
        vec2 c = vec2(x, y), h = hash22(i + c);
        vec2 r = c + 0.12 + 0.76 * h - f;
        float d = dot(r, r);
        if(d < a){ b = a; a = d; id = i + c; } else if(d < b) b = d;
    }
    return vec3(sqrt(b) - sqrt(a), hash22(id + 71.0));
}
// ------------------------------------------------------------------------------------------------ the end wall
vec3 endWall(vec2 w, vec3 rd, float foot, bool mirrored){  // w: x, height. foot: a pixel's size there
    vec2 q = (w - vec2(0.0, HW)) / RC;
    float r = length(q), px = foot / RC, far = 0.0, D = day();
    vec3 mean = dye(artAt(vec2(0.0), 20.0) + 0.02);
    // stone, lit from in front by nothing but what the room gives back
    vec2 br = vec2(w.x / 0.11 + 0.5 * mod(floor(w.y / 0.055), 2.0), w.y / 0.055);
    float joint = min(abs(fract(br.x) - 0.5) * 2.0, 1.0), own = hash21(floor(br));
    vec3 wall = mix(vec3(0.5), dye(C_MID), 0.35) * (0.010 + 0.008 * own) * (0.5 + D);
    vec3 col = wall + mix(dye(C_MID), mean, 0.35) * (0.6 + 0.5 * own) * mix(0.6, 1.0, smoothstep(0.0, 0.10, joint)) * 0.055 * D * exp(-1.7 * max(r - 1.8, 0.0));
    // the great ring
    float ang = atan(q.x, q.y), sector = TAU / petals(), la = mod(ang, sector) - 0.5 * sector, id = floor(ang / sector);
    float f = 0.05 + 0.86 * abs((id + 0.5) * sector) / PI;
    vec2 v = r * vec2(abs(sin(la)), cos(la));
    float side = r * sin(0.5 * sector - abs(la)) - 0.018;
    float spring = 1.705 / (1.0 + 1.41 * tan(0.5 * sector)), half_ = spring * tan(0.5 * sector) - 0.018;
    float petal = min(min(side, v.y - 1.135), pointed(v, half_, spring, 1.5 * half_));
    vec2 o = q - 1.665 * vec2(sin((floor(ang / sector + 0.5)) * sector), cos((floor(ang / sector + 0.5)) * sector));
    float R = min(1.8 / petals(), 0.092), four = min(length(abs(o) - vec2(0.42 * R, 0.0)), length(abs(o) - vec2(0.0, 0.42 * R)));
    float eye = 0.58 * R - four;                                                    // four lobes
    float level = specSoft(f, 0.004, 1.0), front = 1.135 + 0.50 * smoothstep(0.10, 0.95, level) * (1.0 - 0.85 * u_build);
    vec3 glass = ink(f);
    vec3 fromArt = dye(artAt(0.86 * q / max(r, 1e-3), 5.0) + 0.01);
    glass = mix(glass, fromArt, 0.40 * u_has_art);
    vec2 lat = vec2(v.x + 0.62 * v.y, v.x - 0.62 * v.y) * 15.0, lc = abs(fract(lat) - 0.5);
    float lead = smoothstep(0.02, 0.02 + 14.0 * px + 0.05, 0.5 - max(lc.x, lc.y));
    float tone = 0.40 + 1.1 * hash21(floor(lat) + 40.0 * id);
    vec3 other = ink(fract(f + 0.25 + 0.5 * hash21(floor(lat) + 40.0 * id + 9.0)));
    glass = mix(glass, other, 0.45 * step(0.55, hash21(floor(lat) + 40.0 * id + 23.0)));
    glass *= mix(vec3(1.0), glass, 0.75);
    float lit = smoothstep(front + 0.05, front - 0.05, v.y);
    float hot = bell((v.y - front) / 0.035) * smoothstep(0.12, 0.4, level);
    vec3 pane = glass * tone * mix(0.35, 1.0, lead) * (0.10 * (0.4 + D) + lit * (0.35 + 0.80 * level) * (0.40 + 0.60 * D)) + mix(glass, vec3(1.0), 0.25) * hot * 0.9 * (0.3 + 0.7 * D);
    float in_ = smoothstep(-px, px, petal);
    // the tracery catches the light of the glass beside it
    float bar = smoothstep(1.02, 1.06, r) * smoothstep(1.86, 1.80, r);
    float round_ = sat(1.0 + petal / 0.035);
    vec3 tracery = mix(vec3(0.6), glass, 0.6) * (0.020 + 0.16 * sq(round_) * (0.25 + lit * level) * (0.4 + D)) ;
    col = mix(col, tracery, bar);
    col = mix(col, pane, in_ * bar);
    float ei = smoothstep(-px, px, eye);
    float e2 = specSoft(0.5 + 0.4 * hash11(floor(ang / sector + 0.5) + 90.0), 0.01, 1.0);
    vec3 gem = mix(dye(C_HOT), ink(0.25 + 0.6 * e2), 0.65);
    col = mix(col, gem * mix(vec3(1.0), gem, 0.8) * (0.07 + 0.75 * e2 * e2) * (0.3 + 0.7 * D) * (0.55 + 0.9 * sat(eye / (0.5 * R))), ei);
    // mouldings
    float ring = bell((r - 1.80) / 0.022) + bell((r - 1.88) / 0.014) + 1.3 * bell((r - 1.065) / 0.022);
    col += mix(vec3(0.6), mean, 0.6) * ring * 0.10 * (0.25 + D);
    // lancets under it
    float n = 9.0 + 2.0 * floor(2.999 * fract(7.3 * u_seed)), lw = 1.72 / n, li = floor(w.x / lw + 0.5), lx = abs(w.x - li * lw);
    float top = 0.245 + 0.090 * abs(li) / (0.5 * n - 0.5);
    float lan = min(pointed(vec2(lx, w.y), 0.333 * lw, top - 0.06, 0.64 * lw), w.y - 0.075);
    if(abs(li) < 0.5 * n){
        float lf = 0.05 + 0.86 * abs(li) / (0.5 * n - 0.5), ll = specSoft(lf, 0.01, 2.0);
        vec2 g2 = vec2(lx + 0.6 * w.y, lx - 0.6 * w.y) * 34.0, c2 = abs(fract(g2) - 0.5);
        float ld = smoothstep(0.02, 0.10 + 30.0 * foot, 0.5 - max(c2.x, c2.y));
        vec3 g = ink(lf) * (0.6 + 0.8 * hash21(floor(g2) + 9.0 * li)) * mix(0.35, 1.0, ld) * (0.10 + 1.1 * ll * ll) * (0.25 + D);
        col = mix(col, g, smoothstep(-foot, foot, lan));
        col += mix(vec3(0.6), ink(lf), 0.5) * bell((lan + 0.012) / 0.008) * 0.05 * (0.3 + D);
    }
    // the cover: the engine lays it here; in the floor it is drawn by us
    if(r < 1.02){
        vec3 c = vec3(0.0);
        if(mirrored) c = disc_art(u_disc.xy + q * u_disc.z) * (0.75 + 0.5 * D);
        col = mix(col, c, smoothstep(1.0 + px, 1.0 - px, r));
    }
    return col;
}

// ------------------------------------------------------------------------------------------------ light
vec3 sky(vec3 d){
    float n = fbm3(d * 2.3 + vec3(0.0, 0.02 * u_time, 7.0 * u_seed));
    vec3 c = mix(dye(C_LOW), dye(C_MID), n) * sq(smoothstep(0.35, 0.95, n)) * 0.8;
    c += vec3(1.0) * stars(d.xy / max(abs(d.z), 0.2) * 1.3, 26.0) * 0.6;
    return c;
}

// What a ray sees that met the building at pos.
vec3 seen(vec3 pos, vec3 rd, float t, float end, bool mirrored){
    vec3 q = fold(pos), n = facing(pos, 0.0006 + 0.0006 * t);
    Plan k = plan(q);
    float far = max(end - pos.z, 0.0), zw = pos.z + way(), D = day(), foot = t * 2.0 / u_res.y / FOC;
    float rib = ribs(q, k), bayNo = floor(zw / BAY + 0.5);
    bool onRib = rib < 0.004 + 2.0 * foot;
    vec3 mean = dye(mix(artAt(vec2(0.0), 20.0), C_MID, 1.0 - u_has_art) + 0.01);
    vec3 warm = mix(dye(C_HOT), vec3(1.0, 0.62, 0.30), 0.45);

    // windows in the outer walls
    if(q.x > 1.092 && q.y > SILL && q.x < 1.13 && k.lun > 0.002){
        vec2 g = vec2(q.z, q.y);
        float two = abs(g.x - 0.078), glassIn = max(min(pointed(vec2(two, g.y), 0.062, 1.95, 0.13), g.y - SILL - 0.03), 0.055 - length(g - vec2(0.0, 2.22)));
        vec2 lat = vec2(zw + 0.55 * g.y, zw - 0.55 * g.y) * 26.0, lc = abs(fract(lat) - 0.5);
        float lead = smoothstep(0.02, 0.10 + 20.0 * foot, 0.5 - max(lc.x, lc.y));
        float f = 0.30 + 0.6 * sat((g.y - SILL) / 1.0), l = heard(f, far);
        vec3 c = mix(ink(f), ink(hash21(floor(lat) + bayNo)), 0.35) * (0.7 + 0.6 * hash21(floor(lat) + 3.0 * bayNo));
        c *= mix(0.4, 1.0, lead) * (0.10 + 0.30 * D + 1.5 * l * (0.3 + D));
        return mix(vec3(0.004), c, smoothstep(-foot, foot, glassIn));
    }
    if(q.x > 1.36 && abs(n.x) > 0.5){
        float g = min(pointed(vec2(q.z, q.y), 0.085, 0.55, 0.15), q.y - 0.20);
        vec2 lat = vec2(zw + 0.55 * q.y, zw - 0.55 * q.y) * 22.0, lc = abs(fract(lat) - 0.5);
        float lead = smoothstep(0.02, 0.10 + 18.0 * foot, 0.5 - max(lc.x, lc.y));
        vec3 c = ink(0.15 + 0.4 * hash11(bayNo + 7.0)) * mix(0.35, 1.0, lead) * (0.4 + 1.2 * hash21(floor(lat) + bayNo)) * (0.05 + 0.22 * D + 0.9 * heard(0.10, far) * (0.3 + D));
        return mix(vec3(0.004), c, smoothstep(-0.002 - foot, 0.002 + foot, g)) * step(q.x, 1.8);
    }

    // stone
    bool barrel = k.nave > -0.02 && q.y > SPR;
    vec2 face = abs(n.x) > max(abs(n.y), abs(n.z)) ? vec2(zw, pos.y) : abs(n.z) > abs(n.y) ? pos.xy : vec2(zw, pos.x);
    if(barrel) face = k.nave < abs(k.lun) ? vec2(zw, RN * atan(q.y - SPR, q.x + RN - 1.0) * sign(pos.x)) : vec2(pos.x, q.y);
    vec2 br = face / vec2(0.105, 0.052);
    br.x += 0.5 * mod(floor(br.y), 2.0);
    vec2 jt = 0.5 - abs(fract(br) - 0.5);
    float seam = smoothstep(0.0, 0.035 + 9.0 * foot, jt.x * 2.0) * smoothstep(0.0, 0.07 + 18.0 * foot, jt.y);
    float own = hash21(floor(br) + 17.0 * floor(sign(pos.x))), rough = tnoise(vec3(face * 60.0, 3.0));
    vec3 alb = mix(vec3(0.42), 0.42 * dye(mix(C_MID, vec3(luma(C_MID)), 0.45)), 0.5);
    if(!onRib) alb *= mix(0.55, 1.0, seam) * (0.72 + 0.42 * own) * (0.85 + 0.3 * rough); else alb *= 1.15;

    float ao = sat(0.25 + 0.75 * at(pos + n * 0.05) / 0.05) * sat(0.35 + 0.65 * at(pos + n * 0.16) / 0.16);
    vec3 toW = vec3(0.0, HW, end) - pos;
    float dw = length(toW);
    float inside = smoothstep(1.16, 0.98, q.x);                                      // the aisles do not see the window
    vec3 light = mean * (0.10 + 0.95 * D) * 1.15 * max(dot(n, toW / dw) * 0.75 + 0.25, 0.0) / (0.35 + dw * dw) * mix(0.10, 1.0, inside);
    vec3 S = vec3(sunward(), 1.0);
    vec2 wq = (pos.xy + (end - pos.z) * S.xy - vec2(0.0, HW)) / RC;
    light += through(wq, 3.0 + 0.8 * far) * max(dot(n, normalize(S)), 0.0) * 2.6 * D * inside;
    light += mix(dye(C_LOW), dye(C_MID), 0.4) * (0.045 + 0.150 * D) * (0.35 + 0.65 * sat(q.y / CROWN)) * (0.6 + 0.4 * n.y);
    light += mix(dye(C_HI), dye(C_MID), 0.4) * (0.02 + 0.13 * D) * smoothstep(1.02, 1.4, q.x) * smoothstep(0.0, 0.9, q.y);        // the aisles' own windows
    for(int i = -1; i <= 1; i += 2){                                                  // candles at the piers' feet
        vec3 c = vec3(0.86 * sign(pos.x), 0.13, 0.0);
        float cz = (0.5 * BAY - q.z) ;
        vec3 l = vec3(c.x - pos.x, c.y - pos.y, i < 0 ? cz : cz - BAY);
        l.z *= -1.0;
        float d2 = dot(l, l);
        light += warm * 0.024 * (0.35 + 0.65 * max(dot(n, l / sqrt(d2)) * 0.5 + 0.5, 0.0)) / (0.010 + d2) * (1.0 - u_build) * (0.4 + 0.6 * u_energy) * 0.5;
    }
    vec3 col = alb * light * ao;

    // the notes run along the ribs
    float f = 0.04 + 0.88 * sat(q.y / CROWN), l = heard(f, far);
    float wide = 0.0045 + 1.1 * foot;
    float line = bell(k.post / wide) * step(abs(k.nave - 0.010), 0.045) + bell((k.nave - k.lun) / wide) * step(abs(k.nave), 0.03) * step(SPR, q.y)
               + bell(q.x / wide) * step(CROWN - 0.05, q.y);
    if(onRib) col += ink(f) * line * (0.015 + 2.4 * l) * (0.35 + 0.65 * D) * inside;
    col += ink(f) * 0.05 * l * exp(-max(rib, 0.0) / 0.05) * alb * inside;

    // on a drop the walls are stained glass: the cover itself, in panes, the whole way down the nave
    if(!onRib && q.x < 1.06 && (barrel || (abs(n.x) > 0.6 && q.y > 0.60))){
        vec3 g = leaded(face * 15.0 + 31.0 * u_seed);
        float turn = glassed(far, g.y);
        if(turn > 0.0){
            float up = barrel ? 1.0 - 0.55 * q.x : (q.y - 0.6) / 1.4;                     // up the wall and on over the vault
            float gf = 0.05 + 0.86 * fract(0.55 * up + 0.45 * g.z), gl = specSoft(gf, far / CARRY / 4.267, 1.6);
            vec2 on = vec2(sign(pos.x) * (1.9 * fract(zw / 2.6 + 0.02 * g.y) - 0.95), 1.9 * sat(0.75 * up) - 0.95);
            vec3 bit = artAt(on, 3.5);
            float hi = max(bit.r, max(bit.g, bit.b)), lo = min(bit.r, min(bit.g, bit.b));
            vec3 c = mix(ink(gf), dye(bit + 0.004), 0.70 * u_has_art * smoothstep(0.10, 0.45, (hi - lo) / (hi + 0.01)));
            c *= mix(vec3(1.0), c, 0.85);
            float leadIn = smoothstep(0.03, 0.07 + 18.0 * foot, g.x);
            vec3 pane = c * (0.05 + 0.10 * D + 0.85 * gl * gl * gl) * (0.25 + 1.9 * g.y * g.y) * (0.75 + 0.5 * tnoise(vec3(face * 34.0, 9.0))) * leadIn;
            pane += c * 0.9 * bell((turn - 0.45) / 0.25) * leadIn;
            if(g.z > 0.90) pane = sky(rd) * leadIn;                                        // some panes are gone
            col = mix(col, pane, turn);
        }
    }
    return col;
}

// ------------------------------------------------------------------------------------------------ the floor: a hand of still water
vec3 waterNormal(vec3 pos, float t, float end){
    float calm = 0.0035 + 0.0050 * u_energy, fade = 1.0 / (1.0 + 0.6 * t * t);
    vec2 w = vec2(pos.x, pos.z + way());
    vec2 g = vec2(0.0);
    vec3 a = vec3(w * 7.0, 0.35 * u_time);
    g += (vec2(tnoise(a + vec3(0.1, 0, 0)), tnoise(a + vec3(0, 0.1, 0))) - tnoise(a)) * 6.0 * calm;
    a = vec3(w * 21.0, 0.7 * u_time + 5.0);
    g += (vec2(tnoise(a + vec3(0.1, 0, 0)), tnoise(a + vec3(0, 0.1, 0))) - tnoise(a)) * 5.0 * calm * fade;
    // each kick goes out over it from under the window
    vec2 c = pos.xz - vec2(0.0, end);
    float r = length(c), age = r / 1.5;
    float k = 0.0;
    for(int i = 0; i < 2; i++){
        float s = i == 0 ? -0.5 : 0.5;
        float b = specSoft(0.07, max(age + 0.05 * s, 0.0) / 4.267, 1.0) - specSoft(0.07, (age + 0.05 * s + 0.07) / 4.267, 1.0);
        k += sat(b) * s * 2.0;
    }
    g += c / max(r, 1e-3) * k * 0.050 * (0.25 + 0.75 * u_big) * exp(-0.35 * r);
    return normalize(vec3(-g.x, 1.0, -g.y));
}

// Glass in the air: panes that came out of the walls. Each carries its own piece of the cover.
vec3 afloat(vec3 ro, vec3 rd, float t, float end, vec3 col, inout float vis){
    float came = dropAge(), out_ = u_drop;
    if(out_ < 0.01) return col;
    for(int i = 0; i < 52; i++){
        vec3 h = hash33(vec3(i, 21, 7)), g = hash33(vec3(i, 22, 7));
        float z = end * fract(h.z - (way() + 0.05 * u_clock * (0.4 + g.x)) / end) , side = i % 2 == 0 ? 1.0 : -1.0;
        float arrive = came < 20.0 ? 1.0 - exp(-1.6 * max(came - (end - z) / 3.4, 0.0)) : 1.0;
        arrive *= smoothstep(0.7 * g.y, 0.7 * g.y + 0.3, out_);
        vec3 c = vec3(side * mix(1.0, 0.16 + 0.72 * h.x, arrive), 0.45 + 1.75 * h.y + 0.05 * sin(0.7 * u_clock + TAU * g.z), z);
        float a = 0.5 * u_clock * (0.5 + g.x) + TAU * g.y, b = 0.36 * u_clock * (0.5 + g.z) + TAU * g.x;
        vec3 n = vec3(cos(a) * sin(b), sin(a) * 0.8, cos(a) * cos(b));
        n = normalize(n + 1e-4);
        float k = dot(rd, n);
        if(abs(k) < 0.03) continue;
        float s = dot(c - ro, n) / k;
        if(s < 0.15 || s > t) continue;
        vec3 v = ro + rd * s - c;
        vec3 e1 = normalize(cross(n, vec3(0.13, 0.98, 0.05))), e2 = cross(n, e1);
        vec2 q = vec2(dot(v, e1), dot(v, e2));
        float size = mix(0.026, 0.080, g.z * g.z), d = 9.0;
        if(dot(q, q) > 2.6 * size * size) continue;
        for(int m = 0; m < 5; m++){
            float w = TAU * (float(m) + 0.7 * hash21(vec2(i, m + 5))) / 5.0;
            d = min(d, size * (0.62 + 0.45 * hash21(vec2(i, m + 15))) - dot(q, vec2(cos(w), sin(w))));
        }
        float foot = s * 2.0 / u_res.y / FOC, cover = smoothstep(-foot, foot, d);
        if(cover <= 0.0) continue;
        float f = 0.06 + 0.84 * h.y, l = specSoft(f, (end - z) / CARRY / 4.267, 1.4);
        vec3 tint = mix(ink(f), dye(artAt(1.4 * (g.xy - 0.5) + 2.0 * q, 2.6) + 0.004), 0.70 * u_has_art);
        tint *= mix(vec3(1.0), tint, 0.6);
        vec3 r = reflect(rd, n);
        float glint = pow(max(dot(r, normalize(vec3(sunward(), 1.0))), 0.0), 24.0);
        vec3 piece = art_cap_at(artAt(1.5 * (g.xy - 0.5) + 4.0 * q, 1.5) * art_gain(0.12), 0.32);   // a piece of the cover, as it is
        tint = mix(tint * 0.55, piece, 0.40 * u_has_art);
        tint *= mix(vec3(1.0), dye(tint + 0.01), 0.8);
        vec3 light = tint * (0.32 + 1.2 * l * l) * (0.7 + 0.6 * tnoise(vec3(q * 60.0, i))) + mix(tint, ink(f), 0.7) * 0.60 * bell(d / (0.0025 + foot)) + mix(tint, vec3(1.0), 0.4) * 1.5 * glint;
        cover *= smoothstep(0.15, 0.45, s) * smoothstep(0.02, 0.3, arrive) * smoothstep(end, 0.85 * end, z);
        col = mix(col, col * (0.20 + 0.7 * tint) + light, cover);
        vis *= 1.0 - 0.75 * cover;
    }
    return col;
}

// The song's clock: a paper lantern on the water. It drifts over the nave once, from the left to the right, about where the window's
// light falls. Round, of six ribs, and it turns.
vec3 lantern(vec2 p, vec3 ro, vec2 shift, vec3 col){
    const float AT = 1.9, TALL = 0.074, SEAT = 0.011;                   // how far down the nave; how high it is, and the board it stands on
    float k = FOC / AT;
    vec2 v = (p - shift) / k + ro.xy - vec2(mix(-0.77, 0.77, progress()), 0.0);      // from where it touches the water, in the nave's measure
    if(abs(v.x) > 0.45 || abs(v.y) > 0.45) return col;
    float foot = 2.0 / u_res.y / k, burns = (0.86 + 0.20 * tnoise(vec3(5.0 * u_time, 3.0, 1.0)) + 0.10 * u_kick * u_big) * (1.0 - 0.25 * u_build);
    vec3 warm = mix(dye(C_HOT), vec3(1.0, 0.62, 0.30), 0.55);
    bool under = v.y < 0.0;                                             // its image in the water, broken by the ripples
    vec2 q = vec2(v.x, abs(v.y));
    if(under) q.x += (tnoise(vec3(v.x * 9.0, v.y * 70.0, 1.3 * u_time)) - 0.5) * 0.45 * min(q.y, 0.05);
    q.y -= 0.0030 * sin(0.9 * u_time) + 0.004 * u_bass;
    float lean = 0.05 * sin(0.7 * u_time + 1.0);
    q.x += lean * q.y;
    // its light on the water and in the air
    float d = length(q - vec2(0.0, 0.035));
    col += warm * burns * (0.050 * exp(-d / 0.10) + 0.10 * exp(-d / 0.030)) * (under ? 0.7 : 1.0);
    if(under) col += warm * burns * 0.30 * exp(-abs(q.x) / (0.010 + 0.10 * q.y)) * exp(-q.y / 0.11) * (0.35 + 0.9 * smoothstep(0.35, 0.75, tnoise(vec3(v.x * 14.0, v.y * 90.0, 1.6 * u_time))));
    float h = (q.y - SEAT) / TALL, wide = 0.030 + 0.009 * sin(PI * clamp(h, 0.0, 1.0)) - 0.004 * h;                                  // a little round
    float body = smoothstep(foot, -foot, max(abs(q.x) - wide, max(SEAT - q.y, q.y - SEAT - TALL)));
    float x = clamp(q.x / wide, -0.999, 0.999), turn = 0.16 * u_time;
    float rib = 0.0;
    for(int i = 0; i < 6; i++){
        float a = turn + TAU * float(i) / 6.0;
        if(cos(a) > 0.0) rib = max(rib, bell((x - sin(a)) * wide / max(0.0011, 0.7 * foot)));
    }
    rib = max(rib, max(bell((h - 0.02) * TALL / max(0.0022, 0.8 * foot)), bell((h - 0.98) * TALL / max(0.0022, 0.8 * foot))));       // its two hoops
    vec2 toFlame = vec2(q.x, q.y - SEAT - 0.30 * TALL);
    float paper = (0.30 + 1.05 * exp(-dot(toFlame, toFlame) / 0.00055)) * (0.72 + 0.28 * sqrt(1.0 - x * x)) * (0.90 + 0.20 * tnoise(vec3(x * 14.0, h * 20.0, 2.0)));
    vec3 lit = mix(warm * vec3(1.0, 0.80, 0.66), mix(warm, vec3(1.0), 0.45), sat(paper - 0.45)) * paper * 1.35 * burns * (1.0 - 0.72 * rib);
    float seat = smoothstep(foot, -foot, max(abs(q.x) - 0.040, max(-q.y - 0.001, q.y - SEAT)));
    vec3 whole = mix(mix(col, vec3(0.010) + warm * 0.05 * burns, seat), lit, body);
    return mix(col, whole, under ? 0.42 * exp(-q.y / 0.12) : 1.0);
}

vec4 scene(vec2 p, vec2 uv){
    float end = END(), sway = 0.10 * sin(0.13 * u_clock + TAU * u_seed);
    vec3 ro = vec3(sway, EYE, 0.0);
    vec2 shift = u_disc.xy - FOC * vec2(-sway, HW - EYE) / end;
    vec3 rd = normalize(vec3(p - shift, FOC));
    float tEnd = end / rd.z, tFloor = rd.y < -1e-4 ? -EYE / rd.y : 1e5, tMax = min(tEnd, tFloor);
    float jit = ign(gl_FragCoord.xy);
    float t = march(ro, rd, 0.05, tMax, 90);
    vec3 pos = ro + rd * t, col;
    float vis = 0.0;
    if(t >= tMax){
        if(tEnd < tFloor){
            col = endWall(pos.xy, rd, t * 2.0 / u_res.y / FOC, false);
            vis = 1.0;
        } else {
            vec3 n = waterNormal(pos, t, end), rr = reflect(rd, n);
            rr.y = abs(rr.y);
            vec3 o = vec3(pos.xy, pos.z) + vec3(0.0, 0.002, 0.0);
            float e2 = (end - o.z) / max(rr.z, 0.05), t2 = march(o, rr, 0.01, e2, 48);
            vec3 hit = o + rr * t2, c2;
            if(t2 >= e2) c2 = endWall(hit.xy, rr, (t + t2) * 2.0 / u_res.y / FOC, true);
            else c2 = seen(hit, rr, t + t2, end, true);
            float fres = 0.16 + 0.84 * pow(1.0 - max(dot(-rd, n), 0.0), 3.0);
            // the paving under it, and the window's light lying there
            vec2 tile = vec2(pos.x + pos.z + way(), pos.x - pos.z - way()) * 4.5;
            vec2 tl = 0.5 - abs(fract(tile) - 0.5);
            float gap = smoothstep(0.0, 0.03 + 6.0 * t * 2.0 / u_res.y, min(tl.x, tl.y));
            vec3 pave = mix(vec3(0.25), 0.3 * dye(C_MID), 0.4) * (0.45 + 0.55 * mod(floor(tile.x) + floor(tile.y), 2.0)) * mix(0.4, 1.0, gap);
            vec3 S = vec3(sunward(), 1.0);
            vec2 wq = (pos.xy + (end - pos.z) * S.xy - vec2(0.0, HW)) / RC + n.xz * 1.5;
            vec3 pool = through(wq, 3.6 + 0.5 * (end - pos.z)) * 1.5 * day() * smoothstep(0.6, 1.9, pos.z);
            col = c2 * fres + pave * (pool + 0.010) * (1.0 - fres);
        }
    } else col = seen(pos, rd, t, end, false);

    if(t > 1.9) col = lantern(p, ro, shift, col);
    else if(rd.y < 0.0 && t >= tMax) col = lantern(p, ro, shift, col);              // the water before it, where its light lies
    col = afloat(ro, rd, t, end, col, vis);

    // the air: the window's light hangs in it
    vec3 S = vec3(sunward(), 1.0), air = vec3(0.0);
    float phase = 0.35 + 1.1 * pow(max(dot(rd, normalize(S)), 0.0), 6.0);
    const int N = 24;
    float dt = t / float(N);
    for(int i = 0; i < N; i++){
        vec3 a = ro + rd * dt * (float(i) + jit);
        if(abs(a.x) > 1.02) continue;
        vec2 wq = (a.xy + (end - a.z) * S.xy - vec2(0.0, HW)) / RC;
        if(dot(wq, wq) > 3.7) continue;
        float haze = 0.45 + 1.1 * tnoise(vec3(a.xy * 2.2, (a.z + way()) * 2.2 - 0.12 * u_time)) * tnoise(vec3(a.xy * 5.1 + 3.0, (a.z + way()) * 5.1));
        air += through(wq, 0.6 + 1.0 * (end - a.z)) * haze;
    }
    col += air * dt * phase * 0.42 * day();
    vec3 mean = dye(mix(artAt(vec2(0.0), 20.0), C_MID, 1.0 - u_has_art) + 0.01);
    float dd = length(p - u_disc.xy) / u_disc0;
    col += mean * 0.030 * day() / (1.0 + sq(dd / 2.2)) * smoothstep(0.9, 1.3, dd);
    // and in a drop it pours out toward us
    vec2 to = (p - u_disc.xy) / max(length(p - u_disc.xy), 1e-3);
    float fan = tnoise(vec3(to * 3.1, 0.10 * u_clock + 5.0)) * tnoise(vec3(to * 8.3 + 4.0, 0.16 * u_clock));
    col += mix(mean, dye(C_HI), 0.5) * sq(fan) * (0.75 * opening() + 0.9 * u_impact * u_drop) * exp(-0.42 * dd) * smoothstep(1.0, 1.9, dd);
    return vec4(col, vis);
}
#endif
