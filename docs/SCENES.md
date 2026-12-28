# Scenes: authoring guide

A scene is one file, `shaders/scenes/<id>.glsl`. Drop a file in that folder and it exists:
the preview tool, the picker and the renderer all discover it by scanning the folder.
Files whose name starts with `_` are never picked (retired or test scenes; `_disctest` and `_sync`
are used by `tests\acceptance.py`). Ring styles are `circle_*.glsl` (role `"circle"`).

## 1. Contract

```glsl
/* meta
{"title": "Ocean", "family": "nature", "roles": ["main"], "energy": 1, "mood": [0.10, 0.30],
 "demo_palette": "deepsea", "affinity": ["sea", "ocean"], "post": {"bloom": 0.9},
 "disc": [0.0, 0.20, 0.27], "rings": ["wave", "spikes"], "ring_fx": {"shade": 0.0, "dust": 0.0}}
*/
vec4 scene(vec2 p, vec2 uv) { ... return vec4(linear_hdr_rgb, disc_visibility); }   // see 1b
```

`shaders/lib/common.glsl` is prepended to every scene. Read it once: it declares every uniform
and helper (`pal`, `palc`, `spec`, `specAt`, `wave`, `fbm`, `fbm3`, `tnoise`, `curl`, `stars`,
`ray`, `glow`, `ign`, hashes, a few SDFs). A scene never declares uniforms of its own.

| meta key | meaning |
|---|---|
| `title` | Display name. |
| `family` | `spectrum`, `space`, `nature`, `geometry`, `fluid`, `abstract`. The picker avoids pairing main and drop scenes of the same family. |
| `roles` | `["main"]`, `["drop"]` or both. Drop scenes must read as *more* than a main scene. A new world starts as `["pick"]`: it is in the app's Pick gallery and can be asked for by name, but "Fits each song" never chooses it until the owner says it may and it becomes `["main"]`. Others: `test` (in testing: not in the app at all, not even Pick, and not rendered; `python -m stviz.preview` still draws it), `optin` (Default's versions: Emblem, Default v2, Default v3; a look of the badge's own that is not one of them, such as Glasswing or Cymatics, is `pick`), `legacy` (retired, shown last), `circle` (ring styles). |
| `energy` | 1 calm, 2 medium, 3 intense. A drop scene is never calmer than its main scene. |
| `feedback` | `true` if the scene reads `u_prev`. It is then rendered with 1 sub-sample and keeps state. |
| `demo_palette` | Palette the contact sheet uses for this scene. |
| `affinity` | Lower-case words, the obvious ones only. With `title_pairing` on (off by default), a song whose title has one at a word start gets this scene. |
| `mood` | `[energy, brightness]`, 0..1: where the picker places the scene (`docs/ART_DIRECTION.md` section 6). |
| `disc`, `rings`, `ring_fx` | The album cover's disc and the ring around it: section 1b. |
| `disc_light` | A channel scene can light its badge by writing RGB gain behind it (Glasswing, `default_v4`; Cymatics, the water's light on the badge's rim; section 1b). Off by default. |
| `disc_meter` | A channel scene can play the badge's own equalizer (section 1b, "Lighting a badge"), and nothing else of the light: Emblem, Default v2 and v3. Off by default. |
| `clock` | `[a, b, c]`: the look runs a clock of its own, `u_clock` (`gl.clock`). Its pace against real time is `a + b` x the musical clock's pace while the song is not in a drop (the musical clock, `u_flow`, runs 0.4 in a calm passage and 1.6 in the hardest), and `c` inside a drop, easing from one to the other as the drop comes and goes. For things that should drift while the music is calm and race in a drop. Used by `magnetar` for the rotating field and by `default_v4` (`[0.094, 0.201, 1.0]`: its wings move a fifth as fast in a calm passage as in a drop; the owner: "the slow wing flow in calm parts like v1 does"). Not for something that travels on through the change of pace: `cymatics` had one, and when a drop ended every wave on its way slowed down where it was (the owner: "I see the rough waves literally slow down instead of dissipating normally"); its water runs on real time. Without it `u_clock` is `u_flow`. |
| `climax` | `true`: the look saves something for the song's climax (`engine/src/climax.rs`), the one the owner marked in the song's drops or the one it finds. The cover then moves with it (the ball, the bird's heart, home again), and the app's picture "in the drop" is taken 5 s after the climax, not after the first drop. Only `phoenix_rising`. |
| `ring_hold` | Seconds the newest main drop's row stays in `u_hits` (`gl.hits_at`), after the others, for a world whose drop sends out something that travels further than a ring lives (2.25 s). Only `cymatics` (6.5: its wave train runs on until the last of it has left the frame; the owner: "ripples should continue until they are off screen especially during drops"). Without it the row goes with its ring, as always. |
| `soft_rise` | Seconds over which a soft drop (a drop with no ring) comes in: the world's drop light (`u_drop`, `u_impact`, `u_big`) and the engine's flash, bloom, colour fringe and drop zoom swell in over that long, and a build-up lets go over it, where a drop lands in one frame (`gl.Engine.frame`). Main drops are untouched. Only `nebula` (0.175): the owner, of its soft drop's flash, "should be more soft/gradual", "only for nebula"; from drafts, 0.35 "too soft" (no flash left at all) "and a tiny bit more brightness", 0.1 "too quick". The fade is a main drop's, timed from the drop's start, so a longer rise also means a lower, shorter peak. |
| `post` | Overrides for `gl.POST`: `bloom`, `threshold`, `exposure`, `vignette`, `ca`, `grain`, `sat`, `contrast`, `punch` (the house zoom-in on each kick, times this; `0` in a world whose camera flies, such as `cubes`, where it reads as the camera jolting forward on the beat; a drop's zoom stays unless `punch_impact` is `0` too, as in `singularity`, where any whole-scene zoom reads as camera shake), `flash` (the white flash on a drop, times this; `voltage` 0.30: its own strikes are the flash, and the full one turned the dark behind them grey). |

What a scene does **not** do: tone mapping, gamma, bloom, vignette, grain, chromatic aberration,
fades, the drop flash, the kick zoom-punch, the title. The engine adds those to every scene
(`gl.HOUSE`), which is why the scenes feel like one family.

## 1a. A second look in the drops

A video can have two looks: `Look.drop` takes over in every drop (`analyze.whole_drops`: a main drop cuts to it in 0.05 s
under its flash, a soft one fades to it in 0.5 s, it goes in 1.2 s, and between two drops less than 2 s apart it stays).
Asked for with a job's `drop_look`; the app has it in Pick (*On drops*) and in its sets.

- Each look keeps its own ring (`Look.circle`, `Look.drop_circle`) and its own picture behind it, and the disc moves from
  one place to the other by the mix. The colours, and what is in the disc, are the main look's.
- How a drop lands is what the second look asks (`ring_soft`, `soft_rise`; the longer `ring_hold` of the two); how kicks
  land is the main look's (`hit_soft`).
- The app's ready-made sets are in `ui/src/sets.json`. Before adding a pair: look at it calm, 2 frames into a drop, in the
  drop and half a second after it; it must not get darker on the drop. A bright outline of the first look may not cover the second one: that is what
  `drop_circle` is for.

### A story: a look for each part of the song

`engine/src/story.rs` cuts a song into parts: `open` (until the music gets going), `verse` (the body), `build` (the 8 s
before a drop, less when there is less room), `drop`, `break` (the quiet after a drop), `last` (the last drop, when there
are two or more) and `end`. Without drops there are only `open`, `verse` and `end`. A job's `parts` gives some of them a
look; `look` plays the verses and `drop_look` the drops. A part without one plays the verses' look, `last` the drops', and
`build` keeps what is on screen. A look with `parts` empty is drawn as before, to the bit.

- A main drop cuts in 0.05 s, as in 1a. Everywhere else the look changes with a wipe (`u_wipe` in `post/composite.glsl` and
  `post/down.glsl`, the same `share()` in both): into a verse, a build or a soft drop the new world opens out of the cover, and
  into a break or the ending it closes in from the edges. A frame never draws more than two looks.
- The colours are one song's all the way through. Each look keeps its own ring.
- The ready-made stories are the sets in `ui/src/sets.json` that have `parts`. Before adding one:
  `look -- sheet "set:Name" --song a.mp3 --at parts`, then `--at turns` (halfway through every change), and `qa "set:Name"`.
  `look -- parts "set:Name" --song a.mp3` prints when each part is.

## 1b. Disc, ring and visibility

Every world is built around the album cover in a disc (`docs/ART_DIRECTION.md` section 3). The
engine draws the ring layer (`circle_<style>.glsl`) and the cover; the world places them and
may stand in front of them.

```json
"disc": [0.0, 0.20, 0.27],
"rings": ["wave", "spikes"],
"ring_fx": {"shade": 0.0, "rays": 0.6, "dust": 0.0, "shock": 0.5, "rim": 1.0, "reach": 1.0, "pulse": 1.0}
```

| meta key | meaning | default |
|---|---|---|
| `disc` | centre x, y and resting radius, `p` units (y up, frame height 2) | `[0, 0, 0.36]` |
| `rings` | ring styles this world accepts, first = the preview default. `"none"`: disc, rim and shared effects only | all five: bars, wave, dots, scope, spikes |
| `ring_fx` | `shade` dark halo behind the ring, `rays` light from behind the disc, `dust` outward motes, `shock` kick and drop rings, `rim` lit edge lines, `reach` ring length, `pulse` how much the disc swells | shade 0.6, the rest 1 |

A typo in these keys stops the render with the scene's name (`gl.disc_spec`).

**The owner's logo in glass** (`[logo]`) stays all song long in a look with a circle: in the disc, over the cover, which `disc_art()`
draws dark and soft behind it (`u_marked` is how much of that there is). A look without the cover's disc (`"cover": "world"`) that has
a round thing of its own in its middle says where: `"eye": {"at": [x, y, r], "sway": [x, y, r], "pace": [x, y, r]}`, in `p` units.
What it is in may move: `at` + `sway` times the cosine (x) or the sine (y, r) of `pace` times `u_clock` plus a turn of `u_seed`, as
Gargantua's `camera()` does; leave both out for one that stands still. Without `"eye"` such a look never shows the logo while the song
plays. Leave the middle of the round thing calm: the letters are glass and take their light from what is behind them. The engine
draws the logo last, over everything, in `composite.glsl`.

Uniforms and helpers (in `common.glsl`, for the world and the ring layer alike):

- `u_disc.xy` centre, `u_disc.z` radius this frame (already swollen by bass and kick, times
  `pulse`), `u_disc0` resting radius. Put anything that hugs the disc on `u_disc.z`, so it moves
  with the cover.
- `disc_sd(p)`: signed distance to the disc edge, negative inside.
- `disc_art(p)`: the cover as it sits in the disc, linear rgb, darker toward the rim. Feed it a
  mirrored or rippled `p` for reflections, and mask it yourself (`disc_sd(q) < 0`). Safe in branches.
- `u_fx`, `u_fx2`: the lerped `ring_fx`, read by the ring layer only.

The world's alpha is **disc visibility**: `return vec4(rgb, vis)`. 1 = cover and ring show,
0 = this pixel of the world is in front of them (a ridge, a tower, a cloud, Saturn's ring), in
between blends (a glass highlight). The engine applies it to the ring layer (bloom and composite)
and to the cover. Keep at least 88 % of the cover visible at all times; `tests\acceptance.py`
checks it on the synthetic drop. Do not draw the cover yourself, and do not draw over the disc
expecting it to show: inside the disc the ring layer is opaque and the cover sits on top.

**Lighting a badge.** A channel scene with `"disc_light": true` can use the pixels hidden behind the
opaque disc as a light map. When `u_badge_light` is nonzero, return three numbers there and alpha 1, at
least two pixels inside the edge. Red is a gain on the badge as it is printed (1 leaves it as drawn, 0
hides it). Green and blue add light in the badge's two ink colours, its left side's and its right side's
(`cover._meter_colors` reads them from the badge in the song's colours). The compositor applies all three
to the badge alone, after the grade, and fades them out at the rim. Mode 1 is the radial lighting of
Glasswing (`default_v4`), for any badge. Mode 2 is for a badge with an equalizer printed above and below
its wordmark (`cover._stacked_bars`; the StaticTrapeze badge): `meter` in `default_v4.glsl` hides the
printed bars under a dark plate and draws them again as 27 columns of LEDs that the music plays. Each
column reads one band and has one level across its whole width, and is as tall as that band is loud, up
to 18 rows or to the badge's own ring. The rails, the pitch and the plate's outline are that badge's (the
`M_` constants). `tests\acceptance.py` (5b) measures the fill on a dark badge: every column lit from the
bottom up, and no light outside the lit LEDs but their small glow. With an album cover, no badge or no
ring layer the mode is 0. Draw the usual dark disc there.
Mode 2 is played only for a song whose own colours have it played (`user.json [colors]` "equalizer", the Colors
sheet's "Play its equalizer"; off unless chosen, since the layout is one badge's), and then in every Default look: `meter`, its `M_` constants and
helpers are in `lib/common.glsl`. Glasswing passes its own radial light as the gain; a scene with `"disc_meter": true`
(Emblem, Default v2, v3) returns `vec4(meter(d / R, 1.0), 1.0)` under the disc when `u_badge_light` is 2 and draws as
before otherwise. With the switch off Glasswing is mode 1 for every badge. `tests\acceptance.py` (5b) checks the switch
and measures the fill in all four.

Look-dev, in `engine\`. Every picture is drawn as the app draws it: world, ring and cover, in the colours of the song's cover:

```powershell
cargo run --example look -- sheet myscene --song a.mp3 --at calm,groove,drop,53.2      # several side by side
cargo run --example look -- sheet myscene --song a.mp3 --at drop --size 2560x1440 --samples 4 --out previews/one.png
cargo run --example look -- sheet myscene --song a.mp3 --at 53 --step 0.033 --n 8      # consecutive frames
cargo run --example look -- qa myscene --song a.mp3                                    # the numbers of a whole song
```

A look can be `one>two` (the second takes the drops), `one:palette`, `set:Name`, `sets`, `stories` or `looks`. Every option stands at the
top of `engine\examples\look.rs`. (Until 2026-12-22 this was `python -m stviz.preview`; the Python engine is retired.)
`shaders/scenes/_disctest.glsl` is a minimal working example of all of the above.

## 1c. Optional light particles

For a field of moving points with many overlaps, the GPU can draw each point once. Set
`"particles"` to the number of vertices (up to 2,000,000) and provide both stages in the same scene file.
With this option the engine compiles the common library and your scene twice. Keep fragment-only
operations such as derivatives in the fragment branch.

```glsl
// With "particles": 512 in the scene metadata
#ifdef WF_VERTEX
void particle(int id, out vec2 p, out float radius, out vec3 light){
    float a = TAU * float(id) / 512.0 + 0.35 * u_clock;
    p = u_disc.xy + vec2(cos(a), sin(a)) * (u_disc.z + 0.17);
    radius = 0.003;
    light = C_MID * (0.2 + specSoft(abs(sin(a)), 0.0, 2.0));
}
#else
vec4 scene(vec2 p, vec2 uv){ return vec4(C_BG, 1.0); }
#endif
```

- The zero-based ID is stable across frames and seeks. Both stages see the same uniforms for each
  sub-sample. Use `textureLod` for an explicit texture footprint in the vertex stage.
- Supply the center and Gaussian radius in scene units. The intensity falls to 1/e at that radius.
  The renderer applies jitter, filters small points for the pixel grid and caps the radius at 14 pixels.
  A radius of zero skips the point. For a broad glow, let bloom or the scene background carry it.
- The pass adds linear RGB before bloom and leaves visibility unchanged. It has no depth buffer.
  Account for perspective, foreground occlusion and the badge's light map in your scene. A point
  whose center leaves the screen is clipped, so soften large, bright points near the edge.

**Magnetar** (`magnetar.glsl`) uses this for six twisted sheets of luminous dust. Dense samples on
selected curves form continuous filaments. The spectrum at the badge releases sparks, while older
notes travel around the sheets. Its clock slows in quiet passages. The expanding shell uses the
main drop's real age so it travels independently of the field. Choose it through **Look → Pick**.

**Gargantua** (`periapsis.glsl`: "Periapsis" until it was finished, its id stays; **Look → Pick**) draws the black
hole and inlet in one fragment pass. `lens()` follows a bent ray through two crossings of the disk. `foreground()`
lays 21 gas currents over those images. Keep the near side wide enough to reach both edges, even in the quiet pose.
Each current shades the light behind it and catches light on its exposed fibres. Fixed radii keep the detail in place
across shutter samples. The camera and rotation use only the integrated clock.

`note()` reads 60 Hz history in seconds. Light travels out across the disk and spirals in along the shadow
in `infall()`. Broader pitch history lifts the front gradually. Bass attacks travel across it and disturb
the reflection. Only a main drop sends a compression wave through the lens and over the water. The flight
marks song progress. The cover supplies light behind the stars and follows Size and Brightness.

A glow added over the whole picture also lands on the hole's shadow and turns it grey. The pulse at the
approaching limb (`strike`, on every kick and at a drop) keeps 0.22 of its light inside the shadow (`veil`),
so the hole stays the darkest part of the frame when a drop lands. Check it in frames 0.05 s apart through a
drop.

A hairline inside the ring carries the waveform (the owner's choice, from a second version they rejected). A local
variable named like a function of `common.glsl` hides it inside that function: `lens()` has its own `wave` (the drop's
front), so the line reads `wave()` through `hum()`, outside `lens()`. `check_scenes()` does not compile a scene;
`tests\acceptance.py` (2 scenes) does. A change asked for in percent is set by what the picture shows: the gas's gain
in drops (`shine()`) is 1.38 on its light so that drop frames show 1.24 to 1.29 times the light (the tone curve takes
the rest), and the hairline's wave is 0.0127 so that it is 0.75 of the second version's in pixels (this hole is drawn
larger).

**Eclipse II** (`eclipse_ii.glsl`, **Look → Pick**) draws its streamers, loops and sparks with it. They are worked out
round the badge's centre at its resting size and placed at the end (`placed()`), so lyrics can lift and shrink the whole
figure. The bead of sunlight burns over the badge's edge by taking its light from the disc's visibility there.

**Astrolux** (`astrolux.glsl`, **Look → Pick**) draws its ribbons, blade sparks, globe lattice, drop shockwave and dust
with it: 733,184 points in five pools. The fragment and vertex stages share one camera and the rings' rotations
(`camBasis`, `armillaryM1..3`, `proj3D`), so the points sit on the rings the fragment stage draws.

**Voltage** (`voltage.glsl`) draws lines with it: samples along crooked paths. What that took:

- Everything that changes shape does so from frame to frame, never between the sub-samples of one frame (`frameTime`):
  motion inside a frame is drawn as copies side by side.
- `route` hands back how stretched the path is at each sample, so a line is as bright in its bends as on its straights,
  and `lineFlux` widens a sample that stands far from the next one: without it thin lines fall into dots.
- A wide glow follows the same path as the core. On a simpler path it stands beside it as a second, blurred line.

**A look that needs a memory.** A shader sees one frame. What Voltage's arcs do over time (strike, hold, let go, cool) is
worked out a song ahead in `stviz/voltage.py` and handed over as `u_discharge`, one block of vec4s a frame; `gl.py` builds it
once a song for a scene that reads it. It works on the analysis' 60 Hz ticks, so every frame rate shows the same events and a
seek needs no run-up. `voltage.ROWS` and the array's size in `common.glsl` must agree (`tests\acceptance.py` 5j).

**Heartwood** (`heartwood.glsl`, **Look → Pick**) is a tree of light the song grows out of the cover: 1,857,592 points in six
pools (wood, roots, blossoms, petals, the bud that is the song's clock, motes). It remembers the whole song, not the last
seconds. `stviz/growth.py` (`engine/src/growth.rs` in the app) works out once a song how far the tree has grown at each tick,
0 to 1, faster where the song is loud (`u_grown`), and how loud each of 32 bands was during each of 256 equal steps of that
growth (`u_memory`, x the band, y the step). A blossom looks its own note up there. A scene that wants either declares
`uniform sampler2D u_memory; uniform float u_grown;` itself; both engines then bind them (`tests\acceptance.py` 5k).

- A strand's way through the crown comes from its number alone: each fork halves a cell of the crown, by height and then
  round the trunk. So the twigs fill the crown evenly for every seed, and any point can be worked out without its neighbours.
- A strand of points looks brighter where it runs toward the camera. `along` divides that out.
- The whole song goes by again in its last seconds, before the picture fades.

**Phoenix** (`phoenix.glsl`, **Look → Pick**) is a bird of fire with the cover for its heart: 1,826,816 points in eleven pools
(flight feathers, the shorter ones over them, trails, soft fire, breast, head, crest, tail, the fuse that is the song's
clock, embers, the drop's sparks) over a fragment that draws the sheets of flame on the wings and the smoke behind, which the
bird lights. Its wings beat on the kicks. A wing thrown down has to be up again when the next kick lands, so each beat must
know how long it has: `engine/src/wingbeat.rs` works that out once a song from the hit
table, with slow beats of its own where there are no kicks. A scene that declares `uniform vec4 u_strokes[12];` is handed
the newest twelve: seconds since the beat began, how long it lasts, its weight (`engine\tests\every_scene.rs` holds the twelve).

- `stroke(ago)` is the wing as it was `ago` seconds ago. A trail asks it for the moment its flame left the feather, so fire
  follows a wing by itself, at any speed.
- `u_strokes` and `u_hits` are the frame's, `u_time` is the sub-frame's. What mixes them (an ember's birth, its age) takes
  `within()` off first; without that one ember is drawn as four, side by side.
- A build burns the bird from the feathers' tips to the heart (`burn`: how far a piece is from the heart, against how far the
  fire has come). On a drop the same pieces unfold out of the heart in 0.2 s.
- `breed()` gives each seed its own tail, crest and feather length; the head looks left or right.

**Cathedral** (`cathedral.glsl`, **Look → Pick**) is a nave whose end wall is a window round the cover: walls, vault and arcade
are worked out from the ray, the water mirrors them, and 262,144 points are the candles' flames, the dust in the light and the glass
dust that bursts out of the window on a drop. A sound leaves the window and travels toward us (`CARRY`), so near things play
what the window played before.

**Leviathan** (`leviathan.glsl`, **Look → Pick**) is one body met by walking the ray: a round spine that bends, with fins and flukes
as flat ovals. 756,000 points are the spray, the wake, the bubbles and the life in the water.

- A pose that a build leads up to and a drop goes on from has to be the same on both sides of the drop's first frame. The way up is
  worked out from `u_build`, the leap from the seconds since the drop, and both meet in the same two constants.
- A scene that moves by the time since a drop declares `uniform float u_drop_age;` itself (seconds, 99 before the first drop).
  `u_hits[0]` does not tell it: a soft drop has no ring. Nor does `u_impact`: beside a second look with a `soft_rise` it
  swells in on a soft drop, and a time worked out from it runs backwards.

**Volcano** (`volcano.glsl`, **Look → Pick**) is a height over the ground met by walking the ray, a volume of smoke, and 545,000 points
(sparks, fountain, thrown rocks, embers). The rivers lie in the valleys of the same function that makes the mountain.

- A river must not turn so far with the angle that it runs uphill: `river` winds with the distance from the crater, and only a little
  with the angle.
- Smoke walked along a ray that looks up is smeared into streaks. Here each pixel keeps its place and only the depth is walked.
- `born()` numbers a beat from the frame's own time, not the sub-frame's (`within()`), or one spark is drawn as four.

**Phoenix Rising** (`phoenix_rising.glsl`, **Look → Pick**) is Volcano until the song's climax and a phoenix after it, in one place and
under one camera, with a ball of fire between the two. Volcano and Phoenix stay as they are; the mountain's parts are copied here, and
the way Phoenix beats its wings. The bird itself is 835 ribbons (section 1d). 2,000,000 points serve twice: before the climax they are
the fountain, the threads of fire round the ball and the sparks it draws in, after it the bird's sparks and ashes and the flame that
leaves its wings.

`engine/src/climax.rs` finds the climax once a song: the last big drop with 12 s or more after it, else the last soft one, else, in a
song without drops, the place where it steps up to its strongest, on a kick. A scene that wants it declares
`uniform vec4 u_rise;` itself: seconds since the climax (less than 0 before it), how far the ball has grown (0 to 1) and its
pace, seconds since it began to. The ball grows for 4 to 16 s, half of it evenly and half in gulps on the kicks.

The owner can say when it is, in the song's drops: `"80.01 climax"`. A second one, and any after it, is a **rebirth**: the bird comes
down over the crater, a new ball grows behind its heart, it folds itself up into it and is born once more. It folds where the music
stops before that drop (the bass gone for 0.6 s or more), else 2 s before it. A scene that reads `u_rise` is also handed these:

| Uniform | What it says |
|---|---|
| `vec4 u_again` | Seconds since the bird last was born; how far the ball it is born from next has grown, and its pace; seconds since that next time, less than 0 (−1000: there is none) |
| `vec2 u_next` | Seconds since that next ball began to grow, and since the bird began to fold itself up for it; less than 0 before, and when there is none |
| `vec3 u_soar` | The flight between the drop it was born on and the next climax or the end: how high the view is, 0 over the mountain to 1; how far the bird has climbed, a push for every beat of its wings; its pace |
| `float u_woken` | How far the mountain has woken, 0 at the song's start to 1 on the first drop or as the first ball begins to grow; the louder the song, the faster |

- **The cover's way and the view's are one.** `climax.rs` moves the cover, `aim()` in the shader moves the mountain; `thrown` and
  `home` have to be the same in both. While the mountain wakes the view comes nearer with the crater held still, so the cover need
  not move.
- **Nothing stands before the bird.** No disc shows (`"cover": "world"`, alpha 0): `u_disc` is only the place all of it is built round.
  The cover is a vision in the smoke over the crater instead, soft, torn by the smoke's own noise, in and out with the song's energy.
- **The moon is the song's clock** (`moonAt`, `waxed`). Its dark side is the sky's own colour without its stars, with a little earthshine:
  black, it was a hole in the sky. Smoke and cloud part before it (`clearing`), and the wings beat under it.
- **The night takes the fire's light slowly.** `alight()` is the red that comes with `u_woken` and the gold of the last 27 s. The far
  land's haze is made of a little of it: with all of it the plain is brighter than the sky behind it.
- **A slate-blue night and an orange fire** are across from each other on the wheel, and a fire dyed with such a night goes pink.
  `across()` says when that is so, and the fire's deep end is then its own colour, squared.
- **Lightning is a line of 22 pieces**, kinked at three sizes (`jagged`). The distance to a curve that is shifted sideways breaks up
  into crumbs wherever it runs steep.
- **A ribbon for every feather.** `plume()` says where each grows, which way and how long. From the hindmost: the light behind the
  wings, the tail's locks of fire, 24 flight feathers a wing and five rows over their roots, the mane along the arm, feet, body, crest
  and head. Beak, jaw and brow are outlines in the head's own measure (`face`), so they stay sharp at any size.
- **An eagle, not a rooster.** A comb that stands up, a thin neck, curling tail feathers and hanging wings make a rooster of a bird of
  fire. A hooked beak open in a cry, a low brow that cuts the eye off straight, flames swept back, a short strong neck, a broad chest,
  claws held out and wings raised on a real arm make it a bird of prey.
- **Wings are glass when the light is behind them** (`BEAM`, the first 48 ribbons): every feather it goes through leaves it redder
  (`through`), and past their ends it goes on as beams. Glass that only shines by itself looks like a red sheet. Their edges and ends
  burn, and next to the body they are solid fire. Small feathers lie close, so their edges are dimmer, or there is nothing but edges.
- **One number says how hot a place is** (`fire`): what is dim is red, and only what is bright is white. A dim light of a high heat looks
  like mustard.
- **The bird is born from the ball**: `formed(c, a)` says when a piece that belongs `c` from the heart is in its place. Until then it
  flies in the fire and is hardly seen (`to * to * to` in `burn`), or it is a white fog.
- **Fire is bright where it is hot.** Pale colours at a middling brightness look like beige paper. `blast()` and `orb()` go to white only
  together with their light.
- What a ball of fire carries is looked up in the ball's own measure (`v / R`), so it flies outward with it. Smoke that is looked up in
  the picture's measure stands still while the edge runs over it.
- Four sub-frames are four steps through the smoke's layers only when each is moved by a quarter: `ign() + within() / u_dt`. Twice
  that gives two of them the same place, and the pattern of the noise shows.
- From further off the crater is small, and a kick's sparks are all in one point when they start: they are faded in as they leave it.

**Revolution** (`revolution.glsl`, **Look → Pick**) is one place seen from two heights: a record as big as a country, whose grooves are
mountains when the camera is low. The land is a height met by walking the ray, the arm and its needle are distances met the same way,
and 620,000 points are the notes over the land, the sparks at the needle and the dust in the air.

`engine/src/record.rs` cuts the record once a song. A scene that wants it declares these itself, and the engine then hands them over
(`engine\tests\every_scene.rs` holds the size):

- `uniform sampler2D u_land;` the whole song as a strip, 32 pitches across (x) and 8192 places along it (y, 0 the beginning). Red: how
  loud that pitch was there. Green and blue: the left and the right channel. Alpha: how intense the song was. With mipmaps.
- `uniform vec4 u_spin;` turns played, their pace a second, the turns the song has (9 to 26, about 12 s each), seconds a turn takes.
- `uniform vec4 u_shot;` 0 low over the land to 1 high over the record, and its pace; 0 to 1 down between the ridges while a drop builds,
  and its pace. The flight has to know a drop before it comes, and that a song is about to end, so it is worked out ahead.
- `uniform vec4 u_lean;` 0 straight over the record to 1 leaning over it, and its pace; how high the low flight is, and its pace.

What it took:

- **Every value comes with its pace**, so a sub-frame can go on from its frame: `value + pace * within()`.
- **Motion blur.** Four sub-frames show something quick as four copies. Here every pixel looks at its own moment inside its
  sub-frame (`MOMENT`, from noise with nothing coarse in it), and at up to four moments during a leap. What stands still stays sharp.
- **Fine lines on a slope** need the width a pixel covers across the groove there, not on flat ground: `foot` in `land()`. With the
  flat one the lines vanished on the near slopes, or shimmered on the far ones.
- A line drawn from the sound wave is the distance to its nearest pieces. Dividing by the slope instead leaves hairs on it.
- The diamond is thirty-three planes, met exactly (`pierce`). As a distance its edges came out torn: a slope measured across an edge
  belongs to neither side. A narrow bevel runs along them, since a cut stone shows its edges as thin lines of light. Inside, a ray is
  thrown from facet to facet six times, for each of three colours. What it sees is the sky, the land, the light at the stone's own
  point and twelve small lamps, one a pitch.
- From low down the land takes its shape from a smoothed level of the strip (`smoothed`, `SILK`): its finest detail tore the far
  ridges into dots. The detail comes back as the flight goes up. The level is a fixed one; one that slides with the distance ribs
  the land.
- **Thin crests.** A sight line that steps only by its height over the land steps past them and leaves dashes. It stops at every
  crest it crosses (`ACROSS`, in `march()`), and it closes in on the land behind the loop: inside it, the pixels beside it wait.
- **Light on a crest** needs the slope taken on both sides and wider than a pixel. Taken to one side it flips over there from one
  pixel to the next, and the rim of light comes out as dots. The fine lines keep the slope to the pixel (`sheer`).
- The arm lies in three boxes (`LO`, `HI`), and a sight line that misses them costs nothing. One box round all of it took a
  quarter of a frame in the low flight.
- The cover hangs in front of the camera at a distance of its own (`AWAY`), which keeps it off the land all the way up.

**Inscribed** (`inscribed.glsl`, **Look → Pick**) is one thing and nothing beside it: a torn cloth on a staff, with words on it that
are written all song long. The cloth is 512 ribbons (four parts of 128 rows, section 1d), 136 more are its loose threads and 30 the light
that goes on through its holes; the sky and the staff are the full-screen pass; 3,900 points are sparks and dust.

`engine/src/quill.rs` works out once a song when each letter is begun (on the beat nearest to its even place), and the weather. A scene
that wants these declares them itself. Each value comes with its pace a second after it:

| Uniform | What it says |
|---|---|
| `vec4 u_quill` | Letters the painting is ahead of an even pace; how near the eye is, 0 the whole cloth, 1 near the brush, 1.6 at the song's start |
| `vec4 u_weather` | How light it is, 0 night to 1 day and a little more in the last drops; how hard the wind blows, 1 as in a drop |
| `vec4 u_banner` | How far up the staff is raised, 0 to 1; how much the words are on fire, 1 as a big drop begins |

- **The cloth keeps its length.** A place on it is found by walking from the staff in 8 cm steps, each step in the direction the wind
  gives that part (`lean_`). Shifted sideways by a wave instead, a cloth stretches like rubber. Between its three rips each strip flies by itself.
- **Light comes through it.** What lights it is behind it, so it is brightest where it stands straight to the sun and where the sun itself is
  behind it (`back`, `glow_`), and thin places are lighter than thick ones (`worn`). Light on its near side alone makes paper of it.
- **Its far side is the lit one.** In a strong wind a torn end folds over and shows us that side (`faces`). Without the sun's light on it the
  fold was a black gap in the cloth for a few frames, dozens of times in a song. No still had shown it: the whole-song draft did.
  In a crease farther in, that light has come through the cloth beyond it first. At full strength there it is a bright jagged line: a crease
  shows each ribbon's edge.
- **A weave has two ranges.** From afar it is a grid that fades out before it can shimmer; near by each thread goes over one and under the
  next (`weave`). What a pixel covers says which.
- **Torn, not cut.** `whole()` is how far inside its outline a place is: edges, rips, tears and holes in one distance. Past it single threads
  stand out, along the cloth and across it.
- **The letters are strokes of a broad brush** (`capital`), thick down and thin across, a little different each time. One number says how hot
  each is (`heat`), and what it shines with comes from that (`glowing`).
- **By day a glowing letter needs a dark edge**: against a bright cloth, light on light cannot be read. The cloth beside a hot letter is
  burnt a little (`writing().w`). By night nothing of that is needed.
- **A light that has to land on a beat starts before it.** The clouds take a moment to open, so they begin 0.07 s before a big drop.
- **A wave, not a blink.** A kick's light starts at the sun and runs over the cloth (`beats`). Each place swings by a tenth or more, the
  whole picture by a third of that, so many kicks a second do not make it flash.
- The eye goes along the lines without a jump: `along()` goes on from the end of a line to the start of the next, and the eye follows the
  mean of the last two letters' way.

**Shieldwall** (`shieldwall.glsl`, **Look → Pick**) tells one story in twelve acts, each in a place of its own: Helaman's sons, Alma 53 to
58. The full-screen pass is the land, 2,400 ribbons are the men, their banners, the smoke and the messenger's light, and 3,000 points are
sparks, dust and the splashes of the rain.

`engine/src/muster.rs` cuts the song into the acts, by its drops, its longest break and the place where the band stops. An act that a
song has no room for is left out. A scene that wants these declares them itself. Each value that moves comes with its pace a second after it:

| Uniform | What it says |
|---|---|
| `vec4 u_act` | Which act, 0 to 11, numbered as `Act` in `muster.rs`; seconds since it began; seconds it lasts; how much the music holds its breath, 0 to 1 |
| `vec4 u_beat` | Beats since the one nearest to the act's beginning; the share of the act's drum hits that have counted, 0 to 1 |
| `vec4 u_heard` | How much of the act's sound has been heard, 0 to 1; the act before this one and the one after, −1: none |

- **One thing goes through all of it**: the shield with a spark in its heart. It is the first picture and the last, every son carries one, and
  the beams that the sparks throw are the equalizer. Without it, twelve places are twelve looks.
- **A man is a skeleton.** `pose()` puts sixteen joints in metres, the vertex stage turns them to the camera, and the ribbon's fragment
  stage draws a body round them (`man`). So he is right from every side and in every step, and there can be 2,060 of him: as many as there
  were, wherever all of them are seen.
- **A face is where it looks.** Brow, sockets, nose, mouth and the shade under the chin, each a little darker or lighter. With a dark block for
  a nose alone he is a shop-window dummy.
- **The clock has to stand on something.** The thread of light behind the messenger lies on a horizon, a ridge or the top of a wall. Among trees
  and in the gorge there is none, and a line in the air is a bar: there a runner carries the torch and nothing trails behind him. The torch is at the
  same place across the picture in every act (`meterAt`), so a cut never moves it.
- **Measure where the clock is, all through the act.** The stills were fine, and yet in the first draft of a whole song the torch left the
  picture for two seconds in the gorge, and on the last hill the men stood right in front of it. Now the camera looks up with the runner
  (`followRunner`), the path he runs on is smoother than the rock, and nobody stands before the torch or the fire at home (`onHill`).
- **A ribbon knows nothing of the land in front of it.** Whoever is behind a bend or a ridge has to be hidden by hand (`gorgeHides`,
  `behindHill`). The vertices hand over how far behind the edge they are, and the pixel says yes or no. With a yes or no from each vertex,
  the legs fade away like a ghost's.
- **A cut is a cut only where the music cuts.** Everywhere else one act goes into the next through darkness, dust or light. The letter is
  cut in for four beats, and the torch stays where it was.
- **This is ancient America**: earth mounds, banks with timber walls, thatch and woods. No stone castle.
- **Woods are not blobs on sticks.** A tree near by is several clumps of leaves with sky between them, or a pointed one. From above, woods
  are many small crowns, met as a height field, half of them pointed.
- **The compiler writes a function out at every place that calls it.** Eight places in one file came to more than the driver would take in
  reasonable time. What is heavy is called once, in a loop whose start the compiler cannot know (`NIL`), so that the loop is not written
  out either: a normal is four samples in such a loop, not four calls.
- **A distance that looks at a thing only from near by has to say how far its surroundings are.** Else the ray steps into the thing and stops
  inside. The picture still looks right; only its shadow falls the wrong way, as the letter's did.

## 1e. A song's footage

`footage.glsl` shows a video from another program (`docs/FOOTAGE.md`). A scene that declares `uniform sampler2D u_footage;
uniform float u_has_footage;` itself is handed the frame of the song's footage that belongs to its moment, as wide and high as the
picture, first row at the top, sRGB as in the file; `u_has_footage` is 0 at a moment that has none. The song needs footage for every
moment at which such a look is on screen before a video can be made. Four things are of use elsewhere:

- `uniform sampler2D u_sky; uniform float u_has_sky; uniform vec4 u_view; uniform vec4 u_bolts[4];`: where the film's sky is open, where its
  camera looks and what strikes (`footage_sky.glsl`, `engine/src/sky.rs`, `docs/FOOTAGE.md`), for light that WaveForm draws into the film.
- `#define WF_LEAST -4.0`: a scene's light may go below 0 (1 without it), down to this. The tone map takes pure colors there.
- `"build": 0.0` in the header's `post`: the darkening before a drop, times this.
- `undeveloped()`: the light that the tone map turns into a given color.

## 1d. Optional ribbons

For shapes that lie over each other, such as feathers, petals or panes of glass, the engine draws ribbons: strips of 40 steps, over the
full-screen pass and under the light particles, each over the ones before it. Set `"ribbons"` to their number (up to 4,000). The scene
file is compiled once more for them, with `WF_RIBBON` defined, and gives both stages:

```glsl
// With "ribbons": 24 in the scene metadata
#ifdef WF_RIBBON
#ifdef WF_VERTEX
flat out float v_pitch;
out vec2 v_at;
void ribbon(int id, vec2 at, out vec2 p){           // at.x: 0 to 1 along it; at.y: -1 or 1, one edge or the other
    v_at = at;
    v_pitch = float(id) / 24.0;
    p = u_disc.xy + rot(TAU * v_pitch + 0.1 * u_clock) * vec2(u_disc.z + 0.5 * at.x, 0.13 * sin(PI * at.x) * at.y);
}
#else
flat in float v_pitch;
in vec2 v_at;
void ribbon(out vec3 light, out vec3 through){
    float edge = smoothstep(0.75, 1.0, abs(v_at.y));
    light = C_MID * (0.04 + 0.4 * edge + 1.5 * specSoft(v_pitch, 0.6 * v_at.x, 2.0));
    through = mix(vec3(1.0), C_HI, 0.5) * (1.0 - edge);
}
#endif
#endif
```

- `light` is what a ribbon gives off, linear as everywhere. `through` is how much of each colour it lets through from behind: 1 is clear
  air, 0 is solid, and a colour is glass of that colour. What is lit behind a ribbon shines through it by itself.
- Ribbon 0 is hindmost. There is no depth buffer: number them from the back to the front. One that is not there goes far off the
  picture, `p = vec2(9.0)`.
- A ribbon has no soft edge of its own. Let `light` go to 0 and `through` to 1 before `at.y` is -1 or 1, or give it a rim that may be sharp.
- Each sub-frame is finished by itself, its ribbons and particles included, and then added up. A ribbon that moves is smeared, and
  holds back only what was behind it at that moment.
- They cost little: 835 of them took 3 ms a frame at 1440p with 4 samples on an RTX 2060 SUPER. The same light shafts looked up for
  every pixel in the full-screen pass took 17.
- A uniform that only the ribbons read is worked out for the scene all the same.
- **When they hide most of the picture**, the full-screen pass is drawn for nothing there. With `"hides": true` in the metadata the file is
  compiled a third time, with `WF_HIDE` defined beside `WF_RIBBON`, and gives `bool hides()` for the ribbons' fragment stage: true where
  nothing behind that ribbon will be seen. Those places are marked first, and the full-screen pass is not run on them, so leave out of
  that vertex stage whatever `hides()` does not need. `through` still lets light through there, but what is behind is black; what should
  still glimmer through is added to `light` (Inscribed's `clearly()`). It took Inscribed from 195 to 124 ms a frame at 4K.

## 1f. Solid models and maps

A look can have real models that hide each other and what is behind them: thousands of copies, each only as fine as its size in the
picture asks. **First Light** (`first_light.glsl`, **Look → Pick**) flies through the ice of a planet's rings with them. Everything is
drawn from its moment alone, so parts, previews and a render that goes on work as in every look.

| Key | What it does |
|---|---|
| `"solids": "ice"` | The look has a camera, and models in front of it. `engine/src/solid.rs` makes their shapes, `engine/src/flight.rs` flies the eye and lays the ice. Another kind of model is another name in `flight::FIELDS`. Not together with `ribbons` or `feedback`. |
| `"veil": true` | It has something thin before and between the models as well, such as the rings. |
| `"maps": [[4096, 2048], …]` | Up to four pictures that the look draws once, when it is chosen: what is too much work for every frame. The sizes are for 1080 rows and more, half of that under 1080 and a quarter under 400. Each point has two numbers from 0 to 1. One that reads `u_seed` is drawn again for a video with another seed. |

The scene file is compiled once more for each, with one name defined:

| Defined | What the file gives | |
|---|---|---|
| `WF_SOLID` | `vec3 solid(vec3 at, vec3 normal, vec3 on, float size)` | The light of a point on a model: where it is from the eye, which way it faces, where it is on the model (within 1 of its middle), and how large the copy is. The engine has placed it. |
| `WF_VEIL` | `float veil(vec2 p, inout vec3 light, inout vec3 through)` | How far ahead the thin thing is (0: not here), its own light, and how much of each color goes through it. |
| `WF_MAP` n | `vec2 map(vec2 uv)` | Map n, which the other stages read as `u_map0` to `u_map3`. It is drawn twice as fine and halved, and goes on past its right edge from its left one. |

- `scene()` is not even run where a model is. Particles are drawn at infinity: a model hides them, the veil lies over them.
- The camera: `u_eye`, `u_right`, `u_up`, `u_ahead`, `u_focal`. The ray through `p` goes along `u_focal * u_ahead + p.x * u_right + p.y * u_up`.
- `u_tape` with `u_tape_pace` is the whole song, so a look can show what was heard at any moment (`heard()` in First Light): how hard the drums hit
  (against those within a few seconds, so a song that is loud all through still has drums), the bass, how loud it is, the number of the last hit.
  With `[timing] real_drums` its drums and `u_kick` answer kicks and low toms, snares and high toms about half as much, and nothing else (`engine/src/drums.rs`).
- A copy that is small against its way from one sub-frame to the next would be a trail of dots: it is left out. Where all of them rush by, as when
  the eye goes through the rings, the frame is made of up to four times as many pictures.
- What it costs: 15 to 26 ms a frame at 1440p with 4 samples on an RTX 2060 SUPER, and about 3 s for the maps when the look is chosen.
- Maps are for every look, not only for those with models. Land that a ray is walked over is the best case: Gargantua takes 61 ms a frame with its rock on
  a map and took 115 without. What to know: a point outside the map has to be worked out as before; keep the rest of the numbers inside 0 to 1 (`0.35 + 0.4 * h`);
  `u_map_size` is how large the map is while `map()` draws it, twice what `textureSize()` says later (up to 4096); random numbers must not be mixed by the texture's filter
  (`known()` in `ocean.glsl` reads the points themselves).
- Fine lines in a map need a map that is drawn finer than they are. The planet's clouds follow the wind back 80 short steps; 40 long ones made
  them grainy.

## 2. Art direction (the rules that make it look expensive)

1. **Dark stage, bright hero.** Background stays below ~0.05 linear; one clear subject carries
   the light. If more than a third of the frame is bright the bloom turns it to fog and YouTube
   turns it to mush. Emissive lines and cores: 1.5 to 4.0. Lit surfaces: 0.2 to 1.0.
2. **Every colour comes from the palette**: `pal(t)`, `palc(t)`, `C_BG C_LOW C_MID C_HI C_HOT`.
   White is allowed only for hot cores and stars. That is what makes every scene work with every cover's colours.
3. **Nothing jitters.** Drive size and brightness with the smooth envelopes (`u_bass`, `u_mid`,
   `u_high`, `u_level`), accents with the impulses (`u_kick`, `u_hit`), travel with `u_flow`, or with the look's own
   `u_clock` (meta `clock`). Something that travels and keeps the sound it set out with reads the spectrum's history
   at `clock_age(back)`: the seconds since `u_clock` stood `back` behind, right however its pace has changed since
   (`specSoft(f, clock_age(back) / 4.267, lod)`; the engine hands the clock's last 4.27 s over as `u_clock_ago`).
   Never multiply `u_time` by an audio value: the motion would jump backwards. A camera that flies forward on kicks
   uses `u_kick_push` (the badge's swell added up: real kicks only, each as heavy as it is, a quarter in a calm part),
   not `u_kick_acc`: a step on every bass onset reads as the camera jolting in a calm part (the owner, of Nebula and
   Cubes). Cubes takes no step at all, and no house zoom on a kick
   (`post.punch` 0).
4. **Know when the frame flashes.** There is no limit on it (the user, 2026-12-26: light that goes with
   the music stays). These songs have a low onset 4 to 6 times a second, so anything that covers
   more than a quarter of the picture and follows `u_kick`, `u_bass` or the live spectrum is a
   strobe: let it be one on purpose. `look -- qa` counts it with the broadcast guideline (columns
   `flash` and `over%`, more than 3 a second), and a look that goes over is named as one that does:
   it can set off seizures in some viewers. How the catalog was made calmer when there was a limit:
   - Wide things lit by a pulsing thing (fog glow, wall reflections): light them from a steady
     level and let only the thin source snap (`tunnel`: `react`).
   - A subject that fills the frame riding a fast envelope (`aurora` on `u_mid`): take most of
     its level from the slow `u_energy` and let the fast envelope only lean on it.
   - A kick accent placed on the brightest, widest part of the subject (`aurora` hems,
     `ridgeline` front lines): start it next to that part, or keep its gain near 1.
   - Bright objects passing the lens several times a second (tunnel ribs, rooftops): fade them
     out before they reach the lens, or slow the flight.
   - Geometry that redraws itself in one frame (equalizer towers): average the last 0.13 s of
     history so it moves instead of cutting (`cubes`: four `specAt` taps).
   - An event that can land anywhere (`clouds`: sheet lightning in a noise cell) will one day
     land under the camera and paint half the frame white for one frame. One such frame is a
     single flash, so `flash` lets it through; the `jump` column does not. Keep such events
     far away and small.
   Free: a pulse on a thin line or a small object, and a pulse that *travels* (older = further
   away, via `specAt(f, age)`), because only a narrow band of the frame changes at a time.
5. **The music's structure must be visible.**
   - `u_energy` (slow): how busy and bright the scene is. Calm and loud passages must look different.
   - `u_build` (0 to 1 before a drop): tension. Pull in, tighten, dim, hold your breath.
   - `u_impact` (one-shot at the drop): release. A burst, a shockwave, a flare.
   - `u_drop` (1 during the drop): a visibly bigger mode, not just "brighter".
6. **Depth.** At least three layers: far background (haze, stars), subject, near foreground
   (dust, flares). Fog distant things toward `C_BG`.
7. **`u_seed` changes structure**, not only phase: counts, symmetry, style A or B. Two songs on
   the same scene and palette should still look like siblings, not twins.
8. **Composition is guaranteed, not found.** Subject centred or on the lower third, for the
   whole song and for every seed. A camera that wanders through a noise field will sooner or
   later look at nothing (`qa` column `dark%`) or sit inside a wall of fog. Build the subject
   around the camera path instead (`nebula`: a corridor kept clear, gas that never thins to
   nothing). Keep the bottom-left corner (x < 35 %, y < 18 %) calm: the title sits there for
   the first seconds.
9. **Smooth beats sharp.** Thin 1 px detail and fine noise do not survive YouTube. Prefer bold
   shapes, soft gradients, glow. Edges: `smoothstep` over `px = 2.0 / u_res.y`.

## 3. Technical rules

- GLSL 330 core, AMD drivers are strict: no implicit vector truncation, declare before use,
  every code path returns.
- No NaN: guard `normalize(0)`, `log(0)`, `pow(negative, x)`, division by zero, `atan(0, 0)`.
- Raymarchers: dither the start with `ign(gl_FragCoord.xy)`, use `tnoise`/`fbm3` (texture)
  inside loops, not the hash noise.
- Feedback scenes: state = what you return. Scale every decay and injection by `u_dt`.
  Sample `u_prev` with `uv`.
- The cover behind a look follows the song's own Size and Brightness (the Appearance sheet, `cover.framing`): a
  channel look (`"disc_art": "emblem"`) gets it in `u_art`, its backdrop, so map the frame onto `u_art` 0..1 as the
  Default looks do; a world that spreads the cover across the frame uses `cover_stage` or reads `u_cover_fit` (0 fill
  .. 1 the whole cover). Either way meta `"backdrop"` is worked out, and the app's sheet lists the look. Read the cover
  with `art_soft` and cap it with `art_cap`: they carry the song's brightness (`u_cover_light`, 1 in every look
  without a cover behind).
- Budget: at most 60 ms per frame at 2560x1440 with 4 sub-samples, ring and cover included
  (`preview bench`). On the RX 9070 XT with the GPU to itself (round 2): most scenes 8 to 16 ms,
  ocean 22, aurora and clouds 30, blob 38, nebula 47.

## 4. Workflow

```powershell
cargo run --example look -- sheet myscene --song a.mp3 --at calm,groove,drop
cargo run --example look -- sheet myscene --song a.mp3 --at 0 --step 12 --n 16 --cols 4 --seed 0.8   # across the song
cargo run --example look -- sheet myscene --song a.mp3 --at 63.2 --step 0.033 --n 12                 # consecutive frames
cargo run --example look -- sheet myscene --song a.mp3 --palette all --cols 4                        # all 16 named palettes
cargo run --example look -- sheet myscene --song a.mp3 --cover other.png                             # with another cover
cargo run --example look -- qa myscene,myscene:bloodmoon --song a.mp3
cargo run --example look -- bench myscene --song a.mp3
```

A scene is done when:

- it compiles, and calm, groove and drop look clearly different and good on several songs and covers;
- there is a good frame at every one of 16 moments across the song (`--step 12`), on three seeds;
- there is no palette it cannot carry (`--palette all`);
- `qa` gives `dark%` 0, `fog%` under 2, `jump` under 15 and
  `drop/x` above 1.2, and says how much it flashes. Measure the hardest-hitting song you have for the flashes, and a gentle one for `dark%` and `drop/x`;
- it is inside the budget.

Stills lie about motion. The three defects that reached review in finished-looking scenes
(a nebula that was empty a fifth of the time, a tunnel that strobed for a quarter of the song,
clouds that went white for single frames) were invisible on the contact sheet and obvious in
consecutive frames and in `qa`.

## 4b. Into the app, and out to installed copies

Nothing in the app needs changing for a new scene. The engine's `info` lists every visual it finds
(`gl.manifest()`), so the scene shows up in the app's gallery as soon as the file is in
`shaders\scenes\`. The app makes the gallery pictures through the engine, and its cache key includes
the shader file's time, so editing a scene redraws its picture.

1. Write `shaders\scenes\<id>.glsl` with `"roles": ["pick"]`. While you work, name it `_<id>.glsl` if a
   render is running (see `CLAUDE.md`), and rename it when the render is done.
2. Check it: section 4's list, plus `cargo test --test every_scene -- --include-ignored` in `engine\`, which checks every
   header and compiles and draws every look.
3. Run `.\build.ps1 -ExeOnly` and look at it in `WaveForm.exe` (Look, Pick). The owner judges it there,
   or in a whole video they ask for.
4. When the owner asks for a release, `.\release.ps1 -AllowNew shaders\scenes\<id>.glsl` ships it (`-AllowNew`
   names the new files that may be published; any other new file stops the release). It compiles every scene on
   this machine first (`engine\tests\every_scene.rs`). Installed copies get it from
   Settings → Updates, and the installer replaces `shaders\` whole, so a removed or renamed scene
   disappears too. Videos already made keep their look: a song's `*.look.json` names its scene, so
   never rename or delete a scene that a sidecar uses. Retire it as `legacy` instead.
5. When the owner approves it for automatic choice, change its role to `"main"` and give it a `mood`
   (`docs/ART_DIRECTION.md` section 6).

## 5. Catalog (18)

The 18 world scenes, what each shows, its disc, rings and moods: `docs/ART_DIRECTION.md`
section 5 (and the mood map in section 6). That file is the brief they were written against.
The scenes as they were before this round are in `previews/old/scenes_before_round2`; the
retired ones stay in `shaders/scenes/` as `_*.glsl` and are never picked.

New circle looks (2026-12-10; role `pick` in 0.1.0.32 to 0.1.0.36, then `test` again: the owner, 2026-12-11, "they
should still be in testing as they still look pretty bad"), one for each of eight mockups the owner sent, reworked the same day by the
art director against the mockups: `opal` (a pearl orb in a crown of frosted-glass rods laid across a circle of beads, in
twelve fans), `galaxy_bloom` (one unbroken waveform wrapped round a circle, swelling into twelve diamond bursts, round
two hoops of glass), `screenprint` (a record printed in flat inks, the cover as its label), `ferro` (dark liquid chrome
standing in spikes round a speaker), `crystal` (a brilliant-cut gem, needles of split light, a crown of six-sided
crystals), `waveflower` (two twisting ribbons, each a sheet of separate threads), `holosphere` (a wireframe globe with
bursts of needles) and `neon_vinyl` (a record with neon spectrum bars, a clock arc and a dial). Each draws its own ring
(`"rings": ["none"]`) and keeps the cover in its disc; each file's header says how it reads its mockup.

Their colours come from the cover, but not flat: with `palc` alone a one-colour cover (most of the catalogue) gave a
one-colour picture, and the mockups are all several colours. Each file has one small function (`pearl`, `neon`, `hue`,
`sweep`, `lamp`) that takes the cover's three colours in turn, brings them to one brightness and turns each a little
round the hue circle, so the look is a family round the cover's hue: a blue cover gives aqua, blue, violet and rose; a
warm one turns toward rose and hardly toward green (green beside a gold cover looked wrong). `crystal` mixes in a
prism's rainbow (that is what glass does to light), and `screenprint` prints three inks from the cover beside two
fixed warm ones (a red and a mustard) and a cream, as a print carries an accent. A new look after a multi-colour
mockup can copy one of these functions; `u_seed` also changes a count in each (fans, petals, lobes, bursts, facets).

**Every visual shows the cover beyond its disc** (the owner, 2026-12-11: "every visual needs the cover art in some
way"). The eight looks above first stood on plain dark navy, as their mockups did; beside the Default looks, whose
whole frame is the cover, soft and dim, they read as unfinished. Each now adds `cover_stage(p, level, soft, r0, r1)`
(`shaders/lib/common.glsl`) to its stage: the cover across the frame's width as the Defaults show it, held dim
(`level` about 0.013 for a figure of fine lines; the Defaults' is 0.022), softer than theirs (`soft` 1.7), much softer
still and darker near the figure (from `r0` to `r1` round the disc: an edge in the cover, such as an eclipse's moon,
never draws a hard circle round the figure), pulled a quarter toward the look's colours, a little brighter in a drop.
A look in which a photograph would be wrong weaves the cover in its own way instead: `screenprint` prints it on the
paper as a coarse halftone in its own colours, an ink like the rest.

Check a new look at many seeds, not only the default one. The final review (2026-12-11) found `opal` drawing black
wedges from the cover to the frame's edge at seeds above 0.72: with sixteen fans instead of twelve, a fan's position
came out a rounding past 1, and `pow(1.0 - x, 1.75)` of a number just below zero is a NaN, in every pixel at that
angle. A seed sweep that counts pure black pixels (nothing in these looks is pure black) finds such a thing in a
minute. Write `x * x` for a square: `pow(x, 2.0)` of a negative x is undefined, and only some GPUs forgive it.
