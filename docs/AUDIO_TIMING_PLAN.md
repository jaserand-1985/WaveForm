# WaveForm audio timing plan for Opus

**Status** — Implemented 2026-12-14 (HANDOFF.md, "Audio timing"; results at the end), then corrected after review ([AUDIO_TIMING_REVIEW.md](AUDIO_TIMING_REVIEW.md); "Corrections after review" at the end: the first results scored the finder's seconds at both rates, and Draft's own frames score one main drop lower). The measurements below were taken on the workspace based on `77264d8` (0.1.0.59), including the local badge work.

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

| | Before, 60 fps | Before, 30 fps | After, the finder's seconds (see the corrections) |
|---|---:|---:|---:|
| Main marks found as either type | 71/76 | 47/76 | 74/76 |
| Main marks correctly given a ring | 70/76 | 45/76 | 74/76 |
| Main predictions without a matching main mark | 7 | 31 | 3 |
| Soft marks correctly classified | 2/15 (of 10 predicted) | 2/15 (of 16) | 12/15 (of 24) |
| Pinned drops off their own frame | 2 | 22 | 0 |
| Main rings off their impact's frame | 14 | 9 | 0 |

Each rate is scored on its own frames (the tool projects the one analysis to 30 and to 60 fps and matches each).
Config-only labels: the same main numbers, soft 7/10. Invocation (paths are this machine's):
`tools\drop_score.py --songs "<Static Trapeze>" --songs "<Sky Unfurled>" --settings "<installed app>\user.json" --labels labels.json`.

### Pass criteria

- 1: automatic event counts, kinds and times identical at 24, 25, 30, 50 and 60 fps for all 74 lists (the finder's and
  the owner's on 37 songs); 1920 starts and ends, none more than half a frame from its source. Draft stays 720p30, the
  other presets unchanged (acceptance 5c). A warm change of quality or list does not listen again (acceptance 5c):
  cold 3.8 s, warm 0.15-0.17 s on Deep Territory.
- 2: an Alt mark at 64.050 s on Deep Territory, saved through the API in a temporary profile and reopened, stays 64.05
  and is frame 3843 at 60 fps (1922 at 30), its ring there. Snapping still takes the nearest hard hit (Rust tests).
- 3: on 91 pinned drops at both rates, exactly one ring per main drop, born on its impact's frame; none on a soft drop.
  Drums just before and after a mark, no drum near it, close marks, drops off and the 144.867 s soft start: acceptance
  5c and 5.
- 4: fixed tempos, a 120 to 150 BPM jump, two ramps, syncopation, an 8 s silence and no stable beat: acceptance 5d.
  35 of the 37 songs keep their one grid; Beyond Gravity and Skyward get local beats where their hits drift 30-45 ms
  (strong hits on the beat 0.90 -> 0.95 and 0.41 -> 0.59). No drop moved.
- 5: both rates beat the 60 fps main scores (74 > 71 found, 74 > 70 rings), 3 false main predictions (< 7); soft
  recall 12/15 (> 2/15) and precision 12/24 (> 2/10). Every new ring reviewed: 4 at 60 fps (Before We Fall 1:06.48,
  Nova Horizon 2:20.08, Velvet Eclipse 1:19.73, Weightless 0:41.15) and 28 at 30, all on a main mark. Correct
  detections lost: none, at either rate (Unseen (Halloween Edition)'s 2:10.30, which the old Draft found and the first
  version of this work did not, is found again).
- 6: flagged drops are wrong more often: tuning 11 of 32 against 3 of 52; held-out 1 of 1 against 0 of 16 (one flagged
  drop: weak evidence). Old payloads, zoom, nearby labels, editing, restoring the finder's marks, the smallest window
  and keyboard selection: Rust tests; the finder and the editor show the same times: api_test.

### Held-out songs, and where each rule came from

Held out: Aurora Pulse, Deep Territory, Horizon Bloom, Nova Horizon, Subharmonic Horizon, The Infinite Inside,
Unanswered, Unbroken. The traces of every song, these too, were read while the rules were made, so the held-out
numbers are not a clean test. Per rule (each has its own switch in `stviz/analyze.py`):
- The arrival's onset (`ARRIVAL_ONSET`): the plan's own "a later hit is louder" case, found on Nova Horizon (held out).
  No effect on any tuning song; +1 main and -1 false ring held out.
- The 5 s break (`NEW_GAP`): Velvet Eclipse (tuning); +1 ring, no other change anywhere.
- Dark returns (`SOFT_RETURNS`): made on tuning songs (Beyond Gravity, Feather Light, Skyward, Unstoppable; the
  near-silence limit removes Unspoken 0:31.3 and a dark start on Before We Fall, both tuning). Tuning +3 soft, 0
  false; held-out 0 found, 1 false (The Infinite Inside 0:49.3). Its own commit.
- Bass-light choruses (`CHORUS_REPEAT`, the plan's "let repeated melodic sections support a bass-light chorus"): the
  mid bands' movement over 8 s, correlated with each drop found. Weightless (tuning) 0:41.15 repeats a drop at 0.62;
  outside the drops only one other section starts after a break, loud, at 0.58 or more (Skyward 2:03.5, 0.58).
  +1 main and -1 false ring, no other change. Long-term spectral shape was tried first and separates nothing.
- Returns inside a drop (`RETURNS_INSIDE`, the plan's "returns after short breaks ... inside a loud section"): break
  length. The owner's returns on Unseen (Halloween Edition) (tuning) follow breaks of 1.1 and 2.6 s; every unmarked
  dip the music comes back from lasts 0.9 s at most (Fragments of Forever, tuning; The Infinite Inside and Subharmonic
  Horizon, held out; Unspoken). +2 soft, no false one. Acceptance 5e: a 1.25 s break is a return, a 0.5 s dip none.
- Dark pre-drops (`PRE_DARK`, -3 dB, the finder's own soft-drop line): a pre-drop as bright as a drop is that drop, so
  what follows it is that drop back. Weightless's 1:08.57 is at -2.7; Unwavering's, Cosmic's and Before We Fall's
  (tuning, where the drop after is main) are -3.3 to -4.7. Weightless 1:24.0 loses its ring; no other change.
- Out of silence to the top (`PLATEAU_ARRIVAL`): Before We Fall 1:06.48 (tuning) comes out of -41 dB in the 1.5 s
  before it to 0.4 dB under the song's plateau; the dark starts that are not drops come out 2.8 dB or more under it.
  Before We Fall's 1:19.47 then joins it and 1:32.43 is its return (soft). A first version took a near silence 3 s
  back and rang Cosmic's outro hit (2:46.9): now the 1.5 s before. No other change.
- Lifts inside a drop (`LIFTS`, the plan's "sustained changes inside a loud section"): Unseen (Halloween Edition)'s
  three marks without a break (tuning): the 4 s after are 1.3 dB louder, 0.9 dB brighter, the bass 0.7 dB back, the
  spectrum another (shape 0.008); 6 s into a drop, 7 s from other starts. +3 soft right, 4 not in the lists (Gold to
  Silver 2:18.4, High Altitude 1:19.7 and 2:24.7, Skyward 0:54.5; a drop's second half, as Unseen's are), no ring.
  Fitted on one song: the weakest of these. Acceptance 5f: a lift is a soft drop, only louder none.
- The review reasons: the tuning songs' mistakes (pre-drops, sections within 4 s of the drop before).
The rules after the first three rest on one song each, so they have their own commits, after the rest.

### Headless QA

`preview qa --where 3` with every look the app offers (the 13 worlds and the four Default looks), on Break The Sky,
Sea of Glass and Unseen (Halloween Edition) (with the owner's list: its two mains and five soft drops): all 51 runs
inside the limits. Worst flash rate 2.0 a second (Cubes, Break The Sky; 1.5 Aurora, Sea of Glass; 1.0 on Unseen),
no time over 3, no dark frames, fog 0.5 % at most. Default v4: 0.5, 0.5 and 1.0 flashes a second, biggest jumps 5.2,
5.6 and 4.0; Nebula: 1.0 on all three, jumps 10.6, 13.5 and 3.7 (Unseen's soft drops come in gradually). These runs
use the songs' lists (pinned), which the finder's later rules do not change.

### Regression cases

Row by row at 60 and 30 fps, on the finder's own output and on the owner's lists: all 27 checks pass. Deep Territory
(64.00, 128.00; the 64.050 test), First Light (51.20, 115.20 at both rates), Above the Clouds (first pinned section
ends at 101.633 s at both), Unwavering (50.53 ring on its impact, 39.37 soft, pinned and as found), Velvet Eclipse
(79.73 main), Before We Fall (as found: main 1:06.48, 1:32.43 soft; pinned: rings on its mains only), Weightless (as
found: main 0:41.15, no ring at 0:54.87, 1:24.0 soft), Unseen (Halloween Edition) (as found: mains 48.02 and 108.00,
soft 1:01.7, 1:09.43, 2:01.73, 2:10.30 and 2:24.87; pinned: the five soft returns on their own frames, 2:24.87 on
8692 and 4346; the badge's kicks at 56.80 and 72.65 s at both rates). Remaining mistakes: HANDOFF.md, "Audio timing".

## Corrections after review (2026-12-14, [AUDIO_TIMING_REVIEW.md](AUDIO_TIMING_REVIEW.md))

Four fixes, each its own commit, measured with the corrected `tools\drop_score.py` (it scores the finder's own times
once, "source", and each video's frames, "output"; the same frozen marks, 37 songs):

| Automatic decisions, within ±100 ms | Source | Output, 60 fps | Output, 30 fps |
|---|---:|---:|---:|
| Main marks with a ring (from the ring rows) | 74/76 | 74/76 | 73/76 |
| Rings without a main mark | 3 | 3 | 4 |
| Soft marks right | 12/15 | 12/15 | 12/15 |
| Soft predictions without a soft mark | 12 of 24 | 12 of 24 | 12 of 24 |
| Starts and ends off their frame (integer oracle) | | 0 (was 0) | 0 (was 16 and 16) |

The one Draft loss is Above the Clouds 140.73: the finder's tick 8449 (140.817 s) is halfway between Draft's frames
4224 and 4225 and goes on the later one, 140.833 s, 103 ms after the mark: the frame grid, not the finder. The scorer
names it as the only output-only miss.

- 1, the benchmark: the source report once; per rate the drops read from `Features.events`, rings from
  `gl.hit_table`'s ring rows, every start and end checked against `frame = (2 q fps + rate) // (2 rate)`; pinned lists
  from their milliseconds with missing, duplicate, unexpected, wrong-kind and rejected marks counted apart (a missing
  pin never shrinks the count), rings and impacts on each start frame, ends reported. Acceptance 5c2 puts each fault in
  and sees it fail.
- 2, exact time: `analyze.frame_at` converts each event once from its own count (drum ticks at 240, drop and onset
  ticks at 60, hand-placed milliseconds at 1000); `drop_part` keeps each start and end exactly beside the seconds it
  shows; beat-map input, numeric stills (61.733 s is frame 3704, was 3703) and the score tool use it. On 37 songs, 0
  kick rows off the oracle at 60 and 30 fps (were 706 and 276), 0 Draft starts or ends (16, 23). A drop may start on
  the first tick (the api took 0.001 s; the engine dropped it); `last_start` is the latest millisecond the engine draws.
- 3, approval: the editor saves with the list the snapshot of the drops still the finder's (`user.json [found_drops]`:
  file, rate, each one's time, start and end tick and the next one's tick; same write as the list, kept by a settings
  save, part of the drop cache key and the stills' key). Such a drop starts on its tick and, while the drop after it is
  still the same, ends where the finder ended it; any edit makes that drop the owner's and works out the one before it
  again; a time typed at the millisecond the finder showed is the owner's. They're right and Use what the finder found
  draw exactly what the finder's own analysis draws on 37 of 37 songs at 60 and at 30 fps (frames, drop, impact, build,
  ring rows, scene mix, through the drop cache). Without the snapshot the same list would move 10 ends by over 0.5 s,
  the review's ten (Before We Fall 88.533 -> 91.433, Unseen (Halloween Edition) 61.450 -> 60.700 and four more, Gold to
  Silver, High Altitude twice, Skyward). Tested through the api in fresh processes with a cold cache, and in the editor
  by its own buttons, keys and a drag.
- 4, kick weights: on the beat or not, a kick under the bass, how heavy, a run, room for a wind-up and the badge's
  softening and quieter copies are decided from each hit's own 240 Hz tick and the 60 Hz bass, then put on frames; an
  unknown beat counts as on it everywhere. On 37 songs, 0 hits whose light, camera, snap or wind weight differs between
  60 and 30 fps (Aetheria 14.4583 s was 0.626 against 0.318), and the badge's events are the same at both rates.
- Headless QA after the four fixes (`preview qa --where 3`, 30 fps, from the committed tree with the owner's list on
  Unseen (Halloween Edition)): Default v4 0.5, 0.5 and 1.0 flashes a second on Break The Sky, Sea of Glass and Unseen,
  biggest jumps 5.2, 5.6 and 4.0; Nebula 1.0 on all three, jumps 10.7, 13.6 and 3.7; no time over 3, no dark frames,
  fog 0.2 % at most: as before. One analysis across qualities: acceptance 5c.
- 5, soft drops: not validated on fresh songs (none marked by ear yet; the 37 are regression material). `tools\drop_rules.py`
  switches each optional rule off in turn (source report, the same marks):

| Rule off | Main with ring | Rings without a main mark | Soft right, of predicted | What the rule adds (right / not in the lists) |
|---|---:|---:|---:|---|
| none (all on) | 74/76 | 3 | 12/15 of 24 | |
| ARRIVAL_ONSET | 73 | 4 | 12 of 24 | Nova Horizon 2:20.08 main (2:20.52 without it) |
| NEW_GAP (8 s) | 73 | 3 | 12 of 25 | Velvet Eclipse 1:19.73 main, not soft |
| SOFT_RETURNS | 74 | 3 | 9 of 20 | 3 right (Beyond Gravity, Feather Light, Skyward 1:22) / The Infinite Inside 0:49.28 |
| CHORUS_REPEAT | 73 | 4 | 12 of 23 | Weightless 0:41.15 main; 0:54.87 soft instead of a false ring |
| RETURNS_INSIDE | 74 | 3 | 9 of 21 | Unseen (Halloween Edition) 1:09.43, 2:10.30 and, with LIFTS, 2:24.87 |
| PRE_DARK (any pre-drop leads) | 74 | 4 | 11 of 23 | Weightless 1:24.00 soft, not a false ring |
| PLATEAU_ARRIVAL | 73 | 4 | 11 of 24 | Before We Fall 1:06.48 main and 1:32.43 soft |
| LIFTS | 74 | 3 | 9 of 17 | 3 right (Unseen 1:01.70, 2:01.73, 2:24.87) / 4: Gold to Silver 2:18.42, High Altitude 1:19.73 and 2:24.67, Skyward 0:54.48 |

  Of the 12 soft predictions with no soft mark, LIFTS makes 4, SOFT_RETURNS and CHORUS_REPEAT one each, and the base
  finder (pre-drops, step-ups, short returns) the other 6. Signed timing error of matched drops: mean +0.8 ms, median 0,
  90 % within 3 ms.
  - Confidence: flagged drops are wrong more often (12 of 33 against 3 of 68), but the flag does not separate soft
    drops: 23 of the 24 are flagged (11 wrong) and the one strong soft drop is wrong; mains: 1 of 10 flagged and 2 of
    67 strong wrong. Making flagged candidates suggestions without an automatic flash (the review's separate
    experiment) would leave one automatic soft drop, a wrong one, and 0 of 15 right: not done.
  - Lifts: the three right ones follow shallow dips (-6.1 to -6.7 dB in the 1.5 s before) and repeat no drop (0.2 to
    0.4); the four not in the lists follow deeper dips (-9.7 to -27.7 dB) and one repeats a drop (Skyward 0:54.48,
    0.9). Asking for a break or a repeated section would keep those four and lose the three; the one measure that
    separates them (a shallow dip) is fitted to seven cases. No detector change: it waits for fresh marks.
  - The three soft marks still missed: Unanswered 1:53.02 (on the beat, but no breath before it: read as the build-up of
    the drop after it), Unstoppable 1:23.30 (an opening, 9.1 dB under the song's bright level, never made a section),
    Where the Sky Breaks 2:13.77 (on the beat, no bass comes in).
  - Fresh validation needs whole songs the finder was not tuned on, marked by ear (main, soft and no drop) before its
    output on them is looked at, other masters of a song in one group; then `drop_score.py` and `drop_rules.py` on them,
    reported apart from these 37.

