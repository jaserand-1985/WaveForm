# WaveForm: plan for the Rust engine

> **Fork status** — Start with [the recovered Rust port handoff](RUST_PORT_HANDOFF.md) for the
> current crate, phase numbering, speech backend choice and remaining build checks. This earlier
> plan records the original design and parity criteria.

Written 2026-12-19 for the agents who port the engine, after the owner was shown what it would cost: "Ok ffmpeg and
glsl is fine, but lets try to rustify everything else. new branch. write the plan".

The work happens on the branch `rust-engine`, in its own worktree beside the project folder (`..\WaveForm-rust`).
Other sessions commit to `main` in the project folder all day, so this work never switches that folder's branch.
Start sessions for this work in the worktree. Read `CLAUDE.md` and `HANDOFF.md` first: their rules hold here. This
file covers the port only. Agents' memory notes are kept per folder, so notes made in the project folder do not show
up in the worktree: what this work needs from them is written here.

## 1. What changes, what stays

| Stays as it is | Why |
|---|---|
| `shaders\` (GLSL, 11,156 lines): not one character changes | They are the looks the owner approved. The Rust engine puts them together, compiles them and feeds them exactly as `stviz/gl.py` does. |
| ffmpeg and ffprobe, as child processes with the same arguments | The same decoding and the same videos: `stviz/encode.py`'s argument lists are copied as they are. |
| The app's screens, and the JSON-lines contract it speaks (`docs/UI_PLAN.md` section 3) | The app starts another program and talks to it the same way. |
| The owner's files: `config.toml`, `user.json`, `looks.json`, `state.json`, `palettes.json`, the `*.look.json` sidecars, `lyrics\` | Same names, keys and meaning. Every file an earlier version wrote still loads. |

| Goes | Becomes |
|---|---|
| `stviz\` (8,861 lines of Python on numpy, Pillow and moderngl) | Rust crates in `engine\` and one program, `waveform-engine.exe` |
| `tests\acceptance.py`, `tests\api_test.py` (1,740 lines) | Rust tests: `cargo test`, the GPU ones run on this machine, as now |
| `tools\*.py` (1,491 lines) | `waveform-engine dev <tool>` (decision 4 says which) |
| The bundled Python (85 MB unpacked), `requirements.txt`, `.venv` | nothing |
| faster-whisper and its Python packages, downloaded on request | `waveform-speech.exe`, downloaded on request; the model already downloaded stays in use (decision 1) |
| `Make Videos.bat` → `python -m stviz` | `Make Videos.bat` → `waveform-engine make`, with the same questions |

What the owner gets, measured on 2026-12-19 with the GPU to itself:

- No Python in the installer. ffmpeg (190 MB unpacked) stays, and is most of what is left.
- The engine starts at once. Python and the engine's imports take about 0.5 s in every engine process (the app keeps
  spare processes warm to hide it); a Rust program starts in milliseconds. Making the GL context and compiling the
  shaders (about 0.3 s for five scenes) is the driver's work and stays.
- One language and one build. The app and the engine can share code: the app's `colors.rs` repeats `cover.py`'s
  colour arithmetic by hand today; it will call the engine's own.
- Renders take as long as now. Python's own work is 0.7 to 0.9 ms a frame (`Engine.frame` at 64x36, where the GPU has
  almost nothing to do) plus 0.25 to 0.5 ms for the flash check. The GPU takes 9.2 ms a frame for Glasswing
  (`default_v4`), 12.0 ms for Voltage and 32.6 ms for Nebula at 2560x1440 with 4 samples, and x264 encodes about 50
  frames a second at 1440p (`PLAN.md`). Section 8 names the one change that could make renders on the graphics card's
  encoder about a tenth faster.
- A song's first analysis: 0.7 s for the 56 s synthetic song in Python today. It must not get slower.

Not part of this work: new looks, any change to what a video shows, new features, any change to what the drop finder
decides, any change to the app's screens beyond the words that name the engine. What Rust makes possible comes after
the switch, each on the owner's word (section 8).

## 2. Rules for this work

- `CLAUDE.md` holds whole. The rules this work can trip over: the songs folder is read-only and its `.py` and `.md`
  files are not opened; nothing renders unless the owner asks (stills, frames at test sizes, the tests and their
  synthetic songs are fine); videos, sidecars and `looks.json` are never deleted; while a render runs, no shader is
  edited.
- Commit only your own paths, never `git add -A`. Merge `main` into `rust-engine` at least once a day (section 6). No
  rebase and no force-push of the branch: a history rewrite needs the owner's yes.
- Until the switch, the Python engine on this branch is the reference. It is not changed here, except for
  `tools\parity\` (the dump script, which goes at the switch). Run it with the worktree's own `.venv`
  (`py -3.14 -m venv .venv`, then `pip install -r requirements.txt`), from PowerShell, as `CLAUDE.md` says.
- Reference data made from the owner's songs (`.cache\parity\`) never goes into git: the repository is public. Only
  synthetic data (the synthetic songs, generated pictures) is committed, as test fixtures.
- The worktree reads the owner's settings (drop lists, colours) only from the files `CLAUDE.md`'s drop-score command
  reads, and only reads them. It never writes into the project folder or into an installed copy.
- Each phase ends with its gate measured and written into section 11, then a commit and a push of the branch. The
  owner hears one line per phase.
- The switch (phase 7) is merged into `main` and released only on the owner's word: it changes every installed copy.

## 3. How it is built

```
engine\                        a Cargo workspace of its own until the switch, so main's changes to ui\ never conflict
  Cargo.toml, Cargo.lock
  rust-toolchain.toml          ui's channel
  .cargo\config.toml           the static C runtime, as ui's
  core\     waveform-core      no GPU and no processes: the analysis, frame math, settings, looks, colours, lyrics
  image\    waveform-image     pictures on the CPU: Pillow's operations, fonts, covers, title card, lyric pictures
  gpu\      waveform-gpu       OpenGL: the context, the frame, post, particles, the lyrics' pass, readback
  media\    waveform-media     ffmpeg and ffprobe as child processes
  cli\      waveform-engine    the program: api, preview, make, dev
  speech\   waveform-speech    Whisper (decision 1), built and shipped apart
  fixtures\                    synthetic reference data for the tests; nothing of the owner's
```

| Python | Rust |
|---|---|
| `analyze.py` | `core::analysis`: decode (through `media`), listen, the drum hits, beats, the drop finder with its rule switches, `drop_part`, `project`, events, frame math, `synth_song`, the selftest |
| `badge.py`, `mood.py`, `voltage.py` | `core::badge`, `core::mood`, `core::voltage` |
| `preview.py`'s cache | `core::cache`: what was heard, and each drop part, on disk (its own format and folder, `.cache\analysis-rs\`) |
| `config.py`, `looks.py` | `core::config`, `core::looks` |
| `gl.py` without its GL calls | `core::motion` (hit table, kick push, `hits_at`, wind-up, clocks, `hit_gain`, `song_gain`, `song_soft`, disc radius) and `core::scenes` (meta, manifest, roles, palettes, `check_scenes`) |
| `lyrics.py` (reading LRC), `timing.py` (matching, writing LRC) | `core::lyrics`, `core::timing` |
| `cover.py`, `text.py`, `overlay.py`, `lyrics.py`'s pictures | `image::{pil, cover, text, title, lyric}` |
| `gl.py`'s GL, `lyrics.py`'s `bind` | `gpu::{context, engine, post, lyrics}` |
| `encode.py`, every ffmpeg and ffprobe call | `media` |
| `pipeline.py`, `__main__.py`, `api.py`, `preview.py`'s commands | `cli::{pipeline, make, api, preview}` |
| `timing.py`'s listening (faster-whisper) | `speech` |
| `tools\*.py` | `cli::dev` |

The program:

```
waveform-engine api <command>      what `python -m stviz.api <command>` does: the same requests, lines and exit codes
waveform-engine preview <command>  what `python -m stviz.preview` does: every command and option
waveform-engine make [options]     the runner (`python -m stviz`): the same questions and the same flags
waveform-engine dev <tool>         checks, selftest, timing-selfcheck, drop-score, drop-rules, drop-reel, encoder-check,
                                   plan-looks, replan-looks, all-visuals, app-icon, synth-song, dump, compare
```

Decisions made here:

- The engine stays a child process of the app. Stop ends it and its ffmpeg through the Job Object, and a crash in the
  graphics driver takes down only the engine. Only the program `engine.rs` starts changes.
- OpenGL through `glow` (the GL crate eframe already uses), on a context made the way moderngl's glcontext makes one on
  Windows: a hidden window, WGL, a core 3.3 or later context (`windows-sys`, which the app already uses). The shader
  text is put together exactly as `gl.py` does it (`common.glsl`, the scene, `_VERT`, `_POINT_VERT`, `_FOOT`, the same
  defines). Uniforms are set by name and skipped when the compiler took them out (`gl._set`); arrays are cut to the
  length the program reports. Textures, formats, filters, blending and the readback are as `gl.py` has them.
- Numbers: plain vectors and a small 2-D array type, no BLAS. FFT with `realfft`. Threads with `rayon`, never more
  than `_workers` allows (half the processors: a render may be running).
- Pictures: the `png` and `image` crates for files; Pillow's own operations are ported (4.4), not approximated.
- Text: fonts read and drawn in Rust (`skrifa` for outlines, the font's tables and variable-font instances; a coverage
  rasterizer such as `zeno`), laid out exactly as `text.py` lays it out.
- Files: `serde_json` keeping key order, with Python's layout where Python sets one (`indent=1` for `user.json` and
  `looks.json`); `toml` for `config.toml`. Every write as `config.write_atomic` does it: a temp file, flushed to disk,
  renamed over the old one, retried 20 times 50 ms apart while Windows refuses.
- Failures: a wrong request exits 2 with `{"event":"error","message"}`, as now. A panic or a crash in a driver writes
  where it happened to stderr (what `faulthandler` does today), which the app keeps in `engine.log`.
- Crate versions are checked with `cargo search` when a crate is added. On 2026-12-19: glow 0.18, realfft 3.5,
  rayon 1.12, image 0.25, png 0.18, skrifa 0.50, half 2.7, toml 1.2, serde_json 1.0, ct2rs 0.12, tokenizers 1.0.

Where it runs from:

- In development: `engine\target\release\waveform-engine.exe`, with the project folder as its working directory. It
  finds `shaders\`, `assets\`, `config.toml` and `palettes.json` there or beside itself, as `stviz` finds `ROOT`.
- From phase 5, `WAVEFORM_ENGINE=rust` (development only) makes the app start the Rust engine instead of Python, so
  the two can be tried in the real app. From the switch it is the only engine.
- An installed copy: `waveform-engine.exe` beside `WaveForm.exe`, `runtime\ffmpeg\` as now, no `runtime\python\` and
  no `stviz\`.

## 4. The same results

### 4.1 Why not the same bits

numpy's own results already differ from one machine to another: it picks its SIMD code and its OpenBLAS kernels by
processor, sums in its own pairwise order, and its FFT (pocketfft) rounds its own way. A Rust engine cannot reproduce
those bits and does not need to. It must take the same decisions, and its numbers must stay inside the tolerances
below.

### 4.2 Tolerances

| What | Must be |
|---|---|
| Drops: the events (start and end frame, main or soft) at 60 and 30 fps, the rings, the ring rows of the hit table, `found` (ticks, kinds, confidence) and `exact` | identical on every song |
| Drum hits, onsets, loud sections: their number and ticks | identical |
| The drop-score report (source, 60 fps, 30 fps, approval, pinned) | the same numbers and lists: `--compare` across the two engines shows no change |
| Frame math (`frame_of`, `frame_at`, `ms_of`, `last_start`) | identical (integer oracles, as in the selftest) |
| Curves: the scalars (0..1), badge motion, kick push, wind-up, clocks, Voltage's table | within 2e-4; `flow` within 1e-5 of its value |
| Spectrum slab (bytes) | within 1, in at most 0.1 % of the entries |
| Waveform (`wave()`) | within 1e-6, or the zero crossing it holds still on moved by one sample, in at most 0.1 % of the frames |
| Hit strengths, beat offsets, kick weights | within 1e-4, and every decision taken on them identical |
| Mood measures, `song_gain`, `song_soft` | within 1e-6 of their value |
| A song's five colours from its cover, with every palette source | the same hex |
| Pictures on the CPU: the square, the enlarged cover, the sprite, the backdrop, the recoloured badge, the title card, the lyric pictures | each channel within 2 of 255, the mean difference under 0.25 |
| Text | every glyph's position within 1/64 px; coverage within 1/255 on average |
| Frames: every visual at calm, groove and drop on three songs with ring and cover; strips of 16 frames 1/60 s apart over a drop for five looks, a particle look and a feedback scene among them | PSNR 45 dB or more against Python's, and no pixel off by more than 8 of 255 outside the cases explained in section 11 |
| `preview qa` (flash, over, dark, fog, jump, drop/x) | within 0.05 |
| Lyric timing (phase 6) | the same words heard; word times within 20 ms for 99 % of the words; the LRC files otherwise identical |
| JSON files written | the same keys, values and order; numbers may be written differently (`1e-05`, `1e-5`) |

A tolerance here is a first guess. Phase 1 measures how far apart the two engines really are, and a tolerance that
changes is written into section 11 with the reason. A difference outside them is found, explained and fixed, not
waved through. Where a drop or a hit comes out differently because a value sits on a threshold, inside the rounding
noise, numpy's precision is copied at that spot. If that cannot settle it, the owner gets the song, both times and one
line, and decides by ear (they hear 0.1 s).

### 4.3 The harness

- `tools\parity\dump.py` (Python, this branch only) writes what the Python engine works out for a song, or for the
  synthetic songs, into `.cache\parity\<song>\python\`: what was heard, the drop parts, Features at 60 and 30 fps, the
  hit table, kick push, badge motion, clocks, Voltage's table, the mood, the pictures `dress` makes, the palettes, the
  uniforms and textures of chosen frames, and those frames. Raw little-endian arrays and a JSON index. It hooks into
  `stviz` from outside (wrapping `gl._set` and the texture writes) and changes nothing in it.
- `waveform-engine dev dump` writes the same for the Rust engine, into `...\rust\`.
- `waveform-engine dev compare <a> <b>` checks every item against 4.2, prints one line per item, the worst first, and
  exits 1 if any is outside.
- The synthetic songs' reference data is committed in `engine\fixtures\` (made once with `dump.py`), so `cargo test`
  checks Python's numbers on any machine, CI included, without Python.
- A frame is first rendered by the Rust GPU stage from the inputs Python handed the GPU, then from Rust's own
  analysis: a GPU difference and an analysis difference are told apart.

### 4.4 What to copy exactly

numpy:

- Types: which arrays are float32 and which float64, and NumPy 2's promotion (a Python float keeps a float32 array
  float32; a NumPy float64 scalar makes the result float64). `_env_line` shows how much this matters: it already
  copies numpy's rounding step by step.
- Reductions: sums and means along a contiguous axis in numpy's pairwise order (blocks of 8, split above 128
  elements), along other axes in numpy's order. `percentile` (linear), `median`, `rint` and Python's `round` (halves to
  even), `int()` (toward zero), `argmax` and `argmin` (the first), stable sorts where the code asks for them,
  `searchsorted`'s sides, `interp`, `convolve`'s modes, `pad`'s modes, `hanning`, `geomspace` and `linspace` (end
  points set exactly), `rfftfreq`.
- Random numbers: PCG64 seeded through SeedSequence, `integers` (numpy's own method for each integer width, its
  32-bit buffering included) and `uniform` (53-bit doubles), checked against numpy for each seed the engine uses: the
  64x64x64 noise texture (`gl.py`, seed 7, 1 MiB compared byte for byte), mood's 300 windows (seed 0), Voltage's arcs
  (seeds from 734).
- The analysis cache keeps the PCM and its low-passed copy as float16, and the waveform is drawn from that copy, also
  on the first run (`preview.heard`). Rust rounds to float16 the same way (to nearest, ties to even: the `half` crate).

Pillow:

- LANCZOS and BOX resizing as `Resample.c` does them: separable, its kernel support and normalisation, 8-bit rounding
  between the passes, RGBA premultiplied first (as `Image.resize` does).
- GaussianBlur as Pillow does it: three passes of an extended box blur with a fractional radius (`BoxBlur.c`), not a
  true Gaussian.
- `convert` from RGB to L with Pillow's integer weights; RGBA flattened on black with `alpha_composite`; `paste` with
  a mask; `crop` beyond the picture's edge.
- Text as Pillow and FreeType draw it: each advance exactly as Pillow's `getlength` gives it at the layout size
  (FreeType's hinted advance: find out whether it comes in whole pixels, and match it), glyphs placed at fractional
  positions, variable-font instances by name (`set_variation_by_name`). The kerning stays `text.py`'s own (the GPOS
  pair adjustments of the "kern" feature), not full shaping. Shaping can come later (section 8).

## 5. Order of work, and how to know each step is done

Once phase 1 is done, phases 2, 3 and 4 can run side by side in separate sessions: the dumps decouple them (phase 4
renders from Python's dumped analysis until phase 2 is done).

### Phase 0: set-up (half a session)

- The worktree and the branch: made on 2026-12-19 (`..\WaveForm-rust`, `rust-engine` from `37263b6`).
- `engine\` with its crates empty but building; `engine\target\` in `.gitignore`; the worktree's `.venv`.
- CI: a job for `engine\` (`cargo test`, `cargo clippy -- -D warnings`) on pushes to `rust-engine`.
- With the owner's yes, one line in `main`'s `CLAUDE.md`: the engine is being ported on `rust-engine`; changes to
  `stviz\` on main are fine and get a row in this file's ledger (section 6).

*Done when* `cargo test` passes in `engine\`, here and in CI.

### Phase 1: the spike: go on, or stop (1 to 2 sessions)

1. GPU. The WGL context and `glow`. From the uniforms and textures Python handed the GPU for one frame (dumped), the
   same frame of four looks: Glasswing (the badge's light), Nebula (a world), Magnetar (particles) and `_smoke` (the
   only feedback scenes are hidden ones), at 1280x720 with 4 samples, through bloom and the composite; compared with
   Python's frames.
2. Random numbers. numpy's generator, as far as the engine uses it; the noise texture compared byte for byte.
3. The analysis' first stage on every song: the decode (ffmpeg's bytes, identical), both STFTs, the band matrix and
   the band levels. How far they are from numpy's, and how close any of them comes to a threshold of the drop finder.
4. Start-up, and CPU time a frame, against section 1's numbers.

*Done when* the frames are identical or within 50 dB (the same inputs on the same driver), the noise texture is
identical, the STFTs are within 1e-5 of numpy's, and the owner has had one line: go on, or stop. A stop leaves `main`
as it was.

### Phase 2: the analysis (4 to 7 sessions)

`analyze.py`, `badge.py`, `mood.py`, `voltage.py` and the cache. `dev selftest`: the Python selftest's checks, the
frame oracles among them. `dev drop-score` and `dev drop-rules`, with the Python tools' options and the same JSON
report, so `--compare` compares a run of one engine with a run of the other.

*Done when* `dev selftest` passes, and on every song, with the frozen labels and both song folders (`CLAUDE.md`'s
command), the Rust drop-score report is the same as Python's: source and 60 fps 74 of 76 main drops with the ring,
3 false rings or fewer, 12 of 15 soft drops; 30 fps 73 of 76 and 4; projection 0 off the oracle at both rates; pinned
91 marks, 37 of 37 songs clean; approval 37 of 37 the same. Every other analysis row of 4.2 holds on every song at 60
and 30 fps, and a first analysis takes no longer than Python's.

### Phase 3: pictures on the CPU (3 to 4 sessions)

Pillow's operations (4.4). `cover.py`: crop, square, enlarge, sprite, hues and palette, Oklab, recolour, backdrop, the
badge, `dress` and its memo, a song's own colours. `text.py`, `overlay.py`, the CPU half of `lyrics.py`, `config.py`,
`looks.py`, the scenes' meta, the manifest, the palettes, `check_scenes`.

*Done when* 4.2's picture and text rows hold for every song's cover with every palette source and badge choice, for
every song's title card and for the lyric pictures in every style; `dev checks` says what `api.checks()` says; and the
look picker, handed the same random draws, picks the same looks.

### Phase 4: the GPU engine and the preview tool (2 to 4 sessions)

`gl.py` whole: the hit table, kick push, wind-up, clocks, the disc, the house reactions and post settings, particles,
feedback scenes, soft rise, ring hold, the lyrics' final pass. `preview`, with every command and option.

*Done when* every scene file compiles (the `_` ones too) and 4.2's frame rows hold: every visual at calm, groove and
drop on three songs; the strips; `matrix` for three looks; `preview qa` within 0.05 on two songs for five looks; and
`bench` is no slower than Python's.

### Phase 5: the render pipeline, the API and the runner (3 to 4 sessions)

`encode.py`; `pipeline.py` (fades, the title card, lyrics, the flash check, the graphics card's encoder and its fall
back to the CPU, the sidecar); `__main__.py` (`make`); `api.py`: every command, the stills lane's warm-up and its rules
for reading, the estimates.

*Done when*:

- `tests\api_test.py`, ported to a Rust test that drives `waveform-engine.exe` the way the app does, passes;
- the app's `cargo test -- --ignored` passes with `WAVEFORM_ENGINE=rust`;
- the synthetic songs those tests render at draft (their own renders, into a temp folder) give the same `look` events,
  and frames within 4.2, from both engines;
- the app, driven through its real buttons (`main.rs` `mod screen`), works on the Rust engine: the songs and their
  covers, the gallery's stills, Drops, Colors, the lyrics editor, a draft render of a synthetic song, a failing song,
  and Stop (no `waveform-engine.exe` or `ffmpeg.exe` left behind).

Then the owner is asked decision 3.

### Phase 6: lyric timing (2 to 4 sessions)

Decision 1 sets the route; the default is CTranslate2 through `ct2rs`, the library faster-whisper runs on. Phase 6
starts with its own spike: `ct2rs` built here, its Whisper loading the model already downloaded, one song heard.

`waveform-speech.exe`: ffmpeg's 16 kHz decode as now; faster-whisper's log-mel features; the part of faster-whisper's
`transcribe` that `timing.py` uses (beam 5, word times, no VAD, no conditioning on the text before, the language
detected on 4 segments); `find_alignment` and its word merging; `place()`'s alignment of a written line. It answers the
engine in JSON lines. `timing.py`'s own logic (matching, filling, doubts, writing the LRC) lives in `core::timing`.

Shipping, as the speech packages ship now: not in the installer. It is built under its own tag (`speech-v<N>`) and
published as a release asset; its SHA-256 is pinned in the engine's source, as the wheels' are today; it is downloaded
with the model, on request, into `%LOCALAPPDATA%\WaveForm\speech`. The model files already there are used as they are.
The new version deletes the old `packages-cp314` folder (the app downloaded it; it is not the owner's).

*Done when* `dev timing-selfcheck` passes (`python -m stviz.timing`'s checks), and on every song with lyrics in its
tags, the words heard and the times placed are within 4.2 of faster-whisper's.

### Phase 7: the switch (1 to 2 sessions)

- The app. `engine.rs` finds `waveform-engine.exe`, and the problems view names it. `cache.rs` keys stills on the
  engine's version instead of the times of `badge.py` and `cover.py`, and takes `ANALYSIS_V` from `waveform-core`
  (no test needed to keep two numbers equal). `colors.rs` calls `waveform-core`'s colour arithmetic instead of
  repeating it. The ignored tests make their synthetic songs with `dev synth-song`. Whether `ui\` joins the engine's
  workspace is decided here.
- Build and release. `build.ps1` builds `engine\` and stages `waveform-engine.exe`; the embeddable Python, pip and the
  Python probe go (the probe becomes `waveform-engine.exe api info` with the bundled ffmpeg). `release.ps1` runs the
  Rust acceptance (GPU, on this machine) in place of `tests\acceptance.py`, and its check for ignored files covers
  `shaders` and `assets`. CI's engine job and the release workflow lose Python.
- The installer. `[InstallDelete]` already replaces `stviz\` and `runtime\` whole. `CloseApplicationsFilter` adds
  `waveform-engine.exe` and keeps `python.exe` (an upgrade from a Python version runs while one may be open).
  `[UninstallDelete]` loses its Python lines.
- An upgrade from 0.1.0.70, tried on a copy in a temp profile: settings, looks, drop lists, lyrics, colours and videos
  all still there and in use; the stills made again once (a new analysis version).
- The docs, in the same change: `CLAUDE.md` (Tools), `HANDOFF.md` (a new top section, and Commands),
  `docs\SCENES.md` (the workflow's commands; "A look that needs a memory" becomes a Rust module),
  `.claude\agents\art-director.md`, `docs\UI_PLAN.md` section 3, `README.md`, `THIRD-PARTY-NOTICES.md` (Python, numpy,
  Pillow and moderngl out; the Rust crates in; CTranslate2 and Intel's libraries for the speech helper).
- Removed: `stviz\`, `tests\*.py`, `tools\*.py`, `tools\parity\`, `requirements.txt`. `Make Videos.bat` starts
  `waveform-engine make`.

*Done when* all of that is checked and the owner says merge. A release follows when they ask for one.

## 6. Keeping up with main

`stviz\` had 27 commits from 2026-12-12 to 2026-12-19, 8 of them in the last five days. Every change to the Python
engine made on `main` after the branch point is ported before the switch.

- Merge `main` into `rust-engine` at least once a day. Conflicts should be rare: the port adds files and leaves
  main's alone.
- Each change on `main` to `stviz\`, `tests\` or `tools\` gets a row below, and a Rust port with its check. A change
  to `shaders\` needs nothing, unless it adds a uniform, a texture or a meta key the engine reads (in `common.glsl`,
  in `"post"`, or a new engine key such as `ring_hold` was): then the Rust engine supplies it.
- The reference is `stviz\` as it is on this branch after the last merge.

| main commit | What changed in the engine | Ported in | Checked |
|---|---|---|---|
| `37263b6` (the branch point) | | | |

## 7. Risks

| Risk | What is done about it |
|---|---|
| A drop or a hit comes out differently (a value on a threshold) | The harness checks every song at both rates; numpy's precision is copied at that spot; otherwise the owner hears both (4.2). |
| `main` keeps changing the engine | The ledger and the daily merge (section 6); decision 2. |
| Covers, text or lyric pictures look different | Pillow's and FreeType's own rules are ported (4.4) and measured on every song. Only a difference that shows goes to the owner, as stills side by side. |
| The GL context is not moderngl's (version, profile, defaults) | Phase 1 renders the same frames from the same inputs before anything else is ported. |
| The speech helper does not build (CMake, C++, Intel's libraries) or hears differently | Phase 6 starts with its own spike; candle is the fallback (decision 1). |
| Work on looks stalls while the tools change | The commands keep their shape (`preview still <look> --at drop`); the docs change in the same commit as the switch; until then the Python tools work on main as always. Study scripts that import `stviz` (agents' own, in `previews\wip` and the design skills) read `dev dump` instead. |
| The upgrade of installed copies loses something | Phase 7's upgrade test on a copy. The owner's files are read and written as before. |
| A bug Python did not have | The acceptance and API suites are ported whole before the switch and run before every release, as now. |

## 8. After the switch, each only on the owner's word

- Read back each frame while the next one renders (two pixel buffers), and run the flash check beside the encoder:
  renders on the graphics card's encoder could get about a tenth faster.
- Stills made in the app's own process: no lane processes to keep warm.
- The app and the engine sharing the requests and events of `docs/UI_PLAN.md` section 3 as Rust types.
- Full text shaping (harfrust): ligatures, and scripts whose letters join. It would change the lyrics' look a little:
  stills first.
- A look playing live in the app (its window is OpenGL too).
- On a laptop, the separate graphics card preferred (`NvOptimusEnablement`, `AmdPowerXpressRequestHighPerformance`).

## 9. Decisions for the owner

The defaults hold until the owner says otherwise.

1. **Lyric timing.** (a) CTranslate2 through Rust (`ct2rs`): the model files already downloaded and the same
   arithmetic as now, so the same times; C++ inside, as ffmpeg is; a separate download of tens of MB, as the speech
   packages are now. (b) candle: Rust all through; slower on the CPU, a new 1.6 GB model to download (candle cannot
   read CTranslate2's), and the times checked again by ear. whisper.cpp was looked at too: C++ as well, a new model,
   and no ready way to align a written line. **Default (a).**
2. **Pause engine changes on `main` while the port runs?** **Default no:** they are ported as they come, which costs
   time.
3. **A real song at draft by both engines** (a render), compared frame by frame: asked when phase 5 is done.
4. **Tools.** Ported: `drop_score`, `drop_rules`, `drop_reel`, `encoder_check`, `plan_looks`, `replan_looks`,
   `all_visuals`, `app_icon`. Retired: `phone_clips` ("no more sends"), `verify_batch` (a one-off), `batch_sheet`,
   `plan_sheet` and `circle_sheet` (`preview sheet` and `catalog` do their work). **Default as listed.**
5. **Merging and releasing the switch:** on their word.

## 10. Commands, before and after

| Today | After the switch |
|---|---|
| `python -m stviz.analyze --selftest` | `waveform-engine dev selftest` |
| `python tests\acceptance.py` | `cargo test --release -- --include-ignored` in `engine\` (the GPU tests run on this machine, not in CI) |
| `python tests\api_test.py` | `cargo test --release --test api -- --ignored` in `engine\` |
| `python tools\drop_score.py --songs A --songs B --labels L --compare C` | `waveform-engine dev drop-score`, with the same options |
| `python -m stviz.api info` | `waveform-engine api info` |
| `python -m stviz.preview still <look> --song <song> --at drop --out x.png` | `waveform-engine preview still <look> --song <song> --at drop --out x.png` |
| `python -m stviz.preview qa --scenes <look> --where 3` | `waveform-engine preview qa --scenes <look> --where 3` |
| `python -c "from stviz import gl; print(gl.check_scenes())"` | `waveform-engine dev checks` |
| `python -m stviz --songs <song> --quality draft --keep-look` | `waveform-engine make --songs <song> --quality draft --keep-look` |

## 11. Effort and status

| Phase | Sessions (estimate) | Status |
|---|---|---|
| 0 Set-up | half | The branch and the worktree made, 2026-12-19 |
| 1 Spike | 1 to 2 | |
| 2 Analysis | 4 to 7 | |
| 3 Pictures | 3 to 4 | |
| 4 GPU and preview | 2 to 4 | |
| 5 Pipeline, API, runner | 3 to 4 | |
| 6 Lyric timing | 2 to 4 | |
| 7 Switch | 1 to 2 | |
| All | 16 to 27 | |

The analysis is the long pole: the drop finder's numbers must hold to the last drop. Tolerances changed, differences
explained, and each gate's measurements go here as the phases are done.
