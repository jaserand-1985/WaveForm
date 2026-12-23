/* meta
{"title": "Phoenix Rising", "family": "nature", "roles": ["pick"], "energy": 3, "mood": [0.74, 0.40],
 "demo_palette": "ember", "affinity": ["phoenix", "volcano", "lava"],
 "disc": [0.0, 0.46, 0.20], "cover": "world", "climax": true, "rings": ["none"], "particles": 2000000,
 "clock": [0.45, 0.0, 1.35], "hit_soft": 0.3, "ring_soft": 0.6, "soft_rise": 0.0,
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.6},
 "post": {"bloom": 0.66, "threshold": 0.72, "vignette": 0.42, "ca": 0.18, "grain": 0.45, "punch": 0.35, "punch_impact": 0.60, "flash": 0.10}}
*/
// Phoenix Rising. A volcano at night, and the cover is a vision in the smoke over its crater, as smoke and fire itself. On the
// song's climax a ball of fire that has grown over the crater bursts, and out of it rises the phoenix. Nothing stands before the
// bird: the owner did not like "the circle in the middle blocking the middle of the bird" (2026-12-22).
//
// What the song does here, first with the mountain:
//   the beginning  is a mountain asleep: ash falls slow as snow, and each deep beat is a breath of light that runs out under its
//                  stone. The lava comes down it as the song grows, and has gone all the way as the first drop lands. We come
//                  nearer all the while, the sky goes bruised and red, and there is a quiet storm in the smoke.
//   the notes      are the rivers: RIVERS of them all round, each one waiting for its own pitch, and a sound runs down
//                  from the crater at the pace the lava does. At the foot it goes on into the cracks of the plain.
//   the kicks      make the crater flare and throw a handful of sparks; u_strokes knows when each one was.
//   a build        lets the lava sink. The rivers run dry from the top and the ground cracks open.
//   a drop         is an eruption: a cloud that takes the sky, a fountain, bombs with trails, small lightning.
// then, before the climax (engine/src/climax.rs finds it: the last big drop), with the ball:
//   the kicks      feed it: each sends a wave of light in over the plain and up the rivers, which run uphill now, and the ball
//                  grows by a gulp. The land goes dark from its edges to the crater as its fire is drawn into the ball.
//   the notes      run along the threads of fire round it, and its flames stand as high as their pitch is loud.
//   the last half  second it draws together, as the music does.
// and from the climax on with the bird:
//   the kicks      beat its wings: a kick throws them down, and they are up again as the next one lands.
//   the notes      each flight feather is a pitch: a note runs out along its feather and leaves its end as flame.
//   loudness       is how far the wings are open.
//   after the drop it climbs into the night, away from the land and through the clouds, a push for every beat of its wings,
//                  after a star that burns larger the further it comes, and the land lights the clouds from under.
//   a climax that  the owner marks after the first has it come down over the crater again. Where the music stops it folds itself
//                  up into a ball of fire, and is born from it once more.
//   the end        it burns down to its heart, its ashes fall back into the crater, and the mountain stands as it did at first.
//                  Behind it the day comes.
//   the song's way is the moon: it goes over the picture once, from the left to the right, and as much of it is lit as has been of
//                  the song. Nothing covers it: cloud and smoke part before it, and the wings beat under it.
//   the seed       says which side of the mountain is ours, how the rivers wind, what sky it is and what bird.
//
// The mountain, its rivers, the plain and the smoke are Volcano's, the bird is Phoenix's (volcano.glsl and phoenix.glsl say how
// they are made); each of those stays as it is. New here: the ball, the way from the ball to the bird, and a view that moves
// (aim): it creeps nearer while the ball grows, is thrown back by the burst, and comes home for the end.
// One set of particles serves for both: what was fountain, threads and sparks before the climax is feathers after it.

uniform vec4 u_strokes[12];            // a beat for every kick, newest first: seconds since it began, how long it lasts, its weight (engine/src/wingbeat.rs)
uniform float u_drop_age;              // seconds since the last drop began, a soft one too. 99 before the first
// engine/src/climax.rs works these out:
uniform vec4 u_rise;                   // the climax: seconds since it, less than 0 before; how far the ball has grown, 0 .. 1, its pace; seconds since it began to
uniform vec4 u_again;                  // the bird: seconds since it last was born; how far the ball it is born from next has grown, its pace; seconds since that next time, less than 0
uniform vec2 u_next;                   // seconds since that ball began to grow, and since the bird began to fold itself up for it. Less than 0: not yet, or never
uniform vec3 u_soar;                   // its flight into the night: how high the view is, 0 over the mountain .. 1; how far it has climbed, its pace
uniform float u_woken;                 // how far the mountain has woken, 0 .. 1

const float FOC = 1.5, EYE = 0.55;     // the lens, and how high the eye is
const float TOP = 3.15, RIM = 0.52, FOOT = 4.9;
const float RIVERS = 22.0;
const float FLOW = 0.72;               // seconds a sound takes for one step down the mountain
const float BALL = 0.36;               // how large the ball is in the picture before it bursts
const float HEART = 0.215;             // the disc's radius in the bird's own measure. No disc shows, but it is where all of this is placed

float CAM, HZ;                         // how far the mountain's axis is, and where the horizon stands in the picture: aim() sets them

float sq(float x){ return x * x; }
float bell(float x){ return exp(-x * x); }
float ease(float x){ return smoothstep(0.0, 1.0, x); }
vec2 dirOf(float a){ return vec2(cos(a), sin(a)); }

// ------------------------------------------------------------------------------------------------ colour
vec3 dye(vec3 c){ return c / max(0.03, 0.80 * max(c.r, max(c.g, c.b)) + 0.50 * luma(c)); }
// 1 when the night's colour is across from the fire's, as slate blue is from orange: a fire that is dyed with it goes pink.
float across(){
    vec3 a = C_LOW - luma(C_LOW), b = C_MID - luma(C_MID);
    return smoothstep(0.1, -0.6, dot(a, b) / max(length(a) * length(b), 1e-5));
}
vec3 ink(float f){
    vec3 a = dye(C_MID), b = dye(mix(C_HI, C_MID, 0.32)), low = mix(dye(mix(C_LOW, C_MID, 0.45)), a * mix(a, vec3(1.0), 0.12), across());
    vec3 c = mix(mix(low, a, smoothstep(0.02, 0.36, f)), b, smoothstep(0.36, 0.80, f));
    return mix(c, dye(C_HOT), 0.35 * smoothstep(0.80, 1.0, f));
}
vec3 molten(){ return dye(mix(C_MID, C_HI, 0.45)); }        // what the crater is full of
vec3 moonlight(){ return dye(mix(pow(textureLod(u_art, vec2(0.5), 20.0).rgb, vec3(2.2)), mix(C_MID, 1.6 * C_LOW, across()), 1.0 - 0.6 * u_has_art) + 0.01); }
// Fire: h is its heat, 0 a last glow .. 1 white; w leans it from the first colour to the second.
vec3 flame(float h, float w){
    vec3 a = mix(dye(C_MID), dye(C_HI), w), hot = dye(C_HOT);
    vec3 deep = mix(dye(C_LOW), a * a, mix(0.6, 1.0, across()));
    vec3 c = mix(deep, a * mix(a, vec3(1.0), 0.35), smoothstep(0.0, 0.42, h));
    c = mix(c, mix(hot, a, 0.25), smoothstep(0.36, 0.82, h));
    return mix(c, vec3(1.0), 0.75 * smoothstep(0.78, 1.25, h));
}

// ------------------------------------------------------------------------------------------------ time
// What the engine says once a frame is the frame's, u_time the sub-frame's: how far this one is from its frame.
float within(){ return u_time - u_dt * round(u_time / u_dt); }
bool hatched(){ return u_rise.x >= 0.0; }                   // the climax has been
bool nearing(){ return hatched() && u_next.x >= 0.0; }      // and the bird is on its way back into the fire
float since(){ return hatched() ? max(u_again.x + within(), 0.0) : 0.0; }         // it last was born
float grown(){ return hatched() ? sat(u_again.y + u_again.z * within()) : sat(u_rise.y + u_rise.z * within()); }         // the ball to come
float giving(){ return ease((hatched() ? u_next.x : u_rise.w) / 2.5); }           // 1 once the mountain gives its fire to the ball
float gather(){ return smoothstep(-0.55, -0.03, (hatched() ? u_again.w : u_rise.x) + within()); }                        // the breath before it bursts
float folding(float ago){ return hatched() ? max(u_next.y + within() - ago, 0.0) : 0.0; }        // seconds since the bird began to fold itself up, `ago`
const float FOLDED = 1.4;                                   // and when nothing of it is left but the ball
float burnt(){ return smoothstep(u_dur - 7.5, u_dur - 1.6, u_time); }             // how far the bird has burnt down, 0 .. 1

// The view. climax.rs moves the disc with it, where the ball and the bird are: thrown and home are the same there.
float thrown(float a){ float x = sat(a / 2.4), y = max(1.0 - x * x / (x + 0.05) * 1.05, 0.0); return 1.0 - y * y * y; }
float home(){
    float from = max(u_dur - 10.0, u_time - since() + 2.0), lasts = u_dur - 1.0 - from;
    if(!hatched() || lasts <= 0.0) return 0.0;
    float x = sat((u_time - from) / lasts);
    return x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
}
void aim(){
    const vec2 REST = vec2(7.0, -0.53), NEAR = vec2(5.9, -0.60), FAR = vec2(11.0, -0.70);
    vec2 v = vec2(mix(8.8, REST.x, ease(u_woken)), 0.0);    // it comes nearer while the mountain wakes, and the crater stays where it is
    v.y = REST.y + FOC * (TOP - EYE + 0.05) * (1.0 / REST.x - 1.0 / v.x);
    v = mix(v, NEAR, ease(grown()));
    if(hatched()) v = mix(mix(mix(NEAR, FAR, thrown(since())), NEAR, ease(grown())), REST, home());
    CAM = v.x;
    HZ = v.y - 0.98 * u_soar.x;                             // up in the night the land is under the picture
    if(hatched()) HZ += 0.013 * exp(-5.0 * since()) * sin(50.0 * since());         // the ground is struck
}

float dropAge(){ return hatched() ? min(u_again.x, u_drop_age) : u_drop_age; }
float opening(){ return max(u_drop * (1.0 - 0.5 * sq(u_impact)), hatched() ? 0.8 * exp(-0.3 * u_again.x) * smoothstep(0.0, 0.5, u_again.x) : 0.0); }
float building(){ return sqrt(sat(u_build)) * (1.0 - giving()); }                 // u_build is the square of this, which runs evenly to the drop
float lately(int n){ return sat((u_clock_ago[n] / (float(n) * 2.0 / 15.0) - 0.45) / 0.90); }
// 1 when a drop comes so soon after another that the mountain never fell asleep.
float stillUp(float a){
    if(a > 2.2 || hatched() && u_again.x <= u_drop_age + 0.001) return 0.0;
    float n = a / (2.0 / 15.0), i = floor(n);
    int k = int(i);
    float from = mix(u_clock_ago[k], u_clock_ago[k + 1], n - i), to = mix(u_clock_ago[min(k + 15, 32)], u_clock_ago[min(k + 16, 32)], n - i);
    return smoothstep(0.70, 0.84, sat(((to - from) / 2.0 - 0.45) / 0.90));
}
// The number of a beat, which its sparks are drawn from: the same in every frame it lives in.
float number(float ago){ return floor((u_time - within() - ago) * 30.0 + 0.5); }
float turn(){ return TAU * u_seed + 0.022 * u_clock; }      // we walk slowly round it
float facing(){ return u_seed < 0.5 ? 1.0 : -1.0; }         // the side the bird looks to

vec3 churn(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).rgb * 2.0 - 1.0;
}

// ------------------------------------------------------------------------------------------------ the lava
float heard(float f, float down){                           // a pitch as it passes this far down the mountain
    float a = min(down * FLOW, 4.1), now = specSoft(f, a / 4.267, 1.2), was = specSoft(f, (a + 0.09) / 4.267, 1.2);
    return 0.40 * now * now * now + 1.6 * sat(now - was);
}
// How far down the mountain a river has come while it wakes. own: 0 .. 1, each one goes at its own pace.
float front(float own){ return u_woken < 1.0 ? mix(RIM - 0.30, 8.6, pow(u_woken, 1.1)) + 5.0 * (own - 0.5) * u_woken * (1.0 - u_woken) : 99.0; }
// A deep beat while it is still asleep is a breath of light, which runs out under the stone.
float breath(float r){
    float asleep = 1.0 - smoothstep(0.15, 0.85, u_woken), s = 0.0;
    if(hatched() || asleep <= 0.0) return 0.0;
    for(int i = 0; i < 6; i++){
        float t = u_strokes[i].x + within(), x = r - 0.3 - 2.6 * t;
        s += u_strokes[i].z * (x > 0.0 ? bell(x / 0.35) : exp(x / 1.3)) * exp(-0.75 * t) * smoothstep(0.0, 0.12, t);
    }
    return min(s, 1.3) * asleep;
}
// How full the rivers are this far from the axis. A build drains them from the top, the ball from their ends; a drop fills
// them again.
float full(float r, float own){
    float x = building(), a = dropAge(), level = smoothstep(0.0, 0.9, r - mix(-0.6, 5.2, smoothstep(0.02, 0.80, x)));
    level *= smoothstep(0.0, 0.45, front(own) - r);
    if(a < 4.0) level *= max(smoothstep(0.0, 0.35, RIM + 3.4 * a - r), stillUp(a));
    if(giving() > 0.0) level *= mix(1.0, smoothstep(0.0, 1.4, mix(6.6, -0.9, smoothstep(0.0, 0.80, grown())) - r), giving());
    return level;
}
float surge(float r){ float a = dropAge(); return a < 4.0 ? bell((r - RIM - 3.4 * a + 0.15) / 0.40) * (1.0 - stillUp(a)) : 0.0; }
// The cracks in the plain: open from the mountain's foot to ours in a build, and cool after the drop.
float cracked(float r){
    float x = building(), a = dropAge();
    float open_ = smoothstep(0.0, 1.2, mix(3.0, 9.0, smoothstep(0.15, 0.95, x)) - r) * smoothstep(0.1, 0.55, x);
    return max(open_ * (0.35 + 0.9 * x * x), exp(-0.55 * a) * (1.0 - 0.7 * stillUp(a)) * 1.25);
}
// While the ball grows every kick sends a wave of light in to it, over the plain and up the rivers.
float drawn(float r){
    if(giving() <= 0.0) return 0.0;
    float s = 0.0;
    for(int i = 0; i < 8; i++){
        float t = u_strokes[i].x + within(), at = 9.5 - 4.4 * t;
        s += (0.30 + 0.70 * u_strokes[i].z) * bell((r - at) / 0.50) * smoothstep(0.0, 0.2, t);
    }
    return s * giving() * (1.0 - gather());
}
// How far the lava has been drawn uphill.
float drawnBack(float w){ w = max(w, 0.0); return w < 2.5 ? w * w / 5.0 : w - 1.25; }
float uphill(){ return hatched() ? drawnBack(u_rise.w - u_rise.x) + drawnBack(u_next.x + within()) : drawnBack(u_rise.w + within()); }
float crater(){
    float x = building(), g = grown();
    float own = ((0.38 + 0.42 * u_energy) * mix(0.30, 1.0, smoothstep(0.0, 0.45, u_woken)) + 0.9 * opening() + 0.9 * u_kick * u_big) * (1.0 - 0.80 * smoothstep(0.05, 0.6, x)) + 0.9 * smoothstep(0.80, 1.0, x);
    return mix(own, (0.35 + 1.1 * g + 0.5 * u_kick * u_big) * (1.0 - 0.4 * gather()), giving()) * (hatched() ? 1.0 - 0.25 * home() : 1.0);
}

// ------------------------------------------------------------------------------------------------ the mountain
float cone(float r){
    float u = sat((r - RIM) / (FOOT - RIM));
    return r > RIM ? TOP * pow(1.0 - u, 1.75) : TOP - 1.1 * (1.0 - sq(r / RIM));
}
// Which river's valley a place is in, and where across it: -0.5 .. 0.5.
float valley(vec2 P, float r, out float i){
    vec2 d = P / max(r, 1e-3);
    // it winds, but never so much with the angle that a river would turn and run uphill
    float w = 1.1 * tnoise(vec3(d * 1.1, r * 0.75 + 7.0 * u_seed)) + (0.38 * tnoise(vec3(d * 2.0, r * 2.1 + 3.0)) + 0.10 * tnoise(vec3(d * 5.0, r * 5.0))) * smoothstep(0.5, 1.5, r);
    float a = atan(P.y, P.x) / TAU * RIVERS + w;
    i = mod(floor(a), RIVERS);
    return fract(a) - 0.5;
}
// How far from the lava, in steps, and how wide it is there. Lower down a river parts in two.
float river(float x, float i, float r, out float wide){
    float split = 0.23 * smoothstep(1.6 + 1.5 * hash11(i + 40.0), 3.6, r) * step(0.35, hash11(i + 50.0));
    wide = (0.017 + 0.012 * r) * (0.5 + 0.8 * hash11(i + 60.0));
    return abs(abs(x) - split) * TAU * r / RIVERS;
}
float height(vec2 P, bool close_){
    float r = length(P), i, x = valley(P, r, i), h = cone(r);
    float up = smoothstep(5.1, 2.9, r) * smoothstep(0.1, 0.9, r);
    h += up * (0.075 + 0.085 * r) * (pow(abs(2.0 * x), 1.3) - 0.45) * (0.45 + 1.1 * tnoise(vec3(P * 0.8, 5.0)));
    h += up * 0.26 * (tnoise(vec3(P * 1.9, 1.0)) - 0.5) + 0.22 * smoothstep(1.2, 0.3, r) * (tnoise(vec3(P * 2.9, 9.0 * u_seed)) - 0.6);
    if(close_){                                             // gullies that the rain has cut, and stones
        float g = tnoise(vec3(P * 5.0, 2.0)), k = tnoise(vec3(P * 11.0, 3.0));
        h += smoothstep(5.2, 3.2, r) * (0.075 * (abs(2.0 * g - 1.0) - 0.4) + 0.034 * (abs(2.0 * k - 1.0) - 0.4) + 0.018 * (tnoise(vec3(P * 27.0, 4.0)) - 0.5));
    }
    return h;
}
vec2 onGround(vec3 p){ return rot(turn()) * (p.xz - vec2(0.0, CAM)); }
float craterY(){ return HZ + FOC * (TOP - EYE + 0.05) / CAM; }

// ------------------------------------------------------------------------------------------------ the ball
// Its middle in the picture and its radius. It stands on the crater and grows. The one that the bird folds
// itself up into comes out from behind its heart.
vec3 ball(){
    float g = grown();
    float r = BALL * (0.055 * smoothstep(0.0, 0.03, g) + 0.945 * pow(g, 1.15)) * (1.0 + 0.05 * u_kick * (0.4 + 0.6 * u_big)) * (1.0 - 0.17 * gather());
    if(hatched()) return vec3(u_disc.xy, mix(0.92 * u_disc.z, r, ease((folding(0.0) - 0.15) / 0.85)));
    return vec3(mix(vec2(0.0, craterY() + 0.92 * r + 0.01), u_disc.xy, smoothstep(0.75, 1.0, g)), max(r, 1e-3));
}

// ------------------------------------------------------------------------------------------------ the bird
float placed(){ return u_disc0 / HEART; }                   // its measure
float wide(){ return mix(1.0, sat(0.12 + 0.72 * u_energy + 0.28 * u_drop), smoothstep(1.5, 4.0, since())); }
// Each song has its own bird: how its tail curls and spreads, how its crest stands, how full its wings are.
vec4 breed(){ return fract(vec4(7.13, 13.7, 29.3, 53.9) * (u_seed + 0.137)); }

// How far down the wings are, 0 up .. 1 down: a kick throws them down, and they are up again as the next one comes.
// x the shoulder, y the elbow, z the hand, w the feathers' ends: each a little later than the one before. `ago`: as it
// was then.
float beatAt(float ago){
    for(int i = 0; i < 12; i++){
        float t = u_strokes[i].x - ago, lasts = u_strokes[i].y;
        if(t < 0.0) continue;
        float down = clamp(0.36 * lasts, 0.11, 0.42);
        float x = t < down ? sin(0.5 * PI * t / down) : 0.5 + 0.5 * cos(PI * min((t - down) / max(lasts - down, 0.05), 1.0));
        return x * (0.42 + 0.58 * u_strokes[i].z) * (0.45 + 0.55 * smoothstep(0.24, 0.46, lasts));
    }
    return 0.0;
}
vec4 stroke(float ago){
    return vec4(beatAt(ago), beatAt(ago + 0.035), beatAt(ago + 0.080), beatAt(ago + 0.135)) * (0.60 + 0.40 * u_big) * smoothstep(0.45, 0.95, since() - ago) * (1.0 - ease(folding(ago) / 0.4));
}
float drum(){ return textureLod(u_spec, vec2(0.074, 0.002), 1.2).r; }

// Out of the ball it opens its wings, folded round itself until then: the arm first, then the elbow, then the hand.
float unfold(float a){
    float y = max(a, 0.0) / 0.52;
    return 1.0 - exp(-3.6 * y) * (cos(2.6 * y) + 1.385 * sin(2.6 * y));
}
struct Wing { vec2 p0, p1, p2, p3; vec4 beat; float hand, arm, open_; };
Wing pose(vec4 f, float a){                                 // a: seconds since it was born
    Wing w;
    float o = wide(), soar = 0.05 * sin(0.9 * u_clock) * (1.0 - 0.5 * o);
    vec3 u = vec3(unfold(a), unfold(a - 0.08), unfold(a - 0.17));
    float shut = folding(since() - a);                      // and round itself again before it goes back into the fire: the hand first
    if(shut > 0.0) u *= 1.0 - vec3(ease((shut - 0.18) / 0.70), ease((shut - 0.09) / 0.68), ease(shut / 0.66));
    float a1 = mix(-0.75, mix(0.72, 1.08, o) - 0.80 * f.x + soar, u.x);
    float a2 = mix(-1.70, mix(0.02, 0.56, o) - 0.86 * f.y + soar, u.y);
    float a3 = mix(-2.40, mix(-0.50, 0.44, o) - 0.90 * f.z + soar, u.z);
    w.p0 = vec2(0.09, 0.10);
    w.p1 = w.p0 + 0.29 * dirOf(a1);
    w.p2 = w.p1 + 0.37 * dirOf(a2);
    w.p3 = w.p2 + 0.29 * dirOf(a3);
    w.beat = f;
    w.arm = a2;
    w.hand = a3;
    w.open_ = u.z;
    return w;
}
vec2 bone(Wing w, float s){
    float x = clamp(3.0 * s, 0.0, 2.9999);
    int i = int(x);
    float t = x - float(i);
    vec2 a = i == 0 ? 2.0 * w.p0 - w.p1 : i == 1 ? w.p0 : w.p1, b = i == 0 ? w.p0 : i == 1 ? w.p1 : w.p2;
    vec2 c = i == 0 ? w.p1 : i == 1 ? w.p2 : w.p3, d = i == 0 ? w.p2 : i == 1 ? w.p3 : 2.0 * w.p3 - w.p2;
    return 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * (b - c) + d - a) * t * t * t);
}
// Which way a feather points that grows at s, and how long it is without what it plays.
float fanOf(Wing w, float s){
    float o = wide(), a = mix(-1.80 + 0.35 * w.arm, w.hand - 0.05, pow(s, 1.55));
    return mix(a, w.hand - 0.30 - 0.9 * (1.0 - s), 0.45 * (1.0 - o) * smoothstep(0.0, 0.5, s));     // half shut when it is quiet
}
float lengthOf(Wing w, float s){
    return mix(mix(0.36, 0.47, breed().w), 0.70, smoothstep(0.15, 0.90, s)) * (1.0 - 0.14 * smoothstep(0.90, 1.0, s)) * mix(0.66, 1.0, wide()) * (1.0 + 0.12 * opening()) * mix(0.45, 1.0, sat(w.open_));
}
// When a piece this far from the heart, 0 .. 1, is where it belongs: 0 still in the fire .. 1.
float formed(float c, float a){ return ease((a - 0.02 - 0.34 * c) / 0.36); }

#ifdef WF_VERTEX
// ------------------------------------------------------------------------------------------------ what there is
// After the climax:                             before it:
const int FLIGHT = 48 * 8192;                    // flight feathers, 24 a wing            the fountain
const int COVERT = FLIGHT + 176 * 2048;          // shorter ones over their roots         threads of fire round the ball,
const int SILK   = COVERT + 768 * 512;           // flame that leaves the feathers' ends  512 points each
const int SOFT   = SILK + 98304;                 // soft fire                             sparks that are drawn to the ball,
const int BREAST = SOFT + 160 * 1024;            // its breast                            eight points each
const int HEAD   = BREAST + 160 * 512;           // neck, head and beak
const int CREST  = HEAD + 7 * 2048;
const int TAIL   = CREST + 7 * 16384;
const int EMBER  = TAIL + 98304;                 // embers from its wings
const int STORM  = EMBER + 144384;               // the burst's sparks                    a handful of sparks for every kick
const int BOMBS  = STORM + 90 * 900;             // pieces of the ball                    what a drop throws far
//                                               // the rest: embers on the wind, all through
const int JET = 260000, HANDFUL = 12 * 12000, CALLED = 20000 * 8;

// ---------------------------------------------------------------------------------- the mountain's
bool project(vec3 w, out vec2 p, out float k){
    k = FOC / max(w.z, 0.05);
    p = vec2(0.0, HZ) + k * vec2(w.x, w.y - EYE);
    return w.z > 0.3;
}
// 0 in the ground, or behind the mountain.
float clear(vec3 w){
    if(w.y < cone(length(w.xz - vec2(0.0, CAM))) - 0.02) return 0.0;
    if(w.z < CAM - 0.4 || w.y > TOP + 0.15) return 1.0;
    float c = 1.0;
    for(int i = 1; i <= 5; i++){
        vec3 q = mix(w, vec3(0.0, EYE, 0.0), float(i) * 0.09);
        c = min(c, smoothstep(-0.06, 0.02, q.y - cone(length(q.xz - vec2(0.0, CAM)))));
    }
    return c;
}
vec3 wind(vec3 at, float t){ return vec3(0.10 * t * t, 0.0, 0.0) + (0.05 + 0.13 * t) * churn(vec3(at.xy * 0.9 + 3.0, 0.5 * u_time + at.z)); }

void handful(int id, inout vec2 p, inout float radius, inout vec3 light){
    vec4 beat = u_strokes[id % 12];
    int n = id / 12;
    float a = beat.x, who = number(a);
    if(a > 3.2 || who < 0.0 || hatched() && a > u_again.x - 3.5) return;
    a += within();
    vec3 h = hash33(vec3(n, 21.0, who)), r = hash33(vec3(n, 22.0, who)), way = hash33(vec3(n / 60, 23.0, who));
    float power = beat.z * (0.45 + 0.75 * u_energy + 0.35 * u_drop) * (1.0 - 0.85 * smoothstep(0.05, 0.5, building())) * (1.0 - 0.9 * giving());
    if(h.z > 0.25 + 0.75 * power) return;
    float t = a - 0.05 - 0.12 * r.y, th = TAU * way.x + 0.35 * (h.x - 0.5), out_ = (0.10 + 0.62 * way.y) * (0.6 + 0.4 * h.x), up = (1.3 + 2.0 * power * (0.35 + 0.65 * way.z)) * (0.55 + 0.45 * h.y);
    if(t < 0.0) return;
    if(hatched()){ out_ *= 1.7; up *= 1.25; }                  // we stand further off
    vec2 mouth = 0.17 * sqrt(r.x) * dirOf(TAU * fract(7.3 * r.z + r.y));
    vec3 at = vec3(mouth.x + cos(th) * out_ * t, TOP - 0.10 + up * t - 1.25 * t * t, CAM + mouth.y + sin(th) * out_ * t);
    at += 0.6 * wind(at, t);
    float k;
    if(!project(at, p, k)) return;
    float life = 1.1 + 1.6 * r.z, cool = sat(1.0 - t / life);
    radius = (0.0062 + 0.0060 * pow(r.x, 6.0)) * k * (0.6 + 0.4 * cool);
    light = mix(molten(), dye(C_HOT), 0.45 * cool * cool) * 0.34 * cool * cool * power * clear(at) * (hatched() ? 0.03 + 0.60 * smoothstep(0.10, 0.60, t) : 0.10 + 0.90 * smoothstep(0.02, 0.40, t));
}

void jet(int id, inout vec2 p, inout float radius, inout vec3 light){
    if(u_drop < 0.01 || giving() > 0.99) return;
    vec3 h = hash33(vec3(id, 24, 7)), r = hash33(vec3(id, 24, 8));
    float lasts = 2.0 + 0.9 * h.z, turnover = (u_time + 40.0 * h.x) / lasts, t = fract(turnover) * lasts, round_ = floor(turnover), a = dropAge();
    vec3 g = hash33(vec3(id, 25, round_));
    float was = a - t;                                      // when it was thrown, in seconds of the drop
    if(was < 0.0 && stillUp(a) < 0.5) return;
    float force = 0.80 + 0.45 * exp(-0.9 * max(was, 0.0)) + 0.16 * sin(2.1 * (u_time - t)) + 0.10 * sin(5.3 * (u_time - t));
    // jets that lean each their own way, each a sheaf of threads
    vec3 own = hash33(vec3(id % 23, 30.0, floor(u_time / lasts * 0.2 + h.x)));
    float th = TAU * own.x + 0.7 * (g.x - 0.5), spread = 0.06 + 1.25 * own.y + 0.22 * g.y, up = 4.3 * force * (0.40 + 0.60 * mix(own.z, g.z, 0.40)) * (1.0 - 0.38 * own.y);
    vec3 at = vec3(0.10 * (r.x - 0.5) + cos(th) * spread * t, TOP - 0.15 + up * t - 1.75 * t * t, CAM + 0.10 * (r.y - 0.5) + sin(th) * spread * t);
    at += 0.8 * wind(at, t);
    float k;
    if(!project(at, p, k)) return;
    float cool = sat(1.0 - t / (1.3 + 1.6 * r.z));
    radius = (0.0052 + 0.0080 * pow(r.x, 6.0)) * k * (0.55 + 0.45 * cool);
    light = mix(molten(), dye(C_HOT), 0.40 * cool * cool * cool) * (0.030 + 0.085 * cool * cool) * (0.12 + 0.88 * smoothstep(0.05, 0.60, t)) * opening() * (0.7 + 0.5 * u_kick * u_big + 0.4 * u_loud) * clear(at) * (1.0 - giving());
}

// What a drop throws far, with its trail; on the climax the pieces of the ball itself.
void bomb(int id, inout vec2 p, inout float radius, inout vec3 light){
    int who = id / 900;
    float back = (float(id % 900) + 0.5) / 900.0, a = dropAge();
    bool piece = hatched() && u_again.x < 9.0;
    vec3 h = hash33(vec3(who, 26, 7));
    float t, seed_ = 0.0;
    if(piece) t = since() - 0.05 * h.z;
    else if(who < 45) t = a + within() - 0.05 - 0.9 * h.z * h.z;      // half are thrown as the drop begins, half later, on the strong beats
    else {
        vec4 beat = u_strokes[who % 9];
        t = beat.x - 0.05 + within();
        seed_ = number(beat.x);
        if(beat.z < 0.45 || u_drop < 0.6 || a < beat.x + 1.0 || giving() > 0.0) return;
    }
    if(t < 0.0 || t > (piece ? 7.0 : 4.6)) return;
    h = hash33(vec3(who, 27.0, seed_));
    vec3 j = hash33(vec3(id, 28.0, seed_));
    float x = back * back, s = t - (0.45 + 0.5 * hash21(vec2(who, 72))) * x;                                  // this point of the trail was the bomb itself, so long ago
    if(s < 0.0) return;
    float th = TAU * h.x, cool, landed = 0.0;
    vec3 at;
    if(piece){
        float up = -0.45 + 1.45 * h.y, v = 2.6 + 4.6 * h.z * h.z;
        vec3 way = vec3(sqrt(max(1.0 - up * up, 0.0)) * vec2(cos(th), sin(th)), up).xzy;
        float y0 = 4.54 + 1.3 * way.y - 0.03, vy = v * way.y + 1.0, down = (vy + sqrt(vy * vy + 5.4 * y0)) / 2.7;
        landed = max(s - down, 0.0);
        s = min(s, down);
        at = vec3(0.0, 4.54, CAM) + 1.3 * way + vec3(v * way.x, vy, v * way.z) * s - vec3(0.0, 1.35 * s * s, 0.0);
        cool = 1.5 * exp(-0.30 * s) * exp(-2.2 * landed) * (landed > 0.0 ? 0.10 : 1.0);
    } else {
        float out_ = 0.70 + 1.60 * h.y, up = 2.4 + 2.7 * h.z;
        at = vec3(cos(th) * out_ * s, TOP - 0.05 + up * s - 1.35 * s * s, CAM + sin(th) * out_ * s);
        cool = exp(-0.45 * s) * (0.35 + 0.65 * u_drop) * (hatched() ? 0.65 * smoothstep(0.05, 0.60, s) : 1.0);
    }
    at += (0.010 + 0.10 * x) * (j - 0.5) + vec3(0.12 * x, 0.10 * x * x, 0.0);
    float k;
    if(!project(at, p, k)) return;
    float size = 0.55 + 0.9 * pow(hash21(vec2(who, 73)), 3.0);
    radius = size * mix(0.0100, 0.0052, sqrt(back)) * k;
    light = mix(mix(molten(), dye(C_HOT), 0.5 * (1.0 - back)), dye(C_LOW), 0.5 * x) * (0.24 * sq(1.0 - back) + 0.05) * (0.4 + 1.2 * pow(j.y, 3.0)) * cool * clear(at);
}

// Ash, while the mountain sleeps: it falls slow as snow.
void ash(int id, inout vec2 p, inout float radius, inout vec3 light){
    vec3 h = hash33(vec3(id, 51, 7)), r = hash33(vec3(id, 51, 8));
    float on = smoothstep(0.0, 0.010, 0.085 * (1.0 - smoothstep(0.25, 1.0, u_woken)) - r.z);
    if(on <= 0.0) return;
    float z = 1.3 + 6.5 * h.z, wide_ = 1.35 * z, high = 5.8;
    vec3 at = vec3(2.0 * wide_ * fract(h.x + 0.030 * u_time / wide_) - wide_, high * fract(h.y - (0.17 + 0.15 * r.x) * u_time / high) - 0.05, z);
    at.xy += vec2(0.30, 0.10) * churn(vec3(at.xy * 0.55 + 9.0 * r.x, 0.13 * u_time + 7.0 * h.z)).xy + 0.05 * vec2(sin(1.1 * u_time + TAU * r.y), 0.0);
    float k, big = pow(r.y, 3.0), blur = sq(max(2.4 - z, 0.0));
    if(!project(at, p, k)) return;
    float size = (0.0040 + 0.0050 * big) * k, soft_ = size + 0.006 * blur;
    radius = soft_;
    vec2 v = p - vec2(0.0, craterY());
    light = (0.55 * moonlight() + 1.6 * molten() * (0.25 + crater()) * exp(-length(v) / 0.40)) * (0.055 + 0.085 * big) * sq(size / soft_) * on * smoothstep(0.0, 0.25, at.y) * smoothstep(high, high - 0.5, at.y) * clear(at) * smoothstep(0.0, 1.5, u_time);
}

void speck(int id, inout vec2 p, inout float radius, inout vec3 light){
    vec3 h = hash33(vec3(id, 29, 7)), r = hash33(vec3(id, 29, 8));
    float D = ease(lately(20)), z = 2.2 + 6.0 * h.z, wide_ = 1.5 * z, climb = 0.10 + 0.13 * r.x;
    vec3 at = vec3(2.0 * wide_ * fract(h.x + 0.045 * u_clock / wide_) - wide_, 6.5 * fract(h.y + climb * u_clock / 6.5) - 0.1, z);
    at += 0.35 * churn(vec3(at.xy * 0.7 + 9.0 * r.x, 0.30 * u_time + 7.0 * h.z)) + 0.10 * churn(vec3(at.xy * 2.3, 0.8 * u_time + 5.0 * r.y));
    float k, on = step(r.z, 0.03 + 0.08 * u_energy + 0.22 * D);
    if(on < 0.5 || !project(at, p, k)) return;
    float big = pow(r.y, 7.0), f = 0.2 + 0.7 * h.z, tw = 0.55 + 0.45 * sin(u_time * (2.0 + 5.0 * r.x) + TAU * r.y);
    radius = (0.0030 + 0.0045 * big) * k;
    light = mix(ink(f), dye(C_HOT), 0.25) * (0.05 + 0.55 * big) * tw * (0.30 + 0.5 * u_energy + 0.7 * D + 0.8 * specSoft(f, 0.02, 1.5)) * smoothstep(6.0, 2.0, at.y) * (1.0 - 0.6 * u_build) * clear(at);
}

// ---------------------------------------------------------------------------------- the ball's
float note(float f, float age){                      // what is being played: attacks, over a little of the level
    float now = specAt(f, age / 4.267), was = specAt(f, (age + 0.07) / 4.267);
    return 0.35 * now * now * now + 1.4 * sat(now - was);
}

// A thread of fire that runs round the ball, and here and there stands off it as an arch. In the ball's own radius.
void thread(int id, inout vec2 p, inout float radius, inout vec3 light){
    int line = id / 512;
    vec3 h = hash33(vec3(line, 41, 7));
    float g = grown(), on = giving() * smoothstep(0.0, 0.12, 0.06 + 1.15 * g - h.x) * (hatched() ? ease((folding(0.0) - FOLDED) / 0.7) : 1.0);
    if(on <= 0.0) return;
    vec3 k = hash33(vec3(line, 41, 8)), j = hash33(vec3(id, 41, 9)), b = ball();
    float u = (float(id % 512) + j.x) / 512.0, T = u_time;
    vec3 ax = normalize(mix(vec3(0.30, 1.0, 0.45), 2.0 * h.yzx - 1.0, 0.62)), b1 = normalize(cross(ax, vec3(0.0, 0.0, 1.0))), b2 = cross(ax, b1);
    float off = 1.7 * (k.x - 0.5), arc = 0.8 + 2.0 * k.y, ph = TAU * h.z + (0.55 + 0.75 * k.z) * T + arc * u;
    vec3 d = ax * off + sqrt(max(1.0 - off * off, 0.0)) * (b1 * cos(ph) + b2 * sin(ph));
    float stand = 0.50 * pow(hash21(vec2(line, 43)), 3.0) * sin(PI * u);
    vec3 q = d * (1.0 + stand + 0.05 * k.y);
    q += 0.17 * churn(q * 1.6 + vec3(0.0, -0.8 * T, 0.0)) + 0.050 * churn(q * 4.6 + vec3(0.0, -1.7 * T, 3.0));
    q = mix(q, d * 0.80, 0.8 * gather());
    float f = 0.06 + 0.86 * h.y, n = note(f, 0.55 * u), front = max(smoothstep(-0.15, 0.25, q.z), smoothstep(0.93, 1.02, length(q.xy)));
    float env = sqrt(max(sin(PI * u), 0.0));
    p = b.xy + b.z * q.xy * (1.0 + 0.10 * q.z);
    radius = 0.0013 + 0.0008 * j.z * j.z;
    light = flame(0.26 + 0.18 * g + 0.34 * n + 0.10 * j.y, 0.7 * h.y) * (0.020 + 0.22 * n + 0.02 * u_kick * u_big) * env * on * front * mix(0.35, 1.0, smoothstep(0.90, 1.05, length(q.xy))) * smoothstep(0.02, 0.16, b.z / BALL) * (0.6 + 0.4 * g);
}

// Sparks that it draws in from all round, on a spiral: seven arms of them. Eight points each, one behind the other. A gulp of the
// ball twists the whole whirl a little.
void called(int id, inout vec2 p, inout float radius, inout vec3 light){
    int e = id / 8;
    vec3 h = hash33(vec3(e, 44, 7));
    float life = 1.1 + 1.7 * h.x, c = u_time / life + h.y, n = floor(c), y = c - n;
    vec3 r = hash33(vec3(e, n, 45)), k = hash33(vec3(e, n, 46)), b = ball();
    float on = smoothstep(0.0, 0.08, giving() * (0.12 + 0.96 * grown()) * (1.0 - gather()) - r.z);
    if(on <= 0.0) return;
    y = max(y - 0.0055 * float(id % 8) / life, 0.0);
    float far = b.z + 0.10 + 1.25 * r.x * sqrt(r.x), d = mix(far, 0.92 * b.z, pow(y, 2.3)), arm = floor(7.0 * r.y);
    float th = TAU * (arm + 0.5 * (r.y * 7.0 - arm - 0.5) + 0.35 * (k.x - 0.5) * (1.0 - y)) / 7.0 + 0.10 * u_time - 2.3 * log(d / max(b.z, 0.02));
    // the whirl leans back: its lower half comes toward us over the slope, its upper half goes behind the ball
    float size = CAM / FOC, sway;
    vec3 at = vec3(0.0, EYE + (b.y - HZ) * size, CAM) + size * d * vec3(cos(th), sin(th) * vec2(0.80, 0.60));
    at += size * 0.05 * churn(vec3(2.0 * cos(th), 2.0 * d, 0.4 * u_time + 5.0 * k.z)) * smoothstep(0.0, 0.3, d - b.z);
    if(!project(at, p, sway)) return;
    on *= clear(at) * (at.z > CAM ? smoothstep(0.94, 1.02, length(p - b.xy) / b.z) : 1.0);
    if(hatched() && id < CALLED) on *= ease((folding(0.0) - FOLDED) / 0.7);
    float big = pow(k.z, 5.0);
    radius = (0.0011 + 0.0016 * big) * sway * size;
    light = on * flame(0.15 + 0.55 * y, 0.6 * k.y) * smoothstep(0.0, 0.25, y) * (0.10 + 0.90 * y * y) * (0.07 + 0.52 * big) * (1.0 - 0.09 * float(id % 8));
}

// ---------------------------------------------------------------------------------- the bird's
// Air that rises and rolls: how it pushes what stands at p at time t.
vec2 air(vec2 p, float t){
    return churn(vec3(3.1 * p.x, 3.1 * p.y - 2.1 * t, 0.7 * t)).xy + 0.5 * churn(vec3(7.3 * p.x + 5.0, 7.3 * p.y - 4.6 * t, 1.3 * t + 9.0)).xy;
}
vec2 breeze(vec2 p, float t){
    return churn(vec3(2.3 * p.x, 2.3 * p.y - 1.3 * t, 0.5 * t)).xy + 0.22 * churn(vec3(5.9 * p.x + 5.0, 5.9 * p.y - 2.9 * t, 0.9 * t + 9.0)).xy;
}

// The camera: in front of the bird, swinging slowly to either side of it.
vec2 lens(vec3 q, out float k){
    float a = 0.16 * sin(0.21 * u_clock + TAU * u_seed);
    q.xz = rot(a) * q.xz;
    k = 3.6 / (3.6 - q.z);
    return q.xy * k;
}

// The way of a piece of the bird, c: how far from the heart it belongs, 0 .. 1. It is thrown out of the ball with the burst and
// drawn to its place; at the end the fire eats it from the tips to the heart, and it falls. Gives how much of it is there (x),
// how it glows (y) and how it has cooled (z), and moves it.
vec3 burn(float c, vec3 seed, float ago, inout vec2 at){
    float front = mix(1.24, 0.03, burnt()), x = c + 0.20 * (seed.x - 0.5) - front;
    float glow = exp(-sq(min(x, 0.0) / 0.055)) * smoothstep(1.2, 0.95, front), here = 1.0, cool = 0.0;
    if(x > 0.0){
        here = exp(-5.0 * x) * step(seed.y, 0.25 + 0.75 * exp(-16.0 * x));
        glow *= exp(-9.0 * x);
        cool = 1.0 - exp(-6.0 * x);
        here *= mix(1.0, smoothstep(1.0, 0.84, burnt()), smoothstep(0.05, 0.09, c));      // at the end only the heart's own ring stays
        at += x * (vec2(0.35 * (seed.x - 0.5), 0.45 * seed.z - 1.7 * x) + 0.8 * air(1.4 * at + 0.35 * seed.xy, u_time) - vec2(0.55 * at.x, 0.0));
    }
    float shut = folding(ago);
    if(shut > 0.0){                                         // back into the fire, round and round, the outermost first
        float in_ = ease((shut - 0.12 - 0.40 * (1.0 - c) - 0.20 * seed.y) / 0.64), R = 0.90 * ball().z / placed();
        at = rot(-2.4 * in_ * in_) * at * mix(1.0, min(R / max(length(at), 1e-3), 1.0), in_);
        here *= 1.0 - sq(sq(in_));
        glow += 1.5 * in_ * (1.0 - in_);
    }
    float a = since() - ago;
    if(a < 1.3){
        float to = formed(c + 0.12 * (seed.y - 0.5), a), th = TAU * seed.z, v = 0.5 + 3.6 * seed.x * seed.x, m = max(a, 0.0);
        vec2 thrown_ = dirOf(th) * (0.30 + 0.12 * seed.y + v * (1.0 - exp(-3.6 * m)) / 3.6);
        thrown_ += 0.30 * m * air(thrown_ + seed.xy, u_time);
        at = mix(thrown_, at, to) + 0.22 * sin(PI * to) * dirOf(th + 1.9);
        here *= mix(0.15 * exp(-3.0 * m) * (0.2 + 2.2 * pow(seed.y, 4.0)), 1.0, to * to * to) * step(0.0, a);
        glow += 1.1 * exp(-2.6 * m) * (1.0 - 0.6 * to);
    }
    return vec3(here, glow, cool);
}

float pitchOf(float s){ return 0.05 + 0.87 * s; }
float nearBody(float s){ return mix(0.30, 1.0, smoothstep(0.0, 0.32, s)); }    // both wings, the breast and the tail meet here

// A flight feather of the right wing: where on the bone it grows, which way, how long.
void quill(Wing w, float s, out vec2 root, out vec2 d, out float len, out float curve){
    root = bone(w, s);
    float fan = pow(s, 1.55), o = wide();
    d = dirOf(fanOf(w, s));
    len = lengthOf(w, s) * (0.84 + 0.34 * specSoft(pitchOf(s), 0.02, 3.0));
    curve = -0.10 - 0.16 * fan * (1.0 - o) + 0.75 * (w.beat.z - w.beat.w) * fan;
}

// A point of a feather: t along it, b across it (-1 .. 1).
vec2 vane(vec2 root, vec2 d, float len, float curve, float width, float t, float b){
    vec2 n = vec2(-d.y, d.x);
    float prof = smoothstep(0.0, 0.16, t) * sqrt(max(1.0 - pow(t, 5.0), 0.0));
    float side = width * prof * b * (b > 0.0 ? 0.62 : 1.0), slip = 1.7 * abs(side) + 0.5 * width * b * b * prof;
    float x = t + slip / len;
    return root + len * (x * d + curve * x * x * n) + side * n;
}

vec3 wings(int side, vec2 q, float z){ return vec3(side == 0 ? q.x : -q.x, q.y, z); }

void put(vec3 q, float size, vec3 l, out vec2 p, out float radius, out vec3 light){
    float k;
    p = lens(q, k);
    radius = size * k;
    light = l;
}

void flight(int id, out vec2 p, out float radius, out vec3 light){
    int feather = id / 8192, j = id % 8192, side = feather & 1, i = feather / 2;
    float s = (float(i) + 0.7) / 24.0, t, b, spine = 0.0, strand = 1.0;
    vec3 h = hash33(vec3(id, 3, 7));
    Wing w = pose(stroke(0.0), since());
    vec2 root, d;
    float len, curve;
    quill(w, s, root, d, len, curve);
    if(j < 512){ t = (float(j) + h.x) / 512.0; b = 0.0; spine = 1.0; }
    else {
        int k = (j - 512) / 60, m = (j - 512) % 60;
        vec2 own = hash22(vec2(k, feather));
        t = 0.02 + 0.97 * (float(k / 2) + 0.5 + 1.6 * (own.x - 0.5)) / 64.0;
        b = (float(m) + h.x) / 60.0 * ((k & 1) == 0 ? 1.0 : -1.0);
        strand = 0.35 + 1.3 * own.y * own.y;
    }
    t = sat(t);
    vec2 q = vane(root, d, len, curve, 0.044 + 0.012 * (1.0 - s), t, b);
    float c = 0.10 + 0.52 * s + 0.38 * t;
    float loose = sq(t) * (0.35 + 0.65 * abs(b));                                    // the ends are flame already
    q += (0.016 + 0.040 * loose) * loose * air(q + 0.3 * vec2(side), u_time) * (0.6 + 0.8 * u_energy);
    vec3 fire = burn(c, h, 0.0, q);
    float f = pitchOf(s), n = note(f, 0.42 * t);
    float crowd = mix(1.0, 0.25 + 0.75 * smoothstep(0.0, 0.45, t), smoothstep(0.55, 0.95, s));       // the hand's feathers share a root
    float heat = 0.58 - 0.38 * t - 0.14 * abs(b) + 0.30 * n + 0.08 * spine + 0.22 * fire.y - 0.45 * fire.z;
    float gain = mix(0.040, 0.030, t) * strand * (1.0 - 0.55 * abs(b)) + 0.30 * n * (0.35 + 0.65 * (1.0 - abs(b))) + 0.035 * fire.y;
    gain *= (0.55 + 0.45 * u_energy + 0.45 * opening()) * mix(1.0, 1.5, spine) * crowd * nearBody(s);
    put(wings(side, q, -0.10 - 0.16 * t + 0.10 * s + 0.20 * s * w.beat.z), 0.0013, flame(heat, 0.75 * s) * gain * fire.x, p, radius, light);
}

void covert(int id, out vec2 p, out float radius, out vec3 light){
    int feather = id / 2048, j = id % 2048, side = feather & 1, i = feather / 2;       // 88 a wing: 24, 28, 36
    float row = i < 24 ? 0.0 : i < 52 ? 1.0 : 2.0, many = i < 24 ? 24.0 : i < 52 ? 28.0 : 36.0;
    float s = (float(i < 24 ? i : i < 52 ? i - 24 : i - 52) + 0.5) / many, t, b, spine = 0.0;
    vec3 h = hash33(vec3(id, 4, 7));
    Wing w = pose(stroke(0.0), since());
    vec2 root, d;
    float len, curve;
    quill(w, s, root, d, len, curve);
    len *= row == 0.0 ? 0.46 : row == 1.0 ? 0.25 : 0.12;
    if(j < 128){ t = (float(j) + h.x) / 128.0; b = 0.0; spine = 1.0; }
    else {
        int k = (j - 128) / 48, m = (j - 128) % 48;
        t = 0.05 + 0.95 * (float(k / 2) + 0.5) / 20.0;
        b = (float(m) + h.x) / 48.0 * ((k & 1) == 0 ? 1.0 : -1.0);
    }
    vec2 q = vane(root, d, len, curve, row == 0.0 ? 0.040 : row == 1.0 ? 0.030 : 0.019, t, b);
    q += 0.010 * sq(t) * air(q, u_time);
    vec3 fire = burn(0.05 + 0.50 * s + 0.12 * t, h, 0.0, q);
    float n = note(pitchOf(s), 0.12 * t);
    float heat = 0.64 - 0.26 * t - 0.18 * abs(b) + 0.25 * n + 0.22 * fire.y - 0.45 * fire.z;
    float gain = 0.030 * (1.0 - 0.5 * abs(b)) * (0.4 + 0.9 * t) + 0.12 * n + 0.04 * fire.y;
    gain *= (0.55 + 0.45 * u_energy + 0.45 * opening()) * mix(1.0, 0.45, smoothstep(0.55, 0.95, s)) * mix(0.55, 1.0, smoothstep(0.0, 0.3, s));
    put(wings(side, q, -0.05 * t + 0.10 * s + 0.20 * s * w.beat.z), 0.0013, flame(heat, 0.6 * s) * gain * fire.x, p, radius, light);
}

// Where flame that left a feather `born` seconds ago is after `ago` in the air: it left it where the wing stood then.
vec2 blown(float s, float t, float b, float born, float ago, float own){
    Wing w = pose(stroke(born), since() - born);
    vec2 d;
    vec2 root;
    float len, curve;
    quill(w, s, root, d, len, curve);
    vec2 q = vane(root, d, len, curve, 0.044, t, b);
    vec2 go = 0.34 * d + vec2(0.0, 0.26 - 0.50 * u_soar.x);   // it climbs away from it
    q += ago * go * (0.7 + 0.6 * own);
    return q + 0.24 * ago * breeze(q - 0.25 * ago * go, u_time - 0.55 * ago);
}

void silk(int id, out vec2 p, out float radius, out vec3 light){
    int line = id / 512, side = line & 1;
    vec3 h = hash33(vec3(line, 5, 7)), g = hash33(vec3(id, 5, 8));
    float s = (float(line / 2) + 0.5) / 384.0, life = (0.40 + 0.55 * h.z) * mix(0.55, 1.0, wide()) * (1.0 + 0.45 * opening());
    float x = (float(id % 512) + g.x) / 512.0, ago = x * life;
    float t = 0.62 + 0.40 * h.x, b = 1.6 * (h.y - 0.5);
    vec2 q = blown(s, t, b, ago, ago, h.x), next = blown(s, t, b, ago + life / 512.0, ago + life / 512.0, h.x);
    float apart = length(next - q), thin = min(0.0011 / max(apart, 1e-5), 1.0);        // where the wing was fast its trail is stretched
    vec3 fire = burn(0.30 + 0.62 * s, h, ago, q);
    float n = note(pitchOf(s), 0.40 + ago);
    float lick = smoothstep(0.30, 0.75, 0.5 + 0.5 * churn(vec3(11.0 * s, 5.0 * ago - 6.0 * u_time, h.y * 40.0)).x);
    float heat = 0.46 - 0.46 * x + 0.20 * n + 0.2 * fire.y;
    float gain = (0.026 + 0.17 * n) * thin * lick * sq(1.0 - x) * (0.45 + 0.55 * u_energy + 0.6 * opening()) * mix(0.15, 1.0, smoothstep(0.04, 0.26, s));      // hardly any before its breast
    put(wings(side, q, -0.22 + 0.10 * s), 0.0013 + 0.0014 * x, flame(heat, 0.8 * s) * gain * fire.x, p, radius, light);
}

void soft(int id, out vec2 p, out float radius, out vec3 light){
    vec3 h = hash33(vec3(id, 6, 7));
    float life = 0.55 + 0.65 * h.x, turnN = floor(u_time / life + h.y), ago = (u_time / life + h.y - turnN) * life;
    vec3 r = hash33(vec3(id, turnN, 61)), g = hash33(vec3(id, turnN, 62));
    float s = r.x, t = sqrt(r.y), x = ago / life;
    vec2 q = blown(s, t, 2.0 * r.z - 1.0, max(ago - within(), 0.0), ago, g.x);
    vec3 fire = burn(0.10 + 0.52 * s + 0.38 * t, g, ago, q);
    float n = note(pitchOf(s), ago + 0.4 * t);
    float heat = 0.60 - 0.60 * x + 0.3 * n + 0.3 * fire.y;
    float gain = (0.006 + 0.030 * n) * nearBody(s) * smoothstep(0.0, 0.12, x) * sq(1.0 - x) * (0.4 + 0.6 * u_energy + 0.7 * opening());
    put(wings(id & 1, q, -0.2 + 0.25 * (g.z - 0.5)), 0.0050 + 0.012 * x, flame(heat, 0.7 * s) * gain * fire.x, p, radius, light);
}

vec2 nod(vec2 q, vec4 f);

// Its breast: feathers like scales, row over row, from the middle of its neck to the tail. Each row hides the roots of the next.
// Its fire is inside: gold at the heart, and the edges of the feathers take its light.
const float GIRTH[9] = float[9](0.050, 0.074, 0.101, 0.126, 0.144, 0.150, 0.138, 0.106, 0.052);      // half as wide as it is
float girth(float u){
    float x = clamp(8.0 * u, 0.0, 7.9999);
    int i = int(x);
    return mix(GIRTH[i], GIRTH[i + 1], x - float(i));
}
void breast(int id, out vec2 p, out float radius, out vec3 light){
    const float ROWS = 16.0;
    int feather = id / 1024, j = id % 1024, row = feather / 10, i = feather % 10;
    vec3 h = hash33(vec3(id, 8, 7)), g = hash33(vec3(feather, 8, 9));
    float u = (float(row) + 0.15 + 0.25 * (g.x - 0.5)) / ROWS, many = floor(girth((float(row) + 0.15) / ROWS) / 0.0160) + float(row & 1);
    if(float(i) >= many){ p = vec2(9.0); radius = 0.0; light = vec3(0.0); return; }
    float v = (2.0 * float(i) + 1.0) / many - 1.0, t, b, spine = 0.0;
    float swell = 1.0 + 0.035 * u_bass + 0.02 * u_kick * u_big;
    vec2 root = vec2(girth(u) * sin(1.35 * v) - 0.013 * smoothstep(0.30, 0.0, u), 0.305 - 0.54 * u);          // round: those at its sides are seen aslant
    vec2 d = normalize(vec2(0.80 * v * (1.0 - 0.6 * u) * smoothstep(0.0, 0.35, u) + 0.28 * v + 0.10 * sin(1.1 * u_clock + 9.0 * g.y), -1.0));
    float len = mix(0.052, 0.092, smoothstep(0.0, 0.7, u)) * (0.85 + 0.30 * g.z);
    if(j < 96){ t = (float(j) + h.x) / 96.0; b = 0.0; spine = 1.0; }
    else {
        int k = (j - 96) / 32, m = (j - 96) % 32;
        t = 0.06 + 0.94 * (float(k / 2) + 0.5) / 14.5;
        b = (float(m) + h.x) / 32.0 * ((k & 1) == 0 ? 1.0 : -1.0);
    }
    vec2 q = vane(root, d, len, -0.30 * v, (0.021 + 0.004 * g.y) * mix(0.72, 1.0, smoothstep(0.0, 0.35, u)) * (1.0 - 0.30 * v * v), sat(t), b);
    q = vec2(0.0, -0.02) + (q - vec2(0.0, -0.02)) * swell + 0.012 * sq(t) * air(2.2 * q, u_time);
    vec2 off = q - vec2(0.0, 0.03);
    float inside = exp(-dot(off, off) / 0.0105), edge = max(sq(sq(b)), smoothstep(0.74, 1.0, t)), beat = sat(drum() - 0.35), side = 1.0 - 0.45 * v * v;
    vec3 fire = burn(0.02 + 0.36 * length(off), h, 0.0, q);
    float heat = 0.20 + 0.20 * inside + 0.22 * edge + 0.08 * spine + 0.16 * beat * inside + 0.10 * (g.z - 0.5) + 0.2 * fire.y;
    float gain = (0.017 + 0.052 * edge + 0.016 * spine + (0.030 + 0.09 * beat * u_big) * inside) * smoothstep(0.10, 0.62, t) * side * (0.65 + 0.35 * u_energy + 0.35 * opening());
    q = nod(q, stroke(0.0));
    put(vec3(q, 0.02 + 0.085 * sqrt(max(1.0 - v * v, 0.0)) * (1.0 - 0.5 * u) * smoothstep(-0.2, 0.4, u)), 0.0012, flame(heat, mix(0.15, 0.55, smoothstep(0.0, 0.4, u))) * gain * fire.x, p, radius, light);
}

vec2 along(vec2 c[9], float t){
    float x = clamp(8.0 * t, 0.0, 7.9999);
    int i = int(x);
    float f = x - float(i);
    vec2 b = c[i], d = c[i + 1], a = i > 0 ? c[i - 1] : 2.0 * b - d, e = i < 7 ? c[i + 2] : 2.0 * d - b;
    return 0.5 * (2.0 * b + (d - a) * f + (2.0 * a - 5.0 * b + 4.0 * d - e) * f * f + (3.0 * (b - d) + e - a) * f * f * f);
}
// The head nods with the beat and looks round; in a drop it is thrown back. As the bird folds itself up it bows, and draws it in.
vec2 nod(vec2 q, vec4 f){
    float k = smoothstep(0.14, 0.42, q.y), bow = ease(folding(0.0) / 0.62);
    float a = 0.05 * sin(0.5 * u_clock) + 0.10 * f.y - 0.05 + 0.10 * opening() - 1.05 * bow;
    vec2 c = vec2(0.0, 0.16);
    q = (c + rot(-a * k) * (q - c)) * (1.0 - 0.58 * sq(bow));
    return vec2(q.x * facing(), q.y);
}

void head(int id, out vec2 p, out float radius, out vec3 light){
    const vec2 nape[9] = vec2[9](vec2(-0.125, 0.13), vec2(-0.085, 0.235), vec2(-0.066, 0.315), vec2(-0.056, 0.385), vec2(-0.036, 0.440),
                                 vec2(0.002, 0.468), vec2(0.044, 0.462), vec2(0.086, 0.442), vec2(0.118, 0.398));
    const vec2 throat[9] = vec2[9](vec2(0.125, 0.13), vec2(0.082, 0.225), vec2(0.040, 0.300), vec2(0.016, 0.360), vec2(0.018, 0.395),
                                   vec2(0.038, 0.408), vec2(0.062, 0.412), vec2(0.090, 0.416), vec2(0.118, 0.398));
    int line = id / 512;
    vec3 h = hash33(vec3(id, 9, 7)), g = hash33(vec3(line, 9, 8));
    float a = (float(line) + 0.5) / 160.0, t = (float(id % 512) + h.x) / 512.0;
    a = 0.5 - 0.5 * cos(PI * a);
    vec2 q = mix(along(nape, t), along(throat, t), a);
    float beak = smoothstep(0.735, 0.765, t), rim = sq(2.0 * a - 1.0);
    float tuft = fract(t * 15.0 + 2.0 * abs(a - 0.5) + 0.35 * g.x);                       // small feathers, row on row
    q.x -= (1.0 - beak) * 0.007 * tuft * (1.0 - a);
    vec2 e = q - vec2(0.036, 0.437);
    e = rot(-0.25) * e;
    float eye = length(e * vec2(1.0, 1.5));
    vec4 f = stroke(0.0);
    bool iris = id % 64 == 0;
    q = nod(iris ? vec2(0.037, 0.4372) + 0.0035 * (h.yz - 0.5) : q, f);
    vec3 fire = burn(iris ? 0.16 : 0.09 + 0.10 * t, h, 0.0, q);
    float gain = 0.010 + 0.022 * rim * rim + 0.020 * tuft * (1.0 - beak) + 0.012 * beak;
    gain *= smoothstep(0.0, 0.25, t) * smoothstep(0.010, 0.016, eye);
    float face = max(beak, smoothstep(0.60, 0.72, t)), heat = mix(0.27 + 0.20 * tuft + 0.34 * rim * rim, 0.40 + 0.22 * tuft + 0.30 * rim * rim, face) + 0.30 * beak;
    if(iris){ gain = 0.12; heat = 1.2; }
    put(vec3(q, 0.05), 0.0012, flame(heat, 0.30 * (1.0 - face)) * gain * (0.7 + 0.3 * u_energy + 0.3 * opening()) * fire.x, p, radius, light);
}

void crest(int id, out vec2 p, out float radius, out vec3 light){
    int feather = id / 2048, j = id % 2048;
    vec3 h = hash33(vec3(id, 10, 7));
    float i = float(feather) / 6.0, t, b;
    if(j < 512){ t = (float(j) + h.x) / 512.0; b = 0.0; }
    else {
        int k = (j - 512) / 48, m = (j - 512) % 48;
        t = 0.30 + 0.70 * (float(k / 2) + 0.5) / 16.0;
        b = (float(m) + h.x) / 48.0 * ((k & 1) == 0 ? 1.0 : -1.0);
    }
    vec4 f = stroke(0.02 + 0.10 * t);
    vec2 root = mix(vec2(0.012, 0.466), vec2(-0.050, 0.395), i);
    vec4 own = breed();
    vec2 d = dirOf(mix(mix(1.55, 2.25, own.y), mix(2.55, 3.05, own.y), i) + 0.10 * sin(1.1 * u_clock + 2.0 * i + 2.5 * t));
    float len = mix(0.20, 0.13, abs(2.0 * i - 0.7)) * mix(0.80, 1.35, own.w) * (0.85 + 0.35 * u_high + 0.25 * opening());
    vec2 q = vane(root, d, len, mix(0.10, 0.55, own.z) - 0.25 * f.w, 0.012 + 0.010 * smoothstep(0.6, 0.9, t), t, b);
    q += 0.020 * sq(t) * air(1.5 * q, u_time);
    q = nod(q, f);
    vec3 fire = burn(0.18 + 0.14 * t, h, 0.0, q);
    float n = note(0.55 + 0.4 * i, 0.15 * t);
    float gain = 0.055 * (1.0 - 0.45 * abs(b)) * (0.6 + 0.8 * smoothstep(0.6, 0.95, t)) + 0.20 * n;
    put(vec3(q, 0.03), 0.0012, flame(0.70 - 0.35 * t + 0.3 * n, 0.4) * gain * fire.x, p, radius, light);
}

// A tail plume, -3 .. 3: the middle one is the longest.
vec2 streamer(float i, float t, vec4 f, out vec2 d){
    float side = i == 0.0 ? 0.0 : sign(i), o = wide();
    vec4 own = breed();
    float a = -0.5 * PI + i * mix(0.13, 0.24, o) * mix(0.70, 1.20, own.x), len = (i == 0.0 ? 0.80 : 0.86 - mix(0.05, 0.13, own.y) * abs(i)) * mix(0.80, 1.0, o) * 0.86;
    vec2 q = vec2(0.030 * i, -0.17);
    d = dirOf(a);
    for(int k = 0; k < 6; k++){
        float m = (float(k) + 0.5) / 6.0 * t;
        float bend = side * (0.55 + 0.30 * abs(i)) * m * m * mix(0.5, 2.1, own.z) + (0.22 + 0.10 * abs(i)) * sin(5.0 * m - 1.5 * u_clock + 1.9 * i) * m + 0.35 * side * f.w * m;
        d = dirOf(a + bend);
        q += len * t / 6.0 * d;
    }
    return q;
}
void tail(int id, out vec2 p, out float radius, out vec3 light){
    int feather = id / 16384, j = id % 16384;
    float i = float(feather) - 3.0, t, b, strand = 1.0, longer = 1.0;
    vec3 h = hash33(vec3(id, 11, 7));
    if(j < 1024){ t = (float(j) + h.x) / 1024.0; b = 0.0; }
    else {
        int k = (j - 1024) / 60, m = (j - 1024) % 60;
        vec2 own = hash22(vec2(k, feather + 90));
        t = 0.02 + 0.97 * (float(k / 2) + 0.5 + 2.0 * (own.x - 0.5)) / 128.0;
        b = (float(m) + h.x) / 60.0 * ((k & 1) == 0 ? 1.0 : -1.0);
        strand = 0.30 + 1.4 * own.y * own.y;
        longer = 0.65 + 0.6 * fract(own.x * 7.0 + own.y);
    }
    t = sat(t);
    vec4 f = stroke(0.05 + 0.20 * t);
    vec2 d, q = streamer(i, t, f, d), n2 = vec2(-d.y, d.x);
    float eye = bell((t - 0.90) / 0.06);
    float w = 0.014 + 0.030 * sin(PI * pow(t, 0.8)) + 0.020 * eye;
    q += w * longer * (b * n2 + 2.2 * abs(b) * d);
    q += 0.050 * sq(t) * (0.3 + 0.7 * abs(b)) * air(1.3 * q, u_time);
    vec3 fire = burn(0.14 + 0.80 * t, h, 0.0, q);
    float n = note(0.04 + 0.05 * abs(i), 0.55 * t);
    float heat = 0.66 - 0.42 * t - 0.2 * abs(b) + 0.25 * n + 0.4 * eye * (1.0 - abs(b)) + 0.2 * fire.y - 0.4 * fire.z;
    float gain = (0.028 + 0.020 * (1.0 - t)) * strand * (1.0 - 0.6 * abs(b)) + 0.10 * n + 0.05 * eye + 0.04 * fire.y;
    gain *= mix(0.30, 1.0, smoothstep(0.02, 0.24, t)) * (b == 0.0 ? 1.6 : 1.0) * (0.55 + 0.45 * u_energy + 0.4 * opening());
    put(vec3(q, -0.05 - 0.10 * abs(i)), 0.0013, flame(heat, 0.25 * abs(i)) * gain * fire.x, p, radius, light);
}

// Embers: most leave the wings and are carried up, a few come up from below, far away or close to the lens. Four points
// each, one behind the other, so that a fast one is a streak. More the louder it is, and thick while the bird burns down.
void ember(int id, out vec2 p, out float radius, out vec3 light){
    int e = id / 4;
    float behind = float(id % 4);
    vec3 h = hash33(vec3(e, 13, 7));
    bool wing = h.z < 0.70;
    float life = wing ? 1.0 + 1.7 * h.x : 3.0 + 3.5 * h.x, c = u_time / life + h.y, turnN = floor(c), y = c - turnN;
    float born = y * life, ago = max(born - 0.0083 * behind, 0.0), then = max(born - within(), 0.0);
    vec3 r = hash33(vec3(e, turnN, 131)), g = hash33(vec3(e, turnN, 132));
    float amount = smoothstep(0.0, 0.05, (wing ? 0.02 + 0.22 * u_energy + 0.40 * u_drop + 1.1 * burnt() : 0.03 + 0.10 * u_energy + 0.10 * u_drop) - g.x);
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    amount *= 1.0 - ease(folding(0.0) / 0.8);
    if(amount <= 0.0 || born > u_again.x) return;
    vec2 q;
    float z, big = pow(g.y, 5.0), size = 0.0010 + 0.0020 * big;
    if(wing){
        float s = mix(0.10, 1.0, pow(r.x, 0.8)), t = 0.35 + 0.70 * sqrt(r.y);
        float left = 0.10 + 0.52 * s + 0.38 * t - mix(1.24, 0.03, burnt());      // most where the fire is eating
        amount *= smoothstep(0.16, -0.02, left) * mix(1.0, 0.25 + 1.6 * bell(left / 0.20), smoothstep(0.0, 0.3, burnt()));
        q = blown(s, t, 1.4 * (r.z - 0.5), then, ago, g.z);
        q += vec2(0.0, 0.06 * ago + 0.07 * ago * ago) * (1.0 - 2.4 * burnt()) + 0.16 * min(ago, 1.5) * breeze(0.8 * q + g.xz, 0.4 * u_time);
        if(r.z * 7.0 - floor(r.z * 7.0) < 0.5) q.x = -q.x;
        z = -0.4 + 1.2 * (g.z - 0.3);
    } else {
        z = -1.8 + 4.0 * r.z;
        q = vec2((2.0 * r.x - 1.0) * 2.0, -1.2 + 1.5 * r.y + 1.2 * u_soar.x);
        q += vec2(0.10 * (g.z - 0.5), 0.14 + 0.25 * g.z) * ago + 0.20 * air(0.5 * q + g.xz, 0.16 * u_time) * min(ago, 1.6);
    }
    q.y -= u_soar.x * (0.45 + 0.25 * g.x) * ago;            // it climbs away from them
    float k = 3.6 / (3.6 - z), blur = sq(max(z - 0.7, 0.0) / 1.4), soft_ = size * k + 0.013 * blur;
    p = q * k;
    float tw = 0.6 + 0.4 * sin(u_time * (5.0 + 11.0 * h.x) + TAU * g.z);
    radius = soft_;
    light = flame(0.50 - 0.40 * y + 0.35 * big, r.y) * amount * smoothstep(0.0, 0.06, y) * (1.0 - y) * tw * (0.14 + 0.9 * big) * max(sq(size * k / soft_), 0.02) * (1.0 - 0.22 * behind);
}

// The storm of the burst: sparks thrown out of the ball, most of them in sheaves, that slow in the air, fall and are blown
// about. Eight points each, one behind the other: a fast one is a streak.
void storm(int id, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    int e = id / 8;
    float behind = float(id % 8), a = since();
    vec3 h = hash33(vec3(e, 14, 7)), g = hash33(vec3(e, 14, 8)), sheaf = hash33(vec3(e % 83, 14, 9)), own = hash33(vec3(e % 83, 14, 10));
    float life = 0.6 + 3.6 * h.x * h.x;
    if(a > life) return;
    a = max(a - 0.0028 * behind, 0.0);
    bool with_ = h.z < 0.72;
    float th = TAU * (with_ ? sheaf.x : g.x), up = 2.0 * (with_ ? sheaf.y : g.y) - 1.0;
    vec3 d = vec3(sqrt(1.0 - up * up) * vec2(cos(th), sin(th)), up);
    if(with_) d = normalize(d + 0.34 * (g - 0.5) * (0.4 + 1.2 * own.x));
    float speed = with_ ? (0.5 + 3.6 * h.y) * (0.55 + 0.60 * own.y) : 0.6 + 3.2 * h.y * h.y, drag = 1.8;
    float far = speed * (1.0 - exp(-drag * a)) / drag;
    vec3 q = d * (0.30 + far);
    q.y += 0.10 * a - 0.13 * a * a * (0.3 + h.z);
    q.xy += 0.22 * min(a, 1.5) * air(0.8 * q.xy, 0.3 * u_time);
    float x = a / life, k, big = pow(fract(g.z * 7.13), 6.0);
    p = lens(q, k);
    radius = (0.0010 + 0.0016 * big) * k;
    float tw = 0.65 + 0.35 * sin(u_time * (9.0 + 20.0 * g.z) + TAU * h.z);
    light = flame(0.74 - 0.72 * x + 0.10 * big, h.z) * sq(1.0 - x) * tw * (0.07 + 0.95 * big) * (1.0 - 0.115 * behind) * (0.25 + 0.75 * smoothstep(0.03, 0.40, a));
}

void particle(int id, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    aim();
    if(id >= BOMBS){ speck(id - BOMBS, p, radius, light); return; }
    if(id >= STORM){
        if(nearing()) called(id - STORM + CALLED, p, radius, light);      // it draws sparks in while it still flies
        else if(!hatched() && u_woken < 1.0) ash(id - STORM, p, radius, light);
        else bomb(id - STORM, p, radius, light);
        return;
    }
    if(!hatched() || folding(0.0) > FOLDED || id >= EMBER && u_again.x > 4.2){
        if(id < FLIGHT){ if(id < JET) jet(id, p, radius, light); }
        else if(id < SILK) thread(id - FLIGHT, p, radius, light);
        else if(id < SILK + CALLED) called(id - SILK, p, radius, light);
        else if(id >= EMBER && id < EMBER + HANDFUL) handful(id - EMBER, p, radius, light);
        return;
    }
    if(id < FLIGHT) flight(id, p, radius, light);
    else if(id < COVERT) covert(id - FLIGHT, p, radius, light);
    else if(id < SILK) silk(id - COVERT, p, radius, light);
    else if(id < SOFT) soft(id - SILK, p, radius, light);
    else if(id < BREAST) breast(id - SOFT, p, radius, light);
    else if(id < HEAD) head(id - BREAST, p, radius, light);
    else if(id < CREST) crest(id - HEAD, p, radius, light);
    else if(id < TAIL) tail(id - CREST, p, radius, light);
    else if(id < EMBER) ember(id - TAIL, p, radius, light);
    else storm(id - EMBER, p, radius, light);
    p = u_disc.xy + placed() * p;
    radius *= placed();
}

#else
Wing WING;                             // the right wing in this sub-frame

float n3(vec3 p){
    vec3 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(u_noise, (i + f + 0.5) / 64.0, 0.0).r;
}
float ridge(float n){ return 1.0 - abs(2.0 * n - 1.0); }

// ------------------------------------------------------------------------------------------------ the night
// The song's clock is the moon. It goes over the picture once, from the left to the right, over the bird's wings and in front of
// nothing, and it waxes: what is lit of it is what has been of the song, from its left edge to its right one. At first a thread of
// light, beside a sun that is under the land on the left; full at the end, across from where the day comes up.
const float MOON = 0.037;
vec2 moonAt(){
    float x = mix(-1.58, 1.58, progress());
    return vec2(x, 0.49 + 0.37 * sqrt(1.0 - sq(sq(x / 1.62))));
}
float waxed(){ return mix(0.07, 1.0, progress()); }
vec3 moon(vec2 v){                                          // v from its middle, w: how much of the sky it hides
    float d = length(v), r = MOON, z = sqrt(max(1.0 - d * d / (r * r), 0.0)), up = 1.0 - 2.0 * waxed();
    vec3 n = vec3(v / r, z), sun = normalize(vec3(-sqrt(max(1.0 - up * up, 0.0)), 0.0, -up));
    float seas = smoothstep(0.42, 0.66, 0.65 * tnoise(vec3(v * 62.0, 3.0)) + 0.35 * tnoise(vec3(v * 150.0, 8.0))), rough = tnoise(vec3(v * 170.0, 5.0));
    float lit = smoothstep(-0.10, 0.22, dot(n, sun) + 0.05 * (rough - 0.5)) * (0.60 + 0.40 * sat(dot(n, sun)));
    return mix(moonlight(), vec3(1.0), 0.62) * (lit * (0.92 - 0.38 * seas + 0.14 * (rough - 0.5)) + 0.030) * smoothstep(r + 0.0012, r - 0.0012, d);
}
// Cloud and smoke part before the moon.
float clearing(vec2 at){ return exp(-sq(length(at - moonAt()) / 0.115)); }
// The star that the bird climbs after, v from its middle. It grows all the way.
vec3 star(vec2 v){
    float near = 0.28 + 1.9 * (1.0 - exp(-0.09 * u_soar.y)), d = length(v) / near;
    vec2 w = v / max(length(v), 1e-4), m = abs(v);
    float rays = 0.6 * n3(vec3(w * 3.1, 0.22 * u_time + 5.0)) + 0.4 * n3(vec3(w * 8.0, 0.35 * u_time + 2.0));
    vec3 c = mix(vec3(1.0), dye(C_HOT), 0.4) * (1.5 * exp(-sq(d / 0.014)) + 0.30 * (exp(-m.x / 0.0022 - m.y / (0.13 * near)) + exp(-m.y / 0.0022 - m.x / (0.13 * near))));
    c += flame(0.72, 0.2) * (0.26 * exp(-d / 0.028) + 0.050 * exp(-d / 0.15) + 0.16 * sq(smoothstep(0.38, 0.80, rays)) * exp(-d / 0.085));
    return c * (0.55 + 0.45 * near) * (0.75 + 0.45 * u_energy);
}
// The sky goes bruised and red as the mountain wakes, and at the very end the day comes up behind the land.
float reddened(){ return smoothstep(0.08, 0.95, u_woken); }
float dawn(){ return smoothstep(u_dur - 27.0, u_dur - 8.0, u_time); }
vec3 bruise(){ return mix(dye(C_LOW), flame(0.05, 0.2), 0.55); }
float eastern(float x){ return 1.0 / (1.0 + sq((x + 0.80) / 0.85)); }            // across from where the moon goes down
vec3 alight(float x, float up){                             // brightest behind the mountain
    float red = reddened() * (0.75 + 0.35 * u_energy), day = dawn(), behind = 1.0 / (1.0 + sq(x / 1.1)), o = max(up - 0.02, 0.0);
    return red * (1.0 - 0.5 * day) * (bruise() * 0.034 * exp(-up / 0.75) + flame(0.05, 0.2) * 0.075 * exp(-up / 0.26) * (0.35 + 0.65 * behind) + flame(0.26, 0.2) * 0.050 * exp(-up / 0.07) * behind)
         + day * (flame(0.18, 0.7) * 0.11 * exp(-o / 0.40) + flame(0.44, 1.0) * 0.55 * exp(-o / 0.14) + flame(0.64, 1.0) * 1.60 * exp(-o / 0.045)) * (0.16 + 0.84 * eastern(x));
}
vec3 night(float up){ return mix(dye(C_LOW), dye(C_MID), 0.30 * (1.0 - across())) * (0.006 + 0.012 * across() + 0.040 * exp(-3.0 * up)) * (0.6 + 0.6 * u_energy + 0.8 * opening()); }
vec3 sky(vec2 here, bool full_){
    vec2 at = here - vec2(0.0, HZ + 0.53);                  // it goes up and down with the view
    float e = u_energy, D = opening(), up = max(at.y + 0.53, 0.0);
    vec3 c = night(up) + alight(at.x, up), dark = c;
    // hills at the end of the plain
    float hx = at.x + FOC * 0.022 * u_clock + 5.0 * u_seed, hill = 0.004 + 0.035 * fbm(vec2(hx * 2.2, 1.0)) + 0.05 * sq(vnoise(vec2(hx * 0.9, 7.0)));
    float before = smoothstep(hill + 0.003, hill - 0.003, at.y + 0.53);
    c *= 1.0 - 0.55 * before;
    if(before > 0.99) full_ = false;
    if(full_){
        vec2 st = at + vec2(FOC * 0.022 * u_clock, 0.05 * u_soar.y), g = rot(-0.5 + 0.9 * u_seed) * st;
        float n = fbm3(vec3(g * 1.7, 4.0 + 9.0 * u_seed)), river = bell((g.y - 0.35) / 0.40);
        c += mix(dye(C_MID), dye(C_HI), n) * river * sq(smoothstep(0.35, 0.85, n)) * 0.09;
        c += mix(vec3(1.0), dye(C_HI), 0.45) * (0.6 * stars(st, 15.0) * step(0.93, hash21(floor(st * 15.0) + 90.0)) + 0.22 * stars(st + 7.3, 31.0) * step(0.86, hash21(floor((st + 7.3) * 31.0) + 80.0)) + (0.03 + 0.30 * river * n) * stars(st + 3.1, 81.0) * step(0.62, hash21(floor((st + 3.1) * 81.0) + 60.0))) * (0.60 + 0.35 * e) * smoothstep(0.02, 0.45, up);
        vec2 v = here - moonAt();
        float d = length(v);
        c = mix(dark, c, smoothstep(MOON - 0.0012, MOON + 0.0012, d)) + moon(v);           // the air is before it, the stars are not
        c += mix(moonlight(), vec3(1.0), 0.25) * waxed() * (0.075 * exp(-max(d - MOON, 0.0) / 0.030) + 0.020 * exp(-max(d - MOON, 0.0) / 0.16)) * step(MOON, d);
        if(u_soar.x > 0.0) c += star(at - vec2(1.24 * facing(), 1.80));                      // over the picture until the view goes up
        float red = reddened() * (0.75 + 0.35 * e), day = dawn(), shown = max(red, day), behind = 1.0 / (1.0 + sq(at.x / 1.1));
        if(shown > 0.0 && up < 1.3){                          // banks of cloud, which take the light on their undersides
            vec3 b = vec3(0.75 * st.x, 3.1 * up, 0.012 * u_time + 9.0 * u_seed);
            float n1 = fbm3(b), n2 = fbm3(b - vec3(0.0, 0.17, 0.0)), low = exp(-sq((up - 0.24) / 0.36));
            float bank = smoothstep(0.44, 0.70, n1) * low * shown, under = sq(sat(0.42 + 3.4 * (n1 - n2)));
            vec3 l = red * (1.0 - 0.5 * day) * (flame(0.05, 0.2) * (0.030 + 0.20 * under * (0.30 + 0.70 * behind)) + bruise() * 0.026) + day * flame(0.44, 0.9) * (0.02 + 0.40 * under) * exp(-up / 0.30) * (0.25 + 0.75 * eastern(at.x));
            c = mix(c, l + 0.35 * c, 0.85 * bank * (1.0 - clearing(here)));
        }
    }
    return c;
}

// What the bird throws on the smoke and into the glass, at q in its own measure: x its wings' light, y its heart's. Slow, so
// that the picture does not pulse.
vec2 shine(vec2 q){
    vec2 m = vec2(abs(q.x), q.y);
    float arm = min(sdSeg(m, WING.p0, WING.p1), min(sdSeg(m, WING.p1, WING.p2), sdSeg(m, WING.p2, WING.p3)));
    vec2 fan = m - (0.5 * (WING.p2 + WING.p3) + vec2(0.05, -0.12));
    float shut = ease(folding(0.0) / 1.2), r = length(q), R = mix(0.55 * u_disc.z, ball().z, shut) / placed(), there = (1.0 - 0.80 * burnt()) * (1.0 - shut);
    return vec2(there * sat(WING.open_) * (0.50 / (1.0 + sq(arm / 0.24)) + 0.45 * exp(-dot(fan, fan) / 0.30)),
                0.55 / (1.0 + sq(max(r - R, 0.0) / mix(0.20, 0.34, shut))) * (0.7 + 0.8 * sq(burnt()) + 0.8 * opening() + 1.1 * shut * (1.0 - 0.5 * gather())));
}
float power(){ return 0.35 + 0.65 * u_energy + 0.75 * opening() + 1.2 * exp(-3.0 * since()); }

// What a mirror of black glass would show in this direction: the moon, what burns over the mountain, and the night.
vec3 mirrored(vec3 rd){
    rd.y = abs(rd.y);
    vec2 at = vec2(0.0, HZ) + FOC * rd.xy / max(rd.z, 0.12);
    float r = length(at - moonAt());
    vec3 c = sky(at, false);
    c += moonlight() * waxed() * (1.1 * exp(-r / 0.06) + 0.16 * exp(-r / 0.50));
    vec2 v = at - vec2(0.0, craterY());
    c += molten() * crater() * (0.55 * exp(-dot(v, v) / 0.020) + 0.22 * exp(-length(v) / 0.30));
    if(giving() > 0.0){
        vec3 b = ball();
        float o = max(length(at - b.xy) - b.z, 0.0);
        c += flame(0.62, 0.2) * giving() * sq(b.z / BALL) * (1.3 * exp(-o / 0.05) + 0.35 * exp(-o / 0.30)) * (hatched() ? ease(folding(0.0) / 1.2) : 1.0);
    }
    if(hatched()){
        vec2 s = shine((at - u_disc.xy) / placed());
        c += (flame(0.34, 0.5) * s.x * 1.5 + flame(0.50, 0.0) * s.y * 0.8) * power();
    }
    return c;
}

// ------------------------------------------------------------------------------------------------ the ground
// The plain is broken into plates: x how far to the nearest crack, yz the plate's own number.
vec3 plates(vec2 P){
    vec2 i = floor(P), f = P - i, best = vec2(0.0), own = vec2(0.0);
    float d1 = 9.0;
    for(int y = -1; y <= 1; y++) for(int x = -1; x <= 1; x++){
        vec2 g = vec2(x, y), o = g + 0.12 + 0.76 * hash22(i + g + 300.0) - f;
        float d = dot(o, o);
        if(d < d1){ d1 = d; best = o; own = i + g; }
    }
    float edge = 9.0;
    for(int y = -2; y <= 2; y++) for(int x = -2; x <= 2; x++){
        vec2 g = own - i + vec2(x, y), o = g + 0.12 + 0.76 * hash22(i + g + 300.0) - f;
        if(dot(o - best, o - best) > 1e-5) edge = min(edge, dot(0.5 * (best + o), normalize(o - best)));
    }
    return vec3(edge, own);
}

// The fire that hangs over the mountain, the ball or the bird: where it is, w how strong.
vec4 lamp(){
    vec2 c = u_disc.xy + vec2(0.0, 0.12) * placed();
    float z = CAM - 1.8, w;
    float shut = hatched() ? ease(folding(0.0) / 1.2) : 1.0;
    w = (0.40 + 0.40 * u_energy + 0.45 * opening()) * (1.0 - 0.85 * burnt()) + 3.2 * exp(-2.2 * since());
    if(shut > 0.0){
        vec3 b = ball();
        c = mix(c, b.xy, shut); z = mix(z, CAM, shut);
        w = mix(w, 2.2 * giving() * pow(b.z / BALL, 1.6) * (1.0 + 0.35 * u_kick) * (1.0 - 0.35 * gather()), shut);
    }
    return vec4(c.x * z / FOC, EYE + (c.y - HZ) * z / FOC, z, w);
}

vec3 ground(vec3 pos, vec3 rd, float t){
    vec2 P = onGround(pos);
    float r = length(P), i, x = valley(P, r, i), wide_, d = river(x, i, r, wide_), e = u_energy, D = opening(), px = 1.6 * t / FOC / u_res.y;
    float s = 0.0035 * t, h = height(P, true), give = giving(), draw_ = drawn(r);
    mat2 back = rot(-turn());
    vec2 g = vec2(height(P + vec2(s, 0.0), true) - h, height(P + vec2(0.0, s), true) - h) / s;
    float slope = smoothstep(5.1, 4.0, r + 0.7 * (tnoise(vec3(P * 1.4, 6.0)) - 0.5)), plain = 1.0 - slope;
    vec3 n = normalize(vec3(-(back * g), 1.0).xzy);

    // the plates of the plain
    const float SIZE = 2.1;
    vec2 Q = P * SIZE + 1.1 * (vec2(tnoise(vec3(P * 1.1, 1.0)), tnoise(vec3(P * 1.1, 8.0))) - 0.5) + 0.22 * (vec2(tnoise(vec3(P * 7.0, 3.0)), tnoise(vec3(P * 7.0, 5.0))) - 0.5) + 0.07 * (vec2(tnoise(vec3(P * 23.0, 3.0)), tnoise(vec3(P * 23.0, 5.0))) - 0.5);
    vec3 plate = plates(Q), chip = plates(Q * 3.1 + 40.0);
    float crack = plate.x / SIZE, crack2 = chip.x / (3.1 * SIZE), rough = fbm3(vec3(P * 5.0, 4.0));
    vec2 lean = (hash22(plate.yz + 70.0) - 0.5) * 0.16 + 0.05 * (vec2(tnoise(vec3(P * 9.0, 2.0)), tnoise(vec3(P * 9.0, 6.0))) - 0.5);
    float lip = max(smoothstep(0.045, 0.0, crack), 0.6 * smoothstep(0.014, 0.0, crack2));
    vec3 np = normalize(vec3(lean.x, 1.0, lean.y) + 0.35 * lip * vec3(rough - 0.5, 0.0, 0.3 * rough));
    n = normalize(mix(n, np, plain));

    // light: the moon's, which goes round with it, the crater's own down the upper slopes, the lava's beside it
    vec3 L = normalize(vec3(moonAt().x, 1.15, -1.0)), to = vec3(0.0, EYE + (u_disc.y + 0.055 - HZ) * (CAM - 0.6) / FOC, CAM - 0.6) - pos;      // brightest round the crater
    float rock = 0.014 + 0.050 * rough * rough + 0.012 * rough;
    vec3 alb = mix(vec3(rock), rock * dye(C_LOW), 0.35);
    vec3 col = alb * moonlight() * sat(0.25 + 0.9 * dot(n, L)) * (0.80 + 0.65 * e + 0.1 * D) * mix(1.9, 2.5, waxed()) * exp(-0.04 * dot(to, to)) * (1.0 - 0.45 * u_build);
    col += alb * mix(dye(C_LOW), dye(C_MID), 0.5) * 0.16 * (0.4 + 0.6 * n.y);
    col += alb * mix(moonlight(), dye(C_HI), 0.4) * sq(sat(dot(n, normalize(vec3(-0.80, 0.35, -0.35))))) * 0.80 * slope;
    float near = exp(-max(r - RIM, 0.0) / 0.75);
    col += alb * molten() * crater() * (2.6 * near + 0.22 * exp(-r / 2.6)) * (0.20 + 0.80 * sat(dot(n, normalize(vec3(0.0, TOP + 0.9, CAM) - pos))));
    // and what burns over the mountain
    vec4 fire = lamp();
    vec3 up = fire.xyz - pos;
    float far = dot(up, up);
    col += alb * mix(molten(), dye(C_HOT), 0.12) * fire.w * 7.0 * sat(0.10 + 0.90 * dot(n, up / sqrt(far))) / (1.0 + 0.55 * far);

    // the rivers
    float f = fract(i * 0.618 + 0.13), down = max(r - RIM, 0.0), strong = 0.45 + 0.75 * hash11(i + 80.0), own = hash11(i + 90.0), fill = full(r, own), hear = give < 1.0 ? heard(f, down) : 0.0;
    if(give > 0.0) hear = mix(hear, heard(f, max(FOOT - r, 0.0)), give);                 // drawn uphill, a sound comes in at the foot
    float glow_ = fill * strong * (0.23 + 0.16 * e + 0.22 * D + 1.9 * hear * (0.6 + 0.4 * e + 0.6 * D)) + 1.3 * surge(r) * strong + 0.85 * draw_ * strong * (0.35 + 0.65 * fill);
    float tongue = r > RIM && u_woken < 1.0 ? bell((r - front(own) + 0.42) / 0.26) * strong * smoothstep(0.02, 0.10, u_woken) : 0.0, sleeps = breath(r);
    glow_ += 0.75 * tongue * (0.7 + 0.6 * u_kick);                                           // fresh lava at the end of a river that is still on its way
    float along = r * 2.6 - 1.15 * u_clock + 2.1 * uphill(), w2 = wide_ * (0.55 + 0.45 * fill + 0.35 * D);
    float ax = x * TAU * r / RIVERS, c1 = tnoise(vec3(ax * 26.0, along * 3.4, i)), c2 = tnoise(vec3(ax * 60.0, along * 8.5, i + 9.0));
    float c3 = tnoise(vec3(P * 31.0, 0.25 * u_time));
    float flake = min(min(abs(2.0 * c1 - 1.0), 0.20 + abs(2.0 * c2 - 1.0)), 0.16 + 1.4 * abs(2.0 * c3 - 1.0));                                       // plates of crust adrift on it, and the seams between them
    float melt = smoothstep(w2 + px, w2 * 0.6, d + 0.5 * w2 * (c1 - 0.5));
    float vein = 0.10 + 1.45 * smoothstep(0.42, 0.04, flake) + 0.55 * smoothstep(w2 * 0.45, 0.0, d);
    vec3 lava = mix(ink(f), dye(C_HOT), sat(0.05 + 0.35 * hear + 0.35 * surge(r) + 0.25 * draw_) * smoothstep(w2 * 0.7, 0.0, d) * smoothstep(0.4, 0.0, flake));
    float upper = smoothstep(5.6, 4.3, r + 0.8 * (c1 - 0.5));
    col *= 1.0 - 0.55 * smoothstep(w2 * 2.2, w2, d) * slope;
    col += lava * melt * vein * glow_ * 1.15 * upper;
    col += ink(f) * (0.10 * exp(-d / (0.050 + 0.030 * r)) + 0.022 * exp(-d / 0.30)) * glow_ * (0.4 + 1.2 * rough) * upper;

    // the cracks: the lava that has gone into the ground
    float c_ = max(max(cracked(r), 0.62 * sleeps), give * (0.30 * (1.0 - 0.6 * smoothstep(0.3, 0.9, grown())) + 0.95 * draw_)), feed = exp(-sq(max(r - 4.3, 0.0) / 1.0)) * (0.20 + 0.3 * e + 1.6 * hear) * fill + D * (0.10 + 0.30 * specSoft(0.10, 0.03 + 0.1 * r / 7.0, 2.0));
    float pf = fract(dot(plate.yz, vec2(0.371, 0.618))), beat = 0.75 + 0.35 * u_kick + 0.25 * sin(1.7 * u_time + TAU * pf);
    float open_ = (c_ * beat + feed) * smoothstep(2.6, 4.4, r + 1.2 * c_ + 4.0 * sleeps), cw = (0.0030 + 0.0085 * sat(c_)) * (0.2 + 1.6 * tnoise(vec3(P * 3.0, 5.0)));
    float line = smoothstep(cw + px, cw * 0.3, crack) * min(1.0, 2.5 * cw / px), hot = sat(0.10 + 0.6 * c_) * smoothstep(cw * 0.8, 0.0, crack);
    float fine_ = smoothstep(cw * 0.45 + px, 0.0, crack2) * min(1.0, 1.2 * cw / px) * smoothstep(0.45, 0.70, tnoise(vec3(P * 1.7, 9.0)));
    vec3 cc = ink(0.25 + 0.5 * pf);
    float flat_ = mix(px, px * t / EYE, plain);             // how much ground one point of the picture covers, seen this flat
    open_ *= mix(0.22, 1.0, smoothstep(0.16, 0.045, flat_));
    line *= smoothstep(0.20, 0.05, flat_);
    fine_ *= smoothstep(0.08, 0.02, flat_);
    col *= mix(1.0, 1.0 - 0.8 * smoothstep(cw * 2.4 + 0.008, cw, crack), plain);
    col += (mix(cc, dye(C_HOT), 0.5 * hot) * line * 1.25 + cc * (0.45 * fine_ + 0.13 * exp(-crack / 0.022) + 0.030 * exp(-crack / 0.12)) * (0.4 + 1.2 * rough)) * open_ * mix(0.35 - 0.27 * give, 1.0, plain);
    // the burst runs out over the land
    if(hatched() && u_again.x < 2.5){
        float a = since(), ring = bell((r - 0.8 - 8.0 * a) / (0.35 + 0.7 * a)) * exp(-1.7 * a);
        col += mix(molten(), dye(C_HOT), 0.4) * ring * (0.05 + 0.30 * rough * rough + 0.9 * lip * plain);
    }

    // black glass: what stands over it is seen in it
    float gloss = plain * (0.35 + 0.65 * smoothstep(0.35, 0.65, hash21(plate.yz + 33.0))) * (1.0 - lip) * smoothstep(0.75, 0.35, rough) * mix(0.3, 1.0, smoothstep(0.20, 0.05, px * t / EYE)), fres = 0.05 + 0.95 * pow(1.0 - sat(dot(-rd, n)), 4.0);
    col += mirrored(reflect(rd, n)) * gloss * fres * 0.85;
    // the air between
    col = mix(col, 0.55 * night(0.02) + 0.16 * alight(FOC * rd.x / rd.z, 0.04) + molten() * crater() * 0.010, 1.0 - exp(-sq(t / 17.0)));
    return col;
}

float land(vec3 ro, vec3 rd){                               // how far a ray goes before it meets the ground, 99 if it does not
    float t = rd.y < 0.0 ? min(0.9, EYE / -rd.y) : 0.9;
    for(int i = 0; i < 64; i++){
        vec3 p = ro + rd * t;
        if(p.y > TOP + 0.25 && rd.y > 0.0) return 99.0;
        float h = p.y - height(onGround(p), i > 24);
        if(h < 0.0012 * t) return t;
        t += max(h * 0.52, 0.004 * t);
        if(t > 24.0) return rd.y < 0.0 ? min(EYE / -rd.y, 40.0) : 99.0;
    }
    return t;
}

// ------------------------------------------------------------------------------------------------ the smoke
// It rises from the crater and its puffs grow as they rise, so they are looked up in a measure of their own that grows
// alike in every direction. On a drop it is a cloud that takes the sky.
// The answer is how far out of it a place is: 0 on its axis, 1 where it ends. top_ is the cloud of a drop: how high its
// middle is, how wide and how high it is.
float column(vec3 p, float big, vec3 top_, float rise, out float y, out vec3 q){
    y = max(p.y - TOP + 0.10, 0.0);
    p.x -= 0.035 * y * y * (1.0 - 0.6 * big);
    p.z -= CAM;
    float R = 0.36 + mix(0.52, 0.42, big) * y, stem = dot(p.xz, p.xz) / (R * R);
    vec3 c = vec3(p.x, y - top_.x, p.z) / vec3(top_.y, top_.z, min(top_.y, 2.6));
    float grow = mix(0.13, 0.07, big), least = mix(0.34, 0.43, big), S = least + grow * y;       // how large the puffs are here
    q = vec3(p.x / S, log(1.0 + y * grow / least) / grow - 2.2 * rise, p.z / S + 7.0 * u_seed);
    return smin(stem, dot(c, c) + 4.0 * (1.0 - big), 0.5);
}
// The noise has a grain along its axes: each size of it is turned another way, or the smoke has straight edges.
const mat3 TILT = mat3(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
float puffs(vec3 q){                                        // round heads, sharp creases between them
    q += 0.55 * (textureLod(u_noise, q * 0.8 / 64.0, 0.0).gba - 0.5);
    vec3 a = TILT * q, b = TILT * a * 2.13, c = TILT * b * 2.2;
    return 0.52 * tnoise(a) + 0.30 * (1.0 - abs(2.0 * tnoise(b + 3.0) - 1.0)) + 0.18 * (1.0 - abs(2.0 * tnoise(c + 7.0) - 1.0));
}

// A bolt for the i-th beat, from A to B, and how bright it is. Short ones in the cloud on the strong beats of a drop. And while the
// mountain wakes there is a quiet storm in its smoke: a small one, now and then, that lights it from inside.
float bolt(int i, out vec2 A, out vec2 B, out float who){
    vec4 beat = u_strokes[i];
    float t = beat.x + within();
    who = number(beat.x);
    A = B = vec2(0.0);
    if(beat.x > 0.6 || beat.z < 0.4 || who < 0.0 || hatched()) return 0.0;
    vec3 h = hash33(vec3(who, 31, 7));
    float side = h.x < 0.5 ? -1.0 : 1.0;
    if(u_drop >= 0.5){
        if(dropAge() < 0.8 || giving() > 0.5 || h.z < 0.45) return 0.0;
        A = u_disc.xy + vec2(side * (0.30 + 0.45 * h.y), 0.10 + 0.40 * abs(h.x - 0.5));
        B = A + vec2(side * 0.20 * (h.y - 0.7), -0.30);
        return exp(-9.0 * t);
    }
    float quiet = smoothstep(0.35, 0.60, u_woken) * (1.0 - giving());
    if(h.z < 0.52 || quiet <= 0.0) return 0.0;
    A = u_disc.xy + vec2(side * (0.10 + 0.13 * h.y), 0.33 + 0.16 * abs(2.0 * h.x - 1.0));
    B = u_disc.xy + vec2(side * (0.20 + 0.07 * h.y), 0.04 + 0.10 * h.y);
    float again = t - 0.10 - 0.05 * h.y;                    // it flickers
    return quiet * (exp(-14.0 * t) + (again > 0.0 ? 0.75 * exp(-10.0 * again) : 0.0));
}

vec3 smoke(float far, vec2 at, vec3 rd, vec3 col, out float veil){
    float a = dropAge(), g = grown(), b = max(building(), giving() * (0.25 + 0.75 * g)), up_ = stillUp(a), big = ease(max(lately(26), lately(12))) * (1.0 - giving()), D = opening(), e = u_energy;
    float young = a < 4.0 ? (1.0 - up_) * smoothstep(4.0, 2.0, a) : 0.0, grown_ = a < 20.0 ? mix(1.0 - exp(-1.3 * a), 1.0, up_) : 1.0;
    vec3 top_ = mix(vec3(0.1, 0.25, 0.25), vec3(3.55 + 0.12 * sin(0.4 * u_clock), 4.5, 2.55), vec3(sqrt(grown_), grown_, grown_));
    big = max(big, young * u_drop * (1.0 - giving()));
    // looked at straight on, not along the ray: a ray climbs through the cloud and would draw every puff out into a streak
    float wide_ = mix(1.9, 2.9, big), t0 = CAM - wide_, t1 = min(CAM + wide_, far * rd.z);
    vec2 here = vec2(at.x, at.y - HZ) * CAM / FOC + vec2(0.0, EYE);
    veil = 0.0;
    if(here.y < TOP - 0.1 || t1 <= t0) return col;
    const int N = 32;
    float dt = (t1 - t0) / float(N), T = 1.0, rise = 0.30 * u_clock, thick = mix(9.0, 15.0, big) * (1.0 - 0.75 * smoothstep(0.1, 0.8, b)) * mix(0.40, 1.0, smoothstep(0.0, 0.4, u_woken)) * (hatched() ? smoothstep(0.35, 0.0, since()) : 1.0);
    vec3 sum = vec3(0.0), hot = mix(molten(), dye(C_HOT), 0.25), moon = moonlight(), haze = mix(dye(C_LOW), dye(C_MID), 0.4);
    float pow_ = crater();
    vec2 v = at - u_disc.xy, m = moonAt();
    vec3 toMoon = normalize(vec3(m - at, -0.35));
    float open_ = 1.0 - clearing(at), seen = u_has_art * smoothstep(0.40, 0.16, length(v)) * (1.0 - big) * (1.0 - giving()) * smoothstep(0.0, 0.3, u_woken);
    vec3 vision = vec3(0.0);
    if(seen > 0.0){                                         // it is of smoke itself: it wavers and rises with it, and comes and goes with the music
        vec2 w = v + 0.024 * churn(vec3(v * 5.0 - vec2(0.0, 0.9 * u_clock), 0.3 * u_time)).xy + 0.010 * churn(vec3(v * 13.0 - vec2(0.0, 2.1 * u_clock), 0.6 * u_time + 5.0)).xy;
        float wisps = smoothstep(0.20, 0.72, 0.6 * n3(vec3(w * 7.0 - vec2(0.0, 1.5 * u_clock), 0.2 * u_time)) + 0.4 * n3(vec3(w * 17.0 - vec2(0.0, 3.1 * u_clock), 0.4 * u_time + 3.0)));
        vision = art_cap(art_soft(0.5 + w / 0.74, 2.3) * art_gain(0.09), 0.40);
        vision.g *= 1.0 - 0.58 * sat(4.0 * (1.04 - vision.g / max(vision.r, 1e-3))) * smoothstep(0.45, 0.04, vision.r);               // yellow goes red as it dims, like fire, and not green
        vision *= seen * (0.20 + 0.80 * wisps) * (0.35 + 0.65 * e + 0.45 * u_kick * u_big);
    }
    vec3 spark = vec3(0.0);                                 // where a bolt in it is, and how bright
    for(int i = 0; i < 2 && spark.z < 0.02 && u_drop < 0.5; i++){
        vec2 A, B;
        float who;
        spark.z = bolt(i, A, B, who);
        spark.xy = 0.5 * (A + B);
    }
    spark.xy = (spark.xy - vec2(0.0, HZ)) * CAM / FOC + vec2(0.0, EYE);
    float t = t0 + dt * fract(ign(gl_FragCoord.xy) + 2.0 * within() / u_dt);
    for(int i = 0; i < N; i++, t += dt){
        vec3 p = vec3(here, t), q;
        float y, rho = column(p, big, top_, rise, y, q);
        if(rho > 1.7) continue;
        float n = puffs(q), d = smoothstep(0.0, 0.22, n - 0.30 - 0.40 * rho + 0.03 * big);
        d *= mix(smoothstep(5.2, 2.4, y) * (0.55 + 0.45 * e), 1.0, big) * open_;
        if(d < 0.004) continue;
        // lit from under by the crater, from its side by the moon, and the cover is a vision in it
        vec3 dir = normalize(vec3(-p.x, TOP - 0.4 - p.y, CAM - p.z));
        float under = sq(sat(0.40 + 2.4 * (n - puffs(q + dir * 0.42))));
        float s = d * thick * dt;
        vec3 l = hot * pow_ * (0.70 * exp(-length(vec3(p.x, y, p.z - CAM)) / mix(0.60, 1.15, big)) + 0.026 * big) * (0.04 + 2.0 * under);
        l += moon * sq(sat(0.36 + 2.2 * (n - puffs(q + toMoon * 0.40)))) * (0.085 + 0.090 * waxed()) * (1.0 - 0.4 * u_build);
        l += vision * (0.25 + 1.3 * under);
        l += haze * 0.030 * (0.4 + 0.9 * under) * (0.6 + 0.6 * e);
        l += hot * young * 0.40 * exp(-1.2 * a) * under;
        if(spark.z > 0.02) l += mix(moon, vec3(1.0), 0.45) * spark.z * 0.95 * exp(-dot(here - spark.xy, here - spark.xy) / 0.55 - 0.4 * abs(t - CAM + 0.4)) * (0.15 + 1.2 * under);
        float k = 1.0 - exp(-s);
        sum += T * k * l;
        T *= 1.0 - k;
        if(t < CAM - 0.2) veil += k * (1.0 - veil);
        if(T < 0.02) break;
    }
    return col * T + sum;
}

// How far a place is from a line that lightning takes from A to B, kinked at every size, and C a place on it that a branch can
// leave from.
float jagged(vec2 at, vec2 A, vec2 B, float who, out vec2 C){
    vec2 across_ = vec2(A.y - B.y, B.x - A.x), a = A;
    float d = 9.0;
    for(int k = 1; k <= 22; k++){
        float u = float(k) / 22.0;
        float off = 0.34 * (tnoise(vec3(4.3 * u, who, 1.0)) - 0.5) + 0.15 * (tnoise(vec3(10.7 * u, who, 4.0)) - 0.5) + 0.045 * (hash21(vec2(who, 80 + k)) - 0.5);
        vec2 b = mix(A, B, u) + off * sqrt(sin(PI * u) + 1e-4) * across_;
        d = min(d, sdSeg(at, a, b));
        a = b;
        if(k == 8) C = b;
    }
    return d;
}
vec3 lightning(vec2 at){
    vec3 c = vec3(0.0);
    for(int i = 0; i < 3; i++){
        vec2 A, B, C, none;
        float who, on = bolt(i, A, B, who);
        if(on < 0.02 || length(at - 0.5 * (A + B)) > 0.40) continue;
        vec2 h = hash22(vec2(who, 79)) - 0.5;
        float u = sat(dot(at - A, B - A) / dot(B - A, B - A)), d = jagged(at, A, B, who, C), side = jagged(at, C, C + rot(1.5 * h.x + (h.x < 0.0 ? -0.35 : 0.35)) * (B - A) * (0.40 + 0.3 * h.y), who + 0.5, none);
        float seen = 0.25 + 1.1 * tnoise(vec3(at * 17.0, who));     // the smoke is before some of it
        c += mix(u_drop >= 0.5 ? dye(C_HI) : moonlight(), vec3(1.0), 0.55) * on * ((1.0 - 0.7 * u) * seen * (2.4 * bell(d / 0.0017) + 0.8 * bell(side / 0.0012)) + 0.12 * exp(-d / 0.035));
    }
    return c;
}

// ------------------------------------------------------------------------------------------------ the ball
// A little sun over the crater. solid: how much it hides of what is behind it.
vec3 orb(vec2 p, out float solid){
    vec3 b = ball();
    float g = grown(), G = gather(), T = u_time, kick = u_kick * (0.35 + 0.65 * u_big), on = giving() * smoothstep(0.0, 0.02, g) * (hatched() ? ease((folding(0.0) - 0.20) / 0.75) : 1.0);
    vec2 v = (p - b.xy) / b.z;
    float d = length(v), o = max(d - 1.0, 0.0), far = o * b.z;
    vec2 w = v / max(d, 1e-3);
    vec3 col = flame(0.44, 0.15) * (0.34 * exp(-far / (0.10 * b.z + 0.010)) + 0.13 * exp(-far / (0.55 * b.z + 0.03))) * (0.40 + 0.60 * g) * (1.0 + 0.5 * kick) * (1.0 - 0.45 * G);
    solid = 0.0;
    if(d < 2.4){
        float side = 0.5 + 0.5 * w.y, level = specSoft(0.06 + 0.80 * side, 0.02, 2.2);
        float edge = smoothstep(-0.05, 0.09, d - 1.0), in_ = 0.0, out_ = 0.0;
        if(edge < 1.0){                                       // it turns, and its fire boils: dark where it sinks, bright seams between
            vec3 n = vec3(v, sqrt(max(1.0 - d * d, 0.0)));
            n.xz = rot(0.30 * T) * n.xz;
            vec3 q = TILT * n * 2.3 + vec3(0.0, -0.35 * T, 0.0);
            q += 0.60 * churn(q * 1.2 + vec3(0.0, -0.25 * T, 0.2 * T)) + 0.16 * churn(q * 3.7 + vec3(0.3 * T, 0.0, 4.0));
            float s1 = ridge(n3(q)), s2 = ridge(n3(TILT * q * 2.4 + 5.0)), s3 = ridge(n3(q * 5.6 + 11.0));
            in_ = 0.20 + 0.50 * sq(sq(s1)) + 0.34 * sq(sq(s2)) + 0.16 * s3 * s3 - 0.14 * n.z;
        }
        if(edge > 0.0){
            vec2 up = normalize(w + vec2(0.0, 0.50 * o));                                 // the flames bend upward
            vec3 q = vec3(up * 2.6, 0.9 * o * (1.0 + 0.5 * b.z / BALL) - 1.5 * T);
            q.xy += 0.35 * churn(vec3(up * 2.2, 1.4 * o - 1.1 * T + 7.0)).xy * sat(2.0 * o + 0.2);
            out_ = 0.46 * n3(q) + 0.32 * ridge(n3(q * vec3(2.4, 2.4, 1.7) + 5.0)) + 0.22 * ridge(n3(q * vec3(5.3, 5.3, 2.9) + 11.0));
        }
        float high = (0.20 + 0.42 * level + 0.16 * kick) * (0.70 + 0.55 * g) * (1.0 + 0.45 * w.y) * (1.0 - 0.80 * G);
        float ho = 1.0 - o / max(high, 0.02) + 2.3 * (out_ - 0.52), hi = in_ + 0.06 * g * g + 0.12 * kick + 0.35 * G;
        vec3 tongues = flame(0.04 + 0.44 * ho, 0.45) * sq(smoothstep(0.0, 1.40, ho)) * (0.42 + 0.22 * g);
        vec3 body = flame(1.05 * hi, 0.30) * (0.05 + 0.80 * sq(sat(hi))) * (0.85 + 0.25 * g);
        col += mix(body, tongues, edge);
        solid = 1.0 - edge;
    }
    // rays of it through the dust, as it is about to burst
    float S = sq(smoothstep(0.45, 1.0, g)) * (1.0 - 0.8 * G);
    if(S > 0.0 && o > 0.0){
        float rays = 0.6 * n3(vec3(w * 4.3, 0.16 * T + 3.0)) + 0.4 * n3(vec3(w * 12.0, 0.30 * T + 9.0));
        col += flame(0.40, 0.3) * sq(smoothstep(0.42, 0.80, rays)) * exp(-far / 0.34) * smoothstep(0.0, 0.5, o) * 0.34 * S;
    }
    solid *= on;
    return col * on;
}

// ------------------------------------------------------------------------------------------------ the bird
// Where a place is on the right wing: s along the bone, y how far out along the feather that passes there (1 its end).
vec2 onWing(Wing w, vec2 q){
    float s0 = 0.0, g0 = 0.0, s = -1.0, y = 9.0, best = 9.0;
    for(int i = 0; i <= 10; i++){
        float s1 = float(i) / 10.0 * 1.12 - 0.06;
        vec2 r = q - bone(w, sat(s1)), d = dirOf(fanOf(w, sat(s1)) + 0.5 * (s1 - sat(s1)) * 6.0);
        float g1 = r.x * d.y - r.y * d.x;
        if(i > 0 && g0 * g1 <= 0.0){
            float m = mix(s0, s1, g0 / (g0 - g1 + 1e-6));
            float l = dot(q - bone(w, sat(m)), dirOf(fanOf(w, sat(m)))) / lengthOf(w, sat(m));
            float k = l < 0.10 ? 8.0 * (0.10 - l) : l - 0.10;      // rather a feather that lies here than one that only begins here
            if(l > -0.12 && k < best){ best = k; y = l; s = m; }
        }
        s0 = s1; g0 = g1;
    }
    return vec2(s, y);
}

// The fire on a wing: sheets of flame that run out along the feathers and tear off their ends.
vec3 sheet(Wing w, vec2 q, float side){
    vec3 a = churn(vec3(3.4 * q.x + 17.0 * side, 3.4 * q.y - 1.9 * u_time, 0.5 * u_time));
    vec2 at = onWing(w, q + 0.050 * a.xy + 0.018 * churn(vec3(9.0 * q.x, 9.0 * q.y - 5.0 * u_time, 1.1 * u_time + 4.0)).xy);
    float s = at.x, y = at.y;
    if(y > 1.9) return vec3(0.0);
    float level = specSoft(0.05 + 0.87 * sat(s), max(y, 0.0) * 0.42 / 4.267, 2.6);
    vec3 r = vec3(7.0 * s + 31.0 * side, 1.7 * y - 2.0 * u_time, 0.45 * u_time);
    float f1 = n3(r), f2 = ridge(n3(r * vec3(2.7, 1.7, 1.7) + 5.0)), f3 = ridge(n3(r * vec3(6.3, 3.1, 2.9) + 11.0));
    float f = 0.52 * f1 + 0.30 * f2 * f2 + 0.18 * f3 * f3;
    float reach = 1.0 + 0.30 * u_energy + 0.25 * opening();
    float c = 0.10 + 0.52 * s + 0.38 * y, age = since(), left = smoothstep(0.10, -0.10, c - mix(1.45, -0.05, burnt()));
    if(age < 1.3) left *= formed(c, age - 0.12);                                          // feathers first
    float body = smoothstep(-0.10, 0.10, y) * smoothstep(-0.06, 0.02, s) * smoothstep(1.06, 0.98, s) * left;
    float h = (1.0 - y / reach) * 0.62 + 2.5 * (f - 0.45) + 0.20 * level;
    float lit = sq(smoothstep(0.0, 1.25, h)) * body * smoothstep(1.62, 1.15, y);
    return flame(min(0.02 + 0.36 * h, 0.60), 0.7 * sat(s)) * lit * (0.045 + 0.085 * u_energy + 0.065 * opening() + 0.16 * level * level);
}

float billow(vec3 p){                                 // rounded heads with creases between them
    p = TILT * p;
    vec3 p2 = TILT * p, p3 = TILT * p2;
    float a = ridge(n3(p * 1.6)), b = ridge(n3(p2 * 3.7 + 3.0)), c = ridge(n3(p3 * 8.3 + 8.0));
    return 1.0 - (0.52 * a * a + 0.28 * b * b + 0.13 * c * c + 0.07 * n3(p * 19.0 + 2.0)) * 1.10;
}

// The smoke the burst has blown apart: it stands round the bird, lit by it, and the night shows through the middle.
vec4 clouds(vec2 q, vec3 glow){
    float through = 1.0, rise = 0.10 * u_time + 0.18 * u_clock, thick = (0.62 + 0.25 * u_energy) * (1.0 - 0.95 * burnt()) * (1.0 - 0.3 * dawn()), age = since();
    vec3 sum = vec3(0.0), night = dye(C_LOW) * mix(0.010, 0.050, across());
    float jit = fract(ign(gl_FragCoord.xy) + 2.0 * within() / u_dt);                        // the shutter is open for half a frame
    float below = max(u_soar.x * smoothstep(-0.25, -1.0, q.y), dawn() * smoothstep(0.8, 0.1, u_disc.y + placed() * q.y - HZ));
    vec2 to = normalize(normalize(vec2(0.0, 0.05) - q + 1e-4) - vec2(0.0, 1.6 * below));
    float r = length(q), shock = 2.6 * (1.0 - exp(-1.5 * age)), open_ = 1.0 - clearing(u_disc.xy + placed() * q);
    float hole = smoothstep(0.75, 0.0, (length(q * vec2(0.78, 1.0) - vec2(0.0, 0.12)) - 0.55) / 1.0) * (1.0 - exp(-2.2 * age)) * (1.0 - 0.7 * ease(folding(0.0) / 2.0)) * (1.0 - 0.35 * u_soar.x);
    for(int i = 0; i < 12; i++){
        float z = (float(i) + jit) / 12.0;                                          // 0 near .. 1 far
        vec3 at = vec3(q * (1.5 + 0.9 * z), 1.5 * z + 7.0 * u_seed);
        at.y += 1.3 * u_soar.x + u_soar.y - rise;
        at += 0.20 * churn(TILT * at * 1.7 + 20.0);
        float d = billow(at);
        float need = 0.44 - 0.10 * smoothstep(0.0, -0.8, q.y) - 0.08 * smoothstep(0.5, 1.7, abs(q.x)) + 0.22 * hole;
        need += 0.10 * bell((r - shock) / 0.22) * exp(-1.2 * age);
        float den = smoothstep(need, need + 0.10, d) * thick * open_;
        if(den > 0.003){
            float lit = sat(0.35 + 5.5 * (d - billow(at + 0.055 * vec3(to, -0.6))));  // thinner toward the light: lit
            sum += through * den * 0.135 * (glow * (1.0 - 0.75 * z) * (0.05 + 1.35 * lit * lit) + night * (0.3 + lit));
            through *= exp(-0.55 * den);
        }
    }
    float in_ = u_rise.x - u_again.x < 0.001 ? smoothstep(0.0, 0.6, age) : 1.0;               // born again, they are there already
    return vec4(sum * in_, mix(1.0, through, in_));
}

// The burst: a ball of fire that swells. What is in it flies outward with it, so it is looked up in the ball's own measure:
// round heads that cool to smoke, and the heat between them. hide: how much it hides of what is behind it.
vec3 blast(vec2 v, float a, out float hide){
    float R = BALL + 1.15 * (1.0 - exp(-3.3 * a)), r = length(v) / R;
    vec3 c = vec3(0.0);
    hide = 0.0;
    if(r < 1.4){
        vec3 at = TILT * vec3(v / R, sqrt(max(1.0 - r * r, 0.0))) * (2.9 + 0.8 * a) + vec3(0.0, -0.7 * a, 7.0 * u_seed);
        at += 0.65 * churn(at * 1.1 + 3.0) + 0.20 * churn(at * 3.1 + 9.0);
        float b1 = ridge(n3(at)), b2 = ridge(n3(TILT * at * 2.3 + 5.0)), b3 = ridge(n3(at * 5.2 + 11.0));
        float crease = smoothstep(0.35, 1.0, 0.46 * b1 * b1 + 0.34 * b2 * b2 + 0.20 * b3 * b3);
        float body = smoothstep(1.04, 0.72, r + 0.34 * crease), heat = mix(0.42, 1.25, crease) * (1.20 - 0.45 * r) * exp(-2.7 * a) + 0.95 * exp(-15.0 * a);      // white hot at first
        c = flame(0.58 * heat, 0.40) * (0.03 + 1.75 * heat * heat) * body;
        hide = body * exp(-2.0 * a);
    }
    // the front it drives before it: a shell, brightest at its rim
    float f = 0.8 * BALL + 3.1 * (1.0 - exp(-1.5 * a)), d = r * R - f;
    vec3 w = vec3(v / max(r * R, 1e-3), 0.0);
    float torn = n3(w * 3.0 + vec3(0.0, 0.0, 2.0 * a)) * 0.6 + n3(w * 11.0 + vec3(0.0, 0.0, 4.0 * a)) * 0.4;
    c += flame(0.40, 0.5) * (d > 0.0 ? bell(d / (0.004 + 0.02 * a)) : exp(d / (0.012 + 0.14 * a))) * exp(-4.4 * a) * 0.30 * (0.35 + 1.1 * torn * torn);
    return c;
}

// The ball over what is behind it. Where it bulges over the crater's rim toward us it is before the land.
vec3 withBall(vec3 col, vec2 p, vec3 rd, float t){
    float solid;
    vec3 l = orb(p, solid);
    if(t < 90.0){
        vec3 b = ball(), to = vec3(b.x, b.y - HZ, FOC) * CAM / FOC;
        float along = dot(to, rd), in_ = sq(b.z * CAM / FOC) - dot(to, to) + along * along, before = in_ > 0.0 && along - sqrt(in_) < t ? 1.0 : 0.0;
        solid *= before;
        l *= mix(0.40, 1.0, before);
    }
    return col * (1.0 - 0.95 * solid) + l;
}

vec4 scene(vec2 p, vec2 uv){
    aim();
    if(hatched()) WING = pose(stroke(0.0), since());
    vec3 ro = vec3(0.0, EYE, 0.0), rd = normalize(vec3(p - vec2(0.0, HZ), FOC));
    float t = land(ro, rd), veil = 0.0, a = since(), kick = u_kick * u_big;
    bool free = t > 90.0;                                   // nothing of the land is here
    vec3 col = free ? sky(p, true) : ground(ro + rd * t, rd, t);
    if(!hatched() || u_rise.x < 0.35) col = smoke(t, p, rd, col, veil);
    // the light over the crater, smaller as the view goes back
    vec2 v = (p - vec2(0.0, craterY())) * CAM / 7.0;
    float pow_ = crater(), above = free ? 1.0 : 0.45;
    pow_ = pow_ / (1.0 + 0.45 * pow_);
    col += molten() * pow_ * above * (0.20 * exp(-dot(v * vec2(0.7, 1.4), v * vec2(0.7, 1.4)) / 0.0035) + 0.09 * exp(-length(v) / 0.11) + 0.022 * exp(-length(v) / 0.45));

    if(!hatched()){
        if(free) col += lightning(p);
        // the blast: a thin ring that runs out through the air
        float d = dropAge();
        if(d < 1.5) col += mix(molten(), dye(C_HOT), 0.4) * (1.0 - stillUp(d)) * bell((length(v * vec2(1.0, 1.25)) - 1.9 * d) / (0.006 + 0.028 * d)) * 0.34 * exp(-3.0 * d) * above * (1.0 - giving());
        if(giving() > 0.0) col = withBall(col, p, rd, t);
        return vec4(col, 0.0);
    }

    vec2 q = (p - u_disc.xy) / placed();
    float r = length(q), R = u_disc.z / placed(), turned = 0.16 * sin(0.21 * u_clock + TAU * u_seed);         // as lens() turns the bird
    vec2 s = shine(q);
    if(free){
        vec3 glow = (flame(0.30, 0.55) * s.x + flame(0.42, 0.0) * s.y) * power() + flame(0.10, 0.4) * 0.030 * (0.5 + u_energy);
        glow += flame(0.24, 0.35) * u_soar.x * smoothstep(-0.15, -1.6, q.y) * (0.42 + 0.34 * u_bass + 0.10 * kick);          // the mountain burns on, far below
        glow += flame(0.44, 1.0) * dawn() * eastern(p.x) * exp(-max(p.y - HZ, 0.0) / 0.32);                                // the day takes them from under
        vec4 c = clouds(q, glow);
        col = col * c.w + c.rgb;
    }
    if(a < 1.8){
        float hide;
        vec3 fire = blast(p - u_disc.xy, a, hide);
        col = free ? col * (1.0 - 0.9 * hide) + fire : col + 0.35 * fire;
    }
    float shut = folding(0.0);
    if(shut < 0.9) col += sheet(WING, vec2(abs(q.x) / cos(turned), q.y), q.x < 0.0 ? 1.0 : 0.0) * (1.0 - ease(shut / 0.9));
    // the heart: a fire in its breast, seen between the feathers, which beats with the drums
    vec2 hq = (q - vec2(0.0, 0.025)) * vec2(1.15, 1.0);
    float away = length(hq), end = sq(burnt()), burst_ = exp(-2.5 * a);
    col += flame(0.44 + 0.16 * max(kick, end), 0.45) * exp(-sq(away / 0.075)) * (0.055 + 0.10 * u_bass + 0.28 * kick + 0.80 * end + 0.45 * burst_);
    col += flame(0.30 + 0.12 * end, 0.35) * exp(-away / 0.11) * (0.050 + 0.06 * u_bass + 0.12 * kick + 0.20 * end + 0.40 * burst_);
    if(shut > 0.0) col = withBall(col, p, rd, t);
    return vec4(max(col, 0.0), 0.0);
}
#endif
