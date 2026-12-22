# Rust Engine Port Handoff (2026-12-21)

**All five phases are done: `WaveForm.exe` is its own engine, and neither it nor its installer has Python.** The engine analyzes
songs, draws every look, makes finished videos and times lyrics by listening, and matches Python on synthetic songs. The
historical 37-song benchmark remains unverified. One real song has been through the app (see Phase 5). No release has been made of it.

## Start here on the fork

Use the `rust-engine` branch of [jaserand-1985/WaveForm](https://github.com/jaserand-1985/WaveForm/tree/rust-engine).
The draft was recovered from a checkout of `37263b6` and saved in `c61d3e5` after bringing in
upstream v0.1.0.71 and the previous port plan. In the recovery checkout, `origin` still names
the upstream project and `fork` names the writable repository. Check `git remote -v` in a fresh clone,
and name the remote when pushing: `git push fork rust-engine`.

Upstream has its own Rust port on a branch that is also called `rust-engine`. The two are kept
separate so their owners can compare them. Take only the released app from upstream `main`, never
code from that branch. The last merge brought in v0.1.0.74.

The [earlier plan](RUST_PORT_PLAN.md) describes a separate worktree, multiple crates, an eight-phase
schedule and a CTranslate2 speech helper. This handoff uses the later five-phase proposal and the
single crate actually on disk. The owner selected **whisper.cpp without Python** for lyric timing.
Use the earlier plan's parity criteria alongside this roadmap.
The [desktop request flow](AUTHENTICATION.md) goes through this engine.

### Phase 2 checkpoint

- [Analysis](../engine/src/analyze.rs) decodes 48 kHz stereo with FFmpeg and measures four
  levels on centered Hann-windowed FFTs at 60 Hz. It applies Python's percentile normalization,
  attack and release, and two-second silence-tail rule. The drop editor caches the last
  valid millisecond under `.cache/analysis-rs` by path, file size, modification time and trim setting.
- [Onsets](../engine/src/onsets.rs) computes high-frequency onsets and the four-column drum
  candidate table used by the automatic finder. [Beat estimation](../engine/src/beats.rs)
  scans those candidates for a steady period, phase and step. If two clear windows
  disagree with the song's grid, it estimates local beats in 12-second windows every
  four seconds. Where the local tempo is unknown, the beat filter allows all transients.
- [The drops handler](../engine/src/api.rs) sorts manual main and soft drops, validates their
  millisecond positions, and writes the list and retained finder ticks together. Clearing an
  override restores the configured list. A changed source file invalidates retained ticks.
- [Song structure](../engine/src/structure.rs) uses the 128-band spectrum, A-weighted loudness,
  bass, sub-bass, highs and percussion to identify loud sections. [The finder](../engine/src/drops.rs)
  checks their edges against the beat map, searches for other arrivals, and classifies main
  and soft drops. It also checks for pre-drops, breaks, repeated choruses and sustained lifts.
  Each automatic result carries the original start, end and next ticks plus a confidence
  label and a review reason when needed.
- [Picture hits](../engine/src/hits.rs) are detected independently at 240 Hz. The editor uses
  hits of strength 0.6 and above projected directly onto the nearest 60 Hz tick, ties forward.
- [Timeline](../engine/src/timeline.rs) caches the full level curve, hits and automatic results
  in `.cache/analysis-rs/timeline-v1-*.json`. The cache key includes the source path, size,
  modification time and trim setting. Change the cache version when changing these outputs.
  [The API](../engine/src/api.rs) reads pins and retained ticks separately on every request.
  Changing the list or the requested point count reuses the audio analysis. The desktop
  request is `timeline` with `{"song":"<title>","points":2400}`.
- [Phase 2 parity](../engine/tests/parity_phase2.py) compares Rust and Python on the 56-second
  synthetic song, a shorter recording with a silent tail and a fully silent recording. It
  compares analysis ticks, curves, drum rows, onsets, the steady beat grid and the last accepted
  millisecond. The CLI tests compare replies and on-disk settings, including rejected edits,
  retained snapshots, cache reuse and replacement of a song file.
- On Windows x64, the 56-second fixture produced 3,121 trimmed ticks, 99 drum candidates and
  a 120 BPM grid. All candidate ticks matched Python. Across the four analysis runs, the
  maximum absolute level error was 0.0000032 (tolerance 0.0002).
- A separate synthetic drum sequence changes tempo twice and includes a 20-second gap.
  Rust matched Python across all 25 windows and 481 sample times, including unknown beats.
  The test compares signed offsets to within 0.00001 seconds at known beats.
- [Timeline parity](../engine/tests/parity_timeline.py) compares both CLIs on temporary WAV
  files. It checks the full metadata, exact hit pairs, automatic results, editor snapshots,
  changed audio and waveform peaks (within one displayed unit of 0.001). The reference song
  yielded 99 snap hits and a main drop at tick 1200 ending at 2403. The longer recording
  yielded 156 hits and starts at 20, 31.5 and 50 seconds (main, soft, main). A 1.25-second
  break and a spectral lift each gave a soft event at 32 seconds. A half-second dip did not.
- The 2,400-point timeline used by the desktop matched Python exactly on the longer recording.

### Video frames, rings and impacts

[Projection](../engine/src/projection.rs) shares the analysis used by the editor. Call
`Analysis::listen` once on decoded mono samples, then `events(song, cfg)` with the merged
configuration and `project(&events, fps)` for each quality. Use `automatic()` to bypass pins.
The full analysis lives in memory. The small editor cache holds only the timeline fields.

- [Placed drops](../engine/src/drops.rs) keep manual starts in milliseconds and approved
  finder starts in 60 Hz ticks. A retained end survives while the following drop is the
  same. Removing, inserting or moving the next start recomputes that end. File and rate
  checks use the editor's [snapshot validation](../engine/src/api.rs).
- Exact drop boundaries use units of 1/3000 second. For example, tick 1805 projects to
  frame 903 at 30 fps, while typing `30.083` gives frame 902. Each 240 Hz hit also goes
  directly to the destination rate. Half-frame ties go forward. Starts on the same
  frame merge, keeping the later end and any main flag.
- `Frames` contains all 14 scalar curves, projected hit rows with original ticks, drop
  intervals and scene mix. Both main and soft drops start with impact 1. The raw impact
  decays over 0.5 seconds. Scene-specific soft rise is applied separately by `scene_at`.
- [Ring reactions](../engine/src/rings.rs) attach one ring to the strongest hit on each
  main start frame. If there is no hit that frame, the extra row adds light and a ring
  without camera motion. Soft drops add no ring. Build `Frames::hit_table(style)` once
  per look. Its `at(i)` returns kick, zoom and up to eight ring rows, newest first.
  The table also supplies accumulated camera push and supports extended ring holds.

[Projection parity](../engine/tests/parity_projection.py) passed 75 comparisons across
24, 25, 30, 50 and 60 fps using a synthetic song, silence and a rapid kick sequence.
It checks exact boundaries, frame collisions, all scalar curves, scene mix, hit weights,
ring births and expiry, and camera push. The test intercepts Python scene inputs before
GPU drawing. Saving the automatic list preserved the full Rust result at every rate.

A separate Rust test checks all 89 default marks in `config.toml` (78 main and 11 soft)
across the same five rates on neutral curves. All 445 placements matched the expected
start frames, impact peaks and main-ring decisions. This checks saved timing independently
of automatic detection.

### Mood, badge motion and Voltage

The [effects example](../engine/examples/effects.rs) shows how to prepare a song for
the renderer. Use [`Track::decode`](../engine/src/projection.rs) once for the track.
It keeps stereo samples for panning and shares the mono analysis with the drop finder.
The editor still uses the lighter mono path. Resolve `track.analysis.events(song, cfg)`
again when pins change. The following calls use those exact events.

1. [`track.mood(&events, &art)`](../engine/src/mood.rs) measures kick and hit rates,
   drop duration as a fraction of the song, average energy, spectral centroid and Oklab
   cover lightness. It uses 60 Hz timing at every output quality. Pass the result of
   `measures.place()` to `looks::Song` and `Style::from_mood(Some(mood))`. This maps
   energy and brightness to the catalogue scale and sets kick gain and softness.
   Rust uses a centered, zero-padded window if the clip is too short for Python's
   five-second sampling offset. Python fails to measure tone in that case.
2. Call `track.analysis.project(&events, fps)` and `frames.hit_table(style)`. Then
   [`track.badge(&frames, &events, &table.rows)`](../engine/src/badge.rs) returns
   motion and attack weights. It softens held bass, preserves quick runs and main
   arrivals, and requires two distinct kick matches to recover a quieter attack.
   Recovered attacks leave the camera, light and ring rows intact. Use
   `badge.radius(&frames, &table, style, i, rest, pulse)` for the disc, including
   the contraction before an isolated kick.
3. For Voltage, [`track.voltage(&frames, &badge)`](../engine/src/voltage.rs) computes
   the 60 Hz sequence and indexes it at the requested video frames. Each frame has
   43 four-float rows for [`u_discharge`](../shaders/lib/common.glsl). Rows 0–3 hold
   levels and attacks, 4–27 describe 12 arcs and their destinations, 28–37 hold sky
   bolts and 38–42 track five notes with stereo position. [Fixed random streams](../engine/src/sampling.rs)
   reproduce Python's tone sampling and independent arc timing without Python at runtime.

[Effects parity](../engine/tests/parity_effects.py) compared ten combinations of synthetic
audio and frame rate on Windows x64. Mood coordinates and badge attack frames matched
Python exactly. The test checks all six mood measurements, attack weights, motion and
the disc radius from Python's scene inputs. The badge recovered the quiet kick at
2.23 seconds only with both references. A main drop preserved the held attack at
4 seconds when the pins changed on the same track.

All 43 Voltage rows matched within 0.00002 per component. The largest absolute error
was 0.00001586. Arc and sky bolt IDs matched exactly, including the start and end
frames. Alternating left and right notes exercised panning at 24, 25, 30, 50 and 60 fps.
Silence produced no arcs, bolts or notes. These comparisons cover the shader inputs.

### Cover pictures and Match colors

Upstream v0.1.0.72 added two settings, `[look] badge_recolor` (on) and `cover_recolor` (off).
[`cover::Dress`](../engine/src/cover.rs) ports `cover.dress` with both. `Dress::new(cfg, own, palette, colors)`
reads the merged settings and the song's own colors. `pictures(root, art, meta, px, closet)` returns the
picture behind the scene and the disc's sprite, with the badge light and meter colors for the engine.
Pass `colors` under the same condition as `pipeline.py`: only when the song has its own colors or the
palette is `cover` or `emblem`. The last argument is a `Closet`, which keeps the finished pictures of a song, as Python's previews do.

[`pillow.rs`](../engine/src/pillow.rs) reproduces Pillow's 8-bit resize, Gaussian blur and grey conversion.
Use it for any picture Python makes with Pillow. The `image` crate rounds differently.

[Cover parity](../engine/tests/parity_cover.py) dresses one synthetic cover for 19 combinations of look,
palette, badge, song colors and settings. Every pixel of all 38 pictures matched Python on Windows x64.

All 42 Rust engine tests, formatting and strict Clippy passed after merging v0.1.0.74. The Phase 1,
analysis, timeline, projection, effects and cover parity scripts passed, along with the UI tests
(100 passed, 7 ignored) and the Python acceptance and API suites.

### Phase 3 so far: the OpenGL context and the shaders

- [`gpu::Context`](../engine/src/gpu.rs) opens an OpenGL 3.3 core context on a window that is never
  shown. It stays current on the thread that opened it. `program` compiles and links a shader pair
  and lists the uniforms the driver kept, with their array lengths. `scene` does so for a scene's meta.
- [`shaders::Source`](../engine/src/shaders.rs) assembles the text of each scene and post pass,
  including the particle variant. `STRIPS` and `FULL` carry over the four bands that v0.1.0.72 draws
  each full-screen pass in. Draw the bands and the particles in pieces with a flush after each, as
  `Engine._pass` does, so the desktop stays responsive.
- `info` now reports a graphics card that cannot start the renderer, in Python's words. `gpu::probe`
  opens a context and compiles the three post passes.
- [Shader parity](../engine/tests/parity_shaders.py) compiled 53 scenes and three passes in both
  engines on an NVIDIA card. The shader text matched exactly, as did all 1,139 active uniforms.
  An ignored Rust test draws the four bands and checks that they cover every pixel once.

### Phase 3 so far: finished frames

- [`playback::Playback`](../engine/src/playback.rs) holds what the shaders are told about one song, and
  needs no graphics card. `Playback::new(&track, &events, fps, style, &main.meta)` takes the song's own style
  (`Style::from_mood`) and adds what the main scene asks of its hits and rings. It supplies the spectrum
  history, the waveform held still on a rising zero crossing, each scene's own clock, and Voltage's table.
- [`render::Renderer`](../engine/src/render.rs) ports `Engine`: `scene`, `set_art`, `set_cover`, `set_overlay`
  and `frame`. `frame` returns RGB rows from the top, ready for FFmpeg. Set `react` and `framing` from
  `cover::reacting` and `cover::framing`. Make one renderer per song, as `pipeline.py` does. Scenes live until it is dropped.
- [`gpu.rs`](../engine/src/gpu.rs) has the textures, targets and uniforms the renderer uses.
- The [frames example](../engine/examples/frames.rs) sets up a look the way `pipeline._render` does. Start from it for `render`.

[Frame parity](../engine/tests/parity_frames.py) draws 71 cases with both engines on a synthetic song: all 47
worlds, the six rings, crossfades with feedback scenes on either side, a title, an equalizer badge, a song's own
colors and framing, changed reactions, 24, 30 and 60 fps, one to four samples, and three looks at 1080p.
It compares 463 frames, including the frame a drop lands on and a soft drop's rise.

On an NVIDIA RTX 2060 SUPER, under 1 % of the pixels differed in any frame, nearly all by one level of 255.
At most 0.03 % of a frame differed by over 2 levels, on the edges of ray-marched shapes in `cubes`, `ocean`, `blob`,
`_kifs` and `_tunnel`. The two analyses differ in the sixth digit, which is enough to move those edges: Python's own
frames moved further when its inputs were changed by one part in a million. The limits in the script are 2 % and 0.05 % of each frame.
Eleven small deliberate mistakes, such as a waveform one sample late or a kick 5 % weaker, all exceeded them.
Frames have not been compared on an AMD or Intel card, or with real songs.
All 44 Rust engine tests, the parity scripts, the UI tests and the Python acceptance and API suites passed with it.

The engine's debug build now uses `opt-level = 1`. Its checks stay on. Dressing covers was the slowest part of these tests.

### Phase 3 so far: the title card and lyrics

- [`font::Font`](../engine/src/font.rs) is one font file at one size and weight, and does what Pillow does with it: hinted
  letters at whole pixels, their advances, ascent and descent, and the old `kern` table inside a string.
  `File::kerning` reads the GPOS pair kerning. A variable font's weight is found by its name.
- [`text::Face`](../engine/src/text.rs) ports `stviz/text.py`: `layout`, `render` and `fit`, with the same fallback fonts.
- [`overlay`](../engine/src/overlay.rs) has `title_card` and `title_alpha`. Hand the card to `Renderer::set_overlay`.
- [`lyric_track::Track`](../engine/src/lyric_track.rs) ports the drawing half of `stviz/lyrics.py`: line pictures, `presence`
  and the four styles. Give it to `Renderer::set_lyrics`, and set `Renderer::layout` to `lyrics::LAYOUT` when the figure
  makes room. The renderer applies the layout to Default looks only. The title gives way when the caller multiplies
  `title_alpha` by `1 - lyrics_presence(t)`, as the frames example does.
- `pillow::gaussian_blur` now takes grey pictures too.

**How letters are drawn, and why.** Pillow draws with FreeType and hinting, so an unhinted rasterizer gets most advances and
6 to 29 % of the pixels wrong. [`skrifa`](https://crates.io/crates/skrifa) 0.49, which the desktop app already ships through egui,
runs the same hinting in Rust, without a C library to build. Its outlines are filled by [`raster.rs`](../engine/src/raster.rs), which
follows FreeType's smooth rasterizer in whole numbers. Other rasterizers were a level or two off on 2 to 8 % of the pixels. Two more
differences are put right in `font.rs`: the last bit of a weight's place on its axis, which changes the hinting of
SemiBold, and the parts of composite letters (é, "), which FreeType 2.14 moves to whole pixels in fonts hinted for ClearType.
`cosmic-text`, `rustybuzz` and `swash` are not needed. When the engine ships (Phase 5), add skrifa and FreeType to the third-party notices.

[Text parity](../engine/tests/parity_text.py) compares both engines with 13 Windows fonts at 12 sizes from 8 to 216 px. All advances, line
metrics, 82,134 kerning pairs, 216 fitted texts and the word positions of 96 lyrics lines are equal. At most 0.1 % of a font's
inked pixels differ, by up to 8 levels of 255, where the two hinters disagree by 1/64 pixel. Lyrics pictures differ
by up to 4 levels and title cards by up to 2. The limits are 0.2 % and 10 levels.

Frame parity now has 18 lyrics cases: the four styles on Default looks and worlds, with and without room made, on one and two
rows, over a crossfade, at 1080p, and with more lines than are kept as pictures. Their 249 frames follow a line in, through
being sung, out, across a pause and past the title card. At most 0.063 % of a frame differs, by 1 or 2 levels. These cases are
held to 0.1 % of the pixels changed and 0.002 % by over 2 levels. 18 deliberate mistakes, such as a glow blurred 5 % wider or a title
giving way 0.05 s late, all exceeded that. On `ocean`, which is not among them, the lyrics match and the water's edges differ
as they do without lyrics. The whole script has 89 cases and 712 frames.
All 53 Rust engine tests and the ignored one, every parity script, the UI tests and the Python acceptance and API suites passed.

Known difference: Calibri, Cambria, MS Gothic and SimSun carry small bitmap letters. Pillow uses those at their sizes, up to 19 px
(22 for MS Gothic), and Rust draws the outline. It only shows when one of them is the title font and the letters are that small.

### Phase 3: `still`, `stills` and `render`

- [`stage.rs`](../engine/src/stage.rs) is what pictures and videos share. `Song::open` decodes a file once and holds its events and cover.
  `Stage::prepare` sets up a look (colors, badge, ring, reactions, framing, lyrics) and returns an `Act`. `Stage::frame` draws a
  frame of it, and `Stage::still` draws one on its own, after 150 frames for a scene that reads its own past.
- [`still.rs`](../engine/src/still.rs) answers `still` and `stills`. The lane keeps the last song, the renderer and its compiled scenes. It
  compares the song file, the picture size and every shader file on each request, and reads the settings and drops again each time.
  While no request waits, it compiles scenes one by one. It reads standard input on that same thread, only when bytes are there:
  a second thread waiting on the pipe can block Windows from loading the graphics driver.
- [`video.rs`](../engine/src/video.rs) makes one video: fades, title card, lyrics, crossfades to the drop's scene, sound and the `.look.json`.
  ffmpeg writes to a `.part.mp4`, which is removed when anything fails. A video from the graphics card is checked at 12 frames
  against what was drawn. If its encoder stops or the picture is wrong, the song is made again on the CPU.
- [`flash.rs`](../engine/src/flash.rs) measures every frame of every render and reports the most flashes in a second and for how long there were over three.
- [`run.rs`](../engine/src/run.rs) runs a batch and reports it to the app. It picks or keeps looks, names files, writes `looks.json`, `state.json` and
  `_errors.log`, and keeps the computer awake. A song that fails does not stop the others.

[Video parity](../engine/tests/parity_video.py) asks both engines the same things through their command lines, on copies of the project
with synthetic songs, on Windows x64 with an NVIDIA RTX 2060 SUPER:

| Part | Result |
| --- | --- |
| `flashes` | 63 runs of the flash measure, among them exact ties at a quarter of the picture. All equal. |
| `stills` | 10 requests with 30 pictures. At most 0.68 % of a picture's pixels differ, and 0.013 % by over 2 of 255 (limits 2 % and 0.05 %). |
| `lane` | 18 requests to one process, with settings, drops, shaders and the song changed in between. Every picture is byte for byte what a new process draws. |
| `videos` | 14 jobs. Events, stream properties, sound, `.look.json`, `looks.json`, kept looks and refusals are equal. The frames of three videos differ by at most 0.06 of 255 (root mean square), against 5 or more for a video one frame late. |
| `card` | A video encoded by NVENC, checked and equal in the same way. |

The videos in this test are encoded without loss, so a difference in them was drawn. 20 small deliberate mistakes, such as a flash
measured over 0.12 s instead of 0.1, a fade 10 % longer or a lane that keeps old drops, all made it fail.
An ignored Rust test gives the check of a graphics card's video a right, a negated and a cut-off one, and an encoder that does not start.
`tests/api_test.py` pointed at the Rust engine passes up to its first `lyrics` request.
All 59 Rust engine tests and the two ignored ones, every parity script, the UI tests and the Python acceptance and API suites passed.

Speed on that computer, with a 4-minute synthetic song and a game running beside it: once the scenes are compiled, a 640x360 picture
takes the lane 0.02 to 0.1 s (Python 0.03 to 0.25 s). Renders are as fast as Python's: about 83 frames a second in Draft and 8 in High.
Voltage's table is now kept with the song, as it took half a second for every picture.

**A bug this found:** `looks.rs` drew luck again at each comparison of two candidate looks.
Each candidate is now scored once, as in Python.

Known differences from Python, on purpose or left for later:

- Python keeps the analysis of a song on disk, so it opens a song it has seen faster. Rust listens again in each new process.
- A title that is not found gets no "Did you mean". `Ctrl+C` in a terminal ends the process without a last event.
- `still` also finds songs added from outside the folder by title. An extension other than `.jpg` or `.jpeg` makes a PNG.
- A song ffmpeg cannot read gets the same sentence in `still` as in `render`. `_errors.log` has the message, not a traceback.
- Not compared: AMD and Intel cards and encoders, real songs, 1440p and 4K videos.

### Phase 4: `lyrics` and `speech`

- [`whisper.rs`](../engine/src/whisper.rs) runs whisper.cpp's released Windows library (build b5907, version 1.9.6), loaded while the
  engine runs. So the engine needs no C++ to build, and nothing is added to the installer. The structures it passes are laid out
  for that release only: loading checks known defaults and refuses another one. A new release means checking them again.
  It runs on the graphics card when the PC has one with its own memory, of any make (Vulkan), and on the processor otherwise.
- [`listener.rs`](../engine/src/listener.rs) has a second engine process (`listen`) do it. When a card runs out of room or its driver
  fails, the library ends the process it is in. The song is then timed again on the processor, which costs only time.
- [`speech.rs`](../engine/src/speech.rs) downloads the library (9 MB), its part for graphics cards (38 MB) and the 8-bit large-v3-turbo
  model (874 MB) to `%LOCALAPPDATA%\WaveForm\speech`, on request only. The addresses are pinned, and each file is checked against its
  SHA-256 before use. whisper.cpp's releases have no Vulkan part for Windows, so it comes from llama.cpp's release b12359. The source
  files of ggml that were compared, the Vulkan ones among them, are identical there and in whisper.cpp b5907: change both together.
  [`http.rs`](../engine/src/http.rs) uses Windows' own WinHTTP.
- [`listen.rs`](../engine/src/listen.rs) is what faster-whisper does around the model: the spectrogram, text to tokens and back, words cut
  from a window's tokens, where to listen next and the song's language. whisper.cpp gets one 30-second window at a time.
  A written line is placed by making the model write exactly that line and reading when its attention moves on from each word.
- [`timing.rs`](../engine/src/timing.rs) ports the matching, the times of words not heard, the doubts, timing by hand and `prepare`, which
  times a song's lyrics just before its video is made. [`difflib.rs`](../engine/src/difflib.rs) compares texts as Python's module does.
- [`lyric_sheet.rs`](../engine/src/lyric_sheet.rs) answers `lyrics`: every change the app's Lyrics sheet makes.

[Timing parity](../engine/tests/parity_timing.py) compares both engines:

| Part | Result |
| --- | --- |
| `words` | 10,585 cases, nearly all random, of matching, filling, doubts, whole timings, timing by hand (107 refused) and corrected words. All equal. |
| `commands` | 59 `lyrics` requests one after the other: the answers and every file they leave are equal, 12 refused by both. `speech` answers alike. |
| `renders` | What is done before a render in 192 cases of settings, songs, timings already there and the model here or not. All equal. |
| `windows` | faster-whisper's own steps: spectrograms within 0.00004, 9,128 tokens equal, 23,025 words cut alike from 2,874 windows. |
| `listening` | A minute of Windows' voices over a beat, timed by both through `lyrics`, Rust once on the graphics card and once on the processor. Same words heard, same lines in doubt. 89 % of the card's times within 20 ms and 94 % within 60 ms (processor 83 % and 94 %), none over 320 ms apart. Python took 44 s, the card 4 s, the processor 68 s. A card without room: the same lines and words, timed by the processor. |

The last two parts need both engines' models: `--models` takes the folder that holds `WaveForm\speech`.
`--no-card` is for a PC without a graphics card of its own: otherwise the script fails when none was used.
37 deliberate mistakes, such as a window of 29 s instead of 30, a usual word of up to 0.72 s instead of 0.7 or a card that is never
used, all made it fail. A listening process killed partway was tried by hand: the processor finished the song.
`tests/api_test.py` pointed at the Rust engine now passes to its end. A real download took the files into a folder with an accented
name, and two songs timed in one process from there came out the same.

**Word times are not all the same as Python's.** The plan asked for 99 % within 20 ms. Written lines placed in the sound reach
that (99.3 % of 136 times, all within 40 ms). Words heard in one pass do not (96 % of the starts on an 84-second recording). The
largest gaps are at words after a pause, where the model's attention is on nothing. whisper.cpp leaves one token (`<|transcribe|>`)
out of the prompt it reads word times from. Python's own model without it moves 7.5 % of its starts by more than 20 ms, so this is
what a small change does. Against the moments the voices really start each word, the two are about as good: 116 ms off on average
in both on that recording, and 66 ms (Python and Rust's card) and 75 ms (Rust's processor) inside the lines of the script's own. The script checks this too.

**On a graphics card it is far faster than Python**, which listens on the processor. An 84-second recording on that computer, its
words heard and 5 lines placed (RTX 2060 SUPER, Ryzen 5 5600G):

| | Load | Hear | Place | Together |
| --- | --- | --- | --- | --- |
| Rust, graphics card (Vulkan) | 1.4 s | 2.8 s | 2.4 s | 6.6 s |
| Python, processor | 6.8 s | 33.7 s | 38.1 s | 78.6 s |

The words were the same as Python's, with 95.7 % of their starts within 20 ms. After an installation, or a new driver, the first
song takes about 20 s more: the driver prepares the card's programs and keeps them.

Tried and left out:

- NVIDIA's own version (CUDA, 736 MB, NVIDIA only): 6.4 s on that recording, so not worth its size.
- whisper.cpp's build with OpenBLAS for the processor (22 MB): about 15 % faster than the plain one, which takes about 14 s for each
  30-second window or placed line.
- A shorter encoder window: 3 to 5 s instead of 14 on the processor, but only 90 to 97 % of the times then stay within 20 ms.

Known differences from Python, on purpose or left for later:

- The two engines keep different files in the same folder. A PC that has Python's model (1.7 GB) downloads the new one and keeps the old.
- The library needs Microsoft's Visual C++ runtime with OpenMP (`MSVCP140`, `VCRUNTIME140`, `VCRUNTIME140_1`, `VCOMP140`). A PC without it
  gets a message that says so. The installer brings it (Phase 5).
- A graphics chip that is part of the processor is not used: none could be tried here, and it is not sure to be faster.
- Only an NVIDIA card was tried. AMD and Intel cards use the same library.
- Python's own wording when a request is malformed (`"timing": 3`) is not copied. Both refuse it.
- Not compared: real songs, singing, languages other than English in the listening itself, processors other than an AMD Ryzen 5 5600G.

### Phase 5: the desktop app

[`WaveForm.exe --engine <command>`](../engine/src/cli.rs) is the engine: `main` in [`ui/src/main.rs`](../ui/src/main.rs) answers it before
anything opens a window. `engine/` is a path dependency of `ui/`, and `waveform-engine.exe` calls the same function, for the tests.

**Every command has a process of its own, the quick ones too.** The roadmap had them inside the app. As a process `settings` takes about
95 ms where Python took 500, `info` about 530 where Python took 1,020 (both starts included), and `info` tries the graphics card, whose
driver can crash. The job objects, priorities and Stop of [`ui/src/engine.rs`](../ui/src/engine.rs) are as they were.

**No Windows error box.** `cli::crash_quietly` turns it off for the engine's processes, which would otherwise wait behind it for a click.
A stand-in for `whisper.dll` that crashed in four ways (abort, access violation, C++ exception, fail-fast) ended each time within
4 s with its own code and no window. Windows still writes its crash report, which the app's problem report collects.

**What an installation has:** `WaveForm.exe`, `config.toml`, `palettes.json`, `shaders\`, `assets\`, `runtime\ffmpeg\` and `runtime\vc\`.
The last holds Microsoft's C++ runtime (4 files, 1.1 MB), which `build.ps1` copies from the Visual Studio of the PC that builds.
`whisper::bring_runtime` loads it by full path before the speech library, so Windows' own copy, if any, does not matter. The setup is
56 MB. An update deletes `stviz\`, `runtime\python\` and `requirements.txt` from the app's folder and leaves settings, looks,
lyrics and videos.

**The old speech files** (`large-v3-turbo`, `packages-cp...` and `wheels` in `%LOCALAPPDATA%\WaveForm\speech`, 1.7 GB) are of no use to this engine.
Settings shows their size with a Delete button, on PCs that have them. Nothing deletes them by itself.

Also changed:

- Look pictures kept on disk are made again for each build of WaveForm (its exe's time), as `stviz\`'s files no longer say when the engine changed.
- Stop, when it came just as a batch of look pictures ended, was followed by a new spare picture process. The app no longer starts one then.
- `encode::drain` no longer uses `read_to_end`, which ends the whole process when a pipe breaks in a certain way (`read_tail` in the app has the story).
- `ui/Cargo.lock` holds the versions of `engine/Cargo.lock`. CI compares them, and tests `engine/` in a job of its own.
- `tests/api_test.py` and the `phase1`, `video` and `timing` parity scripts test another program when `WAVEFORM_ENGINE` names it.

| Check | Result |
| --- | --- |
| UI tests | 100 passed, and 2 that start `WaveForm.exe` as the engine. The 7 ignored ones passed too, on this folder and on an installed copy. One of them downloads the published release (78 MB): `--skip live_release` leaves it out. |
| Engine tests | 64 passed (without ffmpeg on the path, as on GitHub), and the 2 ignored ones |
| Parity scripts | All passed. `phase1`, `video` and `timing`'s commands and listening ran against `WaveForm.exe`. |
| `tests/api_test.py` | Passed against Python and against `WaveForm.exe` |
| `tests/acceptance.py`, `stviz.analyze --selftest` | Passed |
| Installer over a folder made to look like 0.1.0.74 | Python gone, the user's files the same, the app started by itself |
| Every screen of the installed copy, no Python or ffmpeg on the path | Song list, look pictures, Drops, Appearance, Lyrics, Timing, Settings and the page for missing files: looked at one by one |
| Lyrics timed by the installed copy | 4 of 4 lines, on the graphics card, with the C++ runtime from its own folder |
| A real song (3:56, electronic), Python and the installed copy | The same timeline, 7 drops, colors and cover, in 0.8 s where Python took 8.5. Five look pictures: at most 2 of 255 apart, 99.98 % of the pixels the same. |
| Draft videos by the installed copy | That song in 64 s, with the ring on its main drops, and a spoken recording with its lyrics. The app closed in the middle of a render left no process. |

Not tried: a real installation of 0.1.0.74 being updated (the test used a folder made to look like one), the workflows on GitHub, a PC
without Visual C++ of its own, AMD and Intel cards, a click on the Delete button in the app (its function has a test), and `cargo about`
for a full licence list.

### Remaining Phase 2 work

The remaining validation is the original music benchmark. Keep desktop integration for Phase 5.

The historical 37-song score is unverified. Reproducing it requires the original audio and
91 reviewed marks. The [timing review](AUDIO_TIMING_REVIEW.md) describes the two audio folders
and how to recreate `labels.json` from `config.toml` and the matching installed `user.json`.
The repository alone has default lists for 38 titles. Keep recordings, settings, frozen
labels and reports local.

After building the debug engine, set `$library` to the parent of both music folders and run
[the source comparison](../engine/tests/score_drops.py) from the project root.

```powershell
.\.venv\Scripts\python.exe engine\tests\score_drops.py `
    --songs (Join-Path $library 'Static Trapeze') `
    --songs (Join-Path $library 'Sky Unfurled') `
    --labels .cache\timing-review-91b8b76\labels.json
```

Omit `--labels` for default lists or use `--settings <path-to-user.json>` for combined lists.
The script compares automatic results and scores both engines at their original 60 Hz ticks.
It reports unmatched titles as counts. Check the number matched before comparing scores.
An empty match or a difference between engines fails the run. One synthetic WAV with a
known mark passed this check. This source score excludes frame projection and rendered rings.

### Phase 1 results

The [Rust CLI](../engine/src/main.rs) builds on Windows x64. It was separate from the
desktop app in this phase. The UI, Python reference engine, shaders, installer and release workflows are unchanged.

| Check | Result |
| --- | --- |
| UI baseline | 99 passed, 7 ignored, 0 failed |
| Engine | 18 unit tests passed. Formatting and Clippy with warnings denied passed for all targets. |
| Python baseline | [Acceptance](../tests/acceptance.py) and [API tests](../tests/api_test.py) both passed. |
| [Phase 1 parity](../engine/tests/parity_phase1.py) | All seven checks passed on temporary synthetic media with 26 visuals and two songs. |
| Debug executable | MSVC `dumpbin /dependents` listed only Windows DLLs. |

- `info` matched the reference metadata including lyric timestamps and review marks. `settings`
  preserved per-song keys, rejected invalid edits and backed up a damaged file before resetting.
- Decoded 160×160 cover thumbnails matched Python exactly on both fixtures, including the
  fallback badge. The second request reused the JPEG and key files. All five palette stops
  matched. These results cover the fixtures only. Check more artwork during the graphics port.
- The extracted 3.5-second, 48 kHz stereo WAV matched sample for sample. Both engines
  selected NVIDIA H.264 (`h264_nvenc`) on this machine.
- [FFmpeg handling](../engine/src/encode.rs) drains stdout and stderr concurrently so large
  frames and encoder listings cannot block the child while it exits. A regression test writes
  512 KiB to each pipe. [RGB resizing](../engine/src/cover.rs) rounds between bicubic passes,
  and [thumbnail encoding](../engine/src/api.rs) uses averaged 4:2:0 chroma at quality 88.
- [Look selection](../engine/src/looks.rs) honors an explicit choice even when a song has
  a stale scene pin. The `Song` argument groups title, drop presence and mood for later phases.

## Objective & Owner Decisions

- Port the Python visualizer engine (`stviz/`, ~7.7k LOC) into a standalone Rust crate at `engine/` (`waveform-engine` lib + CLI binary) that implements `stviz/api.py`'s JSON-lines stdin/stdout contract.
- Keep all GLSL visuals (`shaders/`) and bundled `ffmpeg` / `ffprobe` as-is.
- Port `stviz/timing.py` using **`whisper.cpp`** (zero Python required).
- Keep `stviz/` as the reference. (`ui/`, `build.ps1` and `.github/workflows/` were left alone until Phase 5.)
- Base commit: `37263b6` (`Release v0.1.0.70: Gargantua and Eclipse II`).

## Where Things Stand

### Toolchain (installed on this machine)
- `rustup` `1.29.3` installed via `winget` (`%USERPROFILE%\.cargo\bin\rustup.exe`).
- Rust `1.96.0-x86_64-pc-windows-msvc` with Clippy and rustfmt.
- Visual Studio Community 2026, MSVC `14.52.37025` and Windows 11 SDK `10.0.28000.0`. The SDK installation resolved `LNK1181` for `kernel32.lib`.

### Recovered files

- `.gitignore` — added `/engine/target/`.
- `engine/Cargo.toml` — standalone crate (`edition = "2024"`, `publish = false`, static CRT release profile matching `ui/Cargo.toml`, deps: `image`, `jpeg-encoder`, `libm`, `rand`, `rayon`, `regex`, `serde`, `serde_json` with `preserve_order` and `float_roundtrip`, `flate2`, `sha1`, `sha2`, `toml`, `windows-sys` `0.101`).
- `engine/rust-toolchain.toml` — pinned to `1.96.0`, `x86_64-pc-windows-msvc` (copied from `ui/`).
- `engine/.cargo/config.toml` — `rustflags = ["-C", "target-feature=+crt-static"]` (copied from `ui/`).
- `engine/rustfmt.toml` — matches `ui/rustfmt.toml`.
- `engine/src/lib.rs` — module exports (`api`, `config`, `cover`, `encode`, `looks`, `lyrics`, `scenes`).
- `engine/src/main.rs` — CLI entry point: `waveform-engine [--root <dir>] <command> [request_file]`.
- `engine/src/config.rs` — port of `stviz/config.py` (`EXTS`, `defaults`, `merge`, `expand_tilde`, `real_path`, `norm_case`, `inside`, `replace_retry`, `write_atomic`, `load`, `look_names`, `made`, `world`).
- `engine/src/scenes.rs` — port of metadata/manifest/palette parts of `stviz/gl.py` (`ROLES`, `DISC`, `RINGS`, `RING_FX_DEFAULTS`, `palette_hex`, `hex_to_linear`, `scene_meta`, `disc_spec`, `checked_scene`, `manifest`, `check_scenes`, `hit_gain`, `song_gain`, `song_soft`).
- `engine/src/looks.rs` — port of `stviz/looks.py` + `saved_look` / `video_name` from `stviz/__main__.py`.
- `engine/src/encode.rs` — port of `stviz/encode.py` + `api.audio` (`which`, `audio_codec`, `duration`, `GPU_ENCODERS`, `gpu_encoder`, `video_args`, `describe`, `open_encoder`, `cut_audio_wav`).
- `engine/src/cover.rs` — port of `stviz/cover.py` (Oklab math, `crop`, `square`, `enlarge`, `sprite`, `hues`, `palette`, `emblem_palette`, `emblem`, `art`, `load`, `cover_art_cached`, `recolor`, `backdrop`, `stacked_bars`, `has_equalizer`, `meter_colors`, `tuning`, `recolored`, `framing`, `reacting`, `song_tuning`, `tune`, `look_colors`, `palette_hues`).
- `engine/src/lyrics.rs` — port of non-GL `stviz/lyrics.py` + metadata helpers from `stviz/timing.py` (`decode_text_any` with CP1252 high-byte table, `parse_lrc`, `editor_lines`, `checks_of`, `outs_of`, `written_lines`, `tag_text`, `written`, `is_lrc`, `is_auto`, `is_hand`, `rules_of`, `style_for`, `skip_parens`, `wanted`).
- `engine/src/api.rs` — JSON-lines API handlers for:
  - Implemented: `info`, `settings`, `covers`, `audio`, `colors`, `encoders`, `checks`.
  - Phase 2 adds `drops` and `timeline`. Phase 3 adds `still`, `stills` and `render`. Phase 4 adds `lyrics` and `speech`: every command is there.
- `engine/tests/parity_phase1.py` compares six commands with Python and runs the Rust-only `checks` command. Python exposes `api.checks()` as a function. Fixtures use temporary project copies, a synthetic WAV and an MP4 with a letterboxed first frame.
- Upstream already included the identical `shaders/scenes/astrolux.glsl` in v0.1.0.71. The local file and its modification time were preserved.
- `engine/src/growth.rs` — port of `stviz/growth.py`, Heartwood's memory of a whole song (2026-12-21). Its unit tests hold Python's values; `parity_frames.py --only heartwood` compares the pictures.
- `engine/src/wingbeat.rs` — port of `stviz/wingbeat.py`, the beats of Phoenix's wings (2026-12-22). Its unit tests hold Python's values; `parity_frames.py --only phoenix` compares the pictures.

## Reproduce the checks

Run from the project root in PowerShell with the project virtual environment prepared
and `ffmpeg` and `ffprobe` on PATH. Use a Visual Studio x64 Developer PowerShell if
the MSVC linker is unavailable in your normal terminal. The engine has its own lockfile.
Run Cargo from each crate directory so its static CRT settings apply.

```powershell
$env:Path = "$HOME\.cargo\bin;$env:Path"
Push-Location ui
cargo test --locked
Pop-Location

Push-Location engine
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo build --locked --examples
cargo test --locked
cargo test --locked --lib -- --ignored
Pop-Location

.\.venv\Scripts\python.exe engine\tests\parity_phase1.py
.\.venv\Scripts\python.exe engine\tests\parity_phase2.py
.\.venv\Scripts\python.exe engine\tests\parity_timeline.py
.\.venv\Scripts\python.exe engine\tests\parity_projection.py
.\.venv\Scripts\python.exe engine\tests\parity_effects.py
.\.venv\Scripts\python.exe engine\tests\parity_text.py
.\.venv\Scripts\python.exe engine\tests\parity_cover.py
.\.venv\Scripts\python.exe engine\tests\parity_shaders.py
.\.venv\Scripts\python.exe engine\tests\parity_frames.py
.\.venv\Scripts\python.exe engine\tests\parity_video.py
.\.venv\Scripts\python.exe engine\tests\parity_timing.py
.\.venv\Scripts\python.exe -m stviz.analyze --selftest
.\.venv\Scripts\python.exe tests\acceptance.py
.\.venv\Scripts\python.exe tests\api_test.py

# WaveForm.exe itself in place of the debug binary and of Python
.\build.ps1 -ExeOnly
$env:WAVEFORM_ENGINE = "$PWD\WaveForm.exe"
.\.venv\Scripts\python.exe tests\api_test.py
.\.venv\Scripts\python.exe engine\tests\parity_phase1.py
.\.venv\Scripts\python.exe engine\tests\parity_video.py
.\.venv\Scripts\python.exe engine\tests\parity_timing.py
Remove-Item Env:WAVEFORM_ENGINE
```

Each command should exit 0. The Phase 1 script runs the debug binary and prints
`PHASE 1 PARITY PASSED`. Phase 2 also needs the `levels` example and finishes with
`Level and drop editing parity passed`. The separate timeline comparison runs the
automatic finder in each engine and finishes with `TIMELINE PARITY PASSED`.
The projection test uses the [project example](../engine/examples/project.rs) and finishes
with `PROJECTION PARITY PASSED`. The effects test uses the `effects` example and finishes
with `EFFECTS PARITY PASSED`. The text test uses the `text` example and the fonts of Windows, and finishes with
`TEXT PARITY PASSED`. The cover test uses the `dress` example and finishes with
`COVER PARITY PASSED`. The shader test uses the `shaders` example, needs a graphics card with
OpenGL 3.3, as do the ignored Rust tests (one also needs ffmpeg), and finishes with `SHADER PARITY PASSED`. The frame test uses
the `frames` example and the graphics card, and finishes with `FRAME PARITY PASSED`. Add `--only voltage`
for the cases with that in their name, and `--keep <folder>` to save pairs to look at. The video test uses the engine's binary, the `flash`
example, ffmpeg and the graphics card, and finishes with `VIDEO PARITY PASSED`. `--only lane` runs one part, `--keep` works as above.
The timing test uses the engine's binary, the `timing` example, ffmpeg and, for listening, the voices that come with Windows. It finishes with `TIMING PARITY PASSED`. The examples are test drivers outside the desktop API.

## Phase-by-Phase Roadmap

1. **Phase 1 — Core and metadata API (verified on synthetic fixtures)**
   - Keep the checks above passing as later phases add commands.
2. **Phase 2 — Audio Analysis, Voltage, Badge, Mood (`timeline`, `drops`)**
   - The Rust analysis, Voltage, badge and mood modules are available for Phase 3.
   - Crates: `realfft` / `rustfft` + `rayon`.
   - Keep Python as oracle. Must pass `stviz/analyze.py --selftest` parity and `tools/drop_score.py` targets (from `CLAUDE.md`):
     - Source & 60 fps: 74/76 main drops with ring, ≤3 false rings, 12/15 soft drops.
     - 30 fps: 73/76 and 4.
     - Projection: 0 off the oracle at both rates; pinned 91 marks; 37/37 songs clean.
   - Both `timeline` and `drops` are available in `engine/src/api.rs`.
3. **Phase 3 — GPU Renderer, Text, Lyrics Overlay & Video Pipeline (`still`, `stills`, `render`; matches Python on synthetic songs)**
   - Port `stviz/gl.py`, `stviz/text.py`, `stviz/overlay.py`, GL parts of `stviz/lyrics.py`, `stviz/preview.py`, `stviz/pipeline.py`.
   - Crates: `glow` (already used by `ui/`) + headless WGL OpenGL 3.3 Core context (including `WF_PARTICLES` point pass, bloom pyramid, composite); `skrifa` for fonts.
   - Done. `preview strip`, `preview qa` and the other tools of `stviz/preview.py` stay in Python: the app does not use them.
   - Still to verify: real songs, when the owner asks for renders, and other graphics cards.
4. **Phase 4 — Lyric Auto-Timing (`lyrics`, `speech`; matches Python on a spoken recording)**
   - Done: all of `stviz/timing.py`, with **whisper.cpp** in place of `faster-whisper` / `ctranslate2`.
   - Done: listening on the graphics card, with the processor as the way out.
   - Still to verify: real songs, and AMD and Intel cards. The owner judges word times by ear.
5. **Phase 5 — Integration & Packaging (done)**
   - Done: see [Phase 5](#phase-5-the-desktop-app). Every command runs as `WaveForm.exe --engine <command>`, in the app's job objects.
   - Still to do: a release, when the owner asks for one.

## Rules & Technical Gotchas

### Repo Rules (`CLAUDE.md`)
- **Songs folder is read-only**: `%USERPROFILE%\Videos\StaticTrapeze Youtube`. Never write, rename, or delete anything there, and do not open its `.py` or `.md` files.
- **No renders unless the owner asks** ("Stop all generation" holds). Test stills and synthetic tests are fine.
- **Never delete or overwrite** videos, `*.look.json` sidecars, `looks.json`, or `user.json`. Run integration/parity tests on temp copies.
- **Public repo privacy**: never commit personal names, emails, user folder paths, songs, covers, renders, `private\`, `user.json`, `looks.json`, or `keys\`.
- **Do not commit, push, or run `release.ps1`** until explicitly requested or a milestone is complete and tested.
- **PowerShell 5.1**: avoid bash `&&` / `||`; use `;` and check `$LASTEXITCODE`.
- **Leave `shaders/scenes/astrolux.glsl` untouched**.

### Technical Gotchas Already Handled in Phase 1
- **Windows verbatim prefix**: `std::fs::canonicalize` returns `\\?\C:\...`. `config::strip_verbatim` strips it for JSON output, `inside()`, and `.cache/` / `.key` stamps.
- **Python `round()` semantics**: Python uses round-half-to-even; Phase 1 uses `f64::round_ties_even()` (matching `ui/src/colors.rs`).
- **TOML int vs float**: `config::toml_to_json` preserves integer (`gpu_qp`) vs float (`gpu_size`) types.
- **CP1252 decoding**: `lyrics::decode_text_any` includes the full 32-entry `0x80..=0x9F` CP1252 lookup table so smart quotes and dashes decode properly.
- **Static CRT**: both `ui/.cargo/config.toml` and `engine/.cargo/config.toml` set `-C target-feature=+crt-static`.
