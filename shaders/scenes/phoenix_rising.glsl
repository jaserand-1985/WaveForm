/* meta
{"title": "Phoenix Rising", "family": "nature", "roles": ["pick"], "energy": 3, "mood": [0.74, 0.40],
 "demo_palette": "ember", "affinity": ["phoenix", "volcano", "lava"],
 "disc": [0.0, 0.46, 0.20], "cover": "world", "climax": true, "rings": ["none"], "particles": 2000000, "ribbons": 835,
 "maps": [[4096, 4096]], "clock": [0.45, 0.0, 1.35], "hit_soft": 0.3, "ring_soft": 0.6, "soft_rise": 0.0,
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
//   the kicks      beat its wings: a kick throws them down, and they are up again as the next one lands. Each sends a wave of light
//                  out behind the feathers, and they are glass: it shines through them, and goes on past their ends as beams.
//   the notes      each flight feather is a pitch: a note runs out along its feather and leaves its end as flame.
//   loudness       is how far the wings and the beak are open, and how its crest stands.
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
// The mountain, its rivers, the plain and the smoke are Volcano's, and the bird beats its wings as Phoenix's does (volcano.glsl and
// phoenix.glsl say how they are made); each of those stays as it is. New here: the ball, the way from the ball to the bird, a view
// that moves (aim), which creeps nearer while the ball grows, is thrown back by the burst and comes home for the end, and the bird
// itself: a ribbon (docs/SCENES.md, 1d) for every feather. plume() says what there is, the ribbon() at the end what it looks like.
// The first one, of particles alone, looked "more like a Phoenix Rooster" to the owner (2026-12-23). They wanted its wide wings and
// the bird of the cover, which "looks meaner": so an eagle's head, its beak open in a cry, a low brow over a burning eye, claws, and
// rows of feathers. And they liked "the translucence of the wings more than the solid look".
// One set of particles serves for both: what was fountain, threads and sparks before the climax is sparks and ashes of the bird after it.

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
// The mountain never changes, so what makes it differ from a cone is drawn once: x near by, y from afar. Nothing does past LAND.
uniform sampler2D u_map0;
const float LAND = 5.25;
#ifdef WF_MAP
vec2 map(vec2 uv){ vec2 P = LAND * (2.0 * uv - 1.0); return 0.5 + 0.7 * (vec2(height(P, true), height(P, false)) - cone(length(P))); }
#endif
float ground_(vec2 P, bool close_){
    float r = length(P);
    if(r > LAND) return 0.0;
    vec2 h = (textureLod(u_map0, 0.5 + 0.5 * P / LAND, 0.0).rg - 0.5) / 0.7;
    return cone(r) + (close_ ? h.x : h.y);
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
    float a1 = mix(-0.75, mix(0.12, 0.50, o) - 0.42 * f.x + soar, u.x);
    float a2 = mix(-1.70, mix(0.10, 0.56, o) - 0.58 * f.y + soar, u.y);
    float a3 = mix(-2.40, mix(-0.30, 0.30, o) - 0.86 * f.z + soar, u.z);
    w.p0 = vec2(0.080, 0.110);
    w.p1 = w.p0 + 0.28 * dirOf(a1);
    w.p2 = w.p1 + 0.40 * dirOf(a2);
    w.p3 = w.p2 + 0.26 * dirOf(a3);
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
    float o = wide(), a = mix(-1.46 + 0.35 * w.arm, w.hand - 0.05, pow(s, 1.55));
    return mix(a, w.hand - 0.30 - 0.9 * (1.0 - s), 0.45 * (1.0 - o) * smoothstep(0.0, 0.5, s));     // half shut when it is quiet
}
float lengthOf(Wing w, float s){
    return mix(mix(0.25, 0.31, breed().w), 0.70, smoothstep(0.0, 0.85, s)) * (1.0 - 0.14 * smoothstep(0.90, 1.0, s)) * mix(0.66, 1.0, wide()) * (1.0 + 0.12 * opening()) * mix(0.45, 1.0, sat(w.open_));
}
// ---------------------------------------------------------------------------------- what its feathers are
const int QUILL = 0, COVERT_ = 1, SCALE = 2, WISP = 3, DOWN = 4, LOCK = 5, TOE = 6, FACE = 7, TRAIN = 8, BULK = 9, BEAM = 10;
const float ROOM_ = 1.30;                       // a ribbon is wider than its feather, for the flames at its edges
const float HEADS = 0.083;                       // the head's own measure: its skull is about 1 in radius
const vec3 TRUNK[8] = vec3[8](vec3(0.042, 0.388, 0.080), vec3(0.016, 0.320, 0.088), vec3(-0.005, 0.247, 0.099), vec3(-0.004, 0.165, 0.118),      // the middle of it and half its width, from the head down
                              vec3(0.0, 0.080, 0.128), vec3(0.0, 0.005, 0.112), vec3(0.0, -0.062, 0.079), vec3(0.0, -0.125, 0.044));
vec3 trunk(float u){
    float x = clamp(7.0 * u, 0.0, 6.9999);
    int i = int(x);
    float f = x - float(i);
    vec3 b = TRUNK[i], c = TRUNK[i + 1], a = i > 0 ? TRUNK[i - 1] : 2.0 * b - c, d = i < 6 ? TRUNK[i + 2] : 2.0 * c - b;
    return 0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * (b - c) + d - a) * f * f * f);
}
// How wide a feather is at t of its length, as a share of its widest. lead: the side of it that cuts the air; taper: how late it narrows.
float outline(int kind, float t, float lead, float taper){
    if(kind == QUILL) return mix(0.42, 1.0, smoothstep(0.0, 0.30, t)) * pow(max(1.0 - pow(t, taper), 0.0), mix(0.95, 0.60, smoothstep(1.8, 4.5, taper))) * (lead > 0.0 ? 0.72 : 1.0);
    if(kind == COVERT_) return mix(0.55, 1.0, smoothstep(0.0, 0.40, t)) * pow(max(1.0 - pow(t, 3.4), 0.0), 0.62);
    if(kind == SCALE) return mix(0.60, 1.0, smoothstep(0.0, 0.40, t)) * pow(max(1.0 - pow(t, 3.6), 0.0), 0.55);
    if(kind == DOWN) return mix(0.55, 1.0, smoothstep(0.0, 0.34, t)) * pow(max(1.0 - pow(t, 1.9), 0.0), 0.95);
    if(kind == WISP) return mix(0.45, 1.0, smoothstep(0.0, 0.22, t)) * pow(max(1.0 - t, 0.0), 0.72);
    if(kind == LOCK || kind == TRAIN) return mix(0.70, 1.0, smoothstep(0.0, 0.25, t)) * pow(max(1.0 - t, 0.0), 0.70);
    if(kind == TOE) return t < 0.56 ? 0.92 + 0.13 * cos(26.0 * t) : 0.88 * pow(max((1.0 - t) / 0.44, 0.0), 0.72);
    return 1.0;
}
const float BEGINS = 0.24;
float reach(float t){ return mix(BEGINS, 4.6, t); }           // a beam, in lengths of its feather
float pitchOf(float s){ return 0.05 + 0.87 * s; }           // what a feather plays that grows at s of the wing
float note(float f, float age){                             // what is being played: attacks, over a little of the level
    float now = specAt(f, age / 4.267), was = specAt(f, (age + 0.07) / 4.267);
    return 0.35 * now * now * now + 1.4 * sat(now - was);
}
// How angry it is: a drop, the drums. Its crest and the feathers of its neck stand up, its claws open, and it cries out.
float raised(){ return sat(0.30 * u_energy + 0.70 * opening() + 0.25 * beatAt(0.0)) * (1.0 - ease(folding(0.0) / 0.5)); }
float cry(){ return mix(0.12, 1.0, smoothstep(0.10, 0.85, 0.45 * u_energy + 0.60 * opening() + 0.20 * beatAt(0.0))) * (1.0 - ease(folding(0.0) / 0.5)); }
// The light behind its feathers, r from its heart. Each beat sends a wave of it out: through the feathers, and past their ends.
float beating(float r){
    float s = 0.0;
    for(int i = 0; i < 4; i++){
        float t = u_strokes[i].x + within(), x = r - 0.05 - 4.0 * t;
        s += (0.30 + 0.70 * u_strokes[i].z) * (x > 0.0 ? bell(x / 0.10) : exp(x / 0.34)) * exp(-1.7 * t);
    }
    return min(s, 1.4) * (0.40 + 0.60 * u_big);
}
float behind(float r){ return (0.06 + 0.12 * u_energy + 0.08 * opening()) * exp(-r / 0.95) + beating(r); }

// When a piece this far from the heart, 0 .. 1, is where it belongs: 0 still in the fire .. 1.
float formed(float c, float a){ return ease((a - 0.02 - 0.34 * c) / 0.36); }

#ifdef WF_VERTEX
// ------------------------------------------------------------------------------------------------ what there is
// After the climax:                             before it:
const int FLIGHT = 48 * 8192;                    // sparks of the flight feathers         the fountain
const int COVERT = FLIGHT + 176 * 2048;          // the shorter ones over them            threads of fire round the ball,
const int SILK   = COVERT + 768 * 512;           // flame that leaves the feathers' ends  512 points each
const int SOFT   = SILK + 98304;                 // soft fire                             sparks that are drawn to the ball,
const int TAIL   = SOFT + 374784;                // sparks of its tail, body and head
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

// ---------------------------------------------------------------------------------- the bird's air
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

float nearBody(float s){ return mix(0.30, 1.0, smoothstep(0.0, 0.32, s)); }    // both wings, the breast and the tail meet here

// A flight feather of the right wing: where on the bone it grows, which way, how long.
void quill(Wing w, float s, out vec2 root, out vec2 d, out float len, out float curve){
    root = bone(w, s);
    float fan = pow(s, 1.55), o = wide();
    d = dirOf(fanOf(w, s));
    len = lengthOf(w, s) * (0.84 + 0.34 * specSoft(pitchOf(s), 0.02, 3.0));
    curve = -0.03 + 0.31 * fan * o - 0.10 * fan * (1.0 - o) + 0.75 * (w.beat.z - w.beat.w) * fan;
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

// The head nods with the beat and looks round; in a drop it is thrown back. As the bird folds itself up it bows, and draws it in.
// k: how much of that a place goes with, 0 the breast .. 1 the head.
vec2 nod(vec2 q, vec4 f, float k){
    float bow = ease(folding(0.0) / 0.62);
    float a = 0.05 * sin(0.5 * u_clock) + 0.10 * f.y - 0.05 + 0.12 * opening() - 1.05 * bow;
    vec2 c = vec2(0.0, 0.16);
    q = (c + rot(-a * k) * (q - c)) * (1.0 - 0.58 * sq(bow));
    return vec2(q.x * facing(), q.y);
}

// ---------------------------------------------------------------------------------- the bird's feathers
// Each is a ribbon, and the sparks the bird is made of lie on the same ones. From the hindmost to the foremost:
const int R_BEAM   = 48;                         // the light that goes through the flight feathers, behind all of them
const int R_TAIL   = R_BEAM + 60;                // locks of fire
const int R_FLIGHT = R_TAIL + 48;                // flight feathers, 24 a wing, the outermost first
const int R_GREAT  = R_FLIGHT + 48;              // the rows over their roots, each over the one before
const int R_MEDIAN = R_GREAT + 52;
const int R_LESSER = R_MEDIAN + 168;             // three of them
const int R_FUR    = R_LESSER + 104;             // the mane along the wing's leading edge, and flames that stand up from it
const int R_FOOT   = R_FUR + 10;                 // two feet: a shank and four toes each
const int R_THIGH  = R_FOOT + 20;
const int R_BULK   = R_THIGH + 1;                // the body under its feathers
const int R_BODY   = R_BULK + 190;               // belly, breast and neck, from below
const int R_CREST  = R_BODY + 16;                // flames that stream from the back of its head
const int R_SKULL  = R_CREST + 60;
const int R_FACE   = R_SKULL + 1;                // beak, eye and brow
const int R_TUFT   = R_FACE + 9;                 // and what lies over its edges

struct Plume {
    vec2 root, d;                                // where it grows, and which way
    float len, wide, bend;                       // how long it is, half its width, how it bends
    int kind;
    float warm, pitch;                           // its own warmth, and the pitch it plays, or -1
    float under, taper;                          // how far along it the row above it ends, and how late it narrows
    int turns;                                   // what it goes with: 1 the right wing, -1 the left one, 0 the neck, 2 the head, 3 only the bird
    vec2 z, c;                                   // how far before the bird's middle its root and its end are, and how far from the heart they belong
    vec4 way;                                    // how the line of a flame or a toe turns
};

// The head's own measure: it looks along x, and up as it cries out.
float lift(){ return 0.04 + 0.38 * cry(); }
vec2 skull(vec2 h){ return vec2(0.048, 0.418) + HEADS * (rot(-lift()) * h); }

// The tail is a train of fire that swings from side to side and pours into the crater, or hangs in the air when that is far away.
// u: how far down it, i: from its left side to its right, -1 .. 1. Some locks of it are loose: they hang past the crater.
float deep(){ return clamp((u_disc.y - craterY()) / placed(), 0.46, 0.84); }
vec2 train(float u, float i, float own){
    float held = 1.0 - smoothstep(0.02, 0.30, u_soar.x), loose = own > 0.70 ? 1.0 : 0.0, T = 1.1 * u_clock, D = deep() - 0.090, pour = held * (1.0 - loose);
    float swing = facing() * 0.100 * (sin(3.9 * u - T + 0.6) - sin(0.6 - T) * (1.0 - min(u, 1.0))) * smoothstep(0.0, 0.62, u) * (1.0 - 0.96 * smoothstep(0.55, 1.0, u) * pour);
    float W = 0.030 + 0.125 * smoothstep(0.0, 0.36, u) * mix(1.0, 0.12, smoothstep(0.45, 1.0, u) * pour) * (0.80 + 0.20 * wide() + 0.15 * opening()) + 0.10 * loose * smoothstep(0.1, 1.0, u);
    float x = swing + i * W + 0.024 * sin(8.0 * u + 7.0 * own - 1.7 * T) * smoothstep(0.05, 0.5, u) * (1.0 - 0.7 * pour * smoothstep(0.7, 1.0, u));
    return vec2(x, -0.105 - D * u + 0.030 * i * i * smoothstep(0.0, 0.5, u));
}

Plume plume(int id){
    Plume f;
    f.root = vec2(9.0); f.d = vec2(1.0, 0.0); f.len = 0.0; f.wide = 0.0; f.bend = 0.0; f.kind = DOWN; f.warm = 0.3; f.pitch = -1.0; f.under = 0.3; f.taper = 3.0; f.turns = 3;
    f.z = vec2(0.0); f.c = vec2(0.1, 0.2); f.way = vec4(0.0);
    bool beam = id < R_BEAM;
    if(beam) id += R_TAIL;                                  // its feather
    vec3 h = hash33(vec3(id - R_BEAM, 71, 7)), g = hash33(vec3(id - R_BEAM, 71, 8));
    vec4 beat = stroke(0.0);
    float rage = raised();
    if(id < R_TAIL){                                        // hindmost the deep red ones, that reach to the sides, foremost golden ones
        int k = id - R_BEAM;
        float front = float(k) / float(R_TAIL - R_BEAM - 1), i = 2.0 * fract(0.618034 * float(k) + 0.21) - 1.0;
        f.kind = TRAIN;
        bool loose = h.x > 0.70;
        f.way = vec4(i * mix(1.0, 0.72, front), loose ? mix(1.48, 0.95, h.z) : mix(1.36, 0.92, abs(i)) * mix(0.84, 1.03, h.y), h.x, sign(i) * (loose ? 0.05 + 0.10 * g.x : 0.10 * g.x * g.x * abs(i)));       // its place, how far down it reaches, its own number, how it turns out at its end
        f.len = deep() * f.way.y;
        f.wide = mix(0.030, 0.014, front) * (0.70 + 0.6 * h.z) * (loose ? 0.72 : 1.0);
        f.warm = mix(0.30, 0.55, front) + 0.30 * (g.y - 0.5);
        f.pitch = 0.04 + 0.16 * abs(i);
        f.under = loose || u_soar.x > 0.16 ? -f.way.y : f.way.y;       // more than 0: it goes into the crater, and how far down it
        f.z = vec2(-0.05, -0.16 + 0.10 * front);
        f.c = vec2(0.16, 0.22 + 0.80 * f.way.y);
    } else if(id < R_FUR){                                   // the wings
        int k = id - R_TAIL, side = k & 1;
        k /= 2;
        f.turns = side == 0 ? 1 : -1;
        Wing w = pose(beat, since());
        int row = id < R_FLIGHT ? 0 : id < R_GREAT ? 1 : id < R_MEDIAN ? 2 : id < R_LESSER ? 3 : 4;
        float s, len, curve, up = 0.0;                       // up: how far before the bone it grows
        vec2 root, d;
        if(row == 0) s = (float(23 - k) + 0.7) / 24.0;
        else if(row == 1) s = (float(23 - (k - 24)) + 0.25) / 24.0;
        else if(row == 2) s = (float(25 - (k - 48)) + 0.5) / 26.0;
        else if(row == 3){ row += (k - 74) / 28; s = (float(27 - (k - 74) % 28) + 0.5 + 0.4 * (h.x - 0.5)) / 28.0; }
        else { row = 6; s = (float(51 - (k - 158)) + 0.5 + 0.7 * (h.x - 0.5)) / 52.0; }
        quill(w, s, root, d, len, curve);
        vec2 along = normalize(bone(w, s + 0.02) - bone(w, s - 0.02)), out_ = vec2(-along.y, along.x);
        float slim = mix(1.0, 0.45, smoothstep(0.55, 1.0, s)), thick = 0.036 * slim * smoothstep(-0.05, 0.12, s);
        f.pitch = pitchOf(s);
        f.bend = curve;
        if(row == 0){
            float far = smoothstep(0.38, 0.74, s);
            f.kind = QUILL; f.len = len * (0.94 + 0.12 * h.x); f.wide = mix(0.0400, 0.0300, far); f.under = 0.40; f.taper = mix(5.0, 1.9, far);
            d = rot(0.10 * (h.y - 0.5)) * d;
            f.warm = 0.27 + 0.10 * (h.z - 0.5);
            if(beam){ f.kind = BEAM; f.warm = fract(0.618034 * float(k)); }
        } else if(row == 1){
            f.kind = COVERT_; f.len = len * mix(0.49, 0.42, s) * (0.92 + 0.16 * h.x); f.wide = mix(0.033, 0.025, s); up = 0.25; f.under = 0.55; f.warm = 0.23 + 0.10 * (h.y - 0.5);
        } else if(row == 2){
            f.kind = COVERT_; f.len = len * 0.285 * (0.92 + 0.16 * h.x); f.wide = 0.026 * mix(1.0, 0.6, smoothstep(0.55, 1.0, s)); up = 0.45; f.under = 0.62; f.warm = 0.15 + 0.08 * (h.y - 0.5);
        } else if(row < 6){
            float r = float(row - 3);
            f.kind = SCALE; f.len = mix(0.42, 0.66, smoothstep(0.15, 0.9, s)) * (0.200 - 0.050 * r) * mix(1.0, 0.6, smoothstep(0.55, 1.0, s)) * (0.88 + 0.24 * h.y); f.wide = (0.0195 - 0.0030 * r) * slim;
            up = 0.60 + 0.16 * r; f.under = 0.62; f.warm = 0.15 + 0.13 * r + 0.10 * (h.y - 0.5);
        } else {                                             // the mane: most of it lies along the wing, a few flames stand up from it
            int n = k - 158;
            bool lick = n % 7 == 3;
            f.kind = WISP; f.under = 0.0;
            float reach = lick ? 0.10 + 0.10 * h.z : 0.115 + 0.075 * h.z;
            up = lick ? 1.05 : 0.45 + 0.75 * h.y;
            vec2 from = root + up * thick * out_, to = bone(w, min(s + reach, 1.10)) + (lick ? 0.045 + 0.050 * g.x + 0.030 * rage : (0.35 + 0.85 * g.x) * thick) * out_;
            d = normalize(mix(along, out_, lick ? 0.10 : 0.06 * (g.y - 0.3)));
            vec2 e = to - from;
            f.len = max(dot(e, d), 0.03);
            f.bend = clamp(dot(e, vec2(-d.y, d.x)) / f.len, -0.6, 0.6);
            f.wide = (lick ? 0.0085 : 0.0110) * mix(1.0, 0.62, smoothstep(0.3, 1.0, s)) * (0.8 + 0.4 * g.z);
            f.warm = (lick ? 0.68 : 0.74 - 0.10 * s) + 0.18 * (h.z - 0.5);
            if(!lick && g.y > 0.72) f.warm -= 0.22;
        }
        f.root = root + up * thick * out_;
        f.d = d;
        f.z = vec2(0.10 * s + 0.20 * s * beat.z - 0.05, 0.10 * s + 0.20 * s * beat.z - 0.05 - 0.16 * f.len) + 0.012 * float(row);
        f.c = 0.10 + 0.52 * s + 0.38 * vec2(0.0, f.len / max(len, 1e-3));
        if(beam) f.c.x = f.c.y;
    } else if(id < R_FOOT){                                  // held out, as a hawk's are that strikes
        int k = id - R_FUR, part = k % 5;
        float side = k < 5 ? -1.0 : 1.0, open_ = 0.85 + 0.30 * rage - 0.25 * beat.y;
        vec2 hip = vec2(0.046 * side, -0.090), ankle = vec2(0.096 * side + 0.012 * sin(0.7 * u_clock + side), -0.218 + 0.020 * beat.w);
        f.kind = TOE;
        if(part == 0){
            f.root = hip; f.d = normalize(ankle - hip); f.len = length(ankle - hip) * 1.04; f.wide = 0.0150; f.warm = -1.0;       // the shank
        } else {
            float x = (float(part) - 2.5) / 1.5;             // -1, -0.33, 0.33, 1
            f.root = ankle + vec2(0.007 * x, 0.004); f.d = dirOf(-0.5 * PI + 0.16 * side + 1.25 * open_ * x);
            f.len = 0.128 * (1.0 - 0.10 * abs(x)); f.wide = 0.0142; f.warm = 0.0;
            f.way = vec4(-1.75 * x - 0.10 * side, 0.0, 0.0, 0.0);
        }
        f.z = vec2(0.09, 0.13); f.c = vec2(0.24, 0.34);
    } else if(id < R_THIGH){
        int k = id - R_FOOT, i = k / 2;
        float side = (k & 1) == 0 ? -1.0 : 1.0, x = 2.0 * h.x - 1.0, y = float(i) / 9.0;
        f.root = vec2(side * 0.052 + 0.030 * x, mix(-0.130, -0.045, y));
        f.d = dirOf(-0.5 * PI + 0.24 * side + 0.30 * x);
        f.len = 0.100 + 0.04 * h.y; f.wide = 0.0165; f.warm = mix(0.26, 0.40, y) + 0.16 * (h.z - 0.5);
        f.z = vec2(0.06, 0.08); f.c = vec2(0.20, 0.30);
    } else if(id < R_BULK){
        f.kind = BULK; f.turns = 0; f.len = 0.66; f.wide = 0.11; f.root = vec2(0.0); f.z = vec2(0.02); f.c = vec2(0.12, 0.10);
    } else if(id < R_BODY){
        int k = id - R_BULK, row = k / 10, i = k % 10;
        float u = 0.965 - 0.955 * (float(row) + 0.5 + 0.3 * (g.x - 0.5)) / 19.0;
        vec3 T = trunk(u);
        float many = min(floor(T.z / 0.0135) + float(row & 1), 10.0);
        if(float(i) >= many) return f;
        float at = (i & 1) == 0 ? float(i / 2) : many - 1.0 - float(i / 2), v = (2.0 * at + 1.0 + 0.7 * (h.x - 0.5)) / many - 1.0;      // from both sides to the middle, which lies on top
        float neck = smoothstep(0.52, 0.18, u), nape = neck * smoothstep(0.15, -0.9, v), throat_ = neck * smoothstep(-0.2, 0.55, v), front = neck * smoothstep(0.72, 0.95, v);
        f.root = T.xy + vec2(T.z * sin(1.36 * v), 0.010 * (1.0 - v * v));
        f.d = dirOf(-0.5 * PI + v * (0.42 + 0.20 * neck) - nape * (0.35 + 0.75 * rage) + 0.16 * (g.z - 0.5) + 0.06 * sin(0.9 * u_clock + 9.0 * h.y));
        f.len = mix(0.128, 0.092, neck) * (0.72 + 0.60 * h.y) * (1.0 + 0.55 * nape * (0.4 + rage)) * mix(1.0, 0.8, throat_);
        f.wide = mix(0.0185, 0.0120, neck) * (0.80 + 0.45 * h.z);
        f.bend = -0.25 * v;
        float chest = smoothstep(0.80, 0.42, u) * (1.0 - 0.55 * sq(v));
        f.warm = mix(0.24, 0.64, chest) + 0.30 * (g.y - 0.5) * smoothstep(0.95, 0.5, u) + 0.06 * nape - 0.46 * throat_ + 0.52 * front;
        f.warm = clamp(f.warm, 0.18, 0.88);
        f.under = 0.42;
        f.turns = 0;
        float round_ = sqrt(max(1.0 - v * v, 0.0));
        f.z = vec2(0.02 + 0.07 * round_, 0.05 + 0.07 * round_);
        f.c = vec2(0.02 + 0.40 * length(f.root - vec2(0.0, 0.03)));
        f.c.y += 0.40 * f.len;
    } else if(id < R_CREST){                                 // swept back, and curled up at their ends
        int k = id - R_BODY;
        float x = fract(0.618034 * float(k) + 0.1), T = u_time * 0.6 + 0.9 * u_clock;
        f.kind = LOCK; f.turns = 2;
        f.root = skull(mix(vec2(-0.05, 0.74), vec2(-0.92, -0.35), x));
        f.d = dirOf(lift() + mix(2.92, 3.74, x) + 0.16 * (h.x - 0.5) - 0.10 * rage + 0.05 * sin(1.7 * T + 6.0 * h.y));
        f.len = HEADS * mix(3.0, 1.8, x) * (0.65 + 0.75 * h.y) * (0.92 + 0.35 * rage);
        f.wide = 0.0115 * (0.7 + 0.6 * h.z);
        f.warm = 0.74 + 0.18 * (g.x - 0.5);
        f.way = vec4(-0.08 - 0.26 * h.z, 0.12 + 0.16 * x, 1.9 * h.x - 2.6 * T, -0.35 * g.y);
        f.pitch = 0.62 + 0.30 * x;
        f.z = vec2(0.04, 0.0); f.c = vec2(0.34, 0.50);
    } else if(id < R_SKULL){
        int k = id - R_CREST, row = k / 10, i = k % 10;       // from the back of its head to the beak
        if(i >= 10 - row) return f;
        float r = mix(1.74, 0.42, (float(row) + 0.35 * h.x) / 5.2), x = (float(i) + 0.5 + 0.6 * (h.y - 0.5)) / float(10 - row), th = mix(1.86, 4.42, x);
        vec2 at = vec2(0.74, 0.14) + r * vec2(cos(th), 0.90 * sin(th));
        at.y = min(at.y, 0.80 - 0.10 * sq(at.x + 0.1));
        f.turns = 2;
        f.root = skull(at);
        f.d = dirOf(lift() + mix(PI - 0.06, 4.05, smoothstep(0.18, 0.95, x)) + 0.24 * (h.z - 0.5));
        f.len = HEADS * mix(1.15, 0.66, float(row) / 5.0) * (0.80 + 0.5 * g.x);
        f.wide = HEADS * 0.150 * (0.80 + 0.45 * g.y);
        f.bend = mix(-0.18, 0.10, x);
        f.warm = mix(0.84, 0.36, smoothstep(0.35, 0.95, x)) + 0.22 * (g.z - 0.5);
        f.under = 0.35;
        f.z = vec2(0.055); f.c = vec2(0.30, 0.33);
    } else if(id < R_FACE){
        f.kind = FACE; f.turns = 2; f.len = 1.0; f.wide = 1.0; f.z = vec2(0.075); f.c = vec2(0.30, 0.37);
    } else {
        int k = id - R_FACE;
        bool brow = k < 5;
        f.turns = 2;
        vec2 at = brow ? mix(vec2(-0.12, 0.74), vec2(-0.62, 0.80), float(4 - k) / 4.0) : mix(vec2(0.62, -0.62), vec2(0.20, -0.66), float(k - 5) / 3.0);
        f.root = skull(at);
        f.d = dirOf(lift() + (brow ? 2.98 + 0.12 * (h.x - 0.5) : 4.10 + 0.35 * (h.x - 0.5)));
        f.len = HEADS * (brow ? 0.85 : 0.60) * (0.85 + 0.4 * h.y);
        f.wide = HEADS * 0.12;
        f.bend = brow ? -0.22 : 0.20;
        f.warm = brow ? 0.84 : 0.34;
        f.z = vec2(0.08); f.c = vec2(0.31, 0.34);
    }
    return f;
}

// The line of a feather, and which way it runs there.
vec2 spine(Plume f, float t, out vec2 d){
    if(f.kind == BULK){
        d = normalize(trunk(min(t + 0.02, 1.0)).xy - trunk(max(t - 0.02, 0.0)).xy);
        return trunk(t).xy;
    }
    if(f.kind == BEAM){                                      // on from its end, straight
        vec2 n = vec2(-f.d.y, f.d.x);
        d = normalize(f.d + 2.0 * f.bend * n);
        return f.root + f.len * (f.d + f.bend * n + (reach(t) - 1.0) * d);
    }
    if(f.kind == TRAIN){
        vec2 q[2];
        for(int k = 0; k < 2; k++){
            float x = t + 0.02 * float(k), out_ = max(x - 0.55, 0.0) / 0.45;
            q[k] = train(x * f.way.y, f.way.x, f.way.z) + vec2(f.way.w, 0.45 * abs(f.way.w)) * out_ * out_;
        }
        d = normalize(q[1] - q[0]);
        return q[0];
    }
    if(f.kind != LOCK && f.kind != TOE){
        vec2 n = vec2(-f.d.y, f.d.x);
        d = normalize(f.d + 2.0 * f.bend * t * n);
        return f.root + f.len * (t * f.d + f.bend * t * t * n);
    }
    vec2 q = f.root;
    d = f.d;
    for(int k = 0; k < 8; k++){
        float m = (float(k) + 0.5) / 8.0 * t;
        d = rot(-(f.way.x * (f.kind == TOE ? smoothstep(0.10, 1.0, m) : m) + f.way.y * (sin(5.2 * m + f.way.z) - sin(f.way.z)) * smoothstep(0.0, 0.5, m) + f.way.w * m * m * m)) * f.d;
        q += f.len * t / 8.0 * d;
    }
    return q;
}
float widthOf(Plume f, float t){ return f.kind == BULK ? trunk(t).z : f.kind == BEAM ? 0.034 * reach(t) : f.wide; }
// It goes with what it is on.
vec2 carried(Plume f, vec2 q){
    if(f.turns == 1) return q;
    if(f.turns == -1) return vec2(-q.x, q.y);
    if(f.turns == 3) return q;
    return nod(q, stroke(0.0), f.turns == 2 ? 1.0 : smoothstep(0.14, 0.42, q.y));
}
// The sparks that it is made of. They fly together into its feathers as it is born, and are its ashes when it burns down. While it
// flies they only show where a note runs along a feather.
void kindle(int ribbon_, float t, int id, out vec2 p, out float radius, out vec3 light){
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    float age = since(), half_ = smoothstep(1.4, 2.2, age) * (1.0 - smoothstep(0.0, 0.02, burnt()));       // for the notes half of them will do
    if((id & 1) == 1 && half_ >= 1.0) return;
    Plume f = plume(ribbon_);
    vec3 h = hash33(vec3(id, 3, 7));
    float c = mix(f.c.x, f.c.y, t), young = exp(-2.4 * max(age - 0.45, 0.0)), front = mix(1.24, 0.03, burnt()), dying = smoothstep(-0.16, 0.0, c - front);
    float n = f.pitch < 0.0 ? 0.0 : note(f.pitch, 0.42 * t) * (f.kind == TRAIN ? smoothstep(0.1, 0.6, t) : nearBody((f.pitch - 0.05) / 0.87) * (f.kind == QUILL ? smoothstep(0.90, 0.66, t) : 0.5));
    float shows = max(max(young, dying), 0.9 * n);
    if(f.len <= 0.0 || f.kind == FACE || shows < 0.02) return;
    vec2 d;
    vec2 q = spine(f, t, d), across = vec2(-d.y, d.x);
    float b = h.y < 0.62 ? (h.y < 0.31 ? -1.0 : 1.0) * (0.97 - 0.10 * h.z * h.z) : 2.0 * h.z - 1.0;       // most of them along its edges
    q = carried(f, q + across * b * outline(f.kind, t, b, f.taper) * widthOf(f, t));
    vec3 fire = burn(c, h, 0.0, q);
    float heat = 0.32 + 0.35 * f.warm + 0.20 * n + 0.25 * fire.y - 0.45 * fire.z;
    float gain = (0.020 + 0.035 * h.x * h.x) * max(young, dying) + 0.05 * n * (0.3 + h.x) + 0.035 * fire.y;
    gain *= (id & 1) == 1 ? 1.0 - half_ : 1.0 + half_;
    if(f.kind == TRAIN) gain *= 0.15 + 0.85 * smoothstep(0.0, 0.5, t);
    put(vec3(q, mix(f.z.x, f.z.y, t) + 0.01), 0.0012, flame(heat, 0.7) * gain * fire.x, p, radius, light);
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
    p = vec2(9.0); radius = 0.0; light = vec3(0.0);
    if((id & 3) != 0) return;
    int line = id / 512, side = line & 1;
    vec3 h = hash33(vec3(line, 5, 7)), g = hash33(vec3(id, 5, 8));
    float s = (float(line / 2) + 0.5) / 384.0, life = (0.40 + 0.55 * h.z) * mix(0.55, 1.0, wide()) * (1.0 + 0.45 * opening());
    float x = (float(id % 512) + g.x) / 512.0, ago = x * life;
    float t = 0.62 + 0.40 * h.x, b = 1.6 * (h.y - 0.5);
    vec2 q = blown(s, t, b, ago, ago, h.x), next = blown(s, t, b, ago + life / 512.0, ago + life / 512.0, h.x);
    float apart = length(next - q), thin = min(0.0014 / max(apart, 1e-5), 1.0);        // where the wing was fast its trail is stretched
    vec3 fire = burn(0.30 + 0.62 * s, h, ago, q);
    float n = note(pitchOf(s), 0.40 + ago);
    float lick = smoothstep(0.30, 0.75, 0.5 + 0.5 * churn(vec3(11.0 * s, 5.0 * ago - 6.0 * u_time, h.y * 40.0)).x);
    float heat = 0.46 - 0.46 * x + 0.20 * n + 0.2 * fire.y;
    float gain = (0.011 + 0.045 * n) * thin * lick * smoothstep(0.0, 0.10, x) * sq(1.0 - x) * (0.45 + 0.55 * u_energy + 0.6 * opening()) * mix(0.15, 1.0, smoothstep(0.04, 0.26, s));      // hardly any before its breast
    put(wings(side, q, -0.22 + 0.10 * s), 0.0042 + 0.0110 * x, flame(heat, 0.8 * s) * gain * fire.x, p, radius, light);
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
    if(id < FLIGHT) kindle(R_TAIL + id / 8192, (float(id % 8192) + 0.5) / 8192.0, id, p, radius, light);
    else if(id < COVERT) kindle(R_FLIGHT + (id - FLIGHT) / 1012, (float((id - FLIGHT) % 1012) + 0.5) / 1012.0, id, p, radius, light);
    else if(id < SILK) silk(id - COVERT, p, radius, light);
    else if(id < SOFT) soft(id - SILK, p, radius, light);
    else if(id < SOFT + 60 * 3072) kindle(R_BEAM + (id - SOFT) / 3072, (float((id - SOFT) % 3072) + 0.5) / 3072.0, id, p, radius, light);
    else if(id < TAIL){
        id -= SOFT + 60 * 3072;
        kindle(R_LESSER + id / 463, (float(id % 463) + 0.5) / 463.0, id, p, radius, light);
    }
    else if(id < EMBER) ember(id - TAIL, p, radius, light);
    else storm(id - EMBER, p, radius, light);
    p = u_disc.xy + placed() * p;
    radius *= placed();
}

#ifdef WF_RIBBON
#ifdef WF_VERTEX
out vec2 v_at, v_q;                              // along it and across, and its place in the bird's measure
flat out int v_kind;
flat out vec4 v_what;                            // its number 0 .. 1, its length and half its width, its warmth
flat out vec4 v_how;                             // its pitch, where the row above it ends, how far from the heart its root and its end belong
flat out vec3 v_here;                            // how much of it is there, how it still glows from its birth, how late it narrows

void ribbon(int id, vec2 at, out vec2 p){
    p = vec2(9.0);
    v_at = at; v_q = p; v_kind = 0; v_what = vec4(0.0); v_how = vec4(0.0); v_here = vec3(0.0);
    aim();
    float shut = folding(0.0), age = since();
    if(!hatched() || shut > FOLDED) return;
    Plume f = plume(id);
    if(f.len <= 0.0) return;
    if(f.kind == BEAM && (age < 0.7 || shut > 0.5 || u_energy + opening() < 0.02)) return;
    float out_ = f.kind == FACE || f.kind == BULK ? 1.0 : ease((age - 0.10 - 0.30 * f.c.x) / 0.42), here = smoothstep(0.10 + 0.28 * f.c.x, 0.42 + 0.34 * f.c.x, age);
    if(here <= 0.0) return;
    f.len *= mix(0.25, 1.0, out_);
    if(f.kind == TRAIN) f.way.y *= mix(0.25, 1.0, out_);
    vec2 q;
    if(f.kind == FACE){
        v_at = mix(vec2(-0.75, -1.95), vec2(2.75, 1.75), vec2(at.x, 0.5 + 0.5 * at.y));        // the head's own measure
        q = skull(v_at);
    } else {
        vec2 d;
        q = spine(f, at.x, d);
        q += vec2(-d.y, d.x) * at.y * widthOf(f, at.x) * ROOM_;
        v_at = vec2(at.x, at.y * ROOM_);
    }
    q = carried(f, q);
    v_q = q;
    if(shut > 0.0){                                          // back into the fire, round and round, the outermost first (burn)
        float c = mix(f.c.x, f.c.y, at.x), in_ = ease((shut - 0.22 - 0.40 * (1.0 - c)) / 0.64), R = 0.90 * ball().z / placed();
        q = rot(-2.4 * in_ * in_) * q * mix(1.0, min(R / max(length(q), 1e-3), 1.0), in_);
        here *= 1.0 - sq(sq(in_));
    }
    v_kind = f.kind;
    v_what = vec4(hash21(vec2(id - R_BEAM, 77)), f.len, f.wide, f.warm);
    v_how = vec4(f.pitch, f.under, f.c);
    v_here = vec3(here, 1.1 * exp(-2.6 * max(age - 0.35, 0.0)), f.taper);
    if(f.kind == BEAM) v_here.x *= smoothstep(0.7, 1.6, age) * (1.0 - ease(shut / 0.4)) * wide() * (0.5 + 0.5 * u_energy + 0.4 * opening());
    float k;
    p = u_disc.xy + placed() * lens(vec3(q, mix(f.z.x, f.z.y, at.x)), k);
}
#endif
#endif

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
    float s = 0.0035 * t, h = ground_(P, true), give = giving(), draw_ = drawn(r);
    mat2 back = rot(-turn());
    vec2 g = vec2(ground_(P + vec2(s, 0.0), true) - h, ground_(P + vec2(0.0, s), true) - h) / s;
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
        float h = p.y - ground_(onGround(p), i > 24);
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
#ifdef WF_RIBBON
// ------------------------------------------------------------------------------------------------ the bird's feathers
// Its head, breast, claws and tail are fire. Its wings are panes of glass that lie over each other as a bird's feathers do: light goes
// through them from behind, the redder the more of them it goes through, and they burn at their edges and their ends.
in vec2 v_at, v_q;
flat in int v_kind;
flat in vec4 v_what, v_how;
flat in vec3 v_here;

// Their fire, h its heat: 0 the last glow in a coal, 0.25 a dark red, 0.5 red, 0.7 the first colour, 0.86 the second, 1 nearly white.
vec3 fire(float h){
    vec3 a = dye(C_MID), g = dye(C_HI), w = dye(C_HOT), deep = mix(dye(C_LOW), a * a, mix(0.5, 1.0, across())) + 0.0015;
    vec3 lo, hi;
    float f;
    if(h < 0.22){ lo = deep * 0.004; hi = deep * 0.060; f = max(h, 0.0) / 0.22; }
    else if(h < 0.48){ lo = deep * 0.060; hi = mix(deep, a * sqrt(a), 0.75) * 0.42; f = (h - 0.22) / 0.26; }
    else if(h < 0.68){ lo = mix(deep, a * sqrt(a), 0.75) * 0.42; hi = a * 1.25; f = (h - 0.48) / 0.20; }
    else if(h < 0.86){ lo = a * 1.25; hi = mix(a, g, 0.85) * 1.9; f = (h - 0.68) / 0.18; }
    else if(h < 1.0){ lo = mix(a, g, 0.85) * 1.9; hi = w * sqrt(g) * 3.0; f = (h - 0.86) / 0.14; }
    else { lo = w * sqrt(g) * 3.0; hi = w * 4.6; f = min((h - 1.0) / 0.20, 1.0); }
    return exp2(mix(log2(lo + 1e-5), log2(hi + 1e-5), f));
}

float outlineOf(vec2 p, vec2 a, vec2 b, inout float s){     // iq's polygon, an edge at a time: its distance squared, and the sign
    vec2 e = b - a, w = p - a, d = w - e * sat(dot(w, e) / dot(e, e));
    bvec3 c = bvec3(p.y >= a.y, p.y < b.y, e.x * w.y > e.y * w.x);
    if(all(c) || all(not(c))) s = -s;
    return dot(d, d);
}
const vec2 BEAK[45] = vec2[45](vec2(0.000, 0.000), vec2(0.102, 0.041), vec2(0.204, 0.082), vec2(0.306, 0.117), vec2(0.409, 0.145), vec2(0.513, 0.168), vec2(0.612, 0.184), vec2(0.708, 0.195), vec2(0.801, 0.199), vec2(0.882, 0.194), vec2(0.949, 0.179), vec2(1.004, 0.155), vec2(1.053, 0.122), vec2(1.095, 0.078), vec2(1.131, 0.025), vec2(1.161, -0.036), vec2(1.185, -0.106), vec2(1.205, -0.184), vec2(1.224, -0.261), vec2(1.259, -0.182), vec2(1.294, -0.102), vec2(1.319, -0.027), vec2(1.330, 0.042), vec2(1.331, 0.106), vec2(1.323, 0.171), vec2(1.305, 0.239), vec2(1.276, 0.307), vec2(1.238, 0.369), vec2(1.188, 0.422), vec2(1.130, 0.468), vec2(1.062, 0.508), vec2(0.984, 0.543), vec2(0.898, 0.571), vec2(0.810, 0.594), vec2(0.721, 0.612), vec2(0.631, 0.625), vec2(0.540, 0.630), vec2(0.450, 0.626), vec2(0.360, 0.614), vec2(0.270, 0.603), vec2(0.221, 0.504), vec2(0.173, 0.406), vec2(0.126, 0.306), vec2(0.083, 0.205), vec2(0.041, 0.102));
const vec2 JAW[30] = vec2[30](vec2(0.000, 0.011), vec2(0.105, 0.006), vec2(0.210, 0.001), vec2(0.315, 0.000), vec2(0.422, 0.007), vec2(0.530, 0.017), vec2(0.630, 0.027), vec2(0.723, 0.036), vec2(0.808, 0.044), vec2(0.882, 0.045), vec2(0.938, 0.035), vec2(0.982, 0.017), vec2(1.026, 0.000), vec2(0.976, -0.034), vec2(0.926, -0.068), vec2(0.864, -0.099), vec2(0.784, -0.126), vec2(0.692, -0.150), vec2(0.594, -0.171), vec2(0.490, -0.191), vec2(0.379, -0.207), vec2(0.270, -0.221), vec2(0.162, -0.230), vec2(0.056, -0.236), vec2(-0.045, -0.234), vec2(-0.136, -0.221), vec2(-0.221, -0.201), vec2(-0.306, -0.180), vec2(-0.215, -0.123), vec2(-0.091, -0.046));
const vec2 BROW[30] = vec2[30](vec2(1.020, 0.330), vec2(0.966, 0.406), vec2(0.912, 0.482), vec2(0.840, 0.550), vec2(0.741, 0.607), vec2(0.624, 0.656), vec2(0.500, 0.700), vec2(0.373, 0.737), vec2(0.239, 0.769), vec2(0.100, 0.800), vec2(-0.043, 0.831), vec2(-0.190, 0.862), vec2(-0.340, 0.900), vec2(-0.492, 0.949), vec2(-0.646, 1.004), vec2(-0.800, 1.060), vec2(-0.704, 0.955), vec2(-0.607, 0.850), vec2(-0.500, 0.760), vec2(-0.374, 0.694), vec2(-0.237, 0.644), vec2(-0.100, 0.600), vec2(0.034, 0.560), vec2(0.168, 0.525), vec2(0.300, 0.490), vec2(0.430, 0.449), vec2(0.557, 0.408), vec2(0.680, 0.375), vec2(0.796, 0.355), vec2(0.908, 0.342));
float beakAt(vec2 p){ float d = 9.0, s = 1.0; for(int i = 0; i < BEAK.length(); i++) d = min(d, outlineOf(p, BEAK[i], BEAK[(i + 1) % BEAK.length()], s)); return s * sqrt(d); }
float jawAt(vec2 p){ float d = 9.0, s = 1.0; for(int i = 0; i < JAW.length(); i++) d = min(d, outlineOf(p, JAW[i], JAW[(i + 1) % JAW.length()], s)); return s * sqrt(d); }
float browAt(vec2 p){ float d = 9.0, s = 1.0; for(int i = 0; i < BROW.length(); i++) d = min(d, outlineOf(p, BROW[i], BROW[(i + 1) % BROW.length()], s)); return s * sqrt(d); }

void lay(inout vec3 light, inout vec3 through, vec3 l, float a){ light = mix(light, l, a); through *= 1.0 - a; }

// Its face, h in the head's own measure. Hooked beak, wide open; an eye like a coal in the dark under a heavy brow.
void face(vec2 h, out vec3 light, out vec3 through){
    light = vec3(0.0); through = vec3(1.0);
    float px = 2.0 / (u_res.y * placed() * HEADS), open_ = cry(), heat = 0.06 * beatAt(0.0) + 0.05 * opening();
    const vec2 HINGE = vec2(0.66, -0.24);
    vec2 up = rot(0.08 * open_) * (h - HINGE), low = rot(-0.88 * open_ - 0.03) * (h - HINGE);     // each half in its own measure, turned about the hinge
    float beak = beakAt(up), jaw = jawAt(low);
    #define COVER(d) smoothstep(0.9, -0.9, (d) / px)
    #define EDGE(d, w) exp(min(d, 0.0) / (w))
    // the mouth: the dark between the two, and the furnace down its throat
    vec2 m = h - HINGE;
    float between = smoothstep(-0.02, 0.05, -up.y + 0.30 * up.x) * smoothstep(-0.05, 0.02, low.y);
    float mouth = between * smoothstep(-0.02, 0.02, length(m - 1.28 * dirOf(0.13 - 0.40 * open_)) - 0.80 * open_) * smoothstep(-0.10, -0.04, m.x) * smoothstep(1.02, 0.98, length(m));
    float throat_ = exp(-length(m - vec2(0.12, -0.02)) / 0.24);
    lay(light, through, fire(0.13 + (0.72 + 1.6 * heat) * throat_ * (0.75 + 0.5 * n3(vec3(m * 3.0, 1.7 * u_time)))), mouth);
    // the tongue
    vec2 g = rot(-0.16 * open_ - 0.10) * (m - vec2(0.05, -0.03));
    float tongue = sdSeg(g, vec2(0.10, -0.02), vec2(0.62, 0.03 + 0.05 * sin(3.0 * u_time))) - mix(0.064, 0.015, sat(g.x / 0.62));
    lay(light, through, fire(0.40 + 0.34 * EDGE(tongue, 0.03) * step(0.0, g.y) + 0.25 * throat_ + heat), COVER(tongue) * between);
    // the lower half, darker than the upper
    float edge = EDGE(jaw, 0.026), along = sat(low.x / 1.03);
    lay(light, through, fire(0.46 + 0.10 * along + 0.42 * edge * (0.55 + 0.45 * step(-0.12, low.y)) + 0.16 * exp(-sq((low.y + 0.06) / 0.06)) * along + heat), COVER(jaw));
    // the upper half: lit along its ridge, dark toward the cutting edge, its hook the hottest
    edge = EDGE(beak, 0.026); along = sat(up.x / 1.28);
    float ridge_ = exp(-sq((-beak - 0.10) / 0.055)) * smoothstep(0.25, 0.60, up.y + 0.25 * along), shade = smoothstep(0.02, 0.60, up.y - 0.10 * along);
    float nostril = length((rot(0.5) * (up - vec2(0.45, 0.45))) * vec2(1.0, 2.1)) - 0.062;
    float b = 0.52 + 0.17 * shade + 0.18 * ridge_ + 0.12 * smoothstep(0.75, 1.0, along) + 0.38 * edge + heat;
    b += 0.10 * exp(-abs(up.x - 0.36 - 0.07 * sin(5.0 * up.y)) / 0.018) * step(0.1, up.y);                    // where the horn begins
    b = mix(b, 0.08, COVER(nostril));
    lay(light, through, fire(b), COVER(beak));
    // the dark round the eye
    vec2 e = h - vec2(0.50, 0.33), ee = rot(0.24) * e;
    float socket = exp(-sq(length(ee * vec2(0.72, 1.45)) / 0.46)), streak = exp(-sq((ee.y + 0.07) / 0.15)) * smoothstep(-1.15, -0.2, ee.x) * smoothstep(0.60, 0.15, ee.x);
    lay(light, through, fire(0.16), sat(1.5 * max(socket, 0.8 * streak)) * (1.0 - COVER(beak)));
    // the eye: cut off straight by the brow
    float lid = length(ee - vec2(0.0, -0.10)) - 0.235, under_ = length(ee - vec2(0.0, 0.16)) - 0.235, eye = max(max(lid, under_), ee.y - 0.075);
    light += fire(0.62) * exp(-max(eye, 0.0) / 0.070) * (0.35 + 1.2 * heat);
    lay(light, through, mix(vec3(1.0), dye(C_HOT), 0.5) * (3.0 + 9.0 * heat), COVER(eye));
    // the brow, which throws its shadow on it
    float brow = browAt(h), fibre = n3(vec3(h.x * 2.0, h.y * 16.0 + 3.0 * h.x, 4.0));
    edge = EDGE(brow, 0.030);
    float top_ = h.y - 0.60 + 0.32 * h.x;
    lay(light, through, fire(0.52 + 0.24 * smoothstep(-0.10, 0.12, top_) + 0.24 * (fibre - 0.4) + 0.26 * edge * step(0.0, top_) + heat), COVER(brow) * smoothstep(-0.80, -0.35, h.x));
}

// It burns down from its ends to its heart, as paper does: a thin line of glow eats its way in, and before that it goes dark.
// c: how far from the heart this is. x how much of it is left, y the glow, z how dark it is.
vec3 burning(float c, vec2 at){
    float front = mix(1.24, -0.02, burnt()), on = smoothstep(1.2, 0.95, front);
    float left = front - c - mix(0.06, 0.20, smoothstep(0.05, 0.6, c)) * (n3(vec3(at * 11.0, 5.0)) + 0.4 * n3(vec3(at * 37.0, 9.0)) - 0.7);
    float glow = bell(max(left, 0.0) / 0.014) * on;
    return vec3(smoothstep(-0.004, 0.006, left), glow, bell(max(left, 0.0) / 0.075) * on * (1.0 - glow));
}

void ribbon(out vec3 light, out vec3 through){
    light = vec3(0.0); through = vec3(1.0);
    float here = v_here.x;
    if(here <= 0.0) return;
    vec3 l, g;
    if(v_kind == FACE){
        face(v_at, l, g);
        l = mix(l, fire(1.0 + 0.2 * v_here.y) * (1.0 - dot(g, vec3(1.0 / 3.0))), sat(0.95 * v_here.y));      // white hot as it is born
        vec3 ash = burning(mix(v_how.z, v_how.w, sat((v_at.x + 0.75) / 3.0)), v_q);
        here *= ash.x;
        l = mix(l * (1.0 - 0.85 * ash.z), fire(0.84) * (1.0 - dot(g, vec3(1.0 / 3.0))), ash.y);
        light = l * here; through = mix(vec3(1.0), g, here);
        return;
    }
    if(v_kind == BEAM){
        aim();
        // The light that goes through its feathers goes on in the air, as it does behind a window of coloured glass: each feather throws
        // its own beam. A note runs out along its feather and leaves the end of it as light, and the wave of each beat passes through all.
        float y = reach(v_at.x), side = v_at.y / ROOM_, own = v_what.x;
        vec2 p = gl_FragCoord.xy / (0.5 * u_res.y) - vec2(u_res.x / u_res.y, 1.0);
        float land = HZ + FOC * (cone(abs(p.x) * CAM / FOC) - EYE) / CAM;
        float pane = sq(cos(0.5 * PI * clamp(side, -1.0, 1.0))) * (0.45 + 0.95 * sq(n3(vec3(3.4 * side + 41.0 * own, 0.35 * y - 0.25 * u_time, 0.3 * u_time)))), far = exp(-max(y - 0.85, 0.0) / (0.62 + 0.55 * own)) * smoothstep(BEGINS, BEGINS + 0.45, y) * smoothstep(1.0, 0.7, v_at.x);
        float heard = specSoft(v_how.x, 0.42 * y / 4.267, 3.0), left = burning(v_how.z, v_q).x, wave_ = beating(length(v_q - vec2(0.0, 0.03))), light_ = 0.42 * heard * heard * heard + 0.25 * wave_;
        // Behind the feathers themselves it is a lamp: what they show of it is the colour of the glass, the deeper the more of them it goes through.
        light_ += ((0.42 + 0.30 * u_energy) * smoothstep(1.12, 0.60, y) + (0.70 * wave_ + 0.60 * heard * heard * heard) * smoothstep(1.30, 0.70, y)) * smoothstep(0.02, 0.22, v_how.x);
        light = mix(dye(C_MID), dye(C_HI), 0.55 * v_what.w) * pane * far * left * here * light_ * mix(0.4, 1.0, smoothstep(-0.02, 0.02, p.y - land)) * (1.0 - 0.92 * sat(1.4 * clearing(p)));
        return;
    }
    float t = v_at.x, b = v_at.y, seed = v_what.x, len = v_what.y, wide_ = v_what.z, warm = v_what.w, T = u_time;
    float s = t * len, x = b * wide_, px = 2.0 / (u_res.y * placed()), r = length(v_q - vec2(0.0, 0.03));
    bool free = v_kind == WISP || v_kind == LOCK || v_kind == TRAIN;                      // a flame, not a feather
    float out_ = sat((v_how.x - 0.05) / 0.87);                                           // on the wing: 0 the body .. 1 the tip
    // strokes that run along it, as barbs do and as fire does; and tongues, which lean to its end
    float flow = (free ? 2.6 : v_kind == QUILL ? 0.9 : 0.35) * T, lean = s - 1.3 * abs(x);
    float broad = n3(vec3(2.3 * b + 41.0 * seed, (free ? 5.0 : 6.5) * s - flow, 90.0 * seed)), fine = n3(vec3(7.0 * b + 71.0 * seed, 11.0 * s - 1.7 * flow, 43.0 * seed)), hair = n3(vec3(19.0 * b + 13.0 * seed, 16.0 * s - 1.7 * flow, 7.0 * seed));
    float strokes_ = 1.15 * (broad - 0.5) + 0.65 * (fine - 0.5) + 0.40 * (hair - 0.5);
    float lick = n3(vec3(23.0 * seed + 0.8 * sign(b), 19.0 * lean - 1.6 * T, 0.5 * T + 61.0 * seed)), nib = n3(vec3(51.0 * seed + 0.8 * sign(b), 47.0 * lean - 3.1 * T, 0.7 * T));
    float torn = v_kind == QUILL ? mix(0.30, 0.16, out_) + 0.55 * smoothstep(0.35, 1.0, t) * (1.0 - 0.55 * out_) : v_kind == DOWN ? 0.25 + 0.55 * smoothstep(0.3, 1.0, t) : free ? 0.60 : v_kind == TOE || v_kind == BULK ? 0.0 : 0.16 + 0.22 * smoothstep(0.35, 1.0, t);
    float ends = v_kind == QUILL ? 1.0 - 0.30 * (1.0 - 0.75 * out_) * n3(vec3(2.6 * b + 17.0 * seed, 0.35 * T, 5.0 * seed)) : 1.0;       // it ends in two or three tongues
    float edge_ = outline(v_kind, min(t / ends, 1.0), b, v_here.z) * (1.0 + torn * (1.35 * lick + 0.65 * nib - 1.05));
    float d = min((edge_ - abs(b)) * wide_, 0.7 * (ends - t) * len);
    if(v_kind == BULK) d = min((1.02 - abs(b)) * 0.10, min(t * len + 0.02, 0.6 * (1.0 - t) * len));
    here *= smoothstep(-0.7, 0.9, d / px);
    if(here <= 0.0) return;
    vec3 ash = burning(mix(v_how.z, v_how.w, t), v_q);
    here *= ash.x;
    if(here <= 0.0) return;
    float glow_ = v_here.y;

    float rim = exp(-d / 0.0017), halo_ = exp(-d / 0.0070), n = v_how.x < 0.0 ? 0.0 : note(v_how.x, 0.42 * t), lamp = behind(r), h, clear_ = 0.11, own = 1.0, line = 0.0;       // own: how much of its light is its own; line: its edges and its shaft, which hold the light
    float lap = smoothstep(0.15, -0.85, b);                  // the side that the next one lies on
    if(free){
        // a lock of flame: hot along one side, with threads in it, cooling to its end
        float side = seed < 0.5 ? -b : b, vein = sq(sq(ridge(n3(vec3(2.4 * b + 29.0 * seed, 3.2 * s - 0.55 * flow, 7.0 * seed)))));
        h = warm + 0.80 * strokes_ + 0.20 * vein + 0.12 * side - 0.34 * t * t + 0.20 * lamp + 0.30 * n;
        if(v_kind == TRAIN){
            float u = t * abs(v_how.y);
            h += v_how.y > 0.0 ? 0.30 * smoothstep(0.55, 1.0, u) + 0.30 * smoothstep(0.70, 1.0, t) * smoothstep(1.1, 0.9, v_how.y) : 0.12 * smoothstep(0.62, 1.0, t);
            here *= smoothstep(0.0, 0.10, t) * (v_how.y > 0.0 ? smoothstep(1.03, 0.96, u) : 1.0);
        }
        if(v_kind == WISP) here *= smoothstep(0.0, 0.16, t);
        here *= smoothstep(1.0, 0.62, t + 0.30 * (lick - 0.5)) * smoothstep(0.0, 0.30, d / wide_ + 0.12);
        clear_ = 0.01 + mix(0.05, 0.60, t);
    } else if(v_kind == TOE){
        // horn: dark, with the fire's light on its edges
        bool talon = t > 0.56 && warm >= 0.0;
        float scutes = smoothstep(0.35, 0.0, abs(fract(s * 95.0) - 0.5)) * (talon ? 0.0 : 1.0);
        h = 0.20 + 0.10 * scutes + (talon ? 0.70 : 0.42) * exp(-d / 0.0026) * (b > 0.0 ? 1.0 : 0.65) + 0.30 * exp(-sq((b - 0.30) / 0.22)) * (talon ? 1.0 : 0.4) + 0.10 * lamp;
        clear_ = 0.0;
    } else if(v_kind == BULK){
        h = 0.16 + 0.22 * strokes_ + 0.30 * lamp + 0.40 * exp(-r / 0.09) * (0.4 + 0.6 * lamp);
        here *= smoothstep(0.0, 0.012, d);
        clear_ *= 0.5; own = 0.94;
    } else {
        own = 0.924; line = max(rim, 0.8 * halo_);
        float shaft = exp(-sq(x / 0.0013)) * (1.0 - t), pane = (0.75 + 0.9 * strokes_) * (1.0 - 0.35 * lap), end_ = smoothstep(0.55, 1.0, t + 0.30 * (lick - 0.5));
        // the fire under the row above comes out from below its ends in tongues
        float tongue = 0.08 + 0.62 * sq(n3(vec3(2.1 * b + 53.0 * seed, 0.7 * T, 11.0 * seed))) + 0.25 * (fine - 0.5), u = (t - v_how.y) / (1.0 - v_how.y), root_ = 1.0 - smoothstep(0.0, max(tongue, 0.06), u);
        h = warm + 0.46 * strokes_ + (v_kind == QUILL ? 0.44 : v_kind == DOWN ? 0.24 : 0.34) * lamp * pane + 0.36 * n * (1.0 - 0.4 * abs(b)) - 0.08 * lap;
        if(v_kind == QUILL){
            h = mix(h, 0.74 + 0.20 * lamp + 0.30 * strokes_ - 0.20 * sat(u / max(tongue, 0.06)), 0.90 * root_);
            h += rim * (b > 0.0 ? 0.42 : 0.20) + 0.10 * halo_ + 0.12 * shaft + (0.40 * end_ + 0.04) * (1.0 - smoothstep(0.35, 0.75, out_));
            here *= mix(1.0, smoothstep(1.0, 0.80, t), smoothstep(0.4, 0.8, out_));
        } else if(v_kind == DOWN){
            here *= smoothstep(0.0, 0.20, t + 0.10 * strokes_);
            h += 0.30 * strokes_ + 0.16 * end_ * smoothstep(0.2, 0.6, warm) + 0.16 * rim - 0.10 * lap - 0.16 * (1.0 - smoothstep(0.0, 0.5, t));
        } else {
            h = mix(h, 0.50 + 0.22 * lamp + 0.45 * strokes_, 0.45 * root_ * (v_kind == COVERT_ ? 1.0 : 0.3));
            h += rim * 0.34 * smoothstep(0.30, 0.85, t) + 0.05 * halo_ + 0.06 * shaft;
        }
        clear_ *= mix(1.0, 0.45, lap) * (v_kind == DOWN ? 0.60 : v_kind == QUILL ? 1.0 : 0.85) * clamp(0.80 + 1.6 * strokes_, 0.10, 1.3);      // its barbs show in the light that comes through
    }
    h = min(h, (free ? 0.96 : 1.00) + 0.10 * rim) + 0.55 * glow_;
    h = mix(mix(h, min(h, 0.14), 0.85 * ash.z), 0.80 + 0.10 * strokes_, ash.y);
    l = fire(h) * mix(own, 1.0, line) * (0.85 + 0.15 * u_energy);
    g = clear_ * mix(vec3(1.0), sat(1.25 * dye(mix(C_MID, C_HI, 0.35))), 0.75);        // the glass is the color of the fire
    if(v_kind == QUILL || v_kind == COVERT_ || v_kind == SCALE){
        // The wings. What is behind them shines through: the sky, the shafts of light, each beat. By the body they are the fire that it is
        // made of, and turn to glass on their way out. Small ones lie close: each is less bright, or there would be nothing but edges.
        float mid_ = v_kind == SCALE ? 9.0 : abs(x), lit = min(lamp, 1.2), aa = 0.5 * px, small = v_kind == SCALE ? 1.0 : 1.0 - smoothstep(0.10, 0.24, len);
        float solid = smoothstep(0.26, 0.03, out_ + 0.16 * (broad - 0.5));
        float played = note(v_how.x, max(0.42 * (t + 0.22 * b * b - 0.12 * strokes_), 0.0)) * exp(-sq(b / 0.62));      // a note is a light inside it
        float bright = exp(-d / (0.0011 + aa)), core = exp(-mid_ / (0.0007 + aa)) * (1.0 - t);
        float bevel = smoothstep(0.0010, 0.0032, d) * smoothstep(0.0130, 0.0045, d);              // a ground edge is dark inside its bright line
        float tip = smoothstep(0.42, 1.0, t + 0.30 * (lick - 0.5) + 0.20 * (fine - 0.5)), coal = tip * exp(-d / mix(0.0030, 0.0105, tip));       // where it burns
        float glint = exp(-sq((b - 0.25 - 0.5 * sin(0.21 * u_clock + 5.0 * seed + 3.0 * t)) / 0.075)) * smoothstep(0.0, 0.3, t) * smoothstep(1.0, 0.6, t);
        // One heat for all of it, so that what is dim is red and only what is bright is white.
        h = 0.09 + 0.12 * strokes_ + 0.05 * b + (0.12 + 0.26 * strokes_) * lit + (0.30 + 0.16 * lit) * glint + 0.62 * played;
        h = max(h, core * (0.52 + 0.14 * lit));
        h = mix(h, max(h, 0.56 + (0.36 - 0.12 * small) * smoothstep(0.0, 0.9, t) + 0.12 * lit + 0.25 * played), bright);
        h = mix(h, max(h, 1.02 - 0.17 * small + 0.10 * lit), coal) + (0.30 - 0.12 * small) * tip * (1.0 - coal) * (0.6 + 0.8 * strokes_);
        h = min(h, 1.04 + 0.08 * lit) + 0.55 * glow_;
        h = mix(mix(h, min(h, 0.14), 0.85 * ash.z), 0.80 + 0.10 * strokes_, ash.y);
        vec3 pane = mix(vec3(1.0), sat(1.25 * dye(mix(C_MID, C_HI, 0.35))), 0.48) * 0.95;
        pane *= mix(1.0, 0.45, bevel) * clamp(0.98 + 0.6 * strokes_, 0.5, 1.1) * (1.0 - 0.85 * smoothstep(0.45, 0.85, h));
        l = mix(fire(h), l, solid); g = mix(pane, g, solid);
    }
    // before the moon they are clear
    float moon_ = clearing(gl_FragCoord.xy / (0.5 * u_res.y) - vec2(u_res.x / u_res.y, 1.0));
    here *= 1.0 - 0.92 * sat(1.4 * moon_);
    light = l * here;
    through = mix(vec3(1.0), g, here);
}
#endif
#endif
