/* meta
{"title": "Shieldwall", "family": "nature", "roles": ["pick"], "energy": 3, "mood": [0.98, 0.15],
 "demo_palette": "ember", "affinity": ["shield", "warrior", "stripling"],
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"], "particles": 3000, "ribbons": 2400,
 "maps": [[4096, 4096]], "clock": [0.45, 0.0, 1.35], "hit_soft": 0.3, "ring_soft": 0.6,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.6},
 "post": {"bloom": 0.60, "threshold": 0.80, "vignette": 0.42, "ca": 0.15, "grain": 0.45, "punch": 0.3, "flash": 0.1}}
*/
// Shieldwall. The sons of Helaman (Alma 53, and 56 to 58), all 2,060 of them, and one thing that goes through their whole story: a
// shield with a spark in its heart, which each of them carries. Twelve acts, each in a place of its own, and the song says when
// (engine/src/muster.rs). The owner of this copy gave the story and most of its pictures; of the first city, which was of stone, they said:
// "This is Ancient America we are talking about. They may have had mounds with walls for cities but I think of more wooded area in
// some places too" (2026-12-23).
//
// What the song does here:
//   its way        is a messenger's torch. It comes from the left edge, and as the song ends it is at the small fire at home, on the
//                  right. On a horizon or the top of a wall it leaves a thread of light behind it; in the gorge and in the woods,
//                  where there is none, a runner carries it.
//   the notes      are the beams that the sparks throw into the sky: each of the 2,060 has a pitch of his own.
//   the kicks      make the sparks and the torches swell; and they march and run on the beat.
// and the acts:
//   HILL           before dawn. Their fathers buried their swords here; a shield leans in the soil, and its spark wakes.
//   RISE           the drums come in, and in a gorge one torch after another is lit. A letter is sealed with wax. Where the music
//                  holds its breath all of it stands still.
//   HOST           the first drop: two thousand of them, out of the smoke with the sun behind it.
//   MARCH          along their wall of shields, and sixty more run down a gray hill to join them.
//   CRESCENT       another drop: shoulder to shoulder on a ridge, under a storm that is split by gold.
//   RAIN           the longest break: two hundred lie in the mud, and their commander kneels among them.
//   SUNBREAK       the music gets up again. The sun finds a way through, and the first sparks wake.
//   COUNT          the drop after it: with every hit of the drums more of them stand up.
//   DARK           the band stops: nothing but the sparks, and all of them are there.
//   NIGHT          through the woods, without a sound, to a city of earth, timber and thatch.
//   SUNRISE        the last drop: it is theirs. In double time it remembers what was before.
//   HOME           the hill again, in the morning.

uniform vec4 u_strokes[12];     // a beat for every kick, newest first: seconds since it began, how long it lasts, its weight (engine/src/wingbeat.rs)
// engine/src/muster.rs works these out:
uniform vec4 u_act;             // which part of the story, seconds since it began, seconds it lasts, how much the music holds its breath
uniform vec4 u_beat;            // beats since it began, their pace a second; how far its hits have counted, 0 .. 1, the pace of that
uniform vec4 u_heard;           // how much of its sound has been heard, 0 .. 1, the pace of that; the part before it and the one after, -1: none

const int HILL = 0, RISE = 1, HOST = 2, MARCH = 3, CRESCENT = 4, RAIN = 5, SUNBREAK = 6, COUNT = 7, DARK = 8, NIGHT = 9, SUNRISE = 10, HOME = 11;

#define NIL int(min(u_dt, 0.0))                                             // nought; but the compiler cannot know, so it does not write out every turn of a loop
float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }
float ease(float x){ return smoothstep(0.0, 1.0, x); }
vec2 dirOf(float a){ return vec2(cos(a), sin(a)); }
float n3(vec3 p){ vec3 i = floor(p), f = p - i; f = f * f * (3.0 - 2.0 * f); return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).r; }
vec2 n32(vec3 p){ vec3 i = floor(p), f = p - i; f = f * f * (3.0 - 2.0 * f); return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).rg; }
float f3(vec3 p, int n){ float a = 0.5, s = 0.0, w = 0.0; for(int i = 0; i < n; i++){ s += a * n3(p); w += a; p = p * 2.03 + vec3(17.1, 3.7, 9.3); a *= 0.5; } return s / w; }
const mat3 TURN = mat3(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
vec3 dye(vec3 c){ return c / max(0.03, 0.80 * max(c.r, max(c.g, c.b)) + 0.50 * luma(c)); }
float within(){ return u_time - u_dt * round(u_time / u_dt); }          // where this sub-frame is in its frame, seconds

int AS = -1; float ASAT = 0.0, ASLONG = 1.0; bool MOTHERS = false;                               // another part that is remembered in this one: which, where in it, and how long it lasts
int act(){ return AS >= 0 ? AS : int(u_act.x + 0.5); }
float since(){ return AS >= 0 ? ASAT : max(u_act.y + within(), 0.0); }     // seconds, of this act
float lasts(){ return AS >= 0 ? ASLONG : max(u_act.z, 1.0); }
float beats(){ return AS >= 0 ? 34.0 : max(u_beat.x + u_beat.y * within(), 0.0); }
float counted(){ return AS >= 0 ? 1.0 : sat(u_beat.z + u_beat.w * within()); }
float heard(){ return AS >= 0 ? 1.0 : sat(u_heard.x + u_heard.y * within()); }

vec3 EMBER_ = vec3(0.0), GOLD_ = vec3(0.0), ICE_ = vec3(0.0), NIGHT_ = vec3(0.0);
void lights(){ EMBER_ = dye(mix(C_MID, C_HI, 0.35)); GOLD_ = mix(dye(C_HI), dye(C_HOT), 0.25); ICE_ = dye(C_HOT); NIGHT_ = dye(mix(C_LOW, C_HOT, 0.18)); }
vec3 emberlight(){ return EMBER_; }
vec3 goldlight(){ return GOLD_; }
vec3 icelight(){ return ICE_; }                                           // what burns in the heart of a shield
vec3 nightlight(){ return NIGHT_; }

// The last kicks, as one swell that rises at once and falls.
float kicked(float falls){ float b = 0.0; for(int i = 0; i < 3; i++){ float a = u_strokes[i].x + within(); b = max(b, u_strokes[i].z * smoothstep(-0.012, 0.020, a) * exp(-max(a, 0.0) / falls)); } return b; }

// ------------------------------------------------------------------------------------------------ where it is seen from
vec3 EYE = vec3(0.0), AHEAD = vec3(0.0, 0.0, 1.0), RIGHT = vec3(1.0, 0.0, 0.0), UP = vec3(0.0, 1.0, 0.0);
float FOC = 1.5;
void look(vec3 eye, vec3 at, float roll, float foc){
    EYE = eye; FOC = foc; AHEAD = normalize(at - eye);
    RIGHT = normalize(cross(vec3(sin(roll), cos(roll), 0.0), AHEAD)); UP = cross(AHEAD, RIGHT);
}
vec3 onto(vec3 P){ vec3 d = P - EYE; float z = dot(d, AHEAD); return vec3(FOC * vec2(dot(d, RIGHT), dot(d, UP)) / max(z, 0.02), z); }      // where on the picture, and how far
vec3 way(vec2 p){ return normalize(p.x * RIGHT + p.y * UP + FOC * AHEAD); }

// ------------------------------------------------------------------------------------------------ the light of each part
vec3 SUN = vec3(0.0, 1.0, 0.0), SUNC = vec3(0.0), AMB = vec3(0.0);       // the way to the moon or the sun, its color, and what comes from all of the sky
float DAWN = 0.0;                                                         // 0 night .. 1 the sun is up
float SPARK = 0.0;                                                        // how brightly the hero's shield burns
float LIT = 1.0;                                                          // how much of all this light there is: less where one part goes into the next
int SET = 0;                                                              // which place this is
const int S_HILL = 0, S_CANYON = 1, S_FIELD = 2, S_WALL = 3, S_RIDGE = 4, S_VALLEY = 5, S_CITY = 6, S_PASS = 7, S_LETTER = 8;

// ------------------------------------------------------------------------------------------------ the shield
// In its own measure: about as wide as 0.83 and as high as 1.25, its heart at the middle. Every son carries one of these.
float smax(float a, float b, float k){ float h = max(k - abs(a - b), 0.0) / k; return max(a, b) + h * h * k * 0.25; }
float outline(vec2 q){                                                      // how far outside its edge
    q.x = abs(q.x);
    float side = length(q - vec2(-1.105, 0.10)) - 1.520;                    // long sides, that lean in toward its foot
    float top = max(q.y - 0.520, dot(q, vec2(0.640, 0.768)) - 0.500);
    float foot = dot(q, vec2(0.62, -0.785)) - 0.635;
    return smax(smax(side, top, 0.025), foot, 0.10);
}
const int PLATE = 0, LEATHER = 1, RIM = 2, GLASS = 3, PIT = 4;
float OWN = 0.0;                                                          // whose it is: no two have taken the same blows
const float RING = 0.165;                                                   // the bronze ring round its heart
float cord(float x, float w){ x = clamp(x / w, -1.0, 1.0); return sqrt(1.0 - x * x); }
// The sign they carry, the sun coming up: how far a place is from its lines.
float sunUp(vec2 e){
    float r = length(e), k = abs(fract(atan(e.x, e.y) / 0.62 + 0.5) - 0.5) * 0.62 * r;
    return min(min(min(abs(r - 0.094) - 0.001, max(abs(r - 0.036), -e.y)), max(abs(e.y) - 0.001, abs(e.x) - 0.082)), max(k, max(abs(r - 0.062) - 0.013, -e.y)));
}
// What stands out of its plate at q, and what that is made of. d: outline(q); fine: how small a thing is still seen.
float relief(vec2 q, float d, float fine, out int m){
    m = PLATE;
    float r = length(q), h = 0.0;
    // blows it has taken
    float n = n3(vec3(q * 4.3, 7.0 * u_seed + 37.0 * OWN));
    h -= 0.030 * smoothstep(0.60, 0.92, n) + 0.010 * (n3(vec3(q * 11.0, 3.0)) - 0.5);
    if(d < -0.06){
        float s = 1.0;
        s = min(s, sdSeg(q, vec2(-0.30, 0.30), vec2(-0.16, 0.12)));  s = min(s, sdSeg(q, vec2(0.16, 0.34), vec2(0.27, 0.19)));
        s = min(s, sdSeg(q, vec2(-0.27, -0.10), vec2(-0.15, -0.31))); s = min(s, sdSeg(q, vec2(0.13, -0.12), vec2(0.24, -0.30)));
        s = min(s, sdSeg(q, vec2(-0.12, -0.36), vec2(-0.05, -0.47)));
        s += 0.007 * n3(vec3(q * 24.0, 2.0)) + 0.003 * n3(vec3(q * 80.0, 2.0));                 // cuts, none of them clean
        h -= 0.006 * smoothstep(0.0095, 0.002, s) - 0.002 * bell((s - 0.012) / 0.005); if(s < 0.006) m = PIT;
        float hole = min(length((q - vec2(0.245, 0.235)) * vec2(1.0, 0.75)), min(length((q - vec2(-0.215, 0.155)) * vec2(0.8, 1.1)), length((q - vec2(0.15, -0.345)) * vec2(1.1, 0.8))));
        hole += 0.016 * (n3(vec3(q * 60.0, 1.0)) - 0.5);
        h += 0.014 * bell((hole - 0.034) / 0.010);
        if(hole < 0.026){ h = -0.045; m = PIT; }
    }
    // a sign cut into it: the sun coming up
    vec2 e = q - vec2(0.0, 0.315);
    if(length(e) < 0.13){
        h -= 0.009 * smoothstep(0.0075, 0.0025, sunUp(e));
    }
    // three leather bands
    float band = min(q.y > 0.0 ? 1.0 : abs(q.x + 0.006 * sin(17.0 * q.y)), abs(q.y - (q.x > 0.0 ? 0.42 * (q.x - RING) : 0.0) - 0.004 * sin(21.0 * q.x)));
    if(band < 0.043 && r > RING && d < -0.02){ h = 0.012 * smoothstep(0.043, 0.036, band) - 0.004 * smoothstep(0.030, 0.026, band) + 0.002 * (n3(vec3(q * 90.0, 5.0)) - 0.5); m = LEATHER; }
    // the rim
    if(d > -0.068){ float k = smoothstep(-0.068, -0.058, d); h = mix(h, 0.012 + 0.012 * cord(d + 0.030, 0.034), k); if(k > 0.4) m = RIM; }
    // and what it is lashed on with
    float a = atan(q.x, q.y);
    const float AT[8] = float[8](-0.55, 0.42, 1.28, -1.55, -1.98, -2.42, 2.05, 2.62);
    for(int i = 0; i < 8; i++){
        float x = (mod(a - AT[i] + PI, TAU) - PI) * r, w = i == 3 ? 0.060 : 0.036;
        x += 0.10 * (d + 0.03) * (hash11(float(i) + 3.0) - 0.5) * 4.0;
        if(abs(x) < w && d > -0.092){ h = max(h, 0.026 + 0.009 * abs(sin(x * PI / 0.024)) * smoothstep(w, w - 0.012, abs(x)) - 0.10 * max(-d - 0.070, 0.0)); m = LEATHER; }
    }
    // rivets
    if(d > -0.10 && d < -0.03 && m != LEATHER){
        float k = floor(a / 0.262 + 0.5) * 0.262; vec2 u = dirOf(PI * 0.5 - k);
        // the place on the rim's middle at that angle
        float lo = 0.2, hi = 0.9; for(int i = 0; i < 6; i++){ float c = 0.5 * (lo + hi); if(outline(u * c) < -0.031) lo = c; else hi = c; }
        float s = length(q - u * lo);
        if(s < 0.013) h = max(h, 0.020 + 0.014 * cord(s, 0.013));
    }
    // the ring round its heart
    if(r < RING + 0.012){
        float k = smoothstep(RING + 0.012, RING, r);
        h = mix(h, 0.030 + 0.007 * cord(r - 0.5 * (RING + 0.118), 0.5 * (RING - 0.118)), k); if(k > 0.4) m = RIM;
        float b = floor(a / 0.6283 + 0.5) * 0.6283, s = length(q - 0.143 * dirOf(PI * 0.5 - b));
        if(s < 0.0105) h = max(h, 0.034 + 0.011 * cord(s, 0.0105));
        if(r < 0.117){ h = 0.018 + 0.040 * cord(r, 0.122); m = GLASS; }
    }
    return h;
}
// It is bowed, as they are.
float bow(vec2 q){ return -0.30 * q.x * q.x - 0.07 * q.y * q.y; }

// The light in its heart: how bright at q, 1 at the rim of its glass. star: how sharp it is.
vec3 spark(vec2 q, float on, float t){
    float r = length(q), a = atan(q.y, q.x);
    vec3 ice = icelight(), gold = goldlight();
    float turn = n3(vec3(3.0 * dirOf(a + 2.2 * r - 0.5 * t) * (0.4 + r), 2.4 * r - 0.35 * t));
    float veil = n3(vec3(5.0 * dirOf(a - 3.0 * r + 0.3 * t) * (0.3 + r), 4.0 + 0.2 * t));
    vec3 c = ice * vec3(0.35, 0.75, 1.0) * (0.10 + 0.55 * smoothstep(0.30, 0.95, r) * (0.5 + veil));
    c += gold * 0.9 * smoothstep(0.52, 0.80, turn) * smoothstep(1.0, 0.45, r);
    float rays = exp(-abs(q.x) / 0.030) * exp(-abs(q.y) / 0.55) + 0.6 * exp(-abs(q.y) / 0.024) * exp(-abs(q.x) / 0.36);
    c += (ice + 0.6) * (5.0 * exp(-r / 0.085) + 1.1 * exp(-r / 0.26) + 1.6 * rays);
    return c * on;
}
vec3 gleam(vec3 n, vec3 v, vec3 l, float rough){ vec3 h = normalize(l + v); float a = rough * rough, k = sq(max(dot(n, h), 0.0)) * (a * a - 1.0) + 1.0; return vec3(a * a / (PI * k * k) * max(dot(n, l), 0.0) / (0.25 + 4.0 * sq(max(dot(l, h), 0.1)))); }
// How a place of it looks, all in its own measure: z off its bowed face, the way it faces, the way to us, to the sun and to a fill light,
// how high it stands out, of what, whether it is the front, and how its heart burns.
vec3 plateBase = vec3(0.0);
vec3 plateLit(vec2 q, float z, vec3 n, vec3 v, vec3 L, vec3 F, float h, int m, float front, float on, float t){
    float grime = f3(TURN * vec3(q * 6.0, 2.0 + 40.0 * OWN), 4), fine = 0.6 * n3(TURN * vec3(q * 60.0, 4.0)) + 0.4 * n3(TURN * vec3(q.yx * 131.0, 9.0)), streak = n3(vec3(q.x * 90.0 + 30.0 * q.y, q.y * 9.0, 6.0));
    vec3 bronze = 0.26 * mix(emberlight(), vec3(0.75), 0.12) * vec3(1.0, 0.88, 0.76), green = 0.155 * mix(dye(C_LOW), vec3(0.8), 0.55);
    vec3 base; float shine = 0.0, rough = 0.42;
    if(m == LEATHER){ base = 0.105 * emberlight() * vec3(1.0, 0.62, 0.42) * (0.45 + 0.9 * fine) * (0.6 + 0.7 * grime); rough = 0.70; shine = 0.10; }
    else if(m == PIT){ base = 0.015 * emberlight(); rough = 0.9; }
    else {
        base = mix(bronze, green, smoothstep(0.42, 0.66, grime) * (m == RIM ? 0.55 : 0.85)) * (0.45 + 0.75 * fine) * (0.65 + 0.7 * streak);
        base *= mix(1.0, 0.45, smoothstep(0.55, 0.30, grime)); shine = m == RIM ? 1.0 : 0.62; rough = mix(0.30, 0.55, grime);
    }
    base *= mix(0.45, 1.0, front); plateBase = base;
    float ao = 0.45 + 0.55 * smoothstep(-0.03, 0.02, h);
    vec3 c = base * AMB * (0.9 + 0.7 * n.y) * ao * 2.0, tint = mix(vec3(1.0), base / max(luma(base), 1e-3), 0.65);
    c += (base * max(dot(n, L), 0.0) + shine * 0.16 * tint * gleam(n, v, L, rough)) * SUNC * 1.7;
    // the sky's edge on it
    c += shine * tint * (AMB * 2.0 + 0.06 * SUNC) * pow(1.0 - max(dot(n, v), 0.0), 3.0) * ao;
    // a cold light over our shoulder, so that its face can be read by night
    c += (base * max(dot(n, F), 0.0) + shine * 0.10 * tint * gleam(n, v, F, rough)) * nightlight() * mix(0.16, 0.05, DAWN);
    // what its own heart throws on it
    vec3 to = vec3(0.0, 0.02, 0.17) - vec3(q, z); float dd = dot(to, to); to /= sqrt(dd);
    vec3 warm = mix(goldlight(), icelight(), 0.30 + 0.35 * smoothstep(0.30, 0.0, length(q)));
    if(m != GLASS) return c + (base * 2.3 * max(dot(n, to) + 0.10, 0.0) + shine * 0.34 * tint * gleam(n, v, to, rough + 0.08)) * warm * on * (0.075 / (0.030 + dd)) * front;
    vec2 u = q / 0.117; vec3 r = reflect(-v, n);
    c = 0.03 * C_LOW + 0.9 * spark(u * (1.0 - 0.15 * dot(u, u)) + 0.06 * v.xy, on, t);
    return c + (0.5 * AMB + SUNC * 0.10) * pow(1.0 - max(dot(n, v), 0.0), 3.0) + SUNC * 0.7 * pow(max(dot(r, L), 0.0), 60.0) + nightlight() * 0.35 * pow(max(dot(r, F), 0.0), 90.0);
}

// ------------------------------------------------------------------------------------------------ the hill

const vec3 HERO = vec3(-0.80, 0.56, 3.05);                                // the heart of the shield on the hill
mat3 heroTurn(){                                                          // its own directions: across, up, and out of its face
    vec3 n = normalize(vec3(0.26, 0.17, -1.0)), u = normalize(cross(n, vec3(0.16, 1.0, 0.0)));
    return mat3(u, cross(u, n), n);
}
const float HEROS = 1.0;

void hillView(){
    float t = since(), k = sat(t / lasts());
    DAWN = act() == HOME ? 1.0 : 0.0;
    float go = act() == HOME ? 0.0 : mix(k, ease(k), 0.6);
    vec3 eye = mix(vec3(0.0, 0.50, 0.0), vec3(-0.34, 0.66, 1.42), go), at = mix(vec3(0.10, 0.70, 6.0), vec3(-0.16, 0.92, 6.0), go);
    eye += 0.006 * vec3(sin(0.43 * u_time), sin(0.31 * u_time + 1.0), 0.0) * (1.0 - DAWN);
    if(MOTHERS){ eye = vec3(5.6 + 0.10 * t, 4.15, 18.4); at = vec3(9.2 + 0.10 * t, 5.55, 27.6); }       // those who stayed at home, on their own hill
    look(eye, at, 0.0, 1.5);
    if(act() == HILL) LIT = ease(t / 0.8) * (1.0 - ease((t - lasts() + 0.8) / 0.8)); else if(AS < 0) LIT = 1.0 - 0.94 * ease((t - lasts() + 7.0) / 6.5);
    if(DAWN > 0.5){
        SUN = normalize(vec3(0.34, 0.135, 0.93)); SUNC = 2.6 * goldlight(); AMB = 0.16 * emberlight() + 0.30 * C_LOW;
        SPARK = 0.55 + 0.25 * smoothstep(0.2, 0.9, u_level);
    } else {
        SUN = normalize(vec3(0.62, 0.40, 0.68)); SUNC = 0.50 * nightlight(); AMB = 0.20 * C_LOW + 0.5 * C_BG;
        SPARK = smoothstep(5.5, 9.5, t) * (0.40 + 0.75 * smoothstep(0.15, 0.95, u_level)) * mix(0.75, 1.25, k) + 0.04;
    }
}

#ifndef WF_RIBBON
// ------------------------------------------------------------------------------------------------ the hill
vec3 plates(vec2 q){                                                      // dried clay: how far from the nearest crack, and which plate it is
    vec2 i = floor(q), f = q - i, id = vec2(0.0); float a = 9.0, b = 9.0;
    for(int y = -1; y <= 1; y++) for(int x = -1; x <= 1; x++){
        vec2 g = vec2(x, y); float d = length(g + 0.12 + 0.76 * hash22(i + g) - f);
        if(d < a){ b = a; a = d; id = i + g; } else if(d < b) b = d;
    }
    return vec3(b - a, id);
}
#endif
const vec4 HILTS[6] = vec4[6](vec4(0.10, 4.42, 0.20, 0.10), vec4(-0.93, 1.42, 0.42, 0.10), vec4(-0.40, 1.96, -0.26, 0.22), vec4(-1.46, 2.25, 0.16, -0.15), vec4(-0.60, 1.40, -0.62, 0.10), vec4(-1.52, 1.62, -0.30, 0.12));     // where, and how they lean
const float DEEP[6] = float[6](0.02, 0.00, 0.03, 0.05, 0.125, 0.09);            // how much farther into the ground than to its guard
float hillLand(vec2 x, int fine){
    float z = x.y, up = smoothstep(5.0, 27.0, z) * (1.0 - 0.8 * smoothstep(29.0, 60.0, z));
    float high = 2.0 + 3.1 * smoothstep(-13.0, 15.0, x.x) - 1.5 * smoothstep(17.0, 36.0, x.x) + 1.0 * (n3(vec3(0.10 * x.x, 3.0, 0.5)) - 0.5);
    float h = up * (high + 0.8 * (n3(vec3(0.16 * x, 2.0)) - 0.5));
    h += (0.05 + 0.25 * up) * (n3(vec3(0.75 * x, 5.0)) - 0.5) * smoothstep(1.0, 6.0, z);
    if(fine > 0){
        vec2 d = x - HERO.xz + vec2(0.0, 0.10);
        h += 0.11 * exp(-dot(d, d) / 0.20) * (0.6 + 0.8 * n3(vec3(9.0 * x, 1.0)));
        h += 0.020 * (n3(vec3(4.3 * x, 8.0)) - 0.5) + 0.010 * (n3(vec3(13.0 * x, 9.0)) - 0.5);
        if(z < 5.5) for(int i = 0; i < 6; i++){ d = x - HILTS[i].xy; h += 0.052 * exp(-dot(d, d) / 0.0075) * (0.35 + 0.8 * n3(vec3(26.0 * x, 2.0)) + 0.5 * n3(vec3(61.0 * x, 4.0))); }
    }
    return h;
}
// It never changes, and a ray asks for it at every step, so it is drawn once: x from afar, y near by. As it is seen from where the
// eye goes, the farther the coarser. What is not on it is worked out.
uniform sampler2D u_map0;
#ifdef WF_MAP
vec2 map(vec2 uv){ float z = 0.7 * exp(4.5 * uv.y); vec2 x = vec2(3.0 * (uv.x - 0.5) * z, z - 1.6); return 0.125 * (1.0 + vec2(hillLand(x, 0), hillLand(x, 1))); }
#endif
float hillAt(vec2 x, int fine){
    float z = max(x.y + 1.6, 0.01); vec2 uv = vec2(x.x / (3.0 * z) + 0.5, log(z / 0.7) / 4.5);
    if(any(greaterThan(abs(uv - 0.5), vec2(0.499)))) return hillLand(x, fine);
    vec2 h = 8.0 * textureLod(u_map0, uv, 0.0).rg - 1.0; return fine > 0 ? h.y : h.x;
}
// Where the hero's shield stands before what is behind it.
float heroHides(vec2 p){
    mat3 T = heroTurn(); vec3 o = (EYE - HERO) * T / HEROS, d = way(p) * T;
    if(d.z > -0.01) return 0.0;
    return smoothstep(0.004, -0.004, outline(o.xy - d.xy * o.z / d.z));
}

// ------------------------------------------------------------------------------------------------ the plateau
// Forty companies of fifty, eight deep, come toward us out of the smoke, and the sun is behind it. They stay where they are here and
// the ground goes by under them.
const float FILE = 1.12, RANK = 1.75, GAPX = 2.3, GAPZ = 2.6, PACE = 1.47;     // metres between them, between companies, and what they walk in a second
const float COX = 10.0 * FILE + GAPX, COZ = 5.0 * RANK + GAPZ;
float dust = 0.0;                                                         // how thick the air is with it: how much a metre hides
vec3 keyed(vec3 a, vec3 b, float t, float from, float to){ return mix(a, b, ease((t - from) / (to - from))); }
void fieldView(){
    float t = since(), T = lasts(), x = t / T, left = T - t;
    // thrown back and up from the first of them, along their front, and then over their heads into the light
    float go = 1.0 - pow(1.0 - sat(t / 4.4), 3.2);
    vec3 eye = mix(vec3(-1.55, 1.02, -3.4), vec3(-9.0, 5.4, -15.5), go), at = mix(vec3(0.5, 1.72, 6.0), vec3(3.0, 1.2, 26.0), go);
    eye = keyed(eye, vec3(5.0, 4.3, -10.5), x, 0.10, 0.42); at = keyed(at, vec3(-1.0, 1.6, 26.0), x, 0.10, 0.42);
    eye = keyed(eye, vec3(9.5, 5.2, 24.0), x, 0.34, 0.74); at = keyed(at, vec3(-3.0, 2.6, 62.0), x, 0.36, 0.74);
    eye = keyed(eye, vec3(-3.0, 8.6, 30.0), x, 0.66, 1.0); at = keyed(at, vec3(-6.0, 1.5, 66.0), x, 0.68, 1.0);
    float down = ease((2.4 - left) / 2.4); eye.y = mix(eye.y, 3.0, down * down);
    eye += 0.02 * vec3(sin(1.7 * u_time), sin(2.3 * u_time + 1.0), 0.0);
    look(eye, at, 0.06 * (1.0 - go) + 0.05 * sin(TAU * x), mix(1.20, 1.50, go));
    SUN = normalize(vec3(-0.26, 0.19, 0.93)); SUNC = 2.4 * mix(goldlight(), emberlight(), 0.40); AMB = 0.085 * emberlight() + 0.20 * C_LOW;
    dust = mix(0.0100, 0.11, ease((1.5 - left) / 1.5));
    SPARK = 1.0;
}
// What stands before a place t metres off, the way D: smoke that lies near the ground. rgb its light, a how much of it.
vec4 fieldAir(vec3 D, float t){
    const float FALL = 1.0 / 9.0;
    float y = D.y * FALL, k = dust * exp(-max(EYE.y, 0.0) * FALL) * (abs(y * t) < 1e-3 ? t : (1.0 - exp(-clamp(y * t, -30.0, 30.0))) / y);
    float m = max(dot(D, SUN), 0.0);
    vec3 c = mix(0.10 * emberlight() + 0.03 * C_LOW, 0.55 * emberlight() + 0.10 * goldlight(), pow(m, 6.0)) + goldlight() * (0.70 * pow(m, 40.0) + 0.9 * pow(m, 300.0));
    return vec4(c * (1.0 + 0.25 * kicked(0.25) * u_big), 1.0 - exp(-max(k, 0.0)));
}
float fieldFront(float x, float co, float row){ return 0.17 * abs(x) + 2.2 * (hash21(vec2(co, row) + 9.0) - 0.5); }      // a wedge, and no company quite in line
vec2 fieldPlace(int i, out int file, out int rank, out float own){         // where one stands: the 1,999th is in the first rank
    rank = i / 50; file = i - 50 * rank; own = hash21(vec2(rank, file) + 3.0);
    vec2 h = hash22(vec2(file, rank) + 17.0) - 0.5; float co = floor(float(file) / 10.0), row = floor(float(rank) / 5.0);
    float x = (co - 2.0) * COX + (mod(float(file), 10.0) - 4.5) * FILE + 0.34 * h.x;
    return vec2(x, row * COZ + mod(float(rank), 5.0) * RANK + 0.34 * h.y + fieldFront(x, co, row));
}
// What one of them hears: the files are pitches, and each rank hears it a little later than the one before it.
float fieldNote(float file, float rank, float own){
    float s = specSoft(0.03 + 0.92 * (file + 0.5) / 50.0, 0.060 * rank / 4.267, 1.6);
    return s * s * (0.75 + 0.5 * own);
}
float fieldKick(float z){ float k = 0.0; for(int i = 0; i < 6; i++){ float a = u_strokes[i].x + within(); k += u_strokes[i].z * bell((z + 3.0 - 34.0 * a) / (3.0 + 9.0 * a)) * exp(-a / 1.6) * smoothstep(-0.01, 0.03, a); } return min(k, 1.3); }

// ------------------------------------------------------------------------------------------------ the shield wall
// Eight abreast they pass us in the dust, 250 deep, and we run along it to its head. There sixty more come down a gray hill to join them.
// Its first men are at x = 0, the last at 312; they walk toward -x, and the land goes by under them.
const float DEEP_ = 1.25, WIDE_ = 1.12;                                   // metres between them along the column, and across it
float gone(){ return PACE * since(); }                                    // how far they have walked
float wallLand(vec2 x){                                                   // the hill they come from
    float g = x.x - gone(), z = x.y, up = smoothstep(9.0, 33.0, z) * smoothstep(52.0, -48.0, g);
    return up * (15.0 + 6.0 * (n3(vec3(0.06 * g, 0.06 * z, 3.0)) - 0.5)) + up * 2.6 * (n3(vec3(0.23 * g, 0.23 * z, 5.0)) - 0.5) + smoothstep(9.0, 20.0, z) * 0.7 * (n3(vec3(0.35 * g, 0.35 * z, 7.0)) - 0.5);
}
void wallView(){
    float t = since(), T = lasts(), x = t / T, left = T - t;
    // along the wall, then round to the hill, and at last before its head, where one sees all of it
    vec3 eye = vec3(66.0 - 104.0 * x, 1.24, -4.1), at = eye + vec3(-3.2, 0.06, 6.0);
    eye = keyed(eye, vec3(1.5, 1.55, -5.4), x, 0.36, 0.52); at = keyed(at, vec3(-13.5, 5.2, 20.0), x, 0.44, 0.53);
    eye = keyed(eye, vec3(-9.0, 1.45, -5.2), x, 0.52, 0.74); at = keyed(at, vec3(-15.5, 3.4, 16.0), x, 0.55, 0.68);
    eye = keyed(eye, vec3(-15.5, 1.75, -1.2), x, 0.70, 1.0); at = keyed(at, vec3(3.0, 1.55, 6.8), x, 0.675, 0.80);
    float hand = 0.012;                                                   // held in the hand
    eye += hand * vec3(sin(7.1 * u_time) + sin(4.3 * u_time + 1.0), 1.6 * sin(PI * beats()) + sin(5.3 * u_time + 2.0), 0.0);
    look(eye, at, 0.02 * sin(1.9 * u_time) - 0.06 * bell((x - 0.485) / 0.04) + 0.05 * bell((x - 0.73) / 0.05), mix(1.40, 1.78, smoothstep(0.45, 0.58, x)));
    SUN = normalize(vec3(-0.50, 0.40, 0.70)); SUNC = 2.9 * mix(goldlight(), vec3(1.0), 0.18); AMB = 0.17 * mix(emberlight(), vec3(0.8), 0.25) + 0.16 * C_LOW;
    dust = 0.026 - 0.018 * smoothstep(0.45, 0.52, x) * (1.0 - smoothstep(0.70, 0.82, x)) + 0.10 * ease((0.9 - t) / 0.9) + 0.09 * ease((1.0 - left) / 1.0); SPARK = 1.0;
}
vec4 wallAir(vec3 D, float t){                                            // ochre, and gray before the hill
    const float FALL = 1.0 / 7.0;
    float y = D.y * FALL, k = dust * exp(-max(EYE.y, 0.0) * FALL) * (abs(y * t) < 1e-3 ? t : (1.0 - exp(-clamp(y * t, -30.0, 30.0))) / y), m = max(dot(D, SUN), 0.0);
    vec3 c = 0.17 * mix(emberlight(), goldlight(), 0.30) + 0.02 * dye(C_LOW) + (0.42 * goldlight() + 0.15 * emberlight()) * pow(m, 4.0) + 0.5 * goldlight() * pow(m, 30.0);
    float gray = smoothstep(0.05, -0.55, D.x) * smoothstep(16.0, 40.0, t); c = mix(c, vec3(0.16) + 0.06 * dye(C_LOW) + 0.06 * goldlight(), 0.75 * gray);
    return vec4(c, 1.0 - exp(-max(k, 0.0)));
}

// ------------------------------------------------------------------------------------------------ the crescent
// 2,060 of them shoulder to shoulder on a ridge of stone that bends round us, five deep, high over a sea of mist; behind them is the storm,
// split by gold.
const float BOW = 66.0, STEP = 1.15, RISE_ = 0.34, ARC = 1.66;             // its first row's radius, from row to row, how much higher each stands, and how far round it goes to either side
const int ROW = 412;
float ridgeTop(float a){ return 2.6 * (n3(vec3(2.1 * a + 7.0, 1.0, 3.0)) - 0.5) + 1.2 * (n3(vec3(6.3 * a + 7.0, 4.0, 3.0)) - 0.5); }      // it is no wall built by men
float ridgeLand(vec2 x, int fine){
    float r = length(x), a = atan(x.x, x.y), rough = n3(vec3(11.0 * a, 0.4 * r, 4.0)), crag = n3(vec3(31.0 * a, 1.0, 9.0));
    float top = ridgeTop(a) + RISE_ * clamp((r - BOW) / STEP, -1.0, 5.0) + 0.5 * (rough - 0.5) * smoothstep(5.5, 7.0, r - BOW);
    float in_ = r - (BOW - 0.9 - 1.6 * rough * crag), out_ = (BOW + 6.2 + 5.0 * crag) - r, end = (ARC + 0.05 - abs(a)) * BOW, d = min(min(in_, out_), end);
    // it falls away in ledges
    float down = max(-d, 0.0), ledge = 5.5 * floor(down / 1.9 + rough) + 5.5 * smoothstep(0.55, 1.0, fract(down / 1.9 + rough));
    float h = top - mix(down * 2.6, ledge, 0.6) * (0.8 + 0.5 * crag);
    if(fine > 0) h += 0.12 * (n3(vec3(1.3 * x, 5.0)) - 0.5) + 0.06 * (n3(vec3(4.1 * x, 6.0)) - 0.5);
    return max(h, -30.0);
}
vec3 bowed(float a, float r, float y){ return vec3(r * sin(a), y, r * cos(a)); }
void ridgeView(){
    float t = since(), T = lasts(), x = t / T, left = T - t, go = 1.0 - pow(1.0 - sat(t / 6.0), 2.4);
    // from before the feet of the first ones, up, along the bow of them, and out over the deep
    vec3 eye = mix(bowed(-1.24, 61.5, 0.9), bowed(-1.22, 55.0, 6.2), go), at = mix(bowed(-1.02, 66.0, 1.9), bowed(-0.62, 66.0, 2.2), go);
    eye = keyed(eye, bowed(-0.92, 57.5, 4.6), x, 0.14, 0.52); at = keyed(at, bowed(-0.20, 66.0, 2.6), x, 0.14, 0.50);
    eye = keyed(eye, bowed(-1.05, 44.0, 17.0), x, 0.46, 1.0); at = keyed(at, bowed(0.02, 64.0, -1.0), x, 0.50, 0.96);
    look(eye, at, -0.05 + 0.05 * sin(TAU * x + 0.6), mix(1.25, 1.55, go));
    SUN = normalize(vec3(0.30, 0.040, 0.95)); SUNC = 2.2 * mix(goldlight(), emberlight(), 0.45); AMB = 0.17 * C_LOW + 0.030 * emberlight() + 0.02;
    dust = 0.0036 + 0.05 * ease((0.7 - t) / 0.7); SPARK = 1.0;
}
vec4 ridgeAir(vec3 D, float t){
    float m = max(dot(D, SUN), 0.0), k = dust * t;
    vec3 c = 0.12 * C_LOW + 0.03 * emberlight() + (0.32 * emberlight() + 0.10 * goldlight()) * pow(m, 6.0) + 0.5 * goldlight() * pow(m, 70.0);
    return vec4(c, 1.0 - exp(-k));
}

// ------------------------------------------------------------------------------------------------ the pass
// A gorge at dusk. Down both its sides they stand, and light their torches one after another, faster than we run.
const float LEDGE = 2.65;                                                 // a path along its walls, so high over the ground
const int TORCHES = 30; const float APART = 4.4;
float frozen(){ float T = lasts(); return min(since(), 0.945 * T); }      // at its last breath the picture stands still
float winds(float z){ return 4.6 * sin(0.057 * z + 0.4) + 1.9 * sin(0.139 * z + 2.0); }
float gorge(float y, float z, float side){                                 // how far its wall is from its middle
    float w = 2.75 + 1.3 * n3(vec3(0.13 * z, 3.0 + 5.0 * side, 1.0)) + 0.16 * y, k = 0.42 * y + 0.7 * n3(vec3(0.10 * z, 2.0 * side, 4.0));
    w += 0.85 * smoothstep(LEDGE - 0.04, LEDGE + 0.04, y - 0.25 * (n3(vec3(0.12 * z, 7.0 + side, 2.0)) - 0.5));
    w += 0.42 * (floor(k) + smoothstep(0.50, 0.95, fract(k)));                               // ledges
    float path = 1.0 - 0.78 * bell((y - LEDGE + 0.15) / 0.9);                                // the path is smoother than the rock over it and under it
    return w + 1.7 * path * (n3(vec3(0.33 * z + 9.0 * side, 0.16 * y, 6.0)) - 0.5) + 0.7 * path * (n3(vec3(0.9 * z, 0.45 * y, 2.0 + 3.0 * side)) - 0.5);
}
float rimAt_(vec2 x){ return 28.5 + 5.0 * (n3(vec3(0.11 * x, 9.0)) - 0.5); }
float onRim(vec2 x){                                                      // the trees that stand up there: how high
    vec2 g = x / 3.6, c = floor(g - 0.5); float top = 0.0;
    for(int k = NIL; k < 4; k++){ vec2 i = c + vec2(k & 1, k >> 1), h = hash22(i + 600.0); float l = length(g - i - 0.5 - 0.5 * (h - 0.5)) / (0.44 + 0.16 * h.x); if(l < 1.0) top = max(top, (3.6 + 4.6 * h.y) * (h.x > 0.72 ? 1.25 * (1.0 - l) : sqrt(1.0 - l * l))); }
    return top;
}
float canyonWay(vec3 P, int fine){                                        // how far from its rock
    float side = P.x > winds(P.z) ? 1.0 : -1.0, w = gorge(P.y, P.z, side) - abs(P.x - winds(P.z));
    float floor_ = P.y - 0.30 * (n3(vec3(0.7 * P.xz, 5.0)) - 0.4) - 0.9 * smoothstep(1.4, 0.0, w) * n3(vec3(1.3 * P.xz, 7.0));
    if(fine > 0){ float b = n3(P * vec3(1.9, 3.7, 1.9)); w += 0.30 * (b - 0.5) + 0.13 * (n3(P * vec3(4.7, 8.0, 4.7)) - 0.5); floor_ -= 0.05 * n3(vec3(5.0 * P.xz, 1.0)); }
    float over = P.y - rimAt_(P.xz); if(over > -2.0 && over < 10.0 && w < 1.5) over -= onRim(P.xz) + 0.9 * (n3(P * vec3(1.5, 1.9, 1.5)) - 0.5);
    return min(max((over > -9.0 ? w - 0.8 * smoothstep(-2.0, 1.0, P.y - rimAt_(P.xz)) : w) * 0.62, over * 0.32), floor_ * 0.8);
}
float runs(float t){ float x = t / lasts(); return 2.0 + 96.0 * (0.30 * x + 0.70 * pow(x, 2.3)); }      // how far down it we are
vec3 torchAt(int i){ float z = 5.0 + APART * float(i), side = i % 2 == 0 ? -1.0 : 1.0; return vec3(winds(z) + side * (gorge(1.0, z, side) - 0.95), 0.05, z); }
float torchLit(int i){ float x = sat(counted() * 1.04) * float(TORCHES) - float(i), l = smoothstep(0.0, 0.9, x); return l * (1.0 + 1.3 * exp(-max(x, 0.0) / 0.7) * step(0.0, x)); }
// The place on the ledge that the picture's column X shows, so far in from its edge.
vec3 onLedge(float X, float in_, int fine){
    vec3 far_ = vec3(winds(EYE.z + 26.0), LEDGE, EYE.z + 26.0), P = far_; float side = X < onto(far_).x ? -1.0 : 1.0, a = 0.7, b = 26.0;
    for(int i = 0; i < fine; i++){ float m = 0.5 * (a + b), z = EYE.z + m; P = vec3(winds(z) + side * (gorge(LEDGE - 0.3, z, side) + in_), LEDGE, z); if((onto(P).x - X) * side > 0.0) a = m; else b = m; }
    return P;
}
float meterAt(){ return mix(-0.87, 0.87, progress()) * u_res.x / u_res.y; } // how far the song is, across the picture
vec3 RUNNER = vec3(0.0), TORCH_ = vec3(0.0), HOME_ = vec3(0.0); float RUNWAY = 0.0;                    // the one who carries their letter: where he is, his torch, the fire he runs to, and which way he goes
// He runs along the ledge there where his torch is in its column. If he comes so near that it would leave the picture, the camera looks up with him.
void followRunner(){
    float X = meterAt(), side = X < onto(vec3(winds(EYE.z + 26.0), LEDGE, EYE.z + 26.0)).x ? -1.0 : 1.0, a = 0.7, b = 26.0, up = 0.0; vec3 held = vec3(-0.3 * side, 2.0, 0.35);
    for(int i = NIL; i < 11; i++){
        float m = 0.5 * (a + b), z = EYE.z + m; RUNNER = vec3(winds(z) + side * (gorge(LEDGE - 0.3, z, side) + 0.36), LEDGE, z);
        vec3 d = RUNNER + held - EYE; float y = dot(d, UP), v = dot(d, AHEAD), over = atan(y + 0.26, v) - atan(0.84, FOC); up = 0.5 * (over + sqrt(over * over + 0.0016));
        if((FOC * dot(d, RIGHT) / max(v * cos(up) + y * sin(up), 0.02) - X) * side > 0.0) a = m; else b = m;
    }
    AHEAD = cos(up) * AHEAD + sin(up) * UP; UP = cross(AHEAD, RIGHT); TORCH_ = RUNNER + held; RUNWAY = atan(winds(RUNNER.z + 0.5) - winds(RUNNER.z - 0.5), 1.0) + 0.25;
}
void canyonView(){
    float t = frozen(), T = lasts(), z = runs(t), v = runs(t + 0.05) - runs(t - 0.05);
    vec3 eye = vec3(winds(z) + 0.35 * sin(0.21 * z), 0.62 + 0.35 * smoothstep(0.0, 0.3, t / T), z), at = vec3(0.6 * winds(z + 9.0) + 0.4 * winds(z + 5.0), 1.75, z + 8.0);
    eye += 0.018 * vec3(sin(9.1 * t) + sin(5.3 * t), 1.5 * sin(TAU * 1.12 * t), 0.0) * smoothstep(0.0, 0.5, t / T);
    look(eye, at, 0.10 * (winds(z + 5.0) - winds(z)) / 5.0 + 0.02 * sin(1.3 * t), 1.22 - 0.10 * smoothstep(0.5, 1.0, t / T));
    followRunner();
    SUN = normalize(vec3(0.2, 0.9, 0.45)); SUNC = 0.10 * mix(nightlight(), dye(C_LOW), 0.5); AMB = 0.20 * C_LOW + 0.006;
    dust = 0.010; SPARK = 0.6; LIT = ease(since() / 0.7) * (1.0 - ease((since() - 0.955 * T) / (0.035 * T)));
}
vec4 canyonAir(vec3 D, float t){ return vec4(0.20 * C_LOW + 0.022 * emberlight() * sat(counted() * 3.0), 1.0 - exp(-dust * t)); }

// ------------------------------------------------------------------------------------------------ the valley
// Rain on mud. Two hundred lie in it, a shield near us, and their commander kneels among them. Then the sun finds a way through.
const vec3 FALLEN = vec3(-0.66, 0.155, 2.45);                              // the heart of the shield that lies there
mat3 fallenTurn(){ vec3 n = normalize(vec3(0.10, 0.80, -0.60)), u = normalize(cross(n, vec3(-0.42, 0.25, 1.0))); return mat3(u, cross(u, n), n); }
const vec3 GRIEF = vec3(0.35, 0.0, 10.4);                                  // where he kneels
float WET = 0.0, OPEN = 0.0, BLACK = 0.0, FLOOD = 0.0;                    // rain; how far the storm has opened, 0 .. 1; how black it is; how the gold floods it
float lastFlood(){ return act() == NIGHT ? smoothstep(1.25, 0.55, since()) : act() == DARK ? smoothstep(0.80, 0.93, heard()) : 0.0; }
vec3 shot(int k){                                                          // where it is seen from while they are counted: from one to the next with every four beats
    const vec3 A[9] = vec3[9](vec3(-3.4, 0.75, 4.3), vec3(2.6, 0.95, 6.6), vec3(-7.4, 1.10, 10.6), vec3(0.9, 0.80, 7.0), vec3(5.6, 1.25, 13.0), vec3(-1.6, 1.15, 14.0), vec3(3.2, 1.45, 9.0), vec3(-3.6, 1.7, 8.0), vec3(-3.0, 2.3, 2.0));
    return A[clamp(k, 0, 8)];
}
void valleyView(){
    int a = act(); float t = since(), T = lasts(), x = t / T, tremble = 0.0; vec3 eye, at; float foc = 1.5, roll = 0.0;
    vec3 slate = 0.62 * mix(vec3(luma(C_LOW)), C_LOW, 0.45) + 0.012;
    if(a == RAIN){
        eye = mix(vec3(0.05, 0.50, 0.15), vec3(0.95, 0.86, 6.0), 0.75 * ease(x) + 0.25 * x); at = mix(vec3(-0.18, 0.40, 5.0), vec3(1.05, 0.62, 10.6), ease(x * 1.15)); tremble = 0.007; foc = mix(1.40, 1.75, ease(x));
        SUN = normalize(vec3(-0.25, 0.62, 0.75)); SUNC = 0.95 * slate; AMB = 0.62 * slate; WET = 1.0; dust = 0.034;
        SPARK = 0.60 * smoothstep(0.44, 0.33, x) * (0.75 + 0.25 * n3(vec3(5.0 * t, 2.0, 1.0))) * (0.5 + 0.7 * u_level);
    } else if(a == SUNBREAK){
        float up = ease((x - 0.36) / 0.50);
        eye = mix(vec3(0.10, 0.62, 0.95), vec3(0.30, 1.30, 1.2), up); eye += vec3(-0.25, -0.05, 0.22) * ease(x / 0.4); at = mix(vec3(-0.50, 0.16, 2.6), vec3(-1.2, 2.5, 12.0), up); foc = mix(1.75, 1.35, up); tremble = 0.002;
        OPEN = x;
        SUN = normalize(vec3(-0.30, 0.66, 0.69)); SUNC = 2.4 * mix(goldlight(), emberlight(), 0.12); AMB = 0.62 * slate + 0.05 * emberlight() * ease(x * 1.2 - 0.2); WET = 1.0 - 0.55 * ease(x * 1.3 - 0.3); dust = mix(0.034, 0.020, ease(x));
        SPARK = smoothstep(1.4, 3.6, t) * (0.40 + 1.0 * smoothstep(0.2, 0.95, u_level));
    } else if(a == COUNT){
        float b = beats() / 4.0; int k = int(floor(b)); float f = fract(b), s = 1.0 - pow(1.0 - sat(f / 0.30), 3.0);
        vec3 from = k == 0 ? vec3(0.05, 1.25, 1.42) : shot(k - 1), to = shot(k);
        eye = mix(from, to, s) + vec3(0.12, 0.03, 0.22) * (f - 0.5); vec3 f0 = k == 0 ? vec3(-1.2, 2.5, 12.0) : shot(k - 1) + vec3((k - 1) % 2 == 0 ? 1.6 : -1.9, 0.10, 5.0); at = mix(f0, to + vec3(k % 2 == 0 ? 1.6 : -1.9, 0.10, 5.0), s);
        roll = (k % 2 == 0 ? 1.0 : -1.0) * 0.10 * sin(PI * sat(f / 0.30)); foc = 1.45; tremble = 0.004;
        OPEN = 1.0; SUN = normalize(vec3(-0.30, 0.24, 0.92)); SUNC = 2.3 * mix(goldlight(), emberlight(), 0.30); AMB = 0.45 * slate + 0.05 * emberlight(); WET = 0.6; dust = 0.022; SPARK = 1.0;
    } else {                                                              // the silence, and the light
        FLOOD = lastFlood(); BLACK = a == DARK ? smoothstep(0.0, 0.10, t) : 1.0; float up = a == NIGHT ? 1.0 : ease((heard() - 0.72) / 0.30);
        eye = mix(vec3(-2.2, 1.0, 1.6), vec3(-3.6, 5.6, -4.0), up); at = mix(vec3(0.4, 1.1, 14.0), vec3(1.2, 2.2, 30.0), up); foc = 1.35;
        SUN = normalize(vec3(-0.10, 0.17, 0.98)); SUNC = 3.0 * goldlight() * FLOOD; AMB = (0.30 * emberlight() + 0.12 * C_LOW) * FLOOD; WET = 0.0; dust = 0.010 + 0.010 * FLOOD; SPARK = 1.0;
    }
    eye += tremble * vec3(sin(6.1 * u_time) + sin(9.7 * u_time + 1.0), sin(7.3 * u_time + 2.0) + sin(11.9 * u_time), 0.0);
    look(eye, at, roll, foc);
}
vec4 valleyAir(vec3 D, float t){
    float m = max(dot(D, SUN), 0.0), gold = act() == COUNT ? 1.0 : act() == SUNBREAK ? 0.45 * ease(OPEN * 1.3 - 0.3) : FLOOD;
    vec3 c = act() == DARK || act() == NIGHT ? vec3(0.0) : 0.55 * mix(vec3(luma(C_LOW)), C_LOW, 0.45) + 0.012;
    c = mix(c, 0.16 * emberlight() + 0.10 * C_LOW, 0.55 * gold) + gold * ((0.45 * emberlight() + 0.25 * goldlight()) * pow(m, 5.0) + 1.1 * goldlight() * pow(m, 40.0));
    return vec4(c, 1.0 - exp(-dust * t));
}
// Where each is: the 210 that fell, nearest first, and behind them all the others.
vec2 valleyPlace(int i, out float own){
    own = hash11(float(i) + 301.5); vec2 h = hash22(vec2(i, 7) + 41.0) - 0.5;
    if(i < 210){ vec2 g = vec2(i % 14, i / 14), x = vec2((g.x - 6.5) * 3.1 + 1.7 * h.x, 4.3 + 3.1 * g.y + 1.6 * h.y); if(x.y < 13.0 && abs(x.x - 0.5) < 1.5) x.x += x.x < 0.5 ? -1.6 : 1.6; if(x.y < 6.5 && x.x < 0.0 && x.x > -3.0) x += vec2(-1.7, 1.4); return x; }
    i -= 210; vec2 g = vec2(i % 50, i / 50); return vec2((g.x - 24.5) * 2.3 + 1.0 * h.x, 51.0 + 2.2 * g.y + 1.0 * h.y);
}
// Rain on the picture: how much of it at p. n: how fine, len: how long its drops are, v: how fast they fall.
float rainAt(vec2 p, float n, float len, float v, float seed){
    p.x += 0.12 * p.y; vec2 q = vec2(p.x * n, p.y / len); float c = floor(q.x), h = hash11(c + seed); q.y += v * u_time / len * (0.85 + 0.3 * h) + 57.0 * h;
    float g = hash21(vec2(c, floor(q.y)) + seed), y = fract(q.y), x = abs(fract(q.x) - 0.5 - 0.5 * (g - 0.5));
    return step(0.55, g) * smoothstep(0.16, 0.0, x) * smoothstep(0.0, 0.25, y) * smoothstep(0.75, 0.45, y);
}
// The sun finds one gap in the storm after another: where each beam falls, how wide it is, and when it comes. The first is the shield's.
const vec4 BEAMS[9] = vec4[9](vec4(-0.62, 2.45, 0.62, 0.02), vec4(2.6, 9.0, 1.5, 0.30), vec4(-5.2, 13.0, 1.9, 0.36), vec4(-0.6, 17.5, 2.6, 0.43), vec4(8.5, 21.0, 2.8, 0.48), vec4(-12.0, 26.0, 3.4, 0.52), vec4(1.5, 33.0, 4.6, 0.56), vec4(17.0, 40.0, 5.0, 0.62), vec4(-24.0, 46.0, 6.0, 0.66));
float shone(int i){ vec4 b = BEAMS[i]; return ease((OPEN - b.w) / (i == 0 ? 0.17 : 0.10)) * (0.82 + 0.18 * sin(0.9 * u_time + 2.1 * float(i))); }
float inShaft(vec3 P){                                                    // how much of the sun a place has
    float s = 0.0; for(int i = 0; i < 9; i++){ vec4 b = BEAMS[i]; vec3 q = P - vec3(b.x, 0.0, b.y); q -= SUN * dot(q, SUN); s = max(s, shone(i) * smoothstep(1.15, 0.55, length(q) / b.z)); }
    return s;
}
// How much light the beams throw into the air on the way D, as far as t.
float shafts(vec3 D, float t){
    float s = 0.0, b = dot(D, SUN), k = 1.0 / max(1.0 - b * b, 0.02);
    for(int i = 0; i < 9; i++){
        float on = shone(i); if(on <= 0.0) continue; vec4 w = BEAMS[i]; vec3 o = EYE - vec3(w.x, 0.0, w.y); float a = clamp((b * dot(o, SUN) - dot(o, D)) * k, 0.0, t); vec3 q = o + a * D; float up = dot(q, SUN); q -= SUN * up;
        float r = 0.80 * w.z * (1.0 + 0.012 * max(up, 0.0)), d2 = dot(q, q) / (r * r); if(d2 > 5.0) continue;
        s += on * exp(-1.4 * d2) * min(2.0 * r * sqrt(k), 7.0) * exp(-0.028 * a) * smoothstep(0.0, 0.6, a) * (0.55 + 0.9 * n3(vec3(1.7 * q.xz, 0.35 * up - 0.4 * u_time) + 5.0 * float(i)));
    }
    return s;
}
// Where the shield that lies there stands before what is behind it.
float fallenHides(vec2 p){
    mat3 T = fallenTurn(); vec3 w = way(p), o = (EYE - FALLEN) * T / 0.86, d = w * T; if(d.z > -0.01) return 0.0;
    float t = -o.z / d.z; return smoothstep(0.004, -0.004, outline(o.xy + d.xy * t)) * step(0.0, EYE.y + w.y * t * 0.86);
}

// ------------------------------------------------------------------------------------------------ the city
// A great mound of earth that goes up in four steps, on it a temple of wood and thatch, and houses round it; round them all a ditch, a bank
// of heaped earth, and on that a wall of sharpened timbers with eight watch towers. Woods on every side. Its own measure: metres from its
// middle, on the ground.
const float SIDE_ = TAU / 8.0, BANK = 31.0, HEAP = 3.1, PICKET = 5.7, WALK = 4.85, DECK = 8.2, TIER = 2.8, TOP = 11.2, WOODS = 51.0;      // how far out its wall is; how high the bank, the tips of the timbers, the walk behind them, a tower's floor, a step of the mound and its last are; where the trees begin
const int EARTH = 0, TIMBER = 1, THATCH = 2, DAUB = 3;
vec3 CITY = vec3(0.0);                                                    // where it is
float FIRES = 1.0;                                                        // how its watch fires burn
int STUFF = EARTH;                                                        // what the last place that was asked for is made of
float meld(float a, float b, float k){ float h = max(k - abs(a - b), 0.0) / k; return min(a, b) - 0.25 * h * h * k; }
float round8(vec2 k){ k *= k; k *= k; return sqrt(sqrt(sqrt(dot(k, k)))); }      // how far out, for a square whose corners the rain has rounded
void built(inout float d, float w, int of){ if(w < d){ d = w; STUFF = of; } }
float heaped(vec2 x, float r){                                            // the ground: a ditch and a bank, and two ways through them
    float through_ = smoothstep(3.6, 2.0, abs(x.x)), bank = smoothstep(35.3, 31.8, r) * smoothstep(27.2, 30.0, r), ditch = smoothstep(33.2, 35.4, r) * smoothstep(38.8, 36.8, r);
    return (HEAP * bank - 1.7 * ditch) * (1.0 - through_);
}
float cityWay(vec3 P, int fine){                                          // how far from any of it. fine: 0 for shadows, 1 to find it, 2 for how it faces
    float r = length(P.xz), y = P.y, lie = 0.22 * (n3(vec3(0.5 * P.xz, 1.0)) - 0.5) + 0.20 * smoothstep(44.0, 52.0, r) * (n3(vec3(0.21 * P.xz, 4.0)) - 0.5); STUFF = EARTH;
    if(fine > 1) lie += 0.10 * (n3(vec3(2.1 * P.xz, 5.0)) - 0.5) + 0.04 * (n3(vec3(6.3 * P.xz, 2.0)) - 0.5);
    float d = (y - heaped(P.xz, r) - lie) * mix(0.70, 0.42, smoothstep(39.5, 37.0, r) * smoothstep(26.5, 28.0, r));      // less where it is steep
    if(r > 36.0 || y > 20.6) return min(d, max(r - 33.8, y - 20.0));
    float a = atan(P.x, P.z), w;
    if(r > 27.0){
        // the wall: a log beside a log, and the walk behind it; a gate in front and one behind
        const float LOGS = 424.0; float u = a * LOGS / TAU, i = floor(u), own = hash11(i + 900.5), s = (u - i - 0.5) * r * TAU / LOGS, top = PICKET + 0.34 * (own - 0.5);
        w = fine > 0 ? max((length(vec2(s, r - BANK - 0.07 * (own - 0.5))) - 0.205 + 0.34 * max(y - top + 0.55, 0.0)) * 0.93, y - top) : max(abs(r - BANK) - 0.20, y - PICKET + 0.12);
        w = max(w, -max(abs(P.x) - 2.2, y - 4.6)); w = min(w, length(vec2(r - BANK - 0.25, y - 4.55)) - 0.075); w = min(w, max(abs(r - 29.85) - 0.85, abs(y - WALK + 0.07) - 0.07));
        vec2 g = vec2(abs(P.x) - 2.45, abs(P.z) - BANK); w = min(w, max(length(g) - 0.30, y - 7.3)); w = min(w, max(length(vec2(y - 4.75, g.y)) - 0.24, abs(P.x) - 3.0)); w = min(w, max(length(vec2(y - 7.2, g.y)) - 0.20, abs(P.x) - 3.3));
        built(d, w, TIMBER); built(d, max(0.72 * abs(g.y) + 0.69 * (y - 9.1), max(abs(P.x) - 3.7 + 0.25 * (y - 7.2), 7.15 - y)) * 0.9, THATCH);
        // the towers: posts, a floor, boards as high as a man's hip, and a roof
        float b = a - SIDE_ * (floor(a / SIDE_) + 0.5); vec2 t = abs(vec2(r * cos(b) - 30.7, r * sin(b))); float m = max(t.x, t.y);
        if(m < 4.6){
            w = max(max(abs(t.x - 1.62), abs(t.y - 1.62)) - 0.13, y - 11.2); w = min(w, max(m - 2.05, abs(y - DECK + 0.11) - 0.11)); w = min(w, max(abs(m - 1.93) - 0.10, max(y - DECK - 0.92, DECK - 0.55 - y)));
            built(d, w, TIMBER); built(d, max(0.77 * m + 0.64 * (y - 13.9), 10.7 - y), THATCH);
        } else d = min(d, m - 2.8);
        if(r > 28.0) return min(d, r - 27.1);
    }
    if(r > 21.8){
        // houses; and four that stand on mounds of their own
        const float N = 24.0; float u = a * N / TAU, i = floor(u), v = (u - i - 0.5) * TAU / N; vec2 o = hash22(vec2(i + 70.0, 3.0)); float chief = step(mod(i + 48.0, 6.0), 0.5), big = mix(0.80 + 0.28 * o.x, 1.12, chief);
        vec2 q = abs(rot(0.4 * (o.y - 0.5) * (1.0 - chief)) * vec2(r * cos(v) - 24.6, r * sin(v)));
        if(chief > 0.5) d = min(d, max((max(q.x, q.y) - 2.75 - 0.5 * (1.9 - y)) * 0.894, y - 1.9));
        float h = (y - 1.9 * chief) / big; q /= big;
        built(d, max(max(q.x - 1.4, q.y - 1.95), h - 1.8) * big * 0.85, DAUB); built(d, max(0.80 * q.x + 0.60 * (h - 4.1), max(q.y - 2.35, 1.5 - h)) * big * 0.85, THATCH);
        d = min(d, r - 20.6);
        if(r > 22.4) return d;
    } else d = min(d, 22.4 - r);
    // the great mound
    vec2 k = abs(P.xz); float big = round8(k) + 0.30 * (n3(0.33 * P) - 0.5), g = 1e3, n = min(k.x, k.y), o = max(k.x, k.y);
    for(int j = 0; j < 4; j++){ float f = float(j), h = TIER * (f + 1.0); g = meld(g, max((big - 14.0 + 3.0 * f - 0.50 * (h - y)) * 0.894, y - h), 0.45); }
    // on every side a way up it, with logs laid down both its edges
    float up = (o + 1.071 * y - 18.0) * 0.682; built(d, min(g, max(n - 1.6, max(up, y - TOP - 0.02))), EARTH);
    built(d, max(abs(n - 1.72) - 0.14, max(up - 0.17, y - TOP - 0.12)), TIMBER);
    if(y > TOP - 1.0){                                                    // the temple
        float v = y - TOP; w = max(max(k.x - 3.45, k.y - 2.45), v - 2.8); w = max(w, -max(max(k.x - 0.8, v - 2.15), 1.6 - k.y)); built(d, w, DAUB);
        built(d, max(0.80 * k.y + 0.60 * (v - 7.4), max(k.x - 4.6 + 0.24 * (v - 2.3), 2.3 - v)), THATCH);
        w = max(abs(k.x - 4.66 + 0.24 * (v - 2.3)) - 0.09, max(abs(k.y - 0.75 * abs(v - 7.4)) * 0.8 - 0.08, max(v - 8.8, 2.0 - v))); w = min(w, max(length(vec2(k.x - 4.0, k.y - 3.2)) - 0.14, v - 2.7));
        built(d, w, TIMBER);
    }
    return d;
}
// 1 where it stands before a place, seen from the eye.
float cityHides(vec3 P){
    vec3 d = normalize(EYE - P), o = P - CITY; float t = 0.40, s = 1.0;
    for(int i = NIL; i < 28; i++){ vec3 Q = o + t * d; if(Q.y > 20.5 || dot(Q.xz, Q.xz) > 2000.0) break; float h = cityWay(Q, 0); s = min(s, h / (0.05 + 0.012 * t)); if(s < -0.5) break; t += clamp(h, 0.20, 6.0); }
    return smoothstep(0.6, -0.2, s);
}
// All 2,060 of them in rings: outside the ditch, on the wall, on its towers, and on the steps of the mound. The farthest first, whatever side it is seen from.
const int LOOPS = 14; const int MANY[14] = int[14](266, 266, 266, 266, 220, 220, 32, 104, 96, 84, 76, 64, 56, 44);
int farther(int m){ return m % 2 == 0 ? -(m / 2) : (m + 1) / 2; }
bool inCity(int id, out vec3 P, out float yaw, out float u, out float own){
    int j = -1, n = id, N = 0; bool behind = true;
    for(int i = 0; i < 2 * LOOPS; i++){ int l = i < LOOPS ? i : 2 * LOOPS - 1 - i, h = i < LOOPS ? MANY[l] / 2 : MANY[l] - MANY[l] / 2; if(n < h){ j = l; behind = i < LOOPS; break; } n -= h; }
    if(j < 0) return false;
    N = MANY[j]; int H = N / 2, M = N - H, c = int(floor(atan(EYE.x - CITY.x, EYE.z - CITY.z) / TAU * float(N) + 0.5));
    int k = behind ? c + M / 2 + 1 + (H - 1) / 2 + farther(n) : c + farther(M - 1 - n); k = (k + 4 * N) % N;
    own = hash21(vec2(k, j) + 91.0); vec2 h = hash22(vec2(k, j) + 47.0) - 0.5; float a = TAU * (float(k) + 0.30 * h.x) / float(N); u = a / TAU; vec2 e = vec2(sin(a), cos(a)); yaw = a;
    if(j < 4) P = vec3((43.4 - 1.1 * float(j) + 0.5 * h.y) * e, 0.0).xzy;
    else if(j < 6) P = vec3((j == 4 ? 30.30 : 29.55) * e, WALK).xzy;
    else if(j == 6){ float s = SIDE_ * (float(k / 4) + 0.5); vec2 f = vec2(sin(s), cos(s)), g = vec2(f.y, -f.x); P = vec3(30.7 * f + (k % 4 < 2 ? 1.15 : -1.15) * f + (k % 2 == 0 ? 1.15 : -1.15) * g, DECK).xzy; yaw = s; u = s / TAU; }
    else {
        int i = (j - 7) / 2; float w = 14.0 - 3.0 * float(i) - 0.42 - 0.74 * float((j - 7) % 2); P = vec3(w / round8(abs(e)) * e, TIER * float(i + 1)).xzy; yaw = 0.25 * TAU * floor(a / (0.25 * TAU) + 0.5);
        if(min(abs(P.x), abs(P.z)) < 1.6) P.y = max(P.y, (18.0 - max(abs(P.x), abs(P.z))) / 1.071);       // on the way up
    }
    yaw += 0.35 * h.y; P += CITY;
    return true;
}
void orbitView(){
    float t = since(), T = lasts(), x = t / T, go = 1.0 - pow(1.0 - sat(t / 3.4), 3.0);
    // from before its gate up over the trees, once round it, from before the sun to before the sun, and then higher
    float a = PI + 0.22 - TAU * mix(x, ease(x), 0.35), far = mix(47.5, 70.0, pow(go, 1.35)), high = mix(4.4, 24.0, pow(go, 0.8));
    far = mix(far, 58.0, ease((x - 0.10) / 0.30)); high = mix(high, 18.0, ease((x - 0.10) / 0.35));
    far = mix(far, 77.0, ease((x - 0.52) / 0.48)); high = mix(high, 28.0, ease((x - 0.55) / 0.45));
    vec3 eye = vec3(far * sin(a), high, far * cos(a)), in_ = normalize(vec3(-sin(a), 0.0, -cos(a))), side = vec3(in_.z, 0.0, -in_.x);
    LIT = ease(t / 0.30);
    look(eye, vec3(0.0, mix(7.5, 4.0, ease((x - 0.5) / 0.5)), 0.0) + side * mix(9.0, 12.0, x), -0.05 + 0.02 * sin(TAU * x), 1.52);
    CITY = vec3(0.0); FIRES = 1.0; DAWN = 1.0;
    SUN = normalize(vec3(0.10, 0.115, 0.99)); SUNC = 2.7 * mix(goldlight(), emberlight(), 0.30); AMB = 0.05 * emberlight() + 0.44 * C_LOW + 0.01; dust = 0.0022 + 0.05 * ease((0.5 - t) / 0.5); SPARK = 1.0;
}
vec4 orbitAir(vec3 D, float t){
    float m = max(dot(D, SUN), 0.0); vec3 c = 0.26 * C_LOW + 0.035 * emberlight() + (0.42 * emberlight() + 0.14 * goldlight()) * pow(m, 5.0) + 0.8 * goldlight() * pow(m, 60.0);
    return vec4(c, 1.0 - exp(-dust * t));
}
// By night they come to it through the woods, two abreast and without a sound, and we behind them.
const float CREEP = 1.34;                                                 // metres in a second
float crept(){ return 40.0 + CREEP * since(); }
float trail(float z){ return 1.1 * sin(0.052 * z + 0.6) * smoothstep(92.0, 72.0, z); }
// How deep in the woods a place is, metres: they end round the city, but on the right of the path a tongue of them goes on, nearly to its ditch.
float woods(vec2 x){ float r = length(x - CITY.xz); return max(r - WOODS, min(r - 43.5, 0.89 * (x.x - 0.8 - 0.5 * (x.y - 76.7)))); }
const float ROW_ = 3.0, ASIDE = 3.6;                                      // from one row of stems to the next, and in it from one to the next
// It is round: where it meets the ground, its front stands lower in the picture than its sides.
float foot_(float z, float R, float s){ return -EYE.y / max(z - EYE.z, 0.5) * R * sqrt(max(1.0 - s * s, 0.0)); }
// A stem of them, where our view meets the plane of its row: how much of it is there; where across it, -1 .. 1; how thick; and two numbers of its own.
float stem(vec3 P, float row, float px, out float s, out float R, out vec2 own){
    float k = floor(P.x / ASIDE), z = row * ROW_, x, off; own = hash22(vec2(k + 300.0, row)); x = (k + 0.5 + 0.40 * (own.x - 0.5)) * ASIDE; off = x - trail(z); s = 9.0; R = 1.0;
    if(abs(off) < 2.3 || woods(vec2(x, z)) < 0.0 || (off > 0.0 && off < 11.0 && fract(own.x * 37.0) > 0.34)) return 0.0;      // none on their path, and few where the messenger goes
    R = (0.13 + 0.27 * own.y * own.y) * (1.0 - 0.025 * P.y) * (1.0 + 0.6 * exp(-max(P.y, 0.0) / 0.30));
    s = (P.x - x - 0.10 * (own.y - 0.5) * P.y - 0.12 * sin(0.40 * P.y + 9.0 * own.x)) / R; return smoothstep(1.0 + px / R, 1.0 - px / R, abs(s)) * smoothstep(-px, px, P.y - foot_(z, R, s));
}
// A fern at their feet: how much of it is there, how far out from its middle, and how far from the middle of a frond.
float fern(vec3 P, float row, float px, out float l, out float f){
    float off = abs(P.x - trail(row * ROW_)), j = floor(P.x / 0.85), h = hash21(vec2(j + 300.0, row + 40.0)), high = (0.34 + 0.60 * h) * smoothstep(0.9, 2.6, off); l = f = 0.0;
    if(P.y > 1.1 || off < 0.9 || woods(vec2(P.x, row * ROW_)) < -2.0) return 0.0;
    vec2 v = vec2(P.x - (j + 0.5 + 0.3 * (h - 0.5)) * 0.85, P.y + 0.06); if(P.y < foot_(row * ROW_, 0.42 * high, 2.2 * v.x)) return 0.0; v.y += 1.5 * v.x * v.x; float an = atan(v.x, v.y), k = an * 3.4 + 7.0 * h; l = length(v) / max(high, 0.05); f = abs(fract(k) - 0.5) * 2.0;      // fronds that hang over
    return smoothstep(0.05 + 2.0 * px / max(high, 0.05), 0.0, l - (0.72 + 0.42 * hash21(vec2(floor(k) + 900.0, j + 300.0))) * (1.0 - 0.80 * f) * (0.86 + 0.14 * abs(fract(11.0 * l) - 0.5) * 2.0)) * smoothstep(1.6, 1.2, abs(an));
}
// Leaves, as they are cut out against the light: two numbers of the one nearest to x, and how far x is from the middle of it, 1 where it ends.
vec3 leafAt(vec2 x){
    vec2 c = floor(x - 0.5); vec3 best = vec3(0.5, 0.5, 9.0);
    for(int k = NIL; k < 4; k++){ vec2 i = c + vec2(k & 1, k >> 1), h = hash22(i + 700.0), o = x - i - 0.5 - 0.75 * (h - 0.5), w = vec2(cos(3.4 * h.y - 1.9), sin(3.4 * h.y - 1.9)); float d = length(vec2(dot(o, w) / 0.62, dot(o, vec2(-w.y, w.x)) / 0.29)); if(d < best.z) best = vec3(h, d); }
    return best;
}
// Bushes, here and there: how much of them is there.
float bush(vec3 P, float row, float px, out vec3 leaf){
    leaf = vec3(0.5); float z = row * ROW_; if(P.y > 1.6) return 0.0;
    float top = 2.7 * max(0.62 * n3(vec3(0.41 * P.x, 3.7 * row, 9.0)) + 0.38 * n3(vec3(1.30 * P.x, 2.9 * row, 5.0)) - 0.47, 0.0) * smoothstep(1.5, 4.5, abs(P.x - trail(z))) * smoothstep(-2.0, 3.0, woods(vec2(P.x, z))) * smoothstep(1.2, 4.0, z - EYE.z); if(top < 0.05 || P.y > top + 0.3) return 0.0;
    leaf = leafAt(vec2(10.0 * P.x, 12.0 * P.y) + 31.0 * row); float low = foot_(z, 0.8 * top, 0.0), n = top - P.y + 0.36 * (n3(vec3(3.1 * P.x, 2.7 * P.y, row + 4.0)) - 0.5), fine = smoothstep(0.045, 0.015, px);
    return mix(smoothstep(-px, px, n), max(smoothstep(0.05, 0.09, n), smoothstep(-0.10, -0.02, 11.0 * (n + 0.05) - leaf.z)), fine) * smoothstep(-px, px, P.y - low);
}
// Their leaves, in clusters: none low down, and over the path a gap that the sky comes through.
float crown(vec3 P, float row, float px, out vec3 leaf){
    leaf = vec3(0.5); float w = woods(vec2(P.x, row * ROW_)), fine = smoothstep(0.045, 0.012, px); if(P.y < 3.2 || w < -1.0) return 0.0;
    float n = 0.62 * n3(vec3(0.52 * P.x, 0.66 * P.y, 3.1 * row)) + 0.38 * n3(vec3(1.9 * P.x + 0.7 * P.y, 2.3 * P.y, 5.3 * row + 2.0));
    float least = mix(0.74, 0.33, smoothstep(3.6, 9.5, P.y)) + 0.20 * exp(-sq((P.x - trail(row * ROW_)) / (1.6 + 0.10 * P.y))) + 0.35 * smoothstep(2.0, -1.0, w);
    n += 0.11 * (n3(vec3(5.3 * P.x, 7.1 * P.y, 2.9 * row)) - 0.5); if(n < least - 0.06) return 0.0;
    leaf = leafAt(vec2(6.6 * P.x + 0.4 * P.y, 8.4 * P.y) + 17.0 * row);      // whole where they are thick, and one by one where they end
    return mix(smoothstep(least, least + 0.03 + 0.5 * px, n), max(smoothstep(least + 0.045, least + 0.065, n), smoothstep(-0.10, 0.0, 26.0 * (n - least + 0.035) - leaf.z)), fine);
}
// How much of what is t1 metres away along D they hide.
float stemsBefore(vec3 D, float t1){
    float a = 0.0, z0 = floor(EYE.z / ROW_) + 1.0;
    for(int i = NIL; i < 14; i++){ float row = z0 + float(i), t = (row * ROW_ - EYE.z) / max(D.z, 0.02), s, R; if(t > t1) break; if(t < 0.25) continue; vec2 own; vec3 P = EYE + t * D; float px = 2.0 * t / (u_res.y * FOC); a = max(a, max(stem(P, row, px, s, R, own), fern(P, row, px, s, R))); vec3 l; a = max(a, bush(P, row, px, l)); }
    return a;
}
void creepView(){
    float t = since(), T = lasts(), z = crept(), up = ease((t - 9.0) / 9.0);
    vec3 eye = vec3(trail(z) - 0.30, 0.92 + 0.08 * sin(0.4 * t) + 0.5 * up, z), at = vec3(mix(trail(z + 9.0), -0.5, up), mix(1.60, 4.8, up), z + mix(9.0, 30.0, up));
    eye += 0.006 * vec3(sin(1.9 * u_time), sin(PI * beats()), 0.0);
    CITY = vec3(-12.0, 0.0, 128.3); FIRES = 1.0 - u_act.w; LIT = ease((t - 1.25) / 1.1) * (1.0 - 0.96 * u_act.w * ease((t - 0.90 * T) / (0.06 * T)));
    look(eye, at, 0.0, mix(1.30, 1.42, up));
    // the messenger, between the trees: across the picture he is as far as the song is, and a far fire waits for him
    vec3 F = normalize(vec3(AHEAD.x, 0.0, AHEAD.z)); float d = mix(8.0, 11.0, t / T); RUNWAY = 0.55 + atan(F.x, F.z);
    RUNNER = EYE + d * F + RIGHT * meterAt() * (d * dot(F, AHEAD) - EYE.y * AHEAD.y) / FOC; RUNNER.y = 0.02; TORCH_ = RUNNER + 0.36 * vec3(cos(RUNWAY), 0.0, -sin(RUNWAY)) + 0.50 * vec3(sin(RUNWAY), 0.0, cos(RUNWAY)) + vec3(0.0, 1.95, 0.0);
    d = 24.0; HOME_ = EYE + d * F + RIGHT * 0.87 * u_res.x / u_res.y * (d * dot(F, AHEAD) - EYE.y * AHEAD.y) / FOC; HOME_.y = 0.0;
    SUN = normalize(vec3(-0.30, 0.41, 0.87)); SUNC = 1.05 * nightlight(); AMB = 0.17 * C_LOW + 0.005; dust = 0.0050; SPARK = 0.3;
}
vec4 creepAir(vec3 D, float t){ return vec4(0.21 * C_LOW + 0.022 * nightlight() * (1.0 + 2.5 * pow(max(dot(D, SUN), 0.0), 6.0)), (1.0 - exp(-dust * t)) * 0.85); }
vec3 mistOf(float m){ return 0.105 * C_LOW + 0.014 * nightlight() * (0.5 + 4.5 * m); }      // m: how near we look to the moon
vec4 creepMist(vec3 D, float t){ float m = pow(max(dot(D, SUN), 0.0), 5.0), a = 1.0 - exp(-pow(t / 27.0, 1.45)), b = 1.0 - (1.0 - a) * exp(-0.010 * t); return vec4((mistOf(m) * a + nightlight() * (0.0022 + 0.036 * m) * 0.42 * (1.0 - exp(-0.030 * min(t, 46.0))) / 0.030) / max(b, 1e-3), b); }
// How much of the moon comes to a place through the leaves over it: all of it where they have ended.
float gapAt(vec3 P){
    vec2 x = P.xz + SUN.xz / SUN.y * max(9.0 - P.y, 0.0); float open_ = smoothstep(2.0, -4.0, woods(x));
    return max(open_, smoothstep(0.50, 0.66, 0.62 * n3(vec3(0.42 * x, 2.0)) + 0.38 * n3(vec3(1.35 * x, 5.0))));
}
// ------------------------------------------------------------------------------------------------ the letter
// What their commander wrote, closed with wax on a stone: four beats of the pass, by the torch of the one who is to carry it home.
const vec3 ROLL = vec3(0.0, 0.051, 0.0), ALONG_ = vec3(0.8139, 0.0, 0.5810), ACROSS_ = vec3(-0.5810, 0.0, 0.8139);      // its middle, which way it lies, and the way over it from us
float sealed(){ return (beats() - 16.0) / 4.0; }                           // how far through these beats we are
bool sealing(){ float x = sealed(); return SET == S_CANYON && x >= 0.0 && x < 1.0 && lasts() * u_beat.y > 26.0; }
void letterView(){
    float x = sealed(), t = u_time;
    look(vec3(0.030 - 0.022 * x, 0.300 - 0.018 * x, -0.500 + 0.060 * x) + 0.0014 * vec3(sin(5.1 * t), sin(4.3 * t + 1.0), 0.0), vec3(0.088, 0.064, 0.02), 0.03, 2.10);
    TORCH_ = EYE + (AHEAD + (meterAt() * RIGHT + 0.46 * UP) / FOC) * 0.27;      // held out over it, there in the picture where the song is
    SUN = vec3(0.0, 1.0, 0.0); SUNC = vec3(0.0); AMB = 0.16 * C_LOW + 0.005; SPARK = 0.0; LIT = 1.0;
}


void view(){
    lights(); int a = act();
    // the last chorus in double time remembers: the swords, the count, and the mothers
    if(a == SUNRISE && AS < 0 && u_act.z * u_beat.y > 58.0){
        float b = beats(); int k = int(floor((b - 32.0) / 4.0));
        if(k == 0 || k == 2 || k == 4){ ASAT = 2.0 + (b - 32.0 - 4.0 * float(k)) / max(u_beat.y, 0.5); ASLONG = 18.0; AS = k == 2 ? COUNT : HOME; MOTHERS = k == 4; a = AS; }
    }
    SET = a == RISE ? S_CANYON : a == HOST ? S_FIELD : a == MARCH ? S_WALL : a == CRESCENT ? S_RIDGE : a == RAIN || a == SUNBREAK || a == COUNT || a == DARK || (a == NIGHT && since() < 1.25) ? S_VALLEY : a == NIGHT ? S_PASS : a == SUNRISE ? S_CITY : S_HILL;
    if(SET == S_FIELD) fieldView(); else if(SET == S_WALL) wallView(); else if(SET == S_RIDGE) ridgeView(); else if(SET == S_CANYON){ if(sealing()){ SET = S_LETTER; letterView(); } else canyonView(); } else if(SET == S_VALLEY) valleyView(); else if(SET == S_PASS) creepView(); else if(SET == S_CITY) orbitView(); else hillView();
}
float land(vec2 x, int fine){ return SET == S_WALL ? wallLand(x) : ridgeLand(x, fine); }
vec4 airTo(vec3 P){                                                       // what stands before a place
    vec3 D = P - EYE; float t = length(D); D /= t;
    if(SET == S_FIELD) return fieldAir(D, t);
    if(SET == S_WALL) return wallAir(D, t);
    if(SET == S_RIDGE) return ridgeAir(D, t);
    if(SET == S_CANYON) return canyonAir(D, t);
    if(SET == S_VALLEY) return valleyAir(D, t);
    if(SET == S_PASS) return creepMist(D, t);
    if(SET == S_CITY) return orbitAir(D, t);
    return vec4(mix(0.42 * C_LOW + 0.012 * nightlight(), 0.42 * goldlight(), DAWN), 1.0 - exp(-max(dot(P - EYE, AHEAD) - 4.0, 0.0) * mix(0.006, 0.014, DAWN)));
}
// The far land against the sky, by where it is round us: how high it stands, as D.y / length(D.xz).
float farRidge(float az){
    if(SET == S_FIELD) return 0.030 + 0.060 * n3(vec3(3.0 * az, 1.0, 5.0)) + 0.018 * n3(vec3(11.0 * az, 2.0, 5.0)) + 0.005 * n3(vec3(47.0 * az, 2.0, 5.0));
    if(SET == S_WALL) return 0.008 + 0.050 * n3(vec3(2.7 * az, 4.0, 5.0)) + 0.016 * n3(vec3(9.0 * az, 2.0, 5.0)) + 0.005 * n3(vec3(43.0 * az, 2.0, 5.0));
    if(SET == S_RIDGE) return 0.012 + 0.070 * sq(n3(vec3(3.7 * az, 3.0, 1.0))) + 0.034 * n3(vec3(7.0 * az, 8.0, 1.0)) + 0.007 * n3(vec3(31.0 * az, 1.0, 1.0));
    if(SET == S_VALLEY) return 0.035 + 0.075 * n3(vec3(2.6 * az, 1.0, 7.0)) + 0.020 * n3(vec3(9.0 * az, 2.0, 7.0)) + 0.006 * n3(vec3(41.0 * az, 2.0, 5.0));
    if(SET == S_PASS) return 0.05 + 0.09 * n3(vec3(2.6 * az, 1.0, 3.0)) + 0.030 * n3(vec3(9.0 * az, 2.0, 7.0));
    if(SET == S_CITY){ vec2 e = dirOf(az); return -0.005 + 0.075 * n3(vec3(2.3 * e, 1.0)) + 0.030 * n3(vec3(7.0 * e, 2.0)) + 0.008 * n3(vec3(29.0 * e, 3.0)); }
    return -1.0;
}
// Woods on it: how high their crowns stand over its edge; wide: a crown, radians.
float treeLine(float az, float wide, float own){
    float top = 0.0;
    for(int k = NIL; k < 2; k++){
        float g = az / wide + 0.5 * float(k), i = floor(g), v = hash11(i + 37.0 * float(k) + 600.0 + 50.0 * own), f = g - i - 0.5 - 0.3 * (v - 0.5), high = 0.60 + 0.80 * fract(v * 7.7);
        top = max(top, v > 0.76 ? 1.3 * high * max(1.0 - 2.1 * abs(f), 0.0) : high * sqrt(max(1.0 - sq(f / (0.50 + 0.12 * v)), 0.0)));
    }
    return top * wide * smoothstep(0.33, 0.47, n3(vec3(0.055 * az / wide, 3.0 * own, 4.0)));
}
// How much of them is there, and how high in their crowns that is: 0 at the foot, 1 at the top.
vec2 farWoods(float az, float el, float foot, float wide, float own){
    float top = treeLine(az, wide, own) * (1.0 + 0.7 * (n3(vec3(4.0 * az / wide, 0.9 * el / wide, own)) - 0.5)), px = 1.3 / (u_res.y * FOC);
    return vec2(smoothstep(px, -px, el - foot - top), sat((el - foot) / max(top, 1e-4)));
}

// ------------------------------------------------------------------------------------------------ the sons
// Each is a skeleton of sixteen joints, put where the camera sees them, and one ribbon that is drawn round that. So they are right
// from every side, and it costs little to have all 2,060.
const int NOBODY = 0, MAN = 1, SMOKE = 2, BANNER = 3, BEACON = 4, RAINS = 5;
const int SONS = 2060;                                                    // and all of them came home
const int STANDS = 0, MARCHES = 1, RUNS = 2, CREEPS = 3, KNEELS = 4, RISES = 5, MOURNS = 6;
const int HIP = 0, NECK = 1, HEAD = 2, KNEEL = 3, FOOTL = 4, KNEER = 5, FOOTR = 6, ELBOWL = 7, HANDL = 8, ELBOWR = 9, HANDR = 10, BUTT = 11, TIP = 12, HEART = 13, SHOULDL = 14, SHOULDR = 15;

#ifdef WF_RIBBON
#ifdef WF_VERTEX
flat out int v_kind;
flat out vec4 v_a[8], v_z[2];                                             // the joints, metres from the middle of him as the camera sees them, two by two; and how near to us each is, four by four
flat out vec4 v_axes, v_turn;                                             // the shield's two directions; how they come toward us, and his own way ahead
flat out vec4 v_how, v_heart;                                             // tall, a pixel, which way the shield faces, who; how bright its heart is, how high its light stands, out of focus, his torch
flat out vec4 v_air;                                                      // the air before it: its color, and how much of it
flat out vec4 v_box;                                                      // where his body is: beyond that there is only the light of his shield
flat out float v_lit;                                                     // how much of the sun falls on him
flat out vec4 v_sun;                                                      // the way to the sun, as the camera sees it: right, up, to us; which kind of man
out vec3 v_q;                                                             // where on it, metres, and whether the ground hides that place
struct Man { vec3 at; float yaw, tall; int pose; float step, lift, up, guard, raise, torch, spark, beam, own; int who; float lit; };      // who: 0 a son, 1 their commander, 2 a son whose shield lies beside him, 3 a mother, 4 the one who carries their letter
Man son(vec3 at, float yaw, int how, float own){ return Man(at, yaw, 0.96 + 0.10 * fract(own * 7.31), how, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, own, 0, 1.0); }

vec3 bend(vec3 a, vec3 b, float l, float m, vec3 way_){                   // a knee or an elbow between two places
    vec3 d = b - a; float L = clamp(length(d), 0.02, 0.998 * (l + m)); d = normalize(d + 1e-5);
    float x = (l * l - m * m + L * L) / (2.0 * L);
    vec3 o = way_ - d * dot(way_, d);
    return a + d * x + normalize(o + 1e-4) * sqrt(max(l * l - x * x, 0.0));
}
vec3 foot(float u, float stride, float high){                             // one step: on the ground for the first half, then through the air
    u = fract(u);
    return u < 0.5 ? vec3(0.0, 0.0, stride * (1.0 - 4.0 * u)) : vec3(0.0, high * sin(PI * (2.0 * u - 1.0)), stride * (4.0 * u - 3.0));
}
void pose(Man m, out vec3 J[16], out vec3 U, out vec3 V){                 // right, up and forward of him, for a man of 1.72 m
    float sway = 0.012 * sin(1.3 * u_time + 40.0 * m.own), twist = 0.0;
    vec3 hip = vec3(0.0, 0.950, 0.0), neck = vec3(sway, 1.455, 0.015), head = vec3(1.2 * sway, 1.610, 0.045), fl = vec3(-0.12, 0.07, 0.08), fr = vec3(0.13, 0.07, -0.08);
    vec3 hl = mix(vec3(-0.12, 1.13, 0.29), vec3(-0.36, 1.12, 0.10), m.guard), hr = vec3(0.33, 1.02, 0.18), staff = vec3(0.02, 1.0, 0.04);
    vec3 face = mix(vec3(-0.12, 0.06, 1.0), vec3(-1.0, 0.07, 0.30), m.guard), heart = mix(vec3(-0.10, 1.06, 0.37), vec3(-0.45, 1.05, 0.13), m.guard);
    vec3 knees = vec3(0.0, 0.25, 1.0); float below = 0.99;                                                   // how much of the spear is under his hand
    if(m.who == 4){ hl = vec3(-0.25, 1.10, 0.10); }
    if(m.pose == MARCHES || m.pose == RUNS || m.pose == CREEPS){
        float run = float(m.pose == RUNS), creep = float(m.pose == CREEPS), stride = 0.33 + 0.27 * run - 0.03 * creep, high = 0.10 + 0.24 * run;
        vec3 a = foot(m.step, stride, high), b = foot(m.step + 0.5, stride, high);
        fl = vec3(-0.09, 0.07, 0.0) + a; fr = vec3(0.09, 0.07, 0.0) + b;
        float apart = sq(cos(TAU * m.step)); twist = 0.16 * cos(TAU * m.step);
        vec3 down = vec3(0.012 * sin(TAU * m.step), -0.050 * apart - 0.05 * run - 0.27 * creep, 0.0), over = vec3(0.0, -0.045 * run - 0.13 * creep, 0.030 + (m.who == 4 ? 0.08 : 0.17) * run + 0.35 * creep);
        hip += down; neck += down + over; head += down + over * 1.25; hl += down + 0.8 * over; heart += down + 0.8 * over; hr += down + 0.8 * over + vec3(0.0, -0.02 * run, 0.05 * sin(TAU * m.step) * (1.0 + 2.0 * run)); if(m.who == 4) hl.z -= 0.26 * sin(TAU * m.step);
        staff = normalize(mix(staff, vec3(0.05, 0.42, 1.0), (m.who == 4 ? 0.35 : 0.85) * run + 0.93 * creep));
        face = mix(face, vec3(-0.35, 0.45, 1.0), 0.5 * creep);
    } else if(m.pose == KNEELS){                                          // on one knee, a hand on the ground beside a blade
        hip = vec3(0.0, 0.47, -0.06); neck = vec3(0.0, 0.945, 0.11); head = vec3(0.0, 1.080, 0.215); fl = vec3(-0.12, 0.07, 0.36); fr = vec3(0.12, 0.09, -0.48);
        hr = vec3(0.17, 0.44, 0.46); hl = vec3(-0.16, 0.06, 0.66); heart = vec3(-0.75, 0.10, -0.35); face = vec3(0.1, 1.0, 0.2); staff = vec3(0.0, 0.02, 1.0); knees = vec3(0.0, 0.0, 1.0);
    } else if(m.pose == MOURNS){                                          // on both, in the mud: bowed, a hand before his eyes; or lift: his face and his hands to the sky
        float shake = 0.006 * sin(9.0 * u_time) * sin(0.7 * u_time), l = m.lift;
        hip = vec3(0.0, 0.40, -0.12); neck = mix(vec3(shake, 0.865, 0.07), vec3(shake, 0.905, -0.06), l); head = mix(vec3(shake, 0.975, 0.195), vec3(shake, 1.055, -0.085), l); fl = vec3(-0.14, 0.08, -0.58); fr = vec3(0.14, 0.08, -0.58);
        hl = mix(vec3(-0.21, 0.36, 0.34), vec3(-0.035, 0.82, 0.30), l); hr = mix(vec3(0.03, 0.93, 0.315), vec3(0.035, 0.83, 0.30), l); heart = vec3(-0.75, 0.10, -0.35); face = vec3(0.1, 1.0, 0.2); staff = vec3(0.0, 0.02, 1.0); knees = vec3(0.0, 0.0, 1.0);
    } else if(m.pose == RISES){                                           // from his face in the mud, onto his hands, onto one knee, to his feet
        float a = ease(m.up / 0.36), b = ease((m.up - 0.32) / 0.34), c = ease((m.up - 0.62) / 0.38);
        hip = mix(mix(mix(vec3(0.0, 0.125, -0.10), vec3(0.0, 0.46, -0.16), a), vec3(0.0, 0.47, -0.05), b), hip, c);
        neck = mix(mix(mix(vec3(0.05, 0.155, 0.39), vec3(0.02, 0.60, 0.31), a), vec3(0.0, 0.94, 0.13), b), neck, c);
        head = mix(mix(mix(vec3(0.13, 0.135, 0.54), vec3(0.03, 0.62, 0.48), a), vec3(0.0, 1.07, 0.23), b), head, c);
        fl = mix(mix(mix(vec3(-0.13, 0.07, -0.95), vec3(-0.13, 0.08, -0.62), a), vec3(-0.12, 0.07, 0.36), b), fl, c); fr = mix(mix(mix(vec3(0.17, 0.07, -0.92), vec3(0.14, 0.08, -0.60), a), vec3(0.12, 0.08, -0.46), b), fr, c);
        hl = mix(mix(mix(vec3(-0.36, 0.06, 0.66), vec3(-0.26, 0.06, 0.42), a), vec3(-0.26, 0.56, 0.34), b), hl, c); hr = mix(mix(mix(vec3(0.45, 0.06, 0.52), vec3(0.28, 0.06, 0.46), a), vec3(0.30, 0.90, 0.36), b), hr, c);
        heart = mix(mix(vec3(-0.78, 0.085, 0.22), vec3(-0.42, 0.52, 0.36), b), heart, c);
        face = normalize(mix(mix(vec3(-0.1, 1.0, 0.05), vec3(-0.25, 0.25, 1.0), b), face, c)); staff = normalize(mix(mix(vec3(0.3, 0.0, 1.0), vec3(0.06, 1.0, 0.12), b), staff, c));
        knees = mix(mix(vec3(0.0, -1.0, 0.3), vec3(0.0, -0.7, 1.0), a), vec3(0.0, 0.15, 1.0), b);
    }
    if(m.who == 3){                                                       // she holds what she gave them to her heart, or looks for them under her hand
        neck.y -= 0.02; hl = vec3(-0.03, 1.17, 0.20); heart = vec3(0.0, 1.20, 0.17); face = vec3(0.0, 0.0, 1.0); hr = fract(m.own * 7.7) > 0.62 ? vec3(0.10, 1.635, 0.185) : vec3(0.05, 1.15, 0.21); fl = vec3(-0.07, 0.07, 0.03); fr = vec3(0.08, 0.07, 0.0);
    }
    hl.y += m.raise; heart.y += m.raise;
    if(m.torch > 0.0 && m.pose != CREEPS) hr = mix(hr, m.who == 4 ? vec3(0.34, 1.50, 0.36) : vec3(0.36, 1.34, 0.34), 0.8);
    if(m.lift > 0.0 && m.pose != MOURNS){ hr = mix(hr, vec3(0.32, 1.94, 0.06), m.lift); neck.y += 0.015 * m.lift; staff = normalize(mix(staff, vec3(0.05, 1.0, 0.02), m.lift)); }
    J[HIP] = hip; J[NECK] = neck; J[HEAD] = head; J[FOOTL] = fl; J[FOOTR] = fr; J[HANDL] = hl; J[HANDR] = hr;
    vec3 across = vec3(0.085, 0.0, 0.0);
    J[KNEEL] = bend(hip - across, fl + vec3(0.0, 0.01, 0.0), 0.45, 0.44, knees); J[KNEER] = bend(hip + across, fr + vec3(0.0, 0.01, 0.0), 0.45, 0.44, knees);
    J[SHOULDL] = neck + vec3(-0.182, -0.068, -0.185 * twist); J[SHOULDR] = neck + vec3(0.182, -0.068 + 0.06 * m.lift, 0.185 * twist);
    bool she = m.who == 3; J[ELBOWL] = bend(J[SHOULDL], hl, 0.30, 0.28, she ? vec3(-0.12, -1.0, -0.1) : vec3(-0.7, -1.0, -0.2)); J[ELBOWR] = bend(J[SHOULDR], hr, 0.30, 0.28, she ? vec3(0.12, -1.0, 0.2) : m.lift > 0.5 ? vec3(1.0, 0.0, -0.3) : vec3(0.45, -1.0, -0.8));
    J[BUTT] = hr - staff * (m.torch > 0.0 ? 0.14 : below); J[TIP] = hr + staff * (m.torch > 0.0 ? 0.46 : m.who == 1 ? 0.90 : 2.40 - below);
    if(m.pose != RISES && J[BUTT].y < 0.03 && staff.y > 0.5) J[BUTT] += staff * (0.03 - J[BUTT].y) / staff.y;
    if(m.pose == MOURNS || m.pose == KNEELS){ J[BUTT] = vec3(0.66, 0.03, -0.80); J[TIP] = vec3(0.42, 0.03, 1.20); }
    J[HEART] = heart;
    face = normalize(face); U = normalize(cross(vec3(0.0, 1.0, 0.01), face)); V = cross(face, U);
}
const float SIZE = 0.80;                                                  // of their shields
// Puts one man on the picture, in air that hides so much of him, and out of focus by so many metres.
void drawMan(Man m, vec2 at, vec4 air, float blur, out vec2 p){
    vec3 J[16], U, V; pose(m, J, U, V);
    vec3 F = vec3(sin(m.yaw), 0.0, cos(m.yaw)), R = vec3(cos(m.yaw), 0.0, -sin(m.yaw)), mid = m.at + vec3(0.0, 0.9 * m.tall, 0.0), o = onto(mid);
    p = vec2(9.0);
    if(o.z < 0.35) return;
    float k = FOC / o.z, px = 2.0 / (u_res.y * k), z[16];
    vec2 g[16], lo = vec2(1e3), hi = vec2(-1e3); vec4 his = vec4(lo, hi);
    for(int i = 0; i < 16; i++){
        vec3 P = m.at + m.tall * (R * J[i].x + vec3(0.0, J[i].y, 0.0) + F * J[i].z), w = onto(P);
        g[i] = (w.xy - o.xy) / k; z[i] = o.z - w.z;
        float r = i == HEAD ? 0.17 : i == HIP ? 0.24 : i == TIP ? 0.36 : 0.14;
        lo = min(lo, g[i] - r); hi = max(hi, g[i] + r); if(i < BUTT || i > HEART){ his.xy = min(his.xy, g[i] - r); his.zw = max(his.zw, g[i] + r); }
    }
    his += (2.5 * px + blur + (m.who == 1 ? 0.25 : m.who == 3 ? 0.12 : 0.0)) * vec4(-1.0, -1.0, 1.0, 1.0); v_box = his;
    vec3 u = m.tall * SIZE * (R * U.x + vec3(0.0, U.y, 0.0) + F * U.z), v = m.tall * SIZE * (R * V.x + vec3(0.0, V.y, 0.0) + F * V.z), n = cross(u, v);
    vec4 axes = vec4(dot(u, RIGHT), dot(u, UP), dot(v, RIGHT), dot(v, UP));
    vec2 wide = abs(axes.xy) * 0.45 + abs(axes.zw) * 0.74; lo = min(lo, g[HEART] - wide); hi = max(hi, g[HEART] + wide);
    float halo = min(0.55 + 9.0 * px, 1.6);
    if(m.spark > 0.01){ lo = min(lo, g[HEART] - halo); hi = max(hi, g[HEART] + halo); }
    if(m.torch > 0.0){ lo = min(lo, g[TIP] - 1.1); hi = max(hi, g[TIP] + 1.1); }
    if(m.who == 1){ lo.x -= 0.25; hi.x += 0.25; lo.y -= 0.05; }
    lo -= 2.5 * px + blur; hi += 2.5 * px + blur;
    float body = m.torch > 0.0 ? hi.y : min(max(his.w, m.spark > 0.01 ? g[HEART].y + halo : -1e3), hi.y), over = m.spark > 0.01 ? max(hi.y, g[HEART].y + m.beam) : hi.y, slim = 0.06 + 3.6 * px + blur, u3 = 3.0 * at.x; vec2 x = vec2(lo.x, hi.x), q;
    if(u3 < 1.0) q.y = mix(lo.y, body, sat(u3 / 0.98));
    else if(u3 < 2.0){ q.y = mix(body, hi.y, sat((u3 - 1.0) / 0.98)); x = vec2(min(min(g[BUTT].x, g[TIP].x), g[HEART].x) - slim - 0.05, max(max(g[BUTT].x, g[TIP].x), g[HEART].x) + slim + 0.05); }
    else { q.y = mix(hi.y, over, u3 - 2.0); x = g[HEART].x + slim * vec2(-1.0, 1.0); }
    q.x = mix(x.x, x.y, 0.5 + 0.5 * at.y);
    p = o.xy + k * q;
    v_kind = MAN; v_q = vec3(q, 0.0);
    for(int i = 0; i < 8; i++){
        v_a[i] = vec4(g[2 * i], g[2 * i + 1]);
        vec2 w = floor(clamp((vec2(z[2 * i], z[2 * i + 1]) + 2.0) * 1000.0, 0.0, 4095.0)); v_z[i / 4][i % 4] = w.x * 4096.0 + w.y;
    }
    v_axes = axes; v_turn = vec4(-dot(u, AHEAD), -dot(v, AHEAD), dot(F, RIGHT), -dot(F, AHEAD));
    v_how = vec4(m.tall, px, dot(normalize(n), normalize(EYE - m.at)), m.own); v_heart = vec4(m.spark, m.beam, blur, m.torch);
    v_air = air; v_lit = m.lit; v_sun = vec4(dot(SUN, RIGHT), dot(SUN, UP), -dot(SUN, AHEAD), float(m.who));
}
// A banner on its pole, torn by the wind: high metres tall, and which way the wind goes.
void drawBanner(vec3 at_, float high, vec3 wind, float own, vec2 at, vec4 air, out vec2 p){
    vec3 top = onto(at_ + vec3(0.0, high, 0.0)), low = onto(at_); p = vec2(9.0);
    if(top.z < 0.5 || low.z < 0.5) return;
    float k = FOC / top.z, px = 2.0 / (u_res.y * k); vec2 a = vec2(dot(wind, RIGHT), dot(wind, UP)), b = (low.xy - top.xy) / k;
    vec2 lo = min(min(vec2(-0.1), b - 0.1), min(a * 2.1, vec2(0.0)) - vec2(0.15, 0.9)), hi = max(max(vec2(0.1, 0.35), b + 0.1), max(a * 2.1, vec2(0.0)) + vec2(0.15, 0.35));
    vec2 q = vec2(mix(lo.x, hi.x, 0.5 + 0.5 * at.y), mix(lo.y, hi.y, at.x));
    p = top.xy + k * q; v_kind = BANNER; v_q = vec3(q, 0.0); v_a[0] = vec4(a, b); v_how = vec4(high, px, 0.0, own); v_air = air; v_sun = vec4(dot(SUN, RIGHT), dot(SUN, UP), -dot(SUN, AHEAD), 0.0);
}
// Smoke that hangs between the ranks: half as wide and as high as half_.
void drawSmoke(vec3 mid, vec2 half_, vec2 at, float much, float own, out vec2 p){
    vec3 P = mid + RIGHT * half_.x * at.y + UP * half_.y * (2.0 * at.x - 1.0), o = onto(P);
    v_kind = SMOKE; v_q = vec3(half_ * vec2(at.y, 2.0 * at.x - 1.0), 0.0); v_how = vec4(half_, much, own); v_axes = vec4(mid, o.z);
    p = o.z > 0.4 ? o.xy : vec2(9.0);
}
#else
flat in int v_kind;
flat in vec4 v_a[8], v_z[2];
flat in vec4 v_axes, v_turn;
flat in vec4 v_how, v_heart;
flat in vec4 v_air;
flat in vec4 v_sun;
flat in vec4 v_box;
flat in float v_lit;
in vec3 v_q;

vec3 flame(vec2 e, float own, float on){                                  // of a torch: e metres from where it burns
    float y = (e.y + 0.05) / (0.40 * (0.8 + 0.4 * on)), t = u_time;
    e.x += (n3(vec3(9.0 * own, 5.0 * e.y - 5.5 * t, 1.7 * t)) - 0.5) * 0.24 * sat(y) + 0.06 * sat(y) * sin(3.0 * t + 40.0 * own);
    float w = 0.085 * sqrt(sat(y + 0.10)) * pow(1.0 - sat(y), 0.75), x = abs(e.x) / max(w, 1e-3), in_ = smoothstep(1.0, 0.35, x) * step(-0.10, y) * step(y, 1.0);
    vec3 c = mix(emberlight() * 2.6, goldlight() * 5.0 + 0.8, smoothstep(1.0, 0.2, x) * (1.0 - 0.75 * sat(y))) * in_;
    float r = length(e - vec2(0.0, 0.10));
    return on * (c + emberlight() * (0.22 * exp(-r / 0.13) + 0.050 * exp(-r / 0.40)) * smoothstep(1.05, 0.5, r));
}
vec3 joint(int i){ vec4 v = v_a[i / 2]; float f = v_z[i / 8][(i / 2) % 4], a = floor(f / 4096.0); return i % 2 == 0 ? vec3(v.xy, a / 1000.0 - 2.0) : vec3(v.zw, (f - 4096.0 * a) / 1000.0 - 2.0); }
const int SKIN = 0, LINEN = 1, HIDE = 2, HAIR = 3, CLOAK = 4;
float D_, Z_, K_; vec3 N_; int M_;                                        // how far outside of all his parts; and of what is nearest to us there: how near, which way it faces, what it is
void part(vec2 q, vec3 a, vec3 b, float r, float s, int m){
    vec2 d = b.xy - a.xy, e = q - a.xy; float h = sat(dot(e, d) / max(dot(d, d), 1e-6)); e -= d * h;
    float w = mix(r, s, h), l = length(e), k = l - w, z = mix(a.z, b.z, h);
    D_ = min(D_, k);
    if(k < 0.0){
        float up = sqrt(w * w - l * l), z1 = z + up; vec3 n = vec3(e, up) / w;
        if(K_ > 0.0){ Z_ = z1; N_ = n; M_ = m; K_ = -1.0; } else { h = smoothstep(-0.030, 0.030, z1 - Z_); if(h > 0.5) M_ = m; N_ = mix(N_, n, h); Z_ = max(Z_, z1); }
    }
    else if(K_ > 0.0 && k < K_){ K_ = k; Z_ = z; N_ = vec3(e / max(l, 1e-4), 0.0); M_ = m; }
}
vec3 KEPT = vec3(0.0);                                                    // light that does not go when the rest goes
vec4 over(vec4 back, vec4 front){ return front + back * (1.0 - front.a); }
void man(out vec3 light, out vec3 through){
    SUNC *= v_lit; light = vec3(0.0); through = vec3(1.0);
    vec2 q = v_q.xy; float px = v_how.y, tall = v_how.x, own = v_how.w, blur = v_heart.z, soft = 0.75 * px + blur, on = v_heart.x, facing = v_how.z; int who = int(v_sun.w + 0.5);
    vec3 S = v_sun.xyz, fwd = vec3(v_turn.z, 0.0, v_turn.w); fwd.y = 0.0;
    vec3 hip = joint(HIP), neck = joint(NECK), head = joint(HEAD), kneeL = joint(KNEEL), footL = joint(FOOTL), kneeR = joint(KNEER), footR = joint(FOOTR), elbowL = joint(ELBOWL), handL = joint(HANDL), elbowR = joint(ELBOWR), handR = joint(HANDR);
    vec3 butt = joint(BUTT), tip = joint(TIP), heart = joint(HEART), shL = joint(SHOULDL), shR = joint(SHOULDR);
    float t = tall, g = 0.30 * px;                                        // far away he is no thinner than can be seen
    // ---- his body
    D_ = 1e3; Z_ = -1e3; K_ = 1e3; N_ = vec3(0.0, 0.0, 1.0); M_ = SKIN;
    vec3 cl = mix(kneeL, footL, 0.32), cr = mix(kneeR, footR, 0.32), toe = fwd * 0.155 * t - vec3(0.0, 0.028 * t, 0.0), heel = -fwd * 0.040 * t - vec3(0.0, 0.026 * t, 0.0);
    vec3 hemL = mix(hip, kneeL, 0.92), hemR = mix(hip, kneeR, 0.92), hem = 0.5 * (hemL + hemR), waist = mix(hip, neck, 0.18), chest = mix(hip, neck, 0.70), nape = neck - vec3(0.0, 0.050 * t, 0.0), up = normalize(head - neck + vec3(0.0, 1e-3, 0.0)); vec2 dn = normalize(hem.xy - hip.xy + vec2(0.0, -1e-3)); float fold = 0.5;
    bool his = all(greaterThan(q, v_box.xy)) && all(lessThan(q, v_box.zw));
    if(his && px > 0.040 && who != 1 && who != 3){                        // far off: the shape of a man
        part(q, hip, kneeL, 0.098 * t, 0.062 * t, SKIN); part(q, hip, kneeR, 0.098 * t, 0.062 * t, SKIN); part(q, kneeL, footL, 0.062 * t, 0.040 * t, SKIN); part(q, kneeR, footR, 0.062 * t, 0.040 * t, SKIN);
        part(q, hip, hem, 0.150 * t, 0.165 * t, LINEN); part(q, waist, nape, 0.130 * t, 0.150 * t, HIDE); part(q, nape, head, 0.066 * t, 0.092 * t, HAIR);
        part(q, shR, elbowR, 0.072 * t, 0.048 * t, LINEN); part(q, elbowR, handR, 0.048 * t, 0.042 * t, SKIN); part(q, shL, elbowL, 0.072 * t, 0.048 * t, LINEN); part(q, elbowL, handL, 0.048 * t, 0.042 * t, SKIN);
    } else if(his){
        fold = n3(vec3(q * vec2(30.0, 5.0), own * 60.0));
        part(q, kneeL, cl, 0.054 * t, 0.061 * t, SKIN); part(q, cl, footL, 0.061 * t, 0.038 * t, SKIN); part(q, footL + heel, footL + toe, 0.036 * t, 0.031 * t, HIDE);
        part(q, kneeR, cr, 0.054 * t, 0.061 * t, SKIN); part(q, cr, footR, 0.061 * t, 0.038 * t, SKIN); part(q, footR + heel, footR + toe, 0.036 * t, 0.031 * t, HIDE);
        part(q, hip, kneeL, 0.100 * t, 0.060 * t, SKIN); part(q, hip, kneeR, 0.100 * t, 0.060 * t, SKIN);
        // the tunic, and its worn hem
        bool folded = length(hem.xy - hip.xy) < 0.16 * t;
        if(folded || dot(q - hem.xy, dn) < 0.045 * (fold - 0.6) * t){ part(q, hip, hemL, 0.138 * t, 0.128 * t, LINEN); part(q, hip, hemR, 0.138 * t, 0.128 * t, LINEN); part(q, hip, hem, 0.142 * t, 0.150 * t, LINEN); }
        part(q, waist, chest, 0.128 * t, 0.158 * t, HIDE); part(q, chest, nape, 0.156 * t, 0.092 * t, HIDE); part(q, nape, shL, 0.070 * t, 0.078 * t, HIDE); part(q, nape, shR, 0.070 * t, 0.078 * t, HIDE);
        part(q, mix(nape, head, 0.34), mix(nape, shL, 0.68), 0.050 * t, 0.070 * t, HIDE); part(q, mix(nape, head, 0.34), mix(nape, shR, 0.68), 0.050 * t, 0.070 * t, HIDE);
        part(q, nape, head, 0.066 * t, 0.054 * t, SKIN);
        vec3 al = mix(shL, elbowL, 0.62), ar = mix(shR, elbowR, 0.62);
        part(q, shR, ar, 0.072 * t, 0.060 * t, LINEN); part(q, ar, elbowR, 0.050 * t, 0.046 * t, SKIN); part(q, elbowR, mix(elbowR, handR, 0.35), 0.046 * t, 0.049 * t, SKIN); part(q, mix(elbowR, handR, 0.35), mix(elbowR, handR, 0.90), 0.050 * t, 0.036 * t, HIDE); part(q, handR, handR, 0.043 * t, 0.043 * t, SKIN);
        part(q, shL, al, 0.072 * t, 0.060 * t, LINEN); part(q, al, elbowL, 0.050 * t, 0.046 * t, SKIN); part(q, elbowL, handL, 0.050 * t, 0.036 * t, HIDE); part(q, handL, handL, 0.043 * t, 0.043 * t, SKIN);
        // his head: a jaw, a nose, hair, and round some of them a band of cloth
        vec3 long_ = vec3(0.0, own > 0.55 ? 0.075 : 0.02, 0.0);
        part(q, head - 0.050 * t * up + 0.030 * t * fwd, head + 0.012 * t * up, 0.060 * t, 0.088 * t, SKIN);
        vec2 qh = q + smoothstep(0.014, 0.004, px) * t * (0.016 * (n32(vec3(q * 28.0, own * 70.0)) - 0.5) + 0.010 * (n32(vec3(q * 75.0, own * 50.0)) - 0.5));      // no two hairs lie alike
        part(qh, head + 0.040 * t * up - 0.018 * t * fwd, head + 0.006 * t * up - 0.034 * t * fwd, 0.088 * t, 0.090 * t, HAIR); part(qh, head - 0.034 * t * fwd, head - 0.050 * t * up - 0.052 * t * fwd - long_ * t, 0.078 * t, 0.066 * t, HAIR);
        if(who == 3){                                                         // a mother: a long robe, and a cloth over her hair
            vec3 low = mix(footL, footR, 0.5) + vec3(0.02 * sin(2.1 * u_time + 9.0 * own), 0.05 * t, 0.0);
            part(q, hip, low, 0.150 * t, 0.230 * t, LINEN); part(q, mix(hip, neck, 0.75), hip, 0.140 * t, 0.158 * t, LINEN); part(q, neck, mix(shL, elbowL, 0.6), 0.090 * t, 0.085 * t, LINEN); part(q, neck, mix(shR, elbowR, 0.6), 0.090 * t, 0.085 * t, LINEN);
            part(q, elbowL, handL, 0.066 * t, 0.045 * t, LINEN); part(q, elbowR, handR, 0.066 * t, 0.045 * t, LINEN);
            part(q, head + 0.020 * t * up - 0.022 * t * fwd, neck - 0.10 * t * up - 0.05 * t * fwd, 0.112 * t, 0.150 * t, CLOAK);
        }
        if(who == 1){                                                         // their commander: a cloak, and a beard
            float x = 0.030 * sin(9.0 * q.y - 1.7 * u_time) + 0.018 * sin(17.0 * q.y - 2.9 * u_time + 1.0);
            vec3 low = mix(footL, footR, 0.5) - 0.14 * t * fwd + vec3(x, 0.16 * t, 0.0), top_ = mix(shL, shR, 0.5) - 0.06 * t * fwd, m_ = mix(top_, low, 0.5) - 0.04 * t * fwd;
            part(q, shL - 0.03 * t * fwd, shR - 0.03 * t * fwd, 0.095 * t, 0.095 * t, CLOAK); part(q, top_, m_, 0.165 * t, 0.215 * t, CLOAK); part(q, m_, low, 0.215 * t, 0.250 * t, CLOAK);
            part(q, head - 0.060 * t * up + 0.045 * t * fwd, head - 0.150 * t * up + 0.060 * t * fwd, 0.064 * t, 0.030 * t, HAIR);
        }
    }
    float solid = smoothstep(soft, -soft, D_ - g), zb = Z_, zp, zs; vec3 n = normalize(N_); int m = M_;
    // ---- his spear, or the staff of his torch
    float thin = max(0.0145 * t, 0.62 * px), faint = min(0.0145 * t / (0.62 * px), 1.0); vec2 along = normalize(tip.xy - butt.xy + 1e-5), e = q - butt.xy; float L = max(length(tip.xy - butt.xy), 1e-3), h = dot(e, along), sd = max(abs(dot(e, vec2(-along.y, along.x))) - thin, max(-h, h - L));
    float sx = dot(e, vec2(-along.y, along.x)) / thin; zp = mix(butt.z, tip.z, sat(h / L)) + 0.02; bool blade = false;
    if(v_heart.w <= 0.0 && who != 1){ float y = (h - L) / (0.30 * t), w = 0.043 * t * smoothstep(0.0, 0.25, y) * sqrt(max(1.0 - y, 0.0)) + 0.4 * px; if(y > 0.0 && y < 1.0){ sd = (abs(dot(e, vec2(-along.y, along.x))) - w) * 0.9; sx = dot(e, vec2(-along.y, along.x)) / w; blade = true; } }
    float shaft = who == 3 ? 0.0 : smoothstep(soft, -soft, sd) * (blade ? min(0.03 / px, 1.0) : faint) * (blur > 0.0 ? 0.02 / (blur + 0.02) : 1.0);
    // ---- his shield, in its own measure
    vec2 a = v_axes.xy, b = v_axes.zw; e = q - heart.xy; float det = a.x * b.y - a.y * b.x, flat_ = max(abs(det), 0.02 * dot(b, b)) * (det < 0.0 ? -1.0 : 1.0);
    vec2 s = vec2(e.x * b.y - e.y * b.x, a.x * e.y - a.y * e.x) / flat_;
    float so = outline(s), pxs = px * max(length(vec2(b.y, a.y)), length(vec2(b.x, a.x))) / abs(flat_), cover = who > 0 && who != 2 ? 0.0 : smoothstep(1.0, -1.0, (so - 0.4 * pxs) / (pxs + blur * pxs / max(px, 1e-5)));
    zs = heart.z + s.x * v_turn.x + s.y * v_turn.y + (facing > 0.0 ? 0.03 : 0.0);
    float any_ = max(max(solid, shaft), cover);
    vec4 cb = vec4(0.0), cs = vec4(0.0), cp = vec4(0.0);
    float far_ = smoothstep(0.004, 0.020, px);                            // too small for its details to be seen
    vec3 ice = icelight(), fire = v_heart.w * emberlight() * (0.85 + 0.3 * n3(vec3(7.0 * u_time, own * 50.0, 1.0)));
    if(any_ > 0.002 && v_air.a < 0.995){
        if(solid > 0.0){
            float weave = n3(vec3(q * 46.0, own * 90.0)), old = n3(vec3(q * 9.0, own * 50.0 + 5.0));
            vec3 base = m == SKIN ? 0.115 * mix(vec3(1.0), emberlight(), 0.55) * (0.85 + 0.3 * old) : m == LINEN ? 0.135 * mix(vec3(1.0), emberlight(), 0.25) * (0.45 + 0.7 * old) * (0.55 + 0.8 * fold) : m == HIDE ? 0.050 * mix(vec3(1.0), emberlight(), 0.75) * (0.74 + 0.42 * weave) : m == HAIR ? vec3(0.013) : 0.040 * mix(vec3(1.0), dye(C_LOW), 0.45) * (0.5 + 0.9 * fold);
            if(far_ < 1.0){
                vec2 f = (q - head.xy) / (0.088 * t); float fz = sqrt(max(1.0 - f.x * f.x - 0.55 * f.y * f.y, 0.04)), fx = f.x * fwd.z - fz * fwd.x, ahead = f.x * fwd.x + fz * fwd.z;
                if(m == SKIN && ahead > 0.10 && f.y > -1.5 && f.y < 0.8 && abs(f.x) < 1.2){
                    float a = abs(fx), sun = S.x * fwd.z - S.z * fwd.x, k = (1.0 - far_) * smoothstep(0.10, 0.45, ahead), socket = exp(-sq((a - 0.37) / 0.18) - sq((f.y - 0.05) / 0.12)), brow = exp(-sq((a - 0.36) / 0.21) - sq((f.y - 0.22 + 0.20 * sq(a - 0.30)) / 0.045));
                    float nose = smoothstep(0.17, 0.05, a - 0.02) * smoothstep(-0.42, -0.30, f.y) * smoothstep(0.16, 0.02, f.y), under = exp(-sq(fx / 0.15) - sq((f.y + 0.42) / 0.06)), mouth = exp(-sq(fx / 0.21) - sq((f.y + 0.67 + 0.30 * fx * fx) / 0.034)), lip = exp(-sq(fx / 0.16) - sq((f.y + 0.80) / 0.06)), eye = exp(-sq((a - 0.37) / 0.075) - sq((f.y - 0.03) / 0.050));
                    base *= 1.0 - k * min(0.55 * socket + 0.60 * brow + 0.45 * under + 0.62 * mouth + 0.25 * lip + 0.55 * eye, 0.86); base *= 1.0 + k * 0.30 * nose; n = normalize(n - k * vec3(0.55 * nose * sign(fx) * smoothstep(0.0, 0.06, a) * -1.0, 0.0, 0.0));
                    base *= mix(1.0, 0.80 + 0.20 * smoothstep(-1.35, -0.75, f.y), k);      // his chin throws a shade on his neck
                }
                if(m == LINEN || m == CLOAK) n = normalize(n + (1.0 - far_) * vec3(0.8 * (n32(vec3(q * vec2(34.0, 7.0), own * 60.0)) - 0.5), 0.0));
                float w = dot(q - waist.xy, normalize(neck.xy - hip.xy)); if(m == HIDE && abs(w) < 0.026 * t && abs(q.x - waist.x) < 0.15 * t) base = 0.030 * emberlight();
                float seam = abs(fract(w / (0.075 * t)) - 0.5); if(m == HIDE && w > 0.0 && w < 0.30 * t) base *= 0.45 + 0.55 * smoothstep(0.0, 0.10, seam);
                if(m == HAIR && own > 0.35 && own < 0.75 && who == 0 && abs(dot(q - head.xy, up.xy) - 0.030 * t) < 0.017 * t) base = 0.10 * emberlight();
            }
            float low = m == SKIN || m == HIDE ? mix(0.45, 1.0, smoothstep(0.0, 0.30 * t, abs(dot(q - hem.xy, dn)) + step(dot(q - hem.xy, dn), 0.0))) : 1.0, edge = pow(1.0 - n.z, 1.7) * smoothstep(-0.055 * t, -0.012 * t, D_);
            vec3 c = base * (AMB * 2.3 * (0.62 + 0.55 * n.y) * low + SUNC * 1.7 * max(dot(n, S) + 0.04, 0.0));
            c += (base * 1.4 + 0.030) * SUNC * edge * smoothstep(-0.20, 0.75, dot(normalize(n.xy + 1e-4), normalize(S.xy + 1e-4))) * smoothstep(0.75, -0.2, S.z) * 1.7;
            // the light of his own shield, and of his torch
            vec3 to = vec3(heart.xy - q, heart.z - zb); float dd = dot(to, to) + 0.05; c += base * ice * on * 0.10 / dd * max(dot(n, to / sqrt(dd)) + 0.15, 0.0) * step(0.0, facing);
            to = tip + vec3(0.0, 0.12, 0.0) - vec3(q, zb); dd = dot(to, to) + 0.04; c += (base * 1.0 + 0.004) * fire * 1.1 / dd * max(dot(n, to / sqrt(dd)) + 0.10, 0.0);
            cb = vec4(c, 1.0) * solid;
        }
        if(shaft > 0.0){
            sx = clamp(sx, -1.0, 1.0); vec2 n2 = vec2(-along.y, along.x) * sx; vec3 u = vec3(n2, sqrt(1.0 - sx * sx)); vec3 base = blade ? 0.10 * mix(vec3(1.0), emberlight(), 0.5) : 0.070 * emberlight();
            vec3 c = base * (AMB * 2.4 + SUNC * 1.7 * max(dot(u, S), 0.0)) + (base + 0.03) * SUNC * pow(abs(sx), 2.0) * smoothstep(-0.2, 0.7, dot(normalize(n2 + 1e-4), normalize(S.xy + 1e-4))) * (blade ? 2.2 : 1.2);
            vec3 to = tip + vec3(0.0, 0.12, 0.0) - vec3(q, zp); c += base * fire * 1.2 / (dot(to, to) + 0.05);
            cp = vec4(c, 1.0) * shaft;
        }
        if(cover > 0.0){
            vec3 u = vec3(a, v_turn.x), v = vec3(b, v_turn.y); u /= length(u); v /= length(v); vec3 w = cross(v, u), c; float r = length(s);
            if(facing > 0.0){
                float open_ = smoothstep(0.03, 0.26, facing); vec3 l = vec3(dot(S, u), dot(S, v), dot(S, w)), eye = vec3(u.z, v.z, w.z), nn = normalize(vec3(0.55 * s.x, 0.10 + 0.14 * s.y, 1.0)); int k = PLATE; float hh = 0.0, near = smoothstep(0.012, 0.005, pxs) * (SET == S_PASS ? smoothstep(0.009, 0.005, px) : 1.0);
                vec2 s1 = vec2(own > 0.5 ? -s.x : s.x, s.y); OWN = own;
                if(near > 0.0){ float x = max(0.0035, 0.8 * pxs); hh = relief(s1, so, 1.0, k); int z; vec2 gr = vec2(relief(s1 + vec2(x, 0.0), outline(s1 + vec2(x, 0.0)), 1.0, z) - hh, relief(s1 + vec2(0.0, x), outline(s1 + vec2(0.0, x)), 1.0, z) - hh) / x; if(own > 0.5) gr.x = -gr.x; nn = normalize(nn - near * vec3(clamp(gr, -2.0, 2.0), 0.0)); }
                float rim = smoothstep(-0.075, -0.058, so), ring = smoothstep(0.178, 0.165, r) * smoothstep(0.105, 0.120, r) * smoothstep(0.035, 0.012, pxs);
                if(near < 1.0){ if(near <= 0.0){ k = rim > 0.5 || ring > 0.5 ? RIM : min(s.y > 0.0 ? 1.0 : abs(s.x), abs(s.y - (s1.x > 0.0 ? 0.42 * (s1.x - RING) : 0.0))) < 0.043 && r > RING ? LEATHER : PLATE; hh = 0.012; } if(rim > 0.0) nn = normalize(nn + (1.0 - near) * 0.5 * rim * vec3(normalize(s + 1e-4) * sign(so + 0.036), 0.0)); if(ring > 0.0) nn = normalize(nn + (1.0 - near) * 0.6 * sign(r - 0.142) * vec3(s / max(r, 1e-3), 0.0)); }
                if(k == GLASS && near < 1.0) k = RIM;
                c = plateLit(s1, 0.0, nn, eye, l, vec3(0.45, 0.7, 0.55), hh, k, 1.0, on * 0.85 * open_, u_time + 30.0 * own);
                float wide_ = max(0.112, 1.15 * pxs), glass = smoothstep(wide_ + pxs, wide_ - pxs, r);
                if(near < 1.0) c = mix(c, ice * on * open_ * (0.9 + 6.0 * exp(-r / (0.35 * wide_))) + 0.02 * C_LOW, glass * (1.0 - near));
                float lip = max(0.045, 1.6 * pxs); c += (0.35 * plateBase + 0.03) * SUNC * (0.045 / lip) * smoothstep(-lip, 0.0, so) * smoothstep(-0.2, 0.8, dot(normalize(e + 1e-4), normalize(S.xy + 1e-4))) * smoothstep(0.6, -0.3, S.z) * 1.6;
            } else {
                float board = n3(vec3(s * vec2(40.0, 5.0), own * 20.0)); c = 0.045 * emberlight() * (0.5 + 0.7 * board) * (AMB * 2.0 + SUNC * 1.3 * max(-dot(S, w), 0.0)) + 0.05 * SUNC * smoothstep(-0.05, 0.0, so) * smoothstep(-0.2, 0.8, dot(normalize(e + 1e-4), normalize(S.xy + 1e-4)));
            }
            cs = vec4(c, 1.0) * cover;
        }
    }
    // the three of them, from the farthest to the nearest
    vec4 c = vec4(0.0);
    if(zs > zb){ c = zp < zb ? over(over(cp, cb), cs) : zp < zs ? over(over(cb, cp), cs) : over(over(cb, cs), cp); }
    else { c = zp < zs ? over(over(cp, cs), cb) : zp < zb ? over(over(cs, cp), cb) : over(over(cs, cb), cp); }
    light = mix(c.rgb, v_air.rgb * c.a, v_air.a); through = vec3(1.0 - c.a);
    // the light of its heart in the air, and what stands over it
    if(on > 0.004 && facing > -0.35){
        float r = length(e), k = on * smoothstep(-0.16, 0.12, facing) * (1.0 - 0.70 * v_air.a);
        if(blur > 0.02){ float R = 0.9 * blur; light += ice * k * 0.050 / (R * R + 0.004) * smoothstep(R, 0.86 * R, r) * (0.55 + 0.45 * smoothstep(0.5 * R, R, r)); }
        else {
            float edge = min(0.55 + 9.0 * px, 1.6), w = 0.05 + 0.9 * px;
            light += ice * k * (0.50 * w * w / (r * r + w * w) * sq(smoothstep(edge, 0.0, r)) + 0.30 * exp(-abs(e.y) / (0.006 + 0.6 * px)) * exp(-abs(e.x) / (0.12 + 3.0 * px)) * smoothstep(edge, 0.3 * edge, r));
            if(v_heart.y > 0.0){ float x = abs(e.x), y = e.y / v_heart.y; light += ice * k * 0.42 * exp(-x / (0.012 + 0.65 * px)) * smoothstep(0.0, 0.04, y) * sq(1.0 - sat(y)) * min(0.06 / px, 1.0); }
        }
    }
    vec3 burns = v_heart.w > 0.0 ? flame(q - tip.xy, own, v_heart.w) * (1.0 - 0.5 * v_air.a) : vec3(0.0); if(who != 4) light += burns;
    float gone = SET == S_CANYON || SET == S_HILL ? smoothstep(0.44, 0.56, v_q.z) : v_q.z; vec2 at = (gl_FragCoord.xy + u_jitter - 0.5 * u_res) / (0.5 * u_res.y); if(SET == S_PASS){ vec3 D = way(at); gone = max(gone, stemsBefore(D, 0.5 * FOC * px * u_res.y / max(dot(D, AHEAD), 0.2) - 0.3)); }
    if(who == 4) KEPT = burns * (1.0 - gone); if(SET == S_HILL) gone = max(gone, heroHides(at)); else if(SET == S_VALLEY && (act() == RAIN || act() == SUNBREAK)) gone = max(gone, fallenHides(at));
    light *= 1.0 - gone; through = mix(through, vec3(1.0), gone);
}
// How far the song is: news of them runs along the edge of the land from one side of the picture to the other, a torch with a thread of
// embers behind it, to a fire that waits for it at home.
void beacon(out vec3 light, out vec3 through){
    vec2 q = v_q.xy; float from = v_a[0].x, now = v_a[0].y, home = v_a[0].z, there = v_a[0].w, px = 2.0 / u_res.y, gone = v_q.z; vec2 at = (gl_FragCoord.xy + u_jitter - 0.5 * u_res) / (0.5 * u_res.y);
    if(SET == S_HILL && !MOTHERS) gone = max(gone, heroHides(at)); else if(SET == S_VALLEY && (act() == RAIN || act() == SUNBREAK)) gone = max(gone, fallenHides(at));
    if(SET == S_PASS) gone = max(gone, stemsBefore(way(at), 9.0));
    int what = int(v_how.x + 0.5); float went = smoothstep(now + 0.002, now - 0.006, q.x) * smoothstep(from - 0.02, from + 0.02, q.x), w = max(0.0017, 0.9 * px), f = 0.40 + 2.0 * n3(vec3(24.0 * q.x, 0.9 * u_time, 3.0)) * n3(vec3(70.0 * q.x, 1.7 * u_time, 5.0)) + 1.3 * exp(-max(now - q.x, 0.0) / 0.09), under = smoothstep(0.022, 0.004, abs(q.y + 0.006));
    if(what == 0){ went *= SET == S_VALLEY ? 1.0 - BLACK : 1.0; light = went * (mix(emberlight(), goldlight(), 0.35) * 1.5 * f * exp(-sq(q.y / w)) + emberlight() * 0.13 * f * exp(-abs(q.y) / 0.011)); under *= went; }
    else if(SET == S_LETTER){ vec2 e = q - vec2(what == 1 ? now : home, 0.0); light = vec3(0.0); for(int i = NIL; i < (what == 1 ? 3 : 1); i++) light += what == 1 ? (i == 0 ? 0.85 : 0.55) * flame((e - vec2(0.012 * float(i * (3 - 2 * i)) * (1.0 + 7.0 * max(e.y + 0.05, 0.0)), -0.060 + 0.006 * float(i))) * (i == 0 ? 0.92 : 1.0 + 0.32 * float(i)), 0.37 + 0.21 * float(i), 1.0) : 0.9 * flame(e * 5.0, 0.71, 0.65); under = 0.0; }      // held out over the letter, near before us
    else if(what == 1){ vec2 e = q - vec2(now, 0.003); light = 1.2 * flame(e * 7.0, 0.37, 1.0) + (goldlight() + 0.5) * 2.0 * exp(-dot(e, e) / sq(0.0068)) + emberlight() * 0.12 * exp(-length(e) / 0.050) * smoothstep(0.12, 0.06, length(e)); under *= smoothstep(0.04, 0.01, abs(q.x - now)); }
    else { vec2 e = q - vec2(home, SET == S_PASS ? 0.004 : 0.002); light = flame(e * 9.0, 0.71, 0.65 + 0.9 * there) + emberlight() * (0.05 + 0.16 * there) * exp(-length(e) / 0.055) * smoothstep(0.12, 0.06, length(e)); under *= smoothstep(0.03, 0.01, abs(q.x - home)); }
    light *= 1.0 - gone; through = vec3(1.0 - 0.62 * under * (1.0 - gone));
}
void banner(out vec3 light, out vec3 through){
    light = vec3(0.0); through = vec3(1.0);
    vec2 q = v_q.xy, a = v_a[0].xy, b = v_a[0].zw; float px = v_how.y, own = v_how.w; vec3 S = v_sun.xyz;
    float thin = max(0.020, 0.62 * px), h = dot(q, b) / dot(b, b), pole = smoothstep(px, -px, max(length(q - b * sat(h)) - thin, -h * length(b) - 0.02)) * min(0.020 / (0.62 * px) , 1.0), knob = smoothstep(px, -px, length(q - vec2(0.0, 0.05)) - 0.045);
    // the cloth, in its own measure: x with the wind, y down
    float l = max(length(a), 0.05); vec2 d = a / l; float x = dot(q, d) / (1.75 * l), y0 = q.y - d.y * dot(q, d);
    float t = u_time * 1.15 + 20.0 * own, wave = sat(x) * (0.16 * sin(5.2 * x - 7.0 * t) + 0.07 * sin(11.0 * x - 10.5 * t + 2.0)), slope = sat(x) * (0.83 * cos(5.2 * x - 7.0 * t) + 0.77 * cos(11.0 * x - 10.5 * t + 2.0));
    float y = (-y0 + wave - 0.06 - 0.10 * x) / (0.92 - 0.22 * x), torn = 1.0 - 0.10 * n3(vec3(3.0 * y, own * 30.0, 1.0)) - 0.28 * smoothstep(0.35, 0.85, n3(vec3(9.0 * y, own * 30.0, 2.0))) * smoothstep(0.2, 0.6, n3(vec3(31.0 * y, own * 30.0, 3.0)));
    float e = min(min(x * 1.75 * l, (torn - x) * 1.75 * l), min(y, 1.0 - y) * 0.85 - 0.02 * n3(vec3(20.0 * x, own * 9.0, 4.0))), k = smoothstep(-px, px, e);
    vec3 c = vec3(0.0); float all_ = max(max(pole, knob), k);
    if(all_ > 0.002){
        vec3 dyed = mix(0.085 * emberlight(), 0.075 * mix(vec3(1.0), dye(C_LOW), 0.35), step(0.62, own)) * (0.55 + 0.9 * n3(vec3(x * 60.0, y * 30.0, own * 9.0))) * (0.6 + 0.8 * n3(vec3(x * 5.0, y * 4.0, own * 19.0)));
        // the sign of the spark on it: a star
        vec2 u = abs(vec2((x - 0.42) * 1.75, (y - 0.48) * 0.86)); float star = min(u.x + 6.0 * u.y - 0.20, 4.5 * u.x + u.y - 0.33); star = min(star, 0.8 * abs(u.x - u.y) * 7.0 + u.x + u.y - 0.19);
        dyed = mix(dyed, 0.26 * goldlight(), smoothstep(0.03, 0.0, star) * (0.55 + 0.45 * n3(vec3(x * 80.0, y * 50.0, 3.0))));
        float lit = 0.5 + 0.5 * slope * 0.8;
        c = dyed * (AMB * 2.2 + SUNC * (S.z > 0.0 ? 1.3 * sat(0.35 + 0.5 * lit) * S.z : 0.0) + SUNC * 1.25 * smoothstep(0.3, -0.7, S.z) * (0.35 + 0.65 * lit));
        c = mix(c, 0.05 * emberlight() * AMB * 2.0 + 0.05 * SUNC, max(pole, knob));
        c = mix(c, v_air.rgb, v_air.a);
    }
    light = c * all_; through = vec3(1.0 - all_);
}
#endif
#endif

#ifdef WF_RIBBON
#ifdef WF_VERTEX
// Over a half where the ground stands before a place, seen from the eye.
float behindHill(vec3 P){
    float s = -1.0; vec3 d = EYE - P;
    for(int i = 1; i <= 9; i++){ float a = 0.34 * sq(float(i) / 9.0) + 0.004; vec3 Q = P + d * a; s = max(s, hillAt(Q.xz, 0) - Q.y); }
    return sat(0.49 + s / 0.8);
}
// Over a half where the gorge bends and its rock stands before a place, seen from the eye.
float gorgeHides(vec3 P){
    vec3 d = P - EYE; float far = length(d), s = 0.0; if(far < 5.0) return 0.0;
    for(int i = NIL; i < 36; i++){ vec3 Q = EYE + d * mix(0.06, 1.0 - 2.2 / far, float(i) / 35.0); float x = Q.x - winds(Q.z); s = max(s, 0.48 - (gorge(Q.y, Q.z, x > 0.0 ? 1.0 : -1.0) - abs(x)) / 0.7); if(s > 1.0) break; }
    return sat(s);
}
// The edge of the land where the picture's column X is, and what of it something nearer hides.
float rimAt(vec2 e){
    float s = farRidge(atan(e.x, e.y));
    if(SET == S_HILL) for(int i = 0; i < 30; i++){ float t = 8.0 + 1.25 * float(i); s = max(s, (hillAt(EYE.xz + t * e, 0) - EYE.y) / t); }
    if(SET == S_WALL) for(int i = 0; i < 26; i++){ float t = 14.0 + 3.6 * float(i); s = max(s, (wallLand(EYE.xz + t * e) - EYE.y) / t); }
    return s;
}
float edgeOf(float X, out float gone){
    gone = 0.0; if(SET == S_CANYON) return onto(onLedge(X, 0.10, 15) + vec3(0.0, 0.05, 0.0)).y;      // in the pass: the path along its walls
    float s = 0.0; for(int i = 0; i < 5; i++){ vec3 D = way(vec2(X, s)); float l = length(D.xz); s += FOC * (rimAt(D.xz / l) - D.y / l); } s -= SET == S_RIDGE ? 0.020 : 0.008;
    if(SET == S_CITY){ vec3 D = way(vec2(X, s)); float t = 8.0; for(int i = 0; i < 44; i++){ float h = cityWay(EYE + t * D - CITY, 0); if(h < 0.05){ gone = 1.0; break; } t += max(h, 0.3); if(t > 170.0) break; } }
    return s;
}
const int THREAD = 8, METER = 10;                                         // ribbons side by side; and with the torch, and the fire at home
void drawBeacon(int id, vec2 at, out vec2 p){
    p = vec2(9.0); if((SET == S_CANYON || SET == S_PASS) && id <= THREAD) return;      // no skyline there: a messenger carries it himself
    float home = 0.87 * u_res.x / u_res.y, from = -home, now = meterAt(), X = id < THREAD ? mix(from - 0.10, home + 0.10, (float(id) + at.x) / float(THREAD)) : id == THREAD ? now : home, gone, y = edgeOf(X, gone);
    if(SET == S_LETTER){                                                  // before the letter: the torch is near, and the fire far off behind it
        if(id < THREAD) return; float wide = id == THREAD ? 1.28 : 0.22; vec2 c = id == THREAD ? vec2(now, 0.46) : vec2(home, 0.52), q = wide * vec2(2.0 * at.x - 1.0, at.y);
        v_kind = BEACON; v_q = vec3(c.x + q.x, q.y, 0.0); v_a[0] = vec4(from, now, home, 0.0); v_how.x = float(id - THREAD + 1); p = c + q; return;
    }
    if(id >= THREAD) X = clamp(X + 0.13 * (2.0 * at.x - 1.0), -home - 0.13, home + 0.13); if(SET == S_PASS) y = onto(HOME_).y; if(id == THREAD) y += 0.0018 * abs(sin(PI * u_beat.x));      // as it runs, it goes up and down a little
    v_kind = BEACON; v_q = vec3(X, 0.115 * at.y, gone); v_a[0] = vec4(from, now, home, smoothstep(0.945, 0.980, progress())); v_how.x = float(max(id - THREAD + 1, 0)); p = vec2(X, y + 0.115 * at.y);
}
bool onHill(int i, out Man m){
    // over the crest they come, two with every beat, and the one they called their own in the middle
    float t = since(), b = beats(), n = float(i / 2), side = i % 2 == 0 ? 1.0 : -1.0, own = hash11(float(i) + 0.5), from = act() == HOME ? -9.0 : 44.0 + n;
    float X = 9.5 + side * (1.35 + 0.98 * n) + 0.22 * (own - 0.5);
    m = son(vec3(0.0), PI, STANDS, own);
    if(i >= 150 || b < from || X < (act() == HILL ? -18.4 : -24.0) || X > (MOTHERS ? 31.0 : act() == HOME ? 20.5 : 27.0)) return false;      // nobody stands before the messenger's torch or the fire at home
    float come = act() == HOME ? 1.0 : ease((b - from) / 5.0), z = 27.6 + 0.5 * (hash11(float(i) + 7.0) - 0.5);
    m.at = vec3(X, 0.0, z + 4.5 * (1.0 - come));
    m.yaw = PI + 0.5 * (hash11(float(i) + 9.0) - 0.5);
    if(come < 1.0){ m.pose = MARCHES; m.step = 0.5 * b + 0.5 * own; }
    float note = specSoft(0.10 + 0.75 * sat((X + 24.0) / 55.0), 0.0, 2.0);
    m.spark = come * (0.55 + 0.9 * note * note) * (act() == HOME ? 0.8 : 1.0); m.beam = 0.5 + 2.2 * note * note;
    return true;
}
Man onField(int i){                                                       // from the last rank to the first
    int rank, file; float own, b = beats(); vec2 x = fieldPlace(i, file, rank, own);
    float note = fieldNote(float(file), float(rank), own), k = fieldKick(x.y);
    Man m = son(vec3(x.x, 0.0, x.y), PI + 0.12 * (own - 0.5), MARCHES, own);
    m.step = 0.5 * b + 0.05 * (fract(own * 13.7) - 0.5);
    float wakes = smoothstep(0.0, 0.5, since() - 0.012 * x.y);
    m.spark = wakes * (0.30 + 1.7 * note + 0.7 * k); m.beam = wakes * (0.5 + 9.0 * note * note + 1.2 * k);
    return m;
}
// The n-th of N in a row, from its far ends to the one at c, before us: so the nearer always hides the farther.
int inward(int n, int N, float c){
    c = clamp(c, 0.0, float(N - 1)); int far_ = int(abs(2.0 * c - float(N - 1))); bool lo = 2.0 * c > float(N - 1);
    if(n < far_) return lo ? n : N - 1 - n;
    int d = n - far_; return lo ? (d % 2 == 0 ? N - 1 - d / 2 : far_ + d / 2) : (d % 2 == 0 ? d / 2 : N - 1 - far_ - d / 2);
}
// The shield wall: 0 .. 1,999 march in it, from the farthest file to the nearest; the sixty after them run down the hill to its head.
bool atWall(int i, out Man m){
    float b = beats(), x = since() / lasts();
    if(i < 2000){
        int file = i / 250, row = i % 250; float own = hash21(vec2(file, row) + 23.0); vec2 h = hash22(vec2(row, file) + 31.0) - 0.5;
        m = son(vec3((float(row) + 0.3 * h.x) * DEEP_, 0.0, (float(file) + 0.26 * h.y) * WIDE_), -0.5 * PI + 0.10 * (own - 0.5), MARCHES, own);
        if(abs(m.at.x - EYE.x) > 150.0 && file > 1) return false;
        float d = (m.at.x - EYE.x + 1.6) / 11.0, s = specSoft(0.04 + 0.90 * sat(0.5 + 0.85 * d), 0.07 * float(file) / 4.267, 1.6), note = s * s, k = 0.0;
        for(int n = 0; n < 5; n++){ float a = u_strokes[n].x + within(); k += u_strokes[n].z * bell((m.at.x - 60.0 * a) / (5.0 + 20.0 * a)) * exp(-a / 1.3) * smoothstep(-0.01, 0.03, a); }
        m.guard = 0.92 * smoothstep(0.0, 4.0, float(row)); m.step = 0.5 * b + 0.04 * (fract(own * 13.7) - 0.5); m.raise = 0.30 * note; m.spark = (0.45 + 1.5 * note + 0.5 * min(k, 1.0)) * exp(-abs(m.at.x - EYE.x) / 70.0); m.beam = 0.5 + 3.0 * note;
        return true;
    }
    int j = i - 2000; if(j > 59) return false;
    // sixty more, out of the gray
    float own = hash11(float(j) + 60.5), file = float(j % 8), row = float(j / 8) + 1.0, u = (x - 0.465 - 0.050 * own) / 0.235; vec2 h = hash22(vec2(j, 3) + 5.0) - 0.5;
    vec3 to = vec3(-row * DEEP_, 0.0, file * WIDE_), from = vec3(-15.0 + 22.0 * h.x, 0.0, 27.0 + 8.0 * h.y);
    if(u < 0.0) return false;
    float s = sat(u), go = s * s * (3.0 - 2.0 * s) * 0.5 + 0.5 * s; vec3 P = mix(from, to, go);
    P.x += 3.0 * sin(PI * s) * h.x; P.y = wallLand(P.xz);
    vec3 way_ = to - from; bool there = s >= 1.0;
    m = son(P, there ? -0.5 * PI : atan(way_.x, way_.z) * (1.0 - smoothstep(0.85, 1.0, s)) - 0.5 * PI * smoothstep(0.85, 1.0, s), s > 0.93 ? MARCHES : RUNS, own);
    m.step = s > 0.93 ? 0.5 * b : 0.72 * b + own; m.spark = smoothstep(0.0, 0.06, u) * (1.1 + 0.7 * kicked(0.3)); m.beam = 2.2 + 2.0 * kicked(0.3);
    return true;
}
// The crescent, row after row from the last to the first, and in each from the ends of it to the one before us.
bool onRidge(int i, out Man m){
    int row = 4 - i / ROW, n = i % ROW; if(row < 0) return false;
    int k = inward(n, ROW, (atan(EYE.x, EYE.z) / ARC * 0.5 + 0.5) * float(ROW - 1));
    float own = hash21(vec2(row, k) + 71.0), u = (float(k) + 0.5 + 0.40 * (fract(own * 5.7) - 0.5) + 0.5 * float(row % 2)) / float(ROW), a = ARC * (2.0 * u - 1.0), r = BOW + STEP * (float(row) + 0.5 * (fract(own * 9.1) - 0.5));
    m = son(vec3(r * sin(a), 0.0, r * cos(a)), a + PI + 0.24 * (own - 0.5), STANDS, own); m.at.y = ridgeTop(a) + RISE_ * (r - BOW) / STEP - 0.02;
    float s = specSoft(0.03 + 0.92 * abs(2.0 * u - 1.0), 0.055 * float(row) / 4.267, 1.8), note = s * s * (0.35 + 1.3 * fract(own * 3.3)), up = 0.0, k2 = 0.0;
    for(int q = 0; q < 6; q++){ float g = u_strokes[q].x + within() - 0.16 * abs(a - 0.5) - 0.02 * own; up = max(up, u_strokes[q].z * smoothstep(0.0, 0.09, g) * (1.0 - smoothstep(0.16, 0.62, g))); k2 = max(k2, u_strokes[q].z * smoothstep(0.0, 0.03, g) * exp(-max(g, 0.0) / 0.45)); }
    m.lift = 0.10 + 0.88 * up; m.raise = 0.06 * up; m.spark = 0.25 + 1.6 * note + 0.6 * k2; m.beam = 0.5 + 8.0 * note + 1.6 * k2;
    return true;
}
void ribbon(int id, vec2 at, out vec2 p){
    view();
    p = vec2(9.0); v_kind = NOBODY; v_axes = v_turn = v_how = v_heart = v_air = v_sun = vec4(0.0); v_q = vec3(0.0); for(int i = 0; i < 8; i++) v_a[i] = vec4(0.0); v_z[0] = v_z[1] = vec4(0.0); v_lit = 1.0;
    if(id < METER){ drawBeacon(id, at, p); return; }                      // behind all that lives
    if(SET == S_LETTER) return;
    id -= METER;
    // what it is: a man, a banner or smoke; and how high over its foot the air before it is measured
    int what = NOBODY; Man m = son(vec3(0.0), 0.0, STANDS, 0.5); vec3 P = vec3(0.0), wind = vec3(0.95, 0.04, -0.25); vec2 half_ = vec2(0.0); float up = 0.9, blur = 0.0, high = 3.9, own = 0.0, much = 0.0; bool hides = false;
    if(SET == S_FIELD){
        // eight rows of companies, and before each of them its five banners and the dust it raises
        const int EACH = 250 + 5 + 1; int k = id / EACH, n = id - k * EACH, row = 7 - k;
        if(k > 7) return;
        if(n < 250){ m = onField(row * 250 + 249 - n); what = MAN; }
        else if(n < 255){ float co = float(n - 250), x = (co - 2.0) * COX + 0.6 * (hash21(vec2(co, row)) - 0.5); P = vec3(x, 0.0, float(row) * COZ + fieldFront(x, co, float(row)) - 1.2); wind = vec3(0.93, 0.03, -0.35); own = hash21(vec2(co, row) + 5.0); up = 3.0; what = BANNER; }
        else { P = vec3(0.35 * EYE.x + 6.0 * sin(3.7 * float(k)), 2.6, float(row) * COZ - 1.6); half_ = vec2(64.0, 5.0); much = 0.50; own = float(k); what = SMOKE; }
    }
    else if(SET == S_WALL){
        // smoke behind them, the wall, and the dust before it; the sixty come before or after it as they are farther or nearer
        const int EACH = 260; int k = (id - 60) / EACH, n = id - 60 - k * EACH, i = 2000 + id;
        if(id >= 60){
            if(k > 7) return;
            int row = inward(min(n, 257), 258, EYE.x / DEEP_ + 8.0) - 8, file = 7 - k; i = row >= 0 ? file * 250 + row : 2000 + (-1 - row) * 8 + file;
        }
        if(id < 60 || n < 258){ if(!atWall(i, m) || (id < 60) != (m.at.z > 9.5 && i >= 2000)) return; what = MAN; }
        else if(n == 258 && k % 2 == 0){ float x = 14.0 * floor(EYE.x / 14.0) + 14.0 * (float(k / 2) - 1.5); if(x <= -2.0) return; P = vec3(x, 0.0, float(7 - k) * WIDE_ - 0.55); high = 4.0; wind = vec3(0.95, 0.05, 0.2); own = hash11(x); up = 3.0; what = BANNER; }
        else if(n == 259 && (k == 2 || k == 5 || k == 7)){ P = vec3(EYE.x + AHEAD.x * 6.0, 1.4, float(7 - k) * WIDE_ - (k == 7 ? 1.6 : 0.5)); half_ = vec2(24.0, 3.0); much = k == 7 ? 0.34 : 0.42; own = float(k); what = SMOKE; }
    }
    else if(SET == S_VALLEY){                                             // row after row, the farthest first; the commander where he is; and rain before all
        int i = SONS - 1 - id, a = act(); float x = since() / lasts();
        if(id == SONS && WET > 0.0){ v_kind = RAINS; p = vec2(2.0 * u_res.x / u_res.y * at.y * 0.55, 2.2 * at.x - 1.1); v_q = vec3(p, 0.0); }      // rain before all of it
        if(id >= SONS) return;
        vec2 w = valleyPlace(i, own); m = son(vec3(w.x, 0.0, w.y), TAU * fract(own * 5.3), RISES, own);
        bool fell = i < 210; float thr = 0.86 * hash11(float(i) + 88.0), stood = 1.0, on = 1.0;
        if(a == RAIN){ stood = 0.0; on = fell ? 0.55 * smoothstep(thr * 0.12 + 0.05, 0.0, x - 0.375) * (0.6 + 0.4 * n3(vec3(3.0 * u_time, own * 90.0, 1.0))) : 0.0; if(!fell) return; }
        if(a == SUNBREAK){ stood = fell ? 0.36 * ease((x - 0.52 - 0.35 * thr) / 0.25) : 1.0; on = fell ? 1.0 * smoothstep(0.0, 0.10, x - 0.50 - 0.45 * thr) : 0.0; if(!fell && x < 0.4) return; }
        if(a == COUNT){ float c = counted(); stood = fell ? 0.36 + 0.64 * ease((c - 0.75 * thr) / 0.18) : 1.0; on = fell ? 0.8 + 0.5 * kicked(0.2) : 0.7; }
        if(a == DARK || a == NIGHT){ on = a == NIGHT ? 1.5 * smoothstep(1.25, 0.8, since()) : 1.5 * smoothstep(0.0, 0.05, heard() - 0.74 * hash11(float(i) + 188.0) - 0.02); m.lift = FLOOD; }
        if(stood >= 1.0) m.pose = STANDS;
        m.up = stood; m.yaw = mix(m.yaw, PI + 0.9 * (own - 0.5) + (m.yaw > PI + PI ? TAU : 0.0), ease(stood * 1.6 - 0.6)); m.spark = on; m.beam = stood > 0.2 ? 0.5 + 3.0 * sq(specSoft(0.05 + 0.9 * own, 0.0, 2.0)) + 5.0 * BLACK * on : 0.4;
        if(m.up < 0.05) m.at.y = -0.02;
        if(i == 21){                                                      // the commander
            m = son(GRIEF, 0.5 * PI + 2.55, MOURNS, 0.31); m.who = 1; m.tall = 1.12; m.spark = 0.0; m.beam = 0.0; if(a == RAIN) m.lift = ease((x - 0.46) / 0.08) * (1.0 - ease((x - 0.60) / 0.07));
            if(a == COUNT){ m.pose = RISES; m.up = 0.66 + 0.34 * ease(1.6 * counted() - 0.5); if(m.up >= 0.999) m.pose = STANDS; }
            if(a == DARK || a == NIGHT) m.pose = STANDS;
        }
        if(m.at.z < EYE.z + 0.9) return;
        m.lit = a == SUNBREAK ? inShaft(m.at + vec3(0.0, 0.6 * m.tall, 0.0)) : 1.0; up = 0.5; what = MAN;
    }
    else if(SET == S_CITY){
        float yaw, u; if(!inCity(id, P, yaw, u, own)) return;
        m = son(P, yaw, STANDS, own); float s = specSoft(0.03 + 0.92 * abs(2.0 * fract(u + 0.5) - 1.0), 0.0, 1.8), note = s * s * (0.35 + 1.3 * fract(own * 3.3)), k = kicked(0.35);
        m.lift = 0.55 + 0.45 * sin(TAU * (0.5 * beats() + 0.3 * own)); m.torch = own > 0.30 ? 0.85 + 0.3 * k : 0.0; m.spark = 0.22 + 1.9 * note + 0.4 * k; m.beam = P.y - CITY.y > 2.0 ? 0.8 + (12.0 + 12.0 * smoothstep(0.75, 1.0, since() / lasts())) * note + 2.0 * k : 0.7; up = 1.0; what = MAN;
    }
    else if(SET == S_PASS){                                               // two abreast, from the farthest to the one before us
        const int LONG_ = 46; if(id > 2 * LONG_) return; int k = LONG_ - 1 - id / 2, side = id % 2; float e = float(side) - 0.5; own = hash21(vec2(k, side) + 7.0);
        float z = crept() + 2.7 + 2.05 * float(k) + 0.9 * float(side) + 0.5 * (own - 0.5), over = z - 89.5; P = vec3(trail(z) + e * 1.9 + 0.35 * (own - 0.5), 0.03, z); float yaw = atan(trail(z + 0.5) - trail(z - 0.5), 1.0);
        if(over > 0.0){                                                   // before the ditch they part, and go round it to both sides
            float go = over / 40.4 + 0.03, a = 0.30 + 2.0 * e * go; if(go > 1.45) return; float r = 40.4 + 1.3 * (own - 0.5); vec3 Q = CITY + vec3(r * sin(a), 0.03, -r * cos(a)); float in_ = ease(over / 3.0); P = mix(P * vec3(1.0, 1.0, 0.0) + vec3(0.0, 0.0, 89.5), Q, in_); yaw = 2.0 * e * (0.5 * PI - 2.0 * e * a) * in_;
        }
        if(id == 2 * LONG_){ m = son(RUNNER, RUNWAY, RUNS, 0.22); m.step = 0.5 * beats(); m.torch = 1.1; m.who = 4; }      // and the one who carries their letter, through the trees
        else { m = son(P, yaw, CREEPS, own); m.step = 0.5 * beats() + 0.5 * float(side) + 0.10 * own; } m.spark = m.who == 4 ? 0.0 : 0.10; m.beam = 0.0; m.lit = 0.15 + 0.85 * gapAt(m.at + vec3(0.0, 1.0, 0.0)); up = 0.7; what = MAN;
    }
    else if(SET == S_CANYON){                                             // from the farthest to the nearest: a torch on this side, a torch on that, and two between them
        const int SEEN = 64; if(id > SEEN) return; int k = int(floor((EYE.z - 5.0) / APART * 2.0)) + SEEN - id, i = k / 2; what = MAN;
        if(id == SEEN){ m = son(RUNNER, RUNWAY, RUNS, 0.22); m.step = 0.75 * u_beat.y * frozen(); m.torch = 1.1; m.who = 4; m.spark = 0.0; }      // the one who carries their letter runs along the ledge with a torch
        else {
            if(k < 0 || i >= TORCHES) return;
            own = hash11(float(k) + 17.0); float lit = torchLit(i), side = i % 2 == 0 ? -1.0 : 1.0; bool holds = k % 2 == 0;
            if(holds) P = torchAt(i); else { side = -side; float z = 5.0 + APART * (float(i) + 0.45 + 0.2 * (own - 0.5)); P = vec3(winds(z) + side * (gorge(1.0, z, side) - 1.0), 0.05, z); }
            m = son(P, PI - side * (holds ? 0.75 : 0.55), STANDS, own); m.spark = (holds ? 0.25 : 0.20) + 0.5 * min(lit, 1.0); m.beam = 0.5;
            if(holds) m.torch = max(lit, 0.001) * (i == TORCHES - 6 && since() > 0.94 * lasts() ? 1.0 + 1.2 * u_act.w : 1.0);
            blur = 0.55 * u_dt * (runs(frozen() + 0.05) - runs(frozen() - 0.05)) / 0.4 * abs(dot(m.at - EYE, RIGHT)) / max(m.at.z - EYE.z, 1.0);
        }
    }
    else if(SET == S_RIDGE){
        if(id < 41){ float u = (float(id) + 0.5) / 41.0, a = ARC * (2.0 * u - 1.0), r = BOW + STEP * 5.0; P = vec3(r * sin(a), ridgeTop(a) + RISE_ * 5.0, r * cos(a)); high = 4.6; own = hash11(float(id) + 0.7); up = 0.0; what = BANNER; }      // their banners stand behind them
        else if(onRidge(id - 41, m)) what = MAN;
    }
    else {
        bool is = false, home = act() == HOME; hides = true;
        if(id == 0){                                                      // the commander
            float come = home ? 1.0 : ease((beats() - 60.0) / 5.0);
            m = son(vec3(9.5, 0.0, 27.2 + 4.5 * (1.0 - come)), PI + 0.25, come < 1.0 ? MARCHES : STANDS, 0.31); m.who = 1; m.tall = 1.12; m.step = 0.5 * beats();
            is = (home || beats() > 60.0) && !MOTHERS;
        } else if(id <= 150) is = onHill(id - 1, m);
        else if(id == 151 && home && AS < 0){ m = son(vec3(0.78, 0.0, 4.50), -0.5 * PI - 0.12, KNEELS, 0.44); m.spark = 0.0; up = 0.6; is = true; hides = false; }      // and one of them, home again, kneels beside the swords his father buried
        if(MOTHERS && id > 0){ is = is && id <= 34; m.who = 3; m.tall *= 0.93; m.pose = STANDS; m.spark = 0.55 + 0.3 * kicked(0.3); m.beam = 0.9; }
        if(!is) return;
        m.at.y = hillLand(m.at.xz, 1) - 0.03; what = MAN; if(hides && act() == HILL) blur = 0.34 * (1.0 - ease((since() - 0.60 * lasts()) / (0.11 * lasts())));
    }
    if(what == SMOKE){ drawSmoke(P, half_, at, much, own, p); return; }
    if(what == NOBODY) return;
    vec4 air = airTo((what == MAN ? m.at : P) + vec3(0.0, up, 0.0));
    if(what == BANNER){ drawBanner(P, high, normalize(wind), own, at, air, p); return; }
    drawMan(m, at, air, blur, p); if(p.x > 8.0) return;
    // where the hill stands before him, or the city, or the rock
    P = m.at + UP * (v_q.y + 0.9 * m.tall);
    if(SET == S_CITY) v_q.z = cityHides(P); else if(SET == S_CANYON && m.who != 4) v_q.z = gorgeHides(P + RIGHT * v_q.x); else if(SET == S_HILL && hides) v_q.z = behindHill(P + RIGHT * v_q.x);
}
#else
// Smoke that drifts between them, with the sun behind it.
void smoke(out vec3 light, out vec3 through){
    light = vec3(0.0); through = vec3(1.0);
    vec2 q = v_q.xy, h = v_how.xy, e = 1.0 - abs(q) / h; float own = v_how.w, u = u_clock;
    vec3 P = v_axes.xyz + RIGHT * q.x + UP * q.y; if(P.y < -0.2) return;
    vec3 a = vec3(0.13 * P.x + 0.22 * u, 0.24 * P.y - 0.16 * u, 0.13 * P.z + 0.05 * u);
    a.xy += 0.7 * (n32(a * 1.7 + 3.0) - 0.5);
    float n = 0.55 * n3(a) + 0.28 * n3(TURN * a * 2.2 + 5.0) + 0.17 * n3(a * 4.9 + 1.0);
    float k = v_how.z * smoothstep(0.42, 0.74, n) * smoothstep(0.0, 0.35, e.x) * smoothstep(0.0, 0.5, 1.0 - q.y / h.y) * smoothstep(-0.2, 0.6, P.y) * exp(-max(P.y, 0.0) / 2.6) * smoothstep(1.0, 7.0, v_axes.w);
    vec4 air = airTo(P);
    light = k * mix(air.rgb * (0.7 + 0.8 * n), air.rgb, air.a); through = vec3(1.0 - k);
}
void ribbon(out vec3 light, out vec3 through){
    view(); light = vec3(0.0); through = vec3(1.0);
    if(v_kind == MAN) man(light, through);
    else if(v_kind == SMOKE) smoke(light, through);
    else if(v_kind == BANNER) banner(light, through);
    else if(v_kind == BEACON){ beacon(light, through); return; }          // it burns also where all else is dark
    else if(v_kind == RAINS){
        vec2 p = v_q.xy; float slow = act() == RAIN || act() == SUNBREAK ? 1.0 : 1.7;
        float a = 0.75 * rainAt(p, 31.0, 0.17, 1.05 * slow, 3.0) + 0.40 * rainAt(rot(0.03) * p, 11.0, 0.30, 1.5 * slow, 11.0);
        vec3 D = way(p); float gold = act() == COUNT ? 0.30 : act() == SUNBREAK ? min(1.6 * shafts(D, 30.0), 1.0) : 0.0;
        light = WET * a * (0.070 * (vec3(1.0) + 0.45 * dye(C_LOW)) * (act() == COUNT ? 0.5 : 1.0) + 0.50 * goldlight() * gold);
    }
    light = light * LIT + KEPT;
}
#endif
#elif defined(WF_VERTEX)
// Sparks of their torches, drops that break on a shield, and motes in the first sun.
void particle(int id, out vec2 p, out float radius, out vec3 light){
    view(); p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    float own = hash11(float(id) + 0.5); vec3 r = vec3(hash22(vec2(id, 5)), hash11(float(id) + 9000.5)); float px = 2.0 / u_res.y;
    if(SET == S_VALLEY){
        if(WET < 0.2 || act() == COUNT || id >= 2700) return;
        int g = id / 6, k = id % 6; float each = 0.80 + 0.3 * hash11(float(g) + 1.0), at = u_time / each + 7.0 * hash11(float(g) + 2.0), n = floor(at), t = (at - n) * each; vec2 h = hash22(vec2(g, n)), e = hash22(vec2(id, n) + 3.0);
        vec3 P, up = vec3(0.0, 1.0, 0.0); float s = 1.0;
        if(g < 170){ vec2 q = vec2(1.0, 1.3) * (h - 0.5) + vec2(0.0, 0.1); if(outline(q) > -0.01) return; mat3 T = fallenTurn(); P = FALLEN + T * vec3(q, bow(q) + 0.02) * 0.86; up = normalize(T[2] + vec3(0.0, 0.8, 0.0)); if(P.y < 0.03) return; }
        else { P = vec3(EYE.x + 7.0 * (h.x - 0.5), 0.01, EYE.z + 1.0 + 7.0 * h.y * h.y); s = 0.8; }
        float a = TAU * (float(k) + e.x) / 6.0; P += (0.32 * (0.4 + e.y) * vec3(cos(a), 0.0, sin(a)) + up * (0.75 + 0.7 * e.x)) * s * t; P.y -= 2.2 * t * t; if(P.y < 0.0) return;
        vec3 o = onto(P); if(o.z < 0.3) return; p = o.xy; radius = max(0.0042 * FOC / o.z, 0.7 * px); float sun = act() == SUNBREAK ? inShaft(P) : 0.0;
        light = WET * ((vec3(1.0) + 0.45 * dye(C_LOW)) * 0.10 + 1.0 * goldlight() * sun) * smoothstep(0.55, 0.15, t) * min(o.z / 2.0, 1.0);
        return;
    }
    if(SET == S_LETTER){                                                  // off the torch
        if(id >= 150) return; float at = u_time / (0.7 + 0.8 * own) + r.x, n = floor(at), f = at - n; vec2 h = hash22(vec2(id, n));
        vec3 P = TORCH_ + vec3(0.024 * (h.x - 0.5) + 0.10 * f * f * (h.y - 0.35), 0.03 + 0.20 * f * (0.4 + h.y), 0.03 * (h.y - 0.5)) + 0.05 * f * (vec3(n32(vec3(9.0 * h, 1.3 * u_time)), 0.5) - 0.5), o = onto(P); if(o.z < 0.1) return;
        p = o.xy; radius = max(0.0006 * (0.6 + 0.8 * r.y) * FOC / o.z, 0.8 * px); light = mix(emberlight(), goldlight(), r.z) * 1.7 * smoothstep(0.0, 0.1, f) * sq(1.0 - f) * (0.3 + sq(h.x)) * LIT; return;
    }
    bool sparks = SET == S_FIELD || SET == S_CANYON || SET == S_CITY, motes = SET == S_HILL; if(!sparks && !motes) return;
    int many = SET == S_CITY ? 2000 : SET == S_FIELD ? 1800 : SET == S_CANYON ? 700 : 900; if(id >= many) return;
    float t = SET == S_CANYON ? u_time - since() + frozen() : u_time; vec3 L = SET == S_CITY ? vec3(120.0, 60.0, 110.0) : SET == S_FIELD ? vec3(34.0, 13.0, 34.0) : SET == S_CANYON ? vec3(8.0, 7.0, 16.0) : vec3(5.0, 2.6, 6.0);
    vec3 v = motes ? vec3(0.05, 0.012, 0.02) * (0.5 + own) : vec3(0.5, 0.7 + 1.3 * own, -0.25) * (SET == S_CITY ? 2.2 : 1.0), C = SET == S_CITY ? vec3(0.0, 24.0, 0.0) : EYE + AHEAD * 0.45 * L.z + vec3(0.0, motes ? 0.3 : 0.18 * L.y, 0.0);
    vec3 f = fract(r + (v * t - C) / L), P = C + (f - 0.5) * L; P += (motes ? 0.05 : 0.35) * (vec3(n32(vec3(0.8 * P.xy, 0.5 * t)), n3(vec3(0.8 * P.zx, 0.5 * t + 5.0))) - 0.5) * (SET == S_CITY ? 4.0 : 1.0);
    vec3 o = onto(P); if(o.z < 0.35) return; f = 1.0 - abs(2.0 * f - 1.0); float in_ = smoothstep(0.0, 0.25, f.x) * smoothstep(0.0, 0.25, f.y) * smoothstep(0.0, 0.25, f.z), beat = sin(t * (5.0 + 9.0 * own) + 40.0 * r.x);
    p = o.xy; radius = max((SET == S_CITY ? 0.055 : motes ? 0.0022 : 0.0075) * (0.6 + 0.8 * r.y) * FOC / o.z, 0.75 * px); float fall = min(sq((SET == S_CITY ? 0.055 : motes ? 0.0022 : 0.0075) * FOC / o.z / radius) * 2.0, 1.0);
    if(motes){ if(P.y < hillAt(P.xz, 0)) return; light = in_ * fall * (DAWN > 0.5 ? goldlight() * (0.10 + 1.1 * pow(max(dot(normalize(P - EYE), SUN), 0.0), 8.0)) : nightlight() * 0.05) * (0.6 + 0.4 * beat) * LIT; return; }
    if(SET == S_CITY){ vec3 Q = P - CITY; if(length(Q.xz) > 46.0 || Q.y < 2.0 || (Q.y < 25.0 && cityWay(Q, 0) < 0.4)) return; in_ *= cityHides(P) > 0.5 ? 0.0 : 1.0; }
    if(SET == S_CANYON && canyonWay(P, 0) < 0.1) return;
    light = in_ * fall * mix(emberlight(), goldlight(), 0.5 * r.z) * (1.1 + 0.7 * beat) * (0.10 + 2.6 * sq(sq(hash11(float(id) + 4000.5)))) * (SET == S_CANYON ? sat(counted() * 6.0) : 1.0) * (0.7 + 0.8 * kicked(0.3)) * LIT;
}
#endif

#if !defined(WF_VERTEX) && !defined(WF_RIBBON)
// ------------------------------------------------------------------------------------------------ the sky
// From the middle of the sun or the moon, in the picture: so it is round wherever it stands in it.
vec2 fromSun(vec3 D){ return dot(D, AHEAD) > 0.05 && dot(SUN, AHEAD) > 0.05 ? (vec2(dot(D, RIGHT), dot(D, UP)) / dot(D, AHEAD) - vec2(dot(SUN, RIGHT), dot(SUN, UP)) / dot(SUN, AHEAD)) * dot(SUN, AHEAD) : vec2(acos(clamp(dot(D, SUN), -1.0, 1.0)), 0.0); }
vec3 nightSky(vec3 D){
    float up = D.y; vec2 q = vec2(atan(D.x, D.z), up);
    vec3 c = mix(0.62 * C_LOW, 0.10 * C_LOW + 0.7 * C_BG, smoothstep(-0.02, 0.60, up));
    float m = max(dot(D, SUN), 0.0), near = acos(min(m, 1.0)); vec2 o = fromSun(D); float disc = length(o);
    // long streaks of thin cloud, lit by the moon behind them
    vec3 a = vec3(q.x * 1.5 + 0.010 * u_clock, up * 5.2 - 0.9 * q.x, 0.02 * u_clock + 9.0 * u_seed);
    a.xy += 0.55 * (n32(a * 1.3 + 5.0) - 0.5);
    float n = 0.50 * n3(a) + 0.26 * n3(TURN * a * vec3(2.3, 2.3, 2.3) + 3.0) + 0.14 * n3(a * vec3(4.0, 7.0, 4.0) + 7.0) + 0.07 * n3(a * vec3(8.0, 17.0, 8.0) + 1.0);
    float cloud = smoothstep(0.40, 0.70, n), body = smoothstep(0.46, 0.68, n);
    c *= mix(1.0, 0.55, cloud * smoothstep(0.15, 0.7, near));
    c += nightlight() * (0.022 + 0.21 * exp(-near / 0.30)) * cloud * (0.25 + 1.0 * body);
    float thin = smoothstep(0.62, 0.36, n);
    c += nightlight() * (0.10 * exp(-near / 0.22) + 0.40 * exp(-sq(near / 0.085)) * (0.25 + 1.2 * body) + 2.6 * smoothstep(0.0385, 0.0365, disc) * thin * (0.62 + 0.38 * sqrt(max(1.0 - sq(disc / 0.039), 0.0))) * (1.06 - 0.40 * smoothstep(0.30, 0.80, 0.50 * n3(vec3(44.0 * o, 3.4)) + 0.32 * n3(vec3(97.0 * o, 5.0)) + 0.18 * n3(vec3(230.0 * o, 7.0)))));
    c += (icelight() + 0.4) * 0.40 * (0.9 * stars(q * vec2(0.9, 1.0) * 2.2 + 3.0, 9.0) + 0.6 * stars(q * vec2(0.9, 1.0) * 3.4 + 7.0, 13.0)) * (1.0 - 0.9 * cloud) * smoothstep(0.02, 0.18, up);
    return c;
}
vec3 dawnSky(vec3 D){
    float up = max(D.y, 0.0); vec2 q = vec2(atan(D.x, D.z), up);
    vec3 S = SUN; float near = acos(clamp(dot(D, S), -1.0, 1.0));
    vec3 gold = goldlight(), ember = emberlight();
    vec3 c = mix(0.62 * gold, 0.40 * ember, smoothstep(0.0, 0.22, up));
    c = mix(c, 0.62 * C_LOW + 0.045 * ember + 0.03 * gold, smoothstep(0.10, 0.56, up));
    c *= mix(0.35, 1.0, exp(-near / 1.1));
    vec3 a = vec3(q.x * 1.7 + 0.012 * u_clock, up * 8.0 - 0.5 * q.x, 0.02 * u_clock + 9.0 * u_seed);
    a.xy += 0.6 * (n32(a * 1.3 + 5.0) - 0.5);
    float n = 0.50 * n3(a) + 0.26 * n3(TURN * a * 2.3 + 3.0) + 0.14 * n3(a * vec3(4.0, 7.0, 4.0) + 7.0) + 0.07 * n3(a * vec3(8.0, 17.0, 8.0) + 1.0);
    float cloud = smoothstep(0.46, 0.74, n) * smoothstep(0.02, 0.14, up);
    c = mix(c, mix(0.35 * ember + 0.3 * C_LOW, 1.5 * gold, exp(-near / 0.45)) * (0.5 + 0.9 * smoothstep(0.5, 0.75, n)), 0.65 * cloud);
    c += gold * (0.85 * exp(-near / 0.30) + 2.2 * exp(-near / 0.075)) + (gold + 0.3) * 26.0 * smoothstep(0.030, 0.026, near);
    return c;
}

// ------------------------------------------------------------------------------------------------ things met by walking the ray
vec2 ball(vec3 o, vec3 d, vec3 c, float r){ vec3 q = o - c; float b = dot(q, d), h = b * b - dot(q, q) + r * r; if(h < 0.0) return vec2(1.0, -1.0); h = sqrt(h); return vec2(max(-b - h, 0.0), -b + h); }

struct Shield { vec3 at; mat3 turn; float size; };
float shieldFar(vec3 q, out float d){                                     // q in its own measure
    d = outline(q.xy); float z = q.z - bow(q.xy);
    vec2 w = vec2(d, abs(z + 0.012) - 0.014);
    return min(max(w.x, w.y), 0.0) + length(max(w, 0.0)) - 0.006;
}
float shieldNear(vec3 q, float fine){
    float d; float s = shieldFar(q, d); int m;
    if(q.z - bow(q.xy) > -0.02 && d < 0.05) s -= relief(q.xy, d, fine, m) * smoothstep(0.03, -0.005, d);
    return s;
}
vec4 shielded(vec3 D, Shield S, float far, float on, float t, out float at){
    at = 1e9;
    vec2 span = ball(EYE, D, S.at, 0.80 * S.size);
    if(span.y < span.x || span.x > far) return vec4(0.0);
    vec3 o = (EYE - S.at) * S.turn / S.size, d = D * S.turn;
    float a = span.x / S.size, end = min(span.y, far) / S.size, k = 0.0; bool hit = false;
    for(int i = 0; i < 70; i++){
        vec3 q = o + a * d; float e; k = shieldFar(q, e);
        if(k < 0.075) k = shieldNear(q, 1.0) * 0.75;
        if(k < 0.0007){ hit = true; break; }
        a += k; if(a > end) break;
    }
    if(!hit) return vec4(0.0);
    vec3 q = o + a * d, n = vec3(0.0); for(int i = NIL; i < 4; i++){ vec3 k4 = 2.0 * vec3(((i + 3) >> 1) & 1, (i >> 1) & 1, i & 1) - 1.0; n += k4 * shieldNear(q + 0.0016 * k4, 1.0); } n = normalize(n);
    at = a * S.size;
    float od = outline(q.xy); int m; float h = relief(q.xy, od, 1.0, m), front = step(-0.03, q.z - bow(q.xy));
    vec3 c = plateLit(q.xy, q.z - bow(q.xy), n, -d, SUN * S.turn, normalize(vec3(0.55, 0.75, 0.62)), h, m, front, on, t);
    return vec4(c, 1.0);
}

// ------------------------------------------------------------------------------------------------ the buried swords
float rod(vec3 p, vec3 a, vec3 b, float r){ vec3 q = p - a, d = b - a; return length(q - d * sat(dot(q, d) / dot(d, d))) - r; }
float hilt(vec3 p, out int m){                                             // y up along it from the ground, x along its guard
    float d = rod(p, vec3(0.0, 0.16, 0.0), vec3(0.0, 0.325, 0.0), 0.0135 + 0.003 * bell((p.y - 0.235) / 0.05)) - 0.0011 * abs(sin(300.0 * p.y + atan(p.x, p.z))); m = 0;      // the grip, bound with wire
    vec3 q = p - vec3(0.0, 0.150, 0.0); q.y += 1.1 * q.x * q.x;
    float g = max(abs(q.y) - 0.0085 - 0.06 * abs(q.x), max(abs(q.x) - 0.092, abs(q.z) - 0.013)) * 0.85;
    g = min(g, length(vec3(abs(q.x) - 0.092, q.yz)) - 0.0145); if(g < d){ d = g; m = 1; }
    q = p - vec3(0.0, 0.347, 0.0); g = max(length(vec3(q.xy, 0.0)) - 0.031, abs(q.z) - 0.0125 + 0.20 * length(q.xy)) * 0.9; g = min(g, length(p - vec3(0.0, 0.381, 0.0)) - 0.0085); if(g < d){ d = g; m = 1; }
    g = max(abs(length(q.xy) - 0.0205) - 0.0042, abs(q.z) - 0.0125); if(g < d){ d = g; m = 1; }
    q = p; float edge = 0.040 - 0.012 * abs(fract(q.y / 0.050) - 0.5) - 0.006 * n3(vec3(60.0 * q.y, 5.0, 1.0));                            // the blade: flakes of obsidian
    g = max(abs(q.x) - edge, abs(q.z) - 0.013 * (1.0 - abs(q.x) / 0.050) - 0.002); g = max(g, q.y - 0.150) * 0.7; if(g < d){ d = g; m = 2; }
    return d;
}
mat3 hiltTurn(int i){ vec4 w = HILTS[i]; vec3 y = normalize(vec3(w.z, 1.0, w.w)), x = normalize(cross(y, vec3(0.5 * sin(3.1 * float(i) + 0.6), 0.0, 1.0))); return mat3(x, y, cross(x, y)); }

vec3 heroLight(){ return HERO + heroTurn() * vec3(0.0, 0.0, 0.18) * HEROS; }
// What the hero's heart throws on a place on the ground.
vec3 fromHero(vec3 P, vec3 n){ vec3 to = heroLight() - P; float d = dot(to, to); return mix(goldlight(), icelight(), 0.22) * SPARK * 0.42 * max(dot(n, to / sqrt(d)) + 0.12, 0.0) / (0.10 + d); }

vec3 hillScene(vec3 D, out float far){
    // the ground
    float t = 0.35, h = 0.0, last = t; bool hit = false;
    for(int i = 0; i < 110; i++){
        vec3 P = EYE + t * D; h = P.y - hillAt(P.xz, t < 14.0 ? 1 : 0);
        if(h < 0.0006 * t){ hit = true; break; }
        last = t; t += max(h * (t < 14.0 ? 0.62 : 0.70), 0.0025 * t);
        if(t > 90.0 || (D.y > 0.0 && P.y > 9.0)) break;
    }
    if(!hit && t < 90.0 && h < 0.012 * t) hit = true;
    vec3 c, sky = DAWN > 0.5 ? dawnSky(D) : nightSky(D);
    far = hit ? t : 1e3;
    c = sky;
    if(hit){
        vec3 P = EYE + t * D; float e = max(0.0012, 0.0011 * t);
        int f = t < 14.0 ? 1 : 0;
        vec3 n = vec3(0.0, 2.0 * e, 0.0); for(int i = NIL; i < 4; i++){ vec2 o = float(2 * (i & 1) - 1) * (i < 2 ? vec2(1.0, 0.0) : vec2(0.0, 1.0)); n.xz -= o * hillLand(P.xz + e * o, f); } n = normalize(n);
        float grain = n3(vec3(P.xz * 60.0, 3.0)), dirt = f3(vec3(P.xz * 2.3, 6.0), 4), dark = 1.0;
        // the clay has dried and cracked
        float near = smoothstep(9.0, 3.0, t);
        vec3 crack = vec3(1.0, 0.0, 0.0);
        if(near > 0.0){
            vec2 q = P.xz * 4.2 + 0.45 * (n32(vec3(P.xz * 3.0, 4.0)) - 0.5) + 0.13 * (n32(vec3(P.xz * 14.0, 7.0)) - 0.5) + 0.05 * (n32(vec3(P.xz * 45.0, 2.0)) - 0.5);
            crack = plates(q);
            vec2 w = vec2(0.025, 0.0);
            float k = crack.x, kx = plates(q + w.xy).x, ky = plates(q + w.yx).x;
            float hold = smoothstep(0.30, 0.62, n3(vec3(P.xz * 0.9, 12.0)) + 0.18);
            vec3 b = vec3(kx - k, 0.0, ky - k) / w.x;
            float lip = smoothstep(0.16, 0.03, k) * smoothstep(-0.01, 0.05, k);
            n = normalize(n - near * hold * 0.34 * lip * b + near * 0.30 * (hash23(crack.yz) - 0.5) * vec3(1.0, 0.0, 1.0) * hold);
            // finer ones inside the plates, and grit
            float k2 = plates(q * 2.9 + 11.0).x, thin = smoothstep(0.52, 0.72, n3(vec3(P.xz * 1.7, 15.0)) + 0.10);
            vec2 g = n32(vec3(P.xz * 85.0, 5.0)) + 0.6 * n32(vec3(P.xz * 200.0, 6.0)) - 0.8;
            n = normalize(n + near * vec3(g.x, 0.0, g.y) * 0.42);
            dark = mix(1.0, smoothstep(0.0, 0.050 + 0.045 * hash21(crack.yz + 8.0), k), near * hold) * mix(1.0, 0.35 + 0.65 * smoothstep(0.0, 0.07, k2), near * hold * thin * smoothstep(7.0, 2.5, t));
            grain = mix(grain, hash21(crack.yz + 3.0), 0.35 * hold);
        }
        if(t < 9.0) for(int i = NIL; i < 6; i++){ vec2 d = P.xz - HILTS[i].xy; dark *= 1.0 - 0.72 * exp(-dot(d, d) / 0.0030); }
        vec3 clay = 0.115 * mix(vec3(0.9), emberlight(), 0.62) * (0.55 + 0.6 * grain) * (0.45 + 1.0 * dirt);
        float face = max(dot(n, SUN), 0.0), rim = pow(1.0 - max(dot(n, -D), 0.0), 4.0);
        c = clay * (AMB * 2.6 * (0.6 + 0.4 * n.y) + SUNC * 1.7 * face + 0.5 * SUNC * rim) * dark;
        c += clay * nightlight() * 0.10 * max(dot(n, normalize(vec3(-0.4, 0.8, -0.5))), 0.0) * dark * (1.0 - DAWN);
        c += clay * 6.0 * fromHero(P, n) * dark;
        // the vow under the earth: the song runs through the cracks, away from the shield
        if(near > 0.0){
            vec2 d = P.xz - HERO.xz; float r = length(d), a = atan(d.x, -d.y) / PI;
            float s = specSoft(0.10 + 0.62 * abs(a), min(r * 0.42, 4.2) / 4.267, 2.0);
            c += mix(goldlight(), icelight(), smoothstep(0.3, 0.9, s)) * near * smoothstep(0.055, 0.0, crack.x) * sq(s) * s * exp(-r / 1.7) * 1.6 * smoothstep(0.05, 0.5, SPARK) * (1.0 - 0.5 * DAWN);
        }
        // the air before what is far
        float air = 1.0 - exp(-max(t - 4.0, 0.0) * mix(0.010, 0.030, DAWN) * (1.0 + 2.5 * exp(-max(P.y - 0.2, 0.0) / 0.7)));
        c = mix(c, mix(0.42 * C_LOW + 0.012 * nightlight(), 0.42 * goldlight() * exp(-acos(clamp(dot(D, SUN), -1.0, 1.0)) / 0.6) + 0.10 * emberlight(), DAWN), air);
    }
    // the swords
    for(int i = NIL; i < 6; i++){
        vec4 w = HILTS[i]; mat3 T = hiltTurn(i); float s = 1.18; vec3 at = vec3(w.x, hillLand(w.xy, 0) - 0.02, w.y) - T * vec3(0.0, DEEP[i], 0.0) * s;
        vec2 span = ball(EYE, D, at + T * vec3(0.0, 0.20, 0.0) * s, 0.25 * s);
        if(span.y < span.x || span.x > far) continue;
        vec3 o = (EYE - at) * T / s, d = D * T; float a = span.x / s, end = min(span.y, far) / s, k = 1.0; int m; bool on = false;
        for(int j = 0; j < 48; j++){ k = hilt(o + a * d, m); if(k < 0.0004){ on = true; break; } a += k; if(a > end) break; }
        if(!on) continue;
        vec3 q = o + a * d, n = vec3(0.0); int z; for(int i = NIL; i < 4; i++){ vec3 k4 = 2.0 * vec3(((i + 3) >> 1) & 1, (i >> 1) & 1, i & 1) - 1.0; n += k4 * hilt(q + 0.0008 * k4, z); } n = T * normalize(n);
        far = a * s; vec3 P = EYE + far * D, v = -D;
        float age = f3(vec3(q * 22.0), 3), low = smoothstep(0.0, 0.14, q.y);
        vec3 base = m == 2 ? vec3(0.010) + 0.02 * C_LOW : m == 1 ? mix(0.20 * mix(vec3(0.8), emberlight(), 0.75), 0.075 * mix(vec3(1.0), dye(C_LOW), 0.45), smoothstep(0.42, 0.60, age)) : 0.085 * mix(vec3(0.8), emberlight(), 0.7);
        base *= 0.35 + 1.1 * f3(vec3(q * 70.0), 2); base = mix(0.05 * mix(vec3(0.9), emberlight(), 0.62), base, smoothstep(0.0, 0.10, q.y - DEEP[i]) * smoothstep(0.25, 0.50, age + 0.12));
        float shine = m == 2 ? 1.6 : 0.8, rough = m == 2 ? 0.16 : 0.36;
        vec3 tint = m == 2 ? vec3(1.0) : base / max(luma(base), 1e-3);
        c = base * AMB * 2.4 * (0.6 + 0.4 * n.y) + (base * max(dot(n, SUN), 0.0) + 0.16 * shine * tint * gleam(n, v, SUN, rough)) * SUNC * 1.8;
        vec3 F = normalize(vec3(-0.5, 0.75, -0.45)); c += (base * max(dot(n, F), 0.0) + 0.09 * shine * tint * gleam(n, v, F, rough + 0.05)) * nightlight() * mix(0.12, 0.05, DAWN);
        c += shine * tint * (AMB * 1.6 + 0.10 * SUNC) * pow(1.0 - max(dot(n, v), 0.0), 3.0);
        vec3 to = heroLight() - P; float dd = dot(to, to); to /= sqrt(dd);
        c += (base * 2.0 * max(dot(n, to), 0.0) + 0.5 * shine * tint * gleam(n, v, to, rough + 0.05)) * mix(goldlight(), icelight(), 0.35) * SPARK * 0.55 / (0.15 + dd);
    }
    return c;
}
vec3 hillMist(vec3 D, vec2 p, vec3 c, float far){
    // mist that lies on the ground
    vec3 glow_ = vec3(0.0); float end = min(far, 8.0), j = ign(gl_FragCoord.xy), T = 1.0;
    for(int i = NIL; i < 10; i++){
        float x = (float(i) + j) / 10.0, a = 0.5 + (end - 0.5) * x, w = (end - 0.5) / 10.0;
        vec3 P = EYE + a * D; float y = P.y - hillAt(P.xz, 0);
        float n = n3(vec3(P.xz * 0.75 + vec2(0.10 * u_clock, 0.03 * u_clock), 0.6 * y + 0.07 * u_clock)) * 0.65 + 0.35 * n3(vec3(P.xz * 2.3 + vec2(0.16 * u_clock, 0.0), 2.0 * y));
        float k = 0.9 * exp(-max(y, 0.0) / 0.10) * smoothstep(0.42, 0.78, n) * (0.6 + 0.8 * smoothstep(0.1, 0.8, u_bass)) * w;
        vec3 to = heroLight() - P;
        glow_ += T * k * (mix(0.07 * nightlight() + 0.35 * C_LOW, 0.50 * goldlight(), DAWN) + mix(goldlight(), icelight(), 0.5) * SPARK * 0.10 / (0.10 + dot(to, to)));
        T *= exp(-k);
    }
    c = c * T + glow_;
    // the light that stands over the shield, as on the cover, and what its heart throws into the air
    vec3 H = onto(HERO + heroTurn() * vec3(0.0, 0.0, 0.10) * HEROS); vec2 q = (p - H.xy) * H.z / FOC;
    float up = q.y, beam = exp(-abs(q.x) / (0.010 + 0.012 * max(up, 0.0))) * smoothstep(-0.55, 0.1, up) * exp(-max(up, 0.0) / 0.55);
    c += icelight() * SPARK * (0.20 * beam + 0.10 * exp(-length(q) / 0.22) + 0.035 * exp(-length(q * vec2(0.35, 1.0)) / 0.45));
    c += icelight() * SPARK * 0.22 * exp(-abs(q.y) / 0.010) * exp(-abs(q.x) / 0.85);
    return c;
}

// ------------------------------------------------------------------------------------------------ the plateau
// Towers of smoke, and the sun behind them. How thick they are the way D goes:
float tower(vec2 q, int fine){
    float u = u_clock; vec3 a = vec3(q.x * 1.55 + 0.012 * u, q.y * 1.9 - 0.045 * u, 3.0 + 0.02 * u + 9.0 * u_seed);
    a.xy += 0.45 * (n32(a * 1.1 + 7.0) - 0.5);
    float s = 0.50 * n3(a) + 0.28 * n3(TURN * a * 2.07 + 4.0), k = 0.17; a = TURN * a * 2.9 + 5.0;
    for(int i = 1; i < fine; i++){ s += k * abs(2.0 * n3(a) - 1.0); a = TURN * a * 2.03 + vec3(5.1, 9.7 - 0.05 * u, 2.3); k *= 0.56; }
    return smoothstep(0.0, 0.36, s - 0.36 - 0.20 * q.y);
}
vec3 smokeSky(vec3 D){
    vec2 q = vec2(atan(D.x, D.z), D.y / length(D.xz)), S = vec2(atan(SUN.x, SUN.z), SUN.y / length(SUN.xz)), to = S - q;
    float r = length(to); to /= max(r, 1e-3);
    vec3 gold = goldlight(), ember = emberlight();
    vec3 c = mix(0.50 * ember + 0.12 * gold, 0.10 * ember + 0.22 * C_LOW, smoothstep(0.0, 0.55, q.y)) * mix(0.55, 1.0, exp(-r / 0.8));
    c += gold * (0.9 * exp(-r / 0.20) + 2.5 * exp(-r / 0.06)) + (gold + 0.2) * 12.0 * smoothstep(0.036, 0.030, r);
    float d = tower(q, 6), s = 0.0;
    for(int i = 1; i <= 5; i++) s += tower(q + to * min(0.022 * float(i * i) + 0.02, r), 1);
    float lit = exp(-0.75 * s), face = 1.3 * (d - tower(q + 0.045 * to, 4));
    vec3 k = (0.050 * ember + 0.16 * C_LOW) * (0.6 + 0.8 * d) + mix(ember, gold, 0.35) * (1.25 * lit * exp(-r / 0.75) * (0.35 + 0.8 * smoothstep(-0.15, 0.5, face)) + 0.55 * smoothstep(0.0, 0.5, face) * exp(-r / 1.0));
    k += gold * 1.1 * lit * exp(-r / 0.22);
    return mix(c, k, smoothstep(0.05, 0.80, d)) * (1.0 + 0.18 * kicked(0.25) * u_big);
}
// Trodden, stony ground, seen from near and far: how it faces, and how light its earth is. g where on it, px how large a pixel is there.
vec3 trodden(vec2 g, float px, out float earth){
    float a = f3(vec3(g * 0.21, 1.0), 4); vec2 e = 0.34 * smoothstep(3.0, 0.4, px) * (n32(vec3(g * 0.55, 3.0)) - 0.5); earth = 0.55 + 0.75 * a;
    float k = smoothstep(0.55, 0.06, px); if(k > 0.0){ e += k * 0.50 * (n32(vec3(g * 2.3, 5.0)) - 0.5); }
    k = smoothstep(0.16, 0.02, px); if(k > 0.0){ vec2 w = g + 0.070 * (n32(vec3(g.yx * 9.0, 4.0)) - 0.5) + 0.035 * (n32(vec3(g.yx * 21.0, 6.0)) - 0.5); e += k * 0.85 * (n32(vec3(w * 8.7, 7.0)) - 0.5); earth *= 1.0 + k * 0.45 * (n3(vec3(w * 11.0, 9.0)) - 0.5); }
    k = smoothstep(0.045, 0.006, px);
    if(k > 0.0){                                                          // grit and small stones
        e += k * 0.9 * (n32(vec3((g + 0.022 * (n32(vec3(g.yx * 37.0, 8.0)) - 0.5) + 0.010 * (n32(vec3(g.yx * 83.0, 3.0)) - 0.5)) * 31.0, 2.0)) - 0.5);
        for(int i = 0; i < 2; i++){
            vec2 q = g * (i == 0 ? 2.1 : 5.3) + 7.0 * float(i), c = floor(q), o = c + 0.25 + 0.5 * hash22(c + 3.0) - q; float r = hash21(c + 11.0); r = r > 0.62 ? 0.05 + 0.15 * fract(r * 17.0) : 0.0;
            float d = length(o * vec2(1.0, 0.8 + 0.5 * hash21(c))) * (0.62 + 0.8 * n3(vec3(1.7 * normalize(o + 1e-4), 19.0 * hash21(c + 1.0))));
            if(d < r){ e -= k * (1.5 * o / r + 0.9 * (n32(vec3(2.2 * o / r + c, 4.0)) - 0.5)); earth *= mix(1.0, 0.8 + 0.7 * hash21(c + 5.0), k); }
            else if(r > 0.0) earth *= 1.0 - 0.6 * k * smoothstep(1.35 * r, 0.8 * r, length(o - vec2(0.0, 0.75 * r)));                      // its shadow, toward us
        }
    }
    return normalize(vec3(e.x, 1.0, e.y));
}
vec3 fieldScene(vec3 D, vec2 p){
    vec3 c = D.y > -0.004 ? smokeSky(D) : vec3(0.0); float far = 400.0;
    // hills far off
    float az = atan(D.x, D.z), el = D.y / length(D.xz), ridge = farRidge(az);
    if(D.y > -0.004 && el < ridge + 0.03){                                // wooded, and at the end of the plain there are woods again
        vec3 back = c; vec2 w = farWoods(az, el, ridge, 0.0100, 0.0); c = mix(c, mix((0.030 * emberlight() + 0.10 * C_LOW) * (1.0 - 0.35 * step(ridge, el)), back, 0.42), w.x);
        w = farWoods(az, el, 0.003, 0.0190, 1.0); c = mix(c, mix((0.030 * emberlight() + 0.06 * C_LOW) * (0.5 + 0.9 * w.y), back, 0.30), w.x);
    }
    if(D.y <= -0.004){
        float t = EYE.y / -D.y; vec3 P = EYE + t * D; far = t;
        float px = t / (0.5 * u_res.y * FOC) / sqrt(max(-D.y, 0.02)), earth; vec3 n = trodden(vec2(P.x, P.z + PACE * since()), px, earth);
        // their long shadows, and the light before each of them
        float shade = 1.0, lean = SUN.x / SUN.z, tall = SUN.y / SUN.z; vec3 pools = vec3(0.0);
        for(int i = 0; i < 12; i++){                                      // rank after rank toward the sun
            float s = 0.35 + float(i) * RANK, z = P.z + s, x = P.x + s * lean, co = floor(x / COX + 2.5); if(abs(co - 2.0) > 2.5) continue;
            float row = floor((z - 0.17 * abs(x)) / COZ), in_ = z - fieldFront(x, co, row) - row * COZ, rank = floor(in_ / RANK + 0.5), file = floor((x - (co - 2.0) * COX) / FILE + 5.0);
            if(row < 0.0 || row > 7.0 || rank < 0.0 || rank > 4.0 || file < 0.0 || file > 9.0) continue;
            int f, r; float own; vec2 at = fieldPlace(int(50.0 * (5.0 * row + rank) + 10.0 * co + file), f, r, own); s = at.y - P.z; if(s < 0.0) continue; x = P.x + s * lean - at.x;
            float y = s * tall, w = y > 1.80 ? 0.0 : y > 1.50 ? 0.11 : y > 0.42 ? 0.30 : 0.15, soft = 0.03 + 0.030 * s + px;
            if(w > 0.0) shade *= 1.0 - smoothstep(w + soft, w - soft, abs(x)) * smoothstep(0.0, 0.15, s);
            shade *= 1.0 - 0.45 * smoothstep(0.03 + soft, 0.0, abs(x + 0.33)) * step(y, 2.4) * min(0.04 / soft, 1.0);
        }
        float co = floor(P.x / COX + 2.5), row = floor((P.z + 0.9 - 0.17 * abs(P.x)) / COZ), in_ = P.z + 0.9 - fieldFront(P.x, co, row) - row * COZ, rank = floor(in_ / RANK + 0.5), file = floor((P.x - (co - 2.0) * COX) / FILE + 5.0);
        if(abs(co - 2.0) < 2.5 && row >= 0.0 && row < 8.0 && rank >= 0.0 && rank < 5.0 && file >= 0.0 && file < 10.0 && t < 60.0){
            int f, r; float own; vec2 at = fieldPlace(int(50.0 * (5.0 * row + rank) + 10.0 * co + file), f, r, own), v = P.xz - at + vec2(0.0, 0.75); float d = dot(v, v);
            pools = icelight() * (0.20 + 1.3 * fieldNote(float(f), float(r), own) + 0.6 * fieldKick(at.y)) * 0.030 * sq(smoothstep(0.42, 0.0, d));
        }
        vec3 clay = 0.105 * mix(vec3(0.9), emberlight(), 0.62) * earth; float v = max(dot(n, -D), 0.0);
        c = clay * (AMB * 2.6 + SUNC * 1.7 * shade * max(dot(n, SUN), 0.0)) + (clay + 0.012) * SUNC * 1.1 * shade * pow(1.0 - v, 5.0) * max(dot(n, normalize(SUN - D)), 0.0) + clay * 7.0 * pools;
    }
    vec4 air = fieldAir(D, far); if(D.y <= -0.004) c = mix(c, air.rgb, air.a); else c = mix(c, air.rgb, 0.50 * air.a * exp(-max(D.y, 0.0) / 0.08));
    return c;
}

// ------------------------------------------------------------------------------------------------ places met by walking the ray
// Where a ray meets the land of this part, or -1.
float walk(vec3 D, float from, float end, int steps, float bold){
    float t = from, h = 0.0;
    for(int i = 0; i < steps; i++){
        vec3 P = EYE + t * D; h = P.y - land(P.xz, t < 40.0 ? 1 : 0);
        if(h < 0.0008 * t) return t;
        t += max(h * bold, 0.004 * t); if(t > end) return -1.0;
    }
    return h < 0.02 * t ? t : -1.0;
}
vec3 landWay(vec2 x, float e){ vec3 n = vec3(0.0, 2.0 * e, 0.0); for(int i = NIL; i < 4; i++){ vec2 o = float(2 * (i & 1) - 1) * (i < 2 ? vec2(1.0, 0.0) : vec2(0.0, 1.0)); n.xz -= o * land(x + e * o, 1); } return normalize(n); }

vec3 noonSky(vec3 D){                                                     // hot, and thick with dust
    float up = max(D.y, 0.0), near = acos(clamp(dot(D, SUN), -1.0, 1.0)); vec2 q = vec2(atan(D.x, D.z), up);
    vec3 gold = goldlight(), ember = emberlight(), c = mix(0.26 * mix(ember, gold, 0.40), 0.13 * ember + 0.14 * dye(C_LOW), smoothstep(0.02, 0.50, up));
    vec3 a = vec3(q.x * 1.3 + 0.010 * u_clock, up * 5.0 - 0.3 * q.x, 0.02 * u_clock + 9.0 * u_seed); a.xy += 0.6 * (n32(a * 1.3 + 5.0) - 0.5);
    float n = 0.5 * n3(a) + 0.27 * n3(TURN * a * 2.3 + 3.0) + 0.15 * n3(a * vec3(4.0, 7.0, 4.0) + 7.0) + 0.08 * n3(a * vec3(8.0, 17.0, 8.0) + 1.0);
    c = mix(c, 0.52 * mix(gold, ember, 0.35) * (0.6 + 0.9 * exp(-near / 0.5)), 0.65 * smoothstep(0.46, 0.76, n) * smoothstep(0.02, 0.2, up));
    return c + gold * (0.50 * exp(-near / 0.32) + 1.5 * exp(-near / 0.07)) + (gold + 0.4) * 18.0 * smoothstep(0.030, 0.025, near);
}
// Storm: a ceiling of cloud, and under it, as wide as slit says, the gold of the horizon.
vec3 stormSky(vec3 D, float slit, vec3 gray){
    float el = D.y / length(D.xz), az = atan(D.x, D.z), u = u_clock; vec2 x = D.xz / (max(D.y, 0.0) + 0.17);
    vec3 a = vec3(0.52 * x + vec2(0.030, 0.055) * u, 3.0 + 0.03 * u + 9.0 * u_seed); a.xy += 0.8 * (n32(a * 0.9 + 7.0) - 0.5);
    vec2 to = normalize(vec2(SUN.x, SUN.z)) * 0.30;
    float n = 0.50 * n3(a) + 0.27 * n3(TURN * a * 2.1 + 4.0) + 0.14 * n3(a * 4.7 + 2.0) + 0.07 * n3(TURN * a * 9.7 + 1.0) + 0.04 * n3(a * 19.0);
    float m = 0.50 * n3(a + vec3(to, 0.0)) + 0.27 * n3(TURN * (a + vec3(to, 0.0)) * 2.1 + 4.0) + 0.14 * n3((a + vec3(to, 0.0)) * 4.7 + 2.0);
    float thick = smoothstep(0.30, 0.70, n), edge = smoothstep(-0.02, 0.16, n * 0.93 - m), near = exp(-abs(az - atan(SUN.x, SUN.z)) / 0.9);
    vec3 c = gray * mix(1.15, 0.26, thick) * (0.55 + 0.45 * smoothstep(0.0, 0.5, el)), gold = goldlight(), ember = emberlight();
    float low = exp(-max(el, 0.0) / 0.20) * slit;
    c += (ember * 0.55 + gold * 0.25) * low * (0.10 + 1.1 * edge) * (0.35 + 0.65 * near);
    // where it is open
    float open_ = smoothstep(0.085, 0.035, el + 0.10 * (0.5 * n3(vec3(3.0 * az, 2.0, 0.03 * u)) + 0.3 * n3(vec3(9.0 * az, 14.0 * el, 5.0)) + 0.2 * n3(vec3(27.0 * az, 40.0 * el, 8.0)) - 0.5)) * slit;
    vec3 sky = mix(0.85 * ember, 1.05 * gold, near) * (0.55 + 1.0 * near) + gold * 2.2 * near * near * exp(-abs(el - 0.02) / 0.05);
    return mix(c, sky, open_);
}

// A tree against the light, q from its foot, metres: how far outside of its leaves q is, and how light it is in them.
float treeAt(vec2 q, float high, float own, out float light_){
    float d = 9.0, a = n3(vec3(1.3 * q, 40.0 * own)), b = n3(vec3(4.7 * q, 40.0 * own + 3.0)), c = n3(vec3(12.0 * q, 40.0 * own + 7.0)); light_ = 0.40 * a + 0.35 * b + 0.25 * c;
    if(own > 0.80){ float y = q.y / high; d = max(abs(q.x) - 0.20 * high * (1.04 - y) * (0.62 + 0.76 * abs(fract(5.5 * y + 9.0 * own) - 0.5)), 0.10 * high - q.y); return d + 0.35 * (a - 0.5) + 0.55 * (b - 0.5) + 0.40 * (c - 0.5); }
    for(int k = NIL; k < 6; k++){ vec2 h = hash22(vec2(k, floor(own * 997.0)) + 800.0); float side = 2.0 * h.x - 1.0; d = min(d, length((q - high * vec2(0.17 * side, 0.44 + 0.42 * h.y * (1.0 - 0.45 * side * side))) * vec2(1.0, 1.25)) - high * (0.095 + 0.085 * fract(7.7 * h.x))); }
    return d + 1.0 * (a - 0.5) + 0.75 * (b - 0.5) + 0.50 * (c - 0.5);
}
vec3 leafy(float own){ return dye(mix(vec3(C_LOW.r + 0.48 * C_LOW.g, C_LOW.g + 0.12 * C_LOW.b, 0.30 * C_LOW.b), C_HI, 0.010 + 0.080 * own * own)); }      // green, out of the darkest of its colours
// Trees on the hill, row behind row, where the hill does not hide them: rgb, and how much of them is there.
vec4 hillTrees(vec3 D, float hit, float mist){
    vec4 all_ = vec4(0.0); if(D.z < 0.05) return all_; float sun = pow(max(dot(D, SUN), 0.0), 10.0);
    for(int i = 6; i >= NIL; i--){
        float z = 30.0 + 3.9 * float(i), t = (z - EYE.z) / D.z; if(hit > 0.0 && t > hit) continue; vec3 P = EYE + t * D; if(P.y > 27.0 || P.y < 1.0) continue;
        float g = P.x - gone() + 2.7 * float(i), k = floor(g / 5.9), px = 2.0 * t / (u_res.y * FOC); vec2 own = hash22(vec2(k + 300.0, i + 40)); if(own.x > 0.74) continue;
        float x = (k + 0.5 + 0.18 * (own.y - 0.5)) * 5.9, high = 4.2 + 4.8 * fract(own.y * 9.1), foot = wallLand(vec2(x + gone() - 2.7 * float(i), z)) - 0.3, u = g - x, y = P.y - foot; if(foot < 4.0 || y > 1.2 * high || y < 0.0) continue;
        float m, d = treeAt(vec2(u, y), high, fract(own.y * 31.7), m), a = smoothstep(1.2 * px, -1.2 * px, d), bend_ = 0.12 * sin(0.9 * y + 9.0 * own.y), wood = 0.030 * high * (1.0 - 0.75 * y / high);
        a = max(a, smoothstep(px, -px, min(abs(u - bend_) - wood, (fract(own.y * 31.7) > 0.80 || y > 0.56 * high ? 9.0 : min(abs(u - bend_ - 0.55 * max(y - 0.34 * high, 0.0)) - 0.5 * wood, abs(u - bend_ + 0.62 * max(y - 0.28 * high, 0.0)) - 0.5 * wood)))) * step(y, 0.66 * high));
        if(a <= 0.0) continue;
        float thin = smoothstep(-0.9, 0.0, d), up = sat(y / high); vec4 air = wallAir(D, t); vec3 leaf = mix(leafy(0.9 * fract(own.x * 5.3)), emberlight(), 0.22);
        vec3 c = 0.085 * leaf * (AMB * 1.9 * (0.25 + 0.75 * up) * (0.25 + 1.2 * m) + SUNC * (0.05 + 0.40 * up * sq(m) + thin * (0.10 + 1.5 * sun)) * (0.3 + 0.9 * m)); c = mix(mix(c, vec3(0.125) + 0.045 * dye(C_LOW) + 0.07 * goldlight(), 0.80 * mist), air.rgb, air.a);
        all_ = mix(all_, vec4(c, 1.0), a);
    }
    return all_;
}
vec3 wallScene(vec3 D){
    float hit = D.y < 0.42 ? walk(D, 1.0, 150.0, 70, 0.75) : -1.0;
    vec3 c = noonSky(D); float t = 170.0, el = D.y / length(D.xz); if(el < 0.12){ float az = atan(D.x, D.z), ridge = farRidge(az); vec2 w = farWoods(az, el, ridge, 0.0110, 0.0); c = mix(c, mix((0.05 * emberlight() + 0.05 * dye(C_LOW)) * (1.0 - 0.45 * step(ridge, el)), wallAir(D, 90.0).rgb, 0.58), w.x); w = farWoods(az, el, 0.0, 0.0230, 2.0); c = mix(c, mix((0.035 * emberlight() + 0.05 * dye(C_LOW)) * (0.4 + 0.9 * w.y), wallAir(D, 60.0).rgb, 0.50), w.x); }
    if(hit > 0.0){
        t = hit; vec3 P = EYE + t * D; float px = t / (0.5 * u_res.y * FOC) / sqrt(max(abs(D.y), 0.04)), earth; vec2 g = vec2(P.x - gone(), P.z); vec3 n = trodden(g, px, earth), m = landWay(P.xz, 0.05 + 0.01 * t);
        n = normalize(vec3(n.xz + m.xz / m.y, 1.0).xzy);
        float hill = smoothstep(0.3, 2.0, P.y), shade = 1.0;
        // their shadows: eight files wide
        if(P.y < 0.4){ vec2 l = SUN.xz / SUN.y; for(int i = NIL; i < 6; i++){ float y = 0.15 + 0.30 * float(i); vec2 q = P.xz + l * y; float f = floor(q.y / WIDE_ + 0.5), r = floor(q.x / DEEP_ + 0.5); if(f < 0.0 || f > 7.0 || r < 0.0) continue; vec2 e = (q - vec2(r * DEEP_, f * WIDE_)); shade *= 1.0 - 0.75 * smoothstep(0.36, 0.14, length(e * vec2(i == 0 ? 0.8 : 1.0, 1.0))); } }
        vec3 clay = mix(0.16 * mix(vec3(0.9), emberlight(), 0.42), 0.13 * mix(vec3(1.0), dye(C_LOW), 0.10), hill) * earth;
        c = clay * (AMB * 2.0 * (0.7 + 0.3 * n.y) + SUNC * 1.1 * shade * max(dot(n, SUN), 0.0));
        // mist lies on the hill, and parts
        vec3 a = vec3(0.055 * g + vec2(0.10, 0.02) * u_clock, 0.11 * P.y - 0.05 * u_clock); a.xy += 0.5 * (n32(a * 1.7) - 0.5);
        float mist = 0.6 * n3(a) + 0.3 * n3(TURN * a * 2.3 + 1.0) + 0.1 * n3(a * 5.1), much = mix(0.95, 0.40, smoothstep(0.45, 0.60, since() / lasts()));
        c = mix(c, vec3(0.125) + 0.045 * dye(C_LOW) + 0.07 * goldlight(), 0.85 * much * smoothstep(0.66 - 0.35 * much, 0.98 - 0.35 * much, mist) * smoothstep(15.0, 32.0, t) * smoothstep(-0.3, 1.5, P.y + 0.06 * (t - 20.0)));
    }
    vec4 air = wallAir(D, t); float veil = hit > 0.0 ? air.a : (el < 0.03 ? 0.25 : 0.65) * air.a * exp(-max(D.y, 0.0) / 0.10); c = mix(c, air.rgb, veil);
    vec4 k = hillTrees(D, hit, mix(0.95, 0.25, smoothstep(0.45, 0.62, since() / lasts()))); c = mix(c, k.rgb, k.a);
    return c;
}

// A sea of cloud with a shape: rays go on until they are under its top.
float cloudTop(vec2 x, int fine){
    vec3 a = vec3(0.021 * x + vec2(0.022, 0.011) * u_clock, 0.05 * u_clock); a.xy += 0.45 * (n32(a * 1.6) - 0.5);
    float h = 0.55 * n3(a) + 0.26 * n3(TURN * a * 2.3 + 3.0); if(fine > 0) h += 0.12 * n3(a * 5.1 + 1.0) + 0.07 * n3(TURN * a * 11.0); if(fine > 1) h += 0.035 * n3(a * 25.0); return 24.0 * (h - 0.45);
}
// What it looks like the way D, with its middle at high; at how far.
vec3 cloudSea(vec3 D, float high, vec3 shade, vec3 sun, out float far){
    float t = max((EYE.y - high - 11.0) / -D.y, 0.0), dt = (max((EYE.y - high + 9.0) / -D.y, 1.0) - t) / 20.0; t += dt * 0.5 * ign(gl_FragCoord.xy); vec3 P = EYE + t * D; float was = max(P.y - high - cloudTop(P.xz, 1), 0.0);
    for(int i = 0; i < 20; i++){ float u = t + dt; P = EYE + u * D; float h = P.y - high - cloudTop(P.xz, 1); if(h < 0.0){ t += dt * was / (was - h + 1e-3); break; } was = h; t = u; if(t > 1500.0) break; }
    P = EYE + t * D; far = t; int f = t < 260.0 ? 2 : 1; float e = 0.9 + 0.006 * t, h = cloudTop(P.xz, f);
    vec3 n = normalize(vec3(cloudTop(P.xz - vec2(e, 0.0), f) - cloudTop(P.xz + vec2(e, 0.0), f), 2.0 * e * (1.0 + t / 500.0), cloudTop(P.xz - vec2(0.0, e), f) - cloudTop(P.xz + vec2(0.0, e), f)));
    float lit = smoothstep(-0.10, 0.75, dot(n, SUN)), up = smoothstep(-7.0, 6.0, h), thin = pow(max(dot(D, SUN), 0.0), 3.0) * up;
    return shade * (0.45 + 0.85 * up) * (0.75 + 0.25 * n.y) + sun * (lit * (0.35 + 0.65 * up) + 0.45 * thin * smoothstep(0.2, 0.8, up));
}
// Crowns that stand out of the mist, there where it lies thin: how high over it.
float outOf(vec2 x, float some){
    float top = 0.0;
    for(int k = NIL; k < 2; k++){
        vec2 g = x / 3.3 + 0.5 * float(k), c = floor(g), h = hash22(c + 57.0 * float(k) + 400.0), f = g - c - 0.5 - 0.42 * (h - 0.5); float r = length(f), v = fract(h.x * 9.7), high = 2.2 + 2.6 * fract(h.y * 7.3);
        top = max(top, v > 0.45 ? high * 1.25 * max(1.0 - 1.9 * r, 0.0) : high * sqrt(max(1.0 - sq(r / 0.52), 0.0)));
    }
    return (top - 0.6 + 0.9 * (n3(vec3(1.7 * x, 5.0)) - 0.5) + 0.7 * (n3(vec3(4.9 * x, 8.0)) - 0.5)) * some;
}
vec3 mistWoods(vec3 D, float at, vec3 c, float near){
    if(at > 460.0) return c;
    vec3 P = EYE + at * D, Q; float some = smoothstep(0.42, 0.60, n3(vec3(0.015 * P.xz, 6.0))) * smoothstep(460.0, 200.0, at) * smoothstep(3.0, -2.0, P.y + 15.0); if(some <= 0.0) return c;
    float low = max(at + 6.5 / D.y, 1.0), dt = (at - low) / 18.0, t = low + dt * ign(gl_FragCoord.xy); bool on = false;
    for(int i = NIL; i < 18; i++){ Q = EYE + t * D; if(Q.y - P.y < outOf(Q.xz, some)){ on = true; break; } t += dt; } if(!on) return c;
    low = t - dt; for(int i = NIL; i < 4; i++){ float m = 0.5 * (low + t); Q = EYE + m * D; if(Q.y - P.y < outOf(Q.xz, some)) t = m; else low = m; }
    Q = EYE + t * D; float e = 0.12 + 0.002 * t, h = outOf(Q.xz, some); vec3 n = normalize(vec3(h - outOf(Q.xz + vec2(e, 0.0), some), e, h - outOf(Q.xz + vec2(0.0, e), some)));
    float d = n3(Q * 2.9), up = Q.y - P.y; vec3 leaf = 0.085 * leafy(0.45) * (0.35 + 1.2 * d) * (AMB * 3.2 * (0.35 + 0.65 * n.y) + SUNC * (0.55 * max(dot(n, SUN), 0.0) + 0.10 * near) * smoothstep(0.5, 3.0, up));
    return mix(c, mix(c, leaf, exp(-0.0030 * at)), smoothstep(0.0, 2.2, up));
}
vec3 ridgeScene(vec3 D){
    float hit = D.y < 0.12 ? walk(D, 1.5, 175.0, 90, 0.36) : -1.0; vec3 gray = 0.40 * mix(vec3(luma(C_LOW)), C_LOW, 0.55);
    vec3 c = stormSky(D, 1.0, gray); float t = 1e3, el = D.y / length(D.xz);
    // wooded hills far off, and the sea of mist under all of it
    float az = atan(D.x, D.z), mesa = farRidge(az);
    float near = exp(-abs(az - atan(SUN.x, SUN.z)) / 0.7);
    if(el < mesa + 0.02){ vec2 w = farWoods(az, el, mesa, 0.0085, 0.0); c = mix(c, mix((0.030 * emberlight() + 0.09 * C_LOW) * (1.0 - 0.4 * step(mesa, el)), (0.40 * emberlight() + 0.15 * goldlight()) * near, 0.16 + 0.20 * smoothstep(0.0, 0.03, mesa - el)), w.x); }
    float sea = D.y < -0.004 ? (EYE.y + 13.0) / -D.y : 1e4;
    if(hit > 0.0 && hit < sea + 30.0){
        t = hit; vec3 P = EYE + t * D; float px = t / (0.5 * u_res.y * FOC); vec3 n = landWay(P.xz, 0.05 + 0.004 * t); float r = length(P.xz), a = atan(P.x, P.z);
        float strata = 0.6 * n3(vec3(3.0 * a, 1.5 * P.y + 0.6 * n3(vec3(20.0 * a, 1.0, 1.0)), 2.0)) + 0.4 * n3(vec3(9.0 * a, 6.1 * P.y + 1.5 * n3(vec3(60.0 * a, 1.0, 1.0)), 7.0)), grain = f3(vec3(P * 0.9), 5), fine = px < 0.09 ? n3(P * 7.0) : 0.5;
        n = normalize(n + 0.80 * (vec3(n32(P * 1.3), n3(P * 1.3 + 9.0)) - 0.5) + 0.70 * smoothstep(0.09, 0.02, px) * (vec3(n32(P * 5.1), n3(P * 5.1 + 9.0)) - 0.5));
        vec3 stone = 0.17 * mix(vec3(0.95), dye(mix(C_MID, C_LOW, 0.40)), 0.40) * (0.15 + 1.35 * grain) * (0.20 + 1.5 * strata) * (0.55 + 0.9 * fine);
        float v = max(dot(n, -D), 0.0), deep = smoothstep(-16.0, 0.0, P.y);
        float sunlit = max(smoothstep(-0.8, 0.5, P.y - ridgeTop(a)), 0.25 * smoothstep(BOW + 5.0, BOW + 9.0, r));
        c = stone * (AMB * 3.4 * (0.55 + 0.55 * n.y) * (0.35 + 0.65 * deep) + SUNC * 1.5 * sunlit * max(dot(n, SUN) + 0.02, 0.0));
        c += (stone + 0.008) * SUNC * 0.8 * sunlit * pow(1.0 - v, 3.5) * smoothstep(-0.1, 0.6, dot(n, normalize(SUN + vec3(0.0, 0.6, 0.0))));
        // the light of their shields on the stone at their feet and on the cliff under them
        vec3 L = normalize(vec3(-P.x, 0.0, -P.z)) * 0.9 + vec3(0.0, 1.0, 0.0); float s = specSoft(0.03 + 0.92 * abs(a) / ARC, 0.0, 2.5), top = ridgeTop(a);
        c += stone * icelight() * (0.45 + 2.6 * s * s + 1.0 * kicked(0.4)) * (exp(-max(BOW - 0.6 - r, 0.0) / 1.6) * exp(min(P.y - top, 0.0) / 3.2)) * smoothstep(BOW + 7.0, BOW, r) * (0.25 + 0.75 * max(dot(n, normalize(L)), 0.0));
    }
    // the mist
    if(D.y < -0.004){
        float at; vec3 k = cloudSea(D, -15.0, 0.34 * C_LOW + 0.010, (0.55 * emberlight() + 0.30 * goldlight()) * (0.10 + 0.90 * near), at); sea = at; k = mistWoods(D, at, k, near);
        float before = hit > 0.0 && hit < 1e3 ? smoothstep(-2.0, 20.0, hit - sea) : 1.0;
        c = mix(c, mix(k, ridgeAir(D, sea).rgb, 1.0 - exp(-0.0016 * sea)), before * smoothstep(0.004, 0.018, -D.y)); t = min(t, mix(t, sea, before));
    }
    vec4 air = ridgeAir(D, min(t, 400.0)); c = mix(c, air.rgb, t < 9e2 ? air.a : 0.25 * air.a * exp(-max(D.y, 0.0) / 0.05));
    // the gold comes up through the clouds in rays
    vec3 S = onto(EYE + SUN); vec2 q = vec2(dot(D, RIGHT), dot(D, UP)) / max(dot(D, AHEAD), 0.05) * FOC - S.xy; float an = atan(q.y, q.x), l = length(q);
    float ray_ = n3(vec3(5.0 * dirOf(an), 0.12 * u_clock)) * 0.6 + 0.4 * n3(vec3(13.0 * dirOf(an), 5.0 + 0.2 * u_clock));
    c += (0.22 * goldlight() + 0.22 * emberlight()) * smoothstep(0.36, 0.90, ray_) * exp(-l / 0.8) * smoothstep(0.02, 0.35, l) * smoothstep(0.0, 0.16, el) * (0.55 + 0.6 * u_bass);
    return c;
}

vec3 canyonScene(vec3 D){
    float t = 0.4, h = 0.0; bool hit = false;
    for(int i = 0; i < 84; i++){ vec3 P = EYE + t * D; if(P.y > 41.0) break; h = canyonWay(P, t < 16.0 ? 1 : 0); if(h < 0.0012 * t){ hit = true; break; } t += max(h, 0.004 * t); if(t > 95.0) break; }
    if(!hit && t < 95.0 && h < 0.03 * t) hit = true;
    vec3 back = mix(0.55 * C_LOW + 0.02 * nightlight(), 0.10 * C_LOW + C_BG, smoothstep(0.1, 1.0, D.y)), c = back + 0.35 * icelight() * stars(vec2(atan(D.x, D.z), D.y) * 2.6, 9.0) * smoothstep(0.15, 0.5, D.y);
    if(hit){
        vec3 P = EYE + t * D; vec3 n = vec3(0.0); for(int i = NIL; i < 4; i++){ vec3 k4 = 2.0 * vec3(((i + 3) >> 1) & 1, (i >> 1) & 1, i & 1) - 1.0; n += k4 * canyonWay(P + (0.02 + 0.004 * t) * k4, 1); } n = normalize(n);
        float strata = 0.6 * n3(vec3(0.10 * P.z, 2.3 * P.y + 0.8 * n3(P * 0.7), 2.0)) + 0.4 * n3(vec3(0.3 * P.z, 7.0 * P.y, 7.0)), grain = f3(P * 1.7, 4), fine = n3(P * 13.0), wall = smoothstep(0.0, 0.35, 1.0 - n.y);
        n = normalize(n + 0.5 * smoothstep(20.0, 5.0, t) * (vec3(n32(P * 9.0), n3(P * 9.0 + 9.0)) - 0.5) + 0.7 * wall * smoothstep(26.0, 6.0, t) * (vec3(n32(P * vec3(2.6, 9.0, 2.6)), n3(P * vec3(2.6, 9.0, 2.6) + 9.0)) - 0.5));
        float earth = 1.0; if(wall < 0.9){ vec3 g = trodden(P.xz * 1.3, t / (0.5 * u_res.y * FOC) / sqrt(max(-D.y, 0.03)), earth); n = normalize(mix(normalize(n + vec3(g.x, 0.0, g.z) * 1.1), n, wall)); fine = mix(earth * 0.55, fine, wall); }
        vec3 rock = 0.22 * mix(vec3(0.9), emberlight(), 0.45) * (0.35 + 0.95 * grain) * mix(1.0, 0.35 + 1.15 * strata, wall) * (0.6 + 0.8 * fine);
        rock = mix(rock, 0.06 * leafy(0.4) * (0.4 + 1.2 * fine), smoothstep(-0.6, 0.6, P.y - rimAt_(P.xz)));
        c = rock * AMB * 2.6 * (0.45 + 0.55 * n.y) * smoothstep(-3.0, 14.0, P.y) + rock * SUNC * max(n.y, 0.0);
        // the torches nearest to it
        int k = int(floor((P.z - 5.0) / APART + 0.5));
        for(int i = NIL - 3; i <= 3; i++){
            int j = k + i; if(j < 0 || j >= TORCHES) continue; float l = torchLit(j); if(l < 0.01) continue;
            vec3 F = torchAt(j) + vec3(j % 2 == 0 ? 0.35 : -0.35, 1.95, -0.30), to = F - P; float d = dot(to, to); l *= 0.86 + 0.28 * n3(vec3(6.0 * u_time, float(j), 1.0));
            c += rock * mix(emberlight(), goldlight(), 0.30) * l * 3.6 * max(dot(n, to / sqrt(d)) + 0.08, 0.0) / (0.4 + pow(d, 1.18));
        }
        { vec3 to = TORCH_ - P; float d = dot(to, to); c += rock * mix(emberlight(), goldlight(), 0.30) * (3.4 + 1.2 * n3(vec3(6.0 * u_time, 77.0, 1.0))) * max(dot(n, to / sqrt(d)) + 0.10, 0.0) / (0.5 + pow(d, 1.15)); }
        // the path along the wall: worn, and dark under its edge
        float path = P.y - LEDGE; c *= 1.0 - 0.65 * smoothstep(-0.55, -0.05, path) * smoothstep(0.03, -0.03, path) * wall; c += rock * emberlight() * 0.05 * smoothstep(0.10, 0.0, abs(path - 0.03));
        vec4 air = canyonAir(D, t); c = mix(mix(c, air.rgb, air.a), back, smoothstep(52.0, 88.0, t));
    } else t = 95.0;
    // their light in the smoky air
    int k = int(floor((EYE.z - 5.0) / APART));
    for(int i = NIL - 1; i <= 9; i++){
        int j = k + i; if(j < 0 || j >= TORCHES) continue; float l = torchLit(j); if(l < 0.01) continue;
        vec3 F = torchAt(j) + vec3(j % 2 == 0 ? 0.35 : -0.35, 1.95, -0.30) - EYE; float b = dot(F, D), h2 = sqrt(max(dot(F, F) - b * b, 0.0) + 0.09);
        c += emberlight() * l * 0.012 * (atan((t - b) / h2) + atan(b / h2)) / h2;
    }
    return c;
}

// ---- the letter: rolled, tied and sealed, with the feather it was written with and the ink
const int STONE = 0, PAPER = 1, CORD = 2, WAX = 3, QUILL = 4, BOWL = 5, INK = 6;
const vec3 NIB = vec3(-0.028, 0.0055, -0.215), PLUME = vec3(-0.262, 0.0085, -0.128);
float letterWay(vec3 P, out int of){                                      // how far from any of it, and from what
    float d = max(P.y - 0.010 * (n3(vec3(8.0 * P.xz, 2.0)) - 0.5) - 0.0030 * (n3(vec3(37.0 * P.xz, 4.0)) - 0.5), P.z - 0.27 - 0.10 * (n3(vec3(6.0 * P.x, 1.0, 5.0)) - 0.5) - 0.2 * P.x), k; of = STONE;
    vec3 q = P - ROLL; float u = dot(q, ALONG_), w = dot(q, ACROSS_), r = length(vec2(w, q.y));
    if(r < 0.085 && abs(u) < 0.20){
        float a = atan(q.y, w), R = 0.0490 + 0.0022 * fract(a / TAU + 0.665) + 0.0022 * (n3(vec3(15.0 * u, 2.0 * dirOf(a))) - 0.5); vec2 e = vec2(u, (2.107 - a) * 0.0490); float l = length(e);
        // its ends: the inner turns stand out a little farther, or less
        k = max(r - R, abs(u) - 0.150 - 0.006 * (n3(vec3(4.0 * dirOf(a), 3.0 * sign(u))) - 0.5) + 0.0075 * n3(vec3(170.0 * (r - 0.0085 * a / TAU), 1.0, sign(u))) * smoothstep(R, R - 0.004, r)); if(k < d){ d = k; of = PAPER; }
        float c = min(l > 0.036 ? abs(abs(u) - 0.0034) : 9.0, min(abs(abs(u) - 0.107), abs(abs(u) - 0.1135))); k = length(vec2(c, r - R - 0.0008)) - 0.0029 - 0.0006 * sin(70.0 * a + 900.0 * u); if(k < d){ d = k; of = CORD; }
        // the wax lies over the paper's edge; the sign was pressed into it
        if(l < 0.045){
            vec2 b = dirOf(atan(e.y, e.x)); float edge = 0.0365 + 0.0120 * (n3(vec3(1.3 * b, 3.0)) - 0.5) + 0.0050 * (n3(vec3(4.0 * b, 7.0)) - 0.5);
            float high = l < 0.0265 ? mix(0.0032 + 0.0026 * smoothstep(0.0110, 0.0040, sunUp(e * 4.3)), 0.0078, smoothstep(0.0240, 0.0265, l)) : 0.0078 * sqrt(max(1.0 - sq((l - 0.0265) / max(edge - 0.0265, 0.002)), 0.0));
            k = (r - R - high) * 0.62; if(l < edge && k < d){ d = k; of = WAX; }
        }
    } else d = min(d, max(r - 0.062, abs(u) - 0.165));                    // not near it yet, but there it is
    // a feather, cut to write with
    vec3 A = PLUME - NIB; float L = length(A), h = dot(P - NIB, A) / (L * L), side = dot(P.xz - NIB.xz, vec2(-A.z, A.x)) / L; if(h > -0.05 && h < 1.05){
        q = P - NIB - h * A; k = length(q) - mix(0.0011, 0.0024, smoothstep(0.0, 0.10, h)) * (1.0 - 0.6 * h);
        float vane = 0.0165 * smoothstep(0.30, 0.44, h) * sqrt(max(1.0 - sq(sat((h - 0.44) / 0.56)), 0.0)) * (1.0 - 0.6 * smoothstep(0.035, 0.0, abs(n3(vec3(26.0 * h - 90.0 * abs(side), 3.0 * sign(side), 5.0)) - 0.5)));
        if(vane > 0.0) k = min(k, max(abs(q.y - 0.10 * abs(side)) - 0.0007, abs(side) - vane) * 0.8); if(k < d){ d = k; of = QUILL; }
    } else d = min(d, length(P - (h < 0.5 ? NIB : PLUME)) - 0.004);
    q = P - vec3(0.235, 0.036, 0.150); r = length(q * vec3(1.0, 1.15, 1.0)); k = max(abs(r - 0.050) - 0.0042, q.y - 0.004 - 0.004 * (n3(vec3(20.0 * q.xz, 1.0)) - 0.5)); if(k < d){ d = k; of = BOWL; }
    k = max(r - 0.047, q.y + 0.008); if(k < d){ d = k; of = INK; }
    return d;
}
// Signs of a hand that wrote, no script that can be read: how black it is at q, cells.
float signs(vec2 q){
    vec2 c = floor(q), f = q - c - 0.5; float s = 1.0; for(int i = NIL; i < 3; i++){ vec2 a = 0.62 * (hash22(c + 7.0 * float(i) + 50.0) - 0.5), b = 0.62 * (hash22(c + 7.0 * float(i) + 90.0) - 0.5); s = min(s, sdSeg(f, a, b)); }
    return smoothstep(0.085, 0.035, s + 0.05 * (n3(vec3(9.0 * q, 1.0)) - 0.5));
}
vec3 letterScene(vec3 D, vec2 p){
    vec2 T = vec2(meterAt(), 0.46); float t = 0.12, d = 0.0, x = sealed(), burns = 0.92 + 0.28 * (n3(vec3(6.0 * u_time, 77.0, 1.0)) - 0.5) + 0.25 * kicked(0.25); int of = STONE; bool hit = false;
    // behind it, out of focus: the pass, the torches in it, and the hearts of their shields
    float sky_ = smoothstep(0.34, -0.24, abs(p.x - 0.55 + 0.10 * n3(vec3(1.7 * p.y, 5.0, 1.0))) - 0.50 * max(p.y - 0.05, 0.0)); vec3 warm = mix(emberlight(), goldlight(), 0.35);
    vec3 c = mix(0.012 * emberlight() + 0.05 * C_LOW, 0.40 * C_LOW + 0.012 * nightlight(), sky_) + 0.075 * emberlight() * (1.0 - 0.8 * sky_) * exp(-length(p - T) / 0.85) * (0.3 + 1.2 * n3(vec3(2.6 * p, 1.0)));
    for(int i = NIL; i < 11; i++){
        vec2 h = hash22(vec2(i, 31)), o = vec2(0.50 + (i % 2 == 0 ? -0.95 : 0.62) * (0.10 + 0.95 * h.x), 0.27 + 0.34 * h.x * h.y + (i % 3 == 2 ? -0.10 : 0.06)); float R = 0.030 + 0.046 * h.x, l = length(p - o);
        c += (i % 3 == 2 ? 0.26 * icelight() : 0.42 * mix(emberlight(), goldlight(), 0.2) * (0.85 + 0.4 * n3(vec3(4.0 * u_time, float(i), 8.0)))) * (0.30 + 0.5 * h.y) * smoothstep(1.04 * R, 0.86 * R, l) * (0.60 + 0.40 * smoothstep(0.4 * R, R, l));
    }
    for(int i = NIL; i < 74; i++){ d = letterWay(EYE + t * D, of); if(d < 0.0005 * t + 0.0001){ hit = true; break; } t += 0.85 * d; if(t > 1.5) break; }
    if(hit){
        vec3 P = EYE + t * D, n = vec3(0.0), Q = TURN * P; int o; for(int i = NIL; i < 4; i++){ vec3 k4 = 2.0 * vec3(((i + 3) >> 1) & 1, (i >> 1) & 1, i & 1) - 1.0; n += k4 * letterWay(P + 0.0007 * k4, o); } n = normalize(n);
        vec3 L = TORCH_ + vec3(0.0, 0.040, 0.0) - P; float far = length(L); L /= far; float sh = 1.0, s = 0.004 + 0.005 * ign(gl_FragCoord.xy); for(int i = NIL; i < 26; i++){ float k = letterWay(P + 0.0025 * n + s * L, o); sh = min(sh, 11.0 * k / s); s += clamp(k, 0.0035, 0.025); if(sh < 0.01 || s > far) break; } sh = smoothstep(0.0, 1.0, sh);
        vec3 q = P - ROLL, base; float u = dot(q, ALONG_), w = dot(q, ACROSS_), r = length(vec2(w, q.y)), a = atan(q.y, w), gloss = 0.03, sharp = 24.0, wrap = 0.05;
        if(of == PAPER){
            float cap = smoothstep(0.5, 0.8, abs(dot(n, ALONG_))) * smoothstep(0.050, 0.046, r), fibre = 0.5 * n3(vec3(260.0 * u, 26.0 * dirOf(a))) + 0.5 * n3(vec3(34.0 * u, 150.0 * a, 3.0)), old = f3(vec3(16.0 * u, 2.6 * dirOf(a)), 3);
            base = 0.40 * mix(vec3(1.0), dye(C_HI), 0.50) * (0.55 + 0.6 * fibre) * (0.40 + 1.1 * old); base *= 1.0 - 0.55 * smoothstep(0.012, 0.0, 0.150 - abs(u)) * (1.0 - cap);
            base *= mix(1.0, 0.10 + 1.0 * smoothstep(0.05, 0.50, fract(r / 0.0058 + a / TAU)) * smoothstep(0.004, 0.014, r), cap); wrap = 0.12;
            vec2 g = vec2(u / 0.0088, (2.107 - a) * 0.049 / 0.0100); if(cap < 0.5 && abs(u) > 0.049 && abs(u) < 0.098 && g.y > -3.0 && g.y < 2.0) base *= 1.0 - 0.80 * signs(g);
        } else if(of == CORD) base = 0.085 * emberlight() * (0.6 + 0.6 * n3(vec3(300.0 * u, 40.0 * a, 1.0)));
        else if(of == WAX){ base = 0.115 * mix(emberlight(), vec3(1.0, 0.10, 0.05), 0.55) * (0.75 + 0.4 * n3(vec3(90.0 * u, 9.0 * a, 1.0))); gloss = 0.55; sharp = 90.0; wrap = 0.30; }
        else if(of == QUILL){
            vec3 A = PLUME - NIB; float l = length(A), h = dot(P - NIB, A) / (l * l), side = dot(P.xz - NIB.xz, vec2(-A.z, A.x)) / l, on = smoothstep(0.0012, 0.0026, abs(side)) * smoothstep(0.30, 0.36, h), barb = 0.6 * n3(vec3(470.0 * h - 1500.0 * abs(side), 2.0, 5.0)) + 0.4 * n3(vec3(40.0 * h - 90.0 * abs(side), 7.0, 5.0));
            base = mix(0.30 * mix(vec3(1.0), dye(C_HI), 0.4) * (1.0 - 0.96 * smoothstep(0.10, 0.06, h)), dye(mix(C_LOW, C_HI, 0.04 + 0.10 * barb)) * (0.06 + 0.13 * barb), on); gloss = 0.16; sharp = 14.0; wrap = 0.35;
        }
        else if(of == BOWL) base = 0.15 * mix(vec3(1.0), emberlight(), 0.70) * (0.45 + 0.9 * f3(Q * 60.0, 3));
        else if(of == INK){ base = vec3(0.004); gloss = 1.2; sharp = 260.0; n = normalize(n + 0.03 * vec3(n3(vec3(90.0 * P.xz, u_time)) - 0.5, 0.0, 0.0)); }
        else {
            float g = f3(Q * 17.0, 4), k = n3(Q * 160.0), j = n3(Q * 410.0), crack = abs(n3(vec3(5.0 * P.xz + 0.34 * n32(Q * 21.0) + 0.09 * n32(Q * 70.0), 9.0)) - 0.5) + 0.10 * smoothstep(0.42, 0.62, n3(vec3(6.3 * P.xz, 14.0)));
            base = 0.21 * mix(vec3(0.9), emberlight(), 0.40) * (0.28 + 1.15 * g) * (0.55 + 0.45 * k + 0.40 * j) * (0.45 + 0.55 * smoothstep(0.0, 0.004 + 0.014 * g, crack)); n = normalize(n + 0.45 * (vec3(k, 0.0, n3(Q * 160.0 + 40.0)) - vec3(0.5, 0.0, 0.5)) + 0.25 * (vec3(j, 0.0, n3(Q * 410.0 + 40.0)) - vec3(0.5, 0.0, 0.5)));
        }
        float near = 0.036 * burns / (0.010 + far * far), open_ = 0.35 + 0.65 * sat(letterWay(P + 0.018 * n, o) / 0.018); vec3 half_ = normalize(L - D);
        c = base * (AMB * 2.6 * (0.5 + 0.5 * n.y) * open_ + warm * near * max((dot(n, L) + wrap) / (1.0 + wrap), 0.0) * sh) + warm * near * gloss * pow(max(dot(n, half_), 0.0), sharp) * sh;
        // it has only just been pressed: the lines of the sign still burn
        if(of == WAX){ vec2 e = vec2(u, (2.107 - a) * 0.0490); float l = length(e), hot = exp(-2.6 * x), line = smoothstep(0.0150, 0.0030, sunUp(e * 4.3)) * step(l, 0.0262); c += hot * (mix(emberlight(), goldlight(), 0.55 * hot) * (1.3 * line + 0.20) + 0.25 * goldlight() * smoothstep(0.004, 0.0, abs(l - 0.0250))) * (0.8 + 0.4 * n3(vec3(e * 160.0, 1.2 * u_time))); }
        c = mix(c, 0.05 * C_LOW + 0.010 * emberlight(), 1.0 - exp(-2.6 * max(t - 0.62, 0.0)));
    }
    // what it burns on: a branch, with bark cloth wound round its end
    vec2 to = normalize(vec2(-0.46, -0.89)), e = p - T + vec2(-0.012, 0.115); float h = dot(e, to), side = dot(e, vec2(-to.y, to.x)), wound = smoothstep(0.215, 0.195, h), wide = mix(0.027 + 0.004 * n3(vec3(9.0 * h, 2.0, 1.0)), 0.046 + 0.005 * abs(sin(38.0 * (h + 0.5 * side))) - 0.016 * smoothstep(0.06, -0.04, h), wound), a = smoothstep(0.005, -0.003, abs(side) - wide) * smoothstep(-0.045, -0.020, h);
    if(a > 0.0){
        float y = side / wide, grain = n3(vec3(8.0 * h, 60.0 * side, 3.0)), turn_ = fract(12.1 * (h + 0.5 * side)); vec3 wood = mix(0.080 * emberlight() * (0.4 + 0.9 * grain), 0.030 * emberlight() * (0.35 + 0.9 * turn_) * (0.6 + 0.6 * grain), wound);
        c = mix(c, wood * (AMB * 2.0 + warm * burns * (0.35 / (0.10 + 2.6 * h * h)) * (0.25 + 0.75 * sqrt(max(1.0 - y * y, 0.0)) + 0.35 * y)) + warm * 0.8 * exp(-max(h + 0.02, 0.0) / 0.040) * (0.2 + sq(grain) + 0.4 * step(0.86, turn_)) * burns, a);
    }
    return c;
}

// What it is made of, at Q in its own measure.
vec3 stuffAt(vec3 Q, vec3 n, float px, int of){
    float old = f3(Q * 0.35, 3), grain = n3(Q * 5.0), r = length(Q.xz), a = atan(Q.x, Q.z);
    if(of == TIMBER){                                                     // no log is like the next
        float own = r > 30.0 && Q.y < 6.3 ? hash11(floor(a * 424.0 / TAU) + 900.5) : 0.5;
        return 0.17 * mix(vec3(1.0), emberlight(), 0.48) * (0.45 + 0.75 * own) * (0.40 + 1.0 * n3(vec3(13.0 * Q.x, 0.9 * Q.y, 13.0 * Q.z))) * (0.65 + 0.6 * old);
    }
    if(of == THATCH){ float lay = fract(Q.y / 0.44 + 0.5 * n3(vec3(2.0 * Q.xz, 3.0))); return 0.27 * mix(vec3(1.0), dye(C_HI), 0.42) * (0.30 + 0.95 * n3(vec3(17.0 * Q.x, 1.4 * Q.y, 17.0 * Q.z))) * (0.55 + 0.5 * mix(0.5, lay, smoothstep(0.20, 0.05, px))) * (0.55 + 0.8 * old); }
    if(of == DAUB) return 0.30 * mix(vec3(1.0), emberlight(), 0.30) * (0.55 + 0.6 * old) * (0.75 + 0.5 * grain) * (1.0 - 0.5 * smoothstep(0.38, 0.46, abs(fract((abs(n.x) > abs(n.z) ? Q.z : Q.x) / 0.9) - 0.5)) * smoothstep(0.2, 0.05, px));
    // grass where it is steep, trodden earth where they go
    float gone_ = max(smoothstep(4.0, 1.5, abs(r - 41.8)), smoothstep(27.5, 25.0, r) * smoothstep(14.0, 18.0, r)), way_ = smoothstep(2.0, 1.4, min(abs(Q.x), abs(Q.z))) * step(r, 24.0);
    float green = smoothstep(0.36, 0.60, f3(Q * 0.24 + 7.0, 3) + 0.35 * (1.0 - n.y) + 0.10 - 0.30 * gone_ - 0.5 * way_);
    vec3 soil = 0.17 * mix(vec3(1.0), emberlight(), 0.40) * (0.50 + 0.9 * grain) * (0.6 + 0.7 * old), grass = 0.120 * mix(vec3(1.0), dye(mix(C_LOW, C_HI, 0.30)), 0.60) * (0.40 + 0.7 * n3(TURN * vec3(7.0 * Q.x, 3.0 * Q.y, 7.0 * Q.z)) + 0.4 * n3(TURN * vec3(16.0 * Q.z, 5.0 * Q.y, 16.0 * Q.x))) * (0.55 + 0.9 * old);
    if(way_ > 0.0) soil *= 0.55 + 0.7 * smoothstep(0.10, 0.45, abs(fract(Q.y / 0.32) - 0.5) * 2.0);       // steps cut in it
    return mix(soil, grass, green);
}
// ---- the woods from above: the crowns of its trees, a river, and the mist of the morning
float riverAt(vec2 x){                                                    // how far from its water: it comes down past the city, and before the hills it is wide
    float d = x.y < 130.0 ? x.x - 95.0 : x.x < -25.0 ? x.y - 250.0 : length(x - vec2(-25.0, 130.0)) - 120.0;
    return abs(d + 9.0 * sin(0.021 * (x.y - x.x) + 0.6) + 3.0 * sin(0.067 * (x.y - x.x))) - mix(15.0, 48.0, smoothstep(60.0, 260.0, x.y));
}
float crowns(vec2 x, out float own){                                      // how high over the ground, and whose
    const float W = 6.2; vec2 g = x / W, c = floor(g - 0.5); float top = 0.0, bank = riverAt(x); own = 0.0; if(bank < 1.0) return 0.0;
    for(int k = NIL; k < 4; k++){
        vec2 i = c + vec2(k & 1, k >> 1), o = hash22(i + 400.0), at = i + 0.5 + 0.5 * (o - 0.5); float l = length(g - at), r = length(at) * W, s = hash21(i + 911.0);
        float high = (7.0 + 5.5 * s) * smoothstep(WOODS - 1.0, WOODS + 3.0, r) * (0.55 + 0.45 * smoothstep(WOODS, WOODS + 24.0, r)), R = 0.60 + 0.20 * o.x;
        float h = s > 0.76 ? 1.25 * high * (1.0 - l / 0.50) : l < R ? high * (0.22 + 0.78 * sqrt(1.0 - l * l / (R * R))) : 0.0; if(h > top){ top = h; own = fract(s * 17.0); }
    }
    return top * smoothstep(1.0, 7.0, bank) * mix(0.35, 1.0, smoothstep(4.0, 45.0, bank));
}
// How far P is over the leaves: masses of them, and in those smaller ones. fine: how small they still can be seen.
float leaves(vec3 P, float fine, out float own){
    float h = P.y - crowns(P.xz, own); if(h > 1.9 || own <= 0.0) return h;
    float a = abs(2.0 * n3(0.44 * P + 3.0) - 1.0), b = abs(2.0 * n3(TURN * P * 1.05) - 1.0); h -= 1.35 * (a - 0.35) + 0.90 * (b - 0.35);
    if(fine > 0.0) h -= fine * (0.45 * (abs(2.0 * n3(TURN * P * 2.5 + 7.0) - 1.0) - 0.35) + 0.22 * (n3(P * 5.9) - 0.5));
    return h;
}
vec4 spray(vec3 p){                                                       // a spray of leaves: three numbers of its own, and how far in it p is
    vec3 c = floor(p - 0.5), own = vec3(0.5); float best = 9.0, next = 9.0;
    for(int k = NIL; k < 8; k++){ vec3 i = c + vec3(k & 1, (k >> 1) & 1, k >> 2), h = hash33(i + 500.0), o = i + 0.5 + 0.7 * (h - 0.5) - p; float d = dot(o, o); if(d < best){ next = best; best = d; own = h; } else next = min(next, d); }
    return vec4(own, sqrt(next) - sqrt(best));
}
vec3 torchOn(vec3 P, vec3 n, float round_){ vec3 to = TORCH_ - P; float d = dot(to, to) + 0.35; return mix(emberlight(), goldlight(), 0.25) * (4.6 + 1.8 * n3(vec3(6.0 * u_time, 77.0, 1.0))) * max(dot(n, to / sqrt(d)) + round_, 0.0) / d; }      // what a messenger's torch gives
vec3 homeOn(vec3 P, vec3 n){ vec3 to = HOME_ + vec3(0.0, 0.8, 0.0) - P; float d = dot(to, to) + 0.5; return mix(emberlight(), goldlight(), 0.25) * (3.4 + 1.4 * n3(vec3(5.0 * u_time, 33.0, 1.0))) * max(dot(n, to / sqrt(d)) + 0.2, 0.0) / d; }      // and the fire he runs to
vec3 firePlace(int i){ float a = SIDE_ * (float(i) + 0.5); return i > 7 ? vec3(0.0, TOP + 0.7, i == 8 ? -4.2 : 4.2) : vec3(30.7 * sin(a), DECK + 1.0, 30.7 * cos(a)); }
// How much of the light of its fires comes to Q, which faces n.
vec3 fireLight(vec3 Q, vec3 n, float torches){
    float a = atan(Q.x, Q.z), r = length(Q.xz), i = floor(a / SIDE_), on = FIRES * (0.8 + 0.4 * n3(vec3(5.0 * u_time, i, 1.0))); a = SIDE_ * (i + 0.5); vec3 c = vec3(0.0), to = vec3(30.7 * sin(a), DECK + 1.2, 30.7 * cos(a)) - Q; float d = dot(to, to) + 0.6;
    c += emberlight() * on * 7.0 * max(dot(n, to / sqrt(d)) + (r > 27.0 && Q.y > 5.0 ? 0.0 : 0.20), 0.0) / d;
    to = vec3(0.0, TOP + 1.6, Q.z < 0.0 ? -4.3 : 4.3) - Q; d = dot(to, to) + 0.6; c += emberlight() * on * 15.0 * max(dot(n, to / sqrt(d)) + 0.20, 0.0) / d;
    if(SET == S_PASS) c += torchOn(Q + CITY, n, 0.15) + homeOn(Q + CITY, n);
    if(torches > 0.0){
        vec2 w = vec2(r - 29.9, Q.y - WALK - 2.0); c += emberlight() * torches * 1.3 / (1.2 + dot(w, w)); w = vec2(max(abs(r - 41.8) - 1.6, 0.0), Q.y - 1.9); c += emberlight() * torches * 0.55 / (1.0 + dot(w, w)) * (0.4 + 0.6 * max(n.y, 0.0));
        c += emberlight() * torches * 0.30 * smoothstep(30.0, 27.0, r);
        if(r < 21.0){ float f = fract(Q.y / TIER) * TIER; c += emberlight() * torches * 0.55 / (0.7 + sq(min(f, abs(f - 2.0)))) * (n.y > 0.6 ? 1.4 : 0.8); }
    }
    return c;
}
float cityShade(vec3 Q, vec3 L){ float t = 0.5, s = 1.0; for(int i = NIL; i < 18; i++){ vec3 P = Q + t * L; if(P.y > 20.5 || dot(P.xz, P.xz) > 1300.0) break; float h = cityWay(P, 0); s = min(s, 9.0 * h / t); if(s < 0.02) return 0.0; t += clamp(h, 0.30, 5.0); } return sat(s); }
vec3 cityWayUp(vec3 Q, float e){ vec3 n = vec3(0.0); for(int i = NIL; i < 4; i++){ vec3 k = 2.0 * vec3(((i + 3) >> 1) & 1, (i >> 1) & 1, i & 1) - 1.0; n += k * cityWay(Q + e * k, 2); } return normalize(n); }
// L: the way its light comes; much: how much of that comes through the leaves.
vec3 cityLit(vec3 Q, vec3 D, float t, vec3 L, float much, float torches){
    float px = t / (0.5 * u_res.y * FOC); int of = STUFF; vec3 n = cityWayUp(Q, 0.015 + 0.0007 * t);
    if(of == EARTH && px < 0.05){ float earth; vec3 g = trodden(Q.xz * 1.3, px / sqrt(max(-D.y, 0.03)), earth); n = normalize(n + vec3(g.x, 0.0, g.z) * smoothstep(0.05, 0.01, px) * smoothstep(0.4, 0.9, n.y)); }
    vec3 stuff = stuffAt(Q, n, px, of);
    float sun = max(dot(n, L), 0.0) * much; if(sun > 0.002) sun *= cityShade(Q + 0.08 * n, L);
    if(torches > 0.0 && sun > 0.002 && dot(Q.xz, Q.xz) > 1400.0) for(int i = NIL; i < 4; i++){ float s = 1.5 + 4.2 * float(i), o; sun *= mix(1.0, smoothstep(-1.0, 1.4, leaves(Q + L * s, 0.0, o)), 0.80); }
    float hollow = 0.40 + 0.60 * smoothstep(0.0, 1.0, cityWay(Q + 1.0 * n, 0)), v = max(dot(n, -D), 0.0);
    vec3 c = stuff * (AMB * (2.6 + 4.6 * torches * smoothstep(30.0, 27.0, length(Q.xz))) * (0.62 + 0.38 * n.y) * hollow + SUNC * 1.5 * sun + fireLight(Q, n, torches) * hollow);
    return c + (stuff + 0.01) * SUNC * 0.7 * much * pow(1.0 - v, 4.0) * smoothstep(-0.2, 0.6, dot(n, normalize(SUN + vec3(0.0, 0.5, 0.0)))) * smoothstep(0.3, -0.5, dot(SUN, -D));
}
// The glow of the watch fires, for those that nothing hides before t.
vec3 watchFires(vec3 D, float t){
    vec3 c = vec3(0.0);
    for(int i = NIL; i < 10; i++){
        vec3 P = firePlace(i); float big = i > 7 ? 1.15 : 0.55; P += CITY - EYE; float z = dot(P, D); if(z < 1.0 || z > t + 4.0) continue; float seen = smoothstep(z - 1.3, z - 0.1, t);
        vec3 o = P - D * z; float y = -dot(o, UP), x = dot(o, RIGHT), px = z / (0.5 * u_res.y * FOC), on = FIRES * (0.75 + 0.5 * n3(vec3(6.0 * u_time, float(i) * 7.0, 1.0))), w = (0.42 * big + px) * (1.0 - 0.45 * sat(y / (1.6 * big))), f = exp(-sq(x + 0.25 * sat(y) * (n3(vec3(3.0 * u_time, y * 2.0 - 4.0 * u_time, float(i))) - 0.5)) / (w * w)) * smoothstep(-0.35, 0.1, y) * smoothstep(1.7 * big, 0.2, y);
        c += on * (seen * mix(emberlight() * 2.0, goldlight() * 4.0, f) * f + emberlight() * big * (0.40 * seen * exp(-length(o) / 0.9) + 0.060 * (0.25 + 0.75 * seen) * exp(-length(o) / 3.6)));
    }
    return c;
}
vec3 blazeSky(vec3 D){                                                    // a broken ceiling of cloud, and the sun under it
    float up = max(D.y, 0.0), el = up / length(D.xz), near = acos(clamp(dot(D, SUN), -1.0, 1.0)), side = 0.5 + 0.5 * dot(normalize(D.xz), normalize(SUN.xz)), u = u_clock; vec3 gold = goldlight(), ember = emberlight();
    vec3 c = mix(mix(0.22 * ember + 0.34 * C_LOW, 0.95 * gold + 0.25 * ember, side * side * side), mix(0.62 * C_LOW + 0.02 * ember, 0.55 * ember + 0.10 * C_LOW, side * side * side), smoothstep(0.0, 0.17, el));
    c = mix(c, 0.52 * C_LOW + 0.3 * C_BG + 0.012 * ember, smoothstep(0.10, 0.62, el));
    vec2 x = D.xz / (up + 0.13); vec3 a = vec3(0.34 * x + vec2(0.018, 0.030) * u, 5.0 + 0.02 * u + 9.0 * u_seed); a.xy += 0.7 * (n32(a * 0.9 + 7.0) - 0.5); vec3 b = a + vec3(normalize(SUN.xz) * 0.24, 0.0);
    float n = 0.48 * n3(a) + 0.27 * n3(TURN * a * 2.1 + 4.0) + 0.14 * n3(a * 4.7 + 2.0) + 0.07 * n3(TURN * a * 9.7 + 1.0) + 0.04 * n3(a * 19.0), m = 0.48 * n3(b) + 0.27 * n3(TURN * b * 2.1 + 4.0) + 0.14 * n3(b * 4.7 + 2.0);
    float thick = smoothstep(0.42, 0.66, n), lit = smoothstep(-0.05, 0.15, 0.92 * n - m), k = 0.22 + 0.78 * side * side;
    vec3 cloud = mix(0.34 * C_LOW + 0.035 * ember, (1.05 * ember + 0.65 * gold) * k * (0.6 + 0.8 * exp(-near / 0.6)), lit * (0.45 + 0.55 * exp(-el / 0.35)));
    c = mix(c, cloud, thick * smoothstep(0.015, 0.09, el) * 0.92);
    return c + gold * (0.60 * exp(-near / 0.26) + 2.4 * exp(-near / 0.07)) + (gold + 0.35) * 28.0 * smoothstep(0.034, 0.029, length(fromSun(D)));
}
vec3 leavesLit(vec3 P, vec3 D, float t, vec3 L){
    float own, o, fine = smoothstep(110.0, 30.0, t), e = 0.10 + 0.0035 * t, wide = t * t / (max(EYE.y, 5.0) * 0.5 * u_res.y * FOC), all_ = smoothstep(7.0, 1.5, wide); vec2 l = L.xz / length(L.xz); vec3 n = vec3(0.0, 1.0, 0.0); crowns(P.xz, own); float shade = 0.80, hollow = 1.0;
    if(t < 260.0){
        n = vec3(0.0); for(int i = NIL; i < 4; i++){ vec3 k = 2.0 * vec3(((i + 3) >> 1) & 1, (i >> 1) & 1, i & 1) - 1.0; n += k * leaves(P + e * k, fine, o); } n = normalize(n);
        shade = 1.0; for(int i = NIL; i < 3; i++){ float s = 1.3 + 3.2 * float(i); shade = min(shade, smoothstep(-1.2, 1.0, leaves(P + L * s, 0.0, o))); }
        hollow = smoothstep(-1.1, 0.9, leaves(P + n * 0.9 + vec3(0.0, 0.5, 0.0), 0.0, o));
    } else own = mix(0.5, n3(vec3(0.21 * P.xz, 8.0)), all_);
    // every spray of leaves hangs its own way: dabs of light and dark
    float some = smoothstep(190.0, 70.0, t), more = smoothstep(80.0, 26.0, t), dab = 1.0; vec4 h = vec4(0.5);
    if(some > 0.0){ h = spray(P * vec3(1.9, 2.6, 1.9)); n = normalize(n + 1.05 * some * (h.xyz - 0.5)); dab *= 1.0 + some * (0.7 * (h.y - 0.5) - 0.45 * smoothstep(0.30, 0.0, h.w)); }
    if(more > 0.0){ h = spray(TURN * P * vec3(4.6, 5.6, 4.6) + 0.8 * h.xyz); n = normalize(n + 1.10 * more * (h.xyz - 0.5)); dab *= 1.0 + more * (0.9 * (h.y - 0.5) - 0.50 * smoothstep(0.35, 0.0, h.w)); }
    float deep = smoothstep(1.0, 8.0, P.y), back = pow(max(dot(D, SUN), 0.0), 4.0), patch_ = 0.7 + 0.6 * n3(vec3(0.013 * P.xz, 2.0));
    vec3 leaf = 0.140 * leafy(own) * dab * patch_;
    return leaf * (AMB * 2.5 * (0.45 + 0.55 * n.y) * (0.10 + 0.90 * deep) * (0.18 + 0.82 * hollow) + SUNC * shade * (1.45 * max(dot(n, L), 0.0) + 1.1 * back * smoothstep(0.95, 0.25, n.y)) * (0.35 + 0.65 * hollow));
}
// ---- the woods from under them: what D meets of them before it comes out, over c, which is as far as far
vec3 underTrees(vec3 D, vec3 c, float far){
    float m = pow(max(dot(D, SUN), 0.0), 5.0), jit = ign(gl_FragCoord.xy), in_ = 0.0, was = 0.0, y2;
    vec3 deep = mistOf(m);
    for(int i = NIL; i < 7; i++){ float t = 2.0 * exp2(0.8 * float(i)), e = min(t, far); if(e > was) in_ += (e - was) * smoothstep(-1.5, 1.5, woods(EYE.xz + 0.5 * (e + was) * D.xz)); was = max(was, e); }
    c = mix(c, deep, (1.0 - exp(-max(in_ - 7.0, 0.0) / 17.0)) * smoothstep(0.62, 0.12, D.y));
    // row before row of them, and before each what is nearer
    float z0 = floor(EYE.z / ROW_) + 1.0, seen = far, floor_ = EYE.y + far * D.y;
    for(int i = 13; i >= NIL; i--){
        float row = z0 + float(i), t = (row * ROW_ - EYE.z) / max(D.z, 0.02), s, R; if(t < 0.25) continue;
        vec3 P = EYE + t * D; if(P.y > 15.0 || P.y < -0.45 || (t > far && floor_ > 0.30)) continue; vec2 own; float px = 2.0 * t / (u_res.y * FOC), a = stem(P, row, px, s, R, own), mist = 1.0 - exp(-pow(t / 27.0, 1.45)), lit = a > 0.0 || P.y < 1.1 ? gapAt(P) : 0.0;
        if(abs(s) < 3.0 && P.y < 0.0) c *= 1.0 - 0.60 * exp(-sq(s / 1.5)) * smoothstep(-0.30, 0.0, P.y);      // it stands in its own shade
        if(abs(s) < 8.0 / R){                                             // boughs: from a height of its own they leave it, to one side and to the other
            float at = 3.0 + 2.5 * own.x, u = s * R; for(int j = 0; j < 3; j++){ float y = P.y - at - 1.3 * float(j), side = (j & 1) == 0 ? 1.0 : -1.0, v = u * side; if(v > 0.0 && v < 1.9) a = max(a, smoothstep(px, -px, abs(y - 0.75 * v + 0.10 * v * v - 0.12 * sin(5.0 * v + 9.0 * own.y)) - 0.42 * R * (1.0 - 0.50 * v))); }
        }
        a *= smoothstep(13.5, 9.0, P.y);
        if(a > 0.0){
            s = clamp(s, -1.0, 1.0); float bark = n3(vec3(2.6 * s / max(1.0 - 0.6 * abs(s), 0.3), 1.6 * P.y, 90.0 * own.x)), rim = smoothstep(-0.45, -0.98, s - 0.5 * (bark - 0.5)); bark = 0.5 * bark + 0.5 * n3(vec3(9.0 * s, 4.0 * P.y, 70.0 * own.y));
            vec3 w = 0.050 * mix(vec3(1.0), emberlight(), 0.25) * (0.4 + 0.9 * bark) * AMB * 2.2 + 0.11 * SUNC * rim * (0.10 + 0.90 * lit) * (0.5 + 0.8 * bark) + 0.17 * mix(vec3(1.0), emberlight(), 0.30) * (0.2 + 1.3 * bark) * (torchOn(P - vec3(0.0, 0.0, R), normalize(vec3(s + 0.7 * (bark - 0.5), 0.0, -sqrt(1.001 - s * s))), 0.10) + homeOn(P - vec3(0.0, 0.0, R), normalize(vec3(s, 0.0, -sqrt(1.001 - s * s)))));
            c = mix(c, mix(w, deep, mist), a);
        }
        vec3 leaf; float b = crown(P, row, px, leaf);
        if(b > 0.0){
            float k = 0.35 * n3(vec3(1.7 * P.x, 2.3 * P.y, 2.0 * row)) + 0.65 * leaf.y, gap = 0.40 + 0.60 * smoothstep(1.5, 0.5, leaf.z);
            vec3 w = gap * (0.022 * leafy(0.4) * AMB * (0.4 + 1.6 * k) + nightlight() * (0.0016 + 0.011 * m) * smoothstep(0.35, 0.95, k) + 0.085 * leafy(0.6) * torchOn(P, normalize(vec3(k - 0.5, -1.0, -0.6)), 0.4) * (0.2 + 1.4 * k));
            c = mix(c, mix(w, deep, mist), 0.97 * b); a = max(a, b);
        }
        b = bush(P, row, px, leaf);
        if(b > 0.0){
            float k = leaf.y, gap = (0.30 + 0.70 * smoothstep(1.5, 0.4, leaf.z)) * smoothstep(-0.20, 0.45, P.y);
            c = mix(c, mix(gap * (0.050 * leafy(0.4) * (AMB * 1.6 + 0.55 * SUNC * lit * smoothstep(0.35, 0.9, k)) * (0.3 + 1.2 * k) + 0.050 * leafy(0.6) * (torchOn(P, vec3(0.0, 0.8, -0.6), 0.3) + homeOn(P, vec3(0.0, 0.8, -0.6))) * (0.2 + 1.3 * k)), deep, mist), b); a = max(a, b);
        }
        float l, f; b = fern(P, row, px, l, f); if(b > 0.0){ c = mix(c, mix(0.050 * dye(mix(C_LOW, C_HI, 0.12)) * (AMB * 1.8 + 0.60 * SUNC * lit * smoothstep(0.3, 1.0, l)) * (0.6 + 0.8 * (1.0 - f)) + 0.055 * leafy(0.6) * (torchOn(P, vec3(0.0, 1.0, 0.0), 0.35) + homeOn(P, vec3(0.0, 1.0, 0.0))) * (0.3 + 0.9 * l) * (1.2 - 0.8 * f), deep, mist), b); a = max(a, b); }
        seen = mix(seen, min(seen, t), a);
    }
    far = seen;
    // the moon in the mist between them, and the messenger's torch
    float s = 0.0, end = min(far, 46.0); for(int i = NIL; i < 14; i++){ float t = 0.6 + (end - 0.6) * (float(i) + jit) / 14.0; vec3 P = EYE + t * D; if(woods(P.xz) < -7.0) continue; s += gapAt(P) * exp(-0.030 * t) * exp(-max(P.y, 0.0) / 7.0); }
    vec3 to = TORCH_ - EYE; float b = dot(to, D), h = sqrt(max(dot(to, to) - b * b, 0.0) + 0.10);
    return c + nightlight() * s * (end / 14.0) * (0.0022 + 0.036 * m) + mix(emberlight(), goldlight(), 0.15) * 0.030 * (atan((min(far, 30.0) - b) / h) + atan(b / h)) / h * exp(-h / 6.0);
}
// The city in its woods: by night from under the trees, and from over them when the sun comes up.
vec3 cityScene(vec3 D){
    const int NOTHING = 0, LEAVES = 1, WATER = 2, CLAY = 3;
    bool night = SET == S_PASS; float az = atan(D.x, D.z), q = length(D.xz), el = D.y / q, ridge = farRidge(az), far = 3e3, own, near = pow(max(dot(D, SUN), 0.0), 3.0); int what = NOTHING; vec3 S = D, P = vec3(0.0), L = night ? SUN : normalize(SUN + vec3(0.0, 0.17, 0.0));
    if(!night && D.y < -0.002){
        float t = max((EYE.y - 17.5) / -D.y, 0.3), end = EYE.y / -D.y, h, last = t; bool on = true;
        for(int i = NIL; i < 80; i++){ if(t > min(end, 260.0)){ on = false; break; } h = leaves(EYE + t * D, 0.0, own); if(h < 0.0015 * t && own > 0.0) break; last = t; t += max(h * 0.45, 0.007 * t); }
        if(on) for(int i = NIL; i < 5; i++){ float mid = 0.5 * (last + t); if(leaves(EYE + mid * D, 0.0, own) < 0.0015 * mid) t = mid; else last = mid; }
        else if(end > 260.0){ on = true; t = max(t, (EYE.y - 8.0) / -D.y); }
        what = on ? LEAVES : WATER; far = on ? t : end; P = EYE + far * D; if(riverAt(P.xz) < 0.0 && P.y < 9.0){ what = WATER; far = (EYE.y + 0.6) / -D.y; P = EYE + far * D; }
        if(what == WATER){ vec2 w = 0.055 * (n32(vec3(0.55 * P.xz, 0.5 * u_time)) - 0.5) + 0.03 * (n32(vec3(2.1 * P.xz, 0.9 * u_time + 4.0)) - 0.5); S = reflect(D, normalize(vec3(w.x, 1.0, w.y))); S.y = abs(S.y) + 0.004; }
    }
    vec2 span = night ? vec2(0.4, 190.0) : ball(EYE, D, vec3(0.0, -8.0, 0.0), 56.0);
    if(span.y > span.x && span.x < far){
        float t = span.x + 0.05, h, end = min(span.y, what == LEAVES ? far : 1e3); int left = 3;
        for(int i = NIL; i < 116; i++){ vec3 Q = EYE + t * D; if(D.y > 0.0 && Q.y > 20.6) break; h = cityWay(Q - CITY, 1); if(h < 0.0008 * t){ if(--left == 0){ what = CLAY; far = t; P = Q; S = D; break; } if(h > -0.0008 * t) left = 1; } t += h * 0.95; if(t > end) break; }
    }
    if(night && what == NOTHING && D.y < -0.003){ far = EYE.y / -D.y; if(far < 190.0){ what = CLAY; STUFF = EARTH; P = EYE + far * D; } }
    vec3 c = vec3(0.0), sky = night ? nightSky(S) : blazeSky(S);
    vec4 veil = night ? creepAir(D, 300.0) : orbitAir(D, 420.0);
    if(what == NOTHING){                                                  // hills, one behind the other, wooded like all of it
        c = sky; float wood = n3(vec3(170.0 * az, 420.0 * el, 1.0)), low = ridge - 0.018 - 0.05 * n3(vec3(4.1 * dirOf(az), 5.0));
        if(el < ridge) c = night ? 0.20 * C_LOW + 0.012 * nightlight() : mix((0.035 * emberlight() + 0.10 * C_LOW) * (0.7 + 0.6 * wood), veil.rgb, 0.60);
        if(!night && el < low) c = mix((0.03 * emberlight() + 0.07 * C_LOW) * (0.6 + 0.8 * wood), veil.rgb, 0.42 + 0.25 * smoothstep(0.03, 0.0, el));
        if(night){                                                        // the trees on the other side of the clearing
            vec2 e = D.xz / q, o = EYE.xz - CITY.xz; float b = dot(o, e), h = b * b - dot(o, o) + sq(WOODS + 1.0); if(h > 0.0){ float t = -b + sqrt(h), f; vec2 x = o + t * e; float a = atan(x.x, x.y), i = floor(a * 21.0), g = a * 21.0 - i - 0.5, v = hash11(i + 300.0), top = 8.5 + 3.5 * v + (v > 0.6 ? 3.0 - 11.0 * abs(g) : 1.6 * sqrt(max(1.0 - 4.0 * g * g, 0.0))) + 1.2 * (n3(vec3(a * 90.0, 3.0, 1.0)) - 0.5), y = EYE.y + el * t; if(y < top) c = mix(mix(0.030 * C_LOW, 0.09 * C_LOW + 0.02 * nightlight(), n3(vec3(a * 60.0, 0.5 * y, 2.0)) * smoothstep(top - 4.0, top, y)), veil.rgb, 0.45 + 0.35 * smoothstep(5.0, 0.0, y)); }
        }
    }
    else if(what == LEAVES) c = leavesLit(P, D, far, L);
    else if(what == WATER){ if(riverAt(P.xz) < 2.0){ float f = 0.04 + 0.96 * pow(1.0 - max(-D.y, 0.0), 5.0); c = sky * (0.10 + 0.90 * f) + 0.05 * C_LOW; } else c = 0.05 * dye(mix(C_LOW, C_HI, 0.25)) * AMB * 2.0; }
    else c = cityLit(P - CITY, D, far, L, night ? gapAt(P) : 1.0, night ? 0.0 : 1.0);
    // the air, and mist that lies low
    if(what != NOTHING){
        vec4 air = night ? creepAir(D, far) : orbitAir(D, far); c = mix(c, air.rgb, air.a);
        if(!night){ float low = far - max((EYE.y - 7.0) / -D.y, 0.0), r = length(P.xz), much = 0.030 * max(low, 0.0) * smoothstep(0.35, 0.75, 0.6 * n3(vec3(0.016 * P.xz + 0.012 * u_clock, 0.03 * u_clock)) + 0.4 * n3(vec3(0.05 * P.xz + 0.02 * u_clock, 4.0))) * smoothstep(8.0, 1.0, P.y) * smoothstep(38.0, 60.0, r); c = mix(c, veil.rgb * 1.15 + 0.05 * goldlight(), min(1.0 - exp(-much), 0.75)); }
    }
    if(night && D.y < 0.05){ float a = 0.0; for(int i = NIL; i < 5; i++){ float s = mix(3.0, 90.0, sq((float(i) + ign(gl_FragCoord.xy)) / 5.0)); if(s > far) break; vec3 Q = EYE + s * D; a += exp(-max(Q.y, 0.0) / 0.9) * smoothstep(0.45, 0.80, n3(vec3(0.16 * Q.xz + 0.05 * u_clock, 0.5 * Q.y + 0.05 * u_clock))) * 0.10; } c = mix(c, 0.28 * C_LOW + 0.040 * nightlight(), min(a, 0.65)); }
    c += watchFires(D, far) * (night ? 0.8 : 1.0);
    if(night) return underTrees(D, c, far);
    // rays behind it
    vec3 to = onto(EYE + SUN); vec2 v = vec2(dot(D, RIGHT), dot(D, UP)) / max(dot(D, AHEAD), 0.05) * FOC - to.xy; float an = atan(v.y, v.x), l = length(v);
    if(dot(SUN, AHEAD) > 0.1) c += (0.25 * goldlight() + 0.15 * emberlight()) * smoothstep(0.40, 0.85, 0.6 * n3(vec3(6.0 * dirOf(an), 0.15 * u_clock)) + 0.4 * n3(vec3(15.0 * dirOf(an), 5.0 + 0.2 * u_clock))) * exp(-l / 0.9) * smoothstep(0.02, 0.3, l) * (0.4 + 0.6 * u_bass) * smoothstep(0.1, 0.5, dot(SUN, AHEAD)) * (what == CLAY ? 0.35 : 1.0);
    return c;
}

// Rings where drops fall on water: which way they tilt it.
vec2 rings(vec2 g, float seed){
    vec2 s = vec2(0.0); for(int i = 0; i < 2; i++){ vec2 q = g * (i == 0 ? 3.1 : 4.7) + 11.0 * float(i) + seed, c = floor(q); float h = hash21(c), u = fract(1.15 * u_time * (0.7 + 0.6 * h) + 7.0 * h), k = floor(1.15 * u_time * (0.7 + 0.6 * h) + 7.0 * h); vec2 e = q - c - 0.3 - 0.4 * hash22(c + k); float r = length(e); s += e / max(r, 1e-3) * sin(60.0 * (r - 0.42 * u)) * smoothstep(0.10, 0.0, abs(r - 0.42 * u)) * (1.0 - u); }
    return s;
}
vec3 valleySky(vec3 D){
    int a = act(); bool dark = a == DARK || a == NIGHT; if(dark && FLOOD <= 0.002) return vec3(0.0);
    vec3 slate = mix(vec3(luma(C_LOW)), C_LOW, 0.40), c = stormSky(D, dark || a == COUNT ? 1.0 : a == SUNBREAK ? ease(OPEN * 1.25 - 0.25) : 0.0, dark ? 0.45 * slate : 0.82 * slate + 0.015); float near = acos(clamp(dot(D, SUN), -1.0, 1.0));
    if(dark) return FLOOD * (c * 1.2 + goldlight() * (1.4 * exp(-near / 0.45) + 5.0 * exp(-near / 0.11)) + 24.0 * (goldlight() + 0.3) * smoothstep(0.045, 0.036, near));
    return c + (a == SUNBREAK ? ease(OPEN * 2.2) : a == COUNT ? 1.0 : 0.0) * goldlight() * (0.42 * exp(-near / 0.30) + 1.8 * exp(-near / 0.09)) * (0.4 + 0.9 * sat(luma(c) / max(luma(slate), 1e-3)));
}
vec3 valleyScene(vec3 D, out float far){
    float az = atan(D.x, D.z), el = D.y / length(D.xz), px = 1.0, pool = 0.0, earth = 1.0; bool ground = D.y < -0.002; vec3 R = D, n = vec3(0.0, 1.0, 0.0), w = n; vec2 g = vec2(0.0); far = 500.0;
    if(ground){                                                           // mud, and water in all that is low
        far = EYE.y / -D.y; g = (EYE + far * D).xz; px = far / (0.5 * u_res.y * FOC) / sqrt(max(-D.y, 0.02));
        float low = f3(vec3(g * 0.42, 3.0), 3) + 0.10 * (n3(vec3(g * 2.7, 1.0)) - 0.5) * smoothstep(0.5, 0.1, px); pool = mix(smoothstep(0.468, 0.440, low), 0.30, smoothstep(0.25, 1.2, px)); n = trodden(g * 1.15 + 40.0, px, earth);
        vec2 e = 0.50 * smoothstep(0.08, 0.01, px) * (n32(vec3(g * 7.3, 2.0)) - 0.5) + smoothstep(0.03, 0.004, px) * (0.75 * (n32(vec3(g * 23.0, 4.0)) - 0.5) + 0.70 * (n32(vec3(g * 57.0, 6.0)) - 0.5)); n = normalize(n + vec3(e.x, 0.0, e.y) * 1.2);
        w = normalize(vec3(0.0, 1.0, 0.0) + 0.016 * (vec3(n32(vec3(g * 3.0 + 0.3 * u_time, u_time)), 0.0).xzy - 0.5) * 2.0);
        if(WET > 0.0 && px < 0.05){ vec2 r = rings(g, 0.0) * WET * smoothstep(0.05, 0.008, px); w = normalize(w + 0.16 * vec3(r.x, 0.0, r.y)); n = normalize(n + 0.10 * vec3(r.x, 0.0, r.y)); }
        R = reflect(D, w); R.y = abs(R.y) + 0.01; R = normalize(R);
    }
    vec3 sky = valleySky(R), c = sky;
    if(!ground && el < 0.17){
        float ridge = farRidge(az); vec4 veil = valleyAir(D, 90.0); vec3 land_ = 0.10 * C_LOW * (1.0 - BLACK) + 0.02 * emberlight() * FLOOD;
        vec2 k = farWoods(az, el, ridge, 0.0110, 0.0); c = mix(c, mix(land_ * (1.0 - 0.5 * step(ridge, el)), veil.rgb, 0.72 * veil.a), k.x);
        k = farWoods(az, el, 0.004, 0.0260, 1.0); c = mix(c, mix(0.55 * land_ * (0.4 + 0.9 * k.y), veil.rgb, 0.55 * veil.a), k.x);
    }
    if(ground){
        vec3 clay = 0.060 * mix(vec3(0.85), emberlight(), 0.55) * earth; float f = 0.03 + 0.97 * pow(1.0 - max(dot(w, -D), 0.0), 5.0), v = max(dot(n, -D), 0.0);
        vec3 sun = SUNC * (act() == SUNBREAK ? inShaft(EYE + far * D) : 1.0), H = normalize(SUN - D);
        c = clay * (AMB * 2.6 * (0.6 + 0.4 * n.y) + sun * 1.4 * max(dot(n, SUN), 0.0));
        c += (WET * 0.5 + 0.35) * smoothstep(0.6, 0.1, px) * (AMB * 1.1 * pow(1.0 - v, 3.0) + sun * (0.040 * pow(max(dot(n, H), 0.0), 10.0) + 0.9 * step(0.90, hash21(floor(g * 95.0))) * smoothstep(0.016, 0.004, px) * pow(max(dot(n, H), 0.0), 7.0) * smoothstep(0.55, 0.1, length(fract(g * 95.0) - 0.5))));
        vec3 water = sky * (0.10 + 0.90 * f) + 0.35 * clay * AMB + sun * 1.2 * pow(max(dot(w, H), 0.0), 700.0) + 0.05 * sun * pow(max(dot(w, H), 0.0), 40.0);
        c = mix(c, water, pool);
        // their lights in it: those near to it
        if(BLACK > 0.0 || act() == COUNT){
            vec3 near_ = vec3(0.0); vec2 q = vec2((g.x + 6.5 * 3.1) / 3.1, (g.y - 4.3) / 3.1); ivec2 b = ivec2(floor(q + 0.5));
            for(int j = NIL - 1; j <= 1; j++) for(int i = NIL - 1; i <= 1; i++){ ivec2 k = b + ivec2(i, j); if(k.x < 0 || k.x > 13 || k.y < 0 || k.y > 14) continue; int id = k.y * 14 + k.x; float own; vec2 x = valleyPlace(id, own) - g; float dd = dot(x, x) + 0.9, on = act() == COUNT ? 0.8 : act() == NIGHT ? FLOOD : 1.5 * smoothstep(0.0, 0.05, heard() - 0.74 * hash11(float(id) + 188.0) - 0.02); near_ += icelight() * on * 0.10 / dd * (0.4 + 0.6 * n.y); }
            c += near_ * (clay * 9.0 + 0.10 * pool * f);
        }
    }
    vec4 air = valleyAir(D, far); c = mix(c, air.rgb, D.y < -0.002 ? air.a : 0.35 * air.a * exp(-max(el, 0.0) / 0.12));
    return c;
}
vec3 valleyMist(vec3 D, vec3 c, float far){
    float az = atan(D.x, D.z), el = D.y / length(D.xz);
    if(act() == RAIN || act() == SUNBREAK){                               // what the heart of the shield throws into the rain
        vec3 H = onto(FALLEN + fallenTurn() * vec3(0.0, 0.0, 0.08)); vec2 q = (vec2(dot(D, RIGHT), dot(D, UP)) / dot(D, AHEAD) * FOC - H.xy) * H.z / FOC;
        c += icelight() * SPARK * (0.10 * exp(-length(q) / 0.20) + 0.18 * exp(-abs(q.x) / (0.010 + 0.012 * max(q.y, 0.0))) * smoothstep(-0.3, 0.1, q.y) * exp(-max(q.y, 0.0) / 0.55) + 0.16 * exp(-abs(q.y) / 0.010) * exp(-abs(q.x) / 0.7));
    }
    // the beams themselves: rain and mist that they light
    if(act() == SUNBREAK) c += goldlight() * shafts(D, min(far, 60.0)) * (0.050 + 0.16 * pow(max(dot(D, SUN), 0.0), 3.0));
    if(WET > 0.0) c += WET * (vec3(1.0) + 0.45 * dye(C_LOW)) * 0.024 * (rainAt(vec2(az * 2.0, el * 2.0), 90.0, 0.11, 0.62, 5.0) + rainAt(vec2(az * 2.0, el * 2.0), 61.0, 0.13, 0.8, 9.0)) * (act() == COUNT ? 0.6 : 1.0);
    return c;
}

vec4 scene(vec2 p, vec2 uv){
    view();
    vec3 D = way(p), c = vec3(0.0); float far = 1e3, at; bool mud = SET == S_VALLEY && (act() == RAIN || act() == SUNBREAK);
    if(SET == S_FIELD) c = fieldScene(D, p); else if(SET == S_WALL) c = wallScene(D); else if(SET == S_RIDGE) c = ridgeScene(D); else if(SET == S_CANYON) c = canyonScene(D); else if(SET == S_LETTER) c = letterScene(D, p); else if(SET == S_VALLEY) c = valleyScene(D, far); else if(SET == S_PASS || SET == S_CITY) c = cityScene(D); else c = hillScene(D, far);
    if(SET == S_HILL || mud){                                             // the shield, nearer than all of them: on the hill, or in the mud
        vec3 A = SUNC; if(act() == SUNBREAK) SUNC *= inShaft(FALLEN + vec3(0.0, 0.1, 0.0));
        vec4 k = shielded(D, mud ? Shield(FALLEN, fallenTurn(), 0.86) : Shield(HERO, heroTurn(), HEROS), far, SPARK, u_time, at); SUNC = A;
        if(k.a > 0.0){ float in_ = 1.0; if(mud){ vec3 P = EYE + at * D; in_ = smoothstep(-0.006, 0.010, P.y - 0.012 - 0.085 * n3(vec3(7.0 * P.x, 7.0 * P.z, 1.0)) - 0.035 * n3(vec3(29.0 * P.xz, 5.0))); c *= 0.55; } c = mix(c, k.rgb, in_); far = at; }
    }
    if(SET == S_HILL) c = hillMist(D, p, c, far); else if(SET == S_VALLEY) c = valleyMist(D, c, far);
    return vec4(c * LIT, 0.0);
}
#endif
