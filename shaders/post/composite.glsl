#version 330 core
// Final pass: scene (A/B mix) + ring layer + bloom -> lens -> tone map -> grade -> grain -> cover -> title -> logo -> lyrics -> 8 bit.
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
uniform vec2  u_overlay_a;   // how much shows of the title card, and of what is above it: the title under the logo at the end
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

// The owner's logo in glass (engine/src/logo.rs). Its picture, the "plate", has clear room round the letters.
uniform float u_logo_on;
uniform sampler2D u_logo;               // its own light, times how much of the pixel it covers, and that; mipmapped
uniform sampler2D u_logo_slope;         // half as fine: which way the glass slopes (128 is flat), the light where the arm turns back, left and right
uniform sampler2D u_logo_arm;           // the upright arm, like the plate
uniform vec4 u_logo_box;                // the plate's middle (pixels from the top left), the video's pixels to one of its own, how much of all this shows
uniform vec4 u_logo_size;               // the plate's size and the letters' size, in its pixels
uniform vec4 u_logo_light;              // the light of clear glass, of lit glass, how much the glass holds back, its glow
uniform vec3 u_logo_fill;               // lit from the left as far as here (share of the letters' width), how wide the border is, how far the glass bends (pixels)
uniform vec4 u_logo_pivot;              // where the arm turns: on the plate, and in the arm's picture
uniform vec4 u_logo_swing;              // its lean's sine and cosine, its picture's pixels to one of the plate's (0: no arm)
uniform vec2 u_logo_arm_size, u_logo_turns;
uniform vec3 u_logo_a, u_logo_b, u_logo_c;   // what its cyan, its violet and its green become, each as bright as white
uniform float u_logo_dyed;
uniform vec3 u_comet;                   // where its head is on its way (points), its light, seconds since the credit began (below 0: no credit)
uniform vec4 u_comet_way[50];           // that way, two points in each, in the letters' pixels
uniform vec2 u_credit;                  // how dark and how soft the picture behind it is
uniform sampler2D u_soft;               // the scenes out of focus
uniform vec2 u_logo_circle;             // how far it is on its way into the circle, and how much the circle has of it
const int WAY = 100;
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

// How the cover's picture runs from pixel to pixel, for its mip level, where the glass looks at another place too.
vec2 cover_x, cover_y;
vec2 cover_uv(vec2 uv){
    vec2 p = (uv - 0.5) * vec2(2.0 * u_res.x / u_res.y, 2.0);
    return 0.5 + vec2(0.5, -0.5) * (p - u_disc.xy) / max(u_disc.z, 1e-4) * u_cover_k;
}

// The scenes out of focus, which down.glsl made at half the size from forty samples: with what lies between them smoothed.
vec3 focus(vec2 uv){
    vec3 sum = texture(u_soft, uv).rgb;
    for (int i = 0; i < 6; i++){
        float a = 1.0471976 * float(i);
        sum += texture(u_soft, uv + 0.0025 * u_credit.y * vec2(cos(a) / u_aspect, sin(a))).rgb;
    }
    return sum / 7.0;
}

// The cover's disc out of focus as well. q: from its middle, 1 at its edge. far: the radius, in the same measure.
vec4 cover_focus(vec2 q, float far){
    float r = length(q), shows = smoothstep(1.0 + far, 1.0 - far, r);
    if (shows <= 0.0 || u_disc.z < 1e-3) return vec4(0.0);
    vec3 sum = vec3(0.0);
    float wide = max(1.0, 0.18 * far * u_disc.z * u_res.y);                 // each sample as wide as the way to the next
    for (int i = 0; i < 24; i++){
        float a = 2.3999632 * float(i);
        vec2 at = q + far * sqrt((float(i) + 0.5) / 24.0) * vec2(cos(a), sin(a));
        at *= min(1.0, 0.93 / max(length(at), 1e-4));                       // its own colours up to its edge
        vec4 c = textureGrad(u_cover, 0.5 + vec2(0.5, -0.5) * at * u_cover_k, wide * cover_x, wide * cover_y);
        sum += c.rgb / max(c.a, 0.05);
    }
    return vec4(sum / 24.0, 1.0) * shows;
}

// The picture at fuv (0 at the top), all but what lies over it: developed, with its grain, its cover and the dark for the credit.
vec3 shot(vec2 fuv){
    vec2 d = vec2(fuv.x, 1.0 - fuv.y) - 0.5;
    vec2 uv = 0.5 + d * (1.0 - u_punch);
    vec2 ca = d * u_ca * dot(d, d);               // radial chromatic aberration, nothing in the centre
    vec3 c = u_credit.y < 1.0 ? vec3(S(uv + ca).r, S(uv).g, S(uv - ca).b) : vec3(0.0);
    if (u_credit.y > 0.0) c = mix(c, focus(uv), smoothstep(0.0, 0.3, u_credit.y));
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
    vec2 q = ((uv - 0.5) * vec2(2.0 * u_res.x / u_res.y, 2.0) - u_disc.xy) / max(u_disc.z, 1e-4);
    // Nothing past the sprite's own edge: a disc drawn smaller (lyrics) reads its mipmaps, whose border is not clear.
    // Behind the logo it is out of focus and darker.
    float far = max(0.032 * u_credit.y / max(u_disc.z, 1e-4), 0.24 * u_logo_circle.y);
    vec4 cv = far > 0.004 ? cover_focus(q, far) : textureGrad(u_cover, cover_uv(uv), cover_x, cover_y) * step(max(abs(q.x), abs(q.y)) * u_cover_k, 1.0);
    cv.rgb *= 1.0 - 0.5 * u_logo_circle.y;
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
    // Darkest in the middle, where the credit's glass is.
    return c * (1.0 - u_credit.x * mix(0.72, 1.0, smoothstep(0.55, 0.10, abs(fuv.y - 0.5))));
}

// --- the logo

float bump(float x){ return exp(-x * x); }

// Its colours turned into the look's: its cyan to one, its violet and its green to two others. Each stays as pale or as deep
// as it is and as light, so white stays white and clear glass clear.
vec3 dye(vec3 c){
    if (u_logo_dyed < 0.5) return c;
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722)), top = max(max(c.r, max(c.g, c.b)), 1e-3), low = min(c.r, min(c.g, c.b));
    float violet = smoothstep(-0.20, 0.10, (c.r - c.g) / top), green = smoothstep(-0.06, 0.16, (c.g - c.b) / top) * (1.0 - violet);
    float deep = clamp(1.65 * (top - low) / top, 0.0, 1.0);
    vec3 to = l * (1.0 + 0.55 * violet * deep) * mix(vec3(1.0), mix(mix(u_logo_a, u_logo_b, violet), u_logo_c, green), deep);
    float over = max(max(to.r, max(to.g, to.b)) - 1.0, 0.0);
    return min(to, 1.0) + 0.35 * over;                                      // past what a channel can show, towards white
}

// The light of the picture round a place of the glass, as its cut edges mirror it: each from the side it faces.
vec3 round_(vec2 px, vec2 slope){
    vec2 at = clamp((px - slope * vec2(0.34, 0.42) * u_res.y) / u_res, 0.0, 1.0);
    return pow(tonemap(textureLod(u_bloom, vec2(at.x, 1.0 - at.y), 0.0).rgb * u_bloom_k * u_exposure), vec3(1.0 / 2.2)) * u_fade;
}

vec2 way(float at){                                                          // the comet's place, `at` points along its way
    at = clamp(at, 0.0, float(WAY) - 1.001);
    int i = int(at), j = i + 1;
    vec2 a = (i & 1) == 0 ? u_comet_way[i / 2].xy : u_comet_way[i / 2].zw;
    vec2 b = (j & 1) == 0 ? u_comet_way[j / 2].xy : u_comet_way[j / 2].zw;
    return mix(a, b, at - float(i));
}

float hash1(float x){ return float(hashu(uint(x * 131.0 + 7.0)) >> 8) / 16777216.0; }

// The comet: a white head with a feather of light behind it, in the look's colours, and the sparks it leaves.
// p: this pixel, in the letters' pixels. h: how high the letters' picture is, one of them so many of the video's.
vec3 comet(vec2 p, float h, float scale){
    const float TAIL = 30.0;
    float head = u_comet.x, light = u_comet.y;
    vec3 sum = vec3(0.0);
    vec3 a = min(u_logo_a, vec3(1.6)), b = min(u_logo_b, vec3(1.6));
    if (light > 0.0 && head > 0.0){
        // the nearest place on its way, no farther back than its tail is long
        float best = 1e9, at = 0.0, side = 1.0;
        for (int k = 0; k < 30; k++){
            float to = head - float(k), from = to - 1.0;
            if (to <= 0.0) break;
            vec2 A = way(max(from, 0.0)), D = way(to) - A;
            float t = clamp(dot(p - A, D) / max(dot(D, D), 1e-6), 0.0, 1.0);
            vec2 q = p - A - D * t;
            float far = length(q);
            if (far < best){ best = far; at = float(k) + 1.0 - t; side = sign(D.x * q.y - D.y * q.x); }
        }
        float off = side * best / h, s = at / TAIL;
        // three barbs, which spread behind the head and close again at the tail's end
        for (int j = -1; j <= 1; j++){
            float t = clamp(s + 0.045 * abs(float(j)) * (j < 0 ? 1.6 : 1.0), 0.0, 1.0);
            float where_ = float(j) * 0.052 * sin(3.14159 * pow(t, 0.62)) + 0.012 * sin(9.0 * t + 2.0 * float(j)) * t;
            float wide = mix(0.026, 0.006, t) * (j == 0 ? 1.0 : 0.72) + 0.75 / (scale * h);
            float glow = pow(1.0 - t, 1.5) * smoothstep(0.0, 0.02 + 0.05 * abs(float(j)), s + 0.02);
            vec3 hue = mix(mix(vec3(1.0), a, smoothstep(0.02, 0.30, t)), b, smoothstep(0.35, 0.95, t));
            sum += hue * glow * (1.25 * bump((off - where_) / wide) + 0.22 * bump((off - where_) / (4.0 * wide + 0.02)));
        }
        // the head's fire, its rays and a breath of the spectrum round it
        vec2 v = (p - way(head)) / h;
        float r = length(v), turn = atan(v.y, v.x) + 0.35 * u_comet.z;
        sum += vec3(1.0) * (1.5 * bump(r / 0.055) + 0.35 * bump(r / 0.16)) + a * 0.16 * exp(-r / 0.22);
        float rays = 0.0;
        for (int k = 0; k < 3; k++){
            float x = abs(sin(turn + 1.0472 * float(k) + 0.4 * float(k * k)));
            rays += exp(-x * (18.0 + 90.0 * r)) * exp(-r / (0.42 - 0.09 * float(k)));
        }
        sum += mix(vec3(1.0), a, 0.5) * 0.30 * rays;
        float fan = 0.5 + 0.5 * sin(7.0 * turn + 2.0 * sin(3.0 * turn));
        sum += mix(a, b, smoothstep(0.35, 0.95, r)) * 0.055 * fan * fan * bump((r - 0.62) / 0.24);
        sum *= light;
    }
    // sparks: each is born where the head passes, drifts, twinkles and goes out
    for (int i = 0; i < 56; i++){
        float n = float(i), born = (n + hash1(n)) / 56.0 * float(WAY - 1), age = (head - born) / 30.0;    // 30 points a second
        if (age < 0.0 || age > 3.4) continue;
        vec2 throw_ = vec2(hash1(n + 60.3) - 0.5, hash1(n + 131.7) - 0.5);
        vec2 at = way(born) + h * (0.20 * throw_ + 0.10 * throw_ * age + vec2(0.0, 0.018 * age * age));
        float size = (0.0045 + 0.006 * hash1(n + 201.1)) * h + 0.5 / scale;
        float twinkle = 0.55 + 0.45 * sin(age * (9.0 + 9.0 * hash1(n + 260.9)) + 6.28 * hash1(n + 300.0));
        float x = length(p - at) / size;
        if (x > 5.0) continue;
        sum += mix(vec3(1.0), hash1(n + 340.0) < 0.5 ? a : b, 0.55) * twinkle * smoothstep(0.0, 0.12, age) * exp(-1.15 * age) * (bump(x) + 0.10 * bump(x / 2.6));
    }
    return sum;
}

vec3 logo(vec3 c, vec2 px){
    float scale = u_logo_box.z, shows = u_logo_box.w;
    if (u_logo_circle.x > 0.0){                                             // the world may stand in front of the circle
        vec2 at = 0.5 + (vec2(px.x, u_res.y - px.y) / u_res - 0.5) * (1.0 - u_punch);
        shows *= mix(1.0, V(texture(u_a, at), texture(u_b, at), share(at)), u_logo_circle.x);
    }
    vec2 size = u_logo_size.xy, room = 0.5 * (size - u_logo_size.zw);
    vec2 p = (px - u_logo_box.xy) / scale + 0.5 * size, uv = p / size;       // on the plate
    vec2 let_ = p - room;                                                    // from the letters' top left
    bool credit = u_comet.z >= 0.0;
    float h = u_logo_size.w;
    vec3 sum = c;
    if (all(greaterThan(uv, vec2(0.0))) && all(lessThan(uv, vec2(1.0)))){
        float lod = max(-log2(scale), 0.0);
        vec4 g = textureLod(u_logo, uv, max(lod - 0.35, 0.0));
        vec4 s = textureLod(u_logo_slope, uv, max(lod - 1.35, 0.0));
        // soft copies of it, for its glow and its shade; nothing at the plate's edge
        vec2 e = exp2(5.0) / size;
        vec4 wide = 0.25 * (textureLod(u_logo, uv + e * vec2(0.5, 0.5), 5.0) + textureLod(u_logo, uv + e * vec2(-0.5, 0.5), 5.0)
                          + textureLod(u_logo, uv + e * vec2(0.5, -0.5), 5.0) + textureLod(u_logo, uv + e * vec2(-0.5, -0.5), 5.0));
        wide = 0.6 * wide + 0.4 * textureLod(u_logo, uv, max(3.4, lod));
        vec2 rim = smoothstep(vec2(0.0), 0.8 * room / size, uv) * smoothstep(vec2(0.0), 0.8 * room / size, 1.0 - uv);
        wide *= rim.x * rim.y;

        float x = let_.x / u_logo_size.z, border = u_logo_fill.y;
        float lit = 1.0 - smoothstep(u_logo_fill.x - border, u_logo_fill.x + border, x);
        float front = bump((x - u_logo_fill.x) / (1.4 * border)) * smoothstep(-0.02, 0.02, u_logo_fill.x) * smoothstep(1.04, 0.99, u_logo_fill.x);
        float light = mix(u_logo_light.x, u_logo_light.y, lit) + 0.22 * u_logo_light.y * front;
        if (credit && u_comet.y > 0.0)                                       // the comet lights the glass it passes
            light += 1.1 * u_comet.y * exp(-length(let_ - way(max(u_comet.x, 0.0))) / (0.26 * h));

        sum *= 1.0 - 0.45 * u_logo_light.z * wide.a * shows;
        if (g.a > 0.004){
            // what is behind it, seen through its cut edges: each colour bends a little differently
            vec2 slope = (s.xy * 255.0 - 128.0) / 127.0, bend = slope * u_logo_fill.z / u_res, at = px / u_res;
            vec3 behind = c;
            if (dot(bend, bend) > 1e-9) behind = vec3(shot(at - 0.90 * bend).r, shot(at - bend).g, shot(at - 1.10 * bend).b);
            sum = mix(sum, behind * (1.0 - u_logo_light.z), g.a * shows);
            sum += round_(px, slope) * (0.10 + 0.55 * min(length(slope), 1.0)) * (0.35 + 0.65 * lit) * g.a * shows;
        }
        sum += dye(g.rgb) * light * shows;
        sum += dye(wide.rgb) * u_logo_light.w * (0.35 + 0.65 * lit) * (1.0 - g.a) * shows;
        if (u_logo_swing.z > 0.0){
            vec2 rel = p - u_logo_pivot.xy;
            vec2 up = vec2(rel.x * u_logo_swing.y + rel.y * u_logo_swing.x, -(rel.x * u_logo_swing.x - rel.y * u_logo_swing.y));
            vec2 to = (u_logo_pivot.zw + up * u_logo_swing.z) / u_logo_arm_size;
            if (all(greaterThan(to, vec2(0.0))) && all(lessThan(to, vec2(1.0)))){
                vec4 arm = textureLod(u_logo_arm, to, max(lod + log2(u_logo_swing.z) - 0.35, 0.0));
                sum = sum * (1.0 - 0.80 * arm.a * shows) + dye(arm.rgb) * (0.25 + 0.75 * light) * shows;
            }
        }
        sum += mix(vec3(1.0), min(u_logo_a, vec3(1.6)), 0.55) * dot(s.ba, u_logo_turns) * 0.75 * shows;
    }
    if (credit) sum += comet(let_, h, scale) * shows;
    return sum;
}

void main(){
    vec2 fuv = gl_FragCoord.xy / u_res;           // fuv.y = 0 is the TOP row of the video
    vec2 lens = 0.5 + (vec2(fuv.x, 1.0 - fuv.y) - 0.5) * (1.0 - u_punch);
    cover_x = dFdx(cover_uv(lens));
    cover_y = dFdy(cover_uv(lens));
    vec3 c = shot(fuv);
    vec4 ov = texture(u_overlay, fuv) * (fuv.y < 0.72 ? u_overlay_a.y : u_overlay_a.x);      // premultiplied alpha
    c = c * (1.0 - ov.a) + ov.rgb;
    if (u_logo_on > 0.5) c = logo(c, gl_FragCoord.xy);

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
