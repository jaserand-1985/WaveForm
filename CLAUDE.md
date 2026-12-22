# WaveForm (the StaticTrapeze visualizer)

Start with `HANDOFF.md`. It says what this is, where things stand and what the owner is waiting for.
`docs/WORKING_WITH_THE_OWNER.md` is how they work and what they like; `docs/ART_DIRECTION.md` is the brief for
every picture; `docs/UI_PLAN.md` is the plan for the desktop app.

## Rules the owner gave. They hold until the owner changes them.

- **The songs folder is read-only**: `%USERPROFILE%\Videos\StaticTrapeze Youtube`. Never write, rename or delete
  anything there. The owner keeps the 38 song files and their cover art there and updates them.
- **Do not open that folder's `.py` or `.md` files** (`music_pipeline.py`, `VISUALIZATION_ENGINE_PLAN.md`): they
  belong to another agent's pipeline, and the owner said not to read them.
- **Render only when the owner asks.** A render takes the whole GPU for minutes per song and hours for the batch.
  "Stop all generation" (2026-12-08) is in force until they ask for one. Test stills and the tests are fine.
- **Reviews are whole videos, moved to `D:\Shared`** (the owner's review folder since 2026-12-09). No clips, no reels, and do not send files to
  the owner ("no more sends"): say in a line of text what is where.
- **Commit, push and release app changes once they are done and tested; no need to ask each time** (the owner,
  2026-12-09: "you don't have to ask everytime"). Still ask first for history rewrites, deleting releases, or changing
  the repository's description or settings. On 2026-12-08 they asked for this folder to be a public repository
  (`github.com/rockenrooster/WaveForm`) with releases and built-in updates. It is public: never commit their name,
  email, songs, covers, renders, channel badge (`private\`), `user.json`, `looks.json` or anything in `keys\`, and keep
  user folder paths out of README pictures.
- **Releases**: `.\release.ps1` (next build number) or `.\release.ps1 -Version 0.2.0.0` runs `tests\acceptance.py`,
  builds, commits, tags `v<version>` and pushes (a new file must be named: `-AllowNew <path>`); GitHub Actions builds the installer with ffmpeg and publishes it with a signed update
  manifest. The update signing key is `keys\update-signing-private.pem` (git-ignored) and the secret
  `WAVEFORM_UPDATE_SIGNING_PRIVATE_KEY_PEM` of the GitHub environment `release`, which only `v*` tags can use (moved
  there from the repository's secrets on 2026-12-09, owner's yes); never replace it (installed copies trust only its
  public half).
- **Never delete videos, sidecars (`*.look.json`) or `looks.json`.** They hold each song's look.
- **At most 3 flashes a second** over a quarter of the picture. Every render measures it; `preview qa` measures it
  before one.
- The owner's email address and name are private: never put them in a request to an outside service.
- Keep what you say to the owner short.

## The earlier copy of this project

`%USERPROFILE%\Videos\StaticTrapeze Visualizer` is the folder this project was built in. It was copied here on
2026-12-08 and is not maintained: do not work there. It still holds the 25 videos rendered before round 4
(`output\`, 13 GB), the review material (`previews\`) and the analysis cache. Leave them for the owner to keep or
delete.

## Tools

- The app runs the Rust engine (`engine\`, inside `WaveForm.exe`), not Python. `stviz\` is the Python engine it was ported
  from: its reference, and the look-dev tools. Both read `shaders\` and `config.toml`. `engine\tests\parity_*.py` compare
  the two, so a change made in only one of them shows there (`docs/RUST_PORT_HANDOFF.md`, "Reproduce the checks").
- Python is `.\.venv\Scripts\python.exe` (3.14; numpy, pillow, moderngl), with `PYTHONPATH` set to this folder for
  `-m stviz...`. Also faster-whisper (2026-12-09, the owner's yes): it times lyrics (`stviz/timing.py`). The app
  uses whisper.cpp instead, which it downloads with the speech model, on request, to `%LOCALAPPDATA%\WaveForm\speech`.
- Run anything that renders or encodes from **PowerShell**. Python started from Git Bash does not find ffmpeg, and
  bare `python` in Git Bash is the Windows Store stub: it hangs.
- In scripts that patch files, write Windows paths in raw strings. `\r`, `\f`, `\v`, `\a`, `\b`, `\n` in a plain
  string have corrupted documents here twice.
- While a render runs, edit no existing shader and add no scene whose file name does not start with `_`.
- After changing `stviz/analyze.py`: bump `_CACHE_V` in `stviz/preview.py`, make the same change in `engine\src`, run
  `python -m stviz.analyze --selftest` and `tools\drop_score.py` with the song folders (`--songs` twice; the songs folder
  is empty here) and frozen marks (`--labels`), with `--compare` against the last run. It scores the finder's own times
  once ("source") and each video's frames ("60 fps"/"30 fps", the output). Source and 60 fps must still say 74 of 76
  main drops with the ring, 3 false rings or fewer, 12 of 15 soft drops; 30 fps 73 of 76 and 4 (Above the Clouds 140.73
  lands 103 ms late on Draft's frame grid: its only output-only miss); projection 0 off the oracle at both rates;
  pinned 91 marks, 37 of 37 songs clean; approval 37 of 37 the same (2026-12-14, `docs/AUDIO_TIMING_REVIEW.md`), or
  better. `tools\drop_rules.py` shows what each optional finder rule adds or takes away.
- After changing the Python engine or its runner: `tests\acceptance.py` and `tests\api_test.py`.
- After changing the Rust engine: `cd engine; cargo test`, the parity scripts, and `tests\api_test.py` with the
  environment variable `WAVEFORM_ENGINE` naming `WaveForm.exe`.
- The desktop app is `ui\` (Rust, eframe/egui; docs/UI_PLAN.md). `.\build.ps1 -ExeOnly` builds `WaveForm.exe` into this
  folder; `.\build.ps1` also builds the installer. `cd ui; cargo test` for its tests; `cargo test -- --ignored`
  renders two short synthetic songs through it (draft, temp folder).
- New visual styles: one file in `shaders\scenes\` (`docs/SCENES.md`, section 4b for the app and updates), role
  `"pick"` until the owner approves it. The `art-director` agent (`.claude\agents\art-director.md`, Fable) does this work.
- You cannot hear the songs. Drop and kick timing is the owner's to judge; your checks are stills, frame pulls and
  measurements. `tools\drop_reel.py` makes the videos they check drops with.

## Judging pictures

Look at what you made before you say it is done: `python -m stviz.preview still|strip|qa` (see `HANDOFF.md`,
Commands). Contact sheets are not enough: look at full-size frames as well. A change to one scene the owner likes
is that change and nothing else.
