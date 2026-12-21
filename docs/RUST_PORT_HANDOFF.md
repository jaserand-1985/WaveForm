# Rust Engine Port Handoff (2026-12-20)

Handoff note for reviewing Phase 1 and continuing the incremental port of `stviz/` (Python) to Rust.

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

### Recovery review

- Matched the settings code in the supplied chat excerpt to [api.rs](../engine/src/api.rs).
  The UI, installer, Python engine and release workflow are unchanged by the port.
- Cargo 1.96.0 recognized the library and binary via `cargo metadata --no-deps --format-version 1`.
  Stable rustfmt parsed the sources and reported formatting differences. The pinned toolchain lacks rustfmt here.
  Parsing does not establish that the crate builds.
- Running `cargo test --locked --offline update::` in `ui/` after `vcvars64.bat` failed with
  `LNK1181` for `kernel32.lib`. The SDK is still required. Rust tests, Clippy and comparisons
  against the Rust executable are pending.
- Python scene and configuration checks passed. With temporary synthetic media, Python answered
  `info`, `settings`, `covers` (cold and cached), `audio`, `colors` and `encoders`. The extracted
  WAV was 3.5 seconds at 48 kHz, stereo. These are Python baseline results only.
- The [parity script](../engine/tests/parity_phase1.py) now keeps the gradient within the byte range,
  checks each settings path against its own fixture directory, sends an explicit empty JSON object
  for Python's encoder probe and rejects mismatched palette lengths.
- Review [`run_with_timeout`](../engine/src/encode.rs) before diagnosing cover differences. It waits for
  the child to exit before draining stdout and stderr. Large FFmpeg image output can fill the pipe
  and stall until timeout. [`cover::art`](../engine/src/cover.rs) can then fall back to the emblem.
  Test with output larger than the pipe and check the actual cover image.

## Objective & Owner Decisions

- Port the Python visualizer engine (`stviz/`, ~7.7k LOC) into a standalone Rust crate at `engine/` (`waveform-engine` lib + CLI binary) that implements `stviz/api.py`'s JSON-lines stdin/stdout contract.
- Keep all GLSL visuals (`shaders/`) and bundled `ffmpeg` / `ffprobe` as-is.
- Port `stviz/timing.py` using **`whisper.cpp`** (zero Python required).
- Keep `ui/`, `stviz/`, `build.ps1`, and `.github/workflows/` untouched and green until Phase 5 integration.
- Base commit: `37263b6` (`Release v0.1.0.70: Gargantua and Eclipse II`).

## Where Things Stand

### Toolchain (installed on this machine)
- `rustup` `1.29.3` installed via `winget` (`%USERPROFILE%\.cargo\bin\rustup.exe`).
- Rust `1.96.0-x86_64-pc-windows-msvc` + `clippy` installed (matches `ui/rust-toolchain.toml`).

### Recovered files

- `.gitignore` — added `/engine/target/`.
- `engine/Cargo.toml` — standalone crate (`edition = "2024"`, `publish = false`, static CRT release profile matching `ui/Cargo.toml`, deps: `image`, `libm`, `rand`, `rayon`, `regex`, `serde`, `serde_json` with `preserve_order`, `sha1`, `toml`, `windows-sys` `0.101`).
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
  - Deferred (return exit code `2` with `"command '<cmd>' is not yet ported to Rust"`): `timeline`, `drops`, `still`, `stills`, `render`, `lyrics`, `speech`.
  - Note: `preflight()` inside `api.rs` has a `// Phase 3: OpenGL 3.3 probe.` placeholder comment.
- `engine/tests/parity_phase1.py` compares six commands with Python and runs the Rust-only `checks` command. Python exposes `api.checks()` as a function. Fixtures use temporary project copies, a synthetic WAV and an MP4 with a letterboxed first frame.
- Upstream already included the identical `shaders/scenes/astrolux.glsl` in v0.1.0.71. The local file and its modification time were preserved.

## Immediate Blocker & First Steps to Unblock

1. **Missing Windows 10/11 SDK**:
   - Visual Studio Community 2026 (`18.13.2`, MSVC `14.52.37025`) is installed, including `link.exe`.
   - `C:\Program Files (x86)\Windows Kits\` currently only contains `NETFXSDK\4.8` — there is no `Windows Kits\10\Lib`, so linking fails with `LNK1181: cannot open input file 'kernel32.lib'`.
   - **Action needed (owner)**: Open **Visual Studio Installer** → **Modify** on **Visual Studio Community 2026** → **Individual components** → install the latest **Windows 11 SDK** (or enable **Desktop development with C++**).
2. **VS 2026 (`18`) auto-detection note**:
   - Rust `1.96.0` did not auto-locate `link.exe` under VS 2026 (`...\Visual Studio\18\Community\...`). After the Windows 11 SDK is installed, if bare `cargo` still says `linker link.exe not found`, run cargo through `vcvars64.bat`:
     ```powershell
     cmd /c "`"C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat`" >nul && cd /d ui && `"%USERPROFILE%\.cargo\bin\cargo.exe`" test --locked"
     ```
3. **Verify Phase 0 & Phase 1 first** (from the project root in PowerShell):
   - Baseline `ui/`: `cargo test --locked` inside `ui\` (must pass with exit 0).
   - `engine/` unit tests + lints:
     ```powershell
     Push-Location engine
     cargo build
     cargo test
     cargo clippy -- -D warnings
     Pop-Location
     ```
     Fix any compilation errors, `windows-sys` feature/version issues, or clippy warnings in the untested Phase 1 files.
   - Python-vs-Rust parity requires the debug binary from `cargo build`, the project virtual environment, FFmpeg and ffprobe.
     ```powershell
     .\.venv\Scripts\python.exe engine\tests\parity_phase1.py
     ```
     Expected: prints `PHASE 1 PARITY PASSED` with exit 0 (inspect `max_ch_diff` on the synthetic cover palette stops; expected `<= 2`).

## Phase-by-Phase Roadmap

1. **Phase 1 — Core & Metadata API (written, needs compile + review + parity pass)**
   - `config`, `scenes`, `looks`, `encode`, `cover`, `lyrics` (non-GL), `api` (`info`, `settings`, `covers`, `audio`, `colors`, `encoders`, `checks`).
   - Quick review items to double-check once it compiles:
     - `engine/Cargo.toml` uses `windows-sys = "0.101"` and `toml = "0.8"`; verify they resolve cleanly and link with `+crt-static`.
     - Verify `api::info` `lyrics_stamp` (`i128` cast to `i64`), `settings` preservation of `kept` keys, `covers` cache hit on second run, and `cover::hues` / `palette` parity against Pillow.
     - Note `cover.rs` currently uses `FilterType::CatmullRom` to approximate Pillow's default bicubic resize and `FilterType::Triangle` for `meter_colors`.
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
