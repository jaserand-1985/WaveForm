#version 330 core
// Bloom downsample (13-tap, the Call of Duty: Advanced Warfare filter). First pass reads the
// scene (A/B mixed, so a scene transition blooms correctly) and applies a soft threshold. The same pass can put the
// scene out of focus instead, for behind the logo at a video's end.
uniform sampler2D u_a, u_b, u_r;   // u_r: ring layer, premultiplied (black in every pass but the first)
uniform float u_mix;
uniform float u_wipe, u_aspect;
uniform vec3  u_hub;         // where a wipe starts or ends (p units), and how far the farthest corner is from there
uniform vec2  u_vis_use;     // per scene: 1 = its alpha is disc visibility, 0 = ignore it (feedback state, later passes)
uniform vec2  u_texel;       // 1 / source size
uniform vec2  u_inv_dst;     // 1 / destination size
uniform float u_threshold;   // < 0 : no threshold (every pass but the first)
uniform float u_far;         // > 0 : out of focus, the mean of a disc of this radius (a share of the picture's height)
out vec4 o;

// How much of the second scene shows at uv. A story's looks change with a wipe: the new one opens out of the cover
// (u_wipe 1) or closes in on it from the edges (-1). The same in composite.glsl.
float share(vec2 uv){
    if (u_wipe == 0.0) return u_mix;
    vec2 p = (uv - 0.5) * vec2(2.0 * u_aspect, 2.0) - u_hub.xy;
    float a = atan(p.y, p.x);
    float r = length(p) / u_hub.z * (1.0 + 0.05 * sin(3.0 * a + 1.0) + 0.035 * sin(7.0 * a - 2.0));   // 0 the cover, about 1 the farthest corner
    float far = u_wipe > 0.0 ? u_mix : 1.0 - u_mix;
    float edge = far * 1.5;                                  // past the corners at the end, soft edge and all
    float inside = smoothstep(edge, edge - 0.38, r);
    return u_wipe > 0.0 ? inside : 1.0 - inside;
}

vec3 S(vec2 uv){
    vec4 A = texture(u_a, uv), B = texture(u_b, uv);
    float k = share(uv);
    float vis = clamp(mix(mix(1.0, A.a, u_vis_use.x), mix(1.0, B.a, u_vis_use.y), k), 0.0, 1.0);
    vec4 r = texture(u_r, uv) * vis;                  // the world may stand in front of the disc and ring
    return mix(A.rgb, B.rgb, k) * (1.0 - r.a) + r.rgb;
}

void main(){
    vec2 uv = gl_FragCoord.xy * u_inv_dst, t = u_texel;
    if (u_far > 0.0){                                    // composite.glsl smooths what lies between these
        vec3 sum = vec3(0.0);
        for (int n = 0; n < 40; n++){
            float r = u_far * sqrt((float(n) + 0.5) / 40.0), turn = 2.3999632 * float(n);
            sum += min(S(uv + r * vec2(cos(turn) / u_aspect, sin(turn))), vec3(3.0));
        }
        o = vec4(sum / 40.0, 1.0);
        return;
    }
    vec3 a = S(uv + t * vec2(-2, 2)), b = S(uv + t * vec2(0, 2)), c = S(uv + t * vec2(2, 2));
    vec3 d = S(uv + t * vec2(-2, 0)), e = S(uv), f = S(uv + t * vec2(2, 0));
    vec3 g = S(uv + t * vec2(-2, -2)), h = S(uv + t * vec2(0, -2)), i = S(uv + t * vec2(2, -2));
    vec3 j = S(uv + t * vec2(-1, 1)), k = S(uv + t * vec2(1, 1)), l = S(uv + t * vec2(-1, -1)), m = S(uv + t * vec2(1, -1));
    vec3 col = e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
    if (u_threshold >= 0.0){
        float br = max(col.r, max(col.g, col.b)), knee = 0.5 * u_threshold + 1e-4;
        float soft = clamp(br - u_threshold + knee, 0.0, 2.0 * knee);
        col *= max(soft * soft / (4.0 * knee), br - u_threshold) / max(br, 1e-4);
    }
    o = vec4(col, 1.0);
}
