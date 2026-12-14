# WaveForm audio timing plan for Opus

**Status** — Implemented 2026-12-14 (HANDOFF.md, "Audio timing"; results at the end). The measurements below were taken on the workspace based on `77264d8` (0.1.0.59), including the local badge work.

**Goal** — A song has one musical timeline. The editor, stills, Draft, Standard, High and 4K agree on the events. A hand-placed drop stays where the user put it. A main drop starts one ring and its impact together. A soft drop has no ring. Automatic detections tell the user which moments deserve a listen.

## Preserve the work already here

- Check `git status` first. Default v4, the desktop layout, `stviz/badge.py`, the badge integration in `stviz/gl.py` and other local changes may still be uncommitted. Build on them. Avoid resetting the tree or replacing whole files.
- The new badge already separates sustained bass from short kicks in loud passages. Its extra waveform matches affect only badge movement. Keep the camera, kick light, normal drum hits and drop rings independent. Keep Nebula's 0.175 s soft rise, the user's reaction sliders and the existing main/soft choices.
- Read `CLAUDE.md` for local conventions. The music library is read-only. Keep audio, covers, user settings and private benchmarks out of Git. Use temporary profiles for tests. This pass needs no public release or full-song video export.

## Establish the baseline first

Extend [tools/drop_score.py](../tools/drop_score.py) to accept multiple audio folders and an optional settings file for reference marks. The default songs folder was empty on this machine. The 37 available tracks were in the **Static Trapeze** and **Sky Unfurled** folders under the local music library. One of the 38 reference songs, *A World Awakening*, was unavailable. Report the number and names of missing or ambiguous tracks. Fail a run with zero matches.

Use `config.toml [drops]` overlaid with the installed app's `user.json` drop lists by title, including empty lists. Freeze those labels for both runs. For the **automatic** score, pass `drops_at=None, find_drops=True` and keep labels out of the detector. Match predictions to marks one-to-one within ±100 ms, nearest first, before comparing main/soft type. Separately run **pinned** tests with the actual lists. The old 75/78 score used different source files.

| Measured on the same 37 tracks | Standard, 60 fps | Draft, 30 fps |
|---|---:|---:|
| Main marks found as either type | 71/76 | 47/76 |
| Main marks correctly given a ring | 70/76 | 45/76 |
| Main predictions without a matching main mark | 7 | 31 |
| Soft marks correctly classified | 2/15 | 2/15 |

At 60 fps the finder proposed 10 soft drops. Two matched soft marks, one matched a main mark and seven had no nearby mark. Five of the 15 soft references are later user additions on *Unseen (Halloween Edition)*. Keep both the config-only and combined scores distinguishable. Also record signed timing error, false positives, missed events, class swaps and per-song changes.

## Stage 1 — Make timing deterministic

### 1. Analyze at 60 Hz for every output

**Where** — [analyze.py](../stviz/analyze.py) `listen`, `drop_part`, `with_drops`, `analyze_pcm` and `drop_mix`. [preview.py](../stviz/preview.py) `features`, `_analysis` and `analysis_key`. [pipeline.py](../stviz/pipeline.py) `prepare`. [api.py](../stviz/api.py) `timeline` and stills.

1. Introduce one analysis rate of 60 Hz. Preserve the existing 48 kHz PCM and 240 Hz transient scan. Today `prepare` feeds output fps into analysis, while the editor uses 60. Several windows in `_drops_from` are literal frame counts. An 18-frame window doubles from 300 to 600 ms in Draft.
2. Keep one canonical `Heard` per file identity, analysis version and trim setting. Compute drop events and section ends on that timeline. Cache the drop result separately by marker list and enabled state. Route renders and previews through the same analysis path, passing the job's own settings explicitly. Keep renders working if the disk cache is unavailable. Bump `preview._CACHE_V` and invalidate stale gallery stills in [cache.rs](../ui/src/cache.rs).
3. Preserve the output contract of `Features`. Map continuous values to output timestamps. Project discrete onsets and section boundaries to the nearest output frame once. Build impact, build-up and drop envelopes from those projected events. Simply taking every second sample can lose an impact on an odd frame. Keep the spectrum history in real seconds, the waveform centered on the current audio sample, and mood/beat decisions independent of output fps.
4. Use integer analysis ticks for automatic events. For explicit times keep the saved timestamp until direct conversion to the target frame. Choose and test one tie rule, for example nearest frame with halfway cases rounded forward. Avoid rounding through both 60 and 30 fps, or truncating seconds with `int(t * fps)`. Handle two events in the same output frame deterministically, with main taking priority.

**Pass** — Identical automatic event counts, types and underlying times across presets. Each displayed start and end is within half an output frame of its source. Draft stays 720p30. The other presets keep their existing resolution, fps and samples. A warm-cache change of quality or markers does not repeat the audio analysis.

### 2. Honor exact manual placements

**Where** — [drops.rs](../ui/src/views/drops.rs) `Editor::snap`, `Mark::entry`, typed and nudged times. [api.py](../stviz/api.py) `_drop_entry`, `drops`. [analyze.py](../stviz/analyze.py) the `pins` branch of `_drops_from`.

- Keep the editor's optional 120 ms snap. Alt, typed edits and nudges bypass it. Once saved, a time is authoritative. Remove the second search for a hit within 70 ms in the analysis path. Keep the existing numeric main and `"113.00 soft"` formats readable, preserve millisecond precision when supplied, and avoid rewriting existing settings on load.
- Preserve app overrides over config, disabled drops, `[]` for no drops, and `null` for restoring the fallback. Test save, reopen, undo, switch off/on, **They're right** and **Use what the finder found**. Handle a mark near the trimmed end explicitly so the UI cannot accept a mark the render silently ignores.

**Pass** — An Alt mark at 64.050 s on *Deep Territory* stays there after save and reload and drives frame 3843 at 60 fps. Previously it silently moved to 64.000. Ordinary snapping still selects the nearest displayed hard hit.

### 3. Put the ring and impact on the same frame

**Where** — [gl.py](../stviz/gl.py) `hit_table`, `hits_at`, `soft_drop_start` and `Engine.frame`. Also check `drop_mix` and [common.glsl](../shaders/lib/common.glsl) `hit_rings`.

- Use the projected drop frame for every drop effect. Currently `hit_table` moves the ring to the strongest hit within 50 ms. With pinned lists, 14 of 76 main rings started one or two frames away from their impact at 60 fps.
- Attach the ring to an exact-frame hit or emit a separate ring event with age zero on the impact frame. A nearby drum can supply softness, but must keep its own timing and weight. Avoid creating a second kick, camera push or badge pulse for an inserted ring. Preserve the intended drop light and animation easing.

**Pass** — Exactly one ring event per main drop, zero on soft drops, zero frame difference between main impact and ring birth. Test stronger drums just before and after a mark, no nearby drum, close markers, disabled drops and the rounded Nebula soft start at 144.867 s. Compare event onset, not the later peak of an eased ring.

## Stage 2 — Improve automatic decisions

### 4. Handle changing tempo

Keep the current global `_beat_grid` for steady tracks. Measure phase error and beat support over overlapping windows. When several windows show coherent drift or a tempo change, estimate local period and phase, favor continuous beat positions and guard against half/double-tempo flips. Start with 12–20 s windows stepped every 4 s and tune against synthetic tempo changes. In sparse or uncertain passages, reduce the grid's influence and rely on actual transients. Do not invent kicks on empty beats.

Share the beat-position query between `_drops_from.onbeat` and `gl.hit_table`. Preserve the distinct drum inputs used for drop candidates and visual kicks. Cache the tempo map per analysis. Test fixed tempos, a 120→150 BPM change, a gradual ramp, syncopation, a silent break and a track with no stable beat. Keep steady-track timing at least as accurate as before.

### 5. Improve main and soft drop detection separately

Instrument `_find_drops` and `_drops_from` first. Log candidate time, supporting hit, beat error, preceding dip, bass arrival, sustained loudness, high-frequency change, duration and rejection reason in the benchmark. Identify whether each miss arose during candidate generation, onset selection or classification.

- Preserve the strong main-drop path. Add a second search for returns after short breaks and sustained changes inside a loud section, including moments the current eight-second section minimum excludes. Score change relative to the surrounding bars. Require sustained musical evidence so fills and isolated hits do not produce extra flashes.
- Separate **when** a section starts from **whether** it deserves a ring. Compare the candidate with other choruses in the song using spectral shape, drum density and sustained energy. Let repeated melodic sections support a bass-light chorus. Treat a short return or pre-drop as a soft candidate. Avoid moving a good onset just because a later hit is louder.
- Compare each change independently. Keep a held-out set of whole songs, grouping related versions together. Never branch on song title, reference time or user pins. Report held-out results separately from the tuning set.

**Pass** — Both output rates meet or beat the current 60 fps main scores, with no increase over seven false main predictions. Improve soft recall above 2/15 and precision above 2/10 together. Review every new ring and every lost correct detection. Keep uncertain detector changes separate from the deterministic fixes if the evidence is weak.

### 6. Show confidence for each automatic drop

Have the detector keep evidence for onset and classification separately. Derive a review flag from weak evidence, poor beat support or a close alternative. Start with **Strong** and **Check** plus a short reason, such as “Two possible starts” or “Main and soft are close.” Avoid percentage probabilities until calibrated. Check that flagged events actually have a higher error rate on held-out songs.

Extend `stviz.api timeline`'s `found` entries with optional confidence and reason fields. Extend `Found` in [model.rs](../ui/src/model.rs) with serde defaults. In `timeline_canvas`, keep the violet/cyan main and soft markers. Add a small amber indicator and readable tooltip or selected-marker text for doubtful automatic events. Keep the existing song-level review state distinct. Confidence cannot warn about a drop that was never detected. Hand-placed marks stay free of detector warnings and confidence metadata.

Test old API payloads, zooming, nearby labels, editing, restoring automatic marks, the smallest window and keyboard selection. Verify the finder and the editor show the same times.

## Regression cases to keep

| Track | What to check |
|---|---|
| Deep Territory | Automatic mains at 64.00 and 128.00 s. Use a separate temporary profile for the 64.050 s manual test. |
| First Light | Automatic mains at 51.20 and 115.20 s. Old Draft chose 50.433 and 114.433. |
| Above the Clouds | The first pinned section ended at 101.633 s in Standard and 76.000 s in Draft. Check ends as well as starts. |
| Unwavering | The 50.53 s main impact and ring must share a frame. The earlier 39.37 s mark stays soft. |
| Velvet Eclipse | 79.73 s was found on time but classified soft. It is main. |
| Before We Fall | Missed main at 66.48 s. The 92.43 s return is soft. |
| Weightless | Bass-light main at 41.15 s, no ring at 54.87 s, soft at 84.00 s. |
| Unseen (Halloween Edition) | Mains at 48.02 and 108.00 s. User-marked soft returns at 61.73, 69.43, 121.73, 130.30 and 144.87 s. Check the recovered badge kicks at 56.80 and 72.65 s. |

## Verification and handback

Add deterministic tests to [acceptance.py](../tests/acceptance.py), [api_test.py](../tests/api_test.py) and the Rust drop editor tests. Run from PowerShell at the project root.

```powershell
$env:PYTHONPATH = (Get-Location).Path
$py = '.\.venv\Scripts\python.exe'
& $py -m stviz.analyze --selftest
& $py tests\acceptance.py
& $py tests\api_test.py
Push-Location ui
try { cargo test --locked } finally { Pop-Location }
.\build.ps1 -ExeOnly -NoIncrement
```

Run the extended score tool on the same source files before and after each stage. Include the exact local invocation in the handback, with machine-specific paths kept out of tracked files. Use the project's headless QA checks on *Break The Sky*, *Sea of Glass* and *Unseen (Halloween Edition)*. Check Default v4 and Nebula for flashing, ring timing and badge response. Compare cold and warm analysis times. Return the score table, remaining mistakes, any regressions, and a screenshot of the confidence indicator. Keep the user's original settings and videos intact.

## Results (2026-12-14)

Same 37 tracks and frozen marks (`config.toml [drops]` overlaid with the installed app's `user.json`), combined labels:

| | Before, 60 fps | Before, 30 fps | After, 60 and 30 fps |
|---|---:|---:|---:|
| Main marks found as either type | 71/76 | 47/76 | 72/76 |
| Main marks correctly given a ring | 70/76 | 45/76 | 72/76 |
| Main predictions without a matching main mark | 7 | 31 | 6 |
| Soft marks correctly classified | 2/15 (of 10 predicted) | 2/15 (of 16) | 5/15 (of 13) |
| Pinned drops off their own frame | 2 | 22 | 0 |
| Main rings off their impact's frame | 14 | 9 | 0 |

Confidence on the tuning songs: "check" drops wrong 9 of 22, "strong" 4 of 52; held-out: 1 of 1 and 0 of 16 (the
held-out songs were seen while the rules were made). Each change scored alone: the arrival's onset +1 main and -1
false ring (Nova Horizon), the 5 s break +1 ring (Velvet Eclipse), dark returns +3 soft drops and 1 false one (the weak
change, committed on its own; `analyze.SOFT_RETURNS`). No correct detection was lost. Remaining mistakes and the
checks run: HANDOFF.md, "Audio timing". The tempo map moved no drop; it gives Beyond Gravity and Skyward local beats
where their hits sit 30-45 ms off the song's grid.
