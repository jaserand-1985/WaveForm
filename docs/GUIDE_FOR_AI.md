# WaveForm for an AI: how to use all of it

You are an AI that has been asked to make pictures or a film with WaveForm. This page is enough to begin and to use every part of it.
"You" is always the AI that reads this. "The user" is the person who asked. `SCENES.md` holds the history and the finer points of each
part, `FOOTAGE.md` everything about videos from other programs, `UNREAL_OR_WAVEFORM.md` when to use Unreal Engine instead.

**The first rule: how it looks comes before how long it takes.** You make a rendered film, not a game. Nothing has to be ready in real time, and no
picture is ever made worse to save drawing time, whatever it shows: people, places, space, machines. Where this page speaks of making something
faster, it means the same picture in less time. (`AGENTS.md` has the user's own words.)

1. [What WaveForm is, and what it is not](#1-what-waveform-is-and-what-it-is-not)
2. [Your first picture](#2-your-first-picture)
3. [How a frame is made](#3-how-a-frame-is-made)
4. [The header of a scene](#4-the-header-of-a-scene)
5. [What the song tells you](#5-what-the-song-tells-you)
6. [The six ways to draw](#6-the-six-ways-to-draw)
7. [The toolbox, and a whole scene made with it](#7-the-toolbox-and-a-whole-scene-made-with-it)
8. [Recipes for materials](#8-recipes-for-materials)
9. [From concept art to a picture](#9-from-concept-art-to-a-picture)
10. [Motion](#10-motion)
11. [A whole film](#11-a-whole-film)
12. [Checking your work](#12-checking-your-work)
13. [Mistakes that cost the most time](#13-mistakes-that-cost-the-most-time)
14. [Rules](#14-rules)

## 1. What WaveForm is, and what it is not

WaveForm listens to a song, works out its drums, notes, loudness, build-ups and drops, and draws a video that moves with them. A look
is one text file, `shaders/scenes/<id>.glsl`: a program for the graphics card (GLSL 330) that says what color each pixel has at a moment
of the song. WaveForm compiles it, hands it the music, and does the rest: motion blur, glow, film tone, the logo, the sound, the encoder.

- **There is no scene to build.** No objects to place, no lights to add, no materials to assign. You write the mathematics of the picture.
  Light, shadow, glass, smoke and rock are what your program computes.
- **It cannot load 3D models** (no FBX, OBJ or glTF). Shapes are formulas. There is one built-in kind of solid model, the ice of a planet's
  rings (section 6d). Another kind is new Rust code in `engine/src/solid.rs` and `flight.rs`.
- **It uses no AI pictures.** Concept art is something you look at, not something it reads.
- **It cannot read a description.** What the film shows is decided by you, in the shader.
- **It has no memory from frame to frame** (one exception, 6e). Every frame is computed from its moment in the song alone. So any part
  can be drawn again by itself, and nothing can be simulated step by step.

It is best at light, space, planets, stars, gas, fire, glass, ice, water, rock seen from some way off, patterns, and thousands of small things that each
follow a note. People, faces, animals and buildings seen from near by belong to Unreal Engine; WaveForm can play that footage inside
the same film (6f).

## 2. Your first picture

Everything is Rust. The Python engine in `stviz/` is retired: do not use it, and ignore old notes that say `python -m stviz.preview`.
Use PowerShell. Build the drawing tool once (two to three minutes the first time):

```powershell
cd engine; cargo build --release --example look
```

A scene whose file name starts with `_` can be drawn by the tool and never shows in the app. Save this as `shaders/scenes/_hello.glsl`:

```glsl
// file: _hello.glsl
/* meta
{"title": "Hello", "family": "abstract", "roles": ["test"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "ice",
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0}}
*/
vec4 scene(vec2 p, vec2 uv){
    float r = length(p), note = abs(atan(p.y, p.x)) / PI;              // 0 low notes on the right .. 1 high notes on the left
    vec3 c = 0.3 * C_BG + stars(p, 9.0) * vec3(0.4);
    float ring = 0.45 + 0.04 * u_bass + 0.03 * u_kick * u_big + 0.35 * spec(note);
    c += pal(0.3 + 0.7 * note) * 2.0 * glow(r - ring, 0.006);
    float a = TAU * progress();                                         // how far the song is: a bead that goes round once
    c += C_HOT * 3.0 * glow(length(p - 0.9 * vec2(sin(a), cos(a))), 0.008);
    return vec4(c, 0.0);
}
```

Then draw it, with a song of the user's (you only read it):

```powershell
engine\target\release\examples\look.exe sheet _hello --song "C:\path\to\song.mp3" --at drop --size 1280x720 --samples 4 --out previews\hello.png
```

Open the picture and look at it. That is the whole loop: change the text file, draw, look. Nothing is rebuilt for a change in a shader.

`--root <folder>` makes the tool work in another folder, which is the safest way to experiment: copy `shaders`, `assets`, `config.toml`,
`palettes.json` and `ui\src\sets.json` (with its folders) there, and the project stays as it was.

## 3. How a frame is made

Knowing the order tells you what you can do and what is done for you.

1. The song has been listened to once, before the first frame. Everything in section 5 is known for every moment, ahead of time.
2. Maps, if the look has some, are drawn once (6d).
3. A frame is made of several **sub-frames** (`samples`: 1 in a draft, 4 in High). Each is a little later in time, within half a frame, and
   shifted by a fraction of a pixel. They are averaged. That is the motion blur and the smooth edges, and you do nothing for it.
4. In each sub-frame, in this order: solid models, the full-screen `scene()`, ribbons over it, light particles added on top, the veil.
5. Glow: what is brighter than `threshold` is spread (bloom).
6. Film tone: your **linear** light, 0 to 64, becomes a screen color (an ACES-like curve, then gamma). 0.18 is a middle grey, 1 is nearly
   white, 2 to 8 is a hot core that glows.
7. The house touches, each of which a header can turn down: vignette, grain, color fringe, a small zoom on kicks, a flash on a drop,
   a darkening before a drop.
8. The song's cover and its ring in the middle, if the look has them. Then lyrics, title and logo.

**So never do these yourself:** gamma, tone mapping, bloom, vignette, grain, fades, text, the logo.

## 4. The header of a scene

The first comment `/* meta { ... } */` is JSON. A mistake in it stops the look with a message that names it.

| Key | Meaning |
|---|---|
| `title`, `family`, `roles`, `energy`, `demo_palette` | All five are required. `family`: `spectrum`, `space`, `nature`, `geometry`, `fluid`, `abstract`. `roles`: `["pick"]` for a new look (the user can choose it), `["main"]` only when the user has approved it for automatic choice, `["test"]` while you work. `energy`: 1 to 3. `demo_palette`: a name from `palettes.json`. |
| `mood` | `[energy, brightness]`, 0 to 1: which songs it suits. |
| `cover`, `rings`, `ring_fx`, `disc` | **For a picture without the album cover in the middle**, copy the four from `_hello` and return alpha 0. **For a look built round the cover**, leave `cover` out, give `disc` `[x, y, radius]` and `rings` some of `bars`, `wave`, `dots`, `scope`, `spikes`, and return alpha 1 where the cover may show and 0 where your world stands in front of it. |
| `particles` | How many points of light, up to 2,000,000 (6b). |
| `ribbons`, `hides` | How many ribbons, up to 4,000 (6c); whether they say what they hide. |
| `solids`, `veil`, `maps` | Solid models and maps (6d). |
| `feedback` | `true`: the look reads its own last frame (6e). |
| `clock` | `[a, b, c]`: a clock of the look's own, `u_clock`, slow in calm parts and fast in drops. |
| `climax` | `true`: the look saves something for the song's climax. |
| `soft_rise`, `ring_soft`, `ring_hold`, `hit_soft`, `kick_light` | How drops and kicks land (`SCENES.md` and `ART_DIRECTION.md`, 4c). |
| `eye` | Where the user's glass logo may stay in a look with a round thing of its own. |
| `post` | The touches after your picture. See below. |

`post`, with what each is without it. **For a picture that should look like a film, take the right column**; the others are made for
a music visualizer and are too strong for concept art.

| Key | Default | For a film |
|---|---|---|
| `bloom` | 0.9 | 0.45 |
| `threshold` (light over this glows) | 0.7 | 0.95 |
| `exposure` | 1 | 1 |
| `vignette` | 0.35 | 0.25 |
| `ca` (color fringe) | 1 | 0.25 |
| `grain` | 1 | 0.35 |
| `sat`, `contrast` | 1 | 1 |
| `punch`, `punch_impact` (zoom on a kick, on a drop) | 1 | 0: it reads as a shaking camera |
| `flash` (white flash on a drop) | 1 | 0 to 1: draw your own burst instead |
| `build` (darker before a drop) | 1 | 0 to 0.5 |

## 5. What the song tells you

Read `shaders/lib/common.glsl` once. It stands before every scene, and declares all of this.

**Where and when**

| Name | Meaning |
|---|---|
| `p` | The pixel: y from -1 (bottom) to 1 (top), x from -1.78 to 1.78 in a 16:9 picture. |
| `uv` | The same from 0 to 1, from the bottom left. |
| `u_res`, `u_dt`, `u_dur`, `u_seed` | Picture size in pixels, seconds a frame, seconds of the song, a number 0 to 1 that stays the same for a video. |
| `u_time` | Seconds since the song began. **Every motion comes from this**, or from `u_flow` or `u_clock`. |
| `u_flow` | A musical clock: 0.4 of real time in calm parts, 1.6 in the hardest. For things that travel. |
| `progress()` | How far the song is, 0 to 1. |

**The sound now**

| Name | Meaning | Use it for |
|---|---|---|
| `u_kick` | Jumps to 1 on every deep hit, gone in 0.18 s. A hard bass note can be one too. With **Real drums** on (Settings, or `[timing] real_drums` in `config.toml`) only drums move it: a kick or a low tom to 1, a snare or a high tom to about half | light that strikes |
| `u_hit` | The same for high sounds | sparkle |
| `u_bass`, `u_mid`, `u_high` | How strong each band is, smooth | size, breathing |
| `u_level`, `u_loud` | How loud, fast; how loud it sounds against the song's average (1 is average) | brightness |
| `u_energy` | How intense this part of the song is, slow | how much is going on |
| `u_big` | How big the moment is: 0.04 quiet, 1 in a drop | multiply what a kick does by it |
| `spec(f)` | The spectrum: `f` 0 (30 Hz) to 1 (16 kHz) | one thing for each note |
| `specAt(f, age)`, `specSoft(f, age, lod)` | The same up to 4.27 s ago (`age` 0 to 1); smoothed over time and pitch (`lod` 3 or 4) | sound that travels; clouds and water that heave |
| `wave(x)` | The sound wave itself, left and right | lines like an oscilloscope |

**The shape of the song**

| Name | Meaning |
|---|---|
| `u_build` | 0 to 1 over up to 8 s before a drop, 0 again as it lands. Hold your breath. |
| `u_impact` | 1 as a drop lands, fading over half a second. |
| `u_drop` | 1 for as long as a drop lasts. A different picture, not only a brighter one. |
| `u_hits[8]` | The rings of the **drops**: `.x` seconds since, `.y` how bright. **Other drum hits are not in it** (their `.y` is 0). |

**Colors**: `C_BG`, `C_LOW`, `C_MID`, `C_HI`, `C_HOT` are the song's five, from its cover, already linear. `pal(t)` runs through them, 0 to 1.
A look for any song takes every color from there. A film for one song may have fixed colors.

**More, which a scene has to declare itself.** The engine sees the declaration and hands the values over:

| Declare | What it is |
|---|---|
| `uniform sampler2D u_tape; uniform float u_tape_pace;` | **The whole song, past and future**: drums, bass, loudness and the number of the last hit, for every moment. Read it with `heard()` below. |
| `uniform float u_drop_age;` | Seconds since the last drop began, 99 before the first. Use this for an explosion. |
| `uniform vec4 u_strokes[12];` | The newest twelve beats: seconds since each began, how long it lasts, its weight. |
| `uniform vec4 u_rise;` | Seconds since the song's climax (below 0 before it), and a value that grows to 1 before it. |
| `uniform sampler2D u_memory; uniform float u_grown;` | How loud each of 32 bands was through the whole song; how much of it has been heard. |
| `uniform sampler2D u_land;` | The whole song as a strip of land, 32 pitches wide. |
| `uniform sampler2D u_footage; uniform float u_has_footage;` | The frame of a video from another program (6f). |

`heard()` is the best way to make light travel. A wave of light that leaves the middle with every drum, not only with drops:

```glsl
// file: _drums.glsl
/* meta
{"title": "Drums", "family": "abstract", "roles": ["test"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "ember",
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0}}
*/
uniform sampler2D u_tape;
uniform float u_tape_pace;
vec4 heard(float t){                                                    // x drums, y bass, z how loud, w the number of the last hit, 0 to 63
    float x = max(t, 0.0) * u_tape_pace; int k = int(x);
    vec4 a = texelFetch(u_tape, ivec2(k & 1023, min(k >> 10, 31)), 0), b = texelFetch(u_tape, ivec2((k + 1) & 1023, min((k + 1) >> 10, 31)), 0);
    return t < 0.0 ? vec4(0.0) : vec4(mix(a.rgb, b.rgb, x - float(k)), floor(a.a * 63.75 + 0.5));
}
vec4 scene(vec2 p, vec2 uv){
    float r = length(p);
    vec4 then = heard(u_time - r / 1.2);                                // what was heard when this light left the middle
    vec3 c = 0.2 * C_BG + mix(C_MID, C_HI, r) * then.x * then.x * 3.0 * exp(-0.8 * r);
    c += C_HOT * 4.0 * glow(r, 0.02) * (0.4 + 0.6 * heard(u_time).x);
    float x = p.x / 1.5;                                                // the song's clock: a line as long as the song is old, as high as it was loud there
    if(abs(x) < 1.0 && 0.5 + 0.5 * x < progress()) c += C_LOW * glow(p.y + 0.9 - 0.12 * heard((0.5 + 0.5 * x) * u_dur).z, 0.004);
    return vec4(c, 0.0);
}
```

## 6. The six ways to draw

They can be mixed in one file. Start with 6a, add the others for what it cannot do.

| | What | Good for | Limit |
|---|---|---|---|
| a | The full-screen pass, `scene()` | everything: sky, planets, rock, ice, clouds, fire | you pay for every pixel |
| b | Light particles | dust, sparks, silk, threads, stars that orbit | light only: they cannot be dark or hide anything |
| c | Ribbons | feathers, cloth, glass panes, thin figures | up to 4,000, you sort them from back to front |
| d | Solid models, veil, maps | thousands of real rocks that hide each other | one kind of model (ice); cannot be mixed with c or e |
| e | Feedback | paint, trails, smoke that grows | one sub-frame, so no motion blur |
| f | Footage | what Unreal or Blender drew | a video that is already made |

### 6a. The full-screen pass

`scene(p, uv)` gives the light of one pixel. Three ways to know what is there:

- **A formula in the flat picture.** A glow, a ring, a nebula, a flare. The cheapest.
- **Exact 3D.** A ray from the eye through the pixel, `d = normalize(vec3(p, F))`, met with a ball, a plane or a box by solving the equation. `F` is the lens: 1.2
  wide, 2.5 long, 4 very long. Planets and their rings are this: sharp at any size, and nearly free.
- **Walking the ray** (raymarching). Write `float shape(vec3 q)`, how far `q` is from the surface at least, and go along the ray by that much
  until it is nearly 0. Rock, ice, a canyon, a cracked crust. The dearest, and the richest. Section 7 has a whole one.

Smoke and fire are walked too, in even steps, adding up light and losing sight on the way (section 8).

### 6b. Light particles

`"particles": N` in the header. The file is compiled twice: once with `WF_VERTEX` defined, for `particle()`, once without, for `scene()`.
Every point is worked out from its number and the time alone.

```glsl
// file: _dust.glsl
/* meta
{"title": "Dust", "family": "space", "roles": ["test"], "energy": 2, "mood": [0.5, 0.4], "demo_palette": "gold", "particles": 300000,
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0},
 "post": {"bloom": 0.45, "threshold": 0.95, "vignette": 0.25, "ca": 0.25, "grain": 0.35, "punch": 0.0, "punch_impact": 0.0, "flash": 0.0}}
*/
const float F = 2.2, BALL = 1.5;                                        // the lens; the ball's radius
const vec3 C = vec3(0.0, 0.0, 9.0);                                     // where the ball is: the eye is at 0 and looks along z
#ifdef WF_VERTEX
void particle(int id, out vec2 p, out float radius, out vec3 light){
    // two numbers 0..1 that fill a square evenly. Never fract(float(id) * 0.618): a float has too few digits for it
    float u = float((uint(id) * 2447445414u) >> 8) / 16777216.0, v = float((uint(id) * 3242174889u) >> 8) / 16777216.0;
    float g = hash31(vec3(id % 1021, id / 1021, 9));
    float r = mix(2.1, 4.6, sqrt(u)), a = TAU * v + u_time * 0.9 / pow(r, 1.5);          // the inner ones go round faster
    vec3 N = normalize(vec3(-0.25, 0.93, -0.27)), e1 = normalize(cross(N, vec3(0, 0, 1))), e2 = cross(N, e1);
    vec3 P = C + r * (e1 * cos(a) + e2 * sin(a)) + N * 0.05 * (g - 0.5);
    p = P.xy / P.z * F;
    vec3 way = normalize(P); float b = dot(C, way);                      // particles have no depth: hide what is behind the ball by hand
    radius = b < length(P) && dot(C, C) - b * b < BALL * BALL ? 0.0 : 0.0013 * C.z / P.z;
    float note = (r - 2.1) / 2.5;
    light = mix(C_HI, C_MID, note) * (0.05 + 0.5 * specSoft(note, 0.0, 2.0)) * (0.3 + 1.4 * g);
}
#else
vec4 scene(vec2 p, vec2 uv){
    vec3 d = normalize(vec3(p, F)), c = stars(p, 8.0) * vec3(0.4);
    float b = dot(C, d), m = dot(C, C) - b * b;
    if(m < BALL * BALL){
        vec3 n = (d * (b - sqrt(BALL * BALL - m)) - C) / BALL, sun = normalize(vec3(0.7, 0.5, -0.3));
        c = mix(C_LOW, C_MID, 0.4) * sat(dot(n, sun)) * (0.4 + 0.8 * fbm3(n * vec3(3.0, 9.0, 3.0)));
    }
    float a = PI * (1.0 - progress());                                   // the clock: a small moon that crosses the sky once
    c += C_HOT * 2.0 * glow(length(p - vec2(1.5 * cos(a), 0.35 + 0.45 * sin(a))), 0.010);
    return vec4(c, 0.0);
}
#endif
```

- `radius` is in the units of `p`: 0.001 is about a pixel at 1440p. 0 leaves the point out. `light` is added, so it goes by how many overlap: with a million points one gives 0.01 to 0.05.
- Points in rows on the same curve become a thread, and threads side by side become silk (section 8).

### 6c. Ribbons

`"ribbons": N`. Strips of 40 steps, each drawn over the ones before it, that give off light and let light through from behind.

```glsl
// file: _petals.glsl
/* meta
{"title": "Petals", "family": "abstract", "roles": ["test"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "rose", "ribbons": 24,
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0}}
*/
#ifdef WF_RIBBON
#ifdef WF_VERTEX
flat out float v_note;
out vec2 v_at;
void ribbon(int id, vec2 at, out vec2 p){                                // at.x: 0 to 1 along it; at.y: -1 or 1, one edge or the other
    v_at = at; v_note = float(id) / 24.0;
    p = rot(TAU * v_note + 0.1 * u_flow) * vec2(0.18 + 0.6 * at.x, 0.13 * sin(PI * at.x) * at.y);
}
#else
flat in float v_note;
in vec2 v_at;
void ribbon(out vec3 light, out vec3 through){                           // through: 1 clear air, 0 solid, a color is glass of that color
    float edge = smoothstep(0.75, 1.0, abs(v_at.y));
    light = C_MID * (0.04 + 0.4 * edge + 1.5 * specSoft(v_note, 0.6 * v_at.x, 2.0));
    through = mix(vec3(1.0), C_HI, 0.5) * (1.0 - edge);
}
#endif
#else
vec4 scene(vec2 p, vec2 uv){
    float a = TAU * progress();
    return vec4(0.3 * C_BG + C_HOT * glow(length(p), 0.05) + C_HOT * 2.0 * glow(length(p - 0.92 * vec2(sin(a), cos(a))), 0.008), 0.0);
}
#endif
```

Number 0 is hindmost. One that is not needed goes far away: `p = vec2(9.0)`. 835 of them take 3 ms a frame. `inscribed.glsl` makes a torn cloth
of them, `phoenix_rising.glsl` a bird, `shieldwall.glsl` two thousand men.

### 6d. Solid models, a veil and maps

`"solids": "ice"` gives a look a camera that flies through the rings of a planet and tens of thousands of pieces of ice that hide each other.
The engine flies the eye and lays the ice (`engine/src/flight.rs`); you light it. The file is compiled once for each stage:

```glsl
// file: _rocks.glsl
/* meta
{"title": "Rocks", "family": "space", "roles": ["test"], "energy": 2, "mood": [0.5, 0.4], "demo_palette": "sunset",
 "solids": "ice", "veil": true, "maps": [[1024, 512]],
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0},
 "post": {"bloom": 0.45, "threshold": 0.95, "punch": 0.0, "punch_impact": 0.0, "flash": 0.0}}
*/
uniform vec4 u_sun;                                                      // the way to the sun; how much of it is out from behind the planet
uniform sampler2D u_map0;                                                // what map() below drew, once
// The planet's radius is 1 and its middle is at 0. The rings lie at z = 0. u_eye is where the eye is, in the same measure.
vec3 way(vec2 p){ return normalize(u_focal * u_ahead + p.x * u_right + p.y * u_up); }
vec3 sunlight(){ return mix(C_HI, C_HOT, 0.5) * (0.15 + 2.5 * u_sun.w); }
#if defined(WF_SOLID)
vec3 solid(vec3 at, vec3 normal, vec3 on, float size){                   // one point of a model: from the eye, its slope, on the model, how large
    vec3 v = normalize(at);
    float rim = pow(1.0 - sat(-dot(normal, v)), 3.0), grain = tnoise(on * 6.0 + size * 1e5);
    return sunlight() * (sat(dot(normal, u_sun.xyz)) + 0.6 * rim * sat(dot(v, u_sun.xyz))) * (0.25 + 0.5 * grain) + C_LOW * (0.02 + 0.10 * rim + 0.10 * u_kick * u_big * rim);
}
#elif defined(WF_VEIL)
float veil(vec2 p, inout vec3 light, inout vec3 through){                // something thin: how far ahead it is, its light, what it lets through
    vec3 d = way(p); float far = -u_eye.z / d.z;                         // where the ray meets the plane of the rings
    if(far <= 0.0) return 0.0;
    float r = length(u_eye + d * far), x = (r - 1.24) / 1.12;
    if(x < 0.0 || x > 1.0) return 0.0;
    float thick = 0.35 * vnoise(vec2(x * 90.0, 0.5)) * smoothstep(0.0, 0.2, far);
    light = mix(C_MID, C_HI, x) * thick * (0.05 + 0.5 * specSoft(x, 0.0, 2.0)); through = vec3(1.0 - thick);
    return far;
}
#elif defined(WF_MAP)
vec2 map(vec2 uv){                                                       // too much work for every frame: drawn once, two numbers from 0 to 1
    float a = TAU * (uv.x - 0.5), b = PI * uv.y;                          // the same angles as where it is read, in scene()
    vec3 n = vec3(cos(a) * sin(b), sin(a) * sin(b), cos(b));
    return vec2(fbm3(n * vec3(3.0, 3.0, 14.0) + 2.0 * fbm3(n * 4.0)), fbm3(n * 20.0));
}
#else
vec4 scene(vec2 p, vec2 uv){                                             // the sky and the planet, where no model is
    vec3 d = way(p), c = stars(p, 8.0) * vec3(0.4);
    float b = dot(u_eye, d), m = dot(u_eye, u_eye) - b * b;
    if(b < 0.0 && m < 1.0){
        vec3 n = u_eye + d * (-b - sqrt(1.0 - m));
        vec2 cloud = textureLod(u_map0, vec2(atan(n.y, n.x) / TAU + 0.5, acos(clamp(n.z, -1.0, 1.0)) / PI), 0.0).rg;
        c = mix(C_LOW, C_MID, cloud.x) * (0.03 + 1.2 * sat(dot(n, u_sun.xyz))) * (0.6 + 0.8 * cloud.y);
    }
    float miss = sqrt(max(m, 0.0)) - 1.0;                                 // a thin line of air at the planet's edge
    float lit = pow(sat(0.5 + 0.5 * dot(normalize(u_eye - d * b), u_sun.xyz)), 3.0);       // strongest where the sun stands behind it
    c += C_HI * exp(-abs(miss) * (miss < 0.0 ? 160.0 : 60.0)) * (b < 0.0 ? 1.0 : 0.0) * (0.03 + (0.3 + 1.2 * u_sun.w) * lit);
    c += C_HOT * 2.0 * glow(length(p - vec2(mix(-1.6, 1.6, progress()), 0.85)), 0.010);
    return vec4(c, 0.0);
}
#endif
```

`first_light.glsl` is the full one, 15 to 26 ms a frame. For another kind of model: a shape in `solid.rs`, its places and the camera's
way in a file like `flight.rs`, its name in `FIELDS`.

**Maps work in every look**, not only with solids: up to four pictures that are drawn once, when the look is chosen. Put slow noise there: land that a
ray walks over, a crust, the edge of a mountain. A map may read `u_seed` and nothing else of what changes: no time, no sound, no palette.
`volcano.glsl` is the short example (its mountain: 51 ms a frame before, 29 now), section 7 has the recipe.

### 6e. Feedback

`"feedback": true`: `u_prev` is what you returned for the frame before. Everything that fades or grows is multiplied by `u_dt`, or it runs
at another speed at 30 frames a second. The fourth number you return is memory too, for whatever you like, so it cannot hide the album cover:
that always shows in such a look. For a picture without it, put the disc outside the picture, as here (`"disc": [0.0, 9.0, 0.20]`).

```glsl
// file: _trail.glsl
/* meta
{"title": "Trail", "family": "fluid", "roles": ["test"], "energy": 2, "mood": [0.5, 0.5], "demo_palette": "aurora", "feedback": true,
 "disc": [0.0, 9.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0}}
*/
vec4 scene(vec2 p, vec2 uv){
    vec2 from = uv + (0.10 * curl(p * 1.5 + 0.2 * u_time) - 0.06 * p) * u_dt;          // the picture drifts
    vec3 c = texture(u_prev, from).rgb * exp(-1.1 * u_dt);                              // and fades, as fast at any frame rate
    float a = 1.3 * u_flow;
    c += pal(0.5 + 0.5 * sin(a)) * 30.0 * u_dt * glow(length(p - vec2(1.1 * sin(a), 0.6 * sin(1.7 * a))), 0.015) * (0.4 + u_kick);
    c += C_HOT * 6.0 * u_dt * glow(length(p - vec2(mix(-1.6, 1.6, progress()), -0.9)), 0.006);
    return vec4(c, 1.0);
}
```

### 6f. Footage

The look `footage` plays a video that Unreal, Blender or anything else made, in all of the song or in some parts of it. The other program takes its timing from
WaveForm, so both move on the same drums:

```powershell
'{"song": "C:\\path\\to\\song.mp3", "fps": 60, "out": "C:\\path\\to\\score.json"}' | .\WaveForm.exe --engine --root . score
```

Ask for `"real_drums": true` when a drum, a hammer or a footstep in the picture moves with the drums: then `drums` holds real kicks, snares and toms only. Without it, `drums`
holds every sudden sound, hard notes too, which is right for light.

The look `footage_sky` plays the same video and draws WaveForm's own stars and lightning into its sky, behind the film's hills and people. The other program
writes a black-and-white film of where the sky is open and a list of where the camera looks (`FOOTAGE.md`, "WaveForm's own light in the film's sky").

`score.json` has every hit (`drums`), the `drops`, the `parts`, and ten `curves` with a number for each frame. `FOOTAGE.md` says what the file has to be.

## 7. The toolbox, and a whole scene made with it

`common.glsl` has `tnoise` (fast 3D noise), `fbm3`, `vnoise`, `fbm`, `curl`, hashes, `stars`, `glow`, `smin`, `sdBox`, `sdSeg`, `ray`, `rot`, `ign`.
For rock, ice, fire and crusts these are worth copying to the top of a file as well:

```glsl
// toolbox
// Noise (x) and its exact slope (yzw), smooth up close. tnoise is faster, but shows steps where a surface's slope is taken from it.
vec4 nd(vec3 x){
    vec3 i = floor(x), w = x - i, u = w*w*w*(w*(w*6.0 - 15.0) + 10.0), du = 30.0*w*w*(w*(w - 2.0) + 1.0);
    ivec3 q = ivec3(i);
    #define AT(o) texelFetch(u_noise, (q + ivec3 o) & 63, 0).r
    float a = AT((0,0,0)), b = AT((1,0,0)), c = AT((0,1,0)), d = AT((1,1,0)), e = AT((0,0,1)), f = AT((1,0,1)), g = AT((0,1,1)), h = AT((1,1,1));
    float k1 = b-a, k2 = c-a, k3 = e-a, k4 = a-b-c+d, k5 = a-c-e+g, k6 = a-b-e+f, k7 = -a+b+c-d+e-f-g+h;
    return vec4(a + k1*u.x + k2*u.y + k3*u.z + k4*u.x*u.y + k5*u.y*u.z + k6*u.z*u.x + k7*u.x*u.y*u.z,
        du * vec3(k1 + k4*u.y + k6*u.z + k7*u.y*u.z, k2 + k5*u.z + k4*u.x + k7*u.z*u.x, k3 + k6*u.x + k5*u.y + k7*u.x*u.y));
}
const mat3 TURN = mat3(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);   // turned from octave to octave, so that no grid shows
float ft(vec3 p, int o){ float a = 0.5, s = 0.0, t = 0.0; for(int i = 0; i < o; i++){ s += a*tnoise(p); t += a; p = TURN*p*2.03 + 7.1; a *= 0.5; } return s/t; }
// Ridges: cracks, veins, flames, folds. Sharp lines where plain noise has soft hills.
float ridge(vec3 p, int o){ float a = 0.5, s = 0.0, t = 0.0, w = 1.0; for(int i = 0; i < o; i++){ float n = 1.0 - abs(2.0*nd(p).x - 1.0); n *= n; s += a*n*w; t += a; w = sat(n*1.6); p = TURN*p*2.07 + 3.7; a *= 0.5; } return s/t; }
vec3 h3(ivec3 c){ uint h = hashu(c), g = hashu(h); return vec3(u2f(h), u2f(g), u2f(hashu(g))); }
// Space broken into cells, like dried mud: how far the nearest seam is, and the cell's own number 0 to 1.
vec2 seams(vec3 q){
    ivec3 i = ivec3(floor(q)), mc = i; vec3 mr = vec3(0.0); float md = 9.0, e = 9.0;
    for(int k = 0; k < 27; k++){ ivec3 c = i + ivec3(k%3 - 1, (k/3)%3 - 1, k/9 - 1); vec3 r = vec3(c) + 0.1 + 0.8*h3(c) - q; float d = dot(r, r); if(d < md){ md = d; mr = r; mc = c; } }
    for(int k = 0; k < 27; k++){ ivec3 c = i + ivec3(k%3 - 1, (k/3)%3 - 1, k/9 - 1); vec3 r = vec3(c) + 0.1 + 0.8*h3(c) - q, v = r - mr; if(dot(v, v) > 1e-4) e = min(e, dot(0.5*(mr + r), normalize(v))); }
    return vec2(e, u2f(hashu(mc)));
}
#ifndef WF_VERTEX
float dith(float k){ return fract(ign(gl_FragCoord.xy + 17.0*k) + 0.618*k); }                 // where a walk through smoke begins: another place for each pixel
#endif
```

A whole scene that uses them: a dying star whose crust has cracked, met by walking the ray. Put the toolbox after the header, then this:

```glsl
// file: _star.glsl
/* meta
{"title": "Star", "family": "space", "roles": ["test"], "energy": 2, "mood": [0.6, 0.4], "demo_palette": "ember",
 "disc": [0.0, 0.0, 0.20], "cover": "world", "rings": ["none"],
 "ring_fx": {"shade": 0.0, "rays": 0.0, "dust": 0.0, "shock": 0.0, "rim": 0.0, "pulse": 0.0},
 "post": {"bloom": 0.45, "threshold": 0.95, "vignette": 0.25, "ca": 0.25, "grain": 0.35, "punch": 0.0, "punch_impact": 0.0, "flash": 0.0, "build": 0.0}}
*/
// needs: the toolbox
const float F = 2.6, R = 2.3;                                            // the lens; the star's radius
const vec3 C = vec3(0.0, 0.0, 9.6);
// Fixed colors for one film: light of a hot thing, 0 dark red to 1 white gold. A look for any song would use pal().
vec3 ember(float t){ t = sat(t); return vec3(2.3*pow(t, 1.25), 1.35*pow(t, 2.7), 0.75*pow(t, 6.0)); }
// 1. The shape. How high the crust stands at a direction n: plates with their own height, rough on top, seams between them.
float height(vec3 n, out vec2 s){
    s = seams(n*2.55 + 0.26*(vec3(ft(n*3.1, 4), ft(n*3.1 + 7.0, 4), ft(n*3.1 + 17.0, 4)) - 0.5));
    return smoothstep(0.02, 0.09, s.x) * (0.075 + 0.03*(s.y - 0.5) + 0.045*(ridge(n*6.5 + s.y*9.0, 5) - 0.45));
}
// 2. The material. What light leaves a point of it.
vec3 surface(vec3 q, vec3 d, float pixel){
    vec3 n = normalize(q); vec2 s, k; float h = height(n, s), e = max(pixel, 0.0016);
    vec3 a = normalize(cross(n, vec3(0.31, 0.9, 0.2))), b = cross(n, a);
    vec3 nn = normalize(n - (a*(height(normalize(n + a*e), k) - h) + b*(height(normalize(n + b*e), k) - h))/e);     // the slope, no finer than a pixel
    vec3 key = normalize(vec3(-0.30, 0.55, -0.75));                      // a weak cold light from the front, so that dark rock has a shape
    vec3 rock = mix(vec3(0.070, 0.050, 0.044), vec3(0.050, 0.012, 0.007), smoothstep(0.4, 0.7, ft(n*2.6 + s.y*3.0, 4))) * (0.25 + 1.5*ft(n*9.0, 5));
    vec3 c = rock * (0.2 + 1.2*sat(dot(nn, key))) + 0.05*pow(sat(dot(nn, normalize(key - d))), 24.0);
    float beat = 0.7 + 0.7*u_kick, flank = 1.0 - dot(nn, n);             // the seams light the flanks of the plates beside them
    c += vec3(1.0, 0.16, 0.02) * exp(-s.x*13.0) * (0.25 + 2.5*flank) * beat;
    float flow = ft(n*14.0 + vec3(0.0, 0.0, 0.05*u_time), 4);
    c = mix(c, ember(0.55 + 0.4*(flow - 0.5) + 0.35*u_build) * (0.9 + 0.6*u_kick), smoothstep(0.075, 0.015, s.x));       // the molten seams themselves
    return c + vec3(1.0, 0.22, 0.04) * pow(1.0 - sat(-dot(n, d)), 3.2) * 0.4;                                          // and the limb burns
}
vec4 scene(vec2 p, vec2 uv){
    vec3 d = normalize(vec3(p, F)); float r = length(p); vec2 e = p / max(r, 1e-3);
    // 3. What is behind, first: stars, then the star's heat in the air round it
    vec3 c = stars(p, 7.0) * vec3(0.35, 0.40, 0.50);
    float x = max(r - R/sqrt(dot(C, C) - R*R)*F, 0.0);
    c += vec3(1.0, 0.24, 0.05) * (0.34*exp(-x*15.0)*(0.25 + 1.3*ridge(vec3(e*5.5, r*2.2 - u_time*0.05), 4)) + 0.05*exp(-x*4.0)) * (0.8 + 0.5*u_kick);
    // 4. Walk the ray, but only inside a ball a little larger than the star
    float b = dot(C, d), m = dot(C, C) - b*b, O = 1.12*R;
    if(m < O*O){
        float t = b - sqrt(O*O - m), last = t; vec2 s; bool hit = false;
        for(int i = 0; i < 90; i++){
            vec3 q = (d*t - C)/R; float l = length(q), h = l - 1.0 - height(q/l, s);
            if(h < 0.0006){ hit = true; break; }
            last = t; t += max(0.6*h, 0.0015)*R; if(t > b + 0.2) break;  // 0.6: the height is no true distance, so go carefully
        }
        for(int i = 0; hit && i < 4; i++){ float g = 0.5*(last + t); vec3 q = (d*g - C)/R; float l = length(q); if(l - 1.0 - height(q/l, s) < 0.0) t = g; else last = g; }
        if(hit) c = surface((d*t - C)/R, d, 2.0/u_res.y/F*C.z/R);
    }
    // 5. What the lens does, last. And the song's clock: a spark that goes round the star once
    c += vec3(0.07, 0.13, 0.52) * 0.3*exp(-abs(p.y)/0.010 - abs(p.x)*0.8) * (0.6 + 0.6*u_kick);
    float a = TAU*progress(); c += vec3(1.0, 0.75, 0.5) * 3.0*glow(length(p - 0.86*vec2(sin(a), cos(a))), 0.005);
    return vec4(c, 0.0);
}
```

**Then make it fast, without losing any of it.** This star takes 216 ms a frame at 2560x1440 with 4 samples (RTX 2060 SUPER): fine for a still, too dear for a whole song. Nearly all of it is `height()`,
called again and again for a crust that never changes. Drawn once into a map it takes **12 to 16 ms** and looks nearly the same. Three changes: `"maps": [[4096, 2048]]` in the
header; the lines below between `height()` and `surface()`, with `#endif` as the last line of the file; and `quick(` in place of `height(` everywhere after them.

```glsl
// star map
uniform sampler2D u_map0;
#ifdef WF_MAP
vec2 map(vec2 uv){                                                       // two numbers from 0 to 1: the height times 5, how far the seam is
    float a = TAU*(uv.x - 0.5), b = PI*uv.y; vec2 s;
    float h = height(vec3(cos(a)*sin(b), cos(b), sin(a)*sin(b)), s);
    return vec2(h*5.0, s.x);
}
#else
float quick(vec3 n, out vec2 s){                                         // the plate's own number does not fit in: all plates have 0.5
    vec2 m = textureLod(u_map0, vec2(atan(n.z, n.x)/TAU + 0.5, acos(clamp(n.y, -1.0, 1.0))/PI), 0.0).rg;
    s = vec2(m.y, 0.5); return m.x*0.2;
}
```

The other examples of this page take 8 to 12 ms.

## 8. Recipes for materials

Each is the idea and the lines that make it. They use the toolbox, and compile as they stand.

**Ice and thick glass.** What makes it ice is light that has gone *through* it. At the surface bend the ray (`refract(d, n, 1.0/1.31)`) and walk on inside. At
every step light arrives that has lost red on its way, because ice swallows red first. Cracks and dust inside catch it.

```glsl
// snippet: ice
float block(vec3 q){ return length(max(abs(q) - vec3(0.8, 1.2, 0.8), 0.0)) - 0.1; }                    // the shape: yours. Below 0 inside
vec3 insideIce(vec3 p, vec3 d, vec3 sun, out vec3 through){                                             // through: what is still seen of the world behind
    vec3 sum = vec3(0.0); through = vec3(1.0); const float STEP = 0.055; float t = STEP*dith(1.0);
    for(int i = 0; i < 56; i++, t += STEP){
        vec3 q = p + d*t; if(block(q) > 0.05) break;
        float deep = 0.0; for(int k = 1; k <= 3; k++) deep += 0.2*max(-block(q + sun*0.22*float(k)), 0.0);   // how much ice the sunlight came through
        vec4 n = nd(q*vec3(1.3, 0.75, 1.3)); float crack = smoothstep(0.02, 0.0, abs(n.x - 0.5)/max(length(n.yzw), 0.35));   // a thin sheet where noise is 0.5
        float dust = 0.16 + 0.75*pow(smoothstep(0.52, 0.75, ft(q*2.2, 4)), 2.0) + 6.0*crack;
        vec3 light = vec3(0.13, 0.50, 0.66)*exp(-deep*vec3(3.4, 1.55, 1.30)), loses = vec3(1.55, 0.36, 0.30)*0.7 + 0.2*dust, tr = exp(-loses*STEP);
        sum += through*light*dust*(1.0 - tr)/loses; through *= tr;
    }
    return sum;
}
```

On top of it: frost (white where the surface bulges, scratched by `ridge`), a mirror at flat angles (`0.02 + 0.98*pow(1.0 - cos, 5.0)`), and warm light on the edges toward the sun.

**A planet with rings.** The planet is a ball, the rings are a plane: both exact. How thick the rings are comes from noise along the radius *only*,
at several sizes, plus a few gaps by hand. The planet's shadow on them: walk back toward the sun and see whether the ball is in the way.

```glsl
// snippet: rings
float ringThick(float r){                                                                               // r: 1.3 to 3.0 planet radii
    float a = 0.4 + 1.7*(ft(vec3(r*9.0, 3.3, 0.5), 5) - 0.45) + 0.9*(ft(vec3(r*46.0, 9.3, 0.5), 4) - 0.5);
    return sat(a) * smoothstep(1.30, 1.33, r) * smoothstep(3.0, 2.97, r) * (1.0 - 0.93*smoothstep(0.03, 0.015, abs(r - 2.55)));
}
float ringShade(vec3 q, vec3 sun){ float along = dot(q, sun); return along < 0.0 ? smoothstep(-0.01, 0.035, length(q - sun*along) - 1.0) : 1.0; }   // q: from the planet's middle
```

**A star's face.** Noise pushed about by other noise (`q + 1.5*w`), bright veins from `ridge`, darker toward the edge. Colors from dark red over
orange to pale gold, never plain yellow. Loops and needles at the rim are drawn apart, in the flat picture.

**Rock and canyons.** A height over the ground, and plates (`seams` in two sizes) that are each tilted a little. Take away height in a few hard steps toward
the canyon: that makes ledges. What sells it is the light: one low sun, a cold light from the other side a tenth as strong, dark where
the rock is hollow, and a wet shine toward the sun.

**Fire and smoke.** Walk the ray in even steps. Start each pixel at another place (`dith`), or you see layers.

```glsl
// snippet: fire
vec3 fireAlong(vec3 o, vec3 d, float from, float to, out float left){                                    // left: how much of what is behind still shows
    vec3 sum = vec3(0.0); left = 1.0; const int N = 64; float st = (to - from)/float(N), t = from + st*dith(4.0);
    for(int i = 0; i < N && left > 0.02; i++, t += st){
        vec3 q = o + d*t, w = vec3(ft(q*2.1 + 0.1*u_time, 4), ft(q*2.1 + 7.0, 4), ft(q*2.1 + 13.0, 4)) - 0.5;
        float folds = pow(sat(1.0 - abs(2.0*ft(q*1.7 + 1.5*w, 6) - 1.0)*2.4), 3.0);                       // thin sheets, not fog: this is what looks like fire
        float dense = folds*smoothstep(1.2, 0.6, length(q)); if(dense < 0.002) continue;
        float k = 1.0 - exp(-dense*st*6.0); vec3 hot = mix(vec3(1.0, 0.17, 0.02), vec3(1.0, 0.62, 0.25), dense);
        sum += left*k*hot*(0.6 + 1.2*dense); left *= 1.0 - 0.7*k;
    }
    return sum;
}
```

**A nebula.** In the flat picture, not in 3D, so it costs little. One function says how thick the dust is at a place. The side toward the star is lit: compare the
thickness a small step toward the star. Shade: add up the thickness on the way to the star. A bright rim where thick meets thin does most of the work.

```glsl
// snippet: nebula
float cloud(vec2 p){ vec3 w = vec3(ft(vec3(p*2.3, 1.0), 5), ft(vec3(p*2.3, 8.0), 5), ft(vec3(p*2.3, 15.0), 4)) - 0.5; return smoothstep(0.42, 0.75, ft(vec3(p*1.6 + 0.5*w.xy, 3.0), 6)); }
vec3 nebulaAt(vec2 p, vec2 star, vec3 behind){
    vec2 to = star - p; float far = length(to); to /= max(far, 1e-3);
    float t = cloud(p), rim = sat((t - cloud(p + 0.012*to))*8.0), shade = 0.0;                              // thinner toward the star: this side is lit
    for(int i = 1; i <= 5; i++) shade += cloud(p + to*min(0.05*float(i), far));
    vec3 color = mix(vec3(0.95, 0.56, 0.27), vec3(0.13, 0.52, 0.52), smoothstep(0.42, 0.58, ft(vec3(p*2.6, 50.0), 4)));
    vec3 light = color*(rim*(0.3 + 1.7*exp(-0.6*shade)) + 0.10*t)/(0.45 + far*far);
    return mix(behind, light, 1.0 - exp(-2.7*t));
}
```

**A disk of dust round a star.** Noise that is wound up: look it up at the angle `a + 2.9*log(r)`, and turn the inside faster. Two layers: a smooth one in `scene()` for the
light, and a million particles on the same function for the grain.

**Silk, or gas that flows.** Particles on 5 to 7 folded sheets. A point has a place along the way (`t`) and one across (`u`); its shift sideways is a sum of a few sines of both.
Where a sheet folds back over itself the points crowd, and a bright edge appears by itself. Group `u` into about 70 threads.

**Light bent round a heavy star.** Before you look up the sky, move the place where you look: `p - (p/r)*E*E/r` near the ring's radius `E`. Then add a thin bright ring at `E` and a few short arcs.

**A burst with needles.** `exp(-r*r/0.002)*7.0 + exp(-r/0.04)*1.7` for the core, thin lines through the middle at fixed angles that fade outward, fine rays from noise looked up by
direction only (`ft(vec3(e*11.0, 2.0), 3)`, with `e = p/r`).

**A shell that breaks open.** The crust from section 7, but between two radii, so that it is thick. Each cell gets its own push outward, a small tilt from its number, and wider seams the
further it has come (`u_drop_age`). Leave out the cells between the eye and the middle, or nothing of the inside is seen.

## 9. From concept art to a picture

This is the way that worked, in this order. Each step is one drawing of a few seconds.

1. **Read the art with a ruler.** For every main thing: its middle and size in `p` units (y = 1 - 2 × row / height; x = (column / width - 0.5) × 2 × 16/9). Write
   them down as constants. A star that sits where the art has it is half of the likeness.
2. **Say what each thing is made of, and where its light comes from.** One main light, one weak one from the other side, and what glows by itself.
3. **Choose how to draw each thing** (section 6). Balls and rings exact, rock and ice walked, clouds flat, dust as particles.
4. **Build it from back to front**: sky, far glow, the main thing, what stands in front of it, the lens.
5. **Shapes first, in grey.** No textures until the outline is right beside the art.
6. **Then dark and light.** Most of a good space picture is under 0.05. If more than a third is bright, it turns to fog. Make the dark rock darker than you think.
7. **Then materials, the largest detail first.** Big shapes, then plates, then roughness, then grain. A picture that looks like plastic lacks the *middle* size.
8. **Color last.** Warm light and cold shadow. Few pure colors: mix a little of the others into each.
9. **Put both pictures side by side after every round**, the same size, and name the largest difference. Fix that one only. Then draw again.
10. **Look at the full size as well**, and at a piece of it cut out. A small picture hides noise, steps and seams.

Work at 1344x756 with 4 samples, and draw the last one at 2560x1440 with 16.

## 10. Motion

- **Everything is a function of the time.** No counters, no "last position". A thing's place at `u_time` is computed, forward or backward.
- **Never multiply `u_time` by something from the music.** `u_time * u_bass` jumps back and forth. For speed that follows the music use `u_flow` or a `clock`.
- **Sizes follow smooth values, light follows hits.** A rock that jumps on every kick looks broken. The light on it may strike as hard as it likes.
- **Light the whole world with the music, not only the star**: the ground, the water, the clouds and the sky answer the drums and the notes too, each a little later the further away it is (`heard(u_time - far/speed)`).
- **An explosion is a function of `u_drop_age`.** Fast at first, then slower: `1.0 - exp(-3.0*u_drop_age)`. The last frame before the drop and the first one of it must be the same shape: let both end in the same constants.
- **One camera path.** A smooth curve through the whole song, `ro(u_time)`. Speed changes over seconds. No shake.
- **No sudden cuts.** Scenes blend: a steady motion, a light, dust or a shape that leads from one to the next. A cut only where a drop lands.
- **Show how far the song is**, with one small thing that belongs to the picture and makes one journey: a moon that crosses the sky, a bead on a ring. Never a bar or a number. Tell the user what it is and where.

Several scenes of one film in one file. Only what is on screen is computed:

```glsl
// snippet: acts
vec3 ice(vec2 p){ return vec3(0.10, 0.30, 0.40)*fbm3(vec3(p*3.0, 0.1*u_time)); }
vec3 star(vec2 p){ return vec3(1.0, 0.5, 0.2)*3.0*glow(length(p), 0.12); }
vec3 film(vec2 p){
    float k = smoothstep(11.0, 13.0, u_time);                                                            // seconds of the song
    vec3 c = vec3(0.0);
    if(k < 1.0) c += (1.0 - k)*ice(p*(1.0 - 0.25*k));                                                    // the eye goes on moving through the change
    if(k > 0.0) c += k*star(p*(1.25 - 0.25*k));
    return c + vec3(1.0, 0.7, 0.5)*0.25*sin(PI*k)*exp(-1.6*length(p));                                    // both meet in the same light, which comes from the star
}
```

A file with many heavy scenes takes long to compile. More than about three heavy ones: make them looks of their own and use a story (section 11).

## 11. A whole film

**Three ways to put scenes in order**

1. *One look for the song.* It reacts to calm, build and drop by itself.
2. *A story*: a look for each part. The parts are `open`, `verse`, `build`, `drop`, `break`, `last` (the last drop) and `end`, found from the song's drops. WaveForm blends them.
   `look.exe parts <look> --song a.mp3` says when they are.
3. *One file with its own timetable* (section 10), when a treatment gives exact seconds.

Any part can be `footage` from Unreal. For each part of the song decide which of the two draws it and say why in one line (`UNREAL_OR_WAVEFORM.md`).

**Steps, in this order**

1. Stills of every scene, beside the art. The user judges them.
2. Give the file a name without `_` and the role `"pick"`. Now the app and the renderer see it.
3. `look.exe qa`, then a few seconds of consecutive frames at every change.
4. A **draft of the whole song** (1280 x 720, 30 frames a second, 1 sample). It takes minutes and shows what no still can: a freeze, an empty stretch, a camera that goes through a wall.
5. Only when the user says so: High (2560 x 1440, 60 frames a second, 4 samples).

**Rendering.** The app does it, or the engine by itself. It reads one JSON request and answers with a line of JSON for each step:

```powershell
'{"songs": ["My Song"], "look": "my_look", "quality": "draft"}' | .\WaveForm.exe --engine --root . render
```

- `songs`: titles (the file's name without its ending) from the songs folder, or `"settings": {"songs_dir": "...", "output_dir": "..."}` for another folder.
- `drop_look`: a second look for the drops. `parts`: `{"open": "ocean", "last": "footage"}`. `colors`: `{"from": "ember"}` or `{"stops": ["#0d0503", "#7a1a0c", "#ff5a1f", "#ffb02e", "#fff1c9"]}`.
- `"redo": "part", "part": [60.0, 75.0]` draws only those seconds again and joins them to the rest of the video that is there, as a new video beside it. Leave
  `look` out: the look the video has is kept, and a request that names one is refused. For one song at a time.
- Draft renders go beside the others in the videos folder. Give a folder of your own in `settings` while you test.
- `quality`: `draft`, `standard`, `high`, `4k`.

**How long it takes**: milliseconds a frame (`look.exe bench`) × frames. A song of 3:15 at 60 a second is 11,700 frames: at 20 ms that is 4 minutes, at 500 ms an hour
and a half, at 2.5 s eight hours. Measure before you promise. Under 60 ms is what WaveForm's own looks keep to, because they are drawn for any song at a click. For a film the user has asked for it is no limit: tell them the time and let it take that long.

**Making a heavy scene faster**, in the order of what it brings: put noise that does not move into a map (section 7: about 14 times faster); walk rays only inside a box or ball round the thing; use a coarse shape for shadows and for
the light inside; fewer octaves far away; `tnoise` instead of `nd` where no slope is taken; draw what is flat in the picture flat.

## 12. Checking your work

```powershell
look.exe sheet my_look --song a.mp3 --at calm,groove,drop                       # side by side
look.exe sheet my_look --song a.mp3 --at 0 --step 12 --n 16 --cols 4            # across the whole song
look.exe sheet my_look --song a.mp3 --at 63.2 --step 0.033 --n 12               # frames one after another, through a drop
look.exe sheet my_look --song a.mp3 --palette all --cols 4                      # with all 16 palettes
look.exe sheet my_look --song a.mp3 --seed 0.1,0.5,0.9                          # as other songs would have it
look.exe qa my_look --song a.mp3                                                # numbers of every frame of the song
look.exe bench my_look --song a.mp3 --at calm,drop                              # milliseconds a frame, at 2560x1440 with 4 samples
look.exe parts "set:Odyssey" --song a.mp3                                       # when each part of the song is
```

(`look.exe` is `engine\target\release\examples\look.exe`. `--at` takes seconds, `calm`, `groove`, `drop`, `parts`, `turns` or `climax`.)

What `qa` should say: `dark%` 0 (never nearly black), `fog%` under 2, `jump` under 15 (nothing leaps), `drop/x` over 1.2 (a drop is brighter than the rest). `flash` counts
flashes a second. There is no limit on them here, but say in one line when a look goes over 3: it can set off seizures in some viewers.

You cannot hear the song. Do not say that something is "on the beat" because it looks right in a still. Say what you measured, and let the user listen.

## 13. Mistakes that cost the most time

| What you see | Why | What to do |
|---|---|---|
| A black picture, or black squares | `pow` of a number below 0, `normalize(vec3(0))`, `log(0)`, a division by 0. The engine turns such a pixel black | `pow(sat(x), k)`, `max(x, 1e-3)` |
| "gl_FragCoord undeclared" in a look with particles | The file is compiled for points as well | Put what uses it between `#ifndef WF_VERTEX` and `#endif` |
| Particles in stripes or clumps | `fract(float(id) * 0.618)` has run out of digits | The two lines with `uint` in 6b |
| Particles shine through a planet | They have no depth | Work out by hand which are behind (6b) |
| Layers in smoke | Every pixel starts its walk at the same depth | `dith()`; more steps only after that |
| Holes in a walked surface, or it is torn | The steps are longer than the distance is true | Multiply the step by 0.5 to 0.6, then find the place by halving |
| Everything looks like plastic | One size of detail, and shine everywhere | Several sizes; shine only at flat angles; rough and smooth places |
| Everything looks like fog | Too much glow added, or `bloom` at its default | The film column in section 4; glows that end (`exp`), not `1/r` |
| Fine lines shimmer when the camera moves | They are thinner than a pixel | Never thinner than `2.0/u_res.y`; let detail fade with distance |
| A thing is drawn four times beside itself | It moves by an event's age, which is the frame's, and by `u_time`, which is the sub-frame's | Take one of the two for all of it |
| A light answers only some drums | It reads `u_hits`, which holds drops | `u_kick`, or `heard()` for light that travels |
| The slope of the rock has steps | It was taken from `tnoise` | `nd()` |
| The album cover stands in the middle of the picture | `scene()` returned alpha 1, or the look has feedback | Return alpha 0; with feedback, 6e |
| Compiling takes a minute | A heavy function is written out at each place that calls it | Call it once, in a loop |
| The picture zooms on every kick | `punch` is at its default | `"punch": 0.0, "punch_impact": 0.0` |

## 14. Rules

**The project's**

- The songs folder is read-only: never write, rename or delete there. Never delete videos, `*.look.json` or `looks.json`.
- The repository is public. No names, email addresses, user folder paths, songs, covers or videos in it.
- Render a real song only when the user asks. Test stills are fine, and so are made-up songs in a folder of your own.
- One heavy job at a time on the graphics card. While something renders, do not edit a shader that exists.
- Do not change a look the user likes. A new idea is a new file.
- Rust only. Nothing is added to `stviz/`.

**The user's wishes, which hold for every film**

- **How it looks comes before how long it takes to draw.** It is a film, not a game. No coarser light, fewer samples or simpler shapes to save time.
- Scenes blend into each other.
- How far the song is shows somewhere in the picture, hidden in plain view.
- Light answers drums and notes everywhere in the picture.
- No words in the picture: no titles, no lyrics. The logo opens and closes the video by itself.
- Decide for yourself how it should look, show it, and say honestly what is weaker than the art.
- Keep what you write to them short.

**Good examples to read**, in `shaders/scenes/`: `periapsis` (a black hole that bends light), `first_light` (solid models, maps, the tape), `heartwood` (1.8 million particles), `inscribed` (cloth from ribbons),
`volcano` (rock, lava, smoke), `cathedral` (a building of formulas), `eclipse_ii` (a corona).
