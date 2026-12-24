/* meta
{"title": "Footage", "family": "film", "roles": ["pick"], "energy": 2, "mood": [0.5, 0.5],
 "demo_palette": "ice", "affinity": [],
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0},
 "post": {"bloom": 0.0, "threshold": 4.0, "vignette": 0.0, "ca": 0.0, "grain": 0.0, "punch": 0.0, "punch_impact": 0.0, "flash": 0.0, "build": 0.0}}
*/
// Footage. The picture is a video that was made elsewhere for this song, in Unreal Engine for one (engine/src/footage.rs): every pixel
// of it as it is, so nothing here moves with the music. What the music does to it, and how far the song is, are in the video itself. The
// logo, the title and the lyrics lie over it as over any look.
//
// A song without a video of its own shows a film's leader instead, and the hand on it goes round once in the song.

uniform sampler2D u_footage;      // as large as the picture, its top row first
uniform float u_has_footage;
#define WF_LEAST -4.0            // the light that a bright pure color comes from is below zero in the others

// The light that the final pass (shaders/post/composite.glsl, tonemap) makes this color of.
vec3 undeveloped(vec3 shown){
    vec3 v = pow(shown, vec3(2.2));
    vec3 a = 2.51 - 2.43 * v, b = 0.03 - 0.59 * v, c = -0.14 * v;
    vec3 light = (-b + sqrt(b * b - 4.0 * a * c)) / (2.0 * a);
    float all = (sqrt(1.0 + 0.096 * (light.r + light.g + light.b)) - 1.0) / 0.048;
    return light - 0.008 * all * all;
}

vec3 leader(vec2 p){
    float r = length(p), px = 2.0 / u_res.y;
    float turn = fract(atan(p.x, p.y) / TAU);
    #define LINE(d, w) smoothstep(w + px, w - px, abs(d))
    vec3 c = mix(u_pal[0], u_pal[1], 0.35) * (0.5 + 0.3 * smoothstep(1.8, 0.0, r));
    c += u_pal[1] * 0.35 * step(turn, progress()) * smoothstep(0.7 + px, 0.7 - px, r);
    float lines = max(max(LINE(r - 0.7, 0.006), LINE(r - 0.6, 0.004)), max(LINE(p.x, 0.0025), LINE(p.y, 0.0025)));
    c += u_pal[3] * 0.6 * lines;
    float a = TAU * progress();
    vec2 to = vec2(sin(a), cos(a));
    c += u_pal[4] * LINE(dot(p, vec2(to.y, -to.x)), 0.005) * step(0.0, dot(p, to)) * smoothstep(0.7 + px, 0.7 - px, r);
    return c * (1.0 + 0.25 * u_kick * u_big);
}

vec4 scene(vec2 p, vec2 uv){                            // alpha 0: the cover's disc does not show
    if (u_has_footage < 0.5) return vec4(leader(p), 0.0);
    ivec2 at = ivec2(gl_FragCoord.xy);
    return vec4(undeveloped(texelFetch(u_footage, ivec2(at.x, int(u_res.y) - 1 - at.y), 0).rgb), 0.0);
}
