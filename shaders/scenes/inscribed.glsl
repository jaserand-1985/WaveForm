/* meta
{"title": "Inscribed", "family": "nature", "roles": ["pick"], "energy": 3, "mood": [0.74, 0.40],
 "demo_palette": "ember", "affinity": ["banner", "flag", "standard"],
 "disc": [0.0, 0.26, 0.20], "cover": "world", "rings": ["none"], "particles": 3900, "ribbons": 680, "hides": true,
 "clock": [0.45, 0.0, 1.35], "hit_soft": 0.3, "ring_soft": 0.6,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.6},
 "post": {"bloom": 0.55, "threshold": 0.85, "vignette": 0.40, "ca": 0.12, "grain": 0.35, "punch": 0.3, "flash": 0.1}}
*/
// Inscribed. A torn coat tied to a staff, flying before the sun, and on it, letter by letter, what it is raised for: the words of
// Alma 46:12. It fills the picture and nothing stands beside it, no crowd and no castle, because the owner would "rather it be the
// focus" (2026-12-23). They chose this one of three from its still at 3:35 of their song.
//
// What the song does here:
//   the song's way is the writing: a letter to a bar in a song of the usual length (engine/src/quill.rs: each is begun on a beat, and
//                  the last is dry before the end). It is painted in light, and cools through red to its own dark colour.
//   the quiet      before the first drop is a night: the cloth hangs in a light wind, the eye is near the brush, and the letters
//                  are the only fire there is. Day comes behind the clouds, slowly.
//   a drop         raises the staff high. The wind takes the cloth, the eye is thrown back until all of it is seen, the clouds
//                  open and the sun comes through it, and every word that is there catches fire.
//   between drops  the clouds close and the eye comes near again.
//   the kicks      each sends a fold down the cloth from the staff and a wave of light through it from the sun, and knocks sparks
//                  from the words.
//   the notes      are in the letters: each smoulders with its own pitch, bass by the staff, and a line hears them later than the
//                  one over it. By day that is a dull red, by night it is what they are read by.
//   the end        light runs through all the words, and they are seen whole.
//   the seed       says how the clouds stand.

uniform vec4 u_strokes[12];     // a beat for every kick, newest first: seconds since it began, how long it lasts, its weight (engine/src/wingbeat.rs)
uniform float u_drop_age;       // seconds since the last drop began, 99 before the first
// engine/src/quill.rs works these out, each value with its pace a second after it:
uniform vec4 u_quill;           // letters the painting is ahead of an even pace; how near the eye is, 0 all of the cloth .. 1 near the brush .. 1.6
uniform vec4 u_weather;         // how light it is, 0 night .. 1 day, a little more in the last drops; how hard the wind blows, 1 as in a drop
uniform vec4 u_banner;          // how far up the staff is raised, 0 .. 1; how much the words are on fire, 1 as a big drop begins

const float FOC = 1.5, HZ = -0.10;                      // everything is drawn the other way round and turned at the end
const float W = 4.15, H = 2.10, PACE = 1.5;             // the cloth, metres, and how fast its folds run

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }
vec2 dirOf(float a){ return vec2(cos(a), sin(a)); }
float n3(vec3 p){ vec3 i = floor(p), f = p - i; f = f * f * (3.0 - 2.0 * f); return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).r; }
vec2 n32(vec3 p){ vec3 i = floor(p), f = p - i; f = f * f * (3.0 - 2.0 * f); return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).rg; }      // two of them at the price of one
float f3(vec3 p){ float a = 0.5, s = 0.0; for(int i = 0; i < 4; i++){ s += a * n3(p); p = p * 2.03 + vec3(17.1, 3.7, 9.3); a *= 0.5; } return s / 0.9375; }
const mat3 TURN = mat3(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
vec3 dye(vec3 c){ return c / max(0.03, 0.80 * max(c.r, max(c.g, c.b)) + 0.50 * luma(c)); }
float within(){ return u_time - u_dt * round(u_time / u_dt); }          // where this sub-frame is in its frame, seconds

vec2 SUN;                                                                 // where it is on the picture,
float DAY, SUNNY, OPEN, DARK, DUSK, WIND, SLACK, FIRE, BEAT;              // how light it is, how strong the sun, how far the clouds are open, how much it is night, how much the sun is going down, the
                                                                          // wind, how slack the cloth hangs, how much the words are on fire, and how much of the last kick is left: air() sets them all
vec3 emberlight(){ return dye(mix(C_MID, C_HI, 0.35)); }
vec3 goldlight(){ return mix(dye(C_HI), dye(C_HOT), 0.55); }
vec3 sunlight(){ return mix(goldlight(), emberlight() * vec3(1.05, 0.85, 0.70), 0.45 * DUSK); }

// ------------------------------------------------------------------------------------------------ the words
// sign by sign: which it is, how far along its line, which letter it is, and where each line begins
const int SIGNS = 75; const float LETTERS = 70.0;
const int SIGN[75] = int[75](0, 1, 2, 3, 2, 4, 5, 6, 4, 7, 4, 8, 5, 9, 4, 10, 19, 4, 8, 5, 5, 3, 11, 0, 9, 0, 4, 1, 19, 12, 1, 10, 7, 5, 3, 3, 10, 4, 2, 19, 12, 1, 10, 4, 8, 5, 13, 3, 12, 14, 3, 19, 4, 8, 5, 15, 0, 16, 3, 17, 19, 12, 1, 10, 4, 8, 5, 14, 18, 0, 11, 10, 5, 3, 1);
const float AT_[75] = float[75](0.0, 0.33, 1.46, 2.43, 3.12, 4.09, 5.02, 5.79, 6.92, 7.85, 8.86, 9.79, 10.62, 11.73, 12.64, 13.57, 14.32, 0.0, 0.93, 1.76, 2.87, 3.64, 4.33, 4.98, 5.31, 6.22, 6.55, 7.48, 8.17, 8.84, 9.69, 10.48, 11.67, 12.34, 13.11, 13.8, 14.49, 15.34, 16.27, 17.14, 0.0, 0.85, 1.64, 2.83, 3.76, 4.59, 5.7, 6.43, 7.12, 7.97, 8.82, 9.41, 0.0, 0.93, 1.76, 2.87, 4.0, 4.33, 5.16, 5.85, 6.46, 0.0, 0.85, 1.64, 2.83, 3.76, 4.59, 5.7, 6.55, 7.38, 7.71, 8.36, 9.21, 9.98, 10.67);
const float NTH[75] = float[75](0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 16.0, 17.0, 18.0, 19.0, 20.0, 21.0, 22.0, 23.0, 24.0, 25.0, 26.0, 27.0, 27.0, 28.0, 29.0, 30.0, 31.0, 32.0, 33.0, 34.0, 35.0, 36.0, 37.0, 37.0, 38.0, 39.0, 40.0, 41.0, 42.0, 43.0, 44.0, 45.0, 46.0, 47.0, 48.0, 48.0, 49.0, 50.0, 51.0, 52.0, 53.0, 54.0, 55.0, 56.0, 56.0, 57.0, 58.0, 59.0, 60.0, 61.0, 62.0, 63.0, 64.0, 65.0, 66.0, 67.0, 68.0, 69.0);
const int FROM_[6] = int[6](0, 17, 40, 52, 61, 75);
const float MID[20] = float[20](.08, .31, .40, .27, .38, .31, .31, .26, .33, .38, .34, .25, .34, .30, .36, .48, .33, .28, .33, .06);      // from a sign's left to its middle
const float LINE[6] = float[6](0.0, 16.0, 37.0, 48.0, 56.0, 70.0);      // the letter each line begins with
const float LONG[5] = float[5](14.6, 17.3, 9.7, 6.6, 11.4);             // and how long it is, in heights of a letter
const float HIGH = 0.186, PITCH = 0.305, LEFT = 0.34, FOOT = 0.4943;    // a letter's height, from line to line, where they begin, and how far under the first line's top its foot is
const float PAINTS = 0.62;                                              // the share of its time in which a letter is painted

float each(){ return (u_dur - min(10.6, 0.12 * u_dur)) / LETTERS; }     // seconds a letter has, as in quill.rs
float painted(){ return progress() * max(u_dur, 1.0) / max(each(), 1e-3) + u_quill.x + u_quill.y * within(); }      // letters
int lineOf(float n){ int l = 0; for(int i = 1; i < 5; i++) if(n >= LINE[i]) l = i; return l; }
int signOf(float n){ return int(n) + lineOf(n) + int(n >= 27.0); }      // there is a comma at the end of each line but the last, and one before letter 27
vec2 letterAt(float n){ int i = signOf(n); return vec2(LEFT + HIGH * (AT_[i] + MID[SIGN[i]]), H - FOOT - PITCH * float(lineOf(n)) + 0.5 * HIGH); }
float catches(float x){ return 0.013 * max(15.0 - x, 0.0); }                 // seconds after a drop until the fire has come this far from the sun

// ------------------------------------------------------------------------------------------------ the weather, and where it is seen from
vec3 EYE = vec3(0.0), TIP = vec3(2.24, 1.36, 2.05), BUTT = vec3(2.36, -2.60, 2.01);      // the eye and the staff's two ends: view() sets them

void air(){
    float t = within(), raised = clamp(u_banner.x + u_banner.y * t, 0.0, 1.0), k = progress();
    DAY = max(u_weather.x + u_weather.y * t, 0.0); WIND = u_weather.z + u_weather.w * t;
    SUNNY = DAY * smoothstep(0.10, 0.75, DAY);
    OPEN = raised * smoothstep(0.10, 0.50, DAY) * (0.80 + 0.20 * DAY);
    DUSK = raised * raised * (1.0 - smoothstep(0.42, 0.70, DAY));
    SUN = vec2(mix(-0.92, -0.68, k), -0.40 + 0.17 * sin(PI * sat(1.12 * k)));
    DARK = 1.0 - smoothstep(0.25, 0.70, DAY);
    SLACK = 1.0 - smoothstep(0.38, 0.74, WIND);
    FIRE = u_banner.z;
    BEAT = 0.0;
    for(int i = 0; i < 3; i++){ float a = u_strokes[i].x + t; BEAT = max(BEAT, u_strokes[i].z * smoothstep(-0.012, 0.020, a) * exp(-max(a, 0.0) / 0.20)); }
}
vec2 onto(vec3 P){ vec3 d = P - EYE; return FOC * d.xy / max(d.z, 0.05) + vec2(0.0, HZ); }
vec3 way(vec2 p){ return normalize(vec3((p - vec2(0.0, HZ)) / FOC, 1.0)); }
vec3 sunWay(){ return way(SUN); }

vec3 hoist(float v){                                                    // where it is tied, from its lower corner to its upper one
    vec3 S = normalize(TIP - BUTT);
    return TIP - S * (0.07 + H * (1.0 - v)) + vec3(-0.11, 0.0, -0.05) * sin(PI * v) * (0.8 + 0.2 * sin(3.0 * u_clock)) * (0.75 + 0.35 * sin(TAU * v));
}
float sag(float s, float v){                                            // how far it has sunk at s without its waves
    float u = min(s, 3.5) / 3.5;
    return (0.05 + 0.05 * (1.0 - v)) * s + 0.03 * s * s / W + SLACK * 0.30 * (3.5 * u * u * u * (1.0 - 0.5 * u) + max(s - 3.5, 0.0));
}
vec3 rest(vec2 q){ return hoist(q.y / H) + vec3(-0.91 * q.x, -sag(q.x, q.y / H), -0.03 * q.x); }
vec2 along(float n){                                                    // about where the brush is at letter n, and from the end of a line it goes to the next one without a jump
    int l = lineOf(n);
    vec2 a = vec2(LEFT + HIGH * LONG[l] * (n - LINE[l]) / (LINE[l + 1] - LINE[l]), H - FOOT - PITCH * float(l) + 0.5 * HIGH);
    return l == 0 ? a : mix(vec2(LEFT + HIGH * LONG[l - 1], a.y + PITCH), a, smoothstep(0.0, 1.4, n - LINE[l]));
}

void view(){
    air();
    float low = 1.0 - u_banner.x - u_banner.y * within(), a = 0.11 * low;
    vec3 up = TIP - BUTT;
    up.xy = vec2(up.x * cos(a) - up.y * sin(a), up.x * sin(a) + up.y * cos(a));
    BUTT.y -= 0.60 * low; TIP = BUTT + up;
    // near by it goes along with the brush, a little late, and back to the next line in its own time
    float n = u_quill.z + u_quill.w * within(), k = painted(), sum = 0.0;
    vec2 b = vec2(0.0);
    for(int i = 0; i < 8; i++){ float w = sin(PI * (float(i) + 0.5) / 8.0); b += w * along(clamp(k - 0.25 * float(i), 0.0, LETTERS - 0.01)); sum += w; }
    vec3 B = rest(b / sum);
    float d = B.z * exp(-0.70 * n), t = u_time;
    vec2 at = mix(FOC * B.xy / B.z, vec2(-0.30 * (1.0 - smoothstep(1.0, 1.6, n)), 0.13), clamp(n, 0.0, 1.0));
    EYE = vec3(B.xy - at * d / FOC, B.z - d) + 0.016 * d * vec3(sin(0.31 * t), sin(0.23 * t + 1.0), 1.2 * sin(0.17 * t + 2.0));
}

// The light a kick sends out from the sun, r from it on the picture: a wave, not a blink of all of it.
float beats(float r){
    float s = 0.0;
    for(int i = 0; i < 5; i++){ float a = u_strokes[i].x + within(); s += u_strokes[i].z * bell((r - 2.2 * a) / (0.12 + 0.26 * a)) * exp(-a / 0.60) * smoothstep(0.0, 0.05, a); }
    return s * (0.30 + 0.70 * u_big);
}

// ------------------------------------------------------------------------------------------------ the cloth
// Three rips run in from its free end, and what is between them flies by itself.
const vec2 RIP[3] = vec2[3](vec2(0.27, 2.45), vec2(0.55, 3.20), vec2(0.77, 2.85));       // how high, and from where on
int stripOf(float v){ return v < RIP[0].x ? 0 : v < RIP[1].x ? 1 : v < RIP[2].x ? 2 : 3; }
vec2 lean_(float s, float v, int strip){
    float t = u_clock - s / PACE, r = smoothstep(0.0, 1.0, s), own = float(strip) * 1.7 + 0.6, k = 0.0;
    float apart = smoothstep(2.4, W, s), blows = mix(0.62, 1.0, smoothstep(0.35, 0.95, WIND)) + 0.45 * max(WIND - 1.0, 0.0);
    float yaw = 0.40 * sin(4.1 * t + 0.8 * v) + (0.10 + 0.34 * n3(vec3(0.9 * t, 1.7 * v, 3.0))) * sin(8.3 * t - 1.5 * v + 2.0) + 0.10 * blows * sin(16.0 * t + 2.6 * v + 1.0);
    yaw = 0.03 + r * (blows * yaw + 0.30 * SLACK * sin(3.1 * s - 0.5 * u_clock + 1.6 * v)) + blows * apart * (0.55 * sin(7.0 * t + 2.1 * own) + 0.25 * sin(15.0 * t + 4.3 * own));
    for(int i = 0; i < 6; i++) k += u_strokes[i].z * bell((s - PACE * 1.3 * (u_strokes[i].x + within())) / 0.24);
    yaw += (0.13 + 0.28 * u_big) * k * r;
    float pitch = -0.05 - 0.05 * (1.0 - v) - 0.06 * s / W - 0.30 * SLACK * smoothstep(0.0, 3.5, s) + r * blows * (0.09 * sin(3.1 * t + 1.6 * v) + 0.06 * sin(7.7 * t - v));
    pitch += blows * apart * (0.16 * sin(5.0 * t + 3.1 * own) - 0.035 * (1.5 - float(strip)));
    return vec2(yaw, pitch);
}
vec3 flow(vec2 a){ return vec3(-cos(a.x) * cos(a.y), sin(a.y), -sin(a.x) * cos(a.y)); }
vec3 cloth(float s, float v, int strip){
    int n = int(clamp(ceil(s / 0.080), 1.0, 48.0));
    float d = s / float(n);
    vec3 P = hoist(v);
    for(int i = 0; i < n; i++) P += d * flow(lean_((float(i) + 0.5) * d, v, strip));
    return P;
}
float flyEnd(float v){ return W - 0.02 - 0.40 * n3(vec3(3.6 * v + 0.7, 4.0, 1.0)) - 0.14 * n3(vec3(13.0 * v, 5.0, 1.0)) - 0.06 * n3(vec3(45.0 * v, 6.0, 1.0)); }
float lowEdge(float s){ return 0.05 + 0.13 * n3(vec3(1.9 * s, 0.5, 7.0)) + 0.055 * n3(vec3(7.0 * s, 1.5, 7.0)) + 0.030 * n3(vec3(24.0 * s, 2.5, 7.0)); }
const vec3 HOLE[7] = vec3[7](vec3(2.66, 1.09, 0.045), vec3(3.04, 0.74, 0.070), vec3(1.98, 0.76, 0.034), vec3(3.74, 1.16, 0.055), vec3(3.36, 0.40, 0.040), vec3(3.30, 1.70, 0.030), vec3(2.30, 0.79, 0.020));     // where, and how large
// How far inside its torn outline a place is, metres.
float whole(float s, float v){
    float y = v * H, d, low = lowEdge(s);
    d = y - low;
    if(y < 0.85) for(int i = 0; i < 7; i++){                                // tears that run up from its lower edge
        float h = hash11(float(i) + 11.0), g = hash11(float(i) + 31.0), at = 0.42 + 0.47 * (float(i) + 0.6 * (h - 0.5)), deep = low + 0.08 + (at < 2.75 ? 0.10 : 0.46) * g * g;
        float x = s - at - 0.22 * (y - low) * (h - 0.5) - 0.035 * (n3(vec3(9.0 * y, float(i), 2.0)) - 0.5);
        d = min(d, max(abs(x) - (0.025 + 0.055 * h) * (1.0 - y / deep), (y - deep) * 0.6));
    }
    d = min(d, flyEnd(v) - s);
    for(int j = 0; j < 3; j++){                                             // and in from its free end
        float x = abs(y - RIP[j].x * H - 0.03 * (n3(vec3(5.0 * s, float(j), 12.0)) - 0.5) * smoothstep(RIP[j].y, RIP[j].y + 0.3, s));
        d = min(d, max(x - 0.055 * (s - RIP[j].y), RIP[j].y - s));
    }
    float top_ = H - 0.012 * n3(vec3(6.0 * s, 0.0, 3.0)) - 0.24 * smoothstep(2.75, 3.45, s + 0.30 * n3(vec3(5.0 * s, 0.0, 9.0)));
    d = min(d, top_ - y);
    float in_ = 0.015 + 0.03 * n3(vec3(9.0 * y, 8.0, 3.0)) + 0.02 * n3(vec3(31.0 * y, 8.0, 3.0));
    d = min(d, s - in_ * smoothstep(0.02, 0.15, min(y, H - y)));
    for(int i = 0; i < 7; i++){                                             // holes
        vec2 q = vec2(s, y) - HOLE[i].xy;
        if(dot(q, q) > 0.05) continue;
        q = rot(1.7 * float(i)) * q * vec2(0.72, 1.35);
        float z = HOLE[i].z, r = z * (0.30 + 0.95 * n3(vec3(q / z * 0.95 + 7.0 * float(i), 9.0)) + 0.40 * n3(vec3(q / z * 2.9 + 3.0 * float(i), 5.0)));
        d = min(d, 0.8 * (length(q) - r));
    }
    return d;
}

// The sky without its clouds.
vec3 clearly(vec2 p){
    float r = length(p - SUN), up = p.y - HZ, on = 1.08 * SUNNY * (1.0 + 0.30 * beats(r)) + 0.35 * u_impact;
    vec3 gold = sunlight(), warm = emberlight();
    vec3 c = mix(1.10 * C_LOW, 0.45 * C_LOW, smoothstep(0.0, 1.4, up)) * mix(0.18, 1.0, smoothstep(0.20, 1.15, r)) * mix(1.0, 0.45, DARK);
    c += gold * on * (0.66 * exp(-r / 0.26) + 0.10 * exp(-r / 0.8)) + mix(warm, gold, 0.45) * on * 0.24 * exp(-r / 0.62) + warm * (0.10 * SUNNY * exp(-up / 0.22) + 0.5 * DARK * DAY * exp(-max(up, -0.42) / 0.22));
    return c + gold * on * (30.0 * smoothstep(0.050, 0.044, r) + 2.0 * exp(-r / 0.06));
}

#ifdef WF_RIBBON
// So far inside its outline nothing is seen behind the cloth but what comes through the weave. The sky is not drawn there.
bool solid(float inside, float px){ return inside > max(0.010, 0.6 * px); }
const int ROWS = 128, PARTS = 4, THREADS = 136;
#ifdef WF_VERTEX
flat out int v_kind;
flat out vec4 v_how;
flat out vec3 v_eye;
out vec3 v_at, v_n, v_t, v_p;
void ribbon(int id, vec2 at, out vec2 p){
    view();
    v_kind = 0; v_how = vec4(0.0); v_eye = EYE; v_at = vec3(at, 0.0); v_n = v_t = v_p = vec3(0.0);
    p = vec2(9.0);
    if(id < PARTS * ROWS){                                                  // the cloth, in rows
        int part = id / ROWS, row = id - part * ROWS;
        float s = (float(part) + at.x) / float(PARTS) * W, v = (float(row) + 0.5 + 0.5 * at.y) / float(ROWS);
        int strip = stripOf((float(row) + 0.5) / float(ROWS));
        vec3 P = cloth(s, v, strip);
#ifndef WF_HIDE
        vec3 Q = cloth(s, v + 0.012, strip), T = flow(lean_(s, v, strip));
        v_n = normalize(cross(T, normalize(Q - P)));
        if(dot(v_n, P - EYE) > 0.0) v_n = -v_n;
        v_t = T; v_p = P;
#endif
        v_kind = 1; v_at = vec3(s, v, 0.0);
        p = onto(P);
    }
#ifndef WF_HIDE
    else if(id < PARTS * ROWS + THREADS){                                 // loose threads at the torn edges
        int k = id - PARTS * ROWS;
        vec3 h = hash23(vec2(float(k), 61.0)), g = hash23(vec2(float(k), 62.0));
        bool low = k % 4 == 0;
        float v0 = low ? 0.0 : 0.03 + 0.92 * h.x, s0 = low ? 0.3 + 2.9 * h.x : flyEnd(v0) - 0.02, len = 0.05 + 0.30 * g.x * g.x + 0.35 * pow(g.x, 12.0);
        if(low) v0 = lowEdge(s0) / H + 0.01;
        int strip = stripOf(v0), n = 9;
        vec3 P = cloth(s0, v0, strip), last = P;
        float x = at.x * len, d = x / float(n);
        for(int i = 0; i < n; i++){
            float y = (float(i) + 0.5) * d;
            vec2 a = lean_(s0 + y, v0, strip) + vec2(0.55, 0.38) * vec2(sin(9.0 * u_clock - 6.0 * y + 40.0 * g.y), sin(7.0 * u_clock - 7.0 * y + 40.0 * g.z)) * smoothstep(0.0, 0.30, y);
            a.y += low ? -0.9 * exp(-y / 0.25) : 0.45 * (h.z - 0.5) - 0.45 * SLACK * smoothstep(0.0, 0.4, y);
            last = P; P += d * flow(a);
        }
        vec2 a = onto(P), b = onto(P + 0.02 * flow(vec2(0.3, 0.0))), c = onto(last);
        vec2 dir = at.x > 0.0 && length(a - c) > 1e-5 ? normalize(a - c) : normalize(b - a);
        float w = max(0.0030 * FOC / (P.z - EYE.z), 1.1 / u_res.y) * mix(1.0, 0.45, at.x);
        v_kind = 3; v_p = P; v_how = vec4(h.y, g.x, 0.0, 0.0);
        p = a + vec2(-dir.y, dir.x) * at.y * w;
    } else if(id < PARTS * ROWS + THREADS + 30){                            // the light goes on through the holes
        int k = id - PARTS * ROWS - THREADS;
        vec3 h = hash23(vec2(float(k), 71.0));
        vec3 P; float r = 0.0;
        if(k < 7){ P = cloth(HOLE[k].x, HOLE[k].y / H, stripOf(HOLE[k].y / H)); r = 1.2 * HOLE[k].z; }
        else if(k < 19){ int j = (k - 7) / 4; float s = RIP[j].y + 0.10 + 0.27 * float((k - 7) % 4) + 0.1 * h.x; P = cloth(min(s, W - 0.2), RIP[j].x, j); r = 0.050 * (s - RIP[j].y) + 0.01; }
        else { float v = (float(k - 19) + h.x) / 11.0; P = cloth(flyEnd(v), v, stripOf(v)); r = 0.05 + 0.10 * h.y; }
        vec2 a = onto(P), way_ = a - SUN; float near = length(way_), w = r * FOC / (P.z - EYE.z);
        vec2 dir = way_ / max(near, 1e-3), side = vec2(-dir.y, dir.x);
        float y = 1.25 * at.x, spread = w * (1.0 + y / max(near, 0.10));
        v_kind = 4; v_how = vec4(h, near); v_at = vec3(y, at.y, spread);
        p = a + dir * y + side * at.y * spread;
    }
#endif
    p.x = -p.x;
}
#else
flat in int v_kind;
flat in vec4 v_how;
flat in vec3 v_eye;
in vec3 v_at, v_n, v_t, v_p;
#ifdef WF_HIDE
bool hides(){
    vec2 q = vec2(v_at.x, v_at.y * H);
    float px = max(length(dFdx(q)), length(dFdy(q)));
    return v_kind == 1 && solid(whole(v_at.x, v_at.y), px);
}
#endif
float wrinkle(vec2 q){                                                      // folds that pull from where it is tied, and small ones that the wind makes
    float a = 0.0;
    vec2 u = q - vec2(0.0, H), l = q;
    float au = atan(-u.y, max(q.x, 1e-3)), al = atan(l.y, max(q.x, 1e-3));
    a += 0.030 * sin(17.0 * au + 3.0 * n3(vec3(3.0 * au, 0.8 * q.x, 1.0))) * exp(-length(u) / 0.75) * smoothstep(0.02, 0.35, length(u));
    a += 0.030 * sin(15.0 * al + 3.0 * n3(vec3(3.0 * al, 0.8 * q.x, 4.0))) * exp(-length(l) / 0.75) * smoothstep(0.02, 0.35, length(l));
    float t = u_clock * PACE;
    a += 0.050 * (n3(vec3(3.2 * (q.x - t) + 1.3 * q.y, 1.1 * q.y, 5.0)) - 0.5) + 0.022 * (n3(vec3(8.5 * (q.x - t) - 2.0 * q.y, 2.6 * q.y, 9.0)) - 0.5);
    return a;
}

// ------------------------------------------------------------------------------------------------ painted capitals
// Each is a few strokes of a broad brush: thick down, thin across. p: 0 at its left foot, 1 as high as it is.
float nib(vec2 d){ d = normalize(d); return 0.034 + 0.052 * abs(d.y * 0.866 - d.x * 0.5); }
float line1(vec2 p, vec2 a, vec2 b){ return sdSeg(p, a, b) - nib(b - a); }
float bowl(vec2 p, vec2 c, vec2 r, float mid, float half_){                 // a piece of an ellipse
    vec2 q = p - c, u = q / r; float a = atan(u.y, u.x) - mid; a = abs(mod(a + PI, TAU) - PI);
    if(a > half_){ vec2 e = c + r * dirOf(mid + half_), f = c + r * dirOf(mid - half_); float g = length(p - e), h = length(p - f); return min(g, h) - 0.045; }
    float k = length(u), m = length(q / (r * r));
    return abs(k * (k - 1.0) / max(m, 1e-3)) - nib(vec2(-u.y * r.x, u.x * r.y) + vec2(1e-4, 0.0));
}
float capital(int c, vec2 p){
    if(c == 0) return line1(p, vec2(.08, 0.), vec2(.08, 1.));                                                                                                                              // I
    if(c == 1) return min(line1(p, vec2(.06, 0.), vec2(.06, 1.)), min(line1(p, vec2(.06, 1.), vec2(.56, 0.)), line1(p, vec2(.56, 0.), vec2(.56, 1.))));                                    // N
    if(c == 2) return min(min(line1(p, vec2(.04, 0.), vec2(.12, 1.)), line1(p, vec2(.12, 1.), vec2(.40, .20))), min(line1(p, vec2(.40, .20), vec2(.68, 1.)), line1(p, vec2(.68, 1.), vec2(.76, 0.))));      // M
    if(c == 3) return min(min(line1(p, vec2(.07, 0.), vec2(.07, 1.)), line1(p, vec2(.07, .98), vec2(.48, 1.))), min(line1(p, vec2(.07, .53), vec2(.41, .55)), line1(p, vec2(.07, .01), vec2(.50, .03))));    // E
    if(c == 4) return bowl(p, vec2(.38, .5), vec2(.32, .51), 0., 4.);                                                                                                                      // O
    if(c == 5) return min(line1(p, vec2(.07, 0.), vec2(.07, 1.)), min(bowl(p, vec2(.09, .75), vec2(.40, .25), 0., 1.62), line1(p, vec2(.22, .50), vec2(.56, 0.))));                        // R
    if(c == 6) return min(line1(p, vec2(.31, .48), vec2(.31, 0.)), min(line1(p, vec2(.04, 1.), vec2(.31, .48)), line1(p, vec2(.58, 1.), vec2(.31, .48))));                                 // Y
    if(c == 7) return min(line1(p, vec2(.07, 0.), vec2(.07, 1.)), min(line1(p, vec2(.07, .98), vec2(.47, 1.)), line1(p, vec2(.07, .53), vec2(.39, .55))));                                 // F
    if(c == 8) return min(min(line1(p, vec2(.07, 1.), vec2(.07, .35)), line1(p, vec2(.59, 1.), vec2(.59, .30))), bowl(p, vec2(.33, .34), vec2(.26, .35), -PI * .5, 1.57));                  // U
    if(c == 9) return min(bowl(p, vec2(.38, .5), vec2(.32, .51), PI, 2.35), min(line1(p, vec2(.66, .40), vec2(.66, .12)), line1(p, vec2(.44, .42), vec2(.68, .42))));                      // G
    if(c == 10) return min(line1(p, vec2(.07, 0.), vec2(.07, 1.)), bowl(p, vec2(.09, .5), vec2(.52, .50), 0., 1.62));                                                                      // D
    if(c == 11) return min(line1(p, vec2(.07, 0.), vec2(.07, 1.)), line1(p, vec2(.07, .01), vec2(.45, .03)));                                                                              // L
    if(c == 12) return min(line1(p, vec2(.03, 0.), vec2(.33, 1.)), min(line1(p, vec2(.33, 1.), vec2(.65, 0.)), line1(p, vec2(.15, .33), vec2(.53, .33))));                                 // A
    if(c == 13) return min(line1(p, vec2(.07, 0.), vec2(.07, 1.)), bowl(p, vec2(.09, .73), vec2(.42, .27), 0., 1.62));                                                                     // P
    if(c == 14) return bowl(p, vec2(.38, .5), vec2(.32, .51), PI, 2.25);                                                                                                                   // C
    if(c == 15) return min(min(line1(p, vec2(.04, 1.), vec2(.25, 0.)), line1(p, vec2(.25, 0.), vec2(.48, .85))), min(line1(p, vec2(.48, .85), vec2(.71, 0.)), line1(p, vec2(.71, 0.), vec2(.92, 1.))));      // W
    if(c == 16) return min(line1(p, vec2(.04, 1.), vec2(.33, 0.)), line1(p, vec2(.33, 0.), vec2(.62, 1.)));                                                                                // V
    if(c == 17) return min(min(bowl(p, vec2(.28, .755), vec2(.20, .245), 2.45, 1.85), bowl(p, vec2(.27, .255), vec2(.22, .255), -.70, 1.90)), line1(p, vec2(.13, .60), vec2(.43, .41)));     // S
    if(c == 18) return min(min(line1(p, vec2(.07, 0.), vec2(.07, 1.)), line1(p, vec2(.59, 0.), vec2(.59, 1.))), line1(p, vec2(.07, .52), vec2(.59, .53)));                                // H
    return line1(p, vec2(.10, .06), vec2(.02, -.15));                                                                                                                                      // ,
}

// How hot the paint of a sign on line l is, `left` letters after it was begun: 1 as it is painted, 0 dry and dark.
float WAVE = 0.0;                                                          // the ring of a kick, here
float heat(int i, int l, float left){
    float x = AT_[i], h = exp(-max(left - 0.9, 0.0) / 0.9), k = painted(), own = hash11(float(i) + 5.0);
    h = max(h, FIRE * smoothstep(0.0, 0.07, u_drop_age - catches(x)) * (0.75 + 0.35 * own));                             // a drop: the sun sets them on fire
    float since = (k - LINE[l + 1]) * each(), e = (k - LETTERS) * each();
    if(since > 0.0) h = max(h, 0.72 * bell((x + 2.0 - 7.5 * since) / 2.0));                                                // its line is done
    if(e > 0.0){ float at = 8.5 * e - 2.0 - 1.4 * float(l) - x; h = max(h, max(bell(at / 2.4), 0.46 * smoothstep(0.0, 3.0, at) * smoothstep(4.2, 6.6, u_dur - u_time))); }      // all of it is, and it goes out for the credit
    float sounds = smoothstep(0.22, 0.92, specSoft(0.09 + 0.72 * x / 17.3, 0.035 * float(l), 3.0));
    float low = mix(0.23 * sq(sounds), 0.16 + 0.32 * sounds + 0.20 * BEAT, DARK) + 0.22 * u_build * DARK + 0.62 * smoothstep(0.08, 0.80, WAVE) * (1.0 - DARK);
    return h + low * (1.0 - h);
}
vec3 glowing(float h, float body){                                          // what it shines with: hottest where it lies thick, and red at its edges
    float g = h * (0.80 + 0.30 * body);
    vec3 red = dye(C_MID) * vec3(0.95, 0.30, 0.20), gold = mix(sunlight(), emberlight(), 0.35);
    return mix(mix(red * 1.1, emberlight() * 1.35, smoothstep(mix(0.58, 0.40, DARK), mix(0.80, 0.72, DARK), g)), gold * 1.7, smoothstep(0.66, 1.0, g)) * smoothstep(0.02, 0.50, h) * (0.62 + 0.45 * body);
}
float glowRound(vec2 q){                                                    // the light on the cloth round letters that are hot, those of the lines above and below too
    vec2 u = (q - vec2(LEFT, H - FOOT + 0.5 * HIGH)) / HIGH;
    float sum = 0.0, k = painted(); int l = int(clamp(floor(0.5 - u.y * HIGH / PITCH), 0.0, 4.0));
    for(int j = max(l - 1, 0); j <= min(l + 1, 4); j++) for(int i = FROM_[j]; i < FROM_[j + 1]; i++){
        float x = u.x - AT_[i] - MID[SIGN[i]], left = k - NTH[i];
        if(abs(x) > 2.6 || left <= 0.0 || SIGN[i] == 19) continue;
        float far = length(max(abs(vec2(x, u.y + float(j) * PITCH / HIGH)) - vec2(MID[SIGN[i]], 0.5) + 0.12, 0.0));
        sum += sq(heat(i, j, left) * smoothstep(0.0, 0.5, left) * exp(-far / 0.42));
    }
    return sqrt(sum);
}
vec4 writing(vec2 q, float bump){                                           // x how much ink there is, y how hot it is, z how thick it lies, w how much the cloth beside it is burnt
    float row = (H - 0.275 - q.y) / PITCH;
    int l = int(floor(row));
    if(l < 0 || l > 4 || q.x < LEFT - 0.1) return vec4(0.0);
    vec2 u = vec2((q.x - LEFT) / HIGH, (1.0 - fract(row)) * PITCH / HIGH - (PITCH / HIGH - 1.0) * 0.72);
    float hot = 0.0, burnt = 0.0, k = painted(), px = max(length(dFdx(q)), length(dFdy(q))) / HIGH, ink = 0.0, body = 0.0;
    u += 0.030 * (vec2(n3(vec3(4.0 * u, 1.0 + float(l))), n3(vec3(4.0 * u, 9.0 + float(l)))) - 0.5);
    for(int i = FROM_[l]; i < FROM_[l + 1]; i++){
        float x = u.x - AT_[i];
        if(x < -0.3 || x > 1.2) continue;
        vec3 h = hash23(vec2(float(i), 47.0));
        float left = k - NTH[i];                                            // letters since it was begun
        if(left <= 0.0) continue;
        vec2 g = vec2(x, u.y - 0.05 * (h.x - 0.5)); g = rot(0.07 * (h.y - 0.5)) * g / (0.97 + 0.07 * h.z);
        float e = capital(SIGN[i], g), done = smoothstep(-0.12, 0.12, 1.3 * left / PAINTS - 0.15 - 0.55 * (g.x + 1.0 - g.y));      // the brush comes down and across
        // a dry brush leaves gaps, more of them at the end of a stroke, and the threads lie higher than what is between them
        float brush = n3(vec3(30.0 * g.x + 6.0 * g.y, 5.0 * g.y, float(i))), wet = smoothstep(0.10, 0.45, brush + 0.55 * h.x + 0.20 + 0.25 * bump);
        e += 0.020 * (n3(vec3(9.0 * g, float(i))) - 0.5) + 0.010 * (n3(vec3(26.0 * g, float(i))) - 0.5) - 0.012 * bump;
        float in_ = smoothstep(px, -px, e) * done * mix(0.70, 1.0, wet), warm = heat(i, l, left);
        if(in_ > ink) body = smoothstep(0.005, -0.045, e) * (0.60 + 0.55 * n3(vec3(24.0 * g.x - 7.0 * g.y, 2.5 * g.y + 1.5 * g.x, float(i) + 0.5)));
        ink = max(ink, in_); hot = max(hot, in_ * warm); burnt = max(burnt, done * smoothstep(0.10, 0.75, warm) * smoothstep(0.17, 0.0, e));
    }
    return vec4(ink, hot, body, burnt);
}

// A plain weave, each thread over one and under the next. xy: which way its surface leans, z: how high it is, w: the hole between four threads
vec4 weave(vec2 y){
    vec2 i = floor(y), f = y - i - 0.5;
    float up = 2.0 * mod(i.x + i.y, 2.0) - 1.0;                             // 1: the one that goes up lies over the one that goes along
    vec2 wide = 0.34 + 0.15 * vec2(n3(vec3(i.x * 7.3, 0.10 * y.y, 1.0)), n3(vec3(i.y * 5.1, 0.10 * y.x, 4.0))), x = f / wide;
    vec2 high = vec2(-9.0);
    if(abs(x.x) < 1.0) high.x = 0.45 * up * cos(PI * f.y) + sqrt(1.0 - x.x * x.x);
    if(abs(x.y) < 1.0) high.y = -0.45 * up * cos(PI * f.x) + sqrt(1.0 - x.y * x.y);
    if(max(high.x, high.y) < -5.0) return vec4(0.0, 0.0, -0.6, 1.0);
    vec2 n = high.x > high.y ? vec2(x.x, 0.55 * up * sin(PI * f.y)) : vec2(-0.55 * up * sin(PI * f.x), x.y);
    float strand = high.x > high.y ? n3(vec3(40.0 * x.x + 9.0 * y.y, 3.0 * y.y, i.x)) : n3(vec3(40.0 * x.y + 9.0 * y.x, 3.0 * y.x, i.y + 50.0));      // it is spun
    return vec4(n + 0.5 * (strand - 0.5), 0.7 * max(high.x, high.y) + 0.35 * (strand - 0.5), 0.0);
}

void ribbon(out vec3 light, out vec3 through){
    light = vec3(0.0); through = vec3(1.0);
    if(v_kind == 0) return;
    air(); EYE = v_eye;
    if(v_kind == 3){
        float r = length(onto(v_p) - SUN);
        light = (mix(sunlight(), emberlight(), 0.45) * SUNNY * (0.20 + 0.85 * exp(-r / 0.38)) + 0.12 * emberlight() * DAY + 0.14 * C_LOW) * mix(0.55, 1.0, v_how.x); through = vec3(0.45);
        return;
    }
    if(v_kind == 4){
        float y = v_at.x, b = v_at.y, pane = sq(max(1.0 - b * b, 0.0)) * (0.55 + 0.9 * n3(vec3(3.0 * b + 30.0 * v_how.x, 0.8 * y - 0.2 * u_time, 0.3 * u_time)));
        light = sunlight() * SUNNY * pane * exp(-y / 0.42) * smoothstep(0.0, 0.05, y) * smoothstep(1.25, 0.8, y) * exp(-v_how.w / 0.75) * (0.27 + 0.30 * beats(v_how.w + y)) / (1.0 + 2.0 * v_at.z);
        return;
    }
    vec2 q = vec2(v_at.x, v_at.y * H);
    float px = max(length(dFdx(q)), length(dFdy(q)));
    // frayed: past the edge single threads stand out, along it and across it
    float d = whole(v_at.x, v_at.y);
    float across_ = 0.045 * pow(hash11(floor(q.y * 170.0) + 3.0), 3.0), up = 0.040 * pow(hash11(floor(q.x * 170.0) + 9.0), 3.0);
    float here = smoothstep(-0.5, 0.5, (d + max(across_ * step(0.25, fract(q.y * 170.0)), up * step(0.25, fract(q.x * 170.0)))) / max(px, 0.002));
    if(here <= 0.002) return;
    vec3 T = normalize(v_t), N = normalize(v_n), B = normalize(cross(N, T));
    if(B.y < 0.0) B = -B;
    float e = 0.012, w0 = wrinkle(q);
    vec2 g = vec2(wrinkle(q + vec2(e, 0.0)) - w0, wrinkle(q + vec2(0.0, e)) - w0) / e;
    vec3 n = normalize(N - 1.15 * (g.x * T + g.y * B));
    vec3 L = sunWay();
    // the weave: from afar a grid, near by its threads
    vec2 y = q * 92.0, c = abs(fract(y) - 0.5);
    float cell = max(length(dFdx(y)), length(dFdy(y))), fine = smoothstep(0.95, 0.35, cell), near = smoothstep(0.17, 0.09, cell);
    vec4 knit = vec4(0.0);
    if(near > 0.0) knit = weave(y) * vec4(near);
    float yarn = 0.55 * n3(vec3(floor(y.y) * 7.3, 2.4 * q.x, 1.0)) + 0.55 * n3(vec3(floor(y.x) * 5.1, 2.4 * q.y, 4.0));
    float net = mix(1.0 - 0.336 * fine * (smoothstep(0.25, 0.5, c.x) + smoothstep(0.25, 0.5, c.y)), 0.62 + 0.42 * knit.z, near);
    float gap = mix(smoothstep(0.30, 0.5, c.x) * smoothstep(0.30, 0.5, c.y) * fine, knit.w, near);
    float worn = f3(vec3(1.7 * q, 2.0)), stain = f3(vec3(3.6 * q + 5.0, 6.0));
    vec3 linen = mix(vec3(1.0), dye(C_HI), 0.30) * mix(vec3(1.0), dye(mix(C_MID, C_HI, 0.3)), 0.50 * smoothstep(0.42, 0.75, stain));
    linen *= 0.62 + 0.55 * yarn;
    // the coat's own hem runs along the upper edge
    float hy = (H - q.y) / 0.21, hem = smoothstep(1.02, 0.98, hy);
    if(hem > 0.0){
        float k = abs(fract(q.x / 0.21) - 0.5) * 2.0, st = floor((1.0 - abs(2.0 * hy - 1.0)) * 5.0) / 5.0;
        float motif = step(k, st) * step(0.12, hy) * step(hy, 0.88), line_ = step(abs(hy - 0.06), 0.035) + step(abs(hy - 0.94), 0.035);
        vec3 band = mix(0.30 * dye(mix(C_LOW, C_MID, 0.5)), 1.0 * dye(C_HI), sat(motif + line_));
        linen = mix(linen, band * (0.7 + 0.5 * yarn), 0.85 * hem);
    }
    float sx = q.x - 3.02 - 0.03 * sin(2.0 * q.y), stitch = smoothstep(0.012, 0.006, abs(sx - 0.030 * (fract(q.y * 13.0) - 0.5) * 2.0)) * step(0.18, fract(q.y * 13.0)) * step(fract(q.y * 13.0), 0.82) * step(abs(sx), 0.034);
    linen *= 1.0 - 0.38 * bell(sx / 0.008); linen = mix(linen, 0.42 * dye(mix(C_LOW, C_MID, 0.55)), 0.80 * stitch);
    float r = length(onto(v_p) - SUN);
    WAVE = beats(r);
    vec4 ink = writing(q, knit.z) * (1.0 - hem);
    linen *= mix(vec3(1.0), 0.16 * dye(mix(C_LOW, C_MID, 0.55)), max(ink.x, 0.80 * ink.w * (1.0 - DARK)));
    // the light that comes through it from behind, the more the straighter it stands to the sun, and most where the sun itself is behind it
    float back = max(-dot(n, L), 0.0), glow_ = bell(r / 0.085) * 3.2 + bell(r / (0.22 + 0.09 * BEAT * u_big)) * (2.2 + 1.2 * BEAT * u_big) + exp(-r / 0.60) * 1.6 + 0.62;
    float thin = 0.55 + 0.9 * worn;
    vec3 lamp = sunlight() * glow_ * (1.06 + 0.80 * WAVE + 0.10 * BEAT * u_big) * SUNNY;
    vec3 deep = mix(vec3(1.0), emberlight(), mix(0.62, 0.18, exp(-r / 0.45)));
    light = linen * (lamp * deep * pow(back, 1.7) + emberlight() * SUNNY * (0.045 + 0.055 * bell(r / 0.5))) * thin * net * 0.78;
    // where it folds over in the wind we see the side that the sun shines on, and what stands along its rays has the light of the sky round it.
    // Nothing is between the sun and the torn end. In a crease farther in the light has come through the cloth beyond it: it is no brighter than that
    float faces = dot(n, L), loose = smoothstep(2.7, 3.5, q.x);
    light += linen * net * SUNNY * (sunlight() * mix(0.34 * deep, vec3(1.7), loose) * max(faces, 0.0) + mix(emberlight(), sunlight(), 0.6) * mix(0.12, 0.42, loose) * smoothstep(0.34, 0.0, abs(faces)));
    // what falls on this side of it: the sky, and by night the moon behind us
    float wakes = smoothstep(0.0, 7.0, u_time);
    light += linen * net * (C_LOW * (0.10 + 0.16 * max(n.y, 0.0)) * mix(1.0, wakes, DARK) + 0.05 * emberlight() * SUNNY * max(dot(n, normalize(vec3(-0.3, -0.8, -0.5))), 0.0));
    light += linen * net * DARK * wakes * (mix(mix(C_LOW, dye(C_LOW), 0.10), vec3(luma(dye(C_LOW))) * 0.10, 0.35) * 0.62 * pow(max(dot(n, normalize(vec3(0.55, 0.55, -0.62))), 0.0), 1.5)
                                         + (0.35 * C_LOW + emberlight() * DAY * 0.30) * (0.25 + bell(r / 0.55)) * pow(back, 1.5) * thin);
    light *= 1.0 - 0.45 * smoothstep(0.0, 0.05, -w0 + 0.004);
    through = vec3(0.012 + 0.22 * gap) * (0.6 + 0.8 * worn);
    through *= 1.0 - 0.85 * ink.x;
    if(solid(d, px)) light += through * clearly(onto(v_p)) * mix(0.80, 0.35, DARK);
    // the light of the letters that still burn, on the cloth round them
    float k = painted(), first = floor(k);
    vec3 m = normalize(vec3(-1.15 * g + 0.75 * knit.xy, 1.0)), fires = vec3(0.0);
    for(int j = 0; j < 3; j++){
        float at = first - float(j), left = k - at;
        if(at < 0.0 || at >= LETTERS) continue;
        vec2 to = letterAt(at) - q; float far = dot(to, to), h = exp(-max(left - 0.9, 0.0) / 0.9) * smoothstep(0.0, 0.35, left);
        fires += mix(emberlight(), sunlight(), 0.5 * h) * sq(h) * (0.80 + 0.35 * n3(vec3(6.0 * u_time, at, 3.0))) / (1.0 + far / 0.0060) * (0.25 + max(dot(m, normalize(vec3(to, 0.075))), 0.0));
    }
    light += linen * mix(1.0, net, 0.7) * fires * mix(0.45, 1.05, DARK);
    light += glowing(ink.y, ink.z) * (0.82 + 0.34 * BEAT) * mix(1.0, 0.80 + 0.30 * knit.z, near) * mix(0.10 + 1.05 * smoothstep(0.0, 0.55, ink.z), 1.0, DARK);
    light += linen * mix(1.0, net, 0.7) * mix(emberlight(), dye(C_MID) * vec3(1.0, 0.35, 0.22), 0.6) * glowRound(q) * (1.0 - ink.x) * mix(0.16, 0.34, DARK);
    // a torn edge is thin: it takes the light
    light += linen * (lamp + 0.4 * C_LOW * DARK * wakes) * 0.30 * exp(-max(d, 0.0) / 0.010);
    light *= here; through = mix(vec3(1.0), through, here);
}
#endif
#endif

#ifdef WF_VERTEX
const int BRUSH = 600, BURST = 1100, KNOCKED = 600;                         // sparks: from the brush, from the words on a drop, from them on a kick
vec3 blown(vec3 P, vec3 v, float a, vec3 h){                                // where one that set out from P with v is after a seconds
    float still = (1.0 - exp(-2.6 * a)) / 2.6;
    P += v * still + vec3(-1.3 * WIND, 0.16, 0.0) * (a - still) - vec3(0.0, 0.10 * h.x * a * a, 0.0);
    return P + 0.09 * a * vec3(sin(5.0 * a + 20.0 * h.x), sin(6.0 * a + 20.0 * h.y), sin(4.0 * a + 20.0 * h.z));
}
void glows(vec3 P, float size, float a, float life, float bright, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    float z = P.z - EYE.z; if(z < 0.12) return;
    p = onto(P); p.x = -p.x; radius = size * FOC / z;
    float x = a / life;
    light = mix(mix(sunlight(), emberlight(), smoothstep(0.0, 0.4, x)), dye(C_MID) * vec3(0.95, 0.35, 0.22), smoothstep(0.35, 0.9, x)) * bright * exp(-2.2 * x) * smoothstep(1.0, 0.7, x) * smoothstep(0.15, 0.4, z);
}
void particle(int id, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    view();
    vec3 h = hash23(vec2(float(id), 81.0));
    if(id < BRUSH){                                                         // from under the brush
        float life = 0.45 + 1.7 * h.x * h.x, turn = u_time / life + h.y, a = fract(turn) * life, then = painted() - a / each();
        if(then < 0.0 || then >= LETTERS) return;
        float n = floor(then), x = (then - n) / PAINTS; if(x > 1.0) return;
        vec3 w = hash23(vec2(float(id) + 7.0 * floor(turn), 93.0));
        int i = signOf(n); float f = (1.3 * x - 0.15) / 0.55, wide = 2.0 * MID[SIGN[i]], gx = mix(min(max(f - 1.0, 0.0), wide), min(max(f, 0.0), wide), w.x);
        vec2 q = vec2(LEFT + HIGH * (AT_[i] + gx), H - FOOT - PITCH * float(lineOf(n)) + HIGH * clamp(1.0 - f + gx, 0.0, 1.0));
        vec3 v = vec3(-0.35, 0.35, -0.55) * (0.2 + 1.1 * w.z) + 0.5 * (hash33(vec3(float(id), floor(turn), 5.0)) - 0.5);
        glows(blown(cloth(q.x, q.y / H, stripOf(q.y / H)), v, a, h), 0.0011 + 0.0034 * h.z * h.z * h.z, a, life, 3.0, p, radius, light);
        return;
    }
    id -= BRUSH;
    if(id < BURST + KNOCKED){                                               // from the words
        bool drop = id < BURST;
        int i = id % 6; vec4 beat = u_strokes[i];
        vec3 w = drop ? hash23(vec2(float(id), 83.0)) : hash23(vec2(float(id / 6), floor(7.3 * (u_time - within() - beat.x) + 0.137)));
        float n = floor(w.x * LETTERS), a = drop ? u_drop_age - catches(AT_[signOf(n)]) - 0.05 * h.y : beat.x + within(), life = drop ? 0.7 + 3.4 * h.x * h.x : 0.35 + 0.9 * h.x * h.x;
        if(a < 0.0 || a > life || n > painted() - a / each() - 0.6) return;
        vec2 q = letterAt(n) + HIGH * (vec2(w.y, w.z) - 0.5) * vec2(0.6, 1.0);
        vec3 g = hash23(vec2(400.0 * w.y, 400.0 * w.z)), v = (drop ? 1.0 : 0.6) * (vec3(-0.9, 0.5, -1.5) * (0.15 + g.z * g.z) + 1.2 * (vec3(g.x, g.y, 0.5) - 0.5));
        float bright = drop ? 3.4 * FIRE * exp(u_drop_age / 2.2) : 2.6 * beat.z * max(u_big, 0.4 * DARK);
        glows(blown(mix(cloth(q.x, q.y / H, stripOf(q.y / H)), rest(q), 1.0 - exp(-a / 0.3)), v, a, h), 0.0014 + 0.0050 * g.y * g.y * g.y, a, life, bright, p, radius, light);
        return;
    }
    float k = float(id - BURST - KNOCKED);                                  // dust in the light
    vec3 g = hash23(vec2(k, 92.0)); h = hash23(vec2(k, 91.0));
    float z = 1.4 + 9.0 * h.z * h.z, pace = 0.35 + 0.5 * g.x;
    vec2 b = vec2(1.9, 1.05) * z / FOC, q = vec2(fract(h.x - pace * u_clock / (2.0 * b.x)), fract(h.y + 0.05 * pace * u_time)) * 2.0 - 1.0;
    p = q * vec2(1.9, 1.05) + 0.03 * vec2(sin(1.3 * u_time + 30.0 * g.y), sin(1.7 * u_time + 30.0 * g.z)) / z;
    float r = length(p - SUN * vec2(-1.0, 1.0));
    radius = (0.0016 + 0.0030 * g.y * g.y) * 2.6 / z;
    light = sunlight() * (0.05 + 1.1 * exp(-r / 0.30)) * (0.5 + 0.5 * sin(3.0 * u_time + 40.0 * g.z)) * (0.9 + 0.8 * beats(r)) * 0.8 * SUNNY;
}
#elif !defined(WF_RIBBON)
// ------------------------------------------------------------------------------------------------ the sky
float cover_(vec2 p, int fine, bool bent, out float broad){                  // how much cloud there is, and of its first three sizes only
    float tt = 0.012 * u_clock, r = length((p - SUN) * vec2(0.78, 1.0));
    // round heads of cloud: large ones first, then smaller ones on them
    vec3 a = vec3(p.x * 1.15 + tt, (p.y - HZ) * 1.50 + 0.12 * p.x * p.x, 3.0 + 0.3 * tt + 40.0 * (u_seed - 0.37));
    a.xy += 0.30 * (n32(a * 1.2 + 7.0) - 0.5);
    if(bent) a.xy += 0.10 * (n32(a * 4.3 + 3.0) - 0.5);
    float s = 0.52 * n3(a) + 0.28 * n3(TURN * a * 2.07 + 4.0), k = 0.19;
    a = TURN * a * 2.9 + vec3(5.1, 9.7, 2.3);
    broad = s;
    for(int i = 1; i < fine; i++){ s += k * abs(2.0 * n3(a) - 1.0); if(i < 3) broad = s; a = TURN * a * 2.03 + vec3(5.1, 9.7, 2.3); k *= 0.56; }
    // open round the sun, and closed before it by night
    float open_ = -0.47 + 0.20 * max(1.0 - OPEN, 0.0) - (0.05 + 0.57 * OPEN) * bell(r / (0.20 + 0.30 * OPEN)) + 0.16 * smoothstep(0.25, 1.3, r) + 0.10 * smoothstep(0.3, 1.5, p.y - HZ);
    broad += open_;
    return s + open_;
}
float thick(float c){ return smoothstep(0.0, 0.34, c); }
vec3 sky(vec2 p){
    vec2 q = p - SUN;
    float r = length(q), on = 1.08 * SUNNY * (1.0 + 0.30 * beats(r)) + 0.35 * u_impact, dawn = DARK * DAY;
    vec3 gold = sunlight(), warm = emberlight(), clear_ = clearly(p);
    clear_ += vec3(0.8) * DARK * smoothstep(0.075, 0.030, luma(clear_)) * stars(p + 0.7, 26.0);
    float broad, far, no, whole_ = cover_(p, 7, true, broad), d = thick(whole_), s = 0.0;
    // how much cloud the light has to pass on its way here
    vec2 to = -q / max(r, 1e-3);
    for(int i = 1; i <= 5; i++) s += thick(cover_(p + to * min(0.020 * float(i * i) + 0.02, r), 2, false, no));
    float lit = exp(-0.62 * s), near = exp(-r / 0.62);
    cover_(p + 0.10 * to, 3, true, far);
    float soft = 0.50 * (broad - far) + 0.60 * (whole_ - cover_(p + 0.036 * to, 7, true, no)) + 0.60 * (whole_ - cover_(p + 0.011 * to, 7, true, no));     // which way a head of cloud faces
    vec3 cloud = mix(0.46 * C_LOW, 0.70 * C_BG + 0.13 * C_LOW, smoothstep(0.1, 0.9, d)) * (0.65 + 1.5 * smoothstep(-0.02, 0.10, soft)) * mix(1.0, 0.60, DARK);
    cloud += gold * on * (1.7 * lit * lit * (0.10 + 0.90 * near) * (1.0 - 0.5 * d) * (0.45 + 0.75 * smoothstep(-0.05, 0.10, soft)) + 0.50 * near * smoothstep(0.0, 0.12, soft) * (0.25 + 0.75 * lit));
    cloud += mix(warm, gold, 0.25) * on * 0.34 * lit * (1.0 - near) * smoothstep(-0.02, 0.10, soft) + warm * 0.035 * SUNNY * exp(-r / 0.8);
    cloud += (0.9 * C_LOW + warm * dawn * 1.4) * DARK * smoothstep(0.0, 0.14, soft) * exp(-r / 1.1);
    vec3 c = mix(clear_, cloud, smoothstep(0.02, 0.60, d));
    // shafts of light
    if(SUNNY > 0.02){
        float beam = 0.0, j = ign(gl_FragCoord.xy);
        for(int i = 0; i < 7; i++) beam += 1.0 - thick(cover_(SUN + q * (float(i) + j) / 7.0 * 0.90, 2, false, no) + 0.09);
        beam = pow(beam / 7.0, 2.6);
        c += mix(gold, warm, 0.25) * on * beam * 0.40 * exp(-r / 0.80) * smoothstep(0.03, 0.30, r);
    }
    return c;
}

// ------------------------------------------------------------------------------------------------ the staff
float egg(vec3 p, vec3 c, vec3 r){ p -= c; float k = length(p / r); return k * (k - 1.0) / max(length(p / (r * r)), 1e-4); }
float staff(vec3 p){
    vec3 a = BUTT, b = TIP; float h = sat(dot(p - a, b - a) / dot(b - a, b - a));
    float r = 0.019 + 0.004 * sin(23.0 * h + 1.0) * n3(vec3(30.0 * h, 1.0, 1.0));
    float d = length(p - a - h * (b - a)) - r;
    for(int i = 0; i < 2; i++){                                             // where the cloth is tied to it
        vec3 k = TIP - normalize(TIP - BUTT) * (0.075 + (H - 0.02) * float(i));
        d = min(d, egg(p, k, vec3(0.036, 0.040, 0.036)) + 0.0035 * sin(330.0 * (p.y - 0.3 * p.x)));
    }
    return d * 0.9;
}
vec4 solids(vec2 p){                                                        // the staff's light, and how much of the pixel it covers
    vec3 D = way(p);
    if(sdSeg(p, onto(TIP), onto(BUTT)) > 0.02 + 0.055 * FOC / max(TIP.z - EYE.z, 0.1)) return vec4(0.0);
    float t = 0.55 * (TIP.z - EYE.z), d = 1.0, near = 9.0, at = t; bool hit = false;
    for(int i = 0; i < 90; i++){
        d = staff(EYE + t * D); float k = d / t;
        if(k < near){ near = k; at = t; }
        if(d < 0.0002 * t){ hit = true; break; }
        if(t > 5.0) break;
        t += d;
    }
    float px = 1.0 / (0.5 * u_res.y * FOC);
    if(!hit && near > 0.9 * px) return vec4(0.0);
    vec3 P = EYE + at * D; vec2 e = vec2(0.0015, 0.0);
    vec3 n = normalize(vec3(staff(P + e.xyy) - staff(P - e.xyy), staff(P + e.yxy) - staff(P - e.yxy), staff(P + e.yyx) - staff(P - e.yyx)));
    vec3 L = normalize(vec3(-0.85, -0.10, 0.55)), V = -D; float open_ = SUNNY;
    float grain = n3(vec3(90.0 * P.x, 7.0 * P.y, 90.0 * P.z)), knot = n3(vec3(30.0 * P.x, 3.0 * P.y, 30.0 * P.z)), wakes = mix(1.0, smoothstep(0.0, 7.0, u_time), DARK);
    vec3 base = 0.27 * mix(vec3(1.0), emberlight(), 0.80) * (0.20 + 1.15 * grain) * (0.55 + 0.8 * knot);
    vec3 c = base * sunlight() * 2.6 * max(dot(n, L), 0.0) * open_ + base * C_LOW * (0.7 + 0.5 * n.y) * 0.9 * wakes;
    c += mix(sunlight(), emberlight(), 0.3) * (0.35 + 0.7 * grain) * 0.9 * open_ * pow(1.0 - max(dot(n, V), 0.0), 2.6) * smoothstep(0.0, 0.5, dot(n, L));
    c += base * DARK * wakes * 1.6 * C_LOW * max(dot(n, normalize(vec3(0.55, 0.55, -0.62))), 0.0);
    // the letters' fire
    float k = painted(); vec3 to = rest(letterAt(clamp(floor(k), 0.0, LETTERS - 1.0))) - P;
    c += base * emberlight() * 1.6 * step(k, LETTERS) * DARK / (1.0 + dot(to, to) / 0.02) * max(dot(n, normalize(to)), 0.0);
    return vec4(c, hit ? 1.0 : smoothstep(0.9 * px, 0.1 * px, near));
}
vec4 scene(vec2 p, vec2 uv){
    p.x = -p.x;
    view();
    vec3 c = sky(p) * mix(0.62, 0.85, smoothstep(0.1, 0.9, length(p - SUN))) * mix(1.0, smoothstep(0.0, 7.0, u_time), DARK);
    vec4 s = solids(p);
    c = mix(c, s.rgb, s.a);
    return vec4(c, 0.0);
}
#endif
