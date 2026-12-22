#version 330 core
// Final pass: scene (A/B mix) + ring layer + bloom -> lens -> tone map -> grade -> grain -> cover -> title -> 8 bit.
// Written upside down on purpose: glReadPixels returns the bottom row first, ffmpeg wants the top.
uniform sampler2D u_a, u_b, u_bloom, u_overlay, u_cover, u_r;   // u_r: ring layer, premultiplied
uniform vec3  u_disc;        // disc centre (p units) and radius this frame (gl.disc_radius)
uniform float u_cover_k;     // cover sprite: disc diameter / sprite side (one transparent pixel all round)
uniform vec2  u_vis_use;     // per scene: 1 = its alpha is disc visibility, 0 = ignore it (feedback state)
uniform float u_cover_haze;  // share of the bloom screened over the cover
uniform vec2  u_disc_light;  // per scene: the pixels under the badge carry gain and two emission weights
uniform vec3  u_meter_left, u_meter_right; // sampled from the recoloured badge
uniform vec2  u_res;
uniform float u_mix;
uniform float u_wipe, u_aspect;
uniform vec3  u_hub;         // where a wipe starts or ends (p units), and how far the farthest corner is from there
uniform float u_bloom_k, u_exposure, u_vignette, u_ca, u_grain, u_sat, u_contrast;
uniform float u_vignette_k;                       // the song's own (cover.framing): the vignette's darkening to this power, 1 as the look has it
uniform float u_fade;        // 0 = black .. 1
uniform float u_flash;       // drop impact flash
uniform float u_punch;       // zoom-in on kicks, fraction of the frame
uniform float u_overlay_a;   // title / emblem overlay opacity
uniform float u_frame;

// Lyrics (stviz/lyrics.py, Track.bind): up to three line pictures at once. Each is drawn at twice its screen size,
// mipmapped: R the letters, G a tight blur of them (the dark edge that keeps them readable), B a wide blur (glow).
uniform float u_lyr_on;
uniform sampler2D u_l0, u_l1, u_l2;
uniform vec4 u_lb0, u_lb1, u_lb2;       // centre x, y (pixels from the top left) and half size on screen at scale 1
uniform vec4 u_lk0, u_lk1, u_lk2;       // scale x, y, opacity, fill (texture u sung so far)
uniform vec4 u_lm0, u_lm1, u_lm2;       // mode, letters' left (u; rise: one em in u), ink width (px), words (rise) or hairline offset (px);
                                        // karaoke: y one em in u, z and w a long line's second row: its top (v; 0 for one
                                        // row) and its fill; rise: z that top
uniform vec4 u_lw0[32], u_lw1[32];      // rise: each word's x0, x1 (u; 2 more on a second row), how far it has risen 0..1, its glow 0..1
uniform vec3 u_lyr_accent;              // the sung colour (display space)
uniform float u_lyr_glow;               // how much the sung part glows (more on a kick, most when a drop lands)
uniform float u_lyr_scrim;              // a soft dark band at the bottom (cinema, and every style on a world): how dark
uniform vec2  u_lyr_band;               // that band's top and bottom, pixels
out vec4 o;

uint  hashu(uint x){ x ^= x >> 16; x *= 0x7feb352dU; x ^= x >> 15; x *= 0x846ca68bU; x ^= x >> 16; return x; }
float rnd(vec2 px, float k){ return float(hashu(uint(px.x) ^ hashu(uint(px.y) ^ hashu(uint(u_frame + k * 7919.0)))) >> 8) / 16777216.0; }

// How much of the second scene shows at uv. A story's looks change with a wipe: the new one opens out of the cover
// (u_wipe 1) or closes in on it from the edges (-1). The same in down.glsl.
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

float V(vec4 A, vec4 B, float k){        // disc visibility: the world's alpha
    return clamp(mix(mix(1.0, A.a, u_vis_use.x), mix(1.0, B.a, u_vis_use.y), k), 0.0, 1.0);
}

vec3 S(vec2 uv){
    vec4 A = texture(u_a, uv), B = texture(u_b, uv);
    float k = share(uv);
    vec4 r = texture(u_r, uv) * V(A, B, k);
    return mix(A.rgb, B.rgb, k) * (1.0 - r.a) + r.rgb;
}

vec3 tonemap(vec3 c){
    float s = c.r + c.g + c.b;
    c += 0.008 * s * s;                 // crosstalk: very bright saturated light burns to white (hot cores)
    return clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), 0.0, 1.0);   // ACES fit (Narkowicz)
}

// Rise: the word nearest to texture u (wa) and, when u is in the gap between two words, the one across it (wb), with
// how much of wb to take: 0 in a word, a half in the middle of a gap. What a word looks like (its height while it
// rises, its opacity, its shadow) so blends across the gap and never changes at a line. par: for the glow, which is
// in two layers (B: the 1st, 3rd ... word's, A: the 2nd, 4th ...'s), each layer's height and how lit it is, as an
// average over its words weighted by how near they are (em: one em in u): smooth everywhere, so no edge.
void rise_words(int slot, float x, float n, float em, out vec4 wa, out vec4 wb, out float mb, out vec4 par){
    float da = 1e9, db = 1e9;
    wa = vec4(0.0, 0.0, 1.0, 0.0);
    wb = wa;
    vec4 acc = vec4(0.0);
    vec2 sum = vec2(1e-6);
    for (int i = 0; i < 32; i++){
        if (float(i) >= n) break;
        vec4 w = slot == 0 ? u_lw0[i] : u_lw1[i];
        float d = max(w.x - x, x - w.y);                   // < 0 inside the word
        if (d < da){ db = da; wb = wa; da = d; wa = w; }
        else if (d < db){ db = d; wb = w; }
        float o = max(d, 0.0) / (0.6 * em);
        float k = exp(-o * o) + 1e-4;
        if ((i & 1) == 0){ acc.xy += k * vec2(1.0 - w.z, w.w); sum.x += k; }
        else             { acc.zw += k * vec2(1.0 - w.z, w.w); sum.y += k; }
    }
    bool between = da >= 0.0 && db < 1e8 && (x - 0.5 * (wa.x + wa.y)) * (x - 0.5 * (wb.x + wb.y)) < 0.0;
    mb = between ? 0.5 * (1.0 - smoothstep(0.0, 1.0, (db - da) / max(da + db, 1e-5))) : 0.0;
    par = vec4(acc.xy / sum.x, acc.zw / sum.y);
}

// One line picture over c (display space). px: this pixel, from the top left.
vec3 lyric(vec3 c, vec2 px, sampler2D tex, vec4 box, vec4 look, vec4 mode, int slot){
    float m = mode.x;
    vec2 local = (px - box.xy) / look.xy;
    vec2 uv = local / (2.0 * box.zw) + 0.5;
    vec2 gx = dFdx(uv), gy = dFdy(uv);             // in uniform control flow: the mip level for the sampling below
    if (m < 0.5 || look.z <= 0.0 || any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) return c;

    float a = look.z * u_fade;
    // a soft window inside the picture: blurs never show its edges
    float inside = smoothstep(0.0, 0.08, uv.x) * smoothstep(1.0, 0.92, uv.x) * smoothstep(0.0, 0.22, uv.y) * smoothstep(1.0, 0.78, uv.y);
    vec3 rest = vec3(0.66);                        // not sung yet: a quieter white
    vec3 sung = mix(vec3(1.0), u_lyr_accent, 0.32);
    float lit = 0.0, glow = 0.0, edge = 0.55;
    // Karaoke and rise, a long line on two rows: the second is under mode.z (texture v; 0 for one row). The glows of
    // the two blend over 0.15 em (mode.y: one em in u) each side of the gap between them, so neither has an edge there.
    float gap = abs(uv.y - mode.z), band = 0.15 * mode.y * box.z / box.w;
    if (m > 4.5){                                  // highlight: the whole line lit at once (look.w: how much, 0..1)
        lit = look.w;
        glow = 0.55 * look.w;
    } else if (m < 1.5){                           // karaoke: brightens and takes colour as it is sung
        float feather = 0.004 + 0.75 * (abs(gx.x) + abs(gy.x));
        float row = mode.z > 0.0 ? smoothstep(mode.z - band, mode.z + band, uv.y) : 0.0;   // the second row, sung as far as mode.w
        lit = mix(smoothstep(look.w + feather, look.w - feather, uv.x), smoothstep(mode.w + feather, mode.w - feather, uv.x), row);
        glow = 0.55 * mix(smoothstep(look.w + 0.05, look.w - 0.10, uv.x), smoothstep(mode.w + 0.05, mode.w - 0.10, uv.x), row);
    } else if (m < 2.5){                           // the next line: quiet
        rest = vec3(0.80);
        edge = 0.45;
    } else if (m < 3.5){                           // rise: word by word, each at its own height and opacity
        vec4 wa, wb, par;
        float mb;
        bool low = mode.z > 0.0 && uv.y > mode.z;  // on a long line's second row: its words are 2 further on
        rise_words(slot, low ? uv.x + 2.0 : uv.x, mode.w, max(mode.y, 1e-4), wa, wb, mb, par);
        if (mode.z > 0.0 && gap < band){           // by the gap between the rows: both rows' glow, blended
            vec4 wa2, wb2, par2;
            float mb2;
            rise_words(slot, low ? uv.x : uv.x + 2.0, mode.w, max(mode.y, 1e-4), wa2, wb2, mb2, par2);
            par = mix(par2, par, 0.5 + 0.5 * smoothstep(0.0, band, gap));
        }
        float va = uv.y - (1.0 - wa.z) * 0.14, vb = uv.y - (1.0 - wb.z) * 0.14;   // still rising from below
        if (low){ va = max(va, mode.z); vb = max(vb, mode.z); }                    // (on the second row, not the first's letters)
        vec4 sa = textureGrad(tex, vec2(uv.x, va), gx, gy);
        vec4 sb = textureGrad(tex, vec2(uv.x, vb), gx, gy);
        float vwin = smoothstep(0.0, 0.22, uv.y) * smoothstep(1.0, 0.78, uv.y);        // nothing reaches the top or bottom
        float letters = mix(sa.r * wa.z, sb.r * wb.z, mb) * a * vwin;
        float shade = mix(sa.g * wa.z, sb.g * wb.z, mb) * a * vwin;
        vec3 ink_r = mix(vec3(0.95), sung, mix(wa.w, wb.w, mb));                       // a word once sung settles to white
        c *= 1.0 - 0.55 * shade;
        float ge = textureGrad(tex, vec2(uv.x, uv.y - par.x * 0.14), gx, gy).b * par.y;   // each word's own glow
        float go = textureGrad(tex, vec2(uv.x, uv.y - par.z * 0.14), gx, gy).a * par.w;
        c += u_lyr_accent * (ge + go) * 0.8 * u_lyr_glow * inside * look.z * u_fade;
        return mix(c, ink_r, clamp(letters, 0.0, 1.0));
    } else {                                       // cinema: quiet, and a hairline that draws itself
        rest = vec3(0.94);
        edge = 0.40;
    }
    vec4 s = textureGrad(tex, uv, gx, gy);
    vec3 ink = mix(rest, sung, lit);
    c *= 1.0 - edge * s.g * a;                                                 // a dark edge: readable on any cover
    c += u_lyr_accent * s.b * glow * u_lyr_glow * inside * look.z * u_fade;   // the sung part glows
    c = mix(c, ink, clamp(s.r, 0.0, 1.0) * a);
    if (m > 3.5 && m < 4.5){                       // cinema's hairline
        float y = local.y - mode.w;                                            // pixels under the hairline's centre
        float x = (local.x / box.z * 0.5 + 0.5) - mode.y;                      // texture u from the letters' left
        float len = mode.z / (2.0 * box.z);                                    // the letters' width in u
        float t = clamp(x / max(len, 1e-4), -1.0, 2.0);
        float th = max(0.0007 * u_res.y, 0.75);
        float line = smoothstep(th + 0.75, th - 0.75, abs(y)) * step(0.0, t) * step(t, look.w);
        float head = exp(-abs(t - look.w) * 40.0) * smoothstep(3.0 * th, 0.0, abs(y)) * step(0.0, t);
        c = mix(c, vec3(0.94), line * 0.85 * a);
        c += u_lyr_accent * head * 0.9 * a * step(0.002, look.w) * step(look.w, 0.998);
    }
    return c;
}

void main(){
    vec2 fuv = gl_FragCoord.xy / u_res;           // fuv.y = 0 is the TOP row of the video
    vec2 d = vec2(fuv.x, 1.0 - fuv.y) - 0.5;
    vec2 uv = 0.5 + d * (1.0 - u_punch);
    vec2 ca = d * u_ca * dot(d, d);               // radial chromatic aberration, nothing in the centre
    vec3 c = vec3(S(uv + ca).r, S(uv).g, S(uv - ca).b);
    vec3 bloom = texture(u_bloom, uv).rgb * u_bloom_k;
    c += bloom;
    c = c * u_exposure * (1.0 + 1.5 * u_flash) + 0.08 * u_flash;

    float vg = smoothstep(1.15, 0.25, length(d * vec2(u_res.x / u_res.y, 1.0)));
    float vk = mix(1.0, vg, u_vignette);
    c *= u_vignette_k == 1.0 ? vk : pow(max(vk, 0.0), u_vignette_k);   // 0 none, 2 its darkening squared: deeper, never past black

    c = pow(tonemap(c), vec3(1.0 / 2.2));
    c = mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, u_sat);
    c = (c - 0.5) * u_contrast + 0.5;
    c += (rnd(gl_FragCoord.xy, 0.0) - 0.5) * u_grain;                       // film grain
    c *= u_fade;

    // album cover at the disc, in the scene's own coordinates, so it rides the kick zoom and the pulse
    vec2 p = (uv - 0.5) * vec2(2.0 * u_res.x / u_res.y, 2.0);
    vec2 q = (p - u_disc.xy) / max(u_disc.z, 1e-4);
    // Nothing past the sprite's own edge: a disc drawn smaller (lyrics) reads its mipmaps, whose border is not clear.
    vec4 cv = texture(u_cover, 0.5 + vec2(0.5, -0.5) * q * u_cover_k) * step(max(abs(q.x), abs(q.y)) * u_cover_k, 1.0);
    vec4 A = texture(u_a, uv), B = texture(u_b, uv);
    float k = share(uv);
    if (u_disc_light.x + u_disc_light.y > 0.0 && cv.a > 0.0){
        // Use only pixels completely behind the opaque part of the ring.
        float inset = smoothstep(2.5, 4.5, (1.0 - length(q)) * u_disc.z * u_res.y * 0.5);
        vec3 unit = vec3(1.0, 0.0, 0.0);
        vec3 light = mix((A.rgb - unit) * u_disc_light.x, (B.rgb - unit) * u_disc_light.y, k);
        vec3 emission = u_meter_left * light.g + u_meter_right * light.b;
        cv.rgb = min(cv.rgb + inset * (cv.rgb * light.r + emission), vec3(cv.a));
    }
    cv *= V(A, B, k) * u_fade;
    vec3 hz = pow(tonemap(bloom * u_exposure), vec3(1.0 / 2.2)) * u_cover_haze;
    c = c * (1.0 - cv.a) + cv.rgb + hz * max(cv.a - cv.rgb, 0.0);          // screen blend of the haze, premultiplied
    vec4 ov = texture(u_overlay, fuv) * u_overlay_a * u_fade;               // premultiplied alpha
    c = c * (1.0 - ov.a) + ov.rgb;

    if (u_lyr_on > 0.5){                                                     // lyrics, over everything, after the grade
        vec2 px = gl_FragCoord.xy;                                           // the video is drawn upside down: y from the top
        if (u_lyr_scrim > 0.0)
            c *= 1.0 - u_lyr_scrim * u_fade * smoothstep(u_lyr_band.x, u_lyr_band.y, px.y);
        c = lyric(c, px, u_l0, u_lb0, u_lk0, u_lm0, 0);
        c = lyric(c, px, u_l1, u_lb1, u_lk1, u_lm1, 1);
        c = lyric(c, px, u_l2, u_lb2, u_lk2, u_lm2, 2);
    }

    c += (rnd(gl_FragCoord.xy, 1.0) + rnd(gl_FragCoord.xy, 2.0) - 1.0) / 255.0;   // TPDF dither: no banding
    o = vec4(c, 1.0);
}
