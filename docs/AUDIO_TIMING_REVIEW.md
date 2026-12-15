# WaveForm audio timing review and correction plan

**Handoff to Opus · 14 December 2026 · Reviewed at `91b8b76`**

Implement the five corrections below on top of the [original timing plan](AUDIO_TIMING_PLAN.md). Start with the benchmark so that each subsequent change can be measured. Keep detector experiments in a separate change from the timing fixes.

| Order | Review finding | Completion criterion |
|---|---|---|
| 1 | #4 · Benchmark reads source times twice | Score the actual output frames and catch a deliberately broken projection |
| 2 | #2 · Half-frame rounding differs by code path | Zero mismatches against independent integer arithmetic |
| 3 | #1 · Accepting drops changes section lengths | Approval and reload leave the accepted performance unchanged |
| 4 | #3 · Output fps changes kick strength | Same musical decisions and target weights for the same source hits |
| 5 | #5 · Half of predicted soft drops are false positives | Validate improved precision on fresh songs without losing confirmed returns |

Preserve the shared 60 Hz analysis, 240 Hz drum scan, exact manual times, one ring per main drop, no soft rings, Nebula's soft rise and the separate badge response. Keep the three longer-term engine projects out of scope. Use private fixtures and temporary settings. Leave the owner's songs, settings, existing videos and sidecars intact. No release or new full-song video is part of this pass.

## Baseline to reproduce

I reran the analysis on 37 songs using the combined marks from `config.toml` and the installed app. *A World Awakening* was unavailable. All 91 saved starts, 76 main rings and 15 soft decisions agreed with the expected frames at both rates. The Python acceptance and API suites passed, as did 94 Rust tests with 7 ignored. The failures below escaped those tests.

| Automatic decisions, matched within ±100 ms | Before timing work, 60 / 30 fps | Reported at `91b8b76`, 60 / 30 fps | Independently measured on output frames, 60 / 30 fps |
|---|---:|---:|---:|
| Correct main rings out of 76 | 70 / 45 | 74 / 74 | **74 / 73** |
| Main rings without a matching main mark | 7 / 31 | 3 / 3 | **3 / 4** |
| Correct soft drops out of 15 | 2 / 2 | 12 / 12 | **12 / 12** |
| Soft predictions without a matching soft mark | 8 / 14 | 12 / 12 | **12 / 12** |

These are engine event frames, before any easing of the visible effect. The 30 fps discrepancy comes from *Above the Clouds*. Its reference is 140.730 s. The finder chooses tick 8449 at 60 Hz, about 140.817 s. Draft correctly rounds the halfway case forward to frame 4225, or 140.8333 s. That is 103.3 ms late against the reference. It falls outside the scoring window even though the projection itself is correct.

### Reproduction setup

From the project root in PowerShell, set `$library` to the parent directory of the two music folders. Use the same frozen labels and source files throughout. Keep the reports local. The first run of `--labels` creates the file, later runs reuse it.

```powershell
$env:PYTHONPATH = (Get-Location).Path
$py = '.\.venv\Scripts\python.exe'
$settingsFile = Join-Path $env:LOCALAPPDATA 'Programs\WaveForm\user.json'
$work = '.cache\timing-review-91b8b76'
New-Item -ItemType Directory -Path $work -Force | Out-Null
$scoreArgs = @(
    'tools\drop_score.py'
    '--songs', (Join-Path $library 'Static Trapeze')
    '--songs', (Join-Path $library 'Sky Unfurled')
    '--settings', $settingsFile
    '--labels', (Join-Path $work 'labels.json')
    '--fps', '60,30'
)
& $py @scoreArgs --out (Join-Path $work 'original-tool.json')
```

## 1. Correct the benchmark before tuning anything

**Fault** — [tools/drop_score.py](../tools/drop_score.py), `main` around lines 234–238, builds `f` at each fps but scores `auto["events"]` for both. `pinned_check` around lines 144–173 reads source seconds from `f.drops`, silently skips missing marks and can match the same prediction more than once. It also checks rings against inferred starts rather than the actual impact envelope.

**Change**

- Report **source** accuracy once, using the detector's original times. Report **output** accuracy for each rate from `[(start / fps, main) for start, end, main in f.events]`. Use the same one-to-one nearest matching, inclusive ±100 ms tolerance and class comparison for all reports. Check ring rows independently. Carry confidence through the same event mapping.
- For pins, derive the expected frame list independently from the saved milliseconds. Apply the documented same-frame merge once, with main winning. Compare to `f.events`, the exact ring frames in `gl.hit_table(f)` and the impact on each start frame. Count missing, duplicate, unexpected and rejected events separately. Report projected ends as well.
- Add negative tests that remove a pin, shift an impact, duplicate a ring and move only Draft's projected event while leaving its source time untouched. Each must fail the corresponding check. In particular, a missing pin must never make the denominator smaller and yield a clean report.
- Rerun the corrected scorer on the unchanged engine with `& $py @scoreArgs --out (Join-Path $work 'projected-baseline.json')`. Compare future output against that file. Retain the project's 74/76 and ≤3 false main targets for the source score and 60 fps. Flag the existing Draft miss explicitly. Keep the tolerance fixed.

## 2. Keep exact time through projection

**Fault** — [stviz/analyze.py](../stviz/analyze.py), `picture_beats`, `drop_part` and `project`. Division of float32 tick arrays happens before conversion to float64. Automatic section boundaries are rounded to milliseconds before projection. Both can move a mathematical tie to the earlier frame. Numeric still requests also truncate in [preview._frame_index](../stviz/preview.py).

With drops disabled to isolate real drum rows, 706 of 6,315 kick-bearing rows at 60 fps and 276 at 30 fps landed one frame earlier than the specified tie rule. In Draft, 16 automatic starts and 23 ends also landed one frame early. These are rounding discrepancies, not hundreds of missed drum detections.

**Reproduce** — For each `Heard` object `h`, build `f = with_drops(h, [], fps=fps)`. Select rows with `gl.hit_table(f)[:, 5] > 0`. Compare column 0 against the oracle below using the corresponding original `h.hits[:, 0]` ticks. For automatic boundaries, compare `f.events` from the automatic pass with `_drops_from`'s integer results before millisecond rounding. Apply the same trim and collision rules to the expected rows. Comparing with `f.drops` would reuse the rounding error.

**Change** — Keep integer ticks and their source rate through the analysis cache. Use integer milliseconds for hand-placed events. For nonnegative times, use this independent test oracle with 64-bit integers or wider.

```text
frame = (2 * source_tick * output_fps + source_rate) // (2 * source_rate)
```

Use 240 for drum ticks, 60 for automatic boundaries and high-band onsets, and 1000 for manual milliseconds. Convert directly once, including in the beat-map input, still requests and score tool. Keep seconds for display and compatibility. Preserve the original tick when an automatic mark is approved. Never infer a tick from an explicitly typed millisecond time.

| Regression input | Expected result |
|---|---|
| *Deep Territory*, drum tick 3842 at 240 Hz | Frame 961 at 60 fps, previously 960 |
| *Aetheric Horizon*, automatic tick 4991 at 60 Hz | Frame 2496 at 30 fps, previously 2495 |
| Explicit 83.183 s, even though it displays like tick 4991 | Frame 2495 at 30 fps. This is a different source time |
| *Deep Territory*, manual 64.050 s | Frame 3843 at 60 fps and 1922 at 30 fps |
| Numeric still at 61.733 s | Frame 3704 at 60 fps, previously 3703 |

Test exact ties, either side of ties, large tick indices, clip boundaries and collisions at 24, 25, 30, 50 and 60 fps. Also reconcile [api._drop_entry](../stviz/api.py) with the pinned branch of `_drops_from`. The API currently accepts 0.001 s and the engine silently drops it at tick zero. Either support frame zero or reject that placement before saving.

## 3. Make approval preserve the picture

**Fault** — [drops.rs](../ui/src/views/drops.rs) saves only time and kind. The pinned branch of `_drops_from` at lines 940–952 estimates ends again, often stopping one second before the next start. `returns_inside` and `lifts` cut a quarter-second before the next start. Ten section ends changed by more than 500 ms after an unchanged list was accepted.

| Track | Automatic end → accepted end, seconds |
|---|---|
| Before We Fall | 88.533 → 91.433 |
| Gold to Silver | 138.167 → 137.417 |
| High Altitude | 79.483 → 78.733 and 144.417 → 143.667 |
| Skyward | 54.233 → 53.483 |
| Unseen (Halloween Edition) | 61.450 → 60.700, 69.183 → 68.433, 121.483 → 120.733, 130.050 → 129.300, 144.617 → 143.867 |

On *Before We Fall* at 91.417 s, the drop envelope changed from 0.089 to almost 1.0. That visibly alters the scene.

**Reproduce** — Run `drop_part(h, None, True)`, serialize its `found` entries as the editor does, then call `drop_part` with that list. Compare starts, ends and types. Repeat through the real API and both editor actions in an isolated profile. Many of these titles already have config pins, so test the automatic path deliberately.

**Change** — Preserve accepted automatic boundaries as a snapshot. Keep the old list readable by existing clients. One option is separate per-song metadata holding the original ticks, end ticks, kinds, matching list and file identity. Have the editor explicitly identify acceptance. Persist the metadata atomically with the list, preserve it on unrelated settings saves, and include it in preview and render cache keys. A manual time that happens to equal a displayed automatic time must retain manual semantics.

On edits, recompute only affected spans and their immediate neighbors. Test changing kind, dragging, typing, undo, disabling and restoring drops, forgetting a list and replacing the audio file. Clear stale metadata when its source changes. Preserve manually entered starts. Keep the confidence indicator and its confirmation action consistent after **Use what the finder found**.

**Pass** — At each fps, **They're right** and **Use what the finder found** preserve the automatic frame intervals, `drop`, `impact`, `build`, ring births and scene mix through save, reload and a cold cache. All 37 songs must pass this round trip.

## 4. Decide kick weight before output sampling

**Fault** — [gl._hit_rows](../stviz/gl.py) queries the beat map at the rounded video frame and measures the next 100 ms of bass on the video grid. On 26 kicks the beat classification changed between qualities. On *Aetheria*, the same 14.4583 s hit measured 39.4 ms from a beat in Standard and 56.1 ms in Draft, straddling the 50 ms cutoff. Its camera weight fell from 0.626 to 0.318.

**Reproduce** — Project the same `h` at both rates with drops disabled. Pair rows by original hit index. Log the source tick, projected frame, signed beat offset, on-beat decision and column 5 of each hit table. All 26 changed decisions had an absolute weight difference of at least 0.15. For the unknown-window case, feed the same transient to a completely unknown map and to an unknown interval inside a changing map. A 25 dB attack and 22 dB decay with a held bass produced weights of 1 and 0 respectively.

**Change**

- Determine beat membership from original 240 Hz hit times. Use the shared 60 Hz analysis for bass peaks and normalization. Calculate hidden-kick eligibility, run membership, wind-up spacing and target weight once. Project those decisions to output frames and evaluate animation easing at the output rate. Compare weights by source hit ID, before any ring-only rows are inserted.
- Use the same unknown-beat policy throughout. `Beats.on` permits transients in an unknown window. `_hit_rows` treats a missing grid as on-beat but a local NaN offset as off-beat. The latter affected 23 kick-bearing rows in *Beyond Gravity* and *Skyward*. Test both representations of missing beat support with the same transient.
- Audit [badge.py](../stviz/badge.py) for output-dependent decisions. Preserve its extra matches as badge-only events. Keep the recovered hits at 56.80 and 72.65 s on *Unseen (Halloween Edition)* and the tests for a held note, double kicks and 13 kicks per second.

**Pass** — Zero changes in beat membership or target weights for the same source hit across rates, within floating-point tolerance. Sampled peak heights can differ with fps. No extra light, camera or ring events from badge recovery.

## 5. Validate soft drops independently

**Fault** — Soft recall reached 12/15, but only 12/24 predictions matched a soft reference. The original held-out traces informed tuning. The `LIFTS` rule alone recovered three marks on one track and added four unmarked events elsewhere. Treat the existing 37 tracks as regression material.

1. Freeze a new set of whole songs with independent main, soft and no-drop labels before inspecting detector output. Keep alternate masters and versions in one group. If fresh labels are unavailable, report that validation as pending and keep the deterministic fixes independent.
2. Run the corrected scorer with each optional rule disabled in turn. Capture true positives, false positives, misses, swaps, signed timing errors and confidence by rule. Recheck the three missing soft marks on *Unanswered*, *Unstoppable* and *Where the Sky Breaks*. Review extra lifts on *Gold to Silver*, *High Altitude* and *Skyward*.
3. Favor sustained musical changes corroborated by a break or a repeated section. Keep ambiguous candidates available for review. Evaluate making weak candidates suggestions without automatic flashes as a separate experiment. Avoid title-specific exceptions. Check whether **Check** flags have a higher error rate than **Strong**, with sample counts.

**Target** — Keep at least 12 of the 15 known soft marks while reducing the 12 unmatched soft predictions. Preserve main accuracy and review any newly moved rings. Report the fresh-set results separately. Do not claim generalization from the existing catalogue.

## Verification and handback

Keep the measurement fix, timing changes and detector tuning independently reviewable. Bump `_CACHE_V` in [preview.py](../stviz/preview.py) and `ANALYSIS_V` in [cache.rs](../ui/src/cache.rs) together when analysis or cached semantics change. Add tests in [acceptance.py](../tests/acceptance.py), [api_test.py](../tests/api_test.py) and the Rust drop editor. Include real button interactions and persistence across a fresh process.

```powershell
& $py -m stviz.analyze --selftest
& $py tests\acceptance.py
& $py tests\api_test.py
& $py @scoreArgs --compare (Join-Path $work 'projected-baseline.json') --out (Join-Path $work 'after.json')
Push-Location ui
try { cargo test --locked } finally { Pop-Location }
.\build.ps1 -ExeOnly -NoIncrement
```

Check the exit status of each command. Repeat headless QA on Default v4 and Nebula with *Break The Sky*, *Sea of Glass* and *Unseen (Halloween Edition)*. Confirm no excessive flashing, unchanged quiet behavior and one analysis across quality changes. Return a before/after table for source, 60 fps and 30 fps, every changed or lost detection, acceptance round-trip differences, and any unresolved risks. Update the results in the original plan and the benchmark guidance in [CLAUDE.md](../CLAUDE.md) so readers can distinguish source accuracy from output accuracy.
