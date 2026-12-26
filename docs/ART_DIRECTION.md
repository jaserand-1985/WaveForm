# Art direction (round 3, 2026-12-08)

The owner gave the art director full creative authority. Where this file disagrees with
`HANDOFF.md`, `PLAN.md` or `docs/SCENES.md`, this file wins. `docs/SCENES.md` is still the
authoring guide for how a scene file is written and measured.

## 1. What the owner said

Ratings after watching the first batch (scenes shown without the circle layer):

| verdict | scenes |
|---|---|
| Good | cubes ("buildings"), mandala ("flower"), eclipse, gridrun, blob ("spiky ball"), ridgeline, skyline, and halo's circle around the art |
| Good idea, needs designed visuals that carry the waveform | orbit ("the atmosphere"), ocean ("on the sun or the sea"), clouds ("in the clouds or the sun"), aurora |
| Bad | tunnel, kifs, scope, smoke, ink, ribbons ("the horizontal ribbon visual I don't like") |
| "Kind of like, needs lots of work" | bokeh |
| Not rated | nebula |

Notes in the owner's words:

- Aurora: "needs to be more pillars of light flashing rather than horizontal lines flicking upwards."
  Later: "still needs to look like Aurora borealis, just have the waveform shoot up more like soft
  pillars in the Aurora, than it did before. The original Aurora was way too uniform."
- Buildings: "take out the road, the road doesn't need to be in there."
- Spiky ball: "needs to be much higher quality, higher resolution or something."
- Flower: "idea's good but needs to start out more simple during quiet parts and then transition
  into the full flower, or something you come up with something better."
- Pairs of scenes in one video do not work. One scene per song.
- The album art needs a spot. A floating rectangle "looks out of place". Halo's circle is the model.
- Colours should match the album art.
- Obvious song-to-visual pairings (a song called "Sea ..." getting the ocean) may happen, but only
  as an opt-in.
- The art director writes every scene. One implementation agent at most, for engine code and
  renders only.

Round 3 (2026-12-08), after the owner watched the 38 finished videos:

- "Remove vinyl, stage and Ferris. Those are bad." Later, on seeing it again: "I don't like abyss
  either." All four are retired (`_vinyl`, `_stage`, `_ferris`, `_abyss`). Three of the four were
  literal man-made props drawn flat; that reading is the art director's, not the owner's words.
- "Every style having a circle style visualization for the art seems a little much or out of
  place. Maybe on the ones where it feels out of place it can be a part of the faint background."
  See principle 3 and section 3, "Worlds that carry the cover themselves".
- Bokeh: "I liked the previous design better than this one. It just needed a better way to show
  the music's spectrum or waveform. It doesn't actually have to show as a waveform though; the
  bubbles were nice, just implemented poorly. It can just show as the bubble lights getting
  brighter and such." And: "Less blurring on the bokeh so we can actually read the album art."
- "Orbit dots doesn't go well together." Orbit no longer takes the dots ring.
- "I still think mandala needs a rework." The line-work mandala became a flower of filled petals.
- Orbit: "shouldn't the album art 'be' the big planet instead of having a 'moon' and 'planet'
  touching?" A first answer (the cover as a planet-sized disc with air round it) was wrong:
  "Previous design of orbit was better, I just wanted to have the one world (the one that's so
  big you only see part of it) with the album art being the surface of the world."
- "We also need a clever way of tracking the elapsed time of a song (0-100%) in the visuals.
  Eclipse has the sparkle that travels around the eclipse." Then, on the first set: "the progress
  markers should be very high quality subtle and beautiful/visually pleasing", "and not all the
  same style". Section 4b.
- Nebula: "you can't see much of the art work and not enough visuals (waveform data) with the
  music."
- "The 'camera shake' needs a better ramp, it's too much in quiet parts/quiet songs and not
  enough in big drops." "The circle rings in the eclipse effect have the same problem ... they
  should be more soft and less visible, they are distracting." "Any that has a 'kick ring'
  effect: they look good in drops, but anything not a drop is too much." Blob: "almost the same
  problem ... just a tad more tuning". Section 4c.
- Clouds: "I didn't mean to have actual waveform drawn as clouds. I meant showing the waveform
  data in the main lower blanket of clouds (where the lightning was)."
- Ocean: "the ocean cuts off when it clips into the horizon, very distracting"; the circle where
  the art is "doesn't have enough glow". Later: "ocean still clips waves on the flat horizontal
  line ... it should allow the wave form to dissipate in the distance without hard clipping."
- Clouds, second note: "no, I meant re-designing it without it being light in the blanket, I meant
  like a wavy blanket using the waveform data ... Also needs more lighting effects from the circle
  'sun' that show up on the clouds and blanket."
- Eclipse: "needs more of a soft border around the artwork so we can see the black of the eclipse
  on the edges so it contrasts the corona and sparkle better." And on its rings: "better bright
  drop rings but somehow it's missing other bright drop rings with hard drum kicks. The fainter
  ones need to be more faint."
- Nebula, after the rework: "looks good but seems repetitive, needs more visual spectacle."
- Orbit, third note: "it's missing the style of planet atmosphere that the 1st attempt had. It's
  clearly an exaggerated waveform atmosphere ... make the thin atmosphere have the waveform
  elements. It will be a shallower waveform on average, but drops should still show easily ...
  might need some upscaling on the art because it's really blurry when blown up."
- Spiky ball: "couldn't you draw the artwork as the blob, instead of a sticker on the blob?"
  Then, on seeing the cover wrapped over the whole ball and its spikes: "surface artwork should
  be confined to the 'sticker area'."
- Ocean, a third time: "ocean still has the same clipping problem."
- Clouds: "the waveform clouds should be slower and smoother."
- Rings, everywhere: "it's missing some hard kicks still, like not all kicks are weighted equal,
  it seems to have a bias towards one kick right at the drop. Hard kicks and drops are bright
  ring, normal kicks more faint and transparent so they are not distracting and repetitive
  looking during normal song (especially when it's not the main visual like in ocean)."
  Eclipse: "almost perfect, its only problem is that it seems to have multiple rings in hard
  kicks instead of one ring."
- "Songs without any kick drums or punchy bass can have smoother rings to reflect the smoother
  bass and beats. Use your own designing skills to create the perfect visualizations for each
  style." "Visuals should match mood/energy I think." Section 4c.
- Saturn: "it looks like the album art globe overlaps the inner rings and obscures it when that
  shouldn't happen if it was an actual planet."
- Clouds: "the horizontal cloud across the middle needs to look more natural."
- Rings, the rule in the end: "Bright kick rings should be the only option I think for hard kicks
  and drops. The normal and softer kicks can manifest as just background brightness changes
  just like some of the other ones, so kick rings aren't distracting."
- Rings, the last word: "I think we should only have one big kick ring per drop (however many
  the songs have, usually 1-3 drops) and make sure it plays on an actual kick on the drop,
  sometimes it plays on a sound before the actual drop." Then, on the clips: eclipse "missed the
  drop, waaaay too early", skyline "slightly early", clouds "perfect", ocean "too early, you
  picked the low bass rumble before the actual drop".
- "Once you think you got it, hand off generation to a haiku subagent", then "sorry make that a Opus subagent."
- On the first all-songs drop check: "Low Orbit fails (too late) ... A World Awakening fails (way too late,
  should be around 1:03 for 1st drop) ... Above the Clouds fails (way too late, 1st drop should be 51 secs) ...
  Aetheria fails (wrong 'drop' picked, should be around 52 secs for 1st drop) ... Aetheric Horizon looks good ...
  Aurora Pulse fails (way too late, 1st drop should be 1:01) ... stop generation and fix please because it seems
  most all of them will fail. No more subagents at this moment."
- On the second all-songs drop check (every drop of all 38 songs, a verdict on each): about half the drops
  "perfect", the rest named one by one: "too early, it picked the low sound before the big drop", "too late
  (seconds)", "should be around 1:06", "slightly late (like millisecond level)". And a new distinction: "this drop
  doesn't need a ring (this isn't the main drop/chorus)", "should be no ring since this is a soft drop or not a main
  one", "is a pre drop (soft drop), main drop is around 2:17". So: **main drops get the ring, soft drops only
  flash.** Then: "please fix the detector once and for all, and next time you render drop checks please include ms
  of the playing track (tenths resolution) as a debug overlay so I can give you the closest tenth if the detected
  drop is wrong. Also give me a simple .md template to fill out so I don't have to do all this typing manually."
- On the third check (the one with the clock), their filled-in sheet: "new detector did pretty dang good". Five
  lines changed of ninety: Aetheria 1:58.0 and Aetheric Horizon 1:23.1 "should be ring", Feather Light 1:42.6
  "should be no ring", Undertow 1:37.2 "wrong should be 1:36.0", Unwavering 1:48.9 "no, remove". Then: "and you are
  fixing the detector right, not manual changes?" They want rules that find the drops, not a list of corrections.
- "Also I think we need a good 'default' visualization that has the channel emblem with the circle bars and the
  faint background can be the cover art. Also opt in." And: "by good I mean the best layout you can come up with,
  but I'm mostly worried about colour variations since we will be using the default channel emblem and cover art
  somewhere in there." And: "to wrap up, I want to be able to choose from 'random', a specific visual, and
  'default', in single and multi file batches."
- After watching Velvet Eclipse rendered in full in every visual (2026-12-08, evening), word for word:
  - "default: Kick ring for this one needs to be softer and slower similar to the clouds one I think, and less
    intense normal kick brightness changes on average maybe 25% less or similar to the cloud one."
  - "gridrun: sun orb is too big behind the cover art badge, size it lower but still bigger than the art badge so it
    looks like it still has a border around it."
  - "Overall: Camera shake/zoom for normal kicks is still a little much, reduce 35%. Brightness for normal kicks:
    apply same 25% reduction as we did to 'default' to rest of them. Detection for normal kicks seem to be off in
    places, please check."
  - "aurora: Lights need to be slower since aurora is slow (maybe slow it down 50%?). Needs more lighting detail and
    remove hard edges in the middle, way more detail in the landscape and landscape objects. And very slightly more
    transparent cover art, maybe 15% more."
  - "spiky blob: Reflections do not look accurate, reflections and surface and spikes need significantly more detail
    (not looking for more spikes). Spikes are too muted in quiet parts. Art should look more transparent on the
    surface since it's supposed to be a part of it. Spikes should also come up where the cover art is, just more
    muted so distortion is there but not super excessive."
  - "skyline: change reflected portion to 1/4 instead of 1/5 of screen. Also missing circle waveform spikes in
    reflection. Apply same kick ring tweaks as cloud."
  - "ridgeline: replace with circle_spikes as a standalone, looks like a great 'default_v2'. The new circle_spikes
    scene should just be a copy of the 'default' scene with circle_none replaced with circle_spikes, that's it.
    Ridgeline can be kept as a 'legacy'."
  - "Eclipse: Kick ring for this one needs to be softer and slower similar to the clouds one."
  - "mandala: kick ring should be more flower focused effects instead of light streaks and the ring."
  - "ocean: missing circle_spikes (reflection of waveform spikes in water). Ring should also travel over the water
    towards camera like a shockwave blast."
  - "Also create a very very nice high quality visualization similar to the signature NoCopyrightSounds's signature
    one they have on their YouTube channel. Candidate for a default_v3."
  - "We need a UI for this, build a plan to make this have a nice UI with options (like turning off drop
    detection). Rust. Will be handled by an Opus agent that I will start manually." (`docs/UI_PLAN.md`)
  - How they review now: "no just do full renders from now on" and "no more sends": complete videos, put in
    `D:\Shared` when they ask; no clips, no reels, nothing sent. And "stop all generation" before
    this list: render nothing until they say so.
- Eclipse: "the eclipse light visuals need to be higher quality and tuned to have a lower height when quiet, maybe
  reduce 1/2. Overall should be normalized around the actual volume or average volume, it just doesn't look right
  when listening and watching the visual."
- Skyline: "shift it down, we don't need to see so much of the reflection, maybe like only 1/5
  of it."
- Ocean: "can the waves have a more natural water look? Like the shader or texture; the
  waveform data itself looks fine I think. Maybe higher resolution too."
- "These are minor tweaks, I just have a hard time verbalizing what I want, but I know when I
  see it." So: show a clip early, and read a repeated note as "the cause is still there", not
  as "more of the same fix".

## 2. Principles

What the good scenes share, and the bad ones lack: a concrete place or object, and a part of it
you can point at and say "that is the music".

1. **The waveform is geometry.** In every scene the spectrum or waveform drives the length,
   height or position of something in the world. Brightness alone does not count.
2. **A place or an object, never wallpaper.** No abstract fluid, fractal or particle fields.
3. **The cover belongs to the world, in one of three ways.** One treatment in every video was
   "a little much" (round 3), so each world takes the one that is true for it:
   - **It is the world's round body** (disc, and a ring only where the body itself radiates):
     the face of the eclipse, Saturn's planet, the flower's heart, the synthwave sun (gridrun),
     and the sun in clouds, skyline and ridgeline. At least 88 % of
     the cover stays visible. Never two round bodies touching.
   - **A plain moon**, disc without a spectrum ring, where the world is the spectrum: ocean.
   - **Part of the picture, no disc at all**, where a disc would be a sticker: the night sky
     over the city (cubes), the sky behind the aurora, the backdrop behind the bokeh bubbles, the
     star seen through an opening in the nebula's gas, the surface of the world in orbit, the
     front of the spiky ball (painted on the liquid, in the old sticker's place).
     Readable (the owner wants to be able to read the album art), and never fighting the world
     in front of it.
4. **Scenes grow with the song.** Three states, all eased, none sudden:
   - quiet (`u_energy` low): simple. Few elements, slow, lots of dark.
   - groove: the full scene.
   - drop (`u_drop`, `u_impact`): one more layer, a bigger scale or a camera move.
   `u_build` is the breath before the drop: things pull in, dim, close.
5. **Three planes.** A dark foreground shape, the hero, a far background, with haze between.
6. **Light is precious.** About 70 % of the frame is dark or mid. HDR values above 1 are for
   small hot cores; bloom makes the glow. Colours come only from the palette (`pal`, `palc`,
   `C_*`), because the palette is taken from the album cover.
7. **Finish.** No faceting, banding, stepping or shimmering lines. Thin lines are at least
   1.5 px wide and anti-aliased against `px = 2.0 / u_res.y`. A raymarch that shows its steps is
   a bug.
8. **Light goes with the music.** Flashes on the beat have no limit (the user, 2026-12-26). `qa` counts them, and a look that
   goes over 3 a second is named as one that does.

## 3. The disc system (engine contract)

Terms: the **disc** is the album cover. A **ring** is a spectrum style drawn around the disc by
the ring layer (`shaders/scenes/circle_*.glsl`). The **world** is the main scene.

### Scene meta

```json
"disc": [0.0, 0.20, 0.27],
"rings": ["wave", "spikes"],
"ring_fx": {"shade": 0.0, "rays": 0.6, "dust": 0.0, "shock": 0.5, "rim": 1.0, "reach": 1.0, "pulse": 1.0}
```

- `disc`: centre x, y and resting radius, in `p` units (y up, frame height = 2). Default
  `[0, 0, 0.36]`.
- `rings`: the ring styles this world accepts, without the `circle_` prefix. `"none"` is a style:
  disc and rim only. Default: bars, wave, dots, scope, spikes.
- `ring_fx`: how much of the ring layer's shared effects this world wants, each 0..1+:
  - `shade`: the dark halo behind the ring (default 0.6).
  - `rays`: light spilling from behind the disc (1).
  - `dust`: motes flying outward (1).
  - `shock`: the drum hits' rings (1). See section 4c.
  - `rim`: the lit line on the disc's edge (1).
  - `reach`: ring length multiplier (1).
  - `pulse`: how much the disc swells with bass and kick (1).

### Uniforms and helpers (`shaders/lib/common.glsl`)

```glsl
uniform vec3  u_disc;    // xy: disc centre in p units. z: its radius this frame (swells with bass and kick)
uniform float u_disc0;   // its resting radius
uniform vec4  u_fx;      // ring layer only: shade, rays, dust, shock
uniform vec3  u_fx2;     // ring layer only: rim, reach, (spare)

float disc_sd(vec2 p);   // signed distance to the disc edge, negative inside
vec3  disc_art(vec2 p);  // the cover as it sits in the disc, linear rgb, for reflections. The caller masks to the disc.
```

- `gl.disc_radius` sets `u_disc.z` for both the shader and the cover. In calm passages the
  bass and camera kick contribute up to 4.5% and 3.5% of the resting radius. In loud passages
  `stviz/badge.py` gives the smoothed bass up to 2.5% and each kick up to 5.5%, before the
  scene's pulse and the song's gain. The pulse settles before the next kick, even in a roll.
  A short attack under held bass can move the badge if its 90–250 Hz waveform matches two
  known kicks in this song. These matches have no effect on drops, camera motion or lighting.
- `u_art` holds the cover's centre square again (`Engine.set_art`), so a world can reflect it.
- All ring styles draw around `u_disc`, and every radial size is proportional to the radius:
  what was `0.24` long at radius `0.36` is `0.24 * R / 0.36 * reach` long now.

### The scene's alpha is "disc visibility"

A world returns `vec4(rgb, vis)`. `vis = 1` (what every scene returns today): disc and ring show.
`vis = 0`: this pixel of the world is in front of them. Values between blend. The engine applies
it to the ring layer (bloom pass and composite) and to the cover. This is how a ridge, a tower, a
cloud or Saturn's ring passes in front of the disc, and how a world lays a glass highlight over
the cover.

- All current scenes must be checked to return alpha 1.
- With sub-sample averaging the alpha is already anti-aliased.

### Worlds that carry the cover themselves

Meta `"cover": "world"` with `"rings": ["none"]`. Such a world returns alpha 0 everywhere, so the
engine's disc, ring and sprite never show, and paints the cover into its own picture from `u_art`:

```glsl
vec3  art_soft(vec2 q, float lod);  // the cover at a chosen softness. q 0..1, origin bottom-left. lod is counted for a
                                    // 1024 px cover: 0 sharp, up to 1.5 readable, 4 and more colours only
float art_gain(float target);       // gain that brings the cover's average brightness to target: every video's ghost is as bright
vec3  art_cap(vec3 c, float cap);   // soft ceiling, colour kept: a white subject must not outshine the world
float art_mean();                   // the cover's average brightness; `pale = smoothstep(0.14, 0.34, art_mean())`
```

The covers are small (560 or 1024 px, taken from the song file's video frame) and these worlds show
them at up to three and a half times that. `cover.enlarge` brings every cover to 2560 px for
`Engine.set_art`: Lanczos in steps of at most 2x, and after each step an unsharp mask about one
source pixel wide, only on real edges (sharpening flat areas brings up the video codec's blocks)
and held between the darkest and brightest value nearby, so edges get firm without halos. It
invents nothing; original cover files at full size would do more than any of this.

Rules learned on the 38 covers:

- No shape. The picture fades out with a wide feather whose edge is bent by noise, or it fills the
  frame's height. A soft round mask is still a circle the moment a cover has a bright background.
- Pale covers (average above about 0.2) are kept softer and fainter (`pale`), and in a night sky
  their paper-white parts are dropped and only their colour stays.
- A cover made of flat fields cannot be a ghost at all: it shows as slabs. "Before We Fall" is
  pinned to ocean for that reason (`config.toml [look.pin]`).
- A reflection of the cover (a lake) is blurred until lettering cannot be read: mirrored
  writing looks like a mistake.
- Where the picture goes, the world's own light source goes too: re-light the scene from the
  cover (horizon haze, tint of gas or lights), or it looks pasted in.

`tests/acceptance.py` checks both kinds: a disc world keeps 88 % of the cover visible, a
"cover": "world" scene returns alpha 0 everywhere, takes no ring, and reddens when given a red cover.

### Cover

- `cover.sprite(img, diameter_px)`: the cover's centre square as a round, premultiplied RGBA
  sprite with a one-pixel soft edge and the darker rim "under glass" the old disc had.
- `composite.glsl` places the sprite at `u_disc` (it follows the pulse and the kick zoom), times
  the scene's visibility, after the grade. A little of the frame's bloom is laid over it
  (`HOUSE["cover_haze"] = 0.3`, screen blend) so a hot ring glows onto the cover instead of
  stopping dead at its edge.
- The disc is always on. `[look] circle = false` now means "no ring styles": every song gets
  `circle_none`.

### Picking

- The ring style comes from the world's `rings` list: nearest in energy to the song, the last two
  used stepping aside, as now.
- Title words no longer steer the pick by default. `[look] title_pairing = false`; when the owner
  turns it on (or passes `--pair-titles`), a song whose title has a scene's `affinity` word at a
  word start gets that scene, if it is free under the recency rule.
- `[look.pin]` in `config.toml` pins a song to a scene: `"Aurora Pulse" = "cubes"`. The pins that
  the plan scripts hard-code move there.
- `affinity` lists shrink to the obvious words only: the scene's subject and its plain synonyms.

### Look-dev tool (`python -m stviz.preview`)

Every command renders what a video will show: world + ring + cover, colours from the song's
cover.

- Common options: `--song <title>`, `--ring <style|none|auto>` (auto: the world's first ring),
  `--palette cover|<name>` (default cover), `--no-disc`, `--res`, `--out` (`.jpg` writes JPEG).
- `still <scene> --at calm|groove|drop|<seconds>`.
- `strip <scene> --at <t> --step <s> --n <N>`: consecutive moments, for motion.
- `review <scene> [--song S] [--others "A,B,C"]`: one 1920x720 JPEG in `previews/review/<scene>.jpg`,
  3 x 2 tiles: calm, groove, drop on song S; the drop on three other songs with different
  covers. This is what the art director reviews.
- `covers <scene>`: the scene's drop on 8 songs with different cover colours.
- `qa --scenes a,b [--song S] [--where 3]`: whole-song measurements, with ring and cover.
- Song analysis is cached on disk, so a second still of the same song starts at once.

## 4. Rules for whoever writes a scene

The owner's rule: the art director writes and tunes every scene. Implementation agents write
engine, picker and tool code and run renders; they do not change how a scene looks.

- Helpers a scene needs go in its own file.
- Never write in `%USERPROFILE%\Videos\StaticTrapeze Youtube` and never read the other agent's
  `music_pipeline.py` or `VISUALIZATION_ENGINE_PLAN.md` there.
- Iterate on small JPEGs (`--res 960x540 --out previews/wip/<scene>_<n>.jpg`), look at them, and
  be your own harshest critic: would this stop someone scrolling? Check calm, groove and drop,
  and at least three covers with different colours (one pale, one dark, one loud).
- Other agents are rendering on the same GPU. Keep iteration renders small; run `qa` once a scene
  looks right, not after every edit.
- Disc placement numbers in section 5 are starting points. Move them up to 0.06 if the
  composition asks for it, and report what you chose.
- Done means:
  1. `previews/review/<scene>.jpg` shows a scene you would sign.
  2. `qa` on "Break The Sky" and on one calm song ("Sea of Glass"): `flash` and `over%` told, not limited,
     `dark%` 0, `fog%` under 2, `jump` under 15, `drop/x` above 1.2.
  3. Frame cost within the budget in `docs/SCENES.md`.
  4. The meta has `mood` (energy, brightness; see the table in section 6), `disc`, `rings`,
     `ring_fx`, and an `affinity` list of obvious words only.
- Report per scene, in a few lines: what it shows now, the numbers, what is still weak.

## 4b. The song's clock

Every world shows how far the song is (0 to 100 %) with one small thing of its own that makes
exactly one journey per song. `progress()` in `common.glsl` is `u_time / u_dur`. There is no
shared marker, on purpose: the first set all used one four-point sparkle and the owner asked for
markers that are "very high quality, subtle and beautiful" and "not all the same style". Each is
drawn in its world's own material.

| world | its clock | how it is drawn |
|---|---|---|
| eclipse | the diamond-ring bead goes once round the limb, clockwise from the top | the scene's own bead of raw sunlight |
| saturn | a fourth moon just outside the rings, from the far left along the near side and back behind | a shaded ball in the planet's sunlight; a hairline behind it that fades with distance |
| orbit | a satellite crosses the sky, left to right, high over the limb | a point of light that glints now and then as its panels turn; a hairline behind it |
| mandala | a firefly circles the flower, clockwise from the top | a soft light that glows and dims, wanders a little, trails a short arc |
| blob | a droplet of the same black liquid circles the ball once, over its top on the far side | a mirror ball lit by the scene's own softboxes (`env`); real geometry, in sight all the way round |
| gridrun | the sun itself: it starts whole and the slits climb it from the horizon to its crown | the scene's own slits (`top` in `sun()`); at the one being cut now a thread of light that shines out a little past both sides of the sun |
| skyline | a bead slides along the waterline, left to right | a flat bead of light on the line, a short streak on the water, the line behind it warm |
| ridgeline | a pearl rides the live front line, left to right, up and down with the music | a round soft light in a thin dark ring; the line behind it hot, the line before it dim |
| clouds | an aircraft crosses the top of the sky, left to right | a contrail: two lines from two engines that become one, widening and fading with age |
| ocean | a ship crosses the horizon, left to right | a tiny dark hull, wheelhouse and mast, one warm masthead light, its streak on the water |
| aurora | a crescent moon crosses the sky, rising from the mountains and setting behind them | a thin crescent behind the curtains; the lake mirrors it |
| cubes | an aircraft crosses low over the city, left to right | a steady light and a strobe that flashes every second and a bit |
| nebula | a comet crosses the top of the frame, left to right | a head with its coma, a straight gas tail and a curved dust tail |
| bokeh | one real soap bubble drifts across among the lights, left to right | in focus: a thin wall with colours running round it and a window reflected in it |
| periapsis | a small craft flies across the valley, left to right | a dark hull with its lights |
| phoenix | a fuse burns along the longest tail feather, from its end to the heart | an ember, the feather behind it lit |
| volcano | a small moon goes over the mountain, from one side to the other | in the scene's own light; the smoke parts before it (`clearing`), so an eruption never hides it |
| phoenix_rising | the moon crosses the sky, left to right, and as much of it is lit as has been of the song: a thin crescent at the start, full at the end | a shaded ball with seas, its dark side in earthshine; over the bird's wings, behind the clouds |
| cathedral | a paper lantern drifts over the still water, left to right; and the sun crosses the sky, so the window's light goes over the floor the other way | six ribs under thin paper, lit from inside, and its reflection |
| leviathan | the whale's calf comes from behind her tail to beside her eye | a small whale of the same light; it dives with her for the last seconds before a drop and leaps out with her |
| revolution | the eclipse goes on to its ring of fire: the sun comes out along the cover's edge, from the top and with the clock, and the ring closes on the last note | beads of sunlight ahead, the line behind them cooling |
| inscribed | the writing on the cloth: 70 letters, each begun on a beat, the last one dry as the song ends | painted in light, which cools through red to the paint's own dark colour; the eye goes along with the brush |
| shieldwall | a messenger's torch comes from the left, and is at the small fire at home, on the right, as the song ends | a flame on the horizon with a thread of light behind it; where there is no horizon, in a gorge or among trees, a runner carries it and there is no thread |
| first_light | the planet's small moon goes along the gap in the rings, left to right | a lit ball with craters; behind it the gap's edges glow in waves, as high as the song was loud there |
| the badge's looks (emblem, default_v2, glasswing, cymatics, magnetar, voltage, eclipse_ii, astrolux and the like) | a bead, a jewel or a light goes round the badge, clockwise from the top | in the look's own material |

Rules: it belongs to the world (never a bar, a number or a HUD line), it is small (a few pixels
of core at 1440p) and never the brightest thing in the frame, it is there at 0 % and at 100 %, and
nothing hides it for more than a moment. A new scene must bring one of its own.

`engine/tests/every_scene.rs` holds every look to it: drawn with a clock that is a little ahead, its picture has to be another
one, at eight moments of a song all but once.

## 4d. The owner's logo

A name or a logo of the owner's in glass (`[logo]` in the settings, `engine/src/logo.rs`). The owner, 2026-12-22: it appears "at the
beginning of each video then fade out for the video music to start. The only time I would want it to stay is if I do have a circle /
sphere in the middle ... Like an 'eye' or planet". So it is never in a corner and never over a look's own subject. It opens the
video alone in the dark, before the music; it stays inside the disc, or the look's own round thing (`"eye"`, `docs/SCENES.md` 1b);
and it closes the video. The song's title stands under it only while the title card is on: "no lyrics or even song titles need to be
shown" (2026-12-23), so theirs is on Never. It takes each look's colours, and an arm that it may have swings to the beat.

## 4c. How hard a hit may hit, and how smooth

Two numbers set the scale of everything a drum hit does, and one list says where the hits are.

**`u_big` (0..1): how big the moment is.** The camera punch, the bloom pump, the lens fringe and
the disc's pulse (engine) are multiplied by it, and so is every flare a scene draws on a kick.
- `gl.hit_gain(energy, drop)`: 0.04 in a quiet passage, about 0.26 in a loud groove, 1 inside a
  drop. `gl.song_gain(mood)`: the whole song's size, 0.35 for the calmest song in the catalogue to
  1 for the most intense. `u_big` is their product.
- Measured on five songs (99th percentile of the kick zoom, percent of the frame): quiet parts
  went from 0.6-0.9 to 0.1-0.3; drops of intense songs from 1.1-1.4 to 1.75-1.85.

**`u_soft` (0..1): how smooth the song is** (`gl.song_soft(mood)`: 1 for songs under 0.12 on the
catalogue's energy scale, 0 from 0.55 up). "Visuals should match mood/energy": a calm song's light
swells where an intense song's snaps.
- Its hits are drawn soft: the kick impulse swells over a tenth of a second and takes twice as
  long to go, and a hit's ring is a broad slow swell of glow instead of a crisp band.
- `spec()` and `specAt()` read the spectrum a little averaged (up to a tenth of a second and six
  bands), so bars, petals and echoes glide.
- A hit without punch (a bass note that swells, no drum) is soft in any song.

**The drum hits** (`analyze._drums` -> `Features.hits`; `gl.hit_table`, `gl.hits_at`; the shaders
get `u_kick` and `u_hits[8]`).
- A hit is a peak of the low band's onset curve (kick) or of the broadband one (snare, clap).
  The low band alone under-rates half the hard hits of a drop: a snare has little down there,
  and a kick over a held bass note rises less than the same kick in a gap. Nova Horizon's drop
  has a clap every 0.83 s, all equally loud to the ear; in the low band they measured 0.9, 0.9,
  0.7, 0.7, 0.6, 0.6, and with a ring that followed that number the later ones went missing:
  "not all kicks are weighted equal, it seems to have a bias towards one kick right at the drop".
- `strength` is the hit against the song's own hard hits (the 90th percentile is 1, with a
  floor, so a song with no drum of a kind does not have its hi-hats promoted). Every hit of 0.9
  and over counts as a full kick (`amp` 1), every hit over 0.95 has a full ring; an ordinary
  beat (0.6 to 0.7) is half a kick and has a ghost of a ring. Equal hits get equal answers.
- `u_kick` is built by the engine from the hits (`Engine.scalars`), not taken from the analysis:
  it jumps to the hit's `amp` and decays in 0.18 s (soft hits: see above). The analysis' own
  `kick` (low band only) is kept for the mood measure and the look picker.
- **One big ring per drop, and nothing else is a ring.** The kick a drop starts on throws one
  soft, bright ring (`hit_rings(x)` in `common.glsl`: a band of light, never a drawn line, 1.8
  times the usual reach, as bright as the song is big). The owner got there in four steps:
  rings on every kick were "too much" outside drops; faint ones were still "distracting";
  bright ones on every hard hit of a drop were too many; "we should only have one big kick ring
  per drop".
- **Every other hit is brightness**: `u_kick` (built from all the hits) breathes a soft glow
  round the disc that stays where it is (`circle_finish`), pumps the bloom, and drives each
  world's own flares. "The normal and softer kicks can manifest as just background brightness
  changes ... so kick rings aren't distracting."
- **Where a drop starts** (`analyze._drops_from`; its docstring has the rules). Rebuilt on the owner's verdicts
  on every drop of every song (the second all-songs check: 75 main drops and 13 soft ones), each looked at frame
  by frame. What they taught:
  - **Every song is at one fixed, whole tempo (102 to 150 BPM), and every confirmed drop sits on a beat of it, to a
    frame**; drops of one song are whole beats apart, mostly whole bars. So the analysis finds the beat grid
    (`_beat_grid`: the period from how the hits line up, the phase from which eighth holds the hard hits) and a
    drop can only start on a beat. That alone tells the drop from the pick-up notes of the fill before it.
  - **The drop is the first hard hit on the beat where the sub-bass (30-70 Hz) comes in** and stays: the kicks of
    the fill have none yet ("it picked the low sound before the big drop"), a kick a beat later is "too late". When
    the sub-bass was there before (Low Orbit's rumble), the loudness has to step up 3 dB instead.
  - The hit need not be a kick: Velvet Eclipse's drop is a crash on the beat with the bass swelling in 0.13 s later
    (the ring on that bass "feels off"). And a kick a sixteenth before the beat with the bass already coming in is
    where the gesture starts (Above the Clouds: "0:51.1 is perfect", 0.09 s before the beat).
  - Before it comes a breath (near silence, or the bass cut out), and the seconds after it are loud and have bass.
  - The energy curve's section edge (`_find_drops`) is only where to look (4 s either side): it is early when the
    build-up is loud and late when the drop starts quietly. A later, bigger arrival within 20 s takes over (the
    real drop after a pre-drop or a loud build-up); a breakdown ends a drop (also: the sub-bass gone for 4 s);
    arrivals the energy curve has no section for are found on their own (Valkyrie Ascent's two).
  - **Main or soft** (from the owner's list of 78 main and 11 soft drops). The song's first drop is main. A later
    one is main when it is BRIGHT (its highs, 5-16 kHz, within 2.7 dB of the song's bright level: the darkest of
    their 40 later main drops is at -2.2, and every section with drums and bass that is darker than -3 they call
    a soft drop) AND it is a new arrival: at least 8 s of other music came before it, or it follows its own
    pre-drop, or it is 2.5 dB louder than the drop before it (Aetheric Horizon 1:23: back after 4 s, twice as
    big; a step up that much louder likewise, Unbroken 1:42). The same drop back after a short break is soft. A
    short section that runs into a bigger one is its pre-drop (soft, if the sub-bass arrives with it) or its
    build-up (nothing).
  - Scored against the list with nothing pinned (`python tools\drop_score.py`): 75 of the 78 main drops found,
    74 with their ring, two rings where the list has no main drop, both in Weightless (the version before the
    rebuild: 37, with eight songs pinned). What it cannot get is a matter of the tune, not of the levels (Weightless' first drop has no bass at
    all; Nova Horizon's second build-up measures like Gold to Silver's drop; Beyond Gravity's second chorus is
    not louder than what leads to it).
  - `impact`, `build` and the drop mask all hang on the drop's frame; `Features.rings` lists the main drops.
- **The owner's list is kept, as the answer key** (`config.toml [drops]`, all 38 songs, confirmed by ear on the
  third check): the detector is scored against it, and a song that is in it is rendered from it, so what they
  approved is what they get. A new song has no list and gets the detector alone; the check and its sheet are how
  a wrong drop of it is put right. A number is a main drop, `"113.0 soft"` a soft one; a time is put on the hit within 0.07 s
  of it, else used as it is (two drops start on a beat with no hit of its own).
- **The check** (`python tools\drop_reel.py`): a clip round every drop, with the song's time as a big running
  clock in tenths (it turns yellow on the drop's own frame) and `MAIN drop: ring` or `soft drop: flash, no ring`
  in the title line. It also writes `previews/review/drop_check.md`, one line per clip for the owner to fill in
  (a time read off the clock, `ring`, `no ring`, `not a drop`, and a `missing:` line per song). The clock
  truncates like a player's: a reading of 1:05.9 means 65.90 to 66.00 s.
- **The check video lied about eight songs once.** Eight songs are 44.1 kHz and thirty are 48 kHz. The reel joined
  its pieces with ffmpeg's concat demuxer, which decodes every piece with the first piece's settings: a 44.1 kHz
  piece after a 48 kHz one played 9 % fast, so its drop sounded 0.3 to 0.8 s early (Low Orbit's "too late" came from
  that). It now joins with the concat filter (each piece decoded on its own) and was measured: every piece within
  0.04 s of the song. The videos themselves (one song each) were never affected.
- Two earlier versions, and why they failed. A ring driven by the one kick impulse: a second
  hit within a third of a second restarted it, so the first ring vanished, and its brightness
  followed the low band. Rings read from the spectrum's rising edges: several rings for one hit
  (the kick's band and the snare's each have an edge, and a hit's tail has more), and a kick
  over a loud bass has almost no edge left.
- Everything that answers a hit with something that travels uses `hit_rings`: the ring layer
  (times the world's `shock`), the flower's petals, the limb of the world in orbit, the ridge
  lines, the skyline's water, Saturn's rings. `shock` is low where the round ring is not the
  main thing (ocean 0.3) and 0 where it does not belong to the object (Saturn).
- A world whose alpha fades the cover must keep alpha 1 outside the disc, or it hides the ring
  layer with it (eclipse did, for an hour).
- Rule for scene authors: what follows a band's level (bars, petals, swell, light echoes) is the
  equalizer and is not scaled. What answers a hit is scaled: a travelling ring or pulse by
  `hit_rings`, a flare or a pump by `u_kick * u_big` (or `0.25 + 0.75 * u_big` if the scene
  needs a little of it always).

## 5. The scenes

> Round 4 (section 7) changed default_v2, default_v3, eclipse, skyline, ocean, mandala, aurora, blob, gridrun and
> ridgeline. Where this section and section 7 differ, section 7 is right.

Fourteen worlds (round 3 retired vinyl, stage, ferris and abyss). "Keep" means the owner rated
it good: change only what is listed.

### 5.1 Heroes: the cover is the heart of the object

**eclipse** (keep; integrate). The cover is the face of the moon.
- `disc [0, 0.02, 0.32]`, rings `none`, fx: all 0 except `shock 0.6`, `rim 0` (the scene draws
  its own limb).
- The moon is 1.105 times the disc, and the cover fades out softly over the last 8 % of its own
  radius: a ring of the moon's black stands between the artwork and the corona, so the corona
  and the bead have black to burn against. Corona, prominences and bead sit on the moon's edge.
  The diamond-ring bead is the song's clock (section 4b).
- **The corona is as big as the music is loud** (`u_loud`: how loud it sounds against the song's own average, 1 at
  the average, 0.5 six dB under it). A quiet passage has about half the corona of an average one; a loud one a
  third more; the drop adds a little and its hard rays. Its brightness follows too. (It followed the per-band
  normalised spectrum, so it stood nearly full size in quiet passages: "it just doesn't look right when listening
  and watching", "a lower height when quiet, maybe reduce 1/2, normalized around the actual volume or average
  volume".) The spectrum only shapes it round the limb, bass on top.
- Drawn as a real corona looks ("needs to be higher quality"): a bright inner ring that falls off steeply, broad
  plumes that evolve slowly, and in them many fine straight filaments at three scales, each with a length of its
  own, swirling a little as they rise. Before: two layers of soft noise smeared outward, a blurred starburst.

**mandala** (round 3 rework: a real flower). The cover is the flower's heart; the petals are the
equalizer.
- `disc [0, 0, 0.22]`, rings `none`, fx: `dust 0.5`, `shock 0.3`, `rim 0.6`, the rest 0.
- Filled, overlapping petals in three whorls, all growing from under the heart's edge: many small
  ones (the highs), a middle set (the mids), a few broad ones outside (the bass). Counts by
  species (`u_seed`): 21/13/8, 18/12/6, 24/16/8 or 15/10/5; slender or full; curling left or right.
- **One petal, one band** (the whorl's slice of the spectrum laid from the top of the flower to
  the bottom, the same on both sides). The petal's length is `L * open * (0.52 + 0.90 * level)`,
  so the flower's outline is the spectrum, and it brightens with the band. Small petals follow
  fast; the big outer ones follow the last sixth of a second, so they swell and do not twitch.
- Petal look: lit from behind. A deep body, light gathering toward the edge, a hot claw where the
  heart shines through, faint veins and a midrib, a thin lit edge, and a soft shadow on whatever
  lies under it. Each petal overlaps the next one round, like the blades of an iris.
- Bloom state `B` from `u_energy`, `u_build`, `u_drop`:
  - Quiet: a small daisy, only the inner whorl, about three quarters open.
  - Groove: the middle whorl slides out from under it and turns into place.
  - Drop: the outer whorl opens; full bloom, rays from behind the heart on the impact.
- A kick sends a band of light from the heart to the tips. Fine stamens around the heart show
  the spectrum once more.
- What was wrong before (round 2): glowing line-work with interlocking circles, bezels and
  beads read as an ornament, not a flower, and its outline barely moved with the music.
- The petal's distance function must be continuous past the tip (blend to the distance from the
  tip point), or every shadow and glow draws a straight line across each tip.

**blob** (round 3: the cover is painted on the front of the liquid). A ferrofluid orb.
- `"cover": "world"`. The cover fills a round patch on the front of the ball, the size and place
  of the old sticker (`CAP = 0.385` of the ball's radius across the view axis), and it is the
  liquid's own surface there: curved with the ball, wet and glossy, no window, no bezel, no
  frame, melting into the black liquid over the last 10 % of its radius. Everywhere else the
  ball is the black mirror liquid with its spikes.
  - Round 2 showed the cover behind a round glass on the front: "a sticker on the blob."
  - A first round-3 version wrapped the cover over the whole ball and its spikes. It looked
    good in stills and was still wrong: "surface artwork should be confined to the sticker
    area." The picture has to stay a readable picture; the ball round it has to stay liquid.
  - The picture is laid on by direction from the ball's centre and does not turn with the
    fluid. Lit like wet paint: the picture in soft light from the upper left, the room's
    softboxes mirrored in the gloss over it, most at grazing angles.
- Geometry: a sphere of radius about 0.52 on screen with 220 spikes on a spherical Fibonacci
  lattice (inverse mapping finds the nearest few in constant time). Each spike is a smooth cone
  with concave flanks, summed so the valleys are liquid.
- The liquid is calm where the picture is: no spike stands in the patch (`open`), and the
  wobble and kick ripples are a quarter strength there (`calm`), so the picture does not swim.
- Audio: spike height follows the band of its place on the ball (mirrored left and right, bass
  on top, the band pattern does not turn with the fluid).
  - Quiet: a smooth glossy ball with the picture on its front.
  - Groove: spikes at half height round the picture.
  - Drop: full spikes, and droplets of plain black liquid fling outward.
- Kick ripples, the kick's surge and the studio lights' flash are scaled by `u_big`.
- The song's clock is one droplet of plain black liquid (a mirror) that circles the ball once:
  real geometry in the march, so the ball hides it when it passes behind.
- No visible facets or step artefacts at 1440p.

**vinyl** (retired in round 3: "those are bad"). File kept as `_vinyl.glsl`.

### 5.2 Kept landscapes: the cover is their sun or moon

**cubes** (keep; no road; round 3: the cover is the sky). An equalizer city at night.
- `"cover": "world"`. The cover hangs in the sky as light: the picture itself in the middle
  (side 1.10 centred at y = 0.58, `art_soft` 2.2, capped at 0.30), and the same picture pulled
  out to the frame's sides and blurred to its colours, so nothing has an edge. It breathes with
  the loudness, lifts on the drop and goes down into the horizon haze. Stars dim where it is bright.
- **No road**: city blocks run unbroken across the frame.
- Horizon at y = +0.12 and fixed there: the camera flies forward and comes down on drops, but
  does not pitch, so the sky stays put.
- A glow along the horizon and a path of light over the roofs under the middle of the cover.

**gridrun** (keep; integrate). The cover is the face of the synthwave sun.
- `disc [0, 0.17, 0.27]`, rings `none`, `dots`, `bars`, fx: `shock 0.5`, the rest 0.
- The big striped sun stays, about 1.8 R, concentric with the disc, its slits scrolling. Its
  brightness right behind a ring is toned down so the ring reads.
- Mountains may cover the striped sun, not the cover.

**ridgeline** (keep; recompose). The cover is the moon above the mountain.
- `disc [0, 0.40, 0.27]`, rings `scope`, `wave`, `spikes`, fx: `shade 0.2`, `rays 0.5`,
  `dust 0.3`, `shock 0.6`.
- Lower the horizon to about y = 0 and the mountain with it. The summit's ridge lines, with
  their black fill, may rise a little into the disc's lower edge (visibility).
- The scene's own small moon goes; the disc replaces it and back-lights the ridges.

**skyline** (keep; recompose). The sun rises between two halves of the city.
- `disc [0, -0.49, 0.31]`, rings `dots`, `none` (round 3: the spikes and wave rings were a
  second, blobby equalizer inside the equalizer), fx: `rays 0.5`, `shock 0.5`, the rest 0.
- Mirror the spectrum outward from the centre (bass next to the sun, treble at the frame edges)
  and open a gap of half-width R + 0.16 for the disc, just above the waterline.
- The waterline is at y = -0.82: the floor is a strip along the bottom of the frame and only the
  top fifth of the reflection shows, the brightest part ("shift it down, we don't need to see
  so much of the reflection, maybe like only 1/5 of it"). The freed height went to the skyline:
  the bars are a third taller (0.82 of the frame's half height, 1.14 in a drop) and the disc is
  0.31. The title card (intro only) lies over the bars' feet on the left; its scrim carries it.
- The water reflects the bars and the disc: a dim, rippled `disc_art`.

**nebula** (round 3: the cover shines through an opening in the gas; the music is light echoes).
- `"cover": "world"`. The cover stands at infinity straight down the clear corridor (where +z
  lands on screen for this camera, upright whatever the roll), side 1.72, and the gas is thinned
  to a tenth in front of its round middle: an opening whose edge wanders like the edge of a cloud
  (noise on the radius) and stays inside the cover's square. `art_soft` 1.1, capped at 0.62:
  bright and readable. The first round-3 version had it as a faint ghost veiled by gas, and the
  owner could not see the artwork.
- **Light echoes.** The cover is the star of this nebula and what it plays travels outward
  through the gas, the way a flash from a real star is seen crossing the clouds round it:
  distance from the cover is time (3.6 units across the 4.27 s of history), direction is pitch
  (bass to the left and right, where the cloud walls are, the highs up and down, the same in all
  four quarters). Gas emission is `0.22 + 2.3 * level + 7 * front`, where `front` is the rising
  edge of the band (a thin bright arc) and is scaled by `u_big`. Deeper gas is a little later
  still, so a ring has thickness and is not painted on. This replaced "every patch listens to a
  band, history along the depth", which was too faint to read as music.
- The rim of the opening burns with what sounds now: thin, in wisps, and only as bright as its
  band. A steady bright ring there reads as an eye.
- So that it does not repeat itself for three minutes ("looks good but seems repetitive, needs
  more visual spectacle"): the whole nebula turns slowly (the cover stays upright); many fine
  shafts of the cover's light fan out through the gas and turn with it; twelve young stars in the
  clouds flare with a cross of light, each on its own band; star dust streams out past the
  camera, faster and longer when the song is loud; a build draws the opening in and dims the gas;
  the drop throws a shockwave out through the clouds; the echo pattern turns, so bass and highs
  change places round the cover; the colours drift a little over the song.
- The gas takes its colours from the part of the cover it floats in front of.
- The march start is white noise per frame with the four sub-frames stratified (as in clouds):
  the old fixed screen pattern showed as a dot screen in the gas at 100 %.

### 5.3 Redesigns: the world itself carries the waveform

**aurora** (redesign: "soft pillars in the aurora"; round 3: no moon). Real aurora borealis whose
rays are the equalizer.
- `"cover": "world"`. The cover is in the night sky behind the curtains (side 1.20 centred at
  y = 0.36, `art_soft` 2.3, capped at 0.19, its edge bent by noise): plainest while the song is
  quiet and the curtains are low, nearly hidden when they blaze. The lake mirrors it at
  `art_soft` 4.4, so lettering never reads upside down. Before: a disc as the moon, with a ring,
  and a mirrored copy of the cover and its lettering in the lake.
- Horizon (far lake shore) at y = -0.30, mountains on it, pines in the bottom corners.
- The curtains are real sheets standing on meandering ground lines at four distances, so they
  fold, overlap and pack low over the horizon the way aurora does. **No horizontal bands that
  climb on kicks.**
- Along each sheet stand soft pillars, 26 across the frame, one per band, bass in the middle. A
  pillar shoots up as high as its band is loud and flashes when the band is struck (up at once,
  down over a quarter second). Widths and heights differ from pillar to pillar; some stretches
  of curtain are dim. An unbroken glow runs along the hem.
- Quiet: a faint low arc. Groove: curtains with pillars. Drop: an overhead sheet arrives and the
  pillars reach the top of the frame.
- The lake mirrors the curtains and the sky; kicks step slow rings across the water.

**ocean** (redesign: "on the sun or the sea"). The record rises out of the sea, and the sea
carries its sound.
- `disc [0, 0.20, 0.27]`, rings `none` (round 3: a plain moon; the sea is the spectrum, a ring
  around the moon was a second one), fx: `rays 0.6`, `shock 0.3`, the rest 0. A plain moon needs
  its glow: the sky carries a halo that starts at the moon's edge (two exponentials of the angle
  outside it), or the disc looks cut out.
- Rays level with the horizon and above it are traced against the sea as well, so a swell taller
  than the eye stands against the sky. They used to be sky by decree and every tall crest was
  sliced off flat along the horizon line.
- **The swell dissipates into the distance, and nothing touches the horizon.** It took three
  rounds to find the cause ("ocean still has the same clipping problem"). A crest as tall as
  the eye is high reaches the horizon line on screen however far away it is, so with an eye at
  1.55 and crests up to 1.9 the whole shape piled up against the line and was cut by it, and
  no fade further out could help. Now: the eye is at 1.85, above all but the tallest crests; now
  is the water at the bottom edge of the frame (7 units out) and the swell rolls away at 5.6
  units a second, shrinking steadily, gone by 27 units; the far third of the sea is calm.
- Sea mist: the far water takes the colour of the sky it meets (`1 - exp(-t^2 / 2100)`), so
  the horizon is a soft meeting, not a line ("can the horizon not be a horizontal line?").
- The swell is read a little averaged (`specSoft`, lod 2): water has no cliffs.
- **The water is water** ("can the waves have a more natural water look? ... maybe higher
  resolution too"). The traced shape is as it was; what changed is the surface:
  - Wind ripples in the normal (`ripple`): five sizes from 0.8 units down to 5 cm, each drifting
    its own way, longer across the wind than along it, each about the same slope (as on real
    water). Without them the sea was smooth folds with a satin sheen: liquid metal.
  - A size fades out where it is smaller than what a pixel covers on the water (`foot`), or it
    would sparkle as noise, and comes back as roughness: near, the moon is a scatter of small
    hard glints; far, a soft band.
  - The body is darker and deeper where you look down into it, and the moon's light comes
    through the thin tops of the waves between you and it.
  - A calm passage has smoother water (the ripples scale with `u_energy`).
- A ray that grazes the top of a crest dips under the water between two march samples and is
  out again at the next: missed, by a different margin per pixel, and crest outlines came out
  saw-toothed. The march looks for the lowest point wherever a ray comes close and leaves again
  (golden section), which costs nothing measurable.
- `shock 0.3`: the ring round the moon is not the main thing here, and all three ocean songs are
  calm, so their rings are slow broad swells of the moon's halo.
- Horizon at about y = -0.12. Everything below the horizon line hides the disc's halo (visibility).
- The glitter path under the disc is a spectrogram in perspective. Distance from the horizon is
  time (the horizon is now, the bottom of the frame about 3 s ago), sideways position is
  frequency (bass in the middle), and the brightness and length of the glints in each patch
  follow `specAt`. Every beat leaves the horizon as a bright band of glints and sweeps toward
  the viewer, widening.
- The swell follows it: each kick sends one visible crest from the horizon to the camera, with a
  highlight on its face. The glitter has a soft shoulder, so a smooth swell face is a sheet of
  moonlight with shape in it and not a flat white patch.
- The sea is traced with steps that are a fraction of the height above the water. Fixed steps
  jump over a steep crest and draw its outline in terraces.
- Just under the horizon the water mirrors the ring's shape, stretched and broken by ripples.
- Quiet: a calm sea, a narrow path. Drop: a wide path, taller swell, spray glints.

**clouds** (redesign: "in the clouds or the sun"; round 3: the music is in the blanket). Sunrise
above the clouds.
- `disc [0, 0.20, 0.27]`, rings `spikes`, `bars`, `wave`, fx: `shock 0.4`, the rest 0 (the scene
  makes its own rays).
- Cloud horizon at about y = -0.08, the camera gliding forward over the deck.
- **The music is the shape of the blanket of cloud below**: a wavy blanket. `swell(xz)` adds to
  the deck's height: six broad bands across (bass under the sun, blended, fanning out with
  distance so they span the frame at every depth), their history ahead of the camera, none under
  the lens, gone by 21 units. Because it is in `density()`, the light samples see it too: every
  swell is lit on its sunward side and throws a shadow.
- Slow and smooth ("the waveform clouds should be slower and smoother"): the 4.27 s of history
  lie over 17 units, so a swell rolls away at 4 units a second (at 6 it still hurried, at 10 the
  blanket twitched), and each band is read averaged over a third of a second and a tenth of the
  spectrum (`specSoft`, lod 4): the blanket heaves with the phrase, not with every note.
- **The sun lights the clouds, visibly**: a path of light down the blanket under the sun
  (`pathL`), the sun's rays carried on across the cloud as streaks (`beams`, the same pattern as
  the rays in the sky), stronger silver edges where you look toward the sun, the horizon haze
  burning under it, and the sun breathing with the bass.
- Two things were tried first and rejected by the owner: towers on the horizon as an equalizer
  ("I didn't mean to have actual waveform drawn as clouds"), then light inside the blanket in
  storm cells ("no ... I meant like a wavy blanket using the waveform data").
- **The bank on the horizon** is real cloud: a slab 52 to 76 units ahead, in coordinates that
  travel with the camera (a horizon keeps its distance), marched like the deck. It is scenery:
  it grows and sinks over minutes and does not follow the music. (Round 2 made its heights the
  spectrum: "I didn't mean to have actual waveform drawn as clouds".)
  - Rounds 2 and 3 drew it on the screen as three rows of round puffs, evenly spaced, mirrored
    left and right, under a felt of noise: "the horizontal cloud across the middle needs to
    look more natural".
  - Shape: two or three big masses across the view, towers on them, turrets on those, low and
    sparse in front of the sun. Every tower is a **dome** (`sqrt` of the noise over a
    threshold: a steep foot and a round top). A slope that rises to a point reads as a
    mountain; a flat top with sheer sides reads as an ice shelf; both were tried.
  - The outline bulges in and out as it climbs (the lookup is bent by noise that changes with
    height: shoulders and overhangs), and the surface is pushed out by billows, noise folded
    at its middle: round crowns with creases between. Creases fold in only a little: deep ones
    were pits.
  - Light: the sun is behind it. What faces us is dusk, lit a little from the sky on the
    crowns; the sun comes round the edges and through thin places, softly. A hard bright face
    on a steep side reads as rock or snow.
  - Drawn as a lit surface with bisection it was grainless but lost the soft edge and grew a
    foggy veil; as a soft volume with gentle light it is right.
  - It is cheaper than the puffs were: clouds went from 20 to 34 frames a second at 1440p.
- The cloud deck in front is volumetric and runs to the horizon: a sea of cloud, with the towers
  standing beyond it. Four things keep it clean, each learned from a defect in a render:
  - The march reaches 57 units and the deck thins out before it ends. A march that simply
    stops (it used to, at 23 units) gives the sea a far edge: a flat shelf with a hard face.
  - The relief grows with distance from the camera. A ceiling over full-height relief planes
    the tall clouds off into flat tops.
  - Each sub-frame starts its march at a different depth, the four starts spread over one step
    (`u_jitter.x` is a van der Corput number), and the pixel's own offset is white noise
    re-drawn every frame. Four unrelated starts, or an offset fixed on the screen, leave a dot
    screen on every lit ridge.
  - The first cloud on a ray is entered in quarter steps. The picture is a thin sunlit skin
    over dusk, and at full steps that skin is hit or missed by chance: grain.
- The sun's rays are cut by the towers: where a tower is tall its shadow fans across the sky.
- Towers may stand in front of the ring (visibility).
- Watch `flash` and `jump`: the deck is big and bright.

**orbit** (redesign: "the atmosphere"; round 3: the cover is the world's surface). One world, so
big that only part of it fits in the frame, seen from low orbit at sunrise.
- `"cover": "world"`. No disc and no second body: the sun is only a flare where it clears the
  limb. (Round 2 had the cover as a sun disc sitting on the limb, "a moon and a planet touching".
  A first round-3 answer, the cover as one planet-sized disc with air round it, was rejected:
  "previous design of orbit was better".)
- The planet has radius 3.2 and its limb peaks at y = -0.02, so it fills the lower half. The
  cover lies on the globe by two angles (round the way we fly, and sideways; it wraps 1.7 rad
  each way and carries on mirrored past its edges), so it runs away to the horizon in true
  perspective. The world turns under us: by the end of the song the cover's top edge has come up
  to the limb, so the whole cover passes during the song. The picture's softness follows how
  tightly it packs toward the limb (screen-space derivatives of its coordinates).
- In the cover's shadows there are city lights, each twinkling with a band, carried round with
  the ground. The far ground pales into the air; a hot skin on the limb.
- The atmosphere is thin, the way air looks from orbit (three tall layers that followed the
  spectrum were "clearly an exaggerated waveform atmosphere"): a hot skin on the surface; the air
  itself, a shallow layer whose depth breathes with the music along the limb; a wide faint halo;
  two detached hair lines of air glow that ride on the spectrum, bass beside the sun, the upper
  one a moment behind; and fine rays standing in the air with the highs, like aurora seen
  edge-on. `lift` says how far the lines may rise: 0.016 to 0.046 outside a drop (nearly level),
  up to 0.14 in one, so "drops still show easily". A kick's pulse along the limb is scaled by
  `u_big`.
- A small moon on one side. The song's clock is a satellite.

### 5.4 New worlds

**saturn**. A ringed planet; the rings vibrate with the sound.
- `disc [0, 0.02, 0.29]`, rings `none`, fx: all 0. The cover is the planet.
- Ring plane seen from about 30 degrees above (ellipse about half as tall as wide), inner
  radius 1.35 R, outer about 3.6 R. The far arc goes behind the planet; the near arc passes in
  front of its lower edge (visibility; the rings are translucent, so the art shows through at
  about half strength there). The planet's shadow falls across the far arc.
- Static look first: hundreds of fine ringlets and gaps, lit from the upper left, with a rim of
  light on the planet's lit side.
- Audio:
  - The near arc is in front of the planet and hides what it crosses, as it does for a real
    ringed planet: the main ring nearly all, the thin inner ring only where its ringlets are
    dense (the planet shows through it, as Saturn does through its own), a gap nothing, and the
    strings on the rings' edges are bright lines across the globe. It used to be a faint veil,
    and the owner saw the globe lying over the rings. Fully opaque, the dim inner ring was a
    dark smudge over the bottom eighth of the cover.
  - Radius is frequency: each ringlet's brightness follows its band, bass inside.
  - The ring's edges and its main gaps are crisp lines lifted out of the plane by the live
    waveform (`wave`), so the rims look like vibrating strings seen in perspective.
  - A kick launches a bright density wave that travels outward through the rings (the bass
    band's history), and every hard drum hit one band of light on top of it (`hit_rings` along
    the ring radius). The ring layer's own round ring is off (`shock 0`): a circle on the screen
    cut across the tilted rings.
  - Two or three small moons orbit, each pulsing with a band.
- Quiet: a still, elegant planet. Drop: the rims shake, waves chase each other.

**stage**, **abyss**, **ferris** (retired in round 3). Files kept as `_stage.glsl`, `_abyss.glsl`
and `_ferris.glsl`.

**bokeh** (round 3: back to free bubbles). Bubbles of light in front of the album cover.
- `"cover": "world"`. The cover fills the frame's height behind everything (side 2.3, centred,
  fading out toward the frame's sides), `art_soft` 0.5 while quiet to about 1.5 when loud: sharp
  enough to read ("less blurring so we can actually read the album art"). Capped at 0.26.
- The bubbles: out-of-focus lights at four depths, floating free on a jittered grid with a slow
  drift and wander. Flat discs with a brighter rim and a faint onion ring, cat's-eye clipped
  toward the corners. Each takes its colour from the spot of the cover it floats over.
- Audio is in the bubbles themselves, no bars and no lines (round 2's columns of lights were
  stiff; the owner preferred the free bubbles of round 1):
  - Size is pitch: the few huge near bubbles are the bass, the middle ones the mids, the swarm of
    small far ones the highs. One bubble, one band.
  - A bubble sleeps dim until its band sounds, then swells (up to 22 %) and lights up (about 20
    times brighter) and fades over a quarter second; its rim flashes hot when it is struck.
  - Every kick also runs outward through the field as a ring of light: the bass reaches a bubble
    later the farther from the middle it floats.
  - Loud passages wake more bubbles (they fade in, none pops).
- Build: the focus pulls until the bubbles are nearly points. Drop: it is thrown back out and a
  few huge soft bubbles sweep past.
- No streaks through the bubbles: they read as scratches.

### 5.5 The channel's own look ("default")

**emblem** (`shaders/scenes/emblem.glsl`, role `optin`: never picked by itself). The owner asked for "a good
default visualization that has the channel emblem with the circle bars and the faint background can be the cover
art", opt in, "the best layout you can come up with", and worried about colour: a fixed emblem (cyan and violet)
and thirty-eight covers of every colour in one frame.

- **Layout.** The emblem in the disc (radius 0.38: its wordmark reads at any size), the spectrum as 72 bars a
  side round it (bass at the top, mirrored), the cover as a soft backdrop that fills the frame, and one fine orbit
  round the whole figure with a bead on it: the song's clock, once round from the top.
- **The bars are the emblem's own two colours carried outward.** The emblem is one colour on its left and another
  on its right; so are the bars (left the palette's second colour, right its primary). Emblem and spectrum read
  as one object. That is why this world draws its bars itself (ring style `none`): `circle_bars` is one colour
  and went white on a bright backdrop. Behind each bar a ghost of where it stood a moment ago.
- **Colour, the owner's worry, is settled before the picture is drawn** (`cover.dress`), in one of two ways
  (`config.toml [look] emblem_colors`):
  - `cover` (the default): the emblem is laid into the cover's own two hues (`cover.recolor`: every pixel keeps
    its lightness and its place in the emblem's gradient; white stays white) and the bars take the cover's
    palette. Every video has its own colour, as NCS does with one logo.
  - `emblem`: the emblem keeps its cyan and violet, the bars take the channel's palette
    (`cover.emblem_palette`), and the cover is pulled three quarters of the way into those colours
    (`cover.backdrop`). Every video has the channel's colours.
- **The backdrop** is the cover itself, only a little soft (`art_soft` lod about 1), at 0.95 of the frame, its
  edges dissolving into the dark over a wide, very soft border, with a stronger vignette; held at a low brightness
  whatever the cover (`art_gain`, `art_cap`) and darker under the figure. The owner chose cover colours as the
  default, then: "the background cover art is super blurry, make it less blurry and add a really soft border on
  the edges or more vignetting and make the cover art 0.95x the size to compensate". (The first version took the
  painted titles out with a median and showed the rest far out of focus; a title now shows, as on the cover.)
- **The music**: the bars are the equalizer; the backdrop is as bright as the song is loud, breathes with the
  bass and lifts a tenth on a kick; a halo behind the emblem opens with the bass; the drop's one ring comes from
  the ring layer like everywhere else.
- **Its hits are soft, whatever the song** (meta `"hit_soft": 0.75`, a floor on `Engine.soft` for the hit table
  only, so the bars stay crisp): the drop's ring is a slow, broad swell, dim (`shock` 0.3), bloom 0.65. The owner:
  "kick ring for this one needs to be softer and slower similar to the clouds one, and less intense normal kick
  brightness changes, maybe 25% less". Measured on Velvet Eclipse's first drop: the frame's brightness jumps on
  the beat 2.9 on average, from 3.8 (clouds: 1.6; most of what is left is the bars, the equalizer).
- Flash check on Tidal Ascent, both colour modes: 1.5 per second.

**The runner.** `python -m stviz` with no parameters (what `Make Videos.bat` starts) is a simple runner that
asks, step by step, with Enter for the usual answer: 1 songs, 2 look, 3 what to do with songs that already have
a video (only when there are some), 4 quality, then a summary and Enter to start. The owner: "the script should
just be a simple runner with user selected options once the script is run, I don't like using parameters, keep
the parameters for automation ... it will eventually be a user facing app with a UI but not yet." The answers
fill one `Job` (songs, look, redo, quality) that `run()` renders; the parameters fill the same `Job`
(`from_args`), and a UI later will too.

**Asking for a look** (`python -m stviz --look`, and the runner's second question), for one song or many:
`random` (each song gets the world that fits it: the default), `default` (this look; `[look] default` names
it), or one world by name for every song picked. With `default` or a name, songs that already have a video are
made again with that look. A song's look is kept beside its video (`output/<song>.look.json`) AND in
`looks.json` in the project folder: on 2026-12-08 everything in `output/` went missing during a render, the
sidecars with it, and a keep-look render picked new worlds for four songs before it was noticed.

## 6. Mood map

`"mood": [energy, brightness]` for the picker. Spread on purpose, so songs spread too.

| scene | mood | scene | mood |
|---|---|---|---|
| ocean | 0.10, 0.30 | mandala | 0.52, 0.65 |
| aurora | 0.22, 0.50 | ridgeline | 0.60, 0.40 |
| bokeh | 0.28, 0.70 | eclipse | 0.65, 0.15 |
| orbit | 0.32, 0.42 | skyline | 0.72, 0.80 |
| nebula | 0.36, 0.25 | cubes | 0.78, 0.30 |
| clouds | 0.40, 0.90 | gridrun | 0.83, 0.60 |
| saturn | 0.45, 0.30 | blob | 0.93, 0.18 |

With fourteen scenes the very loud and the very calm, dark corners of the map are thin (stage and
abyss stood there). The six songs the retired scenes had were placed by hand in round 3, on the
map and on the count (no scene more than three songs, none twice in a row): Aetheria gridrun,
Skyward and Weightless skyline, Unanswered and Unwavering mandala, First Light orbit, Fragments
of Forever bokeh.

## 7. Round 4 (2026-12-08, evening): after the owner watched whole songs

The owner's list is in section 1 word for word ("After watching Velvet Eclipse rendered in full in every
visual"). This section is what was done about each line and what it added to the engine. Where it disagrees with
sections 3 to 5, this section is right: those were not rewritten.

### 7.1 Kicks

**The camera** moves 35 % less on a kick: `gl.HOUSE["punch"]` is 0.0124 (was 0.019). The zoom on a drop's first hit
(`punch_impact`) is as it was.

**A kick's light** is 25 % less everywhere but in the channel looks: `gl.KICK_LIGHT = 0.75` multiplies the `u_kick`
every shader gets, the bloom pump and the colour fringe on a kick. A scene that is tuned by hand says its own in
its meta, `"kick_light": 1.0` (emblem, default_v2, default_v3: the owner's 25 % is already in their numbers). The
disc's pulse and the drop's ring are not kick light and did not change. Measured as the mean change of the frame's
brightness between kick light 0 and the scene's own, 8 s inside Velvet Eclipse's first drop: every world at 75 to
77 % of what it was.

**Which hits the picture answers** (`analyze._hits`, new). The owner: "detection for normal kicks seem to be off in
places". It was. The old reading (`_drums`: the mean rise of a band against the song's own strongest peaks) gave
the same drum a full hit in a gap and a quarter of one under a held bass or a wall of chords, and gave a bass
line's notes the weight of kicks. Seen on a drum-machine grid of Velvet Eclipse's first drop (rows of eight beats,
one column per sixteenth), the six hits of its two-bar pattern came out 1.0 1.0 0.85 1.0 0.26 0.63 in one phrase
and differently in the next; Unseen (Halloween Edition) at 1:03 had a full-size pulse on every note of its bass.

The new reading works at 240 frames a second and in dB against what was sounding the moment before:
- `perc`: how many dB at least half of 44 bands between 150 Hz and 16 kHz rise within 12 ms. A drum is a vertical
  line in a spectrogram and a note a horizontal one: the median over the bands does not see notes or hi-hats and
  sees a kick's click, a snare or a clap however loud the music under it is. 3 dB is nothing, 4.6 dB a full hit.
- `lowrise`: how many dB the 30 to 150 Hz band rises over the quietest of the last 30 ms and over the usual level
  of the 40 to 120 ms before (a held bass that dips and comes back has not been hit). 6 dB nothing, 13 dB full.
- A hit's time is the click's when there is one within 40 ms, else where the low band's rise was half done. Two
  hits within 0.12 s are one, the stronger, at its own time.
On the same grids the pattern hits now read 9 9 9 9 9 9 in every phrase, and the bass notes are gone. Checked on
six songs of different kinds (Velvet Eclipse, Unseen (Halloween Edition), Nova Horizon, A Little While, Feather
Light, Weightless: a calm song stays sparse) and against spectrograms for timing (a hit's frame is the frame its
transient starts in).

`_drums` is still there and still feeds the beat grid and the drop finder, whose rules were tuned on its numbers:
no drop moved, and `tools\drop_score.py` reads 75 of 78 as before. `Features.hits`, `s["kick"]` and
`s["kick_acc"]` are the new reading. `preview._CACHE_V` is 10.

How to look at it again: the scripts are not in the project (they were scratch), but the method is two pictures.
A spectrogram of a few seconds (1024-sample window, 4 ms columns, 60 Hz to 16 kHz, log) with the hits drawn over
it; and the grid: for each phrase of eight beats on the song's beat grid (`analyze._beat_grid`), one digit per
sixteenth for the hit's amp there. Columns that stay high down the rows are the drum pattern.

### 7.2 New in the engine

- **`"ring_soft"`** (scene meta, 0..1): how soft the drop's ring is at least, in this world. Unlike `"hit_soft"` it
  leaves the kicks as crisp as the song's. eclipse and skyline have 0.75 ("softer and slower, similar to the
  clouds one"). `gl.hit_table(..., ring_soft)`, `Engine.ring_soft`.
- **A world can mirror the ring layer**: the ring pass is drawn first and handed to the world as `u_ring`;
  `ring_light(p)` in `common.glsl` returns its light at a point in p units, like `disc_art(p)` for the cover.
  skyline and ocean show the ring a second time in their water with it, in whatever style the look has.
- **Role `legacy`**: a visual that is kept and can be asked for by name, and is never picked by the program
  (`looks.legacy()`). `looks.visuals()` lists worlds, channel looks and legacy ones. Short names `d2`, `d3`
  (`looks.ALIAS`).
- **Settings in one place**: `stviz/config.py` reads `config.toml`, then `user.json`, then a run's overrides.
  New keys: `[timing] drops` (false: no drop finding at all) and `[react] camera | kick_light | flash`
  (multipliers on the house reactions, 1 = as designed). `--no-drops` on the command line.
- **`stviz/api.py`**: the engine for a program, JSON lines (`docs/UI_PLAN.md` section 3). `__main__.run(..., emit=)`
  reports the same run as events.
- `tools\all_visuals.py` keeps a fixed number and seed per visual (`ORDER`: append, never reorder).

### 7.3 The scenes

- **default_v2** (`default_v2.glsl`, role optin): "a copy of the default scene with circle_none replaced with
  circle_spikes, that's it." It is emblem.glsl without the bars that scene draws for itself, with ring style
  spikes. Change one of the two files and the other wants the same change. The three songs that had ridgeline
  (Beyond Gravity, Horizon Bloom, Where the Sky Breaks) have it now.
- **ridgeline**: role `legacy`. Nothing else changed in it.
- **default_v3** (`default_v3.glsl`, role optin): the classic round visualizer, our own picture in that tradition.
  The emblem in a disc that bounces with the bass (`pulse` 1.7). Round it the spectrum as one smooth filled
  outline: 25 broad bands joined by a cubic B-spline (no corners), mirrored left and right, bass at the top; part
  of every outline is the bass itself, the same all the way round, so a kick swells the whole figure and the bands
  ride on it as bumps. White in front; behind it the same outline three more times in the cover's colours, each
  later (0.05, 0.11, 0.20 s) and larger, so a hit throws the white out first and the colours follow and overshoot.
  Nine sheets of soft dots stream out of the centre at the viewer, faster with the song's pace and pushed by every
  kick, large and out of focus up close. The cover far out of focus as the backdrop. The song's clock is a
  hairline along the bottom edge. Two layouts were tried and dropped: mirrored top and bottom as well (a rounded
  box when every band is up) and the bare bands with the bass at the bottom (two tails hanging off the emblem).
- **eclipse**: `ring_soft` 0.75, `shock` 0.42 (was 0.6): the drop's ring is a slow broad swell.
- **skyline**: the horizon is at -0.50 (was -0.82): the water is the bottom quarter of the frame; the disc sits at
  y -0.17. The water mirrors the bars, the sun and the ring (`ring_light`), fading more slowly with depth. Rings
  `dots` or `spikes` (no more `none`: there would be nothing to mirror). `ring_soft` 0.75, `shock` 0.4.
- **ocean**: ring style `spikes` round the moon; the sea cuts it off at the waterline and mirrors it (looked up
  twice: in water calmer than the sea is, so the image keeps its shape, and in the water as it is, for glints).
  The drop's ring also comes over the water: a ring of raised, lit water opens from a point 26 units out under
  the moon, its near side going down the frame at an even pace in 1.25 s (2.2 s in a calm song), thinning before
  it reaches the camera. A first version was a straight front born at the horizon: it was invisible for half its
  life and then whitened the bottom third of the frame.
- **mandala**: no rays and no ring. A kick: the petals flutter (a little longer, edges catching the light, the
  small inner ones most). A drop: the flower pops a tenth past full bloom; light runs up every petal along its
  midrib, veins and edge; and a corolla of petal outlines opens from the heart and grows out past the frame, a
  second one behind it turned half a petal. `shock` 0.
- **aurora**: every motion of the light at half speed; a pillar swells over a tenth of a second and sinks over
  half a second instead of flashing with its band. Rays in three sizes, each stretch of a sheet a shade of its
  own, a fringe of the hot colour under the hem, a wide soft glow round every sheet. The hem no longer ends in a
  line: the light fades out below it. The cover is softer (3.7, was 2.3) and 15 % fainter. The land: mountains
  with snow caps and tongues of snow, rock ribs, crests lit from behind, haze at their feet; a forest in two rows
  along the far shore and a cabin with one lit window; nine pines a side with ragged drooping tiers and a lit
  edge; boulders along the near shore; banks of mist over the water. The aurora lights all of it, as bright as it
  is itself.
- **blob**: every reflection is traced a second time (`mirrored()`): where a neighbouring spike, the ball or a
  droplet is in the way, that is what shows, with the room mirrored in it in turn. The room has more in it:
  windows with glazing bars, a floor, small lamps, a faint ring light, the glow behind the ball. Fine ripples run
  over the liquid between the spikes. The spikes never lie down (a third of their height is always there). The
  picture is in the liquid: four fifths cover at its middle fading out over half its radius, the liquid's gloss
  over all of it, and spikes rise through it a quarter as tall.
- **gridrun** (earlier the same day): the sun is 1.24 times the disc (was 1.75).

### 7.4 Whole-song numbers after round 4

`python -m stviz.preview qa --scenes ... --song "Velvet Eclipse" --where 3` (the whole song at preview size;
`flash` is the most flashes in any second, the limit is 3):

| look | ring | mean brightness | flash (most in a second) | biggest jump | 3 a second or more |
|---|---|---|---|---|---|
| emblem | none | 54.1 | 1.0 | 8.3 | never |
| default_v2 | spikes | 59.6 | 1.0 | 10.2 | never |
| default_v3 | none | 55.4 | 1.0 | 3.7 | never |
| skyline | dots | 67.9 | 1.0 | 12.9 | never |
| eclipse | none | 41.6 | 1.0 | 8.9 | never |
| ocean | spikes | 70.4 | 1.0 | 8.5 | never |
| mandala | none | 47.8 | 1.0 | 9.4 | never |
| aurora | none | 63.6 | 1.0 | 8.2 | never |
| blob | none | 22.8 | 1.0 | 1.8 | never |
| cubes | none | 72.4 | 2.0 | 13.9 | never |
| clouds | spikes | 75.9 | 1.0 | 3.9 | never |

Nothing reaches three flashes a second. cubes measured 3.5 on this song before round 4 (the old kick reading
and full kick light); the number above is what it is now.
