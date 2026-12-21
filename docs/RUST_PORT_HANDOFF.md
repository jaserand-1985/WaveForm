# Rust Engine Port Handoff (2026-12-21)

**Phase 2 is in progress.** The Rust CLI supports manual drop editing. Work on automatic detection and the desktop timeline continues below.

## Start here on the fork

Use the `rust-engine` branch of [jaserand-1985/WaveForm](https://github.com/jaserand-1985/WaveForm/tree/rust-engine).
The draft was recovered from a checkout of `37263b6` and saved in `c61d3e5` after bringing in
upstream v0.1.0.71 and the previous port plan. In the recovery checkout, `origin` still names
the upstream project and `fork` names the writable repository. Check `git remote -v` in a fresh clone.

The [earlier plan](RUST_PORT_PLAN.md) describes a separate worktree, multiple crates, an eight-phase
schedule and a CTranslate2 speech helper. This handoff uses the later five-phase proposal and the
single crate actually on disk. The owner selected **whisper.cpp without Python** for lyric timing.
Use the earlier plan's parity criteria alongside this roadmap. No speech backend has been ported yet.
The [desktop request flow](AUTHENTICATION.md) still goes through Python.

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
- All 20 Rust engine unit tests, formatting, strict Clippy and the Python analysis self-test passed.
- **Next implementation work** includes the 240 Hz picture-hit detector,
  section and drop selection, event projection, and assembling `timeline`. Badge motion,
  Voltage and mood remain open. The 37-song benchmark needs the original media, frozen labels
  and a native finder to score. The synthetic tests exercise the components listed above.

### Phase 1 results

The [Rust CLI](../engine/src/main.rs) builds on Windows x64. It remains separate from the
desktop app. The UI, Python reference engine, shaders, installer and release workflows are unchanged.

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
- Keep `ui/`, `stviz/`, `build.ps1`, and `.github/workflows/` untouched and green until Phase 5 integration.
- Base commit: `37263b6` (`Release v0.1.0.70: Gargantua and Eclipse II`).

## Where Things Stand

### Toolchain (installed on this machine)
- `rustup` `1.29.3` installed via `winget` (`%USERPROFILE%\.cargo\bin\rustup.exe`).
- Rust `1.96.0-x86_64-pc-windows-msvc` with Clippy and rustfmt.
- Visual Studio Community 2026, MSVC `14.52.37025` and Windows 11 SDK `10.0.28000.0`. The SDK installation resolved `LNK1181` for `kernel32.lib`.

### Recovered files

- `.gitignore` — added `/engine/target/`.
- `engine/Cargo.toml` — standalone crate (`edition = "2024"`, `publish = false`, static CRT release profile matching `ui/Cargo.toml`, deps: `image`, `jpeg-encoder`, `libm`, `rand`, `rayon`, `regex`, `serde`, `serde_json` with `preserve_order`, `sha1`, `toml`, `windows-sys` `0.101`).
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
  - Phase 2 adds `drops`. Deferred commands are `timeline`, `still`, `stills`, `render`, `lyrics` and `speech`.
  - Note: `preflight()` inside `api.rs` has a `// Phase 3: OpenGL 3.3 probe.` placeholder comment.
- `engine/tests/parity_phase1.py` compares six commands with Python and runs the Rust-only `checks` command. Python exposes `api.checks()` as a function. Fixtures use temporary project copies, a synthetic WAV and an MP4 with a letterboxed first frame.
- Upstream already included the identical `shaders/scenes/astrolux.glsl` in v0.1.0.71. The local file and its modification time were preserved.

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
cargo build --locked --example levels
cargo test --locked
Pop-Location

.\.venv\Scripts\python.exe engine\tests\parity_phase1.py
.\.venv\Scripts\python.exe engine\tests\parity_phase2.py
.\.venv\Scripts\python.exe -m stviz.analyze --selftest
.\.venv\Scripts\python.exe tests\acceptance.py
.\.venv\Scripts\python.exe tests\api_test.py
```

Each command should exit 0. The Phase 1 script runs the debug binary and prints
`PHASE 1 PARITY PASSED`. Phase 2 also needs the `levels` example and finishes with
`Level and drop editing parity passed`. The Python self-test exercises its automatic
finder separately. The Rust finder is still in development.

## Phase-by-Phase Roadmap

1. **Phase 1 — Core and metadata API (verified on synthetic fixtures)**
   - Keep the checks above passing as later phases add commands. The OpenGL preflight probe
     belongs to Phase 3. The app continues to invoke Python until integration.
2. **Phase 2 — Audio Analysis, Voltage, Badge, Mood (`timeline`, `drops`)**
   - Port `stviz/analyze.py`, `stviz/voltage.py`, `stviz/badge.py`, `stviz/mood.py`.
   - Crates: `realfft` / `rustfft` + `rayon`.
   - Keep Python as oracle. Must pass `stviz/analyze.py --selftest` parity and `tools/drop_score.py` targets (from `CLAUDE.md`):
     - Source & 60 fps: 74/76 main drops with ring, ≤3 false rings, 12/15 soft drops.
     - 30 fps: 73/76 and 4.
     - Projection: 0 off the oracle at both rates; pinned 91 marks; 37/37 songs clean.
   - Expose `timeline` and `drops` in `engine/src/api.rs`.
3. **Phase 3 — GPU Renderer, Text, Lyrics Overlay & Video Pipeline (`still`, `stills`, `render`)**
   - Port `stviz/gl.py`, `stviz/text.py`, `stviz/overlay.py`, GL parts of `stviz/lyrics.py`, `stviz/preview.py`, `stviz/pipeline.py`.
   - Crates: `glow` (already used by `ui/`) + headless WGL OpenGL 3.3 Core context (including `WF_PARTICLES` point pass, bloom pyramid, composite); `cosmic-text` or `rustybuzz` + `swash` for variable-font kerning/fallback (replacing manual GPOS parsing in `text.py`).
   - Add the OpenGL 3.3 probe to `api::preflight()`.
   - Verify visual parity against Python stills across scenes & palettes, `preview qa` flash limit (≤3 flashes/s over a quarter of the frame), and `tests/acceptance.py` equivalence.
4. **Phase 4 — Lyric Auto-Timing (`lyrics`, `speech`)**
   - Port `stviz/timing.py` replacing `faster-whisper` / `ctranslate2` with **`whisper.cpp`** (`whisper-rs` or on-demand `whisper-cli.exe` + GGML `large-v3-turbo` model downloaded on demand to `%LOCALAPPDATA%\WaveForm\speech`, SHA-256 verified before use).
   - Port `match()`, `fill()`, `doubts()`, `hand_lrc()`, `carry_times()`, `prepare()`, and `stviz/timing.py`'s self-check.
5. **Phase 5 — Integration & Packaging**
   - Wire `engine` into `ui/` (Cargo workspace or path dependency): call fast read/edit commands directly in-process, and keep **process isolation** for `render` (and optionally `stills`) via `WaveForm.exe --worker render` inside the existing Windows Job Object so Stop cleanly kills `ffmpeg` and GPU driver crashes stay isolated.
   - Remove embedded Python and Python wheels from `build.ps1` and `installer/WaveForm.iss` (bundle only `WaveForm.exe`, `shaders/`, `assets/`, `ffmpeg.exe`, `ffprobe.exe`).
   - Update `.github/workflows/ci.yml` and `.github/workflows/release.yml`; keep the static CRT check and `--self-check`.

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
